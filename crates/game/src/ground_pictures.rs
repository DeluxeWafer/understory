//! Pictures of the forest floor from above: needles, soil and low leaves.
//!
//! They are made like the real thing. Thousands of simple shapes fall on a square, one after
//! the other, and each comes to rest on what lies there already. The result is a map of
//! heights. How much sky reaches a place and which way it faces both follow from that, and
//! make litter look like layers instead of a pattern. The square goes on at its other side,
//! so it repeats without a seam.
//!
//! This runs when the game starts, because the finished pictures would take 25 MB on the
//! disk. It uses only maths that gives the same result on every computer: a square root is
//! exact, a sine is not.

use jobs::{Pool, Task};
use render::{GROUND_PICTURE, GroundImage, GroundPictures};

use crate::random::Random;

/// Pixels along each side. With 1.6 m that is 0.78 mm for each. A pixel at 1080p covers 1.7
/// mm of the ground at the feet of someone 1.7 m tall, and needles are 1 to 1.5 mm wide.
const SIDE: usize = 2048;
/// Millimetres.
const WIDTH: f32 = GROUND_PICTURE * 1000.0;

type Color = [f32; 3];

/// Linear light. Only how they differ matters: the shader sets the average.
const HUMUS: Color = [0.030, 0.020, 0.013];
const FRESH_NEEDLE: Color = [0.340, 0.190, 0.098];
const OLD_NEEDLE: Color = [0.105, 0.074, 0.050];
const BARE_TWIG: Color = [0.170, 0.130, 0.095];
const SCALE: Color = [0.190, 0.105, 0.058];
const BARK: Color = [0.130, 0.080, 0.052];
const CRUMB: Color = [0.110, 0.078, 0.052];
const PEBBLE: Color = [0.150, 0.130, 0.105];
const LEAF: Color = [0.062, 0.115, 0.026];
const YOUNG_LEAF: Color = [0.115, 0.175, 0.040];
const OLD_LEAF: Color = [0.150, 0.125, 0.035];

/// How many years of needles lie on top. Older ones have become humus. A guess.
const YEARS: usize = 3;
/// How often the needles of one year would cover the ground, with those of Douglas-fir and
/// those of western hemlock. A guess: litter has no gaps, but shows what is below.
const COVERS: [f32; 2] = [0.85, 0.25];
/// What is left of the hollows after a winter of rain and snow. A guess.
const PRESSED: f32 = 0.55;

/// Light that reaches even the deepest gap, from one needle to the next.
const LEAST_SKY: f32 = 0.12;
/// Over a step higher than this, in millimetres, one thing ends and another begins below.
/// That is no slope that light falls on.
const STEP: f32 = 1.5;

/// Where water and wind leave more needles than elsewhere: random numbers on a grid, and
/// smooth between them.
struct Drifts([f32; Self::ACROSS * Self::ACROSS]);

impl Drifts {
    /// One for every 16 cm.
    const ACROSS: usize = 10;

    fn new(random: &mut Random) -> Self {
        Self(std::array::from_fn(|_| random.between(0.0, 1.0)))
    }

    fn at(&self, place: [f32; 2]) -> f32 {
        let grid = place.map(|at| (at / WIDTH).rem_euclid(1.0) * Self::ACROSS as f32);
        let first = grid.map(|at| at as usize % Self::ACROSS);
        let [x, z] = grid.map(|at| {
            let part = at.fract();
            part * part * (3.0 - 2.0 * part)
        });
        let number = |right: usize, down: usize| {
            let [x, z] = [first[0] + right, first[1] + down].map(|at| at % Self::ACROSS);
            self.0[z * Self::ACROSS + x]
        };
        let [upper, lower] = [0, 1].map(|down| {
            let [left, right] = [number(0, down), number(1, down)];
            left + (right - left) * x
        });
        upper + (lower - upper) * z
    }

