//! 300,000 years of weather, from the land of today to the land of the game.
//!
//! In every step the land rises, rivers cut into it, slopes wear back, soil
//! creeps downhill, and some hillsides fail as landslides. How fast that goes
//! depends on the rock that is at the surface at that moment.
//!
//! The speeds come from the land itself. It has had millions of years to get
//! used to its own uplift, so the usual steepness for each kind of rock and
//! amount of water is where cutting and uplift are equally fast. Steeper than
//! usual cuts down, flatter than usual rises. See [`usual_slope`].
//!
//! No two places are the usual one, though. A gully or a spur of today has
//! outlived a lot of erosion already, so most of it must be there because its
//! own bit of rock is weaker or stronger. See [`IN_BALANCE`].
//!
//! To run it, from the top folder of the project. It takes about 2 minutes:
//!
//! ```text
//! cargo run --release -p baker -- evolve \
//!     tools/baker/data/today.heights tools/baker/data/today.geology \
//!     assets/old_cascades.heights assets/old_cascades.geology
//! ```

use std::{cmp::Reverse, collections::BinaryHeap};

use sim::Bedrock;

/// Metres between two heights, as in `sim::Survey`.
const CELL: f64 = 8.0;
const YEARS: f64 = 300_000.0;
const STEPS: usize = 75;
const STEP_YEARS: f64 = YEARS / STEPS as f64;
/// Metres per year that the land rises, and wears down on average. Measured
/// nearby: 0.06 to 0.12 mm in the Oregon Coast Range, 0.08 to 0.57 mm in the
/// Cascades of Washington.
const UPLIFT: f64 = 0.000_15;
/// How much of the difference between a place and the usual one is there to
/// stay. With 1, nothing would ever change. With 0, all small shapes melt away.
/// Chosen so that the land stays about as rough as it is today.
const IN_BALANCE: f64 = 0.8;
/// Land whose water makes the ground as wet as it gets, in square metres.
const SOAKING: f64 = 100_000.0;
/// How steep the ground usually is for the land whose water passes there, from
/// 64 square metres on, each time for 10 times the land of two entries before.
/// Measured on the land of today.
const SLOPES: [f64; 14] = [
    0.42, 0.36, 0.31, 0.27, 0.245, 0.225, 0.19, 0.155, 0.115, 0.07, 0.04, 0.022, 0.012, 0.007,
];
/// How fast soil creeps downhill, in square metres per year. Measured in the
/// Oregon Coast Range.
const CREEP: f64 = 0.003;
/// How steep ground can be before all soil has gone, and before it gets thin.
const NO_SOIL: f64 = 1.2;
const THIN_SOIL: f64 = 0.8;

/// Places to test for a landslide in every step.
const TRIALS: usize = 900;
/// How far a landslide reaches up from its foot, and its debris down, in cells.
const REACH: i32 = 50;
/// Thinner ones don't count: the slopes and the soil already do that.
const THINNEST_SLIDE: f64 = 15.0;
/// The share of a landslide that leaves the hollow it came from.
const RUNS_OUT: f64 = 0.5;
/// Metres of loose ground that a geologist would draw on a map.
const ON_THE_MAP: f64 = 2.0;
/// A guess at how thick the landslides on the map are, in metres.
const MAPPED_SLIDE: f64 = 60.0;

/// Years since glaciers last came through the valleys and covered older slides.
const LAST_ICE: f64 = 20_000.0;
/// How steep any ground may become, as a rise per metre, and how much steeper
/// than today a place that is steeper already.
const STEEP_AT_LEAST: f64 = 0.8;
const STEEPER_THAN_TODAY: f64 = 1.3;

/// How hard the debris of landslides is.
const SLIDE: u8 = 30;

/// What loose ground is made of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Loose {
    /// What the map shows today. Till and gravel stay as thick as they are:
    /// every ice age brings new ones.
    Old,
    Slide,
    /// Washed into a hollow.
    Washed,
}

/// Which units of the map new loose ground belongs to.
#[derive(Clone, Copy)]
pub struct NewGround {
    pub slide: u8,
    pub washed: u8,
}

