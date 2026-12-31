//! The rocks and the sun of this place, and how to show the ground maps.

use ecs::WorldPosition;
use jobs::Pool;
use sim::{
    Bedrock, Beds, Climate, FLAT_SUNLIGHT, Geology, GroundMaps, HeightMap, Hills, HotSpring,
    OPEN_WATER, ORDINARY_COLD, Patch, Rock, Sun, Unit,
};

use crate::{
    damp,
    forest::{self, KINDS},
    undergrowth::{self, Undergrowth},
};

/// How hard and how fertile each kind is are estimates. The map only says which
/// kind it is.
const ROCKS: [Rock; 9] = [
    // Andesite: the grey lava most of the Old Cascades are made of.
    Rock {
        hardness: 200,
        nutrients: 170,
        loose: false,
    },
    // Basalt, and lava halfway between it and andesite.
    Rock {
        hardness: 215,
        nutrients: 220,
        loose: false,
    },
    // What lies between two lava flows: broken crust and volcanic ash.
    Rock {
        hardness: 90,
        nutrients: 190,
        loose: false,
    },
    // Old volcanic mudflows and the river sand between them, now rock.
    Rock {
        hardness: 120,
        nutrients: 180,
        loose: false,
    },
    // Ash that fell so hot that it melted together. Where it lies between lava
    // flows, the ground is as steep as in lava alone, so it can't be much softer.
    Rock {
        hardness: 200,
        nutrients: 130,
        loose: false,
    },
    // Magma that set underground: the hardest rock here.
    Rock {
        hardness: 240,
        nutrients: 140,
        loose: false,
    },
    // Boulders and clay from old landslides.
    Rock {
        hardness: 30,
        nutrients: 190,
        loose: true,
    },
    // Stones and clay that glaciers left.
    Rock {
        hardness: 40,
        nutrients: 180,
        loose: true,
    },
    Rock {
        hardness: 20,
        nutrients: 200,
        loose: true,
    },
];
const ROCK_NAMES: [&str; ROCKS.len()] = [
    "andesite lava",
    "basalt lava",
    "lava rubble and ash",
    "mudflow rock",
    "welded tuff",
    "intrusion",
    "landslide debris",
    "glacial till",
    "river gravel",
];
const LAVA: u8 = 0;
const BASALT: u8 = 1;
const RUBBLE: u8 = 2;
const MUDFLOW: u8 = 3;
const TUFF: u8 = 4;
const INTRUSION: u8 = 5;
const SLIDE: u8 = 6;
const TILL: u8 = 7;
const GRAVEL: u8 = 8;

/// What the rock under a patch is called.
pub fn rock_name(rock: u8) -> &'static str {
    ROCK_NAMES[usize::from(rock)]
}

/// How hard that rock is. See [`Rock::hardness`].
pub fn hardness(rock: u8) -> u8 {
    ROCKS[usize::from(rock)].hardness
}

/// Whether it is rubble or gravel instead of solid rock.
pub fn is_loose(rock: u8) -> bool {
    ROCKS[usize::from(rock)].loose
}

pub fn is_basalt(rock: u8) -> bool {
    rock == BASALT
}

/// Which geological unit is where, from the Oregon Geologic Data Compilation
/// (OGDC-8) of the Oregon Department of Geology and Mineral Industries. Made by
/// `tools/baker/fetch_geology.py`, and described in the baker's `geology.rs`.
const GEOLOGICAL_MAP: &[u8] = include_bytes!("../../../assets/old_cascades.geology");

/// Lava flows with rubble and ash between them. The map draws a whole pile of
/// flows as one unit. How thick they are is typical for the area, but at which
/// heights the beds lie is made up.
const FLOWS: Unit = with_beds(LAVA, RUBBLE, 80, 20);
const BASALT_FLOWS: Unit = with_beds(BASALT, RUBBLE, 80, 20);
/// About as much mudflow as lava.
const MIXED: Unit = with_beds(LAVA, MUDFLOW, 80, 36);
/// About as much tuff as lava. The survey says that the lava makes the cliffs.
const LAVA_AND_TUFF: Unit = with_beds(LAVA, TUFF, 80, 40);

