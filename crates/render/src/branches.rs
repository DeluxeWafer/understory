//! Draws near trees whose branches are shared: a tree is a list of places, and at each
//! is one of a few kinds of branches. Every branch chooses its own level of detail.
//!
//! Every frame the GPU goes through all branches of the near trees, and sorts those in
//! view into lists: one for every kind and level. See choose_branches.wgsl. It has
//! already made the list of near trees: see trees.rs. Trees further away are pictures.

use std::ops::Range;

use jobs::Pool;
use wgpu::util::DeviceExt;

use crate::{
    branch_file::{BranchChange, BranchedTree, CARDS, Image},
    forest_data::Images,
    impostor::Cards,
    scene::DEPTH_FORMAT,
    terrain::EYES,
    trees::{DRAW_BYTES, buffers_group},
};

/// At most this many trees near the camera have branches. Any more would only be trunks.
const MOST_TREES: u32 = 1024;
/// Lists for every kind: small cards, and groups with their wood.
const LISTS: u32 = 2;
/// Draw calls for every kind. Must match `STAGES` in branch_data.wgsl.
const STAGES: usize = 3;
/// Rows of four numbers for every card, and for every piece of wood.
const CARD_ROWS: usize = 4;
/// Every group has room for so many corners. Must match branches.wgsl.
const GROUP_CORNERS: u32 = 8;
/// At most this many pictures of groups next to each other on one image.
const ACROSS: usize = 8;
/// Must match branches.wgsl.
const WOOD_SIDES: u32 = 6;
/// Must match `BranchSettings` in branch_data.wgsl.
pub(crate) const SETTINGS_BYTES: usize = 144;
/// Must match `Kind` there.
pub(crate) const KIND_BYTES: usize = 256;

/// Everything about one tree's branches as the GPU wants it.
pub(crate) struct BranchData {
    pub change: BranchChange,
    rows: Vec<u8>,
    indices: Vec<u8>,
    places: Vec<u8>,
    kinds: Vec<u8>,
    directions: Vec<u8>,
    groups: Images,
    branches: Images,
    facing: Images,
    /// The draw calls before any branch has been counted.
    empty_draws: Vec<u8>,
    /// For every kind, which part of the chosen branches are small cards, and groups.
    lists: Vec<[Range<u64>; 2]>,
    whole: Range<u64>,
    /// All settings but `scale`, `least`, `most`, `fade` and `small`, which can change.
    settings: [f32; SETTINGS_BYTES / 4],
}

/// Bytes for every branch in a list.
const ENTRY_BYTES: u64 = 8;

