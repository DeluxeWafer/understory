//! What lies and grows on the forest floor around the camera: stones, logs, ferns and
//! shrubs, from the baker's floor.rs.
//!
//! Every square of the world has its own luck, so the same things are there whenever
//! the camera comes back. All the maths for where they are uses whole numbers, or steps
//! that every computer rounds the same way. How much there is of everything comes from
//! measurements in old forests of the western Cascades: see docs/GROUND.md.

mod conditions;
pub mod lab_ground;
mod layers;
mod litterfall;
mod logs;
mod moss;
mod plant_colors;
pub(crate) use moss::{cover, lucky};
mod room;
mod sticks;
#[cfg(test)]
mod survey;

use std::{sync::Arc, time::Instant};

use conditions::Conditions;
use debug_ui::egui;
use ecs::WorldPosition;
use jobs::{Pool, Task};
use lab_ground::Lab;
use render::{
    Blanket, Foot, Forest, ForestData, GroundPlants, Materials, Mosaic, Moss, Pictures, Species,
    Tree, TreeModel, Wind, pictures, tilt,
};
use sim::{GroundMaps, HeightMap, Hills, Noise, OPEN_WATER, Patch, SOAKED, STEPS_PER_METRE};

use crate::{
    forest::{self, Trunk},
    ground,
    litter::{self, Litter, Obstacle, Place},
    low_plants::{LowPlants, likes_sun},
    random::Random,
    trees::read_experiment,
    undergrowth::{self, Layer, Undergrowth},
    world::Land,
};

/// Made by the baker, and not in the repository while it is an experiment.
pub const FILE: &str = "floor.trees";
pub const COMMAND: &str = "cargo run --release -p baker floor assets/experiments";

/// Things are planted this far around the camera, in metres.
const REACH: i32 = 88;
/// The same for low plants and litter, which can't be seen from as far.
const LOW_REACH: i32 = 56;
/// Once the camera has moved this far, they are planted anew.
const MOVED: f32 = 8.0;
/// Up to which distances things are drawn in full detail and in the simpler one. Past the
/// second they fade out, and have to be gone where planting may end: at `REACH - MOVED`.
const NEAR_METRES: [f32; 2] = [13.0, 65.0];
/// Ferns and shrubs become pictures long before that, and those of large ones end after this
/// many metres. From there on, the ground has their colour: see `plants_from_afar` in the
/// renderer's terrain.wgsl.
const PICTURE_METRES: f32 = 140.0;
/// They are planted this far around the camera, in metres.
const PICTURE_REACH: i32 = 176;

/// "Completely", as in forest.rs.
const ALL: i32 = 256;
const SEED: u64 = 11;

/// So many of the pictures in floor.trees, at the end, are wood and its normal maps in turns: see
/// [`Materials::bumpy`].
pub const BUMPY: usize = 8;
/// Which of those pictures rocks and logs show with and without moss, on the floor in layers. A test
/// in the baker compares them.
pub const MOSS: Moss = Moss {
    picture: 1,
    below: [0, 2],
    wood_from: kind::LOGS,
};

/// The models, in the order of `named_shapes` in the baker's floor.rs. That uses these names,
/// and a test there compares the order.
pub mod kind {
    pub const STONE: u8 = 0;
    pub const MOSSY_STONE: u8 = 1;
    pub const BOULDER: u8 = 2;
    pub const MOSSY_BOULDER: u8 = 3;
    pub const BASALT: u8 = 4;
    pub const COBBLES: u8 = 5;
    pub const RUBBLE: u8 = 6;
    pub const OUTCROPS: u8 = 7;
    /// Five of these, by decay.
    pub const LOGS: u8 = 10;
    /// Three of these: the second to fourth stage of decay.
    pub const LARGE_LOGS: u8 = 15;
    /// Fine twigs and cones.
    pub const TWIGS: u8 = 18;
    /// Sword ferns, from the plant lab: 24 fronds and 18. More of them are at `FERNS`.
    pub const LARGE_FERN: u8 = 19;
    pub const SMALL_FERN: u8 = 20;
    pub const SALAL: u8 = 21;
    pub const OREGON_GRAPE: u8 = 22;
    pub const OXALIS: u8 = 23;
    pub const RHODODENDRON: u8 = 24;
    pub const HUCKLEBERRY: u8 = 25;
    /// Two of these, for thin and thick trunks.
    pub const MOUND: u8 = 26;
    /// Two of these too: what leans on them.
    pub const LEANING: u8 = 28;
    /// Three of these: low plants that cover the ground.
    pub const CARPETS: u8 = 30;
    /// Two of these: twigs and flakes of bark, mostly dry and mostly wet.
    pub const LITTER: u8 = 33;
    /// Two of these: old branches stacked up to 26 cm, and newer ones up to 40 cm.
    pub const PILES: u8 = 35;
    /// Two of these: a large branch, and the trunk of a small tree.
    pub const LIMBS: u8 = 37;
    /// Seven more forms of sword fern, in the order of `FORMS` in the baker's ferns.rs.
    pub const FERNS: u8 = 39;
    pub const YOUNG_FERN: u8 = FERNS;
    pub const OLD_FERN: u8 = FERNS + 1;
    pub const SUN_FERN: u8 = FERNS + 2;
    pub const DOUBLE_FERN: u8 = FERNS + 3;
    pub const GIANT_FERN: u8 = FERNS + 4;
    /// Grows on trunks and rocks, towards its x axis.
    pub const HALF_FERN: u8 = FERNS + 5;
    pub const UNEVEN_FERN: u8 = FERNS + 6;
    /// Four more forms of [`SALAL`], in the order of `FORMS` in the baker's shrubs.rs.
    pub const SALALS: u8 = FERNS + 7;
    pub const SALAL_THICKET: u8 = SALALS;
    pub const SMALL_SALAL: u8 = SALALS + 1;
    pub const SUN_SALAL: u8 = SALALS + 2;
    pub const SHADE_SALAL: u8 = SALALS + 3;
    /// Two of these, in the order of `FORMS` in the baker's sprays.rs.
    pub const RED_HUCKLEBERRIES: u8 = SALALS + 4;
    pub const RED_HUCKLEBERRY: u8 = RED_HUCKLEBERRIES;
    /// Only on logs, and gone as soon as those are.
    pub const YOUNG_RED_HUCKLEBERRY: u8 = RED_HUCKLEBERRIES + 1;
    /// Two more forms of [`HUCKLEBERRY`], and another species, in the order of `FORMS` in the baker's huckleberry.rs.
    pub const HUCKLEBERRIES: u8 = RED_HUCKLEBERRIES + 2;
    pub const SUN_HUCKLEBERRY: u8 = HUCKLEBERRIES;
    pub const SHADE_HUCKLEBERRY: u8 = HUCKLEBERRIES + 1;
    /// Oval-leaf huckleberry.
    pub const OVAL_HUCKLEBERRY: u8 = HUCKLEBERRIES + 2;
    /// From the plant lab, like the sword ferns, but on wet ground.
    pub const LADY_FERN: u8 = HUCKLEBERRIES + 3;
    /// A large, dense form of [`RHODODENDRON`].
    pub const RHODODENDRON_THICKET: u8 = LADY_FERN + 1;
    /// From the plant lab, too: thick stems full of spines, on wet ground.
    pub const DEVILS_CLUB: u8 = RHODODENDRON_THICKET + 1;
    /// All low plants from the baker's ground_plants.rs begin here, and are in its order. Two
    /// each of the first three.
    pub const LOW_PLANTS: u8 = DEVILS_CLUB + 1;
    pub const TWINFLOWER: u8 = LOW_PLANTS;
    pub const BUNCHBERRY: u8 = LOW_PLANTS + 2;
    pub const VANILLA_LEAF: u8 = LOW_PLANTS + 4;
    /// The second model of [`OXALIS`].
    pub const MORE_OXALIS: u8 = LOW_PLANTS + 6;
    pub const GOLDTHREAD: u8 = LOW_PLANTS + 7;
    pub const INSIDE_OUT: u8 = LOW_PLANTS + 8;
    pub const DEER_FERN: u8 = LOW_PLANTS + 9;
    pub const FOAMFLOWER: u8 = LOW_PLANTS + 10;
    pub const TRILLIUM: u8 = LOW_PLANTS + 11;
    pub const PRINCES_PINE: u8 = LOW_PLANTS + 12;
    pub const BEADLILY: u8 = LOW_PLANTS + 13;
    pub const VIOLET: u8 = LOW_PLANTS + 14;
    pub const SOLOMONS_SEAL: u8 = LOW_PLANTS + 15;
    pub const BLACKBERRY: u8 = LOW_PLANTS + 16;
    pub const BEARGRASS: u8 = LOW_PLANTS + 17;
    /// Broken logs, only on the floor in layers: the second to fifth stage of decay, each in the
    /// two lengths of `LOG_PIECES`.
    pub const PIECES: u8 = LOW_PLANTS + 18;
    pub const COUNT: usize = PIECES as usize + 8;
}

/// A plant, and where it likes to be. Ranges are like those in forest.rs.
struct Plant {
    kind: u8,
    /// Which part of the undergrowth map it follows.
    layer: Layer,
    /// How much ground one covers, in hundredths of a square metre.
    covers: i32,
    /// How much of the ground it covers where everything is right, in thousandths.
    cover: i32,
    height: [i32; 4],
    wetness: [i32; 4],
    /// How much it likes sunny slopes, or below 0, shady ones: see `likes_sun`.
    sun: i32,
    /// Whether it makes large, connected thickets, and grows better on fertile ground.
    thickets: Option<Thickets>,
}

/// Where one kind of plant takes over a part of the forest, about 100 m wide, and what it is
/// like there. Each kind has its own noise for it.
struct Thickets {
    /// How much ground one plant covers there, and how much of it all of them do together, like
    /// `Plant::covers` and `Plant::cover`. Above 1000 they reach into each other.
    covers: i32,
    cover: i32,
    /// From where to where they begin: the noise, from about -256 to 256, plus how much more
    /// fertile the ground is than usual. Lower numbers make more of them.
    range: [i32; 2],
}

/// How much each kind covers, and at which heights most of them grow, follows the 79 real plots
/// on the map, and so do ferns. So does wetness where the plots are clear about it: see
/// docs/GROUND_PLOTS.md.
///
/// The two kinds of fern are places where ferns grow, moist and dry: `Planter::fern` chooses
/// their forms, and `covers` is the average of those. `Planter::salal` does it for salal.
const PLANTS: [Plant; 11] = [
    Plant {
        kind: kind::LARGE_FERN,
        layer: Layer::Herbs,
        covers: 150,
        cover: 13,
        height: [-1, 0, 750, 1200],
        wetness: [0, 60, 225, 255],
        sun: 0,
        thickets: None,
    },
    Plant {
        kind: kind::SMALL_FERN,
        layer: Layer::Herbs,
        covers: 70,
        cover: 6,
        height: [-1, 0, 1000, 1350],
        wetness: [0, 40, 130, 190],
        sun: 0,
        thickets: None,
    },
    Plant {
        kind: kind::SALAL,
        layer: Layer::Shrubs,
        covers: 150,
        cover: 390,
        height: [-1, 0, 700, 1000],
        wetness: [-1, 0, 80, 130],
        sun: 0,
        thickets: Some(Thickets {
            covers: 1000,
            cover: 2100,
            range: [215, 265],
        }),
    },
    Plant {
        kind: kind::OREGON_GRAPE,
        layer: Layer::Shrubs,
        covers: 55,
        cover: 290,
        height: [-1, 0, 1050, 1400],
        wetness: [-1, 20, 160, 240],
        sun: 0,
        thickets: None,
    },
    Plant {
        kind: kind::OXALIS,
        layer: Layer::Herbs,
        covers: 110,
        cover: 60,
        height: [-1, 0, 600, 800],
        wetness: [170, 220, 240, 255],
        sun: 0,
        thickets: None,
    },
    Plant {
        kind: kind::RHODODENDRON,
        layer: Layer::Shrubs,
        covers: 320,
        cover: 385,
        height: [300, 550, 1250, 1500],
        wetness: [-1, 0, 90, 140],
        sun: 0,
        thickets: Some(Thickets {
            covers: 800,
            cover: 1900,
            range: [230, 290],
        }),
    },
    Plant {
        kind: kind::HUCKLEBERRY,
        layer: Layer::Shrubs,
        covers: 150,
        cover: 370,
        height: [950, 1450, 1650, 2000],
        wetness: [0, 40, 200, 250],
        sun: 0,
        thickets: None,
    },
    // From the lowest places up to about 1200 m on the west side of the Cascades. Most of them
    // stand on dead wood instead: see `Planter::shrubs_on_log`. How many there are is a guess.
    Plant {
        kind: kind::RED_HUCKLEBERRY,
        layer: Layer::Shrubs,
        covers: 210,
        cover: 64,
        height: [-1, 0, 900, 1250],
        wetness: [20, 70, 200, 245],
        sun: 0,
        thickets: None,
    },
    // On wet ground, up to where snow lies long. How many there are is a guess.
    Plant {
        kind: kind::LADY_FERN,
        layer: Layer::Herbs,
        covers: 170,
        cover: 130,
        height: [300, 1000, 1350, 1700],
        wetness: [165, 215, 254, 255],
        sun: 0,
        thickets: None,
    },
    // Oval-leaf huckleberry grows from the coast to the highest forests, and mostly at middle
    // heights: see docs/UNDERGROWTH_SPECIES.md. In the real plots it keeps to shady slopes.
    Plant {
        kind: kind::OVAL_HUCKLEBERRY,
        layer: Layer::Shrubs,
        covers: 195,
        cover: 275,
        height: [650, 1080, 1200, 1600],
        wetness: [40, 110, 235, 255],
        sun: -800,
        thickets: None,
    },
    // Moist, shady slopes, mostly from 1000 m on, as in the real plots. There, most of it is on
    // ground of middling wetness, and books call it a plant of wet ground: this is in between.
    // It is the last one, so all others stay where they were.
    Plant {
        kind: kind::DEVILS_CLUB,
        layer: Layer::Shrubs,
        covers: 120,
        cover: 270,
        height: [850, 1080, 1350, 1650],
        wetness: [40, 200, 254, 255],
        sun: -900,
        thickets: None,
    },
];

/// The average colours of the leaves of [`PLANTS`], as `render::leaf_color` finds them in the
/// pictures of their models, before `plant_colors.rs` makes them darker. A test compares them if the file with the models is there.
const COLORS: [[u8; 3]; PLANTS.len()] = [
    [59, 90, 32],
    [39, 69, 22],
    [35, 51, 21],
    [53, 78, 44],
    [107, 153, 61],
    [52, 76, 38],
    [40, 73, 51],
    [64, 107, 45],
    [47, 96, 40],
    [66, 105, 61],
    [58, 103, 31],
];
/// The same for all low plants together.
const LOW_COLOR: [u8; 3] = [61, 90, 42];

/// Up to how many metres away pictures of each model are drawn, for `Forest::picture_metres`.
const PICTURES: [f32; kind::COUNT] = {
    let mut all = [0.0; kind::COUNT];
    let mut model = 0;
    while model < kind::COUNT {
        if has_pictures(model as u8) {
            all[model] = PICTURE_METRES;
        }
        model += 1;
    }
    all
};

/// Whether a model is a fern or a shrub that stands upright on the ground.
const fn has_pictures(model: u8) -> bool {
    matches!(
        model,
        kind::LARGE_FERN..=kind::OREGON_GRAPE
            | kind::RHODODENDRON
            | kind::HUCKLEBERRY
            | kind::FERNS..kind::LOW_PLANTS
    ) && !matches!(model, kind::HALF_FERN | kind::YOUNG_RED_HUCKLEBERRY)
}

/// How much ground each form of sword fern covers, like `Plant::covers`, from how wide the
/// models are.
const FERN_COVERS: [(u8, i32); 9] = [
    (kind::LARGE_FERN, 150),
    (kind::SMALL_FERN, 95),
    (kind::YOUNG_FERN, 37),
    (kind::OLD_FERN, 260),
    (kind::SUN_FERN, 90),
    (kind::DOUBLE_FERN, 190),
    (kind::GIANT_FERN, 1100),
    (kind::HALF_FERN, 30),
    (kind::UNEVEN_FERN, 130),
];

/// The same for salal. Thickets have an edge of single branches, which isn't counted.
const SALAL_COVERS: [(u8, i32); 5] = [
    (kind::SALAL, 200),
    (kind::SALAL_THICKET, 1000),
    (kind::SMALL_SALAL, 28),
    (kind::SUN_SALAL, 125),
    (kind::SHADE_SALAL, 300),
];

/// The same for thinleaf huckleberry.
const HUCKLEBERRY_COVERS: [(u8, i32); 3] = [
    (kind::HUCKLEBERRY, 120),
    (kind::SUN_HUCKLEBERRY, 82),
    (kind::SHADE_HUCKLEBERRY, 260),
];

/// How much ground a large plant covers, like `Plant::covers`. `None` for everything else.
fn plant_covers(model: u8) -> Option<i32> {
    if model == kind::RHODODENDRON_THICKET {
        return Some(800);
    }
    (FERN_COVERS
        .iter()
        .chain(&SALAL_COVERS)
        .chain(&HUCKLEBERRY_COVERS)
        .copied())
    .chain(PLANTS.iter().map(|plant| (plant.kind, plant.covers)))
    .find(|plant| plant.0 == model)
    .map(|plant| plant.1)
}

/// The slope that [`tilt`] was made of.
fn untilt(pull: [i8; 2]) -> f32 {
    f32::from((pull[1] << 4) | (pull[0] & 15)) / 100.0
}

/// Which of 64 turns points the x axis of a model towards the sun: that is where branches
/// of salal reach in the baker's shrubs.rs. A test compares it with the renderer's `TO_SUN`.
const TO_SUN: i32 = 57;

