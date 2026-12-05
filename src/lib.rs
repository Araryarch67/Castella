//! Castella: a Material 3 (Material You) design system for egui.
//!
//! ```ignore
//! castella::M3Theme::from_seed(0x6750A4).apply(ctx);
//! castella::button(ui, castella::ButtonKind::Filled, "Save");
//! ```

pub mod theme;
pub mod widgets;

pub use theme::{shape, state, type_style, M3Theme, TYPE_SCALE};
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
}
