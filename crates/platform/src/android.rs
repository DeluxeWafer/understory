//! What Android hands to an app when it starts, and expects back later.

use std::{path::PathBuf, sync::OnceLock};

use winit::platform::android::activity::AndroidApp;

static APP: OnceLock<AndroidApp> = OnceLock::new();

/// Call first, with what `android_main` was given.
pub fn start_android(app: AndroidApp) {
    // A second start is impossible: each one gets a new process.
    let _ = APP.set(app);
}

pub(crate) fn app() -> Option<&'static AndroidApp> {
    APP.get()
}

/// The app's own folder, which other apps can't see.
pub(crate) fn folder() -> Option<PathBuf> {
    app()?.internal_data_path()
}
