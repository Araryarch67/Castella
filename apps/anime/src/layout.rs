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

/// Horizontal strip inside a vertical page. The page keeps the drag; a gesture that starts here
/// and moves mostly sideways is locked to the strip instead, so neither steals the other's axis.
pub fn swipe_row<R>(ui: &mut Ui, id: impl egui::AsIdSalt, add: impl FnOnce(&mut Ui) -> R) -> R {
    use egui::scroll_area::{DragScroll, ScrollBarVisibility, ScrollSource};
    egui::ScrollArea::horizontal()
        .id_salt(id)
        .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
        .scroll_source(ScrollSource::SCROLL_BAR | ScrollSource::MOUSE_WHEEL)
        .show(ui, |ui| {
            let lock_id = ui.scope_id().with("swipe-lock");
            let view = ui.clip_rect();
            let (origin, pos, delta, down, vel) =
                ui.input(|i| (i.pointer.press_origin(), i.pointer.interact_pos(), i.pointer.delta(), i.pointer.primary_down(), i.pointer.velocity()));
            // Some(true): sideways swipe owned by this strip; Some(false): vertical, left to the page.
            let mut lock: Option<bool> = ui.data(|d| d.get_temp(lock_id)).flatten();
            match (origin, pos) {
                (Some(o), Some(p)) if down && view.contains(o) => {
                    let moved = p - o;
                    if lock.is_none() && moved.length() > 8.0 {
                        lock = Some(moved.x.abs() > moved.y.abs());
                    }
                    if lock == Some(true) {
                        // x scrolls this strip; on touch the page is dragging too, so cancel its y.
                        let dy = if DragScroll::OnTouch.enabled(ui.ctx()) { -delta.y } else { 0.0 };
                        ui.scroll_with_delta_animation(vec2(delta.x, dy), egui::style::ScrollAnimation::none());
                    }
                }
                _ => {
                    if lock == Some(true) {
                        // Release: a short fling in the swipe direction.
                        ui.scroll_with_delta_animation(vec2(vel.x * 0.3, 0.0), egui::style::ScrollAnimation::duration(0.4));
                    }
                    lock = None;
                }
            }
            ui.data_mut(|d| d.insert_temp(lock_id, lock));
            add(ui)
        })
        .inner
}