pub struct Land<'a> {
    side: usize,
    heights: Vec<f64>,
    today: Vec<f64>,
    /// How much steeper than usual each place is by itself, see [`IN_BALANCE`].
    own: Vec<f64>,
    /// How steep each place may become.
    steepest: Vec<f64>,
    /// Metres of loose ground on top of the rock.
    loose: Vec<f64>,
    kind: Vec<Loose>,
    bedrock: &'a Bedrock<'a>,
    /// Which way the water goes, see [`Land::find_ways_out`].
    next: Vec<u32>,
    order: Vec<u32>,
    /// Square metres of land whose water passes here.
    area: Vec<f64>,
    /// How far the land has risen since today, in metres.
    risen: f64,
    random: u64,
    pub slides: usize,
}

/// How steep the ground usually is in this rock with the water of `area` square
/// metres.
fn usual_slope(area: f64, hardness: u8) -> f64 {
    let along = ((area / 64.0).log10() * 2.0).clamp(0.0, SLOPES.len() as f64 - 1.001);
    let [from, to] = [SLOPES[along as usize], SLOPES[along as usize + 1]];
    // 76 is the average steepness of all rivers here.
    (from + (to - from) * along.fract()) * river_steepness(hardness) / 76.0
}

/// How steep a river is in this rock where the cutting keeps up with the
/// uplift, for one square metre of land above it. Measured on today's rivers:
/// 39 in gravel, 46 in till, 52 in slides, 64 in mudflow rock, 80 in lava and
/// 95 in basalt. That is close to a straight line through the hardness.
fn river_steepness(hardness: u8) -> f64 {
    36.0 + f64::from(hardness) * 0.22
}

/// How steep a whole hillside of this rock can be before it fails.
fn stable_slope(hardness: u8) -> f64 {
    0.22 + f64::from(hardness) / 255.0 * 0.38
}

impl<'a> Land<'a> {
    /// `file` has the heights as `terrain.rs` makes them.
    pub fn read(file: &[u8], bedrock: &'a Bedrock<'a>) -> Result<Self, String> {
        let (pairs, rest) = file.as_chunks();
        let side = pairs.len().isqrt();
        let patches = bedrock.geology.surface.len();
        if side * side != pairs.len() || !rest.is_empty() || (side / 2).pow(2) != patches {
            return Err("the heights don't fit the geological map".into());
        }
        let heights = pairs
            .iter()
            .map(|pair| f64::from(u16::from_le_bytes(*pair)) / 16.0);
        Ok(Self::new(side, heights.collect(), bedrock))
    }

    fn new(side: usize, heights: Vec<f64>, bedrock: &'a Bedrock<'a>) -> Self {
        let count = side * side;
        let mut land = Self {
            side,
            today: heights.clone(),
            heights,
            own: Vec::new(),
            steepest: Vec::new(),
            loose: vec![0.0; count],
            kind: vec![Loose::Old; count],
            bedrock,
            next: vec![0; count],
            order: Vec::with_capacity(count),
            area: vec![0.0; count],
            risen: 0.0,
            random: 1,
            slides: 0,
        };
        let geology = &bedrock.geology;
        for at in 0..count {
            let unit = geology.surface[land.patch(at)];
            let rock = geology.units[usize::from(unit)].rock;
            if geology.rocks[usize::from(rock)].loose {
                land.loose[at] = MAPPED_SLIDE;
            }
        }
        land
    }

    pub fn evolve(&mut self) {
        self.find_ways_out();
        self.collect_water();
        self.own = (0..self.heights.len())
            .map(|at| self.find_own(at))
            .collect();
        let steepest = |at: usize| {
            let slope =
                |(there, far): (usize, f64)| (self.heights[at] - self.heights[there]).abs() / far;
            let today = self.around(at).map(slope).fold(0.0, f64::max);
            (today * STEEPER_THAN_TODAY).max(STEEP_AT_LEAST)
        };
        self.steepest = (0..self.heights.len()).map(steepest).collect();
        for _ in 0..STEPS {
            self.find_ways_out();
            self.fill_hollows();
            self.collect_water();
            self.rise_and_cut();
            self.risen += UPLIFT * STEP_YEARS;
            self.crumble();
            self.creep();
            for _ in 0..TRIALS {
                self.maybe_slide();
            }
        }
        self.find_ways_out();
        self.fill_hollows();
    }

