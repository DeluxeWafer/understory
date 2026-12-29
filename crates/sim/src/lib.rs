//! Fixed-step loop, physics and ecology tiers, and the ground they happen on.
//! So far, the loop, a clock and the ground.

mod erosion;
mod ground_maps;
mod height_map;
mod noise;
mod simulation;
mod survey;

pub use erosion::Erosion;
pub use ground_maps::{
    Bedrock, Beds, Climate, FLAT_SUNLIGHT, Geology, GroundMaps, HotSpring, OPEN_WATER,
    ORDINARY_COLD, PATCH, Patch, Rock, SOAKED, Sun, Unit,
};
pub use height_map::{HeightMap, SPACING};
pub use noise::{Hills, Noise, STEPS_PER_METRE};
pub use simulation::{Clock, DAY_MINUTES, Simulation, TICKS_PER_SECOND, move_clock};
pub use survey::Survey;

/// This crate's name, filled in by Cargo at compile time.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_wired_into_the_workspace() {
        assert_eq!(CRATE_NAME, "sim");
    }
}
