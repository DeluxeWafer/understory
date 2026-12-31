//! Decides which tree grows where, from the ground maps, the height, and how long ago the
//! forest burned.
//!
//! How many trees there are, how thick they are and how far apart they stand comes from
//! measured forests: see docs/FOREST_STRUCTURE.md. There are three layers:
//!
//! 1. **Big trees** that reach the light. They keep each other at a distance.
//! 2. **Middle trees.** In a young stand they are part of the same canopy, in an old one
//!    they wait below it.
//! 3. **Small trees**, in clumps, and most of them where the big ones have left a gap.
//!
//! The world is divided into squares of 4 x 4 m, and in each of them every layer may have
//! one tree. That depends only on trees a few metres away, so any part of the world can be
//! planted alone, and always looks the same.
//!
//! Trees of the canopy are planted in the whole world. Those below it can't be seen from
//! far away and are many more, so they are planted around the camera: see low_trees.rs.
//!
//! Where trees stand is part of the world, so all the maths uses whole numbers.

use ecs::WorldPosition;
use jobs::Pool;
use render::{Foot, Tree};
use sim::{GroundMaps, HeightMap, Hills, Noise, OPEN_WATER, PATCH, Patch, STEPS_PER_METRE};

use crate::{ground, random::Random};

/// The hash of the canopy on the reference PC.
#[cfg(test)]
const EXPECTED_HASH: u64 = 0x4636_932B_7988_D259;
/// The same for what grows below it, around one place.
#[cfg(test)]
const EXPECTED_UNDERGROWTH_HASH: u64 = 0x89E9_1689_0A82_411C;

/// Every layer has room for one tree in a square of this many metres.
const SQUARE: i32 = 4;
/// The same in sixteenths of a metre. Trees stand on those, because they are exact.
const STEPS: i32 = SQUARE * 16;
/// How many squares lie along each side of a patch of ground.
const PATCH_SQUARES: i32 = PATCH / SQUARE;
/// The whole world is planted in pieces of this many patches along x and z.
const PIECE: i32 = 16;
/// How many patches around a piece have to be looked at, because their trees change those
/// inside of it. A tree is shaped by others up to 14 m away, those need room from big ones
/// up to 8 m away from them, and those from each other, up to 8 m again.
const AROUND: i32 = 2;
/// Decides everything that is left to luck.
const SEED: u64 = 7;

/// How many of the trees that were measured stand in the world. `ALL` is every one of them.
/// Less makes the forest faster to draw, and less like a real one.
const DENSITY: i32 = ALL;

/// The number that stands for "completely" in this file.
const ALL: i32 = 256;

/// What a species needs.
struct Needs {
    /// Its number in `trees::SPECIES`.
    #[cfg(test)]
    name: &'static str,
    /// How common it is where everything is right, compared to others that need as much light.
    common: i32,
    /// Whether it can grow up in the shade of others.
    bears_shade: bool,
    /// Metres above the sea: nothing below the first, best from the second to
    /// the third, nothing above the last.
    height: [i32; 4],
    /// The same for `Patch::wetness`.
    wetness: [i32; 4],
    /// How much sun helps. Below 0 it likes shady slopes.
    sun: i32,
    /// How well it does in a stand that has just burned down, and in one that
    /// hasn't for centuries. Of `ALL`.
    age: [i32; 2],
    /// How well it does on landslides and gravel, of `ALL`.
    loose: i32,
    /// How many shapes it has, from the smallest to the tallest. Those are the
    /// first ones in its file.
    shapes: i32,
    /// How many shapes the file has in all.
    all_shapes: i32,
}

/// In the order of `trees::SPECIES`. Which species likes what is general knowledge, and was
/// compared with the sources in docs/SPECIES.md.
const NEEDS: [Needs; 8] = [
    Needs {
        #[cfg(test)]
        name: "Douglas-fir",
        common: 118,
        bears_shade: false,
        height: [-1, 0, 950, 1400],
        wetness: [-1, 0, 130, 230],
        sun: 160,
        age: [256, 256],
        loose: 256,
        shapes: 7,
        all_shapes: 14,
    },
    Needs {
        #[cfg(test)]
        name: "Western hemlock",
        common: 90,
        bears_shade: true,
        height: [-1, 0, 950, 1250],
        wetness: [10, 60, 200, 250],
        sun: -110,
        age: [256, 256],
        loose: 200,
        shapes: 5,
        all_shapes: 5,
    },
    Needs {
        #[cfg(test)]
        name: "Pacific silver fir",
        common: 110,
        bears_shade: true,
        height: [820, 1100, 1450, 1680],
        wetness: [0, 50, 200, 250],
        sun: -60,
        age: [256, 256],
        loose: 200,
        shapes: 5,
        all_shapes: 5,
    },
    Needs {
        #[cfg(test)]
        name: "Western redcedar",
        common: 80,
        bears_shade: true,
        height: [-1, 0, 900, 1250],
        wetness: [70, 150, 245, 256],
        sun: -80,
        age: [256, 256],
        loose: 256,
        shapes: 4,
        all_shapes: 4,
    },
    Needs {
        #[cfg(test)]
        name: "Noble fir",
        common: 42,
        bears_shade: false,
        height: [850, 1050, 1450, 1680],
        wetness: [-1, 20, 150, 220],
        sun: 120,
        // Rare after 400 years: Van Pelt's guide, page 82.
        age: [256, 70],
        loose: 256,
        shapes: 3,
        all_shapes: 3,
    },
    Needs {
        #[cfg(test)]
        name: "Mountain hemlock",
        common: 130,
        bears_shade: true,
        height: [1180, 1480, 2000, 2400],
        wetness: [-1, 0, 220, 250],
        sun: -20,
        age: [256, 256],
        loose: 200,
        shapes: 3,
        all_shapes: 3,
    },
    Needs {
        #[cfg(test)]
        name: "Red alder",
        common: 34,
        bears_shade: false,
        height: [-1, 0, 750, 1080],
        wetness: [100, 190, 250, 256],
        sun: 60,
        age: [560, 110],
        loose: 700,
        shapes: 3,
        all_shapes: 3,
    },
    // It bears shade too, but only as a small tree: see `Site::species`.
    Needs {
        #[cfg(test)]
        name: "Vine maple",
        common: 16,
        bears_shade: true,
        height: [-1, 0, 1000, 1250],
        wetness: [-1, 30, 210, 250],
        sun: 100,
        age: [400, 256],
        loose: 500,
        shapes: 2,
        all_shapes: 2,
    },
];
const VINE_MAPLE: usize = 7;

/// Trees of one layer that need light, or that bear shade.
#[derive(Clone, Copy, Debug)]
struct Group {
    /// How many stand on a hectare.
    count: i32,
    /// How thick they are at breast height, in centimetres: the average, and how much two
    /// of three trees are off by at most.
    thick: [i32; 2],
}

/// A measured forest: see the table in docs/FOREST_STRUCTURE.md.
#[derive(Clone, Copy, Debug)]
struct Stand {
    /// Since the last fire that left hardly any trees alive.
    years: i32,
    /// Of every layer, from big to small: those that need light, and those that bear shade.
    layers: [[Group; 2]; LAYERS],
    /// Dead trees per hectare: big ones without a top or needles, big stumps, and slim ones.
    dead: [i32; 3],
    /// How many of 1000 squares have a seedling, for every layer. More than grow up, because
    /// many stand too close to a stronger one. Found by trying, until as many were left as
    /// above: see `there_are_as_many_trees_as_in_real_forests`.
    seedlings: [i32; LAYERS],
}

const LAYERS: usize = 3;
const BIG: usize = 0;
const MIDDLE: usize = 1;
const SMALL: usize = 2;

const fn group(count: i32, average: i32, off: i32) -> Group {
    Group {
        count,
        thick: [average, off],
    }
}

/// By age. In between, everything changes evenly.
const STANDS: [Stand; 4] = [
    Stand {
        years: 60,
        layers: [
            [group(185, 37, 8), group(15, 30, 7)],
            [group(270, 24, 6), group(85, 18, 5)],
            [group(142, 10, 2), group(238, 9, 2)],
        ],
        dead: [6, 19, 80],
        seedlings: [700, 1000, 1000],
    },
    Stand {
        years: 130,
        layers: [
            [group(100, 62, 17), group(5, 45, 10)],
            [group(170, 38, 10), group(60, 24, 8)],
            [group(17, 10, 2), group(100, 9, 2)],
        ],
        dead: [6, 8, 60],
        seedlings: [400, 700, 300],
    },
    Stand {
        years: 250,
        layers: [
            [group(63, 95, 24), group(20, 70, 15)],
            [group(10, 45, 10), group(175, 33, 12)],
            [group(0, 10, 2), group(180, 9, 2)],
        ],
        dead: [12, 12, 12],
        seedlings: [450, 480, 380],
    },
    Stand {
        years: 450,
        layers: [
            [group(62, 130, 24), group(39, 92, 12)],
            [group(0, 45, 10), group(190, 37, 14)],
            [group(0, 10, 2), group(157, 9, 2)],
        ],
        dead: [12, 12, 12],
        seedlings: [500, 500, 330],
    },
];
/// An old stand in which a weaker fire has killed a part of the trees, 100 to 200 years ago.
/// Young firs have grown up between the old ones.
const PARTLY_BURNED: Stand = Stand {
    years: 450,
    layers: [
        [group(45, 130, 24), group(16, 88, 12)],
        [group(107, 62, 16), group(200, 33, 13)],
        [group(0, 10, 2), group(80, 9, 2)],
    ],
    dead: [12, 12, 12],
    seedlings: [330, 780, 190],
};

/// Up to this many years after a fire, all middle trees are part of the canopy. Later, only
/// those that need light can be.
const ONE_CANOPY: i32 = 100;
/// From here on, a stand has trees that are old enough to survive a weak fire, and to have
/// lost their tops.
const OLD: i32 = 200;

