//! Bark of Douglas-fir that comes from how a trunk grows, as height maps to look
//! at and to paint over, and as images for the trunks in the game.
//!
//! New bark forms beneath the old, and pushes it outwards. A layer from when the
//! trunk was thinner keeps its size, so it can't reach around any more: it covers
//! a part of every ridge, and the rest is a crack. How wide cracks are, how deep,
//! and which layer shows where all follow from that. The rule, and what happens at
//! which age, are from pages 53 to 57 of Van Pelt: see docs/CREDITS.md. Most
//! numbers are the ones that Ales tuned by eye in `tools/texture_lab`. This is the
//! same bark as its "Old Douglas-fir", down to the random numbers.

use std::{
    f32::consts::{PI, TAU},
    fs, io,
    path::Path,
};

use crate::{
    leaf_files,
    tree_images::{blend, mix},
};

/// Pixels of a map, across and up. It shows half of the way around a trunk.
pub const SIZE: [usize; 2] = [1024, 2048];
/// How many metres of trunk a map shows from bottom to top.
pub const TALL: f32 = render::BARK_TALL;
/// How many times a map fits around a trunk.
pub const AROUND: f32 = 2.0;
/// Large ridges across a map, and small ones.
const RIDGES: [f32; 2] = [6.0, 16.0];

/// How much bark a trunk makes in a year, in metres, if it is 1 m thick at 600
/// years. One that grows twice as fast makes twice as much. The first is what is
/// left on an upright trunk. A sheltered side keeps more: 35 cm after 600 years,
/// close to the most that Van Pelt names.
const PER_YEAR: f32 = 0.0003 * 0.45;
const PER_YEAR_SHELTERED: f32 = 0.0003 * 0.77;
/// The first cracks open when the trunk is this thick, in metres. Before that the
/// bark is thin enough to stretch.
const FIRST_CRACKS: f32 = 0.16;
/// Small cracks come first. From this year on, only large ones grow.
const LARGE_FROM: f32 = 245.0;
/// A ridge gets this many times as high as it is wide before its top breaks off.
const HIGHEST_RIDGE: f32 = 7.05;
/// How deep large and small cracks are, as a part of all the bark.
const DEPTHS: [f32; 2] = [0.92, 0.96];
/// Above 1, ridges are sharp. Below 1 they are plates with thin cracks.
const SHAPE: f32 = 1.56;
/// How many widths of a ridge there are between two places where it meets a
/// neighbour: large ridges, and small ones. And how long such a place is.
const MEET_AFTER: [f32; 2] = [44.5, 7.5];
const MEETING: f32 = 5.1;
/// How uneven the rhythm of those places is, from 0 to 1.
const UNEVEN: f32 = 0.8;
/// How far all ridges lean together, how much they bend, and how rough walls are.
const LEAN: f32 = 0.22;
const BEND: f32 = 0.2;
const ROUGH: f32 = 1.37;
/// Breaks across a ridge: how wide they get in metres, and how many widths of a
/// ridge there are between two.
const BREAK: f32 = 0.048;
const BREAK_AFTER: f32 = 4.0;
/// How far the edges of a ridge curl up, in metres.
const CUPPED: f32 = 0.0025;
/// Layers show on the walls of cracks, like tree rings: how clearly, and how many
/// years each stands for.
const LAYERS: f32 = 0.8;
const LAYER_YEARS: f32 = 16.0;
/// Bark comes off in sheets, each made in about this many years.
const SHEET_YEARS: f32 = 15.0;

/// A trunk makes hard bark until this age, and soft, papery bark after it, that
/// falls off in chunks. High up it begins later: so many years for every metre.
const SOFT_FROM: f32 = 200.0;
const SOFT_LATER: f32 = 5.0;
/// How easily chunks fall.
const FLAKING: f32 = 1.58;
/// How many years a bare spot takes to look like the oldest bark, how many years
/// have the same shade, and how old a young trunk is when it has turned grey.
const GREY_AFTER: f32 = 10.0;
const SHADE_YEARS: f32 = 5.0;
const YOUNG_GREY_AFTER: f32 = 5.0;
/// How far colour comes from the age of a layer, from 0 to 1.
const BY_AGE: f32 = 0.85;
const LICHEN: f32 = 0.35;

/// In metres: bumps, upright fibres and blisters.
const BUMPS: f32 = 0.007;
const FIBRES: f32 = 0.0059;
const BLISTERS: f32 = 0.0068;

const HARD: [f32; 3] = [108.0, 86.0, 72.0];
const WEATHERED: [f32; 3] = [116.0, 100.0, 88.0];
const OLDEST: [f32; 3] = [104.0, 100.0, 100.0];
const NEWEST: [f32; 3] = [127.0, 75.0, 55.0];
const DEEP: [f32; 3] = [38.0, 31.0, 27.0];
/// A thin film of lichen, and its splotches.
const FILM: [f32; 3] = [116.0, 115.0, 110.0];
const SPLOTCH: [f32; 3] = [214.0, 218.0, 205.0];
/// What soft bark looks like where a chunk has just come off: rust, tan, a dull
/// purple and cream.
const FACETS: [[f32; 3]; 4] = [
    [150.0, 92.0, 66.0],
    [168.0, 126.0, 92.0],
    [122.0, 92.0, 92.0],
    [184.0, 158.0, 128.0],
];

/// A place on a trunk.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub name: &'static str,
    /// Of the tree, in years.
    pub age: f32,
    /// How thick the trunk is here under its bark, in metres.
    pub thick: f32,
    /// Metres above the ground.
    pub height: f32,
    /// How much falls on it: 0 for the lower side of a tree that leans, 0.5 for an
    /// upright one, and 1 for the upper side.
    pub worn: f32,
}

pub const PLACES: [Place; 7] = [
    place("1_smooth_20_years", 20.0, 0.14, 1.5, 0.5),
    place("2_small_cracks_80_years", 80.0, 0.5, 1.5, 0.5),
    place("3_deep_cracks_180_years", 180.0, 1.0, 1.5, 0.5),
    place("4_flaky_330_years", 330.0, 1.5, 1.5, 0.5),
    place("5_same_tree_30_m_up", 330.0, 0.95, 30.0, 0.5),
    place("6_sheltered_side_600_years", 600.0, 2.4, 1.5, 0.0),
    place("7_worn_side_600_years", 600.0, 2.4, 1.5, 1.0),
];

const fn place(name: &'static str, age: f32, thick: f32, height: f32, worn: f32) -> Place {
    Place {
        name,
        age,
        thick,
        height,
        worn,
    }
}

/// The barks of Douglas-firs in the game, from young to old. As thick as in the
/// recipe for their age.
pub const FOR_GAME: [Place; 6] = [
    place("game_12_years", 12.0, 0.1, 1.5, 0.5),
    place("game_30_years", 30.0, 0.24, 1.5, 0.5),
    place("game_85_years", 85.0, 0.5, 1.5, 0.5),
    place("game_190_years", 190.0, 0.9, 1.5, 0.5),
    place("game_360_years", 360.0, 1.4, 1.5, 0.5),
    place("game_600_years", 600.0, 2.0, 1.5, 0.5),
];

