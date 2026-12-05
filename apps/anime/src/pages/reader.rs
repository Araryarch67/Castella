//! Manga reader: continuous vertical scroll (webtoon style) or one page at a time, with
//! auto-hiding top and bottom bars, chapter navigation and lazy page loading.

use castella::theme::c;
use castella::*;
use eframe::egui::{self, Color32, Rect, RichText, Sense, Ui, pos2, vec2};

use crate::api::{self, Chapter, ChapterRef, Images, Slot};
use crate::history::{self, Kind};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Scroll,
    Pages,
}

pub struct Reader {
    pub manga: String,
    /// Comic slug and cover, for the read history.
    comic_id: String,
    poster: String,
    /// The manga's chapters, newest first.
    chapters: Vec<ChapterRef>,
    pub slug: String,
    job: Option<Slot<Chapter>>,
    data: Option<Chapter>,
    error: Option<String>,
    bars: bool,
    mode: Mode,
    page: usize,
    progress: f32,
    /// The next chapter was prefetched for this one.
    warmed: bool,
}

pub enum Action {
    None,
    Close,
}

impl Reader {
    pub fn open(ctx: &egui::Context, manga: String, comic_id: String, poster: String, chapters: Vec<ChapterRef>, slug: String) -> Self {
        let mut r = Self {
            manga,
            comic_id,
            poster,
            chapters,
            slug: String::new(),
            job: None,
            data: None,
            error: None,
            bars: true,
            mode: Mode::Scroll,
            page: 0,
            progress: 0.0,
            warmed: false,
        };
        r.load(ctx, None, slug);
        r
    }

    fn load(&mut self, ctx: &egui::Context, images: Option<&mut Images>, slug: String) {
        if let (Some(images), Some(d)) = (images, &self.data) {
            images.forget_pages(&d.images);
        }
        self.data = None;
        self.error = None;
        self.page = 0;
        self.progress = 0.0;
        self.warmed = false;
        self.bars = true;
        self.slug = slug.clone();
        history::record(Kind::Manga, &self.comic_id, &self.manga, &self.poster, &self.label(), &slug);
        self.job = Some(api::spawn(ctx, move || api::fetch_chapter(&slug)));
    }

    pub fn label(&self) -> String {
        self.chapters.iter().find(|c| c.slug == self.slug).map(|c| c.chapter.clone()).or_else(|| self.data.as_ref().map(|d| d.chapter_title.clone())).unwrap_or_default()
    }

    fn neighbours(&self) -> (Option<String>, Option<String>) {
        match &self.data {
            Some(d) => (d.navigation.previous_chapter.clone(), d.navigation.next_chapter.clone()),
            None => (None, None),
        }
    }

