//! Settings page: the profile card, content providers and app info.

use castella::theme::c;
use castella::*;
use eframe::egui::{self, Align2, FontId, RichText, Sense, Ui, vec2};

use crate::api::{ANIME_PROVIDERS, MANGA_PROVIDERS, Provider};

pub struct User<'a> {
    pub name: &'a str,
    pub joined: &'a str,
}

pub fn page(ui: &mut Ui, user: &User) {
    ui.add_space(56.0);
    page_header(ui, "Pengaturan");
    ui.add_space(12.0);
    profile_card(ui, user);
    ui.add_space(20.0);
    section_header(ui, "Provider", Some("Sumber konten"));
    providers(ui, "Anime", ANIME_PROVIDERS);
    providers(ui, "Manga", MANGA_PROVIDERS);
    ui.add_space(20.0);
    section_header(ui, "Tentang", None);
    version(ui);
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

/// One media type's providers with their endpoints, the active one checked.
fn providers(ui: &mut Ui, media: &str, list: &[Provider]) {
    let s = M3Theme::scheme(ui);
    panel(ui, |ui| {
        ui.label(RichText::new(media).text_style(type_style("titleMedium")).color(c(s.on_surface_variant)));
        ui.add_space(4.0);
        // shortcut: one provider per media, so the rows only show what is in use; add a selected
        // index and route the api calls through it when a second provider arrives.
        for (i, p) in list.iter().enumerate() {
            let sub = format!("{} - {}", p.api, p.endpoint());
            choice_row(ui, p.name, Some(&sub), i == 0).on_hover_text(p.endpoint());
        }
    });
}

fn version(ui: &mut Ui) {
    let weak = ui.visuals().weak_text_color();
    panel(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.label(RichText::new("Versi aplikasi").text_style(type_style("bodyLarge")).color(weak));
                ui.label(RichText::new(env!("CARGO_PKG_VERSION")).font(FontId::new(52.0, weight_family(BOLD))));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| pill_chip(ui, true, "Castella"));
        });
    });
}
