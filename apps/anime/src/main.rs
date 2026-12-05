//! Anime + manga app on the Sanka Vollerei API: `cargo run -p castella-anime`.
//! Layout numbers are measured from the reference screenshots (390dp-wide phone).
mod api;
mod comic;
mod detail;
mod layout;
mod player;
mod profile;
mod reader;

use std::sync::Arc;

use api::{Anime, Genre, Home, Images, Slot};
use castella::theme;
use castella::*;
use eframe::egui;
use egui::load::SizedTexture;
use egui::{Color32, Margin, Rect, RichText, Ui, Vec2};
use player::clock;

/// Side margin on the landing page.
const HOME_SIDE: f32 = 38.0;
/// Side margin on the other pages and the floating bars.
const SIDE: f32 = 25.0;
/// Anime and manga posters are roughly 5:7.
const POSTER: Vec2 = Vec2::new(143.0, 200.0);

struct App {
    images: Images,
    home_job: Slot<Home>,
    home: Option<Arc<Home>>,
    error: Option<String>,
    tab: usize,
    playing: bool,
    query: String,
    /// Text last sent to the search endpoint (empty for genre browsing).
    searched: String,
    edited_at: f64,
    search_job: Option<Slot<Vec<Anime>>>,
    results: Option<Result<Vec<Anime>, String>>,
    results_title: String,
    genres_job: Option<Slot<Vec<Genre>>>,
    genres: Vec<Genre>,
    library_query: String,
    chip: usize,
    promo_open: bool,
    detail: Option<detail::Detail>,
    comic: Option<comic::ComicPage>,
    reader: Option<reader::Reader>,
    player: Option<player::Player>,
    player_open: bool,
    mini_menu: bool,
    /// A chapter the user wants to read while anime is playing, waiting on the dialog.
    read_pending: Option<reader::Reader>,
    /// Tab transition: the tab sliding out, when the switch happened, and +1 / -1 for direction.
    tab_from: usize,
    tab_shown: usize,
    tab_since: f64,
    tab_dir: f32,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        M3Theme::with_variant(0x8C4A60, Variant::Monochrome).pure_black().apply(ctx);
        ctx.set_theme(egui::Theme::Dark);
        // Optional start tab as first argument (0 home, 1 search, 2 library, 3 profile).
        let tab = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(0);
        Self {
            images: Images::default(),
            home_job: api::spawn(ctx, api::fetch_home),
            home: None,
            error: None,
            tab,
            playing: false,
            query: String::new(),
            searched: String::new(),
            edited_at: 0.0,
            search_job: None,
            results: None,
            results_title: String::new(),
            genres_job: None,
            genres: Vec::new(),
            library_query: String::new(),
            chip: 0,
            promo_open: true,
            detail: None,
            comic: None,
            reader: None,
            player: None,
            player_open: false,
            mini_menu: false,
            read_pending: None,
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

    fn home(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let data = self.home.clone();
        let first = data.as_ref().and_then(|h| h.ongoing.first());
        let art = first.and_then(|a| self.images.get(&ctx, &a.poster));
        let (overline, title) = match first {
            Some(a) => (format!("Episode {} - tayang {}", a.episodes.unwrap_or(0), a.release_day.as_deref().unwrap_or("")), a.title.clone()),
            None if self.error.is_some() => ("Gagal memuat".to_owned(), "Periksa koneksi".to_owned()),
            None => ("Memuat...".to_owned(), String::new()),
        };
        let mut open: Option<Anime> = None;
        let mut open_comic: Option<api::Comic> = None;
        let pad = layout::inset(ui.available_width(), HOME_SIDE);
        if hero(ui, art, &overline, &title, "Tonton", pad).clicked() {
            open = first.cloned();
        }

        if let Some(err) = self.error.clone() {
            let retry = padded(ui, HOME_SIDE, |ui| {
                ui.label(RichText::new(err).text_style(type_style("bodyMedium")).color(ui.visuals().error_fg_color));
                button(ui, ButtonKind::Tonal, "Coba lagi").clicked()
            });
            if retry {
                self.error = None;
                self.home_job = api::spawn(&ctx, api::fetch_home);
            }
        }

        let ongoing = data.as_ref().map_or(&[][..], |h| &h.ongoing[..]);
        let completed = data.as_ref().map_or(&[][..], |h| &h.completed[..]);
        let manga = data.as_ref().map_or(&[][..], |h| &h.manga[..]);

        ui.add_space(12.0);
        padded(ui, HOME_SIDE, |ui| section_header(ui, "Sedang tayang", None));
        carousel(ui, "ongoing", HOME_SIDE, |ui| {
            if ongoing.is_empty() {
                for _ in 0..3 {
                    media_card(ui, None, "", "", POSTER);
                }
            }
            for a in ongoing.iter().skip(1) {
                let art = self.art(&ctx, &a.poster);
                let sub = format!("Episode {} - {}", a.episodes.unwrap_or(0), a.release_day.as_deref().unwrap_or(""));
                if media_card(ui, art, &a.title, &sub, POSTER).clicked() {
                    open = Some(a.clone());
                }
            }
        });

        ui.add_space(28.0);
        padded(ui, HOME_SIDE, |ui| {
            section_header(ui, "Baru tamat", None);
            ui.spacing_mut().item_spacing.y = 4.0;
            for (i, a) in completed.iter().take(5).enumerate() {
                let art = self.art(&ctx, &a.poster);
                let sub = format!("Skor {} - {} episode", a.score.as_deref().unwrap_or("-"), a.episodes.unwrap_or(0));
                if list_item(ui, Some(i + 1), art, &a.title, &sub).row.clicked() {
                    open = Some(a.clone());
                }
            }
        });

        ui.add_space(28.0);
        padded(ui, HOME_SIDE, |ui| section_header(ui, "Manga populer", None));
        carousel(ui, "manga", HOME_SIDE, |ui| {
            for c in manga.iter().take(16) {
                let art = self.art(&ctx, &c.image);
                if media_card(ui, art, &c.title, c.chapter.as_deref().unwrap_or(""), POSTER).clicked() {
                    open_comic = Some(c.clone());
                }
            }
        });
        if let Some(a) = open {
            self.detail = Some(detail::Detail::open(&ctx, a));
        }
        if let Some(slug) = open_comic.as_ref().and_then(api::Comic::slug) {
            self.comic = Some(comic::ComicPage::open(&ctx, open_comic.unwrap(), slug));
        }
    }

    fn run_search(&mut self, ctx: &egui::Context, title: String, job: impl FnOnce() -> Result<Vec<Anime>, String> + Send + 'static) {
        self.results = None;
        self.results_title = title;
        self.search_job = Some(api::spawn(ctx, job));
    }

    fn clear_search(&mut self) {
        self.query.clear();
        self.searched.clear();
        self.results = None;
        self.search_job = None;
    }

    fn search(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if let Some(done) = self.search_job.as_ref().and_then(|j| j.lock().ok().and_then(|mut s| s.take())) {
            self.results = Some(done);
            self.search_job = None;
        }
        if let Some(Ok(g)) = self.genres_job.as_ref().and_then(|j| j.lock().ok().and_then(|mut s| s.take())) {
            self.genres = g;
        }
        if self.genres.is_empty() && self.genres_job.is_none() {
            self.genres_job = Some(api::spawn(&ctx, api::fetch_genres));
        }
        let mut open: Option<Anime> = None;
        padded(ui, SIDE, |ui| {
            ui.add_space(56.0);
            page_header(ui, "Cari");
            ui.add_space(12.0);
            let before = self.query.clone();
            let field = search_field(ui, &mut self.query, "Cari judul anime...");
            let now = ui.input(|i| i.time);
            if self.query != before {
                self.edited_at = now;
            }
            // Search as you type (after a short pause) or on Enter; needs at least two characters.
            let q = self.query.trim().to_owned();
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if q.chars().count() >= 2 && q != self.searched {
                if enter || now - self.edited_at > 0.5 {
                    self.searched = q.clone();
                    let query = q.clone();
                    self.run_search(&ctx, format!("Hasil untuk \"{q}\""), move || api::search_anime(&query));
                } else {
                    ctx.request_repaint_after(std::time::Duration::from_millis(500));
                }
            } else if q.is_empty() && !self.searched.is_empty() {
                self.clear_search();
            }
            ui.add_space(20.0);
            if self.results.is_some() || self.search_job.is_some() {
                open = self.results_view(ui);
            } else {
                self.browse_view(ui);
            }
        });
        if let Some(a) = open {
            self.detail = Some(detail::Detail::open(&ctx, a));
        }
    }

    /// Search or genre results as list rows. Returns a tapped anime.
    fn results_view(&mut self, ui: &mut Ui) -> Option<Anime> {
        let ctx = ui.ctx().clone();
        let weak = ui.visuals().weak_text_color();
        let mut back = false;
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(RichText::new(&self.results_title).text_style(type_style("titleLarge"))).truncate());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                back = icon_button(ui, Icon::Close, 40.0).on_hover_text("Tutup hasil").clicked();
            });
        });
        if back {
            self.clear_search();
            return None;
        }
        let mut open = None;
        match &self.results {
            None => {
                ui.add_space(24.0);
                ui.vertical_centered(|ui| loading_indicator(ui, 48.0, false));
            }
            Some(Err(e)) => {
                ui.label(RichText::new(e).text_style(type_style("bodyMedium")).color(ui.visuals().error_fg_color));
            }
            Some(Ok(list)) if list.is_empty() => {
                ui.add_space(12.0);
                ui.label(RichText::new("Tidak ada anime yang cocok. Coba kata kunci lain.").text_style(type_style("bodyLarge")).color(weak));
            }
            Some(Ok(list)) => {
                let list = list.clone();
                ui.label(RichText::new(format!("{} anime", list.len())).text_style(type_style("bodyMedium")).color(weak));
                ui.spacing_mut().item_spacing.y = 4.0;
                for a in &list {
                    let art = self.images.get(&ctx, &a.poster);
                    let mut sub = Vec::new();
                    if let Some(s) = a.score.as_deref().filter(|s| !s.is_empty()) {
                        sub.push(format!("Skor {s}"));
                    }
                    if let Some(st) = a.status.as_deref().filter(|s| !s.is_empty()) {
                        sub.push(st.to_owned());
                    }
                    if let Some(n) = a.episodes {
                        sub.push(format!("{n} episode"));
                    }
                    if list_item(ui, None, art, &clean_title(&a.title), &sub.join(" - ")).row.clicked() {
                        open = Some(a.clone());
                    }
                }
            }
        }
        open
    }

    /// Genre tiles plus every genre as chips.
    fn browse_view(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.label(RichText::new("Genre populer").text_style(type_style("titleLarge")));
        ui.add_space(4.0);
        let gap = 12.0;
        let cols = if ui.available_width() >= 700.0 { 4 } else { 2 };
        let tile = Vec2::new((ui.available_width() - gap * (cols - 1) as f32) / cols as f32, 84.0);
        let genres = [
            ("Aksi", "action", 0x6B6232),
            ("Romansa", "romance", 0x6E2B2B),
            ("Komedi", "comedy", 0x4E5A3C),
            ("Fantasi", "fantasy", 0x4D3F6B),
            ("Petualangan", "adventure", 0x3E5566),
            ("Horor", "horror", 0x3A3A3A),
            ("Slice of Life", "slice-of-life", 0x6B4C3B),
            ("Olahraga", "sports", 0x5A5A5A),
        ];
        let mut pick: Option<(String, String)> = None;
        for (row, pair) in genres.chunks(cols).enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (k, &(name, id, tint)) in pair.iter().enumerate() {
                    let n = row * cols + k;
                    let tint = Color32::from_rgb((tint >> 16) as u8, (tint >> 8) as u8, tint as u8);
                    let art = [self.poster(&ctx, n), self.poster(&ctx, n + 3)];
                    if category_tile(ui, name, tint, art, tile).clicked() {
                        pick = Some((name.to_owned(), id.to_owned()));
                    }
                }
            });
            ui.add_space(gap - ui.spacing().item_spacing.y);
        }
        if !self.genres.is_empty() {
            ui.add_space(16.0);
            ui.label(RichText::new("Semua genre").text_style(type_style("titleLarge")));
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(8.0);
                for g in &self.genres {
                    if pill_chip(ui, false, &g.title).clicked() {
                        pick = Some((g.title.clone(), g.genre_id.clone()));
                    }
                }
            });
        }
        if let Some((name, id)) = pick {
            self.query.clear();
            self.searched.clear();
            self.run_search(&ctx, format!("Genre {name}"), move || api::genre_anime(&id));
        }
    }

    fn library(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        padded(ui, SIDE, |ui| {
            ui.add_space(56.0);
            page_header(ui, "Pustaka");
            ui.add_space(12.0);
            search_field(ui, &mut self.library_query, "Cari di pustaka Anda");
            ui.add_space(20.0);
            let labels = ["Semua", "Anime", "Manga", "Riwayat", "Genre", "Diunduh"];
            for row in labels.chunks(3).enumerate() {
                chip_group(ui, row.1, row.0 * 3, &mut self.chip);
                ui.add_space(4.0);
            }
            ui.add_space(16.0);
            if self.promo_open {
                panel(ui, |ui| {
                    let (strip, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 64.0), egui::Sense::hover());
                    for i in 0..5 {
                        let r = Rect::from_min_size(strip.min + Vec2::new(i as f32 * 76.0, 0.0), Vec2::splat(60.0));
                        match self.poster(&ctx, i) {
                            Some(t) if r.right() <= strip.right() - 40.0 => egui::Image::from_texture(t).uv(cover_uv(t.size, r.size())).corner_radius(14).paint_at(ui, r),
                            _ => {}
                        }
                    }
                    let close = Rect::from_center_size(egui::pos2(strip.right() - 14.0, strip.top() + 14.0), Vec2::splat(28.0));
                    // new_child: the button overlays the strip without moving the layout cursor.
                    if ui.new_child(egui::UiBuilder::new().max_rect(close)).add(|ui: &mut Ui| icon_button(ui, Icon::Close, 28.0)).clicked() {
                        self.promo_open = false;
                    }
                    ui.add_space(16.0);
                    ui.label(RichText::new("Simpan anime & manga favoritmu di sini!").text_style(type_style("headlineSmall")));
                });
            }
            ui.add_space(56.0);
            ui.label(
                RichText::new("Belum ada apa pun di sini. Simpan anime atau manga dari halaman detail untuk mengisi pustaka.")
                    .text_style(type_style("bodyLarge"))
                    .color(ui.visuals().weak_text_color()),
            );
        });
    }

    fn profile(&mut self, ui: &mut Ui) {
        profile::page(ui, &profile::User { name: "Asta", id: "USR#15554073654", joined: "2 Des 2026" }, SIDE);
    }
}