impl BranchData {
    /// For a forest with this many trees.
    pub fn new(tree: &BranchedTree, trees: u32, pool: &Pool) -> Self {
        let most_trees = trees.min(MOST_TREES);
        let kinds = &tree.kinds;
        // Cards of whole branches come last, with an empty row after each.
        let whole = |card: &[f32; 12]| {
            let mut rows = [0.0; 16];
            rows[..12].copy_from_slice(card);
            rows
        };
        let mut cards: Vec<[f32; 16]> = Vec::new();
        let mut wood: Vec<[f32; 8]> = Vec::new();
        let mut empty_draws = Vec::new();
        let mut parts = Vec::new();
        for kind in kinds {
            let mut part = |more: &mut dyn Iterator<Item = [f32; 16]>| {
                let start = cards.len() as u32;
                cards.extend(more);
                start..cards.len() as u32
            };
            let small = part(&mut kind.small.iter().copied());
            let groups = part(&mut kind.groups.iter().copied());
            let whole = part(&mut kind.cards.iter().map(whole));
            let pieces = wood.len() as u32..(wood.len() + kind.wood.len()) as u32;
            wood.extend(&kind.wood);
            parts.push([small, groups, whole, pieces]);
        }
        // Two triangles for every card, and then two for every side of the wood.
        const QUAD: [u32; 6] = [0, 1, 2, 1, 3, 2];
        let quads = (0..cards.len() as u32).flat_map(|card| QUAD.map(|corner| card * 4 + corner));
        let tubes = (0..wood.len() as u32).flat_map(|piece| {
            (0..WOOD_SIDES).flat_map(move |side| {
                let next = (side + 1) % WOOD_SIDES;
                let [a, b] = [side, next].map(|side| piece * WOOD_SIDES * 2 + side);
                [a, b, a + WOOD_SIDES, b, b + WOOD_SIDES, a + WOOD_SIDES]
            })
        });
        // Groups have triangles of their own. The pictures of models have empty corners,
        // and it takes time to find out that there is nothing in a pixel.
        let trimmed: Vec<u32> = (1..GROUP_CORNERS - 1).flat_map(|i| [0, i, i + 1]).collect();
        let group = if tree.model.is_some() {
            &trimmed[..]
        } else {
            &QUAD
        };
        let groups = (0..cards.len() as u32).flat_map(|card| {
            group
                .iter()
                .map(move |corner| card * GROUP_CORNERS + corner)
        });
        let indices: Vec<u32> = quads.chain(tubes).chain(groups).collect();
        let mut draw = |indices: Range<u32>| {
            for number in [indices.end - indices.start, 0, indices.start, 0, 0] {
                empty_draws.extend(number.to_le_bytes());
            }
        };
        let wood_start = cards.len() as u32 * 6;
        let group_start = wood_start + wood.len() as u32 * WOOD_SIDES * 6;
        for [small, groups, _, pieces] in &parts {
            draw(small.start * 6..small.end * 6);
            let long = group.len() as u32;
            draw(group_start + groups.start * long..group_start + groups.end * long);
            let index = |piece| wood_start + piece * WOOD_SIDES * 6;
            draw(index(pieces.start)..index(pieces.end));
        }
        // The shader finds the cards of each kind on its own.
        draw(0..CARDS as u32 * 6);

        let mut first = 0;
        let mut kind_bytes = Vec::new();
        let mut lists = Vec::new();
        for (number, (kind, [_, _, whole, _])) in kinds.iter().zip(&parts).enumerate() {
            let same = tree.places.iter().filter(|place| place.kind == number);
            // All of them may need the same level.
            let room = same.count() as u32 * most_trees;
            let list = |start: u32| bytes_of(start..start + room);
            lists.push([list(first), list(first + room)]);
            let numbers = [
                first,
                first + room,
                whole.start * 4,
                kind.cards.len() as u32,
            ];
            let floats = (kind.tip.iter().copied())
                .chain(kind.ball())
                .map(f32::to_bits);
            let lacks = kind.lacks.iter().copied().map(f32::to_bits);
            let all = floats.chain(numbers).chain(lacks);
            let all = all.chain(std::iter::repeat(0)).take(KIND_BYTES / 4);
            kind_bytes.extend(all.flat_map(u32::to_le_bytes));
            first += room * LISTS;
        }
        let places = tree.places.iter().flat_map(|place| {
            let floats = [place.at, place.along, place.side];
            let floats = floats.into_iter().flatten().map(f32::to_bits);
            floats
                .chain([place.kind as u32, 0, 0, 0])
                .collect::<Vec<_>>()
        });
        let looks = &tree.looks;
        let [red, green, blue] = looks.wood;
        let across = across(tree.groups.len());
        // Shaders read whole numbers from the same bytes.
        let whole_number = f32::from_bits;
        let mut settings = [0.0; SETTINGS_BYTES / 4];
        settings[4..12].copy_from_slice(&[
            looks.groups[0],
            looks.groups[1],
            looks.branches[0],
            looks.branches[1],
            red,
            green,
            blue,
            looks.uneven,
        ]);
        settings[14..20].copy_from_slice(&[
            whole_number(tree.places.len() as u32),
            whole_number(most_trees),
            whole_number((cards.len() * CARD_ROWS) as u32),
            whole_number(kinds.len() as u32),
            whole_number(first),
            whole_number(across as u32),
        ]);
        settings[32] = whole_number(u32::from(tree.model.is_some()));
        for (number, reach) in settings[20..].iter_mut().zip(looks.reach.as_flattened()) {
            *number = *reach;
        }
        let floats = |numbers: &[f32]| numbers.iter().copied().flat_map(f32::to_le_bytes).collect();
        let mut rows: Vec<u8> = floats(cards.as_flattened());
        rows.extend(floats(wood.as_flattened()));
        let directions: Vec<_> = (tree.directions.iter())
            .flat_map(|[x, y, z]| [*x, *y, *z, 0.0])
            .collect();
        Self {
            change: tree.change,
            rows,
            indices: indices.into_iter().flat_map(u32::to_le_bytes).collect(),
            places: places.flat_map(u32::to_le_bytes).collect(),
            kinds: kind_bytes,
            directions: floats(&directions),
            groups: images(
                &sheets(&tree.groups, tree.group_side, across),
                tree.group_side * across,
                across,
                true,
                pool,
            ),
            branches: images(&tree.branches, tree.branch_side, 1, true, pool),
            facing: images(&tree.facing, tree.branch_side / 2, 1, false, pool),
            empty_draws,
            lists,
            whole: bytes_of(first..first + tree.places.len() as u32 * most_trees),
            settings,
        }
    }

