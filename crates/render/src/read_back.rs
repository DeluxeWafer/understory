//! Pictures of a scene for the CPU, to compare them. Only for tools: the game never waits
//! for the GPU, and these copies would cost it time.
//!
//! As with the profiler's timings, a picture goes into one of a few buffers, and is read
//! some frames later, once the GPU has said that it is finished with it.

use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};

use platform::{Frame, Setup};
use profiler::Profiler;

use crate::scene::{Scene, SceneRenderer};

/// Pictures that can be on their way at the same time.
const SLOTS: usize = 3;
const PIXEL_BYTES: u32 = 4;

/// Metres to where there is nothing but sky. Must match read_back.wgsl.
pub const SKY: f32 = 1e6;

/// Free to use for a new picture.
const IDLE: u8 = 0;
/// How many buffers of a slot can be read: this for none, up to [`READY`] for both.
const PENDING: u8 = 1;
const READY: u8 = 3;
/// Above any number that waiting can lead to.
const FAILED: u8 = 100;

struct Slot {
    colors: wgpu::Buffer,
    metres: wgpu::Buffer,
    /// Shared with the callbacks that wgpu runs when a buffer is readable.
    state: Arc<AtomicU8>,
}

/// What a picture shows, row by row from the top.
pub struct Shot<'a> {
    /// Red, green and blue as on the screen (sRGB), and a byte without a meaning.
    pub colors: &'a [[u8; 4]],
    /// How far away each pixel is, along the direction that the camera looks in.
    pub metres: &'a [f32],
}

/// Draws scenes to a picture of its own instead of the window, and brings it to the CPU.
pub struct ReadBack {
    size: [u32; 2],
    color: wgpu::Texture,
    distance: wgpu::Texture,
    pipeline: wgpu::RenderPipeline,
    slots: [Slot; SLOTS],
    /// Whether blue comes first.
    is_bgr: bool,
    // Kept, so that every picture needs no new memory.
    colors: Vec<[u8; 4]>,
    metres: Vec<f32>,
}

impl ReadBack {
    /// `size` is that of the pictures, whatever the scene's resolution. Its width has to be a
    /// multiple of 64, because rows on the GPU take multiples of 256 bytes.
    pub fn new(setup: &Setup, size: [u32; 2]) -> Self {
        assert!((size[0] * PIXEL_BYTES).is_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT));
        let device = setup.device;
        let texture = |label, format| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: extent(size),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let buffer = |label| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: u64::from(size[0] * size[1] * PIXEL_BYTES),
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let shader = device.create_shader_module(wgpu::include_wgsl!("read_back.wgsl"));
        let constants = [("wide", f64::from(size[0])), ("tall", f64::from(size[1]))];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("distances to read"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("metres"),
                compilation_options: wgpu::PipelineCompilationOptions {
                    constants: &constants,
                    ..Default::default()
                },
                targets: &[Some(wgpu::TextureFormat::R32Float.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            size,
            color: texture("picture to read", setup.format),
            distance: texture("distances to read", wgpu::TextureFormat::R32Float),
            pipeline,
            slots: std::array::from_fn(|_| Slot {
                colors: buffer("picture, readable"),
                metres: buffer("distances, readable"),
                state: Arc::new(AtomicU8::new(IDLE)),
            }),
            is_bgr: matches!(
                setup.format,
                wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb
            ),
            colors: Vec::new(),
            metres: Vec::new(),
        }
    }

    /// Draws a frame of the scene, exactly as the window would show it if it had this size.
    /// The window stays empty.
    pub fn draw(
        &self,
        frame: &mut Frame,
        renderer: &mut SceneRenderer,
        scene: &Scene,
        profiler: &mut Profiler,
    ) {
        let view = self.color.create_view(&Default::default());
        let window = std::mem::replace(&mut frame.view, view);
        let size = [frame.width, frame.height];
        [frame.width, frame.height] = self.size;
        renderer.draw(frame, scene, profiler);
        [frame.width, frame.height] = size;
        frame.view = window;
    }

    /// Sends what was drawn last on its way. Returns false if all buffers are taken: then try
    /// again in the next frame.
    pub fn copy(&mut self, frame: &mut Frame, renderer: &SceneRenderer) -> bool {
        let is_idle = |slot: &&Slot| slot.state.load(Ordering::Acquire) == IDLE;
        let slot = self.slots.iter().find(is_idle);
        let (Some(slot), Some(depths)) = (slot, renderer.depths()) else {
            return false;
        };
        let bind_group = frame.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("distances to read"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(depths),
            }],
        });
        let view = self.distance.create_view(&Default::default());
        let encoder = &mut frame.encoder;
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("distances to read"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        slot.state.store(PENDING, Ordering::Release);
        for (texture, buffer) in [(&self.color, &slot.colors), (&self.distance, &slot.metres)] {
            encoder.copy_texture_to_buffer(
                texture.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(self.size[0] * PIXEL_BYTES),
                        rows_per_image: None,
                    },
                },
                extent(self.size),
            );
            let state = slot.state.clone();
            encoder.map_buffer_on_submit(buffer, wgpu::MapMode::Read, .., move |result| {
                let more = if result.is_ok() { 1 } else { FAILED };
                state.fetch_add(more, Ordering::AcqRel);
            });
        }
        true
    }

    /// A picture that has arrived, if there is one. Never waits. The order can differ from
    /// that of the copies.
    pub fn collect(&mut self) -> Option<Result<Shot<'_>, &'static str>> {
        let state = |slot: &Slot| slot.state.load(Ordering::Acquire);
        let slot = self.slots.iter().find(|slot| state(slot) >= READY)?;
        if state(slot) != READY {
            return Some(Err("the GPU could not deliver a picture"));
        }
        self.colors.clear();
        self.metres.clear();
        for (buffer, is_color) in [(&slot.colors, true), (&slot.metres, false)] {
            let Ok(bytes) = buffer.get_mapped_range(..) else {
                return Some(Err("a picture from the GPU could not be read"));
            };
            let (pixels, _) = bytes.as_chunks::<4>();
            if is_color {
                let is_bgr = self.is_bgr;
                let in_order = |&[a, b, c, d]: &[u8; 4]| {
                    if is_bgr { [c, b, a, d] } else { [a, b, c, d] }
                };
                self.colors.extend(pixels.iter().map(in_order));
            } else {
                self.metres
                    .extend(pixels.iter().map(|pixel| f32::from_le_bytes(*pixel)));
            }
        }
        slot.colors.unmap();
        slot.metres.unmap();
        slot.state.store(IDLE, Ordering::Release);
        Some(Ok(Shot {
            colors: &self.colors,
            metres: &self.metres,
        }))
    }
}

fn extent(size: [u32; 2]) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width: size[0],
        height: size[1],
        depth_or_array_layers: 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::constant;

    #[test]
    fn the_shader_has_the_same_numbers() {
        let shader = include_str!("read_back.wgsl");
        assert_eq!(constant(shader, "NEAR"), crate::target::NEAR);
        assert_eq!(constant(shader, "SKY"), SKY);
    }
}
