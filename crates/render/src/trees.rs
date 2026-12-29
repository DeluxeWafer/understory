//! Draws a forest.
//!
//! Every frame the GPU looks at all the trees, leaves out those that aren't in
//! view, and sorts the others into lists by model and level of detail: every
//! twig, a simpler mesh, or a picture. One draw call then draws a whole list.
//! The CPU never knows which trees were drawn, so it has almost nothing to do.

use std::sync::Arc;

use profiler::{Profiler, Stage};
use wgpu::util::DeviceExt;

use crate::{
    branch_file::BranchChange,
    branches::{Branches, NearTrees, PlantedBranches, SHARED_BUFFERS},
    forest_data::{Detail, ForestData, Images, Lists, Part, Seen, Shapes, call_of},
    furthest::{Furthest, Hidden, Turn, for_turns},
    impostor::Pictures,
    scene::{DEPTH_FORMAT, Target},
    terrain::{EYES, View},
};

/// A corner of a triangle. Metres, for a tree of size 1 that stands at 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TreeVertex {
    pub position: [f32; 3],
    /// Which way it faces, for its light. Leaves face away from the crown's
    /// middle, whichever way they really lie.
    pub normal: [f32; 3],
    /// How much of the sky's light reaches this place, from 0 to 1.
    pub open_sky: f32,
    /// The square root of the colour, which is close to what a colour picker
    /// shows.
    pub color: [u8; 3],
    /// Its number in [`crate::Materials::images`], or from [`crate::GROWN_BARK`] on
    /// in [`crate::Materials::barks`]. The colour is multiplied with that.
    pub material: u8,
    /// The place in that image, which repeats after 1. From 0 to [`REPEATS`].
    pub uv: [f32; 2],
    /// How many metres out along its branch this is, at most [`LONGEST_BRANCH`].
    /// The wind moves it up and down by a part of that. 0 for a trunk, which
    /// only sways as a whole.
    pub along_branch: f32,
    /// At which moment that branch moves, from 0 to 1. The same for all of a
    /// branch, or its bark would ripple. Trunks don't need it, so those with grown
    /// bark say here which one they have: see [`crate::BARK_STEPS`].
    pub moment: f32,
}

pub(crate) const VERTEX_BYTES: usize = 28;

/// Metres. Must match trees.wgsl.
pub const LONGEST_BRANCH: f32 = 32.0;

/// How often a material can repeat along one mesh. Must match trees.wgsl.
pub const REPEATS: f32 = 64.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TreeMesh {
    pub vertices: Vec<TreeVertex>,
    /// Three for every triangle.
    pub indices: Vec<u32>,
}

/// One shape that many trees share.
pub struct TreeModel {
    /// With every twig, and simpler.
    pub meshes: [TreeMesh; 2],
    pub pictures: Pictures,
    /// Metres.
    pub height: f32,
    /// Of the widest part, from the trunk.
    pub radius: f32,
}

/// A tree in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tree {
    /// Metres from the corner of the world along x and z.
    pub at: [f32; 2],
    /// The height of the ground in metres.
    pub ground: f32,
    /// 256 steps for a whole turn.
    pub turn: u8,
    /// From 0 for half as large as the model, to 255 for 1.5 times.
    pub size: u8,
    /// From bluish and dark to yellowish and light.
    pub tint: u8,
    /// Its number in the models of the [`ForestData`].
    pub model: u8,
    /// Which way wind and light have pulled it while it grew, along x and z. It
    /// leans that way, and has longer branches there. At most 7 long.
    pub pull: [i8; 2],
    pub foot: Foot,
}

/// How a tree stands on a slope. All 0 on level ground, and for things on the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Foot {
    /// Metres down for each metre along the model's -x axis, in steps of 0.04. At most 31.
    pub slope: u8,
    /// How much the trunk bulges out downhill, from 0 to 7. The slope makes it larger.
    pub belly: u8,
}

/// What to use as [`Tree::pull`] for things on the ground that lie on a slope: metres
/// up for each metre along the x axis of the model, from -1.2 to 1.2.
pub fn tilt(slope: f32) -> [i8; 2] {
    // Eight bits, of which each half goes where a pull has a number. Must match `tilt`
    // in trees.wgsl.
    let steps = (slope.clamp(-1.2, 1.2) * 100.0).round() as i8;
    [(steps << 4) >> 4, steps >> 4]
}

const TREE_BYTES: usize = 16;

/// All the trees, and how to draw them.
#[derive(Clone, Copy)]
pub struct Forest<'a> {
    pub data: &'a ForestData,
    /// Whether materials have holes. If not, leaves have to be meshes.
    pub leaves_are_cards: bool,
    /// Whether to draw only depths first, and then only the pixels in front.
    pub depth_first: bool,
    /// Trees at most this many metres away are drawn with every twig, and as either
    /// mesh, even if they are too small in the picture for that. Those that share their
    /// branches follow `branch_change` instead.
    pub near_metres: [f32; 2],
    /// For trees that share their branches: when those change. `None` for the way their
    /// file says.
    pub branch_change: Option<BranchChange>,
    /// How damp the air is, from 0 for the driest places to 1 for the wettest. Tufts on
    /// branches grow where it is damp enough for them: see [`crate::Tuft`]. Less than 0 for
    /// none at all. Trees can stand in damper or drier places than this: see
    /// [`ForestData::with_branches`].
    pub tufts: f32,
    pub wind: Wind,
    /// If not, they are things on the ground: only their leaves move in the wind, and
    /// [`Tree::pull`] comes from [`tilt`].
    pub are_trees: bool,
    /// For every model of things on the ground, up to how many metres away pictures of it are
    /// drawn. They have to stand upright: see [`Tree::pull`]. 0 or nothing for those that end
    /// where their meshes do.
    pub picture_metres: &'a [f32],
    /// For every model. Leaves of models without any look like their pictures.
    pub leaf_colors: &'a [LeafColors],
    /// Another number for other data, which then gets sent to the GPU over the
    /// next frames. Until it is there, no trees are drawn.
    pub version: u32,
}

