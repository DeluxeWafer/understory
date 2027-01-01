//! Draws a layer of litter over the ground around the camera: see blanket.wgsl.
//!
//! It is a surface and not a heap of models, so nearly every pixel of it is drawn once. It
//! is drawn before the terrain, which then costs nothing where the blanket hides it.

use crate::view::View;

/// How many metres of the world it covers along each side.
pub const BLANKET_METRES: i32 = 96;
/// How many points it has along each side: one for every 25 cm. Must match `POINTS` in
/// ground.wgsl.
pub const BLANKET_SIDE: usize = 384;
/// How many metres a thickness of 255 is. Must match `THICKEST` in ground.wgsl.
pub const BLANKET_THICKEST: f32 = 0.5;

/// Squares along each side of a block. Blocks have as many as those of the terrain, and share
/// their mesh.
const BLOCK: i32 = 32;
const BLOCKS: usize = (BLANKET_SIDE / BLOCK as usize).pow(2);
/// It has sunk into the ground here, in metres from the camera. Must match ground.wgsl.
const ENDS: f32 = 35.0;
/// Two numbers for the first corner, whether there is a blanket, and an unused one.
const PLACE_BYTES: usize = 16;
/// Two 4-byte numbers: the first point of a block.
pub(crate) const BLOCK_BYTES: usize = 8;

/// How thick something lies on the ground. The middle has to be close to the camera, or one
/// sees where it ends.
#[derive(Clone, Copy)]
pub struct Blanket<'a> {
    /// The first point, in whole metres from the origin of the world.
    pub first: [i32; 2],
    /// Row after row: x changes fastest, then z. In parts of [`BLANKET_THICKEST`].
    pub thickness: &'a [u8],
    /// How much of it is fine debris and not litter, for the same points: 255 is all.
    pub debris: &'a [u8],
    /// How much of it is below moss, for the same points: 255 is all.
    pub moss: &'a [u8],
    /// How damp the ground is, for the same points: 255 is as damp as at a stream.
    pub damp: &'a [u8],
    /// Another number for another blanket. It is sent to the GPU only when that changes.
    pub version: u32,
}

pub(crate) struct Blankets {
    pub layout: wgpu::BindGroupLayout,
    pub bind_group: wgpu::BindGroup,
    place: wgpu::Buffer,
    map: wgpu::Texture,
    pub blocks: wgpu::Buffer,
    /// How many of `blocks` there are to draw.
    pub count: u32,
    shown: Option<u32>,
    first: [i32; 2],
    /// Kept from frame to frame, so that filling it needs no new memory.
    bytes: Vec<u8>,
    /// Kept for the same reason: how thick it is, how much is debris and below moss, and how damp
    /// the ground is, for each point.
    points: Vec<[u8; 4]>,
}

impl Blankets {
    pub fn new(device: &wgpu::Device) -> Self {
        let types = [
            wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
        ];
        let mut binding = 0..;
        let entries = types.map(|ty| wgpu::BindGroupLayoutEntry {
            binding: binding.next().unwrap_or(0),
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty,
            count: None,
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("blanket"),
            entries: &entries,
        });
        let buffer = |label, size: usize, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let place = buffer("blanket place", PLACE_BYTES, wgpu::BufferUsages::UNIFORM);
        let map = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("blanket"),
            size: wgpu::Extent3d {
                width: BLANKET_SIDE as u32,
                height: BLANKET_SIDE as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("blanket"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: place.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(
                        &map.create_view(&Default::default()),
                    ),
                },
            ],
        });
        Self {
            layout,
            bind_group,
            place,
            map,
            blocks: buffer(
                "blanket blocks",
                BLOCKS * BLOCK_BYTES,
                wgpu::BufferUsages::VERTEX,
            ),
            count: 0,
            shown: None,
            first: [0; 2],
            bytes: Vec::with_capacity(BLOCKS * BLOCK_BYTES),
            points: Vec::with_capacity(BLANKET_SIDE * BLANKET_SIDE),
        }
    }

    /// Shows this blanket from now on, or none.
    pub fn show(&mut self, queue: &wgpu::Queue, blanket: Option<Blanket>) {
        let version = blanket.map(|blanket| blanket.version);
        if version == self.shown {
            return;
        }
        self.shown = version;
        if let Some(blanket) = blanket {
            self.first = blanket.first;
            self.points.clear();
            let ground = blanket.moss.iter().zip(blanket.damp);
            let all = (blanket.thickness.iter().zip(blanket.debris)).zip(ground);
            self.points
                .extend(all.map(|((thick, debris), (moss, damp))| [*thick, *debris, *moss, *damp]));
            queue.write_texture(
                self.map.as_image_copy(),
                self.points.as_flattened(),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * BLANKET_SIDE as u32),
                    rows_per_image: None,
                },
                self.map.size(),
            );
        }
        let is_there = f32::from(version.is_some());
        let mut bytes = [0; PLACE_BYTES];
        bytes[..4].copy_from_slice(&self.first[0].to_le_bytes());
        bytes[4..8].copy_from_slice(&self.first[1].to_le_bytes());
        bytes[8..12].copy_from_slice(&is_there.to_le_bytes());
        queue.write_buffer(&self.place, 0, &bytes);
    }

    /// Finds the blocks in view, and sends them to the GPU.
    pub fn place(&mut self, queue: &wgpu::Queue, view: &View) {
        self.bytes.clear();
        if self.shown.is_some() {
            for index in 0..BLOCKS {
                let across = BLANKET_SIDE as i32 / BLOCK;
                let origin = [index as i32 % across, index as i32 / across].map(|at| at * BLOCK);
                let metres = BLOCK * BLANKET_METRES / BLANKET_SIDE as i32;
                let start = [0, 1].map(|axis| {
                    self.first[axis] + origin[axis] * BLANKET_METRES / BLANKET_SIDE as i32
                });
                if view.may_see_square(start, metres, ENDS) {
                    self.bytes.extend(origin[0].to_le_bytes());
                    self.bytes.extend(origin[1].to_le_bytes());
                }
            }
        }
        self.count = (self.bytes.len() / BLOCK_BYTES) as u32;
        if self.count > 0 {
            queue.write_buffer(&self.blocks, 0, &self.bytes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::constant;

    #[test]
    fn the_shaders_have_the_same_numbers() {
        let (shader, ground) = (include_str!("blanket.wgsl"), include_str!("ground.wgsl"));
        let points = BLANKET_METRES as f32 / BLANKET_SIDE as f32;
        assert_eq!(constant(ground, "POINTS"), points);
        assert_eq!(constant(ground, "THICKEST"), BLANKET_THICKEST);
        assert_eq!(constant(shader, "BLANKET_CORNERS"), (BLOCK + 1) as f32);
        let ends = format!(", {ENDS:?});");
        let mut lines = ground.lines();
        let line = lines.find(|line| line.starts_with("const BLANKET_ENDS = "));
        assert!(line.unwrap().ends_with(&ends), "{line:?}");
    }
}
