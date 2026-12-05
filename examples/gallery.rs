//! cargo run --example gallery
use castella::*;
use egui::RichText;

const SEEDS: [(u32, &str); 5] =
    [(0x6750A4, "Purple"), (0x0061A4, "Blue"), (0x006E1C, "Green"), (0xB3261E, "Red"), (0x7D5700, "Amber")];

struct Gallery { seed: usize, on: bool, chips: [bool; 3], nav: usize, text: String, value: f32 }

impl eframe::App for Gallery {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::bottom("nav").frame(egui::Frame::NONE).show(ui, |ui| {
            navigation_bar(ui, &mut self.nav, &[(Icon::Home, "Home"), (Icon::Search, "Search"), (Icon::Library, "Library")]);
        });
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.label(RichText::new("Castella").text_style(type_style("displaySmall")));
                ui.label(RichText::new("Material 3 for egui").text_style(type_style("titleMedium")));

                ui.horizontal_wrapped(|ui| {
                    ui.label("Seed:");
                    for (i, (seed, name)) in SEEDS.iter().enumerate() {
                        if ui.selectable_label(self.seed == i, *name).clicked() {
                            self.seed = i;
                            M3Theme::from_seed(*seed).apply(ui.ctx());
                        }
                    }
                    egui::widgets::global_theme_preference_buttons(ui);
                });

                section(ui, "Buttons");
                ui.horizontal_wrapped(|ui| {
                    for k in [ButtonKind::Filled, ButtonKind::Tonal, ButtonKind::Elevated, ButtonKind::Outlined, ButtonKind::Text] {
                        button(ui, k, &format!("{k:?}"));
                    }
                    ui.add_enabled_ui(false, |ui| button(ui, ButtonKind::Filled, "Disabled"));
                    fab(ui, Icon::Add);
                });

                section(ui, "Selection");
                ui.horizontal_wrapped(|ui| {
                    switch(ui, &mut self.on);
                    for (sel, name) in self.chips.iter_mut().zip(["Rust", "egui", "M3"]) {
                        filter_chip(ui, sel, name);
                    }
                });
                ui.add(egui::Slider::new(&mut self.value, 0.0..=100.0));
                ui.text_edit_singleline(&mut self.text);

                section(ui, "Cards");
                ui.horizontal_wrapped(|ui| {
                    for k in [CardKind::Elevated, CardKind::Filled, CardKind::Outlined] {
                        card(ui, k, |ui| {
                            ui.set_width(180.0);
                            ui.label(RichText::new(format!("{k:?}")).text_style(type_style("titleMedium")));
                            ui.label(RichText::new("Supporting text").text_style(type_style("bodyMedium")));
                        });
                    }
                });
            });
        });
    }
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(16.0);
    ui.label(RichText::new(title).text_style(type_style("titleLarge")));
}

fn main() -> eframe::Result {
    eframe::run_native("Castella", Default::default(), Box::new(|cc| {
        M3Theme::from_seed(SEEDS[0].0).apply(&cc.egui_ctx);
        Ok(Box::new(Gallery { seed: 0, on: true, chips: [true, false, false], nav: 0, text: "Text field".into(), value: 40.0 }))
    }))
}
