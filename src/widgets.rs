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

/// M3 button with a leading icon at a fixed size; `kind` picks the same colors as [`button`].
pub fn icon_label_button(ui: &mut Ui, kind: ButtonKind, icon: Icon, text: &str, size: Vec2) -> Response {
    let s = M3Theme::scheme(ui);
    let (fill, fg, stroke) = match kind {
        ButtonKind::Filled => (c(s.primary), c(s.on_primary), Stroke::NONE),
        ButtonKind::Tonal => (c(s.secondary_container), c(s.on_secondary_container), Stroke::NONE),
        ButtonKind::Elevated => (c(s.surface_container_low), c(s.primary), Stroke::NONE),
        ButtonKind::Outlined => (Color32::TRANSPARENT, c(s.on_surface_variant), Stroke::new(1.0, c(s.outline_variant))),
        ButtonKind::Text => (Color32::TRANSPARENT, c(s.primary), Stroke::NONE),
    };
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let enabled = ui.is_enabled();
    let fill = if !enabled {
        if fill == Color32::TRANSPARENT { fill } else { c(s.on_surface).gamma_multiply(state::DISABLED_CONTAINER) }
    } else if fill == Color32::TRANSPARENT {
        Color32::TRANSPARENT.lerp_to_gamma(fg, layer_for(&resp))
    } else {
        overlay(fill, fg, layer_for(&resp))
    };
    let fg = if enabled { fg } else { c(s.on_surface).gamma_multiply(state::DISABLED_CONTENT) };
    let g = egui::WidgetText::from(RichText::new(text).text_style(type_style("titleSmall")).color(fg))
        .into_galley(ui, None, f32::INFINITY, type_style("titleSmall"));
    let icon_size = 20.0;
    let w = icon_size + 8.0 + g.size().x;
    let x = rect.center().x - w / 2.0;
    let p = ui.painter();
    p.rect(rect, CornerRadius::same(shape::FULL), fill, stroke, egui::StrokeKind::Inside);
    paint_icon(p, egui::Rect::from_min_size(egui::pos2(x, rect.center().y - icon_size / 2.0), Vec2::splat(icon_size)), icon, fg);
    p.galley_with_override_text_color(egui::pos2(x + icon_size + 8.0, rect.center().y - g.size().y / 2.0), g, fg);
    resp
}

/// M3 standard icon button: 48dp target, no container, state layer on hover/press.
pub fn standard_icon_button(ui: &mut Ui, icon: Icon, size: f32, color: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let layer = layer_for(&resp);
    if layer > 0.0 {
        ui.painter().circle_filled(rect.center(), size / 2.0, color.gamma_multiply(layer));
    }
    paint_icon(ui.painter(), egui::Rect::from_center_size(rect.center(), Vec2::splat(size * 0.5)), icon, color);
    resp
}

/// M3 Expressive slider: 16dp rounded track split by a 4x44dp handle with 6dp gaps.
/// `value` is 0..=1. Returns the response; `changed()` fires while dragging or on click.
pub fn slider(ui: &mut Ui, value: &mut f32, width: f32) -> Response {
    let s = M3Theme::scheme(ui);
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(width, 44.0), Sense::click_and_drag());
    if let Some(pos) = resp.interact_pointer_pos()
        && (resp.dragged() || resp.clicked()) {
            let v = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
            if v != *value {
                *value = v;
                resp.mark_changed();
            }
        }
    let x = rect.left() + rect.width() * value.clamp(0.0, 1.0);
    let track_h = 16.0;
    let (gap, handle_w) = (6.0, if resp.dragged() { 2.0 } else { 4.0 });
    let y = rect.center().y;
    let p = ui.painter();
    let active_end = x - handle_w / 2.0 - gap;
    if active_end > rect.left() + 2.0 {
        let r = egui::Rect::from_min_max(egui::pos2(rect.left(), y - track_h / 2.0), egui::pos2(active_end, y + track_h / 2.0));
        p.rect_filled(r, CornerRadius { nw: 8, sw: 8, ne: 2, se: 2 }, c(s.primary));
    }
    let inactive_start = x + handle_w / 2.0 + gap;
    if inactive_start < rect.right() - 2.0 {
        let r = egui::Rect::from_min_max(egui::pos2(inactive_start, y - track_h / 2.0), egui::pos2(rect.right(), y + track_h / 2.0));
        p.rect_filled(r, CornerRadius { nw: 2, sw: 2, ne: 8, se: 8 }, c(s.secondary_container));
        // Stop indicator at the end of the inactive track.
        p.circle_filled(egui::pos2(rect.right() - 6.0, y), 2.0, c(s.primary));
    }
    p.rect_filled(egui::Rect::from_center_size(egui::pos2(x, y), Vec2::new(handle_w, 44.0)), shape::FULL, c(s.primary));
    resp
}