/// What to multiply the colours of a model's leaves with: 1 changes nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeafColors {
    /// Where a twig begins, and at its tip.
    pub near_branch: [f32; 3],
    pub tips: [f32; 3],
    /// At the top of the tree, and how much of it there is, from 0 to 1. Less
    /// further down.
    pub top: [f32; 3],
    pub top_share: f32,
}

impl Default for LeafColors {
    fn default() -> Self {
        Self {
            near_branch: [1.0; 3],
            tips: [1.0; 3],
            top: [1.0; 3],
            top_share: 0.0,
        }
    }
}

/// How much a colour belongs to a leaf and not to wood: leaves are green. Must
/// match `leaf_share` in trees.wgsl.
fn leaf_share([red, green, _]: [f32; 3]) -> f32 {
    ((green / red.max(1e-4) - 1.1) * 5.0).clamp(0.0, 1.0)
}

/// The average colour of the leaves in some pictures, as a colour picker shows
/// it. `None` without any leaves.
pub fn leaf_color(images: &[Vec<[u8; 4]>]) -> Option<[u8; 3]> {
    let mut sum = [0.0f64; 3];
    let mut weights = 0.0;
    let pixels = images.iter().flatten().filter(|pixel| pixel[3] >= 128);
    for [red, green, blue, _] in pixels {
        // Out of the square root, or averages get too dark.
        let color = [red, green, blue].map(|part| (f32::from(*part) / 255.0).powi(2));
        let share = f64::from(leaf_share(color));
        weights += share;
        for (sum, part) in sum.iter_mut().zip(color) {
            *sum += f64::from(part) * share;
        }
    }
    let average = |sum: f64| ((sum / weights).sqrt() * 255.0).round() as u8;
    (weights > 0.0).then(|| sum.map(average))
}

/// The wind in the trees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wind {
    /// Which way it blows, along x and z. 0 long for still air, 1 for a storm.
    pub towards: [f32; 2],
    /// Goes from 0 to [`Wind::CYCLE`] and then starts again.
    pub seconds: f32,
}

impl Wind {
    /// Must match `WIND_CYCLE` in trees.wgsl.
    pub const CYCLE: f32 = 600.0;
}

/// Must match `models` in tree_data.wgsl, `MODELS` in choose_branches.wgsl, and that and
/// `LISTS` in choose_trees.wgsl: a test compares them. A tree has 7 bits for the number of
/// its model, so there can't be more than 128. Each block of trees goes through the lists of
/// all levels in rounds of 64, and this is the most for four rounds. Six took 0.1 ms more.
pub const MAX_MODELS: usize = 84;

/// Must match `LEVELS` in choose_trees.wgsl. The last one is the picture.
pub(crate) const LEVELS: usize = 3;
/// Trees at least this tall in the picture, in pixels, are drawn with every
/// twig, or with the simpler mesh.
pub(crate) const NEAR_PIXELS: f32 = 700.0;
pub(crate) const MIDDLE_PIXELS: f32 = 180.0;
/// Around those sizes, over this part of them, trees fade to the next level.
pub const FADE: f32 = 0.16;
/// Things on the ground end at this many metres, and 50 more for each metre of their height.
/// Must match tree_data.wgsl.
pub const LOW_ENDS: f32 = 25.0;
/// Must match `BLOCK` in choose_trees.wgsl.
pub(crate) const BLOCK: usize = 64;
/// As many blocks as one dispatch can have on every GPU.
pub const MAX_TREES: usize = 65_535 * BLOCK;
/// Must match `Forest` in tree_data.wgsl.
pub(crate) const FOREST_BYTES: usize = 4 * 16 + MAX_MODELS * (16 + 48 + 16 + 4) + 48;
/// Must match `Draw` in choose_trees.wgsl.
pub(crate) const DRAW_BYTES: usize = 20;

/// What the models of a forest look like on the GPU, for another forest with the same.
struct Models {
    /// Corners and triangles.
    meshes: [wgpu::Buffer; 2],
    /// The first of `BranchData::buffers`, if there are any.
    branches: Option<[wgpu::Buffer; SHARED_BUFFERS]>,
    textures: Vec<wgpu::Texture>,
}

/// A forest on the GPU.
struct Planted {
    version: u32,
    /// What its models look like. Another forest with the same needs only new places.
    shapes: Arc<Shapes>,
    /// What still has to be sent, last part first.
    parts: Vec<Part>,
    /// In the order of `ForestData::buffers`, without those that are empty at the end.
    buffers: Vec<wgpu::Buffer>,
    /// In the order of `ForestData::images`.
    textures: Vec<wgpu::Texture>,
    branches: Option<PlantedBranches>,
    draws: wgpu::Buffer,
    chosen: wgpu::Buffer,
    /// Whether draw calls know where their lists begin: see `ForestData::empty_draws`.
    share_buffer: bool,
    /// How many blocks are in view: a dispatch reads it.
    seen: wgpu::Buffer,
    /// What `seen` and `draws` are before trees are counted, one after the other.
    empty: wgpu::Buffer,
    /// For the camera, and for every map of shadows. They take turns with the buffers
    /// above, so shadows need no memory for their own.
    eyes: [Eye; EYES],
}

/// What it takes to choose and draw trees for one view.
struct Eye {
    /// To choose blocks and then trees, for every `Turn` that this eye has.
    groups: Vec<[wgpu::BindGroup; 2]>,
    draw_group: wgpu::BindGroup,
}

/// About as many bytes go to the GPU each frame while a forest gets planted.
/// More would hold up the frame.
const BYTES_PER_FRAME: usize = 3 << 20;

