//! What the ground is like in every patch of the world: its rock, stones,
//! water, sunlight and soil. Plants are placed by reading these maps.
//!
//! Everything follows from the shape of the ground and a geological map.
//! All the maths uses whole numbers, for the same reason as in `noise.rs`.

use ecs::{TILE_SIZE, WorldPosition};
use jobs::Pool;

use crate::{
    erosion::{RAIN, spread_water},
    height_map::{HeightMap, SPACING},
    noise::{Hills, Noise, STEPS_PER_METRE},
};

/// How wide a patch is, in metres.
pub const PATCH: i32 = 16;

/// Heights from one side of a patch to the other.
const HEIGHTS_ACROSS: usize = (PATCH / SPACING) as usize;

/// The ground in one patch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Patch {
    /// Which of [`Geology::rocks`] is underneath.
    pub rock: u8,
    /// How much of the surface is bare rock, boulders and rubble: 255 is all.
    pub rockiness: u8,
    /// From 0, the driest ridge, to [`OPEN_WATER`].
    pub wetness: u8,
    /// Direct sunlight over a whole year, without clouds or trees.
    /// [`FLAT_SUNLIGHT`] is what flat, open ground gets.
    pub sunlight: u8,
    /// Average soil depth in centimetres, at most 250.
    pub soil: u8,
    /// How well plants can feed here: 255 is best.
    pub fertility: u8,
    /// How cold the ground gets on a still night, compared to the slopes
    /// around it. [`ORDINARY_COLD`] is an ordinary slope; more is a frost
    /// hollow, less is a warm, airy site.
    pub cold: u8,
    /// How fast the water runs, in centimetres per second. 0 where there is no
    /// [`OPEN_WATER`].
    pub speed: u8,
}

/// The wetness of streams and rivers. Nothing else gets this value.
pub const OPEN_WATER: u8 = 255;
/// The wettest that ground without open water gets.
pub const SOAKED: i32 = 240;
pub const FLAT_SUNLIGHT: u8 = 128;
/// What an ordinary slope gets for [`Patch::cold`].
pub const ORDINARY_COLD: u8 = 64;

/// Ground above a point before a stream runs there all year, in patches:
/// 25 hectares.
const STREAM: u32 = 250_000 / (PATCH * PATCH) as u32;

/// A kind of rock.
#[derive(Clone, Copy, Debug)]
pub struct Rock {
    /// Hard rock (255) stands out as cliffs and leaves thin, stony soil. Soft
    /// rock (0) crumbles into deep soil.
    pub hardness: u8,
    /// How much plant food it gives off as it crumbles.
    pub nutrients: u8,
    /// Not solid rock but rubble, gravel or clay lying on top of it.
    pub loose: bool,
}

/// One kind of area on a geological map.
#[derive(Clone, Copy, Debug)]
pub struct Unit {
    /// Which of [`Geology::rocks`] it mostly is.
    pub rock: u8,
    /// Other rock in between, too thin to be on the map.
    pub beds: Option<Beds>,
}

/// Layers of another rock that come back at regular heights.
#[derive(Clone, Copy, Debug)]
pub struct Beds {
    /// Which of [`Geology::rocks`] they are.
    pub rock: u8,
    /// Metres from the middle of one bed up to the middle of the next.
    pub every: i32,
    /// How thick a bed is, in metres.
    pub thickness: i32,
}

/// The rock under the world.
#[derive(Clone, Copy, Debug)]
pub struct Geology<'a> {
    pub rocks: &'a [Rock],
    pub units: &'a [Unit],
    /// Which of `units` is at the surface of each patch, row after row.
    pub surface: &'a [u8],
    /// Which one is there without the loose ground on top.
    pub beneath: &'a [u8],
    /// How many metres the beds rise per kilometre along x and z.
    pub tilt: [i32; 2],
    /// How uneven the beds are.
    pub unevenness: Hills,
    pub hot_springs: &'a [HotSpring],
}

/// The rock at any depth, not only at the surface.
pub struct Bedrock<'a> {
    pub geology: Geology<'a>,
    unevenness: Noise,
}

impl<'a> Bedrock<'a> {
    pub fn new(geology: Geology<'a>, seed: u64) -> Self {
        Self {
            unevenness: Noise::new(seed, &geology.unevenness),
            geology,
        }
    }

    /// Which of [`Geology::rocks`] is in `unit` at a place, both in metres, and
    /// a height in steps of 1 / [`STEPS_PER_METRE`] m. The beds are `thinner`
    /// metres thinner than usual.
    pub fn rock(&self, unit: u8, [east, south]: [i32; 2], height: i32, thinner: i32) -> u8 {
        let unit = &self.geology.units[usize::from(unit)];
        let Some(beds) = unit.beds else {
            return unit.rock;
        };
        let [tilt_x, tilt_z] = self.geology.tilt;
        // Metres times 1024 divided by 1000 m.
        let tilt = (i64::from(east) * i64::from(tilt_x) + i64::from(south) * i64::from(tilt_z))
            * i64::from(STEPS_PER_METRE)
            / 1000;
        let raised = tilt as i32 + self.unevenness.height(east, south);
        let height = (height - raised) / STEPS_PER_METRE;
        let from_middle = (height.rem_euclid(beds.every) - beds.every / 2).abs();
        let half = (beds.thickness - thinner).clamp(0, beds.thickness * 2) / 2;
        if from_middle < half {
            beds.rock
        } else {
            unit.rock
        }
    }
}

