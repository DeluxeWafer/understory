//! The kinds of trees, and every tree that gets grown. How they look comes from
//! general knowledge of these species, not from measurements.

use crate::{
    bark,
    tree_images::{Bark, Foliage, Leaf, Look, SmoothBark},
};

/// A species.
pub struct Kind {
    /// Of its file.
    pub name: &'static str,
    pub trees: &'static [Tree],
    /// Leaves slope down on both sides of a branch and a twig, like a roof, with
    /// a few stray twigs on top. Old trees have uneven twigs, some branches with
    /// few leaves or none, and dead ones below the crown. Not for broad leaves.
    pub limbs: bool,
    pub look: Look,
    /// Bark that grows by the rule in `bark.rs`, for trunks of different ages.
    pub barks: &'static [bark::Place],
}

/// How a species grows.
#[derive(Clone, Copy, Debug)]
pub struct Habit {
    /// How steeply branches rise, at the start of the crown and at the top.
    pub rise: [f32; 2],
    /// How much long branches hang down in the middle, and turn up at the end.
    pub sag: f32,
    pub tip_up: f32,
    /// How much twigs hang down, and how much more when old.
    pub hang: f32,
    pub old_hang: f32,
    /// The size of twigs. 1 for Douglas-fir.
    pub twigs: f32,
    /// How wide the cards of simple trees are. 1 for Douglas-fir.
    pub simple: f32,
    /// How far branches are from neat rings, on top of what comes with age.
    pub ragged: f32,
    /// 0 for a cone or column, 1 for a round crown.
    pub round: f32,
    /// How many metres of the tip bend over.
    pub nod: f32,
    /// How much wider the foot is, and how far up, in trunks.
    pub foot: [f32; 2],
    /// How far the foot of a large trunk bulges towards its roots, as a part of its radius:
    /// the strongest ones a little more.
    pub buttress: f32,
    /// 1 for a trunk that gets thinner evenly, less if mostly near the top.
    pub taper: f32,
    /// How thick a trunk has to be for old bark.
    pub old_bark: f32,
    /// How many dead branches an old tree has below its crown.
    pub stubs: f32,
    /// How tall it is after 100 years at breast height, on ordinary ground of this map, and
    /// how many years it takes to get to breast height: see `growth.rs`. Trees on good
    /// ground are the same shapes, but larger: see `size` in `forest.rs` of the game.
    pub grows: [f32; 2],
    /// How twigs get thicker, in the words of the twig lab: "New shoot (mm thick)",
    /// "Thicker each year (mm)", and the growth in a year that goes with it, in cm. Limbs
    /// begin as such a shoot. They get thicker as measured on Douglas-firs, and faster or
    /// slower for other species by how the second number differs.
    pub wood: [f32; 3],
}

/// One tree. Lengths in metres.
#[derive(Clone, Copy, Debug)]
pub struct Tree {
    pub seed: u64,
    pub height: f32,
    /// How thick the trunk is at breast height.
    pub trunk: f32,
    /// Where the living branches begin, as a part of the height.
    pub crown: f32,
    /// The length of the longest branches.
    pub reach: f32,
    /// 0 for a pointed young tree, 1 for the ragged column of an old one.
    pub age: f32,
    /// How crooked limbs and trunk have grown in storms and changing light, from 0 to 1.
    pub gnarled: f32,
    /// Where the top has broken off, as a part of the height.
    pub broken: Option<f32>,
    /// The top has snapped, but still hangs from the trunk.
    pub folded: Option<Fold>,
    pub alive: bool,
    /// How many branches the living part has, or each stem.
    pub branches: u32,
    /// How many stems grow from the ground. 0 for a tree with one trunk.
    pub stems: u32,
    pub habit: Habit,
}

