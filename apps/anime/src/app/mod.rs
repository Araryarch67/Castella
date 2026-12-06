//! The app shell: state, routing between pages, and the eframe entry point. Pages, panels and
//! chrome live in the child modules; each adds `impl App` methods.

mod activity;
mod common;
mod desktop;
mod home;
mod library;
mod navigation;
mod routes;
mod search;
mod settings_tab;
#[cfg(test)]
mod tests;
mod transition;

use crate::history::Kind;
use crate::{Standalone, api, batch, comic, detail, layout, novel, pages, player, presence, reader, settings, titlebar};
use common::*;
use navigation::{BATCH_TAB, SETTINGS_TAB, TABS};

use std::sync::Arc;

use api::{Anime, Genre, Home, Images, Slot};
use castella::theme;
use castella::*;
use eframe::egui;
use egui::load::SizedTexture;
use egui::{Color32, Margin, Rect, RichText, Ui, Vec2, pos2};
use player::clock;

/// Side margin on the landing page.
const HOME_SIDE: f32 = 38.0;
/// Side margin on the other pages and the floating bars.
const SIDE: f32 = 25.0;
/// Anime and manga posters are roughly 5:7.
const POSTER: Vec2 = Vec2::new(143.0, 200.0);

pub(crate) struct App {
    images: Images,
    home_job: Slot<Home>,
    home: Option<Arc<Home>>,
    error: Option<String>,
    tab: usize,
    playing: bool,
    query: String,
    /// What the Cari tab searches: anime, manga or novels.
    search_kind: Kind,
    /// Text last sent to the search endpoint (empty for genre browsing).
    searched: String,
    edited_at: f64,
    search_job: Option<Slot<Vec<Anime>>>,
    results: Option<Result<Vec<Anime>, String>>,
    results_title: String,
    /// Loads further pages of the current results; `page` is the last one requested.
    pager: Option<Pager>,
    /// Genre whose first page is loading, to drop it if the provider cannot serve it.
    genre_open: Option<String>,
    page: u32,
    more_job: Option<Slot<Vec<Anime>>>,
    exhausted: bool,
    genres_job: Option<Slot<Vec<Genre>>>,
    genres: Vec<Genre>,
    /// The genre list failed to load; shown with a retry instead of refetching every frame.
    genres_error: Option<String>,
    library_query: String,
    /// Pustaka section: 0 history, 1 saved, 2 local videos.
    library_view: usize,
    /// Imported local video folders (Pustaka).
    shelves: Vec<crate::local::Shelf>,
    import_path: String,
    /// The native folder dialog is open.
    folder_job: Option<Slot<std::path::PathBuf>>,
    detail: Option<detail::Detail>,
    comic: Option<comic::ComicPage>,
    /// Batch downloads or novels: full pages with their own back stack.
    standalone: Option<Box<dyn Standalone>>,
    /// The Batch tab, opened on first visit.
    batch: Option<batch::BatchPage>,
    reader: Option<reader::Reader>,
    player: Option<player::Player>,
    player_open: bool,
    mini_menu: bool,
    /// A chapter the user wants to read while anime is playing, waiting on the dialog.
    read_pending: Option<reader::Reader>,
    /// Settings section opened from the Pengaturan menu.
    settings_sub: Option<settings::Sub>,
    presence: presence::Presence,
    /// Which page was on screen last frame, to settle layout before showing a new one.
    route: u64,
    /// The window has been sized and centred on its monitor.
    placed: bool,
    /// Tab transition: the tab sliding out, when the switch happened, and +1 / -1 for direction.
    tab_from: usize,
    tab_shown: usize,
    tab_since: f64,
    tab_dir: f32,
}

/// Fetches one page (from 1) of a result list.
pub(crate) type Pager = Arc<dyn Fn(u32) -> Result<Vec<Anime>, String> + Send + Sync>;

