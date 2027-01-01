//! Draws a forest.
//!
//! Every frame the GPU looks at all the trees, leaves out those that aren't in
//! view, and sorts the others into lists by model and level of detail: every
//! twig, a simpler mesh, or a picture. One draw call then draws a whole list.
//! The CPU never knows which trees were drawn, so it has almost nothing to do.

use std::{ops::Range, sync::Arc};

use profiler::{Profiler, Stage};
use wgpu::util::DeviceExt;

use crate::{
    branches::{Branches, NearTrees, PlantedBranches, SHARED_BUFFERS},
    forest::{BLOCK, DRAW_BYTES, FOREST_BYTES, LEVELS, MAX_MODELS},
    forest_data::{Detail, Forest, ForestData, Lists, Part, Seen, Shapes, call_of},
    furthest::{Furthest, Hidden, Turn, for_turns},
    mesh::VERTEX_BYTES,
    resources::{buffers_group, send_image, texture},
    target::{DEPTH_FORMAT, Target},
    view::{EYES, View},
};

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

/// The levels of detail with trunks near the camera: all but pictures. Trees with branches of their
/// own have their trunk only in the second.
const WITH_FEET: Range<usize> = 0..LEVELS - 1;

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
    /// For the lowest part of trunks, where litter and moss go on from the ground. What lies on
    /// the ground has none.
    feet: Option<wgpu::RenderPipeline>,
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
    /// look of the ground needs. `blanket` is that of the blanket of litter: it goes on a little
    /// way up trunks. `are_low` is for things on the ground. Their
    /// corners say how leaves really lie, and they can have large ones: see
    /// [`crate::Materials::barks`].
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        shadows: &wgpu::BindGroupLayout,
        ground: &wgpu::BindGroupLayout,
        blanket: &wgpu::BindGroupLayout,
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
        let with_shadows = [
            Some(&draw_layout),
            Some(blanket),
            Some(shadows),
            Some(ground),
        ];
        let layout = |bind_group_layouts| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("trees"),
                bind_group_layouts,
                immediate_size: 0,
            })
        };
        // While shadows are drawn, they can't be looked at.
        let [color_layout, depth_layout] = [layout(&with_shadows), layout(&with_shadows[..1])];
        let options = || wgpu::PipelineCompilationOptions {
            constants: &constants,
            ..Default::default()
        };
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
                layout: Some(if has_color {
                    &color_layout
                } else {
                    &depth_layout
                }),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
                    compilation_options: options(),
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
                    compilation_options: options(),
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
            feet: (!are_low).then(|| pipeline("foot_vertex", Some("foot_fragment"), true)),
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
            branches.start(queue, data, change, pixels, forest.tufts, forest.high);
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
        planted.draw(pass, number, shapes.levels(), forest.data, pipelines);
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
            if let Some(feet) = self.feet.as_ref().filter(|_| target.has_blanket) {
                let mut pass = start(encoder, target, true, profiler);
                planted.draw(&mut pass, 0, WITH_FEET, data, [feet; 3]);
            }
        } else {
            let mut pass = start(encoder, target, true, profiler);
            self.draw_in(&mut pass, target, forest);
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
    pub fn draw_in(&self, pass: &mut wgpu::RenderPass, target: &Target, forest: &Forest) {
        let Some(planted) = self.ready() else { return };
        let _zone = profiler::zone!("trees");
        let leaves = self.leaves(forest);
        let pipelines = [&leaves.alone, &self.pictures.alone, &self.ground.alone];
        // The nearest things first: they hide others.
        if let Some(branches) = &planted.branches {
            pass.set_bind_group(0, &planted.eyes[0].draw_group, &[]);
            self.branches.draw(pass, branches);
            // Branches have others there.
            pass.set_bind_group(1, target.blanket, &[]);
        }
        planted.draw(pass, 0, Detail::EveryTwig.levels(), forest.data, pipelines);
        if let Some(feet) = self.feet.as_ref().filter(|_| target.has_blanket) {
            planted.draw(pass, 0, WITH_FEET, forest.data, [feet; 3]);
        }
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
        pass.set_bind_group(1, target.blanket, &[]);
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
        self.draw(&mut pass, 0, Detail::EveryTwig.levels(), data, pipelines);
    }

    fn draw(
        &self,
        pass: &mut wgpu::RenderPass,
        eye: usize,
        levels: Range<usize>,
        data: &ForestData,
        [meshes, pictures, ground]: [&wgpu::RenderPipeline; 3],
    ) {
        pass.set_bind_group(0, &self.eyes[eye].draw_group, &[]);
        pass.set_vertex_buffer(1, self.buffers[0].slice(..));
        pass.set_index_buffer(self.buffers[1].slice(..), wgpu::IndexFormat::Uint32);
        let models = data.models();
        // The nearest level first: near trees hide the ones behind them, and
        // hidden pixels cost less.
        for level in levels {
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
