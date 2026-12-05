//! Navigation chrome: back, the desktop rail, the phone bottom bars and the mini player menu.

use super::*;

/// Long-press menu choices for the mini player.
#[derive(Clone, Copy)]
pub(crate) enum MiniAction {
    Open,
    Next,
    Detail,
    Close,
}

/// Tabs in order, for the rail and the title bar; the last one is settings.
pub(crate) const TABS: [(Icon, &str); 5] = [(Icon::Home, "Beranda"), (Icon::Search, "Cari"), (Icon::Download, "Batch"), (Icon::Library, "Pustaka"), (Icon::Tune, "Pengaturan")];
pub(crate) const BATCH_TAB: usize = 2;
pub(crate) const SETTINGS_TAB: usize = TABS.len() - 1;

impl App {
    /// Title-bar back: leave whatever is on top (player page, reader, manga, anime detail).
    pub(crate) fn go_back(&mut self, ctx: &egui::Context) {
        if self.player_open {
            if let Some(p) = &mut self.player {
                p.set_fullscreen(ctx, false);
            }
            self.player_open = false;
        } else if self.reader.is_some() {
            self.reader = None;
        } else if self.comic.is_some() {
            self.comic = None;
        } else if let Some(p) = &mut self.standalone {
            if !p.back() {
                self.standalone = None;
            }
        } else if self.detail.is_some() {
            self.detail = None;
        } else if self.batch_open() {
            self.batch.as_mut().map(Standalone::back);
        } else {
            self.settings_sub = None;
        }
    }

    /// Desktop navigation rail; a tap leaves detail pages and the player page for that tab.
    pub(crate) fn rail(&mut self, ui: &mut Ui) {
        let rail_frame = egui::Frame::new().fill(ui.visuals().panel_fill).inner_margin(8);
        let tapped = egui::Panel::left("rail")
            .exact_size(layout::RAIL)
            .resizable(false)
            .show_separator_line(false)
            .frame(rail_frame)
            .show(ui, |ui| {
                let t = navigation_rail(ui, self.tab, &TABS, 1);
                grain(ui, ui.max_rect().expand(8.0));
                t
            })
            .inner;
        if let Some(i) = tapped {
            self.tab = i;
            self.detail = None;
            self.comic = None;
            self.standalone = None;
            self.settings_sub = None;
            self.player_open = false;
        }
    }

    /// Mini player (and the nav bar on the tab pages). The mini player follows the episode
    /// playing in the background; without one it previews the newest ongoing anime.
    pub(crate) fn bottom_bars(&mut self, ui: &mut Ui, width: f32, nav: bool, offset: f32) {
        let ctx = ui.ctx().clone();
        if !nav && self.player.is_none() {
            return;
        }
        let now = self.home.as_ref().and_then(|h| h.ongoing.first()).map(|a| (a.poster.clone(), a.title.clone(), format!("Episode {}", a.episodes.unwrap_or(0.0))));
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
                floating_nav_bar(ui, &mut self.tab, &[Icon::Home, Icon::Search, Icon::Download, Icon::Library, Icon::Logo]);
            }
        });
        if self.mini_menu && self.player.is_some() {
            self.mini_menu_sheet(&ctx);
        }
    }

    /// Long-press options for the mini player, as an M3 modal bottom sheet.
    pub(crate) fn mini_menu_sheet(&mut self, ctx: &egui::Context) {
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