    /// Of two random places, the one with more needles.
    fn place(&self, random: &mut Random) -> [f32; 2] {
        let [one, two] = [0; 2].map(|_| anywhere(random));
        if self.at(one) > self.at(two) {
            one
        } else {
            two
        }
    }
}

/// The heights in millimetres, and the colours, of a square.
struct Square {
    side: usize,
    heights: Vec<f32>,
    colors: Vec<Color>,
}

/// A thing before it falls.
#[derive(Clone, Copy)]
struct Fall {
    /// Its middle, in millimetres.
    at: [f32; 2],
    /// Its direction, 1 long.
    along: [f32; 2],
    /// Half of its length and width in millimetres.
    half: [f32; 2],
    /// How high its stalk holds it, for leaves.
    lift: f32,
    /// How much it leans on its own, along and across.
    lean: [f32; 2],
}

fn scaled(color: Color, by: f32) -> Color {
    color.map(|part| part * by)
}

fn mixed(a: Color, b: Color, share: f32) -> Color {
    [0, 1, 2].map(|part| a[part] + (b[part] - a[part]) * share)
}

/// Any direction, equally likely.
fn direction(random: &mut Random) -> [f32; 2] {
    loop {
        let [x, y] = [0; 2].map(|_| random.between(-1.0, 1.0));
        let square = x * x + y * y;
        if (0.01..1.0).contains(&square) {
            let length = square.sqrt();
            return [x / length, y / length];
        }
    }
}

fn anywhere(random: &mut Random) -> [f32; 2] {
    [0; 2].map(|_| random.between(0.0, WIDTH))
}

/// How many things of this size it takes to cover the square this many times.
fn number(covers: f32, area: f32) -> usize {
    (covers * WIDTH * WIDTH / area) as usize
}

/// Where a stiff rod comes to rest on these heights, with its middle over the one in the
/// middle: how high its middle is, and how much it rises from one height to the next. It
/// touches the ground once on each side of its middle, or right there.
fn rest<const N: usize>(heights: [f32; N]) -> [f32; 2] {
    let middle = N / 2;
    let mut best = [heights[middle], 0.0];
    for before in 0..middle {
        for after in middle + 1..N {
            let rise = (heights[after] - heights[before]) / (after - before) as f32;
            let height = heights[before] + rise * (middle - before) as f32;
            if height > best[0] {
                best = [height, rise];
            }
        }
    }
    best
}

impl Square {
    fn new(side: usize) -> Self {
        Self {
            side,
            heights: vec![0.0; side * side],
            colors: vec![HUMUS; side * side],
        }
    }

    /// Millimetres from one pixel to the next.
    fn step(&self) -> f32 {
        WIDTH / self.side as f32
    }

    /// The number of a pixel. Past one side, the other begins.
    fn index(&self, x: i32, z: i32) -> usize {
        let last = self.side as i32 - 1;
        (z & last) as usize * self.side + (x & last) as usize
    }

    fn height(&self, [x, z]: [f32; 2]) -> f32 {
        let step = self.step();
        self.heights[self.index((x / step).floor() as i32, (z / step).floor() as i32)]
    }