/// Places on the sides of the three kinds of outcrops where a half fern can hold on: where,
/// in metres, and which of 64 turns it grows towards. A test in the baker compares them with
/// the models.
pub const LEDGES: [[([f32; 3], i32); 4]; 3] = [
    [
        ([0.99, 0.77, -0.99], 8),
        ([-1.15, 1.32, -1.15], 24),
        ([-0.20, 1.10, 0.20], 40),
        ([0.92, 0.66, 0.92], 56),
    ],
    [
        ([0.58, 1.47, -0.58], 8),
        ([-1.13, 2.52, -1.13], 24),
        ([-1.15, 2.10, 1.15], 40),
        ([1.27, 1.26, 1.27], 56),
    ],
    [
        ([1.28, 0.60, -1.28], 8),
        ([-0.69, 1.02, -0.69], 24),
        ([-1.43, 0.85, 1.43], 40),
        ([1.31, 0.51, 1.31], 56),
    ],
];

/// Low plants are at most this tall for the renderer, in metres, or they would be drawn further
/// away than they are planted. The baker makes sure of that.
pub const LOW_TALLEST: f32 = 0.25;

/// How much ground a carpet of low plants covers, like `Plant::covers`.
#[cfg(test)]
const CARPET: i32 = 200;

/// How thick the trunks are that the two sizes of `kind::MOUND` and `kind::LEANING` are made
/// for: half of that, in centimetres. The baker makes them for this.
pub const MOUND_TRUNKS: [i32; 2] = [40, 100];
/// Trunks thinner than this have nothing around them.
const THIN_TRUNK: i32 = 20;

/// How many metres of wood up to 6, 25, 76 and 229 mm thick are in `kind::TWIGS`, both of
/// `kind::LITTER`, both of `kind::PILES` and both of `kind::LIMBS`. A test in the baker
/// compares them with the models.
pub const WOOD_METRES: [[f32; 4]; 7] = [
    [10.3, 0.0, 0.0, 0.0],
    [4.2, 9.7, 0.0, 0.0],
    [4.1, 10.0, 0.0, 0.0],
    [4.4, 40.3, 22.8, 0.0],
    [6.5, 37.7, 21.3, 0.0],
    [0.0, 3.2, 0.0, 5.0],
    [0.0, 2.0, 2.0, 9.0],
];
/// How far the ground may be from a straight line below something long, in metres. A guess:
/// about half as much as the thickest logs.
const UNEVEN: f32 = 0.75;
/// Half of the length of the two kinds of `kind::LIMBS`, in decimetres.
const LIMB_HALF: [i32; 2] = [25, 45];
/// Of 256 squares of 4 m, how many have one of them where the usual amount is shed.
const LIMBS: i32 = 230;

/// How much wood is in the two sizes of logs, in litres, and how thick they are, in
/// sixteenths of a metre.
#[cfg(test)]
const LOG_LITRES: [i32; 2] = [1700, 26_300];
const LOG_RADIUS: [i32; 2] = [4, 10];
/// Length of the models of both, and how thick they are at both ends, in metres. The baker
/// makes them from this.
pub const LOG_METRES: [(f32, [f32; 2]); 2] = [(13.0, [0.55, 0.25]), (34.0, [1.3, 0.65])];
/// The same for the two lengths of `kind::PIECES`. They taper like the trunk that they were part
/// of. With the longer models of whole logs, there is one for about 4, 10 and 30 times as long as
/// thick, which are common in the survey of docs/FLOOR_PLAN.md.
pub const LOG_PIECES: [(f32, [f32; 2]); 2] = [(3.6, [0.9, 0.83]), (9.5, [0.9, 0.72])];
/// How high a log's top is at each stage of decay, in halves of its width. A test in the baker
/// compares this with the models.
pub const LOG_TOPS: [f32; 5] = [1.95, 1.84, 1.56, 1.0, 0.58];
/// Half of the thickness in metres up to which litter can hide a log. A guess.
const THIN_LOG: f32 = 0.18;
/// Half of their length in metres.
const LOG_HALF: [i32; 2] = [6, 17];
/// The smallest `Tree::size` of both, and how many there are from there on. Large ones go
/// from 0.7 to 1.4 m, as thick as the firs that stand in old forests. Small ones are all
/// about the size of their model.
const LOG_SIZES: [[i32; 2]; 2] = [[104, 48], [13, 141]];
/// Trunks are known this far outside of what is planted, in metres. The largest log
/// reaches 19 m from its middle, and has to lie the same wherever the camera is.
const TRUNKS_AROUND: i32 = 24;
/// Of 1000 logs, how many are in each stage of decay. Of the second stage it is known:
/// 16 of 266 cubic metres. The others are a guess, from how long each stage takes.
const DECAYS: [i32; 5] = [25, 60, 340, 370, 205];

/// Above these, branches lie in piles and next to each other, and fine twigs everywhere. In
/// parts of `ALL`, which is what usually comes down. Chosen so that there is as much wood as
/// in surveys.
const MANY_BRANCHES: i32 = 305;
const SOME_BRANCHES: i32 = 280;
const ALL_TWIGS: i32 = 40;
/// More than this doesn't stay in one place.
const MOST_BRANCHES: i32 = 4 * ALL;
/// Of 1000 square metres that nothing sheds on, how many still have a few twigs.
const LEAST_TWIGS: i32 = 750;
/// How many times the usual amount of large plants grows where [`render::lushness`] is 1. It
/// falls evenly towards `NO_PLANTS`, of 1000, which is far below 0: even the barest parts of the
/// forest have a third, because 9 of 10 real plots have at least 30% of their ground below plants.
const MOST_PLANTS: i32 = 1;
const NO_PLANTS: i32 = -500;

/// What a tree sheds comes down within this many metres of it. Leaf litter on a square metre
/// follows the thickness of the trunks within about 8 m: see docs/GROUND.md.
const SHED_REACH: i32 = 10;
/// Of square metres of trunk per hectare, what a place in the forest has on average.
const USUAL_TRUNKS: i32 = 130;

/// Patches in which one kind of plant takes over.
const PATCHES: Hills = Hills {
    widest_log2: 4,
    strength: 512,
    roughness: 60,
    octaves: 2,
};

/// Parts of the forest with older and younger ferns, about 100 m wide.
const FERN_AGES: Hills = Hills {
    widest_log2: 7,
    ..PATCHES
};

/// Parts of the forest with [`Thickets`], about 100 m wide and mostly far from each other.
const THICKETS: Hills = Hills {
    widest_log2: 8,
    ..PATCHES
};
/// The middle of how fertile the ground is where rhododendron and salal grow.
const USUAL_FERTILITY: i32 = 121;

/// What there is of everything at one place.
struct Site<'a> {
    patch: &'a Patch,
    height: i32,
    /// Of 45 degrees, in parts of `ALL`.
    steep: i32,
    /// Which way that is: how much the ground rises to the east and south.
    rise: [i32; 2],
}

impl<'a> Site<'a> {
    /// `rise` is how much higher the ground is to the east and south, `metres` further on.
    fn new(patch: &'a Patch, height: i32, rise: [f32; 2], metres: i32) -> Self {
        let rise = rise.map(|rise| (rise * 100.0) as i32);
        let [east, south] = rise;
        Self {
            patch,
            height,
            steep: (east * east + south * south).isqrt() * ALL / (100 * metres),
            rise,
        }
    }
}

/// Trunks in squares of 16 m, so that those close to a place are found quickly.
struct Trunks {
    /// The first square, and how many there are along x.
    first: [i32; 2],
    across: i32,
    /// Row after row. Trunks outside of them are left out.
    squares: Vec<Vec<Trunk>>,
}

impl Trunks {
    /// Sixteenths of a metre.
    const SIDE: i32 = 16 * 16;

    /// `from` and `to` are corners in metres.
    fn new(trunks: Vec<Trunk>, from: [i32; 2], to: [i32; 2]) -> Self {
        let [first, last] = [from, to].map(|at| at.map(|at| at.div_euclid(16)));
        let [across, down] = [0, 1].map(|axis| last[axis] - first[axis] + 1);
        let mut squares = vec![Vec::new(); (across * down) as usize];
        for trunk in trunks {
            let [x, z] = [0, 1].map(|axis| trunk.at[axis].div_euclid(Self::SIDE) - first[axis]);
            if (0..across).contains(&x) && (0..down).contains(&z) {
                squares[(z * across + x) as usize].push(trunk);
            }
        }
        Self {
            first,
            across,
            squares,
        }
    }

    /// All in the squares that are at most `reach` away, and so also some that are further.
    /// Everything in sixteenths of a metre.
    fn near(&self, at: [i32; 2], reach: i32) -> impl Iterator<Item = &Trunk> {
        let down = self.squares.len() as i32 / self.across;
        let ends = [-reach, reach].map(|far| {
            [0, 1].map(|axis| (at[axis] + far).div_euclid(Self::SIDE) - self.first[axis])
        });
        let columns = ends[0][0].max(0)..=ends[1][0].min(self.across - 1);
        let rows = ends[0][1].max(0)..=ends[1][1].min(down - 1);
        rows.flat_map(move |z| columns.clone().map(move |x| z * self.across + x))
            .flat_map(|square| &self.squares[square as usize])
    }
}

/// What a log's model looks like, before it is scaled.
struct LogShape {
    /// Length, and how thick it is at both ends, in metres.
    long: f32,
    ends: [f32; 2],
    /// From 0 for a log that has just fallen, to 4.
    decay: u8,
    /// Half of the length and thickness of its outline, for what makes room for it.
    half: f32,
    radius: f32,
}

/// `None` for everything that isn't a log.
fn log_shape(model: u8) -> Option<LogShape> {
    let whole = |large: usize, decay| {
        let (long, ends) = LOG_METRES[large];
        LogShape {
            long,
            ends,
            decay,
            half: LOG_HALF[large] as f32,
            radius: LOG_RADIUS[large] as f32 / 16.0,
        }
    };
    Some(match model {
        kind::LOGS..kind::LARGE_LOGS => whole(0, model - kind::LOGS),
        kind::LARGE_LOGS..kind::TWIGS => whole(1, model - kind::LARGE_LOGS + 1),
        kind::PIECES.. if usize::from(model) < kind::COUNT => {
            let number = model - kind::PIECES;
            let (long, ends) = LOG_PIECES[usize::from(number) % LOG_PIECES.len()];
            LogShape {
                long,
                ends,
                decay: number / LOG_PIECES.len() as u8 + 1,
                half: long / 2.0,
                radius: (ends[0] + ends[1]) / 4.0,
            }
        }
        _ => return None,
    })
}

struct Planter<'a> {
    map: &'a HeightMap,
    ground: &'a GroundMaps,
    undergrowth: &'a Undergrowth,
    patches: [Patches; PLANTS.len()],
    /// In which parts of the forest ferns are old, and where they are young.
    fern_ages: Noise,
    /// Where branches have piled up.
    piles: Noise,
    /// Where many trees lie, on the floor in layers.
    wood_noise: Noise,
    /// Where moss does better than one can explain, on the floor in layers.
    moss_chance: Noise,
    low_plants: LowPlants,
    trunks: Trunks,
    /// Which way a model points after each of the 64 turns that there are.
    turns: [[f32; 2]; 64],
    things: Vec<Tree>,
    /// The floor in layers collects fallen trees here, to break them. `None` for whole logs.
    fallen: Option<Vec<logs::Fallen>>,
    /// Once it is known.
    litter: Option<Litter>,
    /// Only for the floor in layers.
    conditions: Option<Conditions>,
}

/// Plants everything around a place without the lab's ground. Always the same for the same place.
fn grow(
    map: &HeightMap,
    ground: &GroundMaps,
    undergrowth: &Undergrowth,
    around: [i32; 2],
) -> Vec<Tree> {
    let from = around.map(|at| (at - REACH).div_euclid(16) * 16);
    let to = around.map(|at| (at + REACH).div_euclid(16) * 16 + 15);
    let mut planter = Planter::new(map, ground, undergrowth, from, to);
    for (corner, away) in squares(ground, around, REACH) {
        planter.square(corner);
        planter.cover(corner, away < (LOW_REACH + 8).pow(2));
    }
    planter.things
}

/// The corners of all squares of 16 m that `reach` metres around a place touch, and how far
/// their middles are away from it, squared. Things that follow each other are close together.
fn squares(
    ground: &GroundMaps,
    around: [i32; 2],
    reach: i32,
) -> impl Iterator<Item = ([i32; 2], i32)> {
    let last = ground.side() as i32 * sim::PATCH - 1;
    let [xs, zs] = around.map(|at| {
        let first = (at - reach).div_euclid(16) * 16;
        (first..=at + reach).step_by(16)
    });
    zs.flat_map(move |z| xs.clone().map(move |x| [x, z]))
        .filter(move |corner| corner.iter().all(|at| (32..last - 48).contains(at)))
        .map(move |corner| {
            let [dx, dz] = [0, 1].map(|axis| corner[axis] + 8 - around[axis]);
            (corner, dx * dx + dz * dz)
        })
        .filter(move |(_, away)| *away < (reach + 8).pow(2))
}

/// The ferns and shrubs further away than what `grow` plants: those that have pictures.
/// They are the same that it plants there once the camera is closer.
fn grow_far(
    map: &HeightMap,
    ground: &GroundMaps,
    undergrowth: &Undergrowth,
    around: [i32; 2],
) -> Vec<Tree> {
    let [from, to] = [-PICTURE_REACH - 16, PICTURE_REACH + 16].map(|far| around.map(|at| at + far));
    let mut planter = Planter::new(map, ground, undergrowth, from, to);
    for (corner, away) in squares(ground, around, PICTURE_REACH) {
        if away >= (REACH + 8).pow(2) {
            planter.small_things(corner);
        }
    }
    planter.things.retain(|thing| has_pictures(thing.model));
    planter.things
}

/// Where each of [`PLANTS`] takes over.
fn patches() -> [Patches; PLANTS.len()] {
    std::array::from_fn(|number| Patches {
        usual: Noise::new(SEED + number as u64, &PATCHES),
        thickets: Noise::new(SEED + 50 + number as u64, &THICKETS),
    })
}

/// Where one kind of plant grows more than elsewhere.
struct Patches {
    usual: Noise,
    thickets: Noise,
}

impl Patches {
    /// How much a place is part of a thicket, from 0 to `ALL`.
    fn thicket(&self, plant: &Plant, patch: &Patch, [x, z]: [i32; 2]) -> i32 {
        let Some(Thickets { range, .. }) = &plant.thickets else {
            return 0;
        };
        let noise = self.thickets.height(x, z) / STEPS_PER_METRE;
        let fertile = i32::from(patch.fertility) - USUAL_FERTILITY;
        suits(noise + fertile, [range[0], range[1], 10_000, 10_001])
    }
}

/// How many plants of a kind grow at a place, and what they are like.
#[derive(Clone, Copy)]
struct Share {
    /// Of 1000 square metres, how many have one.
    count: i32,
    /// How much of a thicket it is, from 0 to `ALL`.
    thicket: i32,
}

impl Share {
    /// How much ground all of them cover, in parts of 100,000.
    fn covers(&self, plant: &Plant) -> i32 {
        let thicket = plant
            .thickets
            .as_ref()
            .map_or(0, |thickets| thickets.covers);
        self.count * (plant.covers + (thicket - plant.covers) * self.thicket / ALL)
    }
}

fn share(
    patches: &Patches,
    undergrowth: &Undergrowth,
    plant: &Plant,
    site: &Site,
    [x, z]: [i32; 2],
) -> Share {
    // From about -256 to 256, and mostly much closer to 0.
    let noise = patches.usual.height(x, z) / STEPS_PER_METRE;
    let lush = (render::lushness([x, z].map(|at| at as f32)) * 1000.0) as i32;
    // Poor ground has half as many of those that need fertile ground, and rich ground more.
    let fertility = match plant.thickets {
        Some(_) => ALL / 2 + i32::from(site.patch.fertility) * ALL / 2 / USUAL_FERTILITY,
        None => ALL,
    };
    let allowed = [
        suits(site.height, plant.height),
        suits(i32::from(site.patch.wetness), plant.wetness),
        ALL - i32::from(site.patch.rockiness) * 3 / 4,
        likes_sun(plant.sun, site.patch),
    ];
    let factors = [
        (ALL + noise * 4).clamp(0, ALL * 2),
        // Some parts of the forest have hardly any plants, and others are full of them.
        (lush - NO_PLANTS).max(0) * MOST_PLANTS * ALL / (1000 - NO_PLANTS),
        undergrowth.at(plant.layer, [x, z]) * ALL / undergrowth::USUAL,
        fertility,
    ];
    let times = |all: i32, factors: &[i32]| factors.iter().fold(all, |all, by| all * by / ALL);
    let usual = times(plant.cover * 100 / plant.covers * 16, &allowed);
    let usual = times(usual, &factors);
    let thicket = patches.thicket(plant, site.patch, [x, z]);
    // A thicket has as many as fit, whatever the rest of the forest is like.
    let dense = plant.thickets.as_ref().map_or(0, |thickets| {
        times(thickets.cover * 100 / thickets.covers * 16, &allowed)
    });
    Share {
        count: (usual + (dense - usual) * thicket / ALL) / 16,
        thicket,
    }
}

