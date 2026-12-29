//! What an eye sees: the camera, the sun for a map of shadows, or the view from straight above.
//! Everything that is drawn gets it in the same numbers.

use crate::{
    camera::Camera,
    clear::LinearColor,
    heights::{Ground, LEVELS},
    target::NEAR,
};

/// Must match `maps` in shadows.wgsl.
pub const MAX_MAPS: usize = 4;

/// The camera, every map of shadows, and the map from above.
pub(crate) const EYES: usize = 2 + MAX_MAPS;

/// Must match `View` in shared.wgsl.
pub(crate) const VIEW_BYTES: usize = 8 * 4 * 4;

/// How the ground is coloured.
#[derive(Clone, Copy)]
pub(crate) struct Look {
    /// What far away things fade to.
    pub haze: LinearColor,
    /// What the whole picture is filled with before the ground is drawn.
    pub background: LinearColor,
    /// Whether to draw grid lines every 1 m and every 100 m.
    pub lines: bool,
}

/// What the camera sees, in the numbers the ground needs.
#[derive(Clone)]
pub(crate) struct View {
    /// Scaled so that a point's place in the picture is the dot product with
    /// `right` or `up`, divided by the one with `forward`: from -1 to 1.
    right: [f32; 3],
    up: [f32; 3],
    /// 0 long for a parallel view: there, nothing gets smaller with the distance.
    forward: [f32; 3],
    /// What depth measures along, and what to add to all four: see `to_clip` in
    /// shared.wgsl.
    deep: [f32; 3],
    /// See `View` in shared.wgsl.
    moment: f32,
    shift: [f32; 4],
    pub height: f32,
    pub spacing: i32,
    /// The last height before the camera, and metres past it, along x and z.
    pub index: [i32; 2],
    pub past: [f32; 2],
    phase: [f32; 2],
    pub last_index: i32,
    pub range: [f32; 2],
    /// How tall the picture is compared to something 1 m tall that is 1 m away, times 2.
    zoom: f32,
}

/// Distance after which grid lines repeat, in metres.
const LINES_REPEAT: u32 = 100;

impl View {
    /// `aspect` is the width of the finished picture divided by its height.
    pub fn new(camera: &Camera, aspect: f32, ground: &Ground) -> Self {
        let axes = camera.axes();
        // One metre in front of the camera, this is how far it is from the
        // centre of the picture to its top.
        let to_top = (camera.vertical_fov * 0.5).tan();
        let [local_x, height, local_z] = camera.position.local();
        let [tile_x, tile_z] = camera.position.tile();
        let spacing = ground.spacing;
        let split = |tile: i32, local: f32| {
            let steps = (local / spacing as f32).floor();
            let index = tile * (ecs::TILE_SIZE as i32 / spacing) + steps as i32;
            (index, local - steps * spacing as f32)
        };
        let (index_x, past_x) = split(tile_x, local_x);
        let (index_z, past_z) = split(tile_z, local_z);
        Self {
            right: axes.right.map(|number| number / (to_top * aspect)),
            up: axes.up.map(|number| number / to_top),
            forward: axes.forward,
            deep: [0.0; 3],
            moment: 0.0,
            shift: [0.0, 0.0, NEAR, 0.0],
            height,
            spacing,
            index: [index_x, index_z],
            past: [past_x, past_z],
            phase: camera.position.phase(LINES_REPEAT),
            last_index: ground.side as i32 - 1,
            range: ground.range,
            zoom: 1.0 / to_top,
        }
    }

    /// The same, but with the whole picture moved, as a part of its size from -1 to 1. See
    /// `Smoother::next`.
    pub fn moved(mut self, [x, y]: [f32; 2], moment: f32) -> Self {
        for axis in 0..3 {
            // Everything is divided by the distance along `forward` later.
            self.right[axis] += self.forward[axis] * x;
            self.up[axis] += self.forward[axis] * y;
        }
        self.moment = moment;
        self
    }

    /// The same place, but seen without getting smaller with the distance. A point's
    /// place in the picture is the dot product with one of the `axes`, plus `shift`:
    /// across, up and depth.
    pub fn parallel(&self, axes: [[f32; 3]; 3], shift: [f32; 3]) -> Self {
        let [right, up, deep] = axes;
        Self {
            right,
            up,
            forward: [0.0; 3],
            deep,
            moment: 0.0,
            shift: [shift[0], shift[1], shift[2], 1.0],
            ..self.clone()
        }
    }

