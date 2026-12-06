//! Anime + manga app on the Sanka Vollerei API: `cargo run -p castella-anime` on desktop,
//! `cargo apk run -p castella-anime` on Android (entry point `android_main`).
//! Layout numbers are measured from the reference screenshots (390dp-wide phone).

//!
//! Layers: `api` (network and caches), `player` (playback), `pages` (detail, reader, settings),
//! `app` (state, routing, tabs and panels), `system` (window chrome, Discord), `layout` (sizes).

mod api;
mod app;
mod layout;
mod pages;
mod player;
mod system;

// Short paths (`crate::detail`, ...) for the page and system modules.
use pages::{Standalone, batch, comic, detail, novel, reader, settings};
use system::{history, local, presence, titlebar};

use app::App;
use eframe::egui;

/// Start the app with platform `options` (window size, icon, Android handle).
pub fn run(options: eframe::NativeOptions) -> eframe::Result {
    eframe::run_native("castella-anime", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

/// Desktop window: laptop-friendly size, borderless (the app draws its own title bar), centred.
pub fn desktop() -> eframe::NativeOptions {
    let mut viewport = egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]).with_min_inner_size([360.0, 480.0]).with_title("Castella").with_decorations(false);
    if let Some(icon) = system::icon() {
        viewport = viewport.with_icon(icon);
    }
    eframe::NativeOptions { centered: true, viewport, ..Default::default() }
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: egui_winit::winit::platform::android::activity::AndroidApp) {
    system::android::set_activity(app.activity_as_ptr());
    // temp_dir() is /data/local/tmp there, which apps cannot write: keep saved data and caches in
    // the app's own storage, which data_file and every temp_dir() caller then pick up.
    if let Some(dir) = app.internal_data_path() {
        let tmp = dir.join("tmp");
        let _ = std::fs::create_dir_all(&tmp);
        // SAFETY: set before eframe starts and before any thread of ours reads the environment.
        unsafe {
            std::env::set_var("APPDATA", &dir);
            std::env::set_var("TMPDIR", &tmp);
        }
    }
    let options = eframe::NativeOptions { android_app: Some(app), ..Default::default() };
    let _ = run(options);
}
