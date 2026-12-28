//! How well shrubs and herbs grow in every patch of the world, compared to the average. It
//! follows from how dry and how warm a place is, and so from its rock, soil, shape and
//! height. Where the numbers come from is in docs/UNDERGROWTH.md.
//!
//! All the maths uses whole numbers, for the same reason as in `ground_maps.rs`.

use ecs::WorldPosition;
use jobs::Pool;
use sim::{GroundMaps, HeightMap, OPEN_WATER, PATCH, Patch};

use crate::ground;

/// What a layer has where a kind of plant grows as well as on average.
pub const USUAL: i32 = 64;
/// All of something.
const ALL: i32 = 1000;

/// The layers of the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    Shrubs,
    Herbs,
}

/// How dry a plant feels at the end of summer, in tenths of a bar, for the moistest and the
/// driest ground there is. For places with a warmth of 30, 40 and so on up to 100. Read from
/// the outline in figure 7 of Zobel and others 1976.
const MOISTEST: [i32; 8] = [80, 65, 65, 65, 65, 65, 95, 220];
const DRIEST: [i32; 8] = [110, 145, 158, 170, 178, 185, 205, 280];

/// How much shrubs and herbs cover, fitted to the 15 kinds of forest in figures 7 and 15 of
/// the same study. Shrubs: stress ^ 1.085 x e ^ (0.01735 x warmth). Herbs: stress ^ -0.982.
/// Tables, because computers may round powers differently. For 6, 8 and so on up to 28 bars.
const SHRUBS_BY_STRESS: [i32; 12] = [70, 95, 122, 148, 175, 203, 230, 258, 286, 314, 343, 372];
const HERBS_BY_STRESS: [i32; 12] = [
    1721, 1298, 1042, 871, 749, 657, 585, 528, 481, 441, 408, 379,
];
/// For a warmth of 30, 40 and so on up to 100.
const SHRUBS_BY_WARMTH: [i32; 8] = [168, 200, 238, 283, 337, 401, 477, 567];

/// A value between those of a table, whose entries are `step` apart and begin at `first`.
fn between(table: &[i32], first: i32, step: i32, at: i32) -> i32 {
    let last = (table.len() as i32 - 1) * step;
    let at = (at - first).clamp(0, last);
    let index = (at / step).min(table.len() as i32 - 2);
    let [low, high] = [0, 1].map(|next| table[index as usize + next]);
    low + (high - low) * (at - index * step) / step
}

/// How warm the growing season is, in tenths: about 85 at 500 m, and 35 at 1500 m.
fn warmth(height: i32) -> i32 {
    (1085 - height * 49 / 100).clamp(300, 1000)
}

/// How good a soil is for roots to find water, of `ALL`: a third each for what it is made
/// of, how deep it is and how few stones it has.
fn soil(patch: &Patch) -> i32 {
    let softness = (255 - i32::from(ground::hardness(patch.rock))) * ALL / 255;
    let depth = i32::from(patch.soil.min(100)) * ALL / 100;
    let stones = (255 - i32::from(patch.rockiness)) * ALL / 255;
    (softness + depth + stones) / 3
}

/// Which part of all land has less of something, of `ALL`, for every amount from 0 up.
fn ranks(amounts: impl Iterator<Item = i32>, most: i32) -> Vec<i32> {
    let mut counts = vec![0i64; most as usize + 1];
    for amount in amounts {
        counts[amount as usize] += 1;
    }
    let all = counts.iter().sum::<i64>().max(1);
    let mut below = 0;
    (counts.iter())
        .map(|count| {
            let rank = (below * 2 + count) * i64::from(ALL) / (2 * all);
            below += count;
            rank as i32
        })
        .collect()
}

/// The undergrowth in every patch of the world.
pub struct Undergrowth {
    /// Shrubs and herbs, where [`USUAL`] is the average. Row after row, as in `GroundMaps`.
    patches: Vec<[u8; 2]>,
    /// The herbs as `render::low_plants` wants them.
    low_plants: Vec<u8>,
    side: usize,
}

