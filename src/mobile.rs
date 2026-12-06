//! Mobile-first components: media cards, list rows, mini player, floating nav.
//!
//! Art is an optional `SizedTexture`, cover-cropped to its slot; without one a tonal placeholder is drawn.

use crate::icons::{paint_icon, Icon};
use crate::theme::{c, overlay, shape, state, type_style, M3Theme};
use egui::load::SizedTexture;
use egui::{
    Color32, CornerRadius, Label, Margin, Rect, Response, RichText, Sense, TextWrapMode, Ui,
    Vec2, WidgetText,
};

/// UV rect that crops a texture of size `tex` to fill `target` without stretching (CSS `object-fit: cover`).
pub fn cover_uv(tex: Vec2, target: Vec2) -> Rect {
    let (ta, ra) = (tex.x / tex.y.max(1.0), target.x / target.y.max(1.0));
    let size = if ta > ra { Vec2::new(ra / ta, 1.0) } else { Vec2::new(1.0, ta / ra) };
    Rect::from_center_size(egui::pos2(0.5, 0.5), size)
}

fn paint_art(ui: &Ui, rect: Rect, art: Option<SizedTexture>, radius: u8) {
    match art {
        Some(t) => egui::Image::from_texture(t).uv(cover_uv(t.size, rect.size())).corner_radius(radius).paint_at(ui, rect),
        None => {
            ui.painter().rect_filled(rect, radius, c(M3Theme::scheme(ui).surface_container_highest));
        }
    }
}

fn hover_layer(ui: &Ui, rect: Rect, resp: &Response, radius: u8) {
    if resp.hovered() || resp.is_pointer_button_down_on() {
        let a = if resp.is_pointer_button_down_on() { state::PRESSED } else { state::HOVER };
        ui.painter().rect_filled(rect, radius, c(M3Theme::scheme(ui).on_surface).gamma_multiply(a));
    }
}

fn text(ui: &Ui, s: &str, role: &str, color: Color32, max_w: f32) -> std::sync::Arc<egui::Galley> {
    WidgetText::from(RichText::new(s).text_style(type_style(role)).color(color))
        .into_galley(ui, Some(TextWrapMode::Truncate), max_w, type_style(role))
}

/// Round icon button with a filled container, as used for "more" and profile buttons.
pub fn icon_button(ui: &mut Ui, icon: Icon, size: f32) -> Response {
    let s = M3Theme::scheme(ui);
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let fill = overlay(c(s.surface_container_high), c(s.on_surface), layer(&resp));
    ui.painter().circle_filled(rect.center(), size / 2.0, fill);
    paint_icon(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(size * 0.5)), icon, c(s.on_surface));
    resp
}

fn layer(r: &Response) -> f32 {
    if r.is_pointer_button_down_on() { state::PRESSED } else if r.hovered() { state::HOVER } else { 0.0 }
}

/// Section title with an optional overline above it and a trailing chevron. Clickable.
pub fn section_header(ui: &mut Ui, title: &str, overline: Option<&str>) -> Response {
    let s = M3Theme::scheme(ui);
    let max_w = ui.available_width() - 28.0;
    let title_g = text(ui, title, "titleMedium", c(s.on_surface_variant), max_w);
    let over_g = overline.map(|o| text(ui, o, "bodyMedium", c(s.on_surface_variant), max_w));
    let over_h = over_g.as_ref().map_or(0.0, |g| g.size().y + 2.0);
    let size = Vec2::new(title_g.size().x + 24.0, over_h + title_g.size().y);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter();
    if let Some(g) = over_g {
        p.galley(rect.min, g, Color32::PLACEHOLDER);
    }
    let title_pos = rect.min + Vec2::new(0.0, over_h);
    let chev = Rect::from_min_size(title_pos + Vec2::new(title_g.size().x + 6.0, (title_g.size().y - 16.0) / 2.0), Vec2::splat(16.0));
    p.galley(title_pos, title_g, Color32::PLACEHOLDER);
    paint_icon(p, chev, Icon::ChevronRight, c(s.on_surface_variant));
    resp
}

/// Art card with title and subtitle underneath, for horizontal carousels.
/// `art_size`: square for albums, 2:3 for posters, 16:9 for episodes. The returned rect is the art.
pub fn media_card(ui: &mut Ui, art: Option<SizedTexture>, title: &str, subtitle: &str, art_size: Vec2) -> Response {
    let s = M3Theme::scheme(ui);
    ui.vertical(|ui| {
        ui.set_width(art_size.x);
        ui.spacing_mut().item_spacing.y = 2.0;
        let (rect, resp) = ui.allocate_exact_size(art_size, Sense::click());
        paint_art(ui, rect, art, shape::LARGE_INCREASED);
        hover_layer(ui, rect, &resp, shape::LARGE_INCREASED);
        ui.add_space(6.0);
        ui.add(Label::new(RichText::new(title).text_style(type_style("titleMedium")).color(c(s.on_surface))).truncate());
        ui.add(Label::new(RichText::new(subtitle).text_style(type_style("bodyMedium")).color(c(s.on_surface_variant))).truncate());
        resp
    })
    .inner
}

/// M3 linear progress along the bottom edge of `rect`, e.g. watch progress on a card. `t` in 0..=1.
pub fn card_progress(ui: &Ui, rect: Rect, t: f32) {
    let s = M3Theme::scheme(ui);
    let track = Rect::from_min_max(egui::pos2(rect.left() + 12.0, rect.bottom() - 12.0), egui::pos2(rect.right() - 12.0, rect.bottom() - 8.0));
    let p = ui.painter();
    p.rect_filled(track, shape::FULL, c(s.secondary_container));
    let done = Rect::from_min_size(track.min, Vec2::new(track.width() * t.clamp(0.0, 1.0), track.height()));
    p.rect_filled(done, shape::FULL, c(s.primary));
}

