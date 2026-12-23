//! Rivers wearing down the hills, over a very long time.
//!
//! Rain falls evenly everywhere and flows downhill, so valleys collect water
//! from all the ground above them. The more water passes a place, the faster
//! the ground there is cut away. Repeating that turns round hills into ridges
//! with branching valleys in between. This is known as the stream power law.
//!
//! All the maths uses whole numbers, for the same reason as in `noise.rs`, and
//! heights are in the same steps of 1/1024 m.

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, VecDeque},
};

use crate::{height_map::SPACING, noise::STEPS_PER_METRE};

/// How the ground is worn down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Erosion {
    /// How fast water cuts into the ground. Higher gives wider valleys and
    /// lower mountains. 0 keeps the rivers where they are: slopes that are too
    /// steep still slide, and hollows still fill up.
    pub strength: u32,
    /// The steepest that slopes can be before they slide down, in percent: 100
    /// is 45 degrees.
    pub steepest: u32,
}

/// The coarse grids that water flows over: metres between their points, and how
/// many rounds of erosion each gets. Rivers are long, so the first rounds use
/// few points, which is quick, and the later ones add detail.
const PASSES: [(i32, u32); 4] = [(64, 60), (32, 24), (16, 10), (8, 6)];

/// Metres between the points of the finished erosion.
pub const CELL: i32 = PASSES[PASSES.len() - 1].0;

/// One round's cutting speed per unit of `strength`, in steps of 1/65536.
const STRENGTH_STEP: i64 = 64;

/// Valley floors rise at least this much from one point to the next one
/// upstream, in steps of 1/1024 m: 20 cm per 100 m.
const FLOOR_RISE: i32 = CELL * 2;

/// How often the ground is smoothed after cutting.
const SMOOTHINGS: u32 = 2;

/// The square root of a half, in steps of 1/65536. Diagonal neighbours are
/// further away by this factor.
const DIAGONAL: i64 = 46_341;

/// Ground after erosion, with [`CELL`] metres between points.
pub struct Eroded {
    side: usize,
    heights: Vec<i32>,
    /// How much room there is for small bumps at each point, up to
    /// [`FULL_BUMPS`]. None on valley floors and in rivers.
    bumps: Vec<i32>,
}

const FULL_BUMPS: i32 = 256;

/// Points between two points of the eroded ground, once it is made finer.
const FINER: usize = (CELL / SPACING) as usize;

/// How much each of the four nearest points counts at the first of the middle
/// two and halfway between them, in steps of 1/128. This is the Catmull-Rom
/// curve: smooth, and it passes through every point.
const CURVE: [[i32; 4]; FINER] = [[0, 128, 0, 0], [-8, 72, 72, -8]];

impl Eroded {
    /// Fills `row` with the heights at `z` and every x, [`SPACING`] metres
    /// apart. `small` is the height of the small bumps to add at an x.
    pub fn finer_row(&self, z: usize, row: &mut [i32], small: impl Fn(usize) -> i32) {
        // First only along z, then along x. That is 8 multiplications for each
        // height instead of 16.
        let near = |at: usize| std::array::from_fn(|i| (at / FINER + i).saturating_sub(1));
        let across = |values: &[i32], near: [usize; 4], step: usize, offset: usize, at: usize| {
            let value = |i: usize| values[near[i].min(self.side - 1) * step + offset];
            let weights = CURVE[at % FINER];
            (0..4).map(|i| value(i) * weights[i]).sum::<i32>() >> 7
        };
        let rows: [usize; 4] = near(z);
        let column = |values: &[i32]| -> Vec<i32> {
            (0..self.side)
                .map(|x| across(values, rows, self.side, x, z))
                .collect()
        };
        let (heights, bumps) = (column(&self.heights), column(&self.bumps));
        for (x, height) in row.iter_mut().enumerate() {
            let columns = near(x);
            // The curve can swing a little past its points.
            let room = across(&bumps, columns, 1, 0, x).clamp(0, FULL_BUMPS);
            *height = across(&heights, columns, 1, 0, x) + small(x) * room / FULL_BUMPS;
        }
    }
}