/// M3 connected segmented button (single select): outlined pill split into segments; the
/// selected one gets `secondary_container` and a check mark. Returns true when the choice changed.
pub fn segmented_button(ui: &mut Ui, labels: &[&str], selected: &mut usize) -> bool {
    let s = M3Theme::scheme(ui);
    let width = ui.available_width();
    let seg_w = width / labels.len().max(1) as f32;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 40.0), Sense::hover());
    let mut changed = false;
    let n = labels.len();
    for (i, label) in labels.iter().enumerate() {
        let r = egui::Rect::from_min_size(rect.min + Vec2::new(seg_w * i as f32, 0.0), Vec2::new(seg_w, 40.0));
        let resp = ui.interact(r, ui.scope_id().with(("segment", i)), Sense::click());
        if resp.clicked() && *selected != i {
            *selected = i;
            changed = true;
        }
        let on = *selected == i;
        let radius = CornerRadius {
            nw: if i == 0 { 20 } else { 0 },
            sw: if i == 0 { 20 } else { 0 },
            ne: if i + 1 == n { 20 } else { 0 },
            se: if i + 1 == n { 20 } else { 0 },
        };
        let base = if on { c(s.secondary_container) } else { Color32::TRANSPARENT };
        let fg = c(if on { s.on_secondary_container } else { s.on_surface });
        let fill = if on { overlay(base, fg, layer_for(&resp)) } else { Color32::TRANSPARENT.lerp_to_gamma(fg, layer_for(&resp)) };
        ui.painter().rect(r, radius, fill, Stroke::new(1.0, c(s.outline)), egui::StrokeKind::Middle);
        let g = egui::WidgetText::from(RichText::new(*label).text_style(type_style("labelLarge")).color(fg))
            .into_galley(ui, Some(egui::TextWrapMode::Truncate), seg_w - 16.0, type_style("labelLarge"));
        let check = if on { 18.0 + 8.0 } else { 0.0 };
        let x = r.center().x - (check + g.size().x) / 2.0;
        if on {
            paint_icon(ui.painter(), egui::Rect::from_min_size(egui::pos2(x, r.center().y - 9.0), Vec2::splat(18.0)), Icon::Check, fg);
        }
        ui.painter().galley(egui::pos2(x + check, r.center().y - g.size().y / 2.0), g, fg);
    }
    changed
}

/// M3 Expressive loading indicator: a soft polygon that morphs between shapes while it spins.
/// `contained` draws it on a `primary_container` disc (for use over media).
pub fn loading_indicator(ui: &mut Ui, size: f32, contained: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_loading_indicator(ui, rect, contained);
    resp
}

