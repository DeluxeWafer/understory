//! Cuts models of the forest into their branches, and builds them again from a few of
//! those. All models share them, and they are in memory once, however many trees there are.
//!
//! Every simpler level of detail is made from the closest one: a whole branch is two
//! pictures of its twigs, and the whole tree is pictures of all its branches. So their
//! outlines match, and the renderer can blend from one to the next.

use std::{collections::BTreeSet, f32::consts::TAU};

use render::{
    BranchChange, BranchedTree, BranchedTrees, DIRECTIONS, GROWN_BARK, Kind, Looks, Materials,
    Pictures, Place, ROWS, SIDES, Seen, TreeMesh, TreeVertex, Twig, TwigPlace, YOUNG_BARK,
    direction, draw, fill_holes, lying, pictures,
};

use crate::{
    bark, epiphytes,
    species::{self, Tree},
    tree_images::{Image, SIDE},
    trees::{
        BROWN, Cut, Material, Vector, add, browner, cross, cut_apart, length, living_wood, unit,
    },
};

/// A species whose trees share branches.
pub struct Shared {
    /// Its number among all species.
    pub species: usize,
    /// The models that are cut, by their number in the species. Must match `BRANCHED` in the
    /// game's trees.rs: a test compares them.
    pub models: &'static [usize],
    /// The name of the file with all of them.
    pub file: &'static str,
    /// The name of a file with a tree from the twig lab, whose branches can be the twigs of
    /// the models.
    pub lab: &'static str,
    /// How many pixels, of those that are averaged, needles may grow to every side on
    /// pictures of whole branches: see `photograph`.
    pub thicker: usize,
}

/// Every living tree of these species, from saplings to giants. The last three Douglas-firs
/// have a folded top.
pub const SHARED: [Shared; 2] = [
    Shared {
        species: 0,
        models: &[0, 1, 2, 3, 4, 5, 6, 8, 9, 10],
        file: "douglas_firs",
        lab: "lab_twigs",
        thicker: 0,
    },
    Shared {
        species: 1,
        models: &[0, 1, 2, 3, 4],
        file: "western_hemlocks",
        lab: "western_hemlock",
        thicker: 1,
    },
];

/// How the branches are chosen that all models share.
#[derive(Clone, Copy, Debug)]
pub struct Choice {
    /// How many there are together. A GPU may only have 256 images on top of each other,
    /// and every branch needs two.
    kinds: usize,
    /// How much more those in reach of a player have to be like their own.
    in_reach: f32,
    /// Whether some must never be chosen, because their size or wood is too different. With
    /// many kinds, there is always a better one anyway.
    has_limits: bool,
}

pub const MANY: Choice = Choice {
    kinds: 128,
    in_reach: 1.0,
    has_limits: false,
};
/// Half the pictures. Only branches that players get close to need variety. For all others,
/// turning, size and place hide that they are the same.
pub const FEW: Choice = Choice {
    kinds: 64,
    in_reach: 3.0,
    has_limits: true,
};

/// Players get close to branches with an end at most this many metres above the ground.
const IN_REACH: f32 = 3.0;

/// And at most for every tree. Its mesh from afar has a material for every picture.
const KINDS_OF_ONE: usize = GROWN_BARK as usize / 2 - 1;

/// The pictures of twigs, in the order of `BranchedTrees::groups`.
const TWIGS: [Material; 3] = [Material::Twig, Material::OtherTwig, Material::RoughTwig];

/// Pixels along each side of the pictures of whole branches.
const BRANCH_SIDE: usize = 384;
/// They are drawn this many times as large first, so that thin needles get averaged.
const FINER: usize = 3;

/// How much leaves face where their card does. Must match `CARD_FACING` in
/// branches.wgsl, and `leaf_corner` in trees.rs.
const CARD_FACING: f32 = 0.8;
/// Around a piece of wood. Must match `WOOD_SIDES` in branches.wgsl.
const WOOD_SIDES: u32 = 6;

fn dot(a: Vector, b: Vector) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The directions of a branch: along it, up from it, and to its side.
fn axes([start, end]: [Vector; 2]) -> [Vector; 3] {
    let along = unit(add(end, start, -1.0));
    let side = unit(cross(along, [0.0, 1.0, 0.0]));
    [along, cross(side, along), side]
}

/// A direction on the tree, as the branch with these axes sees it.
fn on_branch(axes: [Vector; 3], v: Vector) -> Vector {
    axes.map(|axis| dot(axis, v))
}

/// The other way around.
fn on_tree([along, up, side]: [Vector; 3], v: Vector) -> Vector {
    std::array::from_fn(|axis| along[axis] * v[0] + up[axis] * v[1] + side[axis] * v[2])
}

/// The models with these numbers. With a tree from the `lab`, its branches are the twigs
/// of theirs.
pub fn share(
    kind: &species::Kind,
    models: &[usize],
    images: &[Image],
    barks: &[Image],
    lab: Option<&BranchedTrees>,
    choice: Choice,
    thicker: usize,
) -> BranchedTrees {
    let trees: Vec<&Tree> = models.iter().map(|number| &kind.trees[*number]).collect();
    let (rests, cuts): (Vec<_>, Vec<_>) = trees.iter().map(|tree| cut_apart(kind, tree)).unzip();
    let (chosen, mut which) = choose(&cuts, choice, KINDS_OF_ONE * models.len());
    let all: Vec<&Cut> = cuts.iter().flatten().collect();
    let mut kinds: Vec<Kind> = chosen.iter().map(|cut| local(all[*cut])).collect();
    let groups: Vec<Image> = if let Some(lab) = lab {
        lab.groups.clone()
    } else {
        let twigs = TWIGS.iter().map(|twig| images[*twig as usize].clone());
        twigs.collect()
    };
    let wood = living_wood(kind).map(|part| (f32::from(part) / 255.0).powi(2));
    let group_facing = lab.map_or(Vec::new(), |lab| lab.group_facing.clone());
    let looks = Look {
        groups: &groups,
        lying: &group_facing,
        bark: &images[Material::YoungBark as usize],
        wood,
    };
    let mut sprays = Vec::new();
    let mut spray_facing = Vec::new();
    let mut twigs = Vec::new();
    if let Some(lab) = lab {
        // Twigs of the same length are as thick on all trees of a species.
        let lab = lab_twigs(lab, trees[0], &looks);
        for (number, kind) in kinds.iter_mut().enumerate() {
            *kind = with_lab_twigs(kind, trees[0], &lab, number);
        }
        for twig in lab {
            sprays.push(twig.picture);
            spray_facing.push(twig.facing);
            twigs.push(Twig {
                small: twig.kind.small,
                groups: twig.kind.groups,
                wood: twig.kind.wood,
            });
        }
    }
    let mut branches = Vec::new();
    let mut facing = Vec::new();
    let whole: Vec<Kind> = kinds.iter().map(|kind| with_twigs(kind, &twigs)).collect();
    let tilts = chosen.iter().map(|cut| axes(all[*cut].ends)[0][1].asin());
    let tilted: Vec<_> = whole.iter().zip(tilts).collect();
    let seen = at_once(&tilted, |(kind, tilt)| {
        photograph(kind, *tilt, &looks, thicker)
    });
    for (kind, halves) in kinds.iter_mut().zip(seen) {
        for half in halves {
            for mut card in half.cards {
                card[3] = branches.len() as f32;
                kind.cards.push(card);
            }
            branches.push(half.color);
            facing.push(half.facing);
        }
    }
    let directions = directions();
    let both: Vec<_> = kinds.iter().zip(&whole).collect();
    let found = at_once(&both, |(kind, whole)| {
        lacks(whole, &kind.cards, &directions, &looks, &branches)
    });
    for (kind, lacks) in kinds.iter_mut().zip(found) {
        kind.lacks = lacks;
    }
    let mut shared = BranchedTrees {
        trees: Vec::new(),
        change: BranchChange {
            // About where a tree is as tall as its picture.
            picture: 25.0,
            picture_heights: 3.6,
            ..lab.map_or(OWN_CHANGE, |lab| BranchChange {
                sprays: LAB_SPRAYS,
                ..lab.change
            })
        },
        kinds,
        twigs,
        looks: Looks {
            uneven: lab.map_or(0.0, |lab| lab.looks.uneven),
            groups: [1.0; 2],
            branches: [1.0; 2],
            wood,
            withered: BROWN.map(|part| part / 255.0),
            reach: lab.map_or(vec![[0.5; 2]], |lab| lab.looks.reach.clone()),
            bark: YOUNG_BARK,
            first_small: 0,
        },
        other_looks: Vec::new(),
        directions,
        small: lab.map_or(vec![vec![[0; 4]; 64]; 4], |lab| lab.small.clone()),
        small_side: lab.map_or(8, |lab| lab.small_side),
        groups,
        group_side: lab.map_or(SIDE, |lab| lab.group_side),
        spray_side: if sprays.is_empty() { 8 } else { SPRAY_SIDE },
        sprays,
        branches,
        branch_side: BRANCH_SIDE,
        facing,
        group_facing,
        spray_facing,
    };
    // Pictures of moss and lichen come after those of twigs.
    let first_tuft = shared.sprays.len();
    if lab.is_some() {
        shared.sprays.extend(epiphytes::pictures());
    }
    for ((tree, rest), cuts) in trees.iter().zip(rests).zip(&cuts) {
        let rest_which = which.split_off(cuts.len());
        let places: Vec<_> = (cuts.iter().zip(which))
            .map(|(cut, kind)| place_of(cut, kind, &shared.kinds[kind], tree))
            .collect();
        which = rest_which;
        let tufts = if lab.is_some() {
            let mut limbs = epiphytes::dead(kind, tree);
            limbs.extend((cuts.iter().zip(&places)).map(|(cut, place)| {
                let wood = limb_of(place, &shared.kinds[place.kind]);
                epiphytes::living(tree, cut, wood, part(&place.at, 0))
            }));
            epiphytes::grow(tree, &limbs, first_tuft)
        } else {
            Vec::new()
        };
        shared.trees.push(BranchedTree {
            height: tree.height,
            radius: tree.reach,
            trunk: Vec::new(),
            model: Some(rest),
            places,
            tufts,
            far: render::Pictures {
                colors: Default::default(),
                normals: Default::default(),
            },
        });
    }
    let far = seen_as_groups(&shared, &trees, [images, barks], true);
    for (tree, far) in shared.trees.iter_mut().zip(far) {
        (tree.height, tree.radius, tree.far) = far;
    }
    shared
}

/// The size of every tree and its pictures from all around, made of the groups on its twigs.
fn seen_as_groups(
    shared: &BranchedTrees,
    trees: &[&Tree],
    [images, barks]: [&[Image]; 2],
    has_trunk: bool,
) -> Vec<(f32, f32, Pictures)> {
    let (images, side, first_sheet) = of_groups(shared, images);
    let materials = Materials {
        images: &images,
        side,
        barks,
        bark_size: bark::SIZE,
        small_cards: 0,
        bumpy: 0,
    };
    let numbers: Vec<usize> = (0..trees.len()).collect();
    at_once(&numbers, |number| {
        let level = Level::Groups {
            first_sheet,
            has_trunk,
        };
        let mesh = whole_tree(shared, *number, level, trees[*number]);
        let (height, radius) = if has_trunk {
            let corners = || mesh.vertices.iter().map(|vertex| vertex.position);
            (
                corners().map(|[_, y, _]| y).fold(0.0, f32::max),
                corners().map(|[x, _, z]| x.hypot(z)).fold(0.0, f32::max),
            )
        } else {
            // To compare it with other pictures of the same tree.
            (shared.trees[*number].height, shared.trees[*number].radius)
        };
        (height, radius, pictures(&mesh, &materials, height, radius))
    })
}

