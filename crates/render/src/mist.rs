//! Haze and mist that shadows show in: shafts of light. See mist.wgsl.

use profiler::{Profiler, Stage};

use crate::{camera::Camera, clear::LinearColor, target::NEAR};

/// What `gather` in mist.wgsl writes.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// Must match `Mist` in mist.wgsl.
pub(crate) const MIST_BYTES: usize = 5 * 16;

/// Must match `HAZE_DISTANCE` in shared.wgsl.
const HAZE_DISTANCE: f32 = 9000.0;

/// Black things in the distance stop being visible once only 2% of the contrast is left,
/// and this is the logarithm of that. ("Koschmieder's law")
const CONTRAST: f32 = 3.912;

/// Fog that is denser than this is rare. Without a limit, it would get denser and denser
/// on the way down into a deep valley.
const SHORTEST_VIEW: f32 = 30.0;

/// Mist that collects in valleys, on top of the usual haze.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mist {
    /// How far one can see through mist and haze together, in metres.
    pub visibility: f32,
    /// At which height that is so, in metres above the sea. Further down there is more.
    pub at_height: f32,
    /// Going up so many metres leaves 37% of the mist.
    pub thins_out: f32,
}

impl Mist {
    /// How far one can see through the usual haze. No more than that is possible.
    pub const CLEAREST: f32 = CONTRAST * HAZE_DISTANCE;

    /// How much light the mist takes away per metre at a height, without the haze.
    fn density(&self, height: f32) -> f32 {
        let there = (CONTRAST / self.visibility - 1.0 / HAZE_DISTANCE).max(0.0);
        let here = there * ((self.at_height - height) / self.thins_out).min(50.0).exp();
        here.min(CONTRAST / SHORTEST_VIEW)
    }

    fn bytes(
        &self,
        camera: &Camera,
        aspect: f32,
        haze: LinearColor,
        sky: [f32; 3],
    ) -> [u8; MIST_BYTES] {
        let to_top = (camera.vertical_fov * 0.5).tan();
        let axes = camera.axes();
        let [_, height, _] = camera.position.metres();
        let row = |[x, y, z]: [f32; 3], last: f32| [x, y, z, last].map(f32::to_le_bytes);
        let rows = [
            row(axes.forward, NEAR),
            row(
                axes.right.map(|part| part * to_top * aspect),
                self.density(height as f32),
            ),
            row(axes.up.map(|part| part * to_top), self.thins_out),
            row([haze.r, haze.g, haze.b].map(|part| part as f32), 0.0),
            row(sky, 0.0),
        ];
        let mut bytes = [0; MIST_BYTES];
        bytes.copy_from_slice(rows.as_flattened().as_flattened());
        bytes
    }
}

/// What is replaced when the resolution changes.
pub(crate) struct MistImage {
    view: wgpu::TextureView,
    settings: wgpu::BindGroup,
    gathered: wgpu::BindGroup,
}

pub(crate) struct MistRenderer {
    settings: wgpu::Buffer,
    settings_layout: wgpu::BindGroupLayout,
    gathered_layout: wgpu::BindGroupLayout,
    gather: wgpu::RenderPipeline,
    show: wgpu::RenderPipeline,
}

