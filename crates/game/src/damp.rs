//! How damp the air is, for the moss and leafy lichen on trees: see docs/EPIPHYTES.md.

use ecs::WorldPosition;
use sim::{GroundMaps, OPEN_WATER, PATCH, SOAKED};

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

/// From 0 for the driest ridges to 1 at a stream, for a place in metres.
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
