//! What a forest is made of: models, trees, the colours of leaves and the wind, how many of
//! them there can be, and from how far away each level of detail is used.

use crate::{impostor::Pictures, mesh::TreeMesh};

/// One shape that many trees share.
pub struct TreeModel {
    /// With every twig, and simpler.
    pub meshes: [TreeMesh; 2],
    /// [`Pictures::none`] for what is never drawn as one.
    pub pictures: Pictures,
    /// Metres.
    pub height: f32,
    /// Of the widest part, from the trunk.
    pub radius: f32,
}

/// A tree in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tree {
    /// Metres from the corner of the world along x and z.
    pub at: [f32; 2],
    /// The height of the ground in metres.
    pub ground: f32,
    /// 256 steps for a whole turn.
    pub turn: u8,
    /// From 0 for half as large as the model, to 255 for 1.5 times.
    pub size: u8,
    /// From bluish and dark to yellowish and light.
    pub tint: u8,
    /// Its number in the models of the [`crate::ForestData`].
    pub model: u8,
    /// Which way wind and light have pulled it while it grew, along x and z. It
    /// leans that way, and has longer branches there. At most 7 long.
    pub pull: [i8; 2],
    pub foot: Foot,
}

/// How a tree stands on a slope. All 0 on level ground, and for things on the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Foot {
    /// Metres down for each metre along the model's -x axis, in steps of 0.04. At most 31.
    pub slope: u8,
    /// How much the trunk bulges out downhill, from 0 to 7. The slope makes it larger.
    pub belly: u8,
}

/// Says how much of the upper side of a rock or a log is below moss, from 0 to 1, or `None` for the
/// moss of its model. If a forest has [`crate::Forest::moss`], this has to be called for all of its
/// things. It is kept in the last bits of `ground`, which moves a thing by less than 4 mm.
pub fn set_moss(thing: &mut Tree, cover: Option<f32>) {
    let steps = cover.map_or(0, |cover| {
        1 + (cover.clamp(0.0, 1.0) * MOSS_STEPS + 0.5) as u32
    });
    thing.ground = f32::from_bits(thing.ground.to_bits() & !31 | steps);
}

/// What [`set_moss`] has said.
pub fn moss_of(thing: &Tree) -> Option<f32> {
    let steps = thing.ground.to_bits() & 31;
    (steps > 0).then(|| (steps - 1) as f32 / MOSS_STEPS)
}

/// Must match trees.wgsl.
const MOSS_STEPS: f32 = 30.0;

/// What to use as [`Tree::pull`] for things on the ground that lie on a slope: metres
/// up for each metre along the x axis of the model, from -1.2 to 1.2.
pub fn tilt(slope: f32) -> [i8; 2] {
    // Eight bits, of which each half goes where a pull has a number. Must match `tilt`
    // in trees.wgsl.
    let steps = (slope.clamp(-1.2, 1.2) * 100.0).round() as i8;
    [(steps << 4) >> 4, steps >> 4]
}

/// What to multiply the colours of a model's leaves with: 1 changes nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeafColors {
    /// Where a twig begins, and at its tip.
    pub near_branch: [f32; 3],
    pub tips: [f32; 3],
    /// At the top of the tree, and how much of it there is, from 0 to 1. Less
    /// further down.
    pub top: [f32; 3],
    pub top_share: f32,
}

impl Default for LeafColors {
    fn default() -> Self {
        Self {
            near_branch: [1.0; 3],
            tips: [1.0; 3],
            top: [1.0; 3],
            top_share: 0.0,
        }
    }
}

/// How much a colour belongs to a leaf and not to wood: leaves are green. Must
/// match `leaf_share` in trees.wgsl.
fn leaf_share([red, green, _]: [f32; 3]) -> f32 {
    ((green / red.max(1e-4) - 1.1) * 5.0).clamp(0.0, 1.0)
}

/// The average colour of the leaves in some pictures, as a colour picker shows
/// it. `None` without any leaves.
pub fn leaf_color(images: &[Vec<[u8; 4]>]) -> Option<[u8; 3]> {
    let mut sum = [0.0f64; 3];
    let mut weights = 0.0;
    let pixels = images.iter().flatten().filter(|pixel| pixel[3] >= 128);
    for [red, green, blue, _] in pixels {
        // Out of the square root, or averages get too dark.
        let color = [red, green, blue].map(|part| (f32::from(*part) / 255.0).powi(2));
        let share = f64::from(leaf_share(color));
        weights += share;
        for (sum, part) in sum.iter_mut().zip(color) {
            *sum += f64::from(part) * share;
        }
    }
    let average = |sum: f64| ((sum / weights).sqrt() * 255.0).round() as u8;
    (weights > 0.0).then(|| sum.map(average))
}

