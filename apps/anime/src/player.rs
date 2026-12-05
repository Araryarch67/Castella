//! Episode player: resolves a direct MP4 from the episode's servers and plays it through
//! `ffmpeg` (video frames over a pipe into a texture) and `ffplay` (audio, no window).
//!
//! shortcut: needs ffmpeg/ffplay on PATH (desktop only) and audio/video are only started
//! together, not clock-synced; move to a linked decoder (e.g. ffmpeg-next + cpal) for mobile.

use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use castella::theme::{c, overlay};
use castella::*;
use eframe::egui::{self, Color32, ColorImage, Rect, RichText, Sense, TextureHandle, TextureOptions, Ui, Vec2, load::SizedTexture, pos2, vec2};

use crate::api::{self, Episode, EpisodeDetail, Slot};

const W: usize = 854;
const H: usize = 480;
/// Output frame rate; the in-app pacer (not ffmpeg -re) shows frames on this clock so pause can
/// freeze the pipeline and resume instantly.
const FPS: f64 = 24000.0 / 1001.0;
/// Decoded frames buffered ahead of the pacer (1.6 MB each), to ride out network jitter.
const AHEAD: usize = 24;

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
    /// Frames shown in the current run; position is `start + shown / FPS`.
    shown: Arc<AtomicU64>,
    /// Paused: the pacer stops consuming (ffmpeg blocks on its pipe) and ffplay is suspended.
    paused: Arc<AtomicBool>,
    frame: Arc<Mutex<Option<ColorImage>>>,
    texture: Option<TextureHandle>,
    /// 16x9 average-colour thumbnail of the picture, drawn stretched (bilinear) as ambient light.
    ambient: Option<TextureHandle>,
    frames: u64,
    video: Option<Child>,
    /// Audio decoder and ffplay, joined by a relay thread in this process.
    audio: Vec<Child>,
    run: Arc<AtomicU64>,
    /// 0..=100, applied to the PCM in the relay so changes are heard immediately.
    pub volume: u8,
    gain: Arc<AtomicU8>,
}

