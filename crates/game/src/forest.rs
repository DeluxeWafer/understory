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
use render::Tree;
use sim::{GroundMaps, HeightMap, Hills, Noise, OPEN_WATER, PATCH, Patch, STEPS_PER_METRE};

use crate::{ground, stand_ins::Random};

/// The hash of the forest on the reference PC.
#[cfg(test)]
const EXPECTED_HASH: u64 = 0xA0D1_35AC_7A02_7DF3;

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
fn suits(value: i32, [none, from, to, none_again]: [i32; 4]) -> i32 {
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

impl Site {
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
                let number = i64::from(square[1]) * 65_536 + i64::from(square[0]);
                let mut random = Random((SEED << 48) ^ number as u64);
                // In steps of 1/16 m, which are exact.
                let within = [0, 1].map(|_| {
                    let steps = random.below((SQUARE - MARGIN * 2) * 16);
                    MARGIN as f32 + steps as f32 / 16.0
                });
                let turn = random.below(256) as u8;
                let tint = 70 + random.below(110) as u8;
                let Some((species, shape, size)) = site.tree(&mut random) else {
                    continue;
                };
                let [x, z] = square.map(|at| at * SQUARE);
                let place = WorldPosition::from_metres(x, 0.0, z);
                let place = place.translated([within[0], 0.0, within[1]]);
                trees.push(Tree {
                    at: [x as f32 + within[0], z as f32 + within[1]],
                    ground: map.height_at(&place),
                    turn,
                    // 128 is the size of the model: see `Tree::size`.
                    size: (size - 128).clamp(0, 255) as u8,
                    tint,
                    model: (first_models[species] + shape) as u8,
                });
            }
        }
    });
    rows.concat()
}

/// The same number for the same forest. For the log and tests.
pub fn hash(trees: &[Tree]) -> u64 {
    let bytes = trees.iter().flat_map(|tree| {
        let [x, z] = tree.at.map(f32::to_le_bytes);
        let look = [tree.turn, tree.size, tree.tint, tree.model];
        [x, z, tree.ground.to_le_bytes(), look]
            .into_iter()
            .flatten()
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
        let mut model = i32::from(tree.model);
        let found = NEEDS.iter().position(|needs| {
            model -= needs.all_shapes;
            model < 0
        });
        found.unwrap()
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
        for (needs, (name, file)) in NEEDS.iter().zip(SPECIES) {
            assert_eq!(needs.name, name);
            let shapes = render::Species::read(file).unwrap().shapes;
            assert_eq!(needs.all_shapes as usize, shapes.len(), "{name}");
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
