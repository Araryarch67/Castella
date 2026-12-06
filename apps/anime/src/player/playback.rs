//! The decoding pipeline: ffmpeg video frames paced in-app against the clock of the audio
//! engine (`audio`), which plays ffmpeg-decoded PCM.

#[cfg(not(target_os = "android"))]
use std::path::PathBuf;

use super::*;

pub(crate) const W: usize = 854;
pub(crate) const H: usize = 480;
/// Output frame rate; the in-app pacer (not ffmpeg -re) shows frames on this clock so pause can
/// freeze the pipeline and resume instantly.
pub(crate) const FPS: f64 = 24000.0 / 1001.0;
/// Decoded frames buffered ahead of the pacer (1.6 MB each), to ride out network jitter.
pub(crate) const AHEAD: usize = 24;

pub(crate) fn command(program: &str) -> Command {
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
/// ffmpeg rejects them for local files ("Option user_agent not found").
#[cfg(not(target_os = "android"))]
fn input_opts(url: &str) -> &'static [&'static str] {
    const HTTP_IN: [&str; 8] = ["-user_agent", "Mozilla/5.0", "-reconnect", "1", "-reconnect_streamed", "1", "-reconnect_delay_max", "5"];
    if url.starts_with("http") { &HTTP_IN } else { &[] }
}

/// googlevideo links from Blogger embeds answer 403 unless Blogger is the referer.
fn referer(url: &str) -> &'static [&'static str] {
    if url.contains(".googlevideo.com/") { &["-referer", "https://www.blogger.com/"] } else { &[] }
}

