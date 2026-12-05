//! M3 components drawn with egui. Each reads the active scheme via [`M3Theme::scheme`].

use crate::icons::{paint_icon, Icon};
use crate::theme::{c, overlay, shape, state, type_style, M3Theme};
use egui::{
    Color32, CornerRadius, Frame, Margin, Response, RichText, Sense, Shadow, Stroke, Ui, Vec2,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ButtonKind {
    Filled,
    Tonal,
    Elevated,
    Outlined,
    Text,
}

fn layer_for(r: &Response) -> f32 {
    if r.is_pointer_button_down_on() {
        state::PRESSED
    } else if r.hovered() {
        state::HOVER
    } else if r.has_focus() {
        state::FOCUS
    } else {
        0.0
    }
}

/// M3 common button: 40dp tall, pill shape, labelLarge.
pub fn button(ui: &mut Ui, kind: ButtonKind, text: &str) -> Response {
    let s = M3Theme::scheme(ui);
    let (fill, fg, stroke) = match kind {
        ButtonKind::Filled => (c(s.primary), c(s.on_primary), Stroke::NONE),
        ButtonKind::Tonal => (c(s.secondary_container), c(s.on_secondary_container), Stroke::NONE),
        ButtonKind::Elevated => (c(s.surface_container_low), c(s.primary), Stroke::NONE),
        ButtonKind::Outlined => (Color32::TRANSPARENT, c(s.primary), Stroke::new(1.0, c(s.outline))),
        ButtonKind::Text => (Color32::TRANSPARENT, c(s.primary), Stroke::NONE),
    };
    pill(ui, text, fill, fg, stroke, kind == ButtonKind::Elevated, 24.0)
}

fn pill(ui: &mut Ui, text: &str, fill: Color32, fg: Color32, stroke: Stroke, raised: bool, pad_x: f32) -> Response {
    let galley = RichText::new(text).text_style(type_style("labelLarge")).color(fg);
    let galley = egui::WidgetText::from(galley).into_galley(ui, None, f32::INFINITY, type_style("labelLarge"));
    let size = Vec2::new(galley.size().x + pad_x * 2.0, 40.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let enabled = ui.is_enabled();
        let fill = if !enabled && fill != Color32::TRANSPARENT {
            fg.gamma_multiply(state::DISABLED_CONTAINER)
        } else if fill == Color32::TRANSPARENT {
            Color32::TRANSPARENT.lerp_to_gamma(fg, layer_for(&resp))
        } else {
            overlay(fill, fg, layer_for(&resp))
        };
        let p = ui.painter();
        if raised && enabled {
            p.add(Shadow { offset: [0, 1], blur: 3, spread: 0, color: Color32::from_black_alpha(60) }
                .as_shape(rect, CornerRadius::same(shape::FULL)));
        }
        p.rect(rect, CornerRadius::same(shape::FULL), fill, stroke, egui::StrokeKind::Inside);
        let fg = if enabled { fg } else { fg.gamma_multiply(state::DISABLED_CONTENT) };
        p.galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, fg);
    }
    resp
}

/// M3 FAB: 56dp, large-ish corner (16dp), primary container.
pub fn fab(ui: &mut Ui, icon: Icon) -> Response {
    let s = M3Theme::scheme(ui);
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::click());
    let fill = overlay(c(s.primary_container), c(s.on_primary_container), layer_for(&resp));
    let p = ui.painter();
    p.add(Shadow { offset: [0, 3], blur: 8, spread: 0, color: Color32::from_black_alpha(70) }
        .as_shape(rect, CornerRadius::same(shape::LARGE)));
    p.rect_filled(rect, CornerRadius::same(shape::LARGE), fill);
    paint_icon(p, egui::Rect::from_center_size(rect.center(), Vec2::splat(24.0)), icon, c(s.on_primary_container));
    resp
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CardKind {
    Elevated,
    Filled,
    Outlined,
}

/// M3 card: 12dp corners, 16dp padding.
pub fn card<R>(ui: &mut Ui, kind: CardKind, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let s = M3Theme::scheme(ui);
    let frame = Frame::new().corner_radius(shape::MEDIUM).inner_margin(Margin::same(16));
    let frame = match kind {
        CardKind::Elevated => frame
            .fill(c(s.surface_container_low))
            .shadow(Shadow { offset: [0, 1], blur: 3, spread: 0, color: Color32::from_black_alpha(50) }),
        CardKind::Filled => frame.fill(c(s.surface_container_highest)),
        CardKind::Outlined => frame.fill(c(s.surface)).stroke(Stroke::new(1.0, c(s.outline_variant))),
    };
    frame.show(ui, add)
}