/// Which plants grow in every patch of the world, for far ground.
pub fn from_afar(
    map: &HeightMap,
    ground: &GroundMaps,
    undergrowth: &Undergrowth,
    pool: &Pool,
) -> GroundPlants {
    let side = ground.side();
    let noises = patches();
    let (large_colors, low_color) = plant_colors::from_afar(&COLORS, LOW_COLOR);
    let mut large = vec![[0; 4]; side * side];
    pool.for_each_chunk(&mut large, side, |z, row| {
        for (x, large) in row.iter_mut().enumerate() {
            let patch = &ground.patches()[z * side + x];
            if patch.wetness == OPEN_WATER {
                continue;
            }
            let middle = [x, z].map(|at| at as i32 * sim::PATCH + sim::PATCH / 2);
            let place = WorldPosition::from_metres(middle[0], 0.0, middle[1]);
            let site = Site {
                patch,
                height: map.height_at(&place) as i32,
                steep: 0,
                rise: [0; 2],
            };
            // Of 100,000: `share` is how many of them grow on 1000 square metres.
            let covers: [i32; PLANTS.len()] = std::array::from_fn(|number| {
                let plant = &PLANTS[number];
                share(&noises[number], undergrowth, plant, &site, middle).covers(plant)
            });
            let all = covers.iter().sum::<i32>().max(1);
            let part = |part: usize| {
                let sum: i32 = (covers.iter().zip(&large_colors))
                    .map(|(cover, color)| cover * i32::from(color[part]))
                    .sum();
                (sum / all) as u8
            };
            let cover = (all * 255 / 100_000).min(255) as u8;
            *large = [part(0), part(1), part(2), cover];
        }
    });
    let [red, green, blue] = low_color;
    let low = (undergrowth.low_plants().iter())
        .zip(ground.patches())
        .map(|(growth, patch)| {
            let is_land = patch.wetness != OPEN_WATER;
            [red, green, blue, if is_land { *growth } else { 0 }]
        })
        .collect();
    GroundPlants { side, large, low }
}

/// How far out the bark of a thick trunk is at some height above the ground, in its radii.
/// The middle of what the models have: they are wider below, most of all at their roots.
fn bark_at(above: f32) -> f32 {
    1.0 + 0.25 * (1.4 - above).max(0.0)
}

/// Sines and cosines from the standard library differ between computers. Turning again
/// and again by the same angle doesn't.
fn turns() -> [[f32; 2]; 64] {
    const COS: f32 = 0.995_184_7;
    const SIN: f32 = 0.098_017_14;
    let mut towards = [1.0f32, 0.0];
    std::array::from_fn(|_| {
        let now = towards;
        let [x, z] = now;
        // The other way around from above: see `turned` in tree_data.wgsl.
        towards = [x * COS + z * SIN, z * COS - x * SIN];
        now
    })
}

/// How good a value is, from 0 to `ALL`.
fn suits(value: i32, range: [i32; 4]) -> i32 {
    forest::suits(value, range)
}

/// Whether a stone has grown a layer of moss. That is rare, except where it is wet.
fn is_mossy(wetness: u8, random: &mut Random) -> bool {
    /// Of 100, on the driest and wettest ground, and in streams, where floods scour them.
    const MOSSY: [i32; 3] = [3, 85, 60];
    let likely = match wetness {
        OPEN_WATER => MOSSY[2],
        _ => {
            MOSSY[0] + (MOSSY[1] - MOSSY[0]) * suits(i32::from(wetness), [80, 220, 255, 256]) / ALL
        }
    };
    random.below(100) < likely
}

/// Another number for every square and use.
fn luck(use_for: u64, [x, z]: [i32; 2]) -> Random {
    let mut random = Random((SEED << 56) ^ (use_for << 48) ^ ((z as u64) << 24) ^ x as u64);
    random.below(2);
    random
}

/// How much the trees around a place shed there: `ALL` where that is the usual amount. They
/// shed as much as their trunks have area, and less of it further away.
fn shed<'a>(trunks: impl Iterator<Item = &'a Trunk>, at: [i32; 2]) -> i32 {
    /// In sixteenths of a metre, squared.
    const REACH: i32 = (SHED_REACH * 16).pow(2);
    let sum: i64 = trunks
        .map(|trunk| {
            let away = [0, 1].map(|axis| trunk.at[axis] - at[axis]);
            let left = i64::from((REACH - away[0] * away[0] - away[1] * away[1]).max(0));
            i64::from(trunk.radius * trunk.radius) * (left * left / i64::from(REACH))
        })
        .sum();
    // A third of the circle's area is what is left of it with these weights. So this is the
    // area of trunks per hectare, in square metres, as if they stood evenly.
    let trunks = sum / i64::from(REACH) * i64::from(ALL) * 3 / i64::from(SHED_REACH.pow(2));
    (trunks / i64::from(USUAL_TRUNKS)) as i32
}

impl<'a> Planter<'a> {
    /// `from` and `to` are the corners of what will be planted, in metres.
    fn new(
        map: &'a HeightMap,
        ground: &'a GroundMaps,
        undergrowth: &'a Undergrowth,
        from: [i32; 2],
        to: [i32; 2],
    ) -> Self {
        let corners = [
            from.map(|at| at - TRUNKS_AROUND),
            to.map(|at| at + TRUNKS_AROUND),
        ];
        let trunks = forest::trunks(map, ground, corners[0], corners[1]);
        Self {
            map,
            ground,
            undergrowth,
            patches: patches(),
            fern_ages: Noise::new(SEED + 40, &FERN_AGES),
            piles: Noise::new(SEED + 20, &PATCHES),
            wood_noise: Noise::new(SEED + 41, &FERN_AGES),
            moss_chance: Noise::new(SEED + 42, &moss::CHANCE),
            low_plants: LowPlants::new(),
            trunks: Trunks::new(trunks, corners[0], corners[1]),
            turns: turns(),
            things: Vec::new(),
            fallen: None,
            litter: None,
            conditions: None,
        }
    }

    /// The same for the floor in layers, where everything follows the same conditions.
    fn in_layers(
        map: &'a HeightMap,
        ground: &'a GroundMaps,
        undergrowth: &'a Undergrowth,
        from: [i32; 2],
        to: [i32; 2],
    ) -> Self {
        let mut planter = Self::new(map, ground, undergrowth, from, to);
        let height = |at| planter.height(at);
        planter.conditions = Some(Conditions::new(ground, &planter.trunks, height, from, to));
        planter.fallen = Some(Vec::new());
        planter
    }

    /// How moist the ground is for moss, for ferns that hold on to something, and for litter: from
    /// 0 to `SOAKED`, or `OPEN_WATER`. On the floor in layers that is the dampness that everything
    /// there shares, and on the usual one the wetness of the map.
    fn moisture(&self, at: [f32; 2], patch: &Patch) -> u8 {
        match &self.conditions {
            Some(conditions) if patch.wetness != OPEN_WATER => {
                (conditions.damp(at) * SOAKED as f32) as u8
            }
            _ => patch.wetness,
        }
    }

    fn height(&self, [x, z]: [f32; 2]) -> f32 {
        let whole = [x, z].map(|at| at.floor());
        let place = WorldPosition::from_metres(whole[0] as i32, 0.0, whole[1] as i32);
        let place = place.translated([x - whole[0], 0.0, z - whole[1]]);
        self.map.height_at(&place)
    }