/// Paint the loading indicator into `rect` without allocating space.
pub fn paint_loading_indicator(ui: &Ui, rect: egui::Rect, contained: bool) {
    let s = M3Theme::scheme(ui);
    let t = ui.input(|i| i.time) as f32;
    let center = rect.center();
    let size = rect.width().min(rect.height());
    let color = if contained {
        // Dark tonal disc with the primary shape on it; reads on both media and flat surfaces.
        ui.painter().circle_filled(center, size / 2.0, c(s.surface_container_highest).gamma_multiply(0.92));
        c(s.primary)
    } else {
        c(s.primary)
    };
    // Lobe counts of the shapes it morphs through (soft burst, cookie, pentagon, clover, ...).
    const SHAPES: [f32; 6] = [9.0, 4.0, 7.0, 5.0, 8.0, 3.0];
    let phase = t / 0.65;
    let k = phase.floor() as usize;
    let f = phase.fract();
    let m = f * f * (3.0 - 2.0 * f);
    let (n1, n2) = (SHAPES[k % SHAPES.len()], SHAPES[(k + 1) % SHAPES.len()]);
    let spin = t * 2.4 + m * 0.9;
    let base = size * if contained { 0.30 } else { 0.42 } * (1.0 + 0.06 * (m * std::f32::consts::PI).sin());
    let pts: Vec<egui::Pos2> = (0..96)
        .map(|i| {
            let a = std::f32::consts::TAU * i as f32 / 96.0;
            let wave = (1.0 - m) * (n1 * a).cos() + m * (n2 * a).cos();
            let r = base * (1.0 + 0.16 * wave);
            center + Vec2::angled(a + spin) * r
        })
        .collect();
    // Star-shaped outline, so a fan from the centre fills it; the stroke anti-aliases the edge.
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, color);
    for p in &pts {
        mesh.colored_vertex(*p, color);
    }
    for i in 0..pts.len() as u32 {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % pts.len() as u32);
    }
    ui.painter().add(mesh);
    ui.painter().add(egui::Shape::closed_line(pts, Stroke::new(1.0, color)));
    ui.ctx().request_repaint();
}

/// Paint an M3 Expressive wavy linear progress track in `rect`: a sine-wave active part up to
/// `t` (0..=1), a gap, a flat inactive track and a stop dot at the end. The wave travels while
/// `moving` (e.g. playing) and flattens otherwise. Colors come from `primary` / `secondary_container`.
pub fn paint_wavy_progress(ui: &Ui, rect: egui::Rect, t: f32, moving: bool) {
    let s = M3Theme::scheme(ui);
    let id = ui.scope_id().with(("wavy", rect.left() as i32, rect.top() as i32));
    let amp = ui.ctx().animate_value_with_time(id, if moving { 3.0 } else { 0.0 }, 0.3);
    let (thick, wavelength, gap) = (4.0, 22.0, 8.0);
    let y = rect.center().y;
    let x_end = rect.left() + rect.width() * t.clamp(0.0, 1.0);
    let phase = if moving { ui.input(|i| i.time) as f32 * -6.0 } else { 0.0 };
    let p = ui.painter();
    let active = egui::Stroke::new(thick, c(s.primary));
    if x_end > rect.left() + 1.0 {
        let n = ((x_end - rect.left()) / 2.0).ceil().max(2.0) as usize;
        let pts: Vec<egui::Pos2> = (0..=n)
            .map(|i| {
                let x = rect.left() + (x_end - rect.left()) * i as f32 / n as f32;
                // Taper the wave into the end caps.
                let edge = ((x - rect.left()).min(x_end - x) / 8.0).clamp(0.0, 1.0);
                let a = std::f32::consts::TAU * (x - rect.left()) / wavelength + phase;
                egui::pos2(x, y + amp * edge * a.sin())
            })
            .collect();
        p.circle_filled(pts[0], thick / 2.0, c(s.primary));
        p.circle_filled(*pts.last().unwrap(), thick / 2.0, c(s.primary));
        p.add(egui::Shape::line(pts, active));
    }
    let start = (x_end + gap).min(rect.right());
    if start < rect.right() - 2.0 {
        let track = c(s.secondary_container);
        p.line_segment([egui::pos2(start, y), egui::pos2(rect.right(), y)], egui::Stroke::new(thick, track));
        p.circle_filled(egui::pos2(start, y), thick / 2.0, track);
        p.circle_filled(egui::pos2(rect.right(), y), thick / 2.0, c(s.primary));
    }
    if moving {
        ui.ctx().request_repaint();
    }
}

/// Seek bar built on [`paint_wavy_progress`]: click or drag to change `value` (0..=1). While
/// dragging, the wave flattens; an M3 handle (4dp bar, 16dp tall, 24dp while grabbed) marks the position.
pub fn wavy_slider(ui: &mut Ui, value: &mut f32, width: f32, moving: bool) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::click_and_drag());
    if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
        let v = ((pos.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
        if v != *value {
            *value = v;
            resp.mark_changed();
        }
    }
    let grabbing = resp.dragged() || resp.hovered();
    paint_wavy_progress(ui, rect, *value, moving && !resp.dragged());
    // The M3 handle: a vertical bar at the value, grown while grabbed.
    let s = M3Theme::scheme(ui);
    let x = rect.left() + rect.width() * value.clamp(0.0, 1.0);
    let h = ui.ctx().animate_bool_with_time(resp.id.with("grab"), grabbing, 0.15) * 8.0 + 16.0;
    ui.painter().rect_filled(egui::Rect::from_center_size(egui::pos2(x, rect.center().y), Vec2::new(4.0, h)), shape::FULL, c(s.primary));
    resp
}