/// The wind in the trees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wind {
    /// Which way it blows, along x and z. 0 long for still air, 1 for a storm.
    pub towards: [f32; 2],
    /// Goes from 0 to [`Wind::CYCLE`] and then starts again.
    pub seconds: f32,
}

impl Wind {
    /// Must match `WIND_CYCLE` in trees.wgsl.
    pub const CYCLE: f32 = 600.0;
}

/// Must match `models` in tree_data.wgsl, `MODELS` in choose_branches.wgsl, and that and
/// `LISTS` in choose_trees.wgsl: a test compares them. A tree has 7 bits for the number of
/// its model, so there can't be more than 128. Every GPU has room for 256 images in one
/// array, and a model with pictures takes [`crate::impostor::ROWS`] of them: at most 85 can
/// have any.
pub const MAX_MODELS: usize = 96;

/// Must match `LEVELS` in choose_trees.wgsl. The last one is the picture.
pub(crate) const LEVELS: usize = 3;
/// Trees at least this tall in the picture, in pixels, are drawn with every
/// twig, or with the simpler mesh.
pub(crate) const NEAR_PIXELS: f32 = 700.0;
pub(crate) const MIDDLE_PIXELS: f32 = 180.0;
/// Around those sizes, over this part of them, trees fade to the next level.
pub const FADE: f32 = 0.16;
/// Things on the ground end at this many metres, and 50 more for each metre of their height.
/// Must match tree_data.wgsl.
pub const LOW_ENDS: f32 = 25.0;
/// Must match `BLOCK` in choose_trees.wgsl.
pub(crate) const BLOCK: usize = 64;
/// As many blocks as one dispatch can have on every GPU.
pub const MAX_TREES: usize = 65_535 * BLOCK;
/// Must match `Forest` in tree_data.wgsl.
pub(crate) const FOREST_BYTES: usize = 4 * 16 + MAX_MODELS * (16 + 48 + 16 + 4) + 64;
/// Must match `Draw` in choose_trees.wgsl.
pub(crate) const DRAW_BYTES: usize = 20;

const TREE_BYTES: usize = 16;

