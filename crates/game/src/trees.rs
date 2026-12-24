//! Trees from the baker, planted where `forest.rs` says or to look at them.

use std::time::Instant;

use ecs::WorldPosition;
use jobs::Pool;
use render::{
    Forest, ForestData, LeafColors, Materials, Species, Tree, TreeModel, Wind, leaf_color, pictures,
};
use sim::{GroundMaps, HeightMap};

use crate::{
    forest as natural,
    leaf_colors::{Color, Palette},
    stand_ins::{self, Random, Stand},
};

/// Made by `baker trees`: see `tools/baker/src/species.rs`.
pub const SPECIES: [(&str, &[u8]); 8] = [
    (
        "Douglas-fir",
        include_bytes!("../../../assets/douglas_fir.trees"),
    ),
    (
        "Western hemlock",
        include_bytes!("../../../assets/western_hemlock.trees"),
    ),
    (
        "Pacific silver fir",
        include_bytes!("../../../assets/pacific_silver_fir.trees"),
    ),
    (
        "Western redcedar",
        include_bytes!("../../../assets/western_redcedar.trees"),
    ),
    (
        "Noble fir",
        include_bytes!("../../../assets/noble_fir.trees"),
    ),
    (
        "Mountain hemlock",
        include_bytes!("../../../assets/mountain_hemlock.trees"),
    ),
    (
        "Red alder",
        include_bytes!("../../../assets/red_alder.trees"),
    ),
    (
        "Vine maple",
        include_bytes!("../../../assets/vine_maple.trees"),
    ),
];
const DOUGLAS_FIR: usize = 0;

/// How strongly the wind blows on an ordinary day, from 0 to 1.
pub const BREEZE: f32 = 0.3;

/// The wind at a moment, given how much time has passed. It comes from the west
/// and a little from the north.
pub fn wind(strength: f32, seconds: f64) -> Wind {
    Wind {
        towards: [strength * 0.96, strength * 0.28],
        // Before rounding, so that it stays smooth after many hours.
        seconds: (seconds % f64::from(Wind::CYCLE)) as f32,
    }
}

/// How many of every 1000 Douglas-firs have each shape: from a sapling to an old
/// giant, then a dead one, three whose top has folded over, two young dead ones
/// and a stump. Ales's estimate for folded ones: 0.5 to 1% are fresh, and about
/// 5% are dead.
const SHARES: [u8; 14] = [130, 145, 195, 160, 105, 75, 40, 45, 8, 26, 26, 25, 15, 5];

/// Where to plant them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Every species where it belongs, in the whole world.
    World,
    /// Many Douglas-firs, around the camera.
    Firs(Stand),
    /// Every shape of one of the `SPECIES`, side by side in front of the camera.
    Row(usize),
    /// Young Douglas-firs with more volume. See [`VOLUME_FILE`].
    Volume(VolumeView),
}

/// Trees to judge, in ways that give them more volume: see "Better conifers" in
/// docs/TREES.md. Not part of the game, so not in the repository either.
pub const VOLUME_FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/experiments/volume.trees"
);
/// What makes that file.
pub const VOLUME_COMMAND: &str = "cargo run --release -p baker volume assets/experiments";

/// Which of the ways to use: H, I, and C with D. A is `Forest::near_metres`.
pub type Ways = [bool; 3];
/// How many trees there are for each combination: 5, 18 and 64 m tall.
const VOLUME_TREES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeView {
    /// Many young trees, around the camera.
    Grove(Ways),
    /// Trees in front of the camera: as in the forest, with H, with I, with both,
    /// and with everything.
    SideBySide,
}

/// The first shape of a combination in the file. Must match `volume::bake` in the
/// baker.
fn volume_shape(ways: Ways) -> usize {
    let bits = (0..3).map(|bit| usize::from(ways[bit]) << bit);
    bits.sum::<usize>() * VOLUME_TREES
}

/// Trees that have been planted.
pub struct Grown {
    data: ForestData,
    /// Changes with every new forest.
    version: u32,
    /// The species of every model, as a number in `SPECIES`.
    model_species: Vec<usize>,
    /// For every model.
    leaf_colors: Vec<LeafColors>,
    /// The average colour of the leaves in the pictures of a species, for those
    /// that are here.
    pub leaf_averages: [Option<Color>; SPECIES.len()],
}