/// Wears down the ground given by `height`, a function of x and z in metres.
/// The world is `metres` wide. Its edges keep their height, and are where the
/// water leaves.
pub fn erode(erosion: &Erosion, metres: i32, height: impl Fn(i32, i32) -> i32) -> Eroded {
    let ground = wear_down(erosion, metres, height);
    Eroded {
        side: ground.side,
        bumps: ground.room_for_bumps(),
        heights: ground.heights,
    }
}

fn wear_down(erosion: &Erosion, metres: i32, height: impl Fn(i32, i32) -> i32) -> Water {
    // Without cutting, every round after the first would change nothing.
    let passes = if erosion.strength == 0 {
        &[(CELL, 1)][..]
    } else {
        &PASSES
    };
    let mut ground: Option<Water> = None;
    for &(cell, rounds) in passes {
        let side = (metres / cell) as usize + 1;
        let mut next = Water::new(side, |x, z| {
            let start = height(x * cell, z * cell);
            // What the coarser grid has worn away so far.
            let worn = ground
                .as_ref()
                .map_or(0, |coarse| coarse.change_between(x, z));
            start + worn
        });
        for _ in 0..rounds {
            next.find_ways_out();
            next.cut(erosion, cell);
        }
        next.remember_change(|x, z| height(x * cell, z * cell));
        ground = Some(next);
    }
    let mut ground = ground.expect("there is at least one pass");
    // Smooths over what the cutting left. Without cutting, there is only the
    // real shape of the land.
    if erosion.strength > 0 {
        for _ in 0..SMOOTHINGS {
            ground.smooth();
        }
    }
    ground.find_ways_out();
    ground.fill_hollows();
    ground
}

/// One point's own rain in the result of [`spread_water`].
pub const RAIN: u32 = 256;

/// How much water passes each point of a square grid of heights, `side` points
/// wide: the rain on the point itself, and what arrives from above. In steps of
/// 1 / [`RAIN`] of one point's rain.
///
/// On slopes the water spreads over all lower neighbours, because soaking
/// through soil isn't a thin line. Once `stream` points' worth has come
/// together, it keeps to one path.
pub fn spread_water(side: usize, heights: &[i32], stream: u32) -> Vec<u32> {
    assert_eq!(heights.len(), side * side);
    let mut ground = Water::new(side, |x, z| heights[z as usize * side + x as usize]);
    ground.find_ways_out();
    // Water only goes to points that come earlier in the order. That rules out
    // going round in circles.
    let mut rank = vec![0; heights.len()];
    for (place, index) in ground.order.iter().enumerate() {
        rank[*index as usize] = place;
    }
    let mut water = vec![RAIN; heights.len()];
    for &index in ground.order.iter().rev() {
        let here = index as usize;
        let way_out = ground.next[here] as usize;
        if way_out == here {
            continue;
        }
        let mut left = water[here];
        if left < stream * RAIN {
            let near = ground.neighbours(here);
            let slopes: [i64; 8] = std::array::from_fn(|direction| {
                let there = near[direction];
                let drop = i64::from(heights[here] - heights[there]);
                if drop <= 0 || rank[there] > rank[here] {
                    return 0;
                }
                drop * if direction < 4 { 65_536 } else { DIAGONAL }
            });
            let total: i64 = slopes.iter().sum();
            if total > 0 {
                let here_now = i64::from(left);
                for (there, slope) in near.into_iter().zip(slopes) {
                    let share = (here_now * slope / total) as u32;
                    water[there] += share;
                    left -= share;
                }
            }
        }
        // What rounding left over, or everything if there is only one way.
        water[way_out] += left;
    }
    water
}

/// The ground and the water flowing over it.
struct Water {
    side: usize,
    heights: Vec<i32>,
    /// Every point, each one after the point its water flows to.
    order: Vec<u32>,
    /// The neighbour each point's water flows to. At the edges, the point
    /// itself.
    next: Vec<u32>,
    water: Vec<u32>,
    /// How much higher erosion has made each point than it was. Mostly
    /// negative.
    change: Vec<i32>,
    // Working space for `find_ways_out`, kept from round to round.
    state: Vec<State>,
    waiting: BinaryHeap<Reverse<(i32, u32)>>,
    hollow: VecDeque<u32>,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    New,
    Waiting,
    Done,
}

