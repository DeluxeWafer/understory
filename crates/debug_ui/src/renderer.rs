//! Draws what egui produces: textured triangles, in groups called meshes.
//!
//! egui has a ready-made crate for this, egui-wgpu, but it needs an older wgpu
//! than ours. It can replace this file once it supports our version.

use std::collections::HashMap;

use egui::{
    ClippedPrimitive, ImageData, Rect, TextureId, TexturesDelta,
    epaint::{ImageDelta, Mesh, Primitive},
};
use platform::Frame;
use profiler::{Profiler, Stage};

/// Position and texture coordinate (two f32 each) and a colour (four bytes).
/// Must match panels.wgsl.
const VERTEX_BYTES: usize = 20;

struct Texture {
    texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
}

/// A part of the frame in pixels. Nothing is drawn outside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Scissor {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

impl Scissor {
    /// Returns `None` if nothing would be visible. wgpu rejects areas that
    /// reach outside the frame, so this one is cut to fit.
    fn new(clip: Rect, pixels_per_point: f32, width: u32, height: u32) -> Option<Self> {
        // `as u32` turns negative numbers into 0.
        let pixel = |points: f32, max: u32| ((points * pixels_per_point).round() as u32).min(max);
        let (left, right) = (pixel(clip.min.x, width), pixel(clip.max.x, width));
        let (top, bottom) = (pixel(clip.min.y, height), pixel(clip.max.y, height));
        (right > left && bottom > top).then(|| Self {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        })
    }
}

pub struct Renderer {
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    textures: HashMap<TextureId, Texture>,
    vertices: GrowingBuffer,
    indices: GrowingBuffer,
    /// Reused for converting texture pixels.
    pixels: Vec<u8>,
}