/// A top that hangs down.
#[derive(Clone, Copy, Debug)]
pub struct Fold {
    /// Where it snapped, as a part of the height.
    pub at: f32,
    /// How far it has turned over, in radians. Half a turn is straight down.
    pub angle: f32,
    /// Where to, from 0 to 1.
    pub turn: f32,
    /// After some years it is bare, and a branch below has become the new top,
    /// this many metres long. `None` if it has just happened.
    pub new_top: Option<f32>,
}

const DOUGLAS_FIR: Habit = Habit {
    rise: [-0.45, 0.85],
    sag: 0.05,
    tip_up: 0.12,
    hang: 0.0,
    old_hang: 1.0,
    twigs: 1.0,
    simple: 1.0,
    ragged: 0.0,
    round: 0.0,
    nod: 0.0,
    foot: [0.45, 1.1],
    buttress: 0.8,
    taper: 0.75,
    old_bark: 0.4,
    stubs: 40.0,
    grows: [44.0, 8.0],
    // As in Ales's recipe.
    wood: [1.9, 0.75, 11.0],
};

const FIR: Tree = Tree {
    seed: 1,
    height: 5.0,
    trunk: 0.09,
    crown: 0.04,
    reach: 1.6,
    age: 0.0,
    gnarled: 0.0,
    broken: None,
    folded: None,
    alive: true,
    branches: 80,
    stems: 0,
    habit: DOUGLAS_FIR,
};

/// From a sapling to a standing dead tree, and then those with a folded top. In
/// a dense forest the lower branches get no light and die, so the crown begins
/// higher up on taller trees.
pub const DOUGLAS_FIRS: &[Tree] = &[
    FIR,
    Tree {
        seed: 2,
        height: 18.0,
        trunk: 0.28,
        crown: 0.14,
        reach: 3.5,
        age: 0.1,
        branches: 175,
        ..FIR
    },
    Tree {
        seed: 3,
        height: 33.0,
        trunk: 0.5,
        crown: 0.4,
        reach: 3.6,
        age: 0.3,
        branches: 130,
        ..FIR
    },
    Tree {
        seed: 4,
        height: 46.0,
        trunk: 0.8,
        // From a dense stand: only the top still gets light.
        crown: 0.74,
        reach: 3.7,
        age: 0.5,
        branches: 80,
        ..FIR
    },
    Tree {
        seed: 5,
        height: 53.0,
        trunk: 1.0,
        crown: 0.4,
        reach: 6.0,
        age: 0.65,
        gnarled: 0.4,
        branches: 165,
        ..FIR
    },
    Tree {
        seed: 6,
        height: 64.0,
        trunk: 1.5,
        crown: 0.42,
        reach: 8.2,
        age: 0.9,
        gnarled: 0.7,
        branches: 180,
        ..FIR
    },
    Tree {
        seed: 7,
        height: 74.0,
        trunk: 2.1,
        crown: 0.4,
        reach: 9.6,
        age: 1.0,
        gnarled: 1.0,
        broken: Some(0.92),
        branches: 190,
        // Only the best ground lets one get this tall.
        habit: Habit {
            grows: [50.0, 8.0],
            ..DOUGLAS_FIR
        },
        ..FIR
    },
    Tree {
        seed: 8,
        height: 52.0,
        trunk: 1.1,
        crown: 0.35,
        reach: 5.0,
        age: 0.9,
        gnarled: 0.8,
        broken: Some(0.72),
        alive: false,
        branches: 90,
        ..FIR
    },
    Tree {
        seed: 9,
        height: 50.0,
        trunk: 0.9,
        crown: 0.42,
        reach: 5.0,
        age: 0.55,
        gnarled: 0.3,
        folded: Some(Fold {
            at: 0.86,
            angle: 2.5,
            turn: 0.1,
            new_top: None,
        }),
        branches: 160,
        ..FIR
    },
    Tree {
        seed: 10,
        height: 45.0,
        trunk: 0.85,
        crown: 0.42,
        reach: 4.8,
        age: 0.55,
        gnarled: 0.6,
        folded: Some(Fold {
            at: 0.83,
            angle: 2.3,
            turn: 0.55,
            new_top: Some(3.2),
        }),
        branches: 150,
        ..FIR
    },
    Tree {
        seed: 11,
        height: 62.0,
        trunk: 1.4,
        crown: 0.42,
        reach: 7.8,
        age: 0.85,
        gnarled: 0.9,
        folded: Some(Fold {
            at: 0.82,
            angle: 2.55,
            turn: 0.05,
            new_top: Some(5.0),
        }),
        branches: 175,
        ..FIR
    },
    // Young trees that died in the shade of others, and one that has broken.
    Tree {
        seed: 12,
        height: 16.0,
        trunk: 0.2,
        crown: 0.12,
        reach: 2.6,
        age: 0.2,
        alive: false,
        branches: 90,
        ..FIR
    },
    Tree {
        seed: 13,
        height: 27.0,
        trunk: 0.38,
        crown: 0.2,
        reach: 3.0,
        age: 0.3,
        broken: Some(0.62),
        alive: false,
        branches: 80,
        ..FIR
    },
    // What is left of a giant.
    Tree {
        seed: 14,
        height: 45.0,
        trunk: 1.9,
        crown: 0.03,
        reach: 1.5,
        broken: Some(0.075),
        alive: false,
        branches: 0,
        ..FIR
    },
];
const HEMLOCK: Tree = Tree {
    seed: 21,
    height: 6.0,
    trunk: 0.1,
    crown: 0.04,
    reach: 2.0,
    age: 0.0,
    branches: 95,
    habit: Habit {
        rise: [-0.5, 0.45],
        sag: 0.09,
        tip_up: 0.02,
        hang: 0.45,
        old_hang: 0.8,
        twigs: 0.92,
        ragged: 0.6,
        nod: 2.2,
        foot: [0.35, 1.0],
        buttress: 0.85,
        old_bark: 0.45,
        stubs: 25.0,
        grows: [40.0, 9.0],
        wood: [1.3, 0.6, 9.0],
        ..DOUGLAS_FIR
    },
    ..FIR
};

