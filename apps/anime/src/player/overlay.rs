//! Video surface and its overlay controls.

use super::*;

impl Player {
    /// Video surface with auto-hiding overlay controls. Returns true when back was pressed.
    pub(crate) fn video(&mut self, ui: &mut Ui, rect: Rect, resp: &egui::Response, poster: Option<SizedTexture>) -> bool {
        let ctx = ui.ctx().clone();
        no_grain(&ctx, rect);
        let now = ui.input(|i| i.time);
        if resp.hovered() && ui.input(|i| i.pointer.is_moving()) || resp.clicked() {
            self.controls_until = now + 3.0;
        }
        // YouTube-style double tap: left third back 10s, right third forward 10s, middle fullscreen.
        let mut toggle_fs = false;
        if resp.double_clicked()
            && let Some(at) = resp.interact_pointer_pos()
        {
            let third = (at.x - rect.left()) / rect.width();
            let delta = if third < 1.0 / 3.0 {
                -10.0
            } else if third > 2.0 / 3.0 {
                10.0
            } else {
                0.0
            };
            match self.playback.as_mut() {
                Some(pb) if delta != 0.0 => {
                    pb.seek(&ctx, pb.position() + delta);
                    let total = match self.flash {
                        Some((t, s)) if now - t < 1.0 && s.signum() == delta.signum() => s + delta,
                        _ => delta,
                    };
                    self.flash = Some((now, total));
                    self.controls_until = 0.0;
                }
                _ => toggle_fs = true,
            }
        }
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0, Color32::BLACK);
        let frame = self.playback.as_mut().and_then(|pb| pb.texture(&ctx));
        match (frame, poster) {
            (Some(t), _) => {
                let fit = t.size * (rect.width() / t.size.x).min(rect.height() / t.size.y);
                let pic = Rect::from_center_size(rect.center(), fit);
                p.image(t.id, pic, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                #[cfg(target_os = "android")]
                if let Some(text) = self.playback.as_ref().and_then(Playback::subtitle_text) {
                    paint_subtitle(&p, pic, &text);
                }
            }
            (None, Some(t)) => {
                p.image(t.id, rect, cover_uv(t.size, rect.size()), Color32::from_gray(70));
            }
            _ => {}
        }

        if let Some((t, secs)) = self.flash {
            let age = (now - t) as f32;
            if age > 0.8 {
                self.flash = None;
            } else {
                // Half-moon ripple on the tapped side with the skipped seconds.
                let a = (1.0 - age / 0.8).clamp(0.0, 1.0);
                let right = secs > 0.0;
                let cx = if right { rect.right() + rect.height() * 0.35 } else { rect.left() - rect.height() * 0.35 };
                p.circle_filled(pos2(cx, rect.center().y), rect.height() * 0.85, Color32::from_white_alpha((40.0 * a) as u8));
                let tx = if right { rect.right() - rect.width() / 6.0 } else { rect.left() + rect.width() / 6.0 };
                let icon = if right { Icon::Forward10 } else { Icon::Replay10 };
                let fg = Color32::from_white_alpha((255.0 * a) as u8);
                paint_icon(&p, Rect::from_center_size(pos2(tx, rect.center().y - 14.0), Vec2::splat(32.0)), icon, fg);
                let label = format!("{}{} detik", if right { "+" } else { "-" }, secs.abs() as i32);
                p.text(pos2(tx, rect.center().y + 10.0), egui::Align2::CENTER_TOP, label, type_style("labelLarge").resolve(ui.style()), fg);
                ctx.request_repaint();
            }
        }

        let playing = self.playback.as_ref().is_some_and(Playback::is_playing);
        let loading = self.job.is_some() || self.playback.as_ref().is_some_and(Playback::buffering);
        let show = (!playing || now < self.controls_until || self.scrub.is_some()) && !loading || self.error.is_some();
        if show {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        }
        let on = Color32::WHITE;
        let mut back = false;
        if show {
            // Scrim: light overall dim plus top/bottom gradients so the controls stay legible.
            p.rect_filled(rect, 0, Color32::from_black_alpha(50));
            fade(&p, rect, rect.top(), rect.top() + 96.0, Color32::from_black_alpha(170), Color32::TRANSPARENT);
            fade(&p, rect, rect.bottom() - 130.0, rect.bottom(), Color32::TRANSPARENT, Color32::from_black_alpha(200));
        }
        if loading {
            p.rect_filled(rect, 0, Color32::from_black_alpha(90));
            let at = rect.center() - vec2(0.0, 14.0);
            paint_loading_indicator(ui, Rect::from_center_size(at, Vec2::splat(56.0)), true);
            let status = if self.job.is_some() { "Mencari server..." } else { "Menyiapkan video..." };
            p.text(at + vec2(0.0, 40.0), egui::Align2::CENTER_TOP, status, type_style("labelLarge").resolve(ui.style()), Color32::WHITE);
        }
        let (pos, duration) = self.playback.as_ref().map_or((0.0, 0.0), |pb| (self.scrub.unwrap_or_else(|| pb.position()), pb.duration));
        let progress = if duration > 0.0 { pos / duration } else { 0.0 };

        if loading {
            let top = Rect::from_min_size(rect.min + vec2(4.0, 4.0), Vec2::splat(48.0));
            let back = ui.new_child(egui::UiBuilder::new().max_rect(top)).add(|ui: &mut Ui| standard_icon_button(ui, Icon::ArrowBack, 48.0, on)).clicked();
            return back;
        }
        if !show {
            // Hidden controls: wavy progress along the bottom edge.
            paint_wavy_progress(ui, Rect::from_min_max(pos2(rect.left() + 12.0, rect.bottom() - 14.0), pos2(rect.right() - 12.0, rect.bottom() - 2.0)), progress, playing);
            if resp.clicked() {
                self.controls_until = now + 3.0;
            }
            if toggle_fs {
                self.set_fullscreen(&ctx, !self.fullscreen);
            }
            return false;
        }

        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        // Top: back and title.
        let top = Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(rect.width() - 8.0, 48.0));
        child.scope_builder(egui::UiBuilder::new().max_rect(top).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            back = standard_icon_button(ui, Icon::ArrowBack, 48.0, on).clicked();
            ui.add(egui::Label::new(RichText::new(format!("{}  -  Episode {}", self.anime, self.number())).text_style(type_style("titleSmall")).color(on)).truncate());
        });

        let c0 = rect.center() - vec2(0.0, 12.0);
        if let Some(pb) = self.playback.as_mut() {
            // Centre: an M3 Expressive shape button, a flower while paused that morphs into a
            // slowly turning cookie while playing. Seeking is a double tap on either side.
            let playing_now = pb.is_playing();
            // No container: just the glyph, morphing between play and pause, with a soft shadow
            // for legibility and a ripple ring when toggled.
            let m = ctx.animate_value_with_time(child.scope_id().with("morph"), if playing_now { 1.0 } else { 0.0 }, 0.3);
            let r = child.interact(Rect::from_center_size(c0, Vec2::splat(72.0)), child.scope_id().with("play"), Sense::click());
            let pressed = ctx.animate_value_with_time(child.scope_id().with("press"), if r.is_pointer_button_down_on() { 1.0 } else { 0.0 }, 0.1);
            // A little overshoot mid-morph so the change reads as a gesture, not a swap.
            let pop = 1.0 + 0.18 * (m * std::f32::consts::PI).sin();
            let size = 34.0 * pop * (1.0 - 0.12 * pressed) * if r.hovered() { 1.06 } else { 1.0 };
            let since = now - self.toggled_at;
            if since < 0.5 {
                let k = (since / 0.5) as f32;
                child.painter().circle_stroke(c0, 26.0 + 30.0 * k, egui::Stroke::new(2.0 * (1.0 - k) + 0.5, Color32::from_white_alpha((150.0 * (1.0 - k)) as u8)));
                ctx.request_repaint();
            }
            child.painter().circle_filled(c0, 30.0, Color32::from_black_alpha(40));
            paint_play_pause(child.painter(), c0 + vec2(0.0, 1.5), size * 1.04, m, Color32::from_black_alpha(90));
            paint_play_pause(child.painter(), c0, size, m, Color32::WHITE);
            if m > 0.001 && m < 0.999 {
                ctx.request_repaint();
            }
            if r.clicked() {
                self.toggled_at = now;
            }
            if r.clicked() {
                pb.toggle(&ctx);
            }
        }
        // Android plays in the device's video player; the play button opens it again.
        #[cfg(target_os = "android")]
        if self.playback.is_none() && self.url.is_some() {
            let r = child.interact(Rect::from_center_size(c0, Vec2::splat(72.0)), child.scope_id().with("play"), Sense::click());
            child.painter().circle_filled(c0, 30.0, Color32::from_black_alpha(40));
            paint_play_pause(child.painter(), c0, 34.0, 0.0, Color32::WHITE);
            if r.clicked() {
                self.open_external(&ctx);
            }
        }

        // Bottom row: time on the left (volume slider replaces it while open); next and fullscreen on the right.
        let row = Rect::from_min_max(pos2(rect.left() + 8.0, rect.bottom() - 84.0), pos2(rect.right() - 8.0, rect.bottom() - 40.0));
        let label = if duration > 0.0 { format!("{} / {}", clock(pos), clock(duration)) } else { String::new() };
        let mut next = None;
        let next_id = self.next_id();
        child.scope_builder(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            self.volume_control(ui);
            if !self.show_volume {
                ui.add_space(4.0);
                ui.label(RichText::new(label).text_style(type_style("labelLarge")).color(on));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let icon = if self.fullscreen { Icon::FullscreenExit } else { Icon::Fullscreen };
                toggle_fs |= standard_icon_button(ui, icon, 44.0, on).clicked();
                if let Some(id) = &next_id
                    && standard_icon_button(ui, Icon::SkipNext, 44.0, on).on_hover_text("Episode berikutnya").clicked()
                {
                    next = Some(id.clone());
                }
            });
        });
        if let Some(id) = next {
            self.load(&ctx, id);
            return back;
        }
        if toggle_fs {
            self.set_fullscreen(&ctx, !self.fullscreen);
        }

        // Wavy seek bar along the bottom.
        if let Some(pb) = &mut self.playback {
            let bar = Rect::from_min_max(pos2(rect.left() + 16.0, rect.bottom() - 40.0), pos2(rect.right() - 16.0, rect.bottom() - 8.0));
            let mut v = progress;
            let moving = pb.is_playing() && self.scrub.is_none();
            let sr = child.put(bar, |ui: &mut Ui| wavy_slider(ui, &mut v, bar.width(), moving));
            if sr.dragged() || sr.changed() {
                self.scrub = Some(v * pb.duration);
                self.controls_until = now + 3.0;
            }
            if sr.drag_stopped() || (sr.clicked() && !sr.dragged()) {
                pb.seek(&ctx, v * pb.duration);
                self.scrub = None;
            }
        }
        back
    }

    /// Volume icon button (tap: mute/unmute) and, when expanded, an M3 slider next to it.
    pub(crate) fn volume_control(&mut self, ui: &mut Ui) {
        let shown = self.volume_drag.unwrap_or(self.volume as f32 / 100.0);
        let icon = if shown <= 0.0 { Icon::VolumeOff } else { Icon::VolumeUp };
        let r = standard_icon_button(ui, icon, 44.0, Color32::WHITE);
        if r.clicked() {
            if self.show_volume {
                let v = if self.volume == 0 { self.unmuted.max(10) } else { 0 };
                self.apply_volume(v);
            } else {
                self.show_volume = true;
            }
        }
        if r.secondary_clicked() {
            self.show_volume = !self.show_volume;
        }
        if self.show_volume {
            let mut v = shown;
            let sr = wavy_slider(ui, &mut v, 110.0, false).on_hover_text(db_label((v * 100.0).round() as u8));
            if sr.dragged() || sr.changed() {
                self.volume_drag = Some(v);
                // Heard live while dragging; the muted/unmuted bookkeeping settles on release.
                if let Some(pb) = &mut self.playback {
                    pb.set_volume((v * 100.0).round() as u8);
                }
                self.controls_until = ui.input(|i| i.time) + 3.0;
            }
            if sr.drag_stopped() || (sr.clicked() && !sr.dragged()) {
                self.apply_volume((v * 100.0).round() as u8);
                self.volume_drag = None;
            }
        }
    }
}

