//! Fixed-step loop, physics and ecology tiers, and the ground they happen on.
//! So far, only the ground.

mod erosion;
mod height_map;
mod noise;
mod survey;

pub use erosion::Erosion;
pub use height_map::{HeightMap, SPACING};
pub use noise::Hills;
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
