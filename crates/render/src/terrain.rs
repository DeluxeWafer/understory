//! Draws the ground from a map of heights.
//!
//! Triangles are small near the camera and larger further away, so that they
//! all look about the same size. The sizes come in levels: level 0 has a height
//! at every corner, and each next level has squares twice as wide and reaches
//! twice as far. Every level is made of the same square block, placed again and
//! again. Only blocks that may be in view are drawn.

use profiler::{Profiler, Stage};

use crate::{
    LinearColor,
    camera::Camera,
    scene::{DEPTH_FORMAT, NEAR, Target},
};

/// Heights covering a square of the world, starting at its origin.
#[derive(Clone, Copy)]
pub struct Ground<'a> {
    /// Metres. Row after row: x changes fastest, then z.
    pub heights: &'a [f32],
    /// Made from `heights` by [`coarser_heights`].
    pub coarser: &'a [Vec<f32>],
    /// How many heights there are along each side.
    pub side: usize,
    /// Whole metres between neighbouring heights.
    pub spacing: i32,
    /// The lowest and highest point.
    pub range: [f32; 2],
}

/// Colours to show on the ground instead of its own, to look at a map. One for
/// each square patch, covering all of the ground.
#[derive(Clone, Copy)]
pub struct Overlay<'a> {
    /// Red, green, blue and an unused byte, as in a colour picker. Row after
    /// row: x changes fastest, then z.
    pub colors: &'a [[u8; 4]],
    /// How many patches there are along each side. More than 1.
    pub side: usize,
    /// Another number for other colours. They are sent to the GPU only when it
    /// changes, which holds up that frame a little.
    pub version: u32,
}

/// Averaged heights for the coarser levels of detail, finest first. Each has
/// every second point of the one before.
///
/// Without averaging, narrow ridges would turn into saw teeth far away, where
/// some triangles hit the ridge and others miss it. Takes a while, so do it
/// once and not while drawing.
pub fn coarser_heights(heights: &[f32], side: usize) -> Vec<Vec<f32>> {
    let mut levels: Vec<Vec<f32>> = Vec::new();
    for level in 1..LEVELS {
        let finer = levels.last().map_or(heights, Vec::as_slice);
        levels.push(halve(finer, side_of(side, level - 1)));
    }
    levels
}

/// How many heights a level has along each side.
fn side_of(side: usize, level: u32) -> usize {
    ((side - 1) >> level) + 1
}

/// Keeps every second point, averaged with its neighbours: a quarter of each,
/// and half of the point itself. First along x, then along z.
fn halve(heights: &[f32], side: usize) -> Vec<f32> {
    let half = side_of(side, 1);
    let last = side - 1;
    let average = |values: &[f32], step: usize, offset: usize, at: usize| {
        let value = |at: usize| values[at * step + offset];
        // Past the edge, the ground counts as going on in a straight line. So
        // the edge itself doesn't move.
        if at == 0 || at == last {
            value(at)
        } else {
            value(at) * 0.5 + (value(at - 1) + value(at + 1)) * 0.25
        }
    };
    let narrow: Vec<f32> = heights
        .chunks_exact(side)
        .flat_map(|row| (0..half).map(move |x| average(row, 1, 0, x * 2)))
        .collect();
    (0..half * half)
        .map(|index| average(&narrow, half, index % half, index / half * 2))
        .collect()
}

/// Squares along one side of a block.
const BLOCK_SQUARES: i32 = 32;
/// Must match `BLOCK_CORNERS` in terrain.wgsl.
const BLOCK_CORNERS: u16 = BLOCK_SQUARES as u16 + 1;
const BLOCK_INDICES: usize = (BLOCK_SQUARES * BLOCK_SQUARES) as usize * 6;
/// Blocks along one side of a level, including the hole in the middle where the
/// finer levels are.
const LEVEL_BLOCKS: i32 = 8;
/// Enough to see across a 15 km world from any place in it.
const LEVELS: u32 = 6;
/// All of level 0, and the other levels without their holes.
const MAX_BLOCKS: usize = 64 + 48 * (LEVELS as usize - 1);

/// Must match `View` in terrain.wgsl.
const VIEW_BYTES: usize = 6 * 4 * 4;
/// Three 4-byte numbers.
const PLACED_BLOCK_BYTES: usize = 12;