    /// Lets something fall. `surface` says how high it is and what colour it has at a place
    /// on it, from -1 to 1 along and across, or that it isn't there.
    fn fall(&mut self, fall: Fall, surface: impl Fn([f32; 2]) -> Option<(f32, Color)>) {
        let Fall {
            at,
            along,
            half,
            lift,
            lean,
        } = fall;
        let across = [-along[1], along[0]];
        let below = |direction: [f32; 2], far: f32| {
            self.height([0, 1].map(|axis| at[axis] + direction[axis] * far))
        };
        let [mut base, rise] = rest::<9>(std::array::from_fn(|index| {
            below(along, (index as f32 / 4.0 - 1.0) * half[0])
        }));
        let mut slopes = [rise * 4.0 / half[0], 0.0];
        // Only wide things tip over sideways.
        if half[1] > 2.0 {
            let [height, rise] = rest::<5>(std::array::from_fn(|index| {
                below(across, (index as f32 / 2.0 - 1.0) * half[1])
            }));
            base = base.max(height);
            slopes[1] = rise * 2.0 / half[1];
        }
        // A stalk holds it up, unless it lies on something higher.
        if base < lift {
            (base, slopes) = (lift, [0.0; 2]);
        }
        let slopes = [0, 1].map(|axis| slopes[axis].clamp(-0.6, 0.6) + lean[axis]);
        let step = self.step();
        let reach =
            [0, 1].map(|axis| (along[axis] * half[0]).abs() + (across[axis] * half[1]).abs());
        let first = [0, 1].map(|axis| ((at[axis] - reach[axis]) / step).floor() as i32);
        let last = [0, 1].map(|axis| ((at[axis] + reach[axis]) / step).ceil() as i32);
        for z in first[1]..=last[1] {
            for x in first[0]..=last[0] {
                let away = [
                    (x as f32 + 0.5) * step - at[0],
                    (z as f32 + 0.5) * step - at[1],
                ];
                let far = away[0] * along[0] + away[1] * along[1];
                let beside = away[0] * across[0] + away[1] * across[1];
                if far.abs() > half[0] || beside.abs() > half[1] {
                    continue;
                }
                let Some((thick, color)) = surface([far / half[0], beside / half[1]]) else {
                    continue;
                };
                let height = base + far * slopes[0] + beside * slopes[1] + thick;
                let index = self.index(x, z);
                if height > self.heights[index] {
                    self.heights[index] = height;
                    self.colors[index] = color;
                }
            }
        }
    }

    /// A needle, or anything else long and thin that is a little bent.
    fn needle(&mut self, random: &mut Random, at: [f32; 2], half: [f32; 2], colors: [Color; 2]) {
        let bend = random.between(-0.09, 0.09) * half[0];
        let wide = half[1] + bend.abs();
        let light = random.between(0.45, 1.55);
        // The lower side of a needle is paler, and half of them show it.
        let is_upper = random.below(2) == 0;
        let color = scaled(mixed(colors[0], colors[1], random.between(0.0, 1.0)), light);
        let fall = Fall {
            at,
            along: direction(random),
            half: [half[0], wide],
            lift: 0.0,
            lean: [0.0; 2],
        };
        self.fall(fall, |[u, v]| {
            let beside = (v * wide - bend * (u * u - 0.5)) / half[1];
            // Both ends are blunt points.
            let width = (1.0 - u * u * u * u * u * u).max(0.0);
            let part = beside / width.max(0.05);
            (part.abs() <= 1.0).then(|| {
                // A groove along the upper side, and an edge on the lower one.
                let groove = 1.0 - part.abs();
                let light = if is_upper {
                    1.0 - 0.25 * groove
                } else {
                    0.95 + 0.35 * groove
                };
                let round = (1.0 - part * part * 0.8).sqrt();
                (half[1] * 0.9 * round, scaled(color, light))
            })
        });
    }

    /// One year of needles.
    fn year(&mut self, random: &mut Random, age: f32, covers: f32) {
        let fresh = mixed(FRESH_NEEDLE, OLD_NEEDLE, age);
        let colors = [fresh, mixed(fresh, OLD_NEEDLE, 0.6)];
        let [fir, hemlock] = COVERS.map(|share| share * covers);
        // Douglas-fir: 15 to 30 mm long and 1 to 1.5 mm wide.
        let firs = number(fir, 22.5 * 1.25);
        let hemlocks = number(hemlock, 11.0 * 1.7);
        let drifts = Drifts::new(random);
        for index in 0..firs + hemlocks {
            // Both kinds fall at the same time.
            let is_fir = index * hemlocks % (firs + hemlocks) >= hemlocks;
            let half = if is_fir {
                [random.between(7.5, 15.0), random.between(0.5, 0.75)]
            } else {
                [random.between(4.0, 7.5), random.between(0.7, 1.0)]
            };
            let at = drifts.place(random);
            self.needle(random, at, half, colors);
        }
    }

