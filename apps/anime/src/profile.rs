//! Profile page. Geometry measured from the reference screenshot (390dp wide).

use castella::theme::c;
use castella::*;
use eframe::egui::{
    self, Color32, CornerRadius, FontId, Galley, Painter, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, Vec2,
    epaint::TextShape, pos2, vec2,
};
use std::sync::Arc;

pub struct User<'a> {
    pub name: &'a str,
    pub id: &'a str,
    pub joined: &'a str,
}

/// Card tilt, clockwise.
const TILT: f32 = 0.045;

pub fn page(ui: &mut Ui, user: &User, side: f32) {
    header(ui, user);
    ui.add_space(14.0);
    egui::Frame::new().inner_margin(egui::Margin::symmetric(side as i8, 0)).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 14.0;
        stats(ui);
        version(ui);
    });
}

fn galley(ui: &Ui, text: &str, font: FontId, color: Color32) -> Arc<Galley> {
    ui.painter().layout_no_wrap(text.to_owned(), font, color)
}

fn rotate(p: Pos2, center: Pos2, angle: f32) -> Pos2 {
    let (s, c) = angle.sin_cos();
    let d = p - center;
    center + vec2(d.x * c - d.y * s, d.x * s + d.y * c)
}

/// Rounded rectangle outline, rotated by `angle` around the rect's center.
fn rotated_rounded_rect(rect: Rect, r: f32, angle: f32) -> Vec<Pos2> {
    let corners = [
        (pos2(rect.right() - r, rect.top() + r), -90.0f32),
        (pos2(rect.right() - r, rect.bottom() - r), 0.0),
        (pos2(rect.left() + r, rect.bottom() - r), 90.0),
        (pos2(rect.left() + r, rect.top() + r), 180.0),
    ];
    corners
        .iter()
        .flat_map(|&(c, start)| {
            (0..=6).map(move |i| {
                let a = (start + 15.0 * i as f32).to_radians();
                c + vec2(a.cos(), a.sin()) * r
            })
        })
        .map(|p| rotate(p, rect.center(), angle))
        .collect()
}

/// Text drawn rotated around the card center, positioned at `offset` from the unrotated card's top-left.
fn card_text(p: &Painter, card: Rect, offset: Vec2, g: Arc<Galley>) {
    let pos = rotate(card.min + offset, card.center(), TILT);
    p.add(TextShape::new(pos, g, Color32::PLACEHOLDER).with_angle(TILT));
}