/// The heights go to the GPU in slices, one per frame, because sending all at
/// once would hold up a frame. This many rows are about 0.6 MB. Coarser levels have
/// shorter rows, and send more of them.
const ROWS_PER_FRAME: usize = 40;

/// A block to draw: its first corner in the height map, and its level.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Block {
    origin: [i32; 2],
    level: u32,
}

/// The heights on the GPU.
struct Heights {
    texture: wgpu::Texture,
    /// How many heights there are along each side at level 0.
    side: usize,
    /// The level being sent, and how many of its rows have been. Finished once
    /// there are no more levels.
    level: u32,
    rows_sent: usize,
}

pub(crate) struct Terrain {
    pipeline: wgpu::RenderPipeline,
    view: wgpu::Buffer,
    indices: wgpu::Buffer,
    placed: wgpu::Buffer,
    heights: Heights,
    /// Which [`Overlay::version`] is on the GPU.
    overlay: Option<u32>,
    bind_group: wgpu::BindGroup,
    /// Kept from frame to frame, so that filling them needs no new memory.
    blocks: Vec<Block>,
    bytes: Vec<u8>,
}

impl Terrain {
    /// `side` is how many heights the ground will have along each side.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        side: usize,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("terrain.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("terrain"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: PLACED_BLOCK_BYTES as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Sint32x2, 1 => Uint32],
                })],
            },
            primitive: wgpu::PrimitiveState {
                // Skips the far sides of hills.
                cull_mode: Some(wgpu::Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                // Nearer things have the *larger* depth: see `NEAR`.
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let buffer = |label, size: usize, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let indices = buffer(
            "terrain block",
            BLOCK_INDICES * 2,
            wgpu::BufferUsages::INDEX,
        );
        let index_bytes: Vec<u8> = block_indices().flat_map(u16::to_le_bytes).collect();
        queue.write_buffer(&indices, 0, &index_bytes);
        let view = buffer("terrain view", VIEW_BYTES, wgpu::BufferUsages::UNIFORM);
        let heights = create_heights(device, side);
        let no_overlay = create_overlay(device, queue, None);
        Self {
            bind_group: bind(device, &pipeline, &view, &heights, &no_overlay),
            overlay: None,
            heights,
            pipeline,
            view,
            indices,
            placed: buffer(
                "terrain block places",
                MAX_BLOCKS * PLACED_BLOCK_BYTES,
                wgpu::BufferUsages::VERTEX,
            ),
            blocks: Vec::with_capacity(MAX_BLOCKS),
            bytes: Vec::new(),
        }
    }

    pub fn is_loaded(&self) -> bool {
        self.heights.level == LEVELS
    }

    /// Sends the next slice of heights to the GPU. Returns true once they are
    /// all there. The ground can't be replaced by another one afterwards.
    pub fn load(&mut self, queue: &wgpu::Queue, ground: &Ground) -> bool {
        let heights = &mut self.heights;
        assert_eq!(ground.side, heights.side, "the ground has the wrong size");
        let level = heights.level;
        if level == LEVELS {
            return true;
        }
        let values = match level {
            0 => ground.heights,
            _ => &ground.coarser[level as usize - 1],
        };
        let side = side_of(ground.side, level);
        let first = heights.rows_sent;
        let _zone = profiler::zone!("send heights");
        let rows = (ROWS_PER_FRAME << level).min(side - first);
        self.bytes.clear();
        self.bytes.extend(
            values[first * side..][..rows * side]
                .iter()
                .flat_map(|height| height.to_le_bytes()),
        );
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &heights.texture,
                mip_level: level,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: first as u32,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &self.bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(side as u32 * 4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: side as u32,
                height: rows as u32,
                depth_or_array_layers: 1,
            },
        );
        heights.rows_sent += rows;
        if heights.rows_sent == side {
            heights.level += 1;
            heights.rows_sent = 0;
        }
        if heights.level < LEVELS {
            return false;
        }
        // Not needed again.
        self.bytes = Vec::with_capacity(MAX_BLOCKS * PLACED_BLOCK_BYTES);
        true
    }

    /// Shows these colours from now on, or the ground's own.
    pub fn show_overlay(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        overlay: Option<Overlay>,
    ) {
        let version = overlay.map(|overlay| overlay.version);
        if version != self.overlay {
            let texture = create_overlay(device, queue, overlay);
            self.bind_group = bind(device, &self.pipeline, &self.view, &self.heights, &texture);
            self.overlay = version;
        }
    }

    /// Call only once [`Terrain::load`] has returned true.
    pub fn draw(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        queue: &wgpu::Queue,
        target: &Target,
        view: &View,
        look: Look,
        profiler: &mut Profiler,
    ) {
        let _zone = profiler::zone!("terrain");
        queue.write_buffer(&self.view, 0, &view.bytes(look));

        choose_blocks(view, &mut self.blocks);
        self.bytes.clear();
        for Block { origin, level } in &self.blocks {
            self.bytes.extend(origin[0].to_le_bytes());
            self.bytes.extend(origin[1].to_le_bytes());
            self.bytes.extend(level.to_le_bytes());
        }
        queue.write_buffer(&self.placed, 0, &self.bytes);

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("terrain"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target.color,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: target.depth,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: profiler.time_pass(Stage::Terrain),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint16);
        pass.set_vertex_buffer(0, self.placed.slice(..));
        // One draw call for all blocks, each one an "instance" of the same mesh.
        pass.draw_indexed(0..BLOCK_INDICES as u32, 0, 0..self.blocks.len() as u32);
    }
}

