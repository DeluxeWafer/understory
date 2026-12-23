//! World setup and schedules, and the position type everything in the world uses.

mod position;
mod systems;

pub use position::{TILE_SIZE, WorldPosition};
pub use systems::Systems;

/// This crate's name, filled in by Cargo at compile time.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_wired_into_the_workspace() {
        assert_eq!(CRATE_NAME, "ecs");
    }
}