pub(crate) fn tree_bytes(tree: &Tree) -> [u8; TREE_BYTES] {
    let mut bytes = [0; TREE_BYTES];
    let foot = u32::from(tree.foot.belly.min(7)) << 5 | u32::from(tree.foot.slope.min(31));
    // There is no other room left for it than the last 8 bits of the height. That moves a
    // tree up or down by at most 3 cm. Must match `slope` in tree_data.wgsl.
    let ground = if foot == 0 {
        tree.ground
    } else {
        f32::from_bits(tree.ground.to_bits() & !255 | foot)
    };
    let numbers = [tree.at[0], ground, tree.at[1]].map(f32::to_le_bytes);
    bytes[..12].copy_from_slice(numbers.as_flattened());
    // Turns, sizes and tints are rounded, to make room for the rest. A size changes by at
    // most 0.4% of the model's.
    let [x, z] = tree.pull.map(|part| u32::from(part as u8 & 15));
    let look = u32::from(tree.turn >> 2)
        | u32::from(tree.size >> 1) << 6
        | u32::from(tree.tint >> 4) << 13
        | x << 17
        | z << 21
        | u32::from(tree.model) << 25;
    bytes[12..].copy_from_slice(&look.to_le_bytes());
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{LONGEST_BRANCH, REPEATS, TreeVertex, vertex_bytes};

    #[test]
    fn the_colour_of_leaves_leaves_out_wood_and_holes() {
        let [leaf, bark, hole] = [[70, 100, 50, 255], [110, 95, 80, 255], [0, 255, 0, 0]];
        assert_eq!(leaf_color(&[vec![leaf, bark, hole]]), Some([70, 100, 50]));
        assert_eq!(leaf_color(&[vec![bark, hole]]), None);
        // Averages are of light, so a bit brighter than those of the numbers.
        let light = [140, 200, 100, 255];
        let [_, green, _] = leaf_color(&[vec![leaf], vec![light]]).unwrap();
        assert_eq!(green, 158);
    }

    /// One shader with another number took all trees with branches out of the forest, and
    /// nothing said so.
    #[test]
    fn all_shaders_have_room_for_as_many_models() {
        let [choose, branches, data] = [
            include_str!("choose_trees.wgsl"),
            include_str!("choose_branches.wgsl"),
            include_str!("tree_data.wgsl"),
        ];
        let models = format!("const MODELS = {MAX_MODELS}u;");
        assert!(choose.contains(&models) && branches.contains(&models));
        assert!(branches.contains("tree_draws[(MODELS + "));
        let lists = format!("const LISTS = {}u;", MAX_MODELS * LEVELS);
        assert!(choose.contains(&lists));
        for name in ["Model", "LeafColors", "Change"] {
            let array = format!("array<{name}, {MAX_MODELS}>");
            assert!(data.contains(&array), "{array}");
        }
    }

    #[test]
    fn moss_survives_the_way_to_the_gpu() {
        let shader = include_str!("trees.wgsl");
        assert_eq!(crate::tests::constant(shader, "MOSS_STEPS"), MOSS_STEPS);
        let mut thing = Tree {
            at: [1.0, 2.0],
            ground: 1234.567,
            turn: 0,
            size: 128,
            tint: 128,
            model: 3,
            pull: [0; 2],
            foot: Foot::default(),
        };
        for cover in [0.0, 0.1, 0.5, 1.0] {
            set_moss(&mut thing, Some(cover));
            assert!((moss_of(&thing).unwrap() - cover).abs() <= 0.5 / MOSS_STEPS + 1e-6);
            assert!((thing.ground - 1234.567).abs() < 0.004);
            // The shader reads it from there.
            assert_eq!(
                tree_bytes(&thing)[4] & 31,
                thing.ground.to_bits() as u8 & 31
            );
        }
        set_moss(&mut thing, None);
        assert_eq!(moss_of(&thing), None);
    }

    #[test]
    fn a_tilt_survives_the_way_to_the_gpu() {
        for steps in -120..=120 {
            let tree = Tree {
                at: [0.0; 2],
                ground: 0.0,
                turn: 255,
                size: 255,
                tint: 255,
                model: 63,
                pull: tilt(steps as f32 / 100.0),
                foot: Foot::default(),
            };
            let bytes = tree_bytes(&tree);
            let look = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
            // As in trees.wgsl.
            assert_eq!((look << 7) as i32 >> 24, steps);
        }
    }

    #[test]
    fn trees_and_corners_are_laid_out_as_the_shaders_expect() {
        let tree = Tree {
            at: [1.0, 3.0],
            ground: 2.0,
            turn: 4,
            size: 11,
            tint: 6 << 4,
            model: 101,
            pull: [-3, 7],
            foot: Foot::default(),
        };
        let bytes = tree_bytes(&tree);
        assert_eq!(bytes[..4], 1.0f32.to_le_bytes());
        assert_eq!(bytes[4..8], 2.0f32.to_le_bytes());
        // Read like in tree_data.wgsl and trees.wgsl.
        let look = u32::from_le_bytes(bytes[12..].try_into().unwrap());
        assert_eq!([(look & 63) * 4, look >> 6 & 127], [4, 5]);
        assert_eq!([look >> 13 & 15, look >> 25], [6, 101]);
        let pull = [look << 11, look << 7].map(|bits| bits as i32 >> 28);
        assert_eq!(pull, [-3, 7]);
        const { assert!(MAX_MODELS <= 128) };
        let vertex = TreeVertex {
            position: [1.0, 2.0, 3.0],
            normal: [0.0, -1.0, 1.0],
            open_sky: 1.0,
            color: [10, 20, 30],
            material: 3,
            uv: [0.0, REPEATS],
            along_branch: LONGEST_BRANCH,
            moment: 0.0,
        };
        let bytes = vertex_bytes(&vertex);
        assert_eq!(bytes[8..12], 3.0f32.to_le_bytes());
        assert_eq!(
            bytes[12..],
            [
                0, 129, 127, 127, 10, 20, 30, 3, 0, 0, 255, 255, 255, 255, 0, 0
            ]
        );
    }

    #[test]
    fn the_shaders_have_the_same_numbers() {
        let [choose, data, draw] = [
            include_str!("choose_trees.wgsl"),
            include_str!("tree_data.wgsl"),
            include_str!("trees.wgsl"),
        ];
        for (shader, name, expected) in [
            (choose, "LEVELS", LEVELS as f32),
            (choose, "BLOCK", BLOCK as f32),
            (data, "LOW_ENDS", LOW_ENDS),
            (data, "WIND_CYCLE", Wind::CYCLE),
            (draw, "REPEATS", REPEATS),
            (draw, "LONGEST_BRANCH", LONGEST_BRANCH),
        ] {
            assert_eq!(crate::tests::constant(shader, name), expected, "{name}");
        }
    }
}