impl Grown {
    /// `yaw` is where the camera looks. Takes a while.
    pub fn plant(
        map: &HeightMap,
        ground: &GroundMaps,
        around: &WorldPosition,
        yaw: f32,
        layout: Layout,
        version: u32,
        pool: &Pool,
    ) -> Self {
        let start = Instant::now();
        let numbers = match layout {
            Layout::World => (0..SPECIES.len()).collect(),
            Layout::Firs(_) | Layout::Volume(_) => vec![DOUGLAS_FIR],
            Layout::Row(species) => vec![species],
        };
        let (models, trees) = match layout {
            Layout::World => {
                let trees = natural::grow(map, ground, pool);
                log::info!("the forest's hash is {:#X}", natural::hash(&trees));
                (load(read(&numbers), pool), trees)
            }
            Layout::Firs(stand) => (load(read(&numbers), pool), forest(map, around, stand)),
            Layout::Row(_) => {
                let models = load(read(&numbers), pool);
                let trees = row(map, around, yaw, &models.models);
                (models, trees)
            }
            Layout::Volume(view) => {
                let models = load(vec![volume_species(view)], pool);
                let trees = match view {
                    VolumeView::Grove(_) => grove(map, around),
                    VolumeView::SideBySide => sets(map, around, yaw, models.models.len()),
                };
                (models, trees)
            }
        };
        let materials = Materials {
            images: &models.images,
            side: models.image_side,
        };
        let data = ForestData::new(&models.models, &materials, &trees, pool);
        let seconds = start.elapsed().as_secs_f32();
        log::info!("{} trees ready after {seconds:.2} s", trees.len());
        let mut leaf_averages = [None; SPECIES.len()];
        for (number, average) in numbers.iter().zip(&models.leaf_averages) {
            leaf_averages[*number] = *average;
        }
        let model_species = models.species.iter().map(|species| numbers[*species]);
        let mut grown = Self {
            data,
            version,
            model_species: model_species.collect(),
            leaf_colors: vec![LeafColors::default(); models.models.len()],
            leaf_averages,
        };
        grown.color_leaves(&Palette::saved());
        grown
    }

    pub fn color_leaves(&mut self, palette: &Palette) {
        for (colors, species) in self.leaf_colors.iter_mut().zip(&self.model_species) {
            *colors = palette.for_renderer(*species, self.leaf_averages[*species]);
        }
    }

    pub fn for_renderer(&self, depth_first: bool) -> Forest<'_> {
        Forest {
            data: &self.data,
            leaves_are_cards: true,
            depth_first,
            near_metres: 0.0,
            wind: Wind::default(),
            leaf_colors: &self.leaf_colors,
            version: self.version,
        }
    }
}

/// The shapes of several species, one after the other.
struct Models {
    models: Vec<TreeModel>,
    /// Which of the species every model belongs to.
    species: Vec<usize>,
    /// For every species.
    leaf_averages: Vec<Option<Color>>,
    images: Vec<Vec<[u8; 4]>>,
    image_side: usize,
}

fn read(species: &[usize]) -> Vec<Species> {
    let read = |number: &usize| Species::read(SPECIES[*number].1);
    let species: Result<_, _> = species.iter().map(read).collect();
    species.expect("the tree file is damaged")
}

/// The trees of the experiment that are needed. Two of the game's own if the
/// file can't be read: the panel checks that it is there.
fn volume_species(view: VolumeView) -> Species {
    let file = std::fs::read(VOLUME_FILE).unwrap_or_default();
    let mut all = match Species::read(&file) {
        Ok(all) if all.shapes.len() == 8 * VOLUME_TREES => all,
        other => {
            log::error!("can't use {VOLUME_FILE}: {:?}", other.err());
            let mut firs = read(&[DOUGLAS_FIR]).remove(0);
            firs.shapes.truncate(VOLUME_TREES);
            return firs;
        }
    };
    let ways = match view {
        VolumeView::Grove(ways) => vec![ways],
        VolumeView::SideBySide => vec![
            [false; 3],
            [true, false, false],
            [false, true, false],
            [true, true, false],
            [true; 3],
        ],
    };
    let shapes = ways.into_iter().flat_map(|ways| {
        let first = volume_shape(ways);
        first..first + VOLUME_TREES
    });
    all.shapes = shapes
        .map(|shape| std::mem::take(&mut all.shapes[shape]))
        .collect();
    all
}

