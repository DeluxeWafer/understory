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

/// Points for each metre.
const PER_METRE: i32 = BLANKET_SIDE as i32 / BLANKET_METRES;
/// The highest mounds, in metres.
const HIGHEST: f32 = 0.45;
/// What lies everywhere between the trees, and how much more where as much is shed as usual.
const LEAST: f32 = 0.04;
const USUAL: f32 = 0.045;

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
}

/// What a place says about its litter, each from 0 to 1 if not said otherwise.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    /// How much is shed there, where 1 is the usual amount.
    pub fallen: f32,
    /// How much of it can stay: less on steep or rocky ground, and none in water.
    pub stays: f32,
}

pub struct Litter {
    /// The first point, in whole metres.
    first: [i32; 2],
    /// Row after row, in parts of `BLANKET_THICKEST`.
    thickness: Vec<u8>,
}

/// From 0 to 1 between two numbers, without corners.
fn smooth(from: f32, to: f32, at: f32) -> f32 {
    let part = ((at - from) / (to - from)).clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

/// How far a place is from a line between two others.
fn away(at: [f32; 2], [start, end]: [[f32; 2]; 2]) -> f32 {
    let line = [end[0] - start[0], end[1] - start[1]];
    let from = [at[0] - start[0], at[1] - start[1]];
    let length = line[0] * line[0] + line[1] * line[1];
    let part = (from[0] * line[0] + from[1] * line[1]) / length.max(1e-6);
    let part = part.clamp(0.0, 1.0);
    let [x, z] = [0, 1].map(|axis| from[axis] - line[axis] * part);
    (x * x + z * z).sqrt()
}

/// Where the grid begins that has a place in its middle.
pub fn first_around(around: [i32; 2]) -> [i32; 2] {
    // On whole blocks of the mesh, so that most points stay when the camera moves.
    around.map(|at| (at + 4).div_euclid(8) * 8 - BLANKET_METRES / 2)
}

impl Litter {
    /// `place` is asked once for every metre. `trunks` have a middle and a radius, in metres:
    /// the ground right around them stays bare.
    pub fn new(
        first: [i32; 2],
        seed: u64,
        place: impl Fn([i32; 2]) -> Place,
        obstacles: &[Obstacle],
        trunks: impl Iterator<Item = ([f32; 2], f32)>,
    ) -> Self {
        let side = BLANKET_SIDE;
        let across = BLANKET_METRES as usize + 1;
        let places: Vec<Place> = (0..across * across)
            .map(|index| {
                let [x, z] = [index % across, index / across].map(|step| step as i32);
                place([first[0] + x, first[1] + z])
            })
            .collect();
        // What obstacles and trunks change, before the rest is known.
        let mut mounds = vec![0.0f32; side * side];
        let mut most = vec![HIGHEST; side * side];
        let mut free = vec![1.0f32; side * side];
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
            let reach = obstacle.radius + width;
            let low = [0, 1].map(|axis| start[axis].min(end[axis]) - reach);
            let high = [0, 1].map(|axis| start[axis].max(end[axis]) + reach);
            for [x, z] in around(low, high) {
                let far = away(metres([x, z]), obstacle.ends) - obstacle.radius * 0.7;
                let mound = &mut mounds[z as usize * side + x as usize];
                *mound = mound.max(obstacle.height * (1.0 - smooth(0.0, width, far)));
                // Also the points next to it, or the triangles between them would hide it.
                if obstacle.stays_visible && far < obstacle.radius * 0.3 + 0.2 {
                    let most = &mut most[z as usize * side + x as usize];
                    *most = most.min(obstacle.height);
                }
            }
        }
        for (middle, radius) in trunks {
            let reach = radius * 2.2 + 0.5;
            let low = middle.map(|at| at - reach);
            for [x, z] in around(low, middle.map(|at| at + reach)) {
                let far = away(metres([x, z]), [middle; 2]);
                let free = &mut free[z as usize * side + x as usize];
                *free = free.min(smooth(radius * 1.2, reach, far));
            }
        }
        let lumps = Noise::new(seed, &LUMPS);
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
            let [fallen, stays] = [between(|place| place.fallen), between(|place| place.stays)];
            let [x, z] = [x, z].map(|step| step as i32);
            let lump = lumps.height(first[0] * PER_METRE + x, first[1] * PER_METRE + z);
            // Mostly from 0.5 to 1.5.
            let lump = (1.0 + (lump / STEPS_PER_METRE) as f32 / 150.0).clamp(0.2, 1.8);
            let flat = LEAST + USUAL * fallen.min(3.0) * lump;
            let mound = mounds[index] * (0.45 + 0.55 * lump).min(1.2);
            // A mound lies on what was there before, but the highest of them slide apart.
            let all = (mound.max(flat) + 0.4 * mound.min(flat)).min(most[index]);
            let all = all * smooth(0.05, 0.7, stays * free[index]);
            (all / BLANKET_THICKEST * 255.0 + 0.5) as u8
        });
        Self {
            first,
            thickness: thickness.collect(),
        }
    }

    /// How thick it is, in metres. None outside of the grid.
    pub fn at(&self, at: [f32; 2]) -> f32 {
        let step = [0, 1].map(|axis| (at[axis] - self.first[axis] as f32) * PER_METRE as f32);
        if step
            .iter()
            .any(|step| *step < 0.0 || *step >= (BLANKET_SIDE - 1) as f32)
        {
            return 0.0;
        }
        let [x, z] = step.map(|step| step as usize);
        let part = [step[0] - x as f32, step[1] - z as f32];
        let value = |right: usize, down: usize| {
            f32::from(self.thickness[(z + down) * BLANKET_SIDE + x + right])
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
    };

    fn litter(first: [i32; 2], stays: f32) -> Litter {
        let place = |_| Place { fallen: 1.0, stays };
        let trunks = [([30.0, 30.0], 0.5)];
        Litter::new(first, 5, place, &[LOG], trunks.into_iter())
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
        let far_from_trunk = (0..90 * 90)
            .map(|index| [index % 90 + 1, index / 90 + 1])
            .filter(|[x, z]: &[i32; 2]| (x - 30).pow(2) + (z - 30).pow(2) > 9)
            .map(|at| litter.at(at.map(|at| at as f32)));
        for thick in far_from_trunk {
            assert!((0.03..=HIGHEST + 0.002).contains(&thick), "{thick}");
        }
        let [over, beside] = [[13.0, 20.0], [13.0, 23.0]].map(|at| litter.at(at));
        assert!(
            (0.2..=0.252).contains(&over) && over > beside * 1.5,
            "{over} {beside}"
        );
    }

    #[test]
    fn it_reaches_further_than_it_is_shown() {
        // It has sunk into the ground after 35 m: see `ENDS` in blanket.rs. A new one is made
        // when the camera has moved 8 m, and needs a moment.
        for at in -40..40 {
            let first = first_around([at, 0])[0];
            let edge = (at - first).min(first + BLANKET_METRES - at);
            assert!(edge >= 35 + 8, "{edge}");
        }
    }

    #[test]
    fn trunks_and_water_are_free_of_it() {
        assert_eq!(litter([0, 0], 1.0).at([30.0, 30.0]), 0.0);
        let water = litter([0, 0], 0.0);
        assert!(water.thickness.iter().all(|thick| *thick == 0));
    }
}
