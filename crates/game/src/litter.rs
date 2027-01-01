//! A prototype: how thick the dead twigs, bark and branches lie on the ground around the
//! camera.
//!
//! The layer is a surface above the ground, like snow, and `render` draws it as ground. It is
//! thicker where trees shed more, and mounds up over branches and against logs. How it should
//! look comes from Ales: 3 cm at least, and up to about 45 cm.
//!
//! Only uses maths that gives the same result on every computer.

use render::{BLANKET_METRES, BLANKET_SIDE, BLANKET_THICKEST, Blanket};
use sim::{Hills, Noise, STEPS_PER_METRE};

use crate::floor::{cover, lucky};

/// Points for each metre.
const PER_METRE: i32 = BLANKET_SIDE as i32 / BLANKET_METRES;
/// The highest mounds, in metres.
const HIGHEST: f32 = 0.45;
/// What lies everywhere between the trees, and how much more where as much has fallen as usual, and rots as fast.
const LEAST: f32 = 0.04;
const USUAL: f32 = 0.045;
/// What lies on slopes of about 45 degrees instead, almost evenly: from Ales's recipe for the
/// ground lab.
const ON_SLOPES: f32 = 0.15;

/// Bumps of 2 m, 1 m and 50 cm, on a grid of 25 cm.
const LUMPS: Hills = Hills {
    widest_log2: 3,
    strength: 512,
    roughness: 60,
    octaves: 3,
};

/// Something that litter collects on: everything between two places, in metres.
#[derive(Clone, Copy, Debug)]
pub struct Obstacle {
    pub ends: [[f32; 2]; 2],
    /// Half of its width.
    pub radius: f32,
    /// How high litter lies against it, before it varies.
    pub height: f32,
    /// Whether no more than that lies on it, wherever it is.
    pub stays_visible: bool,
    /// How many metres the ground rises there for each metre along x and z. Litter slides down
    /// and stops above whatever is in its way.
    pub rise: [f32; 2],
}

/// On slopes as steep as the second number, in metres for each metre, all of the numbers
/// below count, and below the first nothing slides. All of them are guesses, by eye.
const SLIDES: [f32; 2] = [0.06, 0.55];
/// How much higher and wider litter lies right above an obstacle than on level ground.
const ABOVE: [f32; 2] = [0.5, 0.9];
/// How much of what would lie against it is missing right below, and how much of the
/// litter that lies everywhere.
const BELOW: [f32; 2] = [0.9, 0.8];

/// What a place says about its litter, each from 0 to 1 if not said otherwise.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    /// How much has fallen there and hasn't rotted, where 1 is the usual amount.
    pub lies: f32,
    /// How much of it can stay: less on steep or rocky ground, and none in water.
    pub stays: f32,
    /// How far the ground has turned into that of a slope of 45 degrees.
    pub steep: f32,
    /// How well moss does there: see `on_ground` in floor/moss.rs.
    pub moss: f32,
    /// How damp the ground is, from 0 to 1.
    pub damp: f32,
}

/// Something that fine debris gathers against, or between: everything within `reach` of a line, less
/// further away, in metres. Where several are close, there is more.
#[derive(Clone, Copy, Debug)]
pub struct Gathers {
    pub ends: [[f32; 2]; 2],
    /// Half of its width.
    pub radius: f32,
    pub reach: f32,
    /// How much right beside it, where 1 is enough for the ground to be covered.
    pub much: f32,
    /// How many metres the ground rises there for each metre along x and z, if debris gathers there
    /// on slopes too: most of it on the lower side. Others only have it on level ground.
    pub rise: Option<[f32; 2]>,
}

/// On slopes, how much more and how much further out fine debris lies right below something, and how
/// much less right above. Guesses, by eye.
const DEBRIS_BELOW: [f32; 2] = [0.5, 1.7];
const DEBRIS_ABOVE: f32 = 0.6;

