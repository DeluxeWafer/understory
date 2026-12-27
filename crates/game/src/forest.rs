//! Decides which tree grows where, from the ground maps and the height.
//!
//! The world is divided into squares of 8 x 8 m, and each has room for one
//! tree. First the ground decides how likely each species is there, and how
//! likely it is that nothing grows. Then luck picks one, always the same.
//!
//! Where trees stand is part of the world, so all the maths uses whole numbers.
//! Which species likes what is general knowledge, not measured.

use ecs::WorldPosition;
use jobs::Pool;
use render::{Foot, Tree};
use sim::{GroundMaps, HeightMap, Hills, Noise, OPEN_WATER, PATCH, Patch, STEPS_PER_METRE};

use crate::{ground, random::Random};

/// The hash of the forest on the reference PC.
#[cfg(test)]
const EXPECTED_HASH: u64 = 0xDCFB_2F58_67CF_7BCD;

/// Room for one tree, in metres.
const SQUARE: i32 = 8;
/// Trees keep this far from the edge of their square, so that no two trunks
/// touch.
const MARGIN: i32 = 1;
/// The renderer leaves out this many squares at once, along x and z.
const BLOCK: i32 = 8;
/// Decides everything that is left to luck.
const SEED: u64 = 7;

/// The number that stands for "completely" in this file.
const ALL: i32 = 256;

/// What a species needs.
struct Needs {
    /// Its number in `trees::SPECIES`.
    #[cfg(test)]
    name: &'static str,
    /// How common it is where everything is right.
    common: i32,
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
    /// How many are small ones that wait in the shade of others, of `ALL`.
    waiting: i32,
    /// How many shapes it has, from the smallest to the tallest. Those are the
    /// first ones in its file.
    shapes: i32,
    /// How many shapes the file has in all.
    all_shapes: i32,
}

/// In the order of `trees::SPECIES`.
const NEEDS: [Needs; 8] = [
    Needs {
        #[cfg(test)]
        name: "Douglas-fir",
        common: 110,
        height: [-1, 0, 950, 1400],
        wetness: [-1, 0, 130, 230],
        sun: 160,
        age: [420, 200],
        loose: 256,
        waiting: 25,
        shapes: 7,
        all_shapes: 14,
    },
    Needs {
        #[cfg(test)]
        name: "Western hemlock",
        common: 100,
        height: [-1, 0, 950, 1250],
        wetness: [10, 60, 200, 250],
        sun: -110,
        age: [60, 300],
        loose: 200,
        waiting: 130,
        shapes: 5,
        all_shapes: 5,
    },
    Needs {
        #[cfg(test)]
        name: "Pacific silver fir",
        common: 125,
        height: [820, 1100, 1450, 1680],
        wetness: [0, 50, 200, 250],
        sun: -60,
        age: [90, 290],
        loose: 200,
        waiting: 130,
        shapes: 5,
        all_shapes: 5,
    },
    Needs {
        #[cfg(test)]
        name: "Western redcedar",
        common: 100,
        height: [-1, 0, 900, 1250],
        wetness: [70, 150, 245, 256],
        sun: -80,
        age: [70, 290],
        loose: 256,
        waiting: 90,
        shapes: 4,
        all_shapes: 4,
    },
    Needs {
        #[cfg(test)]
        name: "Noble fir",
        common: 42,
        height: [850, 1050, 1450, 1680],
        wetness: [-1, 20, 150, 220],
        sun: 120,
        age: [400, 170],
        loose: 256,
        waiting: 25,
        shapes: 3,
        all_shapes: 3,
    },
    Needs {
        #[cfg(test)]
        name: "Mountain hemlock",
        common: 130,
        height: [1180, 1480, 2000, 2400],
        wetness: [-1, 0, 220, 250],
        sun: -20,
        age: [130, 280],
        loose: 200,
        waiting: 90,
        shapes: 3,
        all_shapes: 3,
    },
    Needs {
        #[cfg(test)]
        name: "Red alder",
        common: 38,
        height: [-1, 0, 750, 1080],
        wetness: [100, 190, 250, 256],
        sun: 60,
        age: [900, 90],
        loose: 700,
        waiting: 20,
        shapes: 3,
        all_shapes: 3,
    },
    Needs {
        #[cfg(test)]
        name: "Vine maple",
        common: 13,
        height: [-1, 0, 1000, 1250],
        wetness: [-1, 30, 210, 250],
        sun: 100,
        age: [600, 190],
        loose: 500,
        waiting: 0,
        shapes: 2,
        all_shapes: 2,
    },
];

