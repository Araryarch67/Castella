//! Finding a playable stream for an episode, cached per session.

use super::*;

pub(crate) struct Resolved {
    pub(crate) episode: EpisodeDetail,
    pub(crate) url: String,
    pub(crate) embed: String,
    pub(crate) duration: f32,
    /// Which server is playing, for the UI ("720p - odstream").
    pub(crate) server: String,
}

pub(crate) fn resolve(id: String, known: Option<EpisodeDetail>, quality: Option<usize>, server: Option<usize>) -> Result<Resolved, String> {
    let episode = match known {
        Some(e) => e,
        None => api::fetch_episode(&id)?,
    };
    if !ffmpeg_installed() {
        return Err("Pemutar butuh ffmpeg. Pasang ffmpeg (winget install ffmpeg) lalu coba lagi.".to_owned());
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
    Ok(Resolved { episode, url, embed, duration, server: label })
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
    let found = api::resolve_stream(episode, quality, server, probe_duration)?;
    if let Ok(mut s) = STREAMS.lock() {
        s.insert(key, found.clone());
    }
    Ok(found)
}