/// The units by the names they have on the map.
const UNITS: [(&str, Unit); 28] = [
    ("Alluvium", only(GRAVEL)),
    ("Andesite of Nohorn Creek", FLOWS),
    ("Andesitic and basaltic rocks", BASALT_FLOWS),
    (
        "Basalt and basaltic andesite flows and flow breccias",
        BASALT_FLOWS,
    ),
    ("Beds of Bull Creek", only(MUDFLOW)),
    ("Flows and clastic rocks, undivided", MIXED),
    ("Glacial drift", only(TILL)),
    ("Glacio-fluvial deposits", only(GRAVEL)),
    ("Hewlit Granodiorite", only(INTRUSION)),
    (
        "Hornblende Andesite Porphyry of Bull-of-the-Woods",
        only(INTRUSION),
    ),
    (
        "Hornblende Quartz Diorite Porphyry of Twin Lakes",
        only(INTRUSION),
    ),
    ("Landslide debris", only(SLIDE)),
    ("Landslide deposits", only(SLIDE)),
    ("Mafic intrusions", only(INTRUSION)),
    (
        "Pyroxene Andesite Porphyry of Big Slide Mountain",
        only(INTRUSION),
    ),
    ("Pyroxene Andesite/Diorite", only(INTRUSION)),
    (
        "Pyroxene-Hornblende Dacite of South Dickey Peak",
        only(INTRUSION),
    ),
    ("Quartz Andesite", only(INTRUSION)),
    ("Rhododendron Formation", MIXED),
    ("Sardine Formation, Andesite Lava of Schreine Peak", FLOWS),
    (
        "Sardine Formation, Hornblende Ignimbrite of North Dickey Peak",
        only(TUFF),
    ),
    ("Sardine Formation, Tuff of Pansy Basin", LAVA_AND_TUFF),
    ("Sardine Formation, lower member", MIXED),
    ("Sardine Formation, upper member", BASALT_FLOWS),
    ("Tertiary andesitic rocks", MIXED),
    (
        "Tuffaceous sedimentary rocks, basalt flows, and tuffs, undivided",
        only(MUDFLOW),
    ),
    ("Undifferentiated Tertiary intrusions", only(INTRUSION)),
    ("Younger till", only(TILL)),
];

const fn only(rock: u8) -> Unit {
    Unit { rock, beds: None }
}

const fn with_beds(rock: u8, between: u8, every: i32, thickness: i32) -> Unit {
    let beds = Beds {
        rock: between,
        every,
        thickness,
    };
    Unit {
        rock,
        beds: Some(beds),
    }
}

/// The names on the map, then one unit per patch.
fn read_map(file: &[u8]) -> (impl Iterator<Item = &str>, &[u8]) {
    let end = file.windows(2).position(|pair| pair == b"\n\n");
    let (names, patches) = file.split_at(end.expect("the map has a list of names"));
    let names = str::from_utf8(names).expect("the names are text");
    (names.split('\n'), &patches[2..])
}

/// What the map calls the ground at a position.
pub fn unit_name(maps: &GroundMaps, position: &WorldPosition) -> &'static str {
    let (mut names, patches) = read_map(GEOLOGICAL_MAP);
    let unit = patches[maps.index(position)];
    names.nth(usize::from(unit)).expect("every unit has a name")
}

/// How many metres the beds rise per kilometre towards the east and the south.
/// The average of the 32 places in and beside the world where the map has a
/// measured tilt. They differ a lot: up to 40 degrees, in all directions.
const TILT: [i32; 2] = [13, 110];

/// Decides the unevenness of the beds, and where the stones are.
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

/// The nearest river gauge gets 2.3 m of rain and snow a year. An estimated 1.7 m
/// of it is left for the streams, once plants and the sun have had their share.
const CLIMATE: Climate = Climate {
    suns: &SUNS,
    runoff: 54,
};

/// Bagby. The main spring gives 1.5 litres per second at 59 degrees. That is
/// about 300 kilowatts of heat, enough for roughly a hectare of ground.
const HOT_SPRINGS: [HotSpring; 1] = [HotSpring {
    at: [6935, 8390],
    reach: 60,
}];