/// The ways to draw one kind of thing.
struct Pipelines {
    /// In one go.
    alone: wgpu::RenderPipeline,
    /// Only depths, and then the colours of what is in front.
    depth: wgpu::RenderPipeline,
    after_depth: wgpu::RenderPipeline,
}

pub(crate) struct Trees {
    /// Finds the blocks in view, and then the trees in those.
    /// In the order of `Turn::number`.
    choose_blocks: [wgpu::ComputePipeline; 3],
    choose: [wgpu::ComputePipeline; 3],
    /// Leaves that are meshes, leaves that are cards or cards of two sizes, and
    /// pictures.
    solid: Pipelines,
    cards: Pipelines,
    pictures: Pipelines,
    /// Things made of the forest floor, instead of the first two. Their long shader would
    /// make the others slower, even where it isn't used.
    ground: Pipelines,
    branches: Branches,
    draw_layout: wgpu::BindGroupLayout,
    material_sampler: wgpu::Sampler,
    picture_sampler: wgpu::Sampler,
    /// For the camera, and for every map of shadows.
    forests: [wgpu::Buffer; EYES],
    planted: Option<Planted>,
    /// The time of the wind, in the frame before and in this one. `None` if nobody needs to
    /// know how far leaves have moved.
    seconds: Option<[f32; 2]>,
}

