//! Settings: a menu of sections, each opening its own sub-page (providers, about).

use castella::theme::c;
use castella::*;
use eframe::egui::{self, Align2, FontId, RichText, Sense, Ui, Vec2, pos2, vec2};

use crate::api::{AnimeSource, BASE, MANGA_PROVIDER, anime_source};

pub struct User<'a> {
    pub name: &'a str,
    pub joined: &'a str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sub {
    Providers,
    About,
}

impl Sub {
    pub fn title(self) -> &'static str {
        match self {
            Sub::Providers => "Provider",
            Sub::About => "Tentang",
        }
    }
}

/// The settings menu; returns the section the user opened.
pub fn page(ui: &mut Ui, user: &User) -> Option<Sub> {
    ui.add_space(56.0);
    page_header(ui, "Pengaturan");
    ui.add_space(12.0);
    profile_card(ui, user);
    ui.add_space(8.0);
    let providers = format!("Anime: {}  -  Manga: {}", anime_source().name(), MANGA_PROVIDER.0);
    let version = format!("Versi {}", env!("CARGO_PKG_VERSION"));
    let mut open = None;
    panel(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if row(ui, Icon::Library, Sub::Providers.title(), &providers, true).clicked() {
            open = Some(Sub::Providers);
        }
        if row(ui, Icon::Logo, Sub::About.title(), &version, true).clicked() {
            open = Some(Sub::About);
        }
    });
    open
}

/// A section's own page, under the same "Pengaturan" header style. Returns an anime provider
/// the user picked.
pub fn sub_page(ui: &mut Ui, sub: Sub) -> Option<AnimeSource> {
    ui.add_space(56.0);
    page_header(ui, sub.title());
    ui.add_space(12.0);
    match sub {
        Sub::Providers => providers(ui),
        Sub::About => {
            about(ui);
            None
        }
    }
}

/// Avatar initial, name and join date in one card.
fn profile_card(ui: &mut Ui, user: &User) {
    let s = M3Theme::scheme(ui);
    panel(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            let (r, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 32.0, c(s.surface_container_highest));
            let initial = user.name.chars().next().map(|ch| ch.to_uppercase().to_string()).unwrap_or_default();
            ui.painter().text(r.center(), Align2::CENTER_CENTER, initial, FontId::new(26.0, weight_family(BOLD)), c(s.on_surface));
            ui.vertical(|ui| {
                ui.add_space(8.0);
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(RichText::new(user.name).text_style(type_style("headlineSmall")));
                ui.label(RichText::new(format!("Bergabung {}", user.joined)).text_style(type_style("bodyMedium")).color(c(s.on_surface_variant)));
            });
        });
    });
}

/// Two-line list row: leading icon, title, supporting text, and a chevron when it opens a page.
fn row(ui: &mut Ui, icon: Icon, title: &str, sub: &str, chevron: bool) -> egui::Response {
    let s = M3Theme::scheme(ui);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, shape::SMALL, c(s.surface_container_high));
    }
    let p = ui.painter();
    paint_icon(p, egui::Rect::from_center_size(pos2(rect.left() + 24.0, rect.center().y), Vec2::splat(22.0)), icon, c(s.on_surface_variant));
    p.text(pos2(rect.left() + 56.0, rect.center().y - 1.0), Align2::LEFT_BOTTOM, title, type_style("titleMedium").resolve(ui.style()), c(s.on_surface));
    p.text(pos2(rect.left() + 56.0, rect.center().y + 1.0), Align2::LEFT_TOP, sub, type_style("bodyMedium").resolve(ui.style()), c(s.on_surface_variant));
    if chevron {
        paint_icon(p, egui::Rect::from_center_size(pos2(rect.right() - 20.0, rect.center().y), Vec2::splat(18.0)), Icon::ChevronRight, c(s.on_surface_variant));
    }
    if chevron { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
}

fn hint(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).text_style(type_style("bodyMedium")).color(ui.visuals().weak_text_color()));
}

/// Anime providers to pick from, then the manga provider; the active one is checked.
fn providers(ui: &mut Ui) -> Option<AnimeSource> {
    hint(ui, "Sumber tempat anime dan manga diambil. Semua lewat API Sanka Vollerei.");
    let label = |ui: &mut Ui, text: &str| {
        ui.add_space(8.0);
        ui.label(RichText::new(text).text_style(type_style("labelLarge")).color(ui.visuals().weak_text_color()));
    };
    let mut pick = None;
    label(ui, "Anime");
    panel(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for src in AnimeSource::ALL {
            let on = src == anime_source();
            let icon = if on { Icon::Check } else { Icon::Library };
            if row(ui, icon, src.name(), &src.endpoint(), false).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !on {
                pick = Some(src);
            }
        }
    });
    label(ui, "Manga");
    panel(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        row(ui, Icon::Check, MANGA_PROVIDER.0, &format!("{BASE}{}", MANGA_PROVIDER.1), false);
    });
    pick
}

fn about(ui: &mut Ui) {
    panel(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.label(RichText::new("Castella").text_style(type_style("bodyLarge")).color(ui.visuals().weak_text_color()));
        ui.label(RichText::new(env!("CARGO_PKG_VERSION")).font(FontId::new(52.0, weight_family(BOLD))));
        ui.add_space(8.0);
        hint(ui, "Klien anime dan manga native, dibangun dengan Rust dan egui di atas design system Material 3.");
    });
}