    /// Thin twigs, scales of cones and flakes of bark.
    fn crumbs_of_trees(&mut self, random: &mut Random, share: f32) {
        // How many there are of each on the square. All of them are guesses.
        for _ in 0..(420.0 * share) as usize {
            let half = [random.between(9.0, 38.0), random.between(0.6, 1.5)];
            let at = anywhere(random);
            self.needle(random, at, half, [BARE_TWIG, scaled(BARE_TWIG, 0.6)]);
        }
        for _ in 0..(200.0 * share) as usize {
            // Round at one end, and a stalk at the other.
            let size = random.between(6.0, 10.0);
            let light = random.between(0.7, 1.3);
            let fall = Fall {
                at: anywhere(random),
                along: direction(random),
                half: [size, size],
                lift: 0.0,
                lean: [0.0; 2],
            };
            self.fall(fall, |[u, v]| {
                let square = u * u + v * v;
                let width = if u > 0.0 { 1.0 } else { 1.0 + u * 0.8 };
                (square < 1.0 && v.abs() < width).then(|| {
                    // Paler at its edge, which was outside.
                    let shade = light * (0.75 + 0.5 * square * u.max(0.0));
                    (1.4 + 1.8 * (1.0 - square), scaled(SCALE, shade))
                })
            });
        }
        for _ in 0..(520.0 * share) as usize {
            let half = [random.between(3.0, 11.0), random.between(2.0, 6.0)];
            let light = random.between(0.6, 1.4);
            let cuts: [f32; 4] = std::array::from_fn(|_| random.between(0.5, 1.0));
            let fall = Fall {
                at: anywhere(random),
                along: direction(random),
                half,
                lift: 0.0,
                lean: [0.0; 2],
            };
            self.fall(fall, |[u, v]| {
                // Broken off along straight lines.
                let is_there = u + v * 0.5 < cuts[0]
                    && v - u * 0.6 < cuts[1]
                    && -u - v * 0.4 < cuts[2]
                    && -v + u * 0.5 < cuts[3];
                is_there.then(|| (1.3 + 0.3 * u * v, scaled(BARK, light * (1.0 + 0.2 * v))))
            });
        }
    }

    /// The weight of a winter.
    fn press(&mut self) {
        for height in &mut self.heights {
            *height *= PRESSED;
        }
    }

    fn litter(random: &mut Random, side: usize) -> Self {
        let mut square = Self::new(side);
        for year in 0..YEARS {
            square.press();
            let age = 1.0 - year as f32 / (YEARS - 1) as f32;
            // Twigs fall all year.
            square.year(random, age, 0.8);
            square.crumbs_of_trees(random, 1.0 / YEARS as f32);
            square.year(random, age, 0.2);
        }
        square
    }

    /// Crumbs of soil, few large and many small ones, with some stones and needles.
    fn soil(random: &mut Random, side: usize) -> Self {
        /// Half of the width of the smallest and of the largest crumb.
        const SIZES: [f32; 2] = [0.8, 6.5];
        let mut square = Self::new(side);
        let ratio = SIZES[0] / SIZES[1];
        // Numbers fall with the third power of the size, which gives this average.
        let area = std::f32::consts::TAU * SIZES[0] * SIZES[0] * 2.1;
        let all = number(3.0, area);
        for index in 0..all {
            if index % (all / 3 + 1) == all / 3 {
                square.press();
            }
            let chance = random.between(0.0, 1.0);
            let size = SIZES[0] / (1.0 - chance * (1.0 - ratio * ratio)).sqrt();
            let long = size * random.between(1.0, 1.5);
            let is_stone = size > 1.6 && random.below(12) == 0;
            let light = random.between(0.6, 1.4);
            let color = scaled(if is_stone { PEBBLE } else { CRUMB }, light);
            let edge = random.between(-0.4, 0.4);
            let fall = Fall {
                at: anywhere(random),
                along: direction(random),
                half: [long, size],
                lift: 0.0,
                lean: [0.0; 2],
            };
            square.fall(fall, |[u, v]| {
                let square = u * u + v * v + edge * u * v;
                (square < 1.0).then(|| (size * 0.8 * (1.0 - square).sqrt(), color))
            });
        }
        square.year(random, 0.5, 0.18);
        square.crumbs_of_trees(random, 0.3);
        square
    }