impl Playback {
    fn new(url: String, duration: f32) -> Self {
        Self {
            url,
            duration,
            start: 0.0,
            playing: false,
            shown: Arc::default(),
            paused: Arc::default(),
            frame: Arc::default(),
            texture: None,
            ambient: None,
            frames: 0,
            video: None,
            audio: Vec::new(),
            run: Arc::default(),
            volume: 100,
            gain: Arc::new(AtomicU8::new(100)),
        }
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// Playing but no frame decoded yet for this run.
    pub fn buffering(&self) -> bool {
        self.playing && self.shown.load(Ordering::SeqCst) == 0
    }

    pub fn position(&self) -> f32 {
        let played = self.shown.load(Ordering::SeqCst) as f64 / FPS;
        (self.start + played as f32).min(self.duration.max(0.0))
    }

    pub fn finished(&self) -> bool {
        self.duration > 0.0 && self.position() >= self.duration - 0.3
    }

    fn start(&mut self, ctx: &egui::Context, at: f32) {
        self.stop();
        self.start = at.clamp(0.0, (self.duration - 1.0).max(0.0));
        self.playing = true;
        let run = self.run.fetch_add(1, Ordering::SeqCst) + 1;
        self.shown.store(0, Ordering::SeqCst);
        self.paused.store(false, Ordering::SeqCst);
        let ss = format!("{:.2}", self.start);
        let scale = format!("fps=24000/1001,scale={W}:{H}:force_original_aspect_ratio=decrease,pad={W}:{H}:(ow-iw)/2:(oh-ih)/2");
        let video = command("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error"])
            .args(HTTP_IN)
            .args(["-ss", &ss, "-i", &self.url, "-an", "-vf", &scale, "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .stdin(Stdio::null())
            .spawn();
        self.audio = self.spawn_audio(self.start);
        if let Ok(mut v) = video {
            if let Some(mut out) = v.stdout.take() {
                let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(AHEAD);
                let runs = self.run.clone();
                // Reader: decode ahead into the bounded queue; blocks (and so does ffmpeg) when full.
                std::thread::spawn(move || {
                    loop {
                        let mut buf = vec![0u8; W * H * 4];
                        if out.read_exact(&mut buf).is_err() || runs.load(Ordering::SeqCst) != run || tx.send(buf).is_err() {
                            break;
                        }
                    }
                });
                let (frame, shown, paused, runs, ctx) = (self.frame.clone(), self.shown.clone(), self.paused.clone(), self.run.clone(), ctx.clone());
                // Pacer: show frame n at n / FPS on a clock that excludes paused time.
                std::thread::spawn(move || {
                    let mut base: Option<Instant> = None;
                    let mut n = 0u64;
                    while runs.load(Ordering::SeqCst) == run {
                        if paused.load(Ordering::SeqCst) {
                            base = None;
                            std::thread::sleep(Duration::from_millis(15));
                            continue;
                        }
                        let Ok(buf) = rx.recv_timeout(Duration::from_millis(100)) else {
                            if rx.try_recv() == Err(std::sync::mpsc::TryRecvError::Disconnected) {
                                break;
                            }
                            continue;
                        };
                        let at = Duration::from_secs_f64(n as f64 / FPS);
                        let b = *base.get_or_insert_with(|| Instant::now() - at);
                        if let Some(wait) = (b + at).checked_duration_since(Instant::now()) {
                            std::thread::sleep(wait);
                        }
                        if runs.load(Ordering::SeqCst) != run {
                            break;
                        }
                        if let Ok(mut f) = frame.lock() {
                            *f = Some(ColorImage::from_rgba_unmultiplied([W, H], &buf));
                        }
                        n += 1;
                        shown.store(n, Ordering::SeqCst);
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
        let decoder = command("ffmpeg")
            .args(["-hide_banner", "-loglevel", "error"])
            .args(HTTP_IN)
            .args(["-ss", &format!("{at:.2}"), "-i", &self.url, "-vn", "-f", "s16le", "-ar", "48000", "-ac", "2", "-"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .stdin(Stdio::null())
            .spawn();
        let Ok(mut decoder) = decoder else {
            return Vec::new();
        };
        let player = command("ffplay")
            .args(["-nodisp", "-autoexit", "-loglevel", "error", "-f", "s16le", "-ar", "48000", "-ch_layout", "stereo", "-i", "-"])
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
            let gain = self.gain.clone();
            std::thread::spawn(move || {
                use std::io::Write;
                let mut buf = vec![0u8; 8192];
                loop {
                    let n = match from.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => n & !1,
                    };
                    // Perceptual curve: linear slider positions sound even across the range.
                    let g = (gain.load(Ordering::Relaxed) as f32 / 100.0).powi(2);
                    if g < 0.999 {
                        for s in buf[..n].as_chunks_mut::<2>().0 {
                            let v = (i16::from_le_bytes([s[0], s[1]]) as f32 * g) as i16;
                            s.copy_from_slice(&v.to_le_bytes());
                        }
                    }
                    if to.write_all(&buf[..n]).is_err() {
                        break;
                    }
                }
            });
        }
        vec![decoder, player]
    }

    /// Takes effect on the next audio chunk (a few ms); no process restart.
    pub fn set_volume(&mut self, volume: u8) {
        self.volume = volume;
        self.gain.store(volume, Ordering::Relaxed);
    }

    /// Freeze in place: no process is killed, so resuming needs no reconnect or seek.
    fn pause(&mut self) {
        self.playing = false;
        self.paused.store(true, Ordering::SeqCst);
        if let Some(ffplay) = self.audio.get(1) {
            suspend(ffplay, true);
        }
    }

    fn resume(&mut self) {
        self.playing = true;
        self.paused.store(false, Ordering::SeqCst);
        match self.audio.get(1) {
            Some(ffplay) => suspend(ffplay, false),
            None => self.audio = self.spawn_audio(self.position()),
        }
    }

    fn stop(&mut self) {
        if self.playing || self.paused.load(Ordering::SeqCst) {
            self.start = self.position();
        }
        self.playing = false;
        self.paused.store(false, Ordering::SeqCst);
        self.shown.store(0, Ordering::SeqCst);
        self.run.fetch_add(1, Ordering::SeqCst);
        for mut ch in self.video.take().into_iter().chain(self.audio.drain(..)) {
            let _ = ch.kill();
            let _ = ch.wait();
        }
    }

    pub fn toggle(&mut self, ctx: &egui::Context) {
        if self.playing {
            self.pause();
        } else if self.paused.load(Ordering::SeqCst) && !self.finished() {
            self.resume();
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
            if self.frames.is_multiple_of(6) {
                let glow = ambient_of(&img);
                match &mut self.ambient {
                    Some(t) => t.set(glow, TextureOptions::LINEAR),
                    None => self.ambient = Some(ctx.load_texture("video-ambient", glow, TextureOptions::LINEAR)),
                }
            }
            self.frames += 1;
            match &mut self.texture {
                Some(t) => t.set(img, TextureOptions::LINEAR),
                None => self.texture = Some(ctx.load_texture("video-frame", img, TextureOptions::LINEAR)),
            }
        }
        self.texture.as_ref().map(SizedTexture::from_handle)
    }
}

/// Suspend or resume a child process (ffplay) so its audio output freezes and continues in place.
#[cfg(windows)]
fn suspend(child: &Child, on: bool) {
    use std::os::windows::io::AsRawHandle;
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtSuspendProcess(handle: *mut std::ffi::c_void) -> i32;
        fn NtResumeProcess(handle: *mut std::ffi::c_void) -> i32;
    }
    // SAFETY: the handle belongs to a live Child we own; both calls only take a process handle.
    unsafe {
        if on {
            NtSuspendProcess(child.as_raw_handle());
        } else {
            NtResumeProcess(child.as_raw_handle());
        }
    }
}

#[cfg(not(windows))]
fn suspend(child: &Child, on: bool) {
    let _ = Command::new("kill").arg(if on { "-STOP" } else { "-CONT" }).arg(child.id().to_string()).status();
}

/// Average colour of each cell of a 16x9 grid over the frame (sampled sparsely to stay cheap).
fn ambient_of(img: &ColorImage) -> ColorImage {
    let (gw, gh) = (16, 9);
    let [w, h] = img.resolution();
    let mut px = Vec::with_capacity(gw * gh);
    for gy in 0..gh {
        for gx in 0..gw {
            let (mut r, mut g, mut b, mut n) = (0u32, 0u32, 0u32, 0u32);
            for sy in 0..4 {
                for sx in 0..4 {
                    let x = (gx * (w / gw) + sx * (w / gw) / 4 + w / gw / 8).min(w - 1);
                    let y = (gy * (h / gh) + sy * (h / gh) / 4 + h / gh / 8).min(h - 1);
                    let c = img.pixels()[y * w + x];
                    r += c.r() as u32;
                    g += c.g() as u32;
                    b += c.b() as u32;
                    n += 1;
                }
            }
            px.push(Color32::from_rgb((r / n) as u8, (g / n) as u8, (b / n) as u8));
        }
    }
    ColorImage::new([gw, gh], px)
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
    let (url, embed, duration) = stream(&id, &episode, quality)?;
    // Resolve the next episode in the background, so autonext / "next" starts without the server search.
    if let Some(next) = episode.next_episode.clone() {
        std::thread::spawn(move || {
            if let Ok(ep) = api::fetch_episode(&next.episode_id) {
                let _ = stream(&next.episode_id, &ep, quality);
            }
        });
    }
    Ok(Resolved { episode, url, embed, duration })
}

/// Resolved stream per (episode, quality): server search plus ffprobe is the slow part of opening
/// an episode, so it runs once per session.
fn stream(id: &str, episode: &EpisodeDetail, quality: Option<usize>) -> Result<(String, String, f32), String> {
    type Streams = std::sync::LazyLock<Mutex<std::collections::HashMap<(String, Option<usize>), (String, String, f32)>>>;
    static STREAMS: Streams = std::sync::LazyLock::new(Mutex::default);
    let key = (id.to_owned(), quality);
    if let Some(hit) = STREAMS.lock().ok().and_then(|s| s.get(&key).cloned()) {
        return Ok(hit);
    }
    let found = api::resolve_stream(episode, quality, probe_duration)?;
    if let Ok(mut s) = STREAMS.lock() {
        s.insert(key, found.clone());
    }
    Ok(found)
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
    /// Double-tap seek feedback: when it last happened and the seconds skipped in this burst.
    flash: Option<(f64, f32)>,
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
            flash: None,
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
        let Some(done) = job.lock().ok().and_then(|mut s| s.take()) else {
            return;
        };
        self.job = None;
        match done {
            Ok(r) => {
                self.embed = Some(r.embed);
                self.detail = Some(r.episode);
                self.url = Some(r.url.clone());
                let mut pb = Playback::new(r.url, r.duration);
                pb.set_volume(self.volume);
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
        let keys = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Space),
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::Escape),
                i.key_pressed(egui::Key::F),
            )
        });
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

        if !self.fullscreen && ui.available_width() >= 1000.0 {
            return self.theater(ui, poster, action);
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
            self.episode_strip(ui, false);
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
        // YouTube-style double tap: left third back 10s, right third forward 10s, middle fullscreen.
        let mut toggle_fs = false;
        if resp.double_clicked()
            && let Some(at) = resp.interact_pointer_pos()
        {
            let third = (at.x - rect.left()) / rect.width();
            let delta = if third < 1.0 / 3.0 {
                -10.0
            } else if third > 2.0 / 3.0 {
                10.0
            } else {
                0.0
            };
            match self.playback.as_mut() {
                Some(pb) if delta != 0.0 => {
                    pb.seek(&ctx, pb.position() + delta);
                    let total = match self.flash {
                        Some((t, s)) if now - t < 1.0 && s.signum() == delta.signum() => s + delta,
                        _ => delta,
                    };
                    self.flash = Some((now, total));
                    self.controls_until = 0.0;
                }
                _ => toggle_fs = true,
            }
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

        if let Some((t, secs)) = self.flash {
            let age = (now - t) as f32;
            if age > 0.8 {
                self.flash = None;
            } else {
                // Half-moon ripple on the tapped side with the skipped seconds.
                let a = (1.0 - age / 0.8).clamp(0.0, 1.0);
                let right = secs > 0.0;
                let cx = if right { rect.right() + rect.height() * 0.35 } else { rect.left() - rect.height() * 0.35 };
                p.circle_filled(pos2(cx, rect.center().y), rect.height() * 0.85, Color32::from_white_alpha((40.0 * a) as u8));
                let tx = if right { rect.right() - rect.width() / 6.0 } else { rect.left() + rect.width() / 6.0 };
                let icon = if right { Icon::Forward10 } else { Icon::Replay10 };
                let fg = Color32::from_white_alpha((255.0 * a) as u8);
                paint_icon(&p, Rect::from_center_size(pos2(tx, rect.center().y - 14.0), Vec2::splat(32.0)), icon, fg);
                let label = format!("{}{} detik", if right { "+" } else { "-" }, secs.abs() as i32);
                p.text(pos2(tx, rect.center().y + 10.0), egui::Align2::CENTER_TOP, label, type_style("labelLarge").resolve(ui.style()), fg);
                ctx.request_repaint();
            }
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
            if toggle_fs {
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
            // Centre: an M3 Expressive shape button, a flower while paused that morphs into a
            // slowly turning cookie while playing. Seeking is a double tap on either side.
            let playing_now = pb.is_playing();
            let m = ctx.animate_value_with_time(child.scope_id().with("morph"), if playing_now { 1.0 } else { 0.0 }, 0.35);
            let r = child.interact(Rect::from_center_size(c0, Vec2::splat(88.0)), child.scope_id().with("play"), Sense::click());
            let layer = if r.is_pointer_button_down_on() {
                state::PRESSED
            } else if r.hovered() {
                state::HOVER
            } else {
                0.0
            };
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
                toggle_fs |= standard_icon_button(ui, icon, 44.0, on).clicked();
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
        if toggle_fs {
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
                // Heard live while dragging; the muted/unmuted bookkeeping settles on release.
                if let Some(pb) = &mut self.playback {
                    pb.set_volume((v * 100.0).round() as u8);
                }
                self.controls_until = ui.input(|i| i.time) + 3.0;
            }
            if sr.drag_stopped() || (sr.clicked() && !sr.dragged()) {
                self.apply_volume((v * 100.0).round() as u8);
                self.volume_drag = None;
            }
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

    /// Settings for this episode as an M3 list in one card: quality, autonext, download.
    /// One compact row of M3 assist chips: quality, autonext toggle, download.
    fn settings(&mut self, ui: &mut Ui) {
        let quality = match (self.quality, self.playing_resolution()) {
            (0, Some(r)) => format!("Auto {r}"),
            (0, None) => "Auto".to_owned(),
            (_, _) => self.quality_label(),
        };
        let url = self.url.clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if setting_chip(ui, Icon::Tune, Some(&quality), false, true, None).on_hover_text("Kualitas video").clicked() {
                self.show_quality = true;
            }
            let rest = ui.available_width() - 48.0;
            let icon = if self.autonext { Icon::Check } else { Icon::SkipNext };
            if setting_chip(ui, icon, Some("Lanjut otomatis"), self.autonext, true, Some(rest)).on_hover_text("Putar episode berikutnya saat selesai").clicked() {
                self.autonext = !self.autonext;
            }
            let tip = if url.is_some() { "Unduh episode (buka MP4 di browser)" } else { "Unduh tersedia setelah video siap" };
            if setting_chip(ui, Icon::Download, None, false, url.is_some(), None).on_hover_text(tip).clicked()
                && let Some(u) = url
            {
                ui.ctx().open_url(egui::OpenUrl::new_tab(u));
            }
        });
    }

    fn error_card(&mut self, ui: &mut Ui) {
        let Some(err) = self.error.clone() else {
            return;
        };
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
        self.synopsis_text(ui);
    }

    /// Synopsis, collapsed to its first paragraph until "Selengkapnya".
    fn synopsis_text(&mut self, ui: &mut Ui) {
        let s = M3Theme::scheme(ui);
        if self.synopsis.is_empty() {
            return;
        }
        // egui's max_rows elides per paragraph, so collapsed shows the first paragraph only.
        let more = self.synopsis.contains("\n\n");
        let text = if self.expanded {
            self.synopsis.clone()
        } else {
            self.synopsis.split("\n\n").next().unwrap_or_default().to_owned()
        };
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

    /// Desktop theater: back bar, the video sized to fit the window height with title, settings
    /// and synopsis under it, and the episode list as a card beside it.
    fn theater(&mut self, ui: &mut Ui, poster: Option<SizedTexture>, mut action: Action) -> Action {
        let s = M3Theme::scheme(ui);
        let side_w = 360.0;
        let gap = 24.0;
        let avail = ui.available_width() - 48.0;
        let view_h = ui.ctx().content_rect().height();
        // Largest 16:9 video that leaves room for the bar above and the title row below.
        let video_w = (avail - side_w - gap).min((view_h - 240.0) * 16.0 / 9.0).max(480.0);
        let total = video_w + gap + side_w;
        let pad = ((ui.available_width() - total) / 2.0).max(24.0);
        ui.add_space(12.0);
        let row = ui.available_rect_before_wrap();
        let area = Rect::from_min_size(pos2(row.left() + pad, row.top()), vec2(total, row.height()));
        ui.scope_builder(egui::UiBuilder::new().max_rect(area).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            ui.horizontal(|ui| {
                if standard_icon_button(ui, Icon::ArrowBack, 44.0, c(s.on_surface)).on_hover_text("Kembali").clicked() {
                    action = Action::Close;
                }
                ui.label(RichText::new("Sedang diputar").text_style(type_style("titleMedium")).color(c(s.on_surface_variant)));
            });
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                ui.allocate_ui_with_layout(vec2(video_w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(video_w);
                    ui.spacing_mut().item_spacing.y = 16.0;
                    let (rect, resp) = ui.allocate_exact_size(vec2(video_w, video_w * 9.0 / 16.0), Sense::click());
                    // Ambient mode: the picture's colours, stretched from a 16x9 grid, spill past
                    // the frame and fade into the panel (painted before, so under, the video).
                    if let Some(glow) = self.ambient() {
                        let reach = 72.0;
                        let halo = rect.expand(reach);
                        let p = ui.painter().clone();
                        p.image(glow.id, halo, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::from_white_alpha(120));
                        let bg = c(s.surface_container_low);
                        fade(&p, halo, halo.top(), rect.top(), bg, Color32::TRANSPARENT);
                        fade(&p, halo, rect.bottom(), halo.bottom(), Color32::TRANSPARENT, bg);
                        side_fade(&p, halo, halo.left(), rect.left(), bg, Color32::TRANSPARENT);
                        side_fade(&p, halo, rect.right(), halo.right(), Color32::TRANSPARENT, bg);
                    }
                    if self.video(ui, rect, &resp, poster) {
                        action = Action::Close;
                    }
                    self.error_card(ui);
                    self.title_row(ui);
                    self.settings(ui);
                    if !self.synopsis.is_empty() {
                        egui::Frame::new().fill(c(s.surface_container)).corner_radius(shape::MEDIUM).inner_margin(20).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.spacing_mut().item_spacing.y = 8.0;
                            ui.label(RichText::new("Tentang anime ini").text_style(type_style("titleMedium")));
                            self.synopsis_text(ui);
                        });
                    }
                });
                // Height must be given up front: a 0-high allocation squeezes the list's scroll area to one row.
                let list_h = video_w * 9.0 / 16.0 + 120.0;
                ui.allocate_ui_with_layout(vec2(side_w, list_h + 80.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(side_w);
                    self.episode_list(ui, list_h);
                });
            });
        });
        action
    }

    /// Editorial title block: an overline with episode and date, then the title at display size.
    fn title_row(&mut self, ui: &mut Ui) {
        let s = M3Theme::scheme(ui);
        let date = self.episode(&self.episode_id).and_then(|e| e.date.clone()).map(|d| d.replace(',', " "));
        let mut over = format!("EPISODE {}", self.number());
        if let Some(d) = date {
            over = format!("{over}   /   {}", d.to_uppercase());
        }
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(RichText::new(over).text_style(type_style("labelLarge")).color(c(s.on_surface_variant)).extra_letter_spacing(1.5));
        ui.add(egui::Label::new(RichText::new(&self.anime).text_style(type_style("displaySmall"))).wrap());
        ui.spacing_mut().item_spacing.y = 16.0;
    }

    /// Episode list card for the desktop theater: an M3 shape badge per episode, the current one
    /// highlighted with a turning flower. Scrolls within `max_h`.
    fn episode_list(&mut self, ui: &mut Ui, max_h: f32) {
        let s = M3Theme::scheme(ui);
        let mut pick = None;
        egui::Frame::new().fill(c(s.surface_container)).corner_radius(shape::MEDIUM).inner_margin(12).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new("Episode").text_style(type_style("titleMedium")));
                ui.label(RichText::new(self.episodes.len().to_string()).text_style(type_style("titleMedium")).color(c(s.on_surface_variant)));
            });
            ui.add_space(4.0);
            egui::ScrollArea::vertical().id_salt("theater-episodes").max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for e in self.episodes.iter().rev() {
                    let on = e.episode_id == self.episode_id;
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 60.0), Sense::click());
                    let p = ui.painter();
                    let bg = if on { c(s.secondary_container) } else { c(s.surface_container) };
                    let layer = if resp.is_pointer_button_down_on() { state::PRESSED } else if resp.hovered() { state::HOVER } else { 0.0 };
                    p.rect_filled(r, shape::SMALL, overlay(bg, c(s.on_surface), layer));
                    let badge = Rect::from_center_size(pos2(r.left() + 32.0, r.center().y), Vec2::splat(40.0));
                    let (fill, fg) = if on { (c(s.primary), c(s.on_primary)) } else { (c(s.surface_container_highest), c(s.on_surface)) };
                    let spin = if on { ui.input(|i| i.time) as f32 * 0.4 } else { 0.0 };
                    paint_morph_shape(p, badge, shapes::COOKIE_6, shapes::FLOWER, if on { 1.0 } else { 0.0 }, spin, fill);
                    let n = e.eps.map_or("?".to_owned(), |n| n.to_string());
                    p.text(badge.center(), egui::Align2::CENTER_CENTER, &n, egui::FontId::new(15.0, weight_family(BOLD)), fg);
                    let x = badge.right() + 14.0;
                    let title_col = if on { c(s.on_secondary_container) } else { c(s.on_surface) };
                    p.text(pos2(x, r.center().y - 9.0), egui::Align2::LEFT_CENTER, format!("Episode {n}"), type_style("titleSmall").resolve(ui.style()), title_col);
                    let sub = if on { "Sedang diputar".to_owned() } else { e.date.clone().unwrap_or_default().replace(',', " ") };
                    p.text(pos2(x, r.center().y + 10.0), egui::Align2::LEFT_CENTER, sub, type_style("bodySmall").resolve(ui.style()), c(s.on_surface_variant));
                    if on {
                        ui.ctx().request_repaint();
                    }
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

    /// Episode shapes: a scrolling row on phones, a wrapped grid in the desktop side column.
    fn episode_strip(&mut self, ui: &mut Ui, wrap: bool) {
        if self.episodes.is_empty() {
            return;
        }
        let s = M3Theme::scheme(ui);
        ui.label(RichText::new(format!("Daftar Episode ({})", self.episodes.len())).text_style(type_style("headlineSmall")));
        let mut pick = None;
        let tiles = |ui: &mut Ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(10.0);
            for e in self.episodes.iter().rev() {
                let on = e.episode_id == self.episode_id;
                let (r, resp) = ui.allocate_exact_size(vec2(76.0, 76.0), Sense::click());
                let (base, fg) = if on { (c(s.primary), c(s.on_primary)) } else { (c(s.surface_container_high), c(s.on_surface)) };
                let layer = if resp.is_pointer_button_down_on() {
                    state::PRESSED
                } else if resp.hovered() {
                    state::HOVER
                } else {
                    0.0
                };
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
        };
        if wrap {
            ui.horizontal_wrapped(tiles);
        } else {
            egui::ScrollArea::horizontal().id_salt("episode-strip").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| ui.horizontal(tiles));
        }
        if let Some(id) = pick {
            let ctx = ui.ctx().clone();
            self.load(&ctx, id);
        }
    }
}

