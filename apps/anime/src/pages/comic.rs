//! Manga detail page (Komiku): cover header, metadata, synopsis and the chapter list.

use castella::theme::{c, overlay};
use castella::*;
use eframe::egui::{self, Color32, Rect, RichText, Sense, TextFormat, Ui, Vec2, load::SizedTexture, pos2, text::LayoutJob, vec2};

use crate::api::{self, ChapterRef, Comic, ComicDetail, Slot};
use crate::detail::{Detail, back_button, hover, tag, title, toggle_chip};

pub struct ComicPage {
    pub comic: Comic,
    pub slug: String,
    job: Slot<ComicDetail>,
    data: Option<ComicDetail>,
    error: Option<String>,
    oldest_first: bool,
    expanded: bool,
}

pub enum Action {
    None,
    Back,
    Read(String),
}

impl ComicPage {
    pub fn open(ctx: &egui::Context, comic: Comic, slug: String) -> Self {
        let id = slug.clone();
        Self { job: api::spawn(ctx, move || api::fetch_comic(&id)), comic, slug, data: None, error: None, oldest_first: false, expanded: false }
    }

    pub fn title(&self) -> &str {
        self.data.as_ref().map_or(&self.comic.title, |d| &d.title)
    }

    /// Chapters newest first, for the reader's navigation labels.
    pub fn chapters(&self) -> Vec<ChapterRef> {
        self.data.as_ref().map(|d| d.chapters.clone()).unwrap_or_default()
    }

    pub fn page(&mut self, ui: &mut Ui, art: Option<SizedTexture>, side: f32) -> Action {
        if let Some(done) = self.job.lock().ok().and_then(|mut s| s.take()) {
            match done {
                Ok(d) => self.data = Some(d),
                Err(e) => self.error = Some(e),
            }
        }
        let mut action = Action::None;
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(width, Detail::header_height(width)), Sense::hover());
        backdrop(ui, rect, art);
        if back_button(ui, rect.min + vec2(8.0, 12.0)) {
            action = Action::Back;
        }