/// Does the same with all of these at the same time, because each takes a while.
fn at_once<In: Sync, Out: Send>(all: &[In], one: impl Fn(&In) -> Out + Sync) -> Vec<Out> {
    let workers = std::thread::available_parallelism().map_or(4, usize::from);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut done: Vec<(usize, Out)> = std::thread::scope(|scope| {
        let work = || {
            let mut mine = Vec::new();
            loop {
                let number = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(input) = all.get(number) else {
                    return mine;
                };
                mine.push((number, one(input)));
            }
        };
        let tasks: Vec<_> = (0..workers).map(|_| scope.spawn(work)).collect();
        let done = tasks.into_iter().map(|task| task.join());
        done.flat_map(|mine| mine.expect("a branch can't be drawn"))
            .collect()
    });
    done.sort_by_key(|(number, _)| *number);
    done.into_iter().map(|(_, out)| out).collect()
}

/// A branch of this kind instead of the one that was cut.
fn place_of(cut: &Cut, number: usize, kind: &Kind, tree: &Tree) -> Place {
    let [along, _, side] = axes(cut.ends);
    let [start, end] = cut.ends;
    let size = length(add(end, start, -1.0)) / kind.tip[3];
    let (ends, along, side) = if cut.hanging {
        let ends = [start, end].map(|end| tree.folded_place(end));
        (ends, tree.turned_over(along), tree.turned_over(side))
    } else {
        ([start, end], along, side)
    };
    let with = |[x, y, z]: Vector, last| [x, y, z, last];
    Place {
        kind: number,
        at: with(ends[0], size),
        along: with(along, tree.open_sky(ends[0])),
        side: with(side, tree.open_sky(ends[1])),
        brown: cut.brown,
    }
}

/// The middle and radius of a limb's own wood, without that of its twigs, on the tree.
fn limb_of(place: &Place, kind: &Kind) -> Vec<(Vector, f32)> {
    let [along, side] = [place.along, place.side].map(|row| part(&row, 0));
    let axes = [along, cross(side, along), side];
    let size = place.at[3];
    let at = |row: &[f32]| add(part(&place.at, 0), on_tree(axes, part(row, 0)), size);
    let mut wood: Vec<(Vector, f32)> = Vec::new();
    let mut end = None;
    for piece in &kind.wood {
        // Its pieces come first, and each begins where the last one ended.
        if end.is_some_and(|end| end != part(piece, 0)) {
            break;
        }
        if wood.is_empty() {
            wood.push((at(piece), piece[3] * size));
        }
        wood.push((at(&piece[4..]), piece[7] * size));
        end = Some(part(piece, 4));
    }
    wood
}

/// When the branches of a tree with its own twigs change.
const OWN_CHANGE: BranchChange = BranchChange {
    // Nothing is closer than groups.
    small: [0.0, 1e-3],
    sprays: [0.0; 2],
    groups: [1.5, 15.0],
    crowded: render::ANYWHERE,
    pixels: 600.0,
    fade: 0.16,
    picture: 0.0,
    picture_heights: 0.0,
};

/// Between these distances in metres, groups from the lab change to sprays.
const LAB_SPRAYS: [f32; 2] = [1.2, 2.0];
/// Pixels along each side of the pictures of sprays.
const SPRAY_SIDE: usize = 512;

/// A branch from the lab that is a twig here, and a flat picture of all of it.
struct LabTwig {
    kind: Kind,
    picture: Image,
    facing: Image,
    /// Where the picture is: like `Kind::groups`.
    card: [f32; 16],
}

/// All branches of a tree from the lab, photographed from straight above. In the lab they
/// are limbs with thick wood. Here it is as thick as that of a twig of `tree`.
fn lab_twigs(lab: &BranchedTrees, tree: &Tree, look: &Look) -> Vec<LabTwig> {
    // The top of a trunk is a kind without wood, and grows upright.
    let kinds = lab.kinds.iter().filter(|kind| !kind.wood.is_empty());
    let kinds: Vec<_> = kinds.map(|kind| as_twig(kind, tree)).enumerate().collect();
    at_once(&kinds, |(number, kind)| {
        photograph_flat(kind.clone(), *number, look)
    })
}

fn as_twig(kind: &Kind, tree: &Tree) -> Kind {
    let mut kind = kind.clone();
    let long = kind.tip[0];
    let twig = tree.twig(long);
    for piece in &mut kind.wood {
        for at in [0, 4] {
            piece[at + 3] = piece[at + 3].min(twig.radius(piece[at] / long));
        }
    }
    kind
}

/// The radius of a limb where it is this far along x.
fn limb_radius(limb: &[[f32; 8]], x: f32) -> f32 {
    let piece = limb.iter().find(|piece| x <= piece[4]).or(limb.last());
    piece.map_or(f32::MAX, |piece| {
        let part = (x - piece[0]) / (piece[4] - piece[0]).max(1e-6);
        piece[3] + (piece[7] - piece[3]) * part.clamp(0.0, 1.0)
    })
}

fn photograph_flat(kind: Kind, number: usize, look: &Look) -> LabTwig {
    let triangles = close_up(&kind, look);
    let [low, high] = solid_ends(&triangles, 8, |_| true, |place| [place[2], place[0]]);
    // Through the middle of its needles.
    let middle = |row: &[f32; 16]| {
        let [from, along, across] = [0, 4, 8].map(|at| part(row, at));
        let area = length(along) * length(across);
        [(from[1] + (along[1] + across[1]) / 2.0) * area, area]
    };
    let sum = (kind.groups.iter().map(middle)).fold([0.0, 1e-9], |a, b| [a[0] + b[0], a[1] + b[1]]);
    let fine = SPRAY_SIDE * FINER;
    let on_picture = |place: Vector| {
        let at = [place[2], place[0]];
        let [u, v] = [0, 1].map(|axis| (at[axis] - low[axis]) / (high[axis] - low[axis]));
        [u * fine as f32, v * fine as f32, place[1]]
    };
    let seen = seen_by(&triangles, [fine; 2], on_picture, |_| true);
    let metres = [0, 1].map(|axis| high[axis] - low[axis]);
    let mut card = [0.0; 16];
    card[..4].copy_from_slice(&[low[1], sum[0] / sum[1], low[0], number as f32]);
    card[4] = high[1] - low[1];
    card[10] = high[0] - low[0];
    card[13] = 1.0;
    card[15] = 1.0;
    LabTwig {
        kind,
        picture: colors(&averages(&seen, fine, FINER, Pixel::color), SPRAY_SIDE),
        facing: how_it_lies(&seen, fine, metres),
        card,
    }
}

/// How everything on a picture lies, half as large as its colours.
fn how_it_lies(seen: &[Option<Pixel>], fine: usize, metres: [f32; 2]) -> Image {
    let averages = averages(seen, fine, FINER * 2, Pixel::lying);
    lying(&averages, fine / FINER / 2, metres)
}

/// Averages as a picture for the game: the square root of the colour.
fn colors(averages: &[(Seen, f32)], side: usize) -> Image {
    let byte = |part: f32| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
    (fill_holes(averages, side).iter().zip(averages))
        .map(|([color, _], (_, cover))| {
            let [r, g, b] = color.map(|part| byte(part.sqrt()));
            [r, g, b, byte(*cover)]
        })
        .collect()
}

/// The lowest and highest places on a picture where there is something, with some room.
/// It looks at `steps` places along each side of the triangles, because twigs don't fill
/// their cards.
fn solid_ends(
    triangles: &[Triangle],
    steps: usize,
    inside: impl Fn(Vector) -> bool,
    place_on: impl Fn(Vector) -> [f32; 2],
) -> [[f32; 2]; 2] {
    let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
    for triangle in triangles {
        for number in 0..steps * steps {
            let a = (number % steps) as f32 / (steps - 1) as f32;
            let b = (number / steps) as f32 / (steps - 1) as f32;
            if a + b > 1.0 {
                continue;
            }
            let weights = [1.0 - a - b, a, b];
            let corners = &triangle.corners;
            let uv = blend(corners.map(|corner| corner.uv), weights);
            let place = blend(corners.map(|corner| corner.place), weights);
            if !inside(place) || pixel(triangle.image, uv)[3] < 128 {
                continue;
            }
            for (axis, at) in place_on(place).into_iter().enumerate() {
                low[axis] = low[axis].min(at);
                high[axis] = high[axis].max(at);
            }
        }
    }
    if low[0] > high[0] {
        return [[0.0; 2], [0.01; 2]];
    }
    let room = [0, 1].map(|axis| (high[axis] - low[axis]) * 0.02 + 0.005);
    [
        [0, 1].map(|axis| low[axis] - room[axis]),
        [0, 1].map(|axis| high[axis] + room[axis]),
    ]
}

/// A twig from the lab may get this much longer than it is, with larger needles.
const MOST_STRETCH: f32 = 1.25;

/// A twig on a longer one: how far out it begins and where to, along the longer one and
/// to its side, all as parts of its length.
type SideTwig = [[f32; 2]; 2];

/// The lab has no twigs as long as those of old trees. Those are branches of their own,
/// with shorter twigs to both sides in turn, and one at the tip. `longest` is the longest
/// of the lab, as a part of the whole.
fn side_twigs(longest: f32) -> Vec<SideTwig> {
    if longest * MOST_STRETCH >= 1.0 {
        return vec![[[0.0; 2], [1.0, 0.0]]];
    }
    let longest = longest * MOST_STRETCH;
    let tip = 1.0 - longest.min(0.45);
    let mut twigs = vec![[[tip, 0.0], [1.0, 0.0]]];
    let (sin, cos) = 0.85f32.sin_cos();
    let (mut at, mut side) = (0.1f32, 1.0);
    while at < 0.8 {
        // As wide together as a twig of the lab is for its length: about 0.65.
        let long = (0.42 * ((1.0 - at) / 0.65).min(1.0)).min(longest);
        twigs.push([[at, 0.0], [at + long * cos, long * sin * side]]);
        // They touch those on their own side.
        at += (long * 0.4).max(0.04);
        side = -side;
    }
    twigs
}

/// Lays branches from the lab where each twig card of a kind is. Together they get as long
/// as the card, and the lab has them in many lengths, so that needles hardly change their
/// size.
fn with_lab_twigs(kind: &Kind, tree: &Tree, twigs: &[LabTwig], number: usize) -> Kind {
    let mut result = Kind {
        groups: Vec::new(),
        ..kind.clone()
    };
    let longest = twigs
        .iter()
        .map(|twig| twig.kind.tip[0])
        .fold(0.0, f32::max);
    for (index, row) in kind.groups.iter().enumerate() {
        let [corner, along, across, face] = [0, 4, 8, 12].map(|at| part(row, at));
        let from = add(corner, across, 0.5);
        let long = length(along);
        // Needles are on top.
        let up = if face[1] < 0.0 {
            face.map(|part| -part)
        } else {
            face
        };
        let along = unit(along);
        let axes = [along, up, unit(cross(along, up))];
        let on_card = |[x, z]: [f32; 2]| add(from, on_tree(axes, [x * long, 0.0, z * long]), 1.0);
        // No twig is thicker than what it grows from.
        let most = limb_radius(&kind.wood, from[0]);
        let parts = side_twigs(longest / long);
        let stem = tree.twig(long);
        let stem_radius = |at: f32| stem.radius(at).min(most);
        if parts.len() > 1 {
            let ends: Vec<_> = (0..=4).map(|end| end as f32 / 4.0).collect();
            for ends in ends.windows(2) {
                let [[a, b, c], [d, e, f]] = [ends[0], ends[1]].map(|x| on_card([x, 0.0]));
                let thick = [ends[0], ends[1]].map(stem_radius);
                result.wood.push([a, b, c, thick[0], d, e, f, thick[1]]);
            }
        }
        for (part, ends) in parts.iter().enumerate() {
            let place = ends.map(on_card);
            let along = add(place[1], place[0], -1.0);
            let long = length(along);
            let stretch = |twig: &LabTwig| (long / twig.kind.tip[0]).ln().abs();
            let best = twigs.iter().map(&stretch).fold(f32::MAX, f32::min);
            // There are several of each length.
            let alike: Vec<_> = (0..twigs.len())
                .filter(|twig| stretch(&twigs[*twig]) < best + 0.02)
                .collect();
            let Some(twig) = alike.get((number + index + part) % alike.len().max(1)) else {
                continue;
            };
            let with = |[x, y, z]: Vector, last| [x, y, z, last];
            let along = unit(along);
            let place = TwigPlace {
                twig: *twig,
                at: with(place[0], long / twigs[*twig].kind.tip[0]),
                along: with(along, row[15]),
                side: with(unit(cross(along, up)), stem_radius(ends[0][0]).min(most)),
            };
            result.sprays.push(on_place(&place, &twigs[*twig].card));
            result.twigs.push(place);
        }
    }
    result
}

