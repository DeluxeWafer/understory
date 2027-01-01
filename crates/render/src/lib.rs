//! Culling, passes, terrain, foliage, lighting and post-processing.

mod blanket;
mod branch_file;
mod branches;
mod camera;
mod canopy;
mod clear;
mod compress;
mod exposure;
mod forest;
mod forest_data;
mod furthest;
mod ground;
mod ground_pictures;
mod heights;
mod impostor;
mod lying;
mod materials;
mod mesh;
mod mist;
mod mosaic;
mod outline;
mod overhead;
mod pixels;
mod read_back;
mod resources;
mod scene;
mod self_shade;
mod shadows;
mod sky;
mod smooth;
mod sun;
mod target;
mod terrain;
mod tree_file;
mod trees;
mod view;

pub use blanket::{BLANKET_METRES, BLANKET_SIDE, BLANKET_THICKEST, Blanket};
pub use branch_file::{
    ANYWHERE, BranchChange, BranchedTree, BranchedTrees, DIRECTIONS, Kind, Looks, MOST_SHARING,
    Place, Standing, Tuft, Twig, TwigPlace, YOUNG_BARK,
};
pub use camera::{Axes, Camera};
pub use clear::LinearColor;
pub use exposure::Exposure;
pub use forest::{
    FADE, Foot, LOW_ENDS, LeafColors, MAX_MODELS, MAX_TREES, Tree, TreeModel, Wind, leaf_color,
    moss_of, set_moss, tilt,
};
pub use forest_data::{Forest, ForestData, Moss};
pub use ground::{low_plants, lushness};
pub use heights::{Ground, GroundPlants, coarser_heights, normals};
pub use impostor::{Pictures, ROWS, SIDES, draw, pictures};
pub use lying::{EVEN, direction, picture as lying};
pub use materials::{BARK_STEPS, BARK_TALL, GROUND, GROWN_BARK, Materials, slope_pixel};
pub use mesh::{LONGEST_BRANCH, REPEATS, TreeMesh, TreeVertex};
pub use mist::Mist;
pub use mosaic::{
    DEBRIS_PICTURE, LOOSE_COVERS, LOOSE_PICTURE, MOSAIC_PICTURE, MOSAIC_PICTURES, MOSAIC_SIDE,
    MOSS_PICTURE, Mosaic, MosaicImage, MosaicPictures, SOIL_PICTURE, cell,
};
pub use pixels::{Seen, fill_holes};
pub use read_back::{ReadBack, SKY, Shot};
pub use scene::{Resolution, Scene, SceneRenderer};
pub use shadows::{Edges, Shadows, Shapes, Turns};
pub use sun::TO_SUN;
pub use terrain::Overlay;
pub use tree_file::{Species, TreeShape};
pub use view::MAX_MAPS;