impl App {
    pub(crate) fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        crate::system::bstation::load();
        M3Theme::with_variant(0x8C4A60, Variant::Monochrome).pure_black().apply(ctx);
        ctx.set_theme(egui::Theme::Dark);
        // Optional start tab as first argument (0 home, 1 search, 2 library, 3 settings).
        let tab = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(0);
        Self {
            images: Images::default(),
            home_job: api::spawn(ctx, api::fetch_home),
            home: None,
            error: None,
            tab,
            playing: false,
            query: String::new(),
            search_kind: Kind::Anime,
            searched: String::new(),
            edited_at: 0.0,
            search_job: None,
            results: None,
            results_title: String::new(),
            pager: None,
            genre_open: None,
            page: 1,
            more_job: None,
            exhausted: false,
            genres_job: None,
            genres: Vec::new(),
            genres_error: None,
            library_query: String::new(),
            library_view: 0,
            shelves: crate::local::load(),
            import_path: String::new(),
            folder_job: None,
            detail: None,
            comic: None,
            standalone: None,
            batch: None,
            reader: None,
            player: None,
            player_open: false,
            mini_menu: false,
            read_pending: None,
            settings_sub: None,
            presence: presence::Presence::start(),
            route: 0,
            placed: false,
            tab_from: 0,
            tab_shown: 0,
            tab_since: f64::NEG_INFINITY,
            tab_dir: 1.0,
        }
    }

    /// Move a finished home fetch into `home` / `error`.
    fn poll(&mut self) {
        let done = self.home_job.lock().ok().and_then(|mut s| s.take());
        match done {
            Some(Ok(h)) => self.home = Some(Arc::new(h)),
            Some(Err(e)) => self.error = Some(e),
            None => {}
        }
    }

    fn art(&mut self, ctx: &egui::Context, url: &str) -> Option<SizedTexture> {
        self.images.get(ctx, url)
    }

    /// The `i`-th ongoing anime poster, for decorative spots (tiles, promo strip).
    fn poster(&mut self, ctx: &egui::Context, i: usize) -> Option<SizedTexture> {
        let url = self.home.as_ref().and_then(|h| h.ongoing.get(i % h.ongoing.len().max(1))).map(|a| a.poster.clone())?;
        self.art(ctx, &url)
    }
}

impl eframe::App for App {
    /// Stop the decoders before the process ends (dropping the player kills them).
    fn on_exit(&mut self) {
        self.player = None;
    }

    /// Report what the system bars and keyboard cover as egui's safe area (content_rect), which
    /// `ui` keeps pages inside and anchored areas stay clear of.
    #[cfg(target_os = "android")]
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        use std::sync::Mutex;
        use std::time::{Duration, Instant};
        // JNI is slow-ish, so the insets are re-read once a second (rotation, bar changes).
        static CACHE: Mutex<Option<(Instant, Option<[f32; 4]>)>> = Mutex::new(None);
        let Ok(mut cache) = CACHE.lock() else { return };
        if cache.is_none_or(|(at, _)| at.elapsed() > Duration::from_secs(1)) {
            *cache = Some((Instant::now(), crate::system::android::insets()));
        }
        if let Some((_, Some([l, t, r, b]))) = *cache {
            let ppp = ctx.pixels_per_point();
            raw.safe_area_insets = Some(egui::SafeAreaInsets(egui::epaint::MarginF32 { left: l / ppp, top: t / ppp, right: r / ppp, bottom: b / ppp }));
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        // The root Ui spans the whole viewport, under the system bars; keep pages in the safe area.
        let mut safe = ui.new_child(egui::UiBuilder::new().max_rect(ui.ctx().content_rect()));
        let ui = &mut safe;
        splash(ui.ctx());
        if !self.placed {
            self.placed = titlebar::center(ui.ctx());
        }
        self.poll();
        let activity = self.activity();
        self.presence.set(activity);
        // A new page's first pass measures with stale sizes (scroll areas, columns, panels), so
        // it would show one frame laid out wrong and then jump. Discard that pass: egui reruns the
        // frame immediately and only the settled layout is painted.
        let route = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (self.tab, self.player_open, self.reader.is_some(), self.comic.as_ref().map(|c| c.slug.clone()), self.detail.as_ref().map(|d| d.anime.anime_id.clone())).hash(&mut h);
            self.standalone.as_ref().map(|p| (p.title(), p.key())).hash(&mut h);
            self.batch.as_ref().map(|b| b.key()).hash(&mut h);
            h.finish()
        };
        if route != self.route {
            self.route = route;
            ui.ctx().request_discard("page changed");
        }
        // Custom window chrome, hidden while the player is fullscreen.
        let narrow = !layout::expanded(ui.available_width());
        if !self.player.as_ref().is_some_and(|p| self.player_open && p.is_fullscreen()) {
            let settings_sub = self.settings_sub.filter(|_| self.tab == SETTINGS_TAB);
            let can_back = self.player_open
                || self.reader.is_some()
                || self.comic.is_some()
                || self.standalone.is_some()
                || self.detail.is_some()
                || settings_sub.is_some()
                || self.batch_open();
            let page = if self.player_open {
                "Pemutar"
            } else if self.reader.is_some() {
                "Baca manga"
            } else if self.comic.is_some() {
                "Manga"
            } else if let Some(p) = &self.standalone {
                p.title()
            } else if self.detail.is_some() {
                "Anime"
            } else if let Some(sub) = settings_sub {
                sub.title()
            } else {
                TABS[self.tab.min(SETTINGS_TAB)].1
            };
            // The phone layout has no title bar, like a real phone app. Pages without their own
            // back button (batch, novel, settings sections) get a floating one instead.
            let own_back = self.player_open || self.reader.is_some() || self.comic.is_some() || self.detail.is_some();
            if narrow {
                // The phone's Back key (winit reports it as BrowserBack and keeps it from closing the app).
                let key = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::BrowserBack));
                if can_back && (key || !own_back && floating_back(ui.ctx())) {
                    self.go_back(ui.ctx());
                }
            } else if titlebar::show(ui, page, can_back) {
                self.go_back(ui.ctx());
            }
            titlebar::resize_edges(ui.ctx());
        }
        let width = ui.available_width();
        let frame = egui::Frame::new().fill(ui.visuals().panel_fill);
        let ctx = ui.ctx().clone();
        if let Some(p) = &mut self.player {
            p.tick(&ctx);
        }
        let full = width;
        let wide = layout::expanded(full);
        // Desktop: content sits in a rounded surface panel inset from the window, as in the reference.
        let panel = if wide {
            let s = M3Theme::scheme(ui);
            egui::Frame::new().fill(theme::c(s.surface_container_low)).corner_radius(12).outer_margin(Margin { left: 0, right: 8, top: 8, bottom: 8 })
        } else {
            frame
        };
        if self.player_open && self.player.is_some() {
            let fullscreen = self.player.as_ref().is_some_and(player::Player::is_fullscreen);
            if wide && !fullscreen {
                self.rail(ui);
                self.player_page(ui, panel);
            } else {
                self.player_page(ui, frame);
            }
            return;
        }
        if let Some(r) = &mut self.reader {
            let images = &mut self.images;
            let action = egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::BLACK)).show(ui, |ui| r.page_ui(ui, images)).inner;
            if let reader::Action::Close = action {
                self.reader = None;
            }
            return;
        }
        // Expanded windows: M3 navigation rail instead of the floating bottom bar.
        if wide {
            self.rail(ui);
        }
        let offset = if wide { layout::RAIL } else { 0.0 };
        let mut width = full - offset;
        let desk = wide && self.player.is_some();
        if desk {
            self.desktop_bar(ui);
            if full >= layout::NOW_PLAYING_MIN {
                self.now_playing(ui);
                width -= layout::NOW_PLAYING;
            }
        }
        let frame = panel;
        let bars = !desk;
        if self.comic.is_some() {
            self.comic_page(ui, frame);
            if bars {
                self.bottom_bars(ui, width, false, offset);
            }
            return;
        }
        if self.standalone.is_some() {
            self.standalone_page(ui, frame);
            if bars {
                self.bottom_bars(ui, width, false, offset);
            }
            return;
        }
        if self.detail.is_some() {
            self.detail_page(ui, frame, width, offset);
            if bars {
                self.bottom_bars(ui, width, false, offset);
            }
            return;
        }
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            self.tab_pages(ui);
            grain(ui, ui.max_rect());
        });

        if bars {
            self.bottom_bars(ui, width, !wide, offset);
        }
    }
}