    pub fn buffers(&self) -> [&[u8]; 4] {
        [&self.rows, &self.indices, &self.places, &self.kinds]
    }

    /// Of groups and of whole branches, and which way those face.
    pub fn images(&self) -> [&Images; 3] {
        [&self.groups, &self.branches, &self.facing]
    }

    fn settings(&self, change: BranchChange, pixels_per_metre: f32) -> [u8; SETTINGS_BYTES] {
        let mut settings = self.settings;
        let [least, most] = change.groups;
        settings[0] = pixels_per_metre * pixels_per_metre / change.pixels.max(1.0);
        settings[1..4].copy_from_slice(&[least, most.max(least), change.fade.max(1e-3)]);
        settings[12..14].copy_from_slice(&change.small);
        let mut bytes = [0; SETTINGS_BYTES];
        for (place, number) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(settings) {
            *place = number.to_le_bytes();
        }
        bytes
    }
}

fn bytes_of(branches: Range<u32>) -> Range<u64> {
    u64::from(branches.start) * ENTRY_BYTES..u64::from(branches.end) * ENTRY_BYTES
}

impl crate::branch_file::Kind {
    /// The middle and radius of a ball around all of it.
    fn ball(&self) -> [f32; 4] {
        let mut low = [0.0f32; 3];
        let mut high = [0.0f32; 3];
        for card in &self.groups {
            for [x, y] in [[0.0, 0.0], [0.0, 1.0], [1.0, 0.0], [1.0, 1.0]] {
                for axis in 0..3 {
                    let place = card[axis] + card[4 + axis] * x + card[8 + axis] * y;
                    low[axis] = low[axis].min(place);
                    high[axis] = high[axis].max(place);
                }
            }
        }
        let middle = [0, 1, 2].map(|axis| (low[axis] + high[axis]) / 2.0);
        let half = [0, 1, 2].map(|axis| (high[axis] - low[axis]) / 2.0);
        let radius = half.iter().map(|part| part * part).sum::<f32>().sqrt();
        [middle[0], middle[1], middle[2], radius]
    }
}

/// How many of so many pictures go next to each other: 1, 2, 4 or 8.
fn across(pictures: usize) -> usize {
    let mut across = 1;
    while across < ACROSS && across * across < pictures {
        across *= 2;
    }
    across
}