/// Of every 1000 big Douglas-firs in old stands: one whose top has just folded over, and
/// two where that was long ago. The shape in the file, and how many. Ales's estimate.
const FOLDED_FIRS: [(i32, i32); 3] = [(8, 8), (9, 26), (10, 26)];
/// Dead trees. Without bark they all look alike, so the shapes are those of Douglas-fir: a
/// big one, a stump of an old one that broke, and two young ones.
const DEAD_FIR: i32 = 7;
const STUMP: i32 = 13;
const DEAD_YOUNG: [i32; 2] = [11, 12];
/// `NEEDS` up to here are conifers.
const CONIFERS: usize = 6;

/// About how tall the shapes of each species are, in tenths of a metre. In the
/// order of their files. Written down here, so that a new tree file never
/// changes the world.
const HEIGHTS: [&[i32]; NEEDS.len()] = [
    &[
        50, 180, 330, 460, 530, 640, 690, 380, 440, 400, 550, 160, 170, 45,
    ],
    &[60, 220, 360, 480, 570],
    &[40, 160, 300, 420, 520],
    &[60, 220, 400, 510],
    &[140, 400, 580],
    &[70, 180, 300],
    &[120, 220, 300],
    &[26, 38],
];

/// About how thick their trunks are above the roots: half of that, in centimetres.
const TRUNKS: [&[i32]; NEEDS.len()] = [
    &[6, 16, 29, 45, 59, 88, 132, 69, 52, 52, 90, 14, 22, 110],
    &[5, 17, 27, 43, 60],
    &[4, 14, 25, 40, 56],
    &[7, 20, 64, 150],
    &[14, 40, 69],
    &[7, 16, 47],
    &[7, 15, 24],
    &[4, 5],
];

/// How far branches reach below 1.2 m, in centimetres: nine of ten corners of the models there are
/// closer to the trunk. 0 where only the trunk is. Vine maple arches over what grows below it, so it
/// has none either.
const SKIRTS: [&[i32]; NEEDS.len()] = [
    &[136, 330],
    &[167, 330],
    &[107, 217],
    &[159, 319],
    &[207],
    &[134, 223],
    &[],
    &[],
];

/// Douglas-firs of the canopy, as shapes in their file. The one in the middle
/// has a short crown, because it grew up in a crowd.
const CANOPY_FIRS: std::ops::RangeInclusive<i32> = 2..=4;
const SHORT_CROWN: i32 = 3;
/// From how much shade on, see [`Piece::shade`].
const CROWDED: i32 = 560;

/// Which way the wind blows most of the time, along x and z: from the southwest.
/// About 1 long, in parts of `ALL`.
const WIND: [i32; 2] = [181, -181];
/// How far upwind to look for hills that give shelter, in metres.
const UPWIND: [i32; 4] = [50, 120, 300, 700];
/// Trees closer than this take light from each other, in sixteenths of a metre.
const SHADE: i32 = 14 * 16;

/// How far a big tree keeps weaker ones away, in sixteenths of a metre: at least the first,
/// and by luck up to the second. So most stand apart, and a few are twins.
const ROOM: [i32; 2] = [32, 128];
/// The same for middle and small trees.
const LITTLE_ROOM: [i32; LAYERS] = [0, 24, 14];
/// Big trees leave fewer others this close, in sixteenths of a metre.
const CROWN: i32 = 8 * 16;

/// How long ago a stand last burned down. Wide patches with ragged edges.
const FIRES: Hills = Hills {
    widest_log2: 11,
    strength: 512,
    roughness: 55,
    octaves: 5,
};
/// Where a weaker fire has left most of the old trees alive.
const WEAK_FIRES: Hills = Hills {
    widest_log2: 10,
    strength: 512,
    roughness: 55,
    octaves: 4,
};
/// Where trees have fallen and left a gap.
const GAPS: Hills = Hills {
    widest_log2: 6,
    strength: 512,
    roughness: 60,
    octaves: 2,
};
/// Trees of a kind like to stand together, because seeds don't fall far.
const GROUPS: Hills = Hills {
    widest_log2: 8,
    strength: 512,
    roughness: 60,
    octaves: 3,
};
/// Young trees that bear shade stand in clumps, some 5 to 10 m wide.
const CLUMPS: Hills = Hills {
    widest_log2: 4,
    strength: 512,
    roughness: 60,
    octaves: 2,
};

/// What fires have left at a place. Trees follow it, and so does what lies below them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct History {
    /// Since the last fire that left hardly any trees alive.
    pub years: i32,
    /// How much of the stand a weaker fire has changed, 100 to 200 years ago. Of 256.
    pub burned: i32,
}

impl History {
    /// `burned`, but only where there were old trees before, that could survive one.
    pub fn partly_burned(&self) -> i32 {
        self.burned * (self.years - OLD).clamp(0, 100) / 100
    }
}

/// The noise that decides where it has burned.
pub struct Fires {
    great: Noise,
    weak: Noise,
}

impl Fires {
    pub fn new() -> Self {
        Self {
            great: Noise::new(SEED, &FIRES),
            weak: Noise::new(SEED + 20, &WEAK_FIRES),
        }
    }

    /// What fires have left in a patch. `middle` is in metres.
    fn history(&self, patch: &Patch, [x, z]: [i32; 2]) -> History {
        let noise = |noise: &Noise| noise.height(x, z) / STEPS_PER_METRE;
        let wetness = i32::from(patch.wetness);
        let sunny = i32::from(patch.sunlight) - i32::from(sim::FLAT_SUNLIGHT);
        // Fires like dry, sunny slopes.
        let calm = noise(&self.great) * 5 / 4 + (wetness - 90) / 4 - sunny / 4;
        History {
            years: years(calm),
            burned: ((noise(&self.weak) - 18 + sunny / 4) * 8).clamp(0, ALL),
        }
    }

    /// The same for a patch by its number along x and z: exactly what the trees there follow.
    pub fn at(&self, ground: &GroundMaps, patch: [i32; 2]) -> History {
        let side = ground.side() as i32;
        let [x, z] = patch.map(|at| at.clamp(0, side - 1));
        let middle = [x, z].map(|at| at * PATCH + PATCH / 2);
        self.history(&ground.patches()[(z * side + x) as usize], middle)
    }
}

/// The noise that decides where trees stand.
struct Luck {
    fires: Fires,
    gaps: Noise,
    groups: [Noise; NEEDS.len()],
    clumps: Noise,
}

/// What trees find in one patch of ground.
#[derive(Clone, Copy, Debug, Default)]
struct Site {
    /// How well each species does, compared to others that need as much light.
    likely: [u16; NEEDS.len()],
    /// How many trees grow on this ground, of `ALL` on ordinary ground. 0 in water.
    filled: i16,
    /// How many of the big ones are still there, of `ALL`.
    standing: i16,
    /// Since the last fire that left hardly any trees.
    years: i16,
    /// How much of the stand a weaker fire has changed, of `ALL`.
    burned: i16,
    /// How large trees get here. `ALL` is ordinary.
    size: i16,
}

/// How good a value is, from 0 to `ALL`.
pub fn suits(value: i32, [none, from, to, none_again]: [i32; 4]) -> i32 {
    if value <= none || value >= none_again {
        0
    } else if value < from {
        (value - none) * ALL / (from - none)
    } else if value > to {
        (none_again - value) * ALL / (none_again - to)
    } else {
        ALL
    }
}

fn mix(from: i32, to: i32, amount: i32) -> i32 {
    from + (to - from) * amount / ALL
}

/// Years since the last great fire. `calm` is 0 where it burns most often. The numbers give
/// the shares of young, mature and old forest in docs/FOREST_STRUCTURE.md.
fn years(calm: i32) -> i32 {
    const STEPS: [[i32; 2]; 5] = [[-400, 40], [-230, 80], [-130, 195], [-60, 400], [200, 700]];
    let calm = calm.clamp(STEPS[0][0], STEPS[4][0]);
    let next = (STEPS.iter().position(|[at, _]| calm <= *at)).map_or(4, |next| next.max(1));
    let [[from, young], [to, old]] = [STEPS[next - 1], STEPS[next]];
    young + (old - young) * (calm - from) / (to - from)
}

impl Stand {
    /// Everything in between two of them. `amount` is how much there is of the other.
    fn mix(&self, other: &Self, amount: i32) -> Self {
        let number = |a: i32, b: i32| (a * 16 + (b - a) * 16 * amount / ALL + 8) / 16;
        let numbers = |a: [i32; 2], b: [i32; 2]| [0, 1].map(|part| number(a[part], b[part]));
        Self {
            years: number(self.years, other.years),
            layers: std::array::from_fn(|layer| {
                [0, 1].map(|kind| {
                    let [a, b] = [self, other].map(|stand| stand.layers[layer][kind]);
                    Group {
                        count: number(a.count, b.count),
                        thick: numbers(a.thick, b.thick),
                    }
                })
            }),
            dead: std::array::from_fn(|kind| number(self.dead[kind], other.dead[kind])),
            seedlings: std::array::from_fn(|layer| {
                number(self.seedlings[layer], other.seedlings[layer])
            }),
        }
    }

    fn at(history: History) -> Self {
        let years = history.years;
        let next = STANDS.iter().position(|stand| years < stand.years);
        let stand = match next {
            Some(0) => STANDS[0],
            Some(next) => {
                let [a, b] = [&STANDS[next - 1], &STANDS[next]];
                a.mix(b, (years - a.years) * ALL / (b.years - a.years))
            }
            None => STANDS[STANDS.len() - 1],
        };
        stand.mix(&PARTLY_BURNED, history.partly_burned())
    }

    /// Living and dead trees of a layer on a hectare.
    fn count(&self, layer: usize) -> i32 {
        let alive: i32 = self.layers[layer].iter().map(|group| group.count).sum();
        alive + self.dead(layer)
    }

    fn dead(&self, layer: usize) -> i32 {
        match layer {
            BIG => self.dead[0] + self.dead[1],
            // Slim ones were middle or small trees.
            _ => self.dead[2] / 2,
        }
    }
}

impl Luck {
    fn new() -> Self {
        Self {
            fires: Fires::new(),
            gaps: Noise::new(SEED + 1, &GAPS),
            groups: std::array::from_fn(|number| Noise::new(SEED + 2 + number as u64, &GROUPS)),
            clumps: Noise::new(SEED + 21, &CLUMPS),
        }
    }