impl Water {
    fn new(side: usize, height: impl Fn(i32, i32) -> i32) -> Self {
        let count = side * side;
        Self {
            side,
            heights: (0..count)
                .map(|index| height((index % side) as i32, (index / side) as i32))
                .collect(),
            order: Vec::with_capacity(count),
            next: vec![0; count],
            water: vec![0; count],
            change: Vec::new(),
            state: vec![State::New; count],
            waiting: BinaryHeap::new(),
            hollow: VecDeque::new(),
        }
    }

    fn is_edge(&self, index: usize) -> bool {
        let (x, z) = (index % self.side, index / self.side);
        x == 0 || z == 0 || x == self.side - 1 || z == self.side - 1
    }

    /// The eight points around `index`, which must not be at the edge. The
    /// first four are the straight ones.
    fn neighbours(&self, index: usize) -> [usize; 8] {
        let (i, side) = (index, self.side);
        [
            i - side,
            i - 1,
            i + 1,
            i + side,
            i - side - 1,
            i - side + 1,
            i + side - 1,
            i + side + 1,
        ]
    }

    /// Works out where the water of every point goes.
    ///
    /// Imagine the sea rising around the world. It reaches the lowest places
    /// first, and pours into a hollow over the lowest part of its rim. Every
    /// point's water flows back the way the sea came. That way all water finds
    /// a way out, even from hollows. The method is called priority flood.
    fn find_ways_out(&mut self) {
        self.order.clear();
        self.state.fill(State::New);
        for index in 0..self.heights.len() {
            if self.is_edge(index) {
                self.state[index] = State::Waiting;
                self.next[index] = index as u32;
                self.waiting
                    .push(Reverse((self.heights[index], index as u32)));
            }
        }
        let mut sea = i32::MIN;
        loop {
            // Hollows fill up before the sea rises any further.
            let index = if let Some(index) = self.hollow.pop_front() {
                index
            } else if let Some(Reverse((height, index))) = self.waiting.pop() {
                sea = height;
                index
            } else {
                break;
            };
            let here = index as usize;
            self.state[here] = State::Done;
            self.order.push(index);
            if self.is_edge(here) {
                // Only the point straight inwards. Its neighbours find it, too.
                self.reach_from_edge(here, sea);
                continue;
            }
            let mut steepest = i64::MIN;
            for (direction, there) in self.neighbours(here).into_iter().enumerate() {
                match self.state[there] {
                    State::Done => {
                        let drop = i64::from(self.heights[here] - self.heights[there]);
                        let slope = drop * if direction < 4 { 65_536 } else { DIAGONAL };
                        if slope > steepest {
                            steepest = slope;
                            self.next[here] = there as u32;
                        }
                    }
                    State::New => self.reach(there, sea),
                    State::Waiting => {}
                }
            }
        }
    }

    fn reach(&mut self, index: usize, sea: i32) {
        self.state[index] = State::Waiting;
        if self.heights[index] <= sea {
            self.hollow.push_back(index as u32);
        } else {
            self.waiting
                .push(Reverse((self.heights[index], index as u32)));
        }
    }

    fn reach_from_edge(&mut self, index: usize, sea: i32) {
        let last = self.side - 1;
        let inwards = |at: usize| at.clamp(1, last - 1);
        let (x, z) = (index % self.side, index / self.side);
        let inside = inwards(z) * self.side + inwards(x);
        if self.state[inside] == State::New {
            self.reach(inside, sea);
        }
    }