    /// A leaf with a rib in the middle, folded a little along it. `notch` is how deep it is
    /// cut in at its tip, as in a heart.
    fn leaf(&mut self, random: &mut Random, fall: Fall, notch: f32, color: Color) {
        let light = random.between(0.75, 1.25);
        let fold = random.between(0.12, 0.45) * fall.half[1];
        self.fall(fall, |[u, v]| {
            // Widest past the middle.
            let from_base = (u + 1.0) * 0.5;
            let width = (1.0 - u * u).max(0.0).sqrt() * (0.97 + 0.15 * u);
            let is_cut = u > 1.0 - notch * (1.0 - v.abs() * 2.5).max(0.0);
            let beside = v.abs();
            (beside < width && !is_cut).then(|| {
                let rib = (1.0 - beside * fall.half[1] / 0.6).max(0.0);
                // Side ribs, as ripples.
                let wave = (from_base * 6.0 - beside * 1.6).rem_euclid(1.0) - 0.5;
                let shade = light * (0.92 + 0.45 * rib + 0.35 * wave * wave);
                let curl = -0.12 * fall.half[0] * u * u;
                (
                    fold * beside + curl + 0.12 * wave.abs(),
                    scaled(color, shade),
                )
            })
        });
    }

    fn leaf_color(random: &mut Random) -> Color {
        if random.below(45) == 0 {
            return OLD_LEAF;
        }
        let young = random.between(0.0, 1.0);
        mixed(LEAF, YOUNG_LEAF, young * young)
    }