/// A texture with the colours, or with a single pixel if there are none.
fn create_overlay(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    overlay: Option<Overlay>,
) -> wgpu::Texture {
    let (colors, side) =
        overlay.map_or((&[[0; 4]][..], 1), |overlay| (overlay.colors, overlay.side));
    let size = wgpu::Extent3d {
        width: side as u32,
        height: side as u32,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ground overlay"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    queue.write_texture(
        texture.as_image_copy(),
        colors.as_flattened(),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(side as u32 * 4),
            rows_per_image: None,
        },
        size,
    );
    texture
}

fn create_heights(device: &wgpu::Device, side: usize) -> Heights {
    // Each level of a texture is exactly half as wide as the one before, rounded
    // down. Some space at the end makes room for the extra point that every
    // level of the heights has.
    let width = side.next_multiple_of(1 << LEVELS) as u32;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("heights"),
        size: wgpu::Extent3d {
            width,
            height: width,
            depth_or_array_layers: 1,
        },
        mip_level_count: LEVELS,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    Heights {
        texture,
        side,
        level: 0,
        rows_sent: 0,
    }
}

fn bind(
    device: &wgpu::Device,
    pipeline: &wgpu::RenderPipeline,
    view: &wgpu::Buffer,
    heights: &Heights,
    overlay: &wgpu::Texture,
) -> wgpu::BindGroup {
    let whole = |texture: &wgpu::Texture| texture.create_view(&Default::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("terrain"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: view.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&whole(&heights.texture)),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&whole(overlay)),
            },
        ],
    })
}

/// The corners of every triangle in a block. Seen from above they go
/// anticlockwise, which marks that side as the front. Squares are split from
/// their low-x, low-z corner to the opposite one. `HeightMap::height_at` in the
/// `sim` crate relies on that.
fn block_indices() -> impl Iterator<Item = u16> {
    let squares = BLOCK_SQUARES as u16;
    (0..squares * squares).flat_map(move |square| {
        let here = square / squares * BLOCK_CORNERS + square % squares;
        let below = here + BLOCK_CORNERS;
        [here, below, below + 1, here, below + 1, here + 1]
    })
}

/// How the ground is coloured.
#[derive(Clone, Copy)]
pub(crate) struct Look {
    /// What far away things fade to.
    pub haze: LinearColor,
    /// Whether to draw grid lines every 1 m and every 100 m.
    pub lines: bool,
}

/// What the camera sees, in the numbers the ground needs.
pub(crate) struct View {
    /// Scaled so that a point's place in the picture is the dot product with
    /// `right` or `up`, divided by the one with `forward`: from -1 to 1.
    right: [f32; 3],
    up: [f32; 3],
    forward: [f32; 3],
    height: f32,
    spacing: i32,
    /// The last height before the camera, and metres past it, along x and z.
    index: [i32; 2],
    past: [f32; 2],
    phase: [f32; 2],
    last_index: i32,
    range: [f32; 2],
}

/// Distance after which grid lines repeat, in metres.
const LINES_REPEAT: u32 = 100;

