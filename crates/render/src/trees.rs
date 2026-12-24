//! Draws a forest.
//!
//! Every frame the GPU looks at all the trees, leaves out those that aren't in
//! view, and sorts the others into lists by model and level of detail: every
//! twig, a simpler mesh, or a picture. One draw call then draws a whole list.
//! The CPU never knows which trees were drawn, so it has almost nothing to do.

use profiler::{Profiler, Stage};
use wgpu::util::DeviceExt;

use crate::{
    impostor::{HEIGHT, Materials, Pictures, WIDTH, mip_levels},
    scene::{DEPTH_FORMAT, Target},
    terrain::View,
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
    /// Its number in [`Materials::images`]. The colour is multiplied with that.
    pub material: u8,
    /// The place in that image, which repeats after 1. From 0 to [`REPEATS`].
    pub uv: [f32; 2],
}

pub(crate) const VERTEX_BYTES: usize = 24;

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
    /// Its number in [`Forest::models`].
    pub model: u8,
}

const TREE_BYTES: usize = 16;

/// All the trees.
#[derive(Clone, Copy)]
pub struct Forest<'a> {
    /// At most [`MAX_MODELS`].
    pub models: &'a [TreeModel],
    pub materials: Materials<'a>,
    pub trees: &'a [Tree],
    /// Whether materials have holes. If not, leaves have to be meshes.
    pub leaves_are_cards: bool,
    /// Whether to draw only depths first, and then only the pixels in front.
    pub depth_first: bool,
    /// Another number for other models or trees. They are sent to the GPU only
    /// when it changes, which holds up that frame.
    pub version: u32,
}

/// Must match `models` in tree_data.wgsl.
pub const MAX_MODELS: usize = 16;

/// Must match `LEVELS` in choose_trees.wgsl. The last one is the picture.
const LEVELS: usize = 3;
/// Trees at least this tall in the picture, in pixels, are drawn with every
/// twig, or with the simpler mesh.
const NEAR_PIXELS: f32 = 700.0;
const MIDDLE_PIXELS: f32 = 180.0;
/// Must match `Forest` in tree_data.wgsl, with the unused space at its end.
const FOREST_BYTES: usize = 4 * 16 + MAX_MODELS * 16 + 16;
/// Must match `Draw` in choose_trees.wgsl.
const DRAW_BYTES: usize = 20;

/// Everything that depends on the forest.
struct Planted {
    version: u32,
    count: u32,
    /// Heights and radii.
    measures: [[f32; 2]; MAX_MODELS],
    lists: [Lists; MAX_MODELS],
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    /// The draw calls before any tree has been counted.
    empty_draws: Vec<u8>,
    draws: wgpu::Buffer,
    chosen: wgpu::Buffer,
    choose_group: wgpu::BindGroup,
    draw_group: wgpu::BindGroup,
}

/// The lists of trees to draw of one model: one for each level of detail.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Lists {
    /// Where the first one begins, counted in trees. The others follow.
    first: u32,
    /// How many trees fit in each: all there are of this model, because all of
    /// them may need the same level.
    room: u32,
}

impl Lists {
    fn new(trees: &[Tree]) -> [Self; MAX_MODELS] {
        let mut lists = [Self::default(); MAX_MODELS];
        for tree in trees {
            lists[usize::from(tree.model)].room += 1;
        }
        let mut first = 0;
        for list in &mut lists {
            list.first = first;
            first += list.room * LEVELS as u32;
        }
        lists
    }
}

/// The ways to draw one kind of thing.
struct Pipelines {
    /// In one go.
    alone: wgpu::RenderPipeline,
    /// Only depths, and then the colours of what is in front.
    depth: wgpu::RenderPipeline,
    after_depth: wgpu::RenderPipeline,
}

pub(crate) struct Trees {
    choose: wgpu::ComputePipeline,
    /// Leaves that are meshes, leaves that are cards, and pictures.
    solid: Pipelines,
    cards: Pipelines,
    pictures: Pipelines,
    draw_layout: wgpu::BindGroupLayout,
    material_sampler: wgpu::Sampler,
    picture_sampler: wgpu::Sampler,
    forest: wgpu::Buffer,
    planted: Option<Planted>,
}