impl Renderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("panels.wgsl"));
        let attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Unorm8x4];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("debug panels"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: VERTEX_BYTES as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attributes,
                })],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    // egui's colours are already multiplied by their opacity.
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            // egui can ask for other filtering per image. We only show its
            // font, so one sampler is enough for now.
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("debug panels"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            textures: HashMap::new(),
            vertices: GrowingBuffer::new("debug panel vertices", wgpu::BufferUsages::VERTEX),
            indices: GrowingBuffer::new("debug panel indices", wgpu::BufferUsages::INDEX),
            pixels: Vec::new(),
        }
    }

    pub fn draw(
        &mut self,
        frame: &mut Frame,
        profiler: &mut Profiler,
        primitives: &[ClippedPrimitive],
        textures: &mut TexturesDelta,
        pixels_per_point: f32,
    ) {
        for (id, changes) in textures.set.drain() {
            for change in changes {
                self.update_texture(frame, id, &change);
            }
        }

        // All meshes go into one pair of buffers.
        self.vertices.bytes.clear();
        self.indices.bytes.clear();
        let points = [
            frame.width as f32 / pixels_per_point,
            frame.height as f32 / pixels_per_point,
        ];
        for mesh in meshes(primitives).map(|(_, mesh)| mesh) {
            push_vertices(&mut self.vertices.bytes, mesh, points);
            for index in &mesh.indices {
                self.indices.bytes.extend_from_slice(&index.to_le_bytes());
            }
        }
        let vertices = self.vertices.upload(frame.device, frame.queue);
        let indices = self.indices.upload(frame.device, frame.queue);

        if let (Some(vertices), Some(indices)) = (vertices, indices) {
            let mut pass = frame
                .encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("debug panels"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &frame.view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: profiler.time_pass(Stage::Ui),
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
            pass.set_pipeline(&self.pipeline);
            pass.set_vertex_buffer(0, vertices.slice(..));
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
            let (mut first_index, mut first_vertex) = (0, 0);
            for (clip, mesh) in meshes(primitives) {
                let index_end = first_index + mesh.indices.len() as u32;
                let scissor = Scissor::new(clip, pixels_per_point, frame.width, frame.height);
                if let (Some(area), Some(texture)) = (scissor, self.textures.get(&mesh.texture_id))
                {
                    pass.set_scissor_rect(area.x, area.y, area.width, area.height);
                    pass.set_bind_group(0, &texture.bind_group, &[]);
                    pass.draw_indexed(first_index..index_end, first_vertex, 0..1);
                }
                first_index = index_end;
                first_vertex += mesh.vertices.len() as i32;
            }
        }

        // wgpu keeps a texture alive until the GPU has finished using it.
        for id in textures.free.drain() {
            self.textures.remove(&id);
        }
    }

    /// Creates a texture, or changes part of an existing one. egui adds
    /// letters to its font texture as they are first used.
    fn update_texture(&mut self, frame: &Frame, id: TextureId, change: &ImageDelta) {
        let ImageData::Color(image) = &change.image;
        let size = wgpu::Extent3d {
            width: image.width() as u32,
            height: image.height() as u32,
            depth_or_array_layers: 1,
        };
        if change.pos.is_none() {
            let texture = self.create_texture(frame.device, size);
            self.textures.insert(id, texture);
        }
        let Some(Texture { texture, .. }) = self.textures.get(&id) else {
            return;
        };
        self.pixels.clear();
        self.pixels
            .extend(image.pixels().iter().flat_map(|pixel| pixel.to_array()));
        let [x, y] = change.pos.unwrap_or([0, 0]);
        frame.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: x as u32,
                    y: y as u32,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &self.pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size.width * 4),
                rows_per_image: None,
            },
            size,
        );
    }

    fn create_texture(&self, device: &wgpu::Device, size: wgpu::Extent3d) -> Texture {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("debug panel texture"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // Not an sRGB format: egui does its colour maths in sRGB, and the
            // shader converts the result.
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("debug panel texture"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &texture.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        Texture {
            texture,
            bind_group,
        }
    }
}

/// The meshes with the area each may draw in. egui can also produce callbacks
/// for custom drawing and areas to erase. We use neither.
fn meshes(primitives: &[ClippedPrimitive]) -> impl Iterator<Item = (Rect, &Mesh)> {
    primitives.iter().filter_map(|item| match &item.primitive {
        Primitive::Mesh(mesh) => Some((item.clip_rect, mesh)),
        Primitive::Callback(_) | Primitive::Clear(_) => None,
    })
}

/// Adds the mesh's corners in the byte layout the GPU reads. `points` is the
/// size of the frame in egui's units.
fn push_vertices(bytes: &mut Vec<u8>, mesh: &Mesh, points: [f32; 2]) {
    for vertex in &mesh.vertices {
        // egui counts from the top left. The GPU counts from -1 to 1, with 1 at
        // the top.
        let x = vertex.pos.x / points[0] * 2.0 - 1.0;
        let y = 1.0 - vertex.pos.y / points[1] * 2.0;
        for number in [x, y, vertex.uv.x, vertex.uv.y] {
            bytes.extend_from_slice(&number.to_le_bytes());
        }
        bytes.extend_from_slice(&vertex.color.to_array());
    }
}

/// A GPU buffer that is replaced by a larger one when its contents outgrow it.
struct GrowingBuffer {
    label: &'static str,
    usage: wgpu::BufferUsages,
    bytes: Vec<u8>,
    buffer: Option<wgpu::Buffer>,
}

impl GrowingBuffer {
    fn new(label: &'static str, usage: wgpu::BufferUsages) -> Self {
        Self {
            label,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            bytes: Vec::new(),
            buffer: None,
        }
    }

    /// Sends `bytes` to the GPU. Returns `None` if there are none.
    fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> Option<&wgpu::Buffer> {
        if self.bytes.is_empty() {
            return None;
        }
        let needed = self.bytes.len() as u64;
        if self.buffer.as_ref().is_none_or(|old| old.size() < needed) {
            self.buffer = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(self.label),
                // Rounding up leaves room, so this happens rarely.
                size: needed.next_power_of_two(),
                usage: self.usage,
                mapped_at_creation: false,
            }));
        }
        let buffer = self.buffer.as_ref()?;
        queue.write_buffer(buffer, 0, &self.bytes);
        Some(buffer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Color32, epaint::Vertex, pos2};

    #[test]
    fn scissor_is_in_pixels() {
        let clip = Rect::from_min_max(pos2(10.0, 20.0), pos2(30.0, 60.0));
        let expected = Scissor {
            x: 15,
            y: 30,
            width: 30,
            height: 60,
        };
        assert_eq!(Scissor::new(clip, 1.5, 800, 600), Some(expected));
    }

    #[test]
    fn scissor_is_cut_to_the_frame() {
        let expected = Scissor {
            x: 0,
            y: 0,
            width: 800,
            height: 600,
        };
        assert_eq!(
            Scissor::new(Rect::EVERYTHING, 1.0, 800, 600),
            Some(expected)
        );
        let outside = Rect::from_min_max(pos2(900.0, 0.0), pos2(1000.0, 50.0));
        assert_eq!(Scissor::new(outside, 1.0, 800, 600), None);
    }

    #[test]
    fn vertices_have_the_layout_the_shader_expects() {
        let mesh = Mesh {
            vertices: vec![Vertex {
                pos: pos2(200.0, 0.0),
                uv: pos2(0.25, 0.75),
                color: Color32::from_rgb(1, 2, 3),
            }],
            ..Default::default()
        };
        let mut bytes = Vec::new();
        push_vertices(&mut bytes, &mesh, [400.0, 300.0]);
        let mut expected = Vec::new();
        for number in [0.0f32, 1.0, 0.25, 0.75] {
            expected.extend_from_slice(&number.to_le_bytes());
        }
        expected.extend_from_slice(&[1, 2, 3, 255]);
        assert_eq!(bytes, expected);
        assert_eq!(bytes.len(), VERTEX_BYTES);
    }
}