    /// Metres between neighbouring heights.
    pub fn spacing(&self) -> i32 {
        self.spacing
    }

    fn is_parallel(&self) -> bool {
        self.forward == [0.0; 3]
    }

    /// The contents of `View` in shared.wgsl.
    pub fn bytes(&self, look: Look) -> [u8; VIEW_BYTES] {
        let float = f32::to_le_bytes;
        let [right_x, right_y, right_z] = self.right.map(float);
        let [up_x, up_y, up_z] = self.up.map(float);
        let [forward_x, forward_y, forward_z] = self.forward.map(float);
        let [index_x, index_z] = self.index.map(i32::to_le_bytes);
        let [past_x, past_z] = self.past.map(float);
        let [phase_x, phase_z] = self.phase.map(float);
        let [red, green, blue] =
            [look.haze.r, look.haze.g, look.haze.b].map(|part| float(part as f32));
        let [deep_x, deep_y, deep_z] = self.deep.map(float);
        let numbers = [
            [right_x, right_y, right_z, float(self.height)],
            [up_x, up_y, up_z, float(f32::from(self.is_parallel()))],
            [forward_x, forward_y, forward_z, float(self.spacing as f32)],
            [index_x, index_z, past_x, past_z],
            [
                phase_x,
                phase_z,
                self.last_index.to_le_bytes(),
                float(f32::from(look.lines)),
            ],
            [red, green, blue, (LEVELS - 1).to_le_bytes()],
            [deep_x, deep_y, deep_z, float(self.moment)],
            self.shift.map(float),
        ];
        let mut bytes = [0; VIEW_BYTES];
        bytes.copy_from_slice(numbers.as_flattened().as_flattened());
        bytes
    }

    /// Directions that point into the view from its left, right, bottom and top
    /// edge, 1 long, and how far it is from there to the camera.
    pub fn sides(&self) -> [[f32; 4]; 4] {
        [
            (self.right, self.shift[0], 1.0),
            (self.right, self.shift[0], -1.0),
            (self.up, self.shift[1], 1.0),
            (self.up, self.shift[1], -1.0),
        ]
        .map(|(axis, shift, sign)| {
            let inwards: [f32; 3] = std::array::from_fn(|i| self.forward[i] + sign * axis[i]);
            let length = inwards.iter().map(|part| part * part).sum::<f32>().sqrt();
            // A view without any direction sees everything.
            let length = length.max(f32::MIN_POSITIVE);
            let [x, y, z] = inwards.map(|part| part / length);
            [x, y, z, (self.shift[3] + sign * shift) / length]
        })
    }

    /// How many pixels tall something of 1 m is at 1 m away, in a picture with
    /// this height.
    pub fn pixels_per_metre(&self, height: u32) -> f32 {
        // Not the length of `up`: that differs in its last digits from frame to frame, and what
        // follows from this only gets sent to the GPU when it changes.
        self.zoom * height as f32 / 2.0
    }

    /// False if everything above or below a square of the map is certainly out of view, or at
    /// least `furthest` away. `start` is its first corner, in whole metres.
    pub fn may_see_square(&self, start: [i32; 2], metres: i32, furthest: f32) -> bool {
        let [x, z] = [0, 1]
            .map(|axis| (start[axis] - self.index[axis] * self.spacing) as f32 - self.past[axis]);
        let size = metres as f32;
        let away = [x, z].map(|at| (at.max(0.0)).max(-at - size));
        let low = [x, self.range[0] - self.height, z];
        let high = [x + size, self.range[1] - self.height, z + size];
        away[0].hypot(away[1]) < furthest && self.may_see(low, high)
    }

