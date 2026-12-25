//! Cuts a model of the forest into its branches, and builds it again from a few of them.
//! Those are in memory once, however many trees there are.
//!
//! Every simpler level of detail is made from the closest one: a whole branch is two
//! pictures of its twigs, and the whole tree is pictures of all its branches. So their
//! outlines match, and the renderer can blend from one to the next.

use std::f32::consts::{PI, TAU};

use render::{
    BranchChange, BranchedTree, DIRECTIONS, Kind, Looks, Materials, Place, Seen, TreeMesh,
    TreeVertex, draw, fill_holes, pictures,
};

use crate::{
    bark,
    species::{self, Tree},
    tree_images::{Image, SIDE},
    trees::{Cut, Material, Vector, add, cross, cut_apart, length, living_wood, unit},
};

/// The models that are cut, by their number in the species, and the names of the files.
pub const FILES: [(usize, &str); 2] = [(0, "douglas_fir_5m"), (1, "douglas_fir_18m")];

/// How many different branches a tree has.
const KINDS: usize = 16;

/// The pictures of twigs, in the order of `BranchedTree::groups`.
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

pub fn share(kind: &species::Kind, tree: &Tree, images: &[Image], barks: &[Image]) -> BranchedTree {
    let (rest, cuts) = cut_apart(kind, tree);
    let (chosen, which) = choose(&cuts, KINDS);
    let groups: Vec<Image> = (TWIGS.iter())
        .map(|twig| images[*twig as usize].clone())
        .collect();
    let mut kinds: Vec<Kind> = chosen.iter().map(|cut| local(&cuts[*cut])).collect();
    let mut branches = Vec::new();
    let mut facing = Vec::new();
    let wood = living_wood(kind).map(|part| (f32::from(part) / 255.0).powi(2));
    let looks = Look {
        groups: &groups,
        bark: &images[Material::YoungBark as usize],
        wood,
    };
    // At the same time, because each takes a while.
    let seen: Vec<_> = std::thread::scope(|scope| {
        let looks = &looks;
        let tasks: Vec<_> = (kinds.iter())
            .map(|kind| scope.spawn(move || photograph(kind, looks)))
            .collect();
        let done = tasks.into_iter().map(|task| task.join());
        done.map(|seen| seen.expect("a branch can't be drawn"))
            .collect()
    });
    for (kind, halves) in kinds.iter_mut().zip(seen) {
        for half in halves {
            let mut card = half.card;
            card[3] = branches.len() as f32;
            kind.cards.push(card);
            branches.push(half.color);
            facing.push(half.facing);
        }
    }
    let directions = directions();
    for kind in &mut kinds {
        kind.lacks = lacks(kind, &directions, &looks, &branches);
    }
    let places = (cuts.iter().zip(which))
        .map(|(cut, kind)| {
            let [along, _, side] = axes(cut.ends);
            let [start, end] = cut.ends;
            let size = length(add(end, start, -1.0)) / kinds[kind].tip[3];
            let with = |[x, y, z]: Vector, last| [x, y, z, last];
            Place {
                kind,
                at: with(start, size),
                along: with(along, tree.open_sky(start)),
                side: with(side, tree.open_sky(end)),
            }
        })
        .collect();
    let mut shared = BranchedTree {
        height: tree.height,
        radius: tree.reach,
        trunk: Vec::new(),
        model: Some(rest),
        change: BranchChange {
            // Nothing is closer than groups.
            small: [0.0, 1e-3],
            groups: [1.5, 15.0],
            pixels: 600.0,
            fade: 0.16,
            // About where the tree is as tall as its picture.
            picture: (tree.height * 3.6).max(25.0),
        },
        kinds,
        places,
        looks: Looks {
            uneven: 0.0,
            groups: [1.0; 2],
            branches: [1.0; 2],
            wood,
            reach: vec![[0.5; 2]],
        },
        directions,
        small: vec![vec![[0; 4]; 64]; 4],
        small_side: 8,
        groups,
        group_side: SIDE,
        branches,
        branch_side: BRANCH_SIDE,
        facing,
        far: render::Pictures {
            colors: Default::default(),
            normals: Default::default(),
        },
    };
    let mesh = whole_tree(&shared, Level::Groups, tree);
    let corners = || mesh.vertices.iter().map(|vertex| vertex.position);
    shared.height = corners().map(|[_, y, _]| y).fold(0.0, f32::max);
    shared.radius = corners().map(|[x, _, z]| x.hypot(z)).fold(0.0, f32::max);
    let materials = Materials {
        images,
        side: SIDE,
        barks,
        bark_size: bark::SIZE,
        small_cards: false,
    };
    shared.far = pictures(&mesh, &materials, shared.height, shared.radius);
    shared
}