    fn site(&self, at: [f32; 2]) -> Site<'_> {
        let [x, z] = at;
        let [east, south] = [
            self.height([x + 2.0, z]) - self.height([x - 2.0, z]),
            self.height([x, z + 2.0]) - self.height([x, z - 2.0]),
        ];
        let place = WorldPosition::from_metres(x as i32, 0.0, z as i32);
        let [px, pz] = [x as usize, z as usize].map(|at| at / sim::PATCH as usize);
        let patch = &self.ground.patches()[pz * self.ground.side() + px];
        Site::new(patch, self.map.height_at(&place) as i32, [east, south], 4)
    }

    /// Whether a trunk is closer than this, in sixteenths of a metre.
    fn is_at_trunk(&self, at: [f32; 2], closer: i32) -> bool {
        let at = at.map(|at| (at * 16.0) as i32);
        self.trunks.near(at, closer).any(|trunk| {
            let away = [0, 1].map(|axis| trunk.at[axis] - at[axis]);
            away[0] * away[0] + away[1] * away[1] < closer * closer
        })
    }

    /// A `size` of 128 is that of the model: see [`Tree::size`].
    fn add(&mut self, kind: u8, at: [f32; 2], ground: f32, turn: i32, size: i32, tint: i32) {
        self.things.push(Tree {
            at,
            ground,
            turn: (turn * 4) as u8,
            size: size.clamp(0, 255) as u8,
            tint: tint.clamp(0, 255) as u8,
            model: kind,
            pull: [0; 2],
            foot: Foot::default(),
        });
    }

    /// A stone lies on the slope like a log, and a little in the ground. `reach` is how far
    /// its sides are away, in metres.
    fn stone(&mut self, kind: u8, at: [f32; 2], reach: f32, random: &mut Random, size: i32) {
        let rise = |x: f32, z: f32| {
            (self.height([at[0] + x, at[1] + z]) - self.height([at[0] - x, at[1] - z]))
                / (2.0 * reach)
        };
        let [east, south] = [rise(reach, 0.0), rise(0.0, reach)];
        let along = |turn: i32| {
            let [x, z] = self.turns[turn as usize];
            x * east + z * south
        };
        // There is one tilt, along its own length. So on a slope that has to point up or
        // down, and only on level ground can it lie any way.
        let mut turn = random.below(64);
        let flip = random.below(2) * 32;
        if east * east + south * south > 0.02 {
            let steepest = (0..64).max_by_key(|turn| (along(*turn) * 1000.0) as i32);
            turn = (steepest.unwrap_or(0) + flip + random.below(7) - 3).rem_euclid(64);
        }
        let slope = along(turn);
        let tint = 90 + random.below(80);
        // What is flat lies on the ground, and not in it.
        let deep = if kind < kind::CARPETS {
            reach * 0.12
        } else {
            0.0
        };
        let ground = self.height(at) - deep;
        self.add(kind, at, ground, turn, size, tint);
        if let Some(stone) = self.things.last_mut() {
            stone.pull = tilt(slope);
        }
    }

    /// How much a place's trees shed there, with what storms bring down: `ALL` is usual.
    fn fallen(&self, near: &[Trunk], whole: [i32; 2], sixteenths: [i32; 2]) -> i32 {
        // From about -256 to 256, and mostly much closer to 0.
        let here = self.piles.height(whole[0], whole[1]) / STEPS_PER_METRE;
        // As much as the trees around it shed. But branches come down together, in storms
        // and when a tree dies.
        let storms = (ALL + here * 4).clamp(0, ALL * 3);
        (shed(near.iter(), sixteenths).min(MOST_BRANCHES) * storms / ALL).min(MOST_BRANCHES)
    }

    /// The litter between and on everything large, in a square with its first corner at `first`.
    fn collect<'b>(
        &self,
        first: [i32; 2],
        wide: i32,
        large: impl Iterator<Item = &'b Tree>,
    ) -> Litter {
        let mut obstacles: Vec<_> = large.filter_map(|thing| self.obstacle(thing)).collect();
        let place = |whole: [i32; 2]| {
            let inside = |at: i32| (2..self.ground.side() as i32 * sim::PATCH - 2).contains(&at);
            if !whole.into_iter().all(inside) {
                return Place {
                    lies: 0.0,
                    stays: 0.0,
                    steep: 0.0,
                    moss: 0.0,
                    damp: 0.0,
                };
            }
            let at = whole.map(|at| at as f32);
            let site = self.site(at);
            let sixteenths = whole.map(|at| at * 16);
            let near: Vec<_> = (self.trunks.near(sixteenths, SHED_REACH * 16).copied()).collect();
            let fallen = self.fallen(&near, whole, sixteenths);
            // It slides down from 45 degrees on, and none is left at 53, where rock shows.
            let steep = (site.steep - 260).clamp(0, 80) as f32 / 80.0;
            let bare = f32::from(site.patch.rockiness) / 255.0;
            // The map knows water only in large squares, so its edge is spread over a few metres.
            const SHORE: [[i32; 2]; 5] = [[0, 0], [2, 1], [-1, 2], [-2, -1], [1, -2]];
            let is_dry = |off: [i32; 2]| {
                let there = [0, 1].map(|axis| (whole[axis] + off[axis]) as f32);
                self.site(there).patch.wetness != OPEN_WATER
            };
            let dry = SHORE.into_iter().filter(|off| is_dry(*off)).count();
            // None in the water itself.
            let dry = if is_dry([0; 2]) {
                dry as f32 / 5.0
            } else {
                0.0
            };
            let (fall, damp) = self.falls(&near, sixteenths, fallen);
            Place {
                moss: self.moss_does(whole, &fall, damp, site.steep),
                damp,
                lies: fall.steady(damp).thick(),
                stays: dry * (1.0 - steep) * (1.0 - bare * 0.4),
                // As in the lab: it begins at 8 degrees.
                steep: ((site.steep - 36) as f32 / 220.0).clamp(0.0, 1.0),
            }
        };
        // Bark and litter pile up against thick trunks.
        let at_trunks = (self.trunks.squares.iter().flatten())
            .filter(|trunk| trunk.radius >= THIN_TRUNK)
            .filter(|trunk| {
                let near = |axis: usize| first[axis] - 6..first[axis] + wide + 6;
                (0..2).all(|axis| near(axis).contains(&(trunk.at[axis] / 16)))
            })
            .map(|trunk| {
                let at = trunk.at.map(|at| at as f32 / 16.0);
                let radius = trunk.radius as f32 / 100.0;
                Obstacle {
                    ends: [at; 2],
                    // Roots spread out far below what counts as the trunk.
                    radius: radius * 1.6,
                    height: (0.12 + 0.33 * radius).min(0.45),
                    stays_visible: false,
                    rise: self.uphill(at),
                }
            });
        obstacles.extend(at_trunks);
        Litter::new(first, wide, SEED + 30, place, &obstacles)
    }

    /// How many metres the ground rises at a place for each metre along x and z.
    fn uphill(&self, at: [f32; 2]) -> [f32; 2] {
        self.site(at).rise.map(|rise| rise as f32 / 400.0)
    }

    /// What litter collects on.
    fn obstacle(&self, thing: &Tree) -> Option<Obstacle> {
        let size = (f32::from(thing.size) + 128.0) / 255.0;
        if let Some((0 | 4 | 5, body)) = room::solid(thing, &self.turns) {
            // Litter lies against rocks, and doesn't hide them.
            let height = room::rock_height(thing.model) * size * 0.35;
            return Some(Obstacle {
                ends: body.ends,
                radius: body.radius,
                height: height.clamp(0.02, 0.3),
                stays_visible: thing.model > kind::MOSSY_STONE,
                rise: self.uphill(thing.at),
            });
        }
        let log = log_shape(thing.model);
        // Half of its length and width, and how high it is compared to its width.
        let [half, radius, height] = match thing.model {
            _ if let Some(log) = &log => {
                [log.half, log.radius, LOG_TOPS[usize::from(log.decay)] / 2.0]
            }
            kind::LIMBS => [LIMB_HALF[0] as f32 / 10.0, 0.06, 1.2],
            limb if limb == kind::LIMBS + 1 => [LIMB_HALF[1] as f32 / 10.0, 0.09, 1.1],
            _ => return None,
        };
        let [half, radius] = [half * size, radius * size];
        let is_log = log.is_some();
        let [x, z] = self.turns[usize::from(thing.turn) / 4];
        Some(Obstacle {
            ends: [-half, half].map(|far| [thing.at[0] + x * far, thing.at[1] + z * far]),
            radius,
            // Thick logs stay visible. Thin ones and branches only show in places.
            height: (radius * 2.0 * height * if is_log { 0.6 } else { 1.0 }).min(0.45),
            stays_visible: is_log && radius > THIN_LOG,
            rise: self.uphill(thing.at),
        })
    }

    /// Lifts something onto the litter. Logs lie on the ground, and stones in it.
    fn raise(&self, thing: &mut Tree) {
        let Some(litter) = &self.litter else { return };
        // Shrubs on logs stand on wood.
        let is_red = (kind::RED_HUCKLEBERRIES..kind::HUCKLEBERRIES).contains(&thing.model);
        if is_red && thing.ground > self.height(thing.at) + 0.02 {
            return;
        }
        let share = match thing.model {
            // Branches come down on what is there already, and more falls on them.
            kind::LIMBS..kind::FERNS => 0.6,
            // It holds on to a trunk or a rock.
            kind::HALF_FERN => return,
            // These grow through it, and new leaves are always on top.
            kind::LARGE_FERN..kind::MOUND | kind::FERNS..kind::LOW_PLANTS => 0.8,
            kind::PILES..kind::LIMBS => 0.8,
            kind::TWIGS | kind::CARPETS..kind::PILES | kind::LOW_PLANTS..kind::PIECES => 0.95,
            _ => return,
        };
        thing.ground += litter.at(thing.at) * share;
    }

    /// Everything in a square of 16 m.
    fn square(&mut self, corner: [i32; 2]) {
        let inside = |random: &mut Random, corner: [i32; 2], side: i32| {
            corner.map(|at| at as f32 + random.below(side * 16) as f32 / 16.0)
        };
        let mut random = luck(1, corner);
        self.outcrop(corner, &mut random);
        let trunks: Vec<_> = (self.trunks.near(corner.map(|at| at * 16), 0).copied()).collect();
        for trunk in trunks {
            self.foot(&trunk);
            self.fern_on_trunk(&trunk);
        }
        // 39 of these squares per hectare, and 156 of the smaller ones.
        // In layers there are fewer, and how many follows the history of the forest.
        let dead_wood = self.dead_wood(corner);
        let chances = (dead_wood.as_ref()).map_or([172, 50], logs::DeadWood::chances);
        for (large, side, chance) in [(true, 16, chances[0]), (false, 8, chances[1])] {
            for index in 0..(16 / side) * (16 / side) {
                let corner = [
                    corner[0] + index % (16 / side) * side,
                    corner[1] + index / (16 / side) * side,
                ];
                let mut random = luck(2 + u64::from(large), corner);
                if random.below(ALL) < chance {
                    // Not every place has room for one between the trees.
                    for number in 0..64 {
                        let at = inside(&mut random, corner, side);
                        let in_the_way = match &dead_wood {
                            Some(wood) if wood.is_older_than_forest() => number / 6,
                            _ => 0,
                        };
                        if let Some(mut tree) = self.fall(large, at, in_the_way, &mut random) {
                            if let (Some(all), Some(wood)) = (&mut self.fallen, &dead_wood) {
                                tree.decay = wood.decay(&tree);
                                all.push(tree);
                            } else {
                                self.log(&tree);
                            }
                            break;
                        }
                    }
                }
            }
        }
        for index in 0..16 {
            let corner = [corner[0] + index % 4 * 4, corner[1] + index / 4 * 4];
            let mut random = luck(4, corner);
            let at = inside(&mut random, corner, 4);
            self.boulder(at, &mut random);
        }
        for index in 0..16 {
            let corner = [corner[0] + index % 4 * 4, corner[1] + index / 4 * 4];
            let mut random = luck(8, corner);
            let at = inside(&mut random, corner, 4);
            self.limb(at, &mut random);
        }
        self.small_things(corner);
    }

    /// Small stones, ferns and shrubs in a square of 16 m.
    fn small_things(&mut self, corner: [i32; 2]) {
        for index in 0..256 {
            let corner = [corner[0] + index % 16, corner[1] + index / 16];
            let mut random = luck(5, corner);
            let at = corner.map(|at| at as f32 + random.below(16) as f32 / 16.0);
            self.small_thing(at, &mut random);
        }
    }

    /// What covers the ground between everything else in a square of 16 m: low plants, twigs
    /// and piles of branches. Far away, only the piles.
    fn cover(&mut self, corner: [i32; 2], is_near: bool) {
        // Looking through all trunks for every square metre would take long.
        let middle = corner.map(|at| (at + 8) * 16);
        let near: Vec<_> = (self.trunks.near(middle, (9 + SHED_REACH) * 16).copied()).collect();
        for index in 0..256 {
            let whole = [corner[0] + index % 16, corner[1] + index / 16];
            let mut random = luck(7, whole);
            let at = whole.map(|at| at as f32 + random.below(16) as f32 / 16.0);
            let [chance, other] = [0; 2].map(|_: i32| random.below(1000));
            // How far from the closest trunk, in radii of that and in sixteenths of a metre.
            let sixteenths = at.map(|at| (at * 16.0) as i32);
            let is_within = |radii: i32, more: i32, thickest: i32| {
                near.iter().any(|trunk| {
                    let away = [0, 1].map(|axis| trunk.at[axis] - sixteenths[axis]);
                    let reach = trunk.radius * 16 * radii / 1000 + more;
                    trunk.radius >= thickest
                        && away[0] * away[0] + away[1] * away[1] < reach * reach
                })
            };
            let fallen = self.fallen(&near, whole, sixteenths);
            let is_pile = chance < ((fallen - MANY_BRANCHES) / 2).clamp(0, 215);
            if !is_pile && !is_near {
                continue;
            }
            let site = self.site(at);
            if site.patch.wetness == OPEN_WATER {
                continue;
            }
            if is_within(10, 4, 0) {
                continue;
            }
            let bare = i32::from(site.patch.rockiness);
            if is_pile {
                // They need room between trunks, and slide down where it is steep.
                if site.steep < 200 && !is_within(10, 14, 0) {
                    let kind = kind::PILES + u8::from(other < 500);
                    let size = 100 + random.below(56);
                    self.stone(kind, at, 0.6, &mut random, size);
                }
                continue;
            }
            // Little light and many needles below large trees: only litter lies there.
            let is_foot = is_within(18, 3, 0);
            let green = if is_foot {
                0
            } else {
                (render::low_plants(at, self.undergrowth.growth_at(whole)) * 1000.0) as i32
                    * (ALL - bare * 3 / 4)
                    / ALL
            };
            let kind = if chance < green {
                (self.low_plants).choose(whole, site.height, site.patch, &mut random)
            } else if fallen > SOME_BRANCHES {
                // Everything else is dead material. Moist ground keeps it dark.
                kind::LITTER + u8::from(other < i32::from(site.patch.wetness) * 4)
            } else if other < LEAST_TWIGS + (1000 - LEAST_TWIGS) * fallen / ALL_TWIGS {
                // Where nothing larger has fallen, fine twigs and cones are what one sees.
                kind::TWIGS
            } else {
                // Only what the picture of the ground shows.
                continue;
            };
            let size = 90 + random.below(80);
            self.stone(kind, at, 0.4, &mut random, size);
        }
    }

    /// Soil and litter around a trunk, and what leans on it. Most of it lies uphill, where
    /// the trunk is in the way.
    fn foot(&mut self, trunk: &Trunk) {
        if trunk.radius < THIN_TRUNK {
            return;
        }
        let mut random = luck(6, trunk.at);
        let at = trunk.at.map(|at| at as f32 / 16.0);
        let any = random.below(64);
        let steepest = (0..64).max_by_key(|turn| (self.rise(at, *turn) * 1000.0) as i32);
        let uphill = steepest.filter(|turn| self.rise(at, *turn) > 0.1);
        let uphill = uphill.unwrap_or(any);
        let large = usize::from(trunk.radius > 60);
        let model = MOUND_TRUNKS[large];
        // 128 is as large as the model: see `Tree::size`.
        let size = trunk.radius * 255 / model - 127;
        let slope = self.rise(at, uphill);
        let ground = self.height(at);
        self.add(kind::MOUND + large as u8, at, ground, uphill, size, 128);
        if let Some(mound) = self.things.last_mut() {
            mound.pull = tilt(slope);
        }
        // Thick trunks catch more, and old trees drop more.
        if random.below(100) < 12 + trunk.radius / 3 {
            let turn = (uphill + random.below(21) - 10).rem_euclid(64);
            let slope = self.rise(at, turn);
            let tint = 90 + random.below(80);
            self.add(kind::LEANING + large as u8, at, ground, turn, size, tint);
            if let Some(debris) = self.things.last_mut() {
                debris.pull = tilt(slope);
            }
        }
    }

    /// How steeply the ground goes up towards a turn, in metres for each metre. Measured
    /// that way, because it can bend so much that east and south say little about it.
    fn rise(&self, at: [f32; 2], turn: i32) -> f32 {
        let [x, z] = self.turns[turn as usize].map(|part| part * 2.0);
        let [up, down] = [1.0, -1.0].map(|way| self.height([at[0] + x * way, at[1] + z * way]));
        (up - down) / 4.0
    }

    /// Solid rock shows where the ground is steep and has little soil.
    fn outcrop(&mut self, corner: [i32; 2], random: &mut Random) {
        let middle = corner.map(|at| at as f32 + 4.0 + random.below(128) as f32 / 16.0);
        let site = self.site(middle);
        if ground::is_loose(site.patch.rock) || site.patch.wetness == OPEN_WATER {
            return;
        }
        let hard = i32::from(ground::hardness(site.patch.rock));
        let bare = i32::from(site.patch.rockiness);
        let likely = bare * hard / 200 * (site.steep - 100).clamp(0, ALL) / ALL;
        if random.below(ALL) >= likely || self.is_at_trunk(middle, 16) {
            return;
        }
        let shape = random.below(3);
        // Its long side follows the slope, like the edge of a lava flow.
        let turn = self.level_turn(middle) + random.below(2) * 32;
        let size = 100 + random.below(130);
        let kind = kind::OUTCROPS + shape as u8;
        let ground = self.height(middle);
        self.add(kind, middle, ground, turn, size, 90 + random.below(70));
        self.ferns_on_rock(shape as usize, middle, turn, size);
        // What has broken off lies below it.
        for number in 0..3 + likely / 40 {
            let towards = [0, 1].map(|_| (random.below(192) - 96) as f32 / 16.0);
            let at = [middle[0] + towards[0], middle[1] + towards[1]];
            if self.height(at) < ground - 0.5 {
                let kind = if number % 3 == 0 {
                    kind::BOULDER
                } else {
                    kind::RUBBLE
                };
                let size = 90 + random.below(150);
                self.stone(kind, at, 0.8, random, size);
            }
        }
    }

    /// Up to one for every 16 square metres.
    fn boulder(&mut self, at: [f32; 2], random: &mut Random) {
        let site = self.site(at);
        let rock = site.patch.rock;
        let is_stream = site.patch.wetness == OPEN_WATER;
        let likely = if is_stream {
            110
        } else {
            i32::from(site.patch.rockiness) * 3 / 4 + if ground::is_loose(rock) { 14 } else { 5 }
        };
        if random.below(ALL) >= likely || self.is_at_trunk(at, 14) {
            return;
        }
        let steep = site.steep;
        let kind = match random.below(10) {
            0..=3 if is_stream => kind::COBBLES,
            0..=2 if steep > 170 && !is_stream => kind::RUBBLE,
            _ if is_mossy(self.moisture(at, site.patch), random) => kind::MOSSY_BOULDER,
            _ if ground::is_basalt(rock) => kind::BASALT,
            _ => kind::BOULDER,
        };
        // Many small ones, and few large ones.
        let size = 78 + random.below(110) * random.below(ALL) / ALL + random.below(60);
        self.stone(kind, at, 0.5, random, size);
    }

    /// Up to one for every square metre.
    fn small_thing(&mut self, at: [f32; 2], random: &mut Random) {
        let site = self.site(at);
        let bare = i32::from(site.patch.rockiness);
        let is_stream = site.patch.wetness == OPEN_WATER;
        let turn = random.below(64);
        let tint = 80 + random.below(100);
        let size = 90 + random.below(85);
        let mut left = random.below(1000);
        let stones = if is_stream { 260 } else { 12 + bare * 2 };
        left -= stones;
        if left < 0 {
            let kind = match random.below(4) {
                0 if is_stream => kind::COBBLES,
                _ if is_mossy(self.moisture(at, site.patch), random) => kind::MOSSY_STONE,
                _ => kind::STONE,
            };
            let size = 70 + random.below(170);
            self.stone(kind, at, 0.2, random, size);
            return;
        }
        if is_stream || self.is_at_trunk(at, 9) {
            return;
        }
        let ground = self.height(at);
        let whole = at.map(|at| at as i32);
        for (number, plant) in PLANTS.iter().enumerate() {
            let share = share(&self.patches[number], self.undergrowth, plant, &site, whole);
            left -= share.count;
            if left < 0 {
                if matches!(plant.kind, kind::LARGE_FERN | kind::SMALL_FERN) {
                    let patch = *site.patch;
                    self.fern(at, turn, tint, &patch, random);
                } else if plant.kind == kind::SALAL {
                    let patch = *site.patch;
                    self.salal(at, [tint, share.thicket], &patch, random);
                } else if plant.kind == kind::HUCKLEBERRY {
                    let patch = *site.patch;
                    self.huckleberry(at, [turn, size, tint], &patch, random);
                } else if plant.kind == kind::RHODODENDRON {
                    let patch = *site.patch;
                    self.rhododendron(at, [turn, tint, share.thicket], &patch, random);
                } else if plant.kind == kind::RED_HUCKLEBERRY {
                    self.add(plant.kind, at, ground, turn, size.min(150), tint);
                } else {
                    self.add(plant.kind, at, ground, turn, size, tint);
                }
                return;
            }
        }
    }

    /// A sword fern in the form that suits the place, as Ales knows them. Most plants have
    /// about 18 fronds. A second group has about 45, mostly in old forest and on moist ground.
    /// Longer fronds come with more of them: that is in the recipes of the models. In the sun
    /// they are straight, upright and stand close together.
    fn fern(&mut self, at: [f32; 2], turn: i32, tint: i32, patch: &Patch, random: &mut Random) {
        let sixteenths = at.map(|at| (at * 16.0) as i32);
        let near = || self.trunks.near(sixteenths, SHED_REACH * 16);
        let [_, sun] = self.light(at, patch);
        let thickest = near()
            .filter(|trunk| {
                let away = [0, 1].map(|axis| trunk.at[axis] - sixteenths[axis]);
                away[0] * away[0] + away[1] * away[1] < (SHED_REACH * 16).pow(2)
            })
            .map(|trunk| trunk.radius)
            .max();
        let old = suits(thickest.unwrap_or(0), [25, 60, 1000, 1001]);
        let wet = suits(i32::from(patch.wetness), [90, 200, 256, 257]);
        let whole = at.map(|at| at as i32);
        let age = self.fern_ages.height(whole[0], whole[1]) / STEPS_PER_METRE;
        if random.below(ALL) < sun * 7 / 8 {
            // Close together, but not more of them: fewer places have any.
            if random.below(100) >= 45 {
                return;
            }
            for number in 0..1 + random.below(4) {
                let far = 7 + random.below(8);
                let [x, z] = self.turns[((turn + number * 25) % 64) as usize];
                let far = if number == 0 { 0.0 } else { far as f32 / 16.0 };
                let there = [at[0] + x * far, at[1] + z * far];
                let is_dry = self.site(there).patch.wetness != OPEN_WATER;
                if is_dry && !self.is_at_trunk(there, 9) {
                    let ground = self.height(there);
                    let [turn, size] = [random.below(64), 85 + random.below(80)];
                    self.add(kind::SUN_FERN, there, ground, turn, size, tint);
                }
            }
            return;
        }
        // Of 1000.
        let large = (10 + 120 * old / ALL + 190 * wet / ALL + age * 3 / 4).clamp(20, 550);
        let young = (110 + 90 * (ALL - old) / ALL - age).clamp(30, 420);
        let mut left = random.below(1000);
        let mut is_one_of = |share: i32| {
            left -= share;
            left < 0
        };
        // The largest need old forest and water, and room between the trunks.
        let giants = large * old / ALL * wet / ALL / 6;
        let form = if is_one_of(giants) && !self.is_at_trunk(at, 24) {
            kind::GIANT_FERN
        } else if is_one_of(large / 5) {
            kind::DOUBLE_FERN
        } else if is_one_of(large - large / 5) {
            kind::OLD_FERN
        } else if is_one_of(young) {
            kind::YOUNG_FERN
        } else {
            match random.below(100) {
                ..52 => kind::SMALL_FERN,
                52..82 => kind::LARGE_FERN,
                _ => kind::UNEVEN_FERN,
            }
        };
        let size = match form {
            kind::YOUNG_FERN => 60 + random.below(140),
            kind::GIANT_FERN => 80 + random.below(80),
            _ => 95 + random.below(70),
        };
        let ground = self.height(at);
        self.add(form, at, ground, turn, size, tint);
    }

    /// How open the forest is above a place, and how much sun gets there, up to `ALL`.
    fn light(&self, at: [f32; 2], patch: &Patch) -> [i32; 2] {
        let sixteenths = at.map(|at| (at * 16.0) as i32);
        let near = self.trunks.near(sixteenths, SHED_REACH * 16);
        // Few and thin trunks around it let light in, and more on slopes that face the sun.
        let open = suits(shed(near, sixteenths), [-2, -1, 40, 130]);
        let sun = i32::from(patch.sunlight) * ALL / i32::from(sim::FLAT_SUNLIGHT);
        [open, open * (sun - ALL / 4).clamp(0, ALL) / ALL]
    }

    /// Thinleaf huckleberry in the form that suits the place, as Ales knows it: small, yellow
    /// green and open in the sun, broad and dark in deep shade. How many of each there are is a
    /// guess.
    fn huckleberry(
        &mut self,
        at: [f32; 2],
        [turn, size, tint]: [i32; 3],
        patch: &Patch,
        random: &mut Random,
    ) {
        let [open, sun] = self.light(at, patch);
        let left = random.below(1000);
        let in_sun = sun * 850 / ALL;
        let (form, turn) = if left < in_sun {
            // Its leaves face the sun.
            let turn = (TO_SUN + random.below(17) - 8).rem_euclid(64);
            (kind::SUN_HUCKLEBERRY, turn)
        } else if left < in_sun + 250 * (ALL - open) / ALL {
            (kind::SHADE_HUCKLEBERRY, turn)
        } else {
            (kind::HUCKLEBERRY, turn)
        };
        let ground = self.height(at);
        self.add(form, at, ground, turn, size, tint);
    }

    /// Salal in the form that suits the place, as Ales knows it: pale and dense in the sun,
    /// tall and thin in deep shade, large thickets where nothing has disturbed them for long,
    /// and small plants anywhere in between. How many of each there are is a guess.
    /// In the parts of the forest that belong to salal, nearly all of it is thickets.
    fn salal(
        &mut self,
        at: [f32; 2],
        [tint, thicket]: [i32; 2],
        patch: &Patch,
        random: &mut Random,
    ) {
        let [open, sun] = self.light(at, patch);
        let whole = at.map(|at| at as i32);
        // The same parts of the forest have old ferns.
        let age = self.fern_ages.height(whole[0], whole[1]) / STEPS_PER_METRE;
        // Of 1000.
        let thickets = (45 + age / 2 + 40 * open / ALL).clamp(8, 160);
        let thickets = thickets + (850 - thickets) * thicket / ALL;
        let mut left = random.below(1000);
        let mut is_one_of = |share: i32| {
            left -= share;
            left < 0
        };
        let form = if is_one_of(thickets) {
            // Without room for a thicket, a usual one grows there.
            if self.is_at_trunk(at, 26) {
                kind::SALAL
            } else {
                kind::SALAL_THICKET
            }
        } else if is_one_of(sun * 600 / ALL) {
            kind::SUN_SALAL
        } else if is_one_of(130 * (ALL - open) / ALL) {
            kind::SHADE_SALAL
        } else if is_one_of(430) {
            kind::SMALL_SALAL
        } else {
            kind::SALAL
        };
        let size = match form {
            kind::SMALL_SALAL => 60 + random.below(160),
            kind::SALAL_THICKET => 75 + random.below(90),
            _ => 85 + random.below(85),
        };
        // Branches reach for the sun, but not all for the same place.
        let turn = match form {
            kind::SMALL_SALAL | kind::SHADE_SALAL => random.below(64),
            _ => (TO_SUN + random.below(17) - 8).rem_euclid(64),
        };
        let ground = self.height(at);
        self.add(form, at, ground, turn, size, tint);
    }

    /// Rhododendron, as Ales wants it: small and open on poor ground, larger on fertile ground,
    /// and in thickets so dense that one can hardly get through. The numbers are guesses.
    fn rhododendron(
        &mut self,
        at: [f32; 2],
        [turn, tint, thicket]: [i32; 3],
        patch: &Patch,
        random: &mut Random,
    ) {
        let ground = self.height(at);
        // Without room for a thicket, a usual one grows there.
        if random.below(ALL) < thicket && !self.is_at_trunk(at, 26) {
            let size = 60 + 50 * thicket / ALL + random.below(90);
            self.add(kind::RHODODENDRON_THICKET, at, ground, turn, size, tint);
            return;
        }
        let fertile = suits(i32::from(patch.fertility), [20, 170, 256, 257]);
        let size = 10 + 110 * fertile / ALL + random.below(80);
        self.add(kind::RHODODENDRON, at, ground, turn, size, tint);
    }

    /// Half a fern on the side of a thick, mossy trunk.
    fn fern_on_trunk(&mut self, trunk: &Trunk) {
        let mut random = luck(9, trunk.at);
        let at = trunk.at.map(|at| at as f32 / 16.0);
        let wetness = i32::from(self.moisture(at, self.site(at).patch));
        let mossy = suits(wetness, [130, 215, 254, 255]);
        if trunk.radius < 30 || random.below(ALL) >= mossy / 5 {
            return;
        }
        let turn = random.below(64);
        let [x, z] = self.turns[turn as usize];
        let above = (9 + random.below(17)) as f32 / 16.0;
        let far = trunk.radius as f32 / 100.0 * bark_at(above);
        let there = [at[0] + x * far, at[1] + z * far];
        let ground = self.height(at) + above;
        // On a slope, the ground can be just as high there.
        if ground > self.height(there) + 0.3 {
            let [size, tint] = [70 + random.below(110), 80 + random.below(100)];
            self.add(kind::HALF_FERN, there, ground, turn, size, tint);
        }
    }

    /// Half ferns on the ledges of an outcrop, more where it is moist. `turn` and `size` are
    /// those of the rock.
    fn ferns_on_rock(&mut self, shape: usize, middle: [f32; 2], turn: i32, size: i32) {
        let mut random = luck(10, middle.map(|at| (at * 16.0) as i32));
        let wetness = i32::from(self.moisture(middle, self.site(middle).patch));
        let likely = ALL / 8 + suits(wetness, [60, 190, 256, 257]) * 5 / 8;
        let larger = (size + 128) as f32 / 255.0;
        for (at, towards) in LEDGES[shape] {
            if random.below(ALL) >= likely {
                continue;
            }
            let [x, z] = self.turns[turn.rem_euclid(64) as usize];
            let [right, up, back] = at.map(|at| at * larger);
            let there = [
                middle[0] + x * right - z * back,
                middle[1] + z * right + x * back,
            ];
            let ground = self.height(middle) + up;
            // On a slope, only the lower side sticks out.
            if ground > self.height(there) + 0.25 {
                let turn = (turn + towards).rem_euclid(64);
                let [size, tint] = [70 + random.below(110), 80 + random.below(100)];
                self.add(kind::HALF_FERN, there, ground, turn, size, tint);
            }
        }
    }

    /// Which way something long can lie, and how steeply, in metres for each metre. It
    /// has to touch the ground along most of it, and `is_free` says whether there is room towards
    /// a direction: `None` if there is no such turn.
    fn lie(
        &self,
        at: [f32; 2],
        half: i32,
        random: &mut Random,
        is_free: impl Fn([f32; 2]) -> bool,
    ) -> Option<(i32, f32)> {
        let here = self.height(at);
        let first = random.below(64);
        (0..8).map(|step| (first + step * 9) % 64).find_map(|turn| {
            let [x, z] = self.turns[turn as usize];
            let above = [-2, -1, 1, 2].map(|part| {
                let far = (half * part) as f32 * 0.5;
                self.height([at[0] + x * far, at[1] + z * far]) - here
            });
            let slope = (above[3] - above[0]) / (half * 2) as f32;
            let off = [-2, -1, 1, 2].iter().zip(above).map(|(part, above)| {
                let far = (half * part) as f32 * 0.5;
                (above - slope * far).abs()
            });
            let is_even = off.fold(0.0, f32::max) < (0.08 * half as f32).min(UNEVEN);
            (is_even && slope.abs() < 0.9 && is_free([x, z])).then_some((turn, slope))
        })
    }

    /// How much higher than the ground at its middle a long thing lies. Between the highest
    /// and lowest places below it, so that it bridges some dips and sinks into some bumps.
    fn lift(&self, at: [f32; 2], half: f32, turn: i32, slope: f32) -> f32 {
        let here = self.height(at);
        let [x, z] = self.turns[turn as usize];
        let [mut low, mut high] = [0.0f32; 2];
        for part in [-4, -3, -2, -1, 1, 2, 3, 4] {
            let far = half * part as f32 * 0.25;
            let off = self.height([at[0] + x * far, at[1] + z * far]) - here - slope * far;
            [low, high] = [low.min(off), high.max(off)];
        }
        (low + high) * 0.5
    }

    /// The turn at which something lies most level across a slope.
    fn level_turn(&self, at: [f32; 2]) -> i32 {
        let rise = |turn: &i32| {
            let [x, z] = self.turns[*turn as usize].map(|part| part * 2.0);
            let rise = self.height([at[0] + x, at[1] + z]) - self.height([at[0] - x, at[1] - z]);
            // In millimetres.
            (rise.abs() * 1000.0) as i32
        };
        (0..32).min_by_key(rise).unwrap_or(0)
    }

    /// Up to one for every 16 square metres. Like logs, but thinner.
    fn limb(&mut self, at: [f32; 2], random: &mut Random) {
        let large = random.below(ALL) < 128;
        let sixteenths = at.map(|at| (at * 16.0) as i32);
        let shed = shed(self.trunks.near(sixteenths, SHED_REACH * 16), sixteenths);
        if random.below(ALL) >= shed * LIMBS / ALL || self.site(at).patch.wetness == OPEN_WATER {
            return;
        }
        let half = LIMB_HALF[usize::from(large)];
        let is_free = |towards: [f32; 2]| {
            (-half / 5..=half / 5).all(|far| {
                let there = [0, 1].map(|axis| at[axis] + towards[axis] * far as f32 * 0.5);
                !self.is_at_trunk(there, 9)
            })
        };
        let Some((turn, slope)) = self.lie(at, half / 10, random, is_free) else {
            return;
        };
        let ground = self.height(at);
        let [size, tint] = [104 + random.below(48), 90 + random.below(70)];
        self.add(kind::LIMBS + u8::from(large), at, ground, turn, size, tint);
        if let Some(limb) = self.things.last_mut() {
            limb.pull = tilt(slope);
        }
    }

    /// Where a tree lies that has fallen here, or `None` if there is no room for it. Trunks may
    /// stand in so many places of its line, one for each metre.
    fn fall(
        &self,
        large: bool,
        at: [f32; 2],
        in_the_way: usize,
        random: &mut Random,
    ) -> Option<logs::Fallen> {
        let [smallest, sizes] = LOG_SIZES[usize::from(large)];
        let size = smallest + random.below(sizes);
        // Half is added for the smallest that a model can get: see `Tree::size`.
        let scaled = |all: i32| (all * (size + 128) + 254) / 255;
        let half = scaled(LOG_HALF[usize::from(large)]);
        let radius = scaled(LOG_RADIUS[usize::from(large)]);
        let is_free = |towards: [f32; 2]| {
            let hits = (-half..=half).filter(|far| {
                let there = [0, 1].map(|axis| at[axis] + towards[axis] * *far as f32);
                self.is_at_trunk(there, radius + 10)
            });
            hits.take(in_the_way + 1).count() <= in_the_way
        };
        let (turn, slope) = self.lie(at, half, random, is_free)?;
        let patch = self.site(at).patch;
        // Wood in streams gets washed away in most places.
        if patch.wetness == OPEN_WATER && random.below(3) > 0 {
            return None;
        }
        let mut left = random.below(1000);
        let decay = DECAYS.iter().position(|share| {
            left -= share;
            left < 0
        });
        Some(logs::Fallen {
            at,
            turn,
            slope,
            size,
            is_large: large,
            decay: decay.unwrap_or(2) as u8,
            tint: 90 + random.below(70),
        })
    }

    /// A tree that is still in one piece, and what grows on it.
    fn log(&mut self, tree: &logs::Fallen) {
        let kind = tree.whole();
        let half = (LOG_HALF[usize::from(tree.is_large)] * (tree.size + 128) + 254) / 255;
        let lift = self.lift(tree.at, half as f32, tree.turn, tree.slope);
        let ground = self.height(tree.at) + lift;
        self.add(kind, tree.at, ground, tree.turn, tree.size, tree.tint);
        if let Some(log) = self.things.last_mut() {
            log.pull = tilt(tree.slope);
            if tree.decay >= 2 {
                let log = *log;
                self.shrubs_on_log(&log, tree.slope);
            }
        }
    }

    /// Red huckleberry likes to start on rotten wood, more often on thick logs. How often is a
    /// guess. `slope` is that of the log, which `Tree::pull` only has in steps.
    fn shrubs_on_log(&mut self, log: &Tree, slope: f32) {
        let Some(shape) = log_shape(log.model) else {
            return;
        };
        let (at, ground) = (log.at, log.ground);
        // Its own luck, so that everything else stays where it is.
        let mut random = luck(11, at.map(|at| (at * 16.0) as i32));
        let site = self.site(at);
        let high = suits(site.height, [-1, 0, 900, 1250]);
        if site.patch.wetness == OPEN_WATER || random.below(ALL) >= high {
            return;
        }
        let larger = room::scale(log);
        let LogShape {
            long, ends: wide, ..
        } = shape;
        // How many places can have one, and how many of 100 do: about one for each 35 m of log.
        let (places, likely) = match log.model {
            kind::LARGE_LOGS..kind::TWIGS => (3, 34),
            kind::LOGS..kind::LARGE_LOGS => (3, 12),
            _ => (1, (long * larger * 3.0) as i32),
        };
        let top = LOG_TOPS[usize::from(shape.decay)];
        let [x, z] = self.turns[usize::from(log.turn) / 4];
        let level = 1.0 / (1.0 + slope * slope).sqrt();
        for place in 0..places {
            let [chance, here, any] = [100, 64, 64].map(|below| random.below(below));
            let [bush, tint] = [185, 80].map(|below| random.below(below));
            if chance >= likely {
                continue;
            }
            let along = if places == 1 {
                0.2 + here as f32 / 64.0 * 0.6
            } else {
                0.12 + (place as f32 + here as f32 / 64.0) * 0.25
            };
            let far = (along - 0.5) * long * larger * level;
            let radius = (wide[0] + (wide[1] - wide[0]) * along) / 2.0 * larger;
            let there = [at[0] + x * far, at[1] + z * far];
            // A little inside, because the wood is uneven.
            let top = ground + slope * far + radius * top * 0.9;
            if self.is_at_trunk(there, 12) || top < self.height(there) {
                continue;
            }
            let kind = kind::YOUNG_RED_HUCKLEBERRY;
            self.add(kind, there, top, any, 70 + bush, 88 + tint);
        }
    }
}