/// Litter this thin in metres is about to end. Bare ground is right beside it, and fine debris on
/// it, but less than against something: this much.
const NEARLY_BARE: [f32; 2] = [0.075, 0.045];
const BESIDE_BARE: f32 = 0.35;
/// Where so much has gathered that debris begins to show, and where nothing else does.
const SHOWS: [f32; 2] = [0.4, 0.95];

/// Small patches of moss, 1 m and 50 cm wide, on a grid of 25 cm.
const TUFTS: Hills = Hills {
    widest_log2: 2,
    strength: 512,
    roughness: 70,
    octaves: 2,
};
/// Below litter this thick in metres, moss begins to die, and none is left below the second: against
/// logs and trunks, in piles, and above whatever holds up a slope. A guess.
const BURIED: [f32; 2] = [0.1, 0.2];

pub struct Litter {
    /// The first point, in whole metres.
    first: [i32; 2],
    /// Points along each side.
    side: usize,
    /// Row after row, in parts of `BLANKET_THICKEST`.
    thickness: Vec<u8>,
    /// How thick it can get there, in the same parts.
    most: Vec<u8>,
    /// How much of it is fine debris: see `gather`.
    debris: Vec<u8>,
    /// How much of it is below moss: see `grow_moss`.
    moss: Vec<u8>,
    /// How damp the ground is, of 255.
    damp: Vec<u8>,
    /// How well moss does, for every metre, and one more in each row.
    does: Vec<f32>,
}