/// Which of these fits where a trunk is this thick, counted from 0. Thinner wood
/// is younger, so this gets less towards the top. Anything between two whole
/// numbers is a blend.
pub fn which(barks: &[Place], thick: f32) -> f32 {
    let last = barks.len() - 1;
    let above = barks.iter().position(|place| place.thick > thick);
    match above {
        Some(0) => 0.0,
        Some(above) => {
            let [low, high] = [above - 1, above].map(|number| barks[number].thick);
            (above - 1) as f32 + (thick / low).ln() / (high / low).ln()
        }
        None => last as f32,
    }
}

/// How much of the red-brown of the recipe is taken away in the game, from 0 to 1.
const GREYER: f32 = 0.4;
/// How bright the grey plates between cracks are then. Branches are as grey.
pub const PLATES: f32 = 119.0;

/// Images of these barks. Light in the game doesn't know how deep cracks are yet,
/// so they are a little darker here. All are a little greyer than the recipe.
pub fn for_game(barks: &[Place]) -> Vec<Vec<[u8; 4]>> {
    std::thread::scope(|scope| {
        let tasks: Vec<_> = (barks.iter())
            .map(|place| scope.spawn(move || shaded(place, &grow(place, SIZE), SIZE)))
            .collect();
        (tasks.into_iter())
            .map(|task| task.join().expect("growing bark failed"))
            .collect()
    })
}

/// White ones, for tests that don't look at them.
#[cfg(test)]
pub fn blank(barks: &[Place]) -> Vec<Vec<[u8; 4]>> {
    vec![vec![[255; 4]; SIZE[0] * SIZE[1]]; barks.len()]
}

/// Darkens what is lower than the bark around it. That looks right from any side,
/// unlike the light of a sun.
fn shaded(place: &Place, spots: &[Spot], size: [usize; 2]) -> Vec<[u8; 4]> {
    let heights: Vec<_> = spots.iter().map(|spot| spot.high).collect();
    // Within so many metres: small cracks and large ones.
    let around = [0.012, 0.05].map(|far| {
        let pixels = [place.wide() / size[0] as f32, TALL / size[1] as f32]
            .map(|pixel| ((far / pixel) as usize).max(1));
        (far, average(&heights, size, pixels))
    });
    (spots.iter().enumerate())
        .map(|(index, spot)| {
            let light = around.iter().map(|(far, average)| {
                let below = (average[index] - spot.high) / far;
                (1.0 - 0.9 * below).clamp(0.45, 1.12)
            });
            let light = light.product::<f32>();
            let [r, g, b] = spot.color;
            let grey = 0.3 * r + 0.59 * g + 0.11 * b;
            let [r, g, b] =
                (spot.color).map(|part| (mix(part, grey, GREYER) * light).min(255.0) as u8);
            [r, g, b, 255]
        })
        .collect()
}

/// The average of so many pixels to every side, in a map that repeats.
fn average(values: &[f32], [wide, tall]: [usize; 2], [across, up]: [usize; 2]) -> Vec<f32> {
    let along = |values: &[f32], count: usize, far: usize, at: &dyn Fn(usize) -> usize| {
        let far = far.min(count / 2 - 1);
        let mut sum: f32 = (0..=2 * far)
            .map(|step| values[at((count + step - far) % count)])
            .sum();
        (0..count)
            .map(|step| {
                let here = sum / (2 * far + 1) as f32;
                sum +=
                    values[at((step + far + 1) % count)] - values[at((step + count - far) % count)];
                here
            })
            .collect::<Vec<_>>()
    };
    let rows: Vec<_> = (0..tall)
        .flat_map(|y| along(values, wide, across, &|x| y * wide + x))
        .collect();
    let mut result = vec![0.0; values.len()];
    for x in 0..wide {
        for (y, value) in along(&rows, tall, up, &|y| y * wide + x)
            .into_iter()
            .enumerate()
        {
            result[y * wide + x] = value;
        }
    }
    result
}

impl Place {
    /// How long there has been a trunk here. Trees grow up fast, and then slower.
    fn years(&self) -> f32 {
        (self.age - self.height * 1.5).max(1.0)
    }

    /// The first year with soft bark.
    fn soft_from(&self) -> f32 {
        SOFT_FROM + self.height * SOFT_LATER
    }

    /// How wide a map is, in metres.
    fn wide(&self) -> f32 {
        self.thick * PI / AROUND
    }

    /// How strongly the weather works here. 0.74 is what Ales chose for an upright
    /// trunk.
    fn wear(&self) -> f32 {
        if self.worn < 0.5 {
            self.worn * 2.0 * 0.74
        } else {
            mix(0.74, 1.0, self.worn * 2.0 - 1.0)
        }
    }

    /// How thick this trunk was or will be at 600 years.
    fn vigour(&self) -> f32 {
        self.thick / (self.years() / 600.0).powf(0.7)
    }

    /// Metres of bark in a year.
    fn bark(&self) -> f32 {
        self.vigour() * mix(PER_YEAR_SHELTERED, PER_YEAR, (self.worn * 2.0).min(1.0))
    }

    /// In which year the trunk was so thick. Trunks thicken fast at first, so
    /// their thickness goes with the years to the power of 0.7.
    fn year(&self, thick: f32) -> f32 {
        600.0 * (thick / self.vigour()).powf(1.0 / 0.7)
    }

    /// Growth in metres of thickness: what small cracks took of it up to this
    /// thickness. Large ones took the rest. It levels off when small ones are done.
    fn small(&self, thick: f32) -> f32 {
        let most = self.vigour() * (LARGE_FROM / 600.0_f32).powf(0.7) / 0.966;
        thick * (1.0 + (thick / most).powi(6)).powf(-1.0 / 6.0)
    }

    /// How wide a large ridge with its crack is at 300 years, in metres. Bark
    /// doesn't grow upwards, so lengths along the trunk depend on this.
    fn ridge(&self) -> f32 {
        PI * self.vigour() * 0.6156 / (AROUND * RIDGES[0])
    }
}

// ---- Random patterns. They repeat without a seam, and are those of the lab.

const SEED: u32 = 7;
/// Patterns get so many times as many squares up a map, to be as tall as wide.
const UP: f32 = 3.0;

/// Three random numbers for a square of a grid of `count` squares.
fn random(square: [i32; 2], count: [i32; 2], seed: u32) -> [f32; 3] {
    let mut v = [
        square[0].rem_euclid(count[0]) as u32,
        square[1].rem_euclid(count[1]) as u32,
        seed.wrapping_mul(977).wrapping_add(SEED * 7919),
    ]
    .map(|part| part.wrapping_mul(1_664_525).wrapping_add(1_013_904_223));
    let stir = |v: &mut [u32; 3]| {
        v[0] = v[0].wrapping_add(v[1].wrapping_mul(v[2]));
        v[1] = v[1].wrapping_add(v[2].wrapping_mul(v[0]));
        v[2] = v[2].wrapping_add(v[0].wrapping_mul(v[1]));
    };
    stir(&mut v);
    v = v.map(|part| part ^ (part >> 16));
    stir(&mut v);
    v.map(|part| part as f32 / u32::MAX as f32)
}