/// Otakudesu titles carry a subtitle note; drop it for display.
fn clean_title(t: &str) -> String {
    t.replace(" Subtitle Indonesia", "").replace(" Sub Indo", "")
}

/// Vertical page scroller pinned to the window width, so wrapped text and full-width rows never
/// measure against content that grew wider than the screen.
fn page_scroll<R>(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, add: impl FnOnce(&mut Ui) -> R) -> egui::scroll_area::ScrollAreaOutput<R> {
    let width = ui.available_width();
    egui::ScrollArea::vertical().id_salt(id).auto_shrink(false).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
        ui.set_max_width(width);
        add(ui)
    })
}

/// Side-padded block, for everything except carousels; centred and capped on wide windows.
fn padded<R>(ui: &mut Ui, side: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    layout::column(ui, side, add)
}

/// Edge-to-edge horizontal carousel whose first item lines up with the padded content.
fn carousel(ui: &mut Ui, id: &str, side: f32, add: impl FnOnce(&mut Ui)) {
    // Line the first card up with the centred column on wide windows.
    let side = layout::inset(ui.available_width(), side);
    egui::ScrollArea::horizontal().id_salt(id).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            ui.add_space(side - 16.0);
            add(ui);
            ui.add_space(side - 16.0);
        });
    });
}

