//! M3 tokens (color, type, shape, state) and how they map onto egui's `Style`.

use egui::{
    Color32, Context, CornerRadius, FontFamily, FontId, Id, Shadow, Stroke, Style, TextStyle,
    Theme, Ui, Visuals,
};
use material_colors::{color::Rgb, scheme::Scheme, theme::ThemeBuilder};

pub use material_colors::scheme::Scheme as ColorScheme;

/// M3 shape scale (dp).
pub mod shape {
    pub const NONE: u8 = 0;
    pub const EXTRA_SMALL: u8 = 4;
    pub const SMALL: u8 = 8;
    pub const MEDIUM: u8 = 12;
    pub const LARGE: u8 = 16;
    pub const EXTRA_LARGE: u8 = 28;
    /// egui clamps the radius to half the rect, so this gives a pill.
    pub const FULL: u8 = u8::MAX;
}

/// M3 state-layer opacities.
pub mod state {
    pub const HOVER: f32 = 0.08;
    pub const FOCUS: f32 = 0.10;
    pub const PRESSED: f32 = 0.10;
    pub const DISABLED_CONTENT: f32 = 0.38;
    pub const DISABLED_CONTAINER: f32 = 0.12;
}

/// M3 type scale: (name, size, line height). Use with [`type_style`].
pub const TYPE_SCALE: [(&str, f32); 15] = [
    ("displayLarge", 57.0),
    ("displayMedium", 45.0),
    ("displaySmall", 36.0),
    ("headlineLarge", 32.0),
    ("headlineMedium", 28.0),
    ("headlineSmall", 24.0),
    ("titleLarge", 22.0),
    ("titleMedium", 16.0),
    ("titleSmall", 14.0),
    ("bodyLarge", 16.0),
    ("bodyMedium", 14.0),
    ("bodySmall", 12.0),
    ("labelLarge", 14.0),
    ("labelMedium", 12.0),
    ("labelSmall", 11.0),
];

/// `TextStyle` for an M3 type role, e.g. `ui.label(RichText::new("Hi").text_style(type_style("headlineSmall")))`.
pub fn type_style(name: &str) -> TextStyle {
    TextStyle::Name(name.into())
}

pub fn c(rgb: Rgb) -> Color32 {
    Color32::from_rgb(rgb.red, rgb.green, rgb.blue)
}

/// Blend `layer` over `base` at `opacity`: how M3 draws hover/press state layers.
pub fn overlay(base: Color32, layer: Color32, opacity: f32) -> Color32 {
    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * opacity).round() as u8;
    Color32::from_rgba_unmultiplied(
        mix(base.r(), layer.r()),
        mix(base.g(), layer.g()),
        mix(base.b(), layer.b()),
        base.a().max((255.0 * opacity) as u8),
    )
}

#[derive(Clone)]
pub struct M3Theme {
    pub light: Scheme,
    pub dark: Scheme,
}

impl M3Theme {
    /// Material You dynamic color: a full light + dark scheme from one seed color (0xRRGGBB).
    pub fn from_seed(seed: u32) -> Self {
        let t = ThemeBuilder::with_source(Rgb::from_u32(seed)).build();
        Self { light: t.schemes.light, dark: t.schemes.dark }
    }

    /// Install both schemes into egui. egui then follows the OS light/dark setting.
    pub fn apply(&self, ctx: &Context) {
        ctx.data_mut(|d| d.insert_temp(Id::NULL, self.clone()));
        ctx.set_style_of(Theme::Light, style_for(&self.light, false));
        ctx.set_style_of(Theme::Dark, style_for(&self.dark, true));
    }

    /// The scheme matching what `ui` is currently drawn with. Falls back to the M3 baseline seed.
    pub fn scheme(ui: &Ui) -> Scheme {
        let t = ui
            .ctx()
            .data(|d| d.get_temp::<M3Theme>(Id::NULL))
            .unwrap_or_else(|| M3Theme::from_seed(0x6750A4));
        if ui.visuals().dark_mode { t.dark } else { t.light }
    }
}

fn style_for(s: &Scheme, dark: bool) -> Style {
    let mut style = Style::default();

    style.text_styles = TYPE_SCALE
        .iter()
        .map(|&(n, size)| (type_style(n), FontId::new(size, FontFamily::Proportional)))
        .chain([
            (TextStyle::Heading, FontId::proportional(22.0)), // titleLarge
            (TextStyle::Body, FontId::proportional(14.0)),    // bodyMedium
            (TextStyle::Button, FontId::proportional(14.0)),  // labelLarge
            (TextStyle::Small, FontId::proportional(12.0)),   // bodySmall
            (TextStyle::Monospace, FontId::monospace(14.0)),
        ])
        .collect();

    let sp = &mut style.spacing;
    sp.item_spacing = egui::vec2(8.0, 8.0);
    sp.button_padding = egui::vec2(16.0, 8.0);
    sp.interact_size.y = 40.0;
    sp.window_margin = egui::Margin::same(24);

    let mut v = if dark { Visuals::dark() } else { Visuals::light() };
    let on_surface = c(s.on_surface);
    v.override_text_color = Some(on_surface);
    v.panel_fill = c(s.surface);
    v.window_fill = c(s.surface_container_high);
    v.window_stroke = Stroke::NONE;
    v.window_corner_radius = CornerRadius::same(shape::EXTRA_LARGE);
    v.menu_corner_radius = CornerRadius::same(shape::EXTRA_SMALL);
    v.window_shadow = Shadow { offset: [0, 4], blur: 12, spread: 0, color: c(s.shadow).gamma_multiply(0.3) };
    v.popup_shadow = Shadow { offset: [0, 2], blur: 6, spread: 0, color: c(s.shadow).gamma_multiply(0.3) };
    v.faint_bg_color = c(s.surface_container_low);
    v.extreme_bg_color = c(s.surface_container_highest);
    v.hyperlink_color = c(s.primary);
    v.error_fg_color = c(s.error);
    v.warn_fg_color = c(s.tertiary);
    v.selection.bg_fill = c(s.primary).gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0, c(s.primary));
    v.slider_trailing_fill = true;

    let w = &mut v.widgets;
    let base = c(s.surface_container_highest);
    w.noninteractive.bg_fill = c(s.surface);
    w.noninteractive.weak_bg_fill = c(s.surface);
    w.noninteractive.bg_stroke = Stroke::new(1.0, c(s.outline_variant));
    w.noninteractive.fg_stroke = Stroke::new(1.0, on_surface);
    for (wv, layer) in [
        (&mut w.inactive, 0.0),
        (&mut w.hovered, state::HOVER),
        (&mut w.active, state::PRESSED),
        (&mut w.open, state::FOCUS),
    ] {
        wv.bg_fill = overlay(base, on_surface, layer);
        wv.weak_bg_fill = overlay(c(s.secondary_container), c(s.on_secondary_container), layer);
        wv.bg_stroke = Stroke::new(1.0, c(s.outline));
        wv.fg_stroke = Stroke::new(1.5, c(s.on_surface_variant));
        wv.corner_radius = CornerRadius::same(shape::SMALL);
        wv.expansion = 0.0;
    }
    w.inactive.bg_stroke = Stroke::NONE;
    w.hovered.fg_stroke.color = on_surface;
    w.active.fg_stroke = Stroke::new(2.0, c(s.primary));

    style.visuals = v;
    style
}
