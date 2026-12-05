//! Directional slide between tab pages.

use super::*;

impl App {
    /// Tab content with a horizontal slide in tab-bar order: going right, the old page slides out
    /// to the left while the new one comes in from the right (and the reverse going left).
    pub(crate) fn tab_pages(&mut self, ui: &mut Ui) {
        const DURATION: f64 = 0.35;
        let now = ui.input(|i| i.time);
        let shown = self.tab_shown;
        if self.tab != shown {
            self.tab_dir = if self.tab > shown { 1.0 } else { -1.0 };
            self.tab_from = shown;
            self.tab_since = now;
        }
        let t = ((now - self.tab_since) / DURATION).clamp(0.0, 1.0) as f32;
        // Emphasized decelerate, roughly M3's curve for incoming content.
        let e = 1.0 - (1.0 - t).powi(4);
        let full = ui.max_rect();
        let travel = full.width() * 0.3;
        if t < 1.0 {
            ui.ctx().request_repaint();
            let out = self.tab_from;
            self.tab_layer(ui, out, full, -self.tab_dir * e * travel, (1.0 - e * 1.6).max(0.0));
        }
        let tab = self.tab;
        self.tab_layer(ui, tab, full, self.tab_dir * (1.0 - e) * travel, e);
        self.tab_shown = self.tab;
    }

    /// One tab's page, shifted by `dx` and faded; the same id per tab keeps its scroll position
    /// whether it is sliding in, sliding out or still.
    pub(crate) fn tab_layer(&mut self, ui: &mut Ui, tab: usize, full: Rect, dx: f32, opacity: f32) {
        let b = egui::UiBuilder::new().max_rect(full.translate(Vec2::new(dx, 0.0))).id_salt(("tab", tab));
        ui.scope_builder(b, |ui| {
            ui.set_clip_rect(full);
            ui.multiply_opacity(opacity);
            page_scroll(ui, tab, |ui| {
                ui.spacing_mut().item_spacing.y = 12.0;
                match tab {
                    0 => self.home(ui),
                    1 => self.search(ui),
                    BATCH_TAB => self.batch_tab(ui),
                    3 => self.library(ui),
                    _ => self.settings(ui),
                }
                ui.add_space(190.0); // room for the floating mini player and nav
            });
        });
    }
}
