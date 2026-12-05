//! Full pages outside the tab shell: anime and manga detail, batch downloads, novels, the manga reader, the settings page.

use castella::type_style;
use eframe::egui::{self, RichText, Ui, load::SizedTexture};

use crate::api::Slot;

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