    /// What grows at a place, in metres. `height` is in metres too.
    fn site(&self, patch: &Patch, height: i32, [x, z]: [i32; 2]) -> Site {
        if patch.wetness == OPEN_WATER {
            return Site::default();
        }
        // Noise from about -256 to 256, and mostly much closer to 0.
        let noise = |noise: &Noise| noise.height(x, z) / STEPS_PER_METRE;
        let [wetness, soil, cold] = [patch.wetness, patch.soil, patch.cold].map(i32::from);
        let sunny = i32::from(patch.sunlight) - i32::from(sim::FLAT_SUNLIGHT);
        let History { years, burned } = self.fires.history(patch, [x, z]);
        let old = ((years - 40) * ALL / 360).clamp(0, ALL);
        let loose = ground::is_loose(patch.rock);
        let mut likely = [0; NEEDS.len()];
        for ((likely, needs), groups) in likely.iter_mut().zip(&NEEDS).zip(&self.groups) {
            let factors = [
                suits(height, needs.height),
                suits(wetness, needs.wetness),
                (ALL + needs.sun * sunny / 128).clamp(0, ALL * 2),
                mix(needs.age[0], needs.age[1], old),
                if loose { needs.loose } else { ALL },
                (ALL + noise(groups) * 5 / 2).clamp(ALL / 8, ALL * 2),
            ];
            let all = (factors.iter()).fold(needs.common * 16, |all, factor| all * factor / ALL);
            *likely = all.min(i32::from(u16::MAX)) as u16;
        }
        // Bare rock, thin soil, swamps, frost hollows and high ridges have fewer trees than
        // the forests that were measured.
        let stony = (ALL - i32::from(patch.rockiness)).max(8);
        let deep = (ALL / 2 + soil * 5).min(ALL);
        let dry = suits(wetness, [-1, 0, 215, 262]);
        let mild = suits(cold, [-1, 0, 130, 300]);
        let low = suits(height, [-1, 0, 1550, 2000]);
        let filled = [stony, deep, dry, mild, low];
        let filled = filled.iter().fold(ALL, |all, part| all * part / ALL);
        // Old forests have gaps where trees have fallen.
        let fallen = (ALL + (noise(&self.gaps) + 70).min(0) * 4).max(ALL / 6);
        let standing = mix(ALL, fallen, old);
        // Poor or thin soil and cold winds keep trees small.
        let size = 256 + (i32::from(patch.fertility) - 128) / 5 + (soil - 80).min(40) / 3;
        let size = size - (height - 1250).max(0) / 5;
        Site {
            likely,
            filled: filled as i16,
            standing: standing as i16,
            years: years as i16,
            burned: burned as i16,
            size: size.clamp(150, 290) as i16,
        }
    }
}

/// How strong the wind usually is at a place, from 0 to `ALL`.
fn exposure(map: &HeightMap, [x, z]: [i32; 2]) -> i32 {
    let height = |x, z| map.height_at(&WorldPosition::from_metres(x, 0.0, z)) as i32;
    let here = height(x, z);
    // The steepest way up to a hill in the west and south. Below 0 on a ridge.
    let hill = UPWIND.map(|far| {
        let [x, z] = [x - WIND[0] * far / ALL, z - WIND[1] * far / ALL];
        (height(x, z) - here) * ALL / far
    });
    let hill = hill.into_iter().max().unwrap_or(0);
    let open = (ALL / 2 - hill * 3 / 2).clamp(0, ALL);
    let high = (50 + (here - 500) / 5).clamp(30, ALL);
    (high * open / (ALL / 2)).min(ALL)
}

/// The number of a tree's species and of its shape.
fn species_and_shape(tree: &Tree) -> (usize, i32) {
    let mut shape = i32::from(tree.model);
    let mut species = 0;
    while shape >= NEEDS[species].all_shapes {
        shape -= NEEDS[species].all_shapes;
        species += 1;
    }
    (species, shape)
}

/// In tenths of a metre. See `size` in tree_data.wgsl.
fn tall(tree: &Tree) -> i32 {
    let (species, shape) = species_and_shape(tree);
    HEIGHTS[species][shape as usize] * (255 + i32::from(tree.size) * 2) / 510
}

/// Which way a tree has grown: away from the wind, towards the light, and out
/// over the slope. See [`Tree::pull`].
fn pull(map: &HeightMap, tree: &Tree, light: [i32; 2]) -> [i8; 2] {
    const MOST: i32 = 7;
    let [x, z] = tree.at.map(|at| at as i32);
    let height = |x, z| map.height_at(&WorldPosition::from_metres(x, 0.0, z)) as i32;
    let downhill = [
        height(x - 16, z) - height(x + 16, z),
        height(x, z - 16) - height(x, z + 16),
    ];
    // Small ones stand in the shelter of the others.
    let wind = exposure(map, [x, z]) * tall(tree).min(150) / 150;
    let all = [0, 1].map(|axis| {
        // Metres down on 32 m. 32 is as steep as a roof.
        let slope = (downhill[axis] * 3).clamp(-ALL / 4, ALL / 4);
        // The sun is in the south.
        let sun = axis as i32 * ALL / 12;
        WIND[axis] * wind / ALL * 5 / 4 + light[axis] * 5 / 8 + slope + sun
    });
    let long = (all[0] * all[0] + all[1] * all[1]).isqrt().max(ALL);
    all.map(|part| ((part * MOST * 2 + part.signum() * long) / (long * 2)) as i8)
}

/// Turns a tree on a slope so that its strong roots hold on uphill and its steep ones stand
/// downhill: see `Tree::ribs` in the baker. `luck` is any turn. It decides everything on
/// level ground, and up to 28 degrees on a slope.
pub fn turn_on_slope(map: &HeightMap, at: [f32; 2], luck: u8) -> u8 {
    stand_on_slope(map, at, luck).0
}

/// The same, and how steep the slope is: see [`Foot::slope`].
pub fn stand_on_slope(map: &HeightMap, at: [f32; 2], luck: u8) -> (u8, u8) {
    /// How many sixteenths of a metre up on 8 m: 11%.
    const LEVEL: i32 = 14;
    let height = |x: f32, z: f32| {
        let place = WorldPosition::from_metres(0, 0.0, 0).translated([x, 0.0, z]);
        (map.height_at(&place) * 16.0) as i32
    };
    let [x, z] = at;
    let uphill = [
        height(x + 4.0, z) - height(x - 4.0, z),
        height(x, z + 4.0) - height(x, z - 4.0),
    ];
    if uphill[0].abs().max(uphill[1].abs()) < LEVEL {
        return (luck, 0);
    }
    let turn = steps_towards(uphill) + (i32::from(luck) - 128) * 20 / 128;
    // On 8 m, in sixteenths of a metre.
    let rise = (uphill[0] * uphill[0] + uphill[1] * uphill[1]).isqrt();
    let slope = (rise * 25 + 64) / 128;
    (turn.rem_euclid(256) as u8, slope.min(31) as u8)
}

/// For test scenes, whose trees have no belly.
pub fn foot_on_slope(map: &HeightMap, at: [f32; 2]) -> Foot {
    Foot {
        slope: stand_on_slope(map, at, 0).1,
        belly: 0,
    }
}

/// How much the trunk of a tree bulges out downhill: see [`Foot::belly`]. Trees with
/// buttresses have none. In the baker those begin on trunks of 40 cm, and are strong from
/// 80 cm on.
pub fn belly(tree: &Tree) -> u8 {
    let (species, shape) = species_and_shape(tree);
    if species >= CONIFERS {
        return 0;
    }
    let radius = TRUNKS[species][shape as usize];
    // From 4 to 7, before the buttresses.
    let much = 4 + i32::from(tree.turn) % 4;
    (much * (40 - radius).clamp(0, 20) / 20) as u8
}

/// The [`Tree::turn`] that brings the x axis of a model to a direction in the world, at
/// most 5 degrees off. With whole numbers, because it is part of the world.
fn steps_towards([x, z]: [i32; 2]) -> i32 {
    let [along, aside] = [x.abs(), z.abs()];
    // From 0 to 64 for a quarter turn.
    let part = if along >= aside {
        32 * aside / along.max(1)
    } else {
        64 - 32 * along / aside
    };
    let half = if x >= 0 { part } else { 128 - part };
    // A turn goes from x to -z.
    if z <= 0 { half } else { 256 - half }
}

/// Where a trunk stands, for what lies around it.
#[derive(Clone, Copy, Debug)]
pub struct Trunk {
    /// In sixteenths of a metre.
    pub at: [i32; 2],
    /// Half of its thickness above the roots, in centimetres. Wind and shade can still make
    /// it a little thicker or thinner.
    pub radius: i32,
    /// How far low branches reach, in centimetres, or 0 if there are none.
    pub skirt: i32,
    /// Its number in `trees::SPECIES`. Of a dead tree, what it was: it looks like any other.
    pub species: u8,
    pub is_dead: bool,
}

/// How many species there are, in the order of `trees::SPECIES`.
pub const KINDS: usize = NEEDS.len();

/// A tree before wind and light have shaped it.
#[derive(Clone, Copy, Debug)]
struct Seedling {
    /// In sixteenths of a metre, from the corner of the world.
    at: [i32; 2],
    /// Half of its thickness in centimetres.
    radius: i32,
    /// In tenths of a metre.
    tall: i32,
    /// Of two trees that are too close, the one with more of it stays.
    strength: u32,
    /// How far it has to be away from a stronger one, in sixteenths of a metre.
    room: i32,
    species: u8,
    /// The same, but for dead trees what they were while they lived.
    grew_as: u8,
    shape: u8,
    /// 256 is the size of the model.
    size: i16,
    turn: u8,
    tint: u8,
    is_dead: bool,
    /// Whether it gets its light from above, and not through other trees.
    is_canopy: bool,
}

