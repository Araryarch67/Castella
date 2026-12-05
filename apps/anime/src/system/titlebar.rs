//! Custom window chrome (native decorations are off): an M3 title bar with drag-to-move,
//! double-click to maximize, a back button, a breadcrumb and borderless window controls, plus edge resizing.

use castella::theme::c;
use castella::*;
use eframe::egui::{self, Color32, CursorIcon, Rect, ResizeDirection, Sense, Stroke, Ui, Vec2, ViewportCommand, pos2, vec2};

pub const HEIGHT: f32 = 40.0;

/// First launch placement: eframe centres the window before it knows the monitor, so on a
/// scaled screen smaller than the default size it ends up clamped into the top-left corner.
/// Once the monitor size is known, fit the window to it and centre it. Returns true when done.
pub fn center(ctx: &egui::Context) -> bool {
    let Some(monitor) = ctx.input(|i| i.viewport().monitor_size) else { return false };
    let size = vec2(1280.0, 800.0).min(monitor * 0.85);
    ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
    ctx.send_viewport_cmd(ViewportCommand::OuterPosition(((monitor - size) / 2.0).to_pos2()));
    true
}

/// Draws the bar as a top panel: back (when there is somewhere to go), a quiet breadcrumb
/// "Castella / page", and borderless window controls. Returns true when back was pressed.
pub fn show(ui: &mut Ui, page: &str, can_back: bool) -> bool {
    let mut back = false;
    egui::Panel::top("title-bar").exact_size(HEIGHT).resizable(false).show_separator_line(false).frame(egui::Frame::new().fill(ui.visuals().panel_fill)).show(ui, |ui| {
        let s = M3Theme::scheme(ui);
        let bar = ui.max_rect();
        let ctx = ui.ctx().clone();
        let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let cy = bar.center().y;

        // The empty bar moves the window; controls drawn on top take their own clicks.
        let drag = ui.interact(bar, ui.scope_id().with("drag"), Sense::click_and_drag());
        if drag.drag_started() {
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        }
        if drag.double_clicked() {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
        }

        // Back slides in from the left when available, pushing the breadcrumb over.
        let shown = ctx.animate_bool_with_time(ui.scope_id().with("back"), can_back, 0.2);
        let mut x = bar.left() + 16.0;
        if shown > 0.01 {
            let r = Rect::from_center_size(pos2(bar.left() + 8.0 + 14.0 * shown, cy), Vec2::splat(28.0));
            let resp = ui.interact(r, ui.scope_id().with("back-btn"), Sense::click()).on_hover_text("Kembali");
            if resp.hovered() {
                ui.painter().circle_filled(r.center(), 14.0, c(s.on_surface).gamma_multiply(state::HOVER));
            }
            paint_icon(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(18.0)), Icon::ArrowBack, c(s.on_surface).gamma_multiply(shown));
            back = can_back && resp.clicked();
            x += 28.0 * shown;
        }
        if let Some(logo) = super::logo(&ctx) {
            let r = Rect::from_min_size(pos2(x, cy - 10.0), Vec2::splat(20.0));
            egui::Image::new(&logo).corner_radius(5).paint_at(ui, r);
            x += 28.0;
        }
        let brand = ui.painter().text(pos2(x, cy), egui::Align2::LEFT_CENTER, "Castella", egui::FontId::new(13.0, weight_family(BOLD)), c(s.on_surface));
        if !page.is_empty() {
            let quiet = c(s.on_surface_variant).gamma_multiply(0.8);
            let slash =
                ui.painter().text(pos2(brand.right() + 10.0, cy), egui::Align2::LEFT_CENTER, "/", egui::FontId::new(13.0, weight_family(REGULAR)), quiet.gamma_multiply(0.6));
            ui.painter().text(pos2(slash.right() + 10.0, cy), egui::Align2::LEFT_CENTER, page, egui::FontId::new(13.0, weight_family(MEDIUM)), quiet);
        }

        // Borderless caption buttons: a soft circle only on hover, close turns error red.
        let size = 28.0;
        let kinds = [Glyph::Minimize, if maximized { Glyph::Restore } else { Glyph::Maximize }, Glyph::Close];
        for (i, glyph) in kinds.into_iter().enumerate() {
            let center = pos2(bar.right() - 20.0 - (2 - i) as f32 * (size + 8.0), cy);
            let r = Rect::from_center_size(center, Vec2::splat(size));
            let resp = ui.interact(r, ui.scope_id().with(("window", i)), Sense::click());
            let close = matches!(glyph, Glyph::Close);
            let hover = ctx.animate_bool_with_time(resp.id, resp.hovered(), 0.12);
            if hover > 0.0 {
                let fill = if close { c(s.error).gamma_multiply(hover) } else { c(s.on_surface).gamma_multiply(state::HOVER * hover) };
                ui.painter().circle_filled(center, size / 2.0 * (0.8 + 0.2 * hover), fill);
            }
            let rest = c(s.on_surface_variant);
            let fg = if close { rest.lerp_to_gamma(c(s.on_error), hover) } else { rest.lerp_to_gamma(c(s.on_surface), hover) };
            paint_glyph(ui.painter(), center, glyph, fg);
            if resp.clicked() {
                ctx.send_viewport_cmd(match glyph {
                    Glyph::Minimize => ViewportCommand::Minimized(true),
                    Glyph::Maximize | Glyph::Restore => ViewportCommand::Maximized(!maximized),
                    Glyph::Close => ViewportCommand::Close,
                });
            }
        }
        grain(ui, bar);
    });
    back
}