/// M3 switch: 52x32 track, thumb grows 16 -> 24dp when on.
pub fn switch(ui: &mut Ui, on: &mut bool) -> Response {
    let s = M3Theme::scheme(ui);
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(52.0, 32.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, ui.is_enabled(), *on, "switch"));
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let p = ui.painter();
    let (track, outline) = if *on { (c(s.primary), c(s.primary)) } else { (c(s.surface_container_highest), c(s.outline)) };
    p.rect(rect, CornerRadius::same(shape::FULL), track, Stroke::new(2.0, outline), egui::StrokeKind::Inside);
    let thumb_r = egui::lerp(8.0..=12.0, t) + if resp.is_pointer_button_down_on() { 2.0 } else { 0.0 };
    let x = egui::lerp((rect.left() + 16.0)..=(rect.right() - 16.0), t);
    let center = egui::pos2(x, rect.center().y);
    if resp.hovered() {
        p.circle_filled(center, 20.0, c(if *on { s.primary } else { s.on_surface }).gamma_multiply(state::HOVER));
    }
    let thumb = if *on { c(s.on_primary) } else { c(s.outline) };
    p.circle_filled(center, thumb_r, thumb);
    resp
}

/// M3 filter chip: 32dp tall, 8dp corners. Toggles `selected` on click.
pub fn filter_chip(ui: &mut Ui, selected: &mut bool, text: &str) -> Response {
    let s = M3Theme::scheme(ui);
    let label = text.to_owned();
    let (fill, fg, stroke) = if *selected {
        (c(s.secondary_container), c(s.on_secondary_container), Stroke::NONE)
    } else {
        (Color32::TRANSPARENT, c(s.on_surface_variant), Stroke::new(1.0, c(s.outline_variant)))
    };
    let galley = egui::WidgetText::from(RichText::new(label).text_style(type_style("labelLarge")))
        .into_galley(ui, None, f32::INFINITY, type_style("labelLarge"));
    // Selected chips get an 18dp leading check: 8 pad + 18 icon + 8 gap + text + 16 pad.
    let lead = if *selected { 34.0 } else { 16.0 };
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(galley.size().x + lead + 16.0, 32.0), Sense::click());
    if resp.clicked() {
        *selected = !*selected;
        resp.mark_changed();
    }
    let layer = layer_for(&resp);
    let fill = if fill == Color32::TRANSPARENT { Color32::TRANSPARENT.lerp_to_gamma(fg, layer) } else { overlay(fill, fg, layer) };
    let p = ui.painter();
    p.rect(rect, CornerRadius::same(shape::SMALL), fill, stroke, egui::StrokeKind::Inside);
    if *selected {
        let o = egui::pos2(rect.left() + 8.0, rect.center().y - 9.0);
        let pts = [(3.5, 9.5), (7.5, 13.5), (15.0, 5.5)].map(|(x, y)| o + Vec2::new(x, y));
        p.line(pts.to_vec(), Stroke::new(2.0, fg));
    }
    p.galley_with_override_text_color(egui::pos2(rect.left() + lead, rect.center().y - galley.size().y / 2.0), galley, fg);
    resp
}

/// M3 navigation bar: 80dp tall, pill indicator on the selected item.
pub fn navigation_bar(ui: &mut Ui, selected: &mut usize, items: &[(Icon, &str)]) {
    let s = M3Theme::scheme(ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 80.0), Sense::hover());
    ui.painter().rect_filled(rect, 0, c(s.surface_container));
    let w = rect.width() / items.len().max(1) as f32;
    for (i, (icon, label)) in items.iter().enumerate() {
        let cell = egui::Rect::from_min_size(rect.min + Vec2::new(w * i as f32, 0.0), Vec2::new(w, 80.0));
        let resp = ui.interact(cell, ui.scope_id().with(("m3nav", i)), Sense::click());
        if resp.clicked() {
            *selected = i;
        }
        let on = *selected == i;
        let pill = egui::Rect::from_center_size(egui::pos2(cell.center().x, cell.top() + 28.0), Vec2::new(64.0, 32.0));
        let base = if on { c(s.secondary_container) } else { Color32::TRANSPARENT };
        let fill = if on { overlay(base, c(s.on_secondary_container), layer_for(&resp)) } else { base.lerp_to_gamma(c(s.on_surface), layer_for(&resp)) };
        let p = ui.painter();
        p.rect_filled(pill, CornerRadius::same(shape::FULL), fill);
        let icon_c = c(if on { s.on_secondary_container } else { s.on_surface_variant });
        paint_icon(p, egui::Rect::from_center_size(pill.center(), Vec2::splat(24.0)), *icon, icon_c);
        let label_c = c(if on { s.on_surface } else { s.on_surface_variant });
        p.text(egui::pos2(cell.center().x, cell.top() + 60.0), egui::Align2::CENTER_CENTER, *label, egui::FontId::proportional(12.0), label_c);
    }
}