/// Always the same, whatever the number of threads.
pub fn make(map: &HeightMap, pool: &Pool) -> GroundMaps {
    make_with(GEOLOGICAL_MAP, map, pool)
}

fn make_with(geological_map: &[u8], map: &HeightMap, pool: &Pool) -> GroundMaps {
    let (names, patches) = read_map(geological_map);
    let units = units(names);
    GroundMaps::new(map, &bedrock(&units, patches), &CLIMATE, SEED, pool)
}

/// The rock of every unit on a map with these names.
pub fn units<'a>(names: impl Iterator<Item = &'a str>) -> Vec<Unit> {
    let unit = |name| {
        let unit = UNITS.iter().find(|unit| unit.0 == name);
        unit.unwrap_or_else(|| panic!("no rock for {name}")).1
    };
    names.map(unit).collect()
}

/// The rock under the world. `patches` is which unit is at the surface of every
/// patch, then which one is beneath the loose ground.
pub fn bedrock<'a>(units: &'a [Unit], patches: &'a [u8]) -> Bedrock<'a> {
    let (surface, beneath) = patches.split_at(patches.len() / 2);
    let geology = Geology {
        rocks: &ROCKS,
        units,
        surface,
        beneath,
        tilt: TILT,
        unevenness: Hills {
            widest_log2: 12,
            strength: 120,
            roughness: 45,
            octaves: 4,
        },
        hot_springs: &HOT_SPRINGS,
    };
    Bedrock::new(geology, SEED)
}

