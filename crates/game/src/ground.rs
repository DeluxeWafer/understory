//! The rocks and the sun of this place, and how to show the ground maps.

use jobs::Pool;
use sim::{
    FLAT_SUNLIGHT, Geology, GroundMaps, HeightMap, Hills, Layer, OPEN_WATER, ORDINARY_COLD, Patch,
    Rock, Sun,
};

const ROCKS: [Rock; 3] = [
    // Tuff: volcanic ash pressed into soft rock.
    Rock {
        hardness: 60,
        nutrients: 180,
    },
    // Andesite lava.
    Rock {
        hardness: 200,
        nutrients: 170,
    },
    // Basalt lava.
    Rock {
        hardness: 235,
        nutrients: 220,
    },
];
const ROCK_NAMES: [&str; ROCKS.len()] = ["tuff", "andesite", "basalt"];

/// What the rock under a patch is called.
pub fn rock_name(rock: u8) -> &'static str {
    ROCK_NAMES[usize::from(rock)]
}

/// How hard that rock is. See [`Rock::hardness`].
pub fn hardness(rock: u8) -> u8 {
    ROCKS[usize::from(rock)].hardness
}
const TUFF: u8 = 0;
const ANDESITE: u8 = 1;
const BASALT: u8 = 2;

/// Lava flows with ash between them, as in the real Old Cascades. The heights
/// of the layers are made up: they don't come from a geological map.
const GEOLOGY: Geology = Geology {
    rocks: &ROCKS,
    layers: &[
        layer(TUFF, 680),
        layer(ANDESITE, 830),
        layer(TUFF, 940),
        layer(BASALT, 1060),
        layer(TUFF, 1130),
        layer(ANDESITE, 1330),
        layer(TUFF, 1390),
        layer(BASALT, 2000),
    ],
    tilt: [6, 3],
    unevenness: Hills {
        widest_log2: 12,
        strength: 120,
        roughness: 45,
        octaves: 4,
    },
};

const fn layer(rock: u8, top: i32) -> Layer {
    Layer { rock, top }
}

/// Decides the unevenness of the rock layers, and where the stones are.
const SEED: u64 = 2;

/// Where the sun is at 45 degrees north: every hour and a half on the longest
/// day, on the days when day and night are equal, and on the shortest day. The
/// middle ones come twice a year. This is a table because computers may round
/// sines differently, and the maps have to be the same everywhere.
const SUNS: [Sun; 24] = [
    sun([3686, 632, -1671], 1),
    sun([3686, 1670, -635], 1),
    sun([3125, 2629, 321], 1),
    sun([2088, 3363, 1054], 1),
    sun([733, 3760, 1450], 1),
    sun([-733, 3760, 1450], 1),
    sun([-2088, 3363, 1054], 1),
    sun([-3125, 2629, 321], 1),
    sun([-3686, 1670, -635], 1),
    sun([-3686, 632, -1671], 1),
    sun([4017, 566, 564], 2),
    sun([3406, 1611, 1607], 2),
    sun([2276, 2411, 2406], 2),
    sun([799, 2844, 2838], 2),
    sun([-799, 2844, 2838], 2),
    sun([-2276, 2411, 2406], 2),
    sun([-3406, 1611, 1607], 2),
    sun([-4017, 566, 564], 2),
    sun([3125, 327, 2628], 1),
    sun([2088, 1061, 3360], 1),
    sun([733, 1458, 3757], 1),
    sun([-733, 1458, 3757], 1),
    sun([-2088, 1061, 3360], 1),
    sun([-3125, 327, 2628], 1),
];

const fn sun(towards: [i32; 3], weight: i32) -> Sun {
    Sun { towards, weight }
}

/// Always the same, whatever the number of threads.
pub fn make(map: &HeightMap, pool: &Pool) -> GroundMaps {
    GroundMaps::new(map, &GEOLOGY, &SUNS, SEED, pool)
}