/// Loose ground slides off slopes steeper than this, in percent: 35 degrees.
const LOOSE_LIES: i32 = 70;

/// How far to look along the hillside to tell a cliff or a bench from an even
/// slope, in patches: 80 m to every side.
const HILLSIDE: i32 = 5;

/// A place of the sun in the sky.
#[derive(Clone, Copy, Debug)]
pub struct Sun {
    /// The direction to it: along x, up, and along z. In steps of 1/4096.
    pub towards: [i32; 3],
    /// How much of the year it stands for, compared to the others.
    pub weight: i32,
}

/// The weather of a whole year.
#[derive(Clone, Copy, Debug)]
pub struct Climate<'a> {
    /// Places of the sun, spread evenly over the year's daylight.
    pub suns: &'a [Sun],
    /// How much of the rain and snow ends up in streams: litres per second from
    /// every square kilometre, on average.
    pub runoff: u32,
}

/// Hot water coming out of the ground.
#[derive(Clone, Copy, Debug)]
pub struct HotSpring {
    /// Metres along x and z.
    pub at: [i32; 2],
    /// How far away the ground is still warmer, in metres.
    pub reach: i32,
}

/// How much less cold the ground beside a spring gets, see [`Patch::cold`].
const SPRING_WARMTH: i32 = 200;
/// The same for a patch that is all fast water.
const WATER_WARMTH: i32 = 110;
/// How much of that is left 0, 1, 2 and 3 patches away, in percent.
const WARMTH_LEFT: [i32; 4] = [100, 45, 18, 6];
/// Banks this high above the water, in metres, don't feel it any more.
const HIGH_BANK: i32 = 16;

/// How far cold air is counted as sliding downhill from, in patches: 320 m.
const BASIN: i32 = 20;

/// Rocky and less rocky places on otherwise equal slopes.
const STONES: Hills = Hills {
    widest_log2: 7,
    strength: 100,
    roughness: 70,
    octaves: 3,
};

/// How far away to look for hills that hide the sun, in patches. Further away
/// they have to be bigger to matter, so the gaps grow.
const SHADOW_STEPS: [i32; 14] = [1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128];

/// The ground in every patch of the world.
pub struct GroundMaps {
    /// Row after row: x changes fastest, then z.
    patches: Vec<Patch>,
    side: usize,
}

impl GroundMaps {
    /// Works out the maps for `map`. The result doesn't depend on the number of
    /// threads in `pool`.
    pub fn new(
        map: &HeightMap,
        bedrock: &Bedrock,
        climate: &Climate,
        seed: u64,
        pool: &Pool,
    ) -> Self {
        let geology = &bedrock.geology;
        let side = (map.side() - 1) / HEIGHTS_ACROSS;
        assert_eq!(geology.surface.len(), side * side, "one unit per patch");
        assert_eq!(geology.beneath.len(), side * side, "one unit per patch");
        let mut heights = vec![0; side * side];
        pool.for_each_chunk(&mut heights, side, |z, row| {
            for (x, height) in row.iter_mut().enumerate() {
                *height = average_height(map, x, z);
            }
        });
        let suns = climate.suns;
        let mut builder = Builder {
            speed: Vec::new(),
            mild: Vec::new(),
            side,
            water: spread_water(side, &heights, STREAM),
            highest: heights.iter().copied().max().unwrap_or(0),
            heights,
            bedrock,
            suns,
            sun_on_flat: suns.iter().map(|sun| sun.weight * sun.towards[1]).sum(),
            stones: Noise::new(!seed, &STONES),
        };
        (builder.speed, builder.mild) = builder.running_water(climate.runoff);
        let mut patches = vec![Patch::default(); side * side];
        pool.for_each_chunk(&mut patches, side, |z, row| {
            for (x, patch) in row.iter_mut().enumerate() {
                *patch = builder.patch(x as i32, z as i32);
            }
        });
        Self { patches, side }
    }

    /// All patches, row after row: x changes fastest, then z.
    pub fn patches(&self) -> &[Patch] {
        &self.patches
    }

    /// How many patches there are along each side.
    pub fn side(&self) -> usize {
        self.side
    }

    /// The patch at a position. Beyond the edge, the one at the edge.
    pub fn at(&self, position: &WorldPosition) -> Patch {
        self.patches[self.index(position)]
    }

    /// Which of [`Self::patches`] that is.
    pub fn index(&self, position: &WorldPosition) -> usize {
        let tile = position.tile();
        let local = position.local();
        let index = |tile: i32, local: f32| {
            let per_tile = i64::from(TILE_SIZE as i32 / PATCH);
            let index = i64::from(tile) * per_tile + (local / PATCH as f32) as i64;
            index.clamp(0, self.side as i64 - 1) as usize
        };
        index(tile[1], local[2]) * self.side + index(tile[0], local[0])
    }

    /// One number that changes if any patch does (FNV-1a).
    pub fn hash(&self) -> u64 {
        let bytes = self.patches.iter().flat_map(|patch| {
            [
                patch.rock,
                patch.rockiness,
                patch.wetness,
                patch.sunlight,
                patch.soil,
                patch.fertility,
                patch.cold,
                patch.speed,
            ]
        });
        bytes.fold(0xCBF2_9CE4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3)
        })
    }
}