/// Light, drooping branches and a tip that nods. Hemlocks grow well in the shade
/// of others, so their crowns begin lower.
const WESTERN_HEMLOCKS: &[Tree] = &[
    HEMLOCK,
    Tree {
        seed: 22,
        height: 22.0,
        trunk: 0.3,
        crown: 0.1,
        reach: 3.8,
        age: 0.1,
        branches: 185,
        ..HEMLOCK
    },
    Tree {
        seed: 23,
        height: 36.0,
        trunk: 0.5,
        crown: 0.28,
        reach: 4.3,
        age: 0.25,
        branches: 170,
        ..HEMLOCK
    },
    Tree {
        seed: 24,
        height: 48.0,
        trunk: 0.8,
        crown: 0.3,
        reach: 5.2,
        age: 0.45,
        branches: 190,
        ..HEMLOCK
    },
    Tree {
        seed: 25,
        height: 57.0,
        trunk: 1.1,
        crown: 0.33,
        reach: 7.0,
        age: 0.7,
        branches: 195,
        ..HEMLOCK
    },
];

const SILVER_FIR: Tree = Tree {
    seed: 31,
    height: 4.0,
    trunk: 0.08,
    crown: 0.03,
    reach: 1.2,
    age: 0.0,
    branches: 75,
    habit: Habit {
        rise: [-0.32, 0.55],
        sag: 0.03,
        tip_up: 0.05,
        old_hang: 0.45,
        simple: 0.92,
        twigs: 0.95,
        foot: [0.3, 0.9],
        buttress: 0.5,
        old_bark: 0.8,
        stubs: 25.0,
        grows: [37.0, 11.0],
        wood: [2.4, 0.9, 8.0],
        ..DOUGLAS_FIR
    },
    ..FIR
};