/// How much of the trees' wind is left at the ground between them. On an ordinary day that is
/// 0.02 on the scale of `trees::BREEZE`: Ales wanted hardly any.
const WIND_BELOW: f32 = 0.2;

/// The floor around the camera, which follows it.
#[derive(Default)]
pub struct Floor {
    /// The models, without any things: usual ones, and those with the lab's piles. `None` until
    /// the file has been read.
    models: [Option<Arc<ForestData>>; 2],
    data: Option<ForestData>,
    /// Belongs to `data`.
    litter: Option<Litter>,
    /// The lab's pictures, once they have been read.
    lab: Option<Arc<Lab>>,
    /// Belong to `data`, and are only there with the ground of the lab.
    cells: Option<Vec<[u16; 4]>>,
    conditions: Option<Conditions>,
    /// Where the camera was when `data` was planted.
    around: [i32; 2],
    task: Option<Task<Result<Planted, String>>>,
    version: u32,
    /// Changed by the debug panel.
    pub is_shown: bool,
    /// Whether the forest floor is built in layers, with what the ground lab made. A prototype.
    pub has_lab: bool,
    /// How much of the trees' wind moves these plants, from 0 to 1.
    wind: f32,
    /// Why there is none.
    pub error: Option<String>,
}

struct Planted {
    models: Arc<ForestData>,
    data: ForestData,
    lab: Option<LabFloor>,
    around: [i32; 2],
}

/// What only the floor in layers has.
struct LabFloor {
    lab: Arc<Lab>,
    litter: Litter,
    cells: Vec<[u16; 4]>,
    conditions: Conditions,
}

impl Floor {
    /// As the options of the program say. Nothing is shown yet.
    pub fn from_options() -> Self {
        Self {
            has_lab: std::env::args().any(|option| option == lab_ground::OPTION),
            wind: WIND_BELOW,
            ..Self::default()
        }
    }

    /// Whether what is there now belongs to where `update` was last called.
    pub fn is_ready(&self) -> bool {
        !self.is_shown
            || (self.data.is_some() && self.task.is_none() && !self.is_other_ground_wanted())
    }

    /// Plants a new one if the camera has moved. Call every frame.
    pub fn update(&mut self, land: &Land, camera: &WorldPosition, pool: &'static Pool) {
        if let Some(planted) = self.task.as_mut().and_then(Task::take) {
            self.task = None;
            match planted {
                Ok(planted) => {
                    self.models[usize::from(planted.lab.is_some())] = Some(planted.models);
                    self.data = Some(planted.data);
                    (self.litter, self.cells, self.conditions) = (None, None, None);
                    if let Some(floor) = planted.lab {
                        self.lab = Some(floor.lab);
                        (self.litter, self.cells) = (Some(floor.litter), Some(floor.cells));
                        self.conditions = Some(floor.conditions);
                    }
                    self.around = planted.around;
                    self.version += 1;
                }
                Err(error) => {
                    log::error!("can't use {FILE}: {error}");
                    self.error = Some(error);
                }
            }
        }
        if !self.is_shown || self.task.is_some() || self.error.is_some() {
            return;
        }
        let [x, _, z] = camera.metres();
        let here = [x, z].map(|at| at as i32);
        let away = [0, 1].map(|axis| (here[axis] - self.around[axis]) as f32);
        let is_close = away[0].hypot(away[1]) < MOVED;
        if self.data.is_some() && is_close && !self.is_other_ground_wanted() {
            return;
        }
        let (map, ground) = (land.map.clone(), land.patches.clone());
        let has_lab = self.has_lab;
        let undergrowth = land.undergrowth.clone();
        let (models, lab) = (self.models[usize::from(has_lab)].clone(), self.lab.clone());
        self.task = Some(pool.start(move || {
            let models = match models {
                Some(models) => models,
                None => Arc::new(load(pool, has_lab)?),
            };
            let lab = match lab {
                None if has_lab => Some(Lab::load()?),
                lab => lab.filter(|_| has_lab),
            };
            let start = Instant::now();
            let (things, lab) = if let Some(lab) = lab {
                let layers = layers::grow(&map, &ground, &undergrowth, here);
                let floor = LabFloor {
                    lab,
                    litter: layers.litter,
                    cells: layers.cells,
                    conditions: layers.conditions,
                };
                (layers.things, Some(floor))
            } else {
                let mut things = grow(&map, &ground, &undergrowth, here);
                things.extend(grow_far(&map, &ground, &undergrowth, here));
                (things, None)
            };
            let milliseconds = start.elapsed().as_millis();
            log::debug!(
                "{} things on the ground after {milliseconds} ms",
                things.len()
            );
            let data = models.with_trees(&things);
            Ok(Planted {
                models,
                data,
                lab,
                around: here,
            })
        }));
    }

    fn is_other_ground_wanted(&self) -> bool {
        self.has_lab != self.cells.is_some()
    }

    /// The conditions at a place in metres, that everything on the floor in layers follows.
    /// `None` while there is no such floor.
    pub fn describe(&self, at: [f32; 2]) -> Option<[String; 3]> {
        let conditions = self.conditions.as_ref().filter(|_| self.has_lab)?;
        Some(conditions.describe(at))
    }

    /// The pictures of the lab's ground, also while everything on it is hidden.
    pub fn mosaic(&self) -> Option<Mosaic<'_>> {
        let cells = self.cells.as_ref().filter(|_| self.has_lab)?;
        Some(self.lab.as_ref()?.mosaic(cells, self.version))
    }

    pub fn blanket(&self) -> Option<Blanket<'_>> {
        let litter = self.litter.as_ref().filter(|_| self.is_shown)?;
        Some(litter.for_renderer(self.version))
    }

    pub fn for_renderer(&self, wind: Wind) -> Option<Forest<'_>> {
        let data = self.data.as_ref().filter(|_| self.is_shown)?;
        Some(Forest {
            data,
            leaves_are_cards: true,
            // Most of these plants hide others behind them, so this saves more than it costs.
            depth_first: true,
            near_metres: NEAR_METRES,
            picture_metres: &PICTURES,
            branch_change: None,
            tufts: -1.0,
            high: [0.0, 1.0],
            wind: Wind {
                towards: wind.towards.map(|part| part * self.wind),
                ..wind
            },
            are_trees: false,
            moss: self.cells.as_ref().map(|_| MOSS),
            leaf_colors: &plant_colors::LEAF_COLORS[usize::from(self.cells.is_some())],
            version: self.version,
        })
    }
}

/// Shows stones, logs and plants on the ground, or not.
pub fn controls(ui: &mut egui::Ui, floor: &mut Floor) {
    let changed = (ui.checkbox(&mut floor.is_shown, "Stones, logs and plants")).changed();
    if changed {
        // Perhaps the file is there now.
        floor.error = None;
    }
    if (ui.checkbox(&mut floor.has_lab, "Ground from the lab (prototype)")).changed() {
        floor.error = None;
    }
    if let Some(error) = &floor.error {
        ui.label(format!("Can't read their file: {error}. Run this once:"));
        ui.monospace(COMMAND);
        if floor.has_lab {
            for command in lab_ground::COMMANDS {
                ui.monospace(command);
            }
        }
    }
}