fn vertical_fade(ui: &Ui, rect: Rect, from_y: f32, to_y: f32, from: Color32, to: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(egui::pos2(rect.left(), from_y), from);
    mesh.colored_vertex(egui::pos2(rect.right(), from_y), from);
    mesh.colored_vertex(egui::pos2(rect.left(), to_y), to);
    mesh.colored_vertex(egui::pos2(rect.right(), to_y), to);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    ui.painter().add(mesh);
}

/// Edge vignette: transparent inside `inner`, `edge` color at the border of `rect`.
fn vignette(ui: &Ui, rect: Rect, inner: Rect, edge: Color32) {
    let mut mesh = egui::Mesh::default();
    for p in [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()] {
        mesh.colored_vertex(p, edge);
    }
    for p in [inner.left_top(), inner.right_top(), inner.right_bottom(), inner.left_bottom()] {
        mesh.colored_vertex(p, Color32::TRANSPARENT);
    }
    for i in 0..4u32 {
        let j = (i + 1) % 4;
        mesh.add_triangle(i, j, 4 + i);
        mesh.add_triangle(j, 4 + j, 4 + i);
    }
    ui.painter().add(mesh);
}

/// Full-bleed cover art (top-biased crop) under an edge vignette, darkened at the top and fading
/// into the surface at the bottom. Shared by the landing hero and the detail header.
pub fn backdrop(ui: &Ui, rect: Rect, art: Option<SizedTexture>) {
    let s = M3Theme::scheme(ui);
    let surface = c(s.surface);
    match art {
        Some(t) => {
            let mut uv = cover_uv(t.size, rect.size());
            // Keep the upper part of portrait posters, where titles and faces usually are.
            uv = uv.translate(Vec2::new(0.0, (1.0 - uv.height()) * 0.2 - uv.min.y));
            ui.painter().image(t.id, rect, uv, Color32::WHITE);
        }
        None => {
            ui.painter().rect_filled(rect, 0, c(s.surface_container));
        }
    }
    vignette(ui, rect, rect.shrink2(Vec2::new(rect.width() * 0.22, rect.height() * 0.18)), Color32::from_black_alpha(150));
    vertical_fade(ui, rect, rect.top(), rect.top() + rect.height() * 0.25, Color32::from_black_alpha(120), Color32::TRANSPARENT);
    vertical_fade(ui, rect, rect.top() + rect.height() * 0.45, rect.bottom(), Color32::TRANSPARENT, surface);
}

/// Full-bleed landing hero: the art covers the whole area (cover-cropped, top-biased) under a
/// vignette that fades into the surface, with overline, title and a translucent pill button at
/// the bottom. Height follows the width. `pad` is the text inset. Returns the button response.
pub fn hero(ui: &mut Ui, art: Option<SizedTexture>, overline: &str, title: &str, action: &str, pad: f32) -> Response {
    let s = M3Theme::scheme(ui);
    let full_w = ui.available_width();
    let w = full_w.min(480.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(full_w, w * 1.26), Sense::hover());
    backdrop(ui, rect, art);

    let max_w = rect.width() - pad * 2.0;
    let over = text(ui, overline, "titleMedium", c(s.on_surface_variant), max_w);
    let t = text(ui, title, "headlineSmall", c(s.on_surface), max_w);
    let label = text(ui, action, "titleMedium", c(s.on_surface), max_w);
    let x = rect.left() + pad;
    let btn = Rect::from_min_size(egui::pos2(x, rect.bottom() - 28.0 - 36.0), Vec2::new(16.0 + 18.0 + 8.0 + label.size().x + 22.0, 36.0));
    let t_y = btn.top() - 14.0 - t.size().y;
    let over_y = t_y - 2.0 - over.size().y;
    let p = ui.painter();
    p.galley(egui::pos2(x, over_y), over, Color32::PLACEHOLDER);
    p.galley(egui::pos2(x, t_y), t, Color32::PLACEHOLDER);

    let resp = ui.interact(btn, ui.scope_id().with(("hero", title)), Sense::click());
    let p = ui.painter();
    p.rect_filled(btn, shape::FULL, Color32::from_white_alpha((70.0 + 255.0 * layer(&resp)) as u8));
    let icon = Rect::from_min_size(egui::pos2(btn.left() + 16.0, btn.center().y - 9.0), Vec2::splat(18.0));
    paint_icon(p, icon, Icon::Play, c(s.on_surface));
    p.galley(egui::pos2(icon.right() + 8.0, btn.center().y - label.size().y / 2.0), label, Color32::PLACEHOLDER);
    resp
}

pub struct ListItemResponse {
    pub row: Response,
    pub more: Response,
}