/// Narrow, dense and stiff, in neat layers.
const SILVER_FIRS: &[Tree] = &[
    SILVER_FIR,
    Tree {
        seed: 32,
        height: 16.0,
        trunk: 0.25,
        crown: 0.07,
        reach: 2.4,
        age: 0.05,
        branches: 180,
        ..SILVER_FIR
    },
    Tree {
        seed: 33,
        height: 30.0,
        trunk: 0.45,
        crown: 0.22,
        reach: 3.0,
        age: 0.2,
        branches: 175,
        ..SILVER_FIR
    },
    Tree {
        seed: 34,
        height: 42.0,
        trunk: 0.75,
        crown: 0.3,
        reach: 3.7,
        age: 0.35,
        branches: 185,
        ..SILVER_FIR
    },
    Tree {
        seed: 35,
        height: 52.0,
        trunk: 1.05,
        crown: 0.36,
        reach: 4.8,
        age: 0.6,
        branches: 185,
        ..SILVER_FIR
    },
];

const CEDAR: Tree = Tree {
    seed: 41,
    height: 6.0,
    trunk: 0.14,
    crown: 0.03,
    reach: 1.8,
    age: 0.0,
    branches: 95,
    habit: Habit {
        rise: [-0.75, 0.3],
        sag: 0.1,
        tip_up: 0.38,
        hang: 0.9,
        old_hang: 0.9,
        simple: 1.1,
        twigs: 1.05,
        ragged: 1.0,
        nod: 0.8,
        foot: [1.1, 0.35],
        buttress: 0.9,
        taper: 1.0,
        old_bark: 0.25,
        stubs: 20.0,
        grows: [37.0, 9.0],
        wood: [1.6, 0.7, 10.0],
        ..DOUGLAS_FIR
    },
    ..FIR
};

/// Branches hang down and turn up at the end, with curtains of flat sprays. The
/// trunk gets much wider at the foot.
const RED_CEDARS: &[Tree] = &[
    CEDAR,
    Tree {
        seed: 42,
        height: 22.0,
        trunk: 0.5,
        crown: 0.08,
        reach: 3.6,
        age: 0.1,
        branches: 190,
        ..CEDAR
    },
    Tree {
        seed: 43,
        height: 40.0,
        trunk: 1.3,
        crown: 0.2,
        reach: 5.0,
        age: 0.4,
        branches: 190,
        ..CEDAR
    },
    Tree {
        seed: 44,
        height: 54.0,
        trunk: 2.3,
        crown: 0.26,
        reach: 7.8,
        age: 0.8,
        branches: 200,
        broken: Some(0.93),
        ..CEDAR
    },
];

const NOBLE: Tree = Tree {
    seed: 51,
    height: 14.0,
    trunk: 0.24,
    crown: 0.08,
    reach: 2.2,
    age: 0.0,
    branches: 120,
    habit: Habit {
        rise: [-0.2, 0.55],
        sag: 0.0,
        tip_up: 0.04,
        old_hang: 0.12,
        simple: 0.96,
        twigs: 0.88,
        foot: [0.25, 0.9],
        buttress: 0.4,
        old_bark: 0.5,
        stubs: 30.0,
        grows: [42.0, 10.0],
        wood: [2.6, 1.0, 9.0],
        ..DOUGLAS_FIR
    },
    ..FIR
};

/// Very straight, with short stiff branches in even layers.
const NOBLE_FIRS: &[Tree] = &[
    NOBLE,
    Tree {
        seed: 52,
        height: 40.0,
        trunk: 0.75,
        crown: 0.42,
        reach: 3.4,
        age: 0.35,
        branches: 140,
        ..NOBLE
    },
    Tree {
        seed: 53,
        height: 58.0,
        trunk: 1.3,
        crown: 0.5,
        reach: 4.5,
        age: 0.65,
        branches: 145,
        ..NOBLE
    },
];

