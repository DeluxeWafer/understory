//! Smooth edges. The camera moves by less than a pixel every frame, so that it sees
//! something else at each edge, and every picture is blended with those before it
//! ("temporal antialiasing").

use platform::Frame;
use profiler::{Profiler, Stage};

use crate::{camera::Camera, scene::NEAR};

/// Colours of many frames together need more steps than a screen has.
pub(crate) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// Must match `Motion` in smooth.wgsl.
const MOTION_BYTES: usize = 7 * 16;

/// How much of every new picture counts. Less is smoother, but follows changes later.
const SHARE: f32 = 0.1;

/// After so many frames, the camera has been at all its places inside a pixel.
const PLACES: u32 = 16;

/// Metres. Who moves further from one frame to the next has jumped somewhere else.
const JUMP: f64 = 20.0;

/// Evenly spread numbers from 0 to 1: `number` in a system with this `base`, backwards.
/// ("Halton sequence")
fn spread(mut number: u32, base: u32) -> f32 {
    let (mut result, mut part) = (0.0, 1.0);
    while number > 0 {
        part /= base as f32;
        result += part * (number % base) as f32;
        number /= base;
    }
    result
}

/// How far to move the camera for a frame, in pixels: up to half of one each way.
fn within_pixel(frame: u32) -> [f32; 2] {
    let number = frame % PLACES + 1;
    [spread(number, 2) - 0.5, spread(number, 3) - 0.5]
}

/// How things on a picture have moved since the one before it.
#[derive(Clone, Copy, Debug)]
struct Motion {
    /// To the middle of the picture 1 m away, and from there to its right and upper edge.
    axes: [[f32; 3]; 3],
    /// From the last place of the camera to this one.
    moved: [f32; 3],
    /// Right, up and forward of the last picture, as in `View`.
    last: [[f32; 3]; 3],
}

impl Motion {
    fn new(last: &Camera, now: &Camera, aspect: f32) -> Self {
        let size = |camera: &Camera| {
            let to_top = (camera.vertical_fov * 0.5).tan();
            [to_top * aspect, to_top]
        };
        let (axes, [wide, tall]) = (now.axes(), size(now));
        let (last_axes, [last_wide, last_tall]) = (last.axes(), size(last));
        let [here, there] = [now, last].map(|camera| camera.position.metres());
        Self {
            axes: [
                axes.forward,
                axes.right.map(|part| part * wide),
                axes.up.map(|part| part * tall),
            ],
            moved: [0, 1, 2].map(|axis| (here[axis] - there[axis]) as f32),
            last: [
                last_axes.right.map(|part| part / last_wide),
                last_axes.up.map(|part| part / last_tall),
                last_axes.forward,
            ],
        }
    }

    fn is_jump(&self) -> bool {
        let far = self.moved.iter().map(|part| f64::from(*part).powi(2));
        far.sum::<f64>().sqrt() > JUMP
    }

    fn bytes(&self, share: f32) -> [u8; MOTION_BYTES] {
        let row = |[x, y, z]: [f32; 3], last: f32| [x, y, z, last].map(f32::to_le_bytes);
        let [forward, right, up] = self.axes;
        let [last_right, last_up, last_forward] = self.last;
        let rows = [
            row(forward, share),
            row(right, NEAR),
            row(up, 0.0),
            row(self.moved, 0.0),
            row(last_right, 0.0),
            row(last_up, 0.0),
            row(last_forward, 0.0),
        ];
        let mut bytes = [0; MOTION_BYTES];
        bytes.copy_from_slice(rows.as_flattened().as_flattened());
        bytes
    }
}

/// The pictures of earlier frames, all blended into one. There are two: one to look at and
/// one to draw on, and they swap every frame.
pub(crate) struct History {
    views: [wgpu::TextureView; 2],
    /// The first draws on the first picture and looks at the second.
    bind_groups: [wgpu::BindGroup; 2],
    /// What the last frame saw, once there is one.
    last: Option<(Camera, f32)>,
}

impl History {
    /// To draw each of the two on the screen.
    pub fn views(&self) -> &[wgpu::TextureView; 2] {
        &self.views
    }
}

pub(crate) struct Smoother {
    pipeline: wgpu::RenderPipeline,
    motion: wgpu::Buffer,
    frame: u32,
}