/// The shape and size of a tree as thick as this, in centimetres.
fn grown(species: usize, thick: i32, random: &mut Random) -> (i32, i32) {
    let shapes = &TRUNKS[species][..NEEDS[species].shapes as usize];
    let larger = shapes.iter().position(|radius| radius * 2 > thick);
    let shape = match larger {
        Some(0) => 0,
        None => shapes.len() - 1,
        Some(larger) => {
            // Often the closer one, so that forests don't change at some thickness.
            let [below, above] = [shapes[larger - 1], shapes[larger]].map(|radius| radius * 2);
            let is_larger = random.below(above - below) < thick - below;
            larger - usize::from(!is_larger)
        }
    };
    let size = thick * ALL / (shapes[shape] * 2);
    (shape as i32, size.clamp(130, 380))
}

impl Site {
    fn history(&self) -> History {
        History {
            years: i32::from(self.years),
            burned: i32::from(self.burned),
        }
    }

    /// The tree of a layer in a square, if there is one. It may still have to make room for
    /// another one.
    fn plant(&self, stand: &Stand, layer: usize, square: [i32; 2], more: i32) -> Option<Seedling> {
        let number = i64::from(square[1]) * 65_536 + i64::from(square[0]);
        let mut random = Random((SEED << 48) ^ ((layer as u64 + 1) << 40) ^ number as u64);
        const MOST: i32 = 1 << 16;
        let likely = ([more, i32::from(self.filled), DENSITY].iter())
            .fold(stand.seedlings[layer] * MOST / 1000, |all, part| {
                all * part / ALL
            });
        if random.below(MOST) >= likely {
            return None;
        }
        let at = square.map(|at| at * STEPS + random.below(STEPS));
        let turn = random.below(256) as u8;
        let tint = 70 + random.below(110) as u8;
        let strength = (random.bits() >> 32) as u32;
        let room = if layer == BIG {
            // Crowns of young trees are narrower.
            let room = ROOM[0] + random.below(ROOM[1] - ROOM[0]);
            room * (stand.years + 150).min(400) / 400
        } else {
            LITTLE_ROOM[layer]
        };
        let is_dead = random.below(stand.count(layer).max(1)) < stand.dead(layer);
        let (species, thick) = self.species(stand, layer, is_dead, &mut random)?;
        let thick = (thick * i32::from(self.size) / ALL).max(5);
        let (mut shape, mut size) = grown(species, thick, &mut random);
        let mut drawn = species;
        let is_dead = is_dead && species < CONIFERS;
        if is_dead {
            drawn = 0;
            shape = if layer != BIG {
                DEAD_YOUNG[random.below(2) as usize]
            } else if random.below(stand.dead[0] + stand.dead[1]) < stand.dead[0] {
                DEAD_FIR
            } else {
                STUMP
            };
            // Dead wood is from a forest of any age, so it only follows a little.
            size = (ALL * 3 / 4 + random.below(ALL / 2)) * i32::from(self.size) / ALL;
        } else if species == 0 && layer == BIG && stand.years > OLD {
            let mut left = random.below(1000);
            for (folded, share) in FOLDED_FIRS {
                if (0..share).contains(&left) {
                    shape = folded;
                    size = (thick * ALL / (TRUNKS[0][folded as usize] * 2)).clamp(180, 340);
                }
                left -= share;
            }
        }
        Some(Seedling {
            at,
            radius: TRUNKS[drawn][shape as usize] * size / ALL,
            tall: HEIGHTS[drawn][shape as usize] * size / ALL,
            strength,
            room,
            species: drawn as u8,
            grew_as: species as u8,
            shape: shape as u8,
            size: size as i16,
            turn,
            tint,
            is_dead,
            // Stumps can't be seen from above either.
            is_canopy: layer == BIG && !(is_dead && shape == STUMP)
                || layer == MIDDLE && (stand.years < ONE_CANOPY || !NEEDS[species].bears_shade),
        })
    }

    /// The species and thickness of a tree.
    fn species(
        &self,
        stand: &Stand,
        layer: usize,
        is_dead: bool,
        random: &mut Random,
    ) -> Option<(usize, i32)> {
        let groups = &stand.layers[layer];
        let weight = |species: usize| {
            let needs = &NEEDS[species];
            // Vine maple is never more than a small tree.
            let is_too_large = species == VINE_MAPLE && (layer != SMALL || is_dead);
            let group = groups[usize::from(needs.bears_shade)];
            i32::from(self.likely[species]) * if is_too_large { 0 } else { group.count }
        };
        let all: i32 = (0..NEEDS.len()).map(weight).sum();
        let mut left = random.below(all.max(1));
        let species = (0..NEEDS.len()).find(|species| {
            left -= weight(*species);
            left < 0
        })?;
        let [average, off] = groups[usize::from(NEEDS[species].bears_shade)].thick;
        // Three dice make a bell curve, and this many sixty-fourths of `off` from its middle.
        let dice: i32 = (0..3).map(|_| random.below(129)).sum::<i32>() - 192;
        let thick = average + off * dice / 64;
        Some((species, thick.max(5)))
    }
}

/// All trees in a part of the world, by the square they stand in.
struct Piece {
    /// Its first square, and how many there are along x and z. There are some more around
    /// the part that was asked for, and their trees may be wrong.
    first: [i32; 2],
    size: [i32; 2],
    layers: [Vec<Option<Seedling>>; LAYERS],
}

/// What trees find everywhere, for the patches from `first` on.
struct Sites<'a> {
    first: [i32; 2],
    size: [i32; 2],
    sites: &'a [Site],
}

impl Sites<'_> {
    /// Nothing grows outside of the world.
    fn at(&self, patch: [i32; 2]) -> Site {
        let [x, z] = [0, 1].map(|axis| patch[axis] - self.first[axis]);
        let is_inside = (0..self.size[0]).contains(&x) && (0..self.size[1]).contains(&z);
        if is_inside {
            self.sites[(z * self.size[0] + x) as usize]
        } else {
            Site::default()
        }
    }
}

fn far([x, z]: [i32; 2]) -> i32 {
    (x * x + z * z).isqrt()
}

impl Piece {
    /// The trees in `size` patches from `first` on, and in some around them. `sites` has to
    /// reach `AROUND` patches further on all sides. Without the small ones if `is_canopy`.
    fn new(luck: &Luck, sites: &Sites, first: [i32; 2], size: [i32; 2], is_canopy: bool) -> Self {
        let first = first.map(|at| (at - AROUND) * PATCH_SQUARES);
        let size = size.map(|size| (size + AROUND * 2) * PATCH_SQUARES);
        let mut piece = Self {
            first,
            size,
            layers: Default::default(),
        };
        let patches = size.map(|size| size / PATCH_SQUARES);
        let sites: Vec<_> = (0..patches[0] * patches[1])
            .map(|index| {
                let patch = [index % patches[0], index / patches[0]];
                let patch = [0, 1].map(|axis| patch[axis] + first[axis] / PATCH_SQUARES);
                let site = sites.at(patch);
                (site, Stand::at(site.history()))
            })
            .collect();
        for layer in 0..if is_canopy { SMALL } else { LAYERS } {
            let mut seedlings = vec![None; (size[0] * size[1]) as usize];
            for (index, seedling) in seedlings.iter_mut().enumerate() {
                let inside = [index as i32 % size[0], index as i32 / size[0]];
                let [x, z] = inside.map(|at| at / PATCH_SQUARES);
                let (site, stand) = &sites[(z * patches[0] + x) as usize];
                if site.filled == 0 {
                    continue;
                }
                let square = [0, 1].map(|axis| first[axis] + inside[axis]);
                let more = if layer == BIG {
                    i32::from(site.standing)
                } else {
                    piece.room_below(luck, site, stand, layer, square)
                };
                *seedling = site.plant(stand, layer, square, more);
            }
            piece.layers[layer] = seedlings;
            piece.thin_out(layer);
        }
        piece
    }

    /// How many more middle or small trees than elsewhere grow in a square, of `ALL`.
    fn room_below(
        &self,
        luck: &Luck,
        site: &Site,
        stand: &Stand,
        layer: usize,
        square: [i32; 2],
    ) -> i32 {
        let middle = square.map(|at| at * STEPS + STEPS / 2);
        let mut light = ALL;
        self.near(BIG, middle, CROWN, |tree, away| {
            if !tree.is_dead {
                light -= (CROWN - away) * ALL * 5 / 8 / CROWN * stand.years.min(OLD) / OLD;
            }
        });
        // Those in clumps bear shade. Trees that came up together after a fire stand evenly.
        let [open, shady] = stand.layers[layer].map(|group| group.count);
        let clumped = ALL * shady / (open + shady).max(1);
        let [x, z] = square.map(|at| at * SQUARE + SQUARE / 2);
        let noise = luck.clumps.height(x, z) / STEPS_PER_METRE;
        let clump = (ALL + noise * CLUMPED[layer]).clamp(ALL / 12, ALL * 3);
        // Where big ones have fallen, others take their place.
        let gap = (ALL * 2 - i32::from(site.standing)).min(ALL * 3 / 2);
        mix(ALL, clump, clumped) * light.max(ALL / 6) / ALL * gap / ALL
    }

    /// All trees of a layer that are closer than `reach` to a place, and how far away.
    fn near(&self, layer: usize, at: [i32; 2], reach: i32, mut found: impl FnMut(&Seedling, i32)) {
        let range = |axis: usize| {
            let part = |at: i32| at.div_euclid(STEPS) - self.first[axis];
            part(at[axis] - reach).max(0)..(part(at[axis] + reach) + 1).min(self.size[axis])
        };
        for z in range(1) {
            for x in range(0) {
                if let Some(tree) = &self.layers[layer][(z * self.size[0] + x) as usize] {
                    let away = far([0, 1].map(|axis| tree.at[axis] - at[axis]));
                    if away < reach {
                        found(tree, away);
                    }
                }
            }
        }
    }

    /// Leaves out every tree of a layer that is too close to a stronger one, or to one of a
    /// larger layer. The stronger one counts even if it has to go itself: otherwise, a tree
    /// could depend on others far away.
    fn thin_out(&mut self, layer: usize) {
        let stays = |tree: &Seedling| {
            let mut stays = true;
            self.near(layer, tree.at, STEPS * 2, |other, away| {
                let is_stronger = (other.strength, other.at) > (tree.strength, tree.at);
                stays &= !is_stronger || away >= tree.room.max(apart(tree, other));
            });
            for larger in 0..layer {
                self.near(larger, tree.at, STEPS * 2, |other, away| {
                    stays &= away >= tree.room.max(apart(tree, other));
                });
            }
            stays
        };
        let stay: Vec<_> = (self.layers[layer].iter())
            .map(|tree| tree.as_ref().is_some_and(stays))
            .collect();
        for (tree, stays) in self.layers[layer].iter_mut().zip(stay) {
            if !stays {
                *tree = None;
            }
        }
    }

