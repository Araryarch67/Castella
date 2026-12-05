//! Novels from SakuraNovel: a list to search, a novel's chapters, and a text reader.

use castella::theme::c;
use castella::*;
use eframe::egui::{self, RichText, Ui, load::SizedTexture, vec2};

use super::comic::chapter_row;
use super::{Standalone, error, hint, save_button, save_menu, take};
use crate::api::{self, Novel, NovelDetail, NovelText, Slot};
use crate::history::{self, Kind};

/// Widest a reading column gets: long lines are hard to follow.
const READ_W: f32 = 720.0;

pub struct NovelPage {
    query: String,
    list_job: Option<Slot<Vec<Novel>>>,
    list: Option<Result<Vec<Novel>, String>>,
    opened: Option<Opened>,
}

struct Opened {
    novel: Novel,
    job: Option<Slot<NovelDetail>>,
    data: Option<Result<NovelDetail, String>>,
    reading: Option<Reading>,
}

struct Reading {
    slug: String,
    job: Option<Slot<NovelText>>,
    data: Option<Result<NovelText, String>>,
}

impl Reading {
    fn open(ctx: &egui::Context, slug: String) -> Self {
        let s = slug.clone();
        Self { slug, job: Some(api::spawn(ctx, move || api::fetch_novel_chapter(&s))), data: None }
    }
}

impl Opened {
    /// Start reading `slug`, noting it in the history.
    fn read(&mut self, ctx: &egui::Context, slug: String) {
        let chapters = self.data.as_ref().and_then(|d| d.as_ref().ok()).map(|d| d.chapters.as_slice()).unwrap_or_default();
        let name = chapters.iter().find(|c| c.slug == slug).map_or("Chapter", |c| c.title.as_str());
        history::record(Kind::Novel, &self.novel.slug, &self.novel.title, &self.novel.poster, name, &slug);
        self.reading = Some(Reading::open(ctx, slug));
    }
}

impl NovelPage {
    /// Straight to one novel's page (from the history), with the list behind it.
    pub fn open_novel(ctx: &egui::Context, novel: Novel) -> Self {
        let mut p = Self::open(ctx);
        p.pick(ctx, novel);
        p
    }

    fn pick(&mut self, ctx: &egui::Context, n: Novel) {
        let slug = n.slug.clone();
        self.opened = Some(Opened { novel: n, job: Some(api::spawn(ctx, move || api::fetch_novel(&slug))), data: None, reading: None });
    }

    pub fn open(ctx: &egui::Context) -> Self {
        let mut p = Self { query: String::new(), list_job: None, list: None, opened: None };
        p.load(ctx);
        p
    }

    fn load(&mut self, ctx: &egui::Context) {
        let q = self.query.clone();
        self.list = None;
        self.list_job = Some(api::spawn(ctx, move || api::fetch_novels(&q)));
    }
}

impl Standalone for NovelPage {
    fn title(&self) -> &'static str {
        if self.opened.as_ref().is_some_and(|o| o.reading.is_some()) { "Baca novel" } else { "Novel" }
    }

    fn key(&self) -> Option<String> {
        let o = self.opened.as_ref()?;
        Some(o.reading.as_ref().map_or_else(|| o.novel.slug.clone(), |r| r.slug.clone()))
    }

    fn back(&mut self) -> bool {
        match &mut self.opened {
            Some(o) if o.reading.is_some() => o.reading = None,
            Some(_) => self.opened = None,
            None => return false,
        }
        true
    }

    fn page(&mut self, ui: &mut Ui, art: &mut dyn FnMut(&str) -> Option<SizedTexture>) {
        if let Some(done) = take(&mut self.list_job) {
            self.list = Some(done);
        }
        if let Some(o) = &mut self.opened {
            if let Some(done) = take(&mut o.job) {
                o.data = Some(done);
            }
            if let Some(r) = &mut o.reading
                && let Some(done) = take(&mut r.job)
            {
                r.data = Some(done);
            }
        }
        ui.add_space(56.0);
        match &self.opened {
            Some(o) if o.reading.is_some() => self.reader(ui),
            Some(_) => self.detail(ui, art),
            None => self.listing(ui, art),
        }
    }
}

