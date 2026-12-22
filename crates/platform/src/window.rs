//! The window and the event loop that drives every frame.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{Key, NamedKey},
    window::{Window, WindowId},
};

use crate::{
    Error,
    gpu::{Frame, FrameOutcome, Gpu},
};

/// How long to wait before trying again after a frame could not be drawn.
/// Without a pause, a covered window would keep a CPU core fully busy.
const RETRY_DELAY: Duration = Duration::from_millis(50);

/// What the program using this crate provides.
pub trait App {
    /// Records the drawing work for one frame.
    fn draw(&mut self, frame: &mut Frame);
}

/// How the window looks when it opens. Sizes are in logical pixels, which the
/// operating system scales up on high-density screens.
pub struct WindowSettings {
    pub title: &'static str,
    pub width: u32,
    pub height: u32,
}

/// Opens a window and draws `app` until the window is closed or Escape is
/// pressed.
pub fn run(settings: WindowSettings, app: impl App) -> Result<(), Error> {
    let event_loop = EventLoop::new()?;
    let mut runner = Runner {
        settings,
        app,
        open: None,
        error: None,
    };
    event_loop.run_app(&mut runner)?;
    match runner.error {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

/// The window and its GPU, which only exist while the window is open.
struct OpenWindow {
    gpu: Gpu,
    window: Arc<Window>,
}

impl OpenWindow {
    fn new(event_loop: &ActiveEventLoop, settings: &WindowSettings) -> Result<Self, Error> {
        let attributes = Window::default_attributes()
            .with_title(settings.title)
            .with_inner_size(LogicalSize::new(settings.width, settings.height));
        let window = Arc::new(event_loop.create_window(attributes)?);
        let gpu = Gpu::new(window.clone())?;
        Ok(Self { gpu, window })
    }

    fn is_minimised(&self) -> bool {
        let size = self.window.inner_size();
        size.width == 0 || size.height == 0
    }
}

/// Receives events from winit and turns them into frames.
struct Runner<A> {
    settings: WindowSettings,
    app: A,
    open: Option<OpenWindow>,
    /// winit's callbacks can't return errors, so the first one waits here for
    /// `run` to return it.
    error: Option<Error>,
}

impl<A: App> Runner<A> {
    fn fail(&mut self, event_loop: &ActiveEventLoop, error: Error) {
        self.error = Some(error);
        event_loop.exit();
    }

    fn redraw(&mut self, event_loop: &ActiveEventLoop) {
        let Some(open) = &mut self.open else { return };
        if open.is_minimised() {
            // Sleep until the resize event that comes with being restored.
            event_loop.set_control_flow(ControlFlow::Wait);
            return;
        }
        match open.gpu.draw_frame(|frame| self.app.draw(frame)) {
            Ok(FrameOutcome::Presented) => {
                // Ask for the next frame straight away. Vsync sets the pace.
                event_loop.set_control_flow(ControlFlow::Wait);
                open.window.request_redraw();
            }
            Ok(FrameOutcome::Skipped) => {
                let retry_at = Instant::now() + RETRY_DELAY;
                event_loop.set_control_flow(ControlFlow::WaitUntil(retry_at));
            }
            Err(error) => self.fail(event_loop, error),
        }
    }
}

impl<A: App> ApplicationHandler for Runner<A> {
    /// The event loop is ready, so a window can be created.
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.open.is_some() {
            return;
        }
        match OpenWindow::new(event_loop, &self.settings) {
            Ok(open) => {
                open.window.request_redraw();
                self.open = Some(open);
            }
            Err(error) => self.fail(event_loop, error),
        }
    }

    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) {
        // The pause after a skipped frame is over.
        if let (StartCause::ResumeTimeReached { .. }, Some(open)) = (cause, &self.open) {
            open.window.request_redraw();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::KeyboardInput { event, .. }
                if is_exit_key(&event.logical_key, event.state) =>
            {
                event_loop.exit();
            }
            WindowEvent::Resized(size) => {
                if let Some(open) = &mut self.open {
                    open.gpu.resize(size);
                    open.window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => self.redraw(event_loop),
            _ => {}
        }
    }

    /// Releases the GPU and window while the event loop still exists: on Linux
    /// the connection to the display closes along with the loop.
    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.open = None;
    }
}

fn is_exit_key(key: &Key, state: ElementState) -> bool {
    state == ElementState::Pressed && *key == Key::Named(NamedKey::Escape)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressing_escape_exits() {
        let escape = Key::Named(NamedKey::Escape);
        assert!(is_exit_key(&escape, ElementState::Pressed));
        assert!(!is_exit_key(&escape, ElementState::Released));
    }

    #[test]
    fn other_keys_do_not_exit() {
        let enter = Key::Named(NamedKey::Enter);
        assert!(!is_exit_key(&enter, ElementState::Pressed));
        assert!(!is_exit_key(
            &Key::Character("e".into()),
            ElementState::Pressed
        ));
    }
}
