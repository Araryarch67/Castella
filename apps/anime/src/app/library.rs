//! Pustaka tab: the watch and read history, and local video folders (finished batch
//! downloads, your own files) played in-app.

use super::*;
use crate::history::{self, Entry, Kind};
use crate::local::{self, Shelf};

impl App {
    pub(crate) fn library(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        // A dropped folder is added as is; a dropped video adds the folder it sits in.
        let dropped: Vec<std::path::PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        for p in dropped {
            self.import(if p.is_dir() { p } else { p.parent().map(Into::into).unwrap_or(p) });
            self.library_view = 2;
        }
        padded(ui, SIDE, |ui| {
            ui.add_space(56.0);
            if page_header(ui, "Pustaka").clicked() {
                self.tab = SETTINGS_TAB;
            }
            ui.add_space(12.0);
            search_field(ui, &mut self.library_query, "Cari di pustaka");
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (i, label) in ["Riwayat", "Disimpan", "Video lokal"].into_iter().enumerate() {
                    if pill_chip(ui, self.library_view == i, label).clicked() {
                        self.library_view = i;
                    }
                }
            });
            ui.add_space(4.0);
            match self.library_view {
                0 => self.entries(ui, history::list(), "Belum ada riwayat. Anime yang kamu tonton serta manga dan novel yang kamu baca akan muncul di sini.", true),
                1 => self.entries(ui, history::saved(), "Belum ada yang disimpan. Tekan Simpan di halaman anime, manga atau novel.", false),
                _ => self.local_videos(ui),
            }
        });
    }

    /// History or saved titles, newest first; tapping reopens the title.
    fn entries(&mut self, ui: &mut Ui, all: Vec<Entry>, empty: &str, clearable: bool) {
        let ctx = ui.ctx().clone();
        let q = self.library_query.to_lowercase();
        if all.is_empty() {
            ui.add_space(24.0);
            return hint(ui, empty);
        }
        let mut open = None;
        for e in all.iter().filter(|e| q.is_empty() || e.title.to_lowercase().contains(&q)) {
            let art = self.art(&ctx, &e.poster);
            let sub = [e.item.as_str(), e.kind.label(), &history::ago(e.at)].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join("  -  ");
            let r = list_item(ui, None, art, &e.title, &sub);
            if r.row.on_hover_text(&e.provider).clicked() {
                open = Some(e.clone());
            }
            if pages::row_menu(&r.more, &[if clearable { "Hapus dari riwayat" } else { "Hapus dari Pustaka" }]).is_some() {
                history::remove(e, !clearable);
            }
        }
        ui.add_space(8.0);
        if clearable && button(ui, ButtonKind::Text, "Hapus riwayat").clicked() {
            history::clear();
        }
        if let Some(e) = open {
            self.open_history(&ctx, e);
        }
    }

    /// Reopen a title on the provider it was watched or read on.
    fn open_history(&mut self, ctx: &egui::Context, e: Entry) {
        match e.kind {
            Kind::Anime => {
                if let Some(src) = api::AnimeSource::ALL.into_iter().find(|s| s.name() == e.provider && *s != api::anime_source()) {
                    self.switch_provider(ctx, settings::Pick::Anime(src));
                }
                let anime = api::Anime { title: e.title, poster: e.poster, episodes: None, release_day: None, score: None, status: None, anime_id: e.id };
                self.detail = Some(detail::Detail::open(ctx, anime));
            }
            Kind::Manga => {
                if let Some(src) = api::MangaSource::ALL.into_iter().find(|s| s.name() == e.provider && *s != api::manga_source()) {
                    self.switch_provider(ctx, settings::Pick::Manga(src));
                }
                self.comic = Some(comic::ComicPage::open(ctx, api::Comic { title: e.title, image: e.poster, chapter: None, link: e.id.clone() }, e.id));
            }
            Kind::Novel => {
                let n = api::Novel { title: e.title, slug: e.id, poster: e.poster, latest_chapter: String::new() };
                self.standalone = Some(Box::new(novel::NovelPage::open_novel(ctx, n)));
            }
        }
    }

    fn local_videos(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        // A folder from the dialog; a cancelled dialog comes back as an error and is ignored.
        if let Some(done) = self.folder_job.as_ref().and_then(|j| j.lock().ok().and_then(|mut s| s.take())) {
            self.folder_job = None;
            if let Ok(path) = done {
                self.import(path);
            }
        }
        let mut play = None;
        let mut remove = None;
        {
            panel(ui, |ui| {
                ui.label(RichText::new("Impor video").text_style(type_style("titleMedium")));
                hint(ui, "Pilih folder, tempel path-nya lalu tekan Enter, atau seret folder atau video ke jendela ini. Cocok untuk hasil download batch.");
                ui.add_space(4.0);
                #[cfg(not(target_os = "android"))]
                {
                    let picking = self.folder_job.is_some();
                    let label = if picking { "Memilih folder..." } else { "Pilih folder" };
                    if ui.add_enabled_ui(!picking, |ui| icon_label_button(ui, ButtonKind::Filled, Icon::Library, label, egui::vec2(200.0, 48.0))).inner.clicked() {
                        self.folder_job = Some(api::spawn(&ctx, local::pick_folder));
                    }
                }
                let field = search_field(ui, &mut self.import_path, "Contoh: D:\\Anime\\Frieren");
                if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    let path = std::mem::take(&mut self.import_path);
                    self.import(path.trim().trim_matches('"').into());
                }
            });
            if self.shelves.is_empty() {
                ui.add_space(24.0);
                return hint(ui, "Belum ada video. Impor folder untuk mulai menonton dari file lokal.");
            }
            let q = self.library_query.to_lowercase();
            for (si, shelf) in self.shelves.iter().enumerate() {
                let files: Vec<(usize, &std::path::PathBuf)> =
                    shelf.files.iter().enumerate().filter(|(_, f)| q.is_empty() || f.to_string_lossy().to_lowercase().contains(&q)).collect();
                if files.is_empty() && !q.is_empty() {
                    continue;
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(shelf.name()).text_style(type_style("titleLarge")));
                        hint(ui, &format!("{} video  -  {}", shelf.files.len(), shelf.path.display()));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(ui, Icon::Close, 36.0).on_hover_text("Hapus dari pustaka (file tidak dihapus)").clicked() {
                            remove = Some(si);
                        }
                        #[cfg(not(target_os = "android"))]
                        if button(ui, ButtonKind::Text, "Buka di Explorer").on_hover_text("Tampilkan folder ini di file manager").clicked() {
                            local::reveal(&shelf.path);
                        }
                    });
                });
                if shelf.files.is_empty() {
                    hint(ui, "Tidak ada file video di folder ini.");
                }
                for (i, f) in files {
                    let name = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    let ext = f.extension().map(|s| s.to_string_lossy().to_uppercase()).unwrap_or_default();
                    let r = list_item(ui, Some(i + 1), None, &name, &ext);
                    if r.row.clicked() || pages::row_menu(&r.more, &["Putar"]).is_some() {
                        play = Some((si, i));
                    }
                }
            }
        }
        if let Some(si) = remove {
            self.shelves.remove(si);
            local::save(&self.shelves);
        }
        if let Some((si, i)) = play {
            self.play_local(&ctx, si, i);
        }
    }

    /// Add a folder (rescanned if already there) and save the list.
    fn import(&mut self, path: std::path::PathBuf) {
        if !path.is_dir() {
            return;
        }
        self.shelves.retain(|s| s.path != path);
        self.shelves.push(Shelf::scan(path));
        local::save(&self.shelves);
    }

    /// Open the player on file `i` of a folder; the folder is the episode list.
    fn play_local(&mut self, ctx: &egui::Context, shelf: usize, i: usize) {
        let s = &self.shelves[shelf];
        // The player lists episodes newest first, like the API does.
        let episodes = s
            .files
            .iter()
            .enumerate()
            .rev()
            .map(|(n, f)| api::Episode { eps: Some(n as f64 + 1.0), date: f.file_stem().map(|x| x.to_string_lossy().into_owned()), episode_id: f.display().to_string() })
            .collect();
        self.player = Some(player::Player::open(ctx, s.name(), String::new(), String::new(), episodes, s.files[i].display().to_string()));
        self.player_open = true;
    }
}

fn hint(ui: &mut Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).text_style(type_style("bodyMedium")).color(ui.visuals().weak_text_color())).wrap());
}