/// Horizontal gradient band down `rect` from `x0` (`left`) to `x1` (`right`).
fn side_fade(p: &egui::Painter, rect: Rect, x0: f32, x1: f32, left: Color32, right: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(pos2(x0, rect.top()), left);
    mesh.colored_vertex(pos2(x1, rect.top()), right);
    mesh.colored_vertex(pos2(x1, rect.bottom()), right);
    mesh.colored_vertex(pos2(x0, rect.bottom()), left);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(mesh);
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

/// 40dp pill: icon plus optional label; `selected` uses the secondary container, `width` stretches it.
fn setting_chip(ui: &mut Ui, icon: Icon, label: Option<&str>, selected: bool, enabled: bool, width: Option<f32>) -> egui::Response {
    let s = M3Theme::scheme(ui);
    let fg = if selected { c(s.on_secondary_container) } else { c(s.on_surface) };
    let fg = if enabled { fg } else { fg.gamma_multiply(0.38) };
    let galley = label.map(|l| ui.painter().layout_no_wrap(l.to_owned(), type_style("labelLarge").resolve(ui.style()), fg));
    let natural = galley.as_ref().map_or(40.0, |g| 16.0 + 18.0 + 8.0 + g.size().x + 16.0);
    let w = width.map_or(natural, |w| w.max(natural.min(w)));
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 40.0), sense);
    let bg = if selected { c(s.secondary_container) } else { c(s.surface_container_high) };
    let p = ui.painter();
    p.rect_filled(r, shape::FULL, overlay(bg, fg, if enabled { crate::detail::hover(&resp) } else { 0.0 }));
    match galley {
        Some(g) => {
            let x = if width.is_some() { r.center().x - (18.0 + 8.0 + g.size().x) / 2.0 } else { r.left() + 16.0 };
            paint_icon(p, Rect::from_min_size(egui::pos2(x, r.center().y - 9.0), Vec2::splat(18.0)), icon, fg);
            p.galley(egui::pos2(x + 26.0, r.center().y - g.size().y / 2.0), g, fg);
        }
        None => paint_icon(p, Rect::from_center_size(r.center(), Vec2::splat(20.0)), icon, fg),
    }
    resp
}
