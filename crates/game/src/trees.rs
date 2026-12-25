//! Trees from the baker, planted where `forest.rs` says or to look at them.

use std::{f32::consts::FRAC_1_SQRT_2, time::Instant};

use ecs::WorldPosition;
use jobs::Pool;
use render::{
    BranchChange, BranchedTree, CardSizes, Forest, ForestData, GROWN_BARK, LeafColors, Materials,
    Species, Tree, TreeMesh, TreeModel, TreeVertex, Wind, leaf_color, pictures,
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

/// Trees up to this far away keep every twig, whatever their size.
pub const NEAR_METRES: [f32; 2] = [30.0; 2];

/// The same for trees from twig cards. Only one whose branches the camera is almost
/// touching needs its small cards: those change to large ones at 1.1 m, and branches
/// are up to 1.8 m long. Large ones are all there is further away.
const NEAR_TWIG_METRES: [f32; 2] = [3.4, 30.0];

/// How strongly the wind blows on an ordinary day, from 0 to 1.
pub const BREEZE: f32 = 0.3;

/// The wind at a moment, given how much time has passed. It comes from the
/// southwest, like the wind that has shaped the trees: see forest.rs.
pub fn wind(strength: f32, seconds: f64) -> Wind {
    let part = strength * FRAC_1_SQRT_2;
    Wind {
        towards: [part, -part],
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
    /// Many young Douglas-firs around the camera. `shaded` ones come from
    /// [`SHADED_FILE`].
    Grove { shaded: bool },
    /// Young Douglas-firs from the twig cards of [`TWIGS_FILE`], around the camera.
    Twigs,
    /// One of the [`LAB_TREES`] again and again. They share their branches.
    Branches(usize),
}

/// Trees with another kind of light, to be judged: see "Better conifers" in
/// docs/TREES.md. Not part of the game, so not in the repository either.
pub const SHADED_FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/experiments/volume.trees"
);
/// What makes that file.
pub const SHADED_COMMAND: &str = "cargo run --release -p baker volume assets/experiments";

/// A Douglas-fir whose leaves come from `tools/twig_lab`, to be judged and measured.
pub const TWIGS_FILE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../assets/experiments/twigs.trees"
);
pub const TWIGS_COMMAND: &str = "cargo run --release -p baker twigs assets/experiments";

/// Whole trees from `tools/twig_lab`, the same way, and the names of their files.
pub const LAB_TREES: [(&str, &str); 7] = [
    ("Douglas-fir", "fir"),
    ("Western hemlock", "western_hemlock"),
    ("Pacific silver fir", "pacific_silver_fir"),
    ("Noble fir", "noble_fir"),
    ("Mountain hemlock", "mountain_hemlock"),
    ("Subalpine fir", "subalpine_fir"),
    ("Pacific yew", "pacific_yew"),
];

/// Where the file of one of the [`LAB_TREES`] belongs.
pub fn lab_file(number: usize) -> String {
    experiment(&format!("{}.branches", LAB_TREES[number].1))
}

/// Where to look for a file that isn't part of the game yet: in the folder "data" beside
/// the program if it is there, as on PCs without the source code, or in the repository.
pub fn experiment(name: &str) -> String {
    let beside = platform::folder().map(|folder| folder.join("data").join(name));
    let beside = beside.ok().filter(|file| file.is_file());
    beside.map_or_else(
        || {
            format!(
                "{}/../../assets/experiments/{name}",
                env!("CARGO_MANIFEST_DIR")
            )
        },
        |file| file.display().to_string(),
    )
}

