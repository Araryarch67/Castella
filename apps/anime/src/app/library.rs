//! Pustaka tab.

use super::*;

impl App {
    pub(crate) fn library(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        padded(ui, SIDE, |ui| {
            ui.add_space(56.0);
            page_header(ui, "Pustaka");
            ui.add_space(12.0);
            search_field(ui, &mut self.library_query, "Cari di pustaka Anda");
            ui.add_space(20.0);
            let labels = ["Semua", "Anime", "Manga", "Riwayat", "Genre", "Diunduh"];
            for row in labels.chunks(3).enumerate() {
                chip_group(ui, row.1, row.0 * 3, &mut self.chip);
                ui.add_space(4.0);
            }
            ui.add_space(16.0);
            if self.promo_open {
                panel(ui, |ui| {
                    let (strip, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 64.0), egui::Sense::hover());
                    for i in 0..5 {
                        let r = Rect::from_min_size(strip.min + Vec2::new(i as f32 * 76.0, 0.0), Vec2::splat(60.0));
                        match self.poster(&ctx, i) {
                            Some(t) if r.right() <= strip.right() - 40.0 => egui::Image::from_texture(t).uv(cover_uv(t.size, r.size())).corner_radius(14).paint_at(ui, r),
                            _ => {}
                        }
                    }
                    let close = Rect::from_center_size(egui::pos2(strip.right() - 14.0, strip.top() + 14.0), Vec2::splat(28.0));
                    // new_child: the button overlays the strip without moving the layout cursor.
                    if ui.new_child(egui::UiBuilder::new().max_rect(close)).add(|ui: &mut Ui| icon_button(ui, Icon::Close, 28.0)).clicked() {
                        self.promo_open = false;
                    }
                    ui.add_space(16.0);
                    ui.label(RichText::new("Simpan anime & manga favoritmu di sini!").text_style(type_style("headlineSmall")));
                });
            }
            ui.add_space(56.0);
            ui.label(
                RichText::new("Belum ada apa pun di sini. Simpan anime atau manga dari halaman detail untuk mengisi pustaka.")
                    .text_style(type_style("bodyLarge"))
                    .color(ui.visuals().weak_text_color()),
            );
        });
    }
}