    /// The trees in a patch.
    fn patch(&self, patch: [i32; 2]) -> impl Iterator<Item = &Seedling> {
        let first = [0, 1].map(|axis| patch[axis] * PATCH_SQUARES - self.first[axis]);
        let squares = (0..PATCH_SQUARES * PATCH_SQUARES).map(move |index| {
            let [x, z] = [index % PATCH_SQUARES, index / PATCH_SQUARES];
            ((first[1] + z) * self.size[0] + first[0] + x) as usize
        });
        let layers = self.layers.iter().filter(|layer| !layer.is_empty());
        layers.flat_map(move |layer| squares.clone().filter_map(|square| layer[square].as_ref()))
    }

    /// Where the light comes from that other trees leave, along x and z, and how
    /// much they take. One of the same height that touches the trunk takes `ALL`.
    fn shade(&self, tree: &Seedling) -> ([i32; 2], i32) {
        let own = tree.tall.max(1);
        let (mut light, mut sum) = ([0; 2], 0);
        // Small trees take nothing, and what stands below the canopy nothing from that.
        for layer in [BIG, MIDDLE] {
            self.near(layer, tree.at, SHADE, |other, far| {
                // The first is the tree itself.
                if far == 0 || other.is_dead || tree.is_canopy && !other.is_canopy {
                    return;
                }
                // Much smaller ones take nothing.
                let taller = other.tall * ALL / own - ALL / 2;
                let takes = (taller * 2).clamp(0, ALL * 3 / 2) * (SHADE - far) / SHADE;
                sum += takes;
                for axis in [0, 1] {
                    light[axis] += (tree.at[axis] - other.at[axis]) * takes / far;
                }
            });
        }
        (light, sum)
    }

    /// Gives a tree the shape that wind and light have left it.
    fn tree(&self, map: &HeightMap, seedling: &Seedling) -> Tree {
        let mut shape = i32::from(seedling.shape);
        let species = usize::from(seedling.species);
        let at = seedling.at.map(|at| at as f32 / 16.0);
        let mut size = i32::from(seedling.size);
        let is_stump = (species, shape) == (0, STUMP);
        let shade = (!is_stump).then(|| self.shade(seedling));
        if let Some((_, shade)) = shade
            && species == 0
            && CANOPY_FIRS.contains(&shape)
        {
            let other = match (shade >= CROWDED, shape == SHORT_CROWN) {
                (true, false) => SHORT_CROWN,
                (false, true) => SHORT_CROWN + 1,
                _ => shape,
            };
            // As tall as before.
            let [from, to] = [shape, other].map(|shape| HEIGHTS[0][shape as usize]);
            size = size * from / to;
            shape = other;
        }
        let models: i32 = NEEDS[..species].iter().map(|needs| needs.all_shapes).sum();
        let (turn, slope) = stand_on_slope(map, at, seedling.turn);
        let mut tree = Tree {
            at,
            ground: height_at(map, seedling.at),
            turn,
            // 128 is the size of the model: see `Tree::size`.
            size: (size - 128).clamp(0, 255) as u8,
            tint: seedling.tint,
            model: (models + shape) as u8,
            pull: [0; 2],
            foot: Foot { slope, belly: 0 },
        };
        // A stump has nothing left to lean.
        if let Some((light, _)) = shade {
            tree.foot.belly = belly(&tree);
            tree.pull = pull(map, &tree, light.map(|part| part.clamp(-ALL * 4, ALL * 4)));
        }
        tree
    }
}

/// By how much the noise of clumps changes the number of trees of every layer.
const CLUMPED: [i32; LAYERS] = [0, 4, 7];
/// At least how far two trunks are apart, with their roots, in sixteenths of a metre.
fn apart(a: &Seedling, b: &Seedling) -> i32 {
    // Half as much again as both radii, and a hand's breadth.
    (a.radius + b.radius) * 24 / 100 + 3
}

fn height_at(map: &HeightMap, at: [i32; 2]) -> f32 {
    let [x, z] = at.map(|at| at.div_euclid(16));
    let [past_x, past_z] = at.map(|at| at.rem_euclid(16) as f32 / 16.0);
    let place = WorldPosition::from_metres(x, 0.0, z);
    map.height_at(&place.translated([past_x, 0.0, past_z]))
}

/// The site of one patch.
fn site(luck: &Luck, map: &HeightMap, ground: &GroundMaps, [x, z]: [i32; 2]) -> Site {
    let side = ground.side() as i32;
    if !(0..side).contains(&x) || !(0..side).contains(&z) {
        return Site::default();
    }
    let middle = [x, z].map(|at| at * PATCH + PATCH / 2);
    let height = map.height_at(&WorldPosition::from_metres(middle[0], 0.0, middle[1]));
    let patch = &ground.patches()[(z * side + x) as usize];
    luck.site(patch, height as i32, middle)
}

/// All trees in some patches, without knowing the rest of the world.
fn piece(map: &HeightMap, ground: &GroundMaps, first: [i32; 2], size: [i32; 2]) -> Piece {
    let luck = Luck::new();
    let from = first.map(|at| at - AROUND);
    let around = size.map(|size| size + AROUND * 2);
    let sites: Vec<_> = (0..around[0] * around[1])
        .map(|index| {
            let patch = [from[0] + index % around[0], from[1] + index / around[0]];
            site(&luck, map, ground, patch)
        })
        .collect();
    let sites = Sites {
        first: from,
        size: around,
        sites: &sites,
    };
    Piece::new(&luck, &sites, first, size, false)
}

/// How much trunk each species is meant to have in every patch of the world, compared to the
/// others there. For a map: which trees really stand somewhere is a matter of luck, too.
pub fn expected(map: &HeightMap, ground: &GroundMaps, pool: &Pool) -> Vec<[f32; KINDS]> {
    let luck = Luck::new();
    let side = ground.side();
    let mut all = vec![[0.0; KINDS]; side * side];
    pool.for_each_chunk(&mut all, side, |z, row| {
        for (x, mix) in row.iter_mut().enumerate() {
            let site = site(&luck, map, ground, [x as i32, z as i32]);
            let stand = Stand::at(site.history());
            for (layer, groups) in stand.layers.iter().enumerate() {
                let weights: [i32; KINDS] = std::array::from_fn(|number| {
                    let is_too_large = number == VINE_MAPLE && layer != SMALL;
                    let group = groups[usize::from(NEEDS[number].bears_shade)];
                    i32::from(site.likely[number]) * if is_too_large { 0 } else { group.count }
                });
                let sum = weights.iter().sum::<i32>().max(1) as f32;
                let count = groups.iter().map(|group| group.count).sum::<i32>() as f32;
                for (number, weight) in weights.into_iter().enumerate() {
                    let thick = groups[usize::from(NEEDS[number].bears_shade)].thick[0];
                    mix[number] += weight as f32 / sum * count * (thick * thick) as f32;
                }
            }
        }
    });
    all
}

/// The patches of a piece in an order in which all that follow each other are close: every
/// quarter of a square, and of its quarters. The renderer looks at 64 trees at once.
fn in_quarters() -> impl Iterator<Item = [i32; 2]> {
    const { assert!(PIECE == 16) };
    (0..PIECE * PIECE).map(|index| {
        let every_other = |bits: i32| (0..4).map(|bit| (bits >> (bit * 2) & 1) << bit).sum();
        [every_other(index), every_other(index >> 1)]
    })
}

/// Plants the canopy of the whole world. Always the same, whatever the number of threads.
pub fn grow(map: &HeightMap, ground: &GroundMaps, pool: &Pool) -> Vec<Tree> {
    let luck = Luck::new();
    let side = ground.side() as i32;
    let mut sites = vec![Site::default(); (side * side) as usize];
    pool.for_each_chunk(&mut sites, side as usize, |z, sites| {
        for (x, all) in sites.iter_mut().enumerate() {
            *all = site(&luck, map, ground, [x as i32, z as i32]);
        }
    });
    let sites = Sites {
        first: [0; 2],
        size: [side; 2],
        sites: &sites,
    };
    let pieces = side.div_euclid(PIECE);
    let mut all: Vec<Vec<Tree>> = vec![Vec::new(); (pieces * pieces) as usize];
    pool.for_each_chunk(&mut all, 1, |number, trees| {
        let number = number as i32;
        let first = [number % pieces, number / pieces].map(|at| at * PIECE);
        let piece = Piece::new(&luck, &sites, first, [PIECE; 2], true);
        for patch in in_quarters() {
            let patch = [0, 1].map(|axis| first[axis] + patch[axis]);
            let canopy = piece.patch(patch).filter(|tree| tree.is_canopy);
            trees[0].extend(canopy.map(|tree| piece.tree(map, tree)));
        }
    });
    all.concat()
}

/// The trees below the canopy, up to `reach` metres around a place.
pub fn undergrowth(
    map: &HeightMap,
    ground: &GroundMaps,
    around: [i32; 2],
    reach: i32,
    pool: &Pool,
) -> Vec<Tree> {
    let side = PIECE * PATCH;
    let [first, last] = [-reach, reach].map(|far| around.map(|at| (at + far).div_euclid(side)));
    let wide = last[0] - first[0] + 1;
    let count = wide * (last[1] - first[1] + 1);
    let mut all: Vec<Vec<Tree>> = vec![Vec::new(); count as usize];
    pool.for_each_chunk(&mut all, 1, |number, trees| {
        let number = number as i32;
        let corner = [first[0] + number % wide, first[1] + number / wide].map(|at| at * PIECE);
        let is_near = |patch: &[i32; 2]| {
            let away = [0, 1].map(|axis| patch[axis] * PATCH + PATCH / 2 - around[axis]);
            far(away) < reach
        };
        let patches = in_quarters().map(|patch| [0, 1].map(|axis| corner[axis] + patch[axis]));
        let patches: Vec<_> = patches.filter(is_near).collect();
        if patches.is_empty() {
            return;
        }
        let piece = piece(map, ground, corner, [PIECE; 2]);
        for patch in patches {
            let below = piece.patch(patch).filter(|tree| !tree.is_canopy);
            trees[0].extend(below.map(|tree| piece.tree(map, tree)));
        }
    });
    all.concat()
}

