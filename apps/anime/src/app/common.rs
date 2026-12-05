//! Small layout helpers shared by the pages.

use super::*;

/// Otakudesu titles carry a subtitle note; drop it for display.
pub(crate) fn clean_title(t: &str) -> String {
    t.replace(" Subtitle Indonesia", "").replace(" Sub Indo", "")
}

/// Vertical page scroller pinned to the window width, so wrapped text and full-width rows never
/// measure against content that grew wider than the screen.
pub(crate) fn page_scroll<R>(ui: &mut Ui, id: impl std::hash::Hash + std::fmt::Debug, add: impl FnOnce(&mut Ui) -> R) -> egui::scroll_area::ScrollAreaOutput<R> {
    let width = ui.available_width();
    egui::ScrollArea::vertical().id_salt(id).auto_shrink(false).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
        ui.set_max_width(width);
        add(ui)
    })
}

/// Side-padded block, for everything except carousels; centred and capped on wide windows.
pub(crate) fn padded<R>(ui: &mut Ui, side: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    layout::column(ui, side, add)
}

/// Edge-to-edge horizontal carousel whose first item lines up with the padded content.
pub(crate) fn carousel(ui: &mut Ui, id: &str, side: f32, add: impl FnOnce(&mut Ui)) {
    // Line the first card up with the centred column on wide windows.
    let side = layout::inset(ui.available_width(), side);
    egui::ScrollArea::horizontal()
        .id_salt(id)
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .scroll_source(egui::scroll_area::ScrollSource::ALL)
        .show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.add_space(side - 16.0);
                add(ui);
                ui.add_space(side - 16.0);
            });
        });
}

/// Chips inside a slightly lighter pill container, like the reference library filters.
pub(crate) fn chip_group(ui: &mut Ui, labels: &[&str], first: usize, selected: &mut usize) {
    egui::Frame::new().fill(castella::theme::c(M3Theme::scheme(ui).surface_container_low)).corner_radius(shape::FULL).inner_margin(Margin::same(4)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (k, label) in labels.iter().enumerate() {
                if pill_chip(ui, *selected == first + k, label).clicked() {
                    *selected = first + k;
                }
            }
        });
    });
}
