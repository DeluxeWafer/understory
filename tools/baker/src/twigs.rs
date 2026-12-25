//! A young Douglas-fir whose leaves are cards from `tools/twig_lab`, to find out how
//! it looks and what it costs: see "Twig cards" in docs/TREES.md.
//!
//! A few twigs are used again and again, turned and scaled. Close to the camera a
//! twig is two small cards for every yearly shoot, and further away two large ones
//! for a group of about five shoots.

use std::f32::consts::TAU;

use render::{CardSizes, GROWN_BARK, Species, TreeMesh, TreeShape, TreeVertex};

use crate::{
    bark, leaf_files,
    species::{DOUGLAS_FIRS, KINDS, Tree},
    tree_images::{Image, Random, SIDE},
    trees::{self, Limb, Vector, add, branch_radius, cross, length, mix, unit},
    twig_file::{Twig, Twigs},
    volume::{Leaves, round_normal},
};

/// The images: old and young bark, then those for small cards, which are a plain
/// piece, a tip and bark for thick wood, and then sheets with those of large cards.
const YOUNG_BARK: usize = 1;
const SMALL: usize = 2;
const NEAR_WOOD: usize = SMALL + 2;
const LARGE: usize = NEAR_WOOD + 1;

/// The oldest twigs on a branch. Older ones have hundreds of shoots.
const OLDEST: u32 = 4;
/// Metres between two rings of branches near the top: what it grows in a year.
const YEAR: f32 = 0.42;
/// The same for a branch.
const BRANCH_YEAR: f32 = 0.19;
/// How much a large card's picture gets darker, as its needles don't shade each
/// other. The same as in the twig lab.
const LARGE_LIGHT: f32 = 0.96;
/// How much light there is at least between the leaves.
const LEAST_LIGHT: f32 = 0.25;

pub fn bake(twigs: &Twigs) -> Result<Species, String> {
    let kind = &KINDS[0];
    let mut images = leaf_files::images(kind, leaf_files::FOLDER)?;
    images.truncate(SMALL);
    if twigs.side != SIDE || !SIDE.is_multiple_of(twigs.large_side) {
        return Err("the pictures of the twigs have another size than the game's".to_owned());
    }
    // The two with few needles aren't used: see the recipe.
    let small = twigs.small[..2].iter();
    images.extend(small.map(|image| image.iter().map(|pixel| for_game(*pixel)).collect()));
    images.push(images[YOUNG_BARK].clone());
    images.extend(sheets(twigs));
    if images.len() > usize::from(GROWN_BARK) {
        return Err("the twigs have too many large cards".to_owned());
    }
    // Where the pictures of every twig begin.
    let mut first = 0;
    let library: Vec<_> = (twigs.all.iter())
        .map(|twig| {
            let entry = (twig, first);
            first += twig.large.len();
            entry
        })
        .collect();
    // At the same time, because each takes a while.
    let shapes = std::thread::scope(|scope| {
        let library = &library;
        let tasks = [0, 100].map(|more| {
            scope.spawn(move || {
                let tree = Tree {
                    seed: DOUGLAS_FIRS[0].seed + more,
                    ..DOUGLAS_FIRS[0]
                };
                grow(&tree, twigs, library)
            })
        });
        let shapes = tasks.into_iter().map(|task| task.join());
        shapes.collect::<Result<Vec<_>, _>>()
    });
    let shapes = shapes.map_err(|_| "growing the trees failed")?;
    Ok(Species {
        shapes,
        images,
        image_side: SIDE,
        barks: bark::for_game(kind.barks),
        bark_size: bark::SIZE,
        card_sizes: Some(CardSizes {
            small: SMALL as u8,
            large: LARGE as u8,
            change: twigs.change,
        }),
    })
}

/// Screens show a colour as a number to the power of 2.2, and the game squares it.
fn for_game([red, green, blue, cover]: [u8; 4]) -> [u8; 4] {
    let part = |part: u8| ((f32::from(part) / 255.0).powf(1.1) * 255.0).round() as u8;
    [part(red), part(green), part(blue), cover]
}