/// Chips inside a slightly lighter pill container, like the reference library filters.
fn chip_group(ui: &mut Ui, labels: &[&str], first: usize, selected: &mut usize) {
    egui::Frame::new().fill(castella::theme::c(M3Theme::scheme(ui).surface_container_low)).corner_radius(shape::FULL).inner_margin(Margin::same(4)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (k, label) in labels.iter().enumerate() {
                if pill_chip(ui, *selected == first + k, label).clicked() {
                    *selected = first + k;
                }
            }
        });
    });
}

impl eframe::App for App {
    /// Stop the decoders before the process ends (dropping the player kills them).
    fn on_exit(&mut self) {
        self.player = None;
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.poll();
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

impl App {
    /// Tab content with a horizontal slide in tab-bar order: going right, the old page slides out
    /// to the left while the new one comes in from the right (and the reverse going left).
    fn tab_pages(&mut self, ui: &mut Ui) {
        const DURATION: f64 = 0.35;
        let now = ui.input(|i| i.time);
        let shown = self.tab_shown;
        if self.tab != shown {
            self.tab_dir = if self.tab > shown { 1.0 } else { -1.0 };
            self.tab_from = shown;
            self.tab_since = now;
        }
        let t = ((now - self.tab_since) / DURATION).clamp(0.0, 1.0) as f32;
        // Emphasized decelerate, roughly M3's curve for incoming content.
        let e = 1.0 - (1.0 - t).powi(4);
        let full = ui.max_rect();
        let travel = full.width() * 0.3;
        if t < 1.0 {
            ui.ctx().request_repaint();
            let out = self.tab_from;
            self.tab_layer(ui, out, full, -self.tab_dir * e * travel, (1.0 - e * 1.6).max(0.0));
        }
        let tab = self.tab;
        self.tab_layer(ui, tab, full, self.tab_dir * (1.0 - e) * travel, e);
        self.tab_shown = self.tab;
    }

    /// One tab's page, shifted by `dx` and faded; the same id per tab keeps its scroll position
    /// whether it is sliding in, sliding out or still.
    fn tab_layer(&mut self, ui: &mut Ui, tab: usize, full: Rect, dx: f32, opacity: f32) {
        let b = egui::UiBuilder::new().max_rect(full.translate(Vec2::new(dx, 0.0))).id_salt(("tab", tab));
        ui.scope_builder(b, |ui| {
            ui.set_clip_rect(full);
            ui.multiply_opacity(opacity);
            page_scroll(ui, tab, |ui| {
                ui.spacing_mut().item_spacing.y = 12.0;
                match tab {
                    0 => self.home(ui),
                    1 => self.search(ui),
                    2 => self.library(ui),
                    _ => self.profile(ui),
                }
                ui.add_space(190.0); // room for the floating mini player and nav
            });
        });
    }
}

#[derive(Clone, Copy)]
enum MiniAction {
    Open,
    Next,
    Detail,
    Close,
}

impl App {
    /// Desktop navigation rail; a tap leaves detail pages and the player page for that tab.
    fn rail(&mut self, ui: &mut Ui) {
        let rail_frame = egui::Frame::new().fill(ui.visuals().panel_fill).inner_margin(8);
        let tapped = egui::Panel::left("rail")
            .exact_size(layout::RAIL)
            .resizable(false)
            .show_separator_line(false)
            .frame(rail_frame)
            .show(ui, |ui| {
                let items = [(Icon::Home, "Beranda"), (Icon::Search, "Cari"), (Icon::Library, "Pustaka"), (Icon::Person, "Profil")];
                let t = navigation_rail(ui, self.tab, &items, 1);
                grain(ui, ui.max_rect().expand(8.0));
                t
            })
            .inner;
        if let Some(i) = tapped {
            self.tab = i;
            self.detail = None;
            self.comic = None;
            self.player_open = false;
        }
    }

    /// Desktop player bar along the bottom: seekable wavy progress, now playing, transport, volume.
    fn desktop_bar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let Some(p) = &self.player else { return };
        let art = self.art(&ctx, &p.poster.clone());
        let s = M3Theme::scheme(ui);
        let mut open = false;
        let mut close = false;
        egui::Panel::bottom("player-bar")
            .exact_size(92.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(ui.visuals().panel_fill).inner_margin(Margin { left: 8, right: 16, top: 0, bottom: 8 }))
            .show(ui, |ui| {
                let Some(p) = &mut self.player else { return };
                let full = ui.max_rect();
                let (pos, dur, playing) = p.playback.as_ref().map_or((0.0, 0.0, false), |pb| (pb.position(), pb.duration, pb.is_playing()));
                // Progress line with times at both ends.
                let line = Rect::from_min_max(full.min, egui::pos2(full.right(), full.top() + 24.0));
                let style = type_style("labelSmall").resolve(ui.style());
                let weak = theme::c(s.on_surface_variant);
                ui.painter().text(egui::pos2(line.left(), line.center().y), egui::Align2::LEFT_CENTER, clock(pos), style.clone(), weak);
                ui.painter().text(egui::pos2(line.right(), line.center().y), egui::Align2::RIGHT_CENTER, if dur > 0.0 { clock(dur) } else { "--:--".to_owned() }, style, weak);
                let mut t = if dur > 0.0 { pos / dur } else { 0.0 };
                let slider = Rect::from_min_max(egui::pos2(line.left() + 52.0, line.top()), egui::pos2(line.right() - 52.0, line.bottom()));
                let r = ui.scope_builder(egui::UiBuilder::new().max_rect(slider), |ui| wavy_slider(ui, &mut t, slider.width(), playing)).inner;
                if (r.drag_stopped() || r.clicked())
                    && let Some(pb) = &mut p.playback
                {
                    pb.seek(&ctx, t * pb.duration);
                }

                let row = Rect::from_min_max(egui::pos2(full.left(), line.bottom()), full.max);
                // Left: art and titles, opens the player.
                let left = Rect::from_min_size(row.min, egui::vec2(340.0f32.min(row.width() * 0.3), row.height()));
                let hit = ui.interact(left, ui.scope_id().with("bar-now"), egui::Sense::click());
                if hit.hovered() {
                    ui.painter().rect_filled(left, 16, theme::c(s.on_surface).gamma_multiply(0.06));
                }
                let thumb = Rect::from_min_size(left.min + egui::vec2(8.0, (left.height() - 52.0) / 2.0), Vec2::splat(52.0));
                match art {
                    Some(t) => egui::Image::from_texture(t).uv(cover_uv(t.size, thumb.size())).corner_radius(12).paint_at(ui, thumb),
                    None => {
                        ui.painter().rect_filled(thumb, 12, theme::c(s.surface_container_highest));
                    }
                }
                let text = Rect::from_min_max(egui::pos2(thumb.right() + 12.0, left.top()), egui::pos2(left.right() - 8.0, left.bottom()));
                ui.scope_builder(egui::UiBuilder::new().max_rect(text).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
                    ui.add_space((text.height() - 40.0) / 2.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ui.add(egui::Label::new(RichText::new(&p.anime).text_style(type_style("titleSmall"))).truncate().selectable(false));
                    ui.add(egui::Label::new(RichText::new(format!("Episode {}", p.number())).text_style(type_style("bodySmall")).color(weak)).selectable(false));
                });
                open |= hit.clicked();

                // Centre: replay 10, morphing play shape, forward 10, next episode.
                let c0 = row.center();
                let on = theme::c(s.on_surface);
                for (dx, icon, delta) in [(-64.0, Icon::Replay10, -10.0), (64.0, Icon::Forward10, 10.0)] {
                    let r = Rect::from_center_size(c0 + egui::vec2(dx, 0.0), Vec2::splat(44.0));
                    if ui.put(r, |ui: &mut Ui| standard_icon_button(ui, icon, 44.0, on)).clicked()
                        && let Some(pb) = &mut p.playback
                    {
                        pb.seek(&ctx, pb.position() + delta);
                    }
                }
                let next = Rect::from_center_size(c0 + egui::vec2(120.0, 0.0), Vec2::splat(44.0));
                if p.next_number().is_some() && ui.put(next, |ui: &mut Ui| standard_icon_button(ui, Icon::SkipNext, 44.0, on)).on_hover_text("Episode berikutnya").clicked() {
                    p.next(&ctx);
                }
                let m = ctx.animate_value_with_time(ui.scope_id().with("bar-morph"), if playing { 1.0 } else { 0.0 }, 0.35);
                let play = ui.interact(Rect::from_center_size(c0, Vec2::splat(52.0)), ui.scope_id().with("bar-play"), egui::Sense::click());
                let size = if play.is_pointer_button_down_on() { 46.0 } else { 52.0 };
                let spin = ui.input(|i| i.time) as f32 * 0.6 * m;
                paint_morph_shape(ui.painter(), Rect::from_center_size(c0, Vec2::splat(size)), shapes::FLOWER, shapes::COOKIE_4, m, spin, on);
                let icon = if playing { Icon::Pause } else { Icon::Play };
                paint_icon(ui.painter(), Rect::from_center_size(c0 + egui::vec2(if playing { 0.0 } else { 1.5 }, 0.0), Vec2::splat(24.0)), icon, theme::c(s.surface));
                if play.clicked()
                    && let Some(pb) = &mut p.playback
                {
                    pb.toggle(&ctx);
                }
                if playing {
                    ctx.request_repaint();
                }

                // Right: volume, open the full player, close.
                let right = Rect::from_min_max(egui::pos2(row.right() - 300.0, row.top()), row.max);
                ui.scope_builder(egui::UiBuilder::new().max_rect(right).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    close |= standard_icon_button(ui, Icon::Close, 40.0, on).on_hover_text("Tutup pemutar").clicked();
                    open |= standard_icon_button(ui, Icon::Fullscreen, 40.0, on).on_hover_text("Buka pemutar").clicked();
                    ui.add_space(8.0);
                    let mut v = p.volume() as f32 / 100.0;
                    let vr = wavy_slider(ui, &mut v, 110.0, false);
                    if vr.changed() || vr.dragged() {
                        p.apply_volume((v * 100.0).round() as u8);
                    }
                    let icon = if p.volume() == 0 { Icon::VolumeOff } else { Icon::VolumeUp };
                    if standard_icon_button(ui, icon, 40.0, on).clicked() {
                        p.apply_volume(if p.volume() == 0 { 70 } else { 0 });
                    }
                });
                grain(ui, full.expand(8.0));
            });
        if open {
            self.player_open = true;
        }
        if close {
            self.player = None;
        }
    }