impl Trees {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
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
                include_str!("choose_trees.wgsl")
            ),
        );
        let shader = module(
            "trees",
            concat!(
                include_str!("shared.wgsl"),
                include_str!("tree_data.wgsl"),
                include_str!("trees.wgsl")
            ),
        );
        let draw_layout = draw_layout(device);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("trees"),
            bind_group_layouts: &[Some(&draw_layout)],
            immediate_size: 0,
        });
        let pipeline = |vertex, fragment: Option<&'static str>, depth_done: bool| {
            let is_picture = vertex == "picture_vertex";
            let mesh_vertices = wgpu::VertexBufferLayout {
                array_stride: VERTEX_BYTES as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![
                    1 => Float32x3, 2 => Snorm8x4, 3 => Unorm8x4, 4 => Unorm16x2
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
                layout: Some(&layout),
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
                    compilation_options: Default::default(),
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
        Self {
            choose: device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("choose trees"),
                layout: None,
                module: &choose,
                entry_point: Some("choose"),
                compilation_options: Default::default(),
                cache: None,
            }),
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
            draw_layout,
            // Sharper where bark and twigs are seen at a slant.
            material_sampler: sampler(device, wgpu::AddressMode::Repeat, 2),
            // Pictures always face the camera, so that would be wasted on them:
            // it takes 0.3 ms.
            picture_sampler: sampler(device, wgpu::AddressMode::ClampToEdge, 1),
            forest: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("forest"),
                size: FOREST_BYTES as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            planted: None,
        }
    }

    /// Sends the forest to the GPU if it is a new one.
    pub fn plant(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &wgpu::Buffer,
        forest: Option<&Forest>,
    ) {
        let version = forest.map(|forest| forest.version);
        if version == self.planted.as_ref().map(|planted| planted.version) {
            return;
        }
        let _zone = profiler::zone!("plant trees");
        self.planted = forest
            .filter(|forest| !forest.trees.is_empty())
            .map(|forest| self.make(device, queue, view, forest));
    }

    fn make(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &wgpu::Buffer,
        forest: &Forest,
    ) -> Planted {
        assert!(forest.models.len() <= MAX_MODELS, "too many tree models");
        let meshes = || forest.models.iter().flat_map(|model| &model.meshes);
        let mut empty_draws = Vec::new();
        let (mut first_index, mut base_vertex) = (0u32, 0u32);
        for model in forest.models {
            for mesh in &model.meshes {
                let indices = mesh.indices.len() as u32;
                for number in [indices, 0, first_index, base_vertex, 0] {
                    empty_draws.extend(number.to_le_bytes());
                }
                first_index += indices;
                base_vertex += mesh.vertices.len() as u32;
            }
            // Four corners. The rest is for draw calls without indices, which
            // have one number less.
            for number in [4u32, 0, 0, 0, 0] {
                empty_draws.extend(number.to_le_bytes());
            }
        }
        let filled = |label, contents: &[u8], usage| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage,
            })
        };
        let vertices: Vec<u8> = meshes()
            .flat_map(|mesh| mesh.vertices.iter().flat_map(vertex_bytes))
            .collect();
        let indices: Vec<u8> = meshes()
            .flat_map(|mesh| mesh.indices.iter().flat_map(|index| index.to_le_bytes()))
            .collect();
        let trees: Vec<u8> = forest.trees.iter().flat_map(tree_bytes).collect();
        let trees = filled("trees", &trees, wgpu::BufferUsages::STORAGE);
        let draws = filled(
            "tree draw calls",
            &empty_draws,
            wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::INDIRECT
                | wgpu::BufferUsages::COPY_DST,
        );
        let chosen = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("chosen trees"),
            size: (forest.trees.len() * LEVELS * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::VERTEX,
            mapped_at_creation: false,
        });
        let images: Vec<_> = (forest.materials.images.iter())
            .map(Vec::as_slice)
            .collect();
        let side = forest.materials.side;
        let materials = texture(device, queue, "tree materials", &images, [side; 2], true);
        let pictures = |label, choose: fn(&Pictures) -> &[[u8; 4]], keep_cover| {
            let sides: Vec<_> = (forest.models.iter())
                .flat_map(|model| choose(&model.pictures).as_chunks::<{ WIDTH * HEIGHT }>().0)
                .map(|side| side.as_slice())
                .collect();
            texture(device, queue, label, &sides, [WIDTH, HEIGHT], keep_cover)
        };
        let colors = pictures("tree pictures", |pictures| &pictures.colors, true);
        let normals = pictures("tree picture normals", |pictures| &pictures.normals, false);
        let shared = [
            view.as_entire_binding(),
            self.forest.as_entire_binding(),
            trees.as_entire_binding(),
        ];
        let group = |label, layout: &wgpu::BindGroupLayout, more: &[wgpu::BindingResource]| {
            let entries: Vec<_> = (shared.iter().chain(more).cloned().enumerate())
                .map(|(binding, resource)| wgpu::BindGroupEntry {
                    binding: binding as u32,
                    resource,
                })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout,
                entries: &entries,
            })
        };
        let mut measures = [[0.0; 2]; MAX_MODELS];
        for (measure, model) in measures.iter_mut().zip(forest.models) {
            *measure = [model.height, model.radius];
        }
        Planted {
            version: forest.version,
            count: forest.trees.len() as u32,
            measures,
            lists: Lists::new(forest.trees),
            choose_group: group(
                "choose trees",
                &self.choose.get_bind_group_layout(0),
                &[draws.as_entire_binding(), chosen.as_entire_binding()],
            ),
            draw_group: group(
                "trees",
                &self.draw_layout,
                &[
                    wgpu::BindingResource::Sampler(&self.material_sampler),
                    wgpu::BindingResource::TextureView(&materials),
                    wgpu::BindingResource::TextureView(&colors),
                    wgpu::BindingResource::TextureView(&normals),
                    wgpu::BindingResource::Sampler(&self.picture_sampler),
                ],
            ),
            vertices: filled("tree corners", &vertices, wgpu::BufferUsages::VERTEX),
            indices: filled("tree triangles", &indices, wgpu::BufferUsages::INDEX),
            empty_draws,
            draws,
            chosen,
        }
    }

    /// Call after the ground has been drawn, with the same `view`: its buffer
    /// is used here too. `height` is how many pixels tall the picture is.
    #[expect(
        clippy::too_many_arguments,
        reason = "all of them are different things"
    )]
    pub fn draw(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        queue: &wgpu::Queue,
        target: &Target,
        view: &View,
        height: u32,
        forest: &Forest,
        profiler: &mut Profiler,
    ) {
        let Some(planted) = &self.planted else { return };
        let _zone = profiler::zone!("trees");
        queue.write_buffer(&self.forest, 0, &planted.forest_bytes(view, height));
        queue.write_buffer(&planted.draws, 0, &planted.empty_draws);
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("choose trees"),
            timestamp_writes: profiler.time_compute_pass(Stage::Culling),
        });
        pass.set_pipeline(&self.choose);
        pass.set_bind_group(0, &planted.choose_group, &[]);
        // 64 trees at a time: see `workgroup_size`.
        pass.dispatch_workgroups(planted.count.div_ceil(64), 1, 1);
        drop(pass);

        let leaves = if forest.leaves_are_cards {
            &self.cards
        } else {
            &self.solid
        };
        if forest.depth_first {
            let pipelines = [&leaves.depth, &self.pictures.depth];
            planted.pass(encoder, target, pipelines, false, profiler);
            let pipelines = [&leaves.after_depth, &self.pictures.after_depth];
            planted.pass(encoder, target, pipelines, true, profiler);
        } else {
            let pipelines = [&leaves.alone, &self.pictures.alone];
            planted.pass(encoder, target, pipelines, true, profiler);
        }
    }
}