/// Many small pictures on each image.
fn sheets(twigs: &Twigs) -> Vec<Image> {
    let side = twigs.large_side;
    let across = SIDE / side;
    let pictures: Vec<_> = (twigs.all.iter()).flat_map(|twig| &twig.pictures).collect();
    (pictures.chunks(across * across))
        .map(|pictures| {
            let mut sheet = vec![[0; 4]; SIDE * SIDE];
            for (number, picture) in pictures.iter().enumerate() {
                let corner = [number % across, number / across].map(|at| at * side);
                for (at, [red, green, blue, cover]) in picture.iter().enumerate() {
                    // Colours were less where less is covered.
                    let light = LARGE_LIGHT * 255.0 / f32::from(*cover).max(1.0);
                    let color = [red, green, blue]
                        .map(|part| (f32::from(*part) * light).min(255.0).round() as u8);
                    let [x, y] = [corner[0] + at % side, corner[1] + at / side];
                    sheet[y * SIDE + x] = for_game([color[0], color[1], color[2], *cover]);
                }
            }
            sheet
        })
        .collect()
}

/// Where a twig is, and which way it grows.
#[derive(Clone, Copy)]
struct Place {
    at: Vector,
    along: Vector,
    up: Vector,
    side: Vector,
    size: f32,
}

impl Place {
    fn new(at: Vector, along: Vector, up: Vector, size: f32) -> Self {
        let along = unit(along);
        let side = unit(cross(along, up));
        Self {
            at,
            along,
            up: cross(side, along),
            side,
            size,
        }
    }

    fn turn(&self, [x, y, z]: Vector) -> Vector {
        std::array::from_fn(|axis| self.along[axis] * x + self.up[axis] * y + self.side[axis] * z)
    }

    fn put(&self, place: Vector) -> Vector {
        add(self.at, self.turn(place), self.size)
    }
}

/// A branch while leaves are put on it.
#[derive(Clone, Copy)]
struct Branch {
    ends: [Vector; 2],
    moment: f32,
}

struct Grower<'a> {
    twigs: &'a Twigs,
    library: &'a [(&'a Twig, usize)],
    random: Random,
    small: TreeMesh,
    large: TreeMesh,
    limbs: Vec<Limb>,
}

fn grow(tree: &Tree, twigs: &Twigs, library: &[(&Twig, usize)]) -> TreeShape {
    let mut grower = Grower {
        twigs,
        library,
        random: Random(tree.seed + 5000),
        small: TreeMesh::default(),
        large: TreeMesh::default(),
        limbs: Vec::new(),
    };
    grower.tree(tree);
    let Grower {
        mut small,
        mut large,
        limbs,
        ..
    } = grower;
    // The light between the leaves. The large cards stand for all of them.
    let (height, radius) = size(&[&large]);
    let leaves = Leaves::new(&large, height, radius, |_| true);
    let light = |mesh: &mut TreeMesh, least: f32| {
        for vertex in &mut mesh.vertices {
            vertex.open_sky = least + (1.0 - least) * leaves.open_sky(vertex.position);
        }
    };
    light(&mut small, LEAST_LIGHT);
    light(&mut large, LEAST_LIGHT);
    let [far, near] = [false, true].map(|detailed| {
        let mut mesh = trees::wood(&KINDS[0], tree, &limbs, detailed);
        light(&mut mesh, 0.3);
        join(&mut mesh, &large);
        if detailed {
            join(&mut mesh, &small);
        }
        mesh
    });
    let (height, radius) = size(&[&near, &far]);
    TreeShape {
        meshes: [near, far],
        height,
        radius,
    }
}

fn size(meshes: &[&TreeMesh]) -> (f32, f32) {
    let places = meshes.iter().flat_map(|mesh| &mesh.vertices);
    places.fold((0.0f32, 0.0f32), |(height, radius), vertex| {
        let [x, y, z] = vertex.position;
        (height.max(y), radius.max(x.hypot(z)))
    })
}

fn join(mesh: &mut TreeMesh, more: &TreeMesh) {
    let first = mesh.vertices.len() as u32;
    mesh.vertices.extend_from_slice(&more.vertices);
    mesh.indices
        .extend(more.indices.iter().map(|index| first + index));
}

