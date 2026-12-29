//! Trees from the baker, planted where `forest.rs` says or to look at them.

use std::{f32::consts::FRAC_1_SQRT_2, sync::Arc, time::Instant};

use ecs::WorldPosition;
use jobs::Pool;
use render::{
    BARK_TALL, BranchChange, BranchedTree, BranchedTrees, Foot, Forest, ForestData, GROWN_BARK,
    LeafColors, Materials, Species, Standing, Tree, TreeMesh, TreeModel, TreeVertex, Wind,
    leaf_color, pictures,
};
use sim::{GroundMaps, HeightMap};

use crate::{
    crowded, damp, forest as natural,
    leaf_colors::{Color, Palette},
    low_trees::LowTrees,
    package,
    random::Random,
    stand_ins::{self, Stand},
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
const WESTERN_HEMLOCK: usize = 1;

/// Trees up to this far away keep every twig, whatever their size.
pub const NEAR_METRES: [f32; 2] = [30.0; 2];

/// How strongly the wind blows on an ordinary day, from 0 to 1. Ales chose it.
pub const BREEZE: f32 = 0.1;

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
    /// Many young Douglas-firs around the camera.
    Grove,
    /// One of the [`LAB_TREES`] again and again. They share their branches.
    Branches(usize),
    /// The same with one of the [`MODELS`], or with all of them as in an old forest.
    Shared(Option<usize>),
    /// The same, with twigs from the lab on those branches.
    LabTwigs(Option<usize>),
    /// The same trees in the same places, but with the meshes they have in the forest.
    Unshared(Option<usize>),
}

/// A model of the forest that `baker branches` has cut into shared branches.
pub struct Model {
    pub name: &'static str,
    /// Its number in the first of the [`SPECIES`].
    number: u8,
    /// How many metres of room it takes in a stand. The larger ones fill up what is left
    /// between their crowns with smaller ones.
    room: f32,
}

/// All of them, in the order of `shared_branches::MODELS` in the baker.
pub const MODELS: [Model; 10] = {
    const fn model(name: &'static str, number: u8, room: f32) -> Model {
        Model { name, number, room }
    }
    [
        model("5 m", 0, 4.0),
        model("18 m", 1, 4.0),
        model("33 m", 2, 4.5),
        model("46 m", 3, 5.5),
        model("53 m", 4, 8.0),
        model("64 m", 5, 10.5),
        model("74 m", 6, 12.0),
        model("50 m, folded", 8, 7.0),
        model("45 m, folded", 9, 7.0),
        model("62 m, folded", 10, 10.0),
    ]
};

/// A species of the forest whose trees share branches with twigs from the lab.
struct Branched {
    /// Which of the [`SPECIES`].
    species: usize,
    /// Its models in the file, by their number in the species. Must match `SHARED` in the
    /// baker's shared_branches.rs: a test there compares them.
    models: &'static [u8],
    file: &'static str,
}

const BRANCHED: [Branched; 2] = [
    Branched {
        species: DOUGLAS_FIR,
        models: &{
            let mut numbers = [0; MODELS.len()];
            let mut at = 0;
            while at < MODELS.len() {
                numbers[at] = MODELS[at].number;
                at += 1;
            }
            numbers
        },
        file: LAB_TWIGS_FILE,
    },
    Branched {
        species: WESTERN_HEMLOCK,
        models: &[0, 1, 2, 3, 4],
        file: "western_hemlocks_twigs.branches",
    },
];