    /// Desktop right panel: live video card, next episode and the synopsis.
    fn now_playing(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let Some(p) = &self.player else { return };
        let poster = self.art(&ctx, &p.poster.clone());
        let s = M3Theme::scheme(ui);
        let mut open = false;
        let mut next = false;
        egui::Panel::right("now-playing")
            .exact_size(layout::NOW_PLAYING)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(ui.visuals().panel_fill).inner_margin(Margin { left: 0, right: 8, top: 8, bottom: 8 }))
            .show(ui, |ui| {
                let Some(p) = &mut self.player else { return };
                ui.spacing_mut().item_spacing.y = 8.0;
                let w = ui.available_width();
                let card = |ui: &mut Ui, add: &mut dyn FnMut(&mut Ui)| {
                    egui::Frame::new().fill(theme::c(s.surface_container_low)).corner_radius(8).inner_margin(20).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        add(ui);
                    });
                };
                // Video card: the live frame with the title over a bottom fade.
                let (r, resp) = ui.allocate_exact_size(egui::vec2(w, w * 9.0 / 16.0 + 96.0), egui::Sense::click());
                let painter = ui.painter_at(r);
                painter.rect_filled(r, 8, Color32::BLACK);
                let video = Rect::from_min_size(r.min, egui::vec2(w, w * 9.0 / 16.0));
                if let Some(t) = p.frame(&ctx).or(poster) {
                    egui::Image::from_texture(t).uv(cover_uv(t.size, video.size())).corner_radius(egui::CornerRadius { nw: 8, ne: 8, sw: 0, se: 0 }).paint_at(ui, video);
                }
                let text = Rect::from_min_max(egui::pos2(r.left() + 20.0, video.bottom() + 12.0), egui::pos2(r.right() - 20.0, r.bottom() - 12.0));
                ui.scope_builder(egui::UiBuilder::new().max_rect(text).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let mut job = egui::text::LayoutJob::simple(p.anime.clone(), type_style("titleLarge").resolve(ui.style()), Color32::WHITE, text.width());
                    job.wrap.max_rows = 2;
                    ui.add(egui::Label::new(job).selectable(false));
                    ui.add(
                        egui::Label::new(RichText::new(format!("Episode {}", p.number())).text_style(type_style("bodyMedium")).color(Color32::from_gray(190))).selectable(false),
                    );
                });
                if resp.hovered() {
                    paint_icon(&painter, Rect::from_center_size(video.center(), Vec2::splat(48.0)), Icon::Fullscreen, Color32::from_white_alpha(200));
                }
                open |= resp.clicked();

                if let Some(n) = p.next_number() {
                    card(ui, &mut |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Berikutnya").text_style(type_style("titleSmall")));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if button(ui, ButtonKind::Tonal, "Putar").clicked() {
                                    next = true;
                                }
                            });
                        });
                        ui.label(RichText::new(format!("Episode {n}")).text_style(type_style("bodyLarge")).color(theme::c(s.on_surface_variant)));
                    });
                }
                let synopsis = p.synopsis().trim().lines().next().unwrap_or_default().to_owned();
                if !synopsis.is_empty() {
                    card(ui, &mut |ui| {
                        ui.label(RichText::new("Tentang anime ini").text_style(type_style("titleSmall")));
                        ui.add_space(4.0);
                        let mut job =
                            egui::text::LayoutJob::simple(synopsis.clone(), type_style("bodyMedium").resolve(ui.style()), theme::c(s.on_surface_variant), ui.available_width());
                        job.wrap.max_rows = 8;
                        ui.add(egui::Label::new(job).selectable(false));
                    });
                }
                grain(ui, ui.max_rect().expand(8.0));
            });
        if open {
            self.player_open = true;
        }
        if next && let Some(p) = &mut self.player {
            p.next(&ctx);
        }
    }

    fn player_page(&mut self, ui: &mut Ui, frame: egui::Frame) {
        let ctx = ui.ctx().clone();
        let Some(p) = &mut self.player else { return };
        let poster = self.images.get(&ctx, &p.poster);
        if let Some(t) = poster {
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique("player-poster"), t));
        }
        let action = egui::CentralPanel::default()
            .frame(frame)
            .show(ui, |ui| {
                let a = page_scroll(ui, "player", |ui| {
                    let a = p.page(ui, poster, SIDE);
                    ui.add_space(48.0);
                    a
                })
                .inner;
                grain(ui, ui.max_rect());
                a
            })
            .inner;
        if let player::Action::Close = action {
            p.set_fullscreen(&ctx, false);
            self.player_open = false;
        }
    }

    fn comic_page(&mut self, ui: &mut Ui, frame: egui::Frame) {
        let ctx = ui.ctx().clone();
        if self.read_pending.is_some() {
            let choice = alert_dialog(
                &ctx,
                "read-while-watching",
                Icon::Library,
                "Jeda anime dulu?",
                "Baca manga sambil nonton anime itu kurang enak, ceritanya jadi kelewat dua-duanya. Anime akan dijeda selama kamu membaca, dan bisa dilanjutkan dari pemutar mini.",
                "Batal",
                "Jeda dan baca",
            );
            match choice {
                Some(true) => {
                    if let Some(pb) = self.player.as_mut().and_then(|p| p.playback.as_mut())
                        && pb.is_playing()
                    {
                        pb.toggle(&ctx);
                    }
                    self.reader = self.read_pending.take();
                }
                Some(false) => self.read_pending = None,
                None => {}
            }
        }
        let Some(cp) = &mut self.comic else { return };
        let art = self.images.get(&ctx, &cp.comic.image);
        let extra = if self.player.is_some() { 120.0 } else { 48.0 };
        let action = egui::CentralPanel::default()
            .frame(frame)
            .show(ui, |ui| {
                let out = page_scroll(ui, ("comic", cp.slug.clone()), |ui| {
                    ui.spacing_mut().item_spacing.y = 12.0;
                    let a = cp.page(ui, art, SIDE);
                    ui.add_space(extra);
                    a
                });
                grain(ui, ui.max_rect());
                out.inner
            })
            .inner;
        let back = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        match action {
            comic::Action::Back => self.comic = None,
            comic::Action::Read(slug) => {
                let r = reader::Reader::open(&ctx, cp.title().to_owned(), cp.chapters(), slug);
                // One thing at a time: reading over playing anime asks to pause it first.
                if self.player.as_ref().and_then(|p| p.playback.as_ref()).is_some_and(|pb| pb.is_playing()) {
                    self.read_pending = Some(r);
                } else {
                    self.reader = Some(r);
                }
            }
            comic::Action::None if back => self.comic = None,
            comic::Action::None => {}
        }
    }

    fn detail_page(&mut self, ui: &mut Ui, frame: egui::Frame, width: f32, offset: f32) {
        let ctx = ui.ctx().clone();
        let Some(d) = &mut self.detail else { return };
        let art = self.images.get(&ctx, &d.anime.poster);
        let out = egui::CentralPanel::default()
            .frame(frame)
            .show(ui, |ui| {
                let out = page_scroll(ui, ("detail", d.anime.anime_id.clone()), |ui| {
                    ui.spacing_mut().item_spacing.y = 12.0;
                    let a = d.page(ui, art, SIDE);
                    ui.add_space(if self.player.is_some() { 120.0 } else { 48.0 });
                    a
                });
                grain(ui, ui.max_rect());
                out
            })
            .inner;
        let mut back = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if out.state.clamped_offset().y > detail::Detail::header_height(width) - 64.0 {
            back |= d.top_bar(&ctx, offset, width);
        }
        match out.inner {
            detail::Action::Back => back = true,
            detail::Action::Play(id) => {
                let mut pl = player::Player::open(&ctx, d.title().to_owned(), d.anime.poster.clone(), d.synopsis(), d.episodes(), id);
                pl.source = Some(d.anime.clone());
                self.player = Some(pl);
                self.player_open = true;
            }
            detail::Action::None => {}
        }
        if back {
            self.detail = None;
        }
    }

    /// Mini player (and the nav bar on the tab pages). The mini player follows the episode
    /// playing in the background; without one it previews the newest ongoing anime.
    fn bottom_bars(&mut self, ui: &mut Ui, width: f32, nav: bool, offset: f32) {
        let ctx = ui.ctx().clone();
        if !nav && self.player.is_none() {
            return;
        }
        let now = self.home.as_ref().and_then(|h| h.ongoing.first()).map(|a| (a.poster.clone(), a.title.clone(), format!("Episode {}", a.episodes.unwrap_or(0))));
        let now = match &self.player {
            Some(p) => Some((p.poster.clone(), p.anime.clone(), format!("Episode {}", p.number()))),
            None => now,
        };
        let (mini_art, mini_title, mini_sub) = match now {
            Some((poster, t, sub)) => (self.art(&ctx, &poster), t, sub),
            None => (None, "Belum ada tontonan".to_owned(), String::new()),
        };
        egui::Area::new(egui::Id::unique("bottom-bars")).anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(offset / 2.0, -26.0)).show(ui.ctx(), |ui| {
            ui.set_width((width - SIDE * 2.0).min(480.0));
            ui.spacing_mut().item_spacing.y = 10.0;
            let was = self.player.as_ref().and_then(|p| p.playback.as_ref()).map(|pb| pb.is_playing());
            if let Some(w) = was {
                self.playing = w;
            }
            let progress = self.player.as_ref().and_then(player::Player::progress);
            let r = mini_player(ui, mini_art, &mini_title, &mini_sub, &mut self.playing, progress);
            match &mut self.player {
                Some(p) => {
                    if was.is_some_and(|w| w != self.playing)
                        && let Some(pb) = &mut p.playback
                    {
                        pb.toggle(&ctx);
                    }
                    if r.next.clicked() {
                        p.next(&ctx);
                    }
                    if r.bar.clicked() {
                        self.player_open = true;
                    }
                    if r.long_press {
                        self.mini_menu = true;
                    }
                    if r.dismissed {
                        self.player = None;
                    }
                }
                None => {
                    if r.bar.clicked()
                        && let Some(a) = self.home.as_ref().and_then(|h| h.ongoing.first()).cloned()
                    {
                        self.detail = Some(detail::Detail::open(&ctx, a));
                    }
                }
            }
            if nav {
                floating_nav_bar(ui, &mut self.tab, &[Icon::Home, Icon::Search, Icon::Library, Icon::Logo]);
            }
        });
        if self.mini_menu && self.player.is_some() {
            self.mini_menu_sheet(&ctx);
        }
    }

    /// Long-press options for the mini player, as an M3 modal bottom sheet.
    fn mini_menu_sheet(&mut self, ctx: &egui::Context) {
        let Some(p) = &self.player else { return };
        let (title, sub, has_detail) = (p.anime.clone(), format!("Episode {}", p.number()), p.source.is_some());
        let mut pick = None;
        let open = bottom_sheet(ctx, "mini-menu", |ui| {
            egui::Frame::new().inner_margin(Margin { left: 28, right: 28, top: 0, bottom: 8 }).show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(&title).text_style(type_style("titleLarge"))).truncate());
                ui.label(RichText::new(&sub).text_style(type_style("bodyMedium")).color(ui.visuals().weak_text_color()));
            });
            let mut items = vec![(Icon::Play, "Buka pemutar", MiniAction::Open), (Icon::SkipNext, "Episode berikutnya", MiniAction::Next)];
            if has_detail {
                items.push((Icon::Library, "Lihat detail anime", MiniAction::Detail));
            }
            items.push((Icon::Close, "Tutup pemutar", MiniAction::Close));
            for (icon, label, act) in items {
                if menu_row(ui, icon, label).clicked() {
                    pick = Some(act);
                }
            }
        });
        if !open || pick.is_some() {
            self.mini_menu = false;
        }
        match pick {
            Some(MiniAction::Open) => self.player_open = true,
            Some(MiniAction::Next) => {
                if let Some(p) = &mut self.player {
                    p.next(ctx);
                }
            }
            Some(MiniAction::Detail) => {
                if let Some(a) = self.player.as_ref().and_then(|p| p.source.clone()) {
                    self.detail = Some(detail::Detail::open(ctx, a));
                }
            }
            Some(MiniAction::Close) => self.player = None,
            None => {}
        }
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size([390.0, 844.0]).with_title("Castella"), ..Default::default() };
    eframe::run_native("castella-anime", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    /// The player page must not lay out wider than the window, on a phone or in the desktop theater.
    #[test]
    fn player_page_fits_width() {
        for w in [368.0, 1280.0] {
            player_fits(w);
        }
    }

    fn player_fits(w: f32) {
        let ctx = egui::Context::default();
        M3Theme::with_variant(0x8C4A60, Variant::Monochrome).pure_black().apply(&ctx);
        let eps = vec![api::Episode { eps: Some(1), date: Some("4 Juli,2026".into()), episode_id: "e1".into() }];
        let mut p = player::Player::open(
            &ctx,
            "Uchi no Otouto-domo ga Sumimasen".into(),
            String::new(),
            "Bagi sebagian orang, memiliki adik tentu menjadi sebuah hal yang luar biasa. Namun, apa jadinya jika secara tiba-tiba seseorang memiliki 4 adik sekaligus.".into(),
            eps,
            "e1".into(),
        );
        let mut widest = 0.0f32;
        for _ in 0..3 {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(w, 800.0))), ..Default::default() };
            let mut out = ctx.run_ui(input, |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    let o = page_scroll(ui, "t", |ui| {
                        p.page(ui, None, SIDE);
                        ui.min_rect().width()
                    });
                    widest = widest.max(o.inner).max(o.content_size.x);
                });
            });
            out.textures_delta.clear();
        }
        assert!(widest <= w + 0.5, "content is {widest} wide in a {w} window");
    }
}