    /// The heights in the format they were read in.
    pub fn heights(&self) -> Vec<u8> {
        let steps = |height: &f64| ((height * 16.0).round() as u16).to_le_bytes();
        self.heights.iter().flat_map(steps).collect()
    }

    /// Which unit is at the surface of every patch now.
    pub fn surface(&self, new: NewGround) -> Vec<u8> {
        let geology = &self.bedrock.geology;
        let across = self.side / 2;
        let patch = |index: usize| {
            let middle = (index / across * 2 + 1) * self.side + index % across * 2 + 1;
            if self.loose[middle] < ON_THE_MAP {
                return geology.beneath[index];
            }
            match self.kind[middle] {
                Loose::Old => geology.surface[index],
                Loose::Slide => new.slide,
                Loose::Washed => new.washed,
            }
        };
        (0..across * across).map(patch).collect()
    }

    fn patch(&self, at: usize) -> usize {
        let across = self.side / 2;
        let [x, z] = [at % self.side, at / self.side].map(|along| (along / 2).min(across - 1));
        z * across + x
    }

    fn is_edge(&self, at: usize) -> bool {
        let (x, z) = (at % self.side, at / self.side);
        x == 0 || z == 0 || x == self.side - 1 || z == self.side - 1
    }

    /// The points around one and how far away they are.
    fn around(&self, at: usize) -> impl Iterator<Item = (usize, f64)> + use<> {
        let side = self.side as i32;
        let (x, z) = (at as i32 % side, at as i32 / side);
        const NEAR: [(i32, i32); 8] = [
            (0, -1),
            (-1, 0),
            (1, 0),
            (0, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
            (1, 1),
        ];
        NEAR.into_iter()
            .enumerate()
            .filter_map(move |(i, (right, down))| {
                let (x, z) = (x + right, z + down);
                let inside = (0..side).contains(&x) && (0..side).contains(&z);
                let far = if i < 4 {
                    CELL
                } else {
                    CELL * std::f64::consts::SQRT_2
                };
                inside.then(|| ((z * side + x) as usize, far))
            })
    }

    /// How hard the solid rock is at a place, `below` metres under the surface.
    fn rock(&self, at: usize, below: f64) -> u8 {
        let geology = &self.bedrock.geology;
        let patch = self.patch(at);
        let mapped = geology.surface[patch];
        let rock = geology.units[usize::from(mapped)].rock;
        let unit = if geology.rocks[usize::from(rock)].loose {
            geology.beneath[patch]
        } else {
            mapped
        };
        let place = [at % self.side, at / self.side].map(|along| along as i32 * CELL as i32);
        // The beds rise with the land. The game knows where they are at the end.
        let still_to_rise = UPLIFT * YEARS - self.risen;
        let height = ((self.heights[at] - below + still_to_rise) * 1024.0) as i32;
        geology.rocks[usize::from(self.bedrock.rock(unit, place, height, 0))].hardness
    }

    /// The same, for the loose ground on top.
    fn loose_hardness(&self, at: usize) -> u8 {
        if self.kind[at] == Loose::Old {
            let geology = &self.bedrock.geology;
            let rock = geology.units[usize::from(geology.surface[self.patch(at)])].rock;
            if geology.rocks[usize::from(rock)].loose {
                return geology.rocks[usize::from(rock)].hardness;
            }
        }
        SLIDE
    }

    /// Compares a place with the usual one. Over a few points along the water,
    /// because weak rock isn't one point wide.
    fn find_own(&self, at: usize) -> f64 {
        let (mut end, mut far) = (at, 0.0);
        for _ in 0..4 {
            let there = self.next[end] as usize;
            if there != end {
                far += self.step_to(end, there);
                end = there;
            }
        }
        if end == at {
            return 1.0;
        }
        let hardness = if self.loose[at] > 0.0 {
            self.loose_hardness(at)
        } else {
            self.rock(at, 0.0)
        };
        let slope = (self.heights[at] - self.heights[end]) / far;
        let steeper = slope / usual_slope(self.area[at], hardness);
        steeper.clamp(0.05, 5.0).powf(IN_BALANCE)
    }

    /// Metres from a point to one beside it.
    fn step_to(&self, at: usize, there: usize) -> f64 {
        if at.abs_diff(there) == 1 || at.abs_diff(there) == self.side {
            CELL
        } else {
            CELL * std::f64::consts::SQRT_2
        }
    }

    /// Finds the neighbour that every point's water goes to, and an order in
    /// which that one always comes first. See `find_ways_out` in `sim`.
    fn find_ways_out(&mut self) {
        let key = |height: f64| (height * 65_536.0) as i64;
        let count = self.heights.len();
        let mut found = vec![false; count];
        let mut done = vec![false; count];
        self.order.clear();
        let mut waiting = BinaryHeap::new();
        for at in 0..count {
            if self.is_edge(at) {
                found[at] = true;
                self.next[at] = at as u32;
                waiting.push(Reverse((key(self.heights[at]), at)));
            }
        }
        while let Some(Reverse((sea, at))) = waiting.pop() {
            done[at] = true;
            self.order.push(at as u32);
            let mut steepest = f64::MIN;
            for (there, far) in self.around(at) {
                if done[there] && !self.is_edge(at) {
                    let slope = (self.heights[at] - self.heights[there]) / far;
                    if slope > steepest {
                        steepest = slope;
                        self.next[at] = there as u32;
                    }
                } else if !found[there] {
                    found[there] = true;
                    waiting.push(Reverse((key(self.heights[there]).max(sea + 1), there)));
                }
            }
        }
    }

    /// Lakes behind landslides and other hollows fill up with gravel.
    fn fill_hollows(&mut self) {
        for index in 0..self.order.len() {
            let at = self.order[index] as usize;
            let there = self.next[at] as usize;
            let floor = self.heights[there] + 0.01;
            if there != at && self.heights[at] < floor {
                let more = floor - self.heights[at];
                self.heights[at] = floor;
                self.loose[at] += more;
                if more > ON_THE_MAP {
                    self.kind[at] = Loose::Washed;
                }
            }
        }
    }

    fn collect_water(&mut self) {
        self.area.fill(CELL * CELL);
        for &at in self.order.iter().rev() {
            let there = self.next[at as usize];
            if there != at {
                self.area[there as usize] += self.area[at as usize];
            }
        }
    }

    /// The land rises, and rivers and slopes wear it down. The edges stay where
    /// they are: outside the world, rising and wearing down are in balance.
    fn rise_and_cut(&mut self) {
        for index in 0..self.order.len() {
            let at = self.order[index] as usize;
            let there = self.next[at] as usize;
            if there == at {
                continue;
            }
            self.heights[at] += UPLIFT * STEP_YEARS;
            let far = self.step_to(at, there);
            // The share of the drop to the next point that is left after
            // `years`. Uses the new height of that point, which keeps this
            // stable however fast the cutting is.
            let after = |height: f64, hardness: u8, years: f64| {
                let slope = usual_slope(self.area[at], hardness) * self.own[at];
                let speed = UPLIFT * years / (slope * far);
                let below = self.heights[there];
                below + (height - below).max(0.0) / (1.0 + speed)
            };
            let before = self.heights[at];
            if before <= self.heights[there] {
                continue;
            }
            let loose = self.loose[at];
            if loose > 0.0 {
                let height = after(before, self.loose_hardness(at), STEP_YEARS);
                let cut = before - height;
                let renewed = self.kind[at] == Loose::Old && self.has_ice(at);
                if renewed {
                    self.heights[at] = height;
                    continue;
                }
                if cut <= loose {
                    self.heights[at] = height;
                    self.loose[at] -= cut;
                    continue;
                }
                // Through it, with some of the time left for the rock.
                let rest = STEP_YEARS * (1.0 - loose / cut);
                self.heights[at] = after(before - loose, self.rock(at, loose), rest);
                self.loose[at] = 0.0;
                self.kind[at] = Loose::Old;
                // An ice age brings the till back.
                if self.has_ice(at) {
                    self.loose[at] = MAPPED_SLIDE;
                }
            } else {
                self.heights[at] = after(before, self.rock(at, 0.0), STEP_YEARS);
            }
        }
    }

    /// Walls that got too steep fall down, and the water takes the rubble away.
    fn crumble(&mut self) {
        // From the lowest point up, so that every point is done after the ones
        // below it.
        for index in 0..self.order.len() {
            let at = self.order[index] as usize;
            if self.is_edge(at) {
                continue;
            }
            let steepest = self.steepest[at];
            let limit = |(there, far): (usize, f64)| self.heights[there] + steepest * far;
            let highest = self.around(at).map(limit).fold(f64::MAX, f64::min);
            let fallen = self.heights[at] - highest;
            if fallen > 0.0 {
                self.heights[at] = highest;
                self.loose[at] = (self.loose[at] - fallen).max(0.0);
            }
        }
    }

    /// Whether glaciers cover this place with till, again and again.
    fn has_ice(&self, at: usize) -> bool {
        let geology = &self.bedrock.geology;
        let rock = geology.units[usize::from(geology.surface[self.patch(at)])].rock;
        let rock = geology.rocks[usize::from(rock)];
        rock.loose && rock.hardness != SLIDE
    }

    /// Notes that this place is part of a landslide now.
    fn mark_slide(&mut self, at: usize) {
        let years_left = YEARS - self.risen / UPLIFT;
        if !self.has_ice(at) || years_left < LAST_ICE {
            self.kind[at] = Loose::Slide;
        }
    }

    /// Soil moves from every point to its lower neighbours, the more the
    /// steeper it is. Cliffs have no soil to move. The part of today's shape that
    /// is in balance is left out.
    fn creep(&mut self) {
        let side = self.side;
        let mut change = vec![0.0; self.heights.len()];
        let mut move_between = |at: usize, there: usize| {
            let slope = self.heights[at] - self.heights[there];
            let drop = slope - (self.today[at] - self.today[there]) * IN_BALANCE;
            let steepness = slope.abs() / CELL;
            let soil = ((NO_SOIL - steepness) / (NO_SOIL - THIN_SOIL)).clamp(0.0, 1.0);
            let moved = CREEP * STEP_YEARS / (CELL * CELL) * drop * soil;
            change[at] -= moved;
            change[there] += moved;
        };
        for at in 0..side * side {
            if at % side + 1 < side {
                move_between(at, at + 1);
            }
            if at + side < side * side {
                move_between(at, at + side);
            }
        }
        for (at, change) in change.into_iter().enumerate() {
            if !self.is_edge(at) {
                self.heights[at] += change;
                self.loose[at] = (self.loose[at] + change).max(0.0);
            }
        }
    }

    /// A number below `below`. The same ones on every computer (SplitMix64).
    fn random(&mut self, below: usize) -> usize {
        self.random = self.random.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.random;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((mixed ^ (mixed >> 31)) % below as u64) as usize
    }

    /// Picks a place and looks up the hillside from there. What sticks out above
    /// the slope that the rock can hold may slide down.
    fn maybe_slide(&mut self) {
        let toe = self.random(self.heights.len());
        let chance = self.random(1000) as f64 / 1000.0;
        // A slide goes through the debris of older ones and the rock beneath.
        let rock = self.rock(toe, self.loose[toe]);
        let hardness = if self.loose[toe] > THINNEST_SLIDE {
            self.loose_hardness(toe).midpoint(rock)
        } else {
            rock
        };
        // Water in the ground carries part of its weight. It collects where a
        // lot of land drains to.
        let wet = (self.area[toe] / SOAKING).min(1.0) * 0.2;
        let stable = stable_slope(hardness) * (1.0 - wet);
        // The slide surface is a spoon: flat at the foot, steep at the top.
        let foot = self.heights[toe];
        let reach = f64::from(REACH) * CELL;
        let spoon = |far: f64| foot + far * stable * (0.5 + far / reach);
        let sticks_out = |land: &Self, at: usize, far: f64| land.heights[at] - spoon(far);
        let slide = self.spread(toe, |land, at, far| sticks_out(land, at, far) > 0.0);
        // A hillside that has been this steep for ages holds.
        let too_much = |(at, far): &(usize, f64)| {
            let foot = self.today[toe];
            let today = self.today[*at] - (foot + spoon(*far) - self.heights[toe]);
            sticks_out(self, *at, *far) - today.max(0.0) * IN_BALANCE
        };
        let thickest = slide.iter().map(too_much).fold(0.0, f64::max);
        if thickest < THINNEST_SLIDE || chance > thickest / (8.0 * THINNEST_SLIDE) {
            return;
        }
        // Where the debris ends up: below the foot, thinner further away.
        let below = self.spread(toe, |land, at, _| land.heights[at] < foot);
        let share = |far: f64| (1.0 - far / reach).max(0.0);
        let room: f64 = below.iter().map(|(_, far)| share(*far)).sum();
        // At the edge of the world there may be no room.
        if below.len() * 3 < slide.len() || room <= 0.0 {
            return;
        }
        self.slides += 1;
        let mut moved = 0.0;
        for (at, far) in slide {
            let thickness = sticks_out(self, at, far).max(0.0);
            self.heights[at] -= thickness * RUNS_OUT;
            moved += thickness * RUNS_OUT;
            self.loose[at] = self.loose[at].max(thickness) - thickness * RUNS_OUT;
            self.mark_slide(at);
        }
        for (at, far) in below {
            let more = moved * share(far) / room;
            self.heights[at] += more;
            self.loose[at] += more;
            // A dusting of debris doesn't make a hillside a landslide.
            if more > ON_THE_MAP {
                self.mark_slide(at);
            }
        }
    }

    /// All points within [`REACH`] that hang together with `start` and that
    /// `belongs` picks, and how far away they are. Without `start` and the edges.
    fn spread(
        &self,
        start: usize,
        belongs: impl Fn(&Self, usize, f64) -> bool,
    ) -> Vec<(usize, f64)> {
        const ACROSS: usize = 2 * REACH as usize + 1;
        let side = self.side as i32;
        let (x, z) = (start as i32 % side, start as i32 / side);
        let mut seen = vec![false; ACROSS * ACROSS];
        let mut found = Vec::new();
        let mut waiting = vec![start];
        while let Some(at) = waiting.pop() {
            for (there, _) in self.around(at) {
                let right = there as i32 % side - x;
                let down = there as i32 / side - z;
                let far = f64::from(right * right + down * down).sqrt();
                if far >= f64::from(REACH) || there == start || self.is_edge(there) {
                    continue;
                }
                let slot = (down + REACH) as usize * ACROSS + (right + REACH) as usize;
                if !seen[slot] && belongs(self, there, far * CELL) {
                    seen[slot] = true;
                    found.push((there, far * CELL));
                    waiting.push(there);
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use sim::{Geology, Hills, Rock, Unit};

    use super::*;

    const SIDE: usize = 65;
    const PATCHES: usize = 32 * 32;
    const SOFT: u8 = 0;
    const HARD: u8 = 1;
    const TILL: u8 = 2;

    const fn rock(hardness: u8, loose: bool) -> Rock {
        Rock {
            hardness,
            nutrients: 0,
            loose,
        }
    }
    const ROCKS: [Rock; 3] = [rock(60, false), rock(220, false), rock(40, true)];
    const UNITS: [Unit; 3] = [unit(SOFT), unit(HARD), unit(TILL)];

    const fn unit(rock: u8) -> Unit {
        Unit { rock, beds: None }
    }

    fn bedrock<'a>(surface: &'a [u8], beneath: &'a [u8]) -> Bedrock<'a> {
        let geology = Geology {
            rocks: &ROCKS,
            units: &UNITS,
            surface,
            beneath,
            tilt: [0, 0],
            unevenness: Hills {
                widest_log2: 5,
                strength: 0,
                roughness: 50,
                octaves: 1,
            },
            hot_springs: &[],
        };
        Bedrock::new(geology, 1)
    }

    /// A roof with its ridge from west to east, `steep` metres per metre.
    fn roof(steep: f64) -> Vec<f64> {
        let height = |at: usize| (32 - (at / SIDE).abs_diff(32)) as f64 * CELL * steep + 100.0;
        (0..SIDE * SIDE).map(height).collect()
    }

    #[test]
    fn hard_rock_ends_up_higher_and_every_run_is_the_same() {
        // Soft in the west, hard in the east.
        let halves: Vec<u8> = (0..PATCHES).map(|at| u8::from(at % 32 >= 16)).collect();
        let bedrock = bedrock(&halves, &halves);
        let run = || {
            let mut land = Land::new(SIDE, roof(0.4), &bedrock);
            land.evolve();
            land
        };
        let land = run();
        let ridge = |x: usize| land.heights[32 * SIDE + x];
        assert!(ridge(48) > ridge(16) + 2.0, "{} {}", ridge(48), ridge(16));
        assert_eq!(land.heights(), run().heights());
    }

    #[test]
    fn water_finds_a_way_out_from_everywhere() {
        let soft = [SOFT; PATCHES];
        let bedrock = bedrock(&soft, &soft);
        // With a pit that has no way out.
        let mut heights = roof(0.3);
        heights[20 * SIDE + 30] = 90.0;
        let mut land = Land::new(SIDE, heights, &bedrock);
        land.evolve();
        land.find_ways_out();
        for at in (0..SIDE * SIDE).filter(|at| !land.is_edge(*at)) {
            assert!(land.heights[at] > land.heights[land.next[at] as usize]);
        }
    }

    #[test]
    fn landslides_move_ground_but_make_none() {
        let soft = [SOFT; PATCHES];
        let bedrock = bedrock(&soft, &soft);
        let mut land = Land::new(SIDE, roof(0.9), &bedrock);
        // It was gentle until now, so nothing says that these slopes hold.
        land.today = roof(0.1);
        let before: f64 = land.heights.iter().sum();
        for _ in 0..2000 {
            land.maybe_slide();
        }
        assert!(land.slides > 0);
        let after: f64 = land.heights.iter().sum();
        assert!((before - after).abs() < 0.01, "{before} {after}");
        let slid = land.kind.iter().filter(|kind| **kind == Loose::Slide);
        assert!(slid.count() > 50);
    }

    #[test]
    fn slopes_that_were_always_steep_hold() {
        let hard = [HARD; PATCHES];
        let bedrock = bedrock(&hard, &hard);
        let mut land = Land::new(SIDE, roof(0.9), &bedrock);
        for _ in 0..2000 {
            land.maybe_slide();
        }
        assert_eq!(land.slides, 0);
    }

    #[test]
    fn ice_ages_keep_the_till() {
        let (till, hard) = ([TILL; PATCHES], [HARD; PATCHES]);
        let bedrock = bedrock(&till, &hard);
        let mut land = Land::new(SIDE, roof(0.1), &bedrock);
        land.evolve();
        let new = NewGround {
            slide: 8,
            washed: 9,
        };
        let left = land
            .surface(new)
            .iter()
            .filter(|unit| **unit == TILL)
            .count();
        assert!(left * 10 > PATCHES * 9, "{left}");
    }

    #[test]
    fn heights_that_dont_fit_the_map_are_refused() {
        let soft = [SOFT; PATCHES];
        let bedrock = bedrock(&soft, &soft);
        assert!(Land::read(&[0; 33 * 33 * 2], &bedrock).is_err());
        assert!(Land::read(&[0; SIDE * SIDE * 2], &bedrock).is_ok());
    }
}
