//! Episode player: resolves a direct MP4 from the episode's servers and plays it through
//! `ffmpeg` (video frames over a pipe into a texture) and `ffplay` (audio, no window).
//!
//! shortcut: needs ffmpeg/ffplay on PATH (desktop only) and audio/video are only started
//! together, not clock-synced; move to a linked decoder (e.g. ffmpeg-next + cpal) for mobile.

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use castella::theme::{c, overlay};
use castella::*;
use eframe::egui::{self, Color32, ColorImage, Rect, RichText, Sense, TextureHandle, TextureOptions, Ui, Vec2, load::SizedTexture, pos2, vec2};

use crate::api::{self, Episode, EpisodeDetail, Slot};

const W: usize = 854;
const H: usize = 480;

fn command(program: &str) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flashing up per process
    }
    cmd
}

/// Input options for HTTP sources: a browser user agent (some CDNs refuse ffmpeg's) and
/// reconnects, so a dropped connection resumes instead of ending playback.
const HTTP_IN: [&str; 8] = ["-user_agent", "Mozilla/5.0", "-reconnect", "1", "-reconnect_streamed", "1", "-reconnect_delay_max", "5"];

fn ffmpeg_installed() -> bool {
    command("ffprobe").arg("-version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// Duration in seconds, retried once: the CDN often answers slowly on the first request.
fn probe_duration(url: &str) -> Option<f32> {
    (0..2).find_map(|_| {
        let out = command("ffprobe")
            .args(["-v", "error", "-rw_timeout", "15000000", "-user_agent", "Mozilla/5.0", "-show_entries", "format=duration", "-of", "default=nw=1:nk=1", url])
            .stdin(Stdio::null())
            .output()
            .ok()?;
        String::from_utf8_lossy(&out.stdout).trim().parse().ok()
    })
}

/// One playing (or paused) video. Pausing and seeking restart the decoders at the new position.
pub struct Playback {
    url: String,
    pub duration: f32,
    /// Where the current decoder run started, in seconds.
    start: f32,
    playing: bool,
    /// Set by the reader when the first frame of the current run arrives.
    first_frame: Arc<Mutex<Option<Instant>>>,
    frame: Arc<Mutex<Option<ColorImage>>>,
    texture: Option<TextureHandle>,
    video: Option<Child>,
    /// Audio decoder and ffplay, joined by a relay thread in this process.
    audio: Vec<Child>,
    run: Arc<AtomicU64>,
    /// 0..=100; 0 means muted (no audio process).
    pub volume: u8,
}

impl Playback {
    fn new(url: String, duration: f32) -> Self {
        Self {
            url,
            duration,
            start: 0.0,
            playing: false,
            first_frame: Arc::default(),
            frame: Arc::default(),
            texture: None,
            video: None,
            audio: Vec::new(),
            run: Arc::default(),
            volume: 100,
        }
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// Playing but no frame decoded yet for this run.
    pub fn buffering(&self) -> bool {
        self.playing && self.first_frame.lock().map(|f| f.is_none()).unwrap_or(false)
    }

    pub fn position(&self) -> f32 {
        let since = if self.playing { self.first_frame.lock().ok().and_then(|f| *f).map(|t| t.elapsed().as_secs_f32()) } else { None };
        (self.start + since.unwrap_or(0.0)).min(self.duration.max(0.0))
    }

    pub fn finished(&self) -> bool {
        self.duration > 0.0 && self.position() >= self.duration - 0.3
    }

    fn start(&mut self, ctx: &egui::Context, at: f32) {
        self.stop();
        self.start = at.clamp(0.0, (self.duration - 1.0).max(0.0));
        self.playing = true;
        let run = self.run.fetch_add(1, Ordering::SeqCst) + 1;
        *self.first_frame.lock().unwrap() = None;
        let ss = format!("{:.2}", self.start);
        let scale = format!("scale={W}:{H}:force_original_aspect_ratio=decrease,pad={W}:{H}:(ow-iw)/2:(oh-ih)/2");
        let video = command("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error", "-re"])
            .args(HTTP_IN)
            .args(["-ss", &ss, "-i", &self.url, "-an", "-vf", &scale, "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .stdin(Stdio::null())
            .spawn();
        self.audio = self.spawn_audio(self.start);
        if let Ok(mut v) = video {
            if let Some(mut out) = v.stdout.take() {
                let (frame, first, runs, ctx) = (self.frame.clone(), self.first_frame.clone(), self.run.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let mut buf = vec![0u8; W * H * 4];
                    while out.read_exact(&mut buf).is_ok() && runs.load(Ordering::SeqCst) == run {
                        if let Ok(mut f) = first.lock() {
                            f.get_or_insert_with(Instant::now);
                        }
                        if let Ok(mut f) = frame.lock() {
                            *f = Some(ColorImage::from_rgba_unmultiplied([W, H], &buf));
                        }
                        ctx.request_repaint();
                    }
                });
            }
            self.video = Some(v);
        }
    }

    /// Audio is decoded by ffmpeg and relayed through this process into ffplay's stdin, so if
    /// the app exits (even by crashing) ffplay hits end of input and stops instead of playing on.
    fn spawn_audio(&self, at: f32) -> Vec<Child> {
        if self.volume == 0 {
            return Vec::new();
        }
        let decoder = command("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error"])
            .args(HTTP_IN)
            .args(["-ss", &format!("{at:.2}"), "-i", &self.url, "-vn", "-f", "s16le", "-ar", "48000", "-ac", "2", "-"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .stdin(Stdio::null())
            .spawn();
        let Ok(mut decoder) = decoder else { return Vec::new() };
        let player = command("ffplay")
            .args(["-nodisp", "-autoexit", "-loglevel", "error", "-f", "s16le", "-ar", "48000", "-ch_layout", "stereo", "-volume", &self.volume.to_string(), "-i", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut player) = player else {
            let _ = decoder.kill();
            let _ = decoder.wait();
            return Vec::new();
        };
        if let (Some(mut from), Some(mut to)) = (decoder.stdout.take(), player.stdin.take()) {
            std::thread::spawn(move || {
                let _ = std::io::copy(&mut from, &mut to);
            });
        }
        vec![decoder, player]
    }

    /// ffplay takes its volume at launch, so a change restarts only the audio at the current position.
    pub fn set_volume(&mut self, volume: u8) {
        if volume == self.volume {
            return;
        }
        self.volume = volume;
        for mut a in self.audio.drain(..) {
            let _ = a.kill();
            let _ = a.wait();
        }
        if self.playing {
            self.audio = self.spawn_audio(self.position());
        }
    }

    fn stop(&mut self) {
        if self.playing {
            self.start = self.position();
        }
        self.playing = false;
        self.run.fetch_add(1, Ordering::SeqCst);
        for mut ch in self.video.take().into_iter().chain(self.audio.drain(..)) {
            let _ = ch.kill();
            let _ = ch.wait();
        }
    }

    pub fn toggle(&mut self, ctx: &egui::Context) {
        if self.playing {
            self.stop();
        } else if self.finished() {
            self.start(ctx, 0.0);
        } else {
            self.start(ctx, self.start);
        }
    }

    pub fn seek(&mut self, ctx: &egui::Context, to: f32) {
        self.start(ctx, to);
    }

    /// Latest decoded frame as a texture.
    fn texture(&mut self, ctx: &egui::Context) -> Option<SizedTexture> {
        if let Some(img) = self.frame.lock().ok().and_then(|mut f| f.take()) {
            match &mut self.texture {
                Some(t) => t.set(img, TextureOptions::LINEAR),
                None => self.texture = Some(ctx.load_texture("video-frame", img, TextureOptions::LINEAR)),
            }
        }
        self.texture.as_ref().map(SizedTexture::from_handle)
    }
}

impl Drop for Playback {
    fn drop(&mut self) {
        self.stop();
    }
}

struct Resolved {
    episode: EpisodeDetail,
    url: String,
    embed: String,
    duration: f32,
}

fn resolve(id: String, known: Option<EpisodeDetail>, quality: Option<usize>) -> Result<Resolved, String> {
    let episode = match known {
        Some(e) => e,
        None => api::fetch_episode(&id)?,
    };
    if !ffmpeg_installed() {
        return Err("Pemutar butuh ffmpeg. Pasang ffmpeg (winget install ffmpeg) lalu coba lagi.".to_owned());
    }
    let (url, embed, duration) = api::resolve_stream(&episode, quality, probe_duration)?;
    Ok(Resolved { episode, url, embed, duration })
}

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
    embed: Option<String>,
    error: Option<String>,
    /// 0 = Auto, otherwise 1 + index into the episode's qualities.
    quality: usize,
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
            embed: None,
            error: None,
            quality: 0,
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
        self.embed = None;
        self.quality = 0;
        self.resume_at = 0.0;
        self.episode_id = episode_id.clone();
        self.job = Some(api::spawn(ctx, move || resolve(episode_id, None, None)));
    }

    fn reload_quality(&mut self, ctx: &egui::Context) {
        self.resume_at = self.playback.as_ref().map_or(0.0, |p| p.position());
        self.playback = None;
        self.error = None;
        let (id, known, q) = (self.episode_id.clone(), self.detail.clone(), self.quality.checked_sub(1));
        self.job = Some(api::spawn(ctx, move || resolve(id, known, q)));
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let Some(job) = &self.job else { return };
        let Some(done) = job.lock().ok().and_then(|mut s| s.take()) else { return };
        self.job = None;
        match done {
            Ok(r) => {
                self.embed = Some(r.embed);
                self.detail = Some(r.episode);
                self.url = Some(r.url.clone());
                let mut pb = Playback::new(r.url, r.duration);
                pb.volume = self.volume;
                pb.start(ctx, self.resume_at);
                self.playback = Some(pb);
            }
            Err(e) => {
                // The error ends with the last embed tried; keep it for the browser fallback.
                self.embed = e.lines().nth(1).map(str::to_owned).or(self.embed.take());
                self.error = Some(e.lines().next().unwrap_or_default().to_owned());
            }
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

    fn next_id(&self) -> Option<String> {
        self.detail.as_ref().and_then(|d| d.next_episode.clone()).map(|n| n.episode_id)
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

    pub fn page(&mut self, ui: &mut Ui, poster: Option<SizedTexture>, side: f32) -> Action {
        let ctx = ui.ctx().clone();
        self.tick(&ctx);
        let mut action = Action::None;
        let keys = ctx.input(|i| (i.key_pressed(egui::Key::Space), i.key_pressed(egui::Key::ArrowLeft), i.key_pressed(egui::Key::ArrowRight), i.key_pressed(egui::Key::Escape), i.key_pressed(egui::Key::F)));
        if let Some(pb) = &mut self.playback {
            if keys.0 {
                pb.toggle(&ctx);
            }
            if keys.1 {
                pb.seek(&ctx, pb.position() - 10.0);
            }
            if keys.2 {
                pb.seek(&ctx, pb.position() + 10.0);
            }
        }
        if keys.4 {
            self.set_fullscreen(&ctx, !self.fullscreen);
        }
        if self.show_quality {
            self.quality_sheet(&ctx);
        } else if keys.3 {
            if self.fullscreen {
                self.set_fullscreen(&ctx, false);
            } else {
                action = Action::Close;
            }
        }

        let width = ui.available_width();
        // Taller than 16:9 on a phone so the player owns the top of the page; capped on wide windows.
        let height = if self.fullscreen { ui.available_height() } else { (width * 0.8).min(ui.available_height() * 0.6).max(width * 9.0 / 16.0) };
        let (rect, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
        if self.video(ui, rect, &resp, poster) {
            action = Action::Close;
        }
        if self.fullscreen {
            return action;
        }

        ui.add_space(4.0);
        egui::Frame::new().inner_margin(egui::Margin::symmetric(side as i8, 0)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 16.0;
            self.settings(ui);
            self.error_card(ui);
            self.info(ui);
            ui.add_space(4.0);
            self.episode_strip(ui);
        });
        action
    }

    /// Video surface with auto-hiding overlay controls. Returns true when back was pressed.
    fn video(&mut self, ui: &mut Ui, rect: Rect, resp: &egui::Response, poster: Option<SizedTexture>) -> bool {
        let ctx = ui.ctx().clone();
        let now = ui.input(|i| i.time);
        if resp.hovered() && ui.input(|i| i.pointer.is_moving()) || resp.clicked() {
            self.controls_until = now + 3.0;
        }
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 0, Color32::BLACK);
        let frame = self.playback.as_mut().and_then(|pb| pb.texture(&ctx));
        match (frame, poster) {
            (Some(t), _) => {
                let fit = t.size * (rect.width() / t.size.x).min(rect.height() / t.size.y);
                p.image(t.id, Rect::from_center_size(rect.center(), fit), Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            (None, Some(t)) => {
                p.image(t.id, rect, cover_uv(t.size, rect.size()), Color32::from_gray(70));
            }
            _ => {}
        }

        let playing = self.playback.as_ref().is_some_and(Playback::is_playing);
        let loading = self.job.is_some() || self.playback.as_ref().is_some_and(Playback::buffering);
        let show = (!playing || now < self.controls_until || self.scrub.is_some()) && !loading || self.error.is_some();
        if show {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        }
        let on = Color32::WHITE;
        let mut back = false;
        if show {
            // Scrim: light overall dim plus top/bottom gradients so the controls stay legible.
            p.rect_filled(rect, 0, Color32::from_black_alpha(50));
            fade(&p, rect, rect.top(), rect.top() + 96.0, Color32::from_black_alpha(170), Color32::TRANSPARENT);
            fade(&p, rect, rect.bottom() - 130.0, rect.bottom(), Color32::TRANSPARENT, Color32::from_black_alpha(200));
        }
        if loading {
            p.rect_filled(rect, 0, Color32::from_black_alpha(90));
            let at = rect.center() - vec2(0.0, 14.0);
            paint_loading_indicator(ui, Rect::from_center_size(at, Vec2::splat(56.0)), true);
            let status = if self.job.is_some() { "Mencari server..." } else { "Menyiapkan video..." };
            p.text(at + vec2(0.0, 40.0), egui::Align2::CENTER_TOP, status, type_style("labelLarge").resolve(ui.style()), Color32::WHITE);
        }
        let (pos, duration) = self.playback.as_ref().map_or((0.0, 0.0), |pb| (self.scrub.unwrap_or_else(|| pb.position()), pb.duration));
        let progress = if duration > 0.0 { pos / duration } else { 0.0 };

        if loading {
            let top = Rect::from_min_size(rect.min + vec2(4.0, 4.0), Vec2::splat(48.0));
            let back = ui.new_child(egui::UiBuilder::new().max_rect(top)).add(|ui: &mut Ui| standard_icon_button(ui, Icon::ArrowBack, 48.0, on)).clicked();
            return back;
        }
        if !show {
            // Hidden controls: wavy progress along the bottom edge.
            paint_wavy_progress(ui, Rect::from_min_max(pos2(rect.left() + 12.0, rect.bottom() - 14.0), pos2(rect.right() - 12.0, rect.bottom() - 2.0)), progress, playing);
            if resp.clicked() {
                self.controls_until = now + 3.0;
            }
            if resp.double_clicked() {
                self.set_fullscreen(&ctx, !self.fullscreen);
            }
            return false;
        }

        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        // Top: back and title.
        let top = Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(rect.width() - 8.0, 48.0));
        child.scope_builder(egui::UiBuilder::new().max_rect(top).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            back = standard_icon_button(ui, Icon::ArrowBack, 48.0, on).clicked();
            ui.add(egui::Label::new(RichText::new(format!("{}  -  Episode {}", self.anime, self.number())).text_style(type_style("titleSmall")).color(on)).truncate());
        });

        let c0 = rect.center() - vec2(0.0, 12.0);
        if let Some(pb) = self.playback.as_mut() {
            // Centre transport: tonal replay/forward around an M3 Expressive shape button that
            // is a flower while paused and morphs into a slowly turning cookie while playing.
            let gap = (rect.width() * 0.26).clamp(92.0, 140.0);
            for (dx, icon, delta) in [(-gap, Icon::Replay10, -10.0), (gap, Icon::Forward10, 10.0)] {
                let r = Rect::from_center_size(c0 + vec2(dx, 0.0), Vec2::splat(52.0));
                if child.put(r, |ui: &mut Ui| tonal_overlay_button(ui, icon, 52.0)).clicked() {
                    pb.seek(&ctx, pb.position() + delta);
                }
            }
            let playing_now = pb.is_playing();
            let m = ctx.animate_value_with_time(child.scope_id().with("morph"), if playing_now { 1.0 } else { 0.0 }, 0.35);
            let r = child.interact(Rect::from_center_size(c0, Vec2::splat(88.0)), child.scope_id().with("play"), Sense::click());
            let layer = if r.is_pointer_button_down_on() { state::PRESSED } else if r.hovered() { state::HOVER } else { 0.0 };
            let size = if r.is_pointer_button_down_on() { 80.0 } else { 88.0 };
            let spin = (now as f32 * 0.6) * m;
            // Translucent over video (like the tonal buttons, a bit stronger) so the picture shows through.
            let fill = Color32::from_white_alpha((64.0 + 255.0 * layer * 1.5) as u8);
            paint_morph_shape(child.painter(), Rect::from_center_size(c0, Vec2::splat(size)), shapes::FLOWER, shapes::COOKIE_4, m, spin, fill);
            let icon = if playing_now { Icon::Pause } else { Icon::Play };
            paint_icon(child.painter(), Rect::from_center_size(c0 + vec2(if playing_now { 0.0 } else { 2.0 }, 0.0), Vec2::splat(34.0)), icon, Color32::WHITE);
            if r.clicked() {
                pb.toggle(&ctx);
            }
            if playing_now {
                ctx.request_repaint();
            }
        }

        // Bottom row: time on the left (volume slider replaces it while open); next and fullscreen on the right.
        let row = Rect::from_min_max(pos2(rect.left() + 8.0, rect.bottom() - 84.0), pos2(rect.right() - 8.0, rect.bottom() - 40.0));
        let label = if duration > 0.0 { format!("{} / {}", clock(pos), clock(duration)) } else { String::new() };
        let mut toggle_fs = false;
        let mut next = None;
        let next_id = self.next_id();
        child.scope_builder(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            self.volume_control(ui);
            if !self.show_volume {
                ui.add_space(4.0);
                ui.label(RichText::new(label).text_style(type_style("labelLarge")).color(on));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let icon = if self.fullscreen { Icon::FullscreenExit } else { Icon::Fullscreen };
                toggle_fs = standard_icon_button(ui, icon, 44.0, on).clicked();
                if let Some(id) = &next_id
                    && standard_icon_button(ui, Icon::SkipNext, 44.0, on).on_hover_text("Episode berikutnya").clicked()
                {
                    next = Some(id.clone());
                }
            });
        });
        if let Some(id) = next {
            self.load(&ctx, id);
            return back;
        }
        if toggle_fs || resp.double_clicked() {
            self.set_fullscreen(&ctx, !self.fullscreen);
        }

        // Wavy seek bar along the bottom.
        if let Some(pb) = &mut self.playback {
            let bar = Rect::from_min_max(pos2(rect.left() + 16.0, rect.bottom() - 40.0), pos2(rect.right() - 16.0, rect.bottom() - 8.0));
            let mut v = progress;
            let moving = pb.is_playing() && self.scrub.is_none();
            let sr = child.put(bar, |ui: &mut Ui| wavy_slider(ui, &mut v, bar.width(), moving));
            if sr.dragged() || sr.changed() {
                self.scrub = Some(v * pb.duration);
                self.controls_until = now + 3.0;
            }
            if sr.drag_stopped() || (sr.clicked() && !sr.dragged()) {
                pb.seek(&ctx, v * pb.duration);
                self.scrub = None;
            }
        }
        back
    }

    /// Volume icon button (tap: mute/unmute) and, when expanded, an M3 slider next to it.
    fn volume_control(&mut self, ui: &mut Ui) {
        let shown = self.volume_drag.unwrap_or(self.volume as f32 / 100.0);
        let icon = if shown <= 0.0 { Icon::VolumeOff } else { Icon::VolumeUp };
        let r = standard_icon_button(ui, icon, 44.0, Color32::WHITE);
        if r.clicked() {
            if self.show_volume {
                let v = if self.volume == 0 { self.unmuted.max(10) } else { 0 };
                self.apply_volume(v);
            } else {
                self.show_volume = true;
            }
        }
        if r.secondary_clicked() {
            self.show_volume = !self.show_volume;
        }
        if self.show_volume {
            let mut v = shown;
            let sr = wavy_slider(ui, &mut v, 110.0, false);
            if sr.dragged() || sr.changed() {
                self.volume_drag = Some(v);
                self.controls_until = ui.input(|i| i.time) + 3.0;
            }
            if sr.drag_stopped() || (sr.clicked() && !sr.dragged()) {
                self.apply_volume((v * 100.0).round() as u8);
                self.volume_drag = None;
            }
        }
    }

    fn apply_volume(&mut self, v: u8) {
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

    /// Settings for this episode as an M3 list in one card: quality, autonext, download.
    fn settings(&mut self, ui: &mut Ui) {
        let s = M3Theme::scheme(ui);
        let quality = match (self.quality, self.playing_resolution()) {
            (0, Some(r)) => format!("Otomatis - sedang {r}"),
            (0, None) => "Otomatis".to_owned(),
            (_, _) => self.quality_label(),
        };
        let url = self.url.clone();
        egui::Frame::new().fill(c(s.surface_container)).corner_radius(shape::EXTRA_LARGE).inner_margin(egui::Margin::symmetric(0, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            if setting_row(ui, Icon::Tune, "Kualitas video", &quality, Trailing::Chevron, true).clicked() {
                self.show_quality = true;
            }
            let mut auto = self.autonext;
            if setting_row(ui, Icon::SkipNext, "Lanjut otomatis", "Putar episode berikutnya saat selesai", Trailing::Switch(&mut auto), true).clicked() {
                auto = !auto;
            }
            self.autonext = auto;
            let sub = if url.is_some() { "Buka file MP4 di browser" } else { "Tersedia setelah video siap" };
            if setting_row(ui, Icon::Download, "Unduh episode", sub, Trailing::Chevron, url.is_some()).clicked()
                && let Some(u) = url
            {
                ui.ctx().open_url(egui::OpenUrl::new_tab(u));
            }
        });
    }

    fn error_card(&mut self, ui: &mut Ui) {
        let Some(err) = self.error.clone() else { return };
        let s = M3Theme::scheme(ui);
        egui::Frame::new().fill(c(s.error_container)).corner_radius(shape::LARGE).inner_margin(egui::Margin::same(16)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(err).text_style(type_style("bodyMedium")).color(c(s.on_error_container)));
            ui.horizontal(|ui| {
                if button(ui, ButtonKind::Filled, "Coba lagi").clicked() {
                    let ctx = ui.ctx().clone();
                    self.reload_quality(&ctx);
                }
                let embed = self.embed.clone().filter(|e| e.starts_with("http"));
                if let Some(embed) = embed.filter(|_| button(ui, ButtonKind::Text, "Buka di browser").clicked()) {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(embed));
                }
            });
        });
    }

    /// Poster avatar, anime title, episode and date, then the synopsis.
    fn info(&mut self, ui: &mut Ui) {
        let s = M3Theme::scheme(ui);
        let ctx = ui.ctx().clone();
        let date = self.episode(&self.episode_id).and_then(|e| e.date.clone()).map(|d| d.replace(',', " "));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            let (r, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
            let tex = ctx.data(|d| d.get_temp::<SizedTexture>(egui::Id::unique("player-poster")));
            match tex {
                Some(t) => {
                    egui::Image::from_texture(t).uv(cover_uv(t.size, r.size())).corner_radius(shape::FULL).paint_at(ui, r);
                }
                None => {
                    ui.painter().circle_filled(r.center(), 28.0, c(s.surface_container_highest));
                }
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.set_max_width(ui.available_width());
                ui.add(egui::Label::new(RichText::new(&self.anime).text_style(type_style("titleLarge"))).wrap());
                let mut sub = format!("Episode {}", self.number());
                if let Some(d) = date {
                    sub = format!("{sub}  -  {d}");
                }
                ui.label(RichText::new(sub).text_style(type_style("bodyMedium")).color(c(s.on_surface_variant)));
            });
        });
        if self.synopsis.is_empty() {
            return;
        }
        // egui's max_rows elides per paragraph, so collapsed shows the first paragraph only.
        let more = self.synopsis.contains("

");
        let text = if self.expanded { self.synopsis.clone() } else { self.synopsis.split("

").next().unwrap_or_default().to_owned() };
        let mut job = egui::text::LayoutJob::single_section(text, egui::TextFormat::simple(type_style("bodyLarge").resolve(ui.style()), c(s.on_surface_variant)));
        job.wrap.max_width = ui.available_width();
        if !self.expanded {
            job.wrap.max_rows = 4;
        }
        let g = ui.painter().layout_job(job);
        let elided = g.elided || more;
        let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
        ui.painter().galley(r.min, g, Color32::PLACEHOLDER);
        if elided || self.expanded {
            ui.add_space(-8.0);
            let label = if self.expanded { "Ringkas" } else { "Selengkapnya" };
            if ui.add(egui::Label::new(RichText::new(label).text_style(type_style("labelLarge")).color(c(s.primary))).sense(Sense::click())).clicked() {
                self.expanded = !self.expanded;
            }
        }
    }

    /// M3 modal bottom sheet listing Auto plus every quality the episode offers.
    fn quality_sheet(&mut self, ctx: &egui::Context) {
        let auto_sub = match self.playing_resolution() {
            Some(r) => format!("Pilih server tercepat - sekarang {r}"),
            None => "Pilih server tercepat".to_owned(),
        };
        let mut options = vec![("Otomatis".to_owned(), auto_sub)];
        if let Some(d) = &self.detail {
            options.extend(d.server.qualities.iter().map(|q| (q.title.clone(), format!("{} server", q.server_list.len()))));
        }
        let mut pick = None;
        let open = bottom_sheet(ctx, "quality-sheet", |ui| {
            ui.add_space(4.0);
            egui::Frame::new().inner_margin(egui::Margin { left: 28, right: 28, top: 0, bottom: 12 }).show(ui, |ui| {
                ui.label(RichText::new("Kualitas video").text_style(type_style("titleLarge")));
                ui.label(RichText::new("Video dilanjutkan dari posisi yang sama.").text_style(type_style("bodyMedium")).color(ui.visuals().weak_text_color()));
            });
            for (i, (title, sub)) in options.iter().enumerate() {
                if choice_row(ui, title, Some(sub), self.quality == i).clicked() {
                    pick = Some(i);
                }
            }
        });
        if let Some(i) = pick {
            self.show_quality = false;
            if i != self.quality {
                self.quality = i;
                self.reload_quality(ctx);
            }
        } else if !open {
            self.show_quality = false;
        }
    }

    fn episode_strip(&mut self, ui: &mut Ui) {
        if self.episodes.is_empty() {
            return;
        }
        let s = M3Theme::scheme(ui);
        ui.label(RichText::new(format!("Daftar Episode ({})", self.episodes.len())).text_style(type_style("headlineSmall")));
        let mut pick = None;
        egui::ScrollArea::horizontal().id_salt("episode-strip").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                for e in self.episodes.iter().rev() {
                    let on = e.episode_id == self.episode_id;
                    let (r, resp) = ui.allocate_exact_size(vec2(76.0, 76.0), Sense::click());
                    let (base, fg) = if on { (c(s.primary), c(s.on_primary)) } else { (c(s.surface_container_high), c(s.on_surface)) };
                    let layer = if resp.is_pointer_button_down_on() { state::PRESSED } else if resp.hovered() { state::HOVER } else { 0.0 };
                    // M3 Expressive shapes: the current episode is a turning flower, the rest are
                    // 6-sided cookies that bloom into a flower on hover.
                    let m = ui.ctx().animate_value_with_time(resp.id.with("bloom"), if on || resp.hovered() { 1.0 } else { 0.0 }, 0.25);
                    let spin = if on { ui.input(|i| i.time) as f32 * 0.4 } else { m * 0.4 };
                    let size = if resp.is_pointer_button_down_on() { 70.0 } else { 76.0 };
                    paint_morph_shape(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(size)), shapes::COOKIE_6, shapes::FLOWER, m, spin, overlay(base, fg, layer));
                    if on {
                        ui.ctx().request_repaint();
                    }
                    let n = e.eps.map_or("?".to_owned(), |n| n.to_string());
                    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, n, egui::FontId::new(20.0, weight_family(BOLD)), fg);
                    if resp.clicked() && !on {
                        pick = Some(e.episode_id.clone());
                    }
                }
            });
        });
        if let Some(id) = pick {
            let ctx = ui.ctx().clone();
            self.load(&ctx, id);
        }
    }
}

