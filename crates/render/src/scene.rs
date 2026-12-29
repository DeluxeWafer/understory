//! Draws the world, at the window's resolution or another one.

use platform::{Frame, Setup};
use profiler::{Profiler, Stage};

use crate::{
    LinearColor,
    blanket::Blanket,
    camera::Camera,
    clear::clear,
    exposure::{self, Exposure, TONE_BYTES, light_around},
    forest_data::{Detail, Seen},
    furthest::{self, Furthest, FurthestMaker, Hidden, Turn},
    ground_pictures::{GroundPictures, GroundTextures},
    mist::{Mist, MistImage, MistRenderer},
    shadows::{MAX_MAPS, ShadowMaps, Shadows},
    sky::{SkyLight, SkyRenderer, from_all_sides, sky_on_ground},
    smooth::{self, History, Smoother},
    terrain::{Ground, Look, Overlay, Terrain, View},
    trees::{self, Forest, Trees},
};

/// The distance in metres that gets a depth of 1. Anything closer to the camera
/// than this can't be drawn.
///
/// A depth buffer stores a depth for every pixel, so that near things cover far
/// ones. Ours stores `NEAR / distance`: 1 up close, falling towards 0 at an
/// infinite distance. This is called reversed depth, because the usual order is
/// 0 up close and 1 far away. An f32 has its finest steps near 0, and dividing
/// by the distance squeezes far things together. Putting far at 0 makes the two
/// cancel out, so that depth is about equally precise, relative to the
/// distance, from 10 cm to beyond 15 km.
pub(crate) const NEAR: f32 = 0.1;

pub(crate) const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// For ground and trees when the mist brings the haze: see `lit` in shared.wgsl.
const NO_HAZE: LinearColor = LinearColor {
    r: -1.0,
    g: -1.0,
    b: -1.0,
};

/// How many pixels the scene is drawn with. The debug panels and frame graph
/// always use the window's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolution {
    /// The same as the window.
    Window,
    /// This many hundredths of the window's width and height, then stretched to fill it.
    Part(u32),
    /// This width and height, then stretched to fill the window.
    Fixed(u32, u32),
}

/// Everything there is to draw.
pub struct Scene<'a> {
    pub camera: Camera,
    /// The colour of the sky at the horizon, and what far away ground fades to. The rest of
    /// the sky and its light follow from it: see sky.rs.
    pub background: LinearColor,
    pub resolution: Resolution,
    /// The picture's width divided by its height. `None` for the window's own.
    pub aspect: Option<f32>,
    /// `None` until the world has been made. Has to be the same every time
    /// after that.
    pub ground: Option<Ground<'a>>,
    /// Whether to draw lines on the ground every 1 m and every 100 m.
    pub grid_lines: bool,
    /// Colours to show on the ground instead of its own.
    pub overlay: Option<Overlay<'a>>,
    /// What the ground looks like close to the camera. `None` until they have been made:
    /// it has only its colours then.
    pub ground_pictures: Option<&'a GroundPictures>,
    /// Only drawn together with the ground.
    pub forest: Option<Forest<'a>>,
    /// Trees below those of `forest`, which are only there around the camera, because nobody
    /// can see them from far away. With the same models, they need little memory. They can be
    /// replaced while the camera moves.
    pub undergrowth: Option<Forest<'a>>,
    /// What lies and grows on the ground around the camera: many small things, which
    /// can be replaced while the camera moves. See [`ForestData::with_trees`].
    ///
    /// [`ForestData::with_trees`]: crate::ForestData::with_trees
    pub floor: Option<Forest<'a>>,
    /// A layer of litter on the ground around the camera. Only drawn together with the ground.
    pub blanket: Option<Blanket<'a>>,
    /// `None` for a sun that shines through everything.
    pub shadows: Option<Shadows>,
    /// Mist, and shafts of light where shadows fall through it. `None` for only the usual
    /// haze, which costs nothing and has no shadows.
    pub mist: Option<Mist>,
    /// Whether to leave out trees and branches that are behind others. The picture is the same
    /// either way.
    pub skip_hidden: bool,
    /// Whether to smooth edges, by blending every picture with those before it.
    pub smooth: bool,
    /// Makes the picture as bright as for eyes that are used to the light there. `None` shows
    /// light as it is, and cuts off what is too bright.
    pub exposure: Option<Exposure>,
}

