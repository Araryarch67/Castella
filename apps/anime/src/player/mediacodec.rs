//! Android decoding with the platform's own codecs: MediaExtractor reads the stream (local proxy
//! URLs where a referer is needed), MediaCodec decodes in hardware. Video comes out of an
//! ImageReader as YUV and becomes the paced RGBA frames ffmpeg gives on desktop; audio comes out
//! as 16-bit PCM and is resampled into the audio engine. Streams the extractor cannot open
//! (HLS, DASH manifests) are left to the device's video player.

use std::ffi::CString;
use std::ptr::NonNull;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

use ndk::media::image_reader::{AcquireResult, Image, ImageFormat, ImageReader};
use ndk::media::media_codec::{DequeuedInputBufferResult, DequeuedOutputBufferInfoResult, MediaCodec, MediaCodecDirection, OutputBuffer};
use ndk::media::media_format::MediaFormat;
use ndk_sys as ffi;

use super::audio::Clock;
use super::convert::{Resampler, yuv_to_rgba};
use super::*;

const EOS: u32 = ffi::AMEDIACODEC_BUFFER_FLAG_END_OF_STREAM as u32;
const POLL: Duration = Duration::from_millis(5);

/// One open stream with one track selected.
struct Extractor(NonNull<ffi::AMediaExtractor>);

// SAFETY: an AMediaExtractor may be used from any thread, one at a time; this owns it.
unsafe impl Send for Extractor {}

impl Drop for Extractor {
    fn drop(&mut self) {
        // SAFETY: created by AMediaExtractor_new and deleted once, here.
        unsafe { ffi::AMediaExtractor_delete(self.0.as_ptr()) };
    }
}

impl Extractor {
    /// Open `url` and select its first track whose MIME type starts with `kind` ("video/", "audio/").
    fn open(url: &str, kind: &str) -> Option<(Self, MediaFormat)> {
        // SAFETY: plain constructor; null on failure.
        let ex = Self(NonNull::new(unsafe { ffi::AMediaExtractor_new() })?);
        let url = CString::new(url).ok()?;
        // SAFETY: valid extractor and C string. HTTP sources need the thread attached to the JVM.
        let status = crate::system::android::attached(|| unsafe { ffi::AMediaExtractor_setDataSource(ex.0.as_ptr(), url.as_ptr()) })?;
        if status.0 != 0 {
            return None;
        }
        // SAFETY: indexes below the track count; the returned format is owned by the caller.
        for i in 0..unsafe { ffi::AMediaExtractor_getTrackCount(ex.0.as_ptr()) } {
            let mut format = unsafe { MediaFormat::from_ptr(NonNull::new(ffi::AMediaExtractor_getTrackFormat(ex.0.as_ptr(), i))?) };
            if format.str("mime").is_some_and(|m| m.starts_with(kind)) {
                unsafe { ffi::AMediaExtractor_selectTrack(ex.0.as_ptr(), i) };
                return Some((ex, format));
            }
        }
        None
    }

    fn seek(&self, secs: f32) {
        // SAFETY: valid extractor.
        unsafe { ffi::AMediaExtractor_seekTo(self.0.as_ptr(), (secs as f64 * 1e6) as i64, ffi::SeekMode::AMEDIAEXTRACTOR_SEEK_PREVIOUS_SYNC) };
    }

    /// Copy the next sample into `buf` and step past it: (size, time in us), or None at the end.
    fn read(&self, buf: &mut [std::mem::MaybeUninit<u8>]) -> Option<(usize, u64)> {
        // SAFETY: valid extractor; the buffer is writable for its length.
        let n = unsafe { ffi::AMediaExtractor_readSampleData(self.0.as_ptr(), buf.as_mut_ptr().cast(), buf.len()) };
        let at = unsafe { ffi::AMediaExtractor_getSampleTime(self.0.as_ptr()) };
        unsafe { ffi::AMediaExtractor_advance(self.0.as_ptr()) };
        (n >= 0).then(|| (n as usize, at.max(0) as u64))
    }
}

/// Duration of the video in `url`, in seconds; None when the platform cannot play it.
pub(crate) fn duration(url: &str) -> Option<f32> {
    let (_, format) = Extractor::open(url, "video/")?;
    Some(format.i64("durationUs")? as f32 / 1e6)
}

/// A started decoder for the selected track of `ex`, rendering into `surface` if given.
fn codec(format: &mut MediaFormat, surface: Option<&ndk::native_window::NativeWindow>) -> Option<MediaCodec> {
    let codec = MediaCodec::from_decoder_type(format.str("mime")?)?;
    codec.configure(format, surface, MediaCodecDirection::Decoder).ok()?;
    codec.start().ok()?;
    Some(codec)
}