/// Track row: optional rank number, 64dp art, title/subtitle, round "more" button.
pub fn list_item(ui: &mut Ui, rank: Option<usize>, art: Option<SizedTexture>, title: &str, subtitle: &str) -> ListItemResponse {
    let s = M3Theme::scheme(ui);
    let (rect, row) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 80.0), Sense::click());
    hover_layer(ui, rect, &row, shape::MEDIUM);
    let mut x = rect.left();
    if let Some(n) = rank {
        let g = text(ui, &n.to_string(), "headlineSmall", c(s.on_surface), 40.0);
        ui.painter().galley(egui::pos2(x, rect.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
        x += 48.0;
    }
    let art_rect = Rect::from_min_size(egui::pos2(x, rect.top() + 8.0), Vec2::splat(64.0));
    paint_art(ui, art_rect, art, shape::MEDIUM);
    x = art_rect.right() + 16.0;
    let more_rect = Rect::from_center_size(egui::pos2(rect.right() - 20.0, rect.center().y), Vec2::splat(32.0));
    let max_w = (more_rect.left() - 12.0 - x).max(0.0);
    let t = text(ui, title, "titleMedium", c(s.on_surface), max_w);
    let st = text(ui, subtitle, "bodyMedium", c(s.on_surface_variant), max_w);
    let top = rect.center().y - (t.size().y + st.size().y) / 2.0;
    let p = ui.painter();
    p.galley(egui::pos2(x, top + t.size().y), st, Color32::PLACEHOLDER);
    p.galley(egui::pos2(x, top), t, Color32::PLACEHOLDER);
    // new_child: overlays the row without moving the layout cursor back into it.
    let more = ui.new_child(egui::UiBuilder::new().max_rect(more_rect)).add(|ui: &mut Ui| icon_button(ui, Icon::More, 32.0));
    ListItemResponse { row, more }
}

pub struct MiniPlayerResponse {
    pub bar: Response,
    pub next: Response,
    /// Held for half a second (or right-clicked): show the options sheet.
    pub long_press: bool,
    /// Swiped sideways past the threshold: close the player.
    pub dismissed: bool,
}

/// Floating mini player: art, title, subtitle, play/pause and next. Swipe sideways to dismiss,
/// hold for options. `progress` (0..=1) draws an M3 linear indicator along the bottom edge.
pub fn mini_player(ui: &mut Ui, art: Option<SizedTexture>, title: &str, subtitle: &str, playing: &mut bool, progress: Option<f32>) -> MiniPlayerResponse {
    let s = M3Theme::scheme(ui);
    let (slot, bar) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 66.0), Sense::click_and_drag());
    let drag_id = bar.id.with("drag");
    let held_id = bar.id.with("held");
    let mut dx: f32 = ui.data(|d| d.get_temp(drag_id)).unwrap_or(0.0);
    let mut dismissed = false;
    if bar.dragged() {
        dx += bar.drag_delta().x;
    }
    if bar.drag_stopped() {
        dismissed = dx.abs() > slot.width() * 0.35;
        dx = 0.0;
    }
    ui.data_mut(|d| d.insert_temp(drag_id, dx));
    let shown = ui.ctx().animate_value_with_time(drag_id.with("anim"), dx, if bar.dragged() { 0.0 } else { 0.18 });
    let rect = slot.translate(Vec2::new(shown, 0.0));
    let fade = (1.0 - shown.abs() / slot.width()).clamp(0.2, 1.0);

    // Long press: fires once per press, only while the finger stays put.
    let now = ui.input(|i| i.time);
    let press_age = ui.input(|i| i.pointer.press_start_time()).map(|t| now - t);
    let fired: bool = ui.data(|d| d.get_temp(held_id)).unwrap_or(false);
    let holding = bar.is_pointer_button_down_on() && dx.abs() < 6.0;
    let mut long_press = bar.secondary_clicked();
    if holding && press_age.is_some_and(|a| a > 0.5) && !fired {
        long_press = true;
        ui.data_mut(|d| d.insert_temp(held_id, true));
    } else if !bar.is_pointer_button_down_on() && fired {
        ui.data_mut(|d| d.insert_temp(held_id, false));
    }
    if holding && !fired {
        ui.ctx().request_repaint();
    }
    let mut bar = bar;
    if fired || long_press {
        // A long press is not also a tap.
        bar.flags.remove(egui::response::Flags::CLICKED);
    }

    // shortcut: egui has no backdrop blur, so "glass" is a mostly opaque container; revisit if egui adds blur.
    let p = ui.painter();
    p.add(egui::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha((90.0 * fade) as u8) }.as_shape(rect, CornerRadius::same(22)));
    let pressed = if holding { state::PRESSED } else { 0.0 };
    p.rect_filled(rect, 22, overlay(c(s.surface_container), c(s.on_surface), pressed).gamma_multiply(0.96 * fade));
    let art_rect = Rect::from_min_size(rect.min + Vec2::splat(8.0), Vec2::splat(50.0));
    paint_art(ui, art_rect, art, shape::SMALL);

    let next_rect = Rect::from_center_size(egui::pos2(rect.right() - 31.0, rect.center().y), Vec2::splat(40.0));
    let play_rect = next_rect.translate(Vec2::new(-44.0, 0.0));
    let x = art_rect.right() + 14.0;
    let max_w = (play_rect.left() - 8.0 - x).max(0.0);
    let t = text(ui, title, "titleMedium", c(s.on_surface).gamma_multiply(fade), max_w);
    let st = text(ui, subtitle, "bodyMedium", c(s.on_surface_variant).gamma_multiply(fade), max_w);
    let top = rect.center().y - (t.size().y + st.size().y) / 2.0;
    p.galley(egui::pos2(x, top + t.size().y), st, Color32::PLACEHOLDER);
    p.galley(egui::pos2(x, top), t, Color32::PLACEHOLDER);
    if let Some(v) = progress {
        let y = rect.bottom() - 3.0;
        let (l, r) = (rect.left() + 22.0, rect.right() - 22.0);
        let mid = l + (r - l) * v.clamp(0.0, 1.0);
        p.line_segment([egui::pos2(l, y), egui::pos2(r, y)], egui::Stroke::new(2.0, c(s.secondary_container)));
        p.line_segment([egui::pos2(l, y), egui::pos2(mid, y)], egui::Stroke::new(2.0, c(s.primary)));
    }

    let play = ui.interact(play_rect, bar.id.with("play"), Sense::click());
    let next = ui.interact(next_rect, bar.id.with("next"), Sense::click());
    if play.clicked() {
        *playing = !*playing;
    }
    let p = ui.painter();
    for (r, resp, icon) in [(play_rect, &play, if *playing { Icon::Pause } else { Icon::Play }), (next_rect, &next, Icon::SkipNext)] {
        if layer(resp) > 0.0 {
            p.circle_filled(r.center(), 22.0, c(s.on_surface).gamma_multiply(layer(resp)));
        }
        paint_icon(p, Rect::from_center_size(r.center(), Vec2::splat(22.0)), icon, c(s.on_surface).gamma_multiply(fade));
    }
    MiniPlayerResponse { bar, next, long_press, dismissed }
}