/// Light can be far brighter than white on a screen, and far darker than the darkest step that
/// one shows. So the world is drawn with more steps, and only the finished picture gets those
/// of a screen: see exposure.rs.
const LIGHT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// The images a pass draws to.
pub(crate) struct Target<'a> {
    pub color: &'a wgpu::TextureView,
    pub depth: &'a wgpu::TextureView,
    /// What to look at while drawing: see shadows.wgsl.
    pub shadows: &'a wgpu::BindGroup,
    /// The pictures in ground.wgsl.
    pub ground: &'a wgpu::BindGroup,
}

/// Images that are replaced when the resolution changes.
struct Images {
    resolution: Resolution,
    size: [u32; 2],
    depth: wgpu::TextureView,
    /// What is hidden, and for the undergrowth and the trees how to look at it.
    furthest: (Furthest, [Hidden; 2]),
    scene: SceneImage,
    /// Only for smooth edges, and how to draw both of its pictures.
    history: Option<(History, [wgpu::BindGroup; 2])>,
    mist: Option<MistImage>,
}

struct SceneImage {
    view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
}

pub struct SceneRenderer {
    terrain: Terrain,
    trees: Trees,
    /// The same renderer, for `Scene::undergrowth` and `Scene::floor`.
    undergrowth: Trees,
    floor: Trees,
    shadows: ShadowMaps,
    mist: MistRenderer,
    sky: SkyRenderer,
    sky_light: SkyLight,
    ground: GroundTextures,
    smoother: Smoother,
    furthest: FurthestMaker,
    upscale: wgpu::RenderPipeline,
    /// The same for smoothed pictures, which are a little blurred.
    sharpen: wgpu::RenderPipeline,
    /// `tone` in upscale.wgsl.
    tone: wgpu::Buffer,
    sampler: wgpu::Sampler,
    images: Option<Images>,
}

