//! The sky: what it looks like, and the light it gives. Both come from one formula for the
//! colour in every direction, so what lights the shade is the sky that one sees.
//!
//! It stands still for now, like the sun. So what it gives to a surface is worked out once
//! for a few directions, and shaders blend those by which way the surface faces.

use profiler::{Profiler, Stage};

use crate::{
    LinearColor,
    camera::Camera,
    scene::{DEPTH_FORMAT, Target},
    shadows::TO_SUN,
};

type Color = [f32; 3];

/// Straight up. Must match sky.wgsl.
const ZENITH: Color = [0.096, 0.16, 0.334];
/// Added around the sun. Must match sky.wgsl.
const GLOW: Color = [0.71, 0.78, 0.82];
/// Must match `SUNLIGHT` in shared.wgsl.
pub(crate) const SUNLIGHT: Color = [2.0, 1.85, 1.52];
/// What sunlit leaves send down to where they hide all of the sky. Must match shadows.wgsl.
pub(crate) const LEAVES: Color = [0.058, 0.07, 0.033];
/// How much light the ground and low plants throw back, on average. A guess, between the
/// colours in ground.wgsl.
const GROUND: Color = [0.05, 0.055, 0.03];

/// What the shader calls `Sky`.
pub(crate) const SKY_BYTES: usize = 64;

/// The colour of the sky in a direction that is 1 long. Must match sky.wgsl.
fn color(horizon: Color, direction: [f32; 3]) -> Color {
    let low = (1.0 - direction[1].max(0.0)).powi(3);
    let to_sun: f32 = (0..3).map(|i| direction[i] * TO_SUN[i]).sum();
    let glow = to_sun.max(0.0).powi(8) * (1.0 - low);
    std::array::from_fn(|i| ZENITH[i] * (1.0 - low) + horizon[i] * low + GLOW[i] * glow)
}

/// The light that a white surface facing `normal` throws back, from the sky above and the
/// ground below. 1 is as bright as a sky that is 1 everywhere.
fn on_surface(horizon: Color, ground: Color, normal: [f32; 3]) -> Color {
    const RINGS: usize = 32;
    const PARTS: usize = 48;
    let mut sum = [0.0; 3];
    for ring in 0..RINGS {
        // Equal steps of the height are equal parts of a ball.
        let y = (ring as f32 + 0.5) / RINGS as f32 * 2.0 - 1.0;
        let flat = (1.0 - y * y).sqrt();
        for part in 0..PARTS {
            let (sin, cos) = (part as f32 / PARTS as f32 * std::f32::consts::TAU).sin_cos();
            let direction = [flat * cos, y, flat * sin];
            let facing: f32 = (0..3).map(|i| direction[i] * normal[i]).sum();
            let seen = if y > 0.0 {
                color(horizon, direction)
            } else {
                ground
            };
            for (sum, seen) in sum.iter_mut().zip(seen) {
                *sum += seen * facing.max(0.0);
            }
        }
    }
    sum.map(|sum| sum * 4.0 / (RINGS * PARTS) as f32)
}

/// The light on a surface, as five colours: what it gets in any case, what to multiply with
/// the height of its normal and with the square of that, with how much it faces the
/// sun's side, and with that times the height. See `sky_light` in shadows.wgsl.
fn parts(horizon: Color) -> [Color; 5] {
    let up = on_surface(horizon, [0.0; 3], [0.0, 1.0, 0.0]);
    let ground = std::array::from_fn(|i| GROUND[i] * (SUNLIGHT[i] * TO_SUN[1] + up[i]));
    let light = |normal| on_surface(horizon, ground, normal);
    let down = light([0.0, -1.0, 0.0]);
    let [x, z] = sunward();
    let towards = light([x, 0.0, z]);
    let away = light([-x, 0.0, -z]);
    let beside = light([-z, 0.0, x]);
    let half = 0.5f32.sqrt();
    let up_towards = light([x * half, half, z * half]);
    let up_away = light([-x * half, half, -z * half]);
    let part = |part: &dyn Fn(usize) -> f32| std::array::from_fn(part);
    let aside: Color = part(&|i| (towards[i] - away[i]) * 0.5);
    let level: Color = part(&|i| (towards[i] + away[i]) * 0.25 + beside[i] * 0.5);
    [
        level,
        part(&|i| (up[i] - down[i]) * 0.5),
        part(&|i| (up[i] + down[i]) * 0.5 - level[i]),
        aside,
        // What is still missing halfway up, on the sun's side more than on the other.
        part(&|i| up_towards[i] - up_away[i] - aside[i] * 2.0 * half),
    ]
}

/// Along the ground to below the sun, 1 long.
fn sunward() -> [f32; 2] {
    let flat = TO_SUN[0].hypot(TO_SUN[2]);
    [TO_SUN[0], TO_SUN[2]].map(|part| part / flat)
}

/// The light of the sky, worked out again only when its colour changes.
#[derive(Default)]
pub(crate) struct SkyLight {
    known: Option<(LinearColor, [Color; 5])>,
}

impl SkyLight {
    /// For `light` in shadows.wgsl.
    pub fn parts(&mut self, horizon: LinearColor) -> [Color; 5] {
        match self.known {
            Some((color, parts)) if color == horizon => parts,
            _ => {
                let parts = parts(as_color(horizon));
                self.known = Some((horizon, parts));
                parts
            }
        }
    }
}