    /// Small creeping leaves in pairs, and larger ones in threes, over needles.
    fn leaves(random: &mut Random, side: usize) -> Self {
        let mut square = Self::new(side);
        square.year(random, 0.7, 1.0);
        square.press();
        square.year(random, 0.2, 0.7);
        square.crumbs_of_trees(random, 0.6);
        // Lower leaves first, as they are in the end.
        for layer in 0..3 {
            let height = 3.0 + 7.0 * layer as f32;
            // Threes with leaves of 14 to 26 mm.
            for _ in 0..number(0.22, 3.0 * 20.0 * 20.0 * 0.7) {
                let middle = anywhere(random);
                let first = direction(random);
                let color = Self::leaf_color(random);
                let long = random.between(7.0, 13.0);
                let lift = height + random.between(0.0, 6.0);
                for turn in 0..3 {
                    // A third of a full turn: its cosine and sine.
                    let [cos, sin] = [[1.0, 0.0], [-0.5, 0.866_025_4], [-0.5, -0.866_025_4]][turn];
                    let along = [
                        first[0] * cos - first[1] * sin,
                        first[0] * sin + first[1] * cos,
                    ];
                    let fall = Fall {
                        at: [0, 1].map(|axis| middle[axis] + along[axis] * long),
                        along,
                        half: [long, long * 1.05],
                        lift,
                        // They hang down from the middle.
                        lean: [random.between(-0.35, 0.0), random.between(-0.15, 0.15)],
                    };
                    square.leaf(random, fall, 0.35, color);
                }
            }
            // Pairs along a stem. Leaves are 5 to 16 mm long and 4 to 10 mm wide.
            for _ in 0..number(0.55, 12.0 * 2.0 * 10.5 * 7.0 * 0.75) {
                let mut at = anywhere(random);
                let mut along = direction(random);
                for _ in 0..12 {
                    let turn = random.between(-0.35, 0.35);
                    let next = [along[0] - along[1] * turn, along[1] + along[0] * turn];
                    let length = (next[0] * next[0] + next[1] * next[1]).sqrt();
                    along = next.map(|part| part / length);
                    let gap = random.between(8.0, 15.0);
                    let lift = height * 0.7 + random.between(0.0, 3.0);
                    let stem = Fall {
                        at: [0, 1].map(|axis| at[axis] + along[axis] * gap * 0.5),
                        along,
                        half: [gap * 0.55, 0.5],
                        lift: lift * 0.6,
                        lean: [0.0; 2],
                    };
                    square.fall(stem, |_| Some((0.8, scaled(SCALE, 0.8))));
                    at = [0, 1].map(|axis| at[axis] + along[axis] * gap);
                    let long = random.between(3.5, 8.0);
                    let color = Self::leaf_color(random);
                    for side in [-1.0, 1.0] {
                        // Straight to the side, and a little forward.
                        let out = [
                            along[0] * 0.3 - along[1] * side * 0.954,
                            along[1] * 0.3 + along[0] * side * 0.954,
                        ];
                        let fall = Fall {
                            at: [0, 1].map(|axis| at[axis] + out[axis] * long),
                            along: out,
                            half: [long, long * random.between(0.62, 0.8)],
                            lift,
                            lean: [0; 2].map(|_| random.between(-0.25, 0.25)),
                        };
                        square.leaf(random, fall, 0.0, color);
                    }
                }
            }
        }
        square
    }

    /// How much of the sky a place sees between what stands higher around it, from 0 to 1.
    fn sky(&self, x: i32, z: i32) -> f32 {
        const AROUND: [[i32; 2]; 8] = [
            [1, 0],
            [1, 1],
            [0, 1],
            [-1, 1],
            [-1, 0],
            [-1, -1],
            [0, -1],
            [1, -1],
        ];
        /// Pixels.
        const AWAY: [i32; 5] = [1, 2, 4, 8, 14];
        let here = self.heights[self.index(x, z)];
        let step = self.step();
        let mut hidden = 0.0;
        for (number, [right, down]) in AROUND.into_iter().enumerate() {
            let length = if number % 2 == 0 { step } else { step * 1.414 };
            let steepest = AWAY.into_iter().fold(0.0f32, |steepest, away| {
                let height = self.heights[self.index(x + right * away, z + down * away)];
                steepest.max((height - here) / (length * away as f32))
            });
            // The square of the sine of that angle: the share of light from below it.
            hidden += steepest * steepest / (1.0 + steepest * steepest);
        }
        1.0 - hidden / AROUND.len() as f32
    }

    /// How steeply a place rises along x and z.
    fn slope(&self, x: i32, z: i32) -> [f32; 2] {
        let here = self.heights[self.index(x, z)];
        [[1, 0], [0, 1]].map(|[right, down]| {
            let away = |way: i32| {
                let rise = self.heights[self.index(x + right * way, z + down * way)] - here;
                if rise.abs() < STEP { rise } else { 0.0 }
            };
            (away(1) - away(-1)) / (2.0 * self.step())
        })
    }

    fn image(self) -> GroundImage {
        let side = self.side as i32;
        let pixels = || (0..side).flat_map(|z| (0..side).map(move |x| [x, z]));
        let colors: Vec<Color> = (pixels().zip(&self.colors))
            .map(|([x, z], color)| {
                let sky = LEAST_SKY + (1.0 - LEAST_SKY) * self.sky(x, z);
                scaled(*color, sky)
            })
            .collect();
        let slopes: Vec<_> = pixels().map(|[x, z]| self.slope(x, z)).collect();
        GroundImage::new(&colors, &self.heights, &slopes)
    }
}

