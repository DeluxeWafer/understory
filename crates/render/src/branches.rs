//! Draws near trees whose branches are shared: a tree is a list of places, and at each
//! is one of a few kinds of branches. Every branch chooses its own level of detail.
//!
//! Every frame the GPU goes through all branches of the near trees, and sorts those in
//! view into lists: one for every kind and level. See choose_branches.wgsl. It has
//! already made the lists of near trees: see trees.rs. Trees further away are pictures.
//!
//! Branches are made of a few kinds of twigs in the same way. Only close up those are drawn
//! one by one. Further away, the branch has a picture of each.

use std::ops::Range;

use jobs::Pool;
use wgpu::util::DeviceExt;

use crate::{
    branch_file::{BranchChange, BranchedTrees, CARDS, Image, Kind, MOST_SHARING},
    forest_data::Images,
    impostor::Cards,
    outline,
    scene::DEPTH_FORMAT,
    smooth::MOTION_FORMAT,
    terrain::EYES,
    trees::{DRAW_BYTES, buffers_group},
};

/// At most this many trees of a model near the camera have branches. Any more would only be
/// trunks.
const MOST_TREES: u32 = 1024;
/// At most this many twigs of each kind are drawn in detail at once.
const MOST_TWIGS: u32 = 4096;
/// Lists for every kind: small cards, groups with the wood of their twigs, sprays, and
/// the wood of the branch itself.
const LISTS: usize = 4;
/// Draw calls for every kind. Must match `STAGES` in branch_data.wgsl.
const STAGES: usize = 5;
/// The list that each of them draws.
const LIST_OF: [usize; STAGES] = [0, 1, 1, 2, 3];
/// Rows of four numbers for every card, and for every piece of wood.
const CARD_ROWS: usize = 4;
/// Every group has room for so many corners. Must match branches.wgsl.
pub(crate) const GROUP_CORNERS: u32 = 8;
/// At most this many pictures of groups next to each other on one image.
const ACROSS: usize = 8;
/// Must match branches.wgsl.
const WOOD_SIDES: u32 = 6;
/// Must match `BranchSettings` in branch_data.wgsl.
pub(crate) const SETTINGS_BYTES: usize = 176 + MOST_SHARING * 16;
/// Must match `Kind` there.
pub(crate) const KIND_BYTES: usize = 272;

/// Everything about the branches of some trees as the GPU wants it.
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
    sprays: Images,
    /// The draw calls before any branch has been counted.
    empty_draws: Vec<u8>,
    /// For every kind, and then every twig, which part of the chosen branches each list is.
    lists: Vec<[Range<u64>; LISTS]>,
    whole: Range<u64>,
    has_sprays: bool,
    /// All settings but those in `BranchChange`.
    settings: [f32; SETTINGS_BYTES / 4],
}

/// Bytes for every branch in a list.
const ENTRY_BYTES: u64 = 8;