/// Combines species, and draws their pictures.
fn load(species: Vec<Species>, pool: &Pool) -> Models {
    let mut images = Vec::new();
    let mut shapes = Vec::new();
    let mut image_side = 0;
    let mut leaf_averages = Vec::new();
    let mut model_species = Vec::new();
    for (number, mut species) in species.into_iter().enumerate() {
        leaf_averages.push(leaf_color(&species.images));
        model_species.extend(species.shapes.iter().map(|_| number));
        // Its images come after those of the species before.
        let first = images.len() as u8;
        for shape in &mut species.shapes {
            for vertex in shape.meshes.iter_mut().flat_map(|mesh| &mut mesh.vertices) {
                vertex.material += first;
            }
        }
        images.append(&mut species.images);
        assert!(image_side == 0 || image_side == species.image_side);
        image_side = species.image_side;
        shapes.extend(species.shapes.into_iter().map(|shape| (shape, None)));
    }
    let materials = Materials {
        images: &images,
        side: image_side,
    };
    pool.for_each_chunk(&mut shapes, 1, |_, both| {
        let (shape, model) = &mut both[0];
        let (height, radius) = (shape.height, shape.radius);
        *model = Some(TreeModel {
            pictures: pictures(&shape.meshes[0], &materials, height, radius),
            meshes: std::mem::take(&mut shape.meshes),
            height,
            radius,
        });
    });
    Models {
        models: shapes.into_iter().filter_map(|(_, model)| model).collect(),
        species: model_species,
        leaf_averages,
        images,
        image_side,
    }
}

fn forest(map: &HeightMap, around: &WorldPosition, stand: Stand) -> Vec<Tree> {
    let mut trees = stand_ins::trees(map, around, stand);
    for (index, tree) in trees.iter_mut().enumerate() {
        let mut random = Random(index as u64 + 1_000_000);
        let luck = random.between(0.0, 1000.0);
        let mut sum = 0.0;
        let shape = SHARES.iter().position(|share| {
            sum += f32::from(*share);
            luck < sum
        });
        tree.model = shape.unwrap_or(0) as u8;
        // From 0.85 to 1.15 times the size of the model.
        tree.size = random.between(90.0, 166.0) as u8;
        tree.tint = random.between(70.0, 180.0) as u8;
    }
    trees
}

/// Young trees of both sizes with some old ones between them, 4 m apart on
/// average, with room for the camera.
fn grove(map: &HeightMap, around: &WorldPosition) -> Vec<Tree> {
    const SIDE: i32 = 30;
    const APART: f32 = 4.0;
    let mut random = Random(7);
    let squares = (0..SIDE * SIDE).map(|index| [index % SIDE, index / SIDE]);
    let trees = squares.filter_map(|square| {
        let [x, z] = square.map(|at| {
            let middle = (at - SIDE / 2) as f32 * APART;
            middle + random.between(-1.6, 1.6)
        });
        let [model, turn, size, tint] =
            [1.0, 256.0, 1.0, 1.0].map(|most| random.between(0.0, most));
        let model = match model {
            ..0.45 => 0,
            0.45..0.88 => 1,
            _ => 2,
        };
        if x.hypot(z) < 5.0 {
            return None;
        }
        let place = around.translated([x, 0.0, z]);
        let ground = map.height_at(&place);
        let [x, _, z] = place.metres();
        Some(Tree {
            at: [x as f32, z as f32],
            ground,
            turn: turn as u8,
            size: 100 + (size * 60.0) as u8,
            tint: 80 + (tint * 90.0) as u8,
            model,
        })
    });
    trees.collect()
}

fn row(map: &HeightMap, from: &WorldPosition, yaw: f32, models: &[TreeModel]) -> Vec<Tree> {
    let mut across = 0.0;
    let mut places: Vec<f32> = Vec::new();
    for model in models {
        across += model.radius + 1.0;
        places.push(across);
        across += model.radius + 1.0;
    }
    // Far enough away to see all of them, and the tallest up to its top.
    let tallest = models.iter().map(|model| model.height).fold(0.0, f32::max);
    let away = (across * 0.65).max(tallest * 1.1);
    places
        .iter()
        .enumerate()
        .map(|(model, place)| in_front(map, from, yaw, [place - across / 2.0, away], model as u8))
        .collect()
}

/// Every third model is an old tree. The two smaller ones that belong to it stand
/// in front of it.
fn sets(map: &HeightMap, from: &WorldPosition, yaw: f32, models: usize) -> Vec<Tree> {
    let trees = (0..models).map(|model| {
        // How far apart, and how far from the camera.
        // Side by side as seen from the camera, to see all three.
        let views = [[3.8, 11.0, 1.2], [9.0, 26.0, -1.6], [21.0, 60.0, 3.0]];
        let [apart, away, aside] = views[model % VOLUME_TREES];
        let sets = models / VOLUME_TREES;
        let place = (model / VOLUME_TREES) as f32 - (sets - 1) as f32 / 2.0;
        in_front(map, from, yaw, [place * apart + aside, away], model as u8)
    });
    trees.collect()
}