/// What a file has in it, for people.
pub fn describe(name: &str, tree: &BranchedTree) {
    let count = |part: fn(&Kind) -> usize| {
        let all = tree
            .places
            .iter()
            .map(|place| part(&tree.kinds[place.kind]));
        all.sum::<usize>()
    };
    let (groups, cards) = (
        count(|kind| kind.groups.len()),
        count(|kind| kind.cards.len()),
    );
    let wood = count(|kind| kind.wood.len()) * WOOD_SIDES as usize * 2;
    let model = tree.model.as_ref().map_or(0, |mesh| mesh.indices.len() / 3);
    println!(
        "{name}: {:.1} m tall, {} branches of {} kinds. Triangles: {} with every twig, \
         {} as whole branches, {model} of those the trunk",
        tree.height,
        tree.places.len(),
        tree.kinds.len(),
        groups * 2 + wood + model,
        cards * 2 + model,
    );
}

/// How badly one branch would do in the place of another.
fn difference(wanted: &Cut, other: &Cut) -> f32 {
    let measure = |cut: &Cut| {
        let long = length(add(cut.ends[1], cut.ends[0], -1.0));
        let [along, _, _] = axes(cut.ends);
        // How far twigs reach, and how much there is of them, for a branch of this length.
        let twig = |card: &crate::trees::CutCard| length(card.along);
        let size = cut.cards.iter().map(twig).fold(0.0, f32::max) / long;
        let area = cut.cards.iter().map(|card| twig(card).powi(2)).sum::<f32>();
        let area = area.sqrt() / long;
        (long, along[1].asin(), size, area)
    };
    let (long, rise, twig, area) = measure(wanted);
    let (other_long, other_rise, other_twig, other_area) = measure(other);
    let square = |v: f32| v * v;
    // Mostly the size: twigs of a branch that is made much smaller are too small.
    let much = square((long / other_long).ln()) * 2.0
        + square(rise - other_rise) * 2.0
        + square(twig - other_twig) * 2.0
        + square(area - other_area);
    let bare = if wanted.leafy == other.leafy {
        0.0
    } else {
        10.0
    };
    // It matters more where there is more to see. Short branches at the top have long
    // twigs, and everyone sees them against the sky.
    (much + bare) * square(long * (1.0 + twig))
}

/// Picks the branches that do best in the places of all, and says which of those belongs
/// into every place.
fn choose(cuts: &[Cut], most: usize) -> (Vec<usize>, Vec<usize>) {
    let costs: Vec<Vec<f32>> = (cuts.iter())
        .map(|other| {
            (cuts.iter())
                .map(|wanted| difference(wanted, other))
                .collect()
        })
        .collect();
    let total = |chosen: &[usize]| -> f32 {
        let best = |place| {
            (chosen.iter())
                .map(|cut| costs[*cut][place])
                .fold(f32::MAX, f32::min)
        };
        (0..cuts.len()).map(best).sum()
    };
    let mut chosen: Vec<usize> = Vec::new();
    // One after the other, always the one that helps most.
    while chosen.len() < most.min(cuts.len()) {
        chosen.push(0);
        improve(&mut chosen, &total, cuts.len(), most.min(cuts.len()) - 1);
    }
    // Earlier ones were chosen without knowing the later ones.
    for number in 0..chosen.len() {
        improve(&mut chosen, &total, cuts.len(), number);
    }
    let which = (0..cuts.len()).map(|place| {
        let cost = |number: &usize| costs[chosen[*number]][place];
        let best = (0..chosen.len()).min_by(|a, b| cost(a).total_cmp(&cost(b)));
        best.unwrap_or(0)
    });
    let which = which.collect();
    (chosen, which)
}

/// Puts the best of all branches at this place in the list, or at its end.
fn improve(chosen: &mut [usize], total: &dyn Fn(&[usize]) -> f32, all: usize, number: usize) {
    let number = number.min(chosen.len() - 1);
    let mut best = (f32::MAX, chosen[number]);
    for cut in 0..all {
        chosen[number] = cut;
        let cost = total(chosen);
        if cost < best.0 {
            best = (cost, cut);
        }
    }
    chosen[number] = best.1;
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
        tip: {
            let long = length(add(cut.ends[1], cut.ends[0], -1.0));
            [long, 0.0, 0.0, long]
        },
        lacks: vec![0.0; DIRECTIONS],
        small: Vec::new(),
        groups: groups.collect(),
        wood: wood.collect(),
        cards: Vec::new(),
    }
}

