//! Shadows of the sun. The world is drawn from the sun's side into several square maps
//! around the camera, each larger and coarser than the one before ("cascades"). When a
//! pixel is lit, it looks up on a map whether something is closer to the sun.

use crate::{
    camera::Camera, canopy::CanopyLight, forest_data::Detail, overhead::Overhead,
    scene::DEPTH_FORMAT, terrain::View,
};

/// Must match `maps` in shadows.wgsl.
pub const MAX_MAPS: usize = 4;
/// Must match `Shadows` in shadows.wgsl.
pub(crate) const SHADOWS_BYTES: usize = 48 + MAX_MAPS * 16 + 32 + 80 + 32;

/// Towards the sun, 1 long. Must match `TO_SUN` in shared.wgsl.
pub const TO_SUN: [f32; 3] = [0.6396, 0.5330, 0.5543];

/// Metres from the lowest to the highest depth on a map. What is further towards the sun
/// than half of this throws no shadow.
const DEPTH: f32 = 2400.0;

/// Maps are this much larger than what is in view, so that they still cover it when the
/// camera has moved a little.
const SPARE: f32 = 1.12;

/// What the edges of shadows look like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edges {
    /// One look at the map.
    Sharp = 0,
    /// Nine looks: always the same width.
    Soft = 1,
    /// Wider with the distance to what throws the shadow, as the real sun does.
    RealSun = 2,
    /// One look at another spot in every frame. Only looks soft with `Scene::smooth`, which
    /// blends them, and costs as little as `Sharp`.
    Blended = 3,
}

/// How often maps are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Turns {
    /// All of them in every frame.
    All,
    /// The nearest one and one other per frame.
    NearestAndOne,
    /// One per frame. The nearest gets every second turn. The camera is in the middle of
    /// all maps, so that it can turn around without new ones. That needs larger and
    /// coarser ones.
    One,
}

/// How detailed things are that throw shadows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shapes {
    /// How many maps, nearest first, show every twig of what is near.
    pub every_twig: usize,
    /// How many show meshes at all. The others only have pictures.
    pub meshes: usize,
}

impl Shapes {
    pub(crate) fn detail(self, map: usize) -> Detail {
        if map < self.every_twig {
            Detail::EveryTwig
        } else if map < self.meshes {
            Detail::Simple
        } else {
            Detail::Pictures
        }
    }
}

/// How to draw shadows. All of these can change from frame to frame, but another size or
/// number of maps needs new ones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadows {
    /// Up to how many metres away the picture is on each map. Rising, and 0 for maps
    /// that aren't used.
    pub reach: [f32; MAX_MAPS],
    /// How many pixels a map has along each side.
    pub size: u32,
    pub edges: Edges,
    /// How large the sun is, compared to the real one: a larger one blurs more. Only for
    /// `Edges::RealSun` and `Edges::Blended`.
    pub sun_size: f32,
    /// What maps show of `Scene::floor`. Those without its meshes don't have it at all: it is
    /// too low for shadows that far away.
    pub floor: Shapes,
    /// Of `Scene::undergrowth`.
    pub undergrowth: Shapes,
    /// Of `Scene::forest`.
    pub forest: Shapes,
    /// How much of the sun a full shadow takes away, from 0 to 1. The rest stands for light
    /// that gets there from everything around that the sun shines on.
    pub strength: f32,
    /// How bright the sky is, which lights the shade. 1 for normal.
    pub skylight: f32,
    /// How strongly leaves and wood reflect the sky. 1 for as in nature, and 0 for matt.
    pub reflection: f32,
    pub turns: Turns,
    /// How much the crowns of the whole forest shade: 0 for not at all, and 1 for as much as
    /// is worked out from how dense they are. This dims the sky everywhere, and the sun
    /// where no map reaches. See canopy.rs.
    pub canopy: f32,
    /// How much darker it gets below and beside what lies and grows on the ground, from 0 to
    /// 1. See overhead.rs.
    pub below_things: f32,
    /// How many looks that takes for each pixel. Fewer are faster, but need `Scene::smooth`.
    pub looks_above: u32,
    /// How much light leaves scatter down to where crowns hide the sky. 1 for normal.
    pub leaf_light: f32,
    /// How much of the sun shines through leaves. 1 for normal.
    pub leaf_glow: f32,
}

