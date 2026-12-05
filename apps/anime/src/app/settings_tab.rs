//! Pengaturan tab: the menu, or the section opened from it.

use super::*;

impl App {
    pub(crate) fn settings(&mut self, ui: &mut Ui) {
        padded(ui, SIDE, |ui| match self.settings_sub {
            Some(sub) => {
                if let Some(pick) = settings::sub_page(ui, sub) {
                    self.switch_provider(ui.ctx(), pick);
                }
            }
            None => self.settings_sub = settings::page(ui, &settings::User { name: "Asta", joined: "2 Des 2026" }),
        });
    }
}

impl App {
    /// Point every anime call at `src` and drop what came from the old provider.
    // shortcut: a player already open keeps resolving next episodes through the new provider;
    // store the source on the player if switching mid-episode turns out to matter.
    pub(crate) fn switch_provider(&mut self, ctx: &egui::Context, pick: settings::Pick) {
        match pick {
            settings::Pick::Anime(src) => api::set_anime_source(src),
            settings::Pick::Manga(src) => api::set_manga_source(src),
        }
        self.home = None;
        self.error = None;
        self.home_job = api::spawn(ctx, api::fetch_home);
        self.genres.clear();
        self.genres_job = None;
        self.genres_error = None;
        self.results = None;
        self.pager = None;
        self.more_job = None;
        self.searched.clear();
        self.detail = None;
    }
}
