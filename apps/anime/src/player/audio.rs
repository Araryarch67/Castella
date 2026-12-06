//! In-app audio engine: ffmpeg decodes PCM into a queue that the default output device drains.
//! The frames it has played are the playback clock the video follows, and it plays silence
//! (holding the clock) while paused or while the video is buffering, so the two stay in sync.
//! Volume is a gain in decibels applied here, so changes are heard on the next buffer.

use std::collections::VecDeque;
use std::sync::atomic::AtomicU32;

use super::*;

/// Bottom of the volume slider in dB; position 0 is silence.
const FLOOR_DB: f32 = -50.0;
/// Decoded audio kept ahead of the device, in seconds.
const AHEAD_SECS: usize = 2;

/// Volume (0..=100) as dB: 100 is 0 dB, each step down cuts evenly in dB, 0 mutes.
pub(crate) fn volume_db(volume: u8) -> Option<f32> {
    (volume > 0).then(|| FLOOR_DB * (1.0 - volume.min(100) as f32 / 100.0))
}

/// "-25 dB", or "Bisu" when muted, for the volume slider.
pub fn db_label(volume: u8) -> String {
    volume_db(volume).map_or_else(|| "Bisu".to_owned(), |db| format!("{db:.0} dB"))
}

fn gain(volume: u8) -> f32 {
    volume_db(volume).map_or(0.0, |db| 10f32.powf(db / 20.0))
}

/// State shared by the device callback, the decoder thread and the video pacer.
pub(crate) struct Clock {
    queue: Mutex<VecDeque<f32>>,
    /// Frames (one sample per channel) played in this run.
    played: AtomicU64,
    /// Bumped per seek, so a decoder of an older run stops feeding.
    run: AtomicU64,
    pub(crate) paused: AtomicBool,
    /// The video has no frame due: hold audio until it catches up. Starts true per run.
    pub(crate) starved: AtomicBool,
    /// The decoder hit the end; the clock then runs on so the last video frames still show.
    ended: AtomicBool,
    gain: AtomicU32,
    pub(crate) rate: u32,
    pub(crate) channels: u16,
}

impl Clock {
    /// Seconds played in this run.
    pub(crate) fn time(&self) -> f64 {
        self.played.load(Ordering::SeqCst) as f64 / self.rate as f64
    }

    pub(crate) fn set_volume(&self, volume: u8) {
        self.gain.store(gain(volume).to_bits(), Ordering::Relaxed);
    }

    /// Fill one device buffer: silence while holding, else queued samples at the current gain.
    fn fill(&self, out: &mut [f32]) {
        out.fill(0.0);
        if self.paused.load(Ordering::SeqCst) || self.starved.load(Ordering::SeqCst) {
            return;
        }
        let ch = self.channels as usize;
        let g = f32::from_bits(self.gain.load(Ordering::Relaxed));
        let Ok(mut q) = self.queue.lock() else { return };
        let n = (out.len() / ch).min(q.len() / ch);
        for (o, s) in out.iter_mut().zip(q.drain(..n * ch)) {
            *o = s * g;
        }
        // An underrun holds the clock (the video waits for audio), except after the last sample.
        let frames = if self.ended.load(Ordering::SeqCst) { out.len() / ch } else { n };
        self.played.fetch_add(frames as u64, Ordering::SeqCst);
    }
}

/// The open output device and its clock.
pub(crate) struct Audio {
    pub(crate) clock: Arc<Clock>,
    _stream: cpal::Stream,
}

impl Audio {
    /// The default output device as f32 at its own rate and channel count; None without one
    /// (the video then runs on the wall clock, silent).
    pub(crate) fn open(volume: u8) -> Option<Self> {
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        let device = cpal::default_host().default_output_device()?;
        let config = device.default_output_config().ok()?.config();
        let clock = Arc::new(Clock {
            queue: Mutex::default(),
            played: AtomicU64::new(0),
            run: AtomicU64::new(0),
            paused: AtomicBool::new(false),
            starved: AtomicBool::new(true),
            ended: AtomicBool::new(false),
            gain: AtomicU32::new(gain(volume).to_bits()),
            rate: config.sample_rate,
            channels: config.channels,
        });
        let c = clock.clone();
        // shortcut: asks for f32, which WASAPI, CoreAudio, PulseAudio and AAudio all take; convert per
        // sample format if a device turns up that refuses it.
        let stream = device.build_output_stream::<f32, _, _>(config, move |out, _| c.fill(out), |e| eprintln!("audio: {e}"), None).ok()?;
        stream.play().ok()?;
        Some(Self { clock, _stream: stream })
    }