/// What the forest expects from the baker: the names of species whose trees share branches,
/// their models in the file, and the file.
pub fn shared_models() -> [(&'static str, &'static [u8], &'static str); BRANCHED.len()] {
    BRANCHED.map(|branched| (SPECIES[branched.species].0, branched.models, branched.file))
}

/// Every file with twigs from the lab that the forest wants: see `read_experiment`.
pub fn twig_files() -> [&'static str; BRANCHED.len()] {
    BRANCHED.map(|branched| branched.file)
}

/// The [`MODELS`] with their own twigs: see `read_experiment`.
pub const SHARED_FILE: &str = "douglas_firs.branches";
/// The same, with twigs from the lab.
pub const LAB_TWIGS_FILE: &str = "douglas_firs_twigs.branches";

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

/// The file of one of the [`LAB_TREES`].
pub fn lab_file(number: usize) -> String {
    format!("{}.branches", LAB_TREES[number].1)
}

/// Reads a file that isn't part of the game yet: from the program itself if it was packed
/// with it, or from `experiment`.
pub fn read_experiment(name: &str) -> std::io::Result<Vec<u8>> {
    package::read(name).unwrap_or_else(|| std::fs::read(experiment(name)))
}

pub fn has_experiment(name: &str) -> bool {
    package::has(name) || std::path::Path::new(&experiment(name)).is_file()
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

/// How much detail trees with twigs from the lab have. Every setting has the same trees
/// with the same outlines, and only changes how close more detail appears.
/// Shadows go with it: see `shadows::of_quality`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Quality {
    /// For GPUs faster than the reference.
    Best,
    /// For the reference.
    #[default]
    Better,
    /// For weak PCs.
    Potato,
}

impl Quality {
    pub const ALL: [(Self, &str); 3] = [
        (Self::Best, "Best"),
        (Self::Better, "Better"),
        (Self::Potato, "Potato"),
    ];

    /// `picture` belongs to the tree and stays.
    pub fn change(self, tree: BranchChange) -> BranchChange {
        let (small, sprays, groups, pixels, fade) = match self {
            Self::Best => ([0.4, 1.1], [2.5, 4.0], [2.0, 15.0], 300.0, 0.32),
            // Single twigs and fade from the recipe Ales made for this.
            Self::Better => ([0.3, 0.5], [1.2, 2.0], [2.0, 10.0], 600.0, 0.19),
            Self::Potato => ([0.0, 1e-3], [0.0, 1e-3], [1.5, 8.0], 1000.0, 0.16),
        };
        BranchChange {
            small,
            sprays,
            groups,
            crowded: CROWDED_METRES,
            pixels,
            fade,
            ..tree
        }
    }
}

/// Where trees stand as crowded as they get, branches further away than this are whole ones.
/// Ales asked for this.
const CROWDED_METRES: f32 = 2.0;

/// Which Douglas-firs stand in a grove: 5, 18 and 64 m tall.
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
    /// What grows below them, if these are the trees of the whole world.
    undergrowth: Option<LowTrees>,
    /// Only for trees that share their branches.
    pub branch_change: Option<BranchChange>,
    /// For every model, whether the palette has none for its leaves.
    has_own_colors: Vec<bool>,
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
            Layout::Firs(_)
            | Layout::Grove
            | Layout::Branches(_)
            | Layout::Shared(_)
            | Layout::LabTwigs(_)
            | Layout::Unshared(_) => vec![DOUGLAS_FIR],
            Layout::Row(species) => vec![species],
        };
        let mut branched = None;
        // The models with shared branches: all of them, but for the world.
        let mut have_branches = None;
        let (models, trees) = match layout {
            Layout::World => {
                let trees = natural::grow(map, ground, pool);
                log::info!("the forest's hash is {:#X}", natural::hash(&trees));
                let shared = read_branched(pool);
                let (models, all) = load_with_branches(read(&numbers), shared, pool);
                if let Some((shared, numbers)) = all {
                    have_branches = Some(numbers);
                    branched = Some(shared);
                }
                (models, trees)
            }
            Layout::Firs(stand) => (load(read(&numbers), pool), forest(map, around, stand)),
            Layout::Row(_) => {
                let models = load(read(&numbers), pool);
                let trees = row(map, around, yaw, &models.models);
                (models, trees)
            }
            Layout::Unshared(number) => {
                let trees = stand_of(map, around, number, |model| MODELS[model].number);
                (load(read(&numbers), pool), trees)
            }
            Layout::Branches(_) | Layout::Shared(_) | Layout::LabTwigs(_) => {
                let (file, only) = match layout {
                    Layout::Shared(model) => (SHARED_FILE.to_owned(), model),
                    Layout::LabTwigs(model) => (LAB_TWIGS_FILE.to_owned(), model),
                    Layout::Branches(number) => (lab_file(number), None),
                    _ => unreachable!("only these share branches"),
                };
                match read_branches(&file) {
                    Ok(shared) => {
                        let shared = match only {
                            Some(number) => shared.only(number),
                            None => shared,
                        };
                        let trees = if let Layout::Branches(_) = layout {
                            grove_of(map, around, 0)
                        } else {
                            // The models in the file are in the same order.
                            let number = |model: usize| only.map_or(model as u8, |_| 0);
                            stand_of(map, around, only, number)
                        };
                        let models = branch_models(&shared, read(&numbers));
                        branched = Some(shared);
                        (models, trees)
                    }
                    Err(error) => {
                        log::error!("can't use {file}: {error}");
                        (load(read(&numbers), pool), grove(map, around))
                    }
                }
            }
            Layout::Grove => (load(read(&numbers), pool), grove(map, around)),
        };
        let materials = Materials {
            images: &models.images,
            side: models.image_side,
            barks: &models.barks,
            bark_size: models.bark_size,
            small_cards: models.small_cards,
        };
        let mut data =
            ForestData::new(&models.models, &materials, &trees, pool).with_canopy(&trees);
        // Trees from the lab have colours of their own.
        let mut has_own_colors = vec![false; models.models.len()];
        if let Some(shared) = &branched {
            let numbers: Vec<usize> =
                have_branches.unwrap_or_else(|| (0..shared.trees.len()).collect());
            if !has_models(shared) || has_small_cards(shared) {
                for number in &numbers {
                    has_own_colors[*number] = true;
                }
            }
            let density = crowded::density(&trees, pool);
            let standing = |(tree, density): (&Tree, f32)| {
                let has_branches = numbers.contains(&usize::from(tree.model));
                let own = has_branches.then(|| Standing {
                    damper: damp::at(ground, tree.at) - damp::TYPICAL,
                    crowded: crowded::share(density),
                });
                (*tree, own.unwrap_or_default())
            };
            let trees = trees.iter().zip(density).map(standing);
            data = data.with_branches(shared, &numbers, trees, pool);
        }
        let branch_change = branched.map(|shared| match layout {
            Layout::World | Layout::LabTwigs(_) => Quality::default().change(shared.change),
            _ => shared.change,
        });
        let seconds = start.elapsed().as_secs_f32();
        log::info!("{} trees ready after {seconds:.2} s", trees.len());
        let mut leaf_averages = [None; SPECIES.len()];
        for (number, average) in numbers.iter().zip(&models.leaf_averages) {
            leaf_averages[*number] = *average;
        }
        let model_species = models.species.iter().map(|species| numbers[*species]);
        let undergrowth = LowTrees::new(&data, version);
        let mut grown = Self {
            data,
            version,
            model_species: model_species.collect(),
            leaf_colors: vec![LeafColors::default(); models.models.len()],
            leaf_averages,
            undergrowth: (layout == Layout::World).then_some(undergrowth),
            near_metres: NEAR_METRES,
            branch_change,
            has_own_colors,
        };
        grown.color_leaves(&Palette::saved());
        grown
    }

    /// Only changes trees with twigs from the lab: others don't have all levels.
    pub fn set_quality(&mut self, quality: Quality) {
        if let Some(change) = &mut self.branch_change
            && change.sprays != [0.0; 2]
        {
            *change = quality.change(*change);
        }
    }

    pub fn color_leaves(&mut self, palette: &Palette) {
        let models = self.model_species.iter().zip(&self.has_own_colors);
        for (colors, (species, has_own)) in self.leaf_colors.iter_mut().zip(models) {
            if !has_own {
                *colors = palette.for_renderer(*species, self.leaf_averages[*species]);
            }
        }
    }

    /// Keeps the undergrowth around the camera. Call every frame.
    pub fn update(
        &mut self,
        map: &Arc<HeightMap>,
        ground: &Arc<GroundMaps>,
        camera: &WorldPosition,
        pool: &'static Pool,
    ) {
        if let Some(undergrowth) = &mut self.undergrowth {
            undergrowth.update(map, ground, camera, pool);
        }
    }

    /// Whether the undergrowth belongs to where `update` was last called.
    pub fn is_ready(&self) -> bool {
        (self.undergrowth.as_ref()).is_none_or(LowTrees::is_ready)
    }

    /// `forest` is what `for_renderer` has returned, with any changes.
    pub fn undergrowth<'a>(&'a self, forest: &Forest<'a>) -> Option<Forest<'a>> {
        self.undergrowth.as_ref()?.for_renderer(forest)
    }

    pub fn for_renderer(&self, depth_first: bool) -> Forest<'_> {
        Forest {
            data: &self.data,
            leaves_are_cards: true,
            depth_first,
            near_metres: self.near_metres,
            picture_metres: &[],
            branch_change: self.branch_change,
            tufts: damp::TYPICAL,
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
    small_cards: usize,
    /// For every species.
    firsts: Vec<First>,
}