#[derive(Clone, Copy)]
enum Glyph {
    Minimize,
    Maximize,
    Restore,
    Close,
}

/// Thin 9px line glyphs, like native caption buttons.
fn paint_glyph(p: &egui::Painter, at: egui::Pos2, glyph: Glyph, color: Color32) {
    let st = Stroke::new(1.1, color);
    let h = 4.5;
    match glyph {
        Glyph::Minimize => {
            p.line_segment([pos2(at.x - h, at.y), pos2(at.x + h, at.y)], st);
        }
        Glyph::Maximize => {
            p.rect_stroke(Rect::from_center_size(at, Vec2::splat(h * 2.0)), 2, st, egui::StrokeKind::Middle);
        }
        Glyph::Restore => {
            let front = Rect::from_center_size(at + vec2(-1.5, 1.5), Vec2::splat(h * 1.6));
            p.rect_stroke(front, 2, st, egui::StrokeKind::Middle);
            // Back square: only the parts not hidden by the front one.
            let (l, t, r) = (front.left() + 3.0, front.top() - 3.0, front.right() + 3.0);
            p.line_segment([pos2(l, front.top()), pos2(l, t)], st);
            p.line_segment([pos2(l, t), pos2(r, t)], st);
            p.line_segment([pos2(r, t), pos2(r, front.bottom() - 3.0)], st);
            p.line_segment([pos2(r, front.bottom() - 3.0), pos2(front.right(), front.bottom() - 3.0)], st);
        }
        Glyph::Close => {
            p.line_segment([pos2(at.x - h, at.y - h), pos2(at.x + h, at.y + h)], st);
            p.line_segment([pos2(at.x - h, at.y + h), pos2(at.x + h, at.y - h)], st);
        }
    }
}

/// Without native decorations the window needs its own resize handles: thin strips along each
/// edge and corner that set the cursor and hand the drag to the OS.
pub fn resize_edges(ctx: &egui::Context) {
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)) {
        return;
    }
    let r = ctx.content_rect();
    let (e, k) = (5.0, 12.0);
    let handles = [
        (Rect::from_min_max(pos2(r.left() + k, r.top()), pos2(r.right() - k, r.top() + e)), ResizeDirection::North, CursorIcon::ResizeVertical),
        (Rect::from_min_max(pos2(r.left() + k, r.bottom() - e), pos2(r.right() - k, r.bottom())), ResizeDirection::South, CursorIcon::ResizeVertical),
        (Rect::from_min_max(pos2(r.left(), r.top() + k), pos2(r.left() + e, r.bottom() - k)), ResizeDirection::West, CursorIcon::ResizeHorizontal),
        (Rect::from_min_max(pos2(r.right() - e, r.top() + k), pos2(r.right(), r.bottom() - k)), ResizeDirection::East, CursorIcon::ResizeHorizontal),
        (Rect::from_min_size(r.min, Vec2::splat(k)), ResizeDirection::NorthWest, CursorIcon::ResizeNwSe),
        (Rect::from_min_size(pos2(r.right() - k, r.top()), Vec2::splat(k)), ResizeDirection::NorthEast, CursorIcon::ResizeNeSw),
        (Rect::from_min_size(pos2(r.left(), r.bottom() - k), Vec2::splat(k)), ResizeDirection::SouthWest, CursorIcon::ResizeNeSw),
        (Rect::from_min_size(r.max - Vec2::splat(k), Vec2::splat(k)), ResizeDirection::SouthEast, CursorIcon::ResizeNwSe),
    ];
    egui::Area::new(egui::Id::unique("resize-edges")).order(egui::Order::Foreground).fixed_pos(r.min).interactable(true).show(ctx, |ui| {
        for (i, (rect, dir, cursor)) in handles.into_iter().enumerate() {
            let resp = ui.interact(rect, ui.scope_id().with(("edge", i)), Sense::drag());
            if resp.hovered() || resp.dragged() {
                ctx.set_cursor_icon(cursor);
            }
            if resp.drag_started() {
                ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
            }
        }
    });
}
