//! Settings: a menu of sections, each opening its own sub-page (providers, about).

use castella::theme::c;
use castella::*;
use eframe::egui::{self, Align2, FontId, RichText, Sense, Ui, Vec2, pos2, vec2};

use crate::api::{AnimeSource, MangaSource, anime_source, manga_source};

pub struct User<'a> {
    pub name: &'a str,
    pub joined: &'a str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Sub {
    Providers,
    Bstation,
    About,
}

impl Sub {
    pub fn title(self) -> &'static str {
        match self {
            Sub::Providers => "Provider",
            Sub::Bstation => "Akun Bstation",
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
    let providers = format!("Anime: {}  -  Manga: {}", anime_source().name(), manga_source().name());
    let version = format!("Versi {}", env!("CARGO_PKG_VERSION"));
    let mut open = None;
    panel(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if row(ui, Icon::Library, Sub::Providers.title(), &providers, true).clicked() {
            open = Some(Sub::Providers);
        }
        let account = if crate::api::bstation_logged_in() { "Sudah login" } else { "Belum login - episode Premium terkunci" };
        if row(ui, Icon::Library, Sub::Bstation.title(), account, true).clicked() {
            open = Some(Sub::Bstation);
        }
        if row(ui, Icon::Logo, Sub::About.title(), &version, true).clicked() {
            open = Some(Sub::About);
        }
    });
    open
}

/// A section's own page, under the same "Pengaturan" header style. Returns an anime provider
/// the user picked.
pub fn sub_page(ui: &mut Ui, sub: Sub) -> Option<Pick> {
    ui.add_space(56.0);
    page_header(ui, sub.title());
    ui.add_space(12.0);
    match sub {
        Sub::Providers => providers(ui),
        Sub::Bstation => {
            bstation(ui);
            None
        }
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
    // Long endpoints and provider names are cut with an ellipsis instead of running past the card.
    let max_w = rect.width() - 56.0 - if chevron { 44.0 } else { 12.0 };
    let line = |text: &str, role: &str, color| {
        egui::WidgetText::from(RichText::new(text).text_style(type_style(role)).color(color)).into_galley(ui, Some(egui::TextWrapMode::Truncate), max_w, type_style(role))
    };
    let (t, d) = (line(title, "titleMedium", c(s.on_surface)), line(sub, "bodyMedium", c(s.on_surface_variant)));
    p.galley(pos2(rect.left() + 56.0, rect.center().y - 1.0 - t.size().y), t, c(s.on_surface));
    p.galley(pos2(rect.left() + 56.0, rect.center().y + 1.0), d, c(s.on_surface_variant));
    if chevron {
        paint_icon(p, egui::Rect::from_center_size(pos2(rect.right() - 20.0, rect.center().y), Vec2::splat(18.0)), Icon::ChevronRight, c(s.on_surface_variant));
    }
    if chevron { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
}

fn hint(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).text_style(type_style("bodyMedium")).color(ui.visuals().weak_text_color()));
}

/// A provider the user switched to.
pub enum Pick {
    Anime(AnimeSource),
    Manga(MangaSource),
}

/// One row per provider, the active one checked; returns the one clicked.
fn choices<T: Copy + PartialEq>(ui: &mut Ui, all: &[T], current: T, name: fn(T) -> &'static str, endpoint: fn(T) -> String) -> Option<T> {
    let mut pick = None;
    panel(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for &src in all {
            let on = src == current;
            let icon = if on { Icon::Check } else { Icon::Library };
            if row(ui, icon, name(src), &endpoint(src), false).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !on {
                pick = Some(src);
            }
        }
    });
    pick
}

/// Anime and manga providers to pick from.
fn providers(ui: &mut Ui) -> Option<Pick> {
    hint(ui, "Sumber tempat anime dan manga diambil. Semua lewat API Sanka Vollerei.");
    let label = |ui: &mut Ui, text: &str| {
        ui.add_space(8.0);
        ui.label(RichText::new(text).text_style(type_style("labelLarge")).color(ui.visuals().weak_text_color()));
    };
    label(ui, "Anime");
    let anime = choices(ui, &AnimeSource::ALL, anime_source(), AnimeSource::name, AnimeSource::endpoint).map(Pick::Anime);
    label(ui, "Manga");
    let manga = choices(ui, &MangaSource::ALL, manga_source(), MangaSource::name, MangaSource::endpoint).map(Pick::Manga);
    anime.or(manga)
}

/// The user's own bilibili.tv login, as the `SESSDATA` cookie copied from the browser.
// shortcut: no in-app WebView, so the cookie is pasted by hand; embed one if pasting proves too fiddly.
fn bstation(ui: &mut Ui) {
    let logged_in = crate::api::bstation_logged_in();
    panel(ui, |ui| {
        ui.label(RichText::new(if logged_in { "Sudah login" } else { "Belum login" }).text_style(type_style("titleMedium")));
        hint(ui, "Login membuka episode Premium dan kualitas di atas 480p. Login di browser, lalu salin nilai cookie SESSDATA dari bilibili.tv dan tempel di sini.");
        ui.add_space(8.0);
        if logged_in {
            if button(ui, ButtonKind::Outlined, "Logout").clicked() {
                crate::system::bstation::logout();
            }
            return;
        }
        if button(ui, ButtonKind::Tonal, "Buka halaman login").clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(crate::api::BSTATION_LOGIN_URL));
        }
        ui.add_space(8.0);
        let id = egui::Id::unique("bstation_cookie");
        let mut text: String = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
        let field = search_field(ui, &mut text, "Tempel SESSDATA lalu tekan Enter");
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        ui.add_space(8.0);
        if (button(ui, ButtonKind::Filled, "Simpan").clicked() || enter) && !text.trim().is_empty() {
            crate::system::bstation::save(&session_cookie(&text));
            text.clear();
        }
        ui.data_mut(|d| d.insert_temp(id, text));
    });
}

/// A pasted SESSDATA value, or a whole cookie header, as a cookie header.
fn session_cookie(pasted: &str) -> String {
    let t = pasted.trim().trim_start_matches("Cookie:").trim();
    if t.contains('=') { t.to_owned() } else { format!("SESSDATA={t}") }
}

#[cfg(test)]
mod tests {
    #[test]
    fn session_cookie_accepts_value_or_header() {
        assert_eq!(super::session_cookie(" abc%2C123 \n"),"SESSDATA=abc%2C123");
        assert_eq!(super::session_cookie("Cookie: SESSDATA=x; bili_jct=y"), "SESSDATA=x; bili_jct=y");
    }
}

fn about(ui: &mut Ui) {
    panel(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if let Some(logo) = crate::system::logo(ui.ctx()) {
            ui.add(egui::Image::new(&logo).fit_to_exact_size(Vec2::splat(96.0)).corner_radius(20));
            ui.add_space(12.0);
        }
        ui.label(RichText::new("Castella").text_style(type_style("bodyLarge")).color(ui.visuals().weak_text_color()));
        ui.label(RichText::new(env!("CARGO_PKG_VERSION")).font(FontId::new(52.0, weight_family(BOLD))));
        ui.add_space(8.0);
        hint(ui, "Klien anime dan manga native, dibangun dengan Rust dan egui di atas design system Material 3.");
    });
}