/// Horizontal gradient band down `rect` from `x0` (`left`) to `x1` (`right`).
pub(crate) fn side_fade(p: &egui::Painter, rect: Rect, x0: f32, x1: f32, left: Color32, right: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(pos2(x0, rect.top()), left);
    mesh.colored_vertex(pos2(x1, rect.top()), right);
    mesh.colored_vertex(pos2(x1, rect.bottom()), right);
    mesh.colored_vertex(pos2(x0, rect.bottom()), left);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(mesh);
}

/// Vertical gradient band across `rect` from `y0` (`top`) to `y1` (`bottom`).
pub(crate) fn fade(p: &egui::Painter, rect: Rect, y0: f32, y1: f32, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(pos2(rect.left(), y0), top);
    mesh.colored_vertex(pos2(rect.right(), y0), top);
    mesh.colored_vertex(pos2(rect.left(), y1), bottom);
    mesh.colored_vertex(pos2(rect.right(), y1), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    p.add(mesh);
}

/// Subtitle text bottom-centred on the picture, white with a black outline, sized to the picture
/// (about the 70-on-1080 the desktop burns in).
#[cfg(target_os = "android")]
fn paint_subtitle(p: &egui::Painter, pic: Rect, text: &str) {
    let font = egui::FontId::proportional((pic.height() * 0.06).max(11.0));
    // Centred job: each line centres on x = 0, so the galley is painted at the picture's centre.
    let galley = |color| {
        let mut job = egui::text::LayoutJob::simple(text.to_owned(), font.clone(), color, pic.width() * 0.9);
        job.halign = egui::Align::Center;
        p.layout_job(job)
    };
    let white = galley(Color32::WHITE);
    let at = pos2(pic.center().x, pic.bottom() - pic.height() * 0.05 - white.size().y);
    let edge = galley(Color32::BLACK);
    let w = (font.size * 0.08).max(1.0);
    for (dx, dy) in [(-w, 0.0), (w, 0.0), (0.0, -w), (0.0, w), (-w, -w), (w, w), (-w, w), (w, -w)] {
        p.galley(at + vec2(dx, dy), edge.clone(), Color32::BLACK);
    }
    p.galley(at, white, Color32::WHITE);
}
