//! Desktop-only panels: the bottom player bar and the now-playing side panel.

use super::*;

impl App {
    /// Desktop player bar along the bottom: seekable wavy progress, now playing, transport, volume.
    pub(crate) fn desktop_bar(&mut self, ui: &mut Ui) {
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
                no_grain(&ctx, thumb);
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
                paint_play_pause(ui.painter(), c0, 20.0, m, theme::c(s.surface));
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
                    let vr = wavy_slider(ui, &mut v, 110.0, false).on_hover_text(player::db_label(p.volume()));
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
    pub(crate) fn now_playing(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let Some(p) = &self.player else { return };
        let poster = self.art(&ctx, &p.poster.clone());
        let s = M3Theme::scheme(ui);
        let mut open = false;
        let mut next = false;
        let mut pick: Option<String> = None;
        egui::Panel::right("now-playing")
            .exact_size(layout::NOW_PLAYING)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(ui.visuals().panel_fill).inner_margin(Margin { left: 0, right: 8, top: 8, bottom: 8 }))
            .show(ui, |ui| {
                let Some(p) = &mut self.player else { return };
                let max = ui.max_rect();
                // Scrolls when the queue and synopsis outgrow short windows.
                egui::ScrollArea::vertical().id_salt("now-playing-scroll").auto_shrink(false).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(
                    ui,
                    |ui| {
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
                        no_grain(&ctx, video);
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
                                egui::Label::new(RichText::new(format!("Episode {}", p.number())).text_style(type_style("bodyMedium")).color(Color32::from_gray(190)))
                                    .selectable(false),
                            );
                        });
                        if resp.hovered() {
                            paint_icon(&painter, Rect::from_center_size(video.center(), Vec2::splat(48.0)), Icon::Fullscreen, Color32::from_white_alpha(200));
                        }
                        open |= resp.clicked();

                        // Playback status: time, a thin progress line and where the stream comes from.
                        card(ui, &mut |ui| {
                            let (pos, dur) = p.timeline().unwrap_or((0.0, 0.0));
                            ui.horizontal(|ui| {
                                let state = if p.resolving() {
                                    "Mencari server"
                                } else if p.playback.as_ref().is_some_and(|pb| pb.is_playing()) {
                                    "Sedang diputar"
                                } else {
                                    "Dijeda"
                                };
                                ui.label(RichText::new(state).text_style(type_style("titleSmall")));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let time = if dur > 0.0 { format!("{} / {}", player::clock(pos), player::clock(dur)) } else { "--:--".to_owned() };
                                    ui.label(RichText::new(time).text_style(type_style("labelLarge")).color(theme::c(s.on_surface_variant)));
                                });
                            });
                            let (bar, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 4.0), egui::Sense::hover());
                            ui.painter().rect_filled(bar, 2, theme::c(s.surface_container_highest));
                            if dur > 0.0 {
                                let done = Rect::from_min_size(bar.min, egui::vec2(bar.width() * (pos / dur).clamp(0.0, 1.0), bar.height()));
                                ui.painter().rect_filled(done, 2, theme::c(s.primary));
                            }
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                                paint_icon(ui.painter(), r, Icon::Tune, theme::c(s.on_surface_variant));
                                let src = p.server().map_or("Menunggu server".to_owned(), |sv| format!("Server {sv}"));
                                ui.label(RichText::new(src).text_style(type_style("bodyMedium")).color(theme::c(s.on_surface_variant)));
                            });
                        });

                        // Queue: the next few episodes, the first one playable straight away.
                        let queue = p.upcoming(5);
                        if !queue.is_empty() {
                            card(ui, &mut |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("Berikutnya").text_style(type_style("titleSmall")));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if p.next_number().is_some() && button(ui, ButtonKind::Tonal, "Putar").clicked() {
                                            next = true;
                                        }
                                    });
                                });
                                ui.add_space(4.0);
                                for e in &queue {
                                    let (row, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 40.0), egui::Sense::click());
                                    if resp.hovered() {
                                        ui.painter().rect_filled(row.expand2(egui::vec2(8.0, 0.0)), 4, theme::c(s.surface_container_high));
                                    }
                                    let num = e.eps.map_or("?".to_owned(), |n| n.to_string());
                                    let mid = row.left_center();
                                    ui.painter().text(
                                        mid,
                                        egui::Align2::LEFT_CENTER,
                                        format!("Episode {num}"),
                                        type_style("bodyLarge").resolve(ui.style()),
                                        theme::c(s.on_surface),
                                    );
                                    if let Some(d) = &e.date {
                                        ui.painter().text(
                                            row.right_center(),
                                            egui::Align2::RIGHT_CENTER,
                                            d,
                                            type_style("labelMedium").resolve(ui.style()),
                                            theme::c(s.on_surface_variant),
                                        );
                                    }
                                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                        pick = Some(e.episode_id.clone());
                                    }
                                }
                            });
                        }
                        let synopsis = p.synopsis().trim().lines().next().unwrap_or_default().to_owned();
                        if !synopsis.is_empty() {
                            card(ui, &mut |ui| {
                                ui.label(RichText::new("Tentang anime ini").text_style(type_style("titleSmall")));
                                ui.add_space(4.0);
                                let mut job = egui::text::LayoutJob::simple(
                                    synopsis.clone(),
                                    type_style("bodyMedium").resolve(ui.style()),
                                    theme::c(s.on_surface_variant),
                                    ui.available_width(),
                                );
                                job.wrap.max_rows = 8;
                                ui.add(egui::Label::new(job).selectable(false));
                            });
                        }
                    },
                );
                grain(ui, max.expand(8.0));
            });
        if open {
            self.player_open = true;
        }
        if next && let Some(p) = &mut self.player {
            p.next(&ctx);
        }
        if let (Some(id), Some(p)) = (pick, &mut self.player) {
            p.load(&ctx, id);
        }
    }
}
