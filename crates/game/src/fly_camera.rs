//! A camera that flies freely or walks, for looking around while the engine is built.
//! Nothing but the ground stops it: one walks through trees and logs.
//! It isn't part of the simulated world, so it moves once per frame instead of
//! on the fixed tick.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use ecs::WorldPosition;
use platform::{
    ElementState, Key, KeyCode, MouseButton, MouseScrollDelta, NamedKey, PhysicalKey, Window,
    WindowEvent,
};
use render::Camera;

use crate::world::Place;

/// The length of the world's sides, from the origin along x and z.
pub const WORLD_METRES: i32 = 15_000;
/// How high a standing person's eyes are.
pub const EYE_HEIGHT: f32 = 1.7;
/// The lowest the camera can get, so that small plants fill the picture.
const LOWEST: f32 = 0.2;
/// How quickly one gets down or up: most of it takes a third of a second.
const POSTURE_SPEED: f32 = 8.0;
/// Metres per second. The fastest crosses the world in 10 seconds.
pub const WALKING_SPEED: f32 = 1.4;
pub const TOP_SPEED: f32 = 1500.0;
/// How much faster one notch of the mouse wheel is.
const SPEED_STEP: f32 = 1.25;
/// Touchpads report scrolling in pixels. This many count as one notch.
const PIXELS_PER_NOTCH: f32 = 40.0;
/// Radians per pixel of mouse movement: 1000 pixels turn by 115 degrees.
const MOUSE_SENSITIVITY: f32 = 0.002;
/// Radians per second while an arrow key is held.
const KEY_TURN_SPEED: f32 = 1.5;
/// 60 degrees.
pub const VERTICAL_FOV: f32 = PI / 3.0;

/// The keys that do something for as long as they are held.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Control {
    Forward,
    Back,
    Left,
    Right,
    TurnLeft,
    TurnRight,
    TurnUp,
    TurnDown,
}

const CONTROLS: usize = 8;

/// How one walks, or doesn't.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Posture {
    Standing,
    Crouching,
    Lying,
}

impl Posture {
    pub const ALL: [(Self, &str); 3] = [
        (Self::Standing, "Stand"),
        (Self::Crouching, "Crouch"),
        (Self::Lying, "Lie"),
    ];

    /// How high the eyes are above the ground, in metres.
    fn eyes(self) -> f32 {
        match self {
            Self::Standing => EYE_HEIGHT,
            Self::Crouching => 0.8,
            Self::Lying => 0.25,
        }
    }

    /// Compared to walking upright.
    fn speed(self) -> f32 {
        match self {
            Self::Standing => 1.0,
            Self::Crouching => 0.5,
            Self::Lying => 0.2,
        }
    }

    fn next(self) -> Self {
        match self {
            Self::Standing => Self::Crouching,
            Self::Crouching => Self::Lying,
            Self::Lying => Self::Standing,
        }
    }
}

pub struct FlyCamera {
    position: WorldPosition,
    yaw: f32,
    pitch: f32,
    pub speed: f32,
    /// On the ground, instead of flying.
    walks: bool,
    pub posture: Posture,
    /// How high the eyes are above the ground while walking. Follows `posture`.
    eyes: f32,
    /// What `speed` goes back to when the camera changes between walking and flying.
    other_speed: f32,
    /// True while the mouse and keyboard belong to the camera.
    captured: bool,
    /// Which controls are held, in the order of `Control`.
    held: [bool; CONTROLS],
    /// True after a jump, until the camera has been put on the ground.
    landing: bool,
}

impl FlyCamera {
    /// Starts at `place`.
    pub fn new(place: &Place) -> Self {
        let mut camera = Self {
            position: WorldPosition::default(),
            yaw: 0.0,
            pitch: 0.0,
            speed: WALKING_SPEED * 4.0,
            walks: false,
            posture: Posture::Standing,
            eyes: EYE_HEIGHT,
            other_speed: WALKING_SPEED,
            captured: false,
            held: [false; CONTROLS],
            landing: true,
        };
        camera.jump_to(place);
        camera
    }

