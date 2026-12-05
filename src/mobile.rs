//! Mobile-first components: media cards, list rows, mini player, floating nav.
//!
//! Art is an optional `TextureId`; without one a tonal placeholder is drawn.

use crate::icons::{paint_icon, Icon};
use crate::theme::{c, overlay, shape, state, type_style, M3Theme};
use egui::{
    Color32, CornerRadius, Label, Rect, Response, RichText, Sense, TextWrapMode, TextureId, Ui,
    Vec2, WidgetText,
};

fn paint_art(ui: &Ui, rect: Rect, art: Option<TextureId>, radius: u8) {
    match art {
        Some(id) => egui::Image::from_texture((id, rect.size())).corner_radius(radius).paint_at(ui, rect),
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
    let title_g = text(ui, title, "titleLarge", c(s.on_surface_variant), max_w);
    let over_g = overline.map(|o| text(ui, o, "bodyMedium", c(s.on_surface_variant), max_w));
    let over_h = over_g.as_ref().map_or(0.0, |g| g.size().y + 2.0);
    let size = Vec2::new(title_g.size().x + 28.0, over_h + title_g.size().y);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter();
    if let Some(g) = over_g {
        p.galley(rect.min, g, Color32::PLACEHOLDER);
    }
    let title_pos = rect.min + Vec2::new(0.0, over_h);
    let chev = Rect::from_min_size(title_pos + Vec2::new(title_g.size().x + 4.0, (title_g.size().y - 20.0) / 2.0), Vec2::splat(20.0));
    p.galley(title_pos, title_g, Color32::PLACEHOLDER);
    paint_icon(p, chev, Icon::ChevronRight, c(s.on_surface_variant));
    resp
}

/// Art card with title and subtitle underneath, for horizontal carousels.
/// `art_size`: square for albums, 2:3 for posters, 16:9 for episodes. The returned rect is the art.
pub fn media_card(ui: &mut Ui, art: Option<TextureId>, title: &str, subtitle: &str, art_size: Vec2) -> Response {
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

/// Full-bleed hero: the art as a dimmed backdrop fading into the surface, the art itself centred,
/// then overline, title and a tonal pill action button. Returns the button's response.
pub fn hero(ui: &mut Ui, art: Option<TextureId>, overline: &str, title: &str, action: &str, height: f32) -> Response {
    let s = M3Theme::scheme(ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    // shortcut: a dimmed, cropped backdrop plus scrim stands in for a blur, since egui cannot blur.
    if let Some(id) = art {
        let aspect = rect.width() / rect.height();
        let uv = if aspect > 1.0 {
            Rect::from_center_size(egui::pos2(0.5, 0.5), Vec2::new(1.0, 1.0 / aspect))
        } else {
            Rect::from_center_size(egui::pos2(0.5, 0.5), Vec2::new(aspect, 1.0))
        };
        ui.painter().image(id, rect, uv, Color32::from_gray(110));
    }
    let surface = c(s.surface);
    let mut mesh = egui::Mesh::default();
    let mid = rect.top() + rect.height() * 0.25;
    mesh.colored_vertex(egui::pos2(rect.left(), mid), Color32::TRANSPARENT);
    mesh.colored_vertex(egui::pos2(rect.right(), mid), Color32::TRANSPARENT);
    mesh.colored_vertex(rect.left_bottom(), surface);
    mesh.colored_vertex(rect.right_bottom(), surface);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    ui.painter().add(mesh);

    let side = (rect.width() * 0.58).min(rect.height() * 0.5);
    let art_rect = Rect::from_min_size(egui::pos2(rect.center().x - side / 2.0, rect.top() + rect.height() * 0.17), Vec2::splat(side));
    ui.painter().add(egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(120) }.as_shape(art_rect, CornerRadius::same(shape::EXTRA_SMALL)));
    paint_art(ui, art_rect, art, shape::EXTRA_SMALL);

    let pad = 20.0;
    let max_w = rect.width() - pad * 2.0;
    let over = text(ui, overline, "titleMedium", c(s.on_surface_variant), max_w);
    let t = text(ui, title, "headlineMedium", c(s.on_surface), max_w);
    let label = text(ui, action, "titleMedium", c(s.on_surface), max_w);
    let btn = Rect::from_min_size(egui::pos2(rect.left() + pad, rect.bottom() - 24.0 - 44.0), Vec2::new(16.0 + 22.0 + 10.0 + label.size().x + 24.0, 44.0));
    let t_pos = egui::pos2(rect.left() + pad, btn.top() - 16.0 - t.size().y);
    let p = ui.painter();
    p.galley(egui::pos2(t_pos.x, t_pos.y - over.size().y - 4.0), over, Color32::PLACEHOLDER);
    p.galley(t_pos, t, Color32::PLACEHOLDER);

    let resp = ui.interact(btn, ui.scope_id().with(("hero", title)), Sense::click());
    let fill = c(s.on_surface).gamma_multiply(0.22 + layer(&resp));
    let p = ui.painter();
    p.rect_filled(btn, shape::FULL, fill);
    let icon = Rect::from_min_size(egui::pos2(btn.left() + 16.0, btn.center().y - 11.0), Vec2::splat(22.0));
    paint_icon(p, icon, Icon::Play, c(s.on_surface));
    p.galley(egui::pos2(icon.right() + 10.0, btn.center().y - label.size().y / 2.0), label, Color32::PLACEHOLDER);
    resp
}

pub struct ListItemResponse {
    pub row: Response,
    pub more: Response,
}

/// Track row: optional rank number, 64dp art, title/subtitle, round "more" button.
pub fn list_item(ui: &mut Ui, rank: Option<usize>, art: Option<TextureId>, title: &str, subtitle: &str) -> ListItemResponse {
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
    let more = ui.put(more_rect, |ui: &mut Ui| icon_button(ui, Icon::More, 32.0));
    ListItemResponse { row, more }
}

pub struct MiniPlayerResponse {
    pub bar: Response,
    pub next: Response,
}

/// Floating mini player. Clicking play toggles `playing`.
pub fn mini_player(ui: &mut Ui, art: Option<TextureId>, title: &str, subtitle: &str, playing: &mut bool) -> MiniPlayerResponse {
    let s = M3Theme::scheme(ui);
    let (rect, bar) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 72.0), Sense::click());
    // shortcut: egui has no backdrop blur, so "glass" is a mostly opaque container; revisit if egui adds blur.
    let p = ui.painter();
    p.add(egui::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(90) }.as_shape(rect, CornerRadius::same(shape::EXTRA_LARGE)));
    p.rect_filled(rect, shape::EXTRA_LARGE, c(s.surface_container_high).gamma_multiply(0.94));
    let art_rect = Rect::from_min_size(rect.min + Vec2::splat(8.0), Vec2::splat(56.0));
    paint_art(ui, art_rect, art, shape::MEDIUM);

    let next_rect = Rect::from_center_size(egui::pos2(rect.right() - 32.0, rect.center().y), Vec2::splat(44.0));
    let play_rect = next_rect.translate(Vec2::new(-48.0, 0.0));
    let x = art_rect.right() + 16.0;
    let max_w = (play_rect.left() - 8.0 - x).max(0.0);
    let t = text(ui, title, "titleMedium", c(s.on_surface), max_w);
    let st = text(ui, subtitle, "bodyMedium", c(s.on_surface_variant), max_w);
    let top = rect.center().y - (t.size().y + st.size().y) / 2.0;
    p.galley(egui::pos2(x, top + t.size().y), st, Color32::PLACEHOLDER);
    p.galley(egui::pos2(x, top), t, Color32::PLACEHOLDER);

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
        paint_icon(p, Rect::from_center_size(r.center(), Vec2::splat(28.0)), icon, c(s.on_surface));
    }
    MiniPlayerResponse { bar, next }
}