/// Always the same, whatever the number of threads.
pub fn make(map: &HeightMap, maps: &GroundMaps, pool: &Pool) -> Undergrowth {
    let patches = maps.patches();
    let is_land = |patch: &&Patch| patch.wetness != OPEN_WATER;
    let land = || patches.iter().filter(is_land);
    // Half is the shape of the land, which `wetness` follows, and half is the soil. Like
    // the "master environmental index" in the study.
    let by_wetness = ranks(land().map(|patch| i32::from(patch.wetness)), 255);
    let moisture = |patch: &Patch| (by_wetness[usize::from(patch.wetness)] + soil(patch)) / 2;
    let by_moisture = ranks(land().map(moisture), ALL);

    let side = maps.side();
    let mut covers = vec![[0; 2]; patches.len()];
    pool.for_each_chunk(&mut covers, side, |z, row| {
        for (x, cover) in row.iter_mut().enumerate() {
            let middle = [x, z].map(|at| at as i32 * PATCH + PATCH / 2);
            let place = WorldPosition::from_metres(middle[0], 0.0, middle[1]);
            let warmth = warmth(map.height_at(&place) as i32);
            let moist = by_moisture[moisture(&patches[z * side + x]) as usize];
            let [low, high] = [&MOISTEST, &DRIEST].map(|table| between(table, 300, 100, warmth));
            let stress = high + (low - high) * moist / ALL;
            let by_stress = |table| between(table, 60, 20, stress);
            *cover = [
                by_stress(&SHRUBS_BY_STRESS) * between(&SHRUBS_BY_WARMTH, 300, 100, warmth),
                by_stress(&HERBS_BY_STRESS),
            ];
        }
    });
    let count = land().count().max(1) as i64;
    let averages = [0, 1].map(|layer| {
        let sum: i64 = (covers.iter().zip(patches))
            .filter(|(_, patch)| is_land(patch))
            .map(|(cover, _)| i64::from(cover[layer]))
            .sum();
        (sum / count).max(1)
    });
    let patches: Vec<_> = (covers.iter())
        .map(|cover| {
            [0, 1].map(|layer| {
                let part = i64::from(cover[layer]) * i64::from(USUAL) / averages[layer];
                part.min(255) as u8
            })
        })
        .collect();
    Undergrowth {
        low_plants: (patches.iter())
            .map(|[_, herbs]| low_plants(i32::from(*herbs)))
            .collect(),
        patches,
        side,
    }
}

/// How far the edge between bare ground and low plants moves, for 0, a quarter, half and so on of
/// the usual herbs. Chosen so that twice the herbs are twice the plants: a test checks that.
const EDGES: [i32; 13] = [0, 80, 101, 116, 128, 139, 148, 157, 164, 172, 179, 186, 193];

fn low_plants(herbs: i32) -> u8 {
    between(&EDGES, 0, USUAL / 4, herbs) as u8
}

impl Undergrowth {
    /// Shrubs and herbs in every patch, row after row.
    pub fn patches(&self) -> &[[u8; 2]] {
        &self.patches
    }

    /// What `render::low_plants` needs to know of every patch, of 255 and row after row.
    pub fn low_plants(&self) -> &[u8] {
        &self.low_plants
    }

    /// Between the middles of the four patches around a place, in metres.
    fn blend(&self, at: [i32; 2], value: impl Fn(usize) -> i32) -> i32 {
        let last = self.side as i32 - 1;
        let [x, z] = at.map(|at| at - PATCH / 2);
        let index = |right: i32, down: i32| {
            let [x, z] = [x.div_euclid(PATCH) + right, z.div_euclid(PATCH) + down]
                .map(|at| at.clamp(0, last) as usize);
            value(z * self.side + x)
        };
        let [right, down] = [x, z].map(|at| at.rem_euclid(PATCH));
        let row = |z| index(0, z) * (PATCH - right) + index(1, z) * right;
        (row(0) * (PATCH - down) + row(1) * down) / (PATCH * PATCH)
    }

    /// How well a layer grows at a place in metres: [`USUAL`] is the average.
    pub fn at(&self, layer: Layer, at: [i32; 2]) -> i32 {
        self.blend(at, |index| i32::from(self.patches[index][layer as usize]))
    }

    /// What `render::low_plants` needs to know of a place.
    pub fn growth_at(&self, at: [i32; 2]) -> f32 {
        self.blend(at, |index| i32::from(self.low_plants[index])) as f32 / 255.0
    }
}

#[cfg(test)]
mod tests {
    use std::sync::OnceLock;

    use super::*;
    use crate::world;