/// Many small pictures on each image: a GPU may only have 256 layers.
fn sheets(pictures: &[Image], side: usize, across: usize) -> Vec<Image> {
    let wide = side * across;
    (pictures.chunks(across * across))
        .map(|pictures| {
            let mut sheet = vec![[0; 4]; wide * wide];
            for (number, picture) in pictures.iter().enumerate() {
                let corner = [number % across, number / across].map(|at| at * side);
                for (y, row) in picture.chunks(side).enumerate() {
                    let start = (corner[1] + y) * wide + corner[0];
                    sheet[start..start + side].copy_from_slice(row);
                }
            }
            sheet
        })
        .collect()
}

/// `parts` pictures are next to each other along each side.
fn images(images: &[Image], side: usize, parts: usize, cut_out: bool, pool: &Pool) -> Images {
    let slices: Vec<_> = images.iter().map(Vec::as_slice).collect();
    // As long as a picture can be halved, and is a block of 4 pixels or about one.
    let part = side / parts;
    let levels = (part.trailing_zeros() + 1).min(part.ilog2());
    let cards = Some(Cards::Large);
    Images::new(&slices, [side; 2], levels, cut_out, cards, pool)
}

/// What the lists of near trees are made of.
pub(crate) struct NearTrees<'a> {
    /// For the camera, and for every map of shadows.
    pub views: &'a [wgpu::Buffer; EYES],
    pub forests: &'a [wgpu::Buffer; EYES],
    pub trees: &'a wgpu::Buffer,
    pub draws: &'a wgpu::Buffer,
    pub chosen: &'a wgpu::Buffer,
}

/// The branches of a tree on the GPU.
pub(crate) struct PlantedBranches {
    /// In the order of `BranchData::buffers`.
    buffers: [wgpu::Buffer; 4],
    /// For the camera, and for shadows.
    settings: [wgpu::Buffer; 2],
    draws: wgpu::Buffer,
    /// What `draws` are before branches are counted.
    empty_draws: wgpu::Buffer,
    chosen: wgpu::Buffer,
    dispatch: wgpu::Buffer,
    count_group: wgpu::BindGroup,
    choose_groups: [wgpu::BindGroup; EYES],
    draw_groups: [wgpu::BindGroup; 2],
    lists: Vec<[Range<u64>; 2]>,
    whole: Range<u64>,
}

impl PlantedBranches {
    pub fn buffers(&self) -> impl Iterator<Item = wgpu::Buffer> {
        self.buffers.iter().cloned()
    }

    /// Call every frame before `choose`.
    pub fn start(
        &self,
        queue: &wgpu::Queue,
        data: &BranchData,
        change: BranchChange,
        pixels_per_metre: f32,
    ) {
        // Shadows only come from whole branches: they are never groups of twigs.
        let whole = BranchChange {
            groups: [0.0; 2],
            ..change
        };
        for (buffer, change) in self.settings.iter().zip([change, whole]) {
            queue.write_buffer(buffer, 0, &data.settings(change, pixels_per_metre));
        }
    }

    /// Forgets which branches were chosen for another eye.
    pub fn reset(&self, encoder: &mut wgpu::CommandEncoder) {
        let bytes = self.empty_draws.size();
        encoder.copy_buffer_to_buffer(&self.empty_draws, 0, &self.draws, 0, bytes);
    }

    fn draw_whole(&self, pass: &mut wgpu::RenderPass, pipeline: &wgpu::RenderPipeline) {
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, self.chosen.slice(self.whole.clone()));
        let call = self.lists.len() * STAGES * DRAW_BYTES;
        pass.draw_indexed_indirect(&self.draws, call as u64);
    }
}