    /// To the corner furthest from the origin, looking back across the world.
    #[cfg(test)]
    fn jump_to_far_corner(&mut self) {
        self.jump([WORLD_METRES; 2], std::f32::consts::FRAC_PI_4);
    }

    /// To a place, looking where it says.
    pub fn jump_to(&mut self, place: &Place) {
        let [east, south] = [0, 1].map(|axis| (place.towards[axis] - place.at[axis]) as f32);
        self.jump(place.at, (-east).atan2(-south));
    }

    fn jump(&mut self, [x, z]: [i32; 2], yaw: f32) {
        self.position = WorldPosition::from_metres(x, EYE_HEIGHT, z);
        self.yaw = yaw;
        self.pitch = -0.15;
        self.landing = true;
    }

    /// Changes between walking and flying.
    pub fn set_walking(&mut self, walks: bool) {
        if walks != self.walks {
            self.walks = walks;
            std::mem::swap(&mut self.speed, &mut self.other_speed);
        }
    }

    pub fn walks(&self) -> bool {
        self.walks
    }

    /// Keeps the camera inside the world, and on the ground or a little above it. Call after moving, once there is a ground.
    pub fn stay_in_world(&mut self, ground: impl Fn(&WorldPosition) -> f32) {
        let position = self.position.clamped(WORLD_METRES);
        let [_, height, _] = position.local();
        let ground = ground(&position);
        let landing = std::mem::take(&mut self.landing);
        self.position = position.at_height(if self.walks {
            ground + self.eyes
        } else if landing {
            ground + EYE_HEIGHT
        } else {
            height.max(ground + LOWEST)
        });
    }

    pub fn position(&self) -> WorldPosition {
        self.position
    }

    /// The view for the renderer.
    pub fn view(&self) -> Camera {
        Camera {
            position: self.position,
            yaw: self.yaw,
            pitch: self.pitch,
            vertical_fov: VERTICAL_FOV,
        }
    }

    pub fn is_captured(&self) -> bool {
        self.captured
    }

    /// Returns true if the camera used the event.
    pub fn event(&mut self, window: &Window, event: &WindowEvent) -> bool {
        if !self.captured {
            let clicked = matches!(
                event,
                WindowEvent::MouseInput {
                    state: ElementState::Pressed,
                    button: MouseButton::Left,
                    ..
                }
            );
            if clicked {
                match platform::capture_mouse(window) {
                    Ok(()) => self.captured = true,
                    Err(error) => log::warn!("could not capture the mouse: {error}"),
                }
            }
            return clicked;
        }
        match event {
            WindowEvent::KeyboardInput { event, .. } => {
                let pressed = event.state == ElementState::Pressed;
                // A key that is held must not switch back and forth.
                if pressed && !event.repeat && self.switch(&event.logical_key) {
                    return true;
                }
                if event.logical_key == Key::Named(NamedKey::Escape) {
                    if pressed {
                        self.release(window);
                    }
                    return true;
                }
                self.key(&event.logical_key, event.physical_key, pressed)
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let notches = match delta {
                    MouseScrollDelta::LineDelta(_, lines) => *lines,
                    MouseScrollDelta::PixelDelta(pixels) => pixels.y as f32 / PIXELS_PER_NOTCH,
                };
                self.change_speed(notches);
                true
            }
            // Another window is in use now, and key releases will go there.
            WindowEvent::Focused(false) => {
                self.release(window);
                false
            }
            _ => false,
        }
    }

    /// Gives the mouse and keyboard back.
    pub fn release(&mut self, window: &Window) {
        if self.captured {
            platform::release_mouse(window);
            self.captured = false;
            self.held = [false; CONTROLS];
        }
    }

    /// F walks or flies, and C gets down and up again. Letters, because not every keyboard has
    /// other keys to spare.
    fn switch(&mut self, typed: &Key) -> bool {
        let Key::Character(text) = typed else {
            return false;
        };
        match text.as_str() {
            "f" | "F" => self.set_walking(!self.walks),
            "c" | "C" => {
                self.posture = if self.walks {
                    self.posture.next()
                } else {
                    // Whoever wants to get down doesn't want to fly.
                    Posture::Crouching
                };
                self.set_walking(true);
            }
            _ => return false,
        }
        true
    }