impl MistRenderer {
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        shadows: &wgpu::BindGroupLayout,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("mist"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(
                    include_str!("shared.wgsl"),
                    include_str!("shadows.wgsl"),
                    include_str!("mist.wgsl")
                )
                .into(),
            ),
        });
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let uniform = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let texture = |sample_type| wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let settings_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mist"),
            entries: &[
                entry(0, uniform),
                entry(1, uniform),
                entry(2, texture(wgpu::TextureSampleType::Depth)),
            ],
        });
        let gathered_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("light in the mist"),
            entries: &[entry(
                0,
                texture(wgpu::TextureSampleType::Float { filterable: false }),
            )],
        });
        let pipeline = |name, layouts: &[Option<&wgpu::BindGroupLayout>], target| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(name),
                layout: Some(
                    &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some(name),
                        bind_group_layouts: layouts,
                        immediate_size: 0,
                    }),
                ),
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
                    entry_point: Some(name),
                    compilation_options: Default::default(),
                    targets: &[Some(target)],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let over_the_picture = wgpu::ColorTargetState {
            format,
            blend: Some(wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::SrcAlpha,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent::REPLACE,
            }),
            write_mask: wgpu::ColorWrites::COLOR,
        };
        Self {
            gather: pipeline(
                "gather",
                &[Some(&settings_layout), None, Some(shadows)],
                FORMAT.into(),
            ),
            show: pipeline(
                "show",
                &[Some(&settings_layout), Some(&gathered_layout)],
                over_the_picture,
            ),
            settings: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("mist"),
                size: MIST_BYTES as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            settings_layout,
            gathered_layout,
        }
    }

    /// `size` and `depth` are those of the whole picture, and `view` is the camera's: see
    /// `Terrain::view_buffers`.
    pub fn image(
        &self,
        device: &wgpu::Device,
        size: [u32; 2],
        depth: &wgpu::TextureView,
        view: &wgpu::Buffer,
    ) -> MistImage {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("light in the mist"),
            size: wgpu::Extent3d {
                width: size[0].div_ceil(2),
                height: size[1].div_ceil(2),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let gathered = texture.create_view(&Default::default());
        let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        MistImage {
            settings: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("mist"),
                layout: &self.settings_layout,
                entries: &[
                    entry(0, view.as_entire_binding()),
                    entry(1, self.settings.as_entire_binding()),
                    entry(2, wgpu::BindingResource::TextureView(depth)),
                ],
            }),
            gathered: device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("light in the mist"),
                layout: &self.gathered_layout,
                entries: &[entry(0, wgpu::BindingResource::TextureView(&gathered))],
            }),
            view: gathered,
        }
    }

    /// Puts haze and mist over a finished picture that has none yet.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        image: &MistImage,
        picture: &wgpu::TextureView,
        shadows: &wgpu::BindGroup,
        (mist, haze, sky): (&Mist, LinearColor, [f32; 3]),
        (camera, aspect): (&Camera, f32),
        profiler: &mut Profiler,
    ) {
        let _zone = profiler::zone!("mist");
        let bytes = mist.bytes(camera, aspect, haze, sky);
        queue.write_buffer(&self.settings, 0, &bytes);
        let mut draw = |label, view, load, pipeline, others: [Option<&wgpu::BindGroup>; 2]| {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: profiler.time_pass(Stage::LightingSkyFog),
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &image.settings, &[]);
            for (number, group) in (1..).zip(others) {
                if let Some(group) = group {
                    pass.set_bind_group(number, group, &[]);
                }
            }
            pass.draw(0..3, 0..1);
        };
        // Every pixel is about to be covered.
        let empty = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
        draw(
            "light in the mist",
            &image.view,
            empty,
            &self.gather,
            [None, Some(shadows)],
        );
        let gathered = [Some(&image.gathered), None];
        draw("mist", picture, wgpu::LoadOp::Load, &self.show, gathered);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORWARD: f32 = 0.75;
    const MORNING: Mist = Mist {
        visibility: 800.0,
        at_height: 700.0,
        thins_out: 100.0,
    };

    /// As in mist.wgsl.
    fn scattered(cosine: f32) -> f32 {
        let g = FORWARD;
        (1.0 - g * g) / (1.0 + g * g - 2.0 * g * cosine).powf(1.5)
    }

    /// As in mist.wgsl.
    fn in_the_way(mist: &Mist, height: f32, away: f32, rise: f32) -> [f32; 2] {
        let up = (away * rise / mist.thins_out).max(-50.0);
        let average = if up.abs() > 0.02 {
            (1.0 - (-up).exp()) / up
        } else {
            1.0 - up * (0.5 - up / 6.0)
        };
        let all = (mist.density(height) * away * average).min(1e6);
        [all, all + away / HAZE_DISTANCE]
    }

    /// The steps of `gather` in mist.wgsl: how much light each scatters, and which part of
    /// it comes from mist.
    fn steps(mist: &Mist, away: f32, rise: f32) -> Vec<[f32; 2]> {
        let near_end = away
            .min(1000.0)
            .min(3.0 / (mist.density(700.0) + 1.0 / HAZE_DISTANCE));
        let near = (1..=8).map(|number| near_end * (number as f32 / 8.0).powi(2));
        let far = (1..=2).map(|number| near_end * (away / near_end).powf(number as f32 / 2.0));
        let mut before = [0.0f32; 2];
        near.chain(far)
            .map(|to_here| {
                let after = in_the_way(mist, 700.0, to_here, rise);
                let light = (-before[1]).exp() - (-after[1]).exp();
                let part = (after[0] - before[0]) / (after[1] - before[1]).max(1e-9);
                let part = part.clamp(0.0, 1.0);
                before = after;
                [light, part]
            })
            .collect()
    }

    #[test]
    fn the_shader_has_the_same_numbers() {
        let mist = include_str!("mist.wgsl");
        assert!(mist.contains(&format!("const FORWARD = {FORWARD};")));
        assert!(mist.contains("const STEPS = 8;") && mist.contains("const FAR_STEPS = 2;"));
        let haze = format!("const HAZE_DISTANCE = {HAZE_DISTANCE:.1};");
        assert!(include_str!("shared.wgsl").contains(&haze));
    }

    #[test]
    fn mist_scatters_light_somewhere_else_but_loses_none() {
        // The average over all directions: every ring around the sun counts by its size,
        // and those are equal for equal steps of the cosine.
        let rings = 200_000;
        let all = (0..rings).map(|ring| (ring as f32 + 0.5) / rings as f32 * 2.0 - 1.0);
        let mean = all.map(|cosine| f64::from(scattered(cosine))).sum::<f64>() / f64::from(rings);
        assert!((mean - 1.0).abs() < 1e-3, "{mean}");
        // Far more goes on than back.
        assert!(scattered(1.0) > 100.0 * scattered(-1.0));
    }

    #[test]
    fn at_the_limit_of_visibility_2_percent_of_the_contrast_are_left() {
        for visibility in [200.0, 1000.0, 20_000.0] {
            let mist = Mist {
                visibility,
                ..MORNING
            };
            let [_, all] = in_the_way(&mist, mist.at_height, visibility, 0.0);
            assert!(((-all).exp() - 0.02).abs() < 1e-4, "{visibility}");
        }
    }

    #[test]
    fn the_clearest_air_is_the_haze_that_lit_draws() {
        let mist = Mist {
            visibility: Mist::CLEAREST,
            ..MORNING
        };
        for away in [5.0, 300.0, 8000.0] {
            let [mist, all] = in_the_way(&mist, 400.0, away, -0.1);
            assert!(mist < 1e-6);
            assert!(((-all).exp() - (-away / HAZE_DISTANCE).exp()).abs() < 1e-5);
        }
    }

    #[test]
    fn the_formula_is_the_sum_over_the_way() {
        for (away, rise) in [(400.0f32, 0.0f32), (900.0, 0.4), (500.0, -0.3), (3.0, 0.01)] {
            let parts = 20_000;
            let step = away / parts as f32;
            let sum: f64 = (0..parts)
                .map(|part| (part as f32 + 0.5) * step * rise)
                .map(|up| f64::from(MORNING.density(650.0 + up) * step))
                .sum();
            let [mist, _] = in_the_way(&MORNING, 650.0, away, rise);
            assert!((f64::from(mist) / sum - 1.0).abs() < 1e-3, "{mist} {sum}");
        }
    }

    #[test]
    fn without_shadows_the_steps_add_up_to_all_haze() {
        for (away, rise) in [(2.0, 0.0), (90.0, -0.5), (5000.0, 0.02), (40_000.0, 0.7)] {
            let steps = steps(&MORNING, away, rise);
            let sum: f32 = steps.iter().map(|[light, _]| light).sum();
            let [_, all] = in_the_way(&MORNING, 700.0, away, rise);
            assert!((sum - (1.0 - (-all).exp())).abs() < 1e-5, "{sum}");
            for [light, part] in steps {
                assert!(light >= 0.0 && (0.0..=1.0001).contains(&part));
            }
        }
    }

    #[test]
    fn a_hair_further_away_is_never_much_more_mist() {
        // On GPUs, the last steps can end a rounding mistake apart. When the formula jumped
        // there, single pixels at the horizon turned black.
        for number in 1..100_000 {
            let (away, rise) = (30.0, number as f32 * 1e-6);
            let [here, _] = in_the_way(&MORNING, 700.0, away, rise);
            let [there, _] = in_the_way(&MORNING, 700.0, away * (1.0 + 2e-7), rise);
            assert!((there - here).abs() < here * 1e-5, "{rise} {here} {there}");
        }
    }

    #[test]
    fn valleys_have_more_mist_but_not_endlessly() {
        assert!(MORNING.density(600.0) > 2.5 * MORNING.density(700.0));
        assert!(MORNING.density(1200.0) < 0.01 * MORNING.density(700.0));
        assert_eq!(MORNING.density(-9000.0), CONTRAST / SHORTEST_VIEW);
    }
}
