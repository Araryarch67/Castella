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
        let url = &html[start..end];
        url.starts_with("http").then(|| url.to_owned())
    })
}

pub(crate) fn mp4_from_embed(embed: &str) -> Option<String> {
    let html = agent().get(embed).header("User-Agent", "Mozilla/5.0").call().ok()?.body_mut().read_to_string().ok()?;
    find_mp4(&html)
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
pub fn resolve_stream<T>(ep: &EpisodeDetail, quality: Option<usize>, server: Option<usize>, mut accept: impl FnMut(&str) -> Option<T>) -> Result<(String, String, String, T), String> {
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
            let Ok(embed) = get_json::<Envelope<EmbedUrl>>(&format!("/anime/server/{}", s.server_id)) else {
                continue;
            };
            last_embed = embed.data.url;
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
