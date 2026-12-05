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
    SkipPrevious,
    More,
    ChevronRight,
    ChevronDown,
    Add,
    Close,
    ArrowBack,
    Grid,
    /// Three rows, the list counterpart of `Grid`.
    List,
    Star,
    Calendar,
    Check,
    Download,
    /// Sliders, for settings such as video quality.
    Tune,
    VolumeUp,
    VolumeOff,
    Replay10,
    Forward10,
    Fullscreen,
    FullscreenExit,
    /// Castella mark: a ring with a play triangle.
    Logo,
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
        Icon::SkipPrevious => {
            p.add(Shape::convex_polygon(pts(&[(21.0, 5.0), (12.0, 12.0), (21.0, 19.0)]), color, Stroke::NONE));
            p.add(Shape::convex_polygon(pts(&[(12.0, 5.0), (3.0, 12.0), (12.0, 19.0)]), color, Stroke::NONE));
        }
        Icon::More => {
            for x in [6.0, 12.0, 18.0] {
                p.circle_filled(at(x, 12.0), 1.8 * k, color);
            }
        }
        Icon::ChevronRight => {
            p.line(pts(&[(9.0, 5.0), (16.0, 12.0), (9.0, 19.0)]), st);
        }
        Icon::Logo => {
            p.circle_stroke(at(12.0, 12.0), 9.5 * k, Stroke::new(2.5 * k, color));
            p.add(Shape::convex_polygon(pts(&[(9.5, 7.5), (17.0, 12.0), (9.5, 16.5)]), color, Stroke::NONE));
        }
        Icon::ChevronDown => {
            p.line(pts(&[(5.0, 9.0), (12.0, 16.0), (19.0, 9.0)]), st);
        }
        Icon::Close => {
            p.line_segment([at(6.0, 6.0), at(18.0, 18.0)], st);
            p.line_segment([at(18.0, 6.0), at(6.0, 18.0)], st);
        }
        Icon::ArrowBack => {
            p.line_segment([at(4.5, 12.0), at(20.0, 12.0)], st);
            p.line(pts(&[(11.0, 5.0), (4.0, 12.0), (11.0, 19.0)]), st);
        }
        Icon::List => {
            for y in [6.0, 12.0, 18.0] {
                p.line_segment([at(4.0, y), at(20.0, y)], st);
            }
        }
        Icon::Grid => {
            p.rect_stroke(Rect::from_min_max(at(3.5, 3.5), at(20.5, 20.5)), 2.0 * k, st, egui::StrokeKind::Middle);
            for t in [9.2, 14.8] {
                p.line_segment([at(t, 3.5), at(t, 20.5)], st);
                p.line_segment([at(3.5, t), at(20.5, t)], st);
            }
        }
        Icon::Star => {
            let star = (0..10)
                .map(|i| {
                    let a = std::f32::consts::PI * (i as f32 / 5.0 - 0.5);
                    let r = if i % 2 == 0 { 10.0 } else { 4.2 };
                    at(12.0 + r * a.cos(), 12.5 + r * a.sin())
                })
                .collect::<Vec<_>>();
            // Concave: fan from the center so each triangle is convex.
            for i in 0..10 {
                p.add(Shape::convex_polygon(vec![at(12.0, 12.5), star[i], star[(i + 1) % 10]], color, Stroke::NONE));
            }
        }
        Icon::Calendar => {
            p.rect_stroke(Rect::from_min_max(at(3.5, 5.0), at(20.5, 20.5)), 3.0 * k, st, egui::StrokeKind::Middle);
            p.line_segment([at(3.5, 10.0), at(20.5, 10.0)], st);
            p.line_segment([at(8.0, 2.5), at(8.0, 6.5)], st);
            p.line_segment([at(16.0, 2.5), at(16.0, 6.5)], st);
        }
        Icon::VolumeUp | Icon::VolumeOff => {
            p.add(Shape::convex_polygon(pts(&[(3.5, 9.0), (7.5, 9.0), (12.5, 4.5), (12.5, 19.5), (7.5, 15.0), (3.5, 15.0)]), color, Stroke::NONE));
            if icon == Icon::VolumeUp {
                for (r, span) in [(4.0f32, 0.9f32), (7.5, 0.85)] {
                    let arc = (0..=10).map(|i| {
                        let a = -span + 2.0 * span * i as f32 / 10.0;
                        at(12.5 + r * a.cos(), 12.0 + r * a.sin())
                    }).collect();
                    p.line(arc, st);
                }
            } else {
                p.line_segment([at(16.0, 9.0), at(21.0, 15.0)], st);
                p.line_segment([at(21.0, 9.0), at(16.0, 15.0)], st);
            }
        }
        Icon::Tune => {
            for (y, knob) in [(6.0, 15.0), (12.0, 8.0), (18.0, 13.0)] {
                p.line_segment([at(3.5, y), at(20.5, y)], st);
                p.circle_filled(at(knob, y), 2.6 * k, color);
            }
        }
        Icon::Download => {
            p.line_segment([at(12.0, 3.5), at(12.0, 15.0)], st);
            p.line(pts(&[(6.5, 10.0), (12.0, 15.5), (17.5, 10.0)]), st);
            p.line(pts(&[(4.0, 16.0), (4.0, 20.0), (20.0, 20.0), (20.0, 16.0)]), st);
        }
        Icon::Check => {
            p.line(pts(&[(4.5, 12.5), (9.5, 17.5), (19.5, 7.0)]), st);
        }
        Icon::Replay10 | Icon::Forward10 => {
            // Circular arrow (open at the top) with "10" inside; mirrored for forward.
            let dir = if icon == Icon::Forward10 { -1.0 } else { 1.0 };
            let arc = (0..=20)
                .map(|i| {
                    let a = std::f32::consts::PI * (-0.5 - dir * (0.25 + 1.5 * i as f32 / 20.0));
                    at(12.0 + 9.0 * a.cos(), 13.0 + 9.0 * a.sin())
                })
                .collect::<Vec<_>>();
            p.line(arc, st);
            let tip = at(12.0 - dir * 6.4, 6.6);
            let head = [tip, at(12.0 - dir * 2.0, 4.0), at(12.0 - dir * 2.0, 9.2)];
            p.add(Shape::convex_polygon(head.to_vec(), color, Stroke::NONE));
            p.text(at(12.0, 13.5), egui::Align2::CENTER_CENTER, "10", egui::FontId::proportional(8.0 * k), color);
        }
        Icon::Fullscreen | Icon::FullscreenExit => {
            let out = icon == Icon::Fullscreen;
            for (cx, cy) in [(4.0, 4.0), (20.0, 4.0), (20.0, 20.0), (4.0, 20.0)] {
                let (dx, dy) = (if cx < 12.0 { 1.0 } else { -1.0 }, if cy < 12.0 { 1.0 } else { -1.0 });
                let corner = if out { (cx, cy) } else { (cx + dx * 5.0, cy + dy * 5.0) };
                let (x, y) = corner;
                let (sx, sy) = if out { (dx, dy) } else { (-dx, -dy) };
                p.line(pts(&[(x + sx * 5.0, y), (x, y), (x, y + sy * 5.0)]), st);
            }
        }
        Icon::Add => {
            p.line_segment([at(12.0, 5.0), at(12.0, 19.0)], st);
            p.line_segment([at(5.0, 12.0), at(19.0, 12.0)], st);
        }
    }
}