/// Floating pill-shaped bottom navigation (M3 Expressive floating toolbar style).
pub fn floating_nav_bar(ui: &mut Ui, selected: &mut usize, icons: &[Icon]) {
    let s = M3Theme::scheme(ui);
    let (rect, bar) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 66.0), Sense::click_and_drag());
    let p = ui.painter();
    p.add(egui::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(90) }.as_shape(rect, CornerRadius::same(shape::FULL)));
    p.rect_filled(rect, shape::FULL, c(s.surface_container).gamma_multiply(0.96));
    let n = icons.len().max(1);
    let inner = rect.shrink(8.0);
    let w = inner.width() / n as f32;
    let cell_of = |x: f32| (((x - inner.left()) / w).floor().max(0.0) as usize).min(n - 1);

    // The active pill follows the pointer while dragged and snaps to the nearest tab on release;
    // tapping a tab slides it there. Position is in cells (0.0 = first tab).
    let drag_id = bar.id.with("pill-drag");
    let mut dragging: Option<f32> = ui.data(|d| d.get_temp(drag_id));
    if let Some(pos) = bar.interact_pointer_pos() {
        if bar.drag_started() || bar.dragged() {
            let cell = ((pos.x - inner.left()) / w - 0.5).clamp(0.0, (n - 1) as f32);
            dragging = Some(cell);
            *selected = cell.round() as usize;
        } else if bar.clicked() {
            *selected = cell_of(pos.x);
        }
    }
    if bar.drag_stopped() {
        dragging = None;
    }
    ui.data_mut(|d| match dragging {
        Some(v) => {
            d.insert_temp(drag_id, v);
        }
        None => d.remove::<f32>(drag_id),
    });
    let target = dragging.unwrap_or(*selected as f32);
    let anim = ui.ctx().animate_value_with_time(bar.id.with("pill"), target, if dragging.is_some() { 0.05 } else { 0.28 });
    let pill_w = w * if dragging.is_some() { 1.08 } else { 1.0 };
    let pill = Rect::from_center_size(egui::pos2(inner.left() + w * (anim + 0.5), inner.center().y), Vec2::new(pill_w, inner.height()));
    let hover = bar.hover_pos().filter(|_| dragging.is_none()).map(|p| cell_of(p.x));
    let p = ui.painter();
    if let Some(h) = hover.filter(|&h| h != *selected) {
        let cell = Rect::from_min_size(inner.min + Vec2::new(w * h as f32, 0.0), Vec2::new(w, inner.height()));
        p.rect_filled(cell, shape::FULL, c(s.on_surface).gamma_multiply(state::HOVER));
    }
    let pressed = if bar.is_pointer_button_down_on() { state::PRESSED } else { 0.0 };
    p.rect_filled(pill, shape::FULL, overlay(c(s.surface_container_highest), c(s.on_surface), pressed));
    for (i, icon) in icons.iter().enumerate() {
        let cell = Rect::from_min_size(inner.min + Vec2::new(w * i as f32, 0.0), Vec2::new(w, inner.height()));
        // Icon colour blends with how much of the pill covers this cell.
        let cover = (1.0 - (anim - i as f32).abs()).clamp(0.0, 1.0);
        let col = c(s.on_surface_variant).lerp_to_gamma(c(s.on_surface), cover);
        let size = 24.0 + 2.0 * cover;
        paint_icon(p, Rect::from_center_size(cell.center(), Vec2::splat(size)), *icon, col);
    }
}

/// Large page title with the round profile button on the right. Returns the button's response.
pub fn page_header(ui: &mut Ui, title: &str) -> Response {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).text_style(type_style("displaySmall")));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| icon_button(ui, Icon::Person, 44.0)).inner
    })
    .inner
}

/// Pill search field, 56dp tall, with a leading search icon and vertically centred text.
pub fn search_field(ui: &mut Ui, text: &mut String, hint: &str) -> Response {
    let s = M3Theme::scheme(ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 56.0), Sense::hover());
    let icon = Rect::from_center_size(egui::pos2(rect.left() + 28.0, rect.center().y), Vec2::splat(20.0));
    let field = Rect::from_min_max(egui::pos2(icon.right() + 12.0, rect.top()), egui::pos2(rect.right() - 20.0, rect.bottom()));
    // Reserve the background's paint slot first so it ends up behind the text.
    let bg = ui.painter().add(egui::Shape::Noop);
    // new_child: the edit sits inside the pill without taking extra layout space.
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(field));
    let hint = RichText::new(hint).text_style(type_style("bodyLarge")).color(c(s.on_surface_variant));
    let resp = child.add(
        egui::TextEdit::singleline(text)
            .hint_text(hint)
            .font(type_style("bodyLarge"))
            .text_color(c(s.on_surface))
            .frame(egui::Frame::NONE)
            .margin(Margin::ZERO)
            .align(egui::Align2::LEFT_CENTER)
            .min_size(field.size())
            .desired_width(field.width()),
    );
    let fill = if resp.has_focus() { c(s.surface_container_high) } else { overlay(c(s.surface_container), c(s.on_surface), if resp.hovered() { state::HOVER } else { 0.0 }) };
    let stroke = if resp.has_focus() { egui::Stroke::new(1.0, c(s.outline)) } else { egui::Stroke::NONE };
    let p = ui.painter();
    p.set(bg, egui::epaint::RectShape::new(rect, shape::FULL, fill, stroke, egui::StrokeKind::Inside));
    paint_icon(p, icon, Icon::Search, c(s.on_surface_variant));
    resp
}

