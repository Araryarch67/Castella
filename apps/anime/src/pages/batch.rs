//! Batch page: whole-season downloads from Kusonime. Download only; links open in the browser.

use castella::theme::c;
use castella::*;
use eframe::egui::{self, RichText, Ui, Vec2, load::SizedTexture};

use super::{Standalone, error, hint, row_menu, take};
use crate::api::{self, Batch, BatchDetail, Slot};

pub struct BatchPage {
    query: String,
    list_job: Option<Slot<Vec<Batch>>>,
    list: Option<Result<Vec<Batch>, String>>,
    opened: Option<Opened>,
}

struct Opened {
    batch: Batch,
    job: Option<Slot<BatchDetail>>,
    data: Option<Result<BatchDetail, String>>,
}

impl BatchPage {
    pub fn open(ctx: &egui::Context) -> Self {
        let mut p = Self { query: String::new(), list_job: None, list: None, opened: None };
        p.load(ctx);
        p
    }

    fn load(&mut self, ctx: &egui::Context) {
        let q = self.query.clone();
        self.list = None;
        self.list_job = Some(api::spawn(ctx, move || api::fetch_batches(&q)));
    }
}

impl Standalone for BatchPage {
    fn title(&self) -> &'static str {
        "Batch"
    }

    fn key(&self) -> Option<String> {
        self.opened.as_ref().map(|o| o.batch.slug.clone())
    }

    fn back(&mut self) -> bool {
        self.opened.take().is_some()
    }

    fn page(&mut self, ui: &mut Ui, art: &mut dyn FnMut(&str) -> Option<SizedTexture>) {
        if let Some(done) = take(&mut self.list_job) {
            self.list = Some(done);
        }
        if let Some(o) = &mut self.opened
            && let Some(done) = take(&mut o.job)
        {
            o.data = Some(done);
        }
        ui.add_space(56.0);
        match &self.opened {
            Some(_) => self.detail(ui, art),
            None => self.listing(ui, art),
        }
    }
}

impl BatchPage {
    fn listing(&mut self, ui: &mut Ui, art: &mut dyn FnMut(&str) -> Option<SizedTexture>) {
        let ctx = ui.ctx().clone();
        page_header(ui, "Batch");
        hint(ui, "Unduh satu season sekaligus dari Kusonime. Hanya download: file dibuka di browser, tidak diputar di app.");
        ui.add_space(4.0);
        let field = search_field(ui, &mut self.query, "Cari batch");
        if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            self.load(&ctx);
        }
        ui.add_space(8.0);
        let mut pick = None;
        match &self.list {
            None => skeleton_rows(ui, 8),
            Some(Err(e)) => error(ui, e),
            Some(Ok(list)) if list.is_empty() => hint(ui, "Tidak ada batch yang cocok."),
            Some(Ok(list)) => {
                for b in list {
                    let genres = b.genres.iter().map(|g| g.name.as_str()).collect::<Vec<_>>().join(", ");
                    let r = list_item(ui, None, art(&b.poster), &b.title, &genres);
                    if r.row.clicked() || row_menu(&r.more, &["Lihat link download"]).is_some() {
                        pick = Some(b.clone());
                    }
                }
            }
        }
        if let Some(b) = pick {
            let slug = b.slug.clone();
            self.opened = Some(Opened { batch: b, job: Some(api::spawn(&ctx, move || api::fetch_batch(&slug))), data: None });
        }
    }

    fn detail(&mut self, ui: &mut Ui, art: &mut dyn FnMut(&str) -> Option<SizedTexture>) {
        let Some(o) = &self.opened else { return };
        let s = M3Theme::scheme(ui);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            let (r, _) = ui.allocate_exact_size(egui::vec2(120.0, 170.0), egui::Sense::hover());
            ui.painter().rect_filled(r, shape::SMALL, c(s.surface_container_high));
            if let Some(t) = art(&o.batch.poster) {
                egui::Image::from_texture(t).uv(cover_uv(t.size, r.size())).corner_radius(shape::SMALL).paint_at(ui, r);
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.add(egui::Label::new(RichText::new(&o.batch.title).text_style(type_style("headlineSmall"))).wrap());
                if let Some(Ok(d)) = &o.data {
                    let i = &d.info;
                    let facts: Vec<String> =
                        [i.kind.clone(), i.total_episode.as_ref().map(|e| format!("{e} episode")), i.score.as_ref().map(|x| format!("Skor {x}")), i.released.clone()]
                            .into_iter()
                            .flatten()
                            .collect();
                    hint(ui, &facts.join("  -  "));
                }
            });
        });
        ui.add_space(8.0);
        let d = match &o.data {
            None => {
                skeleton_lines(ui, 5);
                return;
            }
            Some(Err(e)) => return error(ui, e),
            Some(Ok(d)) => d,
        };
        if !d.synopsis.trim().is_empty() {
            panel(ui, |ui| {
                ui.label(RichText::new(d.synopsis.trim()).text_style(type_style("bodyMedium")).color(c(s.on_surface_variant)));
            });
        }
        if d.download_links.is_empty() {
            return hint(ui, "Batch ini belum punya link download.");
        }
        hint(ui, "Tiap set berisi file yang sama di host berbeda; set biasanya urut dari ukuran terkecil.");
        for g in &d.download_links {
            panel(ui, |ui| {
                ui.label(RichText::new(g.title.trim_start_matches("Download ").trim()).text_style(type_style("titleMedium")));
                for (n, set) in g.sets().iter().enumerate() {
                    ui.add_space(6.0);
                    ui.label(RichText::new(format!("Set {}", n + 1)).text_style(type_style("labelLarge")).color(c(s.on_surface_variant)));
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = Vec2::splat(8.0);
                        for l in *set {
                            if pill_chip(ui, false, &l.host).on_hover_text(&l.url).clicked() {
                                ui.ctx().open_url(egui::OpenUrl::new_tab(&l.url));
                            }
                        }
                    });
                }
            });
        }
    }
}