/// Which Douglas-firs stand in a grove: 5, 18 and 64 m tall. Must match
/// `volume::TREES` in the baker.
const GROVE_TREES: [u8; 3] = [0, 1, 5];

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
    /// See [`Forest`].
    pub near_metres: [f32; 2],
    /// Only for trees that share their branches.
    pub branch_change: Option<BranchChange>,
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
            Layout::Firs(_) | Layout::Grove { .. } | Layout::Twigs | Layout::Branches(_) => {
                vec![DOUGLAS_FIR]
            }
            Layout::Row(species) => vec![species],
        };
        let mut branched = None;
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
            Layout::Twigs => {
                let mut trees = grove(map, around);
                match read_twigs() {
                    Ok(species) => {
                        for tree in &mut trees {
                            tree.model %= species.shapes.len() as u8;
                        }
                        (load(vec![species], pool), trees)
                    }
                    Err(error) => {
                        log::error!("can't use {TWIGS_FILE}: {error}");
                        (load(read(&numbers), pool), trees)
                    }
                }
            }
            Layout::Branches(number) => {
                let file = lab_file(number);
                let mut trees = grove(map, around);
                match read_branches(&file) {
                    Ok(tree) => {
                        for number in &mut trees {
                            number.model = 0;
                            // Their branches would have to be bent one by one.
                            number.pull = [0; 2];
                        }
                        let models = branch_models(&tree, read(&numbers));
                        branched = Some(tree);
                        (models, trees)
                    }
                    Err(error) => {
                        log::error!("can't use {file}: {error}");
                        (load(read(&numbers), pool), trees)
                    }
                }
            }
            Layout::Grove { shaded } => {
                let mut species = read(&numbers);
                if shaded {
                    shade_firs(&mut species[0]);
                }
                (load(species, pool), grove(map, around))
            }
        };
        let materials = Materials {
            images: &models.images,
            side: models.image_side,
            barks: &models.barks,
            bark_size: models.bark_size,
            card_sizes: models.card_sizes,
        };
        let mut data = ForestData::new(&models.models, &materials, &trees, pool);
        if let Some(tree) = &branched {
            data = data.with_branches(tree, pool);
        }
        let branch_change = branched.map(|tree| tree.change);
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
            near_metres: match (branch_change, layout) {
                (Some(change), _) => [0.0, change.picture],
                (None, Layout::Twigs) => NEAR_TWIG_METRES,
                _ => NEAR_METRES,
            },
            branch_change,
        };
        grown.color_leaves(&Palette::saved());
        grown
    }

    pub fn color_leaves(&mut self, palette: &Palette) {
        // The recipe of twig cards has its own colours.
        if self.data.has_card_sizes() {
            return;
        }
        for (colors, species) in self.leaf_colors.iter_mut().zip(&self.model_species) {
            *colors = palette.for_renderer(*species, self.leaf_averages[*species]);
        }
    }

    pub fn for_renderer(&self, depth_first: bool) -> Forest<'_> {
        Forest {
            data: &self.data,
            leaves_are_cards: true,
            depth_first,
            near_metres: self.near_metres,
            branch_change: self.branch_change,
            wind: Wind::default(),
            are_trees: true,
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
    barks: Vec<Vec<[u8; 4]>>,
    bark_size: [usize; 2],
    card_sizes: Option<CardSizes>,
}

fn read(species: &[usize]) -> Vec<Species> {
    let read = |number: &usize| Species::read(SPECIES[*number].1);
    let species: Result<_, _> = species.iter().map(read).collect();
    species.expect("the tree file is damaged")
}

/// Puts the trees of the experiment in the place of the game's own. Those stay
/// if the file can't be read: the panel checks that it is there.
fn shade_firs(firs: &mut Species) {
    let file = std::fs::read(SHADED_FILE).unwrap_or_default();
    match Species::read(&file) {
        Ok(shaded) if shaded.shapes.len() == GROVE_TREES.len() => {
            for (number, shape) in GROVE_TREES.into_iter().zip(shaded.shapes) {
                firs.shapes[usize::from(number)] = shape;
            }
        }
        other => log::error!("can't use {SHADED_FILE}: {:?}", other.err()),
    }
}

fn read_twigs() -> Result<Species, String> {
    let file = std::fs::read(TWIGS_FILE).map_err(|error| error.to_string())?;
    let species = Species::read(&file)?;
    if species.shapes.is_empty() {
        return Err("it has no trees".to_owned());
    }
    Ok(species)
}

fn read_branches(file: &str) -> Result<BranchedTree, String> {
    let file = std::fs::read(file).map_err(|error| error.to_string())?;
    Ok(BranchedTree::read(&file)?)
}

/// Around a trunk.
const TRUNK_SIDES: usize = 12;
/// Metres of trunk until its bark repeats. Must match `TALL` in the baker's bark.rs.
const BARK_TALL: f32 = 8.0;

/// The trunk of a tree whose branches are shared, with the bark of the game's own firs.
fn branch_models(tree: &BranchedTree, firs: Vec<Species>) -> Models {
    let mut firs = firs.into_iter().next().unwrap_or_default();
    // A young trunk's, which is the first shape.
    let mut bark = firs
        .shapes
        .iter()
        .flat_map(|shape| &shape.meshes[0].vertices);
    let bark = bark.find(|vertex| vertex.material >= GROWN_BARK);
    let look = bark.map_or((GROWN_BARK, [150; 3], 0.0), |vertex| {
        (vertex.material, vertex.color, vertex.moment)
    });
    let mesh = trunk(&tree.trunk, look);
    Models {
        models: vec![TreeModel {
            pictures: tree.pictures(),
            meshes: [mesh.clone(), mesh],
            height: tree.height,
            radius: tree.radius,
        }],
        species: vec![0],
        leaf_averages: vec![None],
        images: tree.small.clone(),
        image_side: tree.small_side,
        barks: std::mem::take(&mut firs.barks),
        bark_size: firs.bark_size,
        // Groups have images of their own.
        card_sizes: Some(CardSizes {
            small: 0,
            large: tree.small.len() as u8,
            change: tree.change.small,
        }),
    }
}