/// How windy it is down there.
pub fn wind_control(ui: &mut egui::Ui, floor: &mut Floor) {
    let slider = egui::Slider::new(&mut floor.wind, 0.0..=1.0);
    ui.add(slider.text("part of it at the ground"));
}

fn load(pool: &Pool, has_lab: bool) -> Result<ForestData, String> {
    let file = read_experiment(FILE).map_err(|error| error.to_string())?;
    let mut species = Species::read(&file)?;
    if species.shapes.len() != kind::COUNT {
        return Err("it is from another version of the baker".to_owned());
    }
    if has_lab {
        species.shapes = lab_ground::with_sticks(species.shapes, species.images.len())?;
    }
    let materials = Materials {
        images: &species.images,
        side: species.image_side,
        barks: &species.barks,
        bark_size: species.bark_size,
        small_cards: 0,
        bumpy: BUMPY,
    };
    let mut models: Vec<_> = (species.shapes.iter()).map(|shape| (shape, None)).collect();
    pool.for_each_chunk(&mut models, 1, |number, both| {
        let (shape, model) = &mut both[0];
        let (height, radius) = (shape.height, shape.radius);
        *model = Some(TreeModel {
            pictures: if has_pictures(number as u8) {
                pictures(&shape.meshes[1], &materials, height, radius)
            } else {
                Pictures::none()
            },
            meshes: shape.meshes.clone(),
            height,
            radius,
        });
    });
    let models: Vec<_> = models.into_iter().filter_map(|(_, model)| model).collect();
    Ok(ForestData::new(&models, &materials, &[], pool))
}

#[cfg(test)]
mod tests {
    use std::sync::OnceLock;

    use super::*;
    use crate::world;

    #[test]
    fn the_wind_is_nearly_gone_at_the_ground() {
        let towards = crate::trees::wind(crate::trees::BREEZE, 0.0).towards;
        let [x, z] = towards.map(|part| part * Floor::from_options().wind);
        assert!((x.hypot(z) - 0.02).abs() < 1e-6);
    }

