//! Turning an episode's servers into a direct MP4 URL.

use super::*;

#[derive(Deserialize)]
pub(crate) struct EmbedUrl {
    pub(crate) url: String,
}

/// First absolute `.mp4` URL in an embed page (odcdn / archive.org embeds link the file directly).
pub(crate) fn find_mp4(html: &str) -> Option<String> {
    html.match_indices(".mp4").find_map(|(i, _)| {
        let start = html[..i].rfind(['"', '\'', ' ', '(', '='])? + 1;
        let end = i + html[i..].find(['"', '\'', ' ', ')', '<']).unwrap_or(html.len() - i);
        // JSON-escaped links ("https:\/\/cdn...mp4", Rumble) are unescaped.
        let url = html[start..end].replace(r"\/", "/");
        url.starts_with("http").then_some(url)
    })
}

pub(crate) fn mp4_from_embed(embed: &str) -> Option<String> {
    if let Some(ep) = embed.strip_prefix("bstation:") {
        return bstation::stream(ep);
    }
    // Some servers (Samehadaku "Premium") hand out the file itself; fetching it would download the video.
    if embed.split('?').next().is_some_and(|p| p.ends_with(".mp4")) {
        return Some(embed.to_owned());
    }
    let html = agent().get(embed).header("User-Agent", "Mozilla/5.0").call().ok()?.body_mut().read_to_string().ok()?;
    find_mp4(&html).or_else(|| find_blogger(&html))
}

/// Blogger video embeds (`blogger.com/video.g`) list googlevideo MP4s as JSON-escaped strings
/// between `&quot;`; itag 22 is 720p, 18 is 360p. Playing them needs Blogger as the referer.
pub(crate) fn find_blogger(html: &str) -> Option<String> {
    let html = html.replace(r"\u003d", "=").replace(r"\u0026", "&");
    let urls: Vec<&str> = html
        .split("&quot;")
        .map(|s| s.trim_end_matches('\\'))
        .filter(|s| s.starts_with("https://") && s.contains(".googlevideo.com/videoplayback") && !s.contains('\\'))
        .collect();
    urls.iter().find(|u| u.contains("itag=22")).or(urls.first()).map(|u| (*u).to_owned())
}

/// Last path segment of an embed URL ("odcdn" for `.../dstream/odcdn/?id=...`), to name the
/// default server, which the API does not label.
pub fn embed_name(embed: &str) -> String {
    let path = embed.split('?').next().unwrap_or_default();
    let host = path.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or_default();
    path.split('/').rev().find(|s| !s.is_empty() && *s != host && !s.contains(':')).unwrap_or(host).to_owned()
}

/// A playable direct video URL for `ep`. `quality` limits the search to one entry of
/// `ep.server.qualities` and `server` to one server in it; `None` tries the default embed, then
/// every quality from best to worst. Each MP4 found is passed to `accept` (e.g. a probe); the
/// first it accepts wins, so one dead CDN link falls through to the next server. Returns the URL,
/// its embed page, a label for the server used ("720p - odstream") and `accept`'s value.
pub fn resolve_stream<T>(
    ep: &EpisodeDetail,
    quality: Option<usize>,
    server: Option<usize>,
    mut accept: impl FnMut(&str) -> Option<T>,
) -> Result<(String, String, String, T), String> {
    let mut last_embed = ep.default_streaming_url.clone().unwrap_or_default();
    let mut found_any = false;
    let mut try_embed = |embed: &str, found_any: &mut bool| -> Option<(String, T)> {
        let url = mp4_from_embed(embed)?;
        *found_any = true;
        accept(&url).map(|v| (url, v))
    };
    if quality.is_none()
        && let Some((url, v)) = ep.default_streaming_url.clone().and_then(|e| try_embed(&e, &mut found_any))
    {
        let label = format!("{} (default)", embed_name(&last_embed));
        return Ok((url, last_embed, label, v));
    }
    let qualities: Vec<&Quality> = match quality {
        Some(i) => ep.server.qualities.get(i).into_iter().collect(),
        None => ep.server.qualities.iter().rev().collect(),
    };
    for q in qualities {
        let servers: Vec<&Server> = match (quality, server) {
            (Some(_), Some(j)) => q.server_list.get(j).into_iter().collect(),
            _ => q.server_list.iter().collect(),
        };
        for s in servers {
            last_embed = match &s.url {
                Some(u) => u.clone(),
                None => match get_json::<Envelope<EmbedUrl>>(&format!("{}/server/{}", anime_source().prefix(), s.server_id)) {
                    Ok(e) => e.data.url,
                    Err(_) => continue,
                },
            };
            if let Some((url, v)) = try_embed(&last_embed, &mut found_any) {
                let label = format!("{} - {}", q.title, s.title.trim());
                return Ok((url, last_embed, label, v));
            }
        }
    }
    let why = if found_any { "Server video tidak merespons. Coba lagi atau pilih kualitas lain." } else { "Tidak ada server dengan video langsung untuk episode ini." };
    Err(format!(
        "{why}
{last_embed}"
    ))
}

/// Episode for providers that list embed URLs directly: one "Stream" quality holding every
/// (name, url) pair, so `resolve_stream` tries them in order like any server list.
pub(crate) fn embeds_episode(embeds: Vec<(String, String)>, next: Option<String>) -> EpisodeDetail {
    let server_list = embeds.into_iter().map(|(title, url)| Server { title, server_id: String::new(), url: Some(url) }).collect();
    EpisodeDetail {
        default_streaming_url: None,
        server: Servers { qualities: vec![Quality { title: "Stream".to_owned(), server_list }] },
        next_episode: next.map(|episode_id| EpisodeRef { episode_id }),
    }
}
