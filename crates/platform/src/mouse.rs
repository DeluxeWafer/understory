//! Mouse capture, and movement that works over remote desktops too.

use winit::{
    dpi::PhysicalSize,
    window::{CursorGrabMode, Window},
};

use crate::Error;

/// Hides the pointer and holds it in place, so that moving the mouse can turn a
/// camera without the pointer leaving the window.
pub fn capture_mouse(window: &Window) -> Result<(), Error> {
    window
        .set_cursor_grab(CursorGrabMode::Locked)
        // X11 can't lock the pointer, only keep it inside the window.
        .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined))?;
    window.set_cursor_visible(false);
    Ok(())
}

/// Gives the pointer back.
pub fn release_mouse(window: &Window) {
    if let Err(error) = window.set_cursor_grab(CursorGrabMode::None) {
        log::warn!("could not release the mouse: {error}");
    }
    window.set_cursor_visible(true);
}

/// Positions on Windows run from 0 to this across the desktop.
const POSITION_RANGE: f64 = 65_536.0;
/// The larger of x and y is always above this for a position, except in the
/// top-left 3% of the screen. No mouse moves this far in one report.
const LARGEST_MOVEMENT: f64 = 2000.0;

/// Turns raw mouse reports into movement.
///
/// A mouse reports how far it moved. Remote desktops, virtual machines and pen
/// tablets report *where* the pointer is instead, and winit 0.30.13 passes those
/// positions on as if they were movement (`has_flag` with a flag of 0 is always
/// true). Without this, a camera would spin wildly over a remote desktop.
#[derive(Default)]
pub(crate) struct RawMouse {
    last_position: Option<[f64; 2]>,
}

impl RawMouse {
    /// Returns the movement in pixels, or in the mouse's own steps for a real
    /// mouse, which are about the same size.
    pub(crate) fn movement(&mut self, report: [f64; 2], desktop: PhysicalSize<u32>) -> [f64; 2] {
        let [x, y] = report;
        let change = self.last_position.map(|last| [x - last[0], y - last[1]]);
        let near_last =
            change.is_some_and(|[x, y]| x.abs() < LARGEST_MOVEMENT && y.abs() < LARGEST_MOVEMENT);
        let is_position = x >= 0.0 && y >= 0.0 && (x.max(y) > LARGEST_MOVEMENT || near_last);
        if !is_position {
            self.last_position = None;
            return report;
        }
        self.last_position = Some(report);
        let [x, y] = change.unwrap_or_default();
        [
            x * f64::from(desktop.width) / POSITION_RANGE,
            y * f64::from(desktop.height) / POSITION_RANGE,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESKTOP: PhysicalSize<u32> = PhysicalSize::new(1024, 512);

    #[test]
    fn movement_from_a_real_mouse_is_unchanged() {
        let mut mouse = RawMouse::default();
        for report in [[3.0, 2.0], [-5.0, 0.0], [400.0, -1.0], [4.0, 4.0]] {
            assert_eq!(mouse.movement(report, DESKTOP), report);
        }
    }

    #[test]
    fn positions_become_the_movement_between_them() {
        let mut mouse = RawMouse::default();
        let first = mouse.movement([32_000.0, 20_000.0], DESKTOP);
        assert_eq!(first, [0.0, 0.0], "the first position is not a movement");
        // 64 steps are one pixel across, and 128 are one pixel down.
        assert_eq!(mouse.movement([32_640.0, 19_744.0], DESKTOP), [10.0, -2.0]);
        assert_eq!(mouse.movement([32_640.0, 19_744.0], DESKTOP), [0.0, 0.0]);
    }

    #[test]
    fn positions_still_work_in_the_top_left_corner() {
        let mut mouse = RawMouse::default();
        mouse.movement([2560.0, 0.0], DESKTOP);
        assert_eq!(mouse.movement([1280.0, 0.0], DESKTOP), [-20.0, 0.0]);
        assert_eq!(mouse.movement([640.0, 0.0], DESKTOP), [-10.0, 0.0]);
    }

    #[test]
    fn a_real_mouse_can_take_over_from_a_remote_one() {
        let mut mouse = RawMouse::default();
        mouse.movement([32_000.0, 20_000.0], DESKTOP);
        assert_eq!(mouse.movement([3.0, 2.0], DESKTOP), [3.0, 2.0]);
        let back = mouse.movement([40_000.0, 20_000.0], DESKTOP);
        assert_eq!(back, [0.0, 0.0]);
    }
}
