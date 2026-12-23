//! Tuning panels, drawn with egui. F1 or the backtick key (`)
//! opens and closes them.
//!
//! This crate connects egui to our window and GPU. What the panels contain is
//! up to the program using it.
//!
//! egui rebuilds the panels every frame and allocates memory while doing so.
//! That only happens while they are open, so measure performance with them
//! closed.

mod renderer;

use egui_winit::State;
use platform::{Frame, Setup};
use profiler::Profiler;
use winit::{
    event::{ElementState, WindowEvent},
    keyboard::{Key, KeyCode, NamedKey, PhysicalKey},
    window::{CursorIcon, Window},
};

/// So that other crates use the same egui version as this one.
pub use egui;

use renderer::Renderer;

/// This crate's name, filled in by Cargo at compile time.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[derive(Default)]
pub struct DebugUi {
    open: bool,
    /// Created by [`DebugUi::prepare`].
    parts: Option<Parts>,
}

struct Parts {
    /// Turns window events into input for egui.
    input: State,
    renderer: Renderer,
}

impl DebugUi {
    /// Call once, before the first frame. Without it, the panels stay invisible.
    pub fn prepare(&mut self, setup: &Setup) {
        self.parts = Some(Parts::new(setup));
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Call for every window event. Returns true if the panels used it, so that
    /// the game can ignore it. `interactive` is false while the game has the
    /// mouse and keyboard: open panels then stay visible but can't be used.
    pub fn event(&mut self, window: &Window, event: &WindowEvent, interactive: bool) -> bool {
        if let WindowEvent::KeyboardInput { event, .. } = event
            // A held key repeats, which would make the panels flicker.
            && event.state == ElementState::Pressed
            && !event.repeat
            && is_toggle_key(&event.logical_key, event.physical_key)
        {
            self.toggle(window);
            return true;
        }
        let Some(parts) = &mut self.parts else {
            return false;
        };
        // egui stores input until it next runs, so while the panels are closed
        // it only hears about changes it can't look up later.
        let needed_when_closed = matches!(
            event,
            WindowEvent::ScaleFactorChanged { .. } | WindowEvent::ModifiersChanged(_)
        );
        // Otherwise egui would think that a button pressed just before the game
        // took the mouse is still down.
        let needed_when_visible = matches!(
            event,
            WindowEvent::MouseInput {
                state: ElementState::Released,
                ..
            }
        );
        let needed = needed_when_closed || self.open && (interactive || needed_when_visible);
        if !needed {
            return false;
        }
        parts.input.on_window_event(window, event).consumed
    }

    fn toggle(&mut self, window: &Window) {
        if let Some(parts) = &mut self.parts {
            // Closing halfway through a drag would hide the button's release
            // from egui, and the slider would still follow the mouse when the
            // panels open again.
            if parts.input.is_any_pointer_button_down() {
                return;
            }
            parts.input.egui_input_mut().events.clear();
        }
        self.open = !self.open;
        if !self.open {
            window.set_cursor(CursorIcon::Default);
        }
    }

    /// Runs `panels` and draws the result over the frame. Does nothing while
    /// closed.
    pub fn draw(
        &mut self,
        frame: &mut Frame,
        profiler: &mut Profiler,
        mut panels: impl FnMut(&egui::Context),
    ) {
        if !self.open {
            return;
        }
        let _zone = profiler::zone!("debug panels");
        let Some(parts) = &mut self.parts else { return };
        let context = parts.input.egui_ctx().clone();
        let input = parts.input.take_egui_input(frame.window);
        let mut output = context.run_ui(input, |ui| panels(ui.ctx()));
        parts
            .input
            .handle_platform_output(frame.window, output.platform_output);
        let shapes = std::mem::take(&mut output.shapes);
        let meshes = context.tessellate(shapes, output.pixels_per_point);
        parts.renderer.draw(
            frame,
            profiler,
            &meshes,
            &mut output.textures_delta,
            output.pixels_per_point,
        );
    }
}

impl Parts {
    fn new(setup: &Setup) -> Self {
        let max_texture_side = setup.device.limits().max_texture_dimension_2d;
        Self {
            input: State::new(
                egui::Context::default(),
                egui::ViewportId::ROOT,
                setup.window,
                Some(setup.window.scale_factor() as f32),
                None,
                Some(max_texture_side as usize),
            ),
            renderer: Renderer::new(setup.device, setup.format),
        }
    }
}

/// F1, or backtick for keyboards without function keys. Backtick counts by what
/// it types or by its place left of the 1, because some keyboard layouts have
/// another character there, and remote desktops may not report the place.
fn is_toggle_key(typed: &Key, place: PhysicalKey) -> bool {
    *typed == Key::Named(NamedKey::F1)
        || *typed == Key::Character("`".into())
        || place == PhysicalKey::Code(KeyCode::Backquote)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_wired_into_the_workspace() {
        assert_eq!(CRATE_NAME, "debug_ui");
    }

    #[test]
    fn f1_and_backtick_open_the_panels() {
        let backquote = PhysicalKey::Code(KeyCode::Backquote);
        let elsewhere = PhysicalKey::Code(KeyCode::KeyA);
        assert!(is_toggle_key(&Key::Named(NamedKey::F1), elsewhere));
        assert!(is_toggle_key(&Key::Character("`".into()), elsewhere));
        assert!(is_toggle_key(&Key::Character("^".into()), backquote));
        assert!(!is_toggle_key(&Key::Character("1".into()), elsewhere));
    }
}