/// A tree as large as its model, so far to the right of the camera and so far
/// ahead of it.
fn in_front(
    map: &HeightMap,
    from: &WorldPosition,
    yaw: f32,
    [right, ahead]: [f32; 2],
    model: u8,
) -> Tree {
    // The camera looks along (-sin, -cos), and its right is (cos, -sin).
    let (sin, cos) = yaw.sin_cos();
    let [x, z] = [right * cos - ahead * sin, -right * sin - ahead * cos];
    let place = from.translated([x, 0.0, z]);
    let [x, _, z] = place.metres();
    Tree {
        at: [x as f32, z as f32],
        ground: map.height_at(&place),
        turn: 0,
        size: 128,
        tint: 128,
        model,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        stand_ins::{LARGE_STAND, STAND},
        world,
    };

    #[test]
    fn wind_stays_smooth_after_many_hours() {
        let late = 600.0 * 1000.0;
        assert_eq!(wind(0.5, late + 1.0).seconds, 1.0);
        // One frame later.
        let step = wind(0.5, late + 1.0 + 1.0 / 60.0).seconds - 1.0;
        assert!((step - 1.0 / 60.0).abs() < 1e-5, "{step}");
        assert_eq!(wind(0.0, 5.0).towards, [0.0; 2]);
    }

    #[test]
    fn a_grove_leaves_room_for_the_camera() {
        let map = world::make(jobs::background());
        let middle = WorldPosition::from_metres(7000, 0.0, 7000);
        let trees = grove(&map, &middle);
        assert!(trees.len() > 850);
        let away = |tree: &Tree| (tree.at[0] - 7000.0).hypot(tree.at[1] - 7000.0);
        assert!(trees.iter().all(|tree| away(tree) > 4.9));
        assert!((0..3).all(|model| trees.iter().any(|tree| tree.model == model)));
        // In front of a camera that looks west, from its left to its right.
        let sets = sets(&map, &middle, std::f32::consts::FRAC_PI_2, 15);
        assert!(sets.iter().all(|tree| tree.at[0] < 6990.0));
        let large = sets.iter().skip(1).step_by(3);
        assert!(large.is_sorted_by(|a, b| a.at[1] > b.at[1] && a.model < b.model));
        // Every combination has its own shapes.
        let all = (0..8).map(|bits| volume_shape([1, 2, 4].map(|bit| bits & bit != 0)));
        assert!(all.eq((0..24).step_by(3)));
    }

    #[test]
    fn species_can_share_a_forest() {
        let both = load(read(&[6, 7]), jobs::background());
        let [first, second] = [6, 7].map(|number| Species::read(SPECIES[number].1).unwrap());
        assert_eq!(both.models.len(), first.shapes.len() + second.shapes.len());
        assert_eq!(both.images[first.images.len()..], second.images);
        let used = |model: &TreeModel| {
            let vertices = model.meshes[0].vertices.iter();
            let used: Vec<_> = vertices
                .map(|vertex| usize::from(vertex.material))
                .collect();
            used.iter().min().copied()..used.iter().max().copied()
        };
        assert!(used(&both.models[0]).end < Some(first.images.len()));
        assert!(used(&both.models[first.shapes.len()]).start >= Some(first.images.len()));
    }

    #[test]
    fn every_shape_gets_planted() {
        assert_eq!(
            SHARES.iter().map(|share| u32::from(*share)).sum::<u32>(),
            1000
        );
        let map = world::make(jobs::background());
        let middle = WorldPosition::from_metres(7000, 0.0, 7000);
        let pool = jobs::background();
        let trees = row(&map, &middle, 0.0, &load(read(&[DOUGLAS_FIR]), pool).models);
        let models: Vec<_> = trees.iter().map(|tree| tree.model).collect();
        assert!(models.iter().copied().eq(0..14));
        // North of the camera, which is where it looks, from west to east.
        assert!(trees.iter().all(|tree| tree.at[1] < 7000.0));
        assert!(trees.is_sorted_by(|a, b| a.at[0] < b.at[0]));
        // From a corner, where the square has to move to fit in.
        let corner = WorldPosition::from_metres(10, 0.0, 14_990);
        let large = forest(&map, &corner, LARGE_STAND);
        assert!(large.len() >= 2_000_000);
        let inside = |at: &f32| (0.0..15_000.0).contains(at);
        assert!(large.iter().all(|tree| tree.at.iter().all(inside)));
        let forest = forest(&map, &middle, STAND);
        assert!(forest.len() >= 200_000);
        for shape in 0..SHARES.len() as u8 {
            let count = forest.iter().filter(|tree| tree.model == shape).count();
            let share = count as f32 / forest.len() as f32 * 1000.0;
            assert!(
                (share - f32::from(SHARES[usize::from(shape)])).abs() < 5.0,
                "{share}"
            );
        }
    }
}