impl Trees {
    /// `shadows` is the layout of what looking at shadows needs, and `ground` of what the
    /// look of the ground needs. `are_low` is for things on the ground. Their
    /// corners say how leaves really lie, and they can have large ones: see
    /// [`crate::Materials::barks`].
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        shadows: &wgpu::BindGroupLayout,
        ground: &wgpu::BindGroupLayout,
        are_low: bool,
    ) -> Self {
        let constants = [("ARE_LOW", f64::from(u8::from(are_low)))];
        let module = |label, code: &'static str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            })
        };
        let choose = module(
            "choose trees",
            concat!(
                include_str!("shared.wgsl"),
                include_str!("tree_data.wgsl"),
                include_str!("nothing_hidden.wgsl"),
                include_str!("choose_trees.wgsl")
            ),
        );
        let choose_rest = module(
            "choose trees that aren't hidden",
            concat!(
                include_str!("shared.wgsl"),
                include_str!("tree_data.wgsl"),
                include_str!("furthest_data.wgsl"),
                include_str!("hidden.wgsl"),
                include_str!("choose_trees.wgsl")
            ),
        );
        let shader = module(
            "trees",
            concat!(
                include_str!("shared.wgsl"),
                include_str!("shadows.wgsl"),
                include_str!("ground.wgsl"),
                include_str!("tree_data.wgsl"),
                include_str!("trees.wgsl")
            ),
        );
        let draw_layout = draw_layout(device);
        let with_shadows = [Some(&draw_layout), None, Some(shadows), Some(ground)];
        let layout = |bind_group_layouts| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("trees"),
                bind_group_layouts,
                immediate_size: 0,
            })
        };
        // While shadows are drawn, they can't be looked at.
        let [color_layout, depth_layout] = [layout(&with_shadows[..3]), layout(&with_shadows[..1])];
        let ground_layout = layout(&with_shadows);
        let pipeline = |vertex, fragment: Option<&'static str>, depth_done: bool| {
            let is_picture = vertex == "picture_vertex";
            let mesh_vertices = wgpu::VertexBufferLayout {
                array_stride: VERTEX_BYTES as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![
                    1 => Float32x3, 2 => Snorm8x4, 3 => Unorm8x4, 4 => Unorm16x2,
                    5 => Unorm16x2
                ],
            };
            let chosen = wgpu::VertexBufferLayout {
                array_stride: 4,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![0 => Uint32],
            };
            let buffers = [Some(chosen), Some(mesh_vertices)];
            // Without a colour, only depths are drawn.
            let has_color = fragment.is_some_and(|name| !name.ends_with("_depth")) || depth_done;
            let targets = [Some(format.into())];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fragment.unwrap_or("tree depths")),
                layout: Some(if fragment == Some("ground_fragment") {
                    &ground_layout
                } else if has_color {
                    &color_layout
                } else {
                    &depth_layout
                }),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: if is_picture { &buffers[..1] } else { &buffers },
                },
                primitive: wgpu::PrimitiveState {
                    topology: if is_picture {
                        wgpu::PrimitiveTopology::TriangleStrip
                    } else {
                        wgpu::PrimitiveTopology::TriangleList
                    },
                    strip_index_format: is_picture.then_some(wgpu::IndexFormat::Uint32),
                    // Leaves can be seen from both sides.
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(!depth_done),
                    depth_compare: Some(if depth_done {
                        wgpu::CompareFunction::Equal
                    } else {
                        // Nearer things have the larger depth: see `NEAR`.
                        wgpu::CompareFunction::Greater
                    }),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: fragment.map(|name| wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(name),
                    compilation_options: wgpu::PipelineCompilationOptions {
                        constants: &constants,
                        ..Default::default()
                    },
                    targets: if has_color { &targets } else { &[] },
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let pipelines = |vertex, [alone, after_depth]: [&'static str; 2], depth| Pipelines {
            alone: pipeline(vertex, Some(alone), false),
            depth: pipeline(vertex, depth, false),
            after_depth: pipeline(vertex, Some(after_depth), true),
        };
        let compute = |name| for_turns(device, [&choose, &choose_rest], name);
        Self {
            choose_blocks: compute("choose_blocks"),
            choose: compute("choose"),
            solid: pipelines("mesh_vertex", ["solid_fragment"; 2], None),
            cards: pipelines(
                "mesh_vertex",
                ["card_fragment", "card_after_depth"],
                Some("card_depth"),
            ),
            pictures: pipelines(
                "picture_vertex",
                ["picture_fragment", "picture_after_depth"],
                Some("picture_depth"),
            ),
            ground: pipelines("mesh_vertex", ["ground_fragment"; 2], Some("card_depth")),
            branches: Branches::new(device, format, &draw_layout, shadows),
            draw_layout,
            // Sharper where bark and twigs are seen at a slant.
            material_sampler: sampler(device, wgpu::AddressMode::Repeat, 2),
            // Pictures always face the camera, so that would be wasted on them:
            // it takes 0.3 ms.
            picture_sampler: sampler(device, wgpu::AddressMode::ClampToEdge, 1),
            forests: std::array::from_fn(|_| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("forest"),
                    size: FOREST_BYTES as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            }),
            planted: None,
            seconds: None,
        }
    }

    /// Call once per frame. Sends the next part of the forest to the GPU, until it is all
    /// there. If its trees have the same models as those of `others`, both use one copy of
    /// them, as soon as it is there. `is_smooth` is whether frames are blended.
    pub fn plant(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        views: &[wgpu::Buffer; EYES],
        forest: Option<&Forest>,
        others: Option<&Self>,
        is_smooth: bool,
    ) {
        let forest = forest.filter(|forest| forest.data.count > 0);
        self.seconds = forest.filter(|_| is_smooth).map(|forest| {
            let now = forest.wind.seconds;
            [self.seconds.map_or(now, |[_, before]| before), now]
        });
        let others = others
            .and_then(|others| others.planted.as_ref())
            .zip(forest)
            .filter(|(others, forest)| Arc::ptr_eq(&others.shapes, &forest.data.shapes))
            .map(|(others, _)| others);
        if others.is_some_and(|others| !others.parts.is_empty()) {
            return;
        }
        let version = forest.map(|forest| forest.version);
        if version != self.planted.as_ref().map(|planted| planted.version) {
            // The old one goes first, so that there is never memory for two. Only what
            // both have in common stays.
            let old = self.planted.take().zip(forest).filter(|(old, forest)| {
                let same = Arc::ptr_eq(&old.shapes, &forest.data.shapes);
                same && old.parts.is_empty()
            });
            let models = others.or(old.as_ref().map(|(old, _)| old)).map(|old| {
                let [vertices, indices, _, _, branches @ ..] = &old.buffers[..] else {
                    unreachable!("every forest has these buffers")
                };
                // Only the handles: what they stand for stays where it is.
                Models {
                    meshes: [vertices.clone(), indices.clone()],
                    branches: branches.first_chunk().cloned(),
                    textures: old.textures.clone(),
                }
            });
            self.planted = forest.map(|forest| self.make(device, views, forest, models));
        }
        if let (Some(planted), Some(forest)) = (&mut self.planted, forest)
            && !planted.parts.is_empty()
        {
            let _zone = profiler::zone!("send trees");
            planted.send(queue, forest.data);
        }
    }

    /// Makes room for the forest. `models` are the buffers and textures of its models if
    /// they are on the GPU already.
    fn make(
        &self,
        device: &wgpu::Device,
        views: &[wgpu::Buffer; EYES],
        forest: &Forest,
        models: Option<Models>,
    ) -> Planted {
        let data = forest.data;
        let buffer = |label, bytes: usize, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: bytes as u64,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let storage = wgpu::BufferUsages::STORAGE;
        let indirect = storage | wgpu::BufferUsages::INDIRECT;
        let contents = data.buffers();
        let parts = if models.is_some() {
            data.places()
        } else {
            data.parts()
        };
        let Models {
            meshes: [vertices, indices],
            branches: branch_shapes,
            textures,
        } = models.unwrap_or_else(|| {
            let [vertices, indices] = [contents[0].len(), contents[1].len()];
            let buffers = [
                buffer("tree corners", vertices, wgpu::BufferUsages::VERTEX),
                buffer("tree triangles", indices, wgpu::BufferUsages::INDEX),
            ];
            let textures = (IMAGE_NAMES.iter().zip(data.images()))
                .map(|(name, images)| texture(device, name, images));
            Models {
                meshes: buffers,
                branches: None,
                textures: textures.collect(),
            }
        });
        let trees = buffer("trees", contents[2].len(), storage);
        let blocks = buffer("tree blocks", contents[3].len(), storage);
        let seen_blocks = buffer("tree blocks in view", contents[3].len() / 4, storage);
        let seen = buffer("number of tree blocks in view", NO_BLOCKS.len(), indirect);
        let draws = buffer(
            "tree draw calls",
            MAX_MODELS * LEVELS * DRAW_BYTES,
            indirect,
        );
        let chosen = buffer(
            "chosen trees",
            data.count as usize * LEVELS * 4,
            storage | wgpu::BufferUsages::VERTEX,
        );
        // As for branches: see `BranchData::draws`.
        let share_buffer = (device.features()).contains(wgpu::Features::INDIRECT_FIRST_INSTANCE);
        let empty = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("no trees"),
            contents: &[&NO_BLOCKS[..], &data.empty_draws(share_buffer)].concat(),
            usage: wgpu::BufferUsages::COPY_SRC,
        });
        let images: Vec<_> = (textures.iter())
            .map(|texture| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2Array),
                    ..Default::default()
                })
            })
            .collect();
        let branches = data.branches.as_ref().map(|branches| {
            let near = NearTrees {
                views,
                forests: &self.forests,
                trees: &trees,
                draws: &draws,
                chosen: &chosen,
            };
            (self.branches).plant(device, branches, near, &images[4..], branch_shapes)
        });
        let eyes = std::array::from_fn(|eye| {
            let (view, forest) = (&views[eye], &self.forests[eye]);
            let resources = [
                view.as_entire_binding(),
                forest.as_entire_binding(),
                trees.as_entire_binding(),
                wgpu::BindingResource::Sampler(&self.material_sampler),
                wgpu::BindingResource::TextureView(&images[0]),
                wgpu::BindingResource::TextureView(&images[1]),
                wgpu::BindingResource::TextureView(&images[2]),
                wgpu::BindingResource::Sampler(&self.picture_sampler),
                wgpu::BindingResource::TextureView(&images[3]),
            ];
            let entries: Vec<_> = (resources.into_iter().enumerate())
                .map(|(binding, resource)| wgpu::BindGroupEntry {
                    binding: binding as u32,
                    resource,
                })
                .collect();
            // Only the camera has more than one turn.
            let turns = 0..if eye == 0 { 3 } else { 1 };
            let blocks_group = |turn: usize| {
                buffers_group(
                    device,
                    &self.choose_blocks[turn],
                    &[
                        (0, view),
                        (1, forest),
                        (5, &blocks),
                        (6, &seen_blocks),
                        (7, &seen),
                    ],
                )
            };
            let choose_group = |turn: usize| {
                buffers_group(
                    device,
                    &self.choose[turn],
                    &[
                        (0, view),
                        (1, forest),
                        (2, &trees),
                        (3, &draws),
                        (4, &chosen),
                        (6, &seen_blocks),
                    ],
                )
            };
            Eye {
                groups: turns
                    .map(|turn| [blocks_group(turn), choose_group(turn)])
                    .collect(),
                draw_group: device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("trees"),
                    layout: &self.draw_layout,
                    entries: &entries,
                }),
            }
        });
        Planted {
            version: forest.version,
            shapes: data.shapes.clone(),
            parts,
            eyes,
            empty,
            buffers: ([vertices, indices, trees, blocks].into_iter())
                .chain(branches.iter().flat_map(PlantedBranches::buffers))
                .collect(),
            textures,
            branches,
            seen,
            draws,
            chosen,
            share_buffer,
        }
    }

    pub fn is_ready(&self) -> bool {
        self.ready().is_some()
    }

    /// The trees, once all of them are on the GPU.
    fn ready(&self) -> Option<&Planted> {
        (self.planted.as_ref()).filter(|planted| planted.parts.is_empty())
    }

    /// Finds the trees that an eye sees. `number` is 0 for the camera, and more for
    /// maps of shadows. Draw them before choosing for another eye.
    #[expect(
        clippy::too_many_arguments,
        reason = "all of them are different things"
    )]
    pub fn choose(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        queue: &wgpu::Queue,
        number: usize,
        view: &View,
        camera: Seen,
        forest: &Forest,
        profiler: &mut Profiler,
    ) {
        self.prepare(queue, number, view, camera, forest);
        self.reset(encoder);
        let stage = if number == 0 {
            Stage::Culling
        } else {
            Stage::Shadows
        };
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("choose trees"),
            timestamp_writes: profiler.time_compute_pass(stage),
        });
        self.find(&mut pass, number, Turn::All, forest);
    }

    /// Tells the GPU what an eye sees. Once per frame for each, before `find`.
    pub fn prepare(
        &self,
        queue: &wgpu::Queue,
        number: usize,
        view: &View,
        camera: Seen,
        forest: &Forest,
    ) {
        let Some(planted) = self.ready() else { return };
        let data = forest.data;
        let _zone = profiler::zone!("choose trees");
        // Shadows have no motion, so theirs needs no calculating.
        let before = (self.seconds.filter(|_| number == 0))
            .map_or(forest.wind.seconds, |[before, _]| before);
        let bytes = data.forest_bytes(view, camera, forest, before);
        queue.write_buffer(&self.forests[number], 0, &bytes);
        if let (Some(branches), Some(data)) = (&planted.branches, &data.branches) {
            let change = forest.branch_change.unwrap_or(data.change());
            let pixels = camera.view.pixels_per_metre(1080);
            branches.start(queue, data, change, pixels, forest.tufts);
        }
    }

    /// Forgets what was found last. Call before every `find`, once that has been drawn.
    pub fn reset(&self, encoder: &mut wgpu::CommandEncoder) {
        let Some(planted) = self.ready() else { return };
        let (none, no_blocks) = (&planted.empty, NO_BLOCKS.len() as u64);
        encoder.copy_buffer_to_buffer(none, 0, &planted.seen, 0, no_blocks);
        let no_draws = none.size() - no_blocks;
        encoder.copy_buffer_to_buffer(none, no_blocks, &planted.draws, 0, no_draws);
        if let Some(branches) = &planted.branches {
            branches.reset(encoder);
        }
    }

    /// Finds the trees and branches to draw.
    pub fn find(&self, pass: &mut wgpu::ComputePass, number: usize, turn: Turn, forest: &Forest) {
        let Some(planted) = self.ready() else { return };
        let [blocks_group, choose_group] = &planted.eyes[number].groups[turn.number()];
        pass.set_pipeline(&self.choose_blocks[turn.number()]);
        pass.set_bind_group(0, blocks_group, &[]);
        if let Turn::Rest([hidden, ..]) = turn {
            pass.set_bind_group(1, hidden, &[]);
        }
        // 64 blocks at a time: see `workgroup_size`.
        let blocks = forest.data.count.div_ceil(BLOCK as u32);
        pass.dispatch_workgroups(blocks.div_ceil(64), 1, 1);
        pass.set_pipeline(&self.choose[turn.number()]);
        pass.set_bind_group(0, choose_group, &[]);
        if let Turn::Rest([_, hidden, _]) = turn {
            pass.set_bind_group(1, hidden, &[]);
        }
        pass.dispatch_workgroups_indirect(&planted.seen, 0);
        if let Some(branches) = &planted.branches {
            self.branches.choose(pass, branches, number, turn);
        }
    }

    /// What `find` needs to look at this map.
    pub fn hidden(&self, device: &wgpu::Device, furthest: &Furthest) -> Hidden {
        let rest = 2;
        [
            &self.choose_blocks[rest],
            &self.choose[rest],
            self.branches.rest(),
        ]
        .map(|pipeline| furthest.group(device, pipeline))
    }

    fn leaves(&self, forest: &Forest) -> &Pipelines {
        if forest.leaves_are_cards {
            &self.cards
        } else {
            &self.solid
        }
    }

    /// Draws only the depths of what was chosen last, for shadows.
    pub fn draw_depths(
        &self,
        pass: &mut wgpu::RenderPass,
        number: usize,
        shapes: Detail,
        forest: &Forest,
    ) {
        let Some(planted) = self.ready() else { return };
        let meshes = &self.leaves(forest).depth;
        let pipelines = [meshes, &self.pictures.depth, meshes];
        if let Some(branches) = &planted.branches
            && shapes != Detail::Pictures
        {
            pass.set_bind_group(0, &planted.eyes[number].draw_group, &[]);
            self.branches.draw_depths(pass, branches);
        }
        planted.draw(pass, number, shapes, forest.data, pipelines);
    }

    /// Draws what was chosen last. Call after the ground has been drawn.
    pub fn draw(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &Target,
        forest: &Forest,
        profiler: &mut Profiler,
    ) {
        let Some(planted) = self.ready() else { return };
        let data = forest.data;
        let _zone = profiler::zone!("trees");
        let leaves = self.leaves(forest);
        if self.needs_two_passes(forest) {
            let pipelines = [&leaves.depth, &self.pictures.depth, &self.ground.depth];
            planted.pass(encoder, target, data, pipelines, false, profiler);
            let pipelines = [
                &leaves.after_depth,
                &self.pictures.after_depth,
                &self.ground.after_depth,
            ];
            planted.pass(encoder, target, data, pipelines, true, profiler);
        } else {
            let mut pass = start(encoder, target, true, profiler);
            self.draw_in(&mut pass, forest);
        }
    }

    /// Whether depths come first, and then colours. Never with branches: that took longer for
    /// small cards.
    pub fn needs_two_passes(&self, forest: &Forest) -> bool {
        let has_branches = |planted: &Planted| planted.branches.is_some();
        forest.depth_first && !self.ready().is_some_and(has_branches)
    }

    /// The same in one pass, which [`start`] began. More than one forest can share it: every
    /// pass is work for the CPU.
    pub fn draw_in(&self, pass: &mut wgpu::RenderPass, forest: &Forest) {
        let Some(planted) = self.ready() else { return };
        let _zone = profiler::zone!("trees");
        let leaves = self.leaves(forest);
        let pipelines = [&leaves.alone, &self.pictures.alone, &self.ground.alone];
        // The nearest things first: they hide others.
        if let Some(branches) = &planted.branches {
            pass.set_bind_group(0, &planted.eyes[0].draw_group, &[]);
            self.branches.draw(pass, branches);
        }
        planted.draw(pass, 0, Detail::EveryTwig, forest.data, pipelines);
    }
}