/// Feed `ex` through `codec`, handing each output buffer to `out` until the stream ends or
/// `out` returns false.
fn pump(ex: &Extractor, codec: &MediaCodec, mut out: impl FnMut(&MediaCodec, OutputBuffer) -> bool) {
    let mut input_done = false;
    loop {
        if !input_done && let Ok(DequeuedInputBufferResult::Buffer(mut b)) = codec.dequeue_input_buffer(POLL) {
            let read = ex.read(b.buffer_mut());
            let (size, at, flags) = read.map_or((0, 0, EOS), |(n, at)| (n, at, 0));
            input_done = read.is_none();
            if codec.queue_input_buffer(b, 0, size, at, flags).is_err() {
                return;
            }
        }
        match codec.dequeue_output_buffer(POLL) {
            Ok(DequeuedOutputBufferInfoResult::Buffer(o)) => {
                let end = o.info().flags() & EOS != 0;
                if !out(codec, o) || end {
                    return;
                }
            }
            Ok(_) => {}
            Err(_) => return,
        }
    }
}

/// Decode the video of `url` from `start` (seconds) into W x H RGBA frames at FPS, as ffmpeg's
/// fps and scale filters do on desktop. The channel closes at the end or on failure.
pub(crate) fn video(url: &str, start: f32) -> Receiver<Vec<u8>> {
    let (tx, rx) = sync_channel(AHEAD);
    let url = url.to_owned();
    std::thread::spawn(move || decode_video(&url, start, &tx));
    rx
}

fn decode_video(url: &str, start: f32, tx: &SyncSender<Vec<u8>>) -> Option<()> {
    let (ex, mut format) = Extractor::open(url, "video/")?;
    let reader = ImageReader::new(format.i32("width")?, format.i32("height")?, ImageFormat::YUV_420_888, 3).ok()?;
    let window = reader.window().ok()?;
    let codec = codec(&mut format, Some(&window))?;
    ex.seek(start);
    let start = start as f64;
    // Frame n shows at start + n / FPS: each picture fills the slots up to the next one's time.
    let (mut held, mut n) = (None::<Vec<u8>>, 0u64);
    pump(&ex, &codec, |codec, o| {
        let at = o.info().presentation_time_us() as f64 / 1e6;
        // Pictures before the seek point (back to the keyframe) are decoded but not shown.
        let show = at >= start - 1.0 / FPS;
        if codec.release_output_buffer(o, show).is_err() {
            return false;
        }
        if !show {
            return true;
        }
        let Some(img) = next_image(&reader) else { return true };
        let mut frame = vec![0u8; W * H * 4];
        rgba(&img, &mut frame);
        drop(img);
        if let Some(prev) = held.take() {
            while start + n as f64 / FPS < at {
                if tx.send(prev.clone()).is_err() {
                    return false;
                }
                n += 1;
            }
        }
        held = Some(frame);
        true
    });
    let _ = codec.stop();
    held.and_then(|f| tx.send(f).ok())
}

/// The picture the codec just rendered into the reader; it lands asynchronously.
fn next_image(reader: &ImageReader) -> Option<Image> {
    for _ in 0..100 {
        if let Ok(AcquireResult::Image(img)) = reader.acquire_next_image() {
            return Some(img);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    None
}

fn rgba(img: &Image, out: &mut [u8]) {
    let plane = |i| Some((img.plane_data(i).ok()?, img.plane_row_stride(i).ok()? as usize, img.plane_pixel_stride(i).ok()? as usize));
    let (Some(y), Some(u), Some(v), Ok(crop)) = (plane(0), plane(1), plane(2), img.crop_rect()) else { return };
    let (x0, y0) = (crop.left.max(0) as usize, crop.top.max(0) as usize);
    let (w, h) = ((crop.right - crop.left).max(0) as usize, (crop.bottom - crop.top).max(0) as usize);
    yuv_to_rgba([y, u, v], x0, y0, w, h, out, W, H);
}

/// Decode the audio of `url` from `start` into `clock` for `run`. Ends the run's audio on
/// failure too, so the clock runs on and the video still plays.
pub(crate) fn audio(url: &str, start: f32, clock: Arc<Clock>, run: u64) {
    let url = url.to_owned();
    std::thread::spawn(move || {
        decode_audio(&url, start, &clock, run);
        clock.end(run);
    });
}

fn decode_audio(url: &str, start: f32, clock: &Clock, run: u64) -> Option<()> {
    let (ex, mut format) = Extractor::open(url, "audio/")?;
    let codec = codec(&mut format, None)?;
    ex.seek(start);
    let mut resampler: Option<Resampler> = None;
    pump(&ex, &codec, |codec, o| {
        let format = codec.output_format();
        let (rate, channels) = (format.i32("sample-rate").unwrap_or(48000) as u32, format.i32("channel-count").unwrap_or(2) as usize);
        let mut pcm: Vec<i16> = o.buffer().as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
        // Drop what lies before the seek point.
        let at = o.info().presentation_time_us() as f64 / 1e6;
        let skip = ((start as f64 - at).max(0.0) * rate as f64) as usize * channels;
        pcm.drain(..skip.min(pcm.len()));
        if codec.release_output_buffer(o, false).is_err() {
            return false;
        }
        let r = match &mut resampler {
            Some(r) if r.matches(rate, channels) => r,
            _ => resampler.insert(Resampler::new(rate, channels, clock.rate, clock.channels as usize)),
        };
        clock.push(run, r.process(&pcm))
    });
    let _ = codec.stop();
    Some(())
}