/// Where the parts of a species begin among those of all.
#[derive(Clone, Copy, Default)]
struct First {
    model: usize,
    image: u8,
    bark: u8,
}

impl First {
    /// From the materials of the species to those of all.
    fn renumber(self, mesh: &mut TreeMesh) {
        for vertex in &mut mesh.vertices {
            vertex.material += if vertex.material >= GROWN_BARK {
                self.bark
            } else {
                self.image
            };
        }
    }
}

fn read(species: &[usize]) -> Vec<Species> {
    let read = |number: &usize| Species::read(SPECIES[*number].1);
    let species: Result<_, _> = species.iter().map(read).collect();
    species.expect("the tree file is damaged")
}

fn read_branches(file: &str) -> Result<BranchedTrees, String> {
    let file = read_experiment(file).map_err(|error| error.to_string())?;
    Ok(BranchedTrees::read(&file)?)
}

/// All of [`BRANCHED`] whose files are there. An older file might have other models.
fn read_branched(pool: &Pool) -> Vec<(&'static Branched, BranchedTrees)> {
    let read = |branched: &Branched| {
        let shared = read_branches(branched.file)?;
        if shared.trees.len() == branched.models.len() && has_models(&shared) {
            Ok(shared)
        } else {
            Err("it has other models".to_owned())
        }
    };
    // At the same time, because each takes a while.
    let mut all: Vec<_> = BRANCHED.iter().map(|branched| (branched, None)).collect();
    pool.for_each_chunk(&mut all, 1, |_, one| one[0].1 = Some(read(one[0].0)));
    let there = all.into_iter().filter_map(|(branched, shared)| {
        let (file, name) = (branched.file, SPECIES[branched.species].0);
        match shared? {
            Ok(shared) => Some((branched, shared)),
            Err(error) => {
                log::warn!("{name} without twigs from the lab: {file}: {error}");
                None
            }
        }
    });
    there.collect()
}