/// A card of a twig as one of the branch. The renderer does the same: see `card_corner` in
/// branches.wgsl.
fn on_place(place: &TwigPlace, card: &[f32; 16]) -> [f32; 16] {
    let [along, side] = [place.along, place.side].map(|row| part(&row, 0));
    let turn = |v: Vector| on_tree([along, cross(side, along), side], v);
    let size = place.at[3];
    let mut new = *card;
    let start = add(part(&place.at, 0), turn(part(card, 0)), size);
    new[..3].copy_from_slice(&start);
    for at in [4, 8] {
        new[at..at + 3].copy_from_slice(&turn(part(card, at)).map(|part| part * size));
    }
    new[12..15].copy_from_slice(&turn(part(card, 12)));
    new[15] *= place.along[3];
    new
}

/// A kind of branch that has all of its twigs itself, to draw it here.
fn with_twigs(kind: &Kind, twigs: &[Twig]) -> Kind {
    let mut result = kind.clone();
    for place in &kind.twigs {
        let twig = &twigs[place.twig];
        let cards = twig.groups.iter().map(|card| on_place(place, card));
        result.groups.extend(cards);
        let [along, side] = [place.along, place.side].map(|row| part(&row, 0));
        let axes = [along, cross(side, along), side];
        let at = |v: Vector| add(part(&place.at, 0), on_tree(axes, v), place.at[3]);
        result.wood.extend(twig.wood.iter().map(|piece| {
            let [[a, b, c], [d, e, f]] = [0, 4].map(|end| at(part(piece, end)));
            let thick = [3, 7].map(|end| (piece[end] * place.at[3]).min(place.side[3]));
            [a, b, c, thick[0], d, e, f, thick[1]]
        }));
    }
    result
}

/// Pictures of groups next to each other along each side of a sheet.
const ACROSS: usize = 8;

/// The materials for `Level::Groups`, how wide those are, and which is the first with
/// pictures from the lab. There are too many of those for a material each.
fn of_groups(shared: &BranchedTrees, images: &[Image]) -> (Vec<Image>, usize, Option<usize>) {
    if shared.groups.len() == TWIGS.len() {
        return (images.to_vec(), SIDE, None);
    }
    let side = shared.group_side * ACROSS;
    let times = side / SIDE;
    assert_eq!(SIDE * times, side);
    let larger = |image: &Image| {
        let pixel = |at: usize| image[at / side / times * SIDE + at % side / times];
        (0..side * side).map(pixel).collect::<Image>()
    };
    let sheet = |pictures: &[Image]| {
        let pixel = |at: usize| {
            let [x, y] = [at % side, at / side];
            let picture = pictures.get(y / shared.group_side * ACROSS + x / shared.group_side);
            let within = y % shared.group_side * shared.group_side + x % shared.group_side;
            picture.map_or([0; 4], |picture| picture[within])
        };
        (0..side * side).map(pixel).collect::<Image>()
    };
    let mut all: Vec<Image> = images.iter().map(larger).collect();
    all.extend(shared.groups.chunks(ACROSS * ACROSS).map(sheet));
    (all, side, Some(images.len()))
}

/// Where in the materials a picture of a group is, for some places on it.
fn in_sheet(first: usize, picture: usize, uvs: [[f32; 2]; 4]) -> (u8, [[f32; 2]; 4]) {
    let cell = picture % (ACROSS * ACROSS);
    let cell = [cell % ACROSS, cell / ACROSS];
    let inside = |axis: usize, at: f32| {
        // Not the first pixel of the next one.
        (cell[axis] as f32 + at.clamp(1e-3, 0.999)) / ACROSS as f32
    };
    let uvs = uvs.map(|[u, v]| [inside(0, u), inside(1, v)]);
    ((first + picture / (ACROSS * ACROSS)) as u8, uvs)
}

/// How much of every square of 8 x 8 pixels a picture of a tree covers.
fn cover(pictures: &Pictures, row: usize, side: usize) -> [u32; 16 * 32] {
    let mut cover = [0; 16 * 32];
    for (index, covered) in pictures.outline_from(row, side).enumerate() {
        cover[index / 128 / 8 * 16 + index % 128 / 8] += u32::from(covered);
    }
    cover
}

/// How much more one covers than the other, and which part is in the same place.
fn compare(one: &[u32], other: &[u32]) -> [f32; 2] {
    let [a, b] = [one, other].map(|cover| cover.iter().sum::<u32>() as f32);
    let shared: u32 = one.iter().zip(other).map(|(a, b)| a.min(b)).sum();
    [b / a, shared as f32 / a.max(b)]
}

/// The smallest and largest of `compare`, from all directions.
fn compare_all(one: &Pictures, other: &Pictures) -> [[f32; 2]; 2] {
    let views = (0..ROWS).flat_map(|row| (0..SIDES).map(move |side| (row, side)));
    let mut ends = [[f32::MAX, f32::MIN]; 2];
    for (row, side) in views {
        let found = compare(&cover(one, row, side), &cover(other, row, side));
        for (ends, found) in ends.iter_mut().zip(found) {
            *ends = [ends[0].min(found), ends[1].max(found)];
        }
    }
    ends
}

/// The pictures of whole branches that one tree needs. All together there are more than a
/// mesh can have materials.
fn pictures_of(shared: &BranchedTrees, number: usize) -> Vec<usize> {
    let kinds: BTreeSet<_> = (shared.trees[number].places.iter())
        .map(|place| place.kind)
        .collect();
    let cards = kinds.iter().flat_map(|kind| &shared.kinds[*kind].cards);
    let used: BTreeSet<_> = cards.map(|card| card[3] as usize).collect();
    let used: Vec<_> = used.into_iter().collect();
    assert!(used.len() < usize::from(GROWN_BARK), "too many pictures");
    used
}

/// One of the trees seen from far away, when all its branches are whole. Without a trunk.
fn whole_pictures(shared: &BranchedTrees, number: usize, tree: &Tree) -> Pictures {
    let mesh = whole_tree(shared, number, Level::Whole, tree);
    let used = pictures_of(shared, number);
    let images: Vec<Image> = used.iter().map(|at| shared.branches[*at].clone()).collect();
    let materials = Materials {
        images: &images,
        side: BRANCH_SIDE,
        barks: &[],
        bark_size: bark::SIZE,
        small_cards: 0,
        bumpy: 0,
    };
    let one = &shared.trees[number];
    pictures(&mesh, &materials, one.height, one.radius)
}

/// What a file has in it, for people.
pub fn describe(
    name: &str,
    shared: &BranchedTrees,
    kind: &species::Kind,
    models: &[usize],
    images: &[Image],
) {
    let small: usize = shared.twigs.iter().map(|twig| twig.small.len()).sum();
    println!(
        "{name}: {} kinds of branches with {} twigs, of {} kinds with {small} small cards",
        shared.kinds.len(),
        shared
            .kinds
            .iter()
            .map(|kind| kind.twigs.len())
            .sum::<usize>(),
        shared.twigs.len(),
    );
    let trees: Vec<&Tree> = models.iter().map(|number| &kind.trees[*number]).collect();
    let bare = seen_as_groups(shared, &trees, [images, &[]], false);
    let numbers: Vec<usize> = (0..shared.trees.len()).collect();
    let lines = at_once(&numbers, |number| {
        let tree = &shared.trees[*number];
        let count = |part: &dyn Fn(&Kind) -> usize| {
            let all = tree
                .places
                .iter()
                .map(|place| part(&shared.kinds[place.kind]));
            all.sum::<usize>()
        };
        let groups = count(&|kind| with_twigs(kind, &shared.twigs).groups.len());
        let twigs = count(&|kind| kind.sprays.len().max(kind.groups.len()));
        let wood = count(&|kind| kind.wood.len()) * WOOD_SIDES as usize * 2;
        let model = tree.model.as_ref().map_or(0, |mesh| mesh.indices.len() / 3);
        let tufts = [false, true].map(|height| {
            let of_kind = || (tree.tufts.iter()).filter(move |tuft| tuft.needs_height == height);
            [0.1, 0.4, 1.0].map(|place| of_kind().filter(|tuft| tuft.from <= place).count())
        });
        let seen = whole_pictures(shared, *number, trees[*number]);
        let [size, same] = compare_all(&bare[*number].2, &seen);
        format!(
            "  {:.1} m tall, {} branches, {twigs} twigs, {groups} groups. Triangles: about {} \
             with pictures of twigs, {} as whole branches, {model} of those the trunk. Whole \
             branches cover {size:.2?} times as much as groups, {same:.2?} in the same place. \
             Tufts of moss and leafy lichen in a dry, a typical and a very wet place, and of \
             hanging lichen in a low, a middle and a high one: {tufts:?}",
            tree.height,
            tree.places.len(),
            twigs * 3 + wood + model,
            count(&|kind| kind.cards.len()) * 2 + model,
        )
    });
    println!("{}", lines.join("\n"));
}

/// No branch is made this many times as large or small for a place.
const MOST_RESIZED: f32 = 2.0;

/// How much it matters which way a branch is bent.
const BENDS: f32 = 4.0;

/// How far the wood is from a straight line, up and aside, a third and two thirds along:
/// as a part of its length.
fn bends(cut: &Cut) -> [[f32; 2]; 2] {
    let axes = axes(cut.ends);
    let long = length(add(cut.ends[1], cut.ends[0], -1.0));
    let last = cut.wood.len().saturating_sub(1) as f32;
    [1.0 / 3.0, 2.0 / 3.0].map(|part| {
        let at = part * last;
        let [from, to] = [at.floor(), at.ceil()].map(|at| {
            let place = cut.wood.get(at as usize).map_or(cut.ends[0], |end| end.0);
            on_branch(axes, add(place, cut.ends[0], -1.0))
        });
        [1, 2].map(|axis| (from[axis] + (to[axis] - from[axis]) * at.fract()) / long)
    })
}

