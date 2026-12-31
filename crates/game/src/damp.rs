//! How damp a place is, from 0 for the driest ridges to 1 at a stream.
//!
//! There are two values on the same scale. Moss and leafy lichen on trees follow [`at`], whose
//! rules are Ales's: see docs/EPIPHYTES.md. Everything on the floor in layers follows the
//! dampness of the ground, which `floor/conditions.rs` works out from [`of_patch`], [`hollow`] and
//! [`in_the_open`]: see docs/GROUND.md.

use ecs::WorldPosition;
use sim::{FLAT_SUNLIGHT, GroundMaps, OPEN_WATER, PATCH, Patch, SOAKED};

/// What half of the map's trees have or less.
pub const TYPICAL: f32 = 0.4;

/// Hanging lichen follows how high a place is above the sea instead. It leads among all
/// lichens from 950 m on, in forests from 470 to 1,470 m. The two ends are rounded.
pub const HANGING: [f32; 2] = [450.0, 1450.0];

/// How far up between those two a height is, of 256.
pub fn high_enough(height: f32) -> i32 {
    let part = (height - HANGING[0]) / (HANGING[1] - HANGING[0]);
    (part.clamp(0.0, 1.0) * 256.0) as i32
}

/// Beside a stream it is damp all summer, whatever the ground is like. A guess.
pub const BESIDE_WATER: f32 = 0.85;

/// How much of [`SOAKED`] sunlight and soil are worth, for the ground. With these, plants of moist
/// ground on the 79 real plots follow it better than wetness alone (rank correlation 0.44 instead
/// of 0.38, with height taken out). Wetness already counts some sun.
const SUN: f32 = 0.3;
/// For each [`USUAL_SOIL`] that there is more or less. Deep soil holds water in summer.
const SOIL: f32 = 0.1;
/// In centimetres: half of all ground has less. Roots don't reach further down than the second.
const USUAL_SOIL: f32 = 80.0;
const DEEPEST: f32 = 150.0;
/// For each metre that a place lies below what is around it, and at most. A guess.
const HOLLOW: f32 = 0.12;
const MOST_HOLLOW: f32 = 0.12;
/// How much drier open ground in full sun is than below trees. A guess.
const OPEN: f32 = 0.15;

/// How damp the ground of a patch is below ordinary forest, and the least it can be: water keeps
/// its banks damp, whatever else is true there.
pub fn of_patch(ground: &GroundMaps, patch: [i32; 2]) -> [f32; 2] {
    let side = ground.side() as i32;
    let there = |[x, z]: [i32; 2]| {
        let [x, z] = [x, z].map(|at| at.clamp(0, side - 1));
        &ground.patches()[(z * side + x) as usize]
    };
    let here = there(patch);
    if here.wetness == OPEN_WATER {
        return [1.0; 2];
    }
    let sun = f32::from(here.sunlight) / f32::from(FLAT_SUNLIGHT);
    let soil = f32::from(here.soil).min(DEEPEST) / USUAL_SOIL;
    let damp = f32::from(here.wetness) / SOAKED as f32 + SUN * (1.0 - sun) + SOIL * (soil - 1.0);
    let mut near = (-1..=1).flat_map(|down| (-1..=1).map(move |aside| [aside, down]));
    let is_beside =
        near.any(|[aside, down]| there([patch[0] + aside, patch[1] + down]).wetness == OPEN_WATER);
    let least = if is_beside { BESIDE_WATER } else { 0.0 };
    [damp.clamp(0.0, 1.0).max(least), least]
}

/// How much damper a small hollow is, or how much drier a hump. `lower` is how many metres it lies
/// below the ground around it.
pub fn hollow(lower: f32) -> f32 {
    (lower * HOLLOW).clamp(-MOST_HOLLOW, MOST_HOLLOW)
}

/// How much drier ground is where few trees shade it. `open` goes from 0 below ordinary forest to
/// 1 without any trees.
pub fn in_the_open(open: f32, patch: &Patch) -> f32 {
    let sun = f32::from(patch.sunlight) / f32::from(FLAT_SUNLIGHT);
    -OPEN * open * sun.min(1.25)
}

/// How damp the air is for what grows on trees, for a place in metres.
pub fn at(ground: &GroundMaps, [x, z]: [f32; 2]) -> f32 {
    let wetness = |aside: i32, down: i32| {
        let past = [aside, down].map(|patches| (patches * PATCH) as f32);
        let place = WorldPosition::from_metres(0, 0.0, 0);
        ground
            .at(&place.translated([x + past[0], 0.0, z + past[1]]))
            .wetness
    };
    let here = wetness(0, 0);
    if here == OPEN_WATER {
        return 1.0;
    }
    let damp = f32::from(here) / SOAKED as f32;
    let near = (-1..=1).flat_map(|down| (-1..=1).map(move |aside| [aside, down]));
    let is_beside = near
        .into_iter()
        .any(|[aside, down]| wetness(aside, down) == OPEN_WATER);
    if is_beside {
        damp.max(BESIDE_WATER)
    } else {
        damp
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ground, world};

    #[test]
    fn half_of_the_map_is_less_damp_than_a_typical_place() {
        let map = world::make(jobs::background());
        let ground = ground::make(&map, jobs::background());
        let places = (0..150).flat_map(|z| (0..150).map(move |x| [x, z]));
        let mut all: Vec<f32> = places
            .map(|place| at(&ground, place.map(|at| at as f32 * 99.0 + 50.0)))
            .collect();
        all.sort_by(f32::total_cmp);
        let part = |part: f32| all[(all.len() as f32 * part) as usize];
        let parts = [0.1, 0.25, 0.5, 0.75, 0.9, 0.95, 0.99].map(part);
        println!("{parts:.2?}");
        assert!((parts[2] - TYPICAL).abs() < 0.03, "{parts:.2?}");
        // Very damp places are rare.
        assert!(parts[3] < 0.6 && parts[6] >= BESIDE_WATER, "{parts:.2?}");
    }
}
