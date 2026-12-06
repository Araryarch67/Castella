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

/// List row: leading icon, title, supporting text (none: one line), and a chevron when it opens a page.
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
    let t = line(title, "titleMedium", c(s.on_surface));
    if sub.is_empty() {
        p.galley(pos2(rect.left() + 56.0, rect.center().y - t.size().y / 2.0), t, c(s.on_surface));
    } else {
        let d = line(sub, "bodyMedium", c(s.on_surface_variant));
        p.galley(pos2(rect.left() + 56.0, rect.center().y - 1.0 - t.size().y), t, c(s.on_surface));
        p.galley(pos2(rect.left() + 56.0, rect.center().y + 1.0), d, c(s.on_surface_variant));
    }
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

/// One row per provider by name; the active one is checked and opens up to show its base URL
/// and endpoint. Returns the one clicked.
fn choices<T: Copy + PartialEq>(ui: &mut Ui, all: &[T], current: T, name: fn(T) -> &'static str, endpoint: fn(T) -> String) -> Option<T> {
    let mut pick = None;
    panel(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for &src in all {
            let on = src == current;
            let icon = if on { Icon::Check } else { Icon::Library };
            if row(ui, icon, name(src), "", false).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !on {
                pick = Some(src);
            }
            if on {
                let url = endpoint(src);
                let (base, path) = split_url(&url);
                ui.horizontal(|ui| {
                    ui.add_space(56.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        for (label, value) in [("Base URL", base), ("Endpoint", path)] {
                            ui.label(RichText::new(label).text_style(type_style("labelMedium")).color(ui.visuals().weak_text_color()));
                            ui.add(egui::Label::new(RichText::new(value).text_style(type_style("bodyMedium"))).wrap());
                            ui.add_space(6.0);
                        }
                        ui.add_space(6.0);
                    });
                });
            }
        }
    });
    pick
}

/// "https://host/a/b" as ("https://host", "/a/b"); "/" when there is no path.
fn split_url(url: &str) -> (&str, &str) {
    let host = url.find("://").map_or(0, |i| i + 3);
    match url[host..].find('/') {
        Some(i) => url.split_at(host + i),
        None => (url, "/"),
    }
}

/// Anime and manga providers to pick from.
fn providers(ui: &mut Ui) -> Option<Pick> {
    hint(ui, "Sumber tempat anime dan manga diambil.");
    let label = |ui: &mut Ui, text: &str| {
        ui.add_space(8.0);
        ui.label(RichText::new(text).text_style(type_style("labelLarge")).color(ui.visuals().weak_text_color()));
    };
    label(ui, "Anime");
    let anime = choices(ui, &AnimeSource::ALL, anime_source(), AnimeSource::name, AnimeSource::endpoint).map(Pick::Anime);
    if anime_source() == AnimeSource::Bstation {
        ui.add_space(8.0);
        bstation(ui);
    }
    label(ui, "Manga");
    let manga = choices(ui, &MangaSource::ALL, manga_source(), MangaSource::name, MangaSource::endpoint).map(Pick::Manga);
    anime.or(manga)
}

/// A QR login shown in the Bstation panel, driven by a polling thread.
#[derive(Clone, Default)]
enum QrLogin {
    #[default]
    Idle,
    Loading,
    Showing { url: String, scanned: bool },
    Failed(String),
}

type QrShared = std::sync::Arc<std::sync::Mutex<QrLogin>>;

/// Make a QR code and poll it until the user confirms in the Bstation app, the code expires
/// (the site gives about three minutes) or the panel cancels it.
fn start_qr(ctx: &egui::Context, state: QrShared) {
    let set = |s: &QrShared, v: QrLogin| {
        if let Ok(mut g) = s.lock() {
            *g = v;
        }
    };
    set(&state, QrLogin::Loading);
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let qr = match crate::api::bstation_qr() {
            Ok(q) => q,
            Err(e) => return set(&state, QrLogin::Failed(e)),
        };
        set(&state, QrLogin::Showing { url: qr.url.clone(), scanned: false });
        ctx.request_repaint();
        loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            // Cancelled or replaced by a newer code.
            if !matches!(state.lock().as_deref(), Ok(QrLogin::Showing { url, .. }) if *url == qr.url) {
                return;
            }
            match crate::api::bstation_qr_poll(&qr) {
                Ok(crate::api::QrPoll::Waiting) => continue,
                Ok(crate::api::QrPoll::Scanned) => set(&state, QrLogin::Showing { url: qr.url.clone(), scanned: true }),
                Ok(crate::api::QrPoll::Done(cookies)) => {
                    crate::system::bstation::save(&cookies);
                    set(&state, QrLogin::Idle);
                }
                Ok(crate::api::QrPoll::Expired) => set(&state, QrLogin::Failed("Kode QR kedaluwarsa. Buat kode baru.".to_owned())),
                Err(e) => set(&state, QrLogin::Failed(e)),
            }
            ctx.request_repaint();
            if !matches!(state.lock().as_deref(), Ok(QrLogin::Showing { .. })) {
                return;
            }
        }
    });
}

