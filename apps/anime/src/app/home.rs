//! Beranda tab: hero, carousels and lists.

use super::*;

impl App {
    pub(crate) fn home(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let data = self.home.clone();
        let first = data.as_ref().and_then(|h| h.ongoing.first());
        let art = first.and_then(|a| self.images.get(&ctx, &a.poster));
        let (overline, title) = match first {
            Some(a) => (format!("Episode {} - tayang {}", a.episodes.unwrap_or(0.0), a.release_day.as_deref().unwrap_or("")), a.title.clone()),
            None if self.error.is_some() => ("Gagal memuat".to_owned(), "Periksa koneksi".to_owned()),
            None => (String::new(), String::new()),
        };
        // Skeletons only while the first load is in flight, not under an error.
        let loading = data.is_none() && self.error.is_none();
        let mut open: Option<Anime> = None;
        let mut open_comic: Option<api::Comic> = None;
        let pad = layout::inset(ui.available_width(), HOME_SIDE);
        let hero_resp = hero(ui, art, &overline, &title, "Tonton", pad);
        if loading {
            paint_skeleton(ui, hero_resp.rect, shape::LARGE_INCREASED);
        }
        if hero_resp.clicked() {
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
            if ongoing.is_empty() && loading {
                for _ in 0..6 {
                    skeleton_card(ui, POSTER);
                }
            }
            for a in ongoing.iter().skip(1) {
                let art = self.art(&ctx, &a.poster);
                let sub = format!("Episode {} - {}", a.episodes.unwrap_or(0.0), a.release_day.as_deref().unwrap_or(""));
                if media_card(ui, art, &a.title, &sub, POSTER).clicked() {
                    open = Some(a.clone());
                }
            }
        });

        ui.add_space(28.0);
        padded(ui, HOME_SIDE, |ui| {
            section_header(ui, "Baru tamat", None);
            ui.spacing_mut().item_spacing.y = 4.0;
            if completed.is_empty() && loading {
                skeleton_rows(ui, 5);
            }
            for (i, a) in completed.iter().take(5).enumerate() {
                let art = self.art(&ctx, &a.poster);
                let sub = format!("Skor {} - {} episode", a.score.as_deref().unwrap_or("-"), a.episodes.unwrap_or(0.0));
                let r = list_item(ui, Some(i + 1), art, &a.title, &sub);
                if r.row.clicked() {
                    open = Some(a.clone());
                }
                pages::save_menu(&r.more, Kind::Anime, &a.anime_id, &a.title, &a.poster);
            }
        });

        ui.add_space(28.0);
        padded(ui, HOME_SIDE, |ui| section_header(ui, api::manga_source().heading(), None));
        carousel(ui, "manga", HOME_SIDE, |ui| {
            if manga.is_empty() && loading {
                for _ in 0..6 {
                    skeleton_card(ui, POSTER);
                }
            }
            for c in manga.iter().take(16) {
                let art = self.art(&ctx, &c.image);
                if media_card(ui, art, &c.title, c.chapter.as_deref().unwrap_or(""), POSTER).clicked() {
                    open_comic = Some(c.clone());
                }
            }
        });
        ui.add_space(28.0);
        let batch = padded(ui, HOME_SIDE, |ui| section_header(ui, "Batch download", Some("Satu season sekaligus, dari Kusonime")).clicked());
        if batch {
            self.tab = BATCH_TAB;
        }
        ui.add_space(20.0);
        if padded(ui, HOME_SIDE, |ui| section_header(ui, "Novel", Some("Light novel terjemahan, dari SakuraNovel")).clicked()) {
            self.standalone = Some(Box::new(novel::NovelPage::open(&ctx)));
        }
        if let Some(a) = open {
            self.detail = Some(detail::Detail::open(&ctx, a));
        }
        if let Some(slug) = open_comic.as_ref().and_then(api::Comic::slug) {
            self.comic = Some(comic::ComicPage::open(&ctx, open_comic.unwrap(), slug));
        }
    }
}