impl Shadows {
    fn count(&self) -> usize {
        (self.reach.iter())
            .take_while(|reach| **reach > 0.0)
            .count()
    }
}

/// The real sun's width, as a part of its distance.
const SUN_WIDTH: f32 = 0.0093;

/// What one map shows.
#[derive(Clone, Copy)]
struct Map {
    camera: Camera,
    /// See `maps` in shadows.wgsl.
    scale: f32,
    shift: [f32; 3],
    /// Half its width, in metres.
    radius: f32,
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Across and up on the maps. Together with `TO_SUN` they are at right angles.
fn axes() -> [[f32; 3]; 2] {
    let [x, y, z] = TO_SUN;
    let flat = x.hypot(z);
    let right = [z / flat, 0.0, -x / flat];
    let up = [y * right[2], z * right[0] - x * right[2], -y * right[0]];
    [right, up]
}

/// The smallest ball around everything in view up to a distance: its middle from the
/// camera, and its radius.
/// If `all_around`, the camera is the middle, and it can look anywhere.
fn ball(camera: &Camera, aspect: f32, reach: f32, all_around: bool) -> ([f32; 3], f32) {
    let to_top = (camera.vertical_fov * 0.5).tan();
    // From the middle of the picture to its corner, 1 m away.
    let corner = to_top * aspect.hypot(1.0);
    if all_around {
        return ([0.0; 3], reach * corner.hypot(1.0));
    }
    let (ahead, radius) = if corner >= 1.0 {
        (reach, reach * corner)
    } else {
        let ahead = reach * (1.0 + corner * corner) * 0.5;
        (ahead, ahead)
    };
    (camera.axes().forward.map(|part| part * ahead), radius)
}

impl Map {
    fn new(camera: Camera, aspect: f32, reach: f32, size: u32, all_around: bool) -> Self {
        let (middle, radius) = ball(&camera, aspect, reach, all_around);
        let radius = radius * SPARE;
        let scale = 1.0 / radius;
        let texel = f64::from(2.0 * radius) / f64::from(size);
        let place = camera.position.metres();
        // Maps move by whole pixels only. Otherwise all edges would shimmer when the
        // camera moves.
        let shift = axes().map(|axis| {
            let camera: f64 = (0..3).map(|i| place[i] * f64::from(axis[i])).sum();
            let wanted = camera + f64::from(dot(middle, axis));
            let snapped = (wanted / texel).round() * texel;
            ((camera - snapped) / f64::from(radius)) as f32
        });
        Self {
            camera,
            scale,
            shift: [shift[0], shift[1], 0.5 - dot(middle, TO_SUN) / DEPTH],
            radius,
        }
    }

    /// What to add for places relative to a camera that has moved since.
    fn shift_for(&self, camera: &Camera) -> [f32; 3] {
        let moved = camera.position.relative_to(&self.camera.position);
        let [right, up] = axes();
        [
            self.shift[0] + dot(moved, right) * self.scale,
            self.shift[1] + dot(moved, up) * self.scale,
            self.shift[2] + dot(moved, TO_SUN) / DEPTH,
        ]
    }