/// Pill choice chip, 40dp tall. Selected chips get a lighter container.
pub fn pill_chip(ui: &mut Ui, selected: bool, label: &str) -> Response {
    let s = M3Theme::scheme(ui);
    let fg = c(if selected { s.on_surface } else { s.on_surface_variant });
    let g = text(ui, label, "labelLarge", fg, f32::INFINITY);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(g.size().x + 40.0, 40.0), Sense::click());
    let base = c(if selected { s.surface_container_highest } else { s.surface_container });
    ui.painter().rect_filled(rect, shape::FULL, overlay(base, c(s.on_surface), layer(&resp)));
    ui.painter().galley(rect.center() - g.size() / 2.0, g, Color32::PLACEHOLDER);
    resp
}

/// Rounded panel on `surface_container` with 28dp corners and 24dp padding.
pub fn panel<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let s = M3Theme::scheme(ui);
    egui::Frame::new()
        .fill(c(s.surface_container))
        .corner_radius(shape::EXTRA_LARGE)
        .inner_margin(egui::Margin::same(24))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
}

/// Tinted category tile with a title on the left and two tilted art thumbnails peeking from the right.
pub fn category_tile(ui: &mut Ui, title: &str, tint: Color32, art: [Option<SizedTexture>; 2], size: Vec2) -> Response {
    let s = M3Theme::scheme(ui);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let dark = tint.lerp_to_gamma(Color32::BLACK, 0.55);
    // Diagonal gradient on a real rounded-rect outline (convex, so a centre fan fills it).
    let r = shape::LARGE as f32;
    let corners = [
        (egui::pos2(rect.right() - r, rect.top() + r), -90.0f32),
        (egui::pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (egui::pos2(rect.left() + r, rect.bottom() - r), 90.0),
        (egui::pos2(rect.left() + r, rect.top() + r), 180.0),
    ];
    let outline: Vec<egui::Pos2> = corners
        .iter()
        .flat_map(|&(c0, start)| (0..=8).map(move |i| c0 + Vec2::angled((start + 11.25 * i as f32).to_radians()) * r))
        .collect();
    let color_at = |q: egui::Pos2| {
        let t = (((q.x - rect.left()) / rect.width()) * 0.7 + ((q.y - rect.top()) / rect.height()) * 0.3).clamp(0.0, 1.0);
        tint.lerp_to_gamma(dark, t)
    };
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.center(), color_at(rect.center()));
    for q in &outline {
        mesh.colored_vertex(*q, color_at(*q));
    }
    let n = outline.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    let lift = ui.ctx().animate_value_with_time(resp.id.with("lift"), if resp.hovered() { 1.0 } else { 0.0 }, 0.18);
    ui.painter().add(mesh);
    // Thumbnails stay inside the rounded shape, so no corner masking is needed.
    let thumb = size.y * 0.56;
    let mut tile = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    tile.set_clip_rect(rect.shrink(1.0));
    for (i, (id, angle, dx, dy)) in [(art[0], -0.18f32, 0.53, 0.12), (art[1], 0.16, 0.66, 0.32)].into_iter().enumerate() {
        let tr = Rect::from_min_size(rect.min + Vec2::new(size.x * dx, size.y * dy - lift * 3.0 * (i as f32 + 1.0)), Vec2::splat(thumb));
        match id {
            Some(t) => egui::Image::from_texture(t).uv(cover_uv(t.size, tr.size())).corner_radius(4).rotate(angle * (1.0 + lift * 0.3), Vec2::splat(0.5)).paint_at(&tile, tr),
            None => {
                tile.painter().rect_filled(tr, shape::SMALL, c(s.surface_container_highest).gamma_multiply(0.8 + 0.1 * i as f32));
            }
        }
    }
    hover_layer(ui, rect, &resp, shape::LARGE);
    let font = egui::FontId::new(18.0, crate::theme::weight_family(crate::theme::BOLD));
    let g = ui.painter().layout(title.to_owned(), font, Color32::WHITE, size.x * 0.48);
    ui.painter().galley(egui::pos2(rect.left() + 16.0, rect.center().y - g.size().y / 2.0), g, Color32::WHITE);
    resp
}

