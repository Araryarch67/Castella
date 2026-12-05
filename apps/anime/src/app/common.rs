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

/// Back button floating over the top-left of the page, for the phone layout (no title bar).
pub(crate) fn floating_back(ctx: &egui::Context) -> bool {
    egui::Area::new(egui::Id::unique("floating-back"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(8.0, 8.0))
        .show(ctx, |ui| {
            let s = M3Theme::scheme(ui);
            standard_icon_button(ui, Icon::ArrowBack, 48.0, theme::c(s.on_surface)).on_hover_text("Kembali").clicked()
        })
        .inner
}