    /// Start a run: drop what the previous one queued and hold until the new run's first frame.
    /// Returns the run to pass to [`Clock::push`].
    pub(crate) fn begin(&self) -> u64 {
        let c = &self.clock;
        let run = c.run.fetch_add(1, Ordering::SeqCst) + 1;
        if let Ok(mut q) = c.queue.lock() {
            q.clear();
        }
        c.played.store(0, Ordering::SeqCst);
        c.ended.store(false, Ordering::SeqCst);
        c.starved.store(true, Ordering::SeqCst);
        c.paused.store(false, Ordering::SeqCst);
        run
    }

    /// Start a run fed by `decoder` (an ffmpeg command with its input set; the output format is
    /// added here).
    #[cfg(not(target_os = "android"))]
    pub(crate) fn start(&self, mut decoder: Command) -> Option<Child> {
        let run = self.begin();
        let c = &self.clock;
        let mut child = decoder
            .args(["-f", "f32le", "-ar", &c.rate.to_string(), "-ac", &c.channels.to_string(), "-"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .stdin(Stdio::null())
            .spawn()
            .ok()?;
        let mut from = child.stdout.take()?;
        let c = c.clone();
        std::thread::spawn(move || {
            let mut buf = vec![0u8; 16384];
            loop {
                let n = match from.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => n & !3,
                };
                if !c.push(run, buf[..n].as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b))) {
                    return;
                }
            }
            c.end(run);
        });
        Some(child)
    }
}

impl Clock {
    /// Queue interleaved samples (at `rate` and `channels`) for `run`, waiting while the queue
    /// is full. False once a newer run started: the feeder should stop.
    pub(crate) fn push(&self, run: u64, samples: impl IntoIterator<Item = f32>) -> bool {
        let limit = self.rate as usize * self.channels as usize * AHEAD_SECS;
        loop {
            if self.run.load(Ordering::SeqCst) != run {
                return false;
            }
            if self.queue.lock().is_ok_and(|q| q.len() < limit) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        if let Ok(mut q) = self.queue.lock()
            && self.run.load(Ordering::SeqCst) == run
        {
            q.extend(samples);
        }
        true
    }

    /// The feeder of `run` reached the end of the stream.
    pub(crate) fn end(&self, run: u64) {
        if self.run.load(Ordering::SeqCst) == run {
            self.ended.store(true, Ordering::SeqCst);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_steps_evenly_in_db() {
        assert_eq!(volume_db(100), Some(0.0));
        assert_eq!(volume_db(50), Some(-25.0));
        assert_eq!(volume_db(0), None);
        assert!((gain(100) - 1.0).abs() < 1e-6);
        assert!((gain(60) - 10f32.powf(-1.0)).abs() < 1e-6); // -20 dB
        assert_eq!(gain(0), 0.0);
    }

    fn clock(rate: u32) -> Clock {
        Clock {
            queue: Mutex::new((0..8).map(|i| i as f32).collect()),
            played: AtomicU64::new(0),
            run: AtomicU64::new(0),
            paused: AtomicBool::new(false),
            starved: AtomicBool::new(false),
            ended: AtomicBool::new(false),
            gain: AtomicU32::new(0.5f32.to_bits()),
            rate,
            channels: 2,
        }
    }

    #[test]
    fn holds_clock_while_video_buffers_and_on_underrun() {
        let c = clock(2);
        let mut out = [9.0; 4];
        c.starved.store(true, Ordering::SeqCst);
        c.fill(&mut out);
        assert_eq!((out, c.time()), ([0.0; 4], 0.0));
        c.starved.store(false, Ordering::SeqCst);
        c.fill(&mut out);
        assert_eq!((out, c.time()), ([0.0, 0.5, 1.0, 1.5], 1.0));
        // 4 samples left for an 8-sample buffer: 2 frames played, the rest silent.
        let mut big = [9.0; 8];
        c.fill(&mut big);
        assert_eq!((big, c.time()), ([2.0, 2.5, 3.0, 3.5, 0.0, 0.0, 0.0, 0.0], 2.0));
    }

    /// Live: a Bstation episode plays with video and audio in step, also right after a seek.
    /// Needs ffmpeg, a sound device and the network. `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn bstation_stays_in_sync_across_seek() {
        use crate::api::*;
        set_anime_source(AnimeSource::Bstation);
        let ep = fetch_episode(&fetch_anime("2069747").unwrap().episode_list.last().unwrap().episode_id).unwrap();
        let (url, ..) = resolve_stream(&ep, None, None, |_| Some(())).unwrap();
        let ctx = egui::Context::default();
        let mut pb = Playback::new(url, 1400.0, None);
        pb.set_volume(0);
        for at in [0.0, 600.0] {
            pb.seek(&ctx, at);
            std::thread::sleep(Duration::from_secs(8));
            let clock = pb.audio.as_ref().expect("no sound device").clock.time() as f32;
            let video = pb.position() - at;
            eprintln!("from {at}: video {video:.2}s, audio {clock:.2}s");
            assert!(video > 2.0, "video did not play: {video}");
            assert!((video - clock).abs() < 0.15, "drift {:.3}s", video - clock);
        }
    }
}
