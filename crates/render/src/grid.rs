//! A flat ground with grid lines every 1 m and every 100 m, for finding your
//! way until there is terrain.

use profiler::{Profiler, Stage};

use crate::{
    camera::Camera,
    scene::{DEPTH_FORMAT, NEAR, Target},
};

/// The distance after which all lines repeat. The camera's place within one
/// repeat is all the GPU needs, and that is a small number.
const REPEAT_METRES: u32 = 100;

/// Four groups of four f32. Must match `View` in grid.wgsl.
const VIEW_BYTES: usize = 4 * 4 * 4;

pub struct Grid {
    pipeline: wgpu::RenderPipeline,
    view: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
}

impl Grid {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("grid.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("grid"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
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
        let view = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("grid view"),
            size: VIEW_BYTES as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("grid"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: view.as_entire_binding(),
            }],
        });
        Self {
            pipeline,
            view,
            bind_group,
        }
    }

    /// Counted as terrain, which will take its place. `aspect` is the width of
    /// the finished picture divided by its height.
    pub fn draw(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        queue: &wgpu::Queue,
        target: &Target,
        camera: &Camera,
        aspect: f32,
        profiler: &mut Profiler,
    ) {
        let _zone = profiler::zone!("grid");
        let view = view_numbers(camera, aspect, target.size);
        let mut bytes = [0; VIEW_BYTES];
        let (slots, _) = bytes.as_chunks_mut();
        for (slot, number) in slots.iter_mut().zip(view.as_flattened()) {
            *slot = number.to_le_bytes();
        }
        queue.write_buffer(&self.view, 0, &bytes);

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("grid"),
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
        pass.draw(0..3, 0..1);
    }
}

/// The contents of `View` in grid.wgsl.
fn view_numbers(camera: &Camera, aspect: f32, size: [u32; 2]) -> [[f32; 4]; 4] {
    let axes = camera.axes();
    // One metre in front of the camera, this is how far it is from the centre
    // of the picture to its top.
    let to_top = (camera.vertical_fov * 0.5).tan();
    let [right_x, right_y, right_z] = axes.right.map(|number| number * to_top * aspect);
    let [up_x, up_y, up_z] = axes.up.map(|number| number * to_top);
    let [forward_x, forward_y, forward_z] = axes.forward;
    let [_, height, _] = camera.position.local();
    let [phase_x, phase_z] = camera.position.phase(REPEAT_METRES);
    let [width_px, height_px] = size.map(|length| length as f32);
    [
        [right_x, right_y, right_z, height],
        [up_x, up_y, up_z, NEAR],
        [forward_x, forward_y, forward_z, 0.0],
        [width_px, height_px, phase_x, phase_z],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecs::WorldPosition;

    fn camera(position: WorldPosition) -> Camera {
        Camera {
            position,
            yaw: 0.7,
            pitch: -0.2,
            vertical_fov: 1.0,
        }
    }

    #[test]
    fn the_gpu_gets_the_same_numbers_everywhere_in_the_world() {
        let numbers = |x, z| {
            let camera = camera(WorldPosition::from_metres(x, 1.7, z));
            view_numbers(&camera, 1.5, [960, 600])
        };
        assert_eq!(numbers(0, 0), numbers(15_000, 15_000));
        assert_eq!(numbers(42, 0), numbers(14_942, 15_000));
    }

    #[test]
    fn edges_of_the_picture_match_the_field_of_view() {
        let mut camera = camera(WorldPosition::from_metres(0, 1.7, 0));
        camera.vertical_fov = std::f32::consts::FRAC_PI_2;
        let [right, up, ..] = view_numbers(&camera, 1.5, [960, 600]);
        let length = |[x, y, z, _]: [f32; 4]| (x * x + y * y + z * z).sqrt();
        // At 90 degrees the top is as far from the centre as the picture is.
        assert!((length(up) - 1.0).abs() < 1e-6);
        assert!((length(right) - 1.5).abs() < 1e-6);
    }
}
