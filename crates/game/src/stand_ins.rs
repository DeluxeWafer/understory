//! Crude conifers that stand in for real trees, to find out how many the
//! renderer can draw. Everything here goes once `tools/baker` grows trees.

use std::f32::consts::TAU;

use ecs::WorldPosition;
use jobs::Pool;
use render::{
    Forest, ForestData, Materials, Tree, TreeMesh, TreeModel, TreeVertex, Wind, pictures,
};
use sim::HeightMap;

use crate::fly_camera::WORLD_METRES;

/// How leaves are drawn. The benchmark compares them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    /// Cut out of a picture, or else meshes.
    pub cards: bool,
    pub depth_first: bool,
}

pub const STYLES: [(Style, &str); 4] = [
    (style(false, false), "Solid leaves"),
    (style(false, true), "Solid leaves - depth first"),
    (style(true, false), "Leaf cards"),
    (style(true, true), "Leaf cards - depth first"),
];

const fn style(cards: bool, depth_first: bool) -> Style {
    Style { cards, depth_first }
}

/// A square of trees, each somewhere on its own smaller square.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stand {
    /// Trees along each side. A multiple of 8.
    pub across: i32,
    /// Metres along each side of a tree's own square.
    pub spacing: i32,
}

/// 200,704 trees, about 200 per hectare.
pub const STAND: Stand = Stand {
    across: 448,
    spacing: 7,
};
/// 2,005,056 trees, about 160 per hectare: 11.3 of the world's 15 km.
pub const LARGE_STAND: Stand = Stand {
    across: 1416,
    spacing: 8,
};
const MODELS: u32 = 4;
/// The models' height and radius in metres. Trees are half to 1.5 times that.
const HEIGHT: f32 = 40.0;
const RADIUS: f32 = 6.5;
const TWIG_SIDE: usize = 128;
/// The materials: a single colour, and a twig that is cut out.
const PLAIN: u8 = 0;
const TWIG: u8 = 1;

/// The same tree shapes with both kinds of leaves, and one place for each tree.
pub struct StandIns {
    solid: ForestData,
    cards: ForestData,
    /// Changes with every new forest.
    version: u32,
}

impl StandIns {
    /// Plants a square of forest around a place, as far as the world reaches.
    pub fn plant(map: &HeightMap, around: &WorldPosition, version: u32, pool: &Pool) -> Self {
        // In the order of `PLAIN` and `TWIG`.
        let images = [vec![[255; 4]; TWIG_SIDE * TWIG_SIDE], twig()];
        let materials = Materials {
            images: &images,
            side: TWIG_SIDE,
            barks: &[],
            bark_size: [0; 2],
            card_sizes: None,
        };
        let trees = trees(map, around, STAND);
        let data = |cards: bool| {
            let mut models: Vec<Option<TreeModel>> = (0..MODELS).map(|_| None).collect();
            pool.for_each_chunk(&mut models, 1, |number, model| {
                model[0] = Some(conifer(number as u32, cards, &images));
            });
            let models: Vec<_> = models.into_iter().flatten().collect();
            ForestData::new(&models, &materials, &trees, pool)
        };
        Self {
            solid: data(false),
            cards: data(true),
            version,
        }
    }

    pub fn for_renderer(&self, style: Style) -> Forest<'_> {
        Forest {
            data: if style.cards {
                &self.cards
            } else {
                &self.solid
            },
            leaves_are_cards: style.cards,
            depth_first: style.depth_first,
            near_metres: [0.0; 2],
            branch_change: None,
            wind: Wind::default(),
            are_trees: true,
            leaf_colors: &[],
            version: self.version * 2 + u32::from(style.cards),
        }
    }
}

/// Numbers that look random, but are the same every time.
pub struct Random(pub u64);

impl Random {
    fn next(&mut self) -> u64 {
        // The "splitmix64" recipe.
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    /// A whole number from 0 to just below `end`.
    pub fn below(&mut self, end: i32) -> i32 {
        (((self.next() >> 32) * end as u64) >> 32) as i32
    }

    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * (self.next() >> 40) as f32 / (1 << 24) as f32
    }
}