/// How badly one branch would do in the place of another.
fn difference(wanted: &Cut, other: &Cut, has_limits: bool) -> f32 {
    let measure = |cut: &Cut| {
        let long = length(add(cut.ends[1], cut.ends[0], -1.0));
        let [along, _, _] = axes(cut.ends);
        // How far twigs reach, and how much there is of them, for a branch of this length.
        let twig = |card: &crate::trees::CutCard| length(card.along);
        let size = cut.cards.iter().map(twig).fold(0.0, f32::max) / long;
        let area = cut.cards.iter().map(|card| twig(card).powi(2)).sum::<f32>();
        let area = area.sqrt() / long;
        // How thick its wood is, for a branch of this length.
        let thick = cut.wood.first().map_or(0.0, |end| end.1) / long;
        (long, along[1].asin(), size, area, thick)
    };
    let (long, rise, twig, area, thick) = measure(wanted);
    let (other_long, other_rise, other_twig, other_area, other_thick) = measure(other);
    let bends = bends(wanted)
        .into_iter()
        .flatten()
        .zip(bends(other).into_iter().flatten());
    let square = |v: f32| v * v;
    // Mostly the size: twigs of a branch that is made much smaller are too small.
    let times = (long / other_long).ln().abs();
    let much = square(times) * 2.0
        // Never one that has to be made nearly twice as large or small.
        + square((times - 0.45).max(0.0)) * 60.0
        + square(rise - other_rise) * 2.0
        + square(twig - other_twig) * 2.0
        + square(area - other_area)
        // Crooked ones have their twigs elsewhere.
        + bends.map(|(a, b)| square(a - b)).sum::<f32>() * BENDS
        // Limbs of different ages must not swap their wood.
        + square((thick - other_thick) / 0.0035);
    let bare = if wanted.leafy == other.leafy {
        0.0
    } else {
        1000.0
    };
    let limits = if has_limits {
        // In millimetres, for wood that is more than 3.5 mm too thick or thin.
        let wood = ((thick - other_thick).abs() * long * 1000.0 - 3.5).max(0.0);
        square((times - 0.35).max(0.0)) * 300.0 + square(wood) * 5.0
    } else {
        0.0
    };
    // It matters more where there is more to see. Short branches at the top have long
    // twigs, and everyone sees them against the sky.
    (much + bare + limits) * square(long * (1.0 + twig))
}

fn is_in_reach(cut: &Cut) -> bool {
    !cut.hanging && cut.ends[0][1].min(cut.ends[1][1]) < IN_REACH
}

/// Picks the branches that do best in the places of all trees, `most` at most, and says which
/// of those belongs into every place. All are numbered as if the trees followed each other.
fn choose(trees: &[Vec<Cut>], choice: Choice, most: usize) -> (Vec<usize>, Vec<usize>) {
    let cuts: Vec<&Cut> = trees.iter().flatten().collect();
    // The branches of a sapling are as important for it as those of a giant are for that,
    // and a little more: they are at eye level.
    let weights: Vec<f32> = (trees.iter())
        .flat_map(|cuts| {
            let long = |cut: &Cut| length(add(cut.ends[1], cut.ends[0], -1.0)).powi(2);
            let all: f32 = cuts.iter().map(long).sum();
            let highest = |cut: &Cut| cut.ends[0][1];
            let top = cuts.iter().map(highest).fold(1.0, f32::max);
            let every = (1.0 + 8.0 / top) / all;
            let weight = |cut: &Cut| {
                if is_in_reach(cut) {
                    every * choice.in_reach
                } else {
                    every
                }
            };
            cuts.iter().map(weight).collect::<Vec<_>>()
        })
        .collect();
    let mut costs: Vec<Vec<f32>> = at_once(&cuts, |other| {
        (cuts.iter().zip(&weights))
            .map(|(wanted, weight)| difference(wanted, other, choice.has_limits) * weight)
            .collect()
    });
    let most = most.min(choice.kinds).min(cuts.len());
    let mut chosen: Vec<usize> = Vec::new();
    // One after the other, always the one that helps most.
    while chosen.len() < most {
        chosen.push(best_with(&chosen, &costs));
    }
    // Earlier ones were chosen without knowing the later ones.
    choose_again(&mut chosen, &costs);
    let mut which = best_of(&chosen, &costs);
    // A short bare branch hardly matters, so there may be none of about its size.
    let fits = |place: usize, other: usize| {
        let [a, b] = [place, other].map(|cut| {
            let [start, end] = cuts[cut].ends;
            length(add(end, start, -1.0))
        });
        a.max(b) < a.min(b) * MOST_RESIZED
    };
    if (which.iter().enumerate()).any(|(place, kind)| !fits(place, chosen[*kind])) {
        for (other, costs) in costs.iter_mut().enumerate() {
            for (place, cost) in costs.iter_mut().enumerate() {
                if !fits(place, other) {
                    *cost += 1000.0;
                }
            }
        }
        choose_again(&mut chosen, &costs);
        which = best_of(&chosen, &costs);
    }
    (chosen, which)
}

/// Replaces each of these branches with the one that helps the others most.
fn choose_again(chosen: &mut Vec<usize>, costs: &[Vec<f32>]) {
    for number in 0..chosen.len() {
        chosen.remove(number);
        chosen.insert(number, best_with(chosen, costs));
    }
}

/// Which of the chosen branches does best in every place.
fn best_of(chosen: &[usize], costs: &[Vec<f32>]) -> Vec<usize> {
    let best = |place: usize| {
        let cost = |number: &usize| costs[chosen[*number]][place];
        let best = (0..chosen.len()).min_by(|a, b| cost(a).total_cmp(&cost(b)));
        best.unwrap_or(0)
    };
    (0..costs.len()).map(best).collect()
}

/// The branch that helps most together with those. `costs` has a list for every branch, of
/// what it costs in every place.
fn best_with(chosen: &[usize], costs: &[Vec<f32>]) -> usize {
    let mut least = vec![f32::MAX; costs.len()];
    for branch in chosen {
        for (least, cost) in least.iter_mut().zip(&costs[*branch]) {
            *least = least.min(*cost);
        }
    }
    let total = |branch: &usize| -> f32 {
        (least.iter().zip(&costs[*branch]))
            .map(|(least, cost)| least.min(*cost))
            .sum()
    };
    (0..costs.len())
        .map(|branch| (total(&branch), branch))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(0, |(_, branch)| branch)
}

/// A branch as it is in the file: along x from the origin. Without whole cards.
fn local(cut: &Cut) -> Kind {
    let axes = axes(cut.ends);
    let place = |place: Vector| on_branch(axes, add(place, cut.ends[0], -1.0));
    let groups = cut.cards.iter().map(|card| {
        let [x, y, z] = place(add(card.from, card.across, -0.5));
        let picture = TWIGS.iter().position(|twig| *twig == card.material);
        let [along, across, face] =
            [card.along, card.across, card.face].map(|v| on_branch(axes, v));
        let bright = (f32::from(card.shade) / 255.0).powi(2);
        let mut row = [0.0; 16];
        row[..4].copy_from_slice(&[x, y, z, picture.unwrap_or(0) as f32]);
        row[4..7].copy_from_slice(&along);
        row[8..11].copy_from_slice(&across);
        row[12..15].copy_from_slice(&face);
        row[15] = bright;
        row
    });
    let wood = cut.wood.windows(2).map(|ends| {
        let [[a, b, c], [d, e, f]] = [ends[0].0, ends[1].0].map(place);
        [a, b, c, ends[0].1, d, e, f, ends[1].1]
    });
    Kind {
        species: 0,
        tip: {
            let long = length(add(cut.ends[1], cut.ends[0], -1.0));
            [long, 0.0, 0.0, long]
        },
        lacks: vec![0.0; DIRECTIONS],
        small: Vec::new(),
        groups: groups.collect(),
        sprays: Vec::new(),
        twigs: Vec::new(),
        wood: wood.collect(),
        cards: Vec::new(),
    }
}

/// What is needed to draw a branch.
struct Look<'a> {
    groups: &'a [Image],
    /// How everything on groups lies. Empty for twigs that aren't from the lab.
    lying: &'a [Image],
    bark: &'a Image,
    wood: [f32; 3],
}

/// A corner of a triangle on a branch.
#[derive(Clone, Copy)]
struct Corner {
    place: Vector,
    uv: [f32; 2],
    /// Which way it faces, without what the shader adds for the whole tree.
    normal: Vector,
}

/// Two triangles with a picture.
struct Triangle<'a> {
    corners: [Corner; 3],
    image: &'a Image,
    /// What to multiply its colour with.
    color: [f32; 3],
    /// How everything on the picture lies, and the directions of the twig it shows: along,
    /// up and to its side. Without it, the corners say which way they face.
    lying: Option<(&'a Image, [Vector; 3])>,
}

/// What is in a pixel.
#[derive(Clone, Copy)]
struct Pixel {
    color: Vector,
    normal: Vector,
    /// Metres above the picture.
    height: f32,
    /// How much of the sky it sees past what is on the same card, compared to all of that.
    sky: f32,
}

impl Pixel {
    fn color(&self) -> Seen {
        [self.color, [0.0; 3]]
    }

    /// As `lying` wants it.
    fn lying(&self) -> Seen {
        [self.normal, [self.height, self.sky, 0.0]]
    }
}

/// The four corners of a card, like `corner_of` in branches.wgsl.
fn quad(corners: [Corner; 4]) -> [[Corner; 3]; 2] {
    [[0, 1, 2], [1, 3, 2]].map(|three| three.map(|corner| corners[corner]))
}

fn part(row: &[f32], from: usize) -> Vector {
    [row[from], row[from + 1], row[from + 2]]
}

/// The corners of a card, given where it begins, along it and across it.
fn card(row: &[f32], normal: Vector) -> [Corner; 4] {
    let [from, along, across] = [0, 4, 8].map(|at| part(row, at));
    [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]].map(|uv| Corner {
        place: add(add(from, across, uv[0]), along, uv[1]),
        uv,
        normal,
    })
}

/// The same for one of `Kind::cards`, which can show only a part of its picture.
fn whole_card(row: &[f32; 12]) -> [Corner; 4] {
    card(row, [0.0; 3]).map(|corner| Corner {
        uv: [corner.uv[0], row[7] + (row[11] - row[7]) * corner.uv[1]],
        ..corner
    })
}

/// The twigs and wood of a branch.
fn close_up<'a>(kind: &Kind, look: &Look<'a>) -> Vec<Triangle<'a>> {
    let mut triangles = Vec::new();
    for row in &kind.groups {
        let normal = part(row, 12).map(|part| part * CARD_FACING);
        let (along, up) = (unit(part(row, 4)), part(row, 12));
        let axes = [along, up, unit(cross(along, up))];
        let lying = look.lying.get(row[3] as usize).map(|image| (image, axes));
        for corners in quad(card(row, normal)) {
            triangles.push(Triangle {
                corners,
                image: &look.groups[row[3] as usize],
                color: [row[15]; 3],
                lying,
            });
        }
    }
    for piece in &kind.wood {
        let ends = [part(piece, 0), part(piece, 4)];
        let along = unit(add(ends[1], ends[0], -1.0));
        let right = unit(cross(along, [0.0, 1.0, 0.0]));
        let up = cross(right, along);
        let corner = |side: u32, end: usize| {
            let around = side as f32 / WOOD_SIDES as f32;
            let (sin, cos) = (around * TAU).sin_cos();
            let normal = add(right.map(|part| part * cos), up, sin);
            let place = add(ends[end], normal, piece[end * 4 + 3]);
            Corner {
                place,
                uv: [(around - 0.5).abs(), (place[0] / 1.6).rem_euclid(1.0)],
                normal: normal.map(|part| part * 1.5),
            }
        };
        for side in 0..WOOD_SIDES {
            let corners = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(s, end)| corner(side + s, end));
            for corners in quad(corners) {
                triangles.push(Triangle {
                    corners,
                    image: look.bark,
                    color: look.wood,
                    lying: None,
                });
            }
        }
    }
    triangles
}