    pub fn page_ui(&mut self, ui: &mut Ui, images: &mut Images) -> Action {
        let ctx = ui.ctx().clone();
        if !self.warmed
            && self.progress > 0.5
            && let (_, Some(next)) = self.neighbours()
        {
            self.warmed = true;
            api::warm_chapter(next);
        }
        if let Some(done) = self.job.as_ref().and_then(|j| j.lock().ok().and_then(|mut s| s.take())) {
            self.job = None;
            match done {
                Ok(d) => self.data = Some(d),
                Err(e) => self.error = Some(e),
            }
        }
        let mut action = Action::None;
        let (prev, next) = self.neighbours();
        let mut go: Option<String> = None;
        let count = self.data.as_ref().map_or(0, |d| d.images.len());
        let keys = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::PageUp),
                i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::PageDown) || i.key_pressed(egui::Key::Space),
            )
        });
        if keys.0 {
            action = Action::Close;
        }
        if self.mode == Mode::Pages {
            if keys.1 {
                self.step(-1, count, &prev, &mut go);
            }
            if keys.2 {
                self.step(1, count, &next, &mut go);
            }
        }

        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0, Color32::BLACK);
        match (&self.data, &self.error) {
            (_, Some(e)) => {
                let e = e.clone();
                ui.scope_builder(egui::UiBuilder::new().max_rect(full.shrink(32.0)).layout(egui::Layout::top_down(egui::Align::Center)), |ui| {
                    ui.add_space(full.height() * 0.35);
                    ui.label(RichText::new(e).text_style(type_style("bodyMedium")).color(ui.visuals().error_fg_color));
                    if button(ui, ButtonKind::Filled, "Coba lagi").clicked() {
                        go = Some(self.slug.clone());
                    }
                });
            }
            (None, None) => {
                // A page-shaped skeleton where the first page will land.
                let w = full.width().min(full.height() / 1.45);
                paint_skeleton(ui, Rect::from_center_size(full.center(), vec2(w, w * 1.45)), 0);
            }
            (Some(d), None) => {
                let urls = d.images.clone();
                match self.mode {
                    Mode::Scroll => self.scroll_view(ui, images, &urls, &next, &mut go),
                    Mode::Pages => self.pages_view(ui, images, &urls, &prev, &next, &mut go),
                }
            }
        }

        if self.bars {
            if self.top_bar(ui, full) {
                action = Action::Close;
            }
            self.bottom_bar(ui, full, count, &prev, &next, &mut go);
        }
        if let Some(slug) = go {
            self.load(&ctx, Some(images), slug);
        }
        action
    }

    fn step(&mut self, dir: i32, count: usize, chapter: &Option<String>, go: &mut Option<String>) {
        let target = self.page as i32 + dir;
        if target < 0 || target >= count as i32 {
            if let Some(c) = chapter {
                *go = Some(c.clone());
            }
        } else {
            self.page = target as usize;
        }
    }

    fn scroll_view(&mut self, ui: &mut Ui, images: &mut Images, urls: &[String], next: &Option<String>, go: &mut Option<String>) {
        let ctx = ui.ctx().clone();
        let out = egui::ScrollArea::vertical().id_salt(("reader", self.slug.clone())).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let width = ui.available_width();
            // Load only pages near the viewport.
            let near = ui.clip_rect().expand2(vec2(0.0, 2400.0));
            for url in urls {
                let guess = Rect::from_min_size(ui.cursor().min, vec2(width, width * 1.45));
                let tex = if near.intersects(guess) { images.get_page(&ctx, url) } else { None };
                let h = tex.map_or(width * 1.45, |t| width * t.size.y / t.size.x.max(1.0));
                let (r, resp) = ui.allocate_exact_size(vec2(width, h), Sense::click());
                match tex {
                    Some(t) => {
                        ui.painter().image(t.id, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
                    }
                    None => paint_skeleton(ui, r, 0),
                }
                if resp.clicked() {
                    self.bars = !self.bars;
                }
            }
            end_of_chapter(ui, next, go);
            ui.add_space(96.0);
        });
        let max = (out.content_size.y - out.inner_rect.height()).max(1.0);
        self.progress = (out.state.clamped_offset().y / max).clamp(0.0, 1.0);
    }

    fn pages_view(&mut self, ui: &mut Ui, images: &mut Images, urls: &[String], prev: &Option<String>, next: &Option<String>, go: &mut Option<String>) {
        let ctx = ui.ctx().clone();
        let full = ui.max_rect();
        let count = urls.len();
        self.page = self.page.min(count.saturating_sub(1));
        self.progress = if count > 1 { self.page as f32 / (count - 1) as f32 } else { 1.0 };
        let tex = urls.get(self.page).and_then(|u| images.get_page(&ctx, u));
        // Preload the next two pages.
        for u in urls.iter().skip(self.page + 1).take(2) {
            images.get_page(&ctx, u);
        }
        match tex {
            Some(t) => {
                let fit = t.size * (full.width() / t.size.x).min(full.height() / t.size.y);
                ui.painter().image(t.id, Rect::from_center_size(full.center(), fit), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            None => {
                let w = full.width().min(full.height() / 1.45);
                paint_skeleton(ui, Rect::from_center_size(full.center(), vec2(w, w * 1.45)), 0);
            }
        }
        // Tap zones: left third back, right third forward, middle toggles the bars.
        let resp = ui.interact(full, ui.scope_id().with("pages"), Sense::click());
        if let Some(p) = resp.interact_pointer_pos().filter(|_| resp.clicked()) {
            let third = full.width() / 3.0;
            if p.x < full.left() + third {
                self.step(-1, count, prev, go);
            } else if p.x > full.right() - third {
                self.step(1, count, next, go);
            } else {
                self.bars = !self.bars;
            }
        }
    }

    /// Top app bar: back, titles, reading-mode toggle. Returns true on back.
    fn top_bar(&mut self, ui: &mut Ui, full: Rect) -> bool {
        let s = M3Theme::scheme(ui);
        let bar = Rect::from_min_size(full.min, vec2(full.width(), 64.0));
        ui.painter().rect_filled(bar, 0, c(s.surface_container).gamma_multiply(0.96));
        let mut back = false;
        let label = self.label();
        ui.scope_builder(egui::UiBuilder::new().max_rect(bar.shrink2(vec2(4.0, 8.0))).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            back = standard_icon_button(ui, Icon::ArrowBack, 48.0, c(s.on_surface)).clicked();
            let right = 132.0;
            ui.allocate_ui(vec2((ui.available_width() - right).max(40.0), 48.0), |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.add(egui::Label::new(RichText::new(&self.manga).text_style(type_style("labelMedium")).color(c(s.on_surface_variant))).truncate());
                    ui.add(egui::Label::new(RichText::new(label).text_style(type_style("titleMedium"))).truncate());
                });
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(4.0);
                let (icon, text) = match self.mode {
                    Mode::Scroll => (Icon::ChevronDown, "Gulir"),
                    Mode::Pages => (Icon::ChevronRight, "Halaman"),
                };
                if crate::detail::toggle_chip(ui, Some(icon), text, true).on_hover_text("Ganti mode baca").clicked() {
                    self.mode = if self.mode == Mode::Scroll { Mode::Pages } else { Mode::Scroll };
                }
            });
        });
        back
    }

    /// Bottom bar: previous chapter, progress, next chapter (and a page slider in page mode).
    fn bottom_bar(&mut self, ui: &mut Ui, full: Rect, count: usize, prev: &Option<String>, next: &Option<String>, go: &mut Option<String>) {
        let s = M3Theme::scheme(ui);
        let bar = Rect::from_min_max(pos2(full.left(), full.bottom() - 80.0), full.max);
        ui.painter().rect_filled(bar, 0, c(s.surface_container).gamma_multiply(0.96));
        ui.scope_builder(egui::UiBuilder::new().max_rect(bar.shrink2(vec2(8.0, 8.0))).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            let p = ui.add_enabled_ui(prev.is_some(), |ui| standard_icon_button(ui, Icon::SkipPrevious, 48.0, c(s.on_surface))).inner;
            if p.on_hover_text("Chapter sebelumnya").clicked() {
                *go = prev.clone();
            }
            let w = ui.available_width() - 56.0;
            ui.allocate_ui(vec2(w, 64.0), |ui| {
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    let text = match self.mode {
                        Mode::Pages if count > 0 => {
                            format!("Halaman {} dari {}", self.page + 1, count)
                        }
                        _ => format!("{}%", (self.progress * 100.0).round()),
                    };
                    ui.label(RichText::new(text).text_style(type_style("labelLarge")).color(c(s.on_surface_variant)));
                    let mut v = self.progress;
                    let r = wavy_slider(ui, &mut v, w - 16.0, false);
                    if self.mode == Mode::Pages && count > 1 && (r.changed() || r.dragged()) {
                        self.page = (v * (count - 1) as f32).round() as usize;
                    }
                });
            });
            let n = ui.add_enabled_ui(next.is_some(), |ui| standard_icon_button(ui, Icon::SkipNext, 48.0, c(s.on_surface))).inner;
            if n.on_hover_text("Chapter berikutnya").clicked() {
                *go = next.clone();
            }
        });
    }
}

fn end_of_chapter(ui: &mut Ui, next: &Option<String>, go: &mut Option<String>) {
    let s = M3Theme::scheme(ui);
    ui.add_space(32.0);
    ui.vertical_centered(|ui| {
        ui.spacing_mut().item_spacing.y = 12.0;
        ui.label(RichText::new("Akhir chapter").text_style(type_style("titleMedium")).color(c(s.on_surface_variant)));
        match next {
            Some(n) => {
                if icon_label_button(ui, ButtonKind::Filled, Icon::SkipNext, "Chapter berikutnya", vec2(240.0, 52.0)).clicked() {
                    *go = Some(n.clone());
                }
            }
            None => {
                ui.label(RichText::new("Ini chapter terbaru.").text_style(type_style("bodyMedium")).color(c(s.on_surface_variant)));
            }
        }
    });
}