/// Of every 1000 Douglas-firs that aren't young: a dead one, one whose top has
/// just folded over, and two where that was long ago. The shape in the file, and
/// how many. The last three are Ales's estimate.
const SPECIAL_FIRS: [(i32, i32); 4] = [(7, 50), (8, 8), (9, 26), (10, 26)];

/// Of every 1000 conifers of any species: young ones that have died, for lack of
/// light in most cases, and stumps of old ones that broke. Without bark they all
/// look alike, so the shapes are those of Douglas-fir. A guess.
const DEAD_CONIFERS: [(i32, i32); 2] = [(11, 28), (12, 17)];
const STUMP: (i32, i32) = (13, 22);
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
    &[45, 70],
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
    &[4, 6],
];

/// Douglas-firs of the canopy, as shapes in their file. The one in the middle
/// has a short crown, because it grew up in a crowd.
const CANOPY_FIRS: std::ops::RangeInclusive<i32> = 2..=4;
const SHORT_CROWN: i32 = 3;
/// From how much shade on, see [`Around::shade`].
const CROWDED: i32 = 320;

/// Which way the wind blows most of the time, along x and z: from the southwest.
/// About 1 long, in parts of `ALL`.
const WIND: [i32; 2] = [181, -181];
/// How far upwind to look for hills that give shelter, in metres.
const UPWIND: [i32; 4] = [50, 120, 300, 700];
/// Trees closer than this take light from each other, in sixteenths of a metre.
const SHADE: i32 = 14 * 16;