        crate::layout::column(ui, side, |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            title(ui, self.title());
            let Some(d) = self.data.take() else {
                match self.error.clone() {
                    Some(e) => {
                        ui.label(RichText::new(e).text_style(type_style("bodyMedium")).color(ui.visuals().error_fg_color));
                        if button(ui, ButtonKind::Tonal, "Coba lagi").clicked() {
                            *self = Self::open(ui.ctx(), self.comic.clone(), self.slug.clone());
                        }
                    }
                    None => {
                        skeleton_lines(ui, 4);
                        ui.add_space(12.0);
                        skeleton_rows(ui, 6);
                    }
                }
                return;
            };
            if ui.available_width() >= 760.0 {
                let mut st = (&mut *self, &mut action, Some(d));
                crate::layout::two_columns(
                    ui,
                    0.56,
                    32.0,
                    &mut st,
                    |(me, act, d), ui| {
                        if let Some(a) = d.as_ref().and_then(|d| me.info(ui, d)) {
                            **act = a;
                        }
                    },
                    |(me, act, d), ui| {
                        me.data = d.take();
                        if let Some(slug) = me.chapter_list(ui) {
                            **act = Action::Read(slug);
                        }
                    },
                );
            } else {
                if let Some(a) = self.info(ui, &d) {
                    action = a;
                }
                self.data = Some(d);
                ui.add_space(12.0);
                if let Some(slug) = self.chapter_list(ui) {
                    action = Action::Read(slug);
                }
            }
        });
        action
    }

    /// Metadata chips, actions and the synopsis.
    fn info(&mut self, ui: &mut Ui, d: &ComicDetail) -> Option<Action> {
        let s = M3Theme::scheme(ui);
        let mut action = None;
        if !d.title_indonesian.is_empty() && d.title_indonesian != d.title {
            ui.add_space(-8.0);
            ui.label(RichText::new(&d.title_indonesian).text_style(type_style("bodyLarge")).color(c(s.on_surface_variant)));
        }
        let m = &d.metadata;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for t in [&m.kind, &m.author, &m.status, &m.age_rating] {
                if !t.is_empty() {
                    tag(ui, t, false);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for g in &d.genres {
                tag(ui, &g.name, true);
            }
        });
        ui.add_space(8.0);
        let first = d.chapters.last().map(|ch| ch.slug.clone());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let w = ui.available_width() - 12.0;
            let read = ui.add_enabled_ui(first.is_some(), |ui| icon_label_button(ui, ButtonKind::Filled, Icon::Library, "Mulai Baca", vec2(w * 0.62, 52.0))).inner;
            if read.clicked() {
                action = Some(Action::Read(first.clone().unwrap_or_default()));
            }
            super::save_button(ui, crate::history::Kind::Manga, &self.slug, &d.title, &self.comic.image, vec2(w * 0.38, 52.0));
        });

        if !d.synopsis_full.is_empty() {
            ui.add_space(12.0);
            ui.label(RichText::new("Sinopsis").text_style(type_style("titleLarge")));
            // egui's max_rows elides per paragraph, so collapsed shows the first paragraph only.
            let more = d.synopsis_full.trim().contains('\n');
            let text = if self.expanded { d.synopsis_full.trim().to_owned() } else { d.synopsis_full.trim().lines().next().unwrap_or_default().to_owned() };
            let mut job = LayoutJob::single_section(text, TextFormat::simple(type_style("bodyLarge").resolve(ui.style()), c(s.on_surface_variant)));
            job.wrap.max_width = ui.available_width();
            if !self.expanded {
                job.wrap.max_rows = 5;
            }
            let g = ui.painter().layout_job(job);
            let elided = g.elided || more;
            let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
            ui.painter().galley(r.min, g, Color32::PLACEHOLDER);
            if elided || self.expanded {
                let label = if self.expanded { "Ringkas" } else { "Selengkapnya" };
                if ui.add(egui::Label::new(RichText::new(label).text_style(type_style("labelLarge")).color(c(s.primary))).sense(Sense::click())).clicked() {
                    self.expanded = !self.expanded;
                }
            }
        }

        action
    }

    /// Chapter header with the sort toggle, then the rows; returns the tapped chapter slug.
    fn chapter_list(&mut self, ui: &mut Ui) -> Option<String> {
        let mut action = None;
        let mut chapters = self.chapters();
        if self.oldest_first {
            chapters.reverse();
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("Chapter ({})", chapters.len())).text_style(type_style("headlineSmall")));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if toggle_chip(ui, None, if self.oldest_first { "Terlama" } else { "Terbaru" }, false).clicked() {
                    self.oldest_first = !self.oldest_first;
                }
            });
        });
        ui.spacing_mut().item_spacing.y = 8.0;
        for ch in &chapters {
            if chapter_row(ui, &ch.chapter, &ch.date).clicked() {
                action = Some(ch.slug.clone());
            }
        }
        action
    }
}

/// Tappable chapter row: name, optional date, chevron. Shared with the novel page.
pub(crate) fn chapter_row(ui: &mut Ui, name: &str, date: &str) -> egui::Response {
    let s = M3Theme::scheme(ui);
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(r, shape::LARGE_INCREASED, overlay(c(s.surface_container), c(s.on_surface), hover(&resp)));
    p.text(pos2(r.left() + 20.0, r.center().y), egui::Align2::LEFT_CENTER, name, type_style("titleMedium").resolve(ui.style()), c(s.on_surface));
    let go = pos2(r.right() - 32.0, r.center().y);
    if !date.is_empty() {
        p.text(pos2(go.x - 28.0, r.center().y), egui::Align2::RIGHT_CENTER, date, type_style("bodyMedium").resolve(ui.style()), c(s.on_surface_variant));
    }
    paint_icon(p, Rect::from_center_size(go, Vec2::splat(18.0)), Icon::ChevronRight, c(s.on_surface_variant));
    resp
}
