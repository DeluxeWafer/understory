//! Which low plant grows where, below the ferns and shrubs of floor.rs. How much there is
//! of them is decided there.
//!
//! Most of these plants creep, so one of them rules a patch of several metres, and the next
//! patch belongs to another. Every kind has its own smooth noise, and at each place the one
//! with the highest score wins. Heights, wetness and shares come from the plant
//! associations in docs/GROUND_PLANTS.md.

use sim::{Hills, Noise, STEPS_PER_METRE};

use crate::{floor::kind, forest::suits, random::Random};

/// "Completely", as in forest.rs.
const ALL: i32 = 256;
const SEED: u64 = 40;

/// Patches of one kind are about 4 to 8 m wide.
const PATCHES: Hills = Hills {
    widest_log2: 3,
    strength: 512,
    roughness: 50,
    octaves: 2,
};

/// A plant, and where it likes to be. Ranges are like those in forest.rs.
struct LowPlant {
    models: &'static [u8],
    /// Metres above the sea, and wetness from 0 to 240.
    height: [i32; 4],
    wetness: [i32; 4],
    /// How strong it is compared to the others where everything is right.
    share: i32,
}

/// Those that rule patches.
const CREEPING: [LowPlant; 13] = [
    // Dry to middling ground, with salal, Oregon grape and rhododendron.
    LowPlant {
        models: &[kind::TWINFLOWER, kind::TWINFLOWER + 1],
        height: [-1, 0, 1300, 1700],
        wetness: [-1, 20, 110, 190],
        share: 100,
    },
    LowPlant {
        models: &[kind::PRINCES_PINE],
        height: [0, 300, 1450, 1750],
        wetness: [-1, 0, 80, 140],
        share: 75,
    },
    LowPlant {
        models: &[kind::GOLDTHREAD],
        height: [-1, 0, 950, 1300],
        wetness: [10, 50, 130, 190],
        share: 75,
    },
    LowPlant {
        models: &[kind::VIOLET],
        height: [-1, 0, 1000, 1400],
        wetness: [30, 80, 170, 230],
        share: 65,
    },
    LowPlant {
        models: &[kind::BLACKBERRY],
        height: [-1, 0, 800, 2000],
        wetness: [-20, 0, 200, 255],
        share: 42,
    },
    // Moist, low ground, with sword fern.
    LowPlant {
        models: &[kind::OXALIS, kind::MORE_OXALIS],
        height: [-1, 0, 800, 1150],
        wetness: [95, 145, 235, 255],
        share: 190,
    },
    LowPlant {
        models: &[kind::INSIDE_OUT],
        height: [-1, 0, 900, 1300],
        wetness: [70, 120, 230, 255],
        share: 75,
    },
    LowPlant {
        models: &[kind::FOAMFLOWER],
        height: [-1, 200, 1500, 1750],
        wetness: [80, 130, 240, 255],
        share: 75,
    },
    LowPlant {
        models: &[kind::VANILLA_LEAF, kind::VANILLA_LEAF + 1],
        height: [100, 600, 1400, 1650],
        wetness: [50, 105, 230, 255],
        share: 100,
    },
    // Mostly in the zone of Pacific silver fir, from about 1000 m.
    LowPlant {
        models: &[kind::BUNCHBERRY, kind::BUNCHBERRY + 1],
        height: [450, 950, 1500, 1750],
        wetness: [40, 90, 220, 255],
        share: 95,
    },
    LowPlant {
        models: &[kind::BEADLILY],
        height: [450, 950, 1450, 1650],
        wetness: [30, 80, 200, 250],
        share: 85,
    },
    LowPlant {
        models: &[kind::SOLOMONS_SEAL],
        height: [450, 950, 1550, 1800],
        wetness: [30, 85, 230, 255],
        share: 90,
    },
    // High, dry ridges.
    LowPlant {
        models: &[kind::BEARGRASS],
        height: [900, 1200, 2100, 2500],
        wetness: [-20, 0, 55, 110],
        share: 130,
    },
];

/// Those that stand alone or in small groups between the others. Here `share` is how many of
/// 1000 low plants are of this kind.
const SINGLE: [LowPlant; 2] = [
    LowPlant {
        models: &[kind::TRILLIUM],
        height: [-1, 0, 1000, 1600],
        wetness: [-1, 60, 220, 255],
        share: 18,
    },
    LowPlant {
        models: &[kind::DEER_FERN],
        height: [-1, 0, 1400, 1700],
        wetness: [100, 160, 240, 255],
        share: 60,
    },
];

impl LowPlant {
    /// `share`, or less where it is too dry, too wet, too low or too high.
    fn strength(&self, height: i32, wetness: i32) -> i32 {
        self.share * suits(height, self.height) * suits(wetness, self.wetness) / (ALL * ALL)
    }

    fn model(&self, random: &mut Random) -> u8 {
        self.models[random.below(self.models.len() as i32) as usize]
    }
}

/// Chooses a low plant for every place.
pub struct LowPlants {
    /// For each of [`CREEPING`].
    patches: [Noise; CREEPING.len()],
}