/// Full-bleed dotted panel with the greeting and a tilted ID card running off the right edge.
fn header(ui: &mut Ui, user: &User) {
    let s = M3Theme::scheme(ui);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 400.0), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, CornerRadius { nw: 0, ne: 0, sw: 30, se: 30 }, c(s.surface_container_low));
    let dot = c(s.outline_variant).gamma_multiply(0.6);
    let mut y = rect.top() + 10.0;
    while y < rect.bottom() - 6.0 {
        let mut x = rect.left() + 10.0;
        while x < rect.right() {
            p.circle_filled(pos2(x, y), 0.9, dot);
            x += 16.0;
        }
        y += 16.0;
    }

    // Huge faded word running down the right edge, behind the card.
    let big = galley(ui, "PROFIL", FontId::new(150.0, weight_family(BOLD)), c(s.surface_container_highest).gamma_multiply(0.7));
    p.add(TextShape::new(pos2(rect.right() + 4.0, rect.top() + 6.0), big, Color32::PLACEHOLDER).with_angle(std::f32::consts::FRAC_PI_2));

    let hello = galley(ui, &format!("Halo lagi, {}!", user.name), FontId::new(24.0, weight_family(BOLD)), c(s.on_surface));
    p.galley(rect.min + vec2(38.0, 100.0), hello, Color32::PLACEHOLDER);

    // The card: body plus a darker vertical strip at its right end, tilted as one piece.
    let card = Rect::from_min_size(rect.min + vec2(46.0, 186.0), vec2(300.0, 160.0));
    let strip = Rect::from_min_max(pos2(card.right() - 30.0, card.top()), card.max);
    let shadow = rotated_rounded_rect(card.translate(vec2(0.0, 8.0)), 18.0, TILT);
    p.add(Shape::convex_polygon(shadow, Color32::from_black_alpha(90), Stroke::NONE));
    p.add(Shape::convex_polygon(rotated_rounded_rect(card, 18.0, TILT), c(s.surface_container_high), Stroke::NONE));
    let strip_pts = [strip.left_top(), strip.right_top(), strip.right_bottom(), strip.left_bottom()].map(|q| rotate(q, card.center(), TILT));
    p.add(Shape::convex_polygon(strip_pts.to_vec(), c(s.surface_container_lowest), Stroke::NONE));

    let weak = c(s.on_surface_variant);
    let mono = FontId::monospace(12.0);
    card_text(&p, card, vec2(20.0, 22.0), galley(ui, &format!("PROFIL {}", user.id), mono.clone(), weak));
    p.circle_filled(rotate(card.min + vec2(66.0, 96.0), card.center(), TILT), 44.0, c(s.surface_container_highest));
    card_text(&p, card, vec2(128.0, 66.0), galley(ui, "KARTU ID", mono, weak));
    card_text(&p, card, vec2(128.0, 82.0), galley(ui, user.name, FontId::new(26.0, weight_family(BOLD)), c(s.on_surface)));
    card_text(&p, card, vec2(128.0, 116.0), galley(ui, &format!("bergabung {}", user.joined), FontId::new(12.0, weight_family(MEDIUM)), c(s.on_surface)));
    let strip_text = galley(ui, &format!("-  KARTU {}  -", user.name.to_uppercase()), FontId::new(13.0, weight_family(BOLD)), weak);
    let strip_pos = rotate(pos2(strip.center().x + 7.0, strip.top() + 14.0), card.center(), TILT);
    p.add(TextShape::new(strip_pos, strip_text, Color32::PLACEHOLDER).with_angle(TILT + std::f32::consts::FRAC_PI_2));

    paint_icon(&p, Rect::from_center_size(pos2(rect.center().x, rect.bottom() - 22.0), Vec2::splat(20.0)), Icon::ChevronDown, weak);
}

/// Big number with a small unit sharing its baseline, e.g. "26" + "m".
fn number_with_unit(ui: &mut Ui, n: &str, unit: &str) {
    let s = M3Theme::scheme(ui);
    let num = galley(ui, n, FontId::new(64.0, weight_family(BOLD)), c(s.on_surface));
    let u = galley(ui, unit, FontId::new(26.0, weight_family(BOLD)), c(s.on_surface));
    let (rect, _) = ui.allocate_exact_size(vec2(num.size().x + 2.0 + u.size().x, num.size().y), Sense::hover());
    // Both rows' baselines are at a fixed fraction of their height for one font; align bottoms then nudge.
    let num_base = rect.top() + num.rows[0].row.height() * 0.8;
    let u_top = num_base - u.rows[0].row.height() * 0.8;
    let p = ui.painter();
    p.galley(rect.min, num.clone(), Color32::PLACEHOLDER);
    p.galley(pos2(rect.left() + num.size().x + 2.0, u_top), u, Color32::PLACEHOLDER);
}

fn stats(ui: &mut Ui) {
    let weak = ui.visuals().weak_text_color();
    panel(ui, |ui| {
        ui.horizontal(|ui| {
            number_with_unit(ui, "12", "j");
            let (r, _) = ui.allocate_exact_size(vec2(17.0, 56.0), Sense::hover());
            ui.painter().vline(r.center().x, r.y_range(), Stroke::new(1.0, weak.gamma_multiply(0.5)));
            number_with_unit(ui, "26", "m");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                ui.label(RichText::new("Total waktu\n     nonton").monospace().size(15.0).color(weak));
            });
        });
        ui.add_space(4.0);
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
        ui.painter().hline(line.x_range(), line.center().y, Stroke::new(1.0, weak.gamma_multiply(0.35)));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Lihat statistik").text_style(type_style("titleMedium")).color(weak));
            let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            paint_icon(ui.painter(), r, Icon::ChevronRight, weak);
        });
    });
}

fn version(ui: &mut Ui) {
    let weak = ui.visuals().weak_text_color();
    panel(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new("Versi & tentang app").text_style(type_style("bodyLarge")).color(weak));
                ui.label(RichText::new(env!("CARGO_PKG_VERSION")).font(FontId::new(52.0, weight_family(BOLD))));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| pill_chip(ui, true, "Tentang app"));
        });
    });
}