/// The colour of a picture at a place, and whether there is anything.
fn pixel(image: &Image, [u, v]: [f32; 2]) -> [u8; 4] {
    let side = image.len().isqrt();
    let at = |part: f32| ((part * side as f32) as usize).min(side - 1);
    image[at(v) * side + at(u)]
}

fn blend<const N: usize>(corners: [[f32; N]; 3], weights: [f32; 3]) -> [f32; N] {
    std::array::from_fn(|part| (0..3).map(|i| corners[i][part] * weights[i]).sum())
}

/// Draws triangles and says what is in front in every pixel. `place` turns a place into
/// one on the picture and a depth, where more is closer. Only what is `inside` is drawn.
fn seen_by(
    triangles: &[Triangle],
    size: [usize; 2],
    place: impl Fn(Vector) -> Vector,
    inside: impl Fn(Vector) -> bool,
) -> Vec<Option<Pixel>> {
    let mut nearest = vec![(f32::MIN, None); size[0] * size[1]];
    for triangle in triangles {
        let corners = &triangle.corners;
        let places = corners.map(|corner| place(corner.place));
        draw(size, places, |at, depth, weights| {
            if depth <= nearest[at].0 {
                return;
            }
            let uv = blend(corners.map(|corner| corner.uv), weights);
            let color = pixel(triangle.image, uv);
            if color[3] < 128 || !inside(blend(corners.map(|corner| corner.place), weights)) {
                return;
            }
            // Out of the square root, or averages get too dark.
            let lit = |part: usize| (f32::from(color[part]) / 255.0).powi(2) * triangle.color[part];
            let (normal, sky) = if let Some((image, axes)) = triangle.lying {
                let (way, sky) = direction(pixel(image, uv));
                (on_tree(axes, way).map(|part| part * CARD_FACING), sky)
            } else {
                (blend(corners.map(|corner| corner.normal), weights), 1.0)
            };
            let found = Pixel {
                color: [0, 1, 2].map(lit),
                normal,
                height: depth,
                sky,
            };
            nearest[at] = (depth, Some(found));
        });
    }
    nearest.into_iter().map(|(_, seen)| seen).collect()
}

/// One of the two pictures of a whole branch before its pixels get averaged.
struct Raw {
    seen: Vec<Option<Pixel>>,
    /// How many pixels there are along each side.
    fine: usize,
    /// How wide and how high the picture is.
    metres: [f32; 2],
    /// As in `Half`.
    cards: Vec<[f32; 12]>,
}

impl Raw {
    fn color(&self) -> Image {
        let averages = averages(&self.seen, self.fine, FINER, Pixel::color);
        colors(&averages, self.fine / FINER)
    }

    fn developed(self) -> Half {
        Half {
            color: self.color(),
            facing: how_it_lies(&self.seen, self.fine, self.metres),
            cards: self.cards,
        }
    }
}

/// One of the two pictures of a whole branch.
struct Half {
    color: Image,
    facing: Image,
    /// Like `Kind::cards`, without the number of its picture. One, or two if it has a knee.
    cards: Vec<[f32; 12]>,
}

/// A place through the twigs on one side of a limb. Its ridge begins where the limb does.
/// A long limb isn't straight, so the ridge has a knee halfway, and is flat before and
/// after it.
#[derive(Clone, Copy)]
struct Roof {
    /// How fast the ridge rises along x, before and after the knee.
    rise: [f32; 2],
    /// How fast it goes to the side.
    aside: [f32; 2],
    /// How far out the knee is, if there is one.
    knee: Option<f32>,
    /// How fast the roof falls away from the ridge.
    fall: f32,
}

/// Limbs from this length on have a knee, in metres.
const WITH_KNEE: f32 = 4.0;

impl Roof {
    /// The one in the middle of the corners of all twigs, by least squares. `side` is 1 or
    /// -1.
    fn new(kind: &Kind, side: f32) -> Self {
        let long = kind.tip[0];
        let knee = (long >= WITH_KNEE).then_some(long / 2.0);
        // The ridge is above the wood.
        let aside = knee.map_or([0.0; 2], |knee| {
            let piece = (kind.wood.iter()).find(|piece| (piece[0]..=piece[4]).contains(&knee));
            let at = piece.map_or(0.0, |piece| {
                let part = (knee - piece[0]) / (piece[4] - piece[0]).max(1e-6);
                piece[2] + (piece[6] - piece[2]) * part
            });
            [at / knee, -at / (long - knee)]
        });
        let mut roof = Self {
            rise: [0.0; 2],
            aside,
            knee,
            fall: 0.0,
        };
        let corners = kind.groups.iter().flat_map(|row| card(row, [0.0; 3]));
        let here: Vec<_> = (corners.map(|corner| corner.place))
            .map(|[x, y, z]| [x, y, (z - roof.ridge(x)[2]) * side])
            .filter(|[_, _, away]| *away >= 0.0)
            .collect();
        let [mut xx, mut xz, mut zz, mut xy, mut zy] = [1e-3f32, 0.0, 1e-3, 0.0, 0.0];
        for [x, y, away] in &here {
            let down = -away;
            xx += x * x;
            xz += x * down;
            zz += down * down;
            xy += x * y;
            zy += down * y;
        }
        let whole = (xx * zz - xz * xz).max(1e-6);
        // Up to 80 degrees.
        roof.fall = ((zy * xx - xy * xz) / whole).clamp(0.0, 5.7);
        let rise = ((xy * zz - zy * xz) / whole).clamp(-1.0, 1.0);
        roof.rise = [rise; 2];
        if let Some(knee) = knee {
            // The same again, for both parts of the ridge.
            let [mut aa, mut ab, mut bb, mut ay, mut by] = [1e-3f32, 0.0, 1e-3, 0.0, 0.0];
            for [x, y, away] in &here {
                let [a, b] = [x.min(knee), (x - knee).max(0.0)];
                let y = y + roof.fall * away;
                aa += a * a;
                ab += a * b;
                bb += b * b;
                ay += a * y;
                by += b * y;
            }
            let whole = (aa * bb - ab * ab).max(1e-6);
            let rise = [ay * bb - by * ab, by * aa - ay * ab];
            roof.rise = rise.map(|rise| (rise / whole).clamp(-1.0, 1.0));
        }
        roof
    }

    /// Whether something so far out is before the knee, as 0, or after it, as 1.
    fn part(&self, x: f32) -> usize {
        usize::from(self.knee.is_some_and(|knee| x > knee))
    }

    fn ridge(&self, x: f32) -> Vector {
        let (before, after) = match self.knee {
            Some(knee) if x > knee => (knee, x - knee),
            _ => (x, 0.0),
        };
        let at = |slopes: [f32; 2]| slopes[0] * before + slopes[1] * after;
        [x, at(self.rise), at(self.aside)]
    }

    /// Whether a place is on this side of the ridge.
    fn covers(&self, place: Vector, side: f32) -> bool {
        (place[2] - self.ridge(place[0])[2]) * side >= 0.0
    }

    /// How far a place is to the side of the ridge, how far out, and how far above the
    /// roof.
    fn on_roof(&self, place: Vector, side: f32) -> Vector {
        let part = self.part(place[0]);
        let along = [1.0, self.rise[part], self.aside[part]];
        let face = unit(cross([0.0, -self.fall, side], along)).map(|axis| axis * side);
        let above = dot(add(place, self.ridge(place[0]), -1.0), face);
        let on = add(place, face, -above);
        // Never past the knee, where the other part begins.
        let out = match (self.knee, part) {
            (Some(knee), 0) => on[0].min(knee),
            (Some(knee), _) => on[0].max(knee),
            _ => on[0],
        };
        [(on[2] - self.ridge(on[0])[2]) * side, out, above]
    }
}

/// The twigs of a limb hang down on both sides of it, so a whole branch is two pictures
/// that lean against each other like a roof. Each shows what is on its side.
///
/// A roof in the middle of the twigs is best from above, but too thin from the side if they
/// hang down far. So this tries steeper ones, and keeps what has the best outline. `tilt` is
/// how many radians the branch rises on its tree.
///
/// Short branches still lack up to 40%: where twigs are above each other, there is only one of
/// them on a picture. Their needles get thicker until the pictures cover [`enough`], by `thicker` pixels at most. The outline stays, and gaps get smaller.
fn photograph(kind: &Kind, tilt: f32, look: &Look, thicker: usize) -> [Half; 2] {
    let triangles = close_up(kind, look);
    let middle = [1.0, -1.0].map(|side| Roof::new(kind, side));
    let radius = (triangles.iter().flat_map(|triangle| &triangle.corners))
        .map(|corner| length(corner.place))
        .fold(0.01, f32::max);
    let wanted = outlines(&triangles, tilt, radius);
    let mut best = (f32::MAX, middle, 1.0);
    for rise in [0.0, 0.5, 0.75, 1.0] {
        for steeper in [-0.15, 0.0, 0.12, 0.25, 0.5, 0.8, 1.2] {
            let roofs = middle.map(|roof| Roof {
                rise: roof.rise.map(|part| part * rise),
                fall: (roof.fall + steeper).max(0.0),
                ..roof
            });
            let halves = two_halves(kind, &triangles, roofs, BRANCH_SIDE / 8).map(Raw::developed);
            let pictures = halves.each_ref().map(|half| half.color.clone());
            // Twigs that are above each other are only once in a picture, so it lacks some
            // of them from everywhere. A larger one makes up for that.
            // Short branches have few of those.
            let most = 1.0 + kind.tip[3] * 0.045;
            for larger in [1.0f32, 1.08, 1.16, 1.24]
                .into_iter()
                .filter(|times| *times <= most)
            {
                let cards = numbered(halves.each_ref().map(|half| &half.cards[..]), larger);
                let found = outlines(&whole(&cards, &pictures), tilt, radius);
                let wrong = how_wrong(&wanted, &found);
                if wrong < best.0 {
                    best = (wrong, roofs, larger);
                }
            }
        }
    }
    let (_, roofs, larger) = best;
    let mut raw = two_halves(kind, &triangles, roofs, BRANCH_SIDE);
    let cards = numbered(raw.each_ref().map(|raw| &raw.cards[..]), larger);
    let sum = |rows: &[[i32; OUTLINE * OUTLINE]]| rows.as_flattened().iter().sum::<i32>();
    let enough = (sum(&wanted) as f32 * enough(kind.tip[3])) as i32;
    for _ in 0..thicker {
        let pictures = raw.each_ref().map(Raw::color);
        if sum(&outlines(&whole(&cards, &pictures), tilt, radius)) >= enough {
            break;
        }
        for raw in &mut raw {
            raw.seen = grown(&raw.seen, raw.fine);
        }
    }
    raw.map(|raw| {
        let half = raw.developed();
        Half {
            cards: enlarged(&half.cards, larger).collect(),
            ..half
        }
    })
}

/// How much of what its twigs cover the pictures of a branch have to cover, if it is so many
/// metres long. Not all of it, because the branches of a whole tree also fill each other's
/// gaps. Short ones stand closer together, so they do that more.
fn enough(long: f32) -> f32 {
    0.76 + 0.17 * (long / 2.5).min(1.0)
}

/// The cards of both halves, so many times larger, with the numbers of their pictures.
fn numbered(halves: [&[[f32; 12]]; 2], larger: f32) -> Vec<[f32; 12]> {
    let cards = halves.iter().enumerate().flat_map(|(number, cards)| {
        enlarged(cards, larger).map(move |mut card| {
            card[3] = number as f32;
            card
        })
    });
    cards.collect()
}

