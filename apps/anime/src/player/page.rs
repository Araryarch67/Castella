//! Page layouts around the video: phone column and desktop theater, settings, episode lists.

use super::*;

impl Player {
    pub fn page(&mut self, ui: &mut Ui, poster: Option<SizedTexture>, side: f32) -> Action {
        let ctx = ui.ctx().clone();
        self.tick(&ctx);
        let mut action = Action::None;
        let keys = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Space),
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::F),
            )
        });
        if let Some(pb) = &mut self.playback {
            if keys.0 {
                pb.toggle(&ctx);
            }
            if keys.1 {
                pb.seek(&ctx, pb.position() - 10.0);
            }
            if keys.2 {
                pb.seek(&ctx, pb.position() + 10.0);
            }
        }
        if keys.4 {
            self.set_fullscreen(&ctx, !self.fullscreen);
        }
        if self.show_quality {
            self.quality_sheet(&ctx);
        } else if keys.3 {
            if self.fullscreen {
                self.set_fullscreen(&ctx, false);
            } else {
                action = Action::Close;
            }
        }

        if !self.fullscreen && ui.available_width() >= 1000.0 {
            return self.theater(ui, poster, action);
        }

        let width = ui.available_width();
        // Taller than 16:9 on a phone so the player owns the top of the page; capped on wide windows.
        let height = if self.fullscreen { ui.available_height() } else { (width * 0.8).min(ui.available_height() * 0.6).max(width * 9.0 / 16.0) };
        let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
        if self.video(ui, rect, &resp, poster) {
            action = Action::Close;
        }
        if self.fullscreen {
            return action;
        }

        ui.add_space(4.0);
        egui::Frame::new().inner_margin(egui::Margin::symmetric(side as i8, 0)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 16.0;
            self.settings(ui);
            self.error_card(ui);
            self.info(ui);
            ui.add_space(4.0);
            self.episode_strip(ui, false);
        });
        action
    }

    /// Settings for this episode as an M3 list in one card: quality, autonext, download.
    /// One compact row of M3 assist chips: quality, autonext toggle, download.
    pub(crate) fn settings(&mut self, ui: &mut Ui) {
        let quality = match (self.quality, self.playing_resolution()) {
            (0, Some(r)) => format!("Auto {r}"),
            (0, None) => "Auto".to_owned(),
            (_, _) => self.quality_label(),
        };
        // Name the server too, e.g. "Auto 720p - odstream", so the source is never a mystery.
        let quality = match self.server_label.as_deref().and_then(|l| l.rsplit(" - ").next().filter(|_| l.contains(" - "))) {
            Some(host) => format!("{quality} - {host}"),
            None => quality,
        };
        let url = self.url.clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if setting_chip(ui, Icon::Tune, Some(&quality), false, true, None).on_hover_text("Kualitas video").clicked() {
                self.show_quality = true;
            }
            let rest = ui.available_width() - 48.0;
            let icon = if self.autonext { Icon::Check } else { Icon::SkipNext };
            if setting_chip(ui, icon, Some("Lanjut otomatis"), self.autonext, true, Some(rest)).on_hover_text("Putar episode berikutnya saat selesai").clicked() {
                self.autonext = !self.autonext;
            }
            let tip = if url.is_some() { "Unduh episode (buka MP4 di browser)" } else { "Unduh tersedia setelah video siap" };
            if setting_chip(ui, Icon::Download, None, false, url.is_some(), None).on_hover_text(tip).clicked()
                && let Some(u) = url
            {
                ui.ctx().open_url(egui::OpenUrl::new_tab(u));
            }
        });
    }

    pub(crate) fn error_card(&mut self, ui: &mut Ui) {
        let Some(err) = self.error.clone() else {
            return;
        };
        let s = M3Theme::scheme(ui);
        egui::Frame::new().fill(c(s.error_container)).corner_radius(shape::LARGE).inner_margin(egui::Margin::same(16)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(err).text_style(type_style("bodyMedium")).color(c(s.on_error_container)));
            ui.horizontal(|ui| {
                if button(ui, ButtonKind::Filled, "Coba lagi").clicked() {
                    let ctx = ui.ctx().clone();
                    self.reload_quality(&ctx);
                }
                let embed = self.embed.clone().filter(|e| e.starts_with("http"));
                if let Some(embed) = embed.filter(|_| button(ui, ButtonKind::Text, "Buka di browser").clicked()) {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(embed));
                }
            });
        });
    }

    /// Poster avatar, anime title, episode and date, then the synopsis.
    pub(crate) fn info(&mut self, ui: &mut Ui) {
        let s = M3Theme::scheme(ui);
        let ctx = ui.ctx().clone();
        let date = self.episode(&self.episode_id).and_then(|e| e.date.clone()).map(|d| d.replace(',', " "));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            let (r, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
            let tex = ctx.data(|d| d.get_temp::<SizedTexture>(egui::Id::unique("player-poster")));
            match tex {
                Some(t) => {
                    egui::Image::from_texture(t).uv(cover_uv(t.size, r.size())).corner_radius(shape::FULL).paint_at(ui, r);
                }
                None => {
                    ui.painter().circle_filled(r.center(), 28.0, c(s.surface_container_highest));
                }
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.set_max_width(ui.available_width());
                ui.add(egui::Label::new(RichText::new(&self.anime).text_style(type_style("titleLarge"))).wrap());
                let mut sub = format!("Episode {}", self.number());
                if let Some(d) = date {
                    sub = format!("{sub}  -  {d}");
                }
                ui.label(RichText::new(sub).text_style(type_style("bodyMedium")).color(c(s.on_surface_variant)));
            });
        });
        self.synopsis_text(ui);
    }

    /// Synopsis, collapsed to its first paragraph until "Selengkapnya".
    pub(crate) fn synopsis_text(&mut self, ui: &mut Ui) {
        let s = M3Theme::scheme(ui);
        if self.synopsis.is_empty() {
            return;
        }
        // egui's max_rows elides per paragraph, so collapsed shows the first paragraph only.
        let more = self.synopsis.contains("\n\n");
        let text = if self.expanded { self.synopsis.clone() } else { self.synopsis.split("\n\n").next().unwrap_or_default().to_owned() };
        let mut job = egui::text::LayoutJob::single_section(text, egui::TextFormat::simple(type_style("bodyLarge").resolve(ui.style()), c(s.on_surface_variant)));
        job.wrap.max_width = ui.available_width();
        if !self.expanded {
            job.wrap.max_rows = 4;
        }
        let g = ui.painter().layout_job(job);
        let elided = g.elided || more;
        let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
        ui.painter().galley(r.min, g, Color32::PLACEHOLDER);
        if elided || self.expanded {
            ui.add_space(-8.0);
            let label = if self.expanded { "Ringkas" } else { "Selengkapnya" };
            if ui.add(egui::Label::new(RichText::new(label).text_style(type_style("labelLarge")).color(c(s.primary))).sense(Sense::click())).clicked() {
                self.expanded = !self.expanded;
            }
        }
    }

    /// Desktop theater: back bar, the video sized to fit the window height with title, settings
    /// and synopsis under it, and the episode list as a card beside it.
    pub(crate) fn theater(&mut self, ui: &mut Ui, poster: Option<SizedTexture>, mut action: Action) -> Action {
        let s = M3Theme::scheme(ui);
        let side_w = 360.0;
        let gap = 24.0;
        let avail = ui.available_width() - 48.0;
        let view_h = ui.ctx().content_rect().height();
        // Largest 16:9 video that leaves room for the bar above and the title row below.
        let video_w = (avail - side_w - gap).min((view_h - 240.0) * 16.0 / 9.0).max(480.0);
        let total = video_w + gap + side_w;
        let pad = ((ui.available_width() - total) / 2.0).max(24.0);
        ui.add_space(12.0);
        let row = ui.available_rect_before_wrap();
        let area = Rect::from_min_size(pos2(row.left() + pad, row.top()), vec2(total, row.height()));
        ui.scope_builder(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            ui.horizontal(|ui| {
                if standard_icon_button(ui, Icon::ArrowBack, 44.0, c(s.on_surface)).on_hover_text("Kembali").clicked() {
                    action = Action::Close;
                }
                ui.label(RichText::new("Sedang diputar").text_style(type_style("titleMedium")).color(c(s.on_surface_variant)));
            });
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.allocate_ui_with_layout(vec2(video_w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(video_w);
                    ui.spacing_mut().item_spacing.y = 16.0;
                    let (rect, resp) = ui.allocate_exact_size(vec2(video_w, video_w * 9.0 / 16.0), Sense::click());
                    // Ambient mode: the picture's colours, stretched from a 16x9 grid, spill past
                    // the frame and fade into the panel (painted before, so under, the video).
                    if let Some(glow) = self.ambient() {
                        let reach = 72.0;
                        let halo = rect.expand(reach);
                        let p = ui.painter().clone();
                        p.image(glow.id, halo, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha(120));
                        let bg = c(s.surface_container_low);
                        fade(&p, halo, halo.top(), rect.top(), bg, Color32::TRANSPARENT);
                        fade(&p, halo, rect.bottom(), halo.bottom(), Color32::TRANSPARENT, bg);
                        side_fade(&p, halo, halo.left(), rect.left(), bg, Color32::TRANSPARENT);
                        side_fade(&p, halo, rect.right(), halo.right(), Color32::TRANSPARENT, bg);
                    }
                    if self.video(ui, rect, &resp, poster) {
                        action = Action::Close;
                    }
                    self.error_card(ui);
                    self.title_row(ui);
                    self.settings(ui);
                    if !self.synopsis.is_empty() {
                        egui::Frame::new().fill(c(s.surface_container)).corner_radius(shape::MEDIUM).inner_margin(20).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().item_spacing.y = 8.0;
                            ui.label(RichText::new("Tentang anime ini").text_style(type_style("titleMedium")));
                            self.synopsis_text(ui);
                        });
                    }
                });
                // Height must be given up front: a 0-high allocation squeezes the list's scroll area to one row.
                let list_h = video_w * 9.0 / 16.0 + 120.0;
                ui.allocate_ui_with_layout(vec2(side_w, list_h + 80.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(side_w);
                    self.episode_list(ui, list_h);
                });
            });
        });
        action
    }

    /// Editorial title block: an overline with episode and date, then the title at display size.
    pub(crate) fn title_row(&mut self, ui: &mut Ui) {
        let s = M3Theme::scheme(ui);
        let date = self.episode(&self.episode_id).and_then(|e| e.date.clone()).map(|d| d.replace(',', " "));
        let mut over = format!("EPISODE {}", self.number());
        if let Some(d) = date {
            over = format!("{over}   /   {}", d.to_uppercase());
        }
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(RichText::new(over).text_style(type_style("labelLarge")).color(c(s.on_surface_variant)).extra_letter_spacing(1.5));
        ui.add(egui::Label::new(RichText::new(&self.anime).text_style(type_style("displaySmall"))).wrap());
        ui.spacing_mut().item_spacing.y = 16.0;
    }

    /// Episode list card for the desktop theater: an M3 shape badge per episode, the current one
    /// highlighted with a turning flower. Scrolls within `max_h`.
    pub(crate) fn episode_list(&mut self, ui: &mut Ui, max_h: f32) {
        let s = M3Theme::scheme(ui);
        let mut pick = None;
        // Sources can have gaps (One Piece lists 483 of 1180), so say how many are available.
        let highest = self.episodes.iter().filter_map(|e| e.eps).fold(0.0f64, f64::max);
        let count = self.episodes.len();
        let summary = if highest as usize > count { format!("{count} dari {highest} tersedia") } else { count.to_string() };
        // Bring the playing episode into view once per episode, then leave scrolling to the user.
        let scroll_to = self.listed != self.episode_id;
        self.listed = self.episode_id.clone();
        egui::Frame::new().fill(c(s.surface_container)).corner_radius(shape::MEDIUM).inner_margin(12).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new("Episode").text_style(type_style("titleMedium")));
                ui.label(RichText::new(summary).text_style(type_style("bodyMedium")).color(c(s.on_surface_variant)));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let (icon, tip) = if self.episode_grid { (Icon::List, "Tampilan daftar") } else { (Icon::Grid, "Tampilan grid") };
                    if standard_icon_button(ui, icon, 36.0, c(s.on_surface_variant)).on_hover_text(tip).clicked() {
                        self.episode_grid = !self.episode_grid;
                        self.listed.clear();
                    }
                });
            });
            ui.add_space(4.0);
            self.filter.ui(ui, "theater-episodes", &self.episodes);
            let shown: Vec<Episode> = self.episodes.iter().rev().filter(|e| self.filter.keep(e)).cloned().collect();
            if shown.is_empty() {
                ui.label(RichText::new("Tidak ada episode yang cocok.").text_style(type_style("bodyMedium")).color(c(s.on_surface_variant)));
            }
            let grid = self.episode_grid;
            egui::ScrollArea::vertical().id_salt(("theater-episodes", grid)).max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
                let now = ui.input(|i| i.time) as f32;
                let mut current = None;
                if grid {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(6.0);
                        let cell = ((ui.available_width() - 6.0 * 4.0) / 5.0).floor();
                        for e in &shown {
                            let on = e.episode_id == self.episode_id;
                            let (r, resp) = ui.allocate_exact_size(Vec2::splat(cell), Sense::click());
                            let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered() || on, 0.2);
                            let (base, fg) = if on { (c(s.primary), c(s.on_primary)) } else { (c(s.surface_container_highest), c(s.on_surface)) };
                            let size = cell * if resp.is_pointer_button_down_on() { 0.88 } else { 0.96 };
                            let spin = if on { now * 0.4 } else { hover * 0.3 };
                            paint_morph_shape(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(size)), shapes::COOKIE_6, shapes::FLOWER, hover, spin, base);
                            let n = e.eps.map_or("?".to_owned(), |n| n.to_string());
                            let font = egui::FontId::new(if n.len() > 3 { 13.0 } else { 15.0 }, weight_family(BOLD));
                            ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, n, font, fg);
                            if on {
                                current = Some(r);
                            }
                            if resp.on_hover_text(e.date.clone().unwrap_or_default().replace(',', " ")).clicked() && !on {
                                pick = Some(e.episode_id.clone());
                            }
                        }
                    });
                } else {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for e in &shown {
                        let on = e.episode_id == self.episode_id;
                        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 60.0), Sense::click());
                        let p = ui.painter();
                        let bg = if on { c(s.secondary_container) } else { c(s.surface_container) };
                        let layer = if resp.is_pointer_button_down_on() {
                            state::PRESSED
                        } else if resp.hovered() {
                            state::HOVER
                        } else {
                            0.0
                        };
                        p.rect_filled(r, shape::SMALL, overlay(bg, c(s.on_surface), layer));
                        let badge = Rect::from_center_size(pos2(r.left() + 32.0, r.center().y), Vec2::splat(40.0));
                        let (fill, fg) = if on { (c(s.primary), c(s.on_primary)) } else { (c(s.surface_container_highest), c(s.on_surface)) };
                        let spin = if on { now * 0.4 } else { 0.0 };
                        paint_morph_shape(p, badge, shapes::COOKIE_6, shapes::FLOWER, if on { 1.0 } else { 0.0 }, spin, fill);
                        let n = e.eps.map_or("?".to_owned(), |n| n.to_string());
                        let font = egui::FontId::new(if n.len() > 3 { 12.0 } else { 15.0 }, weight_family(BOLD));
                        p.text(badge.center(), egui::Align2::CENTER_CENTER, &n, font, fg);
                        let x = badge.right() + 14.0;
                        let title_col = if on { c(s.on_secondary_container) } else { c(s.on_surface) };
                        p.text(pos2(x, r.center().y - 9.0), egui::Align2::LEFT_CENTER, format!("Episode {n}"), type_style("titleSmall").resolve(ui.style()), title_col);
                        let sub = if on { "Sedang diputar".to_owned() } else { e.date.clone().unwrap_or_default().replace(',', " ") };
                        p.text(pos2(x, r.center().y + 10.0), egui::Align2::LEFT_CENTER, sub, type_style("bodySmall").resolve(ui.style()), c(s.on_surface_variant));
                        if on {
                            current = Some(r);
                        }
                        if resp.clicked() && !on {
                            pick = Some(e.episode_id.clone());
                        }
                    }
                }
                if let Some(r) = current {
                    ui.ctx().request_repaint();
                    if scroll_to {
                        ui.scroll_to_rect(r, Some(egui::Align::Center));
                    }
                }
            });
        });
        if let Some(id) = pick {
            let ctx = ui.ctx().clone();
            self.load(&ctx, id);
        }
    }

    /// M3 modal bottom sheet listing Auto plus every quality the episode offers.
    pub(crate) fn quality_sheet(&mut self, ctx: &egui::Context) {
        let auto_sub = match self.playing_resolution() {
            Some(r) => format!("Pilih server tercepat - sekarang {r}"),
            None => "Pilih server tercepat".to_owned(),
        };
        let mut options = vec![("Otomatis".to_owned(), auto_sub, Vec::new())];
        if let Some(d) = &self.detail {
            options.extend(
                d.server.qualities.iter().map(|q| (q.title.clone(), format!("{} server", q.server_list.len()), q.server_list.iter().map(|s| s.title.trim().to_owned()).collect())),
            );
        }
        let using = self.server_label.clone();
        let mut pick: Option<(usize, Option<usize>)> = None;
        let open = bottom_sheet(ctx, "quality-sheet", |ui| {
            ui.add_space(4.0);
            egui::Frame::new().inner_margin(egui::Margin { left: 28, right: 28, top: 0, bottom: 12 }).show(ui, |ui| {
                ui.label(RichText::new("Kualitas video").text_style(type_style("titleLarge")));
                let line = match &using {
                    Some(u) => format!("Sedang dipakai: {u}. Video dilanjutkan dari posisi yang sama."),
                    None => "Video dilanjutkan dari posisi yang sama.".to_owned(),
                };
                ui.label(RichText::new(line).text_style(type_style("bodyMedium")).color(ui.visuals().weak_text_color()));
            });
            for (i, (title, sub, servers)) in options.iter().enumerate() {
                if choice_row(ui, title, Some(sub), self.quality == i).clicked() {
                    pick = Some((i, None));
                }
                // The chosen quality lists its servers so one can be pinned.
                if self.quality == i && i > 0 && !servers.is_empty() {
                    egui::Frame::new().inner_margin(egui::Margin { left: 28, right: 28, top: 0, bottom: 8 }).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = Vec2::splat(8.0);
                            if pill_chip(ui, self.server.is_none(), "Otomatis").clicked() {
                                pick = Some((i, None));
                            }
                            for (j, name) in servers.iter().enumerate() {
                                if pill_chip(ui, self.server == Some(j), name).clicked() {
                                    pick = Some((i, Some(j)));
                                }
                            }
                        });
                    });
                }
            }
        });
        if let Some((i, server)) = pick {
            // Picking a quality row keeps the sheet open so its servers can be chosen.
            if i == 0 || server.is_some() {
                self.show_quality = false;
            }
            if (i, server) != (self.quality, self.server) {
                self.quality = i;
                self.server = server;
                self.reload_quality(ctx);
            }
        } else if !open {
            self.show_quality = false;
        }
    }

    /// Episode shapes: a scrolling row on phones, a wrapped grid in the desktop side column.
    pub(crate) fn episode_strip(&mut self, ui: &mut Ui, wrap: bool) {
        if self.episodes.is_empty() {
            return;
        }
        let s = M3Theme::scheme(ui);
        ui.label(RichText::new(format!("Daftar Episode ({})", self.episodes.len())).text_style(type_style("headlineSmall")));
        let mut pick = None;
        let tiles = |ui: &mut Ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(10.0);
            for e in self.episodes.iter().rev() {
                let on = e.episode_id == self.episode_id;
                let (r, resp) = ui.allocate_exact_size(vec2(76.0, 76.0), Sense::click());
                let (base, fg) = if on { (c(s.primary), c(s.on_primary)) } else { (c(s.surface_container_high), c(s.on_surface)) };
                let layer = if resp.is_pointer_button_down_on() {
                    state::PRESSED
                } else if resp.hovered() {
                    state::HOVER
                } else {
                    0.0
                };
                // M3 Expressive shapes: the current episode is a turning flower, the rest are
                // 6-sided cookies that bloom into a flower on hover.
                let m = ui.ctx().animate_value_with_time(resp.id.with("bloom"), if on || resp.hovered() { 1.0 } else { 0.0 }, 0.25);
                let spin = if on { ui.input(|i| i.time) as f32 * 0.4 } else { m * 0.4 };
                let size = if resp.is_pointer_button_down_on() { 70.0 } else { 76.0 };
                paint_morph_shape(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(size)), shapes::COOKIE_6, shapes::FLOWER, m, spin, overlay(base, fg, layer));
                if on {
                    ui.ctx().request_repaint();
                }
                let n = e.eps.map_or("?".to_owned(), |n| n.to_string());
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, n, egui::FontId::new(20.0, weight_family(BOLD)), fg);
                if resp.clicked() && !on {
                    pick = Some(e.episode_id.clone());
                }
            }
        };
        if wrap {
            ui.horizontal_wrapped(tiles);
        } else {
            egui::ScrollArea::horizontal()
                .id_salt("episode-strip")
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .scroll_source(egui::scroll_area::ScrollSource::ALL)
                .show(ui, |ui| ui.horizontal(tiles));
        }
        if let Some(id) = pick {
            let ctx = ui.ctx().clone();
            self.load(&ctx, id);
        }
    }
}

