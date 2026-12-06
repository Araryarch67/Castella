//! Episode player: resolves a direct MP4 from the episode's servers and plays it through
//! `ffmpeg` (video frames over a pipe into a texture, PCM into the in-app audio engine, whose
//! clock the video follows).
//!
//! shortcut: needs ffmpeg on PATH (desktop only); move to a linked decoder (e.g. ffmpeg-next)
//! for in-app playback on mobile.
//!
//! Modules: `playback` (the ffmpeg pipeline), `audio` (output device and clock), `resolve` (finding a stream), `overlay`
//! (controls over the video) and `page` (phone and desktop page layouts).

mod audio;
#[cfg(any(target_os = "android", test))]
mod convert;
#[cfg(target_os = "android")]
mod mediacodec;
mod overlay;
mod page;
mod playback;
mod resolve;
#[cfg(any(target_os = "android", test))]
mod subs;

pub use audio::db_label;
use audio::Audio;
use overlay::*;
pub use playback::Playback;
use playback::*;
use resolve::*;

#[cfg(not(target_os = "android"))]
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use castella::theme::{c, overlay};
use castella::*;
use eframe::egui::{self, Color32, ColorImage, Rect, RichText, Sense, TextureHandle, TextureOptions, Ui, Vec2, load::SizedTexture, pos2, vec2};

use crate::api::{self, Episode, EpisodeDetail, Slot};
use crate::history::{self, Kind};

pub struct Player {
    /// The list entry this was opened from, for "Lihat detail anime".
    pub source: Option<crate::api::Anime>,
    pub anime: String,
    pub poster: String,
    synopsis: String,
    /// The anime's episodes, newest first, as the detail page lists them.
    pub episodes: Vec<Episode>,
    pub episode_id: String,
    job: Option<Slot<Resolved>>,
    detail: Option<EpisodeDetail>,
    pub playback: Option<Playback>,
    url: Option<String>,
    /// Subtitle for the device player (Android); in-app playback burns it in through `Playback`.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    subtitle: Option<String>,
    embed: Option<String>,
    error: Option<String>,
    /// 0 = Auto, otherwise 1 + index into the episode's qualities.
    quality: usize,
    /// A specific server within the chosen quality (`None`: try them in order).
    server: Option<usize>,
    /// Label of the server playing now, e.g. "720p - odstream".
    server_label: Option<String>,
    show_quality: bool,
    autonext: bool,
    expanded: bool,
    /// Resume here after a quality switch.
    resume_at: f32,
    controls_until: f64,
    fullscreen: bool,
    scrub: Option<f32>,
    volume: u8,
    /// Volume to restore when unmuting.
    unmuted: u8,
    show_volume: bool,
    volume_drag: Option<f32>,
    /// Double-tap seek feedback: when it last happened and the seconds skipped in this burst.
    flash: Option<(f64, f32)>,
    /// When play/pause was last tapped, for the ripple ring.
    toggled_at: f64,
    /// Desktop episode list: grid instead of rows, and the episode it last scrolled to.
    episode_grid: bool,
    listed: String,
    filter: crate::pages::episode_filter::EpisodeFilter,
}

pub enum Action {
    None,
    Close,
}

impl Player {
    pub fn open(ctx: &egui::Context, anime: String, poster: String, synopsis: String, episodes: Vec<Episode>, episode_id: String) -> Self {
        let mut p = Self {
            source: None,
            anime,
            poster,
            synopsis,
            episodes,
            episode_id: String::new(),
            job: None,
            detail: None,
            playback: None,
            url: None,
            subtitle: None,
            embed: None,
            error: None,
            quality: 0,
            server: None,
            server_label: None,
            show_quality: false,
            autonext: true,
            expanded: false,
            resume_at: 0.0,
            controls_until: 0.0,
            fullscreen: false,
            scrub: None,
            volume: 100,
            unmuted: 100,
            show_volume: false,
            volume_drag: None,
            flash: None,
            toggled_at: f64::NEG_INFINITY,
            episode_grid: false,
            listed: String::new(),
            filter: Default::default(),
        };
        p.load(ctx, episode_id);
        p
    }

