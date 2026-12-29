//! A small map of how far away the furthest thing is in every part of the picture. Things that
//! are further away than that everywhere are hidden, and don't have to be drawn.
//!
//! It is made once per frame, from the depths of what is close to the camera. So it is never out
//! of date, and nothing can pop up late when the camera turns. The GPU keeps the answer to
//! itself: it only changes what gets drawn, and nothing in the world.

use profiler::{Profiler, Stage};
use wgpu::util::DeviceExt;

/// Must match furthest_data.wgsl.
const TEXEL: u32 = 4;
const LEVELS: u32 = 7;
/// So many of the finest texels become one of the coarsest, along each side.
const COARSEST: u32 = 1 << (LEVELS - 1);

/// Metres. Must match furthest_data.wgsl.
const NEAR_END: f32 = 30.0;

/// Which trees to look for.
#[derive(Clone, Copy)]
pub(crate) enum Turn<'a> {
    /// All in view, whether hidden or not.
    All,
    /// Only those that are so close that they hide many others.
    Near,
    /// The rest, but only what isn't hidden.
    Rest(&'a Hidden),
}

impl Turn<'_> {
    pub fn number(self) -> usize {
        match self {
            Self::All => 0,
            Self::Near => 1,
            Self::Rest(_) => 2,
        }
    }
}

/// The map for each pipeline that looks at it: for blocks of trees, for trees, and for
/// branches.
pub(crate) type Hidden = [wgpu::BindGroup; 3];

/// Pipelines for every [`Turn`], in the order of their numbers. Shaders without and with
/// hidden.wgsl.
pub(crate) fn for_turns(
    device: &wgpu::Device,
    [all, rest]: [&wgpu::ShaderModule; 2],
    name: &str,
) -> [wgpu::ComputePipeline; 3] {
    let near: &[_] = &[("near_end", f64::from(NEAR_END))];
    [(all, &[][..]), (all, near), (rest, &[])].map(|(module, constants)| {
        device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(name),
            layout: None,
            module,
            entry_point: Some(name),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants,
                ..Default::default()
            },
            cache: None,
        })
    })
}

/// How to make it.
pub(crate) struct FurthestMaker {
    first: wgpu::ComputePipeline,
    last: wgpu::ComputePipeline,
}

/// For pictures of one size.
pub(crate) struct Furthest {
    /// The size of the picture.
    pub size: wgpu::Buffer,
    pub map: wgpu::TextureView,
    first_group: wgpu::BindGroup,
    last_group: wgpu::BindGroup,
    /// Workgroups for the first and for the last levels.
    groups: [[u32; 2]; 2],
}

/// How many texels the finest level has. All levels are half as large as the one before without
/// a rest, so that every texel covers exactly four finer ones.
fn texels(size: [u32; 2]) -> [u32; 2] {
    size.map(|side| side.div_ceil(TEXEL).next_multiple_of(COARSEST))
}

impl FurthestMaker {
    pub fn new(device: &wgpu::Device) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("furthest"),
            source: wgpu::ShaderSource::Wgsl(
                concat!(
                    include_str!("furthest_data.wgsl"),
                    include_str!("furthest.wgsl")
                )
                .into(),
            ),
        });
        let pipeline = |name| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                layout: None,
                module: &shader,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            first: pipeline("first_levels"),
            last: pipeline("last_levels"),
        }
    }

    /// Makes room for one. `depths` are those of a picture of this size.
    pub fn room(
        &self,
        device: &wgpu::Device,
        size: [u32; 2],
        depths: &wgpu::TextureView,
    ) -> Furthest {
        let [width, height] = texels(size);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("furthest"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: LEVELS,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let level = |level| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let levels: Vec<_> = (0..LEVELS).map(level).collect();
        let bytes: Vec<u8> = [size[0], size[1], 0, 0]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect();
        let size = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("furthest size"),
            contents: &bytes,
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let group = |pipeline: &wgpu::ComputePipeline, from, others: &[(u32, _)]| {
            let written = (3..).zip(&levels[from..levels.len().min(from + 4)]);
            let entries: Vec<_> = (others.iter().copied().chain(written))
                .map(|(binding, view)| wgpu::BindGroupEntry {
                    binding,
                    resource: wgpu::BindingResource::TextureView(view),
                })
                .chain((from == 0).then(|| wgpu::BindGroupEntry {
                    binding: 0,
                    resource: size.as_entire_binding(),
                }))
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("furthest"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &entries,
            })
        };
        Furthest {
            first_group: group(&self.first, 0, &[(1, depths)]),
            last_group: group(&self.last, 4, &[(2, &levels[3])]),
            map: texture.create_view(&Default::default()),
            size,
            groups: [[width / 8, height / 8], [width / 64, height / 64]],
        }
    }

    /// Looks at everything drawn so far. In the same pass, others can use it right away.
    pub fn make(&self, pass: &mut wgpu::ComputePass, room: &Furthest) {
        let steps = [
            (&self.first, &room.first_group),
            (&self.last, &room.last_group),
        ];
        for ((pipeline, group), [x, y]) in steps.into_iter().zip(room.groups) {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(x, y, 1);
        }
    }
}

impl Furthest {
    /// What hidden.wgsl needs, for one of the pipelines that use it.
    pub fn group(
        &self,
        device: &wgpu::Device,
        pipeline: &wgpu::ComputePipeline,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("hidden"),
            layout: &pipeline.get_bind_group_layout(1),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.size.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&self.map),
                },
            ],
        })
    }
}

/// Starts to choose what the camera sees.
pub(crate) fn start<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    profiler: &mut Profiler,
) -> wgpu::ComputePass<'a> {
    encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
        label: Some("choose trees"),
        timestamp_writes: profiler.time_compute_pass(Stage::Culling),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_texel_covers_four_finer_ones_and_all_of_the_picture() {
        for size in [[1920, 1080], [1574, 885], [960, 600], [1, 1], [3840, 2160]] {
            let finest = texels(size);
            for (texels, pixels) in finest.into_iter().zip(size) {
                assert!(texels * TEXEL >= pixels);
                assert_eq!(texels % COARSEST, 0, "{size:?}");
            }
        }
    }

    #[test]
    fn the_shaders_have_the_same_numbers() {
        let data = include_str!("furthest_data.wgsl");
        assert!(data.contains(&format!("const TEXEL = {TEXEL}u;")));
        assert!(data.contains(&format!("const COARSEST = {}u;", LEVELS - 1)));
        assert!(data.contains(&format!("const NEAR_END = {NEAR_END:?};")));
    }

    /// What `is_hidden` in hidden.wgsl does along one side of the picture: from where to where a
    /// box can be, given its middle and reach before dividing by the distance.
    fn span(middle: f32, reach: f32, near: f32, far: f32) -> [f32; 2] {
        let [low, high] = [middle - reach, middle + reach];
        [
            low / if low < 0.0 { near } else { far },
            high / if high > 0.0 { near } else { far },
        ]
    }

    #[test]
    fn a_box_never_shows_outside_of_its_span() {
        for middle in [-30.0, -2.0, 0.0, 1.0, 45.0] {
            for reach in [0.5, 4.0] {
                let [near, far] = [10.0, 14.0];
                let [least, most] = span(middle, reach, near, far);
                for along in 0..=10 {
                    for deep in 0..=10 {
                        let x = middle + reach * (along as f32 / 5.0 - 1.0);
                        let at = x / (near + (far - near) * deep as f32 / 10.0);
                        assert!(at >= least - 1e-5 && at <= most + 1e-5, "{middle} {at}");
                    }
                }
            }
        }
    }
}