/// From 0 to 1 between two numbers, without corners.
fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let part = ((at - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// Which way and how far a place is from a line between two others.
fn away(at: [f32; 2], [start, end]: [[f32; 2]; 2]) -> [f32; 2] {
    let line = [end[0] - start[0], end[1] - start[1]];
    let from = [at[0] - start[0], at[1] - start[1]];
    let length = line[0] * line[0] + line[1] * line[1];
    let part = (from[0] * line[0] + from[1] * line[1]) / length.max(1e-6);
    let part = part.clamp(0.0, 1.0);
    [0, 1].map(|axis| from[axis] - line[axis] * part)
}

/// Where a grid of so many metres begins that has a place in its middle.
pub fn first_around(around: [i32; 2], metres: i32) -> [i32; 2] {
    // On whole blocks of the mesh, so that most points stay when the camera moves.
    around.map(|at| (at + 4).div_euclid(8) * 8 - metres / 2)
}

impl Litter {
    /// For a square of so many metres. `place` is asked once for every metre.
    pub fn new(
        first: [i32; 2],
        wide: i32,
        seed: u64,
        place: impl Fn([i32; 2]) -> Place,
        obstacles: &[Obstacle],
    ) -> Self {
        let side = (wide * PER_METRE) as usize;
        let across = wide as usize + 1;
        let places: Vec<Place> = (0..across * across)
            .map(|index| {
                let [x, z] = [index % across, index / across].map(|step| step as i32);
                place([first[0] + x, first[1] + z])
            })
            .collect();
        // What obstacles change, before the rest is known.
        let mut mounds = vec![0.0f32; side * side];
        let mut most = vec![HIGHEST; side * side];
        // Which part of the usual litter an obstacle keeps away, because it stops further up.
        let mut missing = vec![0.0f32; side * side];
        let around = |low: [f32; 2], high: [f32; 2]| {
            let step = |axis: usize, at: f32| ((at - first[axis] as f32) * PER_METRE as f32) as i32;
            let range = |axis: usize| {
                let last = step(axis, high[axis]) + 1;
                step(axis, low[axis]).clamp(0, side as i32)..last.clamp(0, side as i32)
            };
            let columns = range(0);
            range(1).flat_map(move |z| columns.clone().map(move |x| [x, z]))
        };
        let metres = |[x, z]: [i32; 2]| {
            let steps = [x, z];
            [0, 1].map(|axis| first[axis] as f32 + steps[axis] as f32 / PER_METRE as f32)
        };
        for obstacle in obstacles {
            let [start, end] = obstacle.ends;
            // As steep as loose twigs can lie: about 35 degrees at the steepest.
            let width = 0.3 + 1.6 * obstacle.height;
            let [east, south] = obstacle.rise;
            let steep = (east * east + south * south).sqrt();
            let slides = smooth(SLIDES[0], SLIDES[1], steep);
            let uphill = [east, south].map(|rise| rise / steep.max(1e-3));
            // What is wide shelters more of the ground below it.
            let sheltered = 0.4 + 2.2 * obstacle.radius.min(0.8);
            let reach = obstacle.radius + (width * (1.0 + ABOVE[1])).max(sheltered);
            let low = [0, 1].map(|axis| start[axis].min(end[axis]) - reach);
            let high = [0, 1].map(|axis| start[axis].max(end[axis]) + reach);
            for [x, z] in around(low, high) {
                let index = z as usize * side + x as usize;
                let off = away(metres([x, z]), obstacle.ends);
                let long = (off[0] * off[0] + off[1] * off[1]).sqrt();
                let far = long - obstacle.radius * 0.7;
                // From -1 right below it to 1 right above, and 0 on top and on level ground.
                let above = (off[0] * uphill[0] + off[1] * uphill[1])
                    / long.max(obstacle.radius).max(0.1)
                    * slides;
                let below = (-above).max(0.0);
                let above = above.max(0.0);
                let height = obstacle.height * (1.0 + ABOVE[0] * above) * (1.0 - BELOW[0] * below);
                let width = width * (1.0 + ABOVE[1] * above);
                let mound = &mut mounds[index];
                *mound = mound.max(height * (1.0 - smooth(0.0, width, far)));
                let gone = BELOW[1] * below * (1.0 - smooth(0.0, sheltered, far));
                missing[index] = missing[index].max(gone);
                // Also the points next to it, or the triangles between them would hide it.
                if obstacle.stays_visible && far < obstacle.radius * 0.3 + 0.2 {
                    let most = &mut most[index];
                    *most = most.min(obstacle.height * (1.0 + ABOVE[0] * above));
                }
            }
        }
        let lumps = Noise::new(seed, &LUMPS);
        let mut damp = Vec::with_capacity(side * side);
        let thickness = (0..side * side).map(|index| {
            let [x, z] = [index % side, index / side];
            let [column, row] = [x, z].map(|step| step / PER_METRE as usize);
            let part = [x, z].map(|step| (step % PER_METRE as usize) as f32 / PER_METRE as f32);
            let between = |number: fn(&Place) -> f32| {
                let value = |right: usize, down: usize| {
                    number(&places[(row + down) * across + column + right])
                };
                let [upper, lower] = [0, 1].map(|down| {
                    let [left, right] = [value(0, down), value(1, down)];
                    left + (right - left) * part[0]
                });
                upper + (lower - upper) * part[1]
            };
            let [lies, stays] = [between(|place| place.lies), between(|place| place.stays)];
            let steep = between(|place| place.steep);
            damp.push((between(|place| place.damp) * 255.0 + 0.5) as u8);
            let [x, z] = [x, z].map(|step| step as i32);
            let lump = lumps.height(first[0] * PER_METRE + x, first[1] * PER_METRE + z);
            // Mostly from 0.5 to 1.5.
            let lump = (1.0 + (lump / STEPS_PER_METRE) as f32 / 150.0).clamp(0.2, 1.8);
            let flat = LEAST + USUAL * lies.min(3.0) * lump;
            // Less where hardly anything falls.
            let on_slope = ON_SLOPES * (0.4 + lies).min(1.0) * (0.9 + 0.1 * lump);
            let flat = (flat + (on_slope - flat) * steep) * (1.0 - missing[index]);
            let mound = mounds[index] * (0.45 + 0.55 * lump).min(1.2);
            // A mound lies on what was there before, but the highest of them slide apart.
            let all = (mound.max(flat) + 0.4 * mound.min(flat)).min(most[index]);
            // Where only some of it can stay, there are gaps, and edges are ragged.
            let stays = stays + (lump - 1.0) * 4.0 * stays * (1.0 - stays);
            let all = all * smooth(0.05, 0.7, stays);
            (all / BLANKET_THICKEST * 255.0 + 0.5) as u8
        });
        let thickness = thickness.collect();
        Self {
            first,
            side,
            thickness,
            damp,
            debris: vec![0; side * side],
            moss: vec![0; side * side],
            does: places.iter().map(|place| place.moss).collect(),
            most: (most.iter())
                .map(|most| (most / BLANKET_THICKEST * 255.0) as u8)
                .collect(),
        }
    }

    /// Only the part around a place that gets drawn.
    pub fn cropped(&self, around: [i32; 2]) -> Self {
        let first = first_around(around, BLANKET_METRES);
        let [x, z] = [0, 1].map(|axis| ((first[axis] - self.first[axis]) * PER_METRE) as usize);
        let crop = |all: &[u8]| {
            let rows = (z..z + BLANKET_SIDE).map(|row| row * self.side + x);
            rows.flat_map(|from| &all[from..from + BLANKET_SIDE])
                .copied()
                .collect()
        };
        Self {
            first,
            side: BLANKET_SIDE,
            thickness: crop(&self.thickness),
            most: crop(&self.most),
            debris: crop(&self.debris),
            moss: crop(&self.moss),
            damp: crop(&self.damp),
            // Only to grow it.
            does: Vec::new(),
        }
    }

    /// Finds out how much moss there is on the part of it that gets drawn around a place, from how
    /// well it does there. Call it last: deep litter and fine debris bury moss.
    pub fn grow_moss(&mut self, seed: u64, around: [i32; 2]) {
        let small = Noise::new(seed, &TUFTS);
        let across = self.side / PER_METRE as usize + 1;
        let first = first_around(around, BLANKET_METRES);
        let [from_x, from_z] =
            [0, 1].map(|axis| ((first[axis] - self.first[axis]) * PER_METRE) as usize);
        for (z, x) in (from_z..from_z + BLANKET_SIDE)
            .flat_map(|z| (from_x..from_x + BLANKET_SIDE).map(move |x| (z, x)))
        {
            let [column, row] = [x, z].map(|step| step / PER_METRE as usize);
            let part = [x, z].map(|step| (step % PER_METRE as usize) as f32 / PER_METRE as f32);
            let value =
                |right: usize, down: usize| self.does[(row + down) * across + column + right];
            let [upper, lower] = [0, 1].map(|down| {
                let [left, right] = [value(0, down), value(1, down)];
                left + (right - left) * part[0]
            });
            let does = upper + (lower - upper) * part[1];
            // Even the best luck isn't enough.
            if does < 0.4 {
                continue;
            }
            let [here_x, here_z] = [x, z].map(|step| step as i32);
            let chance = small.height(
                self.first[0] * PER_METRE + here_x,
                self.first[1] * PER_METRE + here_z,
            );
            let does = does * lucky(chance as f32 / STEPS_PER_METRE as f32 / 160.0);
            let index = z * self.side + x;
            let thick = f32::from(self.thickness[index]) / 255.0 * BLANKET_THICKEST;
            let debris = f32::from(self.debris[index]) / 255.0;
            let stays = (1.0 - smooth(BURIED[0], BURIED[1], thick)) * (1.0 - 0.7 * debris);
            self.moss[index] = (cover(does) * stays * 255.0 + 0.5) as u8;
        }
    }

    /// How much of the ground is below moss at the point closest to a place, from 0 to 1.
    #[cfg(test)]
    pub fn moss_at(&self, at: [f32; 2]) -> f32 {
        let [x, z] = [0, 1]
            .map(|axis| ((at[axis] - self.first[axis] as f32) * PER_METRE as f32).round() as usize);
        f32::from(self.moss[z * self.side + x]) / 255.0
    }

    /// Makes it thicker between what lies on it, but not where there is none. `more` gets a place
    /// and how thick it is there, in metres.
    pub fn fill(&mut self, more: impl Fn([f32; 2], f32) -> f32) {
        for (index, (thick, most)) in self.thickness.iter_mut().zip(&self.most).enumerate() {
            let steps = [index % self.side, index / self.side];
            let at =
                [0, 1].map(|axis| self.first[axis] as f32 + steps[axis] as f32 / PER_METRE as f32);
            let here = f32::from(*thick) / 255.0 * BLANKET_THICKEST;
            if here > 0.02 {
                let more = (more(at, here) / BLANKET_THICKEST * 255.0) as i32;
                let filled = i32::from(*thick) + more;
                *thick = (filled.min(i32::from(*most)) as u8).max(*thick);
            }
        }
    }

    /// Finds out where fine red debris covers it: against what `all` lists and beside bare ground, in
    /// patches. `level` says how much of it stays at a whole metre, from 0 on slopes to 1.
    pub fn gather(&mut self, seed: u64, all: &[Gathers], level: impl Fn([i32; 2]) -> f32) {
        let mut much = vec![0.0f32; self.side * self.side];
        // The part of it that slopes don't take away.
        let mut stays = vec![0.0f32; self.side * self.side];
        let step = |axis: usize, at: f32| {
            let step = ((at - self.first[axis] as f32) * PER_METRE as f32) as i32;
            step.clamp(0, self.side as i32) as usize
        };
        for one in all {
            let [start, end] = one.ends;
            let steep = one
                .rise
                .map(|[east, south]| (east * east + south * south).sqrt());
            let slides = steep.map_or(0.0, |steep| smooth(SLIDES[0], SLIDES[1], steep));
            let downhill = (one.rise.unwrap_or_default())
                .map(|rise| -rise / steep.unwrap_or_default().max(1e-3) * slides);
            let into = if one.rise.is_some() {
                &mut stays
            } else {
                &mut much
            };
            let reach = one.radius + one.reach * (1.0 + DEBRIS_BELOW[1] * slides);
            let range = |axis: usize| {
                let low = step(axis, start[axis].min(end[axis]) - reach);
                low..step(axis, start[axis].max(end[axis]) + reach + 0.5)
            };
            for (z, x) in range(1).flat_map(|z| range(0).map(move |x| (z, x))) {
                let steps = [x, z];
                let at = [0, 1]
                    .map(|axis| self.first[axis] as f32 + steps[axis] as f32 / PER_METRE as f32);
                let [east, south] = away(at, one.ends);
                let long = (east * east + south * south).sqrt();
                // From -1 right above it to 1 right below, and 0 on level ground.
                let below = (east * downhill[0] + south * downhill[1]) / long.max(0.1);
                let above = (-below).max(0.0);
                let below = below.max(0.0);
                let reach = one.reach * (1.0 + DEBRIS_BELOW[1] * below);
                let most = one.much * (1.0 + DEBRIS_BELOW[0] * below - DEBRIS_ABOVE * above);
                into[z * self.side + x] += most * (1.0 - smooth(0.0, reach, long - one.radius));
            }
        }
        let lumps = Noise::new(seed, &LUMPS);
        let across = self.side / PER_METRE as usize + 1;
        let levels: Vec<f32> = (0..across * across)
            .map(|index| {
                let [x, z] = [index % across, index / across].map(|step| step as i32);
                level([self.first[0] + x, self.first[1] + z])
            })
            .collect();
        for (index, (much, stays)) in much.iter().zip(&stays).enumerate() {
            let [x, z] = [index % self.side, index / self.side];
            let [column, row] = [x, z].map(|step| step / PER_METRE as usize);
            let part = [x, z].map(|step| (step % PER_METRE as usize) as f32 / PER_METRE as f32);
            let level = {
                let value =
                    |right: usize, down: usize| levels[(row + down) * across + column + right];
                let [upper, lower] = [0, 1].map(|down| {
                    let [left, right] = [value(0, down), value(1, down)];
                    left + (right - left) * part[0]
                });
                upper + (lower - upper) * part[1]
            };
            let thick = f32::from(self.thickness[index]) / 255.0 * BLANKET_THICKEST;
            let bare = BESIDE_BARE * smooth(NEARLY_BARE[0], NEARLY_BARE[1], thick);
            let [x, z] = [x, z].map(|step| step as i32);
            let lump = lumps.height(self.first[0] * PER_METRE + x, self.first[1] * PER_METRE + z);
            let patch = (1.0 + (lump / STEPS_PER_METRE) as f32 / 110.0).clamp(0.2, 1.45);
            let much = ((much + bare) * level + stays).min(1.3) * patch;
            self.debris[index] = (smooth(SHOWS[0], SHOWS[1], much) * 255.0 + 0.5) as u8;
        }
    }

    /// How much of it is fine debris at the point closest to a place, from 0 to 1.
    #[cfg(test)]
    pub fn debris_at(&self, at: [f32; 2]) -> f32 {
        let [x, z] = [0, 1]
            .map(|axis| ((at[axis] - self.first[axis] as f32) * PER_METRE as f32).round() as usize);
        f32::from(self.debris[z * self.side + x]) / 255.0
    }

    /// How thick it is, in metres. None outside of the grid.
    pub fn at(&self, at: [f32; 2]) -> f32 {
        let step = [0, 1].map(|axis| (at[axis] - self.first[axis] as f32) * PER_METRE as f32);
        if step
            .iter()
            .any(|step| *step < 0.0 || *step >= (self.side - 1) as f32)
        {
            return 0.0;
        }
        let [x, z] = step.map(|step| step as usize);
        let part = [step[0] - x as f32, step[1] - z as f32];
        let value = |right: usize, down: usize| {
            f32::from(self.thickness[(z + down) * self.side + x + right])
        };
        let [upper, lower] = [0, 1].map(|down| {
            let [left, right] = [value(0, down), value(1, down)];
            left + (right - left) * part[0]
        });
        (upper + (lower - upper) * part[1]) / 255.0 * BLANKET_THICKEST
    }

    pub fn for_renderer(&self, version: u32) -> Blanket<'_> {
        Blanket {
            first: self.first,
            thickness: &self.thickness,
            debris: &self.debris,
            moss: &self.moss,
            damp: &self.damp,
            version,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: Obstacle = Obstacle {
        ends: [[10.0, 20.0], [16.0, 20.0]],
        radius: 0.25,
        height: 0.25,
        stays_visible: true,
        rise: [0.0; 2],
    };

    fn litter(first: [i32; 2], stays: f32) -> Litter {
        let place = |_| Place {
            lies: 1.0,
            stays,
            steep: 0.0,
            moss: 1.0,
            damp: 0.5,
        };
        Litter::new(first, BLANKET_METRES, 5, place, &[LOG])
    }

    #[test]
    fn it_knows_how_damp_the_ground_is() {
        let place = |[x, _]: [i32; 2]| Place {
            lies: 1.0,
            stays: 1.0,
            steep: 0.0,
            moss: 0.0,
            damp: if x < 20 { 0.0 } else { 1.0 },
        };
        let litter = Litter::new([0, 0], BLANKET_METRES, 5, place, &[]);
        let row = &litter.damp[..litter.side];
        assert_eq!((row[8], row[120]), (0, 255));
        // Nowhere a sharp edge.
        assert!(row.is_sorted() && row.iter().any(|damp| (50..200).contains(damp)));
        assert_eq!(litter.damp.len(), litter.thickness.len());
    }

    #[test]
    fn it_is_the_same_wherever_the_camera_is() {
        let [one, two] = [[0, 0], [8, -16]].map(|first| litter(first, 1.0));
        for index in 0..60 * 60 {
            let at = [10 + index % 60, 1 + index / 60].map(|at| at as f32 + 0.3);
            assert!((one.at(at) - two.at(at)).abs() < 1e-5, "{at:?}");
        }
    }

    #[test]
    fn it_covers_everything_and_mounds_up_at_logs() {
        let litter = litter([0, 0], 1.0);
        let all = (0..90 * 90)
            .map(|index| [index % 90 + 1, index / 90 + 1])
            .map(|at| litter.at(at.map(|at| at as f32)));
        for thick in all {
            assert!((0.03..=HIGHEST + 0.002).contains(&thick), "{thick}");
        }
        let [over, beside] = [[13.0, 20.0], [13.0, 23.0]].map(|at| litter.at(at));
        assert!(
            (0.2..=0.252).contains(&over) && over > beside * 1.5,
            "{over} {beside}"
        );
    }

    #[test]
    fn on_a_slope_it_collects_above_a_log_and_is_thin_below() {
        let place = |_| Place {
            lies: 1.0,
            stays: 1.0,
            steep: 0.0,
            moss: 1.0,
            damp: 0.5,
        };
        // Averages along the log at so many metres from it.
        let beside = |rise: [f32; 2], away: f32| {
            let log = Obstacle { rise, ..LOG };
            let litter = Litter::new([0, 0], BLANKET_METRES, 5, place, &[log]);
            let along = (0..=20).map(|step| litter.at([10.0 + step as f32 * 0.3, 20.0 + away]));
            along.sum::<f32>() / 21.0
        };
        let level = [-0.6, 0.6].map(|away| beside([0.0; 2], away));
        // The ground rises towards +z.
        let [below, above] = [-0.6, 0.6].map(|away| beside([0.0, 0.6], away));
        assert!(above > level[1] * 1.2, "{above} {level:?}");
        assert!(below < level[0] * 0.5, "{below} {level:?}");
        // Down the slope it holds up nothing: both sides stay as they are.
        let sides = [-0.6, 0.6].map(|away| beside([0.6, 0.0], away));
        for (side, level) in sides.into_iter().zip(level) {
            assert!((side - level).abs() < 0.02, "{sides:?} {level:?}");
        }
        // Far away nothing changes.
        assert_eq!(beside([0.0, 0.6], -4.0), beside([0.0; 2], -4.0));
    }

    #[test]
    fn it_reaches_further_than_it_is_shown() {
        // It has sunk into the ground after 35 m: see `ENDS` in blanket.rs. A new one is made
        // when the camera has moved 8 m, and needs a moment.
        for at in -40..40 {
            let first = first_around([at, 0], BLANKET_METRES)[0];
            let edge = (at - first).min(first + BLANKET_METRES - at);
            assert!(edge >= 35 + 8, "{edge}");
        }
    }

    #[test]
    fn it_fills_the_space_between_sticks_but_never_hides_a_log() {
        let before = litter([0, 0], 1.0);
        let mut after = litter([0, 0], 1.0);
        after.fill(|_, _| 0.1);
        let [open, log] = [[40.0, 40.0], [13.0, 20.0]].map(|at| after.at(at) - before.at(at));
        assert!((open - 0.1).abs() < 0.005 && log < 0.05, "{open} {log}");
        let mut water = litter([0, 0], 0.0);
        water.fill(|_, _| 0.1);
        assert!(water.thickness.iter().all(|thick| *thick == 0));
    }

    #[test]
    fn a_part_of_it_is_the_same() {
        let place = |[x, _]: [i32; 2]| Place {
            lies: x as f32 / 100.0,
            stays: 1.0,
            steep: 0.0,
            moss: 1.0,
            damp: 0.5,
        };
        let around = [77, 91];
        let wide = Litter::new(first_around(around, 160), 160, 5, place, &[LOG]);
        let part = wide.cropped(around);
        assert_eq!(part.thickness.len(), BLANKET_SIDE * BLANKET_SIDE);
        for index in 0..90 * 90 {
            let at = [index % 90 + 32, index / 90 + 46].map(|at| at as f32 + 0.4);
            assert!(part.at(at) > 0.0 && (part.at(at) - wide.at(at)).abs() < 1e-5);
        }
    }

    #[test]
    fn debris_gathers_against_things_on_level_ground_only() {
        let round = |at: [f32; 2], much: f32| Gathers {
            ends: [at; 2],
            radius: 0.4,
            reach: 1.0,
            much,
            rise: None,
        };
        let trunks: Vec<_> = (0..20)
            .map(|index| {
                round(
                    [
                        10.0 + 4.0 * (index % 5) as f32,
                        30.0 + 4.0 * (index / 5) as f32,
                    ],
                    0.95,
                )
            })
            .collect();
        let average = |level: f32, off: f32, all: &[Gathers]| {
            let mut litter = litter([0, 0], 1.0);
            litter.gather(9, all, |_| level);
            let all = trunks.iter().map(|trunk| {
                let [x, z] = trunk.ends[0];
                litter.debris_at([x + off, z])
            });
            all.sum::<f32>() / trunks.len() as f32
        };
        let [beside, away] = [0.5, 2.0].map(|off| average(1.0, off, &trunks));
        assert!(beside > 0.3 && away < 0.05, "{beside} {away}");
        assert_eq!(average(0.0, 0.5, &trunks), 0.0);
        // One plant gathers little, and two next to each other more than twice as much.
        let plant = |trunk: &Gathers, off: f32| Gathers {
            radius: 0.0,
            ..round([trunk.ends[0][0] + off, trunk.ends[0][1]], 0.42)
        };
        let one: Vec<_> = trunks.iter().map(|trunk| plant(trunk, 0.0)).collect();
        let mut two = one.clone();
        two.extend(trunks.iter().map(|trunk| plant(trunk, 0.5)));
        let [alone, between] = [one, two].map(|all| average(1.0, 0.25, &all));
        assert!(between > 2.0 * alone && between > 0.2, "{alone} {between}");
    }

    #[test]
    fn on_slopes_debris_stays_at_trunks_and_most_of_it_below() {
        // It rises to the east.
        let trunks = |rise: f32| -> Vec<_> {
            let places =
                (0..20).map(|index| [index % 5, index / 5].map(|at| 10.0 + 5.0 * at as f32));
            let trunk = |at| Gathers {
                ends: [at; 2],
                radius: 0.4,
                reach: 0.8,
                much: 1.0,
                rise: Some([rise, 0.0]),
            };
            places.map(trunk).collect()
        };
        let average = |rise: f32, off: f32| {
            let mut litter = litter([0, 0], 1.0);
            let all = trunks(rise);
            litter.gather(9, &all, |_| 0.0);
            let all = all.iter().map(|trunk| {
                let [x, z] = trunk.ends[0];
                litter.debris_at([x + off, z])
            });
            all.sum::<f32>() / 20.0
        };
        let [below, above] = [-0.75, 0.75].map(|off| average(0.6, off));
        assert!(below > 0.5 && below > 3.0 * above, "{below} {above}");
        // Further out as well, but not without end.
        let [level, out, away] = [average(0.0, -1.0), average(0.6, -1.0), average(0.6, -2.25)];
        assert!(out > level + 0.2 && away == 0.0, "{level} {out} {away}");
    }

    #[test]
    fn water_is_free_of_it() {
        let water = litter([0, 0], 0.0);
        assert!(water.thickness.iter().all(|thick| *thick == 0));
    }

    #[test]
    fn on_steep_ground_it_is_thick_and_even() {
        let on = |steep: f32| {
            let place = |_| Place {
                lies: 1.0,
                stays: 1.0,
                steep,
                moss: 1.0,
                damp: 0.5,
            };
            let litter = Litter::new([0, 0], BLANKET_METRES, 5, place, &[]);
            let all = (0..40 * 40).map(|at| [10.0 + (at % 40) as f32, 10.0 + (at / 40) as f32]);
            let all: Vec<f32> = all.map(|at| litter.at(at)).collect();
            let ends = all.iter().fold([f32::MAX, f32::MIN], |[low, high], thick| {
                [low.min(*thick), high.max(*thick)]
            });
            (all.iter().sum::<f32>() / all.len() as f32, ends)
        };
        let [(level, [thin, thick]), (slope, [least, most])] = [0.0, 1.0].map(on);
        assert!((slope - ON_SLOPES).abs() < 0.01, "{slope}");
        assert!(level < 0.7 * slope && most - least < 0.7 * (thick - thin));
    }
}