/// What is needed to draw a branch.
struct Look<'a> {
    groups: &'a [Image],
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

/// The twigs and wood of a branch.
fn close_up<'a>(kind: &Kind, look: &Look<'a>) -> Vec<Triangle<'a>> {
    let mut triangles = Vec::new();
    for row in &kind.groups {
        let normal = part(row, 12).map(|part| part * CARD_FACING);
        for corners in quad(card(row, normal)) {
            triangles.push(Triangle {
                corners,
                image: &look.groups[row[3] as usize],
                color: [row[15]; 3],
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
) -> Vec<Option<Seen>> {
    let mut nearest = vec![(f32::MIN, None); size[0] * size[1]];
    for triangle in triangles {
        let corners = &triangle.corners;
        let places = corners.map(|corner| place(corner.place));
        draw(size, places, |at, depth, weights| {
            if depth <= nearest[at].0 {
                return;
            }
            let color = pixel(
                triangle.image,
                blend(corners.map(|corner| corner.uv), weights),
            );
            if color[3] < 128 || !inside(blend(corners.map(|corner| corner.place), weights)) {
                return;
            }
            // Out of the square root, or averages get too dark.
            let lit = |part: usize| (f32::from(color[part]) / 255.0).powi(2) * triangle.color[part];
            let normal = blend(corners.map(|corner| corner.normal), weights);
            nearest[at] = (depth, Some([[0, 1, 2].map(lit), normal]));
        });
    }
    nearest.into_iter().map(|(_, seen)| seen).collect()
}

/// One of the two pictures of a whole branch.
struct Half {
    color: Image,
    facing: Image,
    /// Like `Kind::cards`, without the number of its picture.
    card: [f32; 12],
}

/// The twigs of a limb hang down on both sides of it, so a whole branch is two pictures
/// that lean against each other like a roof. Each shows what is on its side.
fn photograph(kind: &Kind, look: &Look) -> [Half; 2] {
    let triangles = close_up(kind, look);
    [1.0, -1.0].map(|side: f32| {
        let is_here = |place: Vector| place[2] * side >= 0.0;
        // As steep as the twigs on this side are on average.
        let (mut down, mut out) = (0.0, 1e-6);
        for row in &kind.groups {
            for corner in card(row, [0.0; 3]) {
                let [_, y, z] = corner.place;
                if is_here(corner.place) {
                    down += -y * z.abs();
                    out += z * z;
                }
            }
        }
        let steep = (down / out).atan().clamp(0.0, 0.45 * PI);
        let (sin, cos) = steep.sin_cos();
        // Down the roof, and out of it.
        let across = [0.0, -sin, cos * side];
        let face = [0.0, cos, sin * side];
        // Only as large as what is on it.
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for triangle in &triangles {
            // A few places in every triangle, because twigs don't fill their cards.
            const STEPS: usize = 24;
            for number in 0..STEPS * STEPS {
                let a = (number % STEPS) as f32 / (STEPS - 1) as f32;
                let b = (number / STEPS) as f32 / (STEPS - 1) as f32;
                if a + b > 1.0 {
                    continue;
                }
                let weights = [1.0 - a - b, a, b];
                let corners = &triangle.corners;
                let uv = blend(corners.map(|corner| corner.uv), weights);
                let place = blend(corners.map(|corner| corner.place), weights);
                if !is_here(place) || pixel(triangle.image, uv)[3] < 128 {
                    continue;
                }
                for (axis, at) in [dot(place, across), place[0]].into_iter().enumerate() {
                    low[axis] = low[axis].min(at);
                    high[axis] = high[axis].max(at);
                }
            }
        }
        if low[0] > high[0] {
            (low, high) = ([0.0; 2], [0.01; 2]);
        }
        // Some room at the edges.
        let room = [0, 1].map(|axis| (high[axis] - low[axis]) * 0.02 + 0.005);
        let low = [0, 1].map(|axis| low[axis] - room[axis]);
        let high = [0, 1].map(|axis| high[axis] + room[axis]);
        let fine = BRANCH_SIDE * FINER;
        let on_picture = |place: Vector| {
            let at = [dot(place, across), place[0]];
            let [u, v] = [0, 1].map(|axis| (at[axis] - low[axis]) / (high[axis] - low[axis]));
            [u * fine as f32, v * fine as f32, dot(place, face)]
        };
        let seen = seen_by(&triangles, [fine; 2], on_picture, is_here);
        let whole = averages(&seen, fine, FINER);
        let small = averages(&seen, fine, FINER * 2);
        let byte = |part: f32| (part.clamp(0.0, 1.0) * 255.0).round() as u8;
        let color = (fill_holes(&whole, BRANCH_SIDE).iter().zip(&whole))
            .map(|([color, _], (_, cover))| {
                let [r, g, b] = color.map(|part| byte(part.sqrt()));
                [r, g, b, byte(*cover)]
            })
            .collect();
        let facing = (fill_holes(&small, BRANCH_SIDE / 2).iter())
            .map(|[_, normal]| {
                let [x, y, z] = normal.map(|part| byte(part / 4.0 + 0.5));
                [x, y, z, 255]
            })
            .collect();
        let from = add([low[1], 0.0, 0.0], across, low[0]);
        let across = across.map(|part| part * (high[0] - low[0]));
        let mut card = [0.0; 12];
        card[..3].copy_from_slice(&from);
        card[4] = high[1] - low[1];
        card[8..11].copy_from_slice(&across);
        // All of the picture, from its first row to its last.
        card[11] = 1.0;
        Half {
            color,
            facing,
            card,
        }
    })
}

/// A picture that is `times` smaller, and how much of each pixel is covered.
fn averages(seen: &[Option<Seen>], wide: usize, times: usize) -> Vec<(Seen, f32)> {
    let side = wide / times;
    (0..side * side)
        .map(|index| {
            let corner = index / side * times * wide + index % side * times;
            let mut sum = Seen::default();
            let mut count = 0.0f32;
            for part in 0..times * times {
                if let Some(one) = seen[corner + part / times * wide + part % times] {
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
fn whole<'a>(kind: &Kind, branches: &'a [Image]) -> Vec<Triangle<'a>> {
    let cards = kind.cards.iter().flat_map(|row| {
        quad(card(row, [0.0; 3])).map(|corners| Triangle {
            corners,
            image: &branches[row[3] as usize],
            color: [1.0; 3],
        })
    });
    cards.collect()
}

/// How large the part of a branch is that its two pictures don't show, in square metres,
/// from every direction. That much would appear at once if it changed to twigs.
fn lacks(kind: &Kind, directions: &[Vector], look: &Look, branches: &[Image]) -> Vec<f32> {
    // Compared in squares of so many pixels, because single needles are never in the same
    // place.
    const SQUARE: usize = 8;
    const SQUARES: usize = 20;
    const SIDE: usize = SQUARE * SQUARES;
    let sets = [close_up(kind, look), whole(kind, branches)];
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
    Groups,
    Whole,
}

/// The tree as the renderer puts it together. `Level::Groups` is made of the materials of
/// its species, and `Level::Whole` of the pictures of branches, but without a trunk.
fn whole_tree(shared: &BranchedTree, level: Level, tree: &Tree) -> TreeMesh {
    let mut mesh = match level {
        Level::Groups => shared.model.clone().unwrap_or_default(),
        Level::Whole => TreeMesh::default(),
    };
    let mut quads =
        |corners: [Vector; 4], uvs: [[f32; 2]; 4], normal: Vector, look: (u8, [u8; 3])| {
            let first = mesh.vertices.len() as u32;
            for (position, uv) in corners.into_iter().zip(uvs) {
                // Nothing is below the ground.
                let position = [position[0], position[1].max(0.0), position[2]];
                let away = position[0].hypot(position[2]).max(0.05);
                let out = [position[0] / away, 0.25, position[2] / away];
                mesh.vertices.push(TreeVertex {
                    position,
                    normal: unit(add(out, normal, 1.0)),
                    open_sky: tree.open_sky(position),
                    color: look.1,
                    material: look.0,
                    uv,
                    along_branch: 0.0,
                    moment: 0.0,
                });
            }
            mesh.indices
                .extend([0, 1, 2, 1, 3, 2].map(|corner| first + corner));
        };
    for place in &shared.places {
        let kind = &shared.kinds[place.kind];
        let [along, side] = [place.along, place.side].map(|row| part(&row, 0));
        let axes = [along, cross(side, along), side];
        let at = |v: Vector| add(part(&place.at, 0), on_tree(axes, v), place.at[3]);
        if level == Level::Whole {
            for row in &kind.cards {
                let corners = card(row, [0.0; 3]);
                let uvs = corners.map(|corner| corner.uv);
                quads(
                    corners.map(|corner| at(corner.place)),
                    uvs,
                    [0.0; 3],
                    (row[3] as u8, [255; 3]),
                );
            }
            continue;
        }
        for row in &kind.groups {
            let corners = card(row, [0.0; 3]);
            let uvs = corners.map(|corner| corner.uv);
            let normal = on_tree(axes, part(row, 12)).map(|part| part * CARD_FACING);
            let shade = (row[15].sqrt() * 255.0).round() as u8;
            let material = TWIGS[row[3] as usize] as u8;
            quads(
                corners.map(|corner| at(corner.place)),
                uvs,
                normal,
                (material, [shade; 3]),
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
            let look = (Material::YoungBark as u8, wood);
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
    use render::{Pictures, ROWS, SIDES};

    /// Every model, as it is in the file and with its near mesh.
    fn all() -> Vec<(&'static Tree, BranchedTree, [Pictures; 3])> {
        let kind = &SPECIES[0];
        let images = images(kind, FOLDER).unwrap();
        let barks = bark::blank(kind.barks);
        let share = |(number, _): (usize, &str)| {
            let tree = &kind.trees[number];
            let shared = share(kind, tree, &images, &barks);
            let materials = |images| Materials {
                images,
                side: SIDE,
                barks: &barks,
                bark_size: bark::SIZE,
                small_cards: false,
            };
            let near = shape(kind, tree).meshes;
            // Without the trunk in all of them, because whole branches have none here.
            let size = (shared.height, shared.radius);
            let of_branches = Materials {
                side: BRANCH_SIDE,
                ..materials(&shared.branches)
            };
            let seen = [
                pictures(&near[0], &materials(&images), size.0, size.1),
                shared.far.clone(),
                pictures(
                    &whole_tree(&shared, Level::Whole, tree),
                    &of_branches,
                    size.0,
                    size.1,
                ),
            ];
            (tree, shared, seen)
        };
        FILES.map(share).into()
    }

    /// How much of every 8 x 8 pixels is covered, from one side.
    fn cover(pictures: &Pictures, row: usize, side: usize) -> Vec<u32> {
        let mut cover = vec![0u32; 16 * 32];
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

    #[test]
    fn every_level_has_the_outline_of_the_model() {
        for (tree, _, [model, groups, whole]) in &all() {
            // From below, level, and above, and from all sides.
            for (row, side) in (0..ROWS).flat_map(|row| (0..SIDES).map(move |side| (row, side))) {
                let of = |a, b| compare(&cover(a, row, side), &cover(b, row, side));
                let pairs = [
                    // How much more there may be, and how much has to be in its place. The
                    // simpler meshes of the forest only have to reach 0.72.
                    ("twigs and model", of(model, groups), 0.95..1.06, 0.93),
                    ("branches and twigs", of(groups, whole), 0.87..1.06, 0.78),
                    ("branches and model", of(model, whole), 0.87..1.06, 0.76),
                ];
                for (name, [size, same], sizes, least) in pairs {
                    let text = format!(
                        "{} m, {row} {side}, {name}: {size:.2} {same:.2}",
                        tree.height
                    );
                    println!("{text}");
                    assert!(sizes.contains(&size) && same > least, "{text}");
                }
            }
        }
    }

    #[test]
    fn every_place_has_a_branch_of_about_its_size() {
        let kind = &SPECIES[0];
        for (number, _) in FILES {
            let (_, cuts) = cut_apart(kind, &kind.trees[number]);
            let (chosen, which) = choose(&cuts, KINDS);
            assert_eq!((chosen.len(), which.len()), (KINDS, cuts.len()));
            let long = |cut: &Cut| length(add(cut.ends[1], cut.ends[0], -1.0));
            for (cut, kind) in cuts.iter().zip(which) {
                let own = &cuts[chosen[kind]];
                assert_eq!(own.leafy, cut.leafy);
                let size = long(cut) / long(own);
                assert!((0.5..2.0).contains(&size), "{size}");
            }
        }
    }

    #[test]
    fn cutting_a_tree_apart_loses_nothing() {
        let kind = &SPECIES[0];
        for (number, _) in FILES {
            let tree = &kind.trees[number];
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
    fn whole_branches_lack_most_from_where_they_are_thin() {
        let (_, shared, _) = &all()[0];
        // The largest one.
        let long = |kind: &&Kind| kind.groups.len();
        let kind = shared.kinds.iter().max_by_key(long).unwrap();
        let from = |to: Vector| {
            let near = |number: &usize| dot(shared.directions[*number], to).abs();
            let best = (0..DIRECTIONS).max_by(|a, b| near(a).total_cmp(&near(b)));
            kind.lacks[best.unwrap()]
        };
        assert!(from([1.0, 0.0, 0.0]) > from([0.0, 1.0, 0.0]) * 1.5);
        assert!(kind.lacks.iter().all(|area| *area > 0.0));
    }
}