impl SceneRenderer {
    /// `ground_side` is how many heights the ground will have along each side.
    /// Takes many milliseconds, so call it before the first frame.
    pub fn new(setup: &Setup, ground_side: usize) -> Self {
        let device = setup.device;
        let shader = device.create_shader_module(wgpu::include_wgsl!("upscale.wgsl"));
        let upscale = |fragment| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(fragment),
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
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(setup.format.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let shadows = ShadowMaps::new(device);
        let layout = &shadows.layout;
        let ground = GroundTextures::new(device, setup.queue);
        let look = &ground.layout;
        let format = LIGHT_FORMAT;
        Self {
            terrain: Terrain::new(device, setup.queue, format, ground_side, layout, look),
            trees: Trees::new(device, format, layout, look, false),
            undergrowth: Trees::new(device, format, layout, look, false),
            floor: Trees::new(device, format, layout, look, true),
            mist: MistRenderer::new(device, format, layout),
            sky: SkyRenderer::new(device, format),
            sky_light: SkyLight::default(),
            shadows,
            ground,
            smoother: Smoother::new(device),
            furthest: FurthestMaker::new(device),
            upscale: upscale("fragment"),
            sharpen: upscale("sharpened"),
            tone: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("exposure"),
                size: TONE_BYTES as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("upscale"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            images: None,
        }
    }

    /// True once the ground is on the GPU and gets drawn.
    pub fn is_loaded(&self) -> bool {
        self.terrain.is_loaded()
    }

    /// How far away everything is on the picture drawn last. See `NEAR`.
    pub(crate) fn depths(&self) -> Option<&wgpu::TextureView> {
        self.images.as_ref().map(|images| &images.depth)
    }

    pub fn draw(&mut self, frame: &mut Frame, scene: &Scene, profiler: &mut Profiler) {
        let resolution = scene.resolution;
        let size = match resolution {
            Resolution::Window => [frame.width, frame.height],
            Resolution::Part(part) => {
                [frame.width, frame.height].map(|side| (side * part / 100).max(1))
            }
            Resolution::Fixed(width, height) => [width, height],
        };
        let up_to_date = |images: &Images| {
            images.resolution == resolution
                && images.size == size
                && images.history.is_some() == scene.smooth
                && images.mist.is_some() == scene.mist.is_some()
        };
        if !self.images.as_ref().is_some_and(up_to_date) {
            self.images = Some(self.create_images(frame, size, scene));
        }
        let Some(images) = &mut self.images else {
            return;
        };

        // The window's shape, not the image's: 960 x 600 is narrower than most
        // windows, and gets stretched back.
        let aspect = scene
            .aspect
            .unwrap_or(frame.width as f32 / frame.height as f32);
        let ground = (scene.ground.as_ref())
            .filter(|ground| self.terrain.load(frame.queue, ground))
            .map(|ground| View::new(&scene.camera, aspect, ground))
            .map(|view| {
                if images.history.is_some() {
                    let (offset, moment) = self.smoother.next(size);
                    view.moved(offset, moment)
                } else {
                    view
                }
            });
        (self.ground).load(frame.device, frame.queue, scene.ground_pictures);
        let sky_light = self.sky_light.parts(scene.background);
        let look = Look {
            haze: if scene.mist.is_some() {
                NO_HAZE
            } else {
                scene.background
            },
            background: scene.background,
            lines: scene.grid_lines,
        };
        if ground.is_some() {
            (self.terrain.blanket).show(frame.queue, scene.blanket);
            let plants = scene.ground.as_ref().and_then(|ground| ground.plants);
            (self.terrain).show_colors(frame.device, frame.queue, scene.overlay, plants);
            let (device, queue, views) = (frame.device, frame.queue, self.terrain.view_buffers());
            let is_smooth = scene.smooth;
            (self.floor).plant(device, queue, views, scene.floor.as_ref(), None, is_smooth);
            (self.trees).plant(device, queue, views, scene.forest.as_ref(), None, is_smooth);
            let (below, others) = (scene.undergrowth.as_ref(), Some(&self.trees));
            (self.undergrowth).plant(device, queue, views, below, others, is_smooth);
        }
        // What is closest to the camera comes first, because it hides parts of the others.
        let forests = [
            (&self.floor, &scene.floor),
            (&self.undergrowth, &scene.undergrowth),
            (&self.trees, &scene.forest),
        ];
        if let Some(view) = &ground {
            let _zone = profiler::zone!("shadows");
            if scene.shadows.is_some_and(|shadows| shadows.canopy > 0.0) {
                let forest = scene.forest.as_ref();
                self.shadows.canopy.update(
                    frame.device,
                    frame.queue,
                    &mut frame.encoder,
                    forest.and_then(|forest| Some((forest.data.canopy.as_ref()?, forest.version))),
                    self.terrain.for_canopy(),
                    view,
                    &scene.camera,
                    profiler,
                );
            }
            let low = &forests[..2];
            let things = [0, 1].map(|number| {
                let (trees, forest) = low[number];
                (forest.as_ref()).map(|forest| (forest.version, trees.is_ready()))
            });
            if let Some(above) = self.shadows.overhead.start(&scene.camera, view, things) {
                let eye = 1 + MAX_MAPS;
                (self.terrain).show_view(frame.queue, eye, &above, look);
                let shapes = Detail::Simple;
                let camera = Seen {
                    view,
                    height: size[1],
                    shapes,
                };
                let encoder = &mut frame.encoder;
                for (trees, forest) in low {
                    if let Some(forest) = forest {
                        trees.choose(encoder, frame.queue, eye, &above, camera, forest, profiler);
                    }
                }
                let mut pass = begin_map(encoder, &self.shadows.overhead.map, profiler);
                for (trees, forest) in low {
                    if let Some(forest) = forest {
                        trees.draw_depths(&mut pass, eye, shapes, forest);
                    }
                }
            }
            let maps = self.shadows.start(
                frame.device,
                frame.queue,
                scene.shadows.as_ref(),
                &scene.camera,
                aspect,
                view,
                sky_light,
            );
            for (number, map) in maps.iter().enumerate() {
                let Some(map) = map else { continue };
                let eye = number + 1;
                let shapes = scene.shadows.map_or([Detail::Simple; 3], |all| {
                    [all.floor, all.undergrowth, all.forest].map(|shapes| shapes.detail(number))
                });
                // What is on the ground is too low for shadows that far away.
                let first = usize::from(shapes[0] == Detail::Pictures);
                let forests = || forests.iter().zip(shapes).skip(first);
                let encoder = &mut frame.encoder;
                for ((trees, forest), shapes) in forests() {
                    let camera = Seen {
                        view,
                        height: size[1],
                        shapes,
                    };
                    if let Some(forest) = forest {
                        trees.choose(encoder, frame.queue, eye, map, camera, forest, profiler);
                    }
                }
                let mut pass = begin_map(encoder, self.shadows.map(number), profiler);
                (self.terrain).draw_depths(&mut pass, frame.queue, eye, map, look);
                for ((trees, forest), shapes) in forests() {
                    if let Some(forest) = forest {
                        trees.draw_depths(&mut pass, eye, shapes, forest);
                    }
                }
            }
        }

        let target = Target {
            shadows: self.shadows.bind_group(),
            ground: self.ground.bind_group(),
            color: &images.scene.view,
            depth: &images.depth,
        };
        if ground.is_none() {
            clear(&mut frame.encoder, &target, scene.background, profiler);
        }
        if let Some(view) = &ground {
            (self.terrain).draw(
                &mut frame.encoder,
                frame.queue,
                &target,
                view,
                look,
                profiler,
            );
            let camera = Seen {
                view,
                height: size[1],
                shapes: Detail::EveryTwig,
            };
            let forests = forests.map(|(trees, forest)| Some((trees, forest.as_ref()?)));
            let encoder = &mut frame.encoder;
            for (trees, forest) in forests.iter().flatten() {
                trees.prepare(frame.queue, 0, view, camera, forest);
                trees.reset(encoder);
            }
            let first = if scene.skip_hidden {
                Turn::Near
            } else {
                Turn::All
            };
            let mut pass = furthest::start(encoder, profiler);
            for (number, forest) in forests.iter().enumerate() {
                // What lies on the ground hides far more than there is to hide of it.
                let turn = if number == 0 { Turn::All } else { first };
                if let Some((trees, forest)) = forest {
                    trees.find(&mut pass, 0, turn, forest);
                }
            }
            drop(pass);
            if let Some((floor, forest)) = &forests[0] {
                floor.draw(encoder, &target, forest, profiler);
            }
            let draw = |encoder: &mut _, profiler: &mut _| {
                let all = || forests[1..].iter().flatten();
                if all().any(|(trees, forest)| trees.needs_two_passes(forest)) {
                    for (trees, forest) in all() {
                        trees.draw(encoder, &target, forest, profiler);
                    }
                    return;
                }
                let mut pass = trees::start(encoder, &target, true, profiler);
                for (trees, forest) in all() {
                    trees.draw_in(&mut pass, forest);
                }
            };
            draw(encoder, profiler);
            if scene.skip_hidden {
                let (furthest, hidden) = &images.furthest;
                for (trees, _) in forests[1..].iter().flatten() {
                    trees.reset(encoder);
                }
                let mut pass = furthest::start(encoder, profiler);
                self.furthest.make(&mut pass, furthest);
                for (forest, hidden) in forests[1..].iter().zip(hidden) {
                    if let Some((trees, forest)) = forest {
                        trees.find(&mut pass, 0, Turn::Rest(hidden), forest);
                    }
                }
                drop(pass);
                draw(encoder, profiler);
            }
            let camera = (&scene.camera, aspect);
            let encoder = &mut frame.encoder;
            (self.sky).draw(
                frame.queue,
                encoder,
                &target,
                scene.background,
                camera,
                profiler,
            );
            if let Some((mist, image)) = scene.mist.as_ref().zip(images.mist.as_ref()) {
                let haze = (mist, scene.background, from_all_sides(&sky_light));
                let shadows = target.shadows;
                (self.mist).draw(
                    frame.queue,
                    &mut frame.encoder,
                    image,
                    target.color,
                    shadows,
                    haze,
                    camera,
                    profiler,
                );
            }
        }
        let canopy = (scene.forest.as_ref()).and_then(|forest| forest.data.canopy.as_ref());
        let light = (scene.ground.as_ref()).map_or(1.0, |ground| {
            light_around(&scene.camera, ground, canopy, sky_on_ground(&sky_light))
        });
        let tone = exposure::numbers(scene.exposure, light);
        (frame.queue).write_buffer(&self.tone, 0, &exposure::bytes(tone));
        if let Some((history, bind_groups)) = &mut images.history {
            let bright = exposure::brightness(tone);
            let which =
                (self.smoother).draw(frame, history, &scene.camera, aspect, bright, profiler);
            stretch(frame, &self.sharpen, &bind_groups[which], profiler);
        } else {
            stretch(frame, &self.upscale, &images.scene.bind_group, profiler);
        }
    }

    fn create_images(
        &self,
        frame: &Frame,
        size: [u32; 2],
        &Scene {
            resolution,
            smooth: is_smooth,
            mist,
            ..
        }: &Scene,
    ) -> Images {
        let image = |label, format, usage| {
            frame.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: usage | wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let bind = |pipeline: &wgpu::RenderPipeline, view: &wgpu::TextureView| {
            frame.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("upscale"),
                layout: &pipeline.get_bind_group_layout(0),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: self.tone.as_entire_binding(),
                    },
                ],
            })
        };
        let usage = wgpu::TextureUsages::TEXTURE_BINDING;
        let view = image("scene colour", LIGHT_FORMAT, usage).create_view(&Default::default());
        let scene = SceneImage {
            bind_group: bind(&self.upscale, &view),
            view,
        };
        let depth = image("scene depth", DEPTH_FORMAT, usage).create_view(&Default::default());
        let furthest = self.furthest.room(frame.device, size, &depth);
        let hidden =
            [&self.undergrowth, &self.trees].map(|trees| trees.hidden(frame.device, &furthest));
        let history = is_smooth.then(|| {
            let views = [(); 2].map(|()| {
                image("earlier frames", smooth::FORMAT, usage).create_view(&Default::default())
            });
            let history =
                (self.smoother).history(frame.device, views, &scene.view, &depth, &self.sampler);
            let bind_groups = history
                .views()
                .each_ref()
                .map(|view| bind(&self.sharpen, view));
            (history, bind_groups)
        });
        let mist = mist.map(|_| {
            let [camera, ..] = self.terrain.view_buffers();
            self.mist.image(frame.device, size, &depth, camera)
        });
        Images {
            resolution,
            size,
            mist,
            depth,
            furthest: (furthest, hidden),
            scene,
            history,
        }
    }
}