/// The square of trees around a place, with random shapes and sizes.
pub fn trees(map: &HeightMap, around: &WorldPosition, stand: Stand) -> Vec<Tree> {
    let across = stand.across * stand.spacing;
    let [x, _, z] = around.metres();
    // Moved so that the whole square fits in the world.
    let first = [x, z].map(|middle| (middle as i32 - across / 2).clamp(0, WORLD_METRES - across));
    let blocks = stand.across / 8;
    (0..stand.across * stand.across)
        .map(|index| {
            // Every 64 that follow each other are on 8 x 8 squares, because the
            // renderer leaves out as many at once if they are out of view.
            let (block, within) = (index / 64, index % 64);
            let square = [
                block % blocks * 8 + within % 8,
                block / blocks * 8 + within / 8,
            ];
            let mut random = Random((square[1] * stand.across + square[0]) as u64);
            let corner = [0, 1].map(|axis| first[axis] + square[axis] * stand.spacing);
            let within = [0, 1].map(|_| random.between(0.0, stand.spacing as f32));
            let place = WorldPosition::from_metres(corner[0], 0.0, corner[1])
                .translated([within[0], 0.0, within[1]]);
            let [turn, size, tint, model, ..] = random.next().to_le_bytes();
            Tree {
                at: [0, 1].map(|axis| corner[axis] as f32 + within[axis]),
                ground: map.height_at(&place),
                turn,
                size,
                tint,
                model: model % MODELS as u8,
                pull: [0; 2],
            }
        })
        .collect()
}

/// A straight trunk with rings of branches.
fn conifer(seed: u32, cards: bool, images: &[Vec<[u8; 4]>]) -> TreeModel {
    let mesh = |detailed| {
        let mut maker = Maker {
            mesh: TreeMesh::default(),
            cards,
        };
        maker.conifer(&mut Random(u64::from(seed) + 1000), detailed);
        maker.mesh
    };
    let meshes = [mesh(true), mesh(false)];
    let materials = Materials {
        images,
        side: TWIG_SIDE,
        barks: &[],
        bark_size: [0; 2],
        card_sizes: None,
    };
    TreeModel {
        pictures: pictures(&meshes[0], &materials, HEIGHT, RADIUS),
        meshes,
        height: HEIGHT,
        radius: RADIUS,
    }
}

const RINGS: u32 = 26;
const BRANCHES_PER_RING: u32 = 5;
const TWIGS_PER_BRANCH: u32 = 5;
const BARK: [u8; 3] = [92, 78, 66];
const NEEDLES: [u8; 3] = [62, 92, 48];
const SHADOW: [u8; 3] = [34, 46, 28];

/// The outline of a leaf card: across from 0 to 1, and along. It leaves out the
/// empty corners of the picture.
const OUTLINE: [[f32; 2]; 8] = [
    [0.42, 0.0],
    [0.58, 0.0],
    [0.95, 0.25],
    [1.0, 0.6],
    [0.65, 1.0],
    [0.35, 1.0],
    [0.0, 0.6],
    [0.05, 0.25],
];
/// Points on each side of a twig that is a mesh.
const TEETH: u32 = 5;

type Vector = [f32; 3];

fn add(a: Vector, b: Vector, times: f32) -> Vector {
    std::array::from_fn(|axis| a[axis] + b[axis] * times)
}

fn unit(v: Vector) -> Vector {
    let length = v.iter().map(|part| part * part).sum::<f32>().sqrt();
    v.map(|part| part / length)
}

/// How long branches are at a height, with 0 at the lowest and 1 at the top.
fn reach(up: f32) -> f32 {
    0.4 + (RADIUS - 1.6) * (1.0 - up).powf(0.8)
}

struct Maker {
    mesh: TreeMesh,
    cards: bool,
}