/// All trunks in a square area, of the canopy and below it: at the same places as in [`grow`]
/// and [`undergrowth`]. `from` and `to` are its corners in metres.
pub fn trunks(map: &HeightMap, ground: &GroundMaps, from: [i32; 2], to: [i32; 2]) -> Vec<Trunk> {
    let all = ground.side() as i32 * PATCH;
    let [first, last] = [from, to].map(|corner| corner.map(|at| at.clamp(0, all - 1) / PATCH));
    let size = [0, 1].map(|axis| last[axis] - first[axis] + 1);
    let piece = piece(map, ground, first, size);
    let patches = (0..size[0] * size[1]).map(|index| [index % size[0], index / size[0]]);
    patches
        .flat_map(|patch| piece.patch([0, 1].map(|axis| first[axis] + patch[axis])))
        .map(|tree| Trunk {
            at: tree.at,
            radius: tree.radius,
            skirt: (SKIRTS[usize::from(tree.species)].get(usize::from(tree.shape)))
                .map_or(0, |skirt| skirt * i32::from(tree.size) / ALL),
            species: tree.grew_as,
            is_dead: tree.is_dead,
        })
        .collect()
}

/// The same number for the same forest. For the log and tests.
pub fn hash(trees: &[Tree]) -> u64 {
    let bytes = trees.iter().flat_map(|tree| {
        let [x, z] = tree.at.map(f32::to_le_bytes);
        let look = [tree.turn, tree.size, tree.tint, tree.model];
        let numbers = [x, z, tree.ground.to_le_bytes(), look];
        let pull = tree.pull.map(|part| part as u8);
        numbers.into_iter().flatten().chain(pull)
    });
    bytes.fold(0xCBF2_9CE4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3)
    })
}

#[cfg(test)]
mod tests {
    use std::sync::OnceLock;

    use super::*;
    use crate::{trees::SPECIES, world};