/// Launch splash over the first moments: the logo eases in, holds, then the whole cover fades
/// away onto the already-loading home page. Swallows input while it is up.
fn splash(ctx: &egui::Context) {
    const HOLD: f32 = 1.1;
    const FADE: f32 = 0.35;
    let t = ctx.input(|i| i.time) as f32;
    if t > HOLD + FADE {
        return;
    }
    ctx.request_repaint();
    let ease = |x: f32| 1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3);
    let cover = 1.0 - ease((t - HOLD) / FADE);
    let screen = ctx.viewport_rect();
    egui::Area::new(egui::Id::unique("splash")).order(egui::Order::Tooltip).fixed_pos(screen.min).constrain(false).show(ctx, |ui| {
        let (rect, _) = ui.allocate_exact_size(screen.size(), egui::Sense::click_and_drag());
        let s = M3Theme::scheme(ui);
        let p = ui.painter();
        p.rect_filled(rect, 0, theme::c(s.surface).gamma_multiply(cover));
        let grow = ease(t / 0.6);
        let alpha = grow * cover;
        let size = 112.0 * (0.8 + 0.2 * grow) * (1.0 + 0.15 * (1.0 - cover));
        let center = rect.center() - Vec2::new(0.0, 20.0);
        if let Some(logo) = crate::system::logo(ctx) {
            egui::Image::from_texture(SizedTexture::from_handle(&logo))
                .corner_radius(size * 0.28)
                .tint(Color32::WHITE.gamma_multiply(alpha))
                .paint_at(ui, Rect::from_center_size(center, Vec2::splat(size)));
        }
        let font = castella::type_style("titleLarge").resolve(ui.style());
        p.text(center + Vec2::new(0.0, size / 2.0 + 20.0 + 8.0 * (1.0 - grow)), egui::Align2::CENTER_TOP, "Castella", font, theme::c(s.on_surface).gamma_multiply(alpha));
    });
}