/// How long ago a stand last burned down. Wide patches with ragged edges.
const FIRES: Hills = Hills {
    widest_log2: 11,
    strength: 512,
    roughness: 55,
    octaves: 5,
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

/// The noise that decides where trees stand.
struct Luck {
    fires: Noise,
    gaps: Noise,
    groups: [Noise; NEEDS.len()],
}

/// What trees find in one patch of ground.
#[derive(Clone, Copy, Debug, Default)]
struct Site {
    /// How likely each species is, compared to the others.
    likely: [i32; NEEDS.len()],
    /// How many of the squares have a tree, of `ALL`.
    filled: i32,
    /// Since the last fire: low is a young stand, `ALL` an ancient one.
    age: i32,
    /// How large trees get here. `ALL` is ordinary.
    size: i32,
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

impl Luck {
    fn new() -> Self {
        Self {
            fires: Noise::new(SEED, &FIRES),
            gaps: Noise::new(SEED + 1, &GAPS),
            groups: std::array::from_fn(|number| Noise::new(SEED + 2 + number as u64, &GROUPS)),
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
        // Most of the forest is old. Fires like dry, sunny slopes.
        let age = 225 + noise(&self.fires) * 5 / 4 + (wetness - 90) / 4 - sunny / 4;
        // With one tree per square, a stand of saplings would look like a meadow.
        // So even the youngest ones have grown up a little.
        let age = age.clamp(80, ALL);
        let loose = ground::is_loose(patch.rock);
        let mut likely = [0; NEEDS.len()];
        for ((likely, needs), groups) in likely.iter_mut().zip(&NEEDS).zip(&self.groups) {
            let factors = [
                suits(height, needs.height),
                suits(wetness, needs.wetness),
                (ALL + needs.sun * sunny / 128).clamp(0, ALL * 2),
                mix(needs.age[0], needs.age[1], (age - 80) * 3 / 2),
                if loose { needs.loose } else { ALL },
                (ALL + noise(groups) * 5 / 2).clamp(ALL / 8, ALL * 2),
            ];
            *likely = (factors.iter()).fold(needs.common * 64, |sum, factor| sum * factor / ALL);
        }
        // Bare rock, thin soil, swamps, frost hollows and high ridges have
        // fewer trees, and so has a forest where some have fallen.
        let stony = (ALL - i32::from(patch.rockiness)).max(8);
        let deep = (ALL / 2 + soil * 5).min(ALL);
        let dry = suits(wetness, [-1, 0, 215, 262]);
        let mild = suits(cold, [-1, 0, 130, 300]);
        let low = suits(height, [-1, 0, 1550, 2000]);
        let fallen = (ALL + (noise(&self.gaps) + 70).min(0) * 4).max(ALL / 6);
        let filled = [stony, deep, dry, mild, low, fallen];
        let filled = filled.iter().fold(252, |all, part| all * part / ALL);
        // Poor or thin soil and cold winds keep trees small.
        let size = 236 + (i32::from(patch.fertility) - 128) / 5 + (soil - 80).min(40) / 3;
        let size = size - (height - 1250).max(0) / 5;
        Site {
            likely,
            filled,
            age,
            size: size.clamp(150, 290),
        }
    }
}

/// A tree before wind and light have shaped it.
struct Seedling {
    /// Metres from the corner of its square.
    within: [f32; 2],
    turn: u8,
    tint: u8,
    species: usize,
    shape: i32,
    size: i32,
}

impl Site {
    /// The tree in a square, if there is one.
    fn plant(&self, square: [i32; 2]) -> Option<Seedling> {
        let number = i64::from(square[1]) * 65_536 + i64::from(square[0]);
        let mut random = Random((SEED << 48) ^ number as u64);
        // In steps of 1/16 m, which are exact.
        let within = [0, 1].map(|_| {
            let steps = random.below((SQUARE - MARGIN * 2) * 16);
            MARGIN as f32 + steps as f32 / 16.0
        });
        let turn = random.below(256) as u8;
        let tint = 70 + random.below(110) as u8;
        let (species, shape, size) = self.tree(&mut random)?;
        Some(Seedling {
            within,
            turn,
            tint,
            species,
            shape,
            size,
        })
    }

    /// The species, shape, and size of a tree, if there is one.
    fn tree(&self, random: &mut Random) -> Option<(usize, i32, i32)> {
        if random.below(ALL) >= self.filled {
            return None;
        }
        let mut left = random.below(self.likely.iter().sum::<i32>().max(1));
        let species = self.likely.iter().position(|likely| {
            left -= likely;
            left < 0
        })?;
        let needs = &NEEDS[species];
        let special = random.below(1000);
        // Trees of one stand are about as old as each other, but in an old one
        // others have come up since.
        let age = if random.below(ALL) < needs.waiting {
            random.below(self.age / 2 + 1)
        } else {
            self.age - random.below(self.age / 3 + 15)
        };
        let mut shape = (age.max(0) * needs.shapes / (ALL * 7 / 8)).min(needs.shapes - 1);
        if species == 0 && self.age > ALL / 2 {
            let mut before = 0;
            for (special_shape, share) in SPECIAL_FIRS {
                if (before..before + share).contains(&special) {
                    shape = special_shape;
                }
                before += share;
            }
        }
        let size = self.size * (ALL - 36 + random.below(72)) / ALL;
        if species < CONIFERS {
            // Counted from the other end than the special firs.
            let mut left = 999 - special;
            // A young stand thins itself out. It has few stumps yet.
            let young = self.age < ALL / 2;
            let dead =
                DEAD_CONIFERS.map(|(shape, share)| (shape, if young { share * 2 } else { share }));
            let stump = (STUMP.0, if young { STUMP.1 / 3 } else { STUMP.1 });
            for (shape, share) in dead.into_iter().chain([stump]) {
                if left < share {
                    return Some((0, shape, size));
                }
                left -= share;
            }
        }
        Some((species, shape, size))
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

/// The tree in one square, for its neighbours.
#[derive(Clone, Copy, Default)]
struct Neighbour {
    /// From the corner of the square, in sixteenths of a metre.
    within: [u8; 2],
    /// In tenths of a metre. 0 if there is no tree.
    tall: u16,
}

/// All trees by the square they stand in.
struct Around {
    side: i32,
    squares: Vec<Neighbour>,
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

/// A tree's place in sixteenths of a metre, which are exact.
fn sixteenths(tree: &Tree) -> [i32; 2] {
    tree.at.map(|at| (at * 16.0) as i32)
}

impl Around {
    fn new(trees: &[Tree], side: i32) -> Self {
        let mut squares = vec![Neighbour::default(); (side * side) as usize];
        for tree in trees {
            let at = sixteenths(tree);
            let [x, z] = at.map(|at| at / (SQUARE * 16));
            squares[(z * side + x) as usize] = Neighbour {
                within: at.map(|at| (at % (SQUARE * 16)) as u8),
                tall: tall(tree) as u16,
            };
        }
        Self { side, squares }
    }

    /// Where the light comes from that other trees leave, along x and z, and how
    /// much they take. One of the same height that touches the trunk takes `ALL`.
    fn shade(&self, tree: &Tree) -> ([i32; 2], i32) {
        let own = tall(tree).max(1);
        let at = sixteenths(tree);
        let square = at.map(|at| at / (SQUARE * 16));
        let (mut light, mut sum) = ([0; 2], 0);
        for z in (square[1] - 2).max(0)..(square[1] + 3).min(self.side) {
            for x in (square[0] - 2).max(0)..(square[0] + 3).min(self.side) {
                let other = self.squares[(z * self.side + x) as usize];
                let corner = [x, z].map(|at| at * SQUARE * 16);
                let away =
                    [0, 1].map(|axis| at[axis] - corner[axis] - i32::from(other.within[axis]));
                let far = (away[0] * away[0] + away[1] * away[1]).isqrt();
                // The first is the tree itself.
                if far == 0 || far >= SHADE {
                    continue;
                }
                // Much smaller ones take nothing.
                let taller = i32::from(other.tall) * ALL / own - ALL / 2;
                let takes = (taller * 2).clamp(0, ALL * 3 / 2) * (SHADE - far) / SHADE;
                sum += takes;
                for axis in [0, 1] {
                    light[axis] += away[axis] * takes / far;
                }
            }
        }
        (light, sum)
    }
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

/// Gives every tree the shape that wind and light have left it.
fn shape_all(trees: &mut [Tree], map: &HeightMap, side: i32, pool: &Pool) {
    let around = Around::new(trees, side);
    pool.for_each_chunk(trees, 4096, |_, trees| {
        for tree in trees {
            let (species, shape) = species_and_shape(tree);
            // A stump has nothing left to lean.
            if (species, shape) == (0, STUMP.0) {
                continue;
            }
            let (light, shade) = around.shade(tree);
            tree.pull = pull(map, tree, light);
            tree.foot.belly = belly(tree);
            if species == 0 && CANOPY_FIRS.contains(&shape) {
                let other = match (shade >= CROWDED, shape == SHORT_CROWN) {
                    (true, false) => SHORT_CROWN,
                    (false, true) => SHORT_CROWN + 1,
                    _ => continue,
                };
                // As tall as before.
                let [from, to] = [shape, other].map(|shape| HEIGHTS[0][shape as usize]);
                let size = (255 + i32::from(tree.size) * 2) * from / to;
                tree.size = ((size - 255) / 2).clamp(0, 255) as u8;
                tree.model = other as u8;
                tree.foot.belly = belly(tree);
            }
        }
    });
}

/// Plants the whole world. Always the same, whatever the number of threads.
pub fn grow(map: &HeightMap, ground: &GroundMaps, pool: &Pool) -> Vec<Tree> {
    const PATCH_SQUARES: i32 = PATCH / SQUARE;
    const PATCHES: i32 = BLOCK / PATCH_SQUARES;
    let luck = Luck::new();
    let mut first_models = [0; NEEDS.len()];
    for number in 1..NEEDS.len() {
        first_models[number] = first_models[number - 1] + NEEDS[number - 1].all_shapes;
    }
    let side = ground.side() as i32;
    let blocks = side / PATCHES;
    let mut rows: Vec<Vec<Tree>> = vec![Vec::new(); blocks as usize];
    pool.for_each_chunk(&mut rows, 1, |row, trees| {
        let trees = &mut trees[0];
        for block in 0..blocks {
            let corner = [block, row as i32].map(|at| at * PATCHES);
            let sites: [Site; (PATCHES * PATCHES) as usize] = std::array::from_fn(|index| {
                let index = index as i32;
                let [x, z] = [corner[0] + index % PATCHES, corner[1] + index / PATCHES];
                let middle = [x, z].map(|at| at * PATCH + PATCH / 2);
                let height = map.height_at(&WorldPosition::from_metres(middle[0], 0.0, middle[1]));
                let patch = &ground.patches()[(z * side + x) as usize];
                luck.site(patch, height as i32, middle)
            });
            for index in 0..BLOCK * BLOCK {
                let square = [index % BLOCK, index / BLOCK];
                let site = square.map(|at| at / PATCH_SQUARES);
                let site = &sites[(site[1] * PATCHES + site[0]) as usize];
                let square = [0, 1].map(|axis| corner[axis] * PATCH_SQUARES + square[axis]);
                let Some(planted) = site.plant(square) else {
                    continue;
                };
                let Seedling {
                    within,
                    turn,
                    tint,
                    species,
                    shape,
                    size,
                } = planted;
                let [x, z] = square.map(|at| at * SQUARE);
                let place = WorldPosition::from_metres(x, 0.0, z);
                let place = place.translated([within[0], 0.0, within[1]]);
                let at = [x as f32 + within[0], z as f32 + within[1]];
                let (turn, slope) = stand_on_slope(map, at, turn);
                trees.push(Tree {
                    at,
                    ground: map.height_at(&place),
                    turn,
                    // 128 is the size of the model: see `Tree::size`.
                    size: (size - 128).clamp(0, 255) as u8,
                    tint,
                    model: (first_models[species] + shape) as u8,
                    pull: [0; 2],
                    // The belly comes in `shape_all`.
                    foot: Foot { slope, belly: 0 },
                });
            }
        }
    });
    let mut trees = rows.concat();
    shape_all(&mut trees, map, side * PATCH_SQUARES, pool);
    trees
}

/// Where a trunk stands, for what lies around it.
#[derive(Clone, Copy, Debug)]
pub struct Trunk {
    /// In sixteenths of a metre.
    pub at: [i32; 2],
    /// Half of its thickness above the roots, in centimetres. Wind and shade can still make
    /// it a little thicker or thinner.
    pub radius: i32,
}

/// The trunks in a square area: at the same places as in [`grow`]. `from` and `to` are its
/// corners in metres.
pub fn trunks(map: &HeightMap, ground: &GroundMaps, from: [i32; 2], to: [i32; 2]) -> Vec<Trunk> {
    let luck = Luck::new();
    let all = ground.side() as i32 * PATCH;
    let [first, last] = [from, to].map(|corner| corner.map(|at| at.clamp(0, all - 1) / PATCH));
    let mut trunks = Vec::new();
    for z in first[1]..=last[1] {
        for x in first[0]..=last[0] {
            let middle = [x, z].map(|at| at * PATCH + PATCH / 2);
            let place = WorldPosition::from_metres(middle[0], 0.0, middle[1]);
            let site = luck.site(&ground.at(&place), map.height_at(&place) as i32, middle);
            for index in 0..(PATCH / SQUARE).pow(2) {
                let inside = [index % (PATCH / SQUARE), index / (PATCH / SQUARE)];
                let square = [x, z].map(|at| at * (PATCH / SQUARE));
                let square = [square[0] + inside[0], square[1] + inside[1]];
                if let Some(tree) = site.plant(square) {
                    // A size of 256 is that of the model.
                    let model = TRUNKS[tree.species][tree.shape as usize];
                    trunks.push(Trunk {
                        at: [0, 1].map(|axis| {
                            square[axis] * SQUARE * 16 + (tree.within[axis] * 16.0) as i32
                        }),
                        radius: model * (tree.size - 128).clamp(0, 255) / 255 + model / 2,
                    });
                }
            }
        }
    }
    trunks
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
        let mut expected: Vec<_> = trees.iter().map(sixteenths).filter(is_inside).collect();
        trunks.sort();
        expected.sort();
        assert!(expected.len() > 1500, "{}", expected.len());
        assert_eq!(trunks, expected);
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

    /// The share of each species among trees that fit.
    fn shares(fits: impl Fn(&Tree, &Patch) -> bool) -> [f32; NEEDS.len()] {
        let (_, ground, trees) = world();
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

    #[test]
    fn it_is_dense_but_leaves_water_alone() {
        let (_, ground, trees) = world();
        assert!(trees.len() <= render::MAX_TREES);
        // Per hectare.
        let density = trees.len() as f32 / (ground.side() as f32 * 0.16).powi(2);
        println!("{density} per hectare");
        assert!((90.0..150.0).contains(&density), "{density}");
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

    #[test]
    fn some_trees_are_dead() {
        let (.., trees) = world();
        let share = |shape: i32| {
            let count = trees
                .iter()
                .filter(|tree| i32::from(tree.model) == shape)
                .count();
            count as f32 / trees.len() as f32 * 1000.0
        };
        let [slim, broken, stumps] = [11, 12, 13].map(share);
        println!("of 1000 trees: {slim:.1} and {broken:.1} young dead, {stumps:.1} stumps");
        assert!((25.0..40.0).contains(&slim) && (14.0..25.0).contains(&broken));
        assert!((12.0..22.0).contains(&stumps));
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
        let tree = |x: f32| Tree {
            at: [x, 20.0],
            ground: 0.0,
            turn: 0,
            size: 128,
            tint: 0,
            model: 4,
            pull: [0; 2],
            foot: Foot::default(),
        };
        let pair = [tree(20.0), tree(25.0)];
        let around = Around::new(&pair, 8);
        let [left, right] = pair.map(|tree| around.shade(&tree).0[0]);
        assert!(left < -100 && right == -left, "{left} {right}");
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
        // Two neighbours are at least two margins apart, and the thickest trunk
        // is 2.3 m, a little more. Those would have to be the only two giants.
        let (.., trees) = world();
        let near = |trees: &[Tree]| {
            let [a, b] = [&trees[0], &trees[1]];
            (a.at[0] - b.at[0]).hypot(a.at[1] - b.at[1])
        };
        assert!(trees.windows(2).all(|pair| near(pair) >= 2.0));
    }
}