/// Starts to draw trees on top of what is there.
pub(crate) fn start<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    target: &Target,
    has_color: bool,
    profiler: &mut Profiler,
) -> wgpu::RenderPass<'a> {
    let color = [Some(wgpu::RenderPassColorAttachment {
        view: target.color,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Load,
            store: wgpu::StoreOp::Store,
        },
    })];
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("trees"),
        color_attachments: if has_color { &color } else { &[] },
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: target.depth,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: profiler.time_pass(Stage::Foliage),
        occlusion_query_set: None,
        multiview_mask: None,
    });
    if has_color {
        pass.set_bind_group(2, target.shadows, &[]);
        pass.set_bind_group(3, target.ground, &[]);
    }
    pass
}

impl Planted {
    /// Sends a few parts.
    fn send(&mut self, queue: &wgpu::Queue, data: &ForestData) {
        let mut sent = 0;
        while sent < BYTES_PER_FRAME
            && let Some(part) = self.parts.pop()
        {
            match part {
                Part::Buffer { number, bytes } => {
                    sent += bytes.len();
                    let start = bytes.start as u64;
                    let contents = &data.buffers()[number][bytes];
                    queue.write_buffer(&self.buffers[number], start, contents);
                }
                Part::Image {
                    number,
                    layer,
                    level,
                } => {
                    let Some(images) = data.images().nth(number) else {
                        continue;
                    };
                    sent += images.layers[layer][level].len();
                    send_image(queue, &self.textures[number], images, layer, level);
                }
            }
        }
    }