impl View {
    /// `aspect` is the width of the finished picture divided by its height.
    pub fn new(camera: &Camera, aspect: f32, ground: &Ground) -> Self {
        let axes = camera.axes();
        // One metre in front of the camera, this is how far it is from the
        // centre of the picture to its top.
        let to_top = (camera.vertical_fov * 0.5).tan();
        let [local_x, height, local_z] = camera.position.local();
        let [tile_x, tile_z] = camera.position.tile();
        let spacing = ground.spacing;
        let split = |tile: i32, local: f32| {
            let steps = (local / spacing as f32).floor();
            let index = tile * (ecs::TILE_SIZE as i32 / spacing) + steps as i32;
            (index, local - steps * spacing as f32)
        };
        let (index_x, past_x) = split(tile_x, local_x);
        let (index_z, past_z) = split(tile_z, local_z);
        Self {
            right: axes.right.map(|number| number / (to_top * aspect)),
            up: axes.up.map(|number| number / to_top),
            forward: axes.forward,
            height,
            spacing,
            index: [index_x, index_z],
            past: [past_x, past_z],
            phase: camera.position.phase(LINES_REPEAT),
            last_index: ground.side as i32 - 1,
            range: ground.range,
        }
    }

    /// The contents of `View` in terrain.wgsl.
    fn bytes(&self, look: Look) -> [u8; VIEW_BYTES] {
        let float = f32::to_le_bytes;
        let [right_x, right_y, right_z] = self.right.map(float);
        let [up_x, up_y, up_z] = self.up.map(float);
        let [forward_x, forward_y, forward_z] = self.forward.map(float);
        let [index_x, index_z] = self.index.map(i32::to_le_bytes);
        let [past_x, past_z] = self.past.map(float);
        let [phase_x, phase_z] = self.phase.map(float);
        let [red, green, blue] =
            [look.haze.r, look.haze.g, look.haze.b].map(|part| float(part as f32));
        let numbers = [
            [right_x, right_y, right_z, float(self.height)],
            [up_x, up_y, up_z, float(NEAR)],
            [forward_x, forward_y, forward_z, float(self.spacing as f32)],
            [index_x, index_z, past_x, past_z],
            [
                phase_x,
                phase_z,
                self.last_index.to_le_bytes(),
                float(f32::from(look.lines)),
            ],
            [red, green, blue, (LEVELS - 1).to_le_bytes()],
        ];
        let mut bytes = [0; VIEW_BYTES];
        bytes.copy_from_slice(numbers.as_flattened().as_flattened());
        bytes
    }

    /// False if a box is certainly out of view. The box is given by its lowest
    /// and highest x, y and z relative to the camera.
    fn may_see(&self, low: [f32; 3], high: [f32; 3]) -> bool {
        // How far the box reaches in a direction.
        let reach = |direction: [f32; 3]| -> f32 {
            (0..3)
                .map(|axis| (direction[axis] * low[axis]).max(direction[axis] * high[axis]))
                .sum()
        };
        let edge = |axis: [f32; 3], sign: f32| {
            let inwards = std::array::from_fn(|i| self.forward[i] + sign * axis[i]);
            reach(inwards) >= 0.0
        };
        reach(self.forward) >= 0.0
            && edge(self.right, 1.0)
            && edge(self.right, -1.0)
            && edge(self.up, 1.0)
            && edge(self.up, -1.0)
    }
}

/// The first block of a level along one axis, counted in that level's blocks.
/// Always even, so that a level's edge is also an edge between the next level's
/// blocks. The camera is then between 3 and 5 blocks from the start, so at least
/// 96 squares from either end, and at most 160.
fn first_block(index: i32, level: u32) -> i32 {
    let block = BLOCK_SQUARES << level;
    // Rounds (index / block - 4) / 2 to the nearest whole number.
    (index - 3 * block).div_euclid(2 * block) * 2
}