    /// False if a box is certainly out of view. The box is given by its lowest
    /// and highest x, y and z relative to the camera.
    pub fn may_see(&self, low: [f32; 3], high: [f32; 3]) -> bool {
        // How far the box reaches in a direction.
        let reach = |direction: [f32; 3]| -> f32 {
            (0..3)
                .map(|axis| (direction[axis] * low[axis]).max(direction[axis] * high[axis]))
                .sum()
        };
        let inside = |[x, y, z, away]: &[f32; 4]| reach([*x, *y, *z]) + away >= 0.0;
        reach(self.forward) >= 0.0 && self.sides().iter().all(inside)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use ecs::WorldPosition;
    use std::f32::consts::FRAC_PI_2;

    pub const SIDE: usize = 59 * 64 + 1;

    const GROUND: Ground = Ground {
        heights: &[],
        coarser: &[],
        normals: &[],
        side: SIDE,
        spacing: 4,
        range: [-200.0, 300.0],
        plants: None,
    };

    pub fn view(x: i32, z: i32, yaw: f32, pitch: f32) -> View {
        let camera = Camera {
            position: WorldPosition::from_metres(x, 310.0, z),
            yaw,
            pitch,
            vertical_fov: 1.0,
        };
        View::new(&camera, 1.6, &GROUND)
    }

    /// Sees everything around the camera, whichever way that is.
    pub fn to_all_sides(x: i32, z: i32) -> View {
        let mut view = view(x, z, 0.0, 0.0);
        [view.right, view.up, view.forward] = [[0.0; 3]; 3];
        view
    }

    #[test]
    fn points_in_the_picture_are_never_skipped() {
        for turn in 0..16 {
            let view = view(7500, 7500, turn as f32 * 0.4, turn as f32 * 0.1 - 0.8);
            for step in 0..400 {
                let angle = step as f32 * 0.7;
                let distance = step as f32 * 20.0;
                let point = [angle.cos() * distance, -100.0, angle.sin() * distance];
                let dot = |axis: [f32; 3]| -> f32 { (0..3).map(|i| axis[i] * point[i]).sum() };
                let depth = dot(view.forward);
                let visible =
                    depth > 0.0 && dot(view.right).abs() <= depth && dot(view.up).abs() <= depth;
                let low = point.map(|number| number - 1.0);
                let high = point.map(|number| number + 1.0);
                assert!(!visible || view.may_see(low, high));
            }
        }
    }

    #[test]
    fn the_gpu_gets_the_same_view_everywhere_in_the_world() {
        // Both places are the same distance past a height and a 100 m line.
        let numbers = |place| {
            let view = view(place, place, 0.7, -0.2);
            (view.right, view.up, view.forward, view.past, view.phase)
        };
        assert_eq!(numbers(0), numbers(15_000));
    }

    #[test]
    fn edges_of_the_picture_match_the_field_of_view() {
        let camera = Camera {
            position: WorldPosition::default(),
            yaw: 0.0,
            pitch: 0.0,
            vertical_fov: FRAC_PI_2,
        };
        let view = View::new(&camera, 1.5, &GROUND);
        // At 90 degrees, a point as high as it is far is on the top edge.
        assert!((view.up[1] - 1.0).abs() < 1e-6);
        assert!((view.right[0] * 1.5 - 1.0).abs() < 1e-6);
    }

    #[test]
    fn sides_and_sizes_match_the_picture() {
        let camera = Camera {
            position: WorldPosition::default(),
            yaw: 0.0,
            pitch: 0.0,
            vertical_fov: FRAC_PI_2,
        };
        let view = View::new(&camera, 1.5, &GROUND);
        // 1 m up at 1 m away is the top edge, half the picture from its middle.
        assert!((view.pixels_per_metre(600) - 300.0).abs() < 0.01);
        // Exactly the same while edges are smoothed.
        let moved = view.clone().moved([1e-3, -2e-3], 1.0);
        assert_eq!(moved.pixels_per_metre(600), view.pixels_per_metre(600));
        let inside = |point: [f32; 3]| {
            let dot = |side: [f32; 4]| -> f32 { (0..3).map(|i| side[i] * point[i]).sum() };
            view.sides().map(|side| dot(side) + side[3] >= 0.0)
        };
        assert_eq!(inside([0.0, 0.0, -10.0]), [true; 4]);
        assert_eq!(inside([-16.0, 0.0, -10.0]), [false, true, true, true]);
        assert_eq!(inside([16.0, 0.0, -10.0]), [true, false, true, true]);
        assert_eq!(inside([0.0, -11.0, -10.0]), [true, true, false, true]);
        assert_eq!(inside([0.0, 11.0, -10.0]), [true, true, true, false]);
    }
}