    /// Draws all lists. `pipelines` are for meshes, for pictures, and for meshes of ground.
    fn pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &Target,
        data: &ForestData,
        pipelines: [&wgpu::RenderPipeline; 3],
        has_color: bool,
        profiler: &mut Profiler,
    ) {
        let mut pass = start(encoder, target, has_color, profiler);
        self.draw(&mut pass, 0, Detail::EveryTwig, data, pipelines);
    }

    fn draw(
        &self,
        pass: &mut wgpu::RenderPass,
        eye: usize,
        shapes: Detail,
        data: &ForestData,
        [meshes, pictures, ground]: [&wgpu::RenderPipeline; 3],
    ) {
        pass.set_bind_group(0, &self.eyes[eye].draw_group, &[]);
        pass.set_vertex_buffer(1, self.buffers[0].slice(..));
        pass.set_index_buffer(self.buffers[1].slice(..), wgpu::IndexFormat::Uint32);
        let models = data.models();
        // The nearest level first: near trees hide the ones behind them, and
        // hidden pixels cost less.
        for level in shapes.levels() {
            let is_picture = level == LEVELS - 1;
            if self.share_buffer {
                pass.set_vertex_buffer(0, self.chosen.slice(..));
                // Mostly one part: ground has a shader of its own.
                let mut first = 0;
                for part in data.are_ground[..models].chunk_by(|a, b| is_picture || a == b) {
                    let used = data.with_any(first..first + part.len(), level);
                    first += part.len();
                    if used.is_empty() {
                        continue;
                    }
                    pass.set_pipeline(match (is_picture, part[0]) {
                        (true, _) => pictures,
                        (false, true) => ground,
                        (false, false) => meshes,
                    });
                    let call = (call_of(used.start, level) * DRAW_BYTES) as u64;
                    pass.multi_draw_indexed_indirect(&self.draws, call, used.len() as u32);
                }
                continue;
            }
            pass.set_pipeline(if is_picture { pictures } else { meshes });
            let mut was_ground = false;
            for (model, Lists { first, room }) in data.lists[..models].iter().enumerate() {
                if *room == 0 {
                    continue;
                }
                let is_ground = data.are_ground[model] && !is_picture;
                if is_ground != was_ground {
                    pass.set_pipeline(if is_ground { ground } else { meshes });
                    was_ground = is_ground;
                }
                let start = u64::from(first + room * level as u32) * 4;
                let end = start + u64::from(*room) * 4;
                pass.set_vertex_buffer(0, self.chosen.slice(start..end));
                let call = (call_of(model, level) * DRAW_BYTES) as u64;
                pass.draw_indexed_indirect(&self.draws, call);
            }
        }
    }
}

