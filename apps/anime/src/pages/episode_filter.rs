//! Episode filtering for long series: a number search plus M3 filter chips per 100 episodes.
//! Shared by the anime detail page and the player's episode list.

use castella::*;
use eframe::egui::{self, Ui, Vec2};

use crate::api::Episode;

/// Filters only appear past this many episodes; shorter lists are easy to scan.
const MIN_EPISODES: usize = 50;
const BLOCK: f64 = 100.0;

#[derive(Default)]
pub struct EpisodeFilter {
    pub query: String,
    /// Selected block: 0 is episodes 1-100, 1 is 101-200, ...
    pub block: Option<usize>,
}

impl EpisodeFilter {
    /// Search field and range chips (nothing for short lists). `id` keeps chip rows apart.
    pub fn ui(&mut self, ui: &mut Ui, id: &str, episodes: &[Episode]) {
        if episodes.len() <= MIN_EPISODES {
            return;
        }
        search_field(ui, &mut self.query, "Cari nomor episode");
        let highest = episodes.iter().filter_map(|e| e.eps).fold(0.0f64, f64::max);
        let blocks = (highest / BLOCK).ceil().max(1.0) as usize;
        egui::ScrollArea::horizontal()
            .id_salt((id, "blocks"))
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .scroll_source(egui::scroll_area::ScrollSource::ALL)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(8.0);
                    if pill_chip(ui, self.block.is_none(), "Semua").clicked() {
                        self.block = None;
                    }
                    for b in 0..blocks {
                        // Skip ranges the source has no episodes in.
                        let has = episodes.iter().any(|e| e.eps.is_some_and(|n| in_block(n, b)));
                        if !has {
                            continue;
                        }
                        let label = format!("{}-{}", b * 100 + 1, (b + 1) * 100);
                        if pill_chip(ui, self.block == Some(b), &label).clicked() {
                            self.block = if self.block == Some(b) { None } else { Some(b) };
                        }
                    }
                });
            });
    }

    pub fn active(&self) -> bool {
        !self.query.trim().is_empty() || self.block.is_some()
    }

    pub fn keep(&self, e: &Episode) -> bool {
        let q = self.query.trim();
        let by_query = q.is_empty() || e.eps.is_some_and(|n| n.to_string().contains(q));
        let by_block = self.block.is_none_or(|b| e.eps.is_some_and(|n| in_block(n, b)));
        by_query && by_block
    }
}

fn in_block(n: f64, b: usize) -> bool {
    n > b as f64 * BLOCK && n <= (b + 1) as f64 * BLOCK
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ep(n: f64) -> Episode {
        Episode { eps: Some(n), date: None, episode_id: n.to_string() }
    }

    #[test]
    fn filters_by_block_and_number() {
        let mut f = EpisodeFilter { block: Some(10), ..Default::default() };
        assert!(f.keep(&ep(1030.5)) && f.keep(&ep(1001.0)) && f.keep(&ep(1100.0)) && !f.keep(&ep(1000.0)) && !f.keep(&ep(1101.0)));
        f.block = None;
        f.query = "103".into();
        assert!(f.keep(&ep(1030.5)) && f.keep(&ep(103.0)) && !f.keep(&ep(13.0)));
    }
}
