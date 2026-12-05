//! Cari tab: debounced search, results and the genre browser.

use super::*;

impl App {
    pub(crate) fn run_search(&mut self, ctx: &egui::Context, title: String, job: impl FnOnce() -> Result<Vec<Anime>, String> + Send + 'static) {
        self.results = None;
        self.results_title = title;
        self.search_job = Some(api::spawn(ctx, job));
    }

    pub(crate) fn clear_search(&mut self) {
        self.query.clear();
        self.searched.clear();
        self.results = None;
        self.search_job = None;
    }

    pub(crate) fn search(&mut self, ui: &mut Ui) {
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
    pub(crate) fn results_view(&mut self, ui: &mut Ui) -> Option<Anime> {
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
    pub(crate) fn browse_view(&mut self, ui: &mut Ui) {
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
}
