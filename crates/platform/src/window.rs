//! The window and the event loop that drives every frame.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalPosition, PhysicalSize},
    event::{DeviceEvent, DeviceId, ElementState, StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{Key, NamedKey},
    window::{Window, WindowId},
};

use crate::{
    Error,
    gpu::{Frame, FrameOutcome, Gpu, Setup},
    mouse::RawMouse,
};

/// How long to wait before trying again after a frame could not be drawn.
/// Without a pause, a covered window would keep a CPU core fully busy.
const RETRY_DELAY: Duration = Duration::from_millis(50);

/// The largest share of the monitor's width or height the window opens at. The
/// rest leaves room for the title bar and taskbar, which winit can't measure.
const MAX_MONITOR_SHARE: f64 = 0.8;

/// The smallest drawing area the window can be resized to, in logical pixels.
/// Just wide enough for the title bar's text and buttons, which stay visible
/// however low the window is.
const MIN_SIZE: LogicalSize<u32> = LogicalSize::new(240, 1);

/// What the program using this crate provides.
pub trait App {
    /// Runs before the first frame. On Android it runs again when the player
    /// returns to the app, because the GPU's resources are gone then. The place for slow work that needs the
    /// GPU, such as creating pipelines.
    fn prepare(&mut self, _setup: &Setup) {}

    /// Moves things along by `seconds`, the time since the last frame. Runs
    /// just before [`App::draw`].
    fn update(&mut self, _seconds: f32) {}

    /// Records the drawing work for one frame.
    fn draw(&mut self, frame: &mut Frame);

    /// Receives every window event, such as a key press or mouse movement.
    /// Returns true if it used the event, in which case Escape doesn't exit.
    fn event(&mut self, _window: &Window, _event: &WindowEvent) -> bool {
        false
    }

    /// The mouse moved, by about this many pixels right and down. Unlike the
    /// pointer's position, this keeps working at the edge of the screen.
    fn mouse_moved(&mut self, _right: f32, _down: f32) {}

    /// Asked after every frame. Returning true closes the window.
    fn finished(&self) -> bool {
        false
    }

    /// Called as each part of a frame begins, for timing. Does nothing unless
    /// the program provides its own version.
    fn phase(&mut self, _phase: FramePhase) {}
}

/// The parts of a frame, in order. Each one lasts until the next begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FramePhase {
    /// Waiting for an image to draw to. With vsync on, most of the frame's
    /// spare time is spent here.
    WaitForScreen,
    /// Handling input and game logic, which is when [`App::update`] runs.
    Update,
    /// Recording drawing commands, which is when [`App::draw`] runs.
    Record,
    /// Translating the recorded commands for the GPU.
    Encode,
    /// Handing the translated commands to the GPU.
    Submit,
    /// Queueing the image for the screen. This can also wait for vsync.
    Present,
    /// The frame is done.
    Finished,
    /// No frame was drawn, for example because the window is minimised. The
    /// time until the next frame says nothing about performance.
    Paused,
}

/// How the window looks when it opens. Sizes are in logical pixels, which the
/// operating system scales up on high-density screens. The window opens smaller,
/// in the same proportions, if the monitor is too small for it.
pub struct WindowSettings {
    pub title: &'static str,
    pub width: u32,
    pub height: u32,
    /// Whether dragging the border can change the size.
    pub resizable: bool,
    /// Whether to wait for the monitor between frames. Benchmarks don't, so
    /// that the GPU has no time to rest and slow its clock down.
    pub vsync: bool,
}