/// What the sky gives to something that has no sides, such as a drop of mist: the average
/// over all of them.
pub(crate) fn from_all_sides(parts: &[Color; 5]) -> Color {
    // The square of the height of a normal is a third on average.
    std::array::from_fn(|i| parts[0][i] + parts[2][i] / 3.0)
}

/// The same for level ground.
pub(crate) fn sky_on_ground(parts: &[Color; 5]) -> Color {
    std::array::from_fn(|i| parts[0][i] + parts[1][i] + parts[2][i])
}

fn as_color(color: LinearColor) -> Color {
    [color.r, color.g, color.b].map(|part| part as f32)
}

pub(crate) struct SkyRenderer {
    settings: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    pipeline: wgpu::RenderPipeline,
}

impl SkyRenderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("sky.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            // Only where nothing has been drawn: everything else is closer.
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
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
        let settings = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sky"),
            size: SKY_BYTES as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            bind_group: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("sky"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: settings.as_entire_binding(),
                }],
            }),
            settings,
            pipeline,
        }
    }

    /// Fills what is still empty. Call it after everything solid.
    pub fn draw(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &Target,
        horizon: LinearColor,
        (camera, aspect): (&Camera, f32),
        profiler: &mut Profiler,
    ) {
        let _zone = profiler::zone!("sky");
        let axes = camera.axes();
        let to_top = (camera.vertical_fov * 0.5).tan();
        let rows = [
            axes.forward,
            axes.right.map(|part| part * to_top * aspect),
            axes.up.map(|part| part * to_top),
            as_color(horizon),
        ]
        .map(|[x, y, z]| [x, y, z, 0.0].map(f32::to_le_bytes));
        queue.write_buffer(&self.settings, 0, rows.as_flattened().as_flattened());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sky"),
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
            timestamp_writes: profiler.time_pass(Stage::LightingSkyFog),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As in the game.
    const HORIZON: Color = [0.381, 0.479, 0.631];

    /// As `sky_light` in shadows.wgsl, for hard surfaces without anything around them.
    fn blended(parts: &[Color; 5], normal: [f32; 3]) -> Color {
        let [x, z] = sunward();
        let [_, y, _] = normal;
        let side = normal[0] * x + normal[2] * z;
        std::array::from_fn(|i| {
            parts[0][i]
                + parts[1][i] * y
                + parts[2][i] * y * y
                + parts[3][i] * side
                + parts[4][i] * y * side
        })
    }

    #[test]
    fn five_colours_are_enough_for_every_direction() {
        let parts = parts(HORIZON);
        let up = blended(&parts, [0.0, 1.0, 0.0]);
        let ground = std::array::from_fn(|i| GROUND[i] * (SUNLIGHT[i] * TO_SUN[1] + up[i]));
        for number in 0..60 {
            let y = (number as f32 + 0.5) / 30.0 - 1.0;
            let (sin, cos) = (number as f32 * 2.4).sin_cos();
            let flat = (1.0 - y * y).sqrt();
            let normal = [flat * cos, y, flat * sin];
            let exact = on_surface(HORIZON, ground, normal);
            for (a, b) in blended(&parts, normal).into_iter().zip(exact) {
                assert!((a - b).abs() < 0.02, "{normal:?}: {a} {b}");
            }
        }
    }

    /// The real one gives roughly 10 to 20% of all light on level ground when it is clear,
    /// and more when the sun is low.
    #[test]
    fn the_sky_gives_a_small_part_of_all_light_and_it_is_blue() {
        let sky = blended(&parts(HORIZON), [0.0, 1.0, 0.0]);
        println!("the sky on level ground: {sky:.3?}");
        let share = sky[1] / (sky[1] + SUNLIGHT[1] * TO_SUN[1]);
        assert!((0.12..0.27).contains(&share), "{share}");
        assert!(sky[0] < sky[1] && sky[1] < sky[2]);
        let sun = SUNLIGHT[2] / SUNLIGHT[0];
        assert!(sky[2] / sky[0] > 2.0 * sun, "{sky:?}");
    }

    #[test]
    fn the_horizon_has_the_colour_of_the_haze() {
        for number in 0..8 {
            let (sin, cos) = (number as f32 * 0.8).sin_cos();
            assert_eq!(color(HORIZON, [cos, 0.0, sin]), HORIZON);
        }
        assert!(color(HORIZON, TO_SUN)[0] > color(HORIZON, [-0.64, 0.533, -0.554])[0] * 1.5);
    }

    #[test]
    fn the_shaders_have_the_same_numbers() {
        let shader = include_str!("sky.wgsl");
        let line = |name, [r, g, b]: Color| format!("const {name} = vec3f({r}, {g}, {b});");
        assert!(shader.contains(&line("ZENITH", ZENITH)));
        assert!(shader.contains(&line("GLOW", GLOW)));
        let [x, y, z] = TO_SUN;
        let sun = format!("const TO_SUN = vec3f({x:.4}, {y:.4}, {z:.4});");
        assert!(shader.contains(&sun));
        let [r, g, b] = SUNLIGHT;
        let light = format!("const SUNLIGHT = vec3f({r:.1}, {g}, {b});");
        assert!(include_str!("shared.wgsl").contains(&light));
        assert!(include_str!("shadows.wgsl").contains(&line("LEAVES", LEAVES)));
    }
}