/// M3 modal bottom sheet: a scrim over the window and a sheet rising from the bottom edge with a
/// drag handle, 28dp top corners and `surface_container_low`. Returns false once dismissed
/// (scrim tap or Escape); the caller closes it.
pub fn bottom_sheet(ctx: &egui::Context, id: &str, add: impl FnOnce(&mut Ui)) -> bool {
    let screen = ctx.content_rect();
    let mut open = !ctx.input(|i| i.key_pressed(egui::Key::Escape));
    egui::Area::new(egui::Id::unique((id, "scrim"))).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
        let r = ui.allocate_rect(screen, Sense::click());
        ui.painter().rect_filled(screen, 0, Color32::from_black_alpha(140));
        if r.clicked() {
            open = false;
        }
    });
    let width = screen.width().min(640.0);
    // Dragging the sheet pulls it down; let go past a threshold (or flick) to dismiss.
    let key = egui::Id::unique((id, "sheet-drag"));
    let mut drag: f32 = ctx.data(|d| d.get_temp(key)).unwrap_or(0.0);
    let held = ctx.data(|d| d.get_temp::<bool>(key.with("held"))).unwrap_or(false);
    let shown = if held { drag } else { ctx.animate_value_with_time(key.with("anim"), drag, 0.15) };
    egui::Area::new(egui::Id::unique((id, "sheet"))).order(egui::Order::Tooltip).anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, shown)).show(ctx, |ui| {
        let s = M3Theme::scheme(ui);
        // The whole sheet senses drags (rows on top still take clicks), so it can be pulled down
        // from anywhere, not only the handle; it also keeps the window's resize edge underneath
        // from catching the pointer.
        let body = ui
            .scope_builder(egui::UiBuilder::new().sense(Sense::drag()), |ui| {
                egui::Frame::new()
                    .fill(c(s.surface_container_low))
                    .corner_radius(CornerRadius { nw: 28, ne: 28, sw: 0, se: 0 })
                    .inner_margin(Margin { left: 0, right: 0, top: 0, bottom: 24 })
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let (r, handle) = ui.allocate_exact_size(Vec2::new(width, 36.0), Sense::drag());
                        let grip = if handle.hovered() || handle.dragged() || held { 0.7 } else { 0.4 };
                        ui.painter().rect_filled(Rect::from_center_size(r.center(), Vec2::new(32.0, 4.0)), shape::FULL, c(s.on_surface_variant).gamma_multiply(grip));
                        if handle.hovered() && !held {
                            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                        }
                        add(ui);
                        handle
                    })
                    .inner
            });
        let handle = body.inner;
        let body = body.response;
        let dragging = handle.dragged() || body.dragged();
        if dragging {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            drag = (drag + handle.drag_delta().y + body.drag_delta().y).max(0.0);
        }
        if handle.drag_stopped() || body.drag_stopped() {
            let flick = ui.ctx().input(|i| i.pointer.velocity().y) > 800.0;
            if drag > 96.0 || flick {
                open = false;
            }
            drag = 0.0;
        }
        ui.ctx().data_mut(|d| d.insert_temp(key.with("held"), dragging));
    });
    // Start from rest next time the sheet opens.
    ctx.data_mut(|d| d.insert_temp(key, if open { drag } else { 0.0 }));
    open
}

/// M3 basic dialog: scrim, then a centred `surface_container_high` card with 28dp corners, a
/// hero icon, centred headline, supporting text and right-aligned text-button actions.
/// Returns `Some(true)` for `confirm`, `Some(false)` for `dismiss` (also scrim tap or Escape),
/// `None` while still open.
pub fn alert_dialog(ctx: &egui::Context, id: &str, icon: Icon, title: &str, body: &str, dismiss: &str, confirm: &str) -> Option<bool> {
    let screen = ctx.content_rect();
    let mut result = ctx.input(|i| i.key_pressed(egui::Key::Escape)).then_some(false);
    egui::Area::new(egui::Id::unique((id, "scrim"))).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
        let r = ui.allocate_rect(screen, Sense::click());
        ui.painter().rect_filled(screen, 0, Color32::from_black_alpha(140));
        if r.clicked() {
            result = Some(false);
        }
    });
    let width = (screen.width() - 48.0).clamp(280.0, 400.0);
    egui::Area::new(egui::Id::unique((id, "dialog"))).order(egui::Order::Tooltip).anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
        let s = M3Theme::scheme(ui);
        egui::Frame::new().fill(c(s.surface_container_high)).corner_radius(shape::EXTRA_LARGE).inner_margin(Margin::same(24)).show(ui, |ui| {
            let inner = width - 48.0;
            ui.set_width(inner);
            ui.spacing_mut().item_spacing.y = 16.0;
            let (r, _) = ui.allocate_exact_size(Vec2::new(inner, 24.0), Sense::hover());
            paint_icon(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(24.0)), icon, c(s.secondary));
            ui.vertical_centered(|ui| {
                ui.add(Label::new(RichText::new(title).text_style(type_style("headlineSmall")).color(c(s.on_surface))).halign(egui::Align::Center).wrap());
            });
            ui.add(Label::new(RichText::new(body).text_style(type_style("bodyMedium")).color(c(s.on_surface_variant))).wrap());
            ui.add_space(8.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if crate::widgets::button(ui, crate::widgets::ButtonKind::Text, confirm).clicked() {
                    result = Some(true);
                }
                if crate::widgets::button(ui, crate::widgets::ButtonKind::Text, dismiss).clicked() {
                    result = Some(false);
                }
            });
        });
    });
    result
}

/// One-line or two-line choice row for a sheet or menu: 24dp side padding, a trailing check when selected.
pub fn choice_row(ui: &mut Ui, title: &str, subtitle: Option<&str>, selected: bool) -> Response {
    let s = M3Theme::scheme(ui);
    let h = if subtitle.is_some() { 72.0 } else { 56.0 };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::click());
    let base = if selected { c(s.secondary_container) } else { Color32::TRANSPARENT };
    let fg = c(if selected { s.on_secondary_container } else { s.on_surface });
    let fill = if selected { overlay(base, fg, layer(&resp)) } else { Color32::TRANSPARENT.lerp_to_gamma(fg, layer(&resp)) };
    let pill = rect.shrink2(Vec2::new(12.0, 2.0));
    ui.painter().rect_filled(pill, shape::FULL, fill);
    let max_w = rect.width() - 96.0;
    let t = text(ui, title, "titleMedium", fg, max_w);
    let sub = subtitle.map(|x| text(ui, x, "bodyMedium", c(s.on_surface_variant), max_w));
    let total = t.size().y + sub.as_ref().map_or(0.0, |g| g.size().y + 2.0);
    let mut y = rect.center().y - total / 2.0;
    let x = rect.left() + 28.0;
    let th = t.size().y;
    ui.painter().galley(egui::pos2(x, y), t, Color32::PLACEHOLDER);
    y += th + 2.0;
    if let Some(g) = sub {
        ui.painter().galley(egui::pos2(x, y), g, Color32::PLACEHOLDER);
    }
    if selected {
        paint_icon(ui.painter(), Rect::from_center_size(egui::pos2(rect.right() - 40.0, rect.center().y), Vec2::splat(22.0)), Icon::Check, fg);
    }
    resp
}

