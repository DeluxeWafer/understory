//! What lies and grows on the ground, and young trees, seen from straight above: how high the highest thing
//! over every spot is. A surface that is below that sees less of the sky, so it gets darker:
//! see `open_above` in shadows.wgsl. The ground itself isn't on it.
//!
//! It is only drawn again when the camera has moved on or the plants were replaced. In
//! between it costs nothing but looking at it.

use crate::{camera::Camera, scene::DEPTH_FORMAT, terrain::View};

/// Pixels along each side: one for every 4 cm.
const SIZE: u32 = 1024;
/// Metres from the middle to each edge.
const REACH: f32 = 20.0;
/// Metres from the lowest to the highest place. Must match shadows.wgsl.
const DEPTH: f32 = 100.0;
/// How many metres the camera may move before there is a new map.
const MOVED: f32 = 2.5;

/// Across, up and depth. Right-handed, so that triangles keep their front.
const AXES: [[f32; 3]; 3] = [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];

/// What is there: for things on the ground and for young trees, the number of their data, and
/// whether that is on the GPU yet.
pub(crate) type Things = [Option<(u32, bool)>; 2];

pub(crate) struct Overhead {
    pub map: wgpu::TextureView,
    /// Where the camera was for it, and what there was to see.
    drawn: Option<(Camera, Things)>,
}

impl Overhead {
    pub fn new(device: &wgpu::Device) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("things from above"),
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Self {
            map: texture.create_view(&Default::default()),
            drawn: None,
        }
    }

    /// How to see everything from above, if a new map is needed.
    pub fn start(&mut self, camera: &Camera, view: &View, things: Things) -> Option<View> {
        let is_good = |(then, seen): &(Camera, Things)| {
            let moved = camera.position.relative_to(&then.position);
            *seen == things && moved.iter().all(|part| part.abs() < MOVED)
        };
        if self.drawn.as_ref().is_some_and(is_good) {
            return None;
        }
        self.drawn = Some((*camera, things));
        let [right, up, high] = AXES;
        let axes = [
            right.map(|part| part / REACH),
            up.map(|part| part / REACH),
            high.map(|part| part / DEPTH),
        ];
        Some(view.parallel(axes, [0.0, 0.0, 0.5]))
    }

    /// What to multiply metres from the camera with, and what to add across, up and to the
    /// height, to get places on the map. All 0 without one.
    pub fn look_up(&self, camera: &Camera) -> [f32; 4] {
        let Some((then, _)) = &self.drawn else {
            return [0.0; 4];
        };
        let [x, y, z] = camera.position.relative_to(&then.position);
        [1.0 / REACH, z / REACH, x / REACH, 0.5 + y / DEPTH]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecs::WorldPosition;

    #[test]
    fn a_stone_stays_where_it_is_on_the_map() {
        let camera = |x: f32| Camera {
            position: WorldPosition::from_metres(9000, 700.0, 4000).translated([x, x * 0.5, -x]),
            yaw: 0.0,
            pitch: 0.0,
            vertical_fov: 1.0,
        };
        // As in shadows.wgsl. The stone is at [3, -1, 2], seen from where the map was drawn.
        let place = |[scale, across, up, high]: [f32; 4], [x, y, z]: [f32; 3]| {
            [z * scale + across, x * scale + up, y / DEPTH + high]
        };
        let look_up = |moved: f32| {
            let [x, y, z] = camera(moved).position.relative_to(&camera(0.0).position);
            [1.0 / REACH, z / REACH, x / REACH, 0.5 + y / DEPTH]
        };
        let before = place(look_up(0.0), [3.0, -1.0, 2.0]);
        let after = place(look_up(2.0), [1.0, -2.0, 4.0]);
        for (a, b) in before.into_iter().zip(after) {
            assert!((a - b).abs() < 1e-5, "{before:?} {after:?}");
        }
    }

    #[test]
    fn the_axes_are_right_handed_and_the_shader_has_the_same_depth() {
        let [[a, b, c], [d, e, f], up] = AXES;
        assert_eq!([b * f - c * e, c * d - a * f, a * e - b * d], up);
        let depth = format!("const HIGH = {DEPTH:.1};");
        assert!(include_str!("shadows.wgsl").contains(&depth));
    }
}