/// In steps of 1 / [`STEPS_PER_METRE`] m.
fn average_height(map: &HeightMap, x: usize, z: usize) -> i32 {
    let points = HEIGHTS_ACROSS + 1;
    let mut sum = 0;
    for row in 0..points {
        let start = (z * HEIGHTS_ACROSS + row) * map.side() + x * HEIGHTS_ACROSS;
        for height in &map.heights()[start..start + points] {
            // Exact: heights are stored in these steps.
            sum += (height * STEPS_PER_METRE as f32) as i64;
        }
    }
    (sum / (points * points) as i64) as i32
}

struct Builder<'a> {
    side: usize,
    /// The average height of every patch.
    heights: Vec<i32>,
    highest: i32,
    /// See [`spread_water`].
    water: Vec<u32>,
    /// See [`Patch::speed`].
    speed: Vec<u8>,
    /// How much water takes away from the night's cold in every patch.
    mild: Vec<u8>,
    bedrock: &'a Bedrock<'a>,
    suns: &'a [Sun],
    /// What flat, open ground gets from all of `suns`.
    sun_on_flat: i32,
    stones: Noise,
}

/// The shape of the ground around a patch.
struct Shape {
    /// How much the ground rises along x and z, in steps of 1/1024.
    rise: [i32; 2],
    /// How steep it is, in percent.
    steepness: i32,
    /// How far the patch is below the ground around it, in centimetres.
    /// Negative on ridges.
    hollow: i32,
    /// How far it is below the land within [`BASIN`] patches, in metres.
    /// Negative on ridges, and about 0 on an even slope, where the land above
    /// makes up for the land below.
    basin: i32,
}