impl LowPlants {
    pub fn new() -> Self {
        Self {
            patches: std::array::from_fn(|number| Noise::new(SEED + number as u64, &PATCHES)),
        }
    }

    /// The model for a place in whole metres. Always the same one for the same `random`.
    pub fn choose(&self, [x, z]: [i32; 2], height: i32, wetness: i32, random: &mut Random) -> u8 {
        let mut left = random.below(1000);
        for plant in &SINGLE {
            left -= plant.strength(height, wetness);
            if left < 0 {
                return plant.model(random);
            }
        }
        let mut best = (0, None);
        for (plant, patches) in CREEPING.iter().zip(&self.patches) {
            let strength = plant.strength(height, wetness);
            if strength == 0 {
                continue;
            }
            // From about -256 to 256, and mostly much closer to 0.
            let noise = patches.height(x, z) / STEPS_PER_METRE;
            // A little luck, so that patches grow into each other at their edges.
            let score = strength * (ALL + noise * 5 + random.below(ALL / 8)).max(1);
            if score > best.0 {
                best = (score, Some(plant));
            }
        }
        // Young ferns where nothing else likes to be.
        best.1
            .map_or(kind::CARPETS + 2, |plant| plant.model(random))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many of 1000 plants are of each kind, on a square of 200 m.
    fn shares(height: i32, wetness: i32) -> Vec<(u8, i32)> {
        let plants = LowPlants::new();
        let mut counts = [0; kind::COUNT];
        for index in 0..40_000 {
            let place = [index % 200 + 5000, index / 200 + 7000];
            let mut random = Random(index as u64);
            counts[usize::from(plants.choose(place, height, wetness, &mut random))] += 1;
        }
        let all = CREEPING.iter().chain(&SINGLE);
        all.map(|plant| {
            let count = |model: &u8| counts[usize::from(*model)];
            let sum: i32 = plant.models.iter().map(count).sum();
            (plant.models[0], sum / 40)
        })
        .collect()
    }

    /// The plant associations of Dyrness and Acker 2010.
    #[test]
    fn plants_grow_with_their_real_neighbours() {
        let share = |shares: &[(u8, i32)], wanted: u8| {
            let found = shares.iter().find(|(model, _)| *model == wanted);
            found.map_or(0, |(_, share)| *share)
        };
        let table = [600, 900, 1200, 1500]
            .map(|height| [20, 60, 100, 140, 190].map(|wet| shares(height, wet)));
        for (row, height) in table.iter().zip([600, 900, 1200, 1500]) {
            for (shares, wet) in row.iter().zip([20, 60, 100, 140, 190]) {
                println!("{height} m, wetness {wet}: {shares:?}");
            }
        }
        let [low, _, high, highest] = &table;
        // Oxalis carpets moist, low ground, and isn't on dry or high ground.
        assert!(share(&low[4], kind::OXALIS) > 300);
        assert_eq!(
            share(&low[0], kind::OXALIS) + share(&high[4], kind::OXALIS),
            0
        );
        // Twinflower, prince's pine and goldthread are on dry, low ground.
        let dry = [kind::TWINFLOWER, kind::PRINCES_PINE, kind::GOLDTHREAD];
        assert!(dry.iter().map(|plant| share(&low[1], *plant)).sum::<i32>() > 550);
        // Those of the silver fir zone rule where it is high.
        let firs = [
            kind::VANILLA_LEAF,
            kind::SOLOMONS_SEAL,
            kind::BUNCHBERRY,
            kind::BEADLILY,
        ];
        assert!(
            firs.iter()
                .map(|plant| share(&high[3], *plant))
                .sum::<i32>()
                > 600
        );
        assert!(share(&highest[0], kind::BEARGRASS) > 400);
        assert_eq!(share(&low[0], kind::BEARGRASS), 0);
        // Trillium is nearly everywhere, but never much of it.
        for shares in table.iter().flatten() {
            assert!(share(shares, kind::TRILLIUM) <= 25);
        }
    }

    /// Most neighbours, 1 m apart, are of the same kind.
    #[test]
    fn one_kind_rules_each_patch() {
        let plants = LowPlants::new();
        let kind_at = |x: i32, z: i32| {
            let mut random = Random((z * 1000 + x) as u64);
            let model = plants.choose([x, z], 900, 120, &mut random);
            let mut all = CREEPING.iter().chain(&SINGLE);
            all.position(|plant| plant.models.contains(&model))
        };
        let near = (0..10_000).filter(|index| {
            let [x, z] = [index % 100, index / 100];
            kind_at(x, z) == kind_at(x + 1, z)
        });
        let far = (0..10_000).filter(|index| {
            let [x, z] = [index % 100, index / 100];
            kind_at(x, z) == kind_at(x + 40, z)
        });
        let [near, far] = [near.count(), far.count()];
        println!("{near} of 10000 next to each other are the same, and {far} further away");
        assert!(near > 5500 && far < 2500, "{near} {far}");
    }
}
