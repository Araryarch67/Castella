//! Pengaturan tab.

use super::*;

impl App {
    pub(crate) fn settings(&mut self, ui: &mut Ui) {
        padded(ui, SIDE, |ui| settings::page(ui, &settings::User { name: "Asta", joined: "2 Des 2026" }));
    }
}