    /// Whether it still shows everything that a new one would.
    fn still_covers(&self, camera: &Camera, new: &Map) -> bool {
        let then = self.shift_for(camera);
        let moved = |axis: usize| (then[axis] - new.shift[axis]).abs();
        self.radius == new.radius && moved(0).max(moved(1)) < (SPARE - 1.0) * 0.6
    }
}

/// Whether it is a map's turn. Nearer ones change more, so they get more turns.
fn is_turn(turns: Turns, number: usize, frame: u32, count: usize) -> bool {
    let in_order = |order: &[usize]| order[frame as usize % order.len()].min(count - 1) == number;
    match turns {
        Turns::All => true,
        Turns::NearestAndOne => number == 0 || in_order(&[1, 2, 1, 3]),
        Turns::One => in_order(&[0, 1, 0, 2, 0, 1, 0, 3]),
    }
}

/// The maps on the GPU.
struct Images {
    size: u32,
    maps: Vec<wgpu::TextureView>,
    /// One for each result of `CanopyLight`.
    bind_groups: [wgpu::BindGroup; 2],
}

pub(crate) struct ShadowMaps {
    pub layout: wgpu::BindGroupLayout,
    settings: wgpu::Buffer,
    samplers: [wgpu::Sampler; 3],
    pub canopy: CanopyLight,
    pub overhead: Overhead,
    /// Which of its results to look at.
    light: usize,
    images: Images,
    maps: [Option<Map>; MAX_MAPS],
    frame: u32,
}

impl ShadowMaps {
    pub fn new(device: &wgpu::Device) -> Self {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadows"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    1,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                ),
                entry(
                    2,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                ),
                entry(
                    3,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                ),
                entry(
                    4,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                ),
                entry(
                    5,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                entry(
                    6,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
            ],
        });
        let settings = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shadows"),
            size: SHADOWS_BYTES as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let samplers = [
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("shadows"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                // Light gets through where nothing is closer to the sun.
                compare: Some(wgpu::CompareFunction::GreaterEqual),
                ..Default::default()
            }),
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("shadow depths"),
                ..Default::default()
            }),
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("light below crowns"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
        ];
        // Shaders always need something to look at, even without shadows.
        let canopy = CanopyLight::new(device);
        let overhead = Overhead::new(device);
        let looks = (&canopy, &overhead);
        let images = create_images(device, &layout, &settings, &samplers, looks, 1, 1);
        Self {
            layout,
            settings,
            samplers,
            canopy,
            overhead,
            light: 0,
            images,
            maps: [None; MAX_MAPS],
            frame: 0,
        }
    }

    /// What shaders read as group 2.
    pub fn bind_group(&self) -> &wgpu::BindGroup {
        &self.images.bind_groups[self.light]
    }

    pub fn map(&self, number: usize) -> &wgpu::TextureView {
        &self.images.maps[number]
    }

    /// Decides which maps to draw in this frame: for each one, how the sun sees it.
    #[allow(clippy::too_many_arguments)]
    pub fn start(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        shadows: Option<&Shadows>,
        camera: &Camera,
        aspect: f32,
        view: &View,
        sky: [[f32; 3]; 5],
    ) -> [Option<View>; MAX_MAPS] {
        let count = shadows.map_or(0, Shadows::count);
        let size = shadows.map_or(1, |shadows| shadows.size);
        if self.images.maps.len() != count.max(1) || self.images.size != size {
            self.images = create_images(
                device,
                &self.layout,
                &self.settings,
                &self.samplers,
                (&self.canopy, &self.overhead),
                size,
                count.max(1),
            );
            self.maps = [None; MAX_MAPS];
        }
        let mut views = [const { None }; MAX_MAPS];
        if let Some(shadows) = shadows.filter(|_| count > 0) {
            self.frame = self.frame.wrapping_add(1);
            for number in 0..count {
                let all_around = shadows.turns == Turns::One;
                let new = Map::new(*camera, aspect, shadows.reach[number], size, all_around);
                let is_due = is_turn(shadows.turns, number, self.frame, count)
                    || !self.maps[number].is_some_and(|old| old.still_covers(camera, &new));
                if is_due {
                    self.maps[number] = Some(new);
                    let [right, up] = axes().map(|axis| axis.map(|part| part * new.scale));
                    let to_depth = TO_SUN.map(|part| part / DEPTH);
                    views[number] = Some(view.parallel([right, up, to_depth], new.shift));
                }
            }
        }
        let canopy = self.canopy.look_up(camera).zip(shadows);
        let canopy = canopy.map_or([0.0; 8], |((number, [scale, x, z, height]), shadows)| {
            self.light = number;
            [scale, x, z, shadows.canopy, height, 0.0, 0.0, 0.0]
        });
        queue.write_buffer(
            &self.settings,
            0,
            &self.bytes(shadows, count, camera, canopy, sky),
        );
        views
    }

    fn bytes(
        &self,
        shadows: Option<&Shadows>,
        count: usize,
        camera: &Camera,
        mut canopy: [f32; 8],
        sky: [[f32; 3]; 5],
    ) -> [u8; SHADOWS_BYTES] {
        let [right, up] = axes();
        let edges = shadows.map_or(0, |shadows| shadows.edges as u32);
        let sun_size = shadows.map_or(1.0, |shadows| shadows.sun_size);
        let skylight = shadows.map_or(1.0, |shadows| shadows.skylight);
        let float = f32::to_le_bytes;
        let mut numbers = [[[0; 4]; 4]; SHADOWS_BYTES / 16];
        let [x, y, z] = right.map(float);
        numbers[0] = [x, y, z, (count as u32).to_le_bytes()];
        let [x, y, z] = up.map(float);
        numbers[1] = [x, y, z, edges.to_le_bytes()];
        // From the middle to the edge is half of the sun's width.
        let blur = SUN_WIDTH * 0.5 * sun_size;
        numbers[2] = [self.images.size as f32, blur, DEPTH, skylight].map(float);
        for (row, map) in numbers[3..].iter_mut().zip(self.maps.iter().flatten()) {
            let [x, y, depth] = map.shift_for(camera);
            *row = [map.scale, x, y, depth].map(float);
        }
        canopy[5] = shadows.map_or(1.0, |shadows| shadows.strength);
        canopy[6] = shadows.map_or(1.0, |shadows| shadows.reflection);
        let canopy = canopy.map(float);
        let rest = &mut numbers[3 + MAX_MAPS..];
        rest[..2].copy_from_slice(canopy.as_chunks::<4>().0);
        for (row, [r, g, b]) in rest[2..].iter_mut().zip(sky) {
            *row = [r, g, b, 0.0].map(float);
        }
        rest[7] = self.overhead.look_up(camera).map(float);
        let near = shadows.map_or([0.0, 1.0, 1.0, 1.0], |shadows| {
            [
                shadows.below_things,
                shadows.looks_above.max(1) as f32,
                shadows.leaf_light,
                shadows.leaf_glow,
            ]
        });
        rest[8] = near.map(float);
        let mut bytes = [0; SHADOWS_BYTES];
        bytes.copy_from_slice(numbers.as_flattened().as_flattened());
        bytes
    }
}