pub(crate) fn ffmpeg_installed() -> bool {
    command("ffprobe").arg("-version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// Duration in seconds, retried once: the CDN often answers slowly on the first request.
pub(crate) fn probe_duration(url: &str) -> Option<f32> {
    (0..2).find_map(|_| {
        let out = command("ffprobe")
            .args(["-v", "error", "-rw_timeout", "15000000", "-user_agent", "Mozilla/5.0"])
            .args(referer(url))
            .args(["-show_entries", "format=duration", "-of", "default=nw=1:nk=1", url])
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
    /// Subtitle file ffmpeg burns into the picture.
    #[cfg(not(target_os = "android"))]
    subtitle: Option<PathBuf>,
    /// Android: subtitle cues the overlay draws, loaded in the background from the subtitle URL.
    #[cfg(target_os = "android")]
    cues: Arc<Mutex<Vec<super::subs::Cue>>>,
    /// Where the current decoder run started, in seconds.
    start: f32,
    playing: bool,
    /// Frames shown in the current run; position is `start + shown / FPS`.
    shown: Arc<AtomicU64>,
    /// Paused: the pacer stops consuming (ffmpeg blocks on its pipe) and the audio holds.
    paused: Arc<AtomicBool>,
    frame: Arc<Mutex<Option<ColorImage>>>,
    texture: Option<TextureHandle>,
    /// 16x9 average-colour thumbnail of the picture, drawn stretched (bilinear) as ambient light.
    pub(crate) ambient: Option<TextureHandle>,
    frames: u64,
    video: Option<Child>,
    /// The output device and its clock; None without a sound device.
    pub(crate) audio: Option<Audio>,
    /// This run's audio decoder.
    decoder: Option<Child>,
    run: Arc<AtomicU64>,
    /// 0..=100, a dB gain in the audio engine (see `audio::volume_db`).
    pub volume: u8,
}

impl Playback {
    pub(crate) fn new(url: String, duration: f32, subtitle: Option<String>) -> Self {
        #[cfg(target_os = "android")]
        let cues = {
            let cues = Arc::<Mutex<Vec<super::subs::Cue>>>::default();
            if let Some(url) = subtitle {
                let into = cues.clone();
                std::thread::spawn(move || {
                    let text = api::agent().get(&url).header("User-Agent", "Mozilla/5.0").call().ok()?.body_mut().read_to_string().ok()?;
                    *into.lock().ok()? = super::subs::parse_ass(&text);
                    Some(())
                });
            }
            cues
        };
        Self {
            url,
            duration,
            #[cfg(not(target_os = "android"))]
            subtitle: subtitle.map(PathBuf::from),
            #[cfg(target_os = "android")]
            cues,
            start: 0.0,
            playing: false,
            shown: Arc::default(),
            paused: Arc::default(),
            frame: Arc::default(),
            texture: None,
            ambient: None,
            frames: 0,
            video: None,
            audio: None,
            decoder: None,
            run: Arc::default(),
            volume: 100,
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

    /// Android: the subtitle text on screen now, for the overlay to draw.
    #[cfg(target_os = "android")]
    pub(crate) fn subtitle_text(&self) -> Option<String> {
        super::subs::at(&self.cues.lock().ok()?, self.position())
    }

    pub fn finished(&self) -> bool {
        self.duration > 0.0 && self.position() >= self.duration - 0.3
    }

    pub(crate) fn start(&mut self, ctx: &egui::Context, at: f32) {
        self.stop();
        self.start = at.clamp(0.0, (self.duration - 1.0).max(0.0));
        self.playing = true;
        let run = self.run.fetch_add(1, Ordering::SeqCst) + 1;
        self.shown.store(0, Ordering::SeqCst);
        self.paused.store(false, Ordering::SeqCst);
        // A Bstation manifest: open its two tracks directly, which seeks far faster.
        let (video_in, audio_in) = api::dash_tracks(&self.url).unwrap_or_else(|| (self.url.clone(), self.url.clone()));
        // The device stays open across seeks; only the decoders restart.
        if self.audio.is_none() {
            self.audio = Audio::open(self.volume);
        }
        let clock = self.audio.as_ref().map(|a| a.clock.clone());
        #[cfg(not(target_os = "android"))]
        let frames = {
            let ss = format!("{:.2}", self.start);
            let mut vf = format!("fps=24000/1001,scale={W}:{H}:force_original_aspect_ratio=decrease,pad={W}:{H}:(ow-iw)/2:(oh-ih)/2");
            let mut video = command("ffmpeg");
            // Input seeking restarts timestamps at 0; shift them back while the subtitles render.
            // ffmpeg runs in the file's folder so the filter gets a bare name, with nothing to escape.
            if let Some((dir, name)) = self.subtitle.as_ref().and_then(|p| Some((p.parent()?, p.file_name()?.to_str()?))) {
                // Bstation styles its subtitles at 100 on a 1080-line canvas, too big; 70 reads comfortably.
                vf = format!("setpts=PTS+{ss}/TB,subtitles=filename={name}:force_style='Fontsize=70',setpts=PTS-STARTPTS,{vf}");
                video.current_dir(dir);
            }
            let video = video
                .args(["-hide_banner", "-loglevel", "error"])
                .args(input_opts(&self.url))
                .args(referer(&self.url))
                .args(["-ss", &ss, "-i", &video_in, "-an", "-vf", &vf, "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .stdin(Stdio::null())
                .spawn();
            if let Some(a) = &self.audio {
                let mut decoder = command("ffmpeg");
                decoder.args(["-hide_banner", "-loglevel", "error"]).args(input_opts(&self.url)).args(referer(&self.url)).args(["-ss", &ss, "-i", &audio_in, "-vn"]);
                self.decoder = a.start(decoder);
            }
            video.ok().and_then(|mut v| {
                let mut out = v.stdout.take()?;
                self.video = Some(v);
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
                Some(rx)
            })
        };
        // Android: subtitles are drawn by the overlay from `cues`.
        #[cfg(target_os = "android")]
        let frames = {
            if let Some(a) = &self.audio {
                super::mediacodec::audio(&audio_in, self.start, a.clock.clone(), a.begin());
            }
            Some(super::mediacodec::video(&video_in, self.start))
        };
        if let Some(rx) = frames {
            let (frame, shown, paused, runs, ctx) = (self.frame.clone(), self.shown.clone(), self.paused.clone(), self.run.clone(), ctx.clone());
            // Pacer: show frame n at n / FPS on the audio clock, or, without audio, on a wall
            // clock that excludes paused time. A frame not decoded in time holds the audio
            // (`starved`), so buffering pauses both instead of letting them drift apart.
            std::thread::spawn(move || {
                use std::sync::mpsc::{RecvTimeoutError, TryRecvError};
                let mut base: Option<Instant> = None;
                let mut n = 0u64;
                while runs.load(Ordering::SeqCst) == run {
                    if paused.load(Ordering::SeqCst) {
                        base = None;
                        std::thread::sleep(Duration::from_millis(15));
                        continue;
                    }
                    let at = n as f64 / FPS;
                    let buf = match rx.try_recv() {
                        Ok(b) => b,
                        Err(TryRecvError::Disconnected) => break,
                        Err(TryRecvError::Empty) => {
                            if let Some(c) = &clock
                                && c.time() >= at
                            {
                                c.starved.store(true, Ordering::SeqCst);
                            }
                            match rx.recv_timeout(Duration::from_millis(20)) {
                                Ok(b) => b,
                                Err(RecvTimeoutError::Timeout) => continue,
                                Err(RecvTimeoutError::Disconnected) => break,
                            }
                        }
                    };
                    match &clock {
                        Some(c) => {
                            c.starved.store(false, Ordering::SeqCst);
                            // Wait for the audio to reach this frame (it may be buffering too).
                            while c.time() < at && runs.load(Ordering::SeqCst) == run {
                                std::thread::sleep(Duration::from_millis(4));
                            }
                        }
                        None => {
                            let at = Duration::from_secs_f64(at);
                            let b = *base.get_or_insert_with(|| Instant::now() - at);
                            if let Some(wait) = (b + at).checked_duration_since(Instant::now()) {
                                std::thread::sleep(wait);
                            }
                        }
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
    }

    /// Takes effect on the next audio buffer (a few ms); no restart.
    pub fn set_volume(&mut self, volume: u8) {
        self.volume = volume;
        if let Some(a) = &self.audio {
            a.clock.set_volume(volume);
        }
    }

    fn hold_audio(&self, on: bool) {
        if let Some(a) = &self.audio {
            a.clock.paused.store(on, Ordering::SeqCst);
        }
    }

    /// Freeze in place: no process is killed, so resuming needs no reconnect or seek.
    pub(crate) fn pause(&mut self) {
        self.playing = false;
        self.paused.store(true, Ordering::SeqCst);
        self.hold_audio(true);
    }

    pub(crate) fn resume(&mut self) {
        self.playing = true;
        self.paused.store(false, Ordering::SeqCst);
        self.hold_audio(false);
    }

    pub(crate) fn stop(&mut self) {
        if self.playing || self.paused.load(Ordering::SeqCst) {
            self.start = self.position();
        }
        self.playing = false;
        self.paused.store(false, Ordering::SeqCst);
        self.shown.store(0, Ordering::SeqCst);
        self.run.fetch_add(1, Ordering::SeqCst);
        self.hold_audio(true);
        for mut ch in self.video.take().into_iter().chain(self.decoder.take()) {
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
    pub(crate) fn texture(&mut self, ctx: &egui::Context) -> Option<SizedTexture> {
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

/// Average colour of each cell of a 16x9 grid over the frame (sampled sparsely to stay cheap).
pub(crate) fn ambient_of(img: &ColorImage) -> ColorImage {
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