impl Builder<'_> {
    fn height(&self, x: i32, z: i32) -> i32 {
        let last = self.side as i32 - 1;
        self.heights[z.clamp(0, last) as usize * self.side + x.clamp(0, last) as usize]
    }

    fn patch(&self, x: i32, z: i32) -> Patch {
        let shape = self.shape(x, z);
        let rock = self.rock(x, z, shape.steepness);
        let kind = &self.bedrock.geology.rocks[usize::from(rock)];
        let sunlight = self.sunlight(x, z, shape.rise);
        let water = self.water[z as usize * self.side + x as usize];

        let hardness = i32::from(kind.hardness);
        // From about -70 to 70.
        let stones = self.stones.height(x * PATCH, z * PATCH) / STEPS_PER_METRE;
        // Starts at a slope of 40% for the hardest rock and 80% for the
        // softest. Ridges are swept clean, hollows collect soil.
        let bare = (shape.steepness - 80) * 4 + hardness * 160 / 255 + stones
            - shape.hollow.clamp(-200, 200) / 5;
        let rockiness = bare.clamp(0, 255);
        let wetness = wetness(water, &shape, sunlight, rockiness);

        // Rock crumbles into soil fastest where it is wet, and barely at all
        // where it is dry. That is chemical weathering, and it is why the same
        // rock carries deep soil in one place and almost none in another.
        let weathering = 160 + i32::from(wetness.min(SOAKED as u8)) * 95 / SOAKED;
        let washed_in = (shape.hollow / 4).clamp(-50, 100);
        let deep = 90 + (255 - hardness) * 80 / 255 + washed_in + stones / 4 - shape.steepness / 2;
        // Bare rock is the part with no soil on it at all.
        let soil = (deep * weathering / 255 * (255 - rockiness * 3 / 4) / 255).clamp(5, 250);

        // Roots need about 80 cm. Dry ground feeds plants badly, and in soaked
        // ground the roots can't breathe.
        let depth = soil.min(80) * 255 / 80;
        let moisture = match i32::from(wetness) {
            dry @ ..120 => 100 + dry * 155 / 120,
            wet @ 180.. => 255 - (wet - 180) * 2,
            _ => 255,
        };
        let fertility = i32::from(kind.nutrients) * depth / 255 * moisture / 255;
        Patch {
            cold: self.cold(x, z, &shape, wetness, sunlight) as u8,
            speed: self.speed[z as usize * self.side + x as usize],
            rock,
            rockiness: rockiness as u8,
            wetness,
            sunlight: sunlight as u8,
            soil: soil as u8,
            fertility: fertility as u8,
        }
    }

    fn shape(&self, x: i32, z: i32) -> Shape {
        let height = |right: i32, down: i32| self.height(x + right, z + down);
        // Height steps are 1/1024 m, so dividing by metres gives 1/1024.
        let rise = [
            (height(1, 0) - height(-1, 0)) / (2 * PATCH),
            (height(0, 1) - height(0, -1)) / (2 * PATCH),
        ];
        let steep = rise.map(|rise| i64::from(rise) * i64::from(rise));
        let around = [
            (2, 0),
            (-2, 0),
            (0, 2),
            (0, -2),
            (2, 2),
            (-2, -2),
            (2, -2),
            (-2, 2),
        ];
        let sum: i64 = (around.iter())
            .map(|(right, down)| i64::from(height(*right, *down)))
            .sum();
        let hollow = sum / 8 - i64::from(height(0, 0));
        // Cold air slides downhill and collects, so this asks the same
        // question as `hollow` but over a whole hillside.
        let ring: i64 = (around.iter())
            .map(|(right, down)| i64::from(height(right * BASIN / 2, down * BASIN / 2)))
            .sum();
        Shape {
            basin: ((ring / 8 - i64::from(height(0, 0))) / i64::from(STEPS_PER_METRE)) as i32,
            rise,
            steepness: ((steep[0] + steep[1]).isqrt() * 100 / 1024) as i32,
            hollow: (hollow * 100 / i64::from(STEPS_PER_METRE)) as i32,
        }
    }

    /// See [`Patch::cold`]. On a still, clear night the ground cools the air
    /// touching it, that air slides downhill, and it ends up in hollows and
    /// valley floors. Shaded, damp ground starts the night colder. Water that
    /// runs past keeps its banks milder.
    fn cold(&self, x: i32, z: i32, shape: &Shape, wetness: u8, sunlight: i32) -> i32 {
        // Full effect once the hillside around stands 60 m higher. Ridges,
        // which the air flows over, get the opposite.
        let pooling = shape.basin.clamp(-20, 60) * 150 / 60;
        // Damp ground and shade start the night colder than usual.
        let damp = (i32::from(wetness.min(SOAKED as u8)) - 120) * 30 / 120;
        let shade = (i32::from(FLAT_SUNLIGHT) - sunlight).clamp(-30, 30);
        // A patch that sticks out into moving air never gets a frost pool.
        let airy = shape.hollow.clamp(-150, 0) / 5;
        let mild = i32::from(self.mild[z as usize * self.side + x as usize]);
        // A stream isn't damp ground that cools down.
        let damp = if wetness == OPEN_WATER { 0 } else { damp };
        (i32::from(ORDINARY_COLD) + pooling + damp + shade + airy - mild).clamp(0, 255)
    }

    /// How fast every stream runs, and how much milder the nights are because of
    /// it and of the hot springs.
    fn running_water(&self, runoff: u32) -> (Vec<u8>, Vec<u8>) {
        let mut speed = vec![0; self.water.len()];
        let mut mild = vec![0; self.water.len()];
        let side = self.side as i32;
        for (index, water) in self.water.iter().enumerate() {
            if *water < STREAM * RAIN {
                continue;
            }
            let (x, z) = (index as i32 % side, index as i32 / side);
            let stream = Stream {
                // One patch gives `runoff` * PATCH * PATCH / 1000 millilitres.
                flow: (u64::from(*water) * u64::from(runoff) * (PATCH * PATCH) as u64
                    / (1000 * u64::from(RAIN)))
                .max(1) as u32,
                slope: self.stream_slope(index),
                hardness: self.bed_hardness(x, z),
            };
            speed[index] = stream.speed().clamp(1, 255) as u8;
            let warmth = stream.warmth();
            let level = self.height(x, z);
            let reach = WARMTH_LEFT.len() as i32 - 1;
            for down in -reach..=reach {
                for right in -reach..=reach {
                    let (there_x, there_z) = (x + right, z + down);
                    if !(0..side).contains(&there_x) || !(0..side).contains(&there_z) {
                        continue;
                    }
                    let away = (right * right + down * down).isqrt().min(reach);
                    let bank = (self.height(there_x, there_z) - level) / STEPS_PER_METRE;
                    let low = (HIGH_BANK - bank.max(0)).max(0);
                    let left = warmth * WARMTH_LEFT[away as usize] * low / (100 * HIGH_BANK);
                    let there = &mut mild[(there_z * side + there_x) as usize];
                    // The nearest or strongest water counts, not the sum: it
                    // can't get warmer than the water.
                    *there = (*there).max(left as u8);
                }
            }
        }
        for spring in self.bedrock.geology.hot_springs {
            let patches = |metres: i32| (metres / PATCH).clamp(0, side - 1);
            let [columns, rows] = spring
                .at
                .map(|at| patches(at - spring.reach)..=patches(at + spring.reach));
            for z in rows {
                for x in columns.clone() {
                    let from = [x, z].map(|along| along * PATCH + PATCH / 2);
                    let square = |axis: usize| (from[axis] - spring.at[axis]).pow(2);
                    let away = (square(0) + square(1)).isqrt();
                    let left = SPRING_WARMTH * (spring.reach - away).max(0) / spring.reach;
                    let there = &mut mild[(z * side + x) as usize];
                    *there = (*there).max(left as u8);
                }
            }
        }
        (speed, mild)
    }

    /// How much a stream drops over the next 5 patches, in 1/1000. One patch
    /// alone would show steps that are only in the measurement.
    fn stream_slope(&self, start: usize) -> i32 {
        let side = self.side as i32;
        let (mut at, mut far) = (start, 0);
        for _ in 0..5 {
            let (x, z) = (at as i32 % side, at as i32 / side);
            let near = (-1..=1).flat_map(|down| (-1..=1).map(move |right| (right, down)));
            let inside = near.filter(|(right, down)| {
                (0..side).contains(&(x + right)) && (0..side).contains(&(z + down))
            });
            // There is always more water further down.
            let next = inside
                .map(|(right, down)| ((z + down) * side + x + right, right * down != 0))
                .max_by_key(|(there, _)| (self.water[*there as usize], -there));
            let (there, diagonal) = next.expect("the patch itself is one of them");
            if self.water[there as usize] <= self.water[at] {
                break;
            }
            far += if diagonal { PATCH * 1414 / 1000 } else { PATCH };
            at = there as usize;
        }
        if far == 0 {
            return FLATTEST;
        }
        let drop = i64::from(self.heights[start] - self.heights[at]);
        let slope = drop * 1000 / i64::from(far * STEPS_PER_METRE);
        (slope as i32).clamp(FLATTEST, 1000)
    }

    /// How hard the rock is that the boulders in a stream are made of.
    fn bed_hardness(&self, x: i32, z: i32) -> i32 {
        let steepness = self.shape(x, z).steepness;
        let rock = self.rock(x, z, steepness);
        i32::from(self.bedrock.geology.rocks[usize::from(rock)].hardness)
    }

    /// The map says which unit is here. What it is too coarse for, the shape of
    /// the ground decides.
    fn rock(&self, x: i32, z: i32, steepness: i32) -> u8 {
        let geology = &self.bedrock.geology;
        let index = z as usize * self.side + x as usize;
        let mut unit = geology.surface[index];
        let mostly = geology.units[usize::from(unit)].rock;
        if geology.rocks[usize::from(mostly)].loose && steepness > LOOSE_LIES {
            unit = geology.beneath[index];
        }
        // Hard rock stands out as cliffs, and softer rock wears back into
        // benches. So where it is steeper than the hillside around it, the bed
        // is thinner than usual, and where it is flatter, thicker.
        let stands_out = steepness - self.hillside(x, z);
        let place = [x * PATCH, z * PATCH];
        self.bedrock
            .rock(unit, place, self.height(x, z), stands_out)
    }

    /// How steep the hillside around a patch is as a whole, in percent.
    fn hillside(&self, x: i32, z: i32) -> i32 {
        let rise = [[HILLSIDE, 0], [0, HILLSIDE]].map(|[right, down]| {
            let drop = self.height(x + right, z + down) - self.height(x - right, z - down);
            i64::from(drop / (2 * HILLSIDE * PATCH))
        });
        ((rise[0] * rise[0] + rise[1] * rise[1]).isqrt() * 100 / 1024) as i32
    }

    fn sunlight(&self, x: i32, z: i32, rise: [i32; 2]) -> i32 {
        let square = |number: i32| i64::from(number) * i64::from(number);
        let length = (square(1024) + square(rise[0]) + square(rise[1])).isqrt() as i32;
        let sum: i32 = (self.suns.iter())
            .map(|sun| {
                let [east, up, south] = sun.towards;
                // How squarely the light hits the ground, in 1/4096.
                let facing = (up * 1024 - east * rise[0] - south * rise[1]) / length;
                if facing <= 0 || self.is_shaded(x, z, sun.towards) {
                    0
                } else {
                    facing * sun.weight
                }
            })
            .sum();
        (sum * i32::from(FLAT_SUNLIGHT) / self.sun_on_flat).min(255)
    }

    /// Whether other ground hides the sun.
    fn is_shaded(&self, x: i32, z: i32, [east, up, south]: [i32; 3]) -> bool {
        let here = self.height(x, z);
        let last = self.side as i32 - 1;
        for step in SHADOW_STEPS {
            let ray = here + step * PATCH * up / 4;
            let nearest = |along: i32| (along * step + 2048) >> 12;
            let (there_x, there_z) = (x + nearest(east), z + nearest(south));
            let outside = !(0..=last).contains(&there_x) || !(0..=last).contains(&there_z);
            if ray > self.highest || outside {
                return false;
            }
            if self.height(there_x, there_z) > ray {
                return true;
            }
        }
        false
    }
}