    /// Made once, because it takes a while.
    fn world() -> &'static (HeightMap, GroundMaps, Vec<Tree>) {
        static WORLD: OnceLock<(HeightMap, GroundMaps, Vec<Tree>)> = OnceLock::new();
        WORLD.get_or_init(|| {
            let pool = jobs::background();
            let map = world::make(pool);
            let ground = ground::make(&map, pool);
            let trees = grow(&map, &ground, pool);
            (map, ground, trees)
        })
    }

    /// Every eighth piece of the world, with all of its trees.
    fn pieces() -> &'static Vec<([i32; 2], Piece)> {
        static PIECES: OnceLock<Vec<([i32; 2], Piece)>> = OnceLock::new();
        PIECES.get_or_init(|| {
            let (map, ground, _) = world();
            let side = ground.side() as i32 / PIECE;
            let chosen = (0..side * side).filter(|number| number % 8 == 3);
            let first = chosen.map(|number| [number % side, number / side].map(|at| at * PIECE));
            let mut all: Vec<_> = first.map(|first| (first, None)).collect();
            jobs::background().for_each_chunk(&mut all, 1, |_, all| {
                all[0].1 = Some(piece(map, ground, all[0].0, [PIECE; 2]));
            });
            (all.into_iter())
                .filter_map(|(first, piece)| Some((first, piece?)))
                .collect()
        })
    }

    /// Every patch of the `pieces`, and all of its trees.
    fn plots() -> impl Iterator<Item = (Site, Vec<Seedling>)> {
        let (map, ground, _) = world();
        pieces().iter().flat_map(move |(first, piece)| {
            let luck = Luck::new();
            in_quarters().map(move |patch| {
                let patch = [0, 1].map(|axis| first[axis] + patch[axis]);
                let site = site(&luck, map, ground, patch);
                (site, piece.patch(patch).copied().collect())
            })
        })
    }

    fn species(tree: &Tree) -> usize {
        species_and_shape(tree).0
    }

    #[test]
    fn trunks_are_where_trees_stand() {
        let (map, ground, trees) = world();
        let [from, to] = [[6400, 8000], [6799, 8399]];
        let mut trunks: Vec<_> = trunks(map, ground, from, to)
            .iter()
            .map(|trunk| trunk.at)
            .collect();
        let is_inside = |at: &[i32; 2]| {
            [0, 1]
                .into_iter()
                .all(|axis| (from[axis] * 16..(to[axis] + 1) * 16).contains(&at[axis]))
        };
        let below = undergrowth(map, ground, [6600, 8200], 400, jobs::background());
        let trees = trees.iter().chain(&below);
        let places = trees.map(|tree| tree.at.map(|at| (at * 16.0) as i32));
        let mut expected: Vec<_> = places.filter(is_inside).collect();
        trunks.sort();
        expected.sort();
        assert!(expected.len() > 1500, "{}", expected.len());
        assert_eq!(trunks, expected);
    }

    /// So that litter can come from the right trees, and logs follow the same fires.
    #[test]
    fn trunks_know_their_species_and_patches_their_history() {
        let (map, ground, trees) = world();
        let (from, to) = ([6400, 8000], [6799, 8399]);
        let trunks = trunks(map, ground, from, to);
        let mut alive = std::collections::HashMap::new();
        for trunk in &trunks {
            alive.insert(trunk.at, (trunk.species, trunk.is_dead));
        }
        let mut dead = 0;
        for tree in trees {
            if let Some((kind, is_dead)) = alive.get(&tree.at.map(|at| (at * 16.0) as i32)) {
                dead += usize::from(*is_dead);
                assert!(*is_dead || usize::from(*kind) == species(tree));
            }
        }
        assert!(
            dead > 20
                && trunks
                    .iter()
                    .any(|trunk| trunk.is_dead && trunk.species != 0)
        );
        let (luck, fires) = (Luck::new(), Fires::new());
        for index in 0..900 {
            let patch = [index % 30, index / 30].map(|at| at * 31 + 5);
            let site = site(&luck, map, ground, patch);
            let is_water = site.filled == 0 && site.years == 0;
            assert!(is_water || site.history() == fires.at(ground, patch));
        }
    }

    #[test]
    fn low_branches_reach_as_far_as_in_their_models() {
        for (species, skirts) in SKIRTS.iter().enumerate().take(6) {
            let models = render::Species::read(crate::trees::SPECIES[species].1);
            let models = models.expect("it is part of the game");
            for (shape, model) in models.shapes.iter().enumerate() {
                let corners = model.meshes[0].vertices.iter();
                let mut out: Vec<_> = corners
                    .filter(|corner| corner.position[1] < 1.2)
                    .map(|corner| corner.position[0].hypot(corner.position[2]) * 100.0)
                    .collect();
                out.sort_by(f32::total_cmp);
                let reach = out[out.len() * 9 / 10] as i32;
                match skirts.get(shape) {
                    Some(skirt) => assert!((skirt - reach).abs() < 5, "{species} {shape}: {reach}"),
                    // At most the foot of the trunk, or a few dead branches.
                    None => assert!(
                        reach < TRUNKS[species][shape] * 4,
                        "{species} {shape}: {reach}"
                    ),
                }
            }
        }
    }

    #[test]
    fn trunks_are_as_thick_as_their_models() {
        for (species, radii) in TRUNKS.iter().enumerate() {
            let file = crate::trees::SPECIES[species].1;
            let models = render::Species::read(file).expect("it is part of the game");
            assert_eq!(models.shapes.len(), radii.len());
            for (shape, (model, radius)) in models.shapes.iter().zip(*radii).enumerate() {
                // Others have branches down there, and nothing depends on them.
                if *radius < 25 {
                    continue;
                }
                let corners = model.meshes[0].vertices.iter();
                let mut out: Vec<_> = corners
                    .filter(|corner| (0.9..2.2).contains(&corner.position[1]))
                    .map(|corner| corner.position[0].hypot(corner.position[2]) * 100.0)
                    .collect();
                out.sort_by(f32::total_cmp);
                // Buttresses reach further out.
                let [thin, wide] = [out[out.len() / 10], out[out.len() * 3 / 4]];
                let is_between = (thin * 0.7..wide * 1.1).contains(&(*radius as f32));
                assert!(is_between, "{species} {shape}: {thin} {radius} {wide}");
            }
        }
    }

    /// All trees of the `pieces`.
    fn sample() -> &'static Vec<Tree> {
        static SAMPLE: OnceLock<Vec<Tree>> = OnceLock::new();
        SAMPLE.get_or_init(|| {
            let (map, ..) = world();
            let trees = pieces().iter().flat_map(|(first, piece)| {
                in_quarters().flat_map(move |patch| {
                    let trees = piece.patch([0, 1].map(|axis| first[axis] + patch[axis]));
                    trees.map(move |tree| piece.tree(map, tree))
                })
            });
            trees.collect()
        })
    }

    /// The share of each species among trees that fit.
    fn shares(fits: impl Fn(&Tree, &Patch) -> bool) -> [f32; NEEDS.len()] {
        let (_, ground, _) = world();
        let trees = sample();
        let mut counts = [0u32; NEEDS.len()];
        for tree in trees {
            let place = WorldPosition::from_metres(tree.at[0] as i32, 0.0, tree.at[1] as i32);
            if fits(tree, &ground.at(&place)) {
                counts[species(tree)] += 1;
            }
        }
        let all = counts.iter().sum::<u32>() as f32;
        counts.map(|count| count as f32 / all)
    }

    #[test]
    fn needs_match_the_species() {
        for ((needs, heights), (name, file)) in NEEDS.iter().zip(HEIGHTS).zip(SPECIES) {
            assert_eq!(needs.name, name);
            let shapes = render::Species::read(file).unwrap().shapes;
            assert_eq!(needs.all_shapes as usize, shapes.len(), "{name}");
            let tall = shapes
                .iter()
                .map(|shape| (shape.height * 10.0).round() as i32);
            let tall: Vec<_> = tall.collect();
            assert_eq!(tall.len(), heights.len(), "{name}");
            for (real, written) in tall.iter().zip(heights) {
                assert!((real - written).abs() <= 3 + real / 50, "{name}: {tall:?}");
            }
            let growing = &shapes[..needs.shapes as usize];
            assert!(growing.is_sorted_by(|a, b| a.height < b.height), "{name}");
        }
    }

    #[test]
    fn the_same_forest_every_time() {
        let (map, ground, trees) = world();
        let one_thread = Pool::new("one", 1);
        assert_eq!(&grow(map, ground, &one_thread), trees);
        println!("{} trees, {:#X}", trees.len(), hash(trees));
        assert_eq!(hash(trees), EXPECTED_HASH, "the reference PC");
        let below = |pool| undergrowth(map, ground, [7000, 8400], 300, pool);
        let trees = below(jobs::background());
        assert_eq!(below(&one_thread), trees);
        println!("{} below, {:#X}", trees.len(), hash(&trees));
        assert_eq!(hash(&trees), EXPECTED_UNDERGROWTH_HASH, "the reference PC");
        // The same from everywhere, but in another order.
        let place = |tree: &Tree| tree.at.map(f32::to_bits);
        let near = |mut trees: Vec<Tree>| {
            trees.retain(|tree| (tree.at[0] - 7050.0).hypot(tree.at[1] - 8400.0) < 200.0);
            trees.sort_by_key(place);
            trees
        };
        let there = undergrowth(map, ground, [7100, 8400], 300, &one_thread);
        assert!(near(trees) == near(there));
    }

    #[test]
    fn trunks_without_buttresses_have_bellies_on_slopes() {
        let (map, _, trees) = world();
        let mut bellies = 0;
        for tree in trees.iter().step_by(97) {
            let (species, shape) = species_and_shape(tree);
            let radius = TRUNKS[species][shape as usize];
            let expected = species < CONIFERS && radius < 37;
            assert_eq!(tree.foot.belly > 0, expected, "{tree:?}");
            bellies += usize::from(expected && tree.foot.slope > 5);
            let (_, slope) = stand_on_slope(map, tree.at, tree.turn);
            assert_eq!(slope, tree.foot.slope);
        }
        assert!(bellies > trees.len() / 97 / 10, "{bellies}");
    }

    #[test]
    fn strong_roots_are_uphill() {
        for step in 0..360 {
            let (sin, cos) = (step as f32).to_radians().sin_cos();
            let turn = steps_towards([cos, sin].map(|part| (part * 1000.0) as i32));
            // As `turned` in the shaders does with the x axis.
            let (down, along) = (turn as f32 / 256.0 * std::f32::consts::TAU).sin_cos();
            assert!(along * cos - down * sin > 0.995, "{step}: {turn}");
        }
        let (map, _, trees) = world();
        let turns = |luck| {
            trees
                .iter()
                .map(move |tree| turn_on_slope(map, tree.at, luck))
        };
        let level = turns(0)
            .zip(turns(128))
            .step_by(97)
            .filter(|(a, b)| a.abs_diff(*b) == 128);
        let all = trees.len() / 97;
        let level = level.count();
        println!("{level} of {all} stand on level ground");
        assert!(level > all / 100 && level < all / 2);
    }

    /// What foresters would write down about some patches.
    #[derive(Debug, Default)]
    struct Survey {
        hectares: f32,
        /// How thick living trees are, in centimetres: those that need light, and those
        /// that bear shade.
        alive: [Vec<f32>; 2],
        dead: [f32; 3],
        most: usize,
    }

    impl Survey {
        fn of(fits: impl Fn(&Site) -> bool) -> Self {
            let mut survey = Self::default();
            for (_, trees) in plots().filter(|(site, _)| fits(site)) {
                survey.hectares += 0.0256;
                survey.most = survey.most.max(trees.len());
                for tree in &trees {
                    let species = usize::from(tree.species);
                    if !tree.is_dead {
                        let group = usize::from(NEEDS[species].bears_shade);
                        survey.alive[group].push(tree.radius as f32 * 2.0);
                    } else {
                        let kind = match i32::from(tree.shape) {
                            DEAD_FIR => 0,
                            STUMP => 1,
                            _ => 2,
                        };
                        survey.dead[kind] += 1.0;
                    }
                }
            }
            survey
        }

        /// Living trees per hectare from this many centimetres on.
        fn count(&self, group: usize, from: f32) -> f32 {
            let trees = self.alive[group].iter().filter(|thick| **thick >= from);
            trees.count() as f32 / self.hectares
        }

        fn all(&self) -> f32 {
            self.count(0, 0.0) + self.count(1, 0.0)
        }

        /// The average, and how much two of three are off.
        fn thick(&self, groups: std::ops::RangeInclusive<usize>, from: f32) -> [f32; 2] {
            let all = || {
                self.alive[groups.clone()]
                    .iter()
                    .flatten()
                    .filter(|thick| **thick >= from)
            };
            let count = all().count() as f32;
            let average = all().sum::<f32>() / count;
            let off = all().map(|thick| (thick - average).powi(2)).sum::<f32>() / count;
            [average, off.sqrt()]
        }

        fn show(&self, name: &str) {
            println!(
                "{name}: {:.0} ha, from 5 cm {:.0} + {:.0}, from 15 cm {:.0} + {:.0}, large {:.0} + {:.0}, \
                 all {:.0?}, light {:.0?}, shade {:.0?}, dead {:.0?}",
                self.hectares,
                self.count(0, 0.0),
                self.count(1, 0.0),
                self.count(0, 15.0),
                self.count(1, 15.0),
                self.count(0, 100.0),
                self.count(1, 80.0),
                self.thick(0..=1, 0.0),
                self.thick(0..=0, 15.0),
                self.thick(1..=1, 15.0),
                self.dead.map(|dead| dead / self.hectares),
            );
        }
    }

    /// Whether the ground is as good as where forests were measured.
    fn is_ordinary(site: &Site) -> bool {
        site.filled >= 230 && (235..=275).contains(&site.size)
    }

    #[test]
    fn there_are_as_many_trees_as_in_real_forests() {
        let years = |from: i16, to: i16| {
            move |site: &Site| is_ordinary(site) && (from..to).contains(&site.years)
        };
        let show = |name: &str, survey: Survey| {
            survey.show(name);
            survey
        };
        // Spies and Franklin 1991, 196 forests: the limits are those between which the real
        // average lies with 95% certainty.
        let young = show("young", Survey::of(years(40, 80)));
        assert!((758.0..1154.0).contains(&young.all()));
        assert!((19.0..25.0).contains(&young.thick(0..=1, 0.0)[0]));
        assert!((333.0..719.0).contains(&young.count(0, 0.0)));
        assert!((165.0..416.0).contains(&young.count(1, 0.0)));
        let mature = show("mature", Survey::of(years(80, 195)));
        assert!((373.0..548.0).contains(&mature.all()));
        assert!((30.0..39.0).contains(&mature.thick(0..=1, 0.0)[0]));
        assert!((171.0..346.0).contains(&mature.count(0, 0.0)));
        let old = show("old", Survey::of(years(195, 1000)));
        assert!((394.0..511.0).contains(&old.all()));

        // Tepley and others 2013, 124 forests in the central western Cascades of Oregon, where
        // old trees are larger than on average. From 15 cm on. The limits are two standard
        // errors around their averages.
        let is_close = |found: f32, [average, off]: [f32; 2]| {
            assert!((found - average).abs() < off, "{found}, not {average}");
        };
        let calm = Survey::of(|site| years(400, 1000)(site) && site.burned == 0);
        let calm = show("never burned", calm);
        is_close(calm.count(0, 15.0), [62.0, 16.0]);
        is_close(calm.count(0, 100.0), [52.0, 13.0]);
        is_close(calm.count(1, 15.0), [212.0, 29.0]);
        is_close(calm.count(1, 80.0), [39.0, 10.0]);
        is_close(calm.thick(0..=0, 15.0)[0], [133.0, 14.0]);
        is_close(calm.thick(1..=1, 15.0)[0], [50.0, 5.0]);
        let burned = Survey::of(|site| years(400, 1000)(site) && site.burned == 256);
        let burned = show("partly burned", burned);
        is_close(burned.count(0, 15.0), [152.0, 33.0]);
        is_close(burned.count(0, 100.0), [44.0, 9.0]);
        is_close(burned.count(1, 15.0), [230.0, 39.0]);

        // Everywhere, in half of the squares of 8 x 8 m are 0 to 2 trees, and in some many.
        println!("at most {} trees on 16 x 16 m", old.most);
    }

    /// Tepley and others 2013: old firs in 84% of their forests. Others say that a great fire
    /// comes every 300 to 650 years, which would leave 55 to 75% without one for 195 years.
    #[test]
    fn most_of_the_forest_is_old() {
        let plots: Vec<_> = (plots().map(|(site, _)| site))
            .filter(|site| site.filled > 0)
            .collect();
        let share = |fits: fn(&&Site) -> bool| {
            plots.iter().filter(fits).count() as f32 / plots.len() as f32
        };
        let young = share(|site| site.years < 80);
        let mature = share(|site| (80..195).contains(&site.years));
        let burned = share(|site| site.years >= 300 && site.burned > 128);
        println!("share of young forest {young:.2}, mature {mature:.2}, partly burned {burned:.2}");
        assert!((0.03..0.12).contains(&young) && (0.08..0.2).contains(&mature));
        assert!((0.2..0.4).contains(&burned));
    }

    /// How many more pairs of trees are up to this many metres apart than if they stood
    /// anywhere, in old stands. Pairs that are 20 to 28 m apart say how many that would be.
    fn pairs(a: fn(&Seedling) -> bool, b: fn(&Seedling) -> bool, up_to: f32) -> f32 {
        let luck = Luck::new();
        let (map, ground, _) = world();
        let (mut close, mut all) = (0.0, 0.0);
        for (first, piece) in pieces().iter().step_by(4) {
            // Only from trees that have such a stand on all sides.
            let fits = |[x, z]: [i32; 2]| {
                (0..25).all(|index| {
                    let patch = [x + index % 5 - 2, z + index / 5 - 2];
                    let inside = [0, 1].map(|axis| patch[axis] - first[axis]);
                    let site = site(&luck, map, ground, patch);
                    inside.iter().all(|at| (0..PIECE).contains(at))
                        && site.years > 300
                        && site.burned == 0
                        && site.filled > 200
                })
            };
            let patches = in_quarters().map(|patch| [0, 1].map(|axis| first[axis] + patch[axis]));
            for one in (patches.filter(|patch| fits(*patch))).flat_map(|patch| piece.patch(patch)) {
                if one.is_dead || !a(one) {
                    continue;
                }
                for layer in 0..LAYERS {
                    piece.near(layer, one.at, 28 * 16, |other, away| {
                        if !other.is_dead && b(other) && away > 0 {
                            let away = away as f32 / 16.0;
                            close += f32::from(away < up_to);
                            all += f32::from(away >= 20.0);
                        }
                    });
                }
            }
        }
        close / all * (28.0f32.powi(2) - 20.0f32.powi(2)) / up_to.powi(2)
    }

    #[test]
    fn big_trees_stand_apart_and_small_ones_in_clumps() {
        // North and others 2004: trees over 76 cm are spaced regularly up to 15 m, and all
        // together stand in clumps.
        let big = |tree: &Seedling| tree.radius > 38;
        let small = |tree: &Seedling| tree.radius < 8;
        let [near, middle, further] = [3.0, 8.0, 15.0].map(|up_to| pairs(big, big, up_to));
        println!(
            "big trees apart: {near:.2} of the pairs up to 3 m, {middle:.2} up to 8 m, \
             {further:.2} up to 15 m"
        );
        assert!(near < 0.4 && middle < 0.9 && (0.7..1.0).contains(&further));
        let [near, further] = [5.0, 15.0].map(|up_to| pairs(small, small, up_to));
        println!("small trees apart: {near:.2} of the pairs up to 5 m, {further:.2} up to 15 m");
        assert!(near > 1.25 && further > 1.0);
        let mixed = pairs(big, small, 5.0);
        println!("small trees apart from big ones: {mixed:.2} of the pairs up to 5 m");
        assert!((0.3..0.8).contains(&mixed));
        let all = pairs(|_| true, |_| true, 10.0);
        println!("all trees apart: {all:.2} of the pairs up to 10 m");
        assert!(all > 1.0);
    }

    #[test]
    fn it_is_dense_but_leaves_water_alone() {
        let (_, ground, canopy) = world();
        assert!(canopy.len() <= render::MAX_TREES);
        // Per hectare.
        let density = |trees: usize, side: f32| trees as f32 / (side * 0.16).powi(2);
        let canopy = density(canopy.len(), ground.side() as f32);
        let side = (pieces().len() as f32 * (PIECE * PIECE) as f32).sqrt();
        let alive = pieces().iter().flat_map(|(first, piece)| {
            let patches = in_quarters().map(|patch| [0, 1].map(|axis| first[axis] + patch[axis]));
            patches.flat_map(|patch| piece.patch(patch))
        });
        let all = density(alive.filter(|tree| !tree.is_dead).count(), side);
        println!("{all:.0} living trees per hectare, {canopy:.0} in the canopy");
        // Spies and Franklin 1991: 394 to 548 in mature and old stands. Some of our ground is
        // worse than theirs.
        assert!((370.0..548.0).contains(&all) && canopy < all / 2.0);
        assert!(shares(|_, patch| patch.wetness == OPEN_WATER)[0].is_nan());
    }

    #[test]
    fn species_grow_where_they_belong() {
        let show = |name: &str, shares: [f32; NEEDS.len()]| {
            println!(
                "{name}: {}",
                shares.map(|share| format!("{share:.2}")).join(" ")
            );
            shares
        };
        let all = show("all", shares(|_, _| true));
        assert!(
            all.iter().all(|share| *share > 0.01),
            "every species: {all:?}"
        );
        let low = show("low", shares(|tree, _| tree.ground < 850.0));
        let high = show("high", shares(|tree, _| tree.ground > 1150.0));
        let ridges = show("ridges", shares(|tree, _| tree.ground > 1500.0));
        // Douglas-fir and hemlock below, silver fir above, mountain hemlock on
        // top.
        assert!(low[0] + low[1] > 0.5 && low[2] < 0.01 && low[5] == 0.0);
        assert!(high[2] > 0.3 && high[1] < 0.05 && high[3] < 0.05);
        assert!(ridges[5] > 0.4);
        let below = |tree: &Tree| tree.ground < 900.0;
        let wet = show(
            "wet",
            shares(|tree, patch| below(tree) && patch.wetness > 180),
        );
        let dry = show(
            "dry",
            shares(|tree, patch| below(tree) && patch.wetness < 80),
        );
        assert!(wet[3] > dry[3] * 3.0 && wet[6] > dry[6] * 3.0);
        assert!(dry[0] > wet[0] * 1.5);
    }

    /// Spies and Franklin 1991, dead trees per hectare. Over 50 cm thick: 25 in young stands,
    /// 14 in mature ones and 24 in old ones. Those that are over 5 m tall too: 5.6, 6.1 and
    /// 12. Of any thickness and 5 to 15 m tall: 80, 60 and 12.
    #[test]
    fn some_trees_are_dead() {
        let ages = [(40, 80), (80, 195), (195, 1000)];
        let measured = [[5.6, 19.4, 80.0], [6.1, 7.9, 60.0], [12.0, 12.0, 12.0]];
        // Two standard errors are 20 to 50% of these, and between ages everything is mixed.
        for ((from, to), measured) in ages.into_iter().zip(measured) {
            let survey = Survey::of(|site| is_ordinary(site) && (from..to).contains(&site.years));
            let dead = survey.dead.map(|dead| dead / survey.hectares);
            println!("dead trees {from} to {to} years: {dead:.1?} per hectare of {measured:?}");
            let sums = [dead, measured].map(|[tall, stumps, _]| tall + stumps);
            assert!((sums[0] / sums[1] - 1.0).abs() < 0.8 && dead[0] < 20.0);
            assert!((0.5..1.5).contains(&(dead[2] / measured[2])));
        }
    }

    #[test]
    fn wind_and_light_shape_the_trees() {
        let (map, _, trees) = world();
        let long = |tree: &Tree| {
            let [x, z] = tree.pull.map(f32::from);
            x.hypot(z)
        };
        assert!(trees.iter().all(|tree| long(tree) < 7.8));
        // How far trees are pulled along the wind, where it is strong and weak.
        let along = |strong: bool| {
            let (mut sum, mut count) = (0.0, 0.0);
            for tree in trees.iter().step_by(37) {
                let wind = exposure(map, tree.at.map(|at| at as i32));
                if (strong && wind > 200) || (!strong && wind < 40) {
                    sum += f32::from(tree.pull[0]) - f32::from(tree.pull[1]);
                    count += 1.0;
                }
            }
            sum / count / 2f32.sqrt()
        };
        let (ridges, valleys) = (along(true), along(false));
        let mean = trees.iter().map(long).sum::<f32>() / trees.len() as f32;
        println!("ridges {ridges:.2}, valleys {valleys:.2}, on average {mean:.2} long");
        assert!(ridges > 2.5 && valleys.abs() < 1.5);

        // A tree next to another one grows away from it.
        let trees = world_of_two(80);
        let [left, right] = trees.map(|(piece, tree)| piece.shade(&tree).0[0]);
        assert!(left < -100 && right == -left, "{left} {right}");
    }

    /// Two equal firs, this many sixteenths of a metre apart.
    fn world_of_two(apart: i32) -> [(Piece, Seedling); 2] {
        let fir = |x: i32| Seedling {
            at: [x, 160],
            radius: 50,
            tall: 500,
            strength: x as u32,
            room: 0,
            species: 0,
            grew_as: 0,
            shape: 4,
            size: 256,
            turn: 0,
            tint: 0,
            is_dead: false,
            is_canopy: true,
        };
        let pair = [fir(160), fir(160 + apart)];
        pair.map(|tree| {
            let mut layers: [Vec<_>; LAYERS] = std::array::from_fn(|_| vec![None; 64]);
            for tree in pair {
                let [x, z] = tree.at.map(|at| at / STEPS);
                layers[BIG][(z * 8 + x) as usize] = Some(tree);
            }
            let piece = Piece {
                first: [0; 2],
                size: [8; 2],
                layers,
            };
            (piece, tree)
        })
    }

    #[test]
    fn short_crowns_grow_in_crowds() {
        let (.., trees) = world();
        let count = |shape: i32| {
            let fits = trees.iter().filter(|tree| i32::from(tree.model) == shape);
            fits.count() as f32
        };
        let all: f32 = CANOPY_FIRS.map(count).sum();
        let share = count(SHORT_CROWN) / all;
        println!("{share:.2} of the canopy firs have a short crown");
        assert!((0.2..0.6).contains(&share));
    }

    #[test]
    fn trunks_never_touch() {
        let mut closest = f32::MAX;
        for (_, piece) in pieces() {
            // At the outermost squares, not every tree that has to go is gone.
            let inside = |at: i32, axis: usize| (4..piece.size[axis] - 4).contains(&at);
            for index in 0..piece.size[0] * piece.size[1] {
                let [x, z] = [index % piece.size[0], index / piece.size[0]];
                if !inside(x, 0) || !inside(z, 1) {
                    continue;
                }
                for layer in 0..LAYERS {
                    let Some(tree) = &piece.layers[layer][index as usize] else {
                        continue;
                    };
                    for other in 0..LAYERS {
                        piece.near(other, tree.at, STEPS * 2, |other, _| {
                            let away = [0, 1].map(|axis| (tree.at[axis] - other.at[axis]) as f32);
                            let away = away[0].hypot(away[1]) / 16.0;
                            if other.strength != tree.strength {
                                let both = (tree.radius + other.radius) as f32 / 100.0;
                                closest = closest.min(away / both);
                            }
                        });
                    }
                }
            }
        }
        println!("the closest trunks are {closest:.2} of both their radii apart");
        assert!(closest > 1.3);
    }
}
