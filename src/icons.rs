//! Vector icons drawn with the painter on a 24x24 grid (no font or image assets needed).

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Home,
    Search,
    Library,
    Person,
    Play,
    Pause,
    SkipNext,
    More,
    ChevronRight,
    Add,
}

/// Paint `icon` scaled to fit `rect`.
pub fn paint_icon(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let k = rect.width().min(rect.height()) / 24.0;
    let o = rect.center() - egui::vec2(12.0, 12.0) * k;
    let at = |x: f32, y: f32| -> Pos2 { o + egui::vec2(x, y) * k };
    let st = Stroke::new(2.0 * k, color);
    let pts = |v: &[(f32, f32)]| v.iter().map(|&(x, y)| at(x, y)).collect::<Vec<_>>();
    match icon {
        Icon::Home => {
            p.add(Shape::closed_line(pts(&[(4.0, 10.0), (12.0, 3.5), (20.0, 10.0), (20.0, 20.0), (4.0, 20.0)]), st));
        }
        Icon::Search => {
            p.circle_stroke(at(10.5, 10.5), 6.5 * k, st);
            p.line_segment([at(15.3, 15.3), at(20.5, 20.5)], st);
        }
        Icon::Library => {
            p.rect_stroke(Rect::from_min_max(at(3.0, 3.0), at(21.0, 21.0)), 4.0 * k, st, egui::StrokeKind::Middle);
            p.circle_filled(at(10.0, 16.0), 2.5 * k, color);
            p.line(pts(&[(12.0, 16.0), (12.0, 7.5), (16.5, 7.5)]), st);
        }
        Icon::Person => {
            p.circle_stroke(at(12.0, 8.0), 4.0 * k, st);
            let body = (0..=12)
                .map(|i| {
                    let a = std::f32::consts::PI * (1.0 + i as f32 / 12.0);
                    at(12.0 + 8.0 * a.cos(), 21.0 + 6.0 * a.sin())
                })
                .collect();
            p.line(body, st);
        }
        Icon::Play => {
            p.add(Shape::convex_polygon(pts(&[(7.0, 4.0), (20.0, 12.0), (7.0, 20.0)]), color, Stroke::NONE));
        }
        Icon::Pause => {
            p.rect_filled(Rect::from_min_max(at(6.0, 4.0), at(10.0, 20.0)), k, color);
            p.rect_filled(Rect::from_min_max(at(14.0, 4.0), at(18.0, 20.0)), k, color);
        }
        Icon::SkipNext => {
            p.add(Shape::convex_polygon(pts(&[(3.0, 5.0), (12.0, 12.0), (3.0, 19.0)]), color, Stroke::NONE));
            p.add(Shape::convex_polygon(pts(&[(12.0, 5.0), (21.0, 12.0), (12.0, 19.0)]), color, Stroke::NONE));
        }
        Icon::More => {
            for x in [6.0, 12.0, 18.0] {
                p.circle_filled(at(x, 12.0), 1.8 * k, color);
            }
        }
        Icon::ChevronRight => {
            p.line(pts(&[(9.0, 5.0), (16.0, 12.0), (9.0, 19.0)]), st);
        }
        Icon::Add => {
            p.line_segment([at(12.0, 5.0), at(12.0, 19.0)], st);
            p.line_segment([at(5.0, 12.0), at(19.0, 12.0)], st);
        }
    }
}
