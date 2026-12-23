//! Window, input and GPU device.
//!
//! [`run`] opens a window and calls [`App::update`] and [`App::draw`] once per
//! frame until the player closes it. Nothing in here knows what is being drawn.

#[cfg(target_os = "android")]
mod android;
mod gpu;
mod machine;
mod mouse;
mod thread_work;
mod window;

#[cfg(target_os = "android")]
pub use android::start_android;
pub use gpu::{Frame, Setup};
pub use machine::{Power, power, processor_name};
pub use mouse::{capture_mouse, release_mouse};
pub use thread_work::ThreadWork;
pub use window::{App, FramePhase, WindowSettings, run};
/// Part of the [`App`] trait, so programs need these names too.
pub use winit::{
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    keyboard::{Key, KeyCode, NamedKey, NativeKeyCode, PhysicalKey},
    window::Window,
};

#[cfg(target_os = "android")]
pub use winit::platform::android::activity::AndroidApp;

/// Any error. Boxed because the window and GPU libraries each have their own
/// error types, and callers only need to report them.
pub type Error = Box<dyn std::error::Error>;

/// The folder for files the program writes: beside the program itself, or on
/// Android the app's own folder.
pub fn folder() -> Result<std::path::PathBuf, Error> {
    #[cfg(target_os = "android")]
    let folder = android::folder();
    #[cfg(not(target_os = "android"))]
    let folder = std::env::current_exe()?.parent().map(Into::into);
    folder.ok_or("the program has no folder".into())
}

/// This crate's name, filled in by Cargo at compile time.
pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_is_wired_into_the_workspace() {
        assert_eq!(CRATE_NAME, "platform");
    }
}