/// Draws a finished picture over the whole window.
fn stretch(
    frame: &mut Frame,
    pipeline: &wgpu::RenderPipeline,
    bind_group: &wgpu::BindGroup,
    profiler: &mut Profiler,
) {
    let mut pass = frame
        .encoder
        .begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("upscale"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &frame.view,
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
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, bind_group, &[]);
    pass.draw(0..3, 0..1);
}

/// Starts to draw a map of shadows, which only has depths.
fn begin_map<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    map: &wgpu::TextureView,
    profiler: &mut Profiler,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("shadows"),
        color_attachments: &[],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: map,
            depth_ops: Some(wgpu::Operations {
                // As far from the sun as possible.
                load: wgpu::LoadOp::Clear(0.0),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: profiler.time_pass(Stage::Shadows),
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the shaders write.
    fn depth(distance: f32) -> f32 {
        NEAR / distance
    }

    #[test]
    fn nearer_things_have_a_larger_depth() {
        assert_eq!(depth(NEAR), 1.0);
        assert!(depth(1.0) > depth(2.0));
        assert!(depth(1e7) > 0.0, "still in front of the cleared background");
    }

    #[test]
    fn depth_tells_things_a_centimetre_apart_at_15_km() {
        assert!(depth(15_000.0) > depth(15_000.01));
        // The usual way around, 0 up close and 1 far away, can't tell things
        // ten metres apart.
        let usual = |distance: f32| 1.0 - NEAR / distance;
        assert_eq!(usual(15_000.0), usual(15_010.0));
    }
}
