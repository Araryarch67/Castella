//! Anime detail page: full-bleed poster, schedule card, meta, synopsis and the episode list/grid.

use castella::theme::{c, overlay};
use castella::*;
use eframe::egui::{self, Color32, FontId, Rect, RichText, Sense, Stroke, TextFormat, Ui, Vec2, load::SizedTexture, pos2, text::LayoutJob, vec2};

use crate::api::{self, Anime, AnimeDetail, Episode, Slot};

pub struct Detail {
    pub anime: Anime,
    job: Slot<AnimeDetail>,
    anilist_job: Slot<api::AniList>,
    /// AniList match for the title, once found: cover, score and the next airing episode.
    pub anilist: Option<api::AniList>,
    pub data: Option<AnimeDetail>,
    error: Option<String>,
    grid: bool,
    oldest_first: bool,
    expanded: bool,
    filter: crate::pages::episode_filter::EpisodeFilter,
}

pub enum Action {
    None,
    Back,
    Play(String),
}

impl Detail {
    pub fn open(ctx: &egui::Context, anime: Anime) -> Self {
        let (id, title) = (anime.anime_id.clone(), anime.title.clone());
        Self {
            job: api::spawn(ctx, move || api::fetch_anime(&id)),
            anilist_job: api::spawn(ctx, move || api::fetch_anilist(&title)),
            anilist: None,
            anime,
            data: None,
            error: None,
            grid: false,
            oldest_first: false,
            expanded: false,
            filter: Default::default(),
        }
    }

    fn poll(&mut self) {
        match self.job.lock().ok().and_then(|mut s| s.take()) {
            Some(Ok(d)) => self.data = Some(d),
            Some(Err(e)) => self.error = Some(e),
            None => {}
        }
        // No AniList match is fine: the page just keeps the source's own data.
        if let Some(Ok(a)) = self.anilist_job.lock().ok().and_then(|mut s| s.take()) {
            self.anilist = Some(a);
        }
    }

    /// AniList's large cover, sharper than the source poster.
    pub fn cover_url(&self) -> Option<&str> {
        self.anilist.as_ref()?.cover_image.extra_large.as_deref()
    }

    /// Tall poster-style header on phones, a wide banner on desktop.
    pub fn header_height(width: f32) -> f32 {
        if crate::layout::expanded(width) { (width * 0.3).clamp(280.0, 400.0) } else { width.min(560.0) * 0.95 }
    }

    pub fn title(&self) -> &str {
        self.data.as_ref().map_or(&self.anime.title, |d| &d.title)
    }

    pub fn episodes(&self) -> Vec<Episode> {
        self.data.as_ref().map(|d| d.episode_list.clone()).unwrap_or_default()
    }

    pub fn synopsis(&self) -> String {
        self.data.as_ref().map(|d| d.synopsis.paragraphs.join("\n\n")).unwrap_or_default()
    }

    pub fn page(&mut self, ui: &mut Ui, art: Option<SizedTexture>, side: f32) -> Action {
        self.poll();
        let mut action = Action::None;
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(width, Self::header_height(width)), Sense::hover());
        backdrop(ui, rect, art);
        if back_button(ui, rect.min + vec2(8.0, 12.0)) {
            action = Action::Back;
        }
        let pad = crate::layout::inset(width, side);
        self.schedule_card(ui, Rect::from_min_size(pos2(rect.left() + pad, rect.bottom() - 70.0), vec2(width - pad * 2.0, 60.0)));