/// Floating pill-shaped bottom navigation (M3 Expressive floating toolbar style).
pub fn floating_nav_bar(ui: &mut Ui, selected: &mut usize, icons: &[Icon]) {
    let s = M3Theme::scheme(ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 72.0), Sense::hover());
    let p = ui.painter();
    p.add(egui::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(90) }.as_shape(rect, CornerRadius::same(shape::FULL)));
    p.rect_filled(rect, shape::FULL, c(s.surface_container_high).gamma_multiply(0.94));
    let inner = rect.shrink(8.0);
    let w = inner.width() / icons.len().max(1) as f32;
    for (i, icon) in icons.iter().enumerate() {
        let cell = Rect::from_min_size(inner.min + Vec2::new(w * i as f32, 0.0), Vec2::new(w, inner.height()));
        let resp = ui.interact(cell, ui.scope_id().with(("m3fnav", i)), Sense::click());
        if resp.clicked() {
            *selected = i;
        }
        let on = *selected == i;
        let p = ui.painter();
        if on {
            p.rect_filled(cell, shape::FULL, overlay(c(s.surface_container_highest), c(s.on_surface), layer(&resp)));
        } else if layer(&resp) > 0.0 {
            p.rect_filled(cell, shape::FULL, c(s.on_surface).gamma_multiply(layer(&resp)));
        }
        let col = c(if on { s.on_surface } else { s.on_surface_variant });
        paint_icon(p, Rect::from_center_size(cell.center(), Vec2::splat(26.0)), *icon, col);
    }
}