/// Menu row with a leading icon, 56dp tall, for sheets and menus.
pub fn menu_row(ui: &mut Ui, icon: Icon, title: &str) -> Response {
    let s = M3Theme::scheme(ui);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 56.0), Sense::click());
    let fg = c(s.on_surface);
    ui.painter().rect_filled(rect.shrink2(Vec2::new(12.0, 2.0)), shape::FULL, Color32::TRANSPARENT.lerp_to_gamma(fg, layer(&resp)));
    paint_icon(ui.painter(), Rect::from_center_size(egui::pos2(rect.left() + 40.0, rect.center().y), Vec2::splat(22.0)), icon, c(s.on_surface_variant));
    let g = text(ui, title, "titleMedium", fg, rect.width() - 100.0);
    ui.painter().galley(egui::pos2(rect.left() + 72.0, rect.center().y - g.size().y / 2.0), g, Color32::PLACEHOLDER);
    resp
}

/// Keep `grain` off `rect` this frame (video, where the noise shows). Call before `grain`.
pub fn no_grain(ctx: &egui::Context, rect: Rect) {
    let frame = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| {
        let holes = d.get_temp_mut_or_default::<(u64, Vec<Rect>)>(egui::Id::unique("castella-grain-holes"));
        if holes.0 != frame {
            *holes = (frame, Vec::new());
        }
        holes.1.push(rect);
    });
}

/// Film grain over `rect`, around any `no_grain` rects: a tiled noise texture at one texel per
/// physical pixel, drawn at low alpha so it textures flat black surfaces without hurting
/// legibility. Paint it last.
pub fn grain(ui: &Ui, rect: Rect) {
    let frame = ui.ctx().cumulative_frame_nr();
    let holes = ui.ctx().data(|d| d.get_temp::<(u64, Vec<Rect>)>(egui::Id::unique("castella-grain-holes")));
    let holes = holes.filter(|h| h.0 == frame).map(|h| h.1).unwrap_or_default();
    for r in around(rect, &holes) {
        grain_tiles(ui, r);
    }
}

/// `rect` minus `holes`, as rectangles.
fn around(rect: Rect, holes: &[Rect]) -> Vec<Rect> {
    let Some((i, h)) = holes.iter().enumerate().map(|(i, h)| (i, h.intersect(rect))).find(|(_, h)| h.is_positive()) else {
        return vec![rect];
    };
    let rest = &holes[i + 1..];
    [
        Rect::from_min_max(rect.min, egui::pos2(rect.max.x, h.min.y)),
        Rect::from_min_max(egui::pos2(rect.min.x, h.max.y), rect.max),
        Rect::from_min_max(egui::pos2(rect.min.x, h.min.y), egui::pos2(h.min.x, h.max.y)),
        Rect::from_min_max(egui::pos2(h.max.x, h.min.y), egui::pos2(rect.max.x, h.max.y)),
    ]
    .into_iter()
    .filter(|r| r.is_positive())
    .flat_map(|r| around(r, rest))
    .collect()
}

fn grain_tiles(ui: &Ui, rect: Rect) {
    const N: usize = 256;
    let id = egui::Id::unique("castella-grain");
    let tex = ui.ctx().data_mut(|d| d.get_temp::<egui::TextureHandle>(id)).unwrap_or_else(|| {
        let mut seed: u32 = 0x9E37_79B9;
        let pixels = (0..N * N)
            .map(|_| {
                // xorshift32: deterministic, no rand dependency.
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let a = (seed >> 24) as u8 / 16; // 0..=15 alpha
                Color32::from_white_alpha(a)
            })
            .collect();
        let img = egui::ColorImage::new([N, N], pixels);
        let t = ui.ctx().load_texture("castella-grain", img, egui::TextureOptions::NEAREST_REPEAT);
        ui.ctx().data_mut(|d| d.insert_temp(id, t.clone()));
        t
    });
    let scale = ui.ctx().pixels_per_point() / N as f32;
    let uv = Rect::from_min_size(egui::pos2(0.0, 0.0), rect.size() * scale);
    ui.painter().image(tex.id(), rect, uv, Color32::WHITE);
}

