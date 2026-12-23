//! Culling, passes, terrain, foliage, lighting and post-processing.

mod camera;
mod clear;
mod grid;
mod scene;

pub use camera::{Axes, Camera};
pub use clear::LinearColor;
pub use scene::{Resolution, SceneRenderer};

/// This crate's name, filled in by Cargo at compile time.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_wired_into_the_workspace() {
        assert_eq!(CRATE_NAME, "render");
    }
}