const MOUNTAIN_HEMLOCK: Tree = Tree {
    seed: 61,
    height: 7.0,
    trunk: 0.16,
    crown: 0.03,
    reach: 1.5,
    age: 0.05,
    branches: 110,
    habit: Habit {
        rise: [-0.7, 0.4],
        sag: 0.08,
        tip_up: 0.22,
        hang: 0.3,
        old_hang: 0.8,
        simple: 0.93,
        twigs: 0.9,
        ragged: 0.5,
        nod: 0.7,
        foot: [0.4, 1.0],
        old_bark: 0.3,
        stubs: 15.0,
        grows: [22.0, 13.0],
        wood: [1.6, 0.8, 6.0],
        ..DOUGLAS_FIR
    },
    ..FIR
};

/// Short and dense, bent down by snow.
const MOUNTAIN_HEMLOCKS: &[Tree] = &[
    MOUNTAIN_HEMLOCK,
    Tree {
        seed: 62,
        height: 18.0,
        trunk: 0.42,
        crown: 0.06,
        reach: 2.8,
        age: 0.35,
        branches: 180,
        ..MOUNTAIN_HEMLOCK
    },
    Tree {
        seed: 63,
        height: 30.0,
        trunk: 0.8,
        crown: 0.12,
        reach: 4.2,
        age: 0.7,
        branches: 195,
        ..MOUNTAIN_HEMLOCK
    },
];

const ALDER: Tree = Tree {
    seed: 71,
    height: 11.0,
    trunk: 0.13,
    crown: 0.3,
    reach: 2.2,
    age: 0.1,
    branches: 95,
    habit: Habit {
        rise: [0.35, 1.5],
        sag: 0.0,
        tip_up: 0.05,
        old_hang: 0.25,
        twigs: 0.95,
        ragged: 3.0,
        round: 1.0,
        foot: [0.2, 0.9],
        buttress: 0.13,
        taper: 0.65,
        old_bark: 9.0,
        stubs: 14.0,
        ..DOUGLAS_FIR
    },
    ..FIR
};

/// A round, open crown on a pale trunk.
const RED_ALDERS: &[Tree] = &[
    ALDER,
    Tree {
        seed: 72,
        height: 21.0,
        trunk: 0.3,
        crown: 0.42,
        reach: 3.8,
        age: 0.35,
        branches: 130,
        ..ALDER
    },
    Tree {
        seed: 73,
        height: 28.0,
        trunk: 0.48,
        crown: 0.45,
        reach: 5.0,
        age: 0.6,
        branches: 150,
        ..ALDER
    },
];

const VINE_MAPLE: Tree = Tree {
    seed: 81,
    height: 4.5,
    trunk: 0.05,
    crown: 0.3,
    reach: 2.6,
    age: 0.1,
    branches: 13,
    stems: 5,
    habit: Habit {
        rise: [0.5, 0.25],
        sag: 0.0,
        tip_up: 0.0,
        simple: 0.88,
        twigs: 1.05,
        round: 1.0,
        old_bark: 9.0,
        stubs: 0.0,
        ..DOUGLAS_FIR
    },
    ..FIR
};

/// Several thin stems that lean out from one place, under the other trees.
const VINE_MAPLES: &[Tree] = &[
    VINE_MAPLE,
    Tree {
        seed: 82,
        height: 7.0,
        trunk: 0.09,
        crown: 0.32,
        reach: 4.2,
        age: 0.2,
        branches: 16,
        stems: 7,
        ..VINE_MAPLE
    },
];