        crate::layout::column(ui, side, |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            title(ui, self.title());
            let Some(d) = self.data.take() else {
                match self.error.clone() {
                    Some(e) => {
                        ui.label(RichText::new(e).text_style(type_style("bodyMedium")).color(ui.visuals().error_fg_color));
                        if button(ui, ButtonKind::Tonal, "Coba lagi").clicked() {
                            *self = Self::open(ui.ctx(), self.anime.clone());
                        }
                    }
                    None => {
                        skeleton_lines(ui, 4);
                        ui.add_space(12.0);
                        skeleton_rows(ui, 6);
                    }
                }
                return;
            };
            // Desktop: details on the left, the episode list beside them.
            if ui.available_width() >= 760.0 {
                let mut st = (&mut *self, &mut action, Some(d));
                crate::layout::two_columns(
                    ui,
                    0.56,
                    32.0,
                    &mut st,
                    |(me, act, d), ui| {
                        if let Some(a) = d.as_ref().and_then(|d| me.info(ui, d)) {
                            **act = a;
                        }
                    },
                    |(me, act, d), ui| {
                        me.data = d.take();
                        if let Some(id) = me.episode_section(ui) {
                            **act = Action::Play(id);
                        }
                    },
                );
            } else {
                if let Some(a) = self.info(ui, &d) {
                    action = a;
                }
                self.data = Some(d);
                ui.add_space(12.0);
                if let Some(id) = self.episode_section(ui) {
                    action = Action::Play(id);
                }
            }
        });
        action
    }

    /// Japanese title, chips, actions and the synopsis.
    fn info(&mut self, ui: &mut Ui, d: &crate::api::AnimeDetail) -> Option<Action> {
        let s = M3Theme::scheme(ui);
        let mut action = None;
        if !d.japanese.is_empty() {
            ui.add_space(-8.0);
            ui.label(RichText::new(&d.japanese).text_style(type_style("bodyLarge")).color(c(s.on_surface_variant)));
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            match (d.score.is_empty(), self.anilist.as_ref().and_then(api::AniList::score)) {
                (false, _) => score(ui, &d.score),
                (true, Some(a)) => score(ui, &a),
                _ => {}
            }
            for t in [&d.studios, &d.aired, &d.kind] {
                if !t.is_empty() {
                    tag(ui, t, false);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for g in &d.genre_list {
                tag(ui, &g.title, true);
            }
        });
        ui.add_space(8.0);
        let first = d.episode_list.last().map(|e| e.episode_id.clone());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let w = ui.available_width() - 12.0;
            let watch = ui.add_enabled_ui(first.is_some(), |ui| icon_label_button(ui, ButtonKind::Filled, Icon::Play, "Mulai Tonton", vec2(w * 0.62, 52.0))).inner;
            if watch.clicked() {
                action = Some(Action::Play(first.clone().unwrap_or_default()));
            }
            super::save_button(ui, crate::history::Kind::Anime, &self.anime.anime_id, &d.title, &self.anime.poster, vec2(w * 0.38, 52.0));
        });

        ui.add_space(12.0);
        ui.label(RichText::new("Sinopsis").text_style(type_style("titleLarge")));
        // egui's max_rows elides per paragraph, so collapsed shows the first paragraph only.
        let more = d.synopsis.paragraphs.len() > 1;
        let text = if self.expanded { d.synopsis.paragraphs.join("\n\n") } else { d.synopsis.paragraphs.first().cloned().unwrap_or_default() };
        if !text.is_empty() {
            let mut job = LayoutJob::single_section(text, TextFormat::simple(type_style("bodyLarge").resolve(ui.style()), c(s.on_surface_variant)));
            job.wrap.max_width = ui.available_width();
            if !self.expanded {
                job.wrap.max_rows = 5;
            }
            let g = ui.painter().layout_job(job);
            let elided = g.elided || more;
            let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
            ui.painter().galley(r.min, g, Color32::PLACEHOLDER);
            if elided || self.expanded {
                let label = if self.expanded { "Ringkas" } else { "Selengkapnya" };
                if ui.add(egui::Label::new(RichText::new(label).text_style(type_style("labelLarge")).color(c(s.primary))).sense(Sense::click())).clicked() {
                    self.expanded = !self.expanded;
                }
            }
        }

        action
    }

    fn schedule_card(&self, ui: &Ui, r: Rect) {
        let s = M3Theme::scheme(ui);
        let day = self.anime.release_day.as_deref().filter(|d| !d.is_empty());
        let status = self.data.as_ref().map(|d| d.status.as_str()).unwrap_or("");
        let (head, sub) = match (day, status) {
            (Some(day), _) => (format!("Update setiap {day}"), if status == "Completed" { "Sudah tamat" } else { "Sedang tayang" }.to_owned()),
            (None, "Completed") => ("Sudah tamat".to_owned(), "Semua episode tersedia".to_owned()),
            (None, "Ongoing") => ("Sedang tayang".to_owned(), "Episode baru tiap minggu".to_owned()),
            _ => return,
        };
        // AniList knows when the next episode airs in Japan; subbed releases follow later.
        let next = self.anilist.as_ref().and_then(|a| a.next_airing_episode.as_ref()).map(|n| (n.episode, n.airing_at - crate::presence::unix_now())).filter(|(_, left)| *left > 0);
        let (head, sub) = match next {
            Some((ep, left)) => (format!("Episode {ep} tayang dalam {}", api::countdown(left)), head),
            None => (head, sub),
        };
        let p = ui.painter();
        p.rect(r, shape::LARGE_INCREASED, Color32::from_black_alpha(170), Stroke::new(1.0, c(s.outline_variant)), egui::StrokeKind::Inside);
        let dot = pos2(r.left() + 30.0, r.center().y);
        p.circle_filled(dot, 18.0, c(s.surface_container_highest));
        paint_icon(p, Rect::from_center_size(dot, Vec2::splat(18.0)), Icon::Calendar, c(s.on_surface));
        let x = r.left() + 60.0;
        p.text(pos2(x, r.center().y - 1.0), egui::Align2::LEFT_BOTTOM, head, type_style("titleSmall").resolve(ui.style()), c(s.on_surface));
        p.text(pos2(x, r.center().y + 1.0), egui::Align2::LEFT_TOP, sub, type_style("bodySmall").resolve(ui.style()), c(s.on_surface_variant));
    }

    /// "Episode (N)" header with grid and sort toggles, then the list or grid. Returns a tapped episode.
    fn episode_section(&mut self, ui: &mut Ui) -> Option<String> {
        let s = M3Theme::scheme(ui);
        let all = self.episodes();
        // Title on its own line, controls under it, so they never collide in a narrow column.
        ui.label(RichText::new(format!("Episode ({})", all.len())).text_style(type_style("headlineSmall")));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if toggle_chip(ui, Some(Icon::Grid), "Grid", self.grid).clicked() {
                self.grid = !self.grid;
            }
            if toggle_chip(ui, None, if self.oldest_first { "Terlama" } else { "Terbaru" }, false).clicked() {
                self.oldest_first = !self.oldest_first;
            }
        });
        self.filter.ui(ui, "detail-episodes", &all);
        let mut eps: Vec<Episode> = all.into_iter().filter(|e| self.filter.keep(e)).collect();
        if self.oldest_first {
            eps.reverse();
        }
        let mut picked = None;
        if eps.is_empty() {
            let msg = if self.filter.active() { "Tidak ada episode yang cocok." } else { "Belum ada episode." };
            ui.label(RichText::new(msg).text_style(type_style("bodyLarge")).color(c(s.on_surface_variant)));
        } else if self.grid {
            let gap = 8.0;
            let w = ui.available_width();
            let cols = ((w + gap) / (60.0 + gap)).floor().max(3.0) as usize;
            let tile = vec2((w - gap * (cols as f32 - 1.0)) / cols as f32, 56.0);
            for row in eps.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for e in row {
                        let (r, resp) = ui.allocate_exact_size(tile, Sense::click());
                        ui.painter().rect_filled(r, shape::MEDIUM, overlay(c(s.surface_container), c(s.on_surface), hover(&resp)));
                        let n = e.eps.map_or("?".to_owned(), |n| n.to_string());
                        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, n, FontId::new(18.0, weight_family(BOLD)), c(s.on_surface));
                        if resp.clicked() {
                            picked = Some(e.episode_id.clone());
                        }
                    }
                });
                ui.add_space(gap - ui.spacing().item_spacing.y);
            }
        } else {
            ui.spacing_mut().item_spacing.y = 8.0;
            for e in &eps {
                if episode_row(ui, e).clicked() {
                    picked = Some(e.episode_id.clone());
                }
            }
        }
        picked
    }

    /// Compact bar shown once the header has scrolled away. Returns true on back.
    pub fn top_bar(&self, ctx: &egui::Context, at: egui::Pos2, width: f32) -> bool {
        let mut back = false;
        egui::Area::new(egui::Id::unique("detail-top-bar")).fixed_pos(at).show(ctx, |ui| {
            let s = M3Theme::scheme(ui);
            let (r, _) = ui.allocate_exact_size(vec2(width, 64.0), Sense::hover());
            ui.painter().rect_filled(r, 0, c(s.surface_container));
            back = back_button(ui, r.min + vec2(8.0, 8.0));
            let max = width - 80.0;
            let g = egui::WidgetText::from(RichText::new(self.title()).text_style(type_style("titleLarge"))).into_galley(
                ui,
                Some(egui::TextWrapMode::Truncate),
                max,
                type_style("titleLarge"),
            );
            ui.painter().galley(pos2(r.left() + 64.0, r.center().y - g.size().y / 2.0), g, c(s.on_surface));
        });
        back
    }
}

