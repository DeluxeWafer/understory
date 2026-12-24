//! Culling, passes, terrain, foliage, lighting and post-processing.

mod camera;
mod clear;
mod compress;
mod forest_data;
mod impostor;
mod scene;
mod terrain;
mod tree_file;
mod trees;

pub use camera::{Axes, Camera};
pub use clear::LinearColor;
pub use forest_data::ForestData;
pub use impostor::{Materials, Pictures, pictures};
pub use scene::{Resolution, Scene, SceneRenderer};
pub use terrain::{Ground, Overlay, coarser_heights, normals};
pub use tree_file::{Species, TreeShape};
pub use trees::{Forest, MAX_MODELS, MAX_TREES, REPEATS, Tree, TreeMesh, TreeModel, TreeVertex};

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