    /// Adds up the water, then cuts the ground: one round of erosion.
    fn cut(&mut self, erosion: &Erosion, cell: i32) {
        self.collect_water();
        let strength = i64::from(erosion.strength) * STRENGTH_STEP;
        let steepest = i64::from(erosion.steepest) * i64::from(cell * STEPS_PER_METRE) / 100;
        for &index in &self.order {
            let here = index as usize;
            let there = self.next[here] as usize;
            let below = self.heights[there];
            let drop = i64::from(self.heights[here] - below);
            // Edges have a drop of 0, and points in a hollow may be lower than
            // the way out.
            if drop <= 0 {
                continue;
            }
            // Speed follows the square root of the water, here in 1/256.
            let flow = (u64::from(self.water[here]) << 16).isqrt() as i64;
            let mut speed = (strength * flow) >> 8;
            let mut limit = steepest;
            let is_diagonal = here.abs_diff(there) != 1 && here.abs_diff(there) != self.side;
            if is_diagonal {
                speed = (speed * DIAGONAL) >> 16;
                limit = (limit << 16) / DIAGONAL;
            }
            // Uses the new height of the point below, which has already been
            // cut. That stays stable however fast the cutting is.
            let left = drop * 65_536 / (65_536 + speed);
            self.heights[here] = below + left.min(limit) as i32;
        }
    }

    fn collect_water(&mut self) {
        self.water.fill(1);
        // Backwards: from the ridges down.
        for &index in self.order.iter().rev() {
            let there = self.next[index as usize];
            if there != index {
                self.water[there as usize] += self.water[index as usize];
            }
        }
    }

    fn remember_change(&mut self, before: impl Fn(i32, i32) -> i32) {
        let side = self.side;
        self.change = (self.heights.iter().enumerate())
            .map(|(index, height)| height - before((index % side) as i32, (index / side) as i32))
            .collect();
    }

    /// The change at a point of a grid that is twice as fine.
    fn change_between(&self, x: i32, z: i32) -> i32 {
        let at = |x: i32, z: i32| self.change[z as usize * self.side + x as usize];
        let (left, top) = (x / 2, z / 2);
        let (right, bottom) = (left + x % 2, top + z % 2);
        (at(left, top) + at(right, top) + at(left, bottom) + at(right, bottom)) / 4
    }

    /// Rounds off the sharpest edges a little.
    fn smooth(&mut self) {
        let before = self.heights.clone();
        for index in 0..before.len() {
            if self.is_edge(index) {
                continue;
            }
            let near = self.neighbours(index);
            let sum = |points: &[usize]| points.iter().map(|i| i64::from(before[*i])).sum::<i64>();
            let total = 4 * i64::from(before[index]) + 2 * sum(&near[..4]) + sum(&near[4..]);
            self.heights[index] = (total / 16) as i32;
        }
    }

    /// Fills every hollow with soil up to its rim and a little more, so that water flows downhill all the way to the edge of the world.
    fn fill_hollows(&mut self) {
        for &index in &self.order {
            let there = self.next[index as usize];
            if there != index {
                let rim = self.heights[there as usize] + FLOOR_RISE;
                let height = &mut self.heights[index as usize];
                *height = rim.max(*height);
            }
        }
        self.collect_water();
    }