/// Opens a window and draws `app` until the window is closed, Escape is pressed
/// or the app says it has finished.
pub fn run(settings: WindowSettings, app: &mut impl App) -> Result<(), Error> {
    let mut event_loop = EventLoop::builder();
    #[cfg(target_os = "android")]
    {
        use winit::platform::android::EventLoopBuilderExtAndroid;
        let app = crate::android::app().ok_or("start_android wasn't called")?;
        event_loop.with_android_app(app.clone());
    }
    let event_loop = event_loop.build()?;
    let mut runner = Runner {
        settings,
        app,
        open: None,
        raw_mouse: RawMouse::default(),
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
        let size = LogicalSize::new(settings.width, settings.height);
        let mut attributes = Window::default_attributes()
            .with_title(settings.title)
            .with_inner_size(size)
            .with_resizable(settings.resizable)
            .with_min_inner_size(MIN_SIZE);
        // Wayland doesn't say which monitor is the primary one, and places
        // windows itself, so there the requested size is used as it is.
        let monitor = event_loop.primary_monitor();
        if let Some(monitor) = &monitor {
            let fit = |size: LogicalSize<u32>| {
                fit_to_monitor(size.to_physical(monitor.scale_factor()), monitor.size())
            };
            attributes = attributes
                .with_inner_size(fit(size))
                .with_min_inner_size(fit(MIN_SIZE))
                .with_position(monitor.position())
                // Hidden until it has been centred, so it doesn't jump.
                .with_visible(false);
        }
        let window = Arc::new(event_loop.create_window(attributes)?);
        if let Some(monitor) = &monitor {
            // The outer size includes the title bar, whose height is only known
            // once the window exists.
            window.set_outer_position(centred(
                window.outer_size(),
                monitor.position(),
                monitor.size(),
            ));
            window.set_visible(true);
        }
        let gpu = Gpu::new(window.clone(), settings.vsync)?;
        Ok(Self { gpu, window })
    }

    fn is_minimised(&self) -> bool {
        let size = self.window.inner_size();
        size.width == 0 || size.height == 0
    }
}

/// Receives events from winit and turns them into frames.
struct Runner<'app, A> {
    settings: WindowSettings,
    app: &'app mut A,
    open: Option<OpenWindow>,
    raw_mouse: RawMouse,
    /// winit's callbacks can't return errors, so the first one waits here for
    /// `run` to return it.
    error: Option<Error>,
}

impl<A: App> Runner<'_, A> {
    fn fail(&mut self, event_loop: &ActiveEventLoop, error: Error) {
        self.error = Some(error);
        event_loop.exit();
    }

    fn redraw(&mut self, event_loop: &ActiveEventLoop) {
        let Some(open) = &mut self.open else { return };
        if open.is_minimised() {
            // Sleep until the resize event that comes with being restored.
            event_loop.set_control_flow(ControlFlow::Wait);
            self.app.phase(FramePhase::Paused);
            return;
        }
        let outcome = open.gpu.draw_frame(self.app);
        match outcome {
            Ok(FrameOutcome::Presented) if self.app.finished() => event_loop.exit(),
            Ok(FrameOutcome::Presented) => {
                // Ask for the next frame straight away. Vsync sets the pace.
                event_loop.set_control_flow(ControlFlow::Wait);
                open.window.request_redraw();
            }
            Ok(FrameOutcome::Skipped) => {
                self.app.phase(FramePhase::Paused);
                let retry_at = Instant::now() + RETRY_DELAY;
                event_loop.set_control_flow(ControlFlow::WaitUntil(retry_at));
            }
            Err(error) => self.fail(event_loop, error),
        }
    }
}