/// The buffers that a compute shader uses, with their binding numbers.
pub(crate) fn buffers_group(
    device: &wgpu::Device,
    pipeline: &wgpu::ComputePipeline,
    buffers: &[(u32, &wgpu::Buffer)],
) -> wgpu::BindGroup {
    let entries: Vec<_> = (buffers.iter())
        .map(|(binding, buffer)| wgpu::BindGroupEntry {
            binding: *binding,
            resource: buffer.as_entire_binding(),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("choose trees"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &entries,
    })
}

/// What a dispatch reads if nothing is in view: 0 x 1 x 1 workgroups.
const NO_BLOCKS: [u8; 12] = [0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0];

/// Smooth in between pixels and mip levels. `slant` is how many more times the
/// image is read where it is seen at a slant.
fn sampler(device: &wgpu::Device, edges: wgpu::AddressMode, slant: u16) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("trees"),
        address_mode_u: edges,
        address_mode_v: edges,
        anisotropy_clamp: slant,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    })
}

pub(crate) fn vertex_bytes(vertex: &TreeVertex) -> [u8; VERTEX_BYTES] {
    let mut bytes = [0; VERTEX_BYTES];
    for (axis, number) in vertex.position.iter().enumerate() {
        bytes[axis * 4..][..4].copy_from_slice(&number.to_le_bytes());
    }
    let [x, y, z] = vertex.normal;
    for (index, part) in [x, y, z, vertex.open_sky].into_iter().enumerate() {
        bytes[12 + index] = ((part * 127.0).round() as i8).to_le_bytes()[0];
    }
    bytes[16..19].copy_from_slice(&vertex.color);
    bytes[19] = vertex.material;
    for (axis, part) in vertex.uv.iter().enumerate() {
        let part = (part / REPEATS * 65535.0).round() as u16;
        bytes[20 + axis * 2..][..2].copy_from_slice(&part.to_le_bytes());
    }
    let swing = [vertex.along_branch / LONGEST_BRANCH, vertex.moment];
    for (index, part) in swing.into_iter().enumerate() {
        let part = (part * 65535.0).round() as u16;
        bytes[24 + index * 2..][..2].copy_from_slice(&part.to_le_bytes());
    }
    bytes
}

pub(crate) fn tree_bytes(tree: &Tree) -> [u8; TREE_BYTES] {
    let mut bytes = [0; TREE_BYTES];
    let foot = u32::from(tree.foot.belly.min(7)) << 5 | u32::from(tree.foot.slope.min(31));
    // There is no other room left for it than the last 8 bits of the height. That moves a
    // tree up or down by at most 3 cm. Must match `slope` in tree_data.wgsl.
    let ground = if foot == 0 {
        tree.ground
    } else {
        f32::from_bits(tree.ground.to_bits() & !255 | foot)
    };
    let numbers = [tree.at[0], ground, tree.at[1]].map(f32::to_le_bytes);
    bytes[..12].copy_from_slice(numbers.as_flattened());
    // Turns, sizes and tints are rounded, to make room for the rest. A size changes by at
    // most 0.4% of the model's.
    let [x, z] = tree.pull.map(|part| u32::from(part as u8 & 15));
    let look = u32::from(tree.turn >> 2)
        | u32::from(tree.size >> 1) << 6
        | u32::from(tree.tint >> 4) << 13
        | x << 17
        | z << 21
        | u32::from(tree.model) << 25;
    bytes[12..].copy_from_slice(&look.to_le_bytes());
    bytes
}

/// Fills one level of one layer of a [`texture`].
pub(crate) fn send_image(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    images: &Images,
    layer: usize,
    level: usize,
) {
    let image = &images.layers[layer][level];
    let size = images.size.map(|side| side >> level);
    let restored;
    let (bytes, row_bytes, size) = if texture.format().is_compressed() {
        // Only whole blocks.
        let row_bytes = size[0].div_ceil(4) * images.blocks.bytes();
        let size = size.map(|side| side.next_multiple_of(4));
        (image.as_slice(), row_bytes, size)
    } else {
        restored = images.blocks.restore(image, size);
        (restored.as_flattened(), size[0] * 4, size)
    };
    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: level as u32,
            origin: wgpu::Origin3d {
                x: 0,
                y: 0,
                z: layer as u32,
            },
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(row_bytes as u32),
            rows_per_image: None,
        },
        wgpu::Extent3d {
            width: size[0] as u32,
            height: size[1] as u32,
            depth_or_array_layers: 1,
        },
    );
}