/// Which square of a grid a place is in, and where in it.
fn square(at: [f32; 2], count: [f32; 2]) -> ([i32; 2], [i32; 2], [f32; 2]) {
    let count = count.map(|part| part.round().max(1.0));
    let on = [at[0] * count[0], at[1] * count[1]];
    let inside = on.map(|part| part - part.floor());
    (
        on.map(|part| part.floor() as i32),
        count.map(|part| part as i32),
        inside,
    )
}

fn step(low: f32, high: f32, x: f32) -> f32 {
    let x = ((x - low) / (high - low)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Soft bumps from 0 to 1.
fn bumps(at: [f32; 2], count: [f32; 2], seed: u32) -> f32 {
    let ([x, y], count, inside) = square(at, count);
    let [right, up] = inside.map(|part| part * part * (3.0 - 2.0 * part));
    let value = |right, up| {
        let [a, _, b] = random([x + right, y + up], count, seed);
        0.5 + 0.5 * (a * TAU).sin() * (0.55 + 0.45 * b)
    };
    mix(
        mix(value(0, 0), value(1, 0), right),
        mix(value(0, 1), value(1, 1), right),
        up,
    )
}

/// Bumps without a visible grid: every corner has a slope in place of a height.
fn slopes(at: [f32; 2], count: [f32; 2], seed: u32) -> f32 {
    let ([x, y], count, [fx, fy]) = square(at, count);
    let [right, up] = [fx, fy].map(|f| f * f * f * (f * (f * 6.0 - 15.0) + 10.0));
    let value = |right: i32, up: i32| {
        let angle = TAU * random([x + right, y + up], count, seed)[0];
        angle.cos() * (fx - right as f32) + angle.sin() * (fy - up as f32)
    };
    let sum = mix(
        mix(value(0, 0), value(1, 0), right),
        mix(value(0, 1), value(1, 1), right),
        up,
    );
    (0.5 + 0.75 * sum).clamp(0.0, 1.0)
}

/// The nearest of random points, one in each square: how far it is, and its luck.
fn cell(at: [f32; 2], count: [f32; 2], seed: u32) -> (f32, [f32; 3]) {
    let ([x, y], count, inside) = square(at, count);
    let mut nearest = (9.0, [x, y]);
    for up in -1..=1 {
        for right in -1..=1 {
            let there = [x + right, y + up];
            let [a, b, _] = random(there, count, seed);
            let [a, b] = [a, b].map(|part| 0.5 + 0.38 * (TAU * part).sin());
            let away = (right as f32 + a - inside[0]).hypot(up as f32 + b - inside[1]);
            if away < nearest.0 {
                nearest = (away, there);
            }
        }
    }
    (nearest.0, random(nearest.1, count, seed + 50))
}

// ---- Ridges.

/// Where ridges run: `lines` of them across a map.
struct Net {
    lines: f32,
    /// In so many parts of the map every pair of neighbours may meet once, this
    /// share of them does, and half a meeting is so long, as a part of a part.
    parts: f32,
    share: f32,
    half: f32,
    seed: u32,
}

/// Where a place is between ridges.
struct Nearest {
    /// How far the middle of the nearest ridge is. 1 is half of the usual distance
    /// between two.
    away: f32,
    /// How far two ridges are apart here, if that is more than usual.
    apart: f32,
    id: i32,
    /// Counts ridges from the left, with the way to the next as decimals.
    along: f32,
}

impl Net {
    fn new(place: &Place, large: bool) -> Self {
        let kind = usize::from(!large);
        let lines = RIDGES[kind];
        let width = place.ridge() * RIDGES[0] / lines;
        let meetings = TALL / (MEET_AFTER[kind] * width);
        let parts = (meetings * 0.5).round().max(1.0);
        Self {
            lines,
            parts,
            share: (meetings * 0.5 / parts).min(1.0),
            half: MEETING * width * parts / TALL,
            seed: if large { 20 } else { 120 },
        }
    }

    /// How close a ridge and the next one are: 0 where they run straight, and 1
    /// where they meet.
    fn meet(&self, ridge: i32, y: f32) -> f32 {
        let lines = self.lines as i32;
        let ridge = ridge.rem_euclid(lines);
        let start = random([ridge, 0], [lines, 1], self.seed)[0];
        let even = ridge as f32 * (self.lines * 0.5).floor() / self.lines;
        let at = y * self.parts + mix(even, start, UNEVEN);
        let [place, long, luck] = random(
            [ridge, at.floor() as i32],
            [lines, self.parts as i32],
            self.seed + 1,
        );
        if luck > mix(1.0, self.share, UNEVEN) {
            return 0.0;
        }
        let half = (self.half * mix(1.0, 0.6 + 0.9 * long, UNEVEN)).min(0.5);
        let middle = 0.5 + (place - 0.5) * UNEVEN * (1.0 - 2.0 * half);
        step(0.0, 0.88, 1.0 - (at - at.floor() - middle).abs() / half)
    }

    fn nearest(&self, [x, y]: [f32; 2]) -> Nearest {
        let x = x * self.lines;
        let first = x.floor() as i32;
        let (mut left, mut right) = ((-9.0, first), (9.0, first));
        let mut before = self.meet(first - 2, y);
        for ridge in first - 1..first + 3 {
            let meets = self.meet(ridge, y);
            let away = ridge as f32 + 0.5 * (meets - before) - x;
            before = meets;
            if away <= 0.0 && away > left.0 {
                left = (away, ridge);
            }
            if away > 0.0 && away < right.0 {
                right = (away, ridge);
            }
        }
        // Ridges that meet overlap. Layers get wider for that, to keep their size.
        let far = 2.0 * right.0.min(-left.0);
        let near = far.min(1.0);
        let lost = 1.25 * self.half * mix(1.0, self.share, UNEVEN);
        let near = near - lost * near * near * (1.0 - near.powi(14));
        let id = if -left.0 < right.0 { left.1 } else { right.1 };
        Nearest {
            away: if far > 1.0 { far } else { near.clamp(0.0, 1.0) },
            apart: (right.0 - left.0).max(1.0),
            id: id.rem_euclid(self.lines as i32),
            along: left.1 as f32 - left.0 / (right.0 - left.0).max(1e-4),
        }
    }
}

impl Nearest {
    /// 0 in the middle of a ridge and 1 in that of a crack. Where ridges are far
    /// apart, the walls of the crack get wider, and not its floor.
    fn walls(&self, edge: f32) -> f32 {
        let edge = edge.min(0.98);
        let away = if self.away > edge {
            edge + (1.0 - edge) * (self.away - edge) / (self.apart - edge)
        } else {
            self.away
        };
        away.min(1.0)
    }
}

/// Breaks across ridge `id`. How far the nearest is in metres, its luck, and which
/// piece of the ridge this is.
fn breaks(id: i32, y: f32, count: f32, seed: u32) -> (f32, f32, i32) {
    let on = y * count;
    let here = on.floor() as i32;
    let at = |number: i32| {
        let [place, luck, _] = random([id, number], [4096, count as i32], seed);
        (number as f32 + 0.5 + 0.8 * (place - 0.5), luck)
    };
    let (away, luck) = (here - 1..=here + 1)
        .map(|number| {
            let (place, luck) = at(number);
            ((on - place).abs(), luck)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap();
    let piece = here + i32::from(on > at(here).0);
    (away * TALL / count, luck, piece.rem_euclid(count as i32))
}

// ---- Growing.

/// What a map says about one pixel.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spot {
    /// Metres above the bottom of the deepest crack.
    pub high: f32,
    /// The year in which the bark that shows here was made.
    pub year: f32,
    /// How lately it came to light, from 0 for long ago to 1.
    pub fresh: f32,
    pub color: [f32; 3],
}

/// What is known about a pixel before its neighbours are.
#[derive(Clone, Copy, Default)]
struct Rough {
    /// Years after `base`, the year of the outermost layer that is left: how far
    /// the crack goes, what fell off, and the layer that shows.
    base: f32,
    open: f32,
    off: f32,
    year: f32,
    /// The year of the wall without its roughness, and which layer that is.
    clean: f32,
    ring: f32,
    /// Everything that sits on top, in metres.
    cupped: f32,
    split: f32,
    noise: f32,
    luck: [f32; 3],
}

/// A map, row by row from the top.
pub fn grow(place: &Place, size: [usize; 2]) -> Vec<Spot> {
    let [wide, tall] = size;
    let nets = [Net::new(place, true), Net::new(place, false)];
    let at = |index: usize| {
        [
            ((index % wide) as f32 + 0.5) / wide as f32,
            1.0 - ((index / wide) as f32 + 0.5) / tall as f32,
        ]
    };
    // How much a number changes from a pixel to the next one across and up.
    let change = |index: usize, value: &dyn Fn(usize) -> f32| {
        let [x, y] = [index % wide, index / wide];
        let next = [y * wide + (x + 1) % wide, (y + 1) % tall * wide + x];
        next.map(|next| (value(next) - value(index)).abs())
            .iter()
            .sum::<f32>()
    };
    let rough: Vec<_> = (0..wide * tall)
        .map(|index| first_look(place, &nets, at(index)))
        .collect();
    let layered: Vec<_> = (0..wide * tall)
        .map(|index| {
            let changes = [
                change(index, &|other| rough[other].clean) / LAYER_YEARS,
                change(index, &|other| rough[other].ring),
            ];
            let pixels = wide as f32 / place.wide();
            add_layers(place, at(index), &rough[index], changes, pixels)
        })
        .collect();
    (0..wide * tall)
        .map(|index| {
            let change = change(index, &|other| layered[other].shade);
            finish(place, at(index), &rough[index], &layered[index], change)
        })
        .collect()
}

/// Uneven edges.
fn ragged(at: [f32; 2]) -> f32 {
    (bumps(at, [100.0, 64.0 * UP], 51) - 0.5) * 0.6
        + (bumps(at, [240.0, 150.0 * UP], 52) - 0.5) * 0.4
}

fn first_look(place: &Place, nets: &[Net; 2], at: [f32; 2]) -> Rough {
    let [x, y] = at;
    let years = place.years();
    let thick = place.thick;
    let sway = |count: [f32; 2], seed| bumps(at, [count[0], count[1] * UP], seed) - 0.5;

    // Ridges bend sideways and a little up and down, and in some places all of
    // them lean together.
    let across = RIDGES[0];
    let lean = (sway([1.0, 1.0], 17) * 0.75 + sway([2.0, 2.0], 18) * 0.25) * 2.4 * LEAN / across;
    let bent = [
        x + (sway([across, 7.0], 11) * 2.0 + sway([across * 3.0, 23.0], 12) * 0.8) * BEND * 0.55
            / across
            + lean,
        y + (sway([across * 2.0, 9.0], 13) + sway([across * 5.0, 19.0], 14) * 0.5)
            * 1.1
            * BEND
            * 0.55
            / 10.0,
    ];
    let large = nets[0].nearest(bent);

    // The outermost layer that is left. The oldest are narrow strips on top of high
    // ridges. Those break off, on some ridges sooner.
    let luck = random([large.id, 7], [30011; 2], 42)[0];
    let steepest = HIGHEST_RIDGE * (0.54 + 1.11 * luck) * PI / (across * AROUND);
    let too_high = |then: f32| (years - place.year(then)) * place.bark() > steepest * then;
    let mut outermost = FIRST_CRACKS.min(thick);
    if thick > FIRST_CRACKS && too_high(outermost) {
        let mut still_there = thick;
        for _ in 0..14 {
            let middle = (outermost + still_there) / 2.0;
            if too_high(middle) {
                outermost = middle;
            } else {
                still_there = middle;
            }
        }
    }

    // How much of the way around is crack now: small ones and large ones. And how
    // much of a ridge its old surface still covers.
    let small = place.small(thick);
    let wide = thick - small;
    let outer_small = place.small(outermost);
    let left = (1.0 - (wide - (outermost - outer_small)) / thick).max(0.02);
    let from_large = large.walls(left);

    // Small ridges sit on the large one they are part of. A large crack moves them
    // apart, and doesn't eat into them.
    let middle = (large.along + 0.5).floor();
    let side = 2.0 * (large.along - middle);
    let on = (from_large / left).max(side.abs()).min(1.0);
    let along = middle + 0.5 * side.signum() * on;
    let on_ridge = [
        along / across + sway([across * 4.0, 17.0], 15) * BEND * 0.35 / across,
        bent[1] + sway([across * 3.0, 29.0], 16) * BEND * 0.35 / 20.0,
    ];
    let little = nets[1].nearest(on_ridge);
    let top_part = outermost / (outermost + small - outer_small);
    let from_small = little.walls(top_part) * step(1.02, 0.9, from_large / left);

    // Rough walls, but not in the middle of a crack: its floor would get flat.
    let uneven = ragged(at);
    let roughen = |from: f32, amount: f32| {
        let jag = uneven * ROUGH * step(0.0, 0.25, from) * amount;
        let room = 1.0 - from + 1e-4;
        (from + jag * room / (room + jag.abs())).clamp(0.0, 1.0)
    };
    let from = [
        roughen(from_large, 0.25 * (1.0 - 0.7 * LAYERS)),
        roughen(from_small, 0.7),
    ];

    // A layer from when the trunk was thinner still covers as much as then. All
    // growth since is crack. The outermost layer that gets here is the one that shows.
    let first = |hidden: &dyn Fn(f32) -> bool| {
        let (mut low, mut high) = (0.0, thick);
        for _ in 0..16 {
            let middle = (low + high) / 2.0;
            if hidden(middle) {
                low = middle;
            } else {
                high = middle;
            }
        }
        place.year(high.clamp(outermost, thick))
    };
    let past_large = |from: f32| {
        let goal = wide - (1.0 - from) * thick;
        first(&|then| then - place.small(then) < goal)
    };
    let clean = past_large(from_large);
    let small_room = small - 0.004 * thick;
    let past_small =
        first(&|then| then * (1.0 - from[1]) < from[1] * (small_room - place.small(then)));
    let base = place.year(outermost);
    let span = (years - base).max(0.001);
    let depth =
        |year: f32, most: f32| ((year - base) / span).clamp(0.0, 1.0).powf(1.0 / SHAPE) * most;
    let crack = depth(past_large(from[0]), DEPTHS[0]).max(depth(past_small, DEPTHS[1]));

    // Breaks across ridges pull their pieces apart. Layers made since then reach
    // further into the gap.
    let up = y
        + (sway([11.0, 6.0], 56) * 0.2
            + sway([34.0, 18.0], 60) * 0.06
            + sway([110.0, 50.0], 57) * 0.02)
            / TALL;
    let count = TALL / (BREAK_AFTER * place.ridge());
    let count = [count, count * SMALL_PER_LARGE].map(|count| count.round().max(1.0));
    let of_large = breaks(large.id, up, count[0], 58);
    let of_small = breaks(little.id, up, count[1], 59);
    let gap =
        BREAK * 0.5 * (1.0 - outermost / thick) * (0.35 + 1.3 * bumps(at, [26.0, 9.0 * UP], 61));
    let apart = (1.0 - of_large.0 / (gap * (0.5 + 1.5 * of_large.1) + 1e-5))
        .max((1.0 - of_small.0 / (gap * (0.1 + 1.1 * of_small.1) + 1e-5)) * 0.8)
        .clamp(0.0, 1.0);
    let open = span * crack.max(apart.powf(0.7) * 0.6 * DEPTHS[1]);

    // Edges of old bark dry and curl up, but not the walls below them.
    let out = [from[0] / left, from[1] / top_part.max(0.02)].map(|out| out.min(1.0).powi(2));
    let cupped = CUPPED * (0.35 * out[0] + 0.65 * out[1]) * step(0.3, 0.0, open / span);

    // Chunks: the whole top of a small ridge between two breaks, now and then that
    // of a large one. All of a chunk shares its luck, so it falls in one go.
    let huge = random([large.id, of_large.2], [4096; 2], 44)[0] < 0.25;
    let (chunk, edge) = if huge {
        ([large.id, of_large.2], of_large.0)
    } else {
        ([little.id + 1500, of_small.2], of_small.0)
    };
    let luck = random(chunk, [4096; 2], 46);
    let ridge_luck = random([large.id, little.id], [30011; 2], 42);
    let wear = place.wear();
    let soft = (years - place.soft_from()).max(0.0);
    let share = soft / 200.0
        * mix(0.1, 1.1, wear)
        * FLAKING
        * (0.35 + 1.3 * ridge_luck[0])
        * (0.4 + 0.9 * HERE);
    let fallen = if luck[0] <= share {
        soft.min(mix(8.0, 45.0, wear) * (0.35 + 0.9 * luck[2]) * (0.6 + 0.4 * FLAKING))
    } else {
        0.0
    };
    // Where much falls on it, the ridges wear down to a common level.
    let level =
        (soft * (0.5 + 0.3 * ridge_luck[1] + 0.45 * luck[0])).min(span * (0.7 + 0.2 * luck[0]));
    let off = fallen.max(step(0.5, 1.0, wear) * level);

    // Some layers are thick and some thin.
    let ring = clean / LAYER_YEARS + sway([9.0, 5.0], 65) * 2.2 + sway([31.0, 14.0], 64) * 0.9;
    let ring = ring + 0.35 * (1.7 * ring).sin() + 0.12 * (2.9 * ring + 1.0).sin();
    // Edges of chunks stand a little apart, once there are cracks at all.
    let cracked = ((thick - FIRST_CRACKS) / 0.2).clamp(0.0, 1.0);
    Rough {
        base,
        open,
        off,
        year: open.max(off).min(span),
        clean,
        ring,
        cupped,
        split: (1.0 - edge / 0.05 * 6.0).max(0.0) * 0.004 * cracked,
        noise: uneven,
        luck,
    }
}

/// How far a chunk is from cracks, which decides how easily it falls.
const HERE: f32 = 0.85;
/// Breaks across small ridges come this much more often than across large ones.
const SMALL_PER_LARGE: f32 = 2.6;

/// A pixel with the layers on the walls of its crack.
#[derive(Clone, Copy, Default)]
struct Layered {
    year: f32,
    /// How clearly its layer shows, how far up in it this is, and its luck.
    show: f32,
    wall: f32,
    part: f32,
    luck: [f32; 3],
    /// Which step of the scale from the newest to the oldest colour.
    shade: f32,
}

/// `changes` says how many layers fit into a pixel here, straight and as they are.
/// `pixels` is how many there are to a metre.
fn add_layers(
    place: &Place,
    at: [f32; 2],
    rough: &Rough,
    changes: [f32; 2],
    pixels: f32,
) -> Layered {
    let years = place.years();
    let span = (years - rough.base).max(0.001);
    let part = rough.ring - rough.ring.floor();
    let luck = random([rough.ring.floor() as i32, 3], [4096; 2], 62);
    // Only where a wall cuts through layers: flat places show just one of them.
    let deep = (rough.clean - rough.base) / span;
    let fell = (rough.year - rough.open) * 100.0 * place.bark() > 0.0001;
    let wall = if fell {
        0.0
    } else {
        step(0.02, 0.1, deep) * step(1.0, 0.97, deep) * step(8.0, 40.0, changes[0] * pixels)
    };
    // Too thin for the picture, they fade away.
    let show = LAYERS
        * wall
        * (1.0 - step(0.3, 0.75, changes[0].max(changes[1] * 0.8)))
        * step(0.2, 0.65, bumps(at, [26.0, 11.0 * UP], 66));

    // In whole sheets. Bark that isn't many years thick yet has thinner ones.
    let sheet = SHEET_YEARS.min(span * 0.1);
    let sheets = rough.year / sheet;
    let whole = (sheets + rough.luck[1] + rough.noise * ROUGH * 0.6).floor() - rough.luck[1]
        + 0.35 * rough.luck[2] * step(0.0, 1.0, sheets);
    let year = mix(
        rough.year,
        (whole * sheet).max(0.0),
        0.8 * (1.0 - 0.85 * LAYERS * wall),
    );
    // Some layers are hard and some soft, so they are ledges.
    let ledge = step(0.45, 0.95, part) - part + (luck[0] - 0.5) * 0.7 * (PI * part).sin();
    let year = (year + show * LAYER_YEARS * ledge).clamp(0.0, span);
    Layered {
        year,
        show,
        wall,
        part,
        luck,
        shade: (1.0 - year / span * (span * 0.1).min(1.0)) * years / shade_years(years)
            + (rough.noise - 0.5) * 0.6,
    }
}

/// How many years have the same shade: fewer on a young tree.
fn shade_years(years: f32) -> f32 {
    SHADE_YEARS.min(years / 8.0)
}

/// Bumps as wide as they are tall, `up` of them to a map. On a thicker trunk they
/// fade to twice as many across, so that they neither stretch nor jump.
struct Even {
    across: [f32; 2],
    fade: f32,
}

impl Even {
    fn new(place: &Place, up: f32) -> Self {
        let doublings = (up * place.wide() / TALL).max(1.0).log2();
        let few = doublings.floor().exp2();
        Self {
            across: [few, few * 2.0],
            fade: step(0.2, 0.8, doublings - doublings.floor()),
        }
    }

    fn mix(&self, value: impl Fn(f32, usize) -> f32) -> f32 {
        let [few, many] = self.across;
        mix(value(few, 0), value(many, 1), self.fade)
    }
}

fn even_bumps(place: &Place, at: [f32; 2], up: f32, seed: u32) -> f32 {
    Even::new(place, up).mix(|across, which| bumps(at, [across, up], seed + which as u32 * 400))
}

/// Bumps in four sizes.
fn grit(place: &Place, at: [f32; 2]) -> f32 {
    Even::new(place, 180.0).mix(|across, _| {
        let (mut sum, mut all, mut weight, mut size) = (0.0, 0.0, 1.0, 1.0);
        for octave in 0..4 {
            sum += weight * slopes(at, [across * size, 90.0 * size], 300 + octave);
            all += weight;
            weight *= 0.55;
            size *= 2.0;
        }
        sum / all
    })
}

/// `change` says how many shades fit into a pixel here.
fn finish(place: &Place, at: [f32; 2], rough: &Rough, layered: &Layered, change: f32) -> Spot {
    let [x, y] = at;
    let years = place.years();
    let span = (years - rough.base).max(0.001);
    let &Rough {
        open, off, luck, ..
    } = rough;
    let &Layered {
        year, show, part, ..
    } = layered;
    // In centimetres.
    let gone = (open.max(off).min(span) - open) * 100.0 * place.bark();

    let grit = grit(place, at);
    let wavy = [x + (bumps(at, [9.0, 5.0], 70) - 0.5) * 0.05, y];
    let fibre = |noise: f32| 1.0 - (noise * 2.0 - 1.0).abs();
    let fibres = fibre(slopes(wavy, [21.0, 3.0], 71)) * 0.65
        + fibre(slopes(at, [21.0 * 2.3, 6.0], 72)) * 0.35;
    let blisters = step(0.62, 0.95, even_bumps(place, at, 64.0, 75));
    let ledge = step(0.0, 0.7, 1.0 - part) * 0.6 + (layered.luck[0] - 0.5) * 0.8 + 0.4;
    let mut high = (span - year) * place.bark()
        + rough.cupped
        + show * 0.0035 * ledge
        + grit * BUMPS * (1.0 - 0.55 * LAYERS * layered.wall)
        + fibres * FIBRES
        + blisters * BLISTERS
        + 0.004
        - rough.split;

    // When the chunk here last fell. Its colour is new then, and turns back.
    let turn = mix(60.0, 12.0, place.wear());
    let ago = (luck[2] * 37.0 + years / turn).fract() * turn;
    let red = 1.0 - ((ago / SHADE_YEARS).floor() * SHADE_YEARS / GREY_AFTER).min(1.0);
    let fresh = if gone > 0.0 {
        mix(0.35, 1.0, luck[2]) * (0.55 + 0.45 * HERE) * red
    } else {
        0.0
    };
    let soft = step(0.2, 0.55, gone)
        * step(place.soft_from(), place.soft_from() + 60.0, years)
        * step(0.0, 0.3, red);

    // How long this has been in the weather: the oldest layers for as long as there
    // is a tree, the floor of a crack hardly. The outermost bark counts from year 0.
    let shade = (layered.shade + 0.5).floor();
    let worn = (shade * shade_years(years) / years).clamp(0.0, 1.0);
    let own = random([shade.max(0.0) as i32, 9], [4096; 2], 67)[0] - 0.5;
    let own = own * 0.22 * (1.0 - step(0.3, 0.8, change));
    let worn = (worn + own * step(0.0, 0.1, worn) * step(1.0, 0.9, worn)).clamp(0.0, 1.0)
        * (years / YOUNG_GREY_AFTER).min(1.0);
    // Where a chunk fell it is as old as that, in shades from its rim to its middle.
    let rim = (open.max(off).min(span) - open) / off.max(1.0) + (rough.noise - 0.5) * 0.25;
    let bare = step(0.02, 0.12, gone) * step(0.0, 0.9, rim);
    let worn = if bare >= 0.001 {
        let to = mix(worn, 1.0 - red, bare);
        let shades = (GREY_AFTER / SHADE_YEARS).max(1.0) * 2.0;
        mix(to, (to * shades + 0.5).floor() / shades, 0.6)
    } else {
        worn
    };

    let above = (1.0 - open / (span * DEPTHS[1])).clamp(0.0, 1.0);
    let film = LICHEN + (even_bumps(place, at, 9.0, 92) - 0.5) * 0.5 + (above - 0.8) * 0.25;
    let film = step(0.0, 0.6, film) * mix(1.0, step(0.35, 0.9, worn), BY_AGE);
    let aged = blend(NEWEST, HARD, step(0.1, 0.55, worn));
    let patchy = worn + (even_bumps(place, at, 14.0, 63) - 0.5) * 0.35;
    let aged = blend(aged, OLDEST, step(0.5, 1.0, patchy));
    let hard = blend(HARD, aged, BY_AGE);
    let old = blend(WEATHERED, aged, BY_AGE);
    let number = [0.27, 0.54, 0.77].iter().filter(|end| luck[1] >= **end);
    let facet = FACETS[number.count()];
    let facet = blend(facet, blend(facet, NEWEST, 0.55), BY_AGE);
    let color = blend(
        blend(hard, FILM, film * (1.0 - 0.5 * BY_AGE)),
        blend(blend(old, FILM, film * 0.5), facet, fresh * fresh * 1.1),
        soft,
    );
    // Little light gets into a crack.
    let dark = (1.0 - above).powi(2) * (span * place.bark() / 0.03).min(1.0);
    let color = blend(
        color,
        DEEP,
        dark * (1.0 - 0.6 * BY_AGE) * step(0.0, 0.02, open),
    );
    // Each layer has a shade of its own, and it is darker under its ledge.
    let ledge =
        (layered.luck[1] - 0.5) * 0.5 - 0.45 * step(0.5, 0.85, part) * step(1.0, 0.92, part);
    let color = color.map(|channel| channel * (1.0 + show * ledge));
    let pale = if layered.luck[2] >= 0.72 { 0.45 } else { 0.0 };
    let color = blend(
        color,
        FACETS[3].map(|channel| channel * 0.85),
        show * pale * step(0.0, 0.2, part) * step(0.6, 0.4, part),
    );
    let light = 1.0
        + ((luck[1] * 7.0).fract() - 0.5) * 0.45 * 0.7
        + (grit - 0.5) * 0.6
        + (fibres - 0.6) * (FIBRES * 60.0);
    let mut color = color.map(|channel| channel * light);

    // Splotches of lichen.
    let much = step(0.25, 1.0, LICHEN);
    let squares = Even::new(place, 9.0);
    let drift = [83, 84].map(|seed| (even_bumps(place, at, 26.0, seed) - 0.5) * 0.05);
    let there = [x + drift[0] / (place.wide() / TALL).max(0.1), y + drift[1]];
    let splotch = [(0, 85, 1.0 - squares.fade), (1, 86, squares.fade)]
        .map(|(which, seed, amount)| {
            let (away, luck) = cell(there, [squares.across[which], 9.0], seed);
            let reach = luck[0] * 0.5 * (0.4 + 0.8 * much) * amount + 0.06 * much;
            if luck[1] <= much * 0.95 {
                step(reach, reach * 0.75, away)
            } else {
                0.0
            }
        })
        .into_iter()
        .fold(0.0, f32::max);
    let splotch = splotch
        * step(0.25, 0.7, above)
        * step(0.2, 0.5, even_bumps(place, at, 80.0, 87) + much * 0.25)
        * (1.0 - 0.8 * soft * fresh);
    let crust = 0.8 + 0.3 * even_bumps(place, at, 130.0, 88);
    color = blend(color, SPLOTCH.map(|channel| channel * crust), splotch * 0.9);
    high += splotch * 0.001;
    Spot {
        high: high.max(0.0),
        year: rough.base + year,
        fresh,
        color: color.map(|channel| channel.clamp(0.0, 255.0)),
    }
}

/// As if the sun came from the upper left, to judge the shape.
fn lit(place: &Place, spots: &[Spot], [wide, tall]: [usize; 2]) -> Vec<[f32; 3]> {
    let pixel = [place.wide() / wide as f32, TALL / tall as f32];
    let at = |x: usize, y: usize| spots[y % tall * wide + x % wide].high;
    (0..wide * tall)
        .map(|index| {
            let [x, y] = [index % wide, index / wide];
            let right = (at(x + 1, y) - at(x + wide - 1, y)) / (2.0 * pixel[0]);
            let down = (at(x, y + 1) - at(x, y + tall - 1)) / (2.0 * pixel[1]);
            let long = (right * right + down * down + 1.0).sqrt();
            let sun = ((right * 0.62 + down * 0.45 + 0.64) / long).max(0.0);
            (spots[index].color).map(|part| (part * (0.45 + sun)).min(255.0))
        })
        .collect()
}

fn highest(spots: &[Spot]) -> f32 {
    spots.iter().map(|spot| spot.high).fold(0.0, f32::max)
}

/// Writes a height map and colours for every place, and one picture of them all.
pub fn export(folder: &str) -> io::Result<()> {
    let folder = Path::new(folder);
    fs::create_dir_all(folder)?;
    let save = |name: String, image: &[[f32; 3]], size| {
        let image: Vec<_> = (image.iter())
            .map(|[r, g, b]| [*r as u8, *g as u8, *b as u8, 255])
            .collect();
        fs::write(folder.join(name), leaf_files::write(&image, size))
    };
    // At the same time, because every one takes a while.
    let maps = std::thread::scope(|scope| {
        let tasks = PLACES.map(|place| scope.spawn(move || grow(&place, SIZE)));
        tasks.map(|task| task.join().expect("growing bark failed"))
    });
    let mut notes = format!(
        "White is the highest point of each map, black the lowest. Maps are {TALL} m tall and \
         reach half of the way around.\r\n\r\n"
    );
    // Side by side, 2 x 4 m of every trunk: heights, colours, and lit.
    const PANEL: [usize; 2] = [384, 768];
    const SHOWN: f32 = 2.0;
    let wide = PANEL[0] * PLACES.len();
    let mut sheet = vec![[255.0; 3]; wide * PANEL[1] * 3];
    for (number, (place, spots)) in PLACES.iter().zip(&maps).enumerate() {
        let highest = highest(spots);
        let heights: Vec<_> = (spots.iter())
            .map(|spot| [spot.high / highest * 255.0; 3])
            .collect();
        let colors: Vec<_> = spots.iter().map(|spot| spot.color).collect();
        save(format!("{}_height.tga", place.name), &heights, SIZE)?;
        save(format!("{}_color.tga", place.name), &colors, SIZE)?;
        let line = format!(
            "{}: white is {:.1} cm, {:.2} m wide\r\n",
            place.name,
            highest * 100.0,
            place.wide()
        );
        print!("{line}");
        notes += &line;
        let images = [heights, colors, lit(place, spots, SIZE)];
        for (row, image) in images.iter().enumerate() {
            for index in 0..PANEL[0] * PANEL[1] {
                let [x, y] = [index % PANEL[0], index / PANEL[0]];
                // Nine places in every pixel.
                let mut sum = [0.0; 3];
                for part in 0..9 {
                    let metres = [x * 3 + part % 3, y * 3 + part / 3]
                        .map(|third| (third as f32 + 0.5) / 3.0 * SHOWN / PANEL[0] as f32);
                    let column = (metres[0] / place.wide()).fract() * SIZE[0] as f32;
                    let line = metres[1] / TALL * SIZE[1] as f32;
                    let pixel = image[line as usize * SIZE[0] + column as usize];
                    sum = std::array::from_fn(|channel| sum[channel] + pixel[channel] / 9.0);
                }
                sheet[(row * PANEL[1] + y) * wide + number * PANEL[0] + x] = sum;
            }
        }
    }
    save("all.tga".to_owned(), &sheet, [wide, PANEL[1] * 3])?;
    fs::write(folder.join("heights.txt"), notes)
}

#[cfg(test)]
mod tests {
    use std::sync::LazyLock;

    use super::*;

    /// Moss climbs higher on older bark, and the shader has to know which is the oldest.
    #[test]
    fn the_shader_knows_the_oldest_bark() {
        let shader = include_str!("../../../crates/render/src/trees.wgsl");
        let line = format!("const LAST_BARK = {:.1};", (FOR_GAME.len() - 1) as f32);
        assert!(shader.lines().any(|other| other == line), "{line}");
    }

    /// Small maps, and all tests share them, because growing them takes a while.
    const SMALL: [usize; 2] = [128, 256];

    static MAPS: LazyLock<Vec<Vec<Spot>>> = LazyLock::new(|| {
        std::thread::scope(|scope| {
            let tasks = PLACES.map(|place| scope.spawn(move || grow(&place, SMALL)));
            tasks.map(|task| task.join().unwrap()).into()
        })
    });

    fn share(number: usize, is_so: impl Fn(&Spot) -> bool) -> f32 {
        let spots = &MAPS[number];
        spots.iter().filter(|spot| is_so(spot)).count() as f32 / spots.len() as f32
    }

    #[test]
    fn cracks_get_deeper_and_wider_with_age() {
        // From young to old, and the last one on the sheltered side.
        let depths = [0, 1, 2, 3, 5].map(|number| highest(&MAPS[number]));
        assert!(
            depths.is_sorted_by(|young, old| *old > young * 1.3),
            "{depths:?}"
        );
        // Van Pelt: up to 35 cm.
        assert!((0.3..0.38).contains(&depths[4]), "{depths:?}");
        // How many centimetres of crack there are, for every one there is of them.
        let wide = [1, 2, 5].map(|number| {
            let half = highest(&MAPS[number]) / 2.0;
            share(number, |spot| spot.high < half) * PLACES[number].wide() / RIDGES[0]
        });
        assert!(
            wide.is_sorted_by(|young, old| *old > young * 1.5),
            "{wide:?}"
        );
    }

    #[test]
    fn colours_come_with_age_from_the_foot_up_and_where_bark_wears_off() {
        let colorful = [0, 1, 2, 3, 4, 5, 6].map(|number| share(number, |spot| spot.fresh > 0.4));
        println!("{colorful:?}");
        let [smooth, small, deep, foot, high_up, sheltered, worn] = colorful;
        assert_eq!([smooth, small, deep, high_up], [0.0; 4]);
        assert!(foot > 0.02 && worn > foot * 2.0 && worn > sheltered * 5.0);
    }

    #[test]
    fn worn_bark_is_smoother_but_still_thick() {
        let [sheltered, worn] = [5, 6].map(|number| {
            let spots = &MAPS[number];
            let mean = spots.iter().map(|spot| spot.high).sum::<f32>() / spots.len() as f32;
            let off = spots.iter().map(|spot| (spot.high - mean).powi(2));
            [mean, (off.sum::<f32>() / spots.len() as f32).sqrt()]
        });
        assert!(worn[1] < sheltered[1] * 0.5, "{sheltered:?} {worn:?}");
        assert!(worn[0] > 0.05, "{worn:?}");
    }

    #[test]
    fn maps_repeat_without_a_seam_and_are_always_the_same() {
        let [wide, tall] = SMALL;
        assert_eq!(MAPS[3], grow(&PLACES[3], SMALL));
        for (place, spots) in PLACES.iter().zip(MAPS.iter()) {
            // The jump from one row or column to the next, averaged along it.
            let jump = |count: usize, a: &dyn Fn(usize) -> usize, b: &dyn Fn(usize) -> usize| {
                let jumps = (0..count).map(|at| (spots[a(at)].high - spots[b(at)].high).abs());
                jumps.sum::<f32>() / count as f32
            };
            let columns = |x: usize| jump(tall, &|y| y * wide + x, &|y| y * wide + (x + 1) % wide);
            let rows = |y: usize| jump(wide, &|x| y * wide + x, &|x| (y + 1) % tall * wide + x);
            for (line, count) in [(&columns as &dyn Fn(usize) -> f32, wide), (&rows, tall)] {
                let usual = (0..count - 1).map(line).fold(0.0, f32::max);
                assert!(line(count - 1) <= usual, "{place:?}");
            }
        }
    }

    #[test]
    fn cracks_are_darker_in_the_game_and_every_trunk_finds_its_bark() {
        let size = [64, 128];
        let flat = average(&[2.0; 64 * 128], size, [3, 5]);
        assert!(flat.iter().all(|value| (value - 2.0).abs() < 1e-3));
        let place = &FOR_GAME[4];
        let spots = grow(place, SMALL);
        let images = shaded(place, &spots, SMALL);
        let light = |keep: &dyn Fn(&Spot) -> bool| {
            let kept = spots.iter().zip(&images).filter(|(spot, _)| keep(spot));
            let ratios = kept.map(|(spot, pixel)| f32::from(pixel[1]) / spot.color[1].max(1.0));
            let ratios: Vec<_> = ratios.collect();
            ratios.iter().sum::<f32>() / ratios.len() as f32
        };
        let half = highest(&spots) / 2.0;
        let [low, high] = [
            light(&|spot| spot.high < half),
            light(&|spot| spot.high > half),
        ];
        assert!(low < high * 0.9, "{low} {high}");
        // Never younger further down, and exact for the trunks they are made for.
        let steps: Vec<_> = (1..250)
            .map(|cm| which(&FOR_GAME, cm as f32 / 100.0))
            .collect();
        assert!(steps.is_sorted() && steps[0] == 0.0 && steps[248] == 5.0);
        for (number, place) in FOR_GAME.iter().enumerate() {
            assert!((which(&FOR_GAME, place.thick) - number as f32).abs() < 1e-4);
        }
    }

    #[test]
    fn branches_are_as_grey_as_the_plates_of_trunks() {
        let kind = &crate::species::KINDS[0];
        let branch = crate::trees::branch_color(kind);
        for place in &FOR_GAME[1..4] {
            let spots = grow(place, SMALL);
            let images = shaded(place, &spots, SMALL);
            let top = highest(&spots) * 0.6;
            let plates = (spots.iter().zip(&images))
                .filter(|(spot, _)| spot.high > top && spot.fresh < 0.05);
            let plates: Vec<_> = plates.map(|(_, pixel)| pixel).collect();
            for (part, branch) in branch.iter().enumerate() {
                let sum: f32 = plates.iter().map(|pixel| f32::from(pixel[part])).sum();
                let plate = sum / plates.len() as f32;
                assert!(
                    (plate - branch).abs() < 9.0,
                    "{} {plate} {branch}",
                    place.name
                );
            }
        }
    }

    #[test]
    fn a_young_trunk_turns_grey_slowly_and_stays_grey() {
        // How much redder than blue the bark is, year by year.
        let red = [1, 2, 3, 4, 5, 8, 12, 15, 17, 19, 21, 24, 30].map(|age| {
            let years = age as f32;
            // As thick as in the recipe.
            let place = Place {
                age: years,
                thick: 2.0 * (years / 600.0).powf(0.7),
                height: 0.0,
                ..PLACES[0]
            };
            let spots = grow(&place, [64, 128]);
            let sum: f32 = spots.iter().map(|spot| spot.color[0] - spot.color[2]).sum();
            sum / spots.len() as f32
        });
        println!("{red:?}");
        assert!(red[0] > red[4] + 20.0, "{red:?}");
        let leaps = red.windows(2).map(|pair| (pair[0] - pair[1]).abs());
        assert!(leaps.fold(0.0, f32::max) < 25.0, "{red:?}");
        let later = &red[4..];
        let least = later.iter().copied().fold(f32::MAX, f32::min);
        assert!(later.iter().all(|red| *red < least + 15.0), "{red:?}");
    }
}