/// A tube around the middle of a trunk. `look` is its material, colour and moment.
fn trunk(pieces: &[[[f32; 4]; 2]], (material, color, moment): (u8, [u8; 3], f32)) -> TreeMesh {
    let mut mesh = TreeMesh::default();
    let last = pieces.last().map(|piece| piece[1]);
    let mut far = 0.0;
    let mut before: Option<[f32; 4]> = None;
    for ring in pieces.iter().map(|piece| piece[0]).chain(last) {
        let [x, y, z, radius] = ring;
        if let Some([a, b, c, _]) = before.replace(ring) {
            far += (x - a).hypot(y - b).hypot(z - c);
        }
        for side in 0..=TRUNK_SIDES {
            let part = side as f32 / TRUNK_SIDES as f32;
            let (sin, cos) = (part * std::f32::consts::TAU).sin_cos();
            mesh.vertices.push(TreeVertex {
                position: [x + cos * radius, y, z + sin * radius],
                normal: [cos, 0.0, sin],
                // About as dark as between the branches of a dense crown.
                open_sky: 0.45,
                color,
                material,
                uv: [part, far / BARK_TALL],
                along_branch: 0.0,
                moment,
            });
        }
    }
    let wide = TRUNK_SIDES as u32 + 1;
    for ring in 0..pieces.len() as u32 {
        for side in 0..TRUNK_SIDES as u32 {
            let here = ring * wide + side;
            let above = here + wide;
            let corners = [here, here + 1, above + 1, here, above + 1, above];
            mesh.indices.extend(corners);
        }
    }
    mesh
}

/// Combines species, and draws their pictures.
fn load(species: Vec<Species>, pool: &Pool) -> Models {
    let mut images = Vec::new();
    let mut shapes = Vec::new();
    let mut image_side = 0;
    let mut barks = Vec::new();
    let mut bark_size = [0; 2];
    let mut card_sizes = None;
    let mut leaf_averages = Vec::new();
    let mut model_species = Vec::new();
    for (number, mut species) in species.into_iter().enumerate() {
        leaf_averages.push(leaf_color(&species.images));
        model_species.extend(species.shapes.iter().map(|_| number));
        // Its images come after those of the species before.
        let [first, first_bark] = [images.len(), barks.len()].map(|count| count as u8);
        for shape in &mut species.shapes {
            for vertex in shape.meshes.iter_mut().flat_map(|mesh| &mut mesh.vertices) {
                vertex.material += if vertex.material >= GROWN_BARK {
                    first_bark
                } else {
                    first
                };
            }
        }
        if let Some(sizes) = species.card_sizes {
            // Their images have to be the last ones.
            assert!(
                card_sizes.is_none() && first == 0,
                "other trees have to come later"
            );
            card_sizes = Some(sizes);
        }
        images.append(&mut species.images);
        assert!(image_side == 0 || image_side == species.image_side);
        image_side = species.image_side;
        if !species.barks.is_empty() {
            assert!(barks.is_empty() || bark_size == species.bark_size);
            bark_size = species.bark_size;
            barks.append(&mut species.barks);
        }
        shapes.extend(species.shapes.into_iter().map(|shape| (shape, None)));
    }
    let materials = Materials {
        images: &images,
        side: image_side,
        barks: &barks,
        bark_size,
        card_sizes,
    };
    pool.for_each_chunk(&mut shapes, 1, |_, both| {
        let (shape, model) = &mut both[0];
        let (height, radius) = (shape.height, shape.radius);
        *model = Some(TreeModel {
            // Pictures are for far away, where there are only large cards.
            pictures: pictures(
                &shape.meshes[usize::from(card_sizes.is_some())],
                &materials,
                height,
                radius,
            ),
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
        barks,
        bark_size,
        card_sizes,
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
        tree.pull = any_pull(&mut random);
    }
    trees
}

/// As if wind and light had come from anywhere. Only the forest of the world
/// knows where they really come from.
fn any_pull(random: &mut Random) -> [i8; 2] {
    [0, 1].map(|_| random.between(-4.0, 4.0) as i8)
}

/// Young trees of both sizes with some old ones between them, 4 m apart on
/// average, with room for the camera.
pub fn grove(map: &HeightMap, around: &WorldPosition) -> Vec<Tree> {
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
            ..0.45 => GROVE_TREES[0],
            0.45..0.88 => GROVE_TREES[1],
            _ => GROVE_TREES[2],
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
            pull: any_pull(&mut random),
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
        pull: [0; 2],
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
    fn every_lab_tree_has_a_recipe() {
        for (name, _) in LAB_TREES {
            let name = name.to_lowercase().replace([' ', '-'], "_");
            let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/twig_lab/recipes");
            let file = format!("{folder}/{name}_tree.json");
            assert!(std::path::Path::new(&file).is_file(), "{file}");
        }
    }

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
        assert!(
            GROVE_TREES
                .iter()
                .all(|model| trees.iter().any(|tree| tree.model == *model))
        );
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