impl NovelPage {
    fn listing(&mut self, ui: &mut Ui, art: &mut dyn FnMut(&str) -> Option<SizedTexture>) {
        let ctx = ui.ctx().clone();
        page_header(ui, "Novel");
        hint(ui, "Light novel terjemahan dari SakuraNovel, dibaca langsung di app.");
        ui.add_space(4.0);
        let field = search_field(ui, &mut self.query, "Cari novel");
        if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            self.load(&ctx);
        }
        ui.add_space(8.0);
        let mut pick = None;
        match &self.list {
            None => skeleton_rows(ui, 8),
            Some(Err(e)) => error(ui, e),
            Some(Ok(list)) if list.is_empty() => hint(ui, "Tidak ada novel yang cocok."),
            Some(Ok(list)) => {
                for n in list {
                    let r = list_item(ui, None, art(&n.poster), &n.title, &api::chapter_name(&n.latest_chapter));
                    if r.row.clicked() {
                        pick = Some(n.clone());
                    }
                    save_menu(&r.more, Kind::Novel, &n.slug, &n.title, &n.poster);
                }
            }
        }
        if let Some(n) = pick {
            self.pick(&ctx, n);
        }
    }

    fn detail(&mut self, ui: &mut Ui, art: &mut dyn FnMut(&str) -> Option<SizedTexture>) {
        let ctx = ui.ctx().clone();
        let Some(o) = &mut self.opened else { return };
        let s = M3Theme::scheme(ui);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            let (r, _) = ui.allocate_exact_size(vec2(120.0, 170.0), egui::Sense::hover());
            ui.painter().rect_filled(r, shape::SMALL, c(s.surface_container_high));
            if let Some(t) = art(&o.novel.poster) {
                egui::Image::from_texture(t).uv(cover_uv(t.size, r.size())).corner_radius(shape::SMALL).paint_at(ui, r);
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.add(egui::Label::new(RichText::new(&o.novel.title).text_style(type_style("headlineSmall"))).wrap());
                if let Some(Ok(d)) = &o.data {
                    let facts: Vec<String> =
                        [d.kind.clone(), d.status.clone(), d.rating.as_ref().map(|x| format!("Rating {x}"))].into_iter().flatten().filter(|f| !f.is_empty()).collect();
                    hint(ui, &facts.join("  -  "));
                    hint(ui, &d.genres.iter().map(|g| g.name.as_str()).collect::<Vec<_>>().join(", "));
                }
            });
        });
        ui.add_space(8.0);
        let d = match &o.data {
            None => {
                skeleton_lines(ui, 4);
                skeleton_rows(ui, 6);
                return;
            }
            Some(Err(e)) => return error(ui, e),
            Some(Ok(d)) => d,
        };
        let mut read = None;
        let (first, latest) = (d.chapters.last(), d.chapters.first());
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            let w = ui.available_width() - 12.0;
            if ui.add_enabled_ui(first.is_some(), |ui| icon_label_button(ui, ButtonKind::Filled, Icon::Library, "Mulai baca", vec2(w * 0.45, 52.0))).inner.clicked() {
                read = first.map(|c| c.slug.clone());
            }
            if ui.add_enabled_ui(latest.is_some(), |ui| button(ui, ButtonKind::Tonal, "Terbaru")).inner.clicked() {
                read = latest.map(|c| c.slug.clone());
            }
            save_button(ui, Kind::Novel, &o.novel.slug, &o.novel.title, &o.novel.poster, vec2(ui.available_width(), 52.0));
        });
        if !d.synopsis.trim().is_empty() {
            panel(ui, |ui| {
                ui.label(RichText::new(d.synopsis.trim()).text_style(type_style("bodyMedium")).color(c(s.on_surface_variant)));
            });
        }
        ui.label(RichText::new(format!("Chapter ({})", d.chapters.len())).text_style(type_style("headlineSmall")));
        ui.spacing_mut().item_spacing.y = 8.0;
        for ch in &d.chapters {
            if chapter_row(ui, &ch.title, &ch.date).clicked() {
                read = Some(ch.slug.clone());
            }
        }
        if let Some(slug) = read {
            o.read(&ctx, slug);
        }
    }

    fn reader(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let Some(r) = self.opened.as_ref().and_then(|o| o.reading.as_ref()) else { return };
        let s = M3Theme::scheme(ui);
        let width = ui.available_width().min(READ_W);
        let mut go = None;
        ui.horizontal_top(|ui| {
            ui.add_space((ui.available_width() - width) / 2.0);
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 16.0;
                let t = match &r.data {
                    None => return skeleton_lines(ui, 12),
                    Some(Err(e)) => return error(ui, e),
                    Some(Ok(t)) => t,
                };
                ui.label(RichText::new(&t.title).text_style(type_style("headlineSmall")));
                for p in &t.paragraphs {
                    ui.add(egui::Label::new(RichText::new(p).text_style(type_style("bodyLarge")).color(c(s.on_surface))).wrap());
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    if ui.add_enabled_ui(t.prev.is_some(), |ui| button(ui, ButtonKind::Tonal, "Sebelumnya")).inner.clicked() {
                        go = t.prev.clone();
                    }
                    if ui.add_enabled_ui(t.next.is_some(), |ui| button(ui, ButtonKind::Filled, "Berikutnya")).inner.clicked() {
                        go = t.next.clone();
                    }
                });
            });
        });
        if let (Some(slug), Some(o)) = (go, &mut self.opened) {
            o.read(&ctx, slug);
        }
    }
}