    fn key(&mut self, typed: &Key, place: PhysicalKey, pressed: bool) -> bool {
        if let Some(control) = control(typed, place) {
            self.held[control as usize] = pressed;
            return true;
        }
        let notches = match typed {
            Key::Character(text) if matches!(text.as_str(), "=" | "+") => 1.0,
            Key::Character(text) if matches!(text.as_str(), "-" | "_") => -1.0,
            _ => return false,
        };
        if pressed {
            self.change_speed(notches);
        }
        true
    }

    fn change_speed(&mut self, notches: f32) {
        self.speed = (self.speed * SPEED_STEP.powf(notches)).clamp(WALKING_SPEED, TOP_SPEED);
    }

    /// The mouse moved this many pixels.
    pub fn mouse_moved(&mut self, right: f32, down: f32) {
        if self.captured {
            self.turn(-right * MOUSE_SENSITIVITY, -down * MOUSE_SENSITIVITY);
        }
    }

    fn turn(&mut self, left: f32, up: f32) {
        // Kept between -pi and pi, so it stays precise after many turns.
        self.yaw = (self.yaw + left + PI).rem_euclid(TAU) - PI;
        // Straight up and down are the limits: beyond them the view would be
        // upside down.
        self.pitch = (self.pitch + up).clamp(-FRAC_PI_2, FRAC_PI_2);
    }

    pub fn update(&mut self, seconds: f32) {
        // 1, 0 or -1, depending on which of the two are held.
        let held = |plus: Control, minus: Control| {
            f32::from(self.held[plus as usize]) - f32::from(self.held[minus as usize])
        };
        let left = held(Control::TurnLeft, Control::TurnRight);
        let up = held(Control::TurnUp, Control::TurnDown);
        let forward = held(Control::Forward, Control::Back);
        let right = held(Control::Right, Control::Left);

        if left != 0.0 || up != 0.0 {
            let angle = KEY_TURN_SPEED * seconds;
            self.turn(left * angle, up * angle);
        }
        let left_over = (-POSTURE_SPEED * seconds).exp();
        self.eyes = self.posture.eyes() + (self.eyes - self.posture.eyes()) * left_over;
        let held_axes = forward.abs() + right.abs();
        if held_axes == 0.0 {
            return;
        }
        // Two directions at once would otherwise be 1.41 times as fast.
        let mut metres = self.speed * seconds / held_axes.sqrt();
        let mut view = self.view();
        if self.walks {
            // Looking down must not slow one down.
            view.pitch = 0.0;
            metres *= self.posture.speed();
        }
        let axes = view.axes();
        self.position = self.position.translated(std::array::from_fn(|axis| {
            (axes.forward[axis] * forward + axes.right[axis] * right) * metres
        }));
    }
}