pub(crate) fn hover(r: &egui::Response) -> f32 {
    if r.is_pointer_button_down_on() {
        state::PRESSED
    } else if r.hovered() {
        state::HOVER
    } else {
        0.0
    }
}

/// White back arrow in a 48dp target at `at` (top-left). Paints over whatever is below.
pub(crate) fn back_button(ui: &mut Ui, at: egui::Pos2) -> bool {
    let rect = Rect::from_min_size(at, Vec2::splat(48.0));
    ui.new_child(egui::UiBuilder::new().max_rect(rect)).add(|ui: &mut Ui| standard_icon_button(ui, Icon::ArrowBack, 48.0, Color32::WHITE)).clicked()
}

/// Title with the first word bold and the rest regular, as in the reference.
pub(crate) fn title(ui: &mut Ui, text: &str) {
    let on = c(M3Theme::scheme(ui).on_surface);
    let (first, rest) = text.split_once(' ').unwrap_or((text, ""));
    let mut job = LayoutJob::default();
    job.append(first, 0.0, TextFormat::simple(FontId::new(34.0, weight_family(BOLD)), on));
    if !rest.is_empty() {
        job.append(&format!(" {rest}"), 0.0, TextFormat::simple(FontId::new(34.0, weight_family(REGULAR)), on));
    }
    job.wrap.max_width = ui.available_width();
    let g = ui.painter().layout_job(job);
    let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
    ui.painter().galley(r.min, g, on);
}