pub(crate) struct Branches {
    count: wgpu::ComputePipeline,
    choose: wgpu::ComputePipeline,
    /// Small cards, groups, wood and whole branches.
    draw: [wgpu::RenderPipeline; 4],
    /// Whole branches for shadows.
    depth: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

impl Branches {
    /// `trees` is the layout of what drawing trees needs.
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        trees: &wgpu::BindGroupLayout,
        shadows: &wgpu::BindGroupLayout,
    ) -> Self {
        let module = |label, code: &'static str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            })
        };
        let choose = module(
            "choose branches",
            concat!(
                include_str!("shared.wgsl"),
                include_str!("tree_data.wgsl"),
                include_str!("branch_data.wgsl"),
                include_str!("choose_branches.wgsl")
            ),
        );
        let shader = module(
            "branches",
            concat!(
                include_str!("shared.wgsl"),
                include_str!("shadows.wgsl"),
                include_str!("tree_data.wgsl"),
                include_str!("trees.wgsl"),
                include_str!("branch_data.wgsl"),
                include_str!("branches.wgsl")
            ),
        );
        let compute = |name| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                layout: None,
                module: &choose,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let layout = layout(device);
        let all = [Some(trees), Some(&layout), Some(shadows)];
        let targets = [Some(format.into())];
        let pipeline = |vertex, fragment, has_color: bool| {
            let used = if has_color { &all } else { &all[..2] };
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("branches"),
                bind_group_layouts: used,
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fragment),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vertex),
                    compilation_options: Default::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: ENTRY_BYTES,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![0 => Uint32x2],
                    })],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    // Nearer things have the larger depth: see `NEAR`.
                    depth_compare: Some(wgpu::CompareFunction::Greater),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: if has_color { &targets } else { &[] },
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            count: compute("count_trees"),
            choose: compute("choose_branches"),
            draw: [
                pipeline("small_vertex", "small_fragment", true),
                pipeline("group_vertex", "group_fragment", true),
                pipeline("wood_vertex", "wood_fragment", true),
                pipeline("whole_vertex", "whole_fragment", true),
            ],
            depth: pipeline("whole_vertex", "whole_depth", false),
            layout,
        }
    }

    /// Makes room for branches. `pictures` are in the order of `BranchData::images`.
    pub fn plant(
        &self,
        device: &wgpu::Device,
        data: &BranchData,
        near: NearTrees,
        pictures: &[wgpu::TextureView],
    ) -> PlantedBranches {
        let buffer = |label, bytes: u64, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: bytes,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let storage = wgpu::BufferUsages::STORAGE;
        let indirect = storage | wgpu::BufferUsages::INDIRECT;
        let sizes = data.buffers().map(|contents| contents.len() as u64);
        let rows = buffer("branch cards", sizes[0], storage);
        let indices = buffer("branch triangles", sizes[1], wgpu::BufferUsages::INDEX);
        let places = buffer("branch places", sizes[2], storage);
        let kinds = buffer("branch kinds", sizes[3], storage);
        let settings: [_; 2] = std::array::from_fn(|_| {
            buffer(
                "branch settings",
                SETTINGS_BYTES as u64,
                wgpu::BufferUsages::UNIFORM,
            )
        });
        let empty_draws = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("no branches"),
            contents: &data.empty_draws,
            usage: wgpu::BufferUsages::COPY_SRC,
        });
        let draws = buffer("branch draw calls", data.empty_draws.len() as u64, indirect);
        let chosen = buffer(
            "chosen branches",
            data.whole.end,
            storage | wgpu::BufferUsages::VERTEX,
        );
        let dispatch = buffer("near trees with branches", 12, indirect);
        let directions = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("directions"),
            contents: &data.directions,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let draw_groups = settings.each_ref().map(|settings| {
            let buffers = [settings, &rows, &places, &kinds].map(wgpu::Buffer::as_entire_binding);
            let pictures = pictures.iter().map(wgpu::BindingResource::TextureView);
            let entries: Vec<_> = (buffers.into_iter().chain(pictures).enumerate())
                .map(|(binding, resource)| wgpu::BindGroupEntry {
                    binding: binding as u32,
                    resource,
                })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("branches"),
                layout: &self.layout,
                entries: &entries,
            })
        });
        PlantedBranches {
            count_group: buffers_group(
                device,
                &self.count,
                &[(4, near.draws), (5, &settings[0]), (10, &dispatch)],
            ),
            choose_groups: std::array::from_fn(|eye| {
                buffers_group(
                    device,
                    &self.choose,
                    &[
                        (0, &near.views[eye]),
                        (1, &near.forests[eye]),
                        (2, near.trees),
                        (3, near.chosen),
                        (5, &settings[eye.min(1)]),
                        (6, &places),
                        (7, &kinds),
                        (8, &draws),
                        (9, &chosen),
                        (11, &directions),
                    ],
                )
            }),
            draw_groups,
            buffers: [rows, indices, places, kinds],
            settings,
            draws,
            empty_draws,
            chosen,
            dispatch,
            lists: data.lists.clone(),
            whole: data.whole.clone(),
        }
    }

    /// Call after the near trees have been chosen for the same eye in the same pass.
    pub fn choose(&self, pass: &mut wgpu::ComputePass, planted: &PlantedBranches, eye: usize) {
        pass.set_pipeline(&self.count);
        pass.set_bind_group(0, &planted.count_group, &[]);
        pass.dispatch_workgroups(1, 1, 1);
        pass.set_pipeline(&self.choose);
        pass.set_bind_group(0, &planted.choose_groups[eye], &[]);
        pass.dispatch_workgroups_indirect(&planted.dispatch, 0);
    }

    /// Call with what drawing trees needs in bind group 0.
    pub fn draw(&self, pass: &mut wgpu::RenderPass, planted: &PlantedBranches) {
        pass.set_bind_group(1, &planted.draw_groups[0], &[]);
        pass.set_index_buffer(planted.buffers[1].slice(..), wgpu::IndexFormat::Uint32);
        // The nearest level first, because it hides the others.
        for (stage, pipeline) in self.draw[..STAGES].iter().enumerate() {
            pass.set_pipeline(pipeline);
            for (kind, lists) in planted.lists.iter().enumerate() {
                // Wood is drawn for the same branches as groups.
                let list = &lists[stage.min(1)];
                if !list.is_empty() {
                    pass.set_vertex_buffer(0, planted.chosen.slice(list.clone()));
                    let call = (kind * STAGES + stage) * DRAW_BYTES;
                    pass.draw_indexed_indirect(&planted.draws, call as u64);
                }
            }
        }
        planted.draw_whole(pass, &self.draw[STAGES]);
    }

    /// Draws only depths, for shadows. Call with what drawing trees needs in bind group 0.
    pub fn draw_depths(&self, pass: &mut wgpu::RenderPass, planted: &PlantedBranches) {
        pass.set_bind_group(1, &planted.draw_groups[1], &[]);
        pass.set_index_buffer(planted.buffers[1].slice(..), wgpu::IndexFormat::Uint32);
        planted.draw_whole(pass, &self.depth);
    }
}
/// What the shaders in branches.wgsl can read, in the order of their bindings.
fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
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
    let storage = buffer(wgpu::BufferBindingType::Storage { read_only: true });
    let uniform = buffer(wgpu::BufferBindingType::Uniform);
    let types = [uniform, storage, storage, storage, images, images, images];
    let entries: Vec<_> = (types.into_iter().enumerate())
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding: binding as u32,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("branches"),
        entries: &entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::branch_file::{DIRECTIONS, tests::file};

    fn data(trees: u32) -> BranchData {
        let tree = BranchedTree::read(&file()).unwrap();
        BranchData::new(&tree, trees, jobs::background())
    }

    fn whole_numbers(bytes: &[u8]) -> Vec<u32> {
        let words = bytes.as_chunks().0;
        words.iter().copied().map(u32::from_le_bytes).collect()
    }

    #[test]
    fn draw_calls_cover_their_own_cards() {
        let data = data(5);
        let draws = whole_numbers(&data.empty_draws);
        let draws: Vec<_> = draws
            .chunks(5)
            .map(|draw| [draw[0], draw[1], draw[2]])
            .collect();
        // One small card, two groups, three cards for the whole branch, and one piece
        // of wood after all cards.
        // Groups have triangles of their own after those.
        let wood = [WOOD_SIDES * 6, 0, 6 * 6];
        let after = 36 + WOOD_SIDES * 6;
        assert_eq!(draws, [[6, 0, 0], [12, 0, after + 6], wood, [18, 0, 0]]);
        let indices = whole_numbers(&data.indices);
        let groups = &indices[after as usize..];
        assert_eq!(groups.len(), 36);
        // Rows of a card begin at a corner's number without its last two bits, and
        // those of a group without three.
        assert_eq!(indices[6..12], [4, 5, 6, 5, 7, 6]);
        assert_eq!(groups[6..12], [8, 9, 10, 9, 11, 10]);
        let last = indices[36..after as usize].iter().max();
        assert_eq!(last, Some(&(WOOD_SIDES * 2 - 1)));
        assert_eq!(data.rows.len(), (6 * CARD_ROWS + 2) * 16);
    }

    #[test]
    fn groups_of_models_have_no_empty_corners() {
        let mut tree = BranchedTree::read(&file()).unwrap();
        tree.model = Some(crate::TreeMesh::default());
        let data = BranchData::new(&tree, 1, jobs::background());
        let draws = whole_numbers(&data.empty_draws);
        // The second draw call: two groups of six triangles, after the first card's.
        let [count, first] = [draws[5], draws[7]];
        assert_eq!(count, 2 * 18);
        let indices = whole_numbers(&data.indices);
        let own = &indices[first as usize..][..18];
        assert!(own.iter().all(|corner| corner / GROUP_CORNERS == 1));
    }

    #[test]
    fn every_branch_has_room_in_every_list() {
        // Two branches on each tree.
        let data = data(5);
        let room = 5 * 2 * ENTRY_BYTES;
        assert_eq!(data.lists, [[0..room, room..room * 2]]);
        assert_eq!(data.whole, room * 2..room * 3);
        let many = super::tests::data(100_000);
        assert_eq!(many.whole.end, u64::from(MOST_TREES) * 2 * 3 * ENTRY_BYTES);
        assert_eq!(many.kinds.len(), KIND_BYTES);
        assert_eq!(many.places.len(), 2 * 64);
        assert_eq!(many.directions.len(), DIRECTIONS * 16);
    }

    #[test]
    fn fewer_pixels_that_may_appear_make_branches_change_further_away() {
        let data = data(1);
        let scale = |pixels| {
            let change = BranchChange {
                pixels,
                ..data.change
            };
            let bytes = data.settings(change, 1000.0);
            f32::from_le_bytes(bytes.as_chunks().0[0])
        };
        assert_eq!(scale(500.0), 2000.0);
        // The distance is the root of this.
        assert_eq!(scale(125.0), 8000.0);
    }

    #[test]
    fn few_pictures_take_little_room() {
        assert_eq!([1, 3, 4, 5, 64, 100].map(across), [1, 2, 2, 4, 8, 8]);
        let pictures: Vec<Image> = (0..3).map(|number| vec![[number; 4]; 4]).collect();
        let sheets = sheets(&pictures, 2, 2);
        assert_eq!(sheets.len(), 1);
        assert_eq!([0, 2, 8, 10].map(|at| sheets[0][at][0]), [0, 1, 2, 0]);
    }

    #[test]
    fn a_ball_holds_the_whole_branch() {
        let mut kind = crate::branch_file::Kind::default();
        let mut card = [0.0; 16];
        card[4] = 2.0;
        card[10] = -1.0;
        kind.groups.push(card);
        assert_eq!(kind.ball(), [1.0, 0.0, -0.5, 1.25f32.sqrt()]);
    }
}
