//! Cari tab: debounced search, results and the genre browser.

use super::*;

/// The word for a search kind in the UI.
fn noun(k: Kind) -> &'static str {
    match k {
        Kind::Anime => "anime",
        Kind::Manga => "manga",
        Kind::Novel => "novel",
    }
}

/// A manga or novel as a result row (the list holds `Anime`; `anime_id` carries the slug).
fn row(title: String, poster: String, status: Option<String>, slug: String) -> Anime {
    Anime { title, poster, episodes: None, release_day: None, score: None, status: status.filter(|s| !s.is_empty()), anime_id: slug }
}

impl App {
    /// Start a result list; `load(page)` fetches page 1 now and later pages as the list scrolls.
    pub(crate) fn run_search(&mut self, ctx: &egui::Context, title: String, load: impl Fn(u32) -> Result<Vec<Anime>, String> + Send + Sync + 'static) {
        let load: Pager = std::sync::Arc::new(load);
        self.results = None;
        self.results_title = title;
        self.page = 1;
        self.more_job = None;
        self.exhausted = false;
        let first = load.clone();
        self.search_job = Some(api::spawn(ctx, move || first(1)));
        self.pager = Some(load);
    }

    /// Fetch the next page once the end of the list is on screen.
    fn load_more(&mut self, ctx: &egui::Context) {
        if self.more_job.is_some() || self.exhausted {
            return;
        }
        let Some(load) = self.pager.clone() else { return };
        self.page += 1;
        let page = self.page;
        self.more_job = Some(api::spawn(ctx, move || load(page)));
    }

    /// Append a finished page; a page with nothing new (or an error) ends the list.
    fn poll_more(&mut self) {
        let Some(done) = self.more_job.as_ref().and_then(|j| j.lock().ok().and_then(|mut s| s.take())) else { return };
        self.more_job = None;
        let Some(Ok(list)) = &mut self.results else { return };
        let fresh: Vec<Anime> = done.unwrap_or_default().into_iter().filter(|a| !list.iter().any(|b| b.anime_id == a.anime_id)).collect();
        self.exhausted = fresh.is_empty();
        list.extend(fresh);
    }

    pub(crate) fn clear_search(&mut self) {
        self.query.clear();
        self.searched.clear();
        self.results = None;
        self.search_job = None;
        self.more_job = None;
        self.pager = None;
    }