enum Trailing<'a> {
    Chevron,
    Switch(&'a mut bool),
}

/// M3 two-line list row: leading icon, title and supporting text that wraps, trailing chevron
/// or switch. Disabled rows are dimmed and ignore taps.
fn setting_row(ui: &mut Ui, icon: Icon, title: &str, sub: &str, trailing: Trailing, enabled: bool) -> egui::Response {
    let s = M3Theme::scheme(ui);
    let width = ui.available_width();
    let text_w = width - 56.0 - 72.0;
    let dim = |col: Color32| if enabled { col } else { col.gamma_multiply(state::DISABLED_CONTENT) };
    let tg = ui.painter().layout(title.to_owned(), type_style("titleMedium").resolve(ui.style()), dim(c(s.on_surface)), text_w);
    let sg = ui.painter().layout(sub.to_owned(), type_style("bodyMedium").resolve(ui.style()), dim(c(s.on_surface_variant)), text_w);
    let h = (tg.size().y + 2.0 + sg.size().y + 24.0).max(72.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(vec2(width, h), sense);
    if enabled && (resp.hovered() || resp.is_pointer_button_down_on()) {
        let a = if resp.is_pointer_button_down_on() { state::PRESSED } else { state::HOVER };
        ui.painter().rect_filled(r, 0, c(s.on_surface).gamma_multiply(a));
    }
    paint_icon(ui.painter(), Rect::from_center_size(pos2(r.left() + 32.0, r.center().y), Vec2::splat(22.0)), icon, dim(c(s.on_surface_variant)));
    let top = r.center().y - (tg.size().y + 2.0 + sg.size().y) / 2.0;
    let th = tg.size().y;
    ui.painter().galley(pos2(r.left() + 56.0, top), tg, Color32::PLACEHOLDER);
    ui.painter().galley(pos2(r.left() + 56.0, top + th + 2.0), sg, Color32::PLACEHOLDER);
    match trailing {
        Trailing::Chevron => paint_icon(ui.painter(), Rect::from_center_size(pos2(r.right() - 32.0, r.center().y), Vec2::splat(18.0)), Icon::ChevronRight, dim(c(s.on_surface_variant))),
        Trailing::Switch(on) => {
            let area = Rect::from_center_size(pos2(r.right() - 44.0, r.center().y), vec2(52.0, 32.0));
            ui.new_child(egui::UiBuilder::new().max_rect(area)).add(|ui: &mut Ui| switch(ui, on));
        }
    }
    resp
}

/// Filled tonal icon button for use over video: translucent white container, white icon.
fn tonal_overlay_button(ui: &mut Ui, icon: Icon, size: f32) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let layer = if resp.is_pointer_button_down_on() { state::PRESSED } else if resp.hovered() { state::HOVER } else { 0.0 };
    ui.painter().circle_filled(r.center(), size / 2.0, Color32::from_white_alpha((36.0 + 255.0 * layer) as u8));
    paint_icon(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(size * 0.5)), icon, Color32::WHITE);
    resp
}

/// Vertical gradient band across `rect` from `y0` (`top`) to `y1` (`bottom`).
fn fade(p: &egui::Painter, rect: Rect, y0: f32, y1: f32, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(pos2(rect.left(), y0), top);
    mesh.colored_vertex(pos2(rect.right(), y0), top);
    mesh.colored_vertex(pos2(rect.left(), y1), bottom);
    mesh.colored_vertex(pos2(rect.right(), y1), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    p.add(mesh);
}

/// "720p" from a file name like `Otakudesu.io_RMSK--09_720p.mp4`.
fn resolution_in(url: &str) -> Option<String> {
    let name = url.rsplit('/').next()?;
    name.match_indices('p').find_map(|(i, _)| {
        let digits: String = name[..i].chars().rev().take_while(char::is_ascii_digit).collect::<Vec<_>>().into_iter().rev().collect();
        (digits.len() >= 3 && digits.len() <= 4).then(|| format!("{digits}p"))
    })
}

fn clock(t: f32) -> String {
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