    /// Switch to another episode of the same anime.
    pub fn load(&mut self, ctx: &egui::Context, episode_id: String) {
        self.playback = None;
        self.detail = None;
        self.error = None;
        self.url = None;
        self.subtitle = None;
        self.embed = None;
        self.quality = 0;
        self.server = None;
        self.server_label = None;
        self.resume_at = 0.0;
        self.episode_id = episode_id.clone();
        self.job = Some(api::spawn(ctx, move || resolve(episode_id, None, None, None)));
    }

    fn reload_quality(&mut self, ctx: &egui::Context) {
        self.resume_at = self.playback.as_ref().map_or(0.0, |p| p.position());
        self.playback = None;
        self.error = None;
        let (id, known, q, server) = (self.episode_id.clone(), self.detail.clone(), self.quality.checked_sub(1), self.server);
        self.job = Some(api::spawn(ctx, move || resolve(id, known, q, server)));
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.job else { return };
        let Some(done) = job.lock().ok().and_then(|mut s| s.take()) else {
            return;
        };
        self.job = None;
        match done {
            Ok(r) => {
                self.embed = Some(r.embed);
                self.server_label = Some(r.server);
                self.detail = Some(r.episode);
                self.url = Some(r.url.clone());
                self.subtitle = r.subtitle.clone();
                // Android: streams its decoders cannot read (duration 0) go to the device's player,
                // and Blogger streams play through the proxy that adds their referer.
                #[cfg(target_os = "android")]
                let url = if r.duration > 0.0 { Some(api::playable(&r.url)) } else { None };
                #[cfg(not(target_os = "android"))]
                let url = Some(r.url);
                #[cfg(target_os = "android")]
                if url.is_none() {
                    self.open_external(ctx);
                }
                if let Some(url) = url {
                    let mut pb = Playback::new(url, r.duration, r.subtitle);
                    pb.set_volume(self.volume);
                    pb.start(ctx, self.resume_at);
                    self.playback = Some(pb);
                }
                // Local files have no source anime; they already live in Pustaka.
                if let Some(a) = &self.source {
                    history::record(Kind::Anime, &a.anime_id, &self.anime, &self.poster, &format!("Episode {}", self.number()), &self.episode_id);
                }
            }
            Err(e) => {
                // The error ends with the last embed tried; keep it for the browser fallback.
                self.embed = e.lines().nth(1).map(str::to_owned).or(self.embed.take());
                self.error = Some(e.lines().next().unwrap_or_default().to_owned());
            }
        }
    }

    /// Android: hand the resolved stream to the device's video player, or to the browser when
    /// no app takes video.
    #[cfg(target_os = "android")]
    pub(crate) fn open_external(&mut self, ctx: &egui::Context) {
        let Some(url) = &self.url else { return };
        let url = api::playable(url);
        if !crate::system::android::open_video(&url, self.subtitle.as_deref()) {
            ctx.open_url(egui::OpenUrl::same_tab(api::watch_page(&url)));
        }
    }

    fn episode(&self, id: &str) -> Option<&Episode> {
        self.episodes.iter().find(|e| e.episode_id == id)
    }

    pub fn number(&self) -> String {
        self.episode(&self.episode_id).and_then(|e| e.eps).map_or("?".to_owned(), |n| n.to_string())
    }

    fn quality_label(&self) -> String {
        match (self.quality, &self.detail) {
            (q, Some(d)) if q > 0 => d.server.qualities.get(q - 1).map_or("Auto".to_owned(), |x| x.title.clone()),
            _ => "Auto".to_owned(),
        }
    }

    /// Ambient-light texture of the current picture (desktop theater glow).
    fn ambient(&self) -> Option<SizedTexture> {
        self.playback.as_ref()?.ambient.as_ref().map(SizedTexture::from_handle)
    }

    /// Live video frame (or the last one), for the desktop now-playing panel.
    pub fn frame(&mut self, ctx: &egui::Context) -> Option<SizedTexture> {
        self.playback.as_mut()?.texture(ctx)
    }

    pub fn is_fullscreen(&self) -> bool {
        self.fullscreen
    }

    pub fn synopsis(&self) -> &str {
        &self.synopsis
    }