/// Fills `blocks` with everything that may be in view, nearest level first, so
/// that hills in front hide the ones behind before those cost much.
fn choose_blocks(view: &View, blocks: &mut Vec<Block>) {
    blocks.clear();
    // The first block of the finer level inside this one, counted in this
    // level's blocks.
    let mut hole: Option<[i32; 2]> = None;
    for level in 0..LEVELS {
        let first = view.index.map(|index| first_block(index, level));
        for z in first[1]..first[1] + LEVEL_BLOCKS {
            for x in first[0]..first[0] + LEVEL_BLOCKS {
                let inside =
                    |place: i32, start: i32| (start..start + LEVEL_BLOCKS / 2).contains(&place);
                if hole.is_some_and(|[hole_x, hole_z]| inside(x, hole_x) && inside(z, hole_z)) {
                    continue;
                }
                let size = BLOCK_SQUARES << level;
                let origin = [x * size, z * size];
                let in_world = |start: i32| start + size > 0 && start < view.last_index;
                if !origin.into_iter().all(in_world) {
                    continue;
                }
                let start = |axis: usize| {
                    ((origin[axis] - view.index[axis]) * view.spacing) as f32 - view.past[axis]
                };
                let metres = (size * view.spacing) as f32;
                let low = [start(0), view.range[0] - view.height, start(1)];
                let high = [
                    low[0] + metres,
                    view.range[1] - view.height,
                    low[2] + metres,
                ];
                if view.may_see(low, high) {
                    blocks.push(Block { origin, level });
                }
            }
        }
        hole = Some(first.map(|block| block / 2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecs::WorldPosition;
    use std::f32::consts::{FRAC_PI_2, PI};

    const SIDE: usize = 59 * 64 + 1;
    const GROUND: Ground = Ground {
        heights: &[],
        coarser: &[],
        side: SIDE,
        spacing: 4,
        range: [-200.0, 300.0],
    };

    fn view(x: i32, z: i32, yaw: f32, pitch: f32) -> View {
        let camera = Camera {
            position: WorldPosition::from_metres(x, 310.0, z),
            yaw,
            pitch,
            vertical_fov: 1.0,
        };
        View::new(&camera, 1.6, &GROUND)
    }

    /// Everything around the camera, in view or not.
    fn all_blocks(x: i32, z: i32) -> Vec<Block> {
        let mut view = view(x, z, 0.0, 0.0);
        [view.right, view.up, view.forward] = [[0.0; 3]; 3];
        let mut blocks = Vec::new();
        choose_blocks(&view, &mut blocks);
        blocks
    }

    /// Places all over the world, including its corners and many tile edges.
    fn places() -> impl Iterator<Item = (i32, i32)> {
        let steps = [
            0, 1, 511, 512, 1300, 5119, 6000, 7680, 9999, 12_288, 14_999, 15_000,
        ];
        steps.into_iter().flat_map(move |x| steps.map(|z| (x, z)))
    }

    #[test]
    fn blocks_cover_the_whole_world_exactly_once() {
        for (x, z) in places() {
            // Counted in level 0 blocks.
            let side = (SIDE as i32 - 1) / BLOCK_SQUARES;
            let mut covered = vec![0; (side * side) as usize];
            for Block { origin, level } in all_blocks(x, z) {
                let [first_x, first_z] = origin.map(|index| index / BLOCK_SQUARES);
                for z in first_z.max(0)..(first_z + (1 << level)).min(side) {
                    for x in first_x.max(0)..(first_x + (1 << level)).min(side) {
                        covered[(z * side + x) as usize] += 1;
                    }
                }
            }
            assert!(covered.iter().all(|count| *count == 1), "from {x}, {z}");
        }
    }

    #[test]
    fn levels_meet_where_the_finer_one_has_fully_changed() {
        // Must match terrain.wgsl.
        const MORPH_START: i32 = 81;
        const MORPH_END: i32 = 94;
        for index in 0..SIDE as i32 {
            for level in 0..LEVELS {
                let square = 1 << level;
                let start = first_block(index, level) * BLOCK_SQUARES * square;
                let end = start + LEVEL_BLOCKS * BLOCK_SQUARES * square;
                let nearest = (index - start).min(end - index - 1);
                assert!(nearest >= MORPH_END * square);
                // The next level's squares are twice as large, and must not have
                // started to change yet.
                let farthest = (index + 1 - start).max(end - index);
                assert!(farthest <= MORPH_START * square * 2);
            }
        }
    }

    #[test]
    fn every_level_fits_its_part_of_the_texture() {
        let width = SIDE.next_multiple_of(1 << LEVELS);
        for level in 0..LEVELS {
            assert!(side_of(SIDE, level) <= width >> level, "{level}");
            assert_eq!((SIDE - 1) % (1 << level), 0, "ends on a point");
        }
    }

    #[test]
    fn coarser_heights_keep_slopes_and_flatten_saw_teeth() {
        let side = 65;
        let make = |height: fn(usize, usize) -> f32| {
            let heights: Vec<f32> = (0..side * side)
                .map(|i| height(i % side, i / side))
                .collect();
            coarser_heights(&heights, side)
        };
        let slope = make(|x, z| x as f32 * 2.0 - z as f32);
        let teeth = make(|x, z| if (x + z) % 2 == 0 { 1.0 } else { -1.0 });
        assert_eq!(slope.len(), LEVELS as usize - 1);
        for (index, (slope, teeth)) in slope.iter().zip(&teeth).enumerate() {
            let level = index as u32 + 1;
            let side = side_of(side, level);
            assert_eq!(slope.len(), side * side);
            for (index, height) in slope.iter().enumerate() {
                let (x, z) = ((index % side) << level, (index / side) << level);
                assert_eq!(*height, x as f32 * 2.0 - z as f32);
            }
            assert_eq!(teeth[side + 1], 0.0);
        }
    }

    #[test]
    fn blocks_never_overflow_their_buffer() {
        for (x, z) in places() {
            assert!(all_blocks(x, z).len() <= MAX_BLOCKS);
        }
    }

    #[test]
    fn blocks_out_of_view_are_skipped() {
        let count = |view: View| {
            let mut blocks = Vec::new();
            choose_blocks(&view, &mut blocks);
            blocks.len()
        };
        let all = all_blocks(7500, 7500).len();
        for turn in 0..8 {
            let seen = count(view(7500, 7500, turn as f32 * PI / 4.0, 0.0));
            assert!(seen > 0 && seen < all / 2, "{seen} of {all}");
        }
        // Facing away from the world at its corner, and up at the sky.
        assert!(count(view(0, 0, PI / 4.0, 0.0)) <= 1);
        assert_eq!(count(view(7500, 7500, 0.0, FRAC_PI_2)), 0);
    }

    #[test]
    fn points_in_the_picture_are_never_skipped() {
        for turn in 0..16 {
            let view = view(7500, 7500, turn as f32 * 0.4, turn as f32 * 0.1 - 0.8);
            for step in 0..400 {
                let angle = step as f32 * 0.7;
                let distance = step as f32 * 20.0;
                let point = [angle.cos() * distance, -100.0, angle.sin() * distance];
                let dot = |axis: [f32; 3]| -> f32 { (0..3).map(|i| axis[i] * point[i]).sum() };
                let depth = dot(view.forward);
                let visible =
                    depth > 0.0 && dot(view.right).abs() <= depth && dot(view.up).abs() <= depth;
                let low = point.map(|number| number - 1.0);
                let high = point.map(|number| number + 1.0);
                assert!(!visible || view.may_see(low, high));
            }
        }
    }

    #[test]
    fn the_gpu_gets_the_same_view_everywhere_in_the_world() {
        // Both places are the same distance past a height and a 100 m line.
        let numbers = |place| {
            let view = view(place, place, 0.7, -0.2);
            (view.right, view.up, view.forward, view.past, view.phase)
        };
        assert_eq!(numbers(0), numbers(15_000));
    }

    #[test]
    fn edges_of_the_picture_match_the_field_of_view() {
        let camera = Camera {
            position: WorldPosition::default(),
            yaw: 0.0,
            pitch: 0.0,
            vertical_fov: FRAC_PI_2,
        };
        let view = View::new(&camera, 1.5, &GROUND);
        // At 90 degrees, a point as high as it is far is on the top edge.
        assert!((view.up[1] - 1.0).abs() < 1e-6);
        assert!((view.right[0] * 1.5 - 1.0).abs() < 1e-6);
    }

    #[test]
    fn triangles_face_up() {
        let indices: Vec<u16> = block_indices().collect();
        assert_eq!(indices.len(), BLOCK_INDICES);
        for triangle in indices.as_chunks::<3>().0 {
            let [a, b, c] = triangle.map(|i| {
                assert!(i < BLOCK_CORNERS * BLOCK_CORNERS);
                [i32::from(i % BLOCK_CORNERS), i32::from(i / BLOCK_CORNERS)]
            });
            // The height part of the cross product of two sides.
            let up = (b[1] - a[1]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[1] - a[1]);
            assert_eq!(up, 1);
        }
    }
}