/// Keys count by their place on the keyboard, so that WASD is the same square
/// of keys on every layout. Remote desktops may not report the place, and then
/// what the key types counts.
fn control(typed: &Key, place: PhysicalKey) -> Option<Control> {
    let place = match (place, typed) {
        (PhysicalKey::Code(code), _) => code,
        (_, Key::Character(text)) => match text.as_str() {
            "w" | "W" => KeyCode::KeyW,
            "a" | "A" => KeyCode::KeyA,
            "s" | "S" => KeyCode::KeyS,
            "d" | "D" => KeyCode::KeyD,
            _ => return None,
        },
        (_, Key::Named(NamedKey::ArrowLeft)) => KeyCode::ArrowLeft,
        (_, Key::Named(NamedKey::ArrowRight)) => KeyCode::ArrowRight,
        (_, Key::Named(NamedKey::ArrowUp)) => KeyCode::ArrowUp,
        (_, Key::Named(NamedKey::ArrowDown)) => KeyCode::ArrowDown,
        _ => return None,
    };
    Some(match place {
        KeyCode::KeyW => Control::Forward,
        KeyCode::KeyS => Control::Back,
        KeyCode::KeyA => Control::Left,
        KeyCode::KeyD => Control::Right,
        KeyCode::ArrowLeft => Control::TurnLeft,
        KeyCode::ArrowRight => Control::TurnRight,
        KeyCode::ArrowUp => Control::TurnUp,
        KeyCode::ArrowDown => Control::TurnDown,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Looking along -z from the origin, at 10 m/s, with these controls held.
    fn holding(controls: &[Control]) -> FlyCamera {
        let mut camera = in_near_corner();
        camera.position = WorldPosition::default();
        camera.yaw = 0.0;
        camera.pitch = 0.0;
        camera.speed = 10.0;
        for control in controls {
            camera.held[*control as usize] = true;
        }
        camera
    }

    fn moved(controls: &[Control], seconds: f32) -> [f64; 3] {
        let mut camera = holding(controls);
        camera.update(seconds);
        camera.position().metres()
    }

    fn in_near_corner() -> FlyCamera {
        FlyCamera::new(&Place {
            name: "",
            at: [100, 100],
            towards: [WORLD_METRES, WORLD_METRES],
        })
    }

    #[test]
    fn starts_at_a_place_looking_where_it_says() {
        let place = Place {
            name: "",
            at: [5000, 6000],
            towards: [5300, 5600],
        };
        let camera = FlyCamera::new(&place);
        let [x, _, z] = camera.position().metres();
        assert_eq!([x, z], [5000.0, 6000.0]);
        let forward = camera.view().axes().forward;
        assert!((forward[0] / forward[2] - 300.0 / -400.0).abs() < 0.001);
        assert!(forward[0] > 0.5);
    }

    #[test]
    fn wasd_moves_relative_to_the_view() {
        assert_eq!(moved(&[], 1.0), [0.0, 0.0, 0.0]);
        assert_eq!(moved(&[Control::Forward], 0.5), [0.0, 0.0, -5.0]);
        assert_eq!(moved(&[Control::Back], 0.5), [0.0, 0.0, 5.0]);
        assert_eq!(moved(&[Control::Right], 0.5), [5.0, 0.0, 0.0]);
        assert_eq!(moved(&[Control::Left], 0.5), [-5.0, 0.0, 0.0]);
        assert_eq!(moved(&[Control::Left, Control::Right], 1.0), [0.0; 3]);
    }

    #[test]
    fn moving_diagonally_is_not_faster() {
        let [x, _, z] = moved(&[Control::Forward, Control::Right], 1.0);
        assert!((x.hypot(z) - 10.0).abs() < 1e-4);
    }

    #[test]
    fn looking_up_and_moving_forward_climbs() {
        let mut camera = holding(&[Control::Forward]);
        camera.turn(0.0, FRAC_PI_2);
        camera.update(1.0);
        assert!((camera.position().metres()[1] - 10.0).abs() < 1e-4);
    }

    #[test]
    fn mouse_turns_only_while_captured() {
        let mut camera = holding(&[]);
        camera.mouse_moved(100.0, 50.0);
        assert_eq!((camera.yaw, camera.pitch), (0.0, 0.0));
        camera.captured = true;
        camera.mouse_moved(100.0, 50.0);
        assert!(camera.yaw < 0.0, "mouse to the right turns right");
        assert!(camera.pitch < 0.0, "mouse towards you looks down");
        camera.mouse_moved(1e6, -1e6);
        assert_eq!(camera.pitch, FRAC_PI_2);
        assert!(camera.yaw.abs() <= PI);
    }

    #[test]
    fn speed_goes_from_walking_pace_to_the_top_and_stops_there() {
        let mut camera = holding(&[]);
        camera.change_speed(-100.0);
        assert_eq!(camera.speed, WALKING_SPEED);
        for _ in 0..40 {
            camera.key(
                &Key::Character("=".into()),
                PhysicalKey::Code(KeyCode::Equal),
                true,
            );
        }
        assert_eq!(camera.speed, TOP_SPEED);
    }

    #[test]
    fn keys_work_by_place_and_by_letter() {
        let unknown = PhysicalKey::Unidentified(platform::NativeKeyCode::Unidentified);
        let place = |code| PhysicalKey::Code(code);
        let letter = |text: &str| Key::Character(text.into());
        // On a French keyboard, the key in W's place types Z.
        let forward = Some(Control::Forward);
        assert_eq!(control(&letter("z"), place(KeyCode::KeyW)), forward);
        assert_eq!(control(&letter("w"), unknown), forward);
        assert_eq!(control(&letter("w"), place(KeyCode::KeyZ)), None);
    }

    #[test]
    fn jumps_land_in_opposite_corners_facing_each_other() {
        let mut camera = in_near_corner();
        assert_eq!(camera.position().tile(), [0, 0]);
        let axes = camera.view().axes();
        assert!(axes.forward[0] > 0.5 && axes.forward[2] > 0.5);
        camera.jump_to_far_corner();
        let [x, _, z] = camera.position().metres();
        assert_eq!([x, z], [15_000.0, 15_000.0]);
        let axes = camera.view().axes();
        assert!(axes.forward[0] < -0.5 && axes.forward[2] < -0.5);
    }

    #[test]
    fn stays_above_the_ground_and_inside_the_world() {
        let mut camera = in_near_corner();
        // A jump lands on the ground, even if that is further down.
        camera.stay_in_world(|_| -50.0);
        assert_eq!(camera.position().local()[1], -50.0 + EYE_HEIGHT);
        // Rising ground lifts the camera, and falling ground leaves it there.
        camera.stay_in_world(|_| 20.0);
        camera.stay_in_world(|_| -50.0);
        assert_eq!(camera.position().local()[1], 20.0 + LOWEST);
        camera.position = camera.position.translated([-900.0, 0.0, 20_000.0]);
        camera.stay_in_world(|_| 0.0);
        let [x, _, z] = camera.position().metres();
        assert_eq!([x, z], [0.0, 15_000.0]);
    }

    #[test]
    fn walking_stays_on_the_ground() {
        let mut camera = holding(&[Control::Forward]);
        let flying = camera.speed;
        let key = |text: &str| Key::Character(text.into());
        assert!(camera.switch(&key("f")) && camera.walks());
        assert_eq!(camera.speed, WALKING_SPEED);
        // Even looking straight down.
        camera.turn(0.0, -FRAC_PI_2);
        camera.update(1.0);
        let [x, _, z] = camera.position().metres();
        assert!((x.hypot(z) - f64::from(WALKING_SPEED)).abs() < 1e-3);
        // Down again where the ground falls.
        for ground in [20.0, -50.0] {
            camera.stay_in_world(|_| ground);
            assert!((camera.position().local()[1] - ground - EYE_HEIGHT).abs() < 1e-3);
        }
        assert!(camera.switch(&key("F")) && !camera.walks());
        assert_eq!(camera.speed, flying);
        assert!(!camera.switch(&key("w")));
    }

    #[test]
    fn one_gets_down_and_up_again() {
        let mut camera = holding(&[]);
        let mut heights = Vec::new();
        for _ in 0..3 {
            camera.switch(&Key::Character("c".into()));
            // Not at once.
            let before = camera.eyes;
            camera.update(1.0 / 60.0);
            assert!((camera.eyes - before).abs() < 0.3);
            for _ in 0..120 {
                camera.update(1.0 / 60.0);
            }
            camera.stay_in_world(|_| 0.0);
            heights.push(camera.position().local()[1]);
        }
        for (height, expected) in heights.iter().zip([0.8, 0.25, EYE_HEIGHT]) {
            assert!((height - expected).abs() < 0.001, "{heights:?}");
        }
    }

    #[test]
    fn walking_works_the_same_in_the_far_corner() {
        let mut near = in_near_corner();
        let mut far = in_near_corner();
        far.jump_to_far_corner();
        far.yaw = near.yaw;
        let starts = [near.position(), far.position()];
        for camera in [&mut near, &mut far] {
            camera.speed = WALKING_SPEED;
            camera.held[Control::Forward as usize] = true;
            for _ in 0..600 {
                camera.update(1.0 / 60.0);
            }
        }
        let near = near.position().relative_to(&starts[0]);
        let far = far.position().relative_to(&starts[1]);
        for axis in 0..3 {
            // Over 10 seconds and 14 metres, within 2 mm.
            assert!((near[axis] - far[axis]).abs() < 0.002, "{near:?} {far:?}");
        }
    }
}
