//! Full pages outside the tab shell: anime and manga detail, batch downloads, novels, the manga reader, the settings page.

use castella::{ButtonKind, Icon, icon_label_button, type_style};
use eframe::egui::{self, RichText, Ui, Vec2, load::SizedTexture};

use crate::api::Slot;
use crate::history::{self, Kind};

pub mod batch;
pub mod comic;
pub mod detail;
pub mod episode_filter;
pub mod novel;
pub mod reader;
pub mod settings;

/// A full page that keeps its own state and inner back stack (batch downloads, novels).
pub trait Standalone {
    /// Title-bar name.
    fn title(&self) -> &'static str;
    /// Identifies what is shown, for the page-change check and the scroll position.
    fn key(&self) -> Option<String>;
    /// Step back inside the page; `false` when at its root (the page itself should close).
    fn back(&mut self) -> bool;
    fn page(&mut self, ui: &mut Ui, art: &mut dyn FnMut(&str) -> Option<SizedTexture>);
}

/// "Simpan" / "Disimpan": saves the title to Pustaka, or unsaves it.
fn save_button(ui: &mut Ui, kind: Kind, id: &str, title: &str, poster: &str, size: Vec2) {
    let (icon, label) = if history::is_saved(kind, id) { (Icon::Check, "Disimpan") } else { (Icon::Add, "Simpan") };
    if icon_label_button(ui, ButtonKind::Tonal, icon, label, size).clicked() {
        history::toggle_saved(kind, id, title, poster);
    }
}

/// The "more" menu of a list row; returns the index of the item picked.
pub(crate) fn row_menu(more: &egui::Response, items: &[&str]) -> Option<usize> {
    egui::Popup::menu(more)
        .show(|ui| {
            let mut pick = None;
            for (i, label) in items.iter().enumerate() {
                if ui.button(*label).clicked() {
                    pick = Some(i);
                }
            }
            pick
        })
        .and_then(|r| r.inner)
}

/// A row's "more" menu with one item: save the title to Pustaka, or unsave it.
pub(crate) fn save_menu(more: &egui::Response, kind: Kind, id: &str, title: &str, poster: &str) {
    let label = if history::is_saved(kind, id) { "Hapus dari Pustaka" } else { "Simpan ke Pustaka" };
    if row_menu(more, &[label]).is_some() {
        history::toggle_saved(kind, id, title, poster);
    }
}

/// A finished background job's result, clearing the slot.
fn take<T>(job: &mut Option<Slot<T>>) -> Option<Result<T, String>> {
    let done = job.as_ref()?.lock().ok()?.take();
    if done.is_some() {
        *job = None;
    }
    done
}

fn hint(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).text_style(type_style("bodyMedium")).color(ui.visuals().weak_text_color())).wrap());
}

fn error(ui: &mut Ui, e: &str) {
    ui.add(egui::Label::new(RichText::new(e).text_style(type_style("bodyMedium")).color(ui.visuals().error_fg_color)).wrap());
}