/// 40dp pill: icon plus optional label; `selected` uses the secondary container, `width` stretches it.
pub(crate) fn setting_chip(ui: &mut Ui, icon: Icon, label: Option<&str>, selected: bool, enabled: bool, width: Option<f32>) -> egui::Response {
    let s = M3Theme::scheme(ui);
    let fg = if selected { c(s.on_secondary_container) } else { c(s.on_surface) };
    let fg = if enabled { fg } else { fg.gamma_multiply(0.38) };
    let galley = label.map(|l| ui.painter().layout_no_wrap(l.to_owned(), type_style("labelLarge").resolve(ui.style()), fg));
    let natural = galley.as_ref().map_or(40.0, |g| 16.0 + 18.0 + 8.0 + g.size().x + 16.0);
    let w = width.map_or(natural, |w| w.max(natural.min(w)));
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 40.0), sense);
    let bg = if selected { c(s.secondary_container) } else { c(s.surface_container_high) };
    let p = ui.painter();
    p.rect_filled(r, shape::FULL, overlay(bg, fg, if enabled { crate::detail::hover(&resp) } else { 0.0 }));
    match galley {
        Some(g) => {
            let x = if width.is_some() { r.center().x - (18.0 + 8.0 + g.size().x) / 2.0 } else { r.left() + 16.0 };
            paint_icon(p, Rect::from_min_size(egui::pos2(x, r.center().y - 9.0), Vec2::splat(18.0)), icon, fg);
            p.galley(egui::pos2(x + 26.0, r.center().y - g.size().y / 2.0), g, fg);
        }
        None => paint_icon(p, Rect::from_center_size(r.center(), Vec2::splat(20.0)), icon, fg),
    }
    resp
}