    pub(super) fn land() -> &'static (HeightMap, GroundMaps, Undergrowth) {
        static LAND: OnceLock<(HeightMap, GroundMaps, Undergrowth)> = OnceLock::new();
        LAND.get_or_init(|| {
            let map = world::make(jobs::background());
            let ground = ground::make(&map, jobs::background());
            let undergrowth = undergrowth::make(&map, &ground, jobs::background());
            (map, ground, undergrowth)
        })
    }

    /// How much ground a large plant covers, like `Plant::covers`, and what it belongs to.
    fn large_plant(model: u8) -> Option<(i32, Layer)> {
        let fern = FERN_COVERS.iter().find(|fern| fern.0 == model);
        let salal = SALAL_COVERS.iter().find(|salal| salal.0 == model);
        let plant = PLANTS.iter().find(|plant| plant.kind == model);
        let plant = plant.map(|plant| (plant.covers, plant.layer));
        let mut berries = HUCKLEBERRY_COVERS.iter();
        if model == kind::RHODODENDRON_THICKET {
            return Some((800, Layer::Shrubs));
        }
        let shrub = salal.or(berries.find(|form| form.0 == model));
        let shrub = shrub.map(|shrub| (shrub.1, Layer::Shrubs));
        fern.map(|fern| (fern.1, Layer::Herbs)).or(shrub).or(plant)
    }

    /// Places all over the map, 1.5 km apart.
    pub(super) fn places() -> impl Iterator<Item = [i32; 2]> {
        (0..100).map(|index| [index % 10, index / 10].map(|at| 800 + at * 1500))
    }

    /// Something about each of those places.
    fn on_each<T: Default + Send>(share: impl Fn([i32; 2], &[Tree]) -> T + Sync) -> Vec<T> {
        let (map, ground, undergrowth) = land();
        let mut all: Vec<_> = places().map(|place| (place, T::default())).collect();
        jobs::background().for_each_chunk(&mut all, 1, |_, place| {
            place[0].1 = share(place[0].0, &grow(map, ground, undergrowth, place[0].0));
        });
        all.into_iter().map(|place| place.1).collect()
    }

    /// The average of all places.
    fn on(share: impl Fn(&[Tree]) -> f64 + Sync) -> f64 {
        let all = on_each(|_, things| share(things));
        all.iter().sum::<f64>() / all.len() as f64
    }

    /// Of the area that `grow` fills, in square metres.
    fn area() -> f64 {
        within(REACH)
    }

    /// The same for low plants and litter.
    fn low_area() -> f64 {
        within(LOW_REACH)
    }

    fn within(reach: i32) -> f64 {
        let squares = (-8..8).flat_map(|z| (-8..8).map(move |x| [x * 16 + 8, z * 16 + 8]));
        let inside = squares.filter(|[x, z]| x * x + z * z < (reach + 8).pow(2));
        inside.count() as f64 * 256.0
    }

    #[test]
    fn things_are_gone_where_planting_may_end() {
        // Must match `shares` in the renderer's tree_data.wgsl.
        let gone = NEAR_METRES[1] / (1.0 - render::FADE);
        assert!(gone < REACH as f32 - MOVED, "{gone}");
    }

    #[test]
    fn pictures_are_gone_where_planting_may_end() {
        // Must match `picture_share` in the renderer's tree_data.wgsl.
        let gone = PICTURE_METRES / (1.0 - render::FADE);
        assert!(gone < PICTURE_REACH as f32 - MOVED, "{gone}");
    }

    /// A plant must not move or change when the camera comes closer.
    #[test]
    fn far_plants_are_the_same_as_near_ones() {
        let (map, ground, undergrowth) = land();
        let mut count = 0;
        for [x, z] in places().step_by(9) {
            let far = grow_far(map, ground, undergrowth, [x, z]);
            assert!(far.iter().all(|plant| has_pictures(plant.model)));
            // What is planted close to a camera 120 m further east.
            let near = grow(map, ground, undergrowth, [x + 120, z]);
            let between = |things: &[Tree]| {
                let mut all: Vec<_> = (things.iter())
                    .filter(|thing| has_pictures(thing.model))
                    .filter(|thing| (thing.at[0] - (x + 125) as f32).abs() < 20.0)
                    .filter(|thing| (thing.at[1] - z as f32).abs() < 20.0)
                    .copied()
                    .collect();
                all.sort_by(|a, b| a.at.partial_cmp(&b.at).expect("no NaN"));
                all
            };
            assert!(between(&far) == between(&near), "{x} {z}");
            count += between(&far).len();
        }
        assert!(count > 1000, "{count}");
    }

    /// Far ground has to be as green as the plants that end there.
    #[test]
    fn far_ground_has_as_many_plants_as_grow_there() {
        let (map, ground, undergrowth) = land();
        let far = from_afar(map, ground, undergrowth, jobs::background());
        assert!(far == from_afar(map, ground, undergrowth, &Pool::new("test", 1)));
        assert_eq!(far.low.len(), far.side * far.side);
        let pairs = on_each(|place, things| {
            let covers = things.iter().filter_map(|thing| large_plant(thing.model));
            let grown = f64::from(covers.map(|plant| plant.0).sum::<i32>()) / 100.0 / area();
            let (mut sum, mut count) = (0.0, 0.0);
            let patches = (-5..5).flat_map(|z| (-5..5).map(move |x| [x, z]));
            for [x, z] in patches {
                let [x, z] = [place[0] / 16 + x, place[1] / 16 + z].map(|at| at as usize);
                sum += f64::from(far.large[z * far.side + x][3]) / 255.0;
                count += 1.0;
            }
            [grown, sum / count]
        });
        let [grown, shown] =
            [0, 1].map(|which| pairs.iter().map(|pair| pair[which]).sum::<f64>() / 100.0);
        println!("{grown:.3} of the ground is below large plants, and far away {shown:.3}");
        assert!((0.8..1.25).contains(&(shown / grown)), "{grown} {shown}");
    }

    /// The models are not in the repository yet, so this can only compare them if they are
    /// there.
    #[test]
    fn far_plants_have_the_colours_of_their_models() {
        let Ok(file) = read_experiment(FILE) else {
            return;
        };
        let species = Species::read(&file).expect("made by the baker");
        let materials = Materials {
            images: &species.images,
            side: species.image_side,
            barks: &species.barks,
            bark_size: species.bark_size,
            small_cards: 0,
            bumpy: BUMPY,
        };
        let color = |model: u8| {
            let shape = &species.shapes[usize::from(model)];
            let images = pictures(&shape.meshes[1], &materials, shape.height, shape.radius);
            render::leaf_color(&images.colors).expect("it has leaves")
        };
        let low: Vec<_> = (kind::CARPETS..kind::LITTER)
            .chain(kind::LOW_PLANTS..kind::PIECES)
            .map(color)
            .collect();
        let average = |part: usize| {
            low.iter().map(|color| u32::from(color[part])).sum::<u32>() / low.len() as u32
        };
        let mut found: Vec<_> = PLANTS.iter().map(|plant| color(plant.kind)).collect();
        found.push([0, 1, 2].map(|part| average(part) as u8));
        println!("{found:?}");
        for (found, expected) in found.iter().zip(COLORS.iter().chain([&LOW_COLOR])) {
            let is_close = (found.iter().zip(expected)).all(|(a, b)| a.abs_diff(*b) < 12);
            assert!(is_close, "{found:?} {expected:?}");
        }
    }

    #[test]
    fn the_same_things_every_time_and_from_everywhere() {
        let (map, ground, undergrowth) = land();
        let here = grow(map, ground, undergrowth, [7000, 8400]);
        assert!(here == grow(map, ground, undergrowth, [7000, 8400]));
        // From 30 m away, everything in between is still the same.
        let there = grow(map, ground, undergrowth, [7030, 8400]);
        let between = |things: &[Tree]| {
            let near = |tree: &&Tree| (tree.at[0] - 7015.0).hypot(tree.at[1] - 8400.0) < 35.0;
            let mut near: Vec<_> = things.iter().filter(near).copied().collect();
            near.sort_by(|a, b| a.at.partial_cmp(&b.at).expect("no NaN"));
            near
        };
        assert!(between(&here).len() > 300);
        assert!(between(&here) == between(&there));
    }

    /// Ales wants 3 cm at least, nearly everywhere, and up to 45 cm.
    #[test]
    fn a_blanket_of_litter_covers_the_forest() {
        let (map, ground, undergrowth) = land();
        let (mut all, mut covered, mut highest) = (0, 0, 0.0f32);
        for place in places().step_by(7) {
            let [here, there] = [0, 8].map(|east| {
                let around = [place[0] + east, place[1]];
                layers::grow(map, ground, undergrowth, around).litter
            });
            for index in 0..60 * 60 {
                let at = [index % 60 - 30, index / 60 - 30];
                let at = [0, 1].map(|axis| (place[axis] + at[axis]) as f32);
                assert_eq!(here.at(at), there.at(at), "{at:?}");
                all += 1;
                covered += usize::from(here.at(at) >= 0.03);
                highest = highest.max(here.at(at));
            }
        }
        let share = covered as f32 / all as f32;
        println!("{share} is covered, up to {highest} m");
        assert!(share > 0.7 && (0.4..0.46).contains(&highest));
    }

    #[test]
    fn the_hash_of_the_floor_stays_the_same() {
        let (map, ground, undergrowth) = land();
        let hash = forest::hash(&grow(map, ground, undergrowth, [7000, 8400]));
        assert_eq!(hash, EXPECTED_HASH, "{hash:#X}");
    }
    const EXPECTED_HASH: u64 = 0x0876_79EA_4DF3_E86E;

    #[test]
    fn soil_lies_around_every_thick_trunk_and_most_of_it_uphill() {
        let (map, ground, undergrowth) = land();
        let (mut thick, mut mounds, mut leaning, mut steep) = (0, 0, 0, 0);
        for place in places() {
            let near = |at: [f32; 2]| {
                let away = [0, 1].map(|axis| at[axis] - place[axis] as f32);
                away[0].hypot(away[1]) < 60.0
            };
            let corners = [-REACH, REACH].map(|far| place.map(|at| at + far));
            let trunks = forest::trunks(map, ground, corners[0], corners[1]);
            let is_thick = |trunk: &&Trunk| {
                trunk.radius >= THIN_TRUNK && near(trunk.at.map(|at| at as f32 / 16.0))
            };
            thick += trunks.iter().filter(is_thick).count();
            for thing in grow(map, ground, undergrowth, place) {
                if !near(thing.at) || !(kind::MOUND..kind::LEANING + 2).contains(&thing.model) {
                    continue;
                }
                if thing.model >= kind::LEANING {
                    leaning += 1;
                    continue;
                }
                mounds += 1;
                let [x, z] = turns()[usize::from(thing.turn / 4)];
                let [up, down] = [2.0, -2.0].map(|far| {
                    let at = [thing.at[0] + x * far, thing.at[1] + z * far];
                    let whole = WorldPosition::from_metres(0, 0.0, 0);
                    map.height_at(&whole.translated([at[0], 0.0, at[1]]))
                });
                assert!(up > down - 0.45, "{up} {down}");
                steep += usize::from(up > down + 0.4);
            }
        }
        println!("{thick} thick trunks, {steep} on slopes, {leaning} with something on them");
        assert_eq!(mounds, thick);
        assert!(thick > 1000 && steep > thick / 3);
        // Some, and not most.
        assert!((thick / 8..thick / 2).contains(&leaning), "{leaning}");
    }

    fn is_low_plant(model: u8) -> bool {
        (kind::CARPETS..kind::LITTER).contains(&model)
            || (kind::LOW_PLANTS..kind::PIECES).contains(&model)
    }

    /// Ales, from pictures of many places: low plants and litter are nearly everywhere, some
    /// branches are stacked up to 40 cm, and only at the foot of large trunks is it bare.
    #[test]
    fn hardly_any_ground_is_bare() {
        let (map, ground, undergrowth) = land();
        let (mut all, mut bare, mut low, mut litter, mut piles) = (0, 0, 0, 0, 0);
        for place in places() {
            let things = grow(map, ground, undergrowth, place);
            // A grid of 20 cm would take long. These are enough places.
            for index in 0..200 {
                let at = [index % 20, index / 20 * 2].map(|at| at as f32 - 10.0);
                let at = [0, 1].map(|axis| place[axis] as f32 + at[axis]);
                let covers = |tree: &&Tree| {
                    let size = 0.5 + f32::from(tree.size) / 255.0;
                    let reach = match tree.model {
                        kind::HALF_FERN => return false,
                        kind::FERNS..kind::LOW_PLANTS => 0.7,
                        kind::CARPETS..kind::PILES => 0.95,
                        kind::PILES..kind::FERNS => 0.9,
                        // Half as wide as they are: see the baker's ground_plants.rs.
                        kind::TRILLIUM | kind::DEER_FERN => 0.3,
                        kind::LOW_PLANTS..kind::PIECES => 0.6,
                        kind::TWIGS..kind::MOUND => 0.7,
                        _ => return false,
                    };
                    (tree.at[0] - at[0]).hypot(tree.at[1] - at[1]) < reach * size
                };
                let [x, z] = at.map(|at| at as usize / sim::PATCH as usize);
                let patch = &ground.patches()[z * ground.side() + x];
                if patch.wetness == OPEN_WATER {
                    continue;
                }
                all += 1;
                bare += usize::from(!things.iter().any(|thing| covers(&thing)));
            }
            for thing in &things {
                let away = [0, 1].map(|axis| thing.at[axis] - place[axis] as f32);
                if away[0].hypot(away[1]) < 40.0 {
                    low += usize::from(is_low_plant(thing.model));
                    litter += usize::from((kind::LITTER..kind::PILES).contains(&thing.model));
                    piles += usize::from((kind::PILES..kind::LIMBS).contains(&thing.model));
                }
            }
        }
        let share = bare as f32 / all as f32;
        let area = std::f32::consts::PI * 40.0 * 40.0 * 100.0;
        let [low, litter, piles] = [low, litter, piles].map(|count| count as f32 / area * 100.0);
        println!(
            "bare {share:.3}; on 100 m2: {low:.1} carpets, {litter:.1} litter, {piles:.2} piles"
        );
        assert!(share < 0.12, "{share}");
        assert!((0.5..4.0).contains(&piles), "{piles}");
    }

    #[test]
    fn low_things_are_gone_where_their_planting_may_end() {
        // Must match `shares` in the renderer's tree_data.wgsl. The largest one is a third
        // larger than its model.
        let gone = (render::LOW_ENDS + 50.0 * LOW_TALLEST * 1.2) / (1.0 - render::FADE);
        assert!(gone < LOW_REACH as f32 - MOVED, "{gone}");
    }

    /// How many fronds each form has, from its recipe: both plants of a double fern count.
    const FRONDS: [(u8, i32); 9] = [
        (kind::YOUNG_FERN, 8),
        (kind::HALF_FERN, 9),
        (kind::SMALL_FERN, 18),
        (kind::UNEVEN_FERN, 20),
        (kind::LARGE_FERN, 24),
        (kind::SUN_FERN, 30),
        (kind::DOUBLE_FERN, 43),
        (kind::OLD_FERN, 45),
        (kind::GIANT_FERN, 83),
    ];

    /// Ales, from real ones: the median is close to 18 fronds, with a second group near 45,
    /// most of all in old forest and where there is much water.
    #[test]
    fn ferns_have_18_fronds_or_45() {
        let (_, ground, _) = land();
        // On dry and moist ground.
        let places = on_each(|_, things| {
            let mut counts = [[0; 2]; FRONDS.len()];
            for thing in things {
                if let Some(form) = FRONDS.iter().position(|form| form.0 == thing.model) {
                    let [x, z] = thing.at.map(|at| at as usize / sim::PATCH as usize);
                    let wetness = ground.patches()[z * ground.side() + x].wetness;
                    counts[form][usize::from(wetness >= 170)] += 1;
                }
            }
            counts
        });
        let counts: [[usize; 2]; FRONDS.len()] = std::array::from_fn(|form| {
            [0, 1].map(|wet| places.iter().map(|counts| counts[form][wet]).sum())
        });
        let all: usize = counts.iter().flatten().sum();
        for ((_, fronds), [dry, wet]) in FRONDS.iter().zip(counts) {
            let share = (dry + wet) as f32 / all as f32 * 100.0;
            println!("{fronds} fronds: {share:.1}%, {dry} on dry and {wet} on moist ground");
        }
        assert!(counts.iter().flatten().sum::<usize>() > 10_000);
        assert!(counts.iter().all(|count| count[0] + count[1] > 0));
        let mut below = 0;
        let median = FRONDS.iter().zip(counts).find(|(_, count)| {
            below += count[0] + count[1];
            below * 2 >= all
        });
        let median = median.map(|(fern, _)| fern.1);
        assert!(
            median.is_some_and(|median| (18..=20).contains(&median)),
            "{median:?}"
        );
        // Large ones, of all on dry and on moist ground.
        let large = [0, 1].map(|wet| {
            let all: usize = counts.iter().map(|count| count[wet]).sum();
            let large: usize = counts[6..].iter().map(|count| count[wet]).sum();
            large as f32 / all as f32
        });
        assert!(large[1] > large[0] * 1.4 && large[1] < 0.6, "{large:?}");
    }

    /// Every form grows somewhere, and `covers` in `PLANTS` is about what one plant covers.
    #[test]
    fn huckleberry_has_the_form_that_suits_its_place() {
        let counts = on_each(|_, things| {
            HUCKLEBERRY_COVERS
                .map(|(model, _)| things.iter().filter(|thing| thing.model == model).count())
        });
        let counts: [usize; 3] =
            std::array::from_fn(|form| counts.iter().map(|counts| counts[form]).sum());
        let all = counts.iter().sum::<usize>() as f32;
        let shares = counts.map(|count| count as f32 / all);
        let covers: f32 = (HUCKLEBERRY_COVERS.iter().zip(shares))
            .map(|((_, covers), share)| *covers as f32 * share)
            .sum();
        println!("usual, sun, shade: {shares:.3?} of {all}, cover {covers:.0}");
        assert!(shares.iter().all(|share| *share > 0.05));
        let planned = PLANTS.iter().find(|plant| plant.kind == kind::HUCKLEBERRY);
        let planned = planned.expect("it grows").covers as f32;
        assert!(
            (covers / planned - 1.0).abs() < 0.15,
            "{covers}, not {planned}"
        );
    }

    /// It is common, as in the real plots, and only grows at middle heights.
    #[test]
    fn oval_leaf_huckleberry_grows_at_middle_heights() {
        let (map, ..) = land();
        let heights = on_each(|_, things| {
            let bushes = (things.iter()).filter(|thing| thing.model == kind::OVAL_HUCKLEBERRY);
            let foot = WorldPosition::from_metres(0, 0.0, 0);
            bushes
                .map(|bush| map.height_at(&foot.translated([bush.at[0], 0.0, bush.at[1]])))
                .collect::<Vec<_>>()
        });
        let heights = heights.concat();
        let hectares = area() / 10_000.0 * places().count() as f64;
        let mean = heights.iter().sum::<f32>() / heights.len() as f32;
        let each = heights.len() as f64 / hectares;
        println!("{each:.0} for each hectare, {mean:.0} m high on average");
        assert!((120.0..350.0).contains(&each));
        assert!(heights.iter().all(|high| (240.0..1660.0).contains(high)));
    }

    /// Many on wet ground, hardly any elsewhere, and none so high up that snow lies long.
    #[test]
    fn some_plants_grow_on_wet_ground() {
        // With their highest place, how many there are at least for each wet hectare, and how
        // many times as many as elsewhere. Real plots have devil's club on middling ground, too.
        const KINDS: [(u8, f32, f64, f64); 2] = [
            (kind::LADY_FERN, 1710.0, 100.0, 10.0),
            (kind::DEVILS_CLUB, 1660.0, 100.0, 2.0),
        ];
        let (map, ground, _) = land();
        let wetness = |x: i32, z: i32| {
            let [x, z] = [x, z].map(|at| at as usize);
            ground.patches()[z * ground.side() + x].wetness
        };
        // How many patches are dry and wet, and how many of each kind grow there.
        let found = on_each(|place, things| {
            let mut found = [[0; 2]; 1 + KINDS.len()];
            for index in 0..100 {
                let at = [index % 10 - 5, index / 10 - 5];
                let wetness = wetness(place[0] / 16 + at[0], place[1] / 16 + at[1]);
                if wetness != OPEN_WATER {
                    found[0][usize::from(wetness >= 200)] += 1;
                }
            }
            for (number, (kind, highest, ..)) in KINDS.iter().enumerate() {
                for plant in things.iter().filter(|thing| thing.model == *kind) {
                    let [x, z] = plant.at.map(|at| at as i32 / sim::PATCH);
                    found[number + 1][usize::from(wetness(x, z) >= 200)] += 1;
                    let foot = WorldPosition::from_metres(0, 0.0, 0);
                    let foot = map.height_at(&foot.translated([plant.at[0], 0.0, plant.at[1]]));
                    assert!(foot < *highest, "{foot}");
                }
            }
            found
        });
        let sums: [[f64; 2]; 1 + KINDS.len()] = std::array::from_fn(|what| {
            [0, 1].map(|wet| found.iter().map(|found| found[what][wet]).sum::<usize>() as f64)
        });
        let hectares = area() / 10_000.0 * 100.0;
        let share = sums[0][1] / (sums[0][0] + sums[0][1]);
        println!("{share:.3} of all ground is wet");
        for ((_, _, least, times), count) in KINDS.into_iter().zip(&sums[1..]) {
            let all = (count[0] + count[1]) / hectares;
            let [dry, wet] = [
                count[0] / hectares / (1.0 - share),
                count[1] / hectares / share,
            ];
            println!("{all:.0} for each hectare: {dry:.0} on dry and {wet:.0} on wet");
            assert!(wet > least && wet > dry * times, "{dry} {wet}");
        }
    }

    /// All forms grow somewhere, thickets are rare, and `covers` in `PLANTS` is about what
    /// one plant of salal covers.
    #[test]
    fn salal_has_the_form_that_suits_its_place() {
        // Outside of the parts of the forest that belong to it.
        let (_, ground, _) = land();
        let (salal, patches) = with_thickets(kind::SALAL);
        let counts = on_each(|_, things| {
            SALAL_COVERS.map(|(model, _)| {
                let all = things.iter().filter(|thing| thing.model == model);
                all.filter(|thing| patches.thicket_at(salal, ground, thing.at) == 0)
                    .count()
            })
        });
        let counts: [usize; 5] =
            std::array::from_fn(|form| counts.iter().map(|counts| counts[form]).sum());
        let all = counts.iter().sum::<usize>() as f32;
        let shares = counts.map(|count| count as f32 / all);
        let covers = SALAL_COVERS.iter().zip(shares);
        let covers: f32 = covers
            .map(|((_, covers), share)| *covers as f32 * share)
            .sum();
        println!("usual, thicket, small, sun, shade: {shares:.3?} of {all}, cover {covers:.0}");
        assert!(shares.iter().all(|share| *share > 0.015));
        assert!(shares[1] < 0.12);
        let planned = PLANTS.iter().find(|plant| plant.kind == kind::SALAL);
        let planned = planned.expect("salal grows").covers as f32;
        assert!(
            (covers / planned - 1.0).abs() < 0.15,
            "{covers}, not {planned}"
        );
    }

    /// A plant that has thickets, and where it grows.
    fn with_thickets(kind: u8) -> (&'static Plant, Patches) {
        let number = PLANTS.iter().position(|plant| plant.kind == kind);
        let number = number.expect("it grows");
        let patches = patches().into_iter().nth(number);
        (&PLANTS[number], patches.expect("one for each"))
    }

    impl Patches {
        fn thicket_at(&self, plant: &Plant, ground: &GroundMaps, at: [f32; 2]) -> i32 {
            let [x, z] = at.map(|at| at as usize / sim::PATCH as usize);
            let patch = &ground.patches()[z * ground.side() + x];
            self.thicket(plant, patch, at.map(|at| at as i32))
        }
    }

    /// Ales wants rhododendron so dense in places that one can hardly get through, and a few
    /// large patches of salal.
    #[test]
    fn rhododendron_and_salal_have_dense_thickets() {
        let (_, ground, _) = land();
        for (kind, thicket) in [
            (kind::RHODODENDRON, kind::RHODODENDRON_THICKET),
            (kind::SALAL, kind::SALAL_THICKET),
        ] {
            let (plant, patches) = with_thickets(kind);
            let found = on_each(|place, things| {
                // Squares of 16 m that are whole thickets, and how much of them is covered.
                let squares = (-4..4).flat_map(|z| (-4..4).map(move |x| [x, z]));
                let mut found = [0.0; 2];
                for square in squares {
                    let from = [0, 1].map(|axis| (place[axis] / 16 + square[axis]) * 16);
                    let middle = from.map(|at| at as f32 + 8.0);
                    let corners = [[1.0, 1.0], [15.0, 1.0], [1.0, 15.0], [15.0, 15.0]];
                    let is_dense = corners.iter().all(|corner| {
                        let at = [0, 1].map(|axis| from[axis] as f32 + corner[axis]);
                        patches.thicket_at(plant, ground, at) == ALL
                    });
                    if !is_dense || !suits_it(plant, middle) {
                        continue;
                    }
                    let inside = things.iter().filter(|thing| {
                        thing.model == thicket
                            && (0..2).all(|axis| (thing.at[axis] - middle[axis]).abs() < 8.0)
                    });
                    let covers = large_plant(thicket).expect("it is large").0;
                    let covers = inside.map(|thing| {
                        let size = 0.5 + f32::from(thing.size) / 255.0;
                        covers as f32 / 100.0 * size * size
                    });
                    found[0] += 1.0;
                    found[1] += covers.sum::<f32>() / 256.0;
                }
                found
            });
            let places = found.iter().filter(|found| found[0] > 0.0).count();
            let [squares, covers] = [0, 1].map(|n| found.iter().map(|f| f[n]).sum::<f32>());
            let covered = covers / squares;
            println!("{kind}: dense in {places} of 100 places, {covered:.2} of the ground there");
            assert!((1..25).contains(&places));
            assert!(covered > 0.8, "{covered}");
        }
    }

    /// Whether height and water are right for a plant.
    fn suits_it(plant: &Plant, at: [f32; 2]) -> bool {
        let (map, ground, _) = land();
        let [x, z] = at.map(|at| at as usize / sim::PATCH as usize);
        let wetness = ground.patches()[z * ground.side() + x].wetness;
        let foot = WorldPosition::from_metres(at[0] as i32, 0.0, at[1] as i32);
        suits(map.height_at(&foot) as i32, plant.height) == ALL
            && suits(i32::from(wetness), plant.wetness) == ALL
    }

    #[test]
    fn rhododendron_is_larger_on_fertile_ground() {
        let (_, ground, _) = land();
        let found = on_each(|_, things| {
            let mut found = [[0u32; 2]; 2];
            for bush in (things.iter()).filter(|thing| thing.model == kind::RHODODENDRON) {
                let [x, z] = bush.at.map(|at| at as usize / sim::PATCH as usize);
                let which = match ground.patches()[z * ground.side() + x].fertility {
                    0..50 => 0,
                    150.. => 1,
                    _ => continue,
                };
                found[which][0] += 1;
                found[which][1] += u32::from(bush.size);
            }
            found
        });
        let [poor, rich] = [0, 1].map(|which| {
            let sum = |part: usize| found.iter().map(|found| found[which][part]).sum::<u32>();
            0.5 + sum(1) as f32 / sum(0) as f32 / 255.0
        });
        println!("{poor:.2} times the usual size on poor ground, {rich:.2} on fertile ground");
        assert!(rich > poor * 1.4);
    }

    /// It grows on the ground and on dead wood, and what is above the ground stands on a log.
    #[test]
    fn red_huckleberry_stands_on_the_ground_or_on_a_log() {
        let (map, ..) = land();
        let whole = WorldPosition::from_metres(0, 0.0, 0);
        let is_red = |model| (kind::RED_HUCKLEBERRIES..kind::HUCKLEBERRIES).contains(&model);
        let found = on_each(|place, things| {
            let mut found = [0; 2];
            for bush in things.iter().filter(|thing| is_red(thing.model)) {
                let foot = map.height_at(&whole.translated([bush.at[0], 0.0, bush.at[1]]));
                let above = bush.ground - foot;
                assert!((-0.01..2.5).contains(&above), "{above}: {bush:?}");
                let is_on_log = above > 0.02;
                found[usize::from(is_on_log)] += 1;
                let log = things.iter().find(|log| {
                    let away = [0, 1].map(|axis| bush.at[axis] - log.at[axis]);
                    let [x, z] = turns()[usize::from(log.turn) / 4];
                    (kind::LOGS..kind::TWIGS).contains(&log.model)
                        && (away[0] * z - away[1] * x).abs() < 0.05
                        && away[0].hypot(away[1]) < 20.0
                });
                assert!(!is_on_log || log.is_some(), "{bush:?}");
                if found[usize::from(is_on_log)] == 1 {
                    println!("{place:?}: {:?} is {above:.2} m up", bush.at);
                }
            }
            found
        });
        let found = [0, 1].map(|on_log| found.iter().map(|found| found[on_log]).sum::<usize>());
        let hectares = area() * places().count() as f64 / 10_000.0;
        let [ground, logs] = found.map(|count| count as f64 / hectares);
        println!("for each hectare, {ground:.1} on the ground and {logs:.1} on logs");
        assert!(ground > 2.0 && logs > 2.0);
        assert!(ground + logs < 150.0);
    }

    #[test]
    fn half_ferns_hold_on_to_something() {
        let (map, ground, undergrowth) = land();
        let mut found = [0; 2];
        let whole = WorldPosition::from_metres(0, 0.0, 0);
        for place in places() {
            let corners = [-REACH - 40, REACH + 40].map(|far| place.map(|at| at + far));
            let trunks = forest::trunks(map, ground, corners[0], corners[1]);
            let things = grow(map, ground, undergrowth, place);
            let away = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
            for fern in things.iter().filter(|thing| thing.model == kind::HALF_FERN) {
                let is_at_trunk = trunks.iter().any(|trunk| {
                    let at = trunk.at.map(|at| at as f32 / 16.0);
                    let radii = away(at, fern.at) / (trunk.radius as f32 / 100.0);
                    let foot = map.height_at(&whole.translated([at[0], 0.0, at[1]]));
                    (radii - bark_at(fern.ground - foot)).abs() < 0.03
                });
                let is_at_rock = things.iter().any(|thing| {
                    (kind::OUTCROPS..kind::LOGS).contains(&thing.model)
                        && away(thing.at, fern.at) < 3.2
                });
                assert!(is_at_trunk || is_at_rock, "{fern:?}");
                found[usize::from(is_at_rock)] += 1;
                let there = whole.translated([fern.at[0], 0.0, fern.at[1]]);
                assert!(fern.ground > map.height_at(&there) + 0.2);
            }
        }
        println!(
            "{} half ferns on trunks and {} on rocks",
            found[0], found[1]
        );
        assert!(found[0] > 20 && found[1] > 20, "{found:?}");
    }

    /// Without the low plants. They would be most of what one sees in a real forest too.
    #[test]
    fn large_plants_are_most_of_the_cover() {
        let covered = on(|things| {
            let covers = things.iter().map(|thing| {
                let plant = large_plant(thing.model);
                let size = 0.5 + f64::from(thing.size) / 255.0;
                plant.map_or(0.0, |plant| f64::from(plant.0) * size * size)
            });
            covers.sum::<f64>() / 100.0
        });
        let share = covered / area();
        println!("plants cover {share:.3} of the ground");
        assert!((0.40..0.50).contains(&share), "{share}");
    }

    /// Trees on an even grid shed the same everywhere, and as much as their trunks say.
    #[test]
    fn trees_shed_as_much_as_their_trunks_have_area() {
        // One of 80 cm on every 4 x 4 m: 314 square metres per hectare.
        let trunks: Vec<_> = (0..400)
            .map(|index| Trunk {
                skirt: 0,
                at: [index % 20, index / 20].map(|at| at * 64),
                radius: 40,
                species: 0,
                is_dead: false,
            })
            .collect();
        let expected = 314 * ALL / USUAL_TRUNKS;
        for at in [[640, 640], [672, 672], [650, 665]] {
            let shed = shed(trunks.iter(), at);
            assert!((shed - expected).abs() < expected / 20, "{shed}");
        }
        assert_eq!(shed(trunks.iter(), [-161, 0]), 0);
    }

    /// Ales: the dead material follows how much the plants around it shed.
    #[test]
    fn more_lies_where_more_is_shed() {
        let (map, ground, _) = land();
        let mut all: Vec<_> = on_each(|place, things| {
            let corners = [-60, 60].map(|far| place.map(|at| at + far));
            let trunks = forest::trunks(map, ground, corners[0], corners[1]);
            let sum: i32 = (0..100)
                .map(|index| {
                    let at = [index % 10, index / 10].map(|at| at * 8 - 40);
                    let at = [0, 1].map(|axis| (place[axis] + at[axis]) * 16);
                    shed(trunks.iter(), at).min(MOST_BRANCHES)
                })
                .sum();
            let near = things.iter().filter(|thing| {
                let away = [0, 1].map(|axis| thing.at[axis] - place[axis] as f32);
                away[0].hypot(away[1]) < 48.0
            });
            let wood = near.map(|thing| {
                let number = match thing.model {
                    kind::LITTER..kind::FERNS => usize::from(thing.model - kind::LITTER) + 1,
                    _ => return 0.0,
                };
                WOOD_METRES[number][1] * (0.5 + f32::from(thing.size) / 255.0)
            });
            (
                sum,
                wood.sum::<f32>() / (std::f32::consts::PI * 48.0 * 48.0),
            )
        });
        all.sort_by_key(|place| place.0);
        let fifths: Vec<_> = (all.chunks(20))
            .map(|places| places.iter().map(|place| place.1).sum::<f32>() / 20.0)
            .collect();
        println!("metres of branches, from where least is shed to where most is: {fifths:.2?}");
        assert!(fifths.is_sorted(), "{fifths:?}");
        assert!(fifths[4] > fifths[0] * 2.5, "{fifths:?}");
    }

    /// The plants of the real plots that the game has, by their code there, and their models.
    const CODES: [(&str, &[u8]); 24] = [
        ("POMU", &[kind::LARGE_FERN, kind::SMALL_FERN]),
        ("GASH", &[kind::SALAL]),
        ("MANE2", &[kind::OREGON_GRAPE]),
        ("RHMA3", &[kind::RHODODENDRON]),
        ("VAME", &[kind::HUCKLEBERRY]),
        ("VAPA", &[kind::RED_HUCKLEBERRY]),
        ("ATFI", &[kind::LADY_FERN]),
        ("VAOV", &[kind::OVAL_HUCKLEBERRY]),
        ("OPHO", &[kind::DEVILS_CLUB]),
        ("OXOR", &[kind::OXALIS, kind::MORE_OXALIS]),
        ("LIBO3", &[kind::TWINFLOWER, kind::TWINFLOWER + 1]),
        ("CHUM", &[kind::PRINCES_PINE]),
        ("COLA3", &[kind::GOLDTHREAD]),
        ("VISE3", &[kind::VIOLET]),
        ("RUUR", &[kind::BLACKBERRY]),
        ("VAHE", &[kind::INSIDE_OUT]),
        ("TITR", &[kind::FOAMFLOWER]),
        ("ACTR", &[kind::VANILLA_LEAF, kind::VANILLA_LEAF + 1]),
        ("COCA13", &[kind::BUNCHBERRY, kind::BUNCHBERRY + 1]),
        ("CLUN2", &[kind::BEADLILY]),
        ("MAST4", &[kind::SOLOMONS_SEAL]),
        ("XETE", &[kind::BEARGRASS]),
        ("TROV2", &[kind::TRILLIUM]),
        ("BLSP", &[kind::DEER_FERN]),
    ];

    /// A real plot, and what the game would grow there.
    struct Compared {
        height: f32,
        /// The average of the ground that counts.
        wetness: f32,
        /// For each of [`CODES`], percent of the ground in the plot and in the game.
        covers: [[f32; 2]; CODES.len()],
    }

    /// On the land of today, at the 79 real plots.
    fn compared_with_plots() -> Vec<Compared> {
        let (map, ground) = ground::today();
        let undergrowth = undergrowth::make(&map, &ground, jobs::background());
        let (noises, low_plants) = (patches(), LowPlants::new());
        let plots = ground::plots();
        // How much of the ground plants of one kind cover, in percent, if they lie anywhere and
        // what they cover together counts once, as in the plots.
        let once = |covers: f32| (1.0 - (-covers).exp()) * 100.0;
        let compare = |plot: &ground::Plot| {
            let place = |[x, z]: [i32; 2]| WorldPosition::from_metres(x, 0.0, z);
            let mut grown = [0.0f32; kind::COUNT];
            let (mut wetness, mut dry_land) = (0.0, 0.0);
            for index in 0..400 {
                let at = [index % 20, index / 20].map(|at| at * 5 - 48);
                let at = [0, 1].map(|axis| plot.at[axis] + at[axis]);
                let patch = &ground.at(&place(at));
                if patch.wetness == OPEN_WATER {
                    continue;
                }
                wetness += f32::from(patch.wetness);
                dry_land += 1.0;
                let height = map.height_at(&place(at)) as i32;
                let site = Site::new(patch, height, [0.0; 2], 4);
                for (plant, noises) in PLANTS.iter().zip(&noises) {
                    let share = share(noises, &undergrowth, plant, &site, at);
                    grown[usize::from(plant.kind)] += once(share.covers(plant) as f32 / 100_000.0);
                }
                let growth = undergrowth.growth_at(at);
                let green = render::low_plants(at.map(|at| at as f32), growth)
                    * (1.0 - f32::from(patch.rockiness) / 255.0 * 0.75);
                let model = low_plants.choose(at, height, patch, &mut luck(7, at));
                let reach = if [kind::TRILLIUM, kind::DEER_FERN].contains(&model) {
                    0.28
                } else {
                    1.13
                };
                grown[usize::from(model)] += once(green * reach);
            }
            Compared {
                height: map.height_at(&place(plot.at)),
                wetness: wetness / dry_land,
                covers: CODES.map(|(code, models)| {
                    let real = plot.plants.iter().filter(|plant| plant.0 == code);
                    let models = models.iter().map(|model| grown[usize::from(*model)]);
                    [real.map(|plant| plant.1).sum(), models.sum::<f32>() / 400.0]
                }),
            }
        };
        plots.iter().map(compare).collect()
    }

    /// What grows in the plots, and what the game would plant, in percent of the ground, below
    /// 800 m, 1000 m, 1200 m, and above.
    #[test]
    fn plants_grow_where_real_plots_have_them() {
        let plots = compared_with_plots();
        let mut covers = [[[0.0f32; 2]; 4]; CODES.len()];
        let mut count = [0.0f32; 4];
        for plot in &plots {
            let band = [800.0, 1000.0, 1200.0]
                .iter()
                .filter(|from| plot.height >= **from)
                .count();
            count[band] += 1.0;
            for (covers, there) in covers.iter_mut().zip(&plot.covers) {
                covers[band][0] += there[0];
                covers[band][1] += there[1];
            }
        }
        let result = |wanted: &str| {
            let number = CODES.iter().position(|(code, _)| *code == wanted);
            let covers = &covers[number.expect("it is in the table")];
            [0, 1].map(|which| {
                let bands = [0, 1, 2, 3].map(|band| covers[band][which] / count[band]);
                let all = covers.iter().map(|band| band[which]).sum::<f32>() / plots.len() as f32;
                (bands, all)
            })
        };
        for (code, _) in CODES {
            let [(real, all), (game, all_game)] = result(code);
            println!("{code:6} plots {real:5.1?} {all:5.1}   game {game:5.1?} {all_game:5.1}");
        }
        // Salal, Oregon grape, rhododendron, red and oval-leaf huckleberry cover about as much.
        for code in ["GASH", "MANE2", "RHMA3", "VAPA", "VAOV"] {
            let [(_, real), (_, game)] = result(code);
            assert!((0.6..1.8).contains(&(game / real)), "{code}: {real} {game}");
        }
        let [_, (oxalis, _)] = result("OXOR");
        assert!(oxalis.iter().all(|cover| *cover < 1.5), "{oxalis:?}");
        // Twinflower gets less with height, and inside-out flower more.
        let [_, (twinflower, _)] = result("LIBO3");
        assert!(twinflower.is_sorted_by(|low, high| low >= high));
        let [_, (inside_out, _)] = result("VAHE");
        assert!(inside_out[2] > inside_out[0] * 2.0 && inside_out[3] > inside_out[0] * 2.0);
    }

    /// The same for the driest, middle and wettest third of the plots. Before 2026-12-31, how much
    /// wetness each plant likes was read from words in a book, and seven of them were too choosy.
    #[test]
    fn plants_are_no_choosier_about_wetness_than_in_real_plots() {
        let mut plots = compared_with_plots();
        plots.sort_by(|a, b| a.wetness.total_cmp(&b.wetness));
        let thirds = [&plots[..26], &plots[26..53], &plots[53..]];
        for (number, (code, _)) in CODES.iter().enumerate() {
            let [real, game] = [0, 1].map(|which| {
                thirds.map(|plots| {
                    let sum: f32 = plots.iter().map(|plot| plot.covers[number][which]).sum();
                    sum / plots.len() as f32
                })
            });
            // How many times as much there is on wet ground as on dry ground. Traces don't count.
            let leaning = |[dry, _, wet]: [f32; 3]| (wet + 0.3) / (dry + 0.3);
            let choosier = leaning(game) / leaning(real);
            println!("{code:6} plots {real:5.1?}   game {game:5.1?}   {choosier:.2}");
            // Those with enough cover to tell, and whose range the plots have changed.
            let fitted = ["POMU", "MANE2", "OPHO", "LIBO3", "CHUM", "VAHE", "TITR"];
            if fitted.contains(code) {
                assert!((0.3..3.4).contains(&choosier), "{code}: {choosier}");
            }
        }
    }

    /// How much of the ground is below plants, where what grows below others counts once.
    pub(super) fn below_plants(things: &[Tree]) -> f64 {
        let discs: Vec<_> = (things.iter())
            .filter_map(|thing| {
                let plant = large_plant(thing.model);
                // As far as they reach: see the baker's ground_plants.rs.
                let low = match thing.model {
                    kind::TRILLIUM | kind::DEER_FERN => Some(28),
                    kind::LOW_PLANTS..kind::PIECES => Some(113),
                    kind::CARPETS..kind::LITTER => Some(CARPET),
                    _ => None,
                };
                let covers = plant.map(|plant| plant.0).or(low)?;
                let size = 0.5 + f32::from(thing.size) / 255.0;
                Some((
                    thing.at,
                    covers as f32 / 100.0 / std::f32::consts::PI * size * size,
                ))
            })
            .collect();
        // Around the middle of what was planted.
        let middle = [0, 1].map(|axis| {
            things
                .iter()
                .map(|thing| f64::from(thing.at[axis]))
                .sum::<f64>()
                / things.len() as f64
        });
        let is_below = |index: &i32| {
            let at = [index % 30, index / 30].map(|at| at as f32 * 2.3 - 34.0);
            let at = [0, 1].map(|axis| at[axis] + middle[axis] as f32);
            discs.iter().any(|(there, reach)| {
                let away = [0, 1].map(|axis| there[axis] - at[axis]);
                away[0] * away[0] + away[1] * away[1] < *reach
            })
        };
        (0..900).filter(is_below).count() as f64 / 900.0
    }

    /// The 79 real plots on the map have about 58%, and between 30 and 85% in 8 of 10: see
    /// docs/GROUND_PLOTS.md.
    #[test]
    fn more_than_half_of_the_ground_is_below_plants() {
        let mut shares = on_each(|_, things| below_plants(things));
        shares.sort_by(f64::total_cmp);
        let share = shares.iter().sum::<f64>() / shares.len() as f64;
        let [few, many] = [shares[5], shares[95]];
        println!("{share:.3} of the ground is below plants, mostly from {few:.2} to {many:.2}");
        assert!((0.52..0.62).contains(&share), "{share}");
        assert!((0.20..0.42).contains(&few), "{few}");
        assert!((0.70..0.90).contains(&many), "{many}");
    }

    /// The map only says how much there is on average: chance and patches are much stronger
    /// on any one square metre.
    #[test]
    fn plants_follow_the_undergrowth_map() {
        let (_, _, undergrowth) = land();
        for layer in [Layer::Shrubs, Layer::Herbs] {
            let mut all = on_each(|place, things| {
                let covers = things.iter().filter_map(|thing| {
                    let plant = large_plant(thing.model);
                    plant.filter(|plant| plant.1 == layer).map(|plant| plant.0)
                });
                let cover = f64::from(covers.sum::<i32>()) / 100.0 / area();
                (undergrowth.at(layer, place), cover)
            });
            all.sort_by_key(|place| place.0);
            let thirds: Vec<_> = (all.chunks(34))
                .map(|places| {
                    let map: i32 = places.iter().map(|place| place.0).sum();
                    let cover: f64 = places.iter().map(|place| place.1).sum();
                    let count = places.len() as f64;
                    (
                        f64::from(map) / count / f64::from(undergrowth::USUAL),
                        cover / count,
                    )
                })
                .collect();
            println!("{layer:?}, the map and what grows: {thirds:.3?}");
            assert!(thirds[2].1 > thirds[0].1 * 1.2, "{layer:?}: {thirds:?}");
        }
    }

    /// Wright and others 2012, plots 04 to 06 and 09 to 13: old forests of the western
    /// Cascades. From tons to metres with the usual thickness and weight of each class: see
    /// docs/GROUND.md.
    #[test]
    fn there_are_as_many_branches_as_in_real_forests() {
        const SURVEY: [(f32, [f32; 2]); 3] =
            [(4.5, [1.9, 7.3]), (0.9, [0.3, 1.3]), (0.25, [0.04, 0.44])];
        let mut metres = [0.0; 4];
        for (class, metres) in metres.iter_mut().enumerate() {
            *metres = on(|things| {
                let wood = things.iter().map(|thing| {
                    let number = match thing.model {
                        kind::TWIGS => 0,
                        kind::LITTER..kind::FERNS => usize::from(thing.model - kind::LITTER) + 1,
                        _ => return 0.0,
                    };
                    // Low things are only planted closer to the camera.
                    let all = if number < 3 { low_area() } else { area() };
                    let size = 0.5 + f64::from(thing.size) / 255.0;
                    f64::from(WOOD_METRES[number][class]) * size / all
                });
                wood.sum()
            }) as f32;
        }
        println!("metres of wood on a square metre: {metres:.2?}");
        for (metres, (middle, [least, most])) in metres[1..].iter().zip(SURVEY) {
            assert!((least..most).contains(metres), "{metres:?}");
            assert!(
                (middle * 0.75..middle * 1.25).contains(metres),
                "{metres} and not {middle}"
            );
        }
    }

    /// The same study: 219 to 324 cubic metres of logs per hectare.
    #[test]
    fn there_is_as_much_fallen_wood_as_in_real_forests() {
        let litres = on(|things| {
            let logs = things.iter().map(|thing| {
                let size = (0.5 + f64::from(thing.size) / 255.0).powi(3);
                size * match thing.model {
                    kind::LARGE_LOGS..kind::TWIGS => f64::from(LOG_LITRES[1]),
                    kind::LOGS..kind::LARGE_LOGS => f64::from(LOG_LITRES[0]),
                    _ => 0.0,
                }
            });
            logs.sum()
        });
        let cubic_metres = litres / 1000.0 / area() * 10_000.0;
        println!("{cubic_metres:.0} cubic metres of logs per hectare");
        assert!((219.0..324.0).contains(&cubic_metres), "{cubic_metres}");
    }

    /// Old Douglas-firs are 1.2 to 1.4 m thick (Tepley and others 2013), and they fall too.
    #[test]
    fn some_logs_are_as_thick_as_old_trees() {
        // Thicker than 1.1 m, where the model has 1.3 m.
        let is_giant = |thing: &&Tree| {
            (kind::LARGE_LOGS..kind::TWIGS).contains(&thing.model)
                && (0.5 + f32::from(thing.size) / 255.0) * 1.3 > 1.1
        };
        let giants = on(|things| things.iter().filter(is_giant).count() as f64);
        let giants = giants / area() * 10_000.0;
        println!("{giants:.1} logs over 1.1 m thick per hectare");
        assert!((3.0..8.0).contains(&giants), "{giants}");
    }

    #[test]
    fn long_logs_lie_the_same_from_everywhere() {
        let (map, ground, undergrowth) = land();
        let mut found = 0;
        for place in places().step_by(7) {
            let [here, there] = [0, 30].map(|east| {
                let things = grow(map, ground, undergrowth, [place[0] + east, place[1]]);
                let is_near = |thing: &Tree| {
                    let away = [0, 1].map(|axis| thing.at[axis] - place[axis] as f32);
                    (kind::LARGE_LOGS..kind::TWIGS).contains(&thing.model)
                        && (away[0] - 15.0).hypot(away[1]) < 70.0
                };
                let mut logs: Vec<_> = things.into_iter().filter(is_near).collect();
                logs.sort_by(|a, b| a.at.partial_cmp(&b.at).expect("no NaN"));
                logs
            });
            assert!(here == there, "{place:?}");
            found += here.len();
        }
        assert!(found > 50, "{found}");
    }

    #[test]
    fn there_is_room_for_everything() {
        let (map, ground, undergrowth) = land();
        let most = places()
            .map(|place| grow(map, ground, undergrowth, place).len())
            .max();
        println!("{most:?} at most");
        assert!(most.is_some_and(|most| most < 40_000), "{most:?}");
    }

    #[test]
    fn stones_have_moss_where_it_is_wet() {
        let (map, ground, undergrowth) = land();
        // Those without and with moss, on dry and wet ground.
        let mut counts = [[0; 2]; 2];
        for thing in places().flat_map(|place| grow(map, ground, undergrowth, place)) {
            if thing.model > kind::MOSSY_BOULDER {
                continue;
            }
            let [x, z] = thing.at.map(|at| at as usize / sim::PATCH as usize);
            let is_wet = match ground.patches()[z * ground.side() + x].wetness {
                OPEN_WATER => continue,
                ..100 => 0,
                180.. => 1,
                _ => continue,
            };
            counts[is_wet][usize::from(thing.model % 2)] += 1;
        }
        let [dry, wet] = counts.map(|[bare, mossy]| mossy as f32 / (bare + mossy) as f32);
        println!("{dry:.2} of the stones on dry ground have moss, and {wet:.2} on wet ground");
        assert!(dry < 0.15 && wet > 0.55, "{counts:?}");
    }

    #[test]
    fn turns_go_all_the_way_around() {
        let turns = turns();
        for (number, [x, z]) in turns.iter().enumerate() {
            let angle = number as f32 / 64.0 * std::f32::consts::TAU;
            assert!((x - angle.cos()).abs() < 1e-4 && (z + angle.sin()).abs() < 1e-4);
        }
    }

    #[test]
    fn plants_in_the_sun_face_it() {
        let [x, _, z] = render::TO_SUN;
        // Which way the x axis points after a turn: see `turned` in tree_data.wgsl.
        let (sin, cos) = (TO_SUN as f32 / 64.0 * std::f32::consts::TAU).sin_cos();
        let aside = (cos * x - sin * z) / x.hypot(z);
        // Half of one of the 64 steps, in radians.
        assert!(aside.acos() < std::f32::consts::PI / 64.0, "{aside}");
    }
}
