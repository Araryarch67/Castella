//! Anime + manga app on the Sanka Vollerei API: `cargo run -p castella-anime`.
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
use system::{presence, titlebar};

use app::App;
use eframe::egui;

fn main() -> eframe::Result {
    // Desktop app: open at a laptop-friendly desktop size (the phone layout is for narrow windows).
    let options = eframe::NativeOptions {
        centered: true,
        viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]).with_min_inner_size([360.0, 480.0]).with_title("Castella").with_decorations(false),
        ..Default::default()
    };
    eframe::run_native("castella-anime", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}