/// This crate's name, filled in by Cargo at compile time.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::naga::{front::wgsl, valid};

    /// The number that a shader has for a constant, so that tests can compare it with ours.
    /// It has to be alone on a line, as in `const BLOCK = 64u;`.
    pub(crate) fn constant(shader: &str, name: &str) -> f32 {
        let start = format!("const {name} = ");
        let find = |line: &str| Some(line.strip_prefix(&start)?.strip_suffix(';')?.to_owned());
        let value = shader.lines().find_map(find);
        let value = value.unwrap_or_else(|| panic!("no constant {name}"));
        let number = value.trim_end_matches('u').parse();
        number.unwrap_or_else(|_| panic!("{name} is {value}"))
    }

    #[test]
    fn constants_are_found_in_shaders() {
        let shader = "// const A = 1.0;\nconst AB = 2u;\nconst A = 1e6;\n";
        assert_eq!(constant(shader, "A"), 1e6);
        assert_eq!(constant(shader, "AB"), 2.0);
    }

    /// Maps of shadows are drawn with the first group only. The game would stop at its start
    /// if the ground's shader looked at anything else for them.
    #[test]
    fn shadows_of_the_ground_need_only_its_shape() {
        let source = [
            include_str!("shared.wgsl"),
            include_str!("shadows.wgsl"),
            include_str!("ground.wgsl"),
            include_str!("terrain.wgsl"),
            include_str!("blanket.wgsl"),
        ]
        .concat();
        let module = wgsl::parse_str(&source).expect("see `shaders_are_correct`");
        let info = valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::all())
            .validate(&module)
            .expect("see `shaders_are_correct`");
        let groups = |name| {
            let is_it = |entry: &wgpu::naga::EntryPoint| entry.name == name;
            let number = module.entry_points.iter().position(is_it);
            let uses = info.get_entry_point(number.expect("it exists"));
            (module.global_variables.iter())
                .filter(|(handle, _)| !uses[*handle].is_empty())
                .filter_map(|(_, global)| Some(global.binding.as_ref()?.group))
                .max()
        };
        assert_eq!(groups("depth_vertex"), Some(0));
        // The check does find what others look at.
        assert_eq!(groups("blanket_fragment"), Some(3));
    }

    /// Compilers and other tests don't read shaders. A mistake in one would only
    /// show when the game starts.
    #[test]
    fn shaders_are_correct() {
        let shared = include_str!("shared.wgsl");
        let tree_data = include_str!("tree_data.wgsl");
        let shadows = include_str!("shadows.wgsl");
        let ground = include_str!("ground.wgsl");
        let furthest_data = include_str!("furthest_data.wgsl");
        let hidden = include_str!("hidden.wgsl");
        let all = include_str!("nothing_hidden.wgsl");
        let shaders = [
            vec![include_str!("upscale.wgsl")],
            vec![include_str!("read_back.wgsl")],
            vec![include_str!("sky.wgsl")],
            vec![shared, shadows, include_str!("mist.wgsl")],
            vec![
                shared,
                shadows,
                ground,
                include_str!("terrain.wgsl"),
                include_str!("blanket.wgsl"),
            ],
            vec![
                shared,
                shadows,
                ground,
                tree_data,
                include_str!("trees.wgsl"),
            ],
            vec![
                shared,
                shadows,
                ground,
                tree_data,
                include_str!("trees.wgsl"),
                include_str!("branch_data.wgsl"),
                include_str!("branches.wgsl"),
            ],
            vec![furthest_data, include_str!("furthest.wgsl")],
            vec![shared, tree_data, all, include_str!("choose_trees.wgsl")],
            vec![
                shared,
                tree_data,
                furthest_data,
                hidden,
                include_str!("choose_trees.wgsl"),
            ],
            vec![
                shared,
                tree_data,
                furthest_data,
                hidden,
                include_str!("branch_data.wgsl"),
                include_str!("choose_branches.wgsl"),
            ],
            vec![
                shared,
                tree_data,
                all,
                include_str!("branch_data.wgsl"),
                include_str!("choose_branches.wgsl"),
            ],
        ];
        for shader in shaders {
            let source = shader.concat();
            let module = wgsl::parse_str(&source)
                .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
            let mut validator =
                valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::all());
            let checked = validator.validate(&module);
            checked.unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
            // Both sides have to agree on how large this is.
            let sizes = [
                ("Forest", forest::FOREST_BYTES),
                ("Shadows", shadows::SHADOWS_BYTES),
                ("View", view::VIEW_BYTES),
                ("Mist", mist::MIST_BYTES),
                ("Sky", sky::SKY_BYTES),
                ("BranchSettings", branches::SETTINGS_BYTES),
                ("Kind", branches::KIND_BYTES),
            ];
            for (name, bytes) in sizes {
                let size = module.types.iter().find_map(|(_, ty)| match ty.inner {
                    wgpu::naga::TypeInner::Struct { span, .. }
                        if ty.name.as_deref() == Some(name) =>
                    {
                        Some(span as usize)
                    }
                    _ => None,
                });
                assert!(size.is_none_or(|size| size == bytes), "{name}: {size:?}");
            }
        }
    }

    #[test]
    fn crate_is_wired_into_the_workspace() {
        assert_eq!(CRATE_NAME, "render");
    }
}