/// What a patch is like, for the debug panel.
pub fn describe(patch: &Patch) -> [String; 4] {
    let percent = |value: u8, all: u8| u32::from(value) * 100 / u32::from(all);
    let water = match patch.wetness {
        OPEN_WATER => format!("water, {:.1} m/s", f32::from(patch.speed) / 100.0),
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
    Speed,
    Sunlight,
    Soil,
    Fertility,
    Cold,
    Shrubs,
    Herbs,
    Damp,
    History,
    Trees,
}

impl Layers {
    /// Whether one patch isn't enough to know its colour: only [`colors`] can make these.
    fn needs_more_than_a_patch(self) -> bool {
        matches!(self, Self::Damp | Self::History | Self::Trees)
    }
}

pub const LAYERS: [(Layers, &str); 13] = [
    (Layers::Rock, "Rock: lava grey, slides yellow, till blue"),
    (Layers::Rockiness, "Bare rock: white is most"),
    (Layers::Wetness, "Wetness: blue is wet, white is open water"),
    (
        Layers::Speed,
        "Stream speed: blue is slow, white 1 m/s or more",
    ),
    (Layers::Sunlight, "Sunlight: yellow is most"),
    (Layers::Soil, "Soil depth: dark brown is deep"),
    (Layers::Fertility, "Fertility: green is best"),
    (Layers::Cold, "Night cold: blue is a frost hollow"),
    (Layers::Shrubs, "Shrubs: bright is twice the usual"),
    (Layers::Herbs, "Herbs and ferns: bright is twice the usual"),
    // What the floor in layers follows. Its litter is hidden while a map is shown.
    (Layers::Damp, "Dampness: brown is dry, blue is damp"),
    (
        Layers::History,
        "Age of the forest: yellow young, green mature, blue old, red partly burned",
    ),
    (
        Layers::Trees,
        "Trees: Douglas-fir orange, W. hemlock green, silver fir blue, redcedar red, \
         noble fir white, mt. hemlock purple, alder yellow, vine maple pink",
    ),
];

/// Red, green and blue as in a colour picker.
type Color = [u8; 3];

const ROCK_COLORS: [Color; ROCKS.len()] = [
    [0x80, 0x88, 0x8C],
    [0x40, 0x48, 0x58],
    [0xC0, 0x90, 0x80],
    [0xA0, 0x60, 0x40],
    [0xC0, 0x60, 0xB0],
    [0xE0, 0x20, 0x20],
    [0xE8, 0xC8, 0x30],
    [0x60, 0xB0, 0xD0],
    [0xF0, 0xF0, 0xE0],
];

/// In the order of `trees::SPECIES`.
const TREE_COLORS: [Color; KINDS] = [
    [0xE0, 0x80, 0x20],
    [0x30, 0xA0, 0x40],
    [0x30, 0x70, 0xE0],
    [0xC0, 0x28, 0x20],
    [0xF0, 0xF0, 0xF0],
    [0x90, 0x40, 0xC0],
    [0xF0, 0xE0, 0x30],
    [0xF0, 0x80, 0xB0],
];

/// The colours of all patches on a map.
pub fn colors(
    map: Layers,
    heights: &HeightMap,
    ground: &GroundMaps,
    undergrowth: &Undergrowth,
    pool: &Pool,
) -> Vec<[u8; 4]> {
    let side = ground.side();
    let mut colors = vec![[0, 0, 0, 255]; side * side];
    let mut each = |color: &(dyn Fn(usize, [i32; 2]) -> Color + Sync)| {
        pool.for_each_chunk(&mut colors, side, |z, row| {
            for (x, all) in row.iter_mut().enumerate() {
                let index = z * side + x;
                let is_water = ground.patches()[index].wetness == OPEN_WATER;
                let [r, g, b] = if is_water && map.needs_more_than_a_patch() {
                    [0xFF; 3]
                } else {
                    color(index, [x as i32, z as i32])
                };
                *all = [r, g, b, 255];
            }
        });
    };
    match map {
        // Without the trees and the small hollows, which only the floor knows.
        Layers::Damp => each(&|_, patch| {
            let [damp, _] = damp::of_patch(ground, patch);
            blend([0xC8, 0xA0, 0x50], [0x10, 0x40, 0xC0], (damp * 255.0) as u8)
        }),
        Layers::History => {
            let fires = forest::Fires::new();
            each(&|_, patch| {
                let history = fires.at(ground, patch);
                let part = |from: i32, to: i32| {
                    ((history.years - from) * 255 / (to - from)).clamp(0, 255) as u8
                };
                let mature = blend([0xF8, 0xF0, 0x40], [0x40, 0xB0, 0x40], part(50, 130));
                let old = blend(mature, [0x18, 0x30, 0x80], part(180, 450));
                let burned = history.partly_burned() * 3 / 4;
                blend(old, [0xE0, 0x30, 0x18], burned.min(255) as u8)
            });
        }
        Layers::Trees => {
            let mixes = forest::expected(heights, ground, pool);
            each(&|index, _| {
                // The most common ones count more, or all mixes would be brown.
                let weights = mixes[index].map(|much| much * much);
                let all = weights.iter().sum::<f32>().max(1e-6);
                std::array::from_fn(|part| {
                    let colors = TREE_COLORS.iter().zip(weights);
                    let sum: f32 = colors
                        .map(|(color, weight)| f32::from(color[part]) * weight)
                        .sum();
                    (sum / all) as u8
                })
            });
        }
        _ => each(&|index, _| color(map, &ground.patches()[index], undergrowth.patches()[index])),
    }
    colors
}

/// The colour of a patch on a map that needs to know nothing else. `undergrowth` is that of the
/// patch.
fn color(map: Layers, patch: &Patch, [shrubs, herbs]: [u8; 2]) -> Color {
    match map {
        Layers::Rock => ROCK_COLORS[usize::from(patch.rock)],
        Layers::Rockiness => blend([0x20, 0x30, 0x20], [0xFF; 3], patch.rockiness),
        Layers::Wetness if patch.wetness == OPEN_WATER => [0xFF; 3],
        Layers::Wetness => blend([0xC8, 0xA0, 0x50], [0x10, 0x40, 0xC0], patch.wetness),
        Layers::Speed if patch.speed == 0 => [0x28, 0x30, 0x28],
        Layers::Speed => blend(
            [0x10, 0x40, 0xC0],
            [0xFF; 3],
            (u32::from(patch.speed) * 255 / 100).min(255) as u8,
        ),
        Layers::Sunlight => blend([0x18, 0x10, 0x50], [0xFF, 0xE0, 0x40], patch.sunlight),
        Layers::Soil => blend([0xF0, 0xE8, 0xD8], [0x40, 0x1C, 0x08], patch.soil),
        Layers::Fertility => blend([0x90, 0x50, 0x30], [0x20, 0xC0, 0x30], patch.fertility),
        Layers::Cold => blend([0xD0, 0x60, 0x30], [0x60, 0xD0, 0xFF], patch.cold),
        Layers::Shrubs => blend([0x28, 0x18, 0x30], [0xFF, 0xD0, 0x40], twice(shrubs)),
        Layers::Herbs => blend([0x30, 0x20, 0x18], [0x60, 0xFF, 0x60], twice(herbs)),
        Layers::Damp | Layers::History | Layers::Trees => unreachable!("see `colors`"),
    }
}

/// 255 for twice the usual undergrowth.
fn twice(growth: u8) -> u8 {
    (i32::from(growth) * 255 / (2 * undergrowth::USUAL)).min(255) as u8
}

fn blend(from: Color, to: Color, amount: u8) -> Color {
    std::array::from_fn(|i| {
        let [from, to, amount] = [from[i], to[i], amount].map(i32::from);
        (from + (to - from) * amount / 255) as u8
    })
}

/// The land as it is today, before the baker wears it down.
#[cfg(test)]
pub fn today() -> (HeightMap, GroundMaps) {
    let heights = include_bytes!("../../../tools/baker/data/today.heights");
    let geology = include_bytes!("../../../tools/baker/data/today.geology");
    let map = crate::world::make_from(heights, jobs::background());
    let maps = make_with(geology, &map, jobs::background());
    (map, maps)
}

/// A place where the Forest Service measured the plants: see docs/GROUND_PLOTS.md.
#[cfg(test)]
pub struct Plot {
    /// Metres along x and z.
    pub at: [i32; 2],
    /// Their codes, and how much of the ground they cover, in percent.
    pub plants: Vec<(&'static str, f32)>,
}

#[cfg(test)]
pub fn plots() -> Vec<Plot> {
    let mut plots: Vec<Plot> = Vec::new();
    for line in include_str!("../../../tools/baker/data/plots.txt").lines() {
        let words: Vec<_> = line.split_whitespace().collect();
        if words[0] == "plot" {
            let at = [2, 3].map(|word| words[word].parse().expect("metres"));
            let plants = Vec::new();
            plots.push(Plot { at, plants });
        } else if let Some(plot) = plots.last_mut() {
            // 0 means that there was very little of it.
            let cover = words[1].parse::<f32>().expect("percent").max(0.2);
            plot.plants.push((words[0], cover));
        }
    }
    plots
}

#[cfg(test)]
mod tests {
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
    fn every_map_has_a_colour_for_every_patch() {
        let map = crate::world::make(jobs::background());
        let maps = make(&map, jobs::background());
        let undergrowth = undergrowth::make(&map, &maps, jobs::background());
        for (layer, name) in LAYERS {
            let colors = colors(layer, &map, &maps, &undergrowth, jobs::background());
            assert_eq!(colors.len(), maps.patches().len());
            let different: std::collections::HashSet<_> = colors.iter().collect();
            assert!(different.len() > 5, "{name}");
        }
    }

    /// Whether there is open water within 200 m of each of [`PLACES`].
    fn near_water(maps: &GroundMaps) -> [bool; 3] {
        PLACES.map(|place| {
            let [x, z] = place.at;
            let steps = || (-200..=200).step_by(sim::PATCH as usize);
            steps().any(|right| {
                steps().any(|down| {
                    let place = WorldPosition::from_metres(x + right, 0.0, z + down);
                    maps.at(&place).wetness == OPEN_WATER
                })
            })
        })
    }

    #[test]
    fn rivers_are_where_the_real_ones_are() {
        let (_, maps) = today();
        let [vault, springs, peak] = near_water(&maps);
        assert!(springs, "Bagby is beside the Hot Springs Fork");
        assert!(!vault && !peak);
    }

    /// Wetness can't be measured from a map, so real plants check it: 79 plots of the Forest
    /// Service, see docs/GROUND_PLOTS.md. A plot may be a few patches away from where the
    /// survey puts it, so this looks at the ground up to 48 m around it.
    #[test]
    fn plants_of_moist_ground_really_grow_where_it_is_wet() {
        // Goldthread, foamflower, vanilla leaf, bunchberry, beadlily and Solomon's seal.
        const MOIST: [&str; 6] = ["COLA3", "TITR", "ACTR", "COCA13", "CLUN2", "MAST4"];
        let (_, maps) = today();
        // The wetness of every plot, and how many of the plants it has.
        let mut plots: Vec<(u8, usize)> = (plots().into_iter())
            .map(|plot| {
                let mut around: Vec<u8> = (0..49)
                    .map(|index| [index % 7 - 3, index / 7 - 3].map(|at| at * 16))
                    .map(|[x, z]| [plot.at[0] + x, plot.at[1] + z])
                    .map(|[x, z]| maps.at(&WorldPosition::from_metres(x, 0.0, z)).wetness)
                    .collect();
                around.sort_unstable();
                let is_moist = |plant: &&(&str, f32)| MOIST.contains(&plant.0);
                (around[24], plot.plants.iter().filter(is_moist).count())
            })
            .collect();
        assert_eq!(plots.len(), 79);
        plots.sort_unstable();
        let plants = |plots: &[(u8, usize)]| {
            plots.iter().map(|plot| plot.1).sum::<usize>() as f32 / plots.len() as f32
        };
        let [dry, wet] = [plants(&plots[..26]), plants(&plots[53..])];
        println!("{dry:.2} of the 6 plants on dry ground, {wet:.2} on wet");
        assert!(wet > dry * 1.25, "{dry} {wet}");
    }

    #[test]
    fn the_big_rivers_stay_when_the_land_wears_down() {
        let map = crate::world::make(jobs::background());
        let maps = make(&map, jobs::background());
        // Small streams may move, like the one near the vault.
        let [_, springs, peak] = near_water(&maps);
        assert!(springs, "Bagby is beside the Hot Springs Fork");
        assert!(!peak);
    }

    #[test]
    fn places_have_the_rock_that_the_real_map_shows() {
        let map = crate::world::make(jobs::background());
        let maps = make(&map, jobs::background());
        let [_, springs, _] = PLACES.map(|place| {
            let [x, z] = place.at;
            WorldPosition::from_metres(x, 0.0, z)
        });
        // The hot springs come up through an old landslide.
        assert_eq!(unit_name(&maps, &springs), "Landslide deposits");
        // Every unit in the table is really on the map.
        for (name, _) in UNITS {
            assert!(
                read_map(GEOLOGICAL_MAP).0.any(|on_map| on_map == name),
                "{name}"
            );
        }
    }

    #[test]
    fn streams_run_at_real_speeds_and_bagby_is_warm() {
        let map = crate::world::make(jobs::background());
        let maps = make(&map, jobs::background());
        let mut speeds: Vec<u8> = (maps.patches().iter())
            .map(|patch| patch.speed)
            .filter(|speed| *speed > 0)
            .collect();
        speeds.sort_unstable();
        // Mountain streams on an average day: about walking pace at most.
        let [slow, middle, fast] = [1, 50, 99].map(|part| speeds[speeds.len() * part / 100]);
        assert!(slow >= 10 && (20..70).contains(&middle), "{slow} {middle}");
        assert!((50..200).contains(&fast), "{fast}");
        let [_, springs, _] = PLACES.map(|place| {
            let [x, z] = place.at;
            maps.at(&WorldPosition::from_metres(x, 0.0, z)).cold
        });
        assert!(springs < ORDINARY_COLD, "{springs}");
    }

    #[test]
    fn every_kind_of_ground_exists() {
        let map = crate::world::make(jobs::background());
        let maps = make(&map, jobs::background());
        let share = |choose: fn(&Patch) -> bool| {
            let chosen = maps.patches().iter().filter(|patch| choose(patch));
            chosen.count() as f32 / maps.patches().len() as f32
        };
        let shares: [f32; ROCKS.len()] = std::array::from_fn(|rock| {
            let count = (maps.patches().iter()).filter(|patch| usize::from(patch.rock) == rock);
            count.count() as f32 / maps.patches().len() as f32
        });
        assert!(shares.iter().all(|share| *share > 0.002), "{shares:?}");
        let [lava, .., slide, till, _] = shares;
        assert!(lava > 0.25, "{lava}");
        // On the real map 23% and 12%, less what is too steep for them.
        assert!((0.19..0.24).contains(&slide), "{slide}");
        assert!((0.09..0.13).contains(&till), "{till}");
        let water = share(|patch| patch.wetness == OPEN_WATER);
        assert!((0.005..0.03).contains(&water), "{water}");
        let cliffs = share(|patch| patch.rockiness > 128);
        assert!((0.002..0.1).contains(&cliffs), "{cliffs}");
        let deep = share(|patch| patch.soil >= 80);
        assert!((0.4..0.9).contains(&deep), "{deep}");
    }

    /// Beds of rock lie nearly level across a hillside, so finding an outcrop is
    /// a clue to where the next one is: stay in the same formation, and keep
    /// the same height above the beds, which means following their tilt. It
    /// doesn't tell how bare the rock is there: that depends on how steep the
    /// ground is.
    #[test]
    fn a_band_of_rock_can_be_followed_along_a_hillside() {
        const AWAY: i32 = 100;
        let map = crate::world::make(jobs::background());
        let maps = make(&map, jobs::background());
        // The patch, its height above a tilted bed, and its formation.
        let at = |x: i32, z: i32| {
            let place = WorldPosition::from_metres(x, 0.0, z);
            let raised = (x * TILT[0] + z * TILT[1]) as f32 / 1000.0;
            let height = map.height_at(&place) - raised;
            (maps.at(&place), height, unit_name(&maps, &place))
        };
        let layered =
            |name| (UNITS.iter()).any(|(unit, rock)| *unit == name && rock.beds.is_some());
        let (mut pairs, mut along) = (0, 0);
        let (mut uphill, mut across) = (0, 0);
        for x in (500..14_500).step_by(100) {
            for z in (500..14_500).step_by(100) {
                let (here, height, formation) = at(x, z);
                // Landslides and till are the same all through, so they would
                // match without proving anything.
                if !layered(formation) || is_loose(here.rock) {
                    continue;
                }
                let off = |(_, found, _): &(Patch, f32, &str)| (found - height).abs();
                let moved = at(x + AWAY, z);
                let level = (-AWAY..=AWAY)
                    .step_by(16)
                    .map(|down| at(x + AWAY, z + down))
                    .min_by(|a, b| off(a).total_cmp(&off(b)))
                    .expect("there are places to look");
                if off(&level) > 5.0 || off(&moved) < 20.0 {
                    continue;
                }
                if level.2 == formation {
                    pairs += 1;
                    along += i32::from(level.0.rock == here.rock);
                }
                if moved.2 == formation {
                    uphill += 1;
                    across += i32::from(moved.0.rock == here.rock);
                }
            }
        }
        assert!(
            pairs > 100 && uphill > 100,
            "only {pairs} and {uphill} places"
        );
        // Following the bed keeps the rock; walking uphill loses it.
        assert!(along * 10 > pairs * 8, "{along} of {pairs}");
        assert!(
            along * uphill * 10 > across * pairs * 13,
            "{along} of {pairs} along, {across} of {uphill} uphill"
        );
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
            speed: 90,
        };
        // `every_map_has_a_colour_for_every_patch` checks the others.
        for (map, name) in LAYERS
            .into_iter()
            .filter(|(map, _)| !map.needs_more_than_a_patch())
        {
            assert_ne!(
                color(map, &dry, [20; 2]),
                color(map, &full, [90; 2]),
                "{name}"
            );
        }
        assert!(describe(&full)[0].starts_with("basalt lava, 100%"));
    }
}