/// What to call them in lists of the GPU's memory, in the order of `ForestData::images`.
const IMAGE_NAMES: [&str; 10] = [
    "tree materials",
    "tree pictures",
    "tree picture normals",
    "tree barks",
    "branch groups",
    "whole branches",
    "whole branch facing",
    "branch sprays",
    "branch group facing",
    "branch spray facing",
];

/// Room for images with one or more layers, and smaller versions of each.
pub(crate) fn texture(device: &wgpu::Device, label: &str, images: &Images) -> wgpu::Texture {
    let [width, height] = images.size;
    let small = (device.features()).contains(wgpu::Features::TEXTURE_COMPRESSION_BC);
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: width as u32,
            height: height as u32,
            depth_or_array_layers: images.layers.len() as u32,
        },
        mip_level_count: images.layers[0].len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: if small {
            images.blocks.format()
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        },
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// What the shaders in trees.wgsl can read, in the order of their bindings.
fn draw_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let buffer = |ty| wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let images = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2Array,
        multisampled: false,
    };
    let types = [
        buffer(wgpu::BufferBindingType::Uniform),
        buffer(wgpu::BufferBindingType::Uniform),
        buffer(wgpu::BufferBindingType::Storage { read_only: true }),
        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        images,
        images,
        images,
        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        images,
    ];
    let entries: Vec<_> = (types.into_iter().enumerate())
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding: binding as u32,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("trees"),
        entries: &entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colour_of_leaves_leaves_out_wood_and_holes() {
        let [leaf, bark, hole] = [[70, 100, 50, 255], [110, 95, 80, 255], [0, 255, 0, 0]];
        assert_eq!(leaf_color(&[vec![leaf, bark, hole]]), Some([70, 100, 50]));
        assert_eq!(leaf_color(&[vec![bark, hole]]), None);
        // Averages are of light, so a bit brighter than those of the numbers.
        let light = [140, 200, 100, 255];
        let [_, green, _] = leaf_color(&[vec![leaf], vec![light]]).unwrap();
        assert_eq!(green, 158);
    }

    /// One shader with another number took all trees with branches out of the forest, and
    /// nothing said so.
    #[test]
    fn all_shaders_have_room_for_as_many_models() {
        let [choose, branches, data] = [
            include_str!("choose_trees.wgsl"),
            include_str!("choose_branches.wgsl"),
            include_str!("tree_data.wgsl"),
        ];
        let models = format!("const MODELS = {MAX_MODELS}u;");
        assert!(choose.contains(&models) && branches.contains(&models));
        assert!(branches.contains("tree_draws[(MODELS + "));
        let lists = format!("const LISTS = {}u;", MAX_MODELS * LEVELS);
        assert!(choose.contains(&lists));
        for name in ["Model", "LeafColors", "Change"] {
            let array = format!("array<{name}, {MAX_MODELS}>");
            assert!(data.contains(&array), "{array}");
        }
    }

    #[test]
    fn a_tilt_survives_the_way_to_the_gpu() {
        for steps in -120..=120 {
            let tree = Tree {
                at: [0.0; 2],
                ground: 0.0,
                turn: 255,
                size: 255,
                tint: 255,
                model: 63,
                pull: tilt(steps as f32 / 100.0),
                foot: Foot::default(),
            };
            let bytes = tree_bytes(&tree);
            let look = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
            // As in trees.wgsl.
            assert_eq!((look << 7) as i32 >> 24, steps);
        }
    }

    #[test]
    fn trees_and_corners_are_laid_out_as_the_shaders_expect() {
        let tree = Tree {
            at: [1.0, 3.0],
            ground: 2.0,
            turn: 4,
            size: 11,
            tint: 6 << 4,
            model: 101,
            pull: [-3, 7],
            foot: Foot::default(),
        };
        let bytes = tree_bytes(&tree);
        assert_eq!(bytes[..4], 1.0f32.to_le_bytes());
        assert_eq!(bytes[4..8], 2.0f32.to_le_bytes());
        // Read like in tree_data.wgsl and trees.wgsl.
        let look = u32::from_le_bytes(bytes[12..].try_into().unwrap());
        assert_eq!([(look & 63) * 4, look >> 6 & 127], [4, 5]);
        assert_eq!([look >> 13 & 15, look >> 25], [6, 101]);
        let pull = [look << 11, look << 7].map(|bits| bits as i32 >> 28);
        assert_eq!(pull, [-3, 7]);
        const { assert!(MAX_MODELS <= 128) };
        let vertex = TreeVertex {
            position: [1.0, 2.0, 3.0],
            normal: [0.0, -1.0, 1.0],
            open_sky: 1.0,
            color: [10, 20, 30],
            material: 3,
            uv: [0.0, REPEATS],
            along_branch: LONGEST_BRANCH,
            moment: 0.0,
        };
        let bytes = vertex_bytes(&vertex);
        assert_eq!(bytes[8..12], 3.0f32.to_le_bytes());
        assert_eq!(
            bytes[12..],
            [
                0, 129, 127, 127, 10, 20, 30, 3, 0, 0, 255, 255, 255, 255, 0, 0
            ]
        );
    }

    #[test]
    fn the_shaders_have_the_same_numbers() {
        let [choose, data, draw] = [
            include_str!("choose_trees.wgsl"),
            include_str!("tree_data.wgsl"),
            include_str!("trees.wgsl"),
        ];
        for (shader, name, expected) in [
            (choose, "LEVELS", LEVELS as f32),
            (choose, "BLOCK", BLOCK as f32),
            (data, "LOW_ENDS", LOW_ENDS),
            (data, "WIND_CYCLE", Wind::CYCLE),
            (draw, "REPEATS", REPEATS),
            (draw, "LONGEST_BRANCH", LONGEST_BRANCH),
        ] {
            assert_eq!(crate::tests::constant(shader, name), expected, "{name}");
        }
    }
}
