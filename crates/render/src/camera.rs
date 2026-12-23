//! The point of view a scene is drawn from.

use ecs::WorldPosition;

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub position: WorldPosition,
    /// The turn to the left, in radians. 0 looks along -z.
    pub yaw: f32,
    /// The tilt upwards, in radians.
    pub pitch: f32,
    /// How much is visible between the top and bottom edges, in radians.
    pub vertical_fov: f32,
}

/// The camera's own directions in the world, each 1 long and at right angles to
/// the others.
#[derive(Clone, Copy, Debug)]
pub struct Axes {
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub forward: [f32; 3],
}

impl Camera {
    pub fn axes(&self) -> Axes {
        let (yaw_sin, yaw_cos) = self.yaw.sin_cos();
        let (pitch_sin, pitch_cos) = self.pitch.sin_cos();
        Axes {
            right: [yaw_cos, 0.0, -yaw_sin],
            up: [yaw_sin * pitch_sin, pitch_cos, yaw_cos * pitch_sin],
            forward: [-yaw_sin * pitch_cos, pitch_sin, -yaw_cos * pitch_cos],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

    fn axes(yaw: f32, pitch: f32) -> Axes {
        let camera = Camera {
            position: WorldPosition::default(),
            yaw,
            pitch,
            vertical_fov: 1.0,
        };
        camera.axes()
    }

    fn assert_close(a: [f32; 3], b: [f32; 3]) {
        let close = (0..3).all(|axis| (a[axis] - b[axis]).abs() < 1e-6);
        assert!(close, "{a:?} is not close to {b:?}");
    }

    #[test]
    fn starts_out_looking_along_minus_z() {
        let axes = axes(0.0, 0.0);
        assert_close(axes.right, [1.0, 0.0, 0.0]);
        assert_close(axes.up, [0.0, 1.0, 0.0]);
        assert_close(axes.forward, [0.0, 0.0, -1.0]);
    }

    #[test]
    fn yaw_turns_left_and_pitch_tilts_up() {
        assert_close(axes(FRAC_PI_2, 0.0).forward, [-1.0, 0.0, 0.0]);
        let half = FRAC_PI_4.sin();
        assert_close(axes(0.0, FRAC_PI_4).forward, [0.0, half, -half]);
        assert_close(axes(0.0, FRAC_PI_2).forward, [0.0, 1.0, 0.0]);
    }

    #[test]
    fn axes_are_right_handed_in_every_direction() {
        for step in 0..100 {
            let Axes { right, up, forward } = axes(step as f32 * 0.37, step as f32 * 0.03 - 1.5);
            // In a right-handed system with y up, the cross product
            // "right x up" points backwards.
            let cross = [
                right[1] * up[2] - right[2] * up[1],
                right[2] * up[0] - right[0] * up[2],
                right[0] * up[1] - right[1] * up[0],
            ];
            assert_close(cross, forward.map(|number| -number));
        }
    }
}