impl Maker {
    fn conifer(&mut self, random: &mut Random, detailed: bool) {
        let crown = HEIGHT * random.between(0.12, 0.3);
        let sides = if detailed { 8 } else { 5 };
        let top = [0.0, HEIGHT * 0.98, 0.0];
        self.tube([0.0; 3], top, [0.55, 0.03], sides, BARK);
        // A dark cone inside, so that the sky doesn't shine through everywhere.
        let start = [0.0, crown + 1.0, 0.0];
        self.tube(start, top, [reach(0.0) * 0.4, 0.05], sides, SHADOW);
        for ring in 0..RINGS {
            let up = ring as f32 / (RINGS - 1) as f32;
            let height = crown + (HEIGHT * 0.95 - crown) * up;
            for branch in 0..BRANCHES_PER_RING {
                let turn = (branch as f32 + random.between(0.2, 0.8)) / BRANCHES_PER_RING as f32;
                let (sin, cos) = (turn * TAU + ring as f32 * 0.7).sin_cos();
                let length = reach(up) * random.between(0.75, 1.0);
                // Low branches hang, high ones reach up.
                let rise = up * 0.7 - 0.35 + random.between(-0.1, 0.1);
                let along = unit([cos, rise, sin]);
                let across = [-sin, 0.0, cos];
                let from = [0.0, height + random.between(-0.4, 0.4), 0.0];
                if !detailed {
                    let start = add(from, along, length * 0.1);
                    self.twig(start, along, across, [length * 0.65, length * 0.95]);
                    continue;
                }
                let thick = 0.02 + length * 0.012;
                self.tube(from, add(from, along, length * 0.9), [thick, 0.01], 3, BARK);
                for twig in 0..TWIGS_PER_BRANCH {
                    let part = (twig as f32 + 0.8) / TWIGS_PER_BRANCH as f32;
                    // To the left and right in turn, and the last one ahead.
                    let aside = match twig {
                        4 => 0.0,
                        _ if twig % 2 == 0 => 0.7,
                        _ => -0.7,
                    };
                    let along = unit(add(along, across, aside));
                    let across = unit([along[2], random.between(-0.4, 0.4), -along[0]]);
                    let long = 0.35 + length * random.between(0.3, 0.42);
                    let start = add(from, along, 0.0);
                    let start = add(start, unit([cos, rise, sin]), length * part * 0.8);
                    self.twig(start, along, across, [long * 0.7, long]);
                }
            }
        }
    }

    /// Wood from one place to another, with its radius at both ends.
    fn tube(&mut self, from: Vector, to: Vector, radii: [f32; 2], sides: u32, color: [u8; 3]) {
        let along = unit(add(to, from, -1.0));
        // Any direction across will do.
        let helper = if along[1].abs() > 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let cross = |a: Vector, b: Vector| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let right = unit(cross(along, helper));
        let up = cross(right, along);
        let first = self.mesh.vertices.len() as u32;
        for side in 0..sides {
            let (sin, cos) = (side as f32 / sides as f32 * TAU).sin_cos();
            let normal: Vector = std::array::from_fn(|axis| right[axis] * cos + up[axis] * sin);
            for (end, radius) in [from, to].into_iter().zip(radii) {
                self.mesh.vertices.push(TreeVertex {
                    position: add(end, normal, radius),
                    normal,
                    open_sky: 0.6,
                    color,
                    material: PLAIN,
                    uv: [0.0; 2],
                    // 0 for the trunk, which goes straight up.
                    along_branch: end[0].hypot(end[2]),
                    moment: 0.0,
                });
            }
            let (here, next) = (first + side * 2, first + (side + 1) % sides * 2);
            let corners = [here, next, next + 1, here, next + 1, here + 1];
            self.mesh.indices.extend(corners);
        }
    }

    /// `size` is its width and length.
    fn twig(&mut self, from: Vector, along: Vector, across: Vector, size: [f32; 2]) {
        let first = self.mesh.vertices.len() as u32;
        let material = if self.cards { TWIG } else { PLAIN };
        let mut corner = |[u, v]: [f32; 2]| {
            let middle = add(from, along, v * size[1]);
            let position = add(middle, across, (u - 0.5) * size[0]);
            let [x, y, z] = position;
            let away = x.hypot(z);
            let up = ((y / HEIGHT - 0.2) / 0.8).clamp(0.0, 1.0);
            self.mesh.vertices.push(TreeVertex {
                position,
                normal: unit([x, away * 0.5 + 0.1, z]),
                // Little light reaches the trunk.
                open_sky: (0.25 + 0.75 * away / reach(up)).min(1.0),
                color: NEEDLES,
                material,
                uv: [u, v],
                along_branch: away,
                moment: 0.0,
            });
        };
        if self.cards {
            OUTLINE.into_iter().for_each(&mut corner);
            let fan = (1..OUTLINE.len() as u32 - 1).flat_map(|i| [first, first + i, first + i + 1]);
            self.mesh.indices.extend(fan);
            return;
        }
        // A stalk, with a tooth from each piece of it to both sides.
        for step in 0..=TEETH {
            corner([0.5, step as f32 / TEETH as f32]);
        }
        for tooth in 0..TEETH {
            let along = (tooth as f32 + 1.6) / TEETH as f32;
            let wide = 0.5 - 0.35 * (along - 0.5).abs();
            corner([0.5 - wide, along.min(1.0)]);
            corner([0.5 + wide, along.min(1.0)]);
        }
        for tooth in 0..TEETH {
            let stalk = first + tooth;
            let tips = first + TEETH + 1 + tooth * 2;
            let corners = [stalk, stalk + 1, tips, stalk, tips + 1, stalk + 1];
            self.mesh.indices.extend(corners);
        }
    }
}