impl Smoother {
    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("smooth.wgsl"));
        Self {
            pipeline: device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("smooth edges"),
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
                    entry_point: Some("blend"),
                    compilation_options: Default::default(),
                    targets: &[Some(FORMAT.into())],
                }),
                multiview_mask: None,
                cache: None,
            }),
            motion: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("motion of the picture"),
                size: MOTION_BYTES as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            frame: 0,
        }
    }

    /// Goes on to the next frame: how far the camera moves for it, as a part of the
    /// picture's width and height from -1 to 1, and a number for noise that differs from
    /// frame to frame.
    pub fn next(&mut self, size: [u32; 2]) -> ([f32; 2], f32) {
        self.frame = self.frame.wrapping_add(1);
        let [x, y] = within_pixel(self.frame);
        let offset = [x * 2.0 / size[0] as f32, y * 2.0 / size[1] as f32];
        (offset, (self.frame % 64) as f32)
    }

    pub fn history(
        &self,
        device: &wgpu::Device,
        views: [wgpu::TextureView; 2],
        scene: &wgpu::TextureView,
        depth: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
    ) -> History {
        let bind = |other: &wgpu::TextureView| {
            let views = [scene, depth, other].map(wgpu::BindingResource::TextureView);
            let [scene, depth, other] = views;
            let resources = [
                self.motion.as_entire_binding(),
                scene,
                depth,
                other,
                wgpu::BindingResource::Sampler(sampler),
            ];
            let mut binding = 0;
            let entries = resources.map(|resource| {
                binding += 1;
                wgpu::BindGroupEntry {
                    binding: binding - 1,
                    resource,
                }
            });
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("smooth edges"),
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &entries,
            })
        };
        let bind_groups = [bind(&views[1]), bind(&views[0])];
        History {
            views,
            bind_groups,
            last: None,
        }
    }

    /// Blends the new picture with the earlier ones, and says which of the two has the
    /// result.
    pub fn draw(
        &self,
        frame: &mut Frame,
        history: &mut History,
        camera: &Camera,
        aspect: f32,
        profiler: &mut Profiler,
    ) -> usize {
        let last = history.last.replace((*camera, aspect));
        let (from, last_aspect) = last.unwrap_or((*camera, aspect));
        let motion = Motion::new(&from, camera, aspect);
        let is_new = last.is_none() || last_aspect != aspect || motion.is_jump();
        let share = if is_new { 1.0 } else { SHARE };
        frame
            .queue
            .write_buffer(&self.motion, 0, &motion.bytes(share));
        let which = self.frame as usize % 2;
        let mut pass = frame
            .encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("smooth edges"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &history.views[which],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        // Every pixel is about to be covered.
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: profiler.time_pass(Stage::PostProcessing),
                occlusion_query_set: None,
                multiview_mask: None,
            });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &history.bind_groups[which], &[]);
        pass.draw(0..3, 0..1);
        which
    }
}

#[cfg(test)]
mod tests {
    use ecs::WorldPosition;

    use super::*;

    fn camera(place: [f32; 3], yaw: f32, pitch: f32) -> Camera {
        Camera {
            position: WorldPosition::from_metres(5000, 0.0, 9000).translated(place),
            yaw,
            pitch,
            vertical_fov: 1.1,
        }
    }

    /// As `before` in smooth.wgsl.
    fn before(motion: &Motion, [u, v]: [f32; 2], depth: f32) -> [f32; 2] {
        let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let at = [u * 2.0 - 1.0, 1.0 - v * 2.0];
        let far = NEAR / depth.max(1e-7);
        let [forward, right, up] = motion.axes;
        let place = [0, 1, 2].map(|axis| {
            (forward[axis] + right[axis] * at[0] + up[axis] * at[1]) * far + motion.moved[axis]
        });
        let [last_right, last_up, last_forward] = motion.last;
        let ahead = dot(place, last_forward).max(1e-4);
        let last = [dot(place, last_right), dot(place, last_up)].map(|part| part / ahead);
        [(last[0] + 1.0) * 0.5, (1.0 - last[1]) * 0.5]
    }

    #[test]
    fn a_still_camera_finds_every_pixel_where_it_was() {
        let still = camera([1.0, 2.0, 3.0], 0.7, -0.2);
        let motion = Motion::new(&still, &still, 1.6);
        assert!(!motion.is_jump());
        for uv in [[0.5, 0.5], [0.01, 0.98], [0.9, 0.2]] {
            // From 10 cm to the sky.
            for depth in [1.0, 0.01, 1e-4, 0.0] {
                let last = before(&motion, uv, depth);
                let off = (last[0] - uv[0]).hypot(last[1] - uv[1]);
                // Less than a tenth of a pixel.
                assert!(off < 5e-5, "{uv:?} {depth} {last:?}");
            }
        }
    }

    #[test]
    fn a_moving_camera_finds_things_where_they_were() {
        let last = camera([0.0; 3], 0.0, 0.0);
        // It looks along -z, so this is 1 m to the right.
        let motion = Motion::new(&last, &camera([1.0, 0.0, 0.0], 0.0, 0.0), 1.0);
        let wide = 1.1f32.mul_add(0.5, 0.0).tan();
        // What is in the middle now, 10 m away, was to the right.
        let [x, y] = before(&motion, [0.5, 0.5], NEAR / 10.0);
        assert!((x - (0.5 + 0.05 / wide)).abs() < 1e-4 && (y - 0.5).abs() < 1e-5);
        // The sky hasn't moved.
        let [x, _] = before(&motion, [0.5, 0.5], 0.0);
        assert!((x - 0.5).abs() < 1e-5);
        // After turning left, what is in the middle was on the left before.
        let motion = Motion::new(&last, &camera([0.0; 3], 0.1, 0.0), 1.0);
        let [x, _] = before(&motion, [0.5, 0.5], 0.0);
        assert!((x - (0.5 - 0.1f32.tan() / wide / 2.0)).abs() < 1e-4, "{x}");
        assert!(Motion::new(&last, &camera([0.0, 0.0, 25.0], 0.0, 0.0), 1.0).is_jump());
    }

    #[test]
    fn the_camera_sees_all_parts_of_a_pixel_evenly() {
        let places: Vec<_> = (0..PLACES).map(within_pixel).collect();
        for axis in [0, 1] {
            let all = places.iter().map(|place| place[axis]);
            assert!(all.clone().all(|part| part.abs() <= 0.5));
            assert!((all.sum::<f32>() / PLACES as f32).abs() < 0.05);
        }
        // Four in every quarter, give or take one.
        for corner in 0..4 {
            let here = |place: &&[f32; 2]| {
                (place[0] >= 0.0) == (corner % 2 == 1) && (place[1] >= 0.0) == (corner > 1)
            };
            let count = places.iter().filter(here).count();
            assert!((3..=5).contains(&count), "{count}");
        }
    }
}