impl BranchData {
    /// For a forest with so many trees of every model. `small_first` is the first picture of
    /// small cards among its materials.
    pub fn new(shared: &BranchedTrees, trees: &[u32], small_first: usize, pool: &Pool) -> Self {
        // A twig is a kind too, but no tree has it in one of its places.
        let twigs = shared.twigs.iter().map(|twig| Kind {
            small: twig.small.clone(),
            groups: twig.groups.clone(),
            wood: twig.wood.clone(),
            ..Kind::default()
        });
        let kinds: Vec<Kind> = shared.kinds.iter().cloned().chain(twigs).collect();
        let first_twig = shared.kinds.len();
        let kinds = &kinds;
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
        for (number, kind) in kinds.iter().enumerate() {
            let mut part = |more: &mut dyn Iterator<Item = [f32; 16]>| {
                let start = cards.len() as u32;
                cards.extend(more);
                start..cards.len() as u32
            };
            let small = part(&mut kind.small.iter().copied());
            let groups = part(&mut kind.groups.iter().copied());
            let sprays = part(&mut kind.sprays.iter().copied());
            let whole = part(&mut kind.cards.iter().map(whole));
            let start = wood.len() as u32;
            wood.extend(&kind.wood);
            let all = start..wood.len() as u32;
            let [limb, twigs] = if number < first_twig {
                [all.clone(), all.end..all.end]
            } else {
                [all.start..all.start, all]
            };
            parts.push(Parts {
                small,
                groups,
                sprays,
                whole,
                limb,
                twigs,
            });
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
        let mut indices: Vec<u32> = quads.chain(tubes).collect();
        // Groups have triangles of their own, around what is in their picture: it takes
        // time to find out that there is nothing in a pixel.
        let mut outlines = vec![Vec::new(); shared.groups.len() + shared.sprays.len()];
        let pictures = (shared
            .groups
            .iter()
            .map(|picture| (picture, shared.group_side)))
        .chain(
            shared
                .sprays
                .iter()
                .map(|picture| (picture, shared.spray_side)),
        )
        .zip(&mut outlines);
        pool.for_each_chunk(&mut pictures.collect::<Vec<_>>(), 16, |_, part| {
            for ((picture, side), outline) in part {
                **outline = outline::around(picture, *side);
            }
        });
        let mut trimmed = |list: &Range<u32>, first: usize| {
            let start = indices.len() as u32;
            for card in list.clone() {
                let picture = first + cards[card as usize][3] as usize;
                let corners = outline::triangles(outlines[picture].len() as u32);
                indices.extend(corners.map(|corner| card * GROUP_CORNERS + corner));
            }
            start..indices.len() as u32
        };
        let groups: Vec<_> = (parts.iter())
            .map(|part| {
                [
                    trimmed(&part.groups, 0),
                    trimmed(&part.sprays, shared.groups.len()),
                ]
            })
            .collect();
        let mut draw = |indices: Range<u32>| {
            for number in [indices.end - indices.start, 0, indices.start, 0, 0] {
                empty_draws.extend(number.to_le_bytes());
            }
        };
        let wood_start = cards.len() as u32 * 6;
        for (part, [groups, sprays]) in parts.iter().zip(groups) {
            let index = |piece| wood_start + piece * WOOD_SIDES * 6;
            draw(part.small.start * 6..part.small.end * 6);
            draw(groups);
            draw(index(part.twigs.start)..index(part.twigs.end));
            draw(sprays);
            draw(index(part.limb.start)..index(part.limb.end));
        }
        // The shader finds the cards of each kind on its own.
        draw(0..CARDS as u32 * 6);

        let near = |count: &u32| (*count).min(MOST_TREES);
        // How many branches there may be of each kind.
        let mut rooms = vec![0; first_twig];
        for (tree, count) in shared.trees.iter().zip(trees) {
            for place in &tree.places {
                rooms[place.kind] += near(count);
            }
        }
        let mut first = 0;
        let mut twig_first = 0;
        let mut kind_bytes = Vec::new();
        let mut lists = Vec::new();
        for (number, (kind, part)) in kinds.iter().zip(&parts).enumerate() {
            // All of them may need the same level.
            let room = if number < first_twig {
                rooms[number]
            } else {
                MOST_TWIGS
            };
            lists.push(std::array::from_fn(|list| {
                let start = first + list as u32 * room;
                bytes_of(start..start + room)
            }));
            let cards = [part.whole.start * CARD_ROWS as u32, kind.cards.len() as u32];
            let twigs = [twig_first, kind.twigs.len() as u32, 0, 0];
            twig_first += kind.twigs.len() as u32;
            let floats = (kind.tip.iter().copied())
                .chain(kind.ball())
                .map(f32::to_bits);
            let lacks = kind.lacks.iter().copied().map(f32::to_bits);
            let all = (floats.chain([first, room]).chain(cards).chain(twigs)).chain(lacks);
            let all = all.chain(std::iter::repeat(0)).take(KIND_BYTES / 4);
            kind_bytes.extend(all.flat_map(u32::to_le_bytes));
            first += room * LISTS as u32;
        }
        let places = shared.trees.iter().flat_map(|tree| &tree.places);
        let places = places.flat_map(|place| {
            let floats = [place.at, place.along, place.side];
            let floats = floats.into_iter().flatten().map(f32::to_bits);
            let [inner, outer] = place.brown.map(f32::to_bits);
            floats
                .chain([place.kind as u32, inner, outer, 0])
                .collect::<Vec<_>>()
        });
        let looks = &shared.looks;
        let [red, green, blue] = looks.wood;
        let across = across(shared.groups.len());
        // Shaders read whole numbers from the same bytes.
        let whole_number = f32::from_bits;
        let mut settings = [0.0; SETTINGS_BYTES / 4];
        let is_model = shared.trees.iter().any(|tree| tree.model.is_some());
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
            whole_number(shared.trees.len() as u32),
            whole_number(MOST_TREES),
            whole_number((cards.len() * CARD_ROWS) as u32),
            whole_number(kinds.len() as u32),
            whole_number(first),
            whole_number(across as u32),
        ]);
        settings[32] = whole_number(u32::from(is_model));
        let outline_row = cards.len() * CARD_ROWS + wood.len() * 2;
        settings[33] = whole_number(outline_row as u32);
        settings[34] = whole_number(small_first as u32);
        settings[35] = whole_number(shared.groups.len() as u32);
        let twig_row = outline_row + outlines.len() * GROUP_CORNERS as usize / 2;
        settings[38] = whole_number(twig_row as u32);
        settings[39] = whole_number(first_twig as u32);
        settings[40..43].copy_from_slice(&looks.withered);
        let mut whole_branches = 0;
        let mut first_place = 0;
        let models = settings[44..].as_chunks_mut::<4>().0;
        for ((tree, count), model) in shared.trees.iter().zip(trees).zip(models) {
            let places = tree.places.len() as u32;
            model[..2].copy_from_slice(&[first_place, places].map(whole_number));
            first_place += places;
            whole_branches += places * near(count);
        }
        for (number, reach) in settings[20..].iter_mut().zip(looks.reach.as_flattened()) {
            *number = *reach;
        }
        let floats = |numbers: &[f32]| numbers.iter().copied().flat_map(f32::to_le_bytes).collect();
        let mut rows: Vec<u8> = floats(cards.as_flattened());
        rows.extend(floats(wood.as_flattened()));
        for outline in &outlines {
            let corners = (0..GROUP_CORNERS as usize).map(|at| outline[at.min(outline.len() - 1)]);
            rows.extend(floats(corners.collect::<Vec<_>>().as_flattened()));
        }
        for place in kinds.iter().flat_map(|kind| &kind.twigs) {
            let number = [place.twig as f32, 0.0, 0.0, 0.0];
            rows.extend(floats(
                [place.at, place.along, place.side, number].as_flattened(),
            ));
        }
        let directions: Vec<_> = (shared.directions.iter())
            .flat_map(|[x, y, z]| [*x, *y, *z, 0.0])
            .collect();
        Self {
            change: shared.change,
            rows,
            indices: indices.into_iter().flat_map(u32::to_le_bytes).collect(),
            places: places.flat_map(u32::to_le_bytes).collect(),
            kinds: kind_bytes,
            directions: floats(&directions),
            groups: images(
                &sheets(&shared.groups, shared.group_side, across),
                shared.group_side * across,
                across,
                true,
                pool,
            ),
            branches: images(&shared.branches, shared.branch_side, 1, true, pool),
            facing: images(&shared.facing, shared.branch_side / 2, 1, false, pool),
            // The GPU always wants at least one.
            sprays: if shared.sprays.is_empty() {
                images(&[vec![[0; 4]; 64]], 8, 1, true, pool)
            } else {
                images(&shared.sprays, shared.spray_side, 1, true, pool)
            },
            empty_draws,
            lists,
            whole: bytes_of(first..first + whole_branches),
            has_sprays: !shared.sprays.is_empty(),
            settings,
        }
    }

    pub fn buffers(&self) -> [&[u8]; 4] {
        [&self.rows, &self.indices, &self.places, &self.kinds]
    }

    /// Of groups and of whole branches, which way those face, and of sprays.
    pub fn images(&self) -> [&Images; 4] {
        [&self.groups, &self.branches, &self.facing, &self.sprays]
    }

    /// Whether draw calls have any triangles, for every stage of every kind.
    fn has_any(&self) -> Vec<[bool; STAGES]> {
        let kinds = self
            .empty_draws
            .as_chunks::<{ STAGES * DRAW_BYTES }>()
            .0
            .iter();
        let has_any = |kind: &[u8], stage: usize| {
            let count = &kind[stage * DRAW_BYTES..][..4];
            count.iter().any(|byte| *byte > 0)
        };
        kinds
            .map(|kind| std::array::from_fn(|stage| has_any(kind, stage)))
            .collect()
    }

    fn settings(&self, change: BranchChange, pixels_per_metre: f32) -> [u8; SETTINGS_BYTES] {
        let mut settings = self.settings;
        let [least, most] = change.groups;
        settings[0] = pixels_per_metre * pixels_per_metre / change.pixels.max(1.0);
        settings[1..4].copy_from_slice(&[least, most.max(least), change.fade.max(1e-3)]);
        settings[12..14].copy_from_slice(&change.small);
        // Without sprays, groups stay.
        let sprays = if self.has_sprays {
            change.sprays
        } else {
            [1e9, 2e9]
        };
        settings[36..38].copy_from_slice(&sprays);
        let mut bytes = [0; SETTINGS_BYTES];
        for (place, number) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(settings) {
            *place = number.to_le_bytes();
        }
        bytes
    }
}

