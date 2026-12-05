//! Castella: a Material 3 (Material You) design system for egui.
//!
//! ```ignore
//! castella::M3Theme::from_seed(0x6750A4).apply(ctx);
//! castella::button(ui, castella::ButtonKind::Filled, "Save");
//! ```

pub mod icons;
pub mod mobile;
pub mod theme;
pub mod widgets;

pub use theme::{shape, state, type_style, weight_family, M3Theme, Variant, BOLD, MEDIUM, REGULAR, TYPE_SCALE};
pub use icons::{paint_icon, Icon};
pub use mobile::*;
pub use widgets::*;

#[cfg(test)]
mod tests {
    use super::*;

    fn lum(c: egui::Color32) -> f32 {
        let f = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
    }
    fn contrast(a: material_colors::color::Rgb, b: material_colors::color::Rgb) -> f32 {
        let (x, y) = (lum(theme::c(a)), lum(theme::c(b)));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn dynamic_schemes_meet_aa_contrast() {
        for seed in [0x6750A4, 0xFF0000, 0x00AA55, 0x0061A4, 0xFFD600] {
            let t = M3Theme::from_seed(seed);
            for s in [&t.light, &t.dark] {
                assert!(contrast(s.primary, s.on_primary) >= 4.5, "seed {seed:06x}");
                assert!(contrast(s.surface, s.on_surface) >= 4.5, "seed {seed:06x}");
                assert!(contrast(s.secondary_container, s.on_secondary_container) >= 4.5);
            }
            assert!(lum(theme::c(t.light.surface)) > lum(theme::c(t.dark.surface)));
        }
    }

    #[test]
    fn apply_installs_both_styles() {
        let ctx = egui::Context::default();
        let t = M3Theme::from_seed(0x0061A4);
        t.apply(&ctx);
        assert_eq!(ctx.style_of(egui::Theme::Dark).visuals.panel_fill, theme::c(t.dark.surface));
        assert_eq!(ctx.style_of(egui::Theme::Light).visuals.panel_fill, theme::c(t.light.surface));
        assert!(ctx.style_of(egui::Theme::Light).text_styles.contains_key(&type_style("displayLarge")));
    }

    #[test]
    fn mobile_components_lay_out_headless() {
        let ctx = egui::Context::default();
        M3Theme::from_seed(0x8C4A60).apply(&ctx);
        let mut tab = 0;
        let mut playing = false;
        let mut card_rect = egui::Rect::NOTHING;
        let mut out = ctx.run_ui(Default::default(), |ui| {
            hero(ui, None, "Lanjutkan", "Judul", "Tonton", 24.0);
            section_header(ui, "Judul bagian", Some("Overline"));
            card_rect = media_card(ui, None, "Judul yang sangat panjang sekali", "Sub", egui::vec2(128.0, 192.0)).rect;
            card_progress(ui, card_rect, 1.5);
            list_item(ui, Some(1), None, "Judul", "Sub");
            mini_player(ui, None, "Judul", "Sub", &mut playing, Some(0.3));
            floating_nav_bar(ui, &mut tab, &[Icon::Home, Icon::Search]);
        });
        out.textures_delta.clear(); // no renderer in tests
        assert_eq!(card_rect.size(), egui::vec2(128.0, 192.0));
    }

    #[test]
    fn overlay_buttons_do_not_break_stacking() {
        let ctx = egui::Context::default();
        M3Theme::from_seed(0x8C4A60).apply(&ctx);
        let mut text = String::new();
        let (mut rows, mut field, mut after) = (Vec::new(), egui::Rect::NOTHING, egui::Rect::NOTHING);
        let mut out = ctx.run_ui(Default::default(), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for _ in 0..3 {
                rows.push(list_item(ui, Some(1), None, "Judul", "Sub").row.rect);
            }
            let top = ui.cursor().min.y;
            search_field(ui, &mut text, "Cari");
            field = egui::Rect::from_min_max(egui::pos2(0.0, top), egui::pos2(1.0, ui.cursor().min.y));
            after = ui.label("next").rect;
        });
        out.textures_delta.clear();
        for w in rows.windows(2) {
            assert_eq!(w[1].top(), w[0].bottom(), "list rows must stack without overlap");
        }
        assert_eq!(field.height(), 56.0);
        assert!(after.top() >= field.bottom());
    }

    #[test]
    fn cover_uv_crops_without_stretching() {
        let uv = cover_uv(egui::vec2(200.0, 300.0), egui::vec2(100.0, 100.0)); // portrait into square
        assert!((uv.width() - 1.0).abs() < 1e-4 && (uv.height() - 2.0 / 3.0).abs() < 1e-4);
        let uv = cover_uv(egui::vec2(400.0, 200.0), egui::vec2(100.0, 100.0)); // landscape into square
        assert!((uv.width() - 0.5).abs() < 1e-4 && (uv.height() - 1.0).abs() < 1e-4);
        assert_eq!(uv.center(), egui::pos2(0.5, 0.5));
    }
}