/// A stalk with side twigs, and needles on all of them.
fn twig() -> Vec<[u8; 4]> {
    let mut lines = vec![[0.5, 0.0, 0.5, 0.97]];
    for step in 0..9 {
        let from = 0.04 + step as f32 * 0.09;
        let wide = 0.46 - 0.4 * (from - 0.3).abs();
        for side in [-1.0, 1.0] {
            lines.push([0.5, from, 0.5 + side * wide, (from + wide * 0.55).min(0.98)]);
        }
    }
    let pixel = |index: usize| {
        let [x, y] = [index % TWIG_SIDE, index / TWIG_SIDE]
            .map(|place| (place as f32 + 0.5) / TWIG_SIDE as f32);
        let mut covered = false;
        for [from_x, from_y, to_x, to_y] in &lines {
            let (long_x, long_y) = (to_x - from_x, to_y - from_y);
            let length = long_x.hypot(long_y);
            let along = ((x - from_x) * long_x + (y - from_y) * long_y) / length;
            let beside = ((x - from_x) * long_y - (y - from_y) * long_x).abs() / length;
            let near_end = (length - along).min(0.034);
            // Needles lean forwards.
            let needle = ((along - beside * 0.6) * 38.0).rem_euclid(1.0) < 0.6;
            covered |= along >= 0.0 && beside < near_end && (beside < 0.008 || needle);
        }
        let shine = 185 + ((x * 91.0).sin() * (y * 73.0).sin() * 60.0) as u8;
        [shine, shine, shine, if covered { 255 } else { 0 }]
    };
    (0..TWIG_SIDE * TWIG_SIDE).map(pixel).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world;

    #[test]
    fn meshes_fit_the_size_that_culling_uses() {
        let images = [vec![[255; 4]; TWIG_SIDE * TWIG_SIDE], twig()];
        for cards in [false, true] {
            for seed in 0..MODELS {
                let model = conifer(seed, cards, &images);
                for mesh in &model.meshes {
                    for vertex in &mesh.vertices {
                        let [x, y, z] = vertex.position;
                        assert!(x.hypot(z) <= RADIUS, "{x} {z}");
                        assert!((-0.1..=HEIGHT).contains(&y), "{y}");
                    }
                    let last = mesh.vertices.len() as u32;
                    assert!(mesh.indices.iter().all(|index| *index < last));
                }
                let [near, middle] = [0, 1].map(|level| model.meshes[level].indices.len() / 3);
                assert!(near > middle * 4, "{near} {middle}");
            }
        }
    }

    #[test]
    fn two_hundred_thousand_trees_stand_on_the_ground_inside_the_world() {
        let map = world::make(jobs::background());
        let corner = WorldPosition::from_metres(WORLD_METRES, 0.0, 0);
        let trees = trees(&map, &corner, STAND);
        assert!(trees.len() >= 200_000);
        for tree in trees.iter().step_by(997) {
            let [x, z] = tree.at;
            assert!(x >= 0.0 && z >= 0.0 && x <= WORLD_METRES as f32);
            let place = WorldPosition::from_metres(x as i32, 0.0, z as i32);
            assert!((map.height_at(&place) - tree.ground).abs() < 10.0);
        }
        assert_eq!(
            trees,
            super::trees(&map, &corner, STAND),
            "the same every time"
        );
    }
}