    pub fn volume(&self) -> u8 {
        self.volume
    }

    /// Episode number of the next episode, once the current one has resolved.
    pub fn next_number(&self) -> Option<String> {
        let id = self.next_id()?;
        Some(self.episode(&id).and_then(|e| e.eps).map_or("berikutnya".to_owned(), |n| n.to_string()))
    }

    fn next_id(&self) -> Option<String> {
        self.detail.as_ref().and_then(|d| d.next_episode.clone()).map(|n| n.episode_id)
    }

    /// Up to `n` episodes after the current one, in watch order, for the now-playing queue.
    pub fn upcoming(&self, n: usize) -> Vec<Episode> {
        let at = self.episodes.iter().position(|e| e.episode_id == self.episode_id).unwrap_or(0);
        self.episodes[..at].iter().rev().take(n).cloned().collect()
    }

    /// Position and duration in seconds while a stream is loaded.
    pub fn timeline(&self) -> Option<(f32, f32)> {
        self.playback.as_ref().map(|p| (p.position(), p.duration))
    }

    /// Server playing now ("720p - odstream"), or `None` while resolving.
    pub fn server(&self) -> Option<&str> {
        self.server_label.as_deref()
    }

    /// Whether a stream is still being looked up.
    pub fn resolving(&self) -> bool {
        self.job.is_some()
    }

    pub fn next(&mut self, ctx: &egui::Context) {
        if let Some(id) = self.next_id() {
            self.load(ctx, id);
        }
    }

    /// Playback progress 0..=1 for the mini player.
    pub fn progress(&self) -> Option<f32> {
        self.playback.as_ref().filter(|p| p.duration > 0.0).map(|p| p.position() / p.duration)
    }

    pub fn set_fullscreen(&mut self, ctx: &egui::Context, on: bool) {
        self.fullscreen = on;
        ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(on));
    }

    /// Background upkeep, also while the page is hidden (mini player): fetch results, autonext.
    pub fn tick(&mut self, ctx: &egui::Context) {
        self.poll(ctx);
        if self.playback.as_ref().is_some_and(|p| p.is_playing() && p.finished()) {
            match self.next_id().filter(|_| self.autonext) {
                Some(id) => self.load(ctx, id),
                None => {
                    if let Some(p) = &mut self.playback {
                        p.stop();
                    }
                }
            }
        }
        if self.playback.as_ref().is_some_and(Playback::is_playing) {
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
        }
    }

    pub fn apply_volume(&mut self, v: u8) {
        if self.volume > 0 {
            self.unmuted = self.volume;
        }
        self.volume = v;
        if let Some(pb) = &mut self.playback {
            pb.set_volume(v);
        }
    }

    /// Row of M3 assist chips under the video: quality and download.
    /// Resolution of the file actually playing, read from its name (e.g. `..._720p.mp4`).
    fn playing_resolution(&self) -> Option<String> {
        resolution_in(self.url.as_deref()?)
    }
}

/// "720p" from a file name like `Otakudesu.io_RMSK--09_720p.mp4`.
fn resolution_in(url: &str) -> Option<String> {
    let name = url.rsplit('/').next()?;
    name.match_indices('p').find_map(|(i, _)| {
        let digits: String = name[..i].chars().rev().take_while(char::is_ascii_digit).collect::<Vec<_>>().into_iter().rev().collect();
        (digits.len() >= 3 && digits.len() <= 4).then(|| format!("{digits}p"))
    })
}

pub fn clock(t: f32) -> String {
    let t = t.max(0.0) as u32;
    if t >= 3600 { format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60) } else { format!("{:02}:{:02}", t / 60, t % 60) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_resolution_from_file_name() {
        assert_eq!(super::resolution_in("https://cdn.odcloud.net/anime/Otakudesu.io_RMSK--09_720p.mp4").as_deref(), Some("720p"));
        assert_eq!(super::resolution_in("https://archive.org/download/x/video.mp4"), None);
    }

    #[test]
    fn clock_formats() {
        assert_eq!(super::clock(0.0), "00:00");
        assert_eq!(super::clock(1420.1), "23:40");
        assert_eq!(super::clock(3725.0), "1:02:05");
    }
}