fn create_images(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    settings: &wgpu::Buffer,
    [compare, depths, smooth]: &[wgpu::Sampler; 3],
    (canopy, overhead): (&CanopyLight, &Overhead),
    size: u32,
    count: usize,
) -> Images {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("shadows"),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: count as u32,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let maps = (0..count as u32).map(|number| {
        texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2),
            base_array_layer: number,
            array_layer_count: Some(1),
            ..Default::default()
        })
    });
    let all = texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    let bind_groups = canopy.results().each_ref().map(|light| {
        let resources = [
            settings.as_entire_binding(),
            wgpu::BindingResource::TextureView(&all),
            wgpu::BindingResource::Sampler(compare),
            wgpu::BindingResource::Sampler(depths),
            wgpu::BindingResource::TextureView(light),
            wgpu::BindingResource::Sampler(smooth),
            wgpu::BindingResource::TextureView(&overhead.map),
        ];
        let mut binding = 0..;
        let entries = resources.map(|resource| wgpu::BindGroupEntry {
            binding: binding.next().unwrap_or(0),
            resource,
        });
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadows"),
            layout,
            entries: &entries,
        })
    });
    Images {
        size,
        maps: maps.collect(),
        bind_groups,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecs::WorldPosition;

    const REACH: [f32; 4] = [8.0, 30.0, 110.0, 420.0];

    fn camera(x: f32, yaw: f32, pitch: f32) -> Camera {
        Camera {
            position: WorldPosition::from_metres(9000, 700.0, 4000).translated([x, 0.0, x * 0.3]),
            yaw,
            pitch,
            vertical_fov: 1.05,
        }
    }

    /// Where a place is on a map: from -1 to 1, and its depth from 0 to 1.
    fn on_map(map: &Map, place: [f32; 3]) -> [f32; 3] {
        let [right, up] = axes();
        [
            dot(place, right) * map.scale + map.shift[0],
            dot(place, up) * map.scale + map.shift[1],
            dot(place, TO_SUN) / DEPTH + map.shift[2],
        ]
    }

    #[test]
    fn the_axes_are_at_right_angles_and_right_handed() {
        let [r, u] = axes();
        assert!((dot(r, r) - 1.0).abs() < 1e-3 && (dot(u, u) - 1.0).abs() < 1e-3);
        assert!(dot(r, u).abs() < 1e-3 && dot(r, TO_SUN).abs() < 1e-3);
        let cross = [
            r[1] * u[2] - r[2] * u[1],
            r[2] * u[0] - r[0] * u[2],
            r[0] * u[1] - r[1] * u[0],
        ];
        assert!((dot(cross, TO_SUN) - 1.0).abs() < 1e-3, "{cross:?}");
    }

    #[test]
    fn every_place_in_view_is_on_its_map() {
        for step in 0..60 {
            let camera = camera(
                step as f32 * 7.7,
                step as f32 * 0.4,
                step as f32 * 0.05 - 1.5,
            );
            let aspect = 16.0 / 9.0;
            let axes = camera.axes();
            let top = (camera.vertical_fov * 0.5).tan();
            for (reach, all_around) in REACH.into_iter().flat_map(|r| [(r, false), (r, true)]) {
                let map = Map::new(camera, aspect, reach, 2048, all_around);
                for [x, y] in [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0], [0.0; 2]] {
                    let place = std::array::from_fn(|i| {
                        let aside = axes.right[i] * x * top * aspect + axes.up[i] * y * top;
                        (axes.forward[i] + aside) * reach
                    });
                    let [x, y, depth] = on_map(&map, place);
                    assert!(x.abs() < 0.97 && y.abs() < 0.97, "{x} {y}");
                    assert!((0.0..1.0).contains(&depth));
                }
            }
        }
    }

    #[test]
    fn maps_move_by_whole_pixels() {
        // The same stone, seen from two places.
        let size = 1024;
        let [a, b] = [0.0, 0.37].map(|x| Map::new(camera(x, 0.5, 0.0), 1.7, 30.0, size, false));
        let moved = b.camera.position.relative_to(&a.camera.position);
        let stone = [3.0, -1.0, 5.0];
        let from_b = std::array::from_fn(|i| stone[i] - moved[i]);
        let [a, b] = [on_map(&a, stone), on_map(&b, from_b)];
        for axis in 0..2 {
            let pixels = (a[axis] - b[axis]) * size as f32 / 2.0;
            assert!((pixels - pixels.round()).abs() < 0.02, "{pixels}");
        }
    }

    #[test]
    fn an_older_map_still_shows_the_same_place() {
        let [then, now] = [0.0, 1.3].map(|x| camera(x, 0.5, 0.0));
        let map = Map::new(then, 1.7, 110.0, 2048, false);
        let moved = now.position.relative_to(&then.position);
        let stone = [30.0, -2.0, -40.0];
        let from_now = std::array::from_fn(|i| stone[i] - moved[i]);
        let later = Map {
            shift: map.shift_for(&now),
            ..map
        };
        let [a, b] = [on_map(&map, stone), on_map(&later, from_now)];
        for axis in 0..3 {
            assert!((a[axis] - b[axis]).abs() < 1e-5, "{a:?} {b:?}");
        }
        assert!(map.still_covers(&now, &Map::new(now, 1.7, 110.0, 2048, false)));
        let turned = camera(0.0, 2.0, 0.0);
        assert!(!map.still_covers(&turned, &Map::new(turned, 1.7, 110.0, 2048, false)));
        // Unless the camera is in the middle.
        let [then, now] = [then, turned].map(|camera| Map::new(camera, 1.7, 110.0, 2048, true));
        assert!(then.still_covers(&turned, &now));
    }

    #[test]
    fn every_map_gets_its_turn() {
        for count in 1..=MAX_MAPS {
            let drawn = |turns, frame| {
                let maps = (0..count).filter(move |map| is_turn(turns, *map, frame, count));
                maps.collect::<Vec<_>>()
            };
            for turns in [Turns::All, Turns::NearestAndOne, Turns::One] {
                for number in 0..count {
                    assert!((0..8).any(|frame| drawn(turns, frame).contains(&number)));
                }
            }
            for frame in 0..8 {
                assert_eq!(drawn(Turns::One, frame).len(), 1);
                assert!(drawn(Turns::NearestAndOne, frame).len() <= 2);
            }
        }
    }

    /// Brian Karis's formula, as the three numbers that the shader needs.
    fn reflects(rough: f32) -> [f32; 3] {
        let [x, y, z, w] = [
            1.0 - rough,
            0.0425 - 0.0275 * rough,
            1.04 - 0.572 * rough,
            0.022 * rough - 0.04,
        ];
        let slant = 1.04 - 0.04 * 1.04;
        [x * x, x * slant, y * slant + 0.04 * z + w]
    }

    fn reflected(facing: f32, [most, slant, always]: [f32; 3]) -> f32 {
        most.min((-9.28 * facing).exp2()) * slant + always
    }

    #[test]
    fn the_shader_knows_how_much_leaves_and_wood_reflect() {
        let shader = include_str!("shadows.wgsl");
        for (name, rough) in [("LEAF", 0.4), ("SMOOTH", 0.0), ("WOOD", 0.65)] {
            let [a, b, c] = reflects(rough);
            let line = format!("const {name}_REFLECTS = vec3f({a:.5}, {b:.5}, {c:.5});");
            assert!(shader.contains(&line), "{line}");
        }
    }

    #[test]
    fn needles_reflect_as_much_as_leaves_that_lie_in_all_ways() {
        // One sees less of what lies at a slant.
        let ways = (0..1000).map(|way| (way as f32 + 0.5) / 1000.0);
        let sum: f32 = ways
            .map(|facing| reflected(facing, reflects(0.5)) * facing)
            .sum();
        let average = sum / 500.0;
        assert!((average - 0.05).abs() < 0.001, "{average}");
        assert!(include_str!("shadows.wgsl").contains("const NEEDLES_REFLECT = 0.05;"));
    }

    #[test]
    fn surfaces_reflect_a_little_head_on_and_more_at_a_slant() {
        for rough in [0.4, 0.65] {
            let shares = [1.0, 0.6, 0.3, 0.1, 0.0].map(|facing| reflected(facing, reflects(rough)));
            assert!((0.02..0.05).contains(&shares[0]), "{shares:?}");
            assert!(shares.is_sorted() && shares[4] < 0.25, "{shares:?}");
        }
    }

    /// `crowns_towards` in the shader spreads the light that gets through crowns over the
    /// directions it comes from. It must not add any.
    #[test]
    fn crowns_hide_more_of_the_horizon_but_let_as_much_light_through() {
        let shader = include_str!("shadows.wgsl");
        assert!(shader.contains("pow(crowns.sky, 1.0 / (0.33 + 0.92 * max(up, 0.0)))"));
        for sky in [0.05f32, 0.2, 0.5, 0.9, 1.0] {
            let towards = |up: f32| sky.powf(1.0 / (0.33 + 0.92 * up));
            assert!(towards(0.0) <= sky && towards(1.0) >= sky);
            // A level surface gets more from above than from the sides.
            let ups = (0..1000).map(|part| (part as f32 + 0.5) / 1000.0);
            let all = ups.map(|up| towards(up) * up).sum::<f32>() / 500.0;
            assert!((all - sky).abs() < 0.04, "{sky} {all}");
        }
    }

    #[test]
    fn mirrored_directions_stay_on_the_map_from_above() {
        let shader = include_str!("shadows.wgsl");
        assert!(shader.contains("const AHEAD = array(0.1, 0.3, 0.9);"));
        assert!(shader.contains("let luck = 0.75 + 0.5 * shadow_noise(pixel);"));
        assert!(shader.contains("edge >= 0.94"));
        // The furthest look, on a map that reaches 20 m from its middle.
        let furthest: f32 = [0.1, 0.3, 0.9].into_iter().fold(0.0, f32::max) * 1.25;
        assert!(0.94 + furthest / 20.0 < 1.0);
    }

    /// "Real sun" takes the simpler edges of "Soft" where it can't make wider ones.
    #[test]
    fn only_far_maps_are_too_coarse_for_the_real_suns_edges() {
        let shader = include_str!("shadows.wgsl");
        assert!(shader.contains("const HIGHEST = 35.0;"));
        assert!(shader.contains("let is_coarse = shadows.blur * HIGHEST <= texel * 1.5;"));
        let is_coarse = REACH.map(|reach| {
            let map = Map::new(camera(0.0, 0.5, 0.0), 16.0 / 9.0, reach, 2048, false);
            let texel = 2.0 * map.radius / 2048.0;
            SUN_WIDTH * 0.5 * 35.0 <= texel * 1.5
        });
        assert_eq!(is_coarse, [false, false, true, true]);
    }

    #[test]
    fn the_sun_is_the_same_as_in_the_shader() {
        let [x, y, z] = TO_SUN;
        let line = format!("const TO_SUN = vec3f({x:.4}, {y:.4}, {z:.4});");
        assert!(include_str!("shared.wgsl").contains(&line), "{line}");
    }
}
