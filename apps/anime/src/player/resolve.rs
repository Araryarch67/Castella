//! Finding a playable stream for an episode, cached per session.

use super::*;

pub(crate) struct Resolved {
    pub(crate) episode: EpisodeDetail,
    pub(crate) url: String,
    pub(crate) embed: String,
    /// 0 on Android when its decoders cannot read the stream: the device's player gets it.
    pub(crate) duration: f32,
    /// Which server is playing, for the UI ("720p - odstream").
    pub(crate) server: String,
    /// Separate subtitle file: a local path on desktop (burned in by ffmpeg), a URL on Android
    /// (handed to the device player).
    pub(crate) subtitle: Option<String>,
}

#[cfg(not(target_os = "android"))]
const NO_FFMPEG: &str = "Pemutar butuh ffmpeg. Pasang ffmpeg (winget install ffmpeg) lalu coba lagi.";
// Android decodes streams with its own codecs; local files still need ffmpeg.
#[cfg(target_os = "android")]
const NO_FFMPEG: &str = "Video lokal belum bisa diputar di Android.";

pub(crate) fn resolve(id: String, known: Option<EpisodeDetail>, quality: Option<usize>, server: Option<usize>) -> Result<Resolved, String> {
    if let Some(episode) = crate::local::episode(&id) {
        if !ffmpeg_installed() {
            return Err(NO_FFMPEG.to_owned());
        }
        let duration = probe_duration(&id).ok_or("File video ini tidak bisa dibaca.")?;
        return Ok(Resolved { episode, url: id, embed: String::new(), duration, server: "File lokal".to_owned(), subtitle: None });
    }
    let episode = match known {
        Some(e) => e,
        None => api::fetch_episode(&id)?,
    };
    if cfg!(not(target_os = "android")) && !ffmpeg_installed() {
        return Err(NO_FFMPEG.to_owned());
    }
    let (url, embed, label, duration) = stream(&id, &episode, quality, server)?;
    // Resolve the next episode in the background, so autonext / "next" starts without the server search.
    if let Some(next) = episode.next_episode.clone() {
        std::thread::spawn(move || {
            if let Ok(ep) = api::fetch_episode(&next.episode_id) {
                let _ = stream(&next.episode_id, &ep, quality, None);
            }
        });
    }
    let subtitle = api::fetch_subtitle(&id);
    #[cfg(not(target_os = "android"))]
    let subtitle = subtitle.and_then(|url| save_subtitle(&id, &url));
    Ok(Resolved { episode, url, embed, duration, server: label, subtitle })
}

/// Download a subtitle next to other temp files; ffmpeg's subtitles filter needs a file.
#[cfg(not(target_os = "android"))]
fn save_subtitle(id: &str, url: &str) -> Option<String> {
    let text = api::agent().get(url).header("User-Agent", "Mozilla/5.0").call().ok()?.body_mut().read_to_string().ok()?;
    // Only safe characters, so the name needs no escaping inside an ffmpeg filter.
    let name: String = id.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let path = std::env::temp_dir().join(format!("castella-{name}.ass"));
    std::fs::write(&path, text).ok()?;
    Some(path.to_string_lossy().into_owned())
}

/// One resolved stream: URL, embed page, server label, duration.
type Found = (String, String, String, f32);

/// Resolved stream per (episode, quality, server): server search plus ffprobe is the slow part of
/// opening an episode, so it runs once per session.
pub(crate) fn stream(id: &str, episode: &EpisodeDetail, quality: Option<usize>, server: Option<usize>) -> Result<Found, String> {
    type Streams = std::sync::LazyLock<Mutex<std::collections::HashMap<(String, Option<usize>, Option<usize>), Found>>>;
    static STREAMS: Streams = std::sync::LazyLock::new(Mutex::default);
    let key = (id.to_owned(), quality, server);
    if let Some(hit) = STREAMS.lock().ok().and_then(|s| s.get(&key).cloned()) {
        return Ok(hit);
    }
    #[cfg(not(target_os = "android"))]
    let probe = probe_duration;
    #[cfg(target_os = "android")]
    let probe = android_probe;
    let found = api::resolve_stream(episode, quality, server, probe)?;
    if let Ok(mut s) = STREAMS.lock() {
        s.insert(key, found.clone());
    }
    Ok(found)
}

/// Duration as the platform decoders read it; 0 when they cannot (HLS), so the stream still
/// counts as found and goes to the device's video player.
#[cfg(target_os = "android")]
fn android_probe(url: &str) -> Option<f32> {
    let url = api::playable(url);
    let video = api::dash_tracks(&url).map_or(url, |(v, _)| v);
    Some(super::mediacodec::duration(&video).unwrap_or(0.0))
}