impl Grower<'_> {
    fn tree(&mut self, tree: &Tree) {
        // What grew this year, and needles on the trunk of the years before.
        let top = tree.height;
        let trunk = Branch {
            ends: [tree.trunk_at(top - 1.2), tree.trunk_at(top)],
            moment: 0.0,
        };
        let mut height = top - 1.1;
        while height < top - 0.35 {
            let at = tree.trunk_at(height);
            let along = add(tree.trunk_at(height + 0.1), at, -1.0);
            let up = self.around(along);
            self.twig(1, Place::new(at, along, up, 1.25), trunk);
            height += 0.11;
        }
        let at = tree.trunk_at(top - 0.38);
        let along = add(tree.trunk_at(top), at, -1.0);
        let up = self.around(along);
        self.twig(2, Place::new(at, along, up, 1.6), trunk);
        // Every year a ring of branches, and some weaker ones below it.
        let lowest = tree.height * tree.crown;
        let mut turn = self.random.between(0.0, 1.0);
        let mut below = YEAR * 0.95;
        while top - below > lowest {
            let up = 1.0 - (below / (top - lowest)).min(1.0);
            let long = tree.branch_length(up).min(below * 0.62 + 0.05);
            let count = 4 + self.random.between(0.0, 2.0) as u32;
            for number in 0..count {
                let out = turn + (number as f32 + self.random.between(-0.18, 0.18)) / count as f32;
                let long = long * self.random.between(0.82, 1.06);
                let height = top - below + self.random.between(-0.03, 0.03);
                self.branch(tree, [height, up, out, long]);
            }
            for number in 0..3 {
                let out = turn + (number as f32 + self.random.between(0.1, 0.9)) / 3.0;
                let height = top - below - YEAR * self.random.between(0.25, 0.8);
                if height > lowest {
                    let long = long * self.random.between(0.35, 0.6);
                    self.branch(tree, [height, up, out, long]);
                }
            }
            turn += 0.381_966;
            below += YEAR * self.random.between(0.92, 1.08);
        }
    }

    /// Any direction across another one.
    fn around(&mut self, along: Vector) -> Vector {
        let (sin, cos) = (self.random.between(0.0, TAU)).sin_cos();
        unit(cross(along, [cos, 0.05, sin]))
    }

    /// `up` goes from 0 at the lowest branches to 1 at the top, and `out` is which
    /// way it grows, from 0 to 1.
    fn branch(&mut self, tree: &Tree, [height, up, out, long]: [f32; 4]) {
        let habit = &tree.habit;
        let (sin, cos) = (out * TAU).sin_cos();
        let out = [cos, 0.0, sin];
        let rise = mix(habit.rise[0], habit.rise[1], up.powf(1.2)) + self.random.between(-0.1, 0.1);
        let from = tree.trunk_at(height);
        let bend = self.random.between(-0.08, 0.08);
        let aside = cross(out, [0.0, 1.0, 0.0]);
        // Down in the middle, and up again at the end.
        let place = |part: f32| {
            let lift = rise * part * (1.0 - 0.35 * part) - habit.sag * (part * 4.0).sin()
                + habit.tip_up * part.powi(3);
            let place = add(from, out, part * long * 0.94);
            let place = add(place, aside, bend * long * (part * 3.0).sin());
            add(place, [0.0, 1.0, 0.0], lift * long)
        };
        let thick = branch_radius(long, 0.0, tree.trunk_radius(height) * 2.0) / 2.0;
        let branch = Branch {
            ends: [place(0.0), place(1.0)],
            moment: self.random.between(0.0, 1.0),
        };
        let years = ((long / BRANCH_YEAR).round() as u32).max(1);
        // The last years are one twig.
        let end = years.min(3);
        let end_part = 1.0 - self.long(end) / long;
        let steps = if long > 0.8 { 6 } else { 3 };
        let path = (0..=steps).map(|step| {
            // That twig has its own wood.
            let part = step as f32 / steps as f32 * (end_part + 0.04).clamp(0.1, 0.9);
            (place(part), mix(thick, 0.002, part))
        });
        self.limbs.push(Limb {
            path: path.collect(),
            sides: if thick > 0.007 { 5 } else { 3 },
            moment: branch.moment,
        });
        let direction = |part: f32| unit(add(place(part + 0.05), place(part), -1.0));
        let above = [0.0, 1.0, 0.0];
        let at = place(end_part.max(0.0));
        let size = (long / self.long(end)).min(1.0);
        self.twig(
            end,
            Place::new(at, direction(end_part.max(0.0)), above, size),
            branch,
        );
        // Needles on younger wood.
        let bare = (1.0 - (f32::from(5u8) * BRANCH_YEAR) / long).max(0.05);
        let mut part = bare;
        while part < end_part {
            let up = add(above, aside, self.random.between(-0.5, 0.5));
            self.twig(1, Place::new(place(part), direction(part), up, 1.0), branch);
            part += 0.1 / long;
        }
        // Two strong twigs where a year ended, and weaker ones in between.
        let step = BRANCH_YEAR / long;
        let mut part = end_part - step * 0.35;
        let mut age = end;
        let mut left = 1.0;
        while part > 0.1 {
            for (back, age, wide) in [(0.0, age, 0.9), (0.02, age, 0.9), (0.5, age - 1, 1.0)] {
                let part = part - step * back;
                let age = age.min(OLDEST);
                if part < 0.08 || age < 1 {
                    continue;
                }
                // Nothing grows into the trunk's shade.
                let light = mix(0.55, 1.0, (part * 3.0).min(1.0));
                let size = light * self.random.between(0.85, 1.12);
                left = -left;
                let ahead = direction(part);
                let across = unit(cross(ahead, above));
                let angle = wide + self.random.between(-0.15, 0.2);
                let along = add([0.0; 3], ahead, angle.cos());
                let along = add(along, across, angle.sin() * left);
                // Mostly in one plane, a little above it, and hanging when long.
                let along = add(along, above, self.random.between(-0.1, 0.22));
                let up = add(above, across, self.random.between(-0.25, 0.25));
                self.twig(age, Place::new(place(part), along, up, size), branch);
            }
            part -= step;
            age += 1;
        }
    }

    /// How long a twig of this age is, in metres.
    fn long(&self, age: u32) -> f32 {
        let twigs = self.library.iter().filter(|(twig, _)| twig.age == age);
        let ends = twigs.flat_map(|(twig, _)| twig.wood.iter().map(|wood| wood.ends[1].0[0]));
        ends.fold(0.05, f32::max)
    }

    /// Puts one of the twigs of that age somewhere.
    fn twig(&mut self, age: u32, place: Place, branch: Branch) {
        let same = self.library.iter().filter(|(twig, _)| twig.age == age);
        let count = same.clone().count();
        let number = self.random.between(0.0, count as f32) as usize;
        let Some((twig, first)) = same.clone().nth(number.min(count.max(1) - 1)) else {
            return;
        };
        let vertex = |position: Vector, facing: Vector, color, material: usize, uv| {
            // Rounded like the whole branch, and a little like the card itself.
            let round = round_normal(position, branch.ends);
            TreeVertex {
                position,
                normal: unit(add(round, facing, 0.5)),
                open_sky: 1.0,
                color,
                material: material as u8,
                uv,
                along_branch: length(add(position, branch.ends[0], -1.0)),
                moment: branch.moment,
            }
        };
        for card in &twig.cards {
            let reach = self.twigs.reach[card.plane * 2 + card.picture % 2];
            let widest = reach[0].max(reach[1]);
            let ends = [
                (card.from, card.shows[0]),
                // The very edge of a tip's picture could show its other end.
                (card.to, card.shows[1]),
            ];
            let first = self.small.vertices.len() as u32;
            for (end, along) in ends {
                // The same for cards that meet there.
                let uneven = dice(place.put(end), card.plane) * self.twigs.uneven;
                let color = [255, ((uneven * 0.5 + 0.5) * 255.0).round() as u8, 0];
                for aside in [-reach[0], reach[1]] {
                    let part = aside / (widest * 2.0);
                    let position = place.put(add(end, card.side, aside * card.size));
                    let facing = place.turn(add(card.up, card.side, part * 1.4));
                    let across = if card.mirrored { -part } else { part };
                    // Pictures repeat, but numbers below 0 can't be stored.
                    let uv = [0.5 + across, along + 1.0];
                    let material = SMALL + card.picture % 2;
                    self.small
                        .vertices
                        .push(vertex(position, facing, color, material, uv));
                }
            }
            self.small
                .indices
                .extend([0, 1, 3, 0, 3, 2].map(|corner| first + corner));
        }
        for wood in twig.wood.iter().filter(|wood| wood.thick) {
            let [from, to] = wood.ends;
            let along = unit(add(to.0, from.0, -1.0));
            let right = unit(cross(along, [0.0, 1.0, 0.1]));
            let up = cross(right, along);
            let first = self.small.vertices.len() as u32;
            for (number, (end, radius)) in [from, to].into_iter().enumerate() {
                for side in 0..3u8 {
                    let (sin, cos) = (f32::from(side) / 3.0 * TAU).sin_cos();
                    let facing = add(right.map(|part| part * cos), up, sin);
                    let position = place.put(add(end, facing, radius));
                    let uv = [f32::from(side) / 3.0, number as f32 * 0.1];
                    let facing = place.turn(facing);
                    self.small
                        .vertices
                        .push(vertex(position, facing, [128; 3], NEAR_WOOD, uv));
                }
            }
            let sides = (0..3).flat_map(|side| {
                let next = (side + 1) % 3;
                [side, next, next + 3, side, next + 3, side + 3]
            });
            self.small
                .indices
                .extend(sides.map(|corner| first + corner));
        }
        let across = SIDE / self.twigs.large_side;
        for (number, card) in twig.large.iter().enumerate() {
            let number = first + number;
            let [sheet, tile] = [number / across.pow(2), number % across.pow(2)];
            let first = self.large.vertices.len() as u32;
            for corner in [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]] {
                let [x, y] = corner;
                let position = add(add(card.corner, card.across, x), card.along, y);
                let facing = add(card.up, unit(card.across), (x - 0.5) * 0.7);
                let uv = [
                    ((tile % across) as f32 + x) / across as f32,
                    ((tile / across) as f32 + y) / across as f32,
                ];
                self.large.vertices.push(vertex(
                    place.put(position),
                    place.turn(facing),
                    [255; 3],
                    LARGE + sheet,
                    uv,
                ));
            }
            self.large
                .indices
                .extend([0, 1, 3, 0, 3, 2].map(|corner| first + corner));
        }
    }
}

