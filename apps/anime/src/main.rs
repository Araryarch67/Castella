//! Anime + manga app on the Sanka Vollerei API: `cargo run -p castella-anime`.
//! Layout numbers are measured from the reference screenshots (390dp-wide phone).
mod api;
mod comic;
mod detail;
mod player;
mod profile;
mod reader;

use std::sync::Arc;

use api::{Anime, Genre, Home, Images, Slot};
use castella::*;
use eframe::egui;
use egui::load::SizedTexture;
use egui::{Color32, Margin, Rect, RichText, Ui, Vec2};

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
        if hero(ui, art, &overline, &title, "Tonton", HOME_SIDE).clicked() {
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

    fn search(&mut self, ui: &mut Ui, width: f32) {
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
                self.browse_view(ui, width);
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
    fn browse_view(&mut self, ui: &mut Ui, width: f32) {
        let ctx = ui.ctx().clone();
        ui.label(RichText::new("Genre populer").text_style(type_style("titleLarge")));
        ui.add_space(4.0);
        let gap = 12.0;
        let tile = Vec2::new((width - SIDE * 2.0 - gap) / 2.0, 84.0);
        let genres = [
            ("Aksi", "action", 0x6B6232), ("Romansa", "romance", 0x6E2B2B), ("Komedi", "comedy", 0x4E5A3C), ("Fantasi", "fantasy", 0x4D3F6B),
            ("Petualangan", "adventure", 0x3E5566), ("Horor", "horror", 0x3A3A3A), ("Slice of Life", "slice-of-life", 0x6B4C3B), ("Olahraga", "sports", 0x5A5A5A),
        ];
        let mut pick: Option<(String, String)> = None;
        for (row, pair) in genres.chunks(2).enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (k, &(name, id, tint)) in pair.iter().enumerate() {
                    let n = row * 2 + k;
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
            ui.label(RichText::new("Belum ada apa pun di sini. Simpan anime atau manga dari halaman detail untuk mengisi pustaka.").text_style(type_style("bodyLarge")).color(ui.visuals().weak_text_color()));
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
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink(false)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| {
            ui.set_max_width(width);
            add(ui)
        })
}

/// Side-padded block, for everything except carousels.
fn padded<R>(ui: &mut Ui, side: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new().inner_margin(Margin::symmetric(side as i8, 0)).show(ui, add).inner
}

/// Edge-to-edge horizontal carousel whose first item lines up with the padded content.
fn carousel(ui: &mut Ui, id: &str, side: f32, add: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::horizontal()
        .id_salt(id)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| {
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
    egui::Frame::new()
        .fill(castella::theme::c(M3Theme::scheme(ui).surface_container_low))
        .corner_radius(shape::FULL)
        .inner_margin(Margin::same(4))
        .show(ui, |ui| {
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
        if self.player_open && self.player.is_some() {
            self.player_page(ui, frame);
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
        if self.comic.is_some() {
            self.comic_page(ui, frame);
            self.bottom_bars(ui, width, false);
            return;
        }
        if self.detail.is_some() {
            self.detail_page(ui, frame, width);
            self.bottom_bars(ui, width, false);
            return;
        }
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            page_scroll(ui, self.tab, |ui| {
                    ui.spacing_mut().item_spacing.y = 12.0;
                    match self.tab {
                        0 => self.home(ui),
                        1 => self.search(ui, width),
                        2 => self.library(ui),
                        _ => self.profile(ui),
                    }
                    ui.add_space(190.0); // room for the floating mini player and nav
                });
            grain(ui, ui.max_rect());
        });

        self.bottom_bars(ui, width, true);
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
            comic::Action::Read(slug) => self.reader = Some(reader::Reader::open(&ctx, cp.title().to_owned(), cp.chapters(), slug)),
            comic::Action::None if back => self.comic = None,
            comic::Action::None => {}
        }
    }

    fn detail_page(&mut self, ui: &mut Ui, frame: egui::Frame, width: f32) {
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
            back |= d.top_bar(&ctx, width);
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
    fn bottom_bars(&mut self, ui: &mut Ui, width: f32, nav: bool) {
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
        egui::Area::new(egui::Id::unique("bottom-bars"))
            .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -26.0))
            .show(ui.ctx(), |ui| {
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
                            && let Some(pb) = &mut p.playback {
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
                            && let Some(a) = self.home.as_ref().and_then(|h| h.ongoing.first()).cloned() {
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
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([390.0, 844.0]).with_title("Castella"),
        ..Default::default()
    };
    eframe::run_native("castella-anime", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    /// The player page must not lay out wider than the window.
    #[test]
    fn player_page_fits_width() {
        let ctx = egui::Context::default();
        M3Theme::with_variant(0x8C4A60, Variant::Monochrome).pure_black().apply(&ctx);
        let eps = vec![api::Episode { eps: Some(1), date: Some("4 Juli,2026".into()), episode_id: "e1".into() }];
        let mut p = player::Player::open(&ctx, "Uchi no Otouto-domo ga Sumimasen".into(), String::new(), "Bagi sebagian orang, memiliki adik tentu menjadi sebuah hal yang luar biasa. Namun, apa jadinya jika secara tiba-tiba seseorang memiliki 4 adik sekaligus.".into(), eps, "e1".into());
        let mut widest = 0.0f32;
        for _ in 0..3 {
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(368.0, 800.0))), ..Default::default() };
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
        assert!(widest <= 368.5, "content is {widest} wide in a 368 window");
    }
}