fn has_small_cards(shared: &BranchedTrees) -> bool {
    let kinds = shared.kinds.iter().any(|kind| !kind.small.is_empty());
    kinds || !shared.twigs.is_empty()
}

/// Whether they are models of the forest, and not from the lab.
fn has_models(shared: &BranchedTrees) -> bool {
    shared.trees.iter().all(|tree| tree.model.is_some())
}

/// The model of a tree whose branches are shared: `mesh` is the rest of it.
fn bare_model(tree: &BranchedTree, mesh: TreeMesh) -> TreeModel {
    TreeModel {
        pictures: tree.far.clone(),
        meshes: [mesh.clone(), mesh],
        height: tree.height,
        radius: tree.radius,
    }
}

/// Puts the pictures of small cards after others, and returns how many there are.
fn add_small_cards(
    images: &mut Vec<Vec<[u8; 4]>>,
    image_side: usize,
    shared: &BranchedTrees,
) -> usize {
    if !has_small_cards(shared) {
        return 0;
    }
    assert_eq!(shared.small_side, image_side);
    images.extend(shared.small.iter().cloned());
    shared.small.len()
}

/// Around a trunk.
const TRUNK_SIDES: usize = 12;

/// The trunks of trees whose branches are shared. Trees from the lab get the bark of the
/// game's own firs.
fn branch_models(shared: &BranchedTrees, firs: Vec<Species>) -> Models {
    let mut firs = firs.into_iter().next().unwrap_or_default();
    if has_models(shared) {
        let leaf_averages = vec![leaf_color(&firs.images)];
        let small_cards = add_small_cards(&mut firs.images, firs.image_side, shared);
        let models = shared.trees.iter();
        let models = models.filter_map(|tree| Some(bare_model(tree, tree.model.clone()?)));
        return Models {
            models: models.collect(),
            species: vec![0; shared.trees.len()],
            leaf_averages,
            images: firs.images,
            image_side: firs.image_side,
            barks: firs.barks,
            bark_size: firs.bark_size,
            small_cards,
            firsts: vec![First::default()],
        };
    }
    // A young trunk's, which is the first shape.
    let mut bark = firs
        .shapes
        .iter()
        .flat_map(|shape| &shape.meshes[0].vertices);
    let bark = bark.find(|vertex| vertex.material >= GROWN_BARK);
    let look = bark.map_or((GROWN_BARK, [150; 3], 0.0), |vertex| {
        (vertex.material, vertex.color, vertex.moment)
    });
    let models = shared.trees.iter();
    Models {
        models: models
            .map(|tree| bare_model(tree, trunk(&tree.trunk, look)))
            .collect(),
        species: vec![0; shared.trees.len()],
        leaf_averages: vec![None],
        images: shared.small.clone(),
        image_side: shared.small_side,
        barks: std::mem::take(&mut firs.barks),
        bark_size: firs.bark_size,
        // Groups have images of their own.
        small_cards: shared.small.len(),
        firsts: vec![First::default()],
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

/// Like [`load`], but the branches of some models are the `shared` ones. Everything else
/// about them stays, such as their numbers and trunks. Returns all of those together too, and
/// the number of each among all models.
fn load_with_branches(
    mut species: Vec<Species>,
    shared: Vec<(&Branched, BranchedTrees)>,
    pool: &Pool,
) -> (Models, Option<(BranchedTrees, Vec<usize>)>) {
    // Those get pictures from the file, so nothing needs to draw any.
    for (branched, _) in &shared {
        for model in branched.models {
            species[branched.species].shapes[usize::from(*model)].meshes = Default::default();
        }
    }
    let mut models = load(species, pool);
    let mut together: Option<(BranchedTrees, Vec<usize>)> = None;
    for (branched, mut shared) in shared {
        let first = models.firsts[branched.species];
        for tree in &mut shared.trees {
            let mesh = tree.model.as_mut().expect("it is a model of the forest");
            first.renumber(mesh);
        }
        shared.looks.bark += usize::from(first.image);
        let numbers = (branched.models.iter()).map(|model| first.model + usize::from(*model));
        let numbers: Vec<usize> = numbers.collect();
        for (tree, number) in shared.trees.iter().zip(&numbers) {
            let mesh = tree.model.clone().expect("it is a model of the forest");
            models.models[*number] = bare_model(tree, mesh);
        }
        together = Some(match together {
            None => (shared, numbers),
            Some((all, mut all_numbers)) => {
                all_numbers.extend(numbers);
                // All files come from the same baker, so they fit.
                let all = all.with(shared).expect("the files with twigs don't fit");
                (all, all_numbers)
            }
        });
    }
    if let Some((shared, _)) = &together {
        models.small_cards = add_small_cards(&mut models.images, models.image_side, shared);
    }
    (models, together)
}

/// Combines species, and draws their pictures.
fn load(species: Vec<Species>, pool: &Pool) -> Models {
    let mut images = Vec::new();
    let mut shapes = Vec::new();
    let mut image_side = 0;
    let mut barks = Vec::new();
    let mut bark_size = [0; 2];
    let mut leaf_averages = Vec::new();
    let mut model_species = Vec::new();
    let mut firsts = Vec::new();
    for (number, mut species) in species.into_iter().enumerate() {
        leaf_averages.push(leaf_color(&species.images));
        model_species.extend(species.shapes.iter().map(|_| number));
        // Its images come after those of the species before.
        let first = First {
            model: shapes.len(),
            image: images.len() as u8,
            bark: barks.len() as u8,
        };
        firsts.push(first);
        for mesh in species
            .shapes
            .iter_mut()
            .flat_map(|shape| &mut shape.meshes)
        {
            first.renumber(mesh);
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
        small_cards: 0,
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
        barks,
        bark_size,
        small_cards: 0,
        firsts,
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

/// Metres from one tree to the next.
const GROVE_APART: f32 = 4.0;

/// Young trees of both sizes with some old ones between them, 4 m apart on
/// average, with room for the camera.
pub fn grove(map: &HeightMap, around: &WorldPosition) -> Vec<Tree> {
    const SIDE: i32 = 30;
    let mut random = Random(7);
    let squares = (0..SIDE * SIDE).map(|index| [index % SIDE, index / SIDE]);
    let trees = squares.filter_map(|square| {
        let [x, z] = square.map(|at| {
            let middle = (at - SIDE / 2) as f32 * GROVE_APART;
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
        let at = [x as f32, z as f32];
        Some(Tree {
            at,
            ground,
            turn: natural::turn_on_slope(map, at, turn as u8),
            size: 100 + (size * 60.0) as u8,
            tint: 80 + (tint * 90.0) as u8,
            model,
            pull: any_pull(&mut random),
            foot: natural::foot_on_slope(map, at),
        })
    });
    trees.collect()
}

/// The same places, with only one model.
fn grove_of(map: &HeightMap, around: &WorldPosition, model: u8) -> Vec<Tree> {
    let mut trees = grove(map, around);
    for tree in &mut trees {
        tree.model = model;
        // Shared branches would have to be bent one by one.
        tree.pull = [0; 2];
    }
    trees
}

/// How many trees a stand with all of the [`MODELS`] has at most, and how wide it is.
const STAND_TREES: usize = 260;
const STAND_WIDE: f32 = 140.0;

/// One of the [`MODELS`] in the places of a grove, further apart if it needs more room. Or
/// all of them, as many of each as the forest has. `number` is what the trees call each.
pub fn stand_of(
    map: &HeightMap,
    around: &WorldPosition,
    model: Option<usize>,
    number: impl Fn(usize) -> u8,
) -> Vec<Tree> {
    if let Some(model) = model {
        let apart = MODELS[model].room / GROVE_APART;
        let place = |tree: Tree| {
            let [x, _, z] = around.metres();
            let from = [x as f32, z as f32];
            let past = [0, 1].map(|axis| (tree.at[axis] - from[axis]) * apart);
            let place = around.translated([past[0], 0.0, past[1]]);
            let at = [0, 1].map(|axis| from[axis] + past[axis]);
            Tree {
                ground: map.height_at(&place),
                turn: natural::turn_on_slope(map, at, tree.size.wrapping_mul(37)),
                at,
                ..tree
            }
        };
        let trees = grove_of(map, around, number(model));
        return if apart == 1.0 {
            trees
        } else {
            trees.into_iter().map(place).collect()
        };
    }
    let share = |model: &Model| u32::from(SHARES[usize::from(model.number)]);
    let all: u32 = MODELS.iter().map(share).sum();
    let mut largest: Vec<_> = MODELS.iter().enumerate().collect();
    largest.sort_by(|a, b| b.1.room.total_cmp(&a.1.room));
    let mut random = Random(11);
    let mut taken: Vec<([f32; 2], f32)> = Vec::new();
    let mut trees = Vec::new();
    for (which, model) in largest {
        for _ in 0..STAND_TREES as u32 * share(model) / all {
            // Somewhere with enough room, or nowhere.
            let place = (0..40).find_map(|_| {
                let half = STAND_WIDE / 2.0;
                let [x, z] = [(); 2].map(|()| random.between(-half, half));
                let far = |(at, room): &([f32; 2], f32)| {
                    (at[0] - x).hypot(at[1] - z) > (room + model.room) / 2.0
                };
                let is_free = x.hypot(z) > 5.0 && taken.iter().all(far);
                is_free.then_some([x, z])
            });
            let [turn, size, tint] = [256.0, 1.0, 1.0].map(|most| random.between(0.0, most));
            let Some([x, z]) = place else { continue };
            taken.push(([x, z], model.room));
            let place = around.translated([x, 0.0, z]);
            let ground = map.height_at(&place);
            let [x, _, z] = place.metres();
            let at = [x as f32, z as f32];
            trees.push(Tree {
                at,
                ground,
                turn: natural::turn_on_slope(map, at, turn as u8),
                size: 100 + (size * 60.0) as u8,
                tint: 80 + (tint * 90.0) as u8,
                model: number(which),
                pull: [0; 2],
                foot: natural::foot_on_slope(map, at),
            });
        }
    }
    trees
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
        foot: Foot::default(),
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
    fn trees_with_shared_branches_keep_the_materials_of_their_species() {
        let pool = jobs::background();
        let numbers: Vec<usize> = (0..SPECIES.len()).collect();
        let own = read(&numbers);
        let shared = read_branched(pool);
        // The file with hemlocks may be missing, but not the one with firs.
        assert_eq!(shared[0].0.species, DOUGLAS_FIR);
        let species: Vec<_> = shared
            .iter()
            .flat_map(|(branched, _)| branched.models.iter().map(|_| branched.species))
            .collect();
        let (models, together) = load_with_branches(read(&numbers), shared, pool);
        let (all, numbers) = together.unwrap();
        assert_eq!(all.trees.len(), numbers.len());
        assert_eq!(numbers.len(), species.len());
        for (tree, (number, species)) in all.trees.iter().zip(numbers.iter().zip(species)) {
            assert_eq!(models.species[*number], species);
            let first = usize::from(models.firsts[species].image);
            let images = first..first + own[species].images.len();
            for vertex in &models.models[*number].meshes[0].vertices {
                let material = usize::from(vertex.material);
                assert!(vertex.material >= GROWN_BARK || images.contains(&material));
            }
            // And its limbs have the young bark of the species.
            let kind = all.kinds[tree.places[0].kind].species;
            let looks = std::iter::once(&all.looks).chain(&all.other_looks);
            let bark = looks.map(|looks| looks.bark).nth(kind).unwrap();
            assert!(models.images[bark] == own[species].images[render::YOUNG_BARK]);
        }
        assert_eq!(models.small_cards, all.small.len());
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
    fn a_stand_has_trees_of_all_sizes_with_room_for_each() {
        let map = world::make(jobs::background());
        let middle = WorldPosition::from_metres(7000, 0.0, 7000);
        let trees = stand_of(&map, &middle, None, |model| model as u8);
        assert_eq!(trees, stand_of(&map, &middle, None, |model| model as u8));
        for (number, model) in MODELS.iter().enumerate() {
            let same = trees
                .iter()
                .filter(|tree| usize::from(tree.model) == number);
            // Fresh folded ones are rare.
            let share = |model: &Model| usize::from(SHARES[usize::from(model.number)]);
            let all: usize = MODELS.iter().map(share).sum();
            let wanted = STAND_TREES * share(model) / all;
            assert!(
                wanted > 0 && same.count() * 4 >= wanted * 3,
                "{}",
                model.name
            );
        }
        let far = |a: &Tree, b: &Tree| (a.at[0] - b.at[0]).hypot(a.at[1] - b.at[1]);
        let room = |tree: &Tree| MODELS[usize::from(tree.model)].room;
        for (number, one) in trees.iter().enumerate() {
            let others = trees[..number].iter();
            let closest = others.map(|other| far(one, other) - (room(one) + room(other)) / 2.0);
            assert!(closest.fold(f32::MAX, f32::min) > -0.01);
        }
        // Small ones stand like the grove, so that measurements stay the same.
        let small = stand_of(&map, &middle, Some(1), |model| MODELS[model].number);
        assert_eq!(small, grove_of(&map, &middle, 1));
        let large = stand_of(&map, &middle, Some(5), |model| MODELS[model].number);
        assert_eq!(large.len(), small.len());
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

    #[test]
    fn better_settings_show_detail_further_away() {
        let tree = BranchChange {
            small: [0.0; 2],
            sprays: [0.0; 2],
            groups: [0.0; 2],
            crowded: render::ANYWHERE,
            pixels: 0.0,
            fade: 0.0,
            picture: 64.8,
            picture_heights: 3.6,
        };
        let changes = Quality::ALL.map(|(quality, _)| quality.change(tree));
        for pair in changes.windows(2) {
            assert!(pair[0].small[1] > pair[1].small[1]);
            assert!(pair[0].sprays[1] > pair[1].sprays[1]);
            assert!(pair[0].groups[1] > pair[1].groups[1]);
            assert!(pair[0].pixels < pair[1].pixels);
        }
        // Whole trees change where the tree says, or they would jump.
        assert!(changes.iter().all(|change| change.picture == tree.picture));
        assert!(changes.iter().all(|change| change.picture_heights == 3.6));
    }
}