fn score(ui: &mut Ui, value: &str) {
    let on = c(M3Theme::scheme(ui).on_surface);
    let g = ui.painter().layout_no_wrap(value.to_owned(), type_style("titleMedium").resolve(ui.style()), on);
    let (r, _) = ui.allocate_exact_size(vec2(20.0 + 6.0 + g.size().x + 4.0, 32.0), Sense::hover());
    paint_icon(ui.painter(), Rect::from_min_size(pos2(r.left(), r.center().y - 10.0), Vec2::splat(20.0)), Icon::Star, on);
    ui.painter().galley(pos2(r.left() + 26.0, r.center().y - g.size().y / 2.0), g, on);
}

/// Small pill: filled for meta, outlined for genres (M3 assist / suggestion chips).
pub(crate) fn tag(ui: &mut Ui, text: &str, outlined: bool) {
    let s = M3Theme::scheme(ui);
    let g = ui.painter().layout_no_wrap(text.to_owned(), type_style("labelLarge").resolve(ui.style()), c(s.on_surface));
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 28.0, 32.0), Sense::hover());
    let (fill, stroke) = if outlined { (Color32::TRANSPARENT, Stroke::new(1.0, c(s.outline_variant))) } else { (c(s.surface_container_high), Stroke::NONE) };
    ui.painter().rect(r, shape::FULL, fill, stroke, egui::StrokeKind::Inside);
    ui.painter().galley(r.center() - g.size() / 2.0, g, c(s.on_surface));
}

/// 44dp toggle chip with an optional leading icon; selected gets `secondary_container`.
pub(crate) fn toggle_chip(ui: &mut Ui, icon: Option<Icon>, text: &str, on: bool) -> egui::Response {
    let s = M3Theme::scheme(ui);
    let fg = c(if on { s.on_secondary_container } else { s.on_surface });
    let g = ui.painter().layout_no_wrap(text.to_owned(), type_style("labelLarge").resolve(ui.style()), fg);
    let lead = if icon.is_some() { 20.0 + 8.0 } else { 0.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(lead + g.size().x + 32.0, 44.0), Sense::click());
    let base = c(if on { s.secondary_container } else { s.surface_container_high });
    ui.painter().rect_filled(r, shape::FULL, overlay(base, fg, hover(&resp)));
    let x = r.left() + 16.0;
    if let Some(i) = icon {
        paint_icon(ui.painter(), Rect::from_min_size(pos2(x, r.center().y - 10.0), Vec2::splat(20.0)), i, fg);
    }
    ui.painter().galley(pos2(x + lead, r.center().y - g.size().y / 2.0), g, fg);
    resp
}

fn episode_row(ui: &mut Ui, e: &Episode) -> egui::Response {
    let s = M3Theme::scheme(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 72.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(r, shape::LARGE_INCREASED, overlay(c(s.surface_container), c(s.on_surface), hover(&resp)));
    let n = e.eps.map_or("?".to_owned(), |n| n.to_string());
    p.text(pos2(r.left() + 20.0, r.center().y), egui::Align2::LEFT_CENTER, format!("Episode {n}"), type_style("titleMedium").resolve(ui.style()), c(s.on_surface));
    let play = pos2(r.right() - 36.0, r.center().y);
    if let Some(d) = &e.date {
        p.text(pos2(play.x - 32.0, r.center().y), egui::Align2::RIGHT_CENTER, d.replace(',', " "), type_style("bodyMedium").resolve(ui.style()), c(s.on_surface_variant));
    }
    p.circle_filled(play, 20.0, c(s.surface_container_highest));
    paint_icon(p, Rect::from_center_size(play + vec2(1.0, 0.0), Vec2::splat(16.0)), Icon::Play, c(s.on_surface));
    resp
}