/// The least that a stream drops, in 1/1000.
const FLATTEST: i32 = 2;

/// Water in its bed, on an average day.
#[derive(Clone, Copy, Debug)]
struct Stream {
    /// Millilitres per second.
    flow: u32,
    /// Metres down for every 1000 m along.
    slope: i32,
    /// See [`Rock::hardness`].
    hardness: i32,
}

impl Stream {
    /// How wide it is, in centimetres: 8 m for one cubic metre per second, and
    /// twice as wide for four times the water. That is usual for mountain
    /// streams.
    fn width(&self) -> i32 {
        (u64::from(self.flow) * 800 * 800 / 1_000_000).isqrt() as i32
    }

    /// How fast it runs, in centimetres per second.
    ///
    /// This is Manning's equation: water runs faster when it is deep and when
    /// its bed is steep, and slower over a rough bed. In steep streams the bed
    /// is all boulders and steps, so they aren't much faster than gentle ones.
    /// How deep the water is follows from the width.
    fn speed(&self) -> i32 {
        // In 1/1000: 35 is gravel. Hard rock leaves big boulders.
        let rough = 35 + self.hardness * 25 / 255 + self.slope.min(250);
        // Powers, by adding up logarithms in steps of 1/256. That way there is
        // no rounding that could differ between machines. For a stream that is
        // 8 * flow^0.5 wide, Manning's equation becomes
        // 8^-0.4 * flow^0.2 * slope^0.3 * rough^-0.6, in m and s.
        let part = |number: i32, unit: u32| log2(number.max(1) as u32) - log2(unit);
        let sum = 2 * part(self.flow as i32, 1_000_000) + 3 * part(self.slope, 1000)
            - 6 * part(rough, 1000)
            - 4 * part(8, 1);
        power_of_2(sum / 10 + log2(100))
    }

    /// How much less cold a patch gets that it runs through.
    ///
    /// The water has the warmth of the ground it came from, and there is always
    /// more of it coming. The more of the patch it covers, the more it gives off.
    /// Fast water stirs its warmth up to the surface, slow water keeps half of it.
    fn warmth(&self) -> i32 {
        let covered = self.width().min(PATCH * 100);
        let stirred = 50 + self.speed().min(100) / 2;
        WATER_WARMTH * covered / (PATCH * 100) * stirred / 100
    }
}