    fn all() -> &'static (HeightMap, GroundMaps, Undergrowth) {
        static ALL: OnceLock<(HeightMap, GroundMaps, Undergrowth)> = OnceLock::new();
        ALL.get_or_init(|| {
            let map = world::make(jobs::background());
            let maps = ground::make(&map, jobs::background());
            let undergrowth = make(&map, &maps, jobs::background());
            (map, maps, undergrowth)
        })
    }

    #[test]
    fn tables_are_the_formulas_from_the_study() {
        for index in 0..12 {
            let bars = f64::from(index) * 2.0 + 6.0;
            let index = index as usize;
            let shrubs = bars.powf(1.085) * 10.0 - f64::from(SHRUBS_BY_STRESS[index]);
            let herbs = bars.powf(-0.982) * 10_000.0 - f64::from(HERBS_BY_STRESS[index]);
            assert!(shrubs.abs() < 0.51 && herbs.abs() < 0.51, "{bars}");
        }
        for (index, warm) in SHRUBS_BY_WARMTH.iter().enumerate() {
            let expected = (0.01735 * (30.0 + 10.0 * index as f64)).exp() * 100.0;
            assert!((expected - f64::from(*warm)).abs() < 0.51, "{index}");
        }
    }

    #[test]
    fn it_is_the_same_for_any_number_of_threads() {
        let (map, maps, undergrowth) = all();
        let other = make(map, maps, &Pool::new("test", 1));
        assert!(other.patches == undergrowth.patches);
        // FNV-1a.
        let bytes = undergrowth.patches.iter().flatten();
        let hash = bytes.fold(0xCBF2_9CE4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100_0000_01B3)
        });
        assert_eq!(hash, EXPECTED_HASH, "{hash:#X}");
    }
    /// Changes only when the undergrowth is meant to.
    const EXPECTED_HASH: u64 = 0x8AF6_0499_CF4D_45F6;

    /// The average of a layer where `is_there`.
    fn average(layer: Layer, is_there: impl Fn(&Patch, i32) -> bool) -> f64 {
        let (map, maps, undergrowth) = all();
        let (mut sum, mut count) = (0.0, 0.0);
        for (index, patch) in maps.patches().iter().enumerate().step_by(7) {
            let at = [index % maps.side(), index / maps.side()].map(|at| at as i32 * 16 + 8);
            let height = map.height_at(&WorldPosition::from_metres(at[0], 0.0, at[1])) as i32;
            if patch.wetness != OPEN_WATER && is_there(patch, height) {
                sum += f64::from(undergrowth.patches[index][layer as usize]);
                count += 1.0;
            }
        }
        sum / count / f64::from(USUAL)
    }

    /// Zobel and others 1976: shrubs rule warm and dry places, herbs moist ones.
    #[test]
    fn shrubs_like_it_warm_and_dry_and_herbs_moist() {
        let shrubs = |is_there: fn(&Patch, i32) -> bool| average(Layer::Shrubs, is_there);
        let herbs = |is_there: fn(&Patch, i32) -> bool| average(Layer::Herbs, is_there);
        assert!((shrubs(|_, _| true) - 1.0).abs() < 0.03);
        assert!((herbs(|_, _| true) - 1.0).abs() < 0.03);
        assert!(shrubs(|_, height| height < 700) > 1.4 * shrubs(|_, height| height > 1300));
        assert!(
            shrubs(|patch, _| patch.wetness < 60) > 1.2 * shrubs(|patch, _| patch.wetness > 150)
        );
        assert!(herbs(|patch, _| patch.wetness > 150) > 1.2 * herbs(|patch, _| patch.wetness < 60));
    }

    /// Rock works through its soil: rubble holds water, and lava is stony.
    #[test]
    fn herbs_like_loose_ground_better_than_lava() {
        let loose = average(Layer::Herbs, |patch, _| ground::is_loose(patch.rock));
        let solid = average(Layer::Herbs, |patch, _| !ground::is_loose(patch.rock));
        assert!(loose > solid * 1.1, "{loose:.2} {solid:.2}");
    }

    /// The ground below low plants follows the herbs.
    #[test]
    fn twice_the_herbs_are_twice_the_green() {
        let green = |herbs: i32| {
            let growth = f32::from(low_plants(herbs)) / 255.0;
            let place = |index: i32| [index % 300, index / 300].map(|at| at as f32 * 3.4);
            let sum: f32 = (0..90_000)
                .map(|index| render::low_plants(place(index), growth))
                .sum();
            sum / 90_000.0
        };
        let usual = green(USUAL);
        for part in [32, 48, 96, 128, 160] {
            let (expected, green) = (part as f32 / USUAL as f32, green(part) / usual);
            println!("{expected}: {green:.2} of {usual:.3}");
            assert!((green / expected - 1.0).abs() < 0.12, "{expected}: {green}");
        }
    }

    #[test]
    fn there_are_no_steps_between_patches() {
        let (_, _, undergrowth) = all();
        for x in 5000..5400 {
            let [here, next] = [x, x + 1].map(|x| undergrowth.at(Layer::Shrubs, [x, 7000]));
            assert!((here - next).abs() <= 16, "{x}: {here} {next}");
        }
    }
}