/// Paint an M3 Expressive scalloped shape ("flower", "cookie") inside `rect`. The outline is
/// `r * (1 + depth * cos(lobes * a))`, morphed from shape `a` to shape `b` by `m` (0..=1).
pub fn paint_morph_shape(p: &egui::Painter, rect: egui::Rect, a: (f32, f32), b: (f32, f32), m: f32, rotation: f32, color: Color32) {
    let (center, r) = (rect.center(), rect.width().min(rect.height()) / 2.0 / (1.0 + a.1.max(b.1)));
    let pts: Vec<egui::Pos2> = (0..120)
        .map(|i| {
            let t = std::f32::consts::TAU * i as f32 / 120.0;
            let ra = 1.0 + a.1 * (a.0 * t).cos();
            let rb = 1.0 + b.1 * (b.0 * t).cos();
            center + Vec2::angled(t + rotation) * r * (ra + (rb - ra) * m)
        })
        .collect();
    // Star-shaped, so a fan from the centre fills it; the outline stroke anti-aliases the edge.
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, color);
    for q in &pts {
        mesh.colored_vertex(*q, color);
    }
    let n = pts.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(mesh);
    p.add(egui::Shape::closed_line(pts, Stroke::new(1.0, color)));
}

/// M3 Expressive shapes used by [`paint_morph_shape`]: (lobes, depth).
/// Morphing play/pause glyph: the triangle splits down the middle into two halves that slide
/// and square off into the pause bars. `m` is 0 for play, 1 for pause; drive it with
/// `animate_value_with_time` for the transition. `size` is the glyph height.
pub fn paint_play_pause(p: &egui::Painter, center: egui::Pos2, size: f32, m: f32, color: Color32) {
    use egui::pos2;
    let m = m.clamp(0.0, 1.0);
    // Ease in-out so the halves accelerate apart and settle.
    let e = m * m * (3.0 - 2.0 * m);
    let (cx, cy, h) = (center.x, center.y, size / 2.0);
    let (top, bottom) = (cy - h, cy + h);
    // Play: triangle nudged right for optical centring, split at the middle of its width.
    let (ax, bx) = (cx - size * 0.36, cx + size * 0.5);
    let xm = (ax + bx) / 2.0;
    let (yt, yb) = (top + h / 2.0, bottom - h / 2.0);
    let play_l = [pos2(ax, top), pos2(xm, yt), pos2(xm, yb), pos2(ax, bottom)];
    let play_r = [pos2(xm, yt), pos2(bx, cy), pos2(bx, cy), pos2(xm, yb)];
    // Pause: two bars.
    let (w, g) = (size * 0.3, size * 0.22);
    let pause_l = [pos2(cx - g / 2.0 - w, top), pos2(cx - g / 2.0, top), pos2(cx - g / 2.0, bottom), pos2(cx - g / 2.0 - w, bottom)];
    let pause_r = [pos2(cx + g / 2.0, top), pos2(cx + g / 2.0 + w, top), pos2(cx + g / 2.0 + w, bottom), pos2(cx + g / 2.0, bottom)];
    for (a, b) in [(play_l, pause_l), (play_r, pause_r)] {
        let pts: Vec<egui::Pos2> = a.iter().zip(b).map(|(a, b)| a.lerp(b, e)).collect();
        p.add(egui::Shape::convex_polygon(pts, color, egui::Stroke::NONE));
    }
}

pub mod shapes {
    pub const FLOWER: (f32, f32) = (6.0, 0.11);
    pub const COOKIE_4: (f32, f32) = (4.0, 0.07);
    /// Four petals, M3 Expressive "clover"; rotate 45 degrees for a square with curved-in sides.
    pub const CLOVER_4: (f32, f32) = (4.0, 0.1);
    pub const COOKIE_6: (f32, f32) = (6.0, 0.05);
}