/// A number from -1 to 1 for a place.
fn dice(place: Vector, plane: usize) -> f32 {
    // Rounded to 0.1 mm, so that it is the same for everything that meets there.
    let seed = place.iter().fold(plane as u64 + 1, |seed, part| {
        let step = (part * 10_000.0).round() as i64;
        (seed ^ step as u64).wrapping_mul(0x0100_0000_01B3)
    });
    Random(seed).between(-1.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::twig_file::tests::file;

    fn tree() -> TreeShape {
        let twigs = Twigs::read(&file()).unwrap();
        let library: Vec<_> = (twigs.all.iter().enumerate())
            .map(|(number, twig)| (twig, number * 2))
            .collect();
        grow(&DOUGLAS_FIRS[0], &twigs, &library)
    }

    fn is_small(vertex: &TreeVertex) -> bool {
        (SMALL..LARGE).contains(&usize::from(vertex.material))
    }

    #[test]
    fn only_the_near_mesh_has_small_cards() {
        let shape = tree();
        let [near, far] = &shape.meshes;
        assert!(near.vertices.iter().any(is_small));
        assert!(!far.vertices.iter().any(is_small));
        // Both have all the large ones: small cards change to them one by one.
        let large = |mesh: &TreeMesh| {
            let leaves = LARGE..usize::from(GROWN_BARK);
            let cards = mesh.vertices.iter().map(|vertex| vertex.material);
            cards
                .filter(|card| leaves.contains(&usize::from(*card)))
                .count()
        };
        assert!(large(far) > 1000);
        assert_eq!(large(near), large(far));
        assert!((4.8..5.4).contains(&shape.height), "{}", shape.height);
        assert!((1.2..2.2).contains(&shape.radius), "{}", shape.radius);
    }

    #[test]
    fn the_same_tree_grows_every_time() {
        assert_eq!(tree(), tree());
    }

    #[test]
    fn the_file_can_store_every_corner() {
        let shape = tree();
        for vertex in shape.meshes.iter().flat_map(|mesh| &mesh.vertices) {
            let most = render::REPEATS;
            assert!(vertex.uv.iter().all(|uv| (0.0..=most).contains(uv)));
            assert!((0.0..=1.0).contains(&vertex.moment));
            assert!((0.0..=1.0).contains(&vertex.open_sky));
            assert!(vertex.position.iter().all(|part| part.is_finite()));
            assert!((length(vertex.normal) - 1.0).abs() < 1e-3);
            assert!(vertex.along_branch <= render::LONGEST_BRANCH);
        }
    }

    #[test]
    fn small_pictures_share_a_sheet() {
        let twigs = Twigs::read(&file()).unwrap();
        let sheets = sheets(&twigs);
        assert_eq!(sheets.len(), 1);
        // The third picture belongs to the second twig. Half of it is covered, so its
        // colour is twice what the file says, and then what the game wants.
        let expected = for_game([4, 96, 48, 128]);
        assert_eq!(sheets[0][2 * 128 + 5], expected);
        // Nothing yet in the last quarter.
        assert_eq!(sheets[0][SIDE * SIDE - 1], [0; 4]);
    }
}
