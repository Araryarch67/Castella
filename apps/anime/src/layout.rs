//! Window size classes (M3) and the centred content column used on wide windows.

use eframe::egui::{self, Rect, Ui, pos2, vec2};

/// Widest a content column gets on desktop.
pub const MAX_W: f32 = 1100.0;
/// M3 "expanded" window width: navigation rail, multi-column layouts.
pub const EXPANDED: f32 = 840.0;
/// Width of the navigation rail.
pub const RAIL: f32 = 80.0;
/// Desktop now-playing panel width, and the window width from which it is shown.
pub const NOW_PLAYING: f32 = 360.0;
pub const NOW_PLAYING_MIN: f32 = 1180.0;

pub fn expanded(width: f32) -> bool {
    width >= EXPANDED
}

/// Side inset that centres a [`MAX_W`] column in `width`, never less than `side`.
pub fn inset(width: f32, side: f32) -> f32 {
    ((width - MAX_W) / 2.0).max(side)
}

/// Content column centred in the available width: at most [`MAX_W`] wide, at least `side`
/// padding. Works for any width, unlike egui margins (which are limited to 127).
pub fn column<R>(ui: &mut Ui, side: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let avail = ui.available_rect_before_wrap();
    let pad = inset(avail.width(), side);
    let width = (avail.width() - pad * 2.0).max(0.0);
    let rect = Rect::from_min_size(pos2(avail.left() + pad, avail.top()), vec2(width, avail.height()));
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
        ui.set_max_width(width);
        add(ui)
    })
    .inner
}

/// Two top-aligned columns, `left_share` of the width on the left, with a gap between. Both
/// sides get `state` in turn, so they can share one `&mut self`.
pub fn two_columns<S>(ui: &mut Ui, left_share: f32, gap: f32, state: &mut S, left: impl FnOnce(&mut S, &mut Ui), right: impl FnOnce(&mut S, &mut Ui)) {
    let width = ui.available_width();
    let lw = ((width - gap) * left_share).floor();
    let rw = width - gap - lw;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.allocate_ui_with_layout(vec2(lw, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(lw);
            ui.spacing_mut().item_spacing.y = 12.0;
            left(state, ui);
        });
        ui.add_space(gap);
        ui.allocate_ui_with_layout(vec2(rw, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(rw);
            ui.spacing_mut().item_spacing.y = 12.0;
            right(state, ui);
        });
    });
}