impl Planted {
    /// Draws all lists. `pipelines` are for meshes and for pictures.
    fn pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &Target,
        [meshes, pictures]: [&wgpu::RenderPipeline; 2],
        has_color: bool,
        profiler: &mut Profiler,
    ) {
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
        pass.set_bind_group(0, &self.draw_group, &[]);
        pass.set_vertex_buffer(1, self.vertices.slice(..));
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        let models = self.empty_draws.len() / DRAW_BYTES / LEVELS;
        // The nearest level first: near trees hide the ones behind them, and
        // hidden pixels cost less.
        for level in 0..LEVELS {
            let is_picture = level == LEVELS - 1;
            pass.set_pipeline(if is_picture { pictures } else { meshes });
            for (model, Lists { first, room }) in self.lists[..models].iter().enumerate() {
                if *room == 0 {
                    continue;
                }
                let start = u64::from(first + room * level as u32) * 4;
                let end = start + u64::from(*room) * 4;
                pass.set_vertex_buffer(0, self.chosen.slice(start..end));
                let call = ((model * LEVELS + level) * DRAW_BYTES) as u64;
                if is_picture {
                    pass.draw_indirect(&self.draws, call);
                } else {
                    pass.draw_indexed_indirect(&self.draws, call);
                }
            }
        }
    }

    /// The contents of `Forest` in tree_data.wgsl.
    fn forest_bytes(&self, view: &View, height: u32) -> [u8; FOREST_BYTES] {
        let mut bytes = [0; FOREST_BYTES];
        let sides = view.sides().map(|[x, y, z]| [x, y, z, 0.0]);
        let sides = sides.iter().flatten().map(|number| number.to_le_bytes());
        let models = (self.measures.iter().zip(&self.lists)).flat_map(|(measure, lists)| {
            let [height, radius] = measure.map(f32::to_le_bytes);
            [
                height,
                radius,
                lists.first.to_le_bytes(),
                lists.room.to_le_bytes(),
            ]
        });
        let sizes = [view.pixels_per_metre(height), NEAR_PIXELS, MIDDLE_PIXELS];
        let all = (sides.chain(models))
            .chain([self.count.to_le_bytes()])
            .chain(sizes.map(f32::to_le_bytes));
        for (place, number) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(all) {
            *place = number;
        }
        bytes
    }
}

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
    bytes
}