/// Where the cards and the wood of one kind of branch are.
struct Parts {
    small: Range<u32>,
    groups: Range<u32>,
    sprays: Range<u32>,
    whole: Range<u32>,
    limb: Range<u32>,
    twigs: Range<u32>,
}

fn bytes_of(branches: Range<u32>) -> Range<u64> {
    u64::from(branches.start) * ENTRY_BYTES..u64::from(branches.end) * ENTRY_BYTES
}

impl Kind {
    /// The middle and radius of a ball around all of it.
    fn ball(&self) -> [f32; 4] {
        let mut low = [0.0f32; 3];
        let mut high = [0.0f32; 3];
        for card in self.groups.iter().chain(&self.sprays) {
            for [x, y] in [[0.0, 0.0], [0.0, 1.0], [1.0, 0.0], [1.0, 1.0]] {
                for axis in 0..3 {
                    let place = card[axis] + card[4 + axis] * x + card[8 + axis] * y;
                    low[axis] = low[axis].min(place);
                    high[axis] = high[axis].max(place);
                }
            }
        }
        // A bare one is only wood.
        for piece in &self.wood {
            for end in [&piece[..3], &piece[4..7]] {
                for axis in 0..3 {
                    low[axis] = low[axis].min(end[axis]);
                    high[axis] = high[axis].max(end[axis]);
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
    lists: Vec<[Range<u64>; LISTS]>,
    /// Whether there is anything to draw, for every stage of every kind.
    has_any: Vec<[bool; STAGES]>,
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
    /// Small cards, groups, wood of twigs, sprays, the branch itself, and whole branches.
    draw: [wgpu::RenderPipeline; STAGES + 1],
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
                include_str!("ground.wgsl"),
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
        let targets = [Some(format.into()), Some(MOTION_FORMAT.into())];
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
                pipeline("wood_vertex", "twig_wood_fragment", true),
                pipeline("spray_vertex", "spray_fragment", true),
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
                        (4, near.draws),
                        (5, &settings[eye.min(1)]),
                        (6, &places),
                        (7, &kinds),
                        (8, &draws),
                        (9, &chosen),
                        (11, &directions),
                        (12, &rows),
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
            has_any: data.has_any(),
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
                let list = &lists[LIST_OF[stage]];
                if !list.is_empty() && planted.has_any[kind][stage] {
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
    let types = [
        uniform, storage, storage, storage, images, images, images, images,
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
        label: Some("branches"),
        entries: &entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::branch_file::{DIRECTIONS, Twig, TwigPlace, tests::file};

    fn data(trees: u32) -> BranchData {
        let tree = BranchedTrees::read(&file()).unwrap();
        BranchData::new(&tree, &[trees], 0, jobs::background())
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
        let nothing = |start: u32| [0, 0, start];
        let after = 36 + WOOD_SIDES * 6;
        assert_eq!(
            draws,
            [
                [6, 0, 0],
                [12, 0, after],
                nothing(after),
                nothing(after + 12),
                wood,
                [CARDS as u32 * 6, 0, 0]
            ]
        );
        let indices = whole_numbers(&data.indices);
        let groups = &indices[after as usize..];
        assert_eq!(groups.len(), 12);
        // Rows of a card begin at a corner's number without its last two bits, and
        // those of a group without three.
        assert_eq!(indices[6..12], [4, 5, 6, 5, 7, 6]);
        assert_eq!(groups[..6], [8, 9, 11, 9, 10, 11]);
        let last = indices[36..after as usize].iter().max();
        assert_eq!(last, Some(&(WOOD_SIDES * 2 - 1)));
        // Three outlines come last.
        assert_eq!(data.rows.len(), (6 * CARD_ROWS + 2 + 3 * 4) * 16);
    }

    #[test]
    fn groups_only_cover_what_is_in_their_picture() {
        let mut tree = BranchedTrees::read(&file()).unwrap();
        // Both groups have this one. Only its left half has something.
        for (index, pixel) in tree.groups[2].iter_mut().enumerate() {
            pixel[3] = if index % 8 < 4 { 255 } else { 0 };
        }
        let data = BranchData::new(&tree, &[1], 5, jobs::background());
        let settings = data.settings.map(f32::to_bits);
        let start = settings[33] as usize * 16 + 2 * GROUP_CORNERS as usize * 8;
        let corners = data.rows[start..][..4 * 8].as_chunks().0;
        let corners: Vec<_> = corners
            .iter()
            .map(|part| f32::from_le_bytes(*part))
            .collect();
        let (x, y): (Vec<_>, Vec<_>) = corners.chunks(2).map(|at| (at[0], at[1])).unzip();
        assert_eq!(x.iter().copied().fold(0.0, f32::max), 0.5);
        assert_eq!(y.iter().copied().fold(0.0, f32::max), 1.0);
        assert_eq!(settings[34], 5);
    }

    #[test]
    fn every_branch_has_room_in_every_list() {
        // Two branches on each tree.
        let data = data(5);
        let room = 5 * 2 * ENTRY_BYTES;
        assert_eq!(
            data.lists,
            [[0, 1, 2, 3].map(|list| room * list..room * (list + 1))]
        );
        assert_eq!(data.whole, room * 4..room * 5);
        let many = super::tests::data(100_000);
        assert_eq!(many.whole.end, u64::from(MOST_TREES) * 2 * 5 * ENTRY_BYTES);
        assert_eq!(many.kinds.len(), KIND_BYTES);
        assert_eq!(many.places.len(), 2 * 64);
        assert_eq!(many.directions.len(), DIRECTIONS * 16);
    }

    #[test]
    fn trees_only_make_room_for_their_own_branches() {
        let mut shared = BranchedTrees::read(&file()).unwrap();
        // The second tree has one place and another kind.
        let mut second = shared.trees[0].clone();
        second.places.truncate(1);
        second.places[0].kind = 1;
        second.places[0].brown = [0.5, 0.25];
        shared.trees.push(second);
        shared.kinds.push(shared.kinds[0].clone());
        let data = BranchData::new(&shared, &[3, 100_000], 0, jobs::background());
        let rooms = data.lists.iter().map(|lists| lists[0].end - lists[0].start);
        let rooms: Vec<_> = rooms.map(|bytes| bytes / ENTRY_BYTES).collect();
        assert_eq!(rooms, [2 * 3, u64::from(MOST_TREES)]);
        let whole = (data.whole.end - data.whole.start) / ENTRY_BYTES;
        assert_eq!(whole, 2 * 3 + u64::from(MOST_TREES));
        let places = data.settings.map(f32::to_bits);
        assert_eq!(places[44..52], [0, 2, 0, 0, 2, 1, 0, 0]);
        let last = whole_numbers(&data.places[2 * 64 + 48..]);
        assert_eq!(last, [1, 0.5f32.to_bits(), 0.25f32.to_bits(), 0]);
    }

    #[test]
    fn twigs_are_kinds_of_their_own_after_the_branches() {
        let mut tree = BranchedTrees::read(&file()).unwrap();
        let count = tree.groups.len();
        tree.sprays = vec![vec![[0, 0, 0, 255]; 64]];
        tree.twigs = vec![Twig {
            small: std::mem::take(&mut tree.kinds[0].small),
            groups: std::mem::take(&mut tree.kinds[0].groups),
            wood: vec![[0.5; 8]; 2],
        }];
        let kind = &mut tree.kinds[0];
        kind.sprays = vec![[0.0; 16]];
        let place = TwigPlace {
            twig: 0,
            at: [0.25; 4],
            along: [1.0, 0.0, 0.0, 0.5],
            side: [0.0, 0.0, 1.0, 0.01],
        };
        kind.twigs = vec![place; 3];
        let data = BranchData::new(&tree, &[1], 0, jobs::background());
        let [branch, twig] = [
            [false, false, false, true, true],
            [true, true, true, false, false],
        ];
        assert_eq!(data.has_any(), [branch, twig]);
        let draws = whole_numbers(&data.empty_draws);
        let counts: Vec<_> = draws.chunks(5).map(|draw| draw[0]).collect();
        let wood = WOOD_SIDES * 6;
        assert_eq!(
            counts,
            [0, 0, 0, 6, wood, 6, 12, wood * 2, 0, 0, CARDS as u32 * 6]
        );
        let settings = data.settings.map(f32::to_bits);
        assert_eq!(settings[35] as usize, count);
        assert_eq!([settings[17], settings[39]], [2, 1]);
        // Their places are the last rows.
        let start = settings[38] as usize * 16;
        let rows = data.rows[start..].as_chunks().0;
        let rows: Vec<_> = rows.iter().map(|part| f32::from_le_bytes(*part)).collect();
        assert_eq!(rows.len(), 3 * 16);
        assert_eq!(rows[..8], [0.25, 0.25, 0.25, 0.25, 1.0, 0.0, 0.0, 0.5]);
        // The first kind has all three.
        assert_eq!(whole_numbers(&data.kinds[48..56]), [0, 3]);
        assert_eq!(whole_numbers(&data.kinds[KIND_BYTES + 48..][..8]), [3, 0]);
        // Trees without sprays keep their groups.
        let far = |data: &BranchData| {
            let bytes = data.settings(data.change, 1.0);
            f32::from_le_bytes(bytes.as_chunks().0[36])
        };
        assert_eq!(far(&data), data.change.sprays[0]);
        assert!(far(&super::tests::data(1)) > 1e6);
    }

    /// Must match `packed` in branch_data.wgsl.
    #[test]
    fn a_chosen_twig_fits_into_two_numbers() {
        const { assert!(crate::trees::MAX_TREES <= 1 << 22) };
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
        // Bare ones are wood, and others may only have pictures of twigs.
        let sprays = Kind {
            sprays: std::mem::take(&mut kind.groups),
            ..Kind::default()
        };
        assert_eq!(sprays.ball(), [1.0, 0.0, -0.5, 1.25f32.sqrt()]);
        kind.wood.push([0.0, 0.0, 0.0, 0.1, 4.0, 0.0, 0.0, 0.0]);
        assert_eq!(kind.ball(), [2.0, 0.0, 0.0, 2.0]);
    }
}