/// Every species, and the files that they are in.
pub const KINDS: [Kind; 8] = [
    // Pseudotsuga menziesii
    Kind {
        name: "douglas_fir",
        trees: DOUGLAS_FIRS,
        barks: &bark::FOR_GAME,
        limbs: true,
        look: Look {
            old_bark: Bark {
                ridges: 11.0,
                plates: 4.0,
                cracks: 1.0,
                // As grey as the branches, as Ales asked: see `greyed` in trees.rs.
                furrow: [28.8, 28.0, 26.9],
                ridge: [103.0, 100.0, 96.0],
                weathered: [124.6, 121.0, 116.2],
            },
            young_bark: SmoothBark {
                // As bright as the plates of large trunks, see `bark::PLATES`.
                patches: [[105.1, 102.0, 97.9], [148.3, 144.0, 138.2]],
                blisters: [74.2, 72.0, 69.1],
            },
            foliage: Foliage {
                leaf: Leaf::Needle {
                    wide: [0.16, 0.07],
                    lean: [0.75, 1.35],
                    crowd: 17.0,
                },
                size: 1.0,
                gap: 1.0,
                stalk: [112.0, 90.0, 66.0],
                colors: [[66.0, 92.0, 52.0], [108.0, 136.0, 70.0]],
            },
        },
    },
    // Tsuga heterophylla
    Kind {
        name: "western_hemlock",
        trees: WESTERN_HEMLOCKS,
        barks: &[],
        limbs: true,
        look: Look {
            old_bark: Bark {
                ridges: 19.0,
                plates: 7.0,
                cracks: 0.7,
                furrow: [48.0, 34.0, 27.0],
                ridge: [112.0, 92.0, 78.0],
                weathered: [126.0, 117.0, 106.0],
            },
            young_bark: SmoothBark {
                patches: [[96.0, 80.0, 68.0], [122.0, 108.0, 96.0]],
                blisters: [66.0, 50.0, 40.0],
            },
            foliage: Foliage {
                leaf: Leaf::Needle {
                    wide: [0.22, 0.15],
                    lean: [0.9, 1.45],
                    crowd: 20.0,
                },
                size: 0.72,
                gap: 0.85,
                stalk: [104.0, 80.0, 58.0],
                colors: [[62.0, 88.0, 46.0], [112.0, 140.0, 72.0]],
            },
        },
    },
    // Abies amabilis
    Kind {
        name: "pacific_silver_fir",
        trees: SILVER_FIRS,
        barks: &[],
        limbs: true,
        look: Look {
            old_bark: Bark {
                ridges: 15.0,
                plates: 8.0,
                cracks: 0.8,
                furrow: [78.0, 74.0, 68.0],
                ridge: [142.0, 138.0, 130.0],
                weathered: [168.0, 166.0, 158.0],
            },
            young_bark: SmoothBark {
                patches: [[118.0, 116.0, 110.0], [162.0, 160.0, 152.0]],
                blisters: [88.0, 80.0, 70.0],
            },
            foliage: Foliage {
                leaf: Leaf::Needle {
                    wide: [0.17, 0.13],
                    lean: [0.55, 1.15],
                    crowd: 23.0,
                },
                size: 0.95,
                gap: 1.0,
                stalk: [100.0, 84.0, 64.0],
                colors: [[46.0, 76.0, 48.0], [88.0, 122.0, 66.0]],
            },
        },
    },
    // Thuja plicata
    Kind {
        name: "western_redcedar",
        trees: RED_CEDARS,
        barks: &[],
        limbs: true,
        look: Look {
            old_bark: Bark {
                ridges: 27.0,
                plates: 2.0,
                cracks: 0.15,
                furrow: [66.0, 44.0, 34.0],
                ridge: [132.0, 102.0, 84.0],
                weathered: [142.0, 130.0, 118.0],
            },
            young_bark: SmoothBark {
                patches: [[104.0, 76.0, 60.0], [132.0, 108.0, 92.0]],
                blisters: [74.0, 52.0, 42.0],
            },
            foliage: Foliage {
                leaf: Leaf::Needle {
                    wide: [0.62, 0.4],
                    lean: [0.35, 0.75],
                    crowd: 12.0,
                },
                size: 0.5,
                gap: 0.8,
                stalk: [108.0, 96.0, 48.0],
                colors: [[78.0, 104.0, 46.0], [116.0, 138.0, 62.0]],
            },
        },
    },
    // Abies procera
    Kind {
        name: "noble_fir",
        trees: NOBLE_FIRS,
        barks: &[],
        limbs: true,
        look: Look {
            old_bark: Bark {
                ridges: 17.0,
                plates: 8.0,
                cracks: 0.9,
                furrow: [66.0, 58.0, 54.0],
                ridge: [132.0, 122.0, 116.0],
                weathered: [146.0, 140.0, 134.0],
            },
            young_bark: SmoothBark {
                patches: [[112.0, 110.0, 106.0], [146.0, 144.0, 138.0]],
                blisters: [92.0, 82.0, 72.0],
            },
            foliage: Foliage {
                leaf: Leaf::Needle {
                    wide: [0.17, 0.11],
                    lean: [0.7, 1.2],
                    crowd: 22.0,
                },
                size: 0.9,
                gap: 1.0,
                stalk: [104.0, 86.0, 66.0],
                colors: [[70.0, 98.0, 78.0], [112.0, 142.0, 112.0]],
            },
        },
    },
    // Tsuga mertensiana
    Kind {
        name: "mountain_hemlock",
        trees: MOUNTAIN_HEMLOCKS,
        barks: &[],
        limbs: true,
        look: Look {
            old_bark: Bark {
                ridges: 14.0,
                plates: 6.0,
                cracks: 1.0,
                furrow: [44.0, 38.0, 34.0],
                ridge: [106.0, 98.0, 90.0],
                weathered: [120.0, 116.0, 108.0],
            },
            young_bark: SmoothBark {
                patches: [[88.0, 82.0, 76.0], [116.0, 110.0, 102.0]],
                blisters: [62.0, 54.0, 48.0],
            },
            foliage: Foliage {
                leaf: Leaf::Needle {
                    wide: [0.2, 0.12],
                    lean: [0.5, 1.4],
                    crowd: 25.0,
                },
                size: 0.75,
                gap: 1.0,
                stalk: [94.0, 76.0, 58.0],
                colors: [[66.0, 92.0, 70.0], [100.0, 128.0, 92.0]],
            },
        },
    },
    // Alnus rubra
    Kind {
        name: "red_alder",
        trees: RED_ALDERS,
        barks: &[],
        limbs: false,
        look: Look {
            old_bark: Bark {
                ridges: 12.0,
                plates: 5.0,
                cracks: 0.5,
                furrow: [98.0, 94.0, 86.0],
                ridge: [152.0, 150.0, 142.0],
                weathered: [184.0, 182.0, 174.0],
            },
            young_bark: SmoothBark {
                patches: [[128.0, 126.0, 118.0], [188.0, 186.0, 178.0]],
                blisters: [86.0, 82.0, 74.0],
            },
            foliage: Foliage {
                leaf: Leaf::Oval,
                size: 2.1,
                gap: 1.9,
                stalk: [98.0, 80.0, 58.0],
                colors: [[62.0, 92.0, 42.0], [92.0, 122.0, 56.0]],
            },
        },
    },
    // Acer circinatum
    Kind {
        name: "vine_maple",
        trees: VINE_MAPLES,
        barks: &[],
        limbs: false,
        look: Look {
            old_bark: Bark {
                ridges: 12.0,
                plates: 5.0,
                cracks: 0.5,
                furrow: [84.0, 76.0, 56.0],
                ridge: [124.0, 116.0, 88.0],
                weathered: [140.0, 134.0, 110.0],
            },
            young_bark: SmoothBark {
                patches: [[100.0, 96.0, 68.0], [132.0, 124.0, 92.0]],
                blisters: [78.0, 70.0, 50.0],
            },
            foliage: Foliage {
                leaf: Leaf::Lobed,
                size: 2.5,
                gap: 2.1,
                stalk: [122.0, 84.0, 62.0],
                colors: [[88.0, 124.0, 48.0], [128.0, 156.0, 66.0]],
            },
        },
    },
];