/// Compact desktop navigation rail: icons only (label as a tooltip) on a rounded surface panel
/// filling `ui.max_rect()`. The last `pinned` items sit at the bottom (e.g. profile or settings).
/// A 48dp indicator slides to the selected item. Returns the tapped index.
pub fn navigation_rail(ui: &mut Ui, selected: usize, items: &[(Icon, &str)], pinned: usize) -> Option<usize> {
    let s = M3Theme::scheme(ui);
    let rect = ui.max_rect();
    ui.painter().rect_filled(rect, shape::MEDIUM, c(s.surface_container_low));
    let cx = rect.center().x;
    let step = 60.0;
    let split = items.len().saturating_sub(pinned);
    let centre = |i: usize| {
        let y = if i < split { rect.top() + 36.0 + i as f32 * step } else { rect.bottom() - 36.0 - (items.len() - 1 - i) as f32 * step };
        egui::pos2(cx, y)
    };
    // The indicator glides between item centres, also across the gap to the pinned group.
    let at = centre(selected.min(items.len().saturating_sub(1)));
    let id = ui.scope_id().with("rail-indicator");
    let y = ui.ctx().animate_value_with_time(id, at.y, 0.3);
    // Squarish clover: petals sit in the corners (45 degrees), so it reads as a square with softly
    // curved-in sides. It turns a little while gliding so the motion reads.
    let turn = std::f32::consts::FRAC_PI_4 + (y - at.y) / step * std::f32::consts::FRAC_PI_4;
    crate::widgets::paint_morph_shape(ui.painter(), Rect::from_center_size(egui::pos2(cx, y), Vec2::splat(54.0)), crate::widgets::shapes::CLOVER_4, crate::widgets::shapes::CLOVER_4, 0.0, turn, c(s.secondary_container));
    let mut tapped = None;
    for (i, (icon, label)) in items.iter().enumerate() {
        let p = centre(i);
        let cell = Rect::from_center_size(p, Vec2::splat(48.0));
        let resp = ui.interact(cell, ui.scope_id().with(("rail", i)), Sense::click()).on_hover_text(*label);
        if layer(&resp) > 0.0 {
            let clover = crate::widgets::shapes::CLOVER_4;
            crate::widgets::paint_morph_shape(ui.painter(), Rect::from_center_size(p, Vec2::splat(54.0)), clover, clover, 0.0, std::f32::consts::FRAC_PI_4, c(s.on_surface).gamma_multiply(layer(&resp)));
        }
        let cover = (1.0 - (y - p.y).abs() / step).clamp(0.0, 1.0);
        let fg = c(s.on_surface_variant).lerp_to_gamma(c(s.on_secondary_container), cover);
        paint_icon(ui.painter(), Rect::from_center_size(p, Vec2::splat(24.0)), *icon, fg);
        if resp.clicked() {
            tapped = Some(i);
        }
    }
    tapped
}

/// Skeleton placeholder for content still loading: a muted block with a soft light band
/// sweeping across. The band runs in screen space, so neighbouring blocks shimmer together.
pub fn paint_skeleton(ui: &Ui, rect: Rect, radius: impl Into<CornerRadius>) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let s = M3Theme::scheme(ui);
    let p = ui.painter_at(rect);
    p.rect_filled(rect, radius, c(s.surface_container_high));
    let screen = ui.ctx().content_rect();
    let band = 260.0;
    let t = (ui.input(|i| i.time) / 1.4).fract() as f32;
    let x = screen.left() - band + t * (screen.width() + 2.0 * band);
    let hi = c(s.on_surface).gamma_multiply(0.07);
    let mut mesh = egui::Mesh::default();
    for (dx, col) in [(0.0, Color32::TRANSPARENT), (band / 2.0, hi), (band, Color32::TRANSPARENT)] {
        mesh.colored_vertex(egui::pos2(x + dx, rect.top()), col);
        mesh.colored_vertex(egui::pos2(x + dx, rect.bottom()), col);
    }
    for i in [0u32, 2] {
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 1, i + 2, i + 3);
    }
    p.add(mesh);
    ui.ctx().request_repaint();
}

/// `n` skeleton rows shaped like `list_item`: 64dp art and two text lines.
pub fn skeleton_rows(ui: &mut Ui, n: usize) {
    for i in 0..n {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 80.0), Sense::hover());
        paint_skeleton(ui, Rect::from_min_size(egui::pos2(rect.left(), rect.top() + 8.0), Vec2::splat(64.0)), shape::MEDIUM);
        let x = rect.left() + 80.0;
        let w = (rect.width() - 80.0).max(0.0);
        // Vary the title length so the rows do not read as one repeated block.
        let title_w = w * [0.55, 0.4, 0.65, 0.48][i % 4];
        paint_skeleton(ui, Rect::from_min_size(egui::pos2(x, rect.center().y - 14.0), Vec2::new(title_w, 12.0)), 6);
        paint_skeleton(ui, Rect::from_min_size(egui::pos2(x, rect.center().y + 6.0), Vec2::new(w * 0.3, 10.0)), 5);
    }
}

/// `n` skeleton lines of body text, the last one shorter, filling the available width.
pub fn skeleton_lines(ui: &mut Ui, n: usize) {
    for i in 0..n {
        let w = ui.available_width() * if i + 1 == n { 0.6 } else { 1.0 };
        let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 18.0), Sense::hover());
        paint_skeleton(ui, Rect::from_min_size(rect.min + Vec2::new(0.0, 3.0), Vec2::new(w, 12.0)), 6);
    }
}

/// Skeleton shaped like `media_card`: art plus a title and subtitle line.
pub fn skeleton_card(ui: &mut Ui, art_size: Vec2) {
    ui.vertical(|ui| {
        ui.set_width(art_size.x);
        let (rect, _) = ui.allocate_exact_size(art_size + Vec2::new(0.0, 44.0), Sense::hover());
        paint_skeleton(ui, Rect::from_min_size(rect.min, art_size), shape::LARGE_INCREASED);
        paint_skeleton(ui, Rect::from_min_size(rect.min + Vec2::new(0.0, art_size.y + 10.0), Vec2::new(art_size.x * 0.8, 12.0)), 6);
        paint_skeleton(ui, Rect::from_min_size(rect.min + Vec2::new(0.0, art_size.y + 30.0), Vec2::new(art_size.x * 0.5, 10.0)), 5);
    });
}

#[cfg(test)]
mod grain_tests {
    use egui::{Rect, pos2};

    #[test]
    fn grain_goes_around_holes() {
        let full = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 100.0));
        let hole = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 60.0));
        assert_eq!(super::around(full, &[hole]), vec![Rect::from_min_max(pos2(0.0, 60.0), pos2(100.0, 100.0))]);
        let mid = Rect::from_min_max(pos2(10.0, 10.0), pos2(20.0, 20.0));
        let area: f32 = super::around(full, &[mid]).iter().map(|r| r.area()).sum();
        assert_eq!(area, 100.0 * 100.0 - 100.0);
        assert_eq!(super::around(full, &[]), vec![full]);
    }
}