fn tree_bytes(tree: &Tree) -> [u8; TREE_BYTES] {
    let mut bytes = [0; TREE_BYTES];
    let numbers = [tree.at[0], tree.ground, tree.at[1]].map(f32::to_le_bytes);
    bytes[..12].copy_from_slice(numbers.as_flattened());
    bytes[12..].copy_from_slice(&[tree.turn, tree.size, tree.tint, tree.model]);
    bytes
}

/// A texture with one or more layers, and smaller versions of each.
fn texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    layers: &[&[[u8; 4]]],
    [width, height]: [usize; 2],
    keep_cover: bool,
) -> wgpu::TextureView {
    let levels = width.ilog2() + 1;
    let size = |level: u32, layers: usize| wgpu::Extent3d {
        width: width as u32 >> level,
        height: height as u32 >> level,
        depth_or_array_layers: layers as u32,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: size(0, layers.len()),
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    for (layer, image) in layers.iter().enumerate() {
        let smaller = mip_levels(image, width, levels, keep_cover);
        for (level, image) in smaller.iter().enumerate() {
            let size = size(level as u32, 1);
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: layer as u32,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                image.as_flattened(),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(size.width * 4),
                    rows_per_image: None,
                },
                size,
            );
        }
    }
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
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
    fn every_tree_has_room_in_every_list_of_its_model() {
        let tree = |model| Tree {
            at: [0.0; 2],
            ground: 0.0,
            turn: 0,
            size: 0,
            tint: 0,
            model,
        };
        let lists = Lists::new(&[2, 0, 2, 2, 3].map(tree));
        let [a, b, c, d, ..] = lists.map(|list| [list.first, list.room]);
        assert_eq!([a, b, c, d], [[0, 1], [3, 0], [3, 3], [12, 1]]);
        // The last one ends where the buffer does.
        let end = |list: &Lists| list.first as usize + list.room as usize * LEVELS;
        assert!(lists.iter().all(|list| end(list) <= 5 * LEVELS));
        assert_eq!(end(&lists[MAX_MODELS - 1]), 5 * LEVELS);
    }

    #[test]
    fn trees_and_corners_are_laid_out_as_the_shaders_expect() {
        let tree = Tree {
            at: [1.0, 3.0],
            ground: 2.0,
            turn: 4,
            size: 5,
            tint: 6,
            model: 7,
        };
        let bytes = tree_bytes(&tree);
        assert_eq!(bytes[..4], 1.0f32.to_le_bytes());
        assert_eq!(bytes[4..8], 2.0f32.to_le_bytes());
        // `look >> 24` is the model.
        assert_eq!(u32::from_le_bytes([4, 5, 6, 7]) >> 24, 7);
        assert_eq!(bytes[12..], [4, 5, 6, 7]);
        let vertex = TreeVertex {
            position: [1.0, 2.0, 3.0],
            normal: [0.0, -1.0, 1.0],
            open_sky: 1.0,
            color: [10, 20, 30],
            material: 3,
            uv: [0.0, REPEATS],
        };
        let bytes = vertex_bytes(&vertex);
        assert_eq!(bytes[8..12], 3.0f32.to_le_bytes());
        assert_eq!(
            bytes[12..],
            [0, 129, 127, 127, 10, 20, 30, 3, 0, 0, 255, 255]
        );
    }
}