/// What a patch is like, for the debug panel.
pub fn describe(patch: &Patch) -> [String; 4] {
    let percent = |value: u8, all: u8| u32::from(value) * 100 / u32::from(all);
    let water = match patch.wetness {
        OPEN_WATER => "open water".to_owned(),
        wetness => format!("wet {:3}%", percent(wetness, OPEN_WATER)),
    };
    [
        format!(
            "{}, {}% bare rock",
            rock_name(patch.rock),
            percent(patch.rockiness, 255)
        ),
        format!(
            "{water}, sun {:3}% of flat ground",
            percent(patch.sunlight, FLAT_SUNLIGHT)
        ),
        format!(
            "soil {:3} cm, fertility {:3}%",
            patch.soil,
            percent(patch.fertility, 255)
        ),
        format!(
            "night cold {:3}% of an ordinary slope",
            percent(patch.cold, ORDINARY_COLD)
        ),
    ]
}

/// A map to colour the ground with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layers {
    Rock,
    Rockiness,
    Wetness,
    Sunlight,
    Soil,
    Fertility,
    Cold,
}

pub const LAYERS: [(Layers, &str); 7] = [
    (Layers::Rock, "Rock: tuff tan, andesite grey, basalt violet"),
    (Layers::Rockiness, "Bare rock: white is most"),
    (Layers::Wetness, "Wetness: blue is wet, white is open water"),
    (Layers::Sunlight, "Sunlight: yellow is most"),
    (Layers::Soil, "Soil depth: dark brown is deep"),
    (Layers::Fertility, "Fertility: green is best"),
    (Layers::Cold, "Night cold: blue is a frost hollow"),
];

/// Red, green and blue as in a colour picker.
type Color = [u8; 3];

/// The colour of a patch on a map.
pub fn color(map: Layers, patch: &Patch) -> [u8; 4] {
    let [r, g, b] = match map {
        Layers::Rock => {
            [[0xD9, 0xB3, 0x7A], [0x80, 0x88, 0x8C], [0x5C, 0x3F, 0x78]][usize::from(patch.rock)]
        }
        Layers::Rockiness => blend([0x20, 0x30, 0x20], [0xFF; 3], patch.rockiness),
        Layers::Wetness if patch.wetness == OPEN_WATER => [0xFF; 3],
        Layers::Wetness => blend([0xC8, 0xA0, 0x50], [0x10, 0x40, 0xC0], patch.wetness),
        Layers::Sunlight => blend([0x18, 0x10, 0x50], [0xFF, 0xE0, 0x40], patch.sunlight),
        Layers::Soil => blend([0xF0, 0xE8, 0xD8], [0x40, 0x1C, 0x08], patch.soil),
        Layers::Fertility => blend([0x90, 0x50, 0x30], [0x20, 0xC0, 0x30], patch.fertility),
        Layers::Cold => blend([0xD0, 0x60, 0x30], [0x60, 0xD0, 0xFF], patch.cold),
    };
    [r, g, b, 255]
}

fn blend(from: Color, to: Color, amount: u8) -> Color {
    std::array::from_fn(|i| {
        let [from, to, amount] = [from[i], to[i], amount].map(i32::from);
        (from + (to - from) * amount / 255) as u8
    })
}

#[cfg(test)]
mod tests {
    use ecs::WorldPosition;

    use super::*;
    use crate::world::PLACES;

    #[test]
    fn sun_table_is_right_for_the_place() {
        // The springs are at 44.94 degrees north. Seasons tilt the sun by up to
        // 23.44 degrees, and it moves 15 degrees an hour.
        let north = 44.94_f64.to_radians();
        for (index, sun) in SUNS.iter().enumerate() {
            let (season, hour) = match index {
                0..10 => (23.44_f64, index as f64 - 4.5),
                10..18 => (0.0, index as f64 - 13.5),
                _ => (-23.44, index as f64 - 20.5),
            };
            let season = season.to_radians();
            let angle = (hour * 1.5 * 15.0).to_radians();
            let expected = [
                -season.cos() * angle.sin(),
                north.sin() * season.sin() + north.cos() * season.cos() * angle.cos(),
                north.sin() * season.cos() * angle.cos() - north.cos() * season.sin(),
            ];
            for (value, expected) in sun.towards.into_iter().zip(expected) {
                let off = (f64::from(value) - expected * 4096.0).abs();
                assert!(off < 1.0, "sun {index}: {value}");
            }
        }
    }