/// Wet where a lot of water arrives and little of it runs off: the
/// "topographic wetness index" of water scientists. Sunny slopes dry out more,
/// and so does bare rock, which has no soil to hold water and sheds the rain
/// that falls on it.
fn wetness(water: u32, shape: &Shape, sunlight: i32, rockiness: i32) -> u8 {
    if water >= STREAM * RAIN {
        return OPEN_WATER;
    }
    // Each doubling of the water, or halving of the slope, adds 256.
    let index =
        log2(water) - log2(RAIN) + log2(100 * RAIN) - log2(shape.steepness.max(2) as u32 * RAIN);
    let sun = (sunlight - i32::from(FLAT_SUNLIGHT)) / 4;
    let shed = rockiness * 60 / 255;
    (index * 20 / 256 - sun - shed).clamp(0, SOAKED) as u8
}

/// The logarithm in steps of 1/256. Straight lines between powers of two.
fn log2(number: u32) -> i32 {
    let whole = number.ilog2();
    let rest = (u64::from(number) << 8 >> whole) as i32 - 256;
    whole as i32 * 256 + rest
}

/// Undoes [`log2`], rounded down.
fn power_of_2(steps: i32) -> i32 {
    if steps < 0 {
        return 0;
    }
    let (whole, rest) = (steps / 256, i64::from(steps % 256));
    (((256 + rest) << whole) >> 8) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Patches along each side of [`hills`].
    const SIDE: usize = 128;

    /// Soft, hard, loose, and hard with soft beds.
    const UNITS: [Unit; 4] = [
        Unit {
            rock: 0,
            beds: None,
        },
        Unit {
            rock: 1,
            beds: None,
        },
        Unit {
            rock: 2,
            beds: None,
        },
        Unit {
            rock: 1,
            beds: Some(Beds {
                rock: 0,
                every: 40,
                thickness: 20,
            }),
        },
    ];

    const fn geology<'a>(surface: &'a [u8], beneath: &'a [u8]) -> Geology<'a> {
        Geology {
            rocks: &[
                Rock {
                    hardness: 0,
                    nutrients: 200,
                    loose: false,
                },
                Rock {
                    hardness: 255,
                    nutrients: 200,
                    loose: false,
                },
                Rock {
                    hardness: 0,
                    nutrients: 200,
                    loose: true,
                },
            ],
            units: &UNITS,
            surface,
            beneath,
            tilt: [0, 0],
            unevenness: Hills {
                widest_log2: 9,
                strength: 20,
                roughness: 50,
                octaves: 2,
            },
            hot_springs: &[],
        }
    }

    /// Soft and hard rock in squares of 256 m, like a chessboard.
    fn chessboard() -> Vec<u8> {
        let square = |index: usize| (index % SIDE / 16 + index / SIDE / 16) % 2;
        (0..SIDE * SIDE).map(|index| square(index) as u8).collect()
    }

    /// At noon halfway up in the south, and low in the east and west.
    const SUNS: [Sun; 3] = [
        Sun {
            towards: [0, 2896, 2896],
            weight: 2,
        },
        Sun {
            towards: [3784, 1567, 0],
            weight: 1,
        },
        Sun {
            towards: [-3784, 1567, 0],
            weight: 1,
        },
    ];

    const CLIMATE: Climate = Climate {
        suns: &SUNS,
        runoff: 50,
    };

    fn hills() -> HeightMap {
        let hills = Hills {
            widest_log2: 10,
            strength: 500,
            roughness: 45,
            octaves: 6,
        };
        HeightMap::generate(11, &hills, 8, &Pool::new("test", 2))
    }

    fn maps(map: &HeightMap, threads: usize) -> GroundMaps {
        let rock = chessboard();
        let pool = Pool::new("test", threads);
        GroundMaps::new(
            map,
            &Bedrock::new(geology(&rock, &rock), 5),
            &CLIMATE,
            5,
            &pool,
        )
    }

    /// The average of `value` over the patches that `choose` picks.
    fn average(
        maps: &GroundMaps,
        value: impl Fn(&Patch) -> u8,
        choose: impl Fn(usize, &Patch) -> bool,
    ) -> f32 {
        let chosen = maps.patches().iter().enumerate();
        let values: Vec<f32> = chosen
            .filter(|(index, patch)| choose(*index, patch))
            .map(|(_, patch)| f32::from(value(patch)))
            .collect();
        assert!(values.len() > 50, "only {}", values.len());
        values.iter().sum::<f32>() / values.len() as f32
    }

    #[test]
    fn same_seed_gives_the_same_maps_whatever_the_threads() {
        let map = hills();
        let hashes = [1, 2, 5].map(|threads| maps(&map, threads).hash());
        assert_eq!(hashes, [hashes[0]; 3]);
        let rock = chessboard();
        let pool = Pool::new("test", 2);
        let other = GroundMaps::new(
            &map,
            &Bedrock::new(geology(&rock, &rock), 6),
            &CLIMATE,
            6,
            &pool,
        );
        assert_ne!(other.hash(), hashes[0]);
    }

    #[test]
    fn slopes_that_face_the_sun_get_more_of_it() {
        let map = hills();
        let maps = maps(&map, 2);
        let side = maps.side();
        // How much the ground falls towards the south.
        let falls = |index: usize| {
            let height = |z: usize| average_height(&map, index % side, z);
            let z = index / side;
            height(z.saturating_sub(1)) - height((z + 1).min(side - 1))
        };
        let steep = 8 * STEPS_PER_METRE;
        let south = average(
            &maps,
            |patch| patch.sunlight,
            |index, _| falls(index) > steep,
        );
        let north = average(
            &maps,
            |patch| patch.sunlight,
            |index, _| falls(index) < -steep,
        );
        let flat = f32::from(FLAT_SUNLIGHT);
        assert!(south > flat && flat > north, "{south} {north}");
    }

    #[test]
    fn hard_rock_is_barer_and_has_thinner_soil() {
        let maps = maps(&hills(), 2);
        let bare = |rock| {
            average(
                &maps,
                |patch| patch.rockiness,
                |_, patch| patch.rock == rock,
            )
        };
        let soil = |rock| average(&maps, |patch| patch.soil, |_, patch| patch.rock == rock);
        assert!(bare(1) > bare(0), "{} {}", bare(1), bare(0));
        assert!(soil(1) < soil(0), "{} {}", soil(1), soil(0));
    }

    #[test]
    fn loose_ground_slides_off_steep_slopes() {
        let map = hills();
        let (loose, solid) = (vec![2; SIDE * SIDE], vec![1; SIDE * SIDE]);
        let pool = Pool::new("test", 2);
        let bedrock = Bedrock::new(geology(&loose, &solid), 5);
        let maps = GroundMaps::new(&map, &bedrock, &CLIMATE, 5, &pool);
        let shown = |rock| maps.patches().iter().filter(|p| p.rock == rock).count();
        assert!(shown(1) > 50 && shown(2) > shown(1));
        assert_eq!(shown(1) + shown(2), SIDE * SIDE);
        let steep = |index: usize| {
            let at = |x: usize, z: usize| average_height(&map, x.min(127), z.min(127));
            let (x, z) = (index % SIDE, index / SIDE);
            let across = at(x + 1, z) - at(x.saturating_sub(1), z);
            let along = at(x, z + 1) - at(x, z.saturating_sub(1));
            f64::from(across).hypot(f64::from(along)) / f64::from(2 * PATCH * STEPS_PER_METRE)
        };
        for (index, patch) in maps.patches().iter().enumerate() {
            let inside = |along: usize| (1..127).contains(&along);
            if inside(index % SIDE) && inside(index / SIDE) {
                // Rounding makes the edge a little soft.
                assert!(steep(index) > 0.69 || patch.rock == 2);
                assert!(steep(index) < 0.72 || patch.rock == 1);
            }
        }
    }

    #[test]
    fn beds_are_benches_and_the_rock_between_them_is_steeper() {
        let map = hills();
        let layered = vec![3; SIDE * SIDE];
        let pool = Pool::new("test", 2);
        let maps = GroundMaps::new(
            &map,
            &Bedrock::new(geology(&layered, &layered), 5),
            &CLIMATE,
            5,
            &pool,
        );
        let steepness = |rock: u8| {
            let rises: Vec<i32> = (0..SIDE * SIDE)
                .filter(|index| maps.patches()[*index].rock == rock && index % SIDE < SIDE - 1)
                .map(|index| {
                    let (x, z) = (index % SIDE, index / SIDE);
                    (average_height(&map, x + 1, z) - average_height(&map, x, z)).abs()
                })
                .collect();
            // Both are common.
            assert!(rises.len() * 5 > SIDE * SIDE, "{rock}: {}", rises.len());
            rises.iter().sum::<i32>() / rises.len() as i32
        };
        assert!(steepness(1) > steepness(0));
    }

    #[test]
    fn streams_lie_lower_than_dry_ground() {
        let map = hills();
        let maps = maps(&map, 2);
        let height = |water: bool| {
            let heights: Vec<i64> = (maps.patches().iter().enumerate())
                .filter(|(_, patch)| (patch.wetness == OPEN_WATER) == water)
                .map(|(i, _)| average_height(&map, i % maps.side(), i / maps.side()).into())
                .collect();
            assert!(heights.len() > 20, "only {}", heights.len());
            heights.iter().sum::<i64>() / heights.len() as i64
        };
        assert!(height(true) < height(false));
    }

    #[test]
    fn hollows_are_colder_than_the_slopes_above_them() {
        let map = hills();
        let maps = maps(&map, 2);
        let side = maps.side();
        // How much higher the land 320 m away stands, on average.
        let below = |index: usize| {
            let here = average_height(&map, index % side, index / side);
            let at = |x: usize, z: usize| average_height(&map, x.min(side - 1), z.min(side - 1));
            let (x, z) = (index % side, index / side);
            let ring = [
                at(x + 20, z),
                at(x.saturating_sub(20), z),
                at(x, z + 20),
                at(x, z.saturating_sub(20)),
            ];
            ring.iter().map(|there| (there - here).max(0)).sum::<i32>() / 4
        };
        let deep = 50 * STEPS_PER_METRE;
        let hollows = average(&maps, |patch| patch.cold, |index, _| below(index) > deep);
        let open = average(&maps, |patch| patch.cold, |index, _| below(index) == 0);
        // Open ground sits near an ordinary slope; damp or shade may lift it
        // a little. A hollow is far colder.
        let ordinary = f32::from(ORDINARY_COLD);
        assert!(hollows > open + 100.0, "{hollows} {open}");
        assert!(open < ordinary, "{open}");
    }

    #[test]
    fn wet_ground_grows_deeper_soil_than_dry_ground_of_the_same_rock() {
        let maps = maps(&hills(), 2);
        // Gentle ground only, so that steepness isn't what differs.
        let gentle = |patch: &Patch| patch.rock == 0 && patch.rockiness == 0;
        let soil = |wet: bool| {
            average(
                &maps,
                |patch| patch.soil,
                |_, patch| gentle(patch) && (patch.wetness > 140) == wet,
            )
        };
        assert!(soil(true) > soil(false), "{} {}", soil(true), soil(false));
    }

    #[test]
    fn bare_rock_sheds_water_and_stays_drier() {
        let shape = Shape {
            rise: [0, 0],
            steepness: 30,
            hollow: 0,
            basin: 0,
        };
        let sun = i32::from(FLAT_SUNLIGHT);
        let bare = wetness(40 * RAIN, &shape, sun, 255);
        let soily = wetness(40 * RAIN, &shape, sun, 0);
        assert!(bare < soily, "{bare} {soily}");
    }

    #[test]
    fn a_position_gets_its_own_patch_and_the_nearest_one_outside() {
        let maps = maps(&hills(), 2);
        let at = |x, z| maps.at(&WorldPosition::from_metres(x, 0.0, z));
        let patch = |x: usize, z: usize| maps.patches()[z * maps.side() + x];
        assert_eq!(at(15, 0), patch(0, 0));
        assert_eq!(at(16, 300), patch(1, 18));
        assert_eq!(at(-500, 300), patch(0, 18));
        assert_eq!(at(99_999, 99_999), patch(127, 127));
    }

    #[test]
    fn logarithm_is_exact_at_powers_of_two_and_always_rises() {
        assert_eq!([1, 2, 1024].map(log2), [0, 256, 2560]);
        assert!((1..5000).all(|number| log2(number + 1) >= log2(number)));
    }

    const CREEK: Stream = Stream {
        flow: 50_000,
        slope: 50,
        hardness: 200,
    };

    #[test]
    fn streams_run_as_fast_as_real_ones() {
        // A river of 5 cubic metres per second that drops 1%, worked out by hand:
        // 8^-0.4 * 5^0.2 * 0.01^0.3 * 0.064^-0.6 = 0.79 m/s. Logarithms with
        // straight lines are up to a tenth off.
        let river = Stream {
            flow: 5_000_000,
            slope: 10,
            hardness: 200,
        };
        assert!((70..=88).contains(&river.speed()), "{}", river.speed());
        assert!((1700..1800).contains(&river.width()), "{}", river.width());
    }

    #[test]
    fn more_water_a_steeper_bed_and_smaller_stones_make_it_faster() {
        let speed = CREEK.speed();
        let bigger = Stream {
            flow: 500_000,
            ..CREEK
        };
        let gentler = Stream { slope: 5, ..CREEK };
        let smoother = Stream {
            hardness: 0,
            ..CREEK
        };
        assert!(bigger.speed() > speed, "{} {speed}", bigger.speed());
        assert!(gentler.speed() < speed, "{} {speed}", gentler.speed());
        assert!(smoother.speed() > speed, "{} {speed}", smoother.speed());
        assert!(bigger.warmth() > CREEK.warmth());
    }

    #[test]
    fn power_undoes_the_logarithm() {
        for number in [1, 2, 3, 100, 255, 1000] {
            let back = power_of_2(log2(number as u32));
            assert!(
                (number - number / 100 - 1..=number).contains(&back),
                "{number} {back}"
            );
        }
        assert_eq!(power_of_2(-1), 0);
    }

    #[test]
    fn only_open_water_runs_and_it_makes_the_night_milder() {
        let map = hills();
        let maps_with = |runoff| {
            let rock = chessboard();
            let bedrock = Bedrock::new(geology(&rock, &rock), 5);
            let climate = Climate { runoff, ..CLIMATE };
            GroundMaps::new(&map, &bedrock, &climate, 5, &Pool::new("test", 2))
        };
        // The same land, almost without water and with a lot of it.
        let (dry, wet) = (maps_with(0), maps_with(5000));
        let mut milder = 0;
        for (dry, wet) in dry.patches().iter().zip(wet.patches()) {
            assert_eq!(wet.speed > 0, wet.wetness == OPEN_WATER);
            assert!(wet.cold <= dry.cold);
            milder += i32::from(wet.cold < dry.cold);
        }
        let streams = wet.patches().iter().filter(|patch| patch.speed > 0);
        // The banks are, too.
        assert!(milder as usize > streams.count() * 2);
    }

    #[test]
    fn ground_beside_a_hot_spring_stays_warm() {
        let map = hills();
        let rock = chessboard();
        let springs = [HotSpring {
            at: [1000, 1000],
            reach: 60,
        }];
        let cold = |hot_springs| {
            let geology = Geology {
                hot_springs,
                ..geology(&rock, &rock)
            };
            let bedrock = Bedrock::new(geology, 5);
            let maps = GroundMaps::new(&map, &bedrock, &CLIMATE, 5, &Pool::new("test", 2));
            [0, 30, 90].map(|away| {
                let place = WorldPosition::from_metres(1000 + away, 0.0, 1000);
                i32::from(maps.at(&place).cold)
            })
        };
        let (with, without) = (cold(&springs), cold(&[]));
        assert!(with[0] < without[0] && with[1] <= without[1]);
        assert_eq!(with[2], without[2]);
    }
}