/// Makes the pictures in the order in which ground.wgsl wants them. Always the same,
/// whatever the number of threads.
fn images(side: usize, pool: &Pool) -> Vec<GroundImage> {
    let kinds = [Square::litter, Square::soil, Square::leaves];
    let mut images: Vec<Option<GroundImage>> = kinds.iter().map(|_| None).collect();
    pool.for_each_chunk(&mut images, 1, |number, image| {
        let mut random = Random(number as u64 + 1);
        image[0] = Some(kinds[number](&mut random, side).image());
    });
    images.into_iter().flatten().collect()
}

/// The pictures, or the work on them.
pub struct Making {
    task: Task<GroundPictures>,
    done: Option<GroundPictures>,
}

impl Making {
    pub fn start() -> Self {
        let task = jobs::background().start(|| {
            let start = std::time::Instant::now();
            let pool = jobs::background();
            let pictures = GroundPictures::new(&images(SIDE, pool), SIDE, pool);
            let seconds = start.elapsed().as_secs_f32();
            log::info!("pictures of the ground ready after {seconds:.2} s");
            pictures
        });
        Self { task, done: None }
    }

    /// The pictures, once they are ready.
    pub fn get(&mut self) -> Option<&GroundPictures> {
        if self.done.is_none() {
            self.done = self.task.take();
        }
        self.done.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: usize = 256;

    #[test]
    fn a_rod_rests_on_what_is_highest_on_both_sides() {
        assert_eq!(rest([0.0; 5]), [0.0, 0.0]);
        // Over a stone in the middle, it could tip either way, so it stays level.
        assert_eq!(rest([0.0, 0.0, 3.0, 0.0, 0.0]), [3.0, 0.0]);
        // From the ground at one end to a stone at the other.
        assert_eq!(rest([0.0, 0.0, 0.0, 0.0, 4.0]), [2.0, 1.0]);
        // A bridge over a hollow.
        assert_eq!(rest([2.0, 0.0, -5.0, 0.0, 2.0]), [2.0, 0.0]);
    }

    #[test]
    fn the_same_pictures_come_out_whatever_the_threads() {
        let [one, two] = [1, 3].map(|threads| images(SMALL, &Pool::new("test", threads)));
        assert!(one == two);
        assert_eq!(one.len(), 3);
        assert!(one[0] != one[1] && one[1] != one[2]);
    }

    #[test]
    fn needles_hide_nearly_all_of_the_humus() {
        let square = Square::litter(&mut Random(1), SMALL);
        let bare = square.colors.iter().filter(|color| **color == HUMUS);
        let share = bare.count() as f32 / square.colors.len() as f32;
        assert!(share < 0.1, "{share}");
    }

    #[test]
    fn what_falls_over_the_edge_comes_in_on_the_other_side() {
        let mut square = Square::new(SMALL);
        let fall = Fall {
            at: [0.0, WIDTH / 2.0],
            along: [1.0, 0.0],
            half: [100.0, 50.0],
            lift: 0.0,
            lean: [0.0; 2],
        };
        square.fall(fall, |_| Some((1.0, LEAF)));
        let row = &square.heights[SMALL * SMALL / 2..][..SMALL];
        assert_eq!([row[0], row[SMALL - 1], row[SMALL / 2]], [1.0, 1.0, 0.0]);
    }

    #[test]
    fn hollows_see_less_sky_than_tops() {
        let mut square = Square::new(SMALL);
        let step = square.step();
        for z in 0..SMALL as i32 {
            for x in 0..20 {
                let index = square.index(x, z);
                square.heights[index] = step * 4.0;
            }
        }
        assert_eq!(square.sky(10, 9), 1.0);
        assert!(square.sky(21, 9) < 0.8);
        assert!(square.sky(21, 9) < square.sky(30, 9));
    }
}
