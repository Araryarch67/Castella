//! Anime streaming home screen. Native: `cargo run -p castella-anime`. Web: `trunk serve` in this folder.
use castella::*;
use eframe::egui;
use egui::{Color32, ColorImage, Margin, RichText, TextureHandle, TextureOptions, Ui, Vec2};

struct App {
    art: Vec<TextureHandle>,
    tab: usize,
}

/// Procedural two-color gradient so the app needs no image files yet.
fn gradient(ctx: &egui::Context, i: usize, a: u32, b: u32) -> TextureHandle {
    let rgb = |v: u32| Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8);
    let n = 64;
    let px = (0..n * n)
        .map(|k| rgb(a).lerp_to_gamma(rgb(b), ((k % n) + (k / n)) as f32 / (2 * n - 2) as f32))
        .collect();
    ctx.load_texture(format!("art{i}"), ColorImage::new([n, n], px), TextureOptions::LINEAR)
}

const SIDE: f32 = 20.0;
const POSTER: Vec2 = Vec2::new(150.0, 225.0);
const EPISODE: Vec2 = Vec2::new(260.0, 146.0);
const SQUARE: Vec2 = Vec2::new(176.0, 176.0);

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        M3Theme::with_variant(0x8C4A60, Variant::Monochrome).pure_black().apply(ctx);
        ctx.set_theme(egui::Theme::Dark);
        let pairs = [
            (0xD9C9A3, 0x8C7A5B), (0x7FD1FF, 0xF06BA8), (0x1B2A6B, 0x3BD16F), (0xF2C14E, 0x4E9F3D),
            (0xC0392B, 0x2C3E50), (0xA3E4D7, 0x6C3483), (0xFF8A65, 0x5D4037), (0x90CAF9, 0x0D47A1),
        ];
        let art = pairs.iter().enumerate().map(|(i, &(a, b))| gradient(ctx, i, a, b)).collect();
        Self { art, tab: 0 }
    }

    fn tex(&self, i: usize) -> Option<egui::TextureId> {
        Some(self.art[i % self.art.len()].id())
    }
}

/// Side-padded block, for everything except carousels.
fn padded<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new().inner_margin(Margin::symmetric(SIDE as i8, 0)).show(ui, add).inner
}

/// Edge-to-edge horizontal carousel whose first item lines up with the padded content.
fn carousel(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::horizontal()
        .id_salt(id)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.add_space(SIDE - 16.0);
                add(ui);
                ui.add_space(SIDE - 16.0);
            });
        });
}

fn gap(ui: &mut Ui) {
    ui.add_space(32.0);
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let width = ui.available_width();
        let frame = egui::Frame::new().fill(ui.visuals().panel_fill);
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 12.0;
                    let top = ui.cursor().min;
                    hero(ui, self.tex(0), "Lanjutkan", "Judul Anime Satu - Episode 5", "Tonton", (width * 1.55).min(660.0));
                    // App bar drawn over the hero.
                    let bar = egui::Rect::from_min_size(top + Vec2::new(SIDE, 40.0), Vec2::new(width - SIDE * 2.0, 48.0));
                    // new_child does not reserve layout space, so the sections below stay after the hero.
                    let mut bar_ui = ui.new_child(egui::UiBuilder::new().max_rect(bar).layout(egui::Layout::left_to_right(egui::Align::Center)));
                    bar_ui.label(RichText::new("Castella").text_style(type_style("titleLarge")));
                    bar_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| icon_button(ui, Icon::Person, 48.0));

                    gap(ui);
                    padded(ui, |ui| section_header(ui, "Lanjutkan menonton", None));
                    carousel(ui, "continue", |ui| {
                        for (i, (t, ep, prog)) in [("Judul Anime Dua", "Episode 3 - sisa 12 menit", 0.55), ("Judul Anime Tiga", "Episode 10 - sisa 4 menit", 0.85), ("Judul Anime Empat", "Episode 1 - sisa 20 menit", 0.15)].iter().enumerate() {
                            let r = media_card(ui, self.tex(i + 1), t, ep, EPISODE);
                            card_progress(ui, r.rect, *prog);
                        }
                    });

                    gap(ui);
                    padded(ui, |ui| {
                        section_header(ui, "Top anime minggu ini", None);
                        ui.spacing_mut().item_spacing.y = 4.0;
                        for (i, (t, g)) in [("Judul Anime Lima", "Aksi, Fantasi"), ("Judul Anime Enam", "Romansa, Komedi"), ("Judul Anime Tujuh", "Misteri")].iter().enumerate() {
                            list_item(ui, Some(i + 1), self.tex(i + 4), t, g);
                        }
                    });

                    gap(ui);
                    padded(ui, |ui| section_header(ui, "Baru tayang", None));
                    carousel(ui, "new", |ui| {
                        for i in 0..6 {
                            media_card(ui, self.tex(i + 2), &format!("Judul Anime {}", i + 8), &format!("Episode {}", 12 - i), POSTER);
                        }
                    });

                    gap(ui);
                    padded(ui, |ui| section_header(ui, "Isekai", Some("Karena Anda menonton")));
                    carousel(ui, "genre", |ui| {
                        for i in 0..6 {
                            media_card(ui, self.tex(i + 5), &format!("Judul Anime {}", i + 14), "Musim 1", SQUARE);
                        }
                    });
                    ui.add_space(120.0); // room for the floating nav
                });
        });

        egui::Area::new(egui::Id::unique("bottom-nav"))
            .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -20.0))
            .show(ui.ctx(), |ui| {
                ui.set_width((width - SIDE * 2.0).min(440.0));
                floating_nav_bar(ui, &mut self.tab, &[Icon::Home, Icon::Search, Icon::Library, Icon::Person]);
            });
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([390.0, 844.0]).with_title("Castella Anime"),
        ..Default::default()
    };
    eframe::run_native("castella-anime", options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast;
    wasm_bindgen_futures::spawn_local(async {
        let canvas = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("app"))
            .and_then(|e| e.dyn_into::<web_sys::HtmlCanvasElement>().ok())
            .expect("index.html must contain <canvas id=\"app\">");
        eframe::WebRunner::new()
            .start(canvas, Default::default(), Box::new(|cc| Ok(Box::new(App::new(cc)))))
            .await
            .expect("failed to start eframe");
    });
}