/// `text` as a QR code, dark modules on a white square with a quiet zone.
fn paint_qr(ui: &mut Ui, text: &str, size: f32) {
    let Ok(code) = qrcode::QrCode::new(text) else { return };
    let (n, colors) = (code.width(), code.to_colors());
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 12.0, egui::Color32::WHITE);
    let cell = size / (n + 8) as f32;
    let origin = rect.min + Vec2::splat(cell * 4.0);
    for (i, c) in colors.iter().enumerate() {
        if *c == qrcode::Color::Dark {
            let at = origin + vec2((i % n) as f32, (i / n) as f32) * cell;
            p.rect_filled(egui::Rect::from_min_size(at, Vec2::splat(cell + 0.5)), 0.0, egui::Color32::BLACK);
        }
    }
}

/// The user's own bilibili.tv login: a QR code scanned with the Bstation app, or, as a fallback,
/// the `SESSDATA` cookie pasted from a browser.
fn bstation(ui: &mut Ui) {
    let logged_in = crate::api::bstation_logged_in();
    let qr: QrShared = ui.data_mut(|d| d.get_temp_mut_or_default::<QrShared>(egui::Id::unique("bstation_qr")).clone());
    panel(ui, |ui| {
        ui.label(RichText::new(if logged_in { "Sudah login" } else { "Belum login" }).text_style(type_style("titleMedium")));
        hint(ui, "Login membuka episode Premium dan kualitas di atas 480p.");
        ui.add_space(8.0);
        if logged_in {
            if button(ui, ButtonKind::Outlined, "Logout").clicked() {
                crate::system::bstation::logout();
            }
            return;
        }
        let now = qr.lock().map(|g| g.clone()).unwrap_or_default();
        match &now {
            QrLogin::Showing { url, scanned } => {
                paint_qr(ui, url, 220.0);
                ui.add_space(8.0);
                hint(ui, if *scanned { "Kode terpindai. Konfirmasi login di aplikasi Bstation." } else { "Buka aplikasi Bstation, ketuk Saya > Pindai, lalu pindai kode ini." });
                ui.add_space(8.0);
                if button(ui, ButtonKind::Outlined, "Batal").clicked()
                    && let Ok(mut g) = qr.lock()
                {
                    *g = QrLogin::Idle;
                }
                return;
            }
            QrLogin::Loading => {
                hint(ui, "Membuat kode QR...");
                return;
            }
            QrLogin::Failed(e) => {
                hint(ui, e);
                ui.add_space(8.0);
            }
            QrLogin::Idle => {}
        }
        if button(ui, ButtonKind::Filled, "Login dengan kode QR").clicked() {
            start_qr(ui.ctx(), qr.clone());
        }
        ui.add_space(16.0);
        hint(ui, "Atau login di browser, lalu salin cookie SESSDATA dari bilibili.tv dan tempel di sini.");
        ui.add_space(4.0);
        if button(ui, ButtonKind::Text, "Buka bilibili.tv").clicked() {
            ui.ctx().open_url(egui::OpenUrl::new_tab(crate::api::BSTATION_LOGIN_URL));
        }
        let id = egui::Id::unique("bstation_cookie");
        let mut text: String = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
        let field = search_field(ui, &mut text, "Tempel SESSDATA lalu tekan Enter");
        if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !text.trim().is_empty() {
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

#[cfg(test)]
mod tests {
    #[test]
    fn split_url_separates_base_and_endpoint() {
        assert_eq!(super::split_url("https://a.web.id/anime/otakudesu"), ("https://a.web.id", "/anime/otakudesu"));
        assert_eq!(super::split_url("https://oploverz.am"), ("https://oploverz.am", "/"));
    }

    #[test]
    fn session_cookie_accepts_value_or_header() {
        assert_eq!(super::session_cookie(" abc%2C123 \n"), "SESSDATA=abc%2C123");
        assert_eq!(super::session_cookie("Cookie: SESSDATA=x; bili_jct=y"), "SESSDATA=x; bili_jct=y");
    }
}