    #[test]
    fn rivers_are_where_the_real_ones_are() {
        let map = crate::world::make(jobs::background());
        let maps = make(&map, jobs::background());
        // Whether there is open water within 200 m.
        let near_water = |[x, z]: [i32; 2]| {
            let steps = || (-200..=200).step_by(sim::PATCH as usize);
            steps().any(|right| {
                steps().any(|down| {
                    let place = WorldPosition::from_metres(x + right, 0.0, z + down);
                    maps.at(&place).wetness == OPEN_WATER
                })
            })
        };
        let [vault, springs, peak] = PLACES.map(|place| near_water(place.at));
        assert!(springs, "Bagby is beside the Hot Springs Fork");
        assert!(!vault && !peak);
    }

    #[test]
    fn every_kind_of_ground_exists() {
        let map = crate::world::make(jobs::background());
        let maps = make(&map, jobs::background());
        let share = |choose: fn(&Patch) -> bool| {
            let chosen = maps.patches().iter().filter(|patch| choose(patch));
            chosen.count() as f32 / maps.patches().len() as f32
        };
        for rock in [TUFF, ANDESITE, BASALT] {
            let count = maps.patches().iter().filter(|patch| patch.rock == rock);
            assert!(count.count() * 10 > maps.patches().len(), "{rock}");
        }
        let water = share(|patch| patch.wetness == OPEN_WATER);
        assert!((0.005..0.03).contains(&water), "{water}");
        let cliffs = share(|patch| patch.rockiness > 128);
        assert!((0.002..0.1).contains(&cliffs), "{cliffs}");
        let deep = share(|patch| patch.soil >= 80);
        assert!((0.4..0.9).contains(&deep), "{deep}");
    }

    /// The rock layers lie nearly flat, so a band of one rock crosses a
    /// hillside at about the same height all the way along. That is what makes
    /// an outcrop a clue: find one, follow its height, and the same rock, the
    /// same cliffs and the same thin soil are there too.
    #[test]
    fn a_band_of_rock_keeps_its_height_along_a_hillside() {
        let map = crate::world::make(jobs::background());
        let maps = make(&map, jobs::background());
        let at = |x, z| {
            let place = WorldPosition::from_metres(x, 0.0, z);
            (maps.at(&place), map.height_at(&place))
        };
        let (mut along, mut across) = (0, 0);
        let (mut pairs, mut rises) = (0, 0);
        for x in (500..14_500).step_by(500) {
            for z in (500..14_500).step_by(500) {
                let (here, height) = at(x, z);
                // 400 m away, and the nearest place there of the same height.
                let (there, moved) = at(x + 400, z);
                let (mut best, mut best_off) = (f32::MAX, 0);
                for off in (-400..=400).step_by(16) {
                    let (_, found) = at(x + 400, z + off);
                    if (found - height).abs() < best {
                        best = (found - height).abs();
                        best_off = off;
                    }
                }
                if best > 10.0 || (moved - height).abs() < 20.0 {
                    continue;
                }
                let (level, _) = at(x + 400, z + best_off);
                pairs += 1;
                along += i32::from(level.rock == here.rock);
                across += i32::from(there.rock == here.rock);
                rises += i32::from(level.rockiness.abs_diff(here.rockiness) < 40);
            }
        }
        assert!(pairs > 100, "only {pairs} places to compare");
        // Following the height keeps the rock; walking uphill loses it.
        assert!(along * 10 > pairs * 8, "{along} of {pairs}");
        assert!(along > across * 13 / 10, "{along} along, {across} across");
        assert!(rises * 10 > pairs * 7, "{rises} of {pairs}");
    }

    #[test]
    fn maps_have_a_name_for_every_rock_and_colours_that_differ() {
        let dry = Patch::default();
        let full = Patch {
            rock: BASALT,
            rockiness: 255,
            wetness: 200,
            sunlight: 255,
            soil: 250,
            fertility: 255,
            cold: 255,
        };
        for (map, name) in LAYERS {
            assert_ne!(color(map, &dry), color(map, &full), "{name}");
        }
        assert!(describe(&full)[0].starts_with("basalt, 100%"));
    }
}