    pub(crate) fn search(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        self.poll_more();
        if let Some(done) = self.search_job.as_ref().and_then(|j| j.lock().ok().and_then(|mut s| s.take())) {
            // A genre the provider lists but has no anime for is dropped from the chips. Errors
            // are often a passing 502, so those keep the genre and offer a retry instead.
            if let Some(id) = self.genre_open.take()
                && done.as_ref().is_ok_and(Vec::is_empty)
            {
                self.genres.retain(|g| g.genre_id != id);
            }
            self.results = Some(done);
            self.search_job = None;
        }
        match self.genres_job.as_ref().and_then(|j| j.lock().ok().and_then(|mut s| s.take())) {
            Some(Ok(g)) => self.genres = g,
            Some(Err(e)) => self.genres_error = Some(e),
            None => {}
        }
        if self.genres.is_empty() && self.genres_job.is_none() {
            self.genres_job = Some(api::spawn(&ctx, api::fetch_genres));
        }
        let mut open: Option<Anime> = None;
        padded(ui, SIDE, |ui| {
            ui.add_space(56.0);
            if page_header(ui, "Cari").clicked() {
                self.tab = SETTINGS_TAB;
            }
            ui.add_space(12.0);
            let before = self.query.clone();
            let kinds = [(Kind::Anime, "Anime"), (Kind::Manga, "Manga"), (Kind::Novel, "Novel")];
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (k, label) in kinds {
                    if pill_chip(ui, self.search_kind == k, label).clicked() && self.search_kind != k {
                        self.search_kind = k;
                        // Same text, new kind: search again, or leave genre results.
                        let q = std::mem::take(&mut self.query);
                        self.clear_search();
                        self.query = q;
                    }
                }
            });
            ui.add_space(8.0);
            let word = noun(self.search_kind);
            let field = search_field(ui, &mut self.query, &format!("Cari judul {word}..."));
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
                    let title = format!("Hasil untuk \"{q}\"");
                    match self.search_kind {
                        Kind::Anime => self.run_search(&ctx, title, move |page| api::search_anime(&query, page)),
                        // One page each; later pages come back empty and end the list.
                        Kind::Manga => self.run_search(&ctx, title, move |page| {
                            if page > 1 {
                                return Ok(Vec::new());
                            }
                            Ok(api::search_manga(&query)?.into_iter().map(|c| row(c.title, c.image, c.chapter, c.link)).collect())
                        }),
                        Kind::Novel => self.run_search(&ctx, title, move |page| {
                            if page > 1 {
                                return Ok(Vec::new());
                            }
                            Ok(api::fetch_novels(&query)?.into_iter().map(|n| row(n.title, n.poster, Some(n.latest_chapter), n.slug)).collect())
                        }),
                    }
                } else {
                    ctx.request_repaint_after(std::time::Duration::from_millis(500));
                }
            } else if q.is_empty() && !self.searched.is_empty() {
                self.clear_search();
            }
            ui.add_space(20.0);
            if self.results.is_some() || self.search_job.is_some() {
                open = self.results_view(ui);
            } else if self.search_kind == Kind::Anime {
                self.browse_view(ui);
            }
        });
        let Some(a) = open else { return };
        match self.search_kind {
            Kind::Anime => self.detail = Some(detail::Detail::open(&ctx, a)),
            Kind::Manga => {
                let comic = api::Comic { title: a.title, image: a.poster, chapter: None, link: a.anime_id.clone() };
                self.comic = Some(comic::ComicPage::open(&ctx, comic, a.anime_id));
            }
            Kind::Novel => {
                let n = api::Novel { title: a.title, slug: a.anime_id, poster: a.poster, latest_chapter: a.status.unwrap_or_default() };
                self.standalone = Some(Box::new(novel::NovelPage::open_novel(&ctx, n)));
            }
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
                skeleton_rows(ui, 8);
            }
            Some(Err(e)) => {
                ui.add_space(12.0);
                ui.label(RichText::new(e).text_style(type_style("bodyLarge")).color(weak));
                if button(ui, ButtonKind::Tonal, "Coba lagi").clicked()
                    && let Some(load) = self.pager.clone()
                {
                    self.results = None;
                    self.search_job = Some(api::spawn(&ctx, move || load(1)));
                }
            }
            Some(Ok(list)) if list.is_empty() => {
                ui.add_space(12.0);
                ui.label(RichText::new(format!("Tidak ada {} yang cocok. Coba kata kunci lain.", noun(self.search_kind))).text_style(type_style("bodyLarge")).color(weak));
            }
            Some(Ok(list)) => {
                let list = list.clone();
                ui.label(RichText::new(format!("{} {}", list.len(), noun(self.search_kind))).text_style(type_style("bodyMedium")).color(weak));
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
                    let title = clean_title(&a.title);
                    let r = list_item(ui, None, art, &title, &sub.join(" - "));
                    if r.row.clicked() {
                        open = Some(a.clone());
                    }
                    pages::save_menu(&r.more, self.search_kind, &a.anime_id, &title, &a.poster);
                }
                // Infinite scroll: the tail row asks for the next page once it scrolls into view.
                if !self.exhausted {
                    let (tail, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
                    if self.more_job.is_some() {
                        skeleton_rows(ui, 2);
                    } else if ui.is_rect_visible(tail) {
                        self.load_more(&ctx);
                    }
                }
            }
        }
        open
    }

    /// Genre tiles plus every genre as chips.
    pub(crate) fn browse_view(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        if let Some(e) = &self.genres_error {
            ui.label(RichText::new(e).text_style(type_style("bodyMedium")).color(ui.visuals().weak_text_color()));
            if button(ui, ButtonKind::Tonal, "Coba lagi").clicked() {
                self.genres_error = None;
                self.genres_job = None;
            }
            return;
        }
        if self.genres.is_empty() {
            return skeleton_rows(ui, 3);
        }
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
        // Only tiles this provider actually has (its genre list), so none leads to an error.
        let genres: Vec<_> = genres.into_iter().filter(|(_, id, _)| self.genres.iter().any(|g| g.genre_id == *id)).collect();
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
            self.genre_open = Some(id.clone());
            self.run_search(&ctx, format!("Genre {name}"), move |page| api::genre_anime(&id, page));
        }
    }
}