    /// See [`Eroded::bumps`].
    fn room_for_bumps(&self) -> Vec<i32> {
        (0..self.heights.len())
            .map(|index| {
                if self.is_edge(index) {
                    return FULL_BUMPS;
                }
                // Less for every doubling of the water: all of it for streams
                // from less than 64 points (0.4 hectares), none for rivers
                // from 4096 (26 hectares).
                let doublings = self.water[index].ilog2() as i32;
                let dry = (FULL_BUMPS * (12 - doublings) / 6).clamp(0, FULL_BUMPS);
                // All of it where the ground rises 15% or more.
                let here = self.heights[index];
                let rise = (self.neighbours(index).into_iter())
                    .map(|there| (self.heights[there] - here).abs())
                    .max()
                    .unwrap_or(0);
                let full_rise = CELL * STEPS_PER_METRE * 15 / 100;
                dry.min(FULL_BUMPS * rise.min(full_rise) / full_rise)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::noise::{Hills, Noise};

    const METRES: i32 = 4096;

    fn hills(x: i32, z: i32) -> i32 {
        let hills = Hills {
            widest_log2: 11,
            strength: 400,
            roughness: 47,
            octaves: 5,
        };
        Noise::new(7, &hills).height(x, z)
    }

    fn eroded(strength: u32) -> Water {
        let erosion = Erosion {
            strength,
            steepest: 100,
        };
        wear_down(&erosion, METRES, hills)
    }

    #[test]
    fn water_flows_downhill_to_the_edge_from_everywhere() {
        let ground = eroded(14);
        for start in 0..ground.heights.len() {
            let there = ground.next[start] as usize;
            let falls = ground.heights[there] < ground.heights[start];
            assert!(falls || ground.is_edge(start), "stuck at {start}");
        }
        // Going down all the time can only end at an edge. All rain gets there.
        let out = (0..ground.heights.len()).filter(|index| ground.is_edge(*index));
        let total: u32 = out.map(|index| ground.water[index]).sum();
        assert_eq!(total as usize, ground.heights.len());
    }

    #[test]
    fn rivers_run_in_valleys() {
        let ground = eroded(14);
        let (mut rivers, mut in_valleys) = (0, 0);
        // Compared with the ground 80 m away, because right beside a river it
        // can be flat.
        const AWAY: usize = 80 / CELL as usize;
        let side = ground.side;
        for index in 0..ground.heights.len() {
            let (x, z) = (index % side, index / side);
            let inside = |at: usize| (AWAY..side - AWAY).contains(&at);
            if ground.water[index] > 500 && inside(x) && inside(z) {
                let away = [
                    index - AWAY,
                    index + AWAY,
                    index - AWAY * side,
                    index + AWAY * side,
                ];
                let sum: i32 = away.iter().map(|there| ground.heights[*there]).sum();
                rivers += 1;
                in_valleys += i32::from(sum / 4 > ground.heights[index]);
            }
        }
        assert!(rivers > 100, "{rivers}");
        assert!(in_valleys * 10 > rivers * 9, "{in_valleys} of {rivers}");
    }

    #[test]
    fn more_erosion_leaves_less_ground() {
        let volume = |strength| -> i64 {
            let heights = eroded(strength).heights;
            heights.into_iter().map(i64::from).sum()
        };
        assert!(volume(5) > volume(15));
        assert!(volume(15) > volume(45));
    }

    #[test]
    fn without_cutting_water_still_flows_out_and_hills_stay() {
        let ground = eroded(0);
        for start in 0..ground.heights.len() {
            let there = ground.next[start] as usize;
            let falls = ground.heights[there] < ground.heights[start];
            assert!(falls || ground.is_edge(start), "stuck at {start}");
        }
        let highest = |heights: &mut dyn Iterator<Item = i32>| heights.max().unwrap();
        let side = ground.side as i32;
        let before = &mut (0..side * side).map(|i| hills(i % side * CELL, i / side * CELL));
        let lost = highest(before) - highest(&mut ground.heights.iter().copied());
        assert!(lost < 5 * STEPS_PER_METRE, "{lost}");
    }

    #[test]
    fn no_water_is_lost_when_it_spreads() {
        let side = 65;
        let heights: Vec<i32> = (0..side * side)
            .map(|i| hills((i % side) as i32 * CELL, (i / side) as i32 * CELL))
            .collect();
        for stream in [1, 50, 100_000] {
            let water = spread_water(side, &heights, stream);
            let is_edge = |i: usize| {
                [0, side - 1]
                    .iter()
                    .any(|e| i % side == *e || i / side == *e)
            };
            let out: u32 = (0..water.len())
                .filter(|i| is_edge(*i))
                .map(|i| water[i])
                .sum();
            assert_eq!(out as usize, water.len() * RAIN as usize, "{stream}");
        }
    }

    #[test]
    fn edges_keep_their_height() {
        let ground = eroded(14);
        for (x, height) in ground.heights[..ground.side].iter().enumerate() {
            assert_eq!(*height, hills(x as i32 * CELL, 0));
        }
    }

    #[test]
    fn finer_ground_passes_through_the_coarse_points() {
        assert!(
            CURVE
                .iter()
                .all(|weights| weights.iter().sum::<i32>() == 128)
        );
        let side = 5;
        let ground = Eroded {
            side,
            heights: (0..25).map(|i| i * i * 100).collect(),
            bumps: vec![0; 25],
        };
        let mut row = vec![0; (side - 1) * FINER + 1];
        for z in 0..side {
            ground.finer_row(z * FINER, &mut row, |_| 1000);
            for x in 0..side {
                assert_eq!(row[x * FINER], ground.heights[z * side + x]);
            }
        }
    }
}