/// All needles on a picture, one pixel larger to every side. What is in front wins. Wood and
/// dead needles stay as they are, because thick bare twigs stand out.
fn grown(seen: &[Option<Pixel>], wide: usize) -> Vec<Option<Pixel>> {
    let at = |index: usize| {
        if seen[index].is_some() {
            return seen[index];
        }
        let x = index % wide;
        let beside = [
            (x > 0).then(|| index - 1),
            (x + 1 < wide).then_some(index + 1),
            index.checked_sub(wide),
            Some(index + wide).filter(|below| *below < seen.len()),
        ];
        let found = beside.into_iter().flatten().filter_map(|other| seen[other]);
        let found = found.filter(|pixel| pixel.color[1] > pixel.color[0]);
        found.max_by(|a, b| a.height.total_cmp(&b.height))
    };
    (0..seen.len()).map(at).collect()
}

/// The cards of a roof, so many times larger. It still begins at the limb, and its ends move
/// out evenly.
fn enlarged(cards: &[[f32; 12]], times: f32) -> impl Iterator<Item = [f32; 12]> {
    let first = cards.first().map_or([0.0; 3], |card| part(card, 0));
    let all = (cards.iter()).fold([0.0; 3], |all, card| add(all, part(card, 4), 1.0));
    cards.iter().map(move |card| {
        let mut card = *card;
        for axis in 0..3 {
            card[axis] = first[axis] + (card[axis] - first[axis]) * times;
            card[axis] -= all[axis] * (times - 1.0) / 2.0;
            card[4 + axis] *= times;
            card[8 + axis] *= times;
        }
        card
    })
}

/// From how high a branch is seen to compare its outlines, and from how many sides each.
/// Players see trees from the ground, or from another slope.
const HEIGHTS: [f32; 5] = [-0.52, -0.26, 0.0, 0.26, 0.52];
const AROUND: usize = 8;
/// Squares along each side of an outline.
const OUTLINE: usize = 20;

/// How much of every square is covered, seen from all these places.
fn outlines(triangles: &[Triangle], tilt: f32, radius: f32) -> Vec<[i32; OUTLINE * OUTLINE]> {
    const SQUARE: usize = 5;
    const SIDE: usize = SQUARE * OUTLINE;
    let one = |height: f32, turn: usize| {
        let (above, level) = height.sin_cos();
        let (sin, cos) = (turn as f32 / AROUND as f32 * TAU).sin_cos();
        let to = [level * cos, above, level * sin];
        let right = unit(cross([0.0, 1.0, 0.0], to));
        let up = cross(to, right);
        // As the branch sees those.
        let (sin, cos) = tilt.sin_cos();
        let lying = |[x, y, z]: Vector| [x * cos + y * sin, y * cos - x * sin, z];
        let [to, right, up] = [to, right, up].map(lying);
        let on_picture = |place: Vector| {
            let at = |axis| (dot(place, axis) / radius * 0.5 + 0.5) * SIDE as f32;
            [at(right), at(up), dot(place, to)]
        };
        let mut cover = [0; OUTLINE * OUTLINE];
        let seen = seen_by(triangles, [SIDE; 2], on_picture, |_| true);
        for (index, seen) in seen.iter().enumerate() {
            let square = index / SIDE / SQUARE * OUTLINE + index % SIDE / SQUARE;
            cover[square] += i32::from(seen.is_some());
        }
        cover
    };
    let heights = HEIGHTS.iter();
    heights
        .flat_map(|height| (0..AROUND).map(move |turn| one(*height, turn)))
        .collect()
}

/// How badly some outlines fit others. Many branches cover each other's mistakes, but only
/// if they aren't too thin or too thick on average.
fn how_wrong(wanted: &[[i32; OUTLINE * OUTLINE]], found: &[[i32; OUTLINE * OUTLINE]]) -> f32 {
    let rows = wanted.chunks(AROUND).zip(found.chunks(AROUND));
    rows.map(|(wanted, found)| {
        let sum = |rows: &[[i32; OUTLINE * OUTLINE]]| rows.as_flattened().iter().sum::<i32>();
        let all = sum(wanted).max(1) as f32;
        let pairs = wanted.as_flattened().iter().zip(found.as_flattened());
        let apart: i32 = pairs.map(|(a, b)| (a - b).abs()).sum();
        let size = sum(found) as f32 / all - 1.0;
        // Too thick is easier to see: gaps in the crown close.
        let matters = if size > 0.0 { 60.0 } else { 12.0 };
        size.powi(2) * matters + (apart as f32 / all).powi(2)
    })
    .sum()
}

/// Both pictures for these roofs, with so many pixels along each side.
fn two_halves(kind: &Kind, triangles: &[Triangle], roofs: [Roof; 2], pixels: usize) -> [Raw; 2] {
    let both = [(1.0f32, roofs[0]), (-1.0, roofs[1])];
    both.map(|(side, roof)| {
        let is_here = |place: Vector| roof.covers(place, side);
        let on_roof = |place: Vector| roof.on_roof(place, side);
        // Only as large as what is on it. Twigs from the lab have many cards.
        let steps = if kind.twigs.is_empty() { 24 } else { 6 };
        let place_on = |place: Vector| {
            let [aside, out, _] = on_roof(place);
            [aside, out]
        };
        let [mut low, high] = solid_ends(triangles, steps, is_here, place_on);
        if roof.knee.is_some() {
            // Twigs of long limbs hang down far, and then the empty rim matters.
            low[0] = low[0].max(0.0);
        }
        let fine = pixels * FINER;
        let on_picture = |place: Vector| {
            let [aside, out, above] = on_roof(place);
            let part = |axis: usize, at: f32| (at - low[axis]) / (high[axis] - low[axis]);
            let [u, v] = [part(0, aside), part(1, out)];
            [u * fine as f32, v * fine as f32, above]
        };
        let seen = seen_by(triangles, [fine; 2], on_picture, is_here);
        let metres = [0, 1].map(|axis| high[axis] - low[axis]);
        // One strip of the picture for each part of the ridge.
        let knee = roof
            .knee
            .filter(|knee| (low[1] + 0.1..high[1] - 0.1).contains(knee));
        let mut ends = vec![low[1]];
        ends.extend(knee);
        ends.push(high[1]);
        let cards = ends.windows(2).map(|ends| {
            // The empty rim must not rise above the ridge.
            let aside = |away: f32| [0.0, -roof.fall * away.abs(), away * side];
            let from = add(roof.ridge(ends[0]), aside(low[0]), 1.0);
            let along = add(roof.ridge(ends[1]), roof.ridge(ends[0]), -1.0);
            let across = add(aside(high[0]), aside(low[0]), -1.0);
            let mut card = [0.0; 12];
            card[..3].copy_from_slice(&from);
            card[4..7].copy_from_slice(&along);
            card[8..11].copy_from_slice(&across);
            // From which row of the picture to which.
            [card[7], card[11]] = [0, 1].map(|end| (ends[end] - low[1]) / (high[1] - low[1]));
            card
        });
        Raw {
            seen,
            fine,
            metres,
            cards: cards.collect(),
        }
    })
}

/// A picture that is `times` smaller, and how much of each pixel is covered.
fn averages(
    seen: &[Option<Pixel>],
    wide: usize,
    times: usize,
    part_of: impl Fn(&Pixel) -> Seen,
) -> Vec<(Seen, f32)> {
    let side = wide / times;
    (0..side * side)
        .map(|index| {
            let corner = index / side * times * wide + index % side * times;
            let mut sum = Seen::default();
            let mut count = 0.0f32;
            for part in 0..times * times {
                if let Some(one) = &seen[corner + part / times * wide + part % times] {
                    let one = part_of(one);
                    for (sum, part) in sum.as_flattened_mut().iter_mut().zip(one.as_flattened()) {
                        *sum += part;
                    }
                    count += 1.0;
                }
            }
            let average = sum.map(|part| part.map(|part| part / count.max(1.0)));
            (average, count / (times * times) as f32)
        })
        .collect()
}

/// Evenly over the upper half of a ball. Seen from below, a branch has the same outline.
fn directions() -> Vec<Vector> {
    (0..DIRECTIONS)
        .map(|number| {
            let up = (number as f32 + 0.5) / DIRECTIONS as f32;
            let (sin, cos) = (number as f32 * 2.399_963).sin_cos();
            let flat = (1.0 - up * up).sqrt();
            [flat * cos, up, flat * sin]
        })
        .collect()
}

/// The pictures of a whole branch, to draw.
fn whole<'a>(cards: &[[f32; 12]], branches: &'a [Image]) -> Vec<Triangle<'a>> {
    let cards = cards.iter().flat_map(|row| {
        quad(whole_card(row)).map(|corners| Triangle {
            corners,
            image: &branches[row[3] as usize],
            color: [1.0; 3],
            lying: None,
        })
    });
    cards.collect()
}

/// How large the part of a branch is that its two pictures don't show, in square metres,
/// from every direction. That much would appear at once if it changed to twigs.
fn lacks(
    kind: &Kind,
    cards: &[[f32; 12]],
    directions: &[Vector],
    look: &Look,
    branches: &[Image],
) -> Vec<f32> {
    // Compared in squares of so many pixels, because single needles are never in the same
    // place.
    const SQUARE: usize = 8;
    const SQUARES: usize = 20;
    const SIDE: usize = SQUARE * SQUARES;
    let sets = [close_up(kind, look), whole(cards, branches)];
    let corners = || sets[0].iter().flat_map(|triangle| &triangle.corners);
    let end = |axis: usize, best: fn(f32, f32) -> f32| {
        corners()
            .map(|corner| corner.place[axis])
            .reduce(best)
            .unwrap_or(0.0)
    };
    let ends = [0, 1, 2].map(|axis| [end(axis, f32::min), end(axis, f32::max)]);
    let middle = ends.map(|[low, high]| (low + high) / 2.0);
    let radius = length(ends.map(|[low, high]| (high - low) / 2.0)).max(0.01);
    let one = |to: &Vector| {
        let right = unit(cross([0.0, 1.0, 0.0], *to));
        let up = cross(*to, right);
        let covers = sets.each_ref().map(|triangles| {
            let place = |place: Vector| {
                let past = add(place, middle, -1.0);
                let at = |axis| (dot(past, axis) / radius * 0.5 + 0.5) * SIDE as f32;
                [at(right), at(up), dot(past, *to)]
            };
            let seen = seen_by(triangles, [SIDE; 2], place, |_| true);
            let mut cover = [0i32; SQUARES * SQUARES];
            for (index, seen) in seen.iter().enumerate() {
                let square = index / SIDE / SQUARE * SQUARES + index % SIDE / SQUARE;
                cover[square] += i32::from(seen.is_some());
            }
            cover
        });
        let missing = covers[0].iter().zip(&covers[1]);
        let missing: i32 = missing.map(|(near, whole)| (near - whole).max(0)).sum();
        missing as f32 * (2.0 * radius / SIDE as f32).powi(2)
    };
    directions.iter().map(one).collect()
}

/// How detailed the branches of a tree are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Level {
    /// With pictures from the lab, `first_sheet` is where those begin: see `of_groups`.
    Groups {
        first_sheet: Option<usize>,
        has_trunk: bool,
    },
    Whole,
}