impl<A: App> ApplicationHandler for Runner<'_, A> {
    /// The event loop is ready, so a window can be created.
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.open.is_some() {
            return;
        }
        match OpenWindow::new(event_loop, &self.settings) {
            Ok(mut open) => {
                open.gpu.prepare(self.app);
                open.window.request_redraw();
                self.open = Some(open);
            }
            Err(error) => self.fail(event_loop, error),
        }
    }

    /// Only on Android: another app is in front, and the window is about to go.
    /// Everything on the GPU goes with it, and `resumed` makes it again.
    fn suspended(&mut self, _: &ActiveEventLoop) {
        if self.open.take().is_some() {
            self.app.phase(FramePhase::Paused);
        }
    }

    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) {
        // The pause after a skipped frame is over.
        if let (StartCause::ResumeTimeReached { .. }, Some(open)) = (cause, &self.open) {
            open.window.request_redraw();
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let used = match &self.open {
            Some(open) => self.app.event(&open.window, &event),
            None => false,
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::KeyboardInput { event, .. }
                // Only a new press: one long press must not first be used by
                // `app` and then, by repeating, close the window.
                if !used && !event.repeat && is_exit_key(&event.logical_key, event.state) =>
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

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        let (DeviceEvent::MouseMotion { delta }, Some(open)) = (event, &self.open) else {
            return;
        };
        let desktop = open.window.current_monitor().map(|monitor| monitor.size());
        let [right, down] = self
            .raw_mouse
            .movement(delta.into(), desktop.unwrap_or_default());
        self.app.mouse_moved(right as f32, down as f32);
    }

    /// Releases the GPU and window while the event loop still exists: on Linux
    /// the connection to the display closes along with the loop.
    fn exiting(&mut self, _: &ActiveEventLoop) {
        self.open = None;
    }
}

/// Shrinks `wanted` to at most [`MAX_MONITOR_SHARE`] of the monitor, keeping its
/// proportions. A size that already fits is returned unchanged.
fn fit_to_monitor(wanted: PhysicalSize<u32>, monitor: PhysicalSize<u32>) -> PhysicalSize<u32> {
    let share = |wanted: u32, available: u32| {
        f64::from(available) * MAX_MONITOR_SHARE / f64::from(wanted.max(1))
    };
    let scale = share(wanted.width, monitor.width)
        .min(share(wanted.height, monitor.height))
        .min(1.0);
    let shrink = |length: u32| (f64::from(length) * scale) as u32;
    PhysicalSize::new(shrink(wanted.width), shrink(wanted.height))
}

/// Where to put the top-left corner of a window of size `window` to centre it on
/// a monitor.
fn centred(
    window: PhysicalSize<u32>,
    monitor_position: PhysicalPosition<i32>,
    monitor: PhysicalSize<u32>,
) -> PhysicalPosition<i32> {
    // saturating_sub gives 0 instead of failing if the window is the larger one.
    let margin = |monitor: u32, window: u32| (monitor.saturating_sub(window) / 2) as i32;
    PhysicalPosition::new(
        monitor_position.x + margin(monitor.width, window.width),
        monitor_position.y + margin(monitor.height, window.height),
    )
}

fn is_exit_key(key: &Key, state: ElementState) -> bool {
    // Android's back button counts as the browser key of the same name.
    let keys = [NamedKey::Escape, NamedKey::BrowserBack].map(Key::Named);
    state == ElementState::Pressed && keys.contains(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn window_that_fits_keeps_its_size() {
        let wanted = PhysicalSize::new(1280, 720);
        assert_eq!(
            fit_to_monitor(wanted, PhysicalSize::new(1920, 1080)),
            wanted
        );
    }

    #[test]
    fn window_too_big_for_the_monitor_shrinks_in_proportion() {
        // 1280 x 720 at 125% scaling, on a 1366 x 768 screen.
        let fitted = fit_to_monitor(PhysicalSize::new(1600, 900), PhysicalSize::new(1366, 768));
        assert!(fitted.width <= 1092 && fitted.height <= 614, "{fitted:?}");
        let aspect = f64::from(fitted.width) / f64::from(fitted.height);
        assert!((aspect - 16.0 / 9.0).abs() < 0.01, "{fitted:?}");
    }

    #[test]
    fn minimum_size_never_exceeds_a_small_monitor() {
        // At 200% scaling the minimum is 480 wide, too big for this screen.
        let monitor = PhysicalSize::new(500, 300);
        let minimum = fit_to_monitor(MIN_SIZE.to_physical(2.0), monitor);
        assert!(minimum.width <= 400 && minimum.height <= 240, "{minimum:?}");
        // At 100% it fits, so it is used as it is.
        assert_eq!(
            fit_to_monitor(MIN_SIZE.to_physical(1.0), monitor),
            PhysicalSize::new(240, 1)
        );
    }

    #[test]
    fn window_is_centred_on_its_own_monitor() {
        let window = PhysicalSize::new(1000, 600);
        let monitor = PhysicalSize::new(1920, 1080);
        assert_eq!(
            centred(window, PhysicalPosition::new(-1920, 100), monitor),
            PhysicalPosition::new(-1460, 340)
        );
    }

    #[test]
    fn window_larger_than_the_monitor_keeps_its_title_bar_on_screen() {
        assert_eq!(
            centred(
                PhysicalSize::new(2000, 1200),
                PhysicalPosition::new(0, 0),
                PhysicalSize::new(1366, 768)
            ),
            PhysicalPosition::new(0, 0)
        );
    }

    #[test]
    fn pressing_escape_exits() {
        let escape = Key::Named(NamedKey::Escape);
        assert!(is_exit_key(&escape, ElementState::Pressed));
        assert!(!is_exit_key(&escape, ElementState::Released));
        let back = Key::Named(NamedKey::BrowserBack);
        assert!(is_exit_key(&back, ElementState::Pressed));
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
