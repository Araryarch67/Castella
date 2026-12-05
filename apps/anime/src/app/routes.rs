//! Full-page routes: the player page, manga detail and anime detail.

use super::*;

impl App {
    pub(crate) fn player_page(&mut self, ui: &mut Ui, frame: egui::Frame) {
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

    pub(crate) fn comic_page(&mut self, ui: &mut Ui, frame: egui::Frame) {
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
                let r = reader::Reader::open(&ctx, cp.title().to_owned(), cp.slug.clone(), cp.comic.image.clone(), cp.chapters(), slug);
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

    /// Batch downloads or novels, a full page like the manga detail.
    pub(crate) fn standalone_page(&mut self, ui: &mut Ui, frame: egui::Frame) {
        let ctx = ui.ctx().clone();
        let Some(b) = &mut self.standalone else { return };
        let images = &mut self.images;
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            page_scroll(ui, ("standalone", b.title(), b.key()), |ui| {
                ui.spacing_mut().item_spacing.y = 12.0;
                padded(ui, SIDE, |ui| b.page(ui, &mut |url| images.get(&ctx, url)));
                ui.add_space(120.0);
            });
            grain(ui, ui.max_rect());
        });
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.go_back(&ctx);
        }
    }

    /// Batch tab: Kusonime season downloads, opened on first visit.
    pub(crate) fn batch_tab(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let b = self.batch.get_or_insert_with(|| batch::BatchPage::open(&ctx));
        let images = &mut self.images;
        padded(ui, SIDE, |ui| b.page(ui, &mut |url| images.get(&ctx, url)));
    }

    /// A batch is open on the Batch tab (so back closes it, not the tab).
    pub(crate) fn batch_open(&self) -> bool {
        self.tab == BATCH_TAB && self.batch.as_ref().is_some_and(|b| b.key().is_some())
    }

    pub(crate) fn detail_page(&mut self, ui: &mut Ui, frame: egui::Frame, width: f32, offset: f32) {
        let ctx = ui.ctx().clone();
        let top = ui.available_rect_before_wrap().top();
        let Some(d) = &mut self.detail else { return };
        // The AniList cover while it loads falls back to the source poster.
        let art = d.cover_url().and_then(|u| self.images.get(&ctx, u)).or_else(|| self.images.get(&ctx, &d.anime.poster));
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
            back |= d.top_bar(&ctx, pos2(offset, top), width);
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
}