/// A tree as the renderer puts it together. `Level::Groups` is made of the materials of
/// its species, and `Level::Whole` of the pictures of branches, but without a trunk.
fn whole_tree(shared: &BranchedTrees, number: usize, level: Level, tree: &Tree) -> TreeMesh {
    let one = &shared.trees[number];
    let mut mesh = match level {
        Level::Groups {
            has_trunk: true, ..
        } => one.model.clone().unwrap_or_default(),
        _ => TreeMesh::default(),
    };
    let mut quads = |corners: [Vector; 4],
                     uvs: [[f32; 2]; 4],
                     normal: Vector,
                     (material, colors): (u8, [[u8; 3]; 4])| {
        let first = mesh.vertices.len() as u32;
        for ((position, uv), color) in corners.into_iter().zip(uvs).zip(colors) {
            // Nothing is below the ground.
            let position = [position[0], position[1].max(0.0), position[2]];
            let away = position[0].hypot(position[2]).max(0.05);
            let out = [position[0] / away, 0.25, position[2] / away];
            mesh.vertices.push(TreeVertex {
                position,
                normal: unit(add(out, normal, 1.0)),
                open_sky: tree.open_sky(position),
                color,
                material,
                uv,
                along_branch: 0.0,
                moment: 0.0,
            });
        }
        mesh.indices
            .extend([0, 1, 2, 1, 3, 2].map(|corner| first + corner));
    };
    let kinds: Vec<Kind> = (shared.kinds.iter())
        .map(|kind| match level {
            Level::Groups { .. } => with_twigs(kind, &shared.twigs),
            Level::Whole => kind.clone(),
        })
        .collect();
    let used = pictures_of(shared, number);
    for place in &one.places {
        let kind = &kinds[place.kind];
        let [along, side] = [place.along, place.side].map(|row| part(&row, 0));
        let axes = [along, cross(side, along), side];
        let at = |v: Vector| add(part(&place.at, 0), on_tree(axes, v), place.at[3]);
        // Must match `with_leaves` in branches.wgsl.
        let brown = |x: f32| {
            let inner = (1.0 - 1.6 * x / kind.tip[3]).clamp(0.0, 1.0);
            place.brown[1] + (place.brown[0] - place.brown[1]) * inner
        };
        let Level::Groups { first_sheet, .. } = level else {
            for row in &kind.cards {
                let corners = whole_card(row);
                let uvs = corners.map(|corner| corner.uv);
                let colors = corners.map(|corner| browner(255, brown(corner.place[0])));
                let material = used.iter().position(|at| *at == row[3] as usize);
                quads(
                    corners.map(|corner| at(corner.place)),
                    uvs,
                    [0.0; 3],
                    (material.unwrap_or(0) as u8, colors),
                );
            }
            continue;
        };
        for row in &kind.groups {
            let corners = card(row, [0.0; 3]);
            let uvs = corners.map(|corner| corner.uv);
            let normal = on_tree(axes, part(row, 12)).map(|part| part * CARD_FACING);
            let shade = (row[15].sqrt() * 255.0).round() as u8;
            let colors = corners.map(|corner| browner(shade, brown(corner.place[0])));
            let picture = row[3] as usize;
            let (material, uvs) = match first_sheet {
                Some(first) => in_sheet(first, picture, uvs),
                None => (TWIGS[picture] as u8, uvs),
            };
            quads(
                corners.map(|corner| at(corner.place)),
                uvs,
                normal,
                (material, colors),
            );
        }
        let wood = shared
            .looks
            .wood
            .map(|part| (part.sqrt() * 255.0).round() as u8);
        let empty: [Image; 0] = [];
        let blank = Vec::new();
        let look = Look {
            groups: &empty,
            lying: &empty,
            bark: &blank,
            wood: [1.0; 3],
        };
        let bare = Kind {
            groups: Vec::new(),
            ..kind.clone()
        };
        for triangles in close_up(&bare, &look).chunks(2) {
            let [a, b, c] = triangles[0].corners;
            let corners = [a, b, c, triangles[1].corners[1]];
            let normal = on_tree(axes, a.normal);
            let uvs = corners.map(|corner| corner.uv);
            let look = (Material::YoungBark as u8, [wood; 4]);
            quads(corners.map(|corner| at(corner.place)), uvs, normal, look);
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        leaf_files::{FOLDER, images},
        species::KINDS as SPECIES,
        trees::shape,
    };

    fn kind(species: &Shared) -> &'static species::Kind {
        &SPECIES[species.species]
    }

    fn trees(species: &Shared) -> Vec<&'static Tree> {
        let trees = species.models.iter();
        trees.map(|number| &kind(species).trees[*number]).collect()
    }

    /// All models with their own twigs. Several tests look at them.
    fn all(number: usize) -> &'static BranchedTrees {
        static ALL: [std::sync::OnceLock<BranchedTrees>; SHARED.len()] =
            [const { std::sync::OnceLock::new() }; SHARED.len()];
        ALL[number].get_or_init(|| {
            let (kind, models) = (kind(&SHARED[number]), SHARED[number].models);
            let images = images(kind, FOLDER).unwrap();
            let barks = bark::blank(kind.barks);
            share(
                kind,
                models,
                &images,
                &barks,
                None,
                FEW,
                SHARED[number].thicker,
            )
        })
    }

    fn long(cut: &Cut) -> f32 {
        length(add(cut.ends[1], cut.ends[0], -1.0))
    }

    /// For every tree its cut branches, each with the one that takes its place.
    fn chosen(species: &Shared, choice: Choice) -> Vec<Vec<(Cut, Cut)>> {
        let cuts = trees(species)
            .into_iter()
            .map(|tree| cut_apart(kind(species), tree).1);
        let cuts: Vec<_> = cuts.collect();
        let (chosen, which) = choose(&cuts, choice, usize::MAX);
        assert_eq!(chosen.len(), choice.kinds);
        let all: Vec<&Cut> = cuts.iter().flatten().collect();
        assert_eq!(which.len(), all.len());
        let mut which = which.into_iter().map(|kind| all[chosen[kind]].clone());
        (cuts.iter())
            .map(|cuts| cuts.iter().cloned().zip(&mut which).collect())
            .collect()
    }

    /// The same for every species and both choices, each with its tree.
    fn all_chosen() -> Vec<(&'static Tree, Vec<(Cut, Cut)>)> {
        let of = |species: &Shared| {
            let both = [MANY, FEW].map(|choice| chosen(species, choice));
            let trees = trees(species).into_iter().cycle();
            trees.zip(both.into_iter().flatten()).collect::<Vec<_>>()
        };
        SHARED.iter().flat_map(of).collect()
    }

    #[test]
    fn shared_branches_are_about_as_thick_as_their_own() {
        for (tree, cuts) in all_chosen() {
            let mut wrong: Vec<f32> = (cuts.iter())
                .map(|(cut, shared)| {
                    let thick = shared.wood[0].1 * long(cut) / long(shared);
                    (thick - cut.wood[0].1).abs() * 2000.0
                })
                .collect();
            wrong.sort_by(f32::total_cmp);
            let [middle, most] = [wrong[wrong.len() / 2], wrong[wrong.len() - 1]];
            println!("{} m: {middle:.1} mm wrong, at most {most:.1}", tree.height);
            // The limbs of giants are up to 30 cm thick.
            let limits = if tree.height < 20.0 {
                [2.0, 8.0]
            } else {
                [4.0, 40.0]
            };
            assert!(middle < limits[0] && most < limits[1]);
        }
    }

    #[test]
    fn every_level_of_a_fir_has_the_outline_of_the_model() {
        levels_have_the_outline_of_the_model(0);
    }

    #[test]
    fn every_level_of_a_hemlock_has_the_outline_of_the_model() {
        levels_have_the_outline_of_the_model(1);
    }

    fn levels_have_the_outline_of_the_model(species: usize) {
        let shared = all(species);
        let species = &SHARED[species];
        let (kind, trees) = (kind(species), trees(species));
        let images = images(kind, FOLDER).unwrap();
        let barks = bark::blank(kind.barks);
        let materials = Materials {
            images: &images,
            side: SIDE,
            barks: &barks,
            bark_size: bark::SIZE,
            small_cards: 0,
            bumpy: 0,
        };
        let bare = seen_as_groups(shared, &trees, [&images, &barks], false);
        let numbers: Vec<usize> = (0..trees.len()).collect();
        let lines = at_once(&numbers, |number| {
            let (tree, one) = (trees[*number], &shared.trees[*number]);
            let near = shape(kind, tree).meshes;
            let model = pictures(&near[0], &materials, one.height, one.radius);
            let whole = whole_pictures(shared, *number, tree);
            let mut lines = Vec::new();
            // From below, level, and above, and from all sides.
            for (row, side) in (0..ROWS).flat_map(|row| (0..SIDES).map(move |side| (row, side))) {
                let of = |a, b| compare(&cover(a, row, side), &cover(b, row, side));
                // How much more there may be, and how much has to be in its place. The simpler
                // meshes of the forest only have to reach 0.72. Limbs of large trees differ
                // more from each other, and a pixel of those pictures is up to 25 cm wide.
                let is_small = tree.height < 20.0;
                let [twigs, branches] = if is_small {
                    [(0.95..1.06, 0.93), (0.87..1.06, 0.78)]
                } else if tree.height < 40.0 {
                    [(0.93..1.14, 0.84), (0.78..1.18, 0.7)]
                } else {
                    // Wider with 64 kinds instead of 128, agreed with Ales on 2026-12-27.
                    [(0.87..1.15, 0.79), (0.78..1.18, 0.7)]
                };
                let mut pairs = vec![
                    ("twigs and model", of(&model, &one.far), twigs),
                    // Without the trunk in both, because whole branches have none here.
                    ("branches and twigs", of(&bare[*number].2, &whole), branches),
                ];
                // The trunk of these is thin enough to compare them with the model too.
                if is_small {
                    let pair = of(&model, &whole);
                    pairs.push(("branches and model", pair, (0.87..1.06, 0.76)));
                }
                for (name, [size, same], (sizes, least)) in pairs {
                    let text = format!(
                        "{} m, {row} {side}, {name}: {size:.2} {same:.2}",
                        tree.height
                    );
                    lines.push((text, sizes.contains(&size) && same > least));
                }
            }
            lines
        });
        let wrong = lines.iter().flatten().filter(|(_, is_right)| !is_right);
        let wrong: Vec<_> = wrong.map(|(text, _)| text.as_str()).collect();
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn every_place_has_a_branch_of_about_its_size() {
        for (tree, cuts) in all_chosen() {
            for (cut, shared) in &cuts {
                assert_eq!(shared.leafy, cut.leafy);
                let size = long(cut) / long(shared);
                assert!((0.5..2.0).contains(&size), "{} m: {size}", tree.height);
            }
        }
    }

    #[test]
    fn few_kinds_go_to_branches_in_reach() {
        SHARED.iter().for_each(few_kinds_of);
    }

    fn few_kinds_of(species: &Shared) {
        // How different the branches in reach are from their own, on average.
        let away = |choice: Choice| {
            let all: Vec<_> = chosen(species, choice).into_iter().flatten().collect();
            let near: Vec<_> = all.iter().filter(|(cut, _)| is_in_reach(cut)).collect();
            let sum: f32 = (near.iter())
                .map(|(cut, shared)| difference(cut, shared, false))
                .sum();
            sum / near.len() as f32
        };
        let alike = Choice {
            in_reach: 1.0,
            ..FEW
        };
        let [preferred, alike] = [FEW, alike].map(away);
        println!("{preferred} instead of {alike}");
        assert!(preferred < alike * 0.95);
    }

    #[test]
    fn cutting_a_tree_apart_loses_nothing() {
        for (kind, tree) in SHARED
            .iter()
            .flat_map(|species| trees(species).into_iter().map(|tree| (kind(species), tree)))
        {
            let (rest, cuts) = cut_apart(kind, tree);
            let whole = &shape(kind, tree).meshes[0];
            let cards: usize = cuts.iter().map(|cut| cut.cards.len()).sum();
            // Twigs have 8 corners, and wood has 4 or 5 around every end of a piece.
            let wood = |cut: &Cut| cut.wood.len() * 4..=cut.wood.len() * 5;
            let least: usize = cuts.iter().map(|cut| *wood(cut).start()).sum();
            let most: usize = cuts.iter().map(|cut| *wood(cut).end()).sum();
            let left = whole.vertices.len() - rest.vertices.len() - cards * 8;
            assert!((least..=most).contains(&left), "{left} {least} {most}");
            // The trunk comes first, and is the same.
            assert_eq!(rest.vertices[..100], whole.vertices[..100]);
        }
    }

    #[test]
    fn branches_of_a_folded_top_turn_over_with_it() {
        let tree = trees(&SHARED[0])[7];
        assert!(tree.folded.is_some());
        let (_, cuts) = cut_apart(&SPECIES[0], tree);
        let mut count = 0;
        for cut in cuts.iter().filter(|cut| cut.hanging) {
            let kind = local(cut);
            let place = place_of(cut, 0, &kind, tree);
            let [along, side] = [place.along, place.side].map(|row| part(&row, 0));
            let axes = [along, cross(side, along), side];
            for (own, card) in kind.groups.iter().zip(&cut.cards) {
                let start = add(part(own, 0), part(own, 8), 0.5);
                let on_tree = add(part(&place.at, 0), on_tree(axes, start), 1.0);
                let far = length(add(on_tree, tree.folded_place(card.from), -1.0));
                assert!(far < 1e-3, "{far}");
                count += 1;
            }
        }
        assert!(count > 20, "{count}");
        assert!(cuts.iter().any(|cut| !cut.hanging));
    }

    #[test]
    fn long_twigs_are_made_of_shorter_ones() {
        assert_eq!(side_twigs(0.9), [[[0.0; 2], [1.0, 0.0]]]);
        for longest in [0.7f32, 0.5, 0.35, 0.3] {
            let twigs = side_twigs(longest);
            assert!((4..14).contains(&twigs.len()), "{}", twigs.len());
            // It ends where it should, and is no wider than twigs of the lab.
            let ends = |axis: usize| twigs.iter().map(move |[_, end]| end[axis]);
            assert_eq!(ends(0).fold(0.0, f32::max), 1.0);
            let sides = [ends(1).fold(0.0, f32::min), ends(1).fold(0.0, f32::max)];
            assert!(sides[1] - sides[0] < 0.7 && sides[1] > 0.2 && sides[0] < -0.2);
            for [from, to] in &twigs {
                let long = (to[0] - from[0]).hypot(to[1] - from[1]);
                assert!(long <= longest * MOST_STRETCH + 1e-4, "{long} {longest}");
            }
        }
    }

    #[test]
    fn thicker_needles_fill_gaps_and_leave_the_cards_alone() {
        let species = &SHARED[1];
        let kind = kind(species);
        let images = images(kind, FOLDER).unwrap();
        let barks = bark::blank(kind.barks);
        let one = |thicker| share(kind, &[0], &images, &barks, None, FEW, thicker);
        let (thin, thick) = (one(0), one(species.thicker));
        // These draft twigs are wide, so only some branches need it.
        let mut fuller = 0;
        for (thin, thick) in thin.kinds.iter().zip(&thick.kinds) {
            assert_eq!(thin.cards, thick.cards);
            let lacks = |kind: &Kind| kind.lacks.iter().sum::<f32>();
            assert!(lacks(thick) <= lacks(thin) * 1.001);
            fuller += usize::from(lacks(thick) < lacks(thin) * 0.95);
        }
        assert!(fuller >= 10, "{fuller}");

        // One pixel grows to all four sides, and not around the edge of the picture.
        let pixel = Pixel {
            color: [0.2, 0.4, 0.1],
            normal: [0.0; 3],
            height: 0.0,
            sky: 1.0,
        };
        let wood = Pixel {
            color: [0.4, 0.3, 0.2],
            ..pixel
        };
        let filled = |pixel: Pixel, at: usize| {
            let mut seen = vec![None; 9];
            seen[at] = Some(pixel);
            let after = grown(&seen, 3);
            (0..9).filter(|at| after[*at].is_some()).collect::<Vec<_>>()
        };
        assert_eq!(filled(pixel, 4), [1, 3, 4, 5, 7]);
        assert_eq!(filled(pixel, 3), [0, 3, 4, 6]);
        assert_eq!(filled(wood, 4), [4]);
    }

    #[test]
    fn whole_branches_lack_most_from_where_they_are_thin() {
        let shared = all(0);
        // The largest one of the sapling.
        let kinds = shared.trees[0]
            .places
            .iter()
            .map(|place| &shared.kinds[place.kind]);
        let kind = kinds.max_by_key(|kind| kind.groups.len()).unwrap();
        let from = |to: Vector| {
            let near = |number: &usize| dot(shared.directions[*number], to).abs();
            let best = (0..DIRECTIONS).max_by(|a, b| near(a).total_cmp(&near(b)));
            kind.lacks[best.unwrap()]
        };
        let [end, above] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]].map(from);
        println!("{end} from its end, {above} from above");
        assert!(end > above * 1.5);
        assert!(kind.lacks.iter().all(|area| *area > 0.0));
    }

    /// A tree from the lab with straight branches of 0.4 and 0.8 m, and one card on each.
    fn lab(own: &BranchedTrees) -> BranchedTrees {
        let side = 128;
        let picture = |solid: bool| vec![[90, 120, 60, if solid { 255 } else { 0 }]; side * side];
        let kinds = [0.4, 0.8].map(|long: f32| {
            let mut card = [0.0; 16];
            // As wide as half its length, and in the middle of the branch.
            (card[4], card[2], card[10]) = (long, -long / 4.0, long / 2.0);
            (card[13], card[15]) = (1.0, 1.0);
            let mut twig = card;
            (twig[2], twig[7], twig[11]) = (0.0, 1.0, 1.0);
            Kind {
                tip: [long, 0.0, 0.0, long],
                small: vec![twig],
                groups: vec![card],
                wood: vec![[0.0, 0.0, 0.0, 0.004, long, 0.0, 0.0, 0.002]],
                ..Kind::default()
            }
        });
        BranchedTrees {
            kinds: kinds.into(),
            // Enough of them that they need sheets.
            groups: (0..70).map(|number| picture(number == 0)).collect(),
            group_facing: vec![vec![render::EVEN; side * side / 4]; 70],
            group_side: side,
            looks: Looks {
                reach: vec![[0.5; 2]; 2],
                ..own.looks.clone()
            },
            ..own.clone()
        }
    }

    #[test]
    fn twigs_from_the_lab_lie_where_the_cards_were() {
        let kind = &SPECIES[0];
        let images = images(kind, FOLDER).unwrap();
        let barks = bark::blank(kind.barks);
        let tree = &kind.trees[0];
        let own = share(kind, &[0], &images, &barks, None, FEW, 0);
        let twigs = share(kind, &[0], &images, &barks, Some(&lab(&own)), FEW, 0);
        assert_eq!(twigs.trees[0].places, own.trees[0].places);
        let counts = [&twigs.sprays, &twigs.small].map(Vec::len);
        // Seven more are of moss and lichen.
        assert_eq!((counts, twigs.twigs.len()), ([2 + 7, 4], 2));
        for (own, new) in own.kinds.iter().zip(&twigs.kinds) {
            assert!(new.small.is_empty() && new.groups.is_empty());
            assert_eq!(new.sprays.len(), new.twigs.len());
            // The limb first, and then the wood of long twigs.
            assert_eq!(new.wood[..own.wood.len()], own.wood);
            let near = |a: Vector, b: Vector| length(add(a, b, -1.0)) < 1e-3;
            for old in &own.groups {
                let long = length(part(old, 4));
                let start = add(part(old, 0), part(old, 8), 0.5);
                let end = add(start, part(old, 4), 1.0);
                // One begins there, and one ends where the card did.
                let tip = |place: &TwigPlace| {
                    let size = place.at[3] * twigs.twigs[place.twig].groups[0][4];
                    add(part(&place.at, 0), part(&place.along, 0), size)
                };
                let last = new.twigs.iter().find(|place| near(tip(place), end));
                let last = last.unwrap();
                if long < 0.8 * MOST_STRETCH {
                    assert!(near(part(&last.at, 0), start));
                }
                assert_eq!(last.along[3], old[15]);
                assert!(last.at[3] < 1.5);
                assert!(last.side[3] <= limb_radius(&own.wood, start[0]));
            }
        }
        // Its pictures from far away show the twigs, and not another part of a sheet.
        let [size, _] = compare_all(&twigs.trees[0].far, &whole_pictures(&twigs, 0, tree));
        assert!(size[0] > 0.7 && size[1] < 1.2, "{size:?}");
        // And everything can be written and read.
        // The mesh of the trunk gets rounded in the file.
        let mut read = BranchedTrees::read(&twigs.write()).unwrap();
        assert!(read.trees[0].model.is_some());
        read.trees[0].model.clone_from(&twigs.trees[0].model);
        // Pictures get compressed there, and lose a little.
        let pictures = |all: &BranchedTrees| {
            let shared = [&all.small, &all.groups, &all.sprays, &all.branches];
            let far = all.trees.iter().map(|tree| &tree.far);
            let far = far.flat_map(|far| far.colors.iter().chain(&far.normals));
            let lying = [&all.facing, &all.group_facing, &all.spray_facing];
            let shared = shared.into_iter().chain(lying).flatten();
            shared.chain(far).cloned().collect::<Vec<_>>()
        };
        let (new, old) = (pictures(&read), pictures(&twigs));
        assert_eq!(new.len(), old.len());
        for (new, old) in new.iter().zip(&old) {
            assert_eq!(new.len(), old.len());
            let parts = new.as_flattened().iter().zip(old.as_flattened());
            let sum: u64 = parts.map(|(new, old)| u64::from(new.abs_diff(*old))).sum();
            let away = sum as f32 / (old.len() * 4) as f32;
            assert!(away < 4.0, "{away}");
        }
        (read.small, read.groups) = (twigs.small.clone(), twigs.groups.clone());
        (read.sprays, read.branches) = (twigs.sprays.clone(), twigs.branches.clone());
        read.facing.clone_from(&twigs.facing);
        read.group_facing.clone_from(&twigs.group_facing);
        read.spray_facing.clone_from(&twigs.spray_facing);
        for (new, old) in read.trees.iter_mut().zip(&twigs.trees) {
            new.far.clone_from(&old.far);
        }
        assert!(read == twigs);
    }

    /// With other models, or in another order, the game would put the branches of one tree on
    /// the trunk of another. It only notices if there are more or fewer.
    #[test]
    fn the_game_expects_the_same_models_in_the_same_order() {
        let expected = game::shared_models();
        assert_eq!(expected.len(), SHARED.len());
        for (shared, (name, models, file)) in SHARED.iter().zip(expected) {
            // "Western hemlock" is `western_hemlock` here.
            let name = name.to_lowercase().replace([' ', '-'], "_");
            assert_eq!(kind(shared).name, name);
            let models: Vec<_> = models.iter().copied().map(usize::from).collect();
            assert_eq!(shared.models, models, "{name}");
            // `bake_branches` gives it this name.
            assert_eq!(format!("{}_twigs.branches", shared.file), file);
        }
    }

    #[test]
    fn the_shader_has_the_same_numbers() {
        let shader = include_str!("../../../crates/render/src/branches.wgsl");
        for line in [
            format!("const CARD_FACING = {CARD_FACING:?};"),
            format!("const WOOD_SIDES = {WOOD_SIDES}u;"),
            format!("const BARK_SIZE = {:?};", crate::trees::BARK_SIZE),
        ] {
            assert!(shader.lines().any(|there| there == line), "{line}");
        }
    }
}
