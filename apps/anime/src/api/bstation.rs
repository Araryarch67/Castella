//! Bstation (bilibili.tv) adapter: the site's own JSON API, Indonesian locale. Anime ids are
//! season ids; episode ids are "{season}/{episode}" so the episode page can find the next one.
//! Video and audio come as separate DASH files, joined by a manifest the local proxy serves;
//! subtitles are separate ASS files. Premium episodes need the user's own logged-in session.

use std::sync::Mutex;

use super::*;
use serde_json::Value;

const API: &str = "https://api.bilibili.tv/intl/gateway/web/v2";
const PLAYURL: &str = "https://api.bilibili.tv/intl/gateway/web/playurl";
/// Where the user logs in; the site's cookies make up the session.
pub const BSTATION_LOGIN_URL: &str = "https://www.bilibili.tv/id/login";
pub const SITE: &str = "https://www.bilibili.tv";

/// Cookie header of the user's own bilibili.tv login, empty when logged out.
static SESSION: Mutex<String> = Mutex::new(String::new());

pub fn set_bstation_session(cookies: &str) {
    if let Ok(mut s) = SESSION.lock() {
        *s = cookies.to_owned();
    }
}

/// Logged in: the session holds bilibili's auth cookie.
pub fn bstation_logged_in() -> bool {
    SESSION.lock().is_ok_and(|s| s.contains("SESSDATA="))
}

/// The `data` of an API answer, or a message for people.
fn get(url: &str) -> Result<Value, String> {
    let sep = if url.contains('?') { '&' } else { '?' };
    let url = format!("{url}{sep}platform=web&s_locale=id_ID");
    let mut req = agent().get(&url).header("User-Agent", "Mozilla/5.0");
    let session = SESSION.lock().map(|s| s.clone()).unwrap_or_default();
    if !session.is_empty() {
        req = req.header("Cookie", session);
    }
    let body = req.call().and_then(|mut r| r.body_mut().read_to_string()).map_err(|e| friendly(&url, e))?;
    let v: Value = serde_json::from_str(&body).map_err(|e| {
        eprintln!("{url}: {e}");
        "Data dari Bstation tidak bisa dibaca. Coba lagi nanti.".to_owned()
    })?;
    match v["code"].as_i64() {
        Some(0) => Ok(v["data"].clone()),
        code => {
            eprintln!("{url}: code {code:?} {}", v["message"]);
            Err("Bstation menolak permintaan ini. Coba lagi nanti.".to_owned())
        }
    }
}

/// Ids come as strings or numbers depending on the endpoint.
fn id(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().trim().to_owned()
}

fn cards<'a>(items: impl IntoIterator<Item = &'a Value>) -> Vec<Anime> {
    let mut out: Vec<Anime> = Vec::new();
    for c in items {
        let (Some(title), Some(anime_id)) = (c["title"].as_str(), id(&c["season_id"])) else { continue };
        if out.iter().any(|a| a.anime_id == anime_id) {
            continue;
        }
        let status = Some(text(&c["index_show"])).filter(|s| !s.is_empty());
        out.push(Anime { title: title.to_owned(), poster: text(&c["cover"]), episodes: None, release_day: None, score: None, status, anime_id });
    }
    out
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// One page (from 1) of the anime index, hottest first; `filter` like "&style_id=20002".
fn index(filter: &str, page: u32, size: u32) -> Result<Vec<Anime>, String> {
    let d = get(&format!("{API}/ogv/index/items_v2?season_type=1,4&order=0&pn={page}&ps={size}{filter}"))?;
    Ok(cards(list(&d["cards"])))
}

pub(crate) fn home() -> Result<(Vec<Anime>, Vec<Anime>), String> {
    // The airing schedule, newest day first.
    let days = get(&format!("{API}/anime/timeline"))?;
    let ongoing = cards(list(&days["items"]).iter().rev().flat_map(|d| list(&d["cards"])));
    // "Baru tamat": popular series already finished.
    let finished = index("", 1, 30)?.into_iter().filter(|a| a.status.as_deref() == Some("Tamat")).collect();
    Ok((ongoing, finished))
}

/// `q` comes URL-encoded from `search_anime`.
pub(crate) fn search(q: &str, page: u32) -> Result<Vec<Anime>, String> {
    let d = get(&format!("{API}/search_v2/anime?keyword={q}&pn={page}&ps=20"))?;
    Ok(cards(list(&d["items"])))
}

pub(crate) fn genre(id: &str, page: u32) -> Result<Vec<Anime>, String> {
    index(&format!("&style_id={id}"), page, 20)
}

pub(crate) fn genres() -> Result<Vec<Genre>, String> {
    let d = get(&format!("{API}/anime/filters"))?;
    Ok(list(&d["items"]["style_id"]["values"])
        .iter()
        .filter_map(|g| Some(Genre { title: g["name"].as_str()?.trim().to_owned(), genre_id: id(&g["keyword"])? }))
        .collect())
}

/// Numbered episodes of a season (OP/ED/PV extras left out), newest first like other providers.
/// Each comes with whether it is Premium-only.
fn episodes(season: &str) -> Result<Vec<(Episode, bool)>, String> {
    let d = get(&format!("{API}/ogv/play/episodes?season_id={season}"))?;
    let mut eps: Vec<(Episode, bool)> = list(&d["sections"])
        .iter()
        .flat_map(|s| list(&s["episodes"]))
        .filter_map(|e| {
            let short = e["short_title_display"].as_str()?;
            let n = short.strip_prefix('E').filter(|n| n.chars().all(|c| c.is_ascii_digit()))?.parse().ok()?;
            let locked = e["limit"].as_i64().unwrap_or(0) != 0;
            let episode_id = format!("{season}/{}", id(&e["episode_id"])?);
            Some((Episode { eps: Some(n), date: locked.then(|| "Premium".to_owned()), episode_id }, locked))
        })
        .collect();
    eps.reverse();
    Ok(eps)
}

pub(crate) fn anime(id: &str) -> Result<AnimeDetail, String> {
    let d = get(&format!("{API}/ogv/play/season_info?season_id={id}"))?;
    let s = if d["season"].is_object() { &d["season"] } else { &d };
    let paragraphs = text(&s["description"]).lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect();
    Ok(AnimeDetail {
        title: text(&s["title"]),
        japanese: Some(text(&s["origin_name"])).filter(|t| !t.is_empty()).unwrap_or_else(|| text(&s["alias_name"])),
        score: String::new(),
        studios: String::new(),
        aired: String::new(),
        kind: text(&s["season_type"]),
        status: text(&s["index_show"]),
        synopsis: Synopsis { paragraphs },
        genre_list: list(&s["styles"]).iter().filter_map(|g| Some(Named { title: g["title"].as_str()?.trim().to_owned() })).collect(),
        episode_list: episodes(id)?.into_iter().map(|(e, _)| e).collect(),
    })
}

pub(crate) fn episode(id: &str) -> Result<EpisodeDetail, String> {
    let (season, ep) = id.split_once('/').ok_or("Episode ini tidak dikenali.")?;
    let list = episodes(season)?;
    let cur = list.iter().find(|(e, _)| e.episode_id == id);
    if cur.is_some_and(|(_, locked)| *locked) && !bstation_logged_in() {
        return Err("Episode ini khusus Premium. Login akun Bstation Premium di Pengaturan untuk menontonnya.".to_owned());
    }
    let n = cur.and_then(|(e, _)| e.eps);
    let next = n.and_then(|n| list.iter().filter_map(|(e, _)| Some((e.eps.filter(|m| *m > n)?, e))).min_by(|a, b| a.0.total_cmp(&b.0)));
    Ok(embeds_episode(vec![("Bstation".to_owned(), format!("bstation:{ep}"))], next.map(|(_, e)| e.episode_id.clone())))
}

/// A DASH manifest joining one video and one audio file of the episode, served by the local
/// proxy. The best quality with a URL wins (480p logged out, more with a login), AVC before HEVC
/// for players without HEVC decoding.
pub(crate) fn stream(ep: &str) -> Option<String> {
    let d = get(&format!("{PLAYURL}?ep_id={ep}&qn=112&type=0&device=wap&tf=0")).ok()?;
    let p = &d["playurl"];
    let has_url = |r: &&Value| r["url"].as_str().is_some_and(|u| !u.is_empty());
    let videos: Vec<&Value> = list(&p["video"]).iter().map(|v| &v["video_resource"]).filter(has_url).collect();
    let video = videos.iter().find(|v| text(&v["codecs"]).starts_with("avc")).or(videos.first())?;
    let audio = list(&p["audio_resource"]).iter().find(has_url)?;
    let duration = p["duration"].as_f64()? / 1000.0;
    // The CDN answers 403 without the site as referer, so the manifest points at the proxy.
    let relay = |r: &Value, kind: &str| -> Option<Value> {
        let mut r = r.clone();
        r["url"] = proxy::forward(&format!("{ep}-{kind}.m4s"), &text(&r["url"]), "https://www.bilibili.tv/")?.into();
        Some(r)
    };
    proxy::manifest(ep, mpd(&relay(video, "video")?, &relay(audio, "audio")?, duration))
}

fn mpd(video: &Value, audio: &Value, duration: f64) -> String {
    let rep = |r: &Value, kind: &str| {
        let size = if kind == "video" { format!(" width=\"{}\" height=\"{}\"", r["width"], r["height"]) } else { String::new() };
        let url = text(&r["url"]).replace('&', "&amp;");
        format!(
            "<AdaptationSet mimeType=\"{}\" contentType=\"{kind}\"><Representation id=\"{kind}\" bandwidth=\"{}\" codecs=\"{}\"{size}>\
             <BaseURL>{url}</BaseURL><SegmentBase indexRange=\"{}\"><Initialization range=\"{}\"/></SegmentBase></Representation></AdaptationSet>",
            text(&r["mime_type"]),
            r["bandwidth"],
            text(&r["codecs"]),
            text(&r["segment_base"]["index_range"]),
            text(&r["segment_base"]["range"]),
        )
    };
    format!(
        "<?xml version=\"1.0\"?><MPD xmlns=\"urn:mpeg:dash:schema:mpd:2011\" type=\"static\" mediaPresentationDuration=\"PT{duration:.3}S\" \
         minBufferTime=\"PT2S\" profiles=\"urn:mpeg:dash:profile:isoff-on-demand:2011\"><Period>{}{}</Period></MPD>",
        rep(video, "video"),
        rep(audio, "audio")
    )
}

/// Subtitle (ASS) URL for an episode id: Indonesian, else English.
pub(crate) fn subtitle(id: &str) -> Option<String> {
    let ep = id.split_once('/')?.1;
    let d = get(&format!("{API}/subtitle?episode_id={ep}")).ok()?;
    let subs = list(&d["subtitles"]);
    ["id", "en"].iter().find_map(|lang| subs.iter().find(|s| s["lang_key"] == *lang)?["url"].as_str().map(str::to_owned))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_escapes_and_joins_tracks() {
        let v: Value = serde_json::json!({"url": "https://v.cdn/a.m4s?x=1&y=2", "mime_type": "video/mp4", "bandwidth": 300, "codecs": "avc1.64001F",
            "width": 852, "height": 480, "segment_base": {"range": "0-908", "index_range": "909-4516"}});
        let a: Value = serde_json::json!({"url": "https://v.cdn/b.m4s", "mime_type": "audio/mp4", "bandwidth": 170, "codecs": "mp4a.40.2",
            "segment_base": {"range": "0-817", "index_range": "818-4425"}});
        let m = mpd(&v, &a, 1489.03);
        assert!(m.contains("<BaseURL>https://v.cdn/a.m4s?x=1&amp;y=2</BaseURL>"));
        assert!(m.contains("indexRange=\"909-4516\"><Initialization range=\"0-908\"/>"));
        assert!(m.contains("contentType=\"audio\"") && m.contains("mediaPresentationDuration=\"PT1489.030S\""));
        assert!(m.contains("width=\"852\" height=\"480\""));
    }

    /// Live: browse, then resolve a free episode to a manifest ffprobe can read.
    /// `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn bstation_end_to_end() {
        set_anime_source(AnimeSource::Bstation);
        let home = fetch_home().unwrap();
        assert!(!home.ongoing.is_empty() && !home.completed.is_empty());
        let found = search_anime("one piece", 1).unwrap();
        assert!(found.iter().any(|a| a.anime_id == "37976"), "{}", found.len());
        assert!(!search_anime("one piece", 2).unwrap().is_empty());
        let g = fetch_genres().unwrap();
        assert!(!genre_anime(&g[0].genre_id, 2).unwrap().is_empty());
        // Blue Lock: every episode free.
        let d = fetch_anime("2069747").unwrap();
        assert!(d.title.contains("Blue Lock") && !d.genre_list.is_empty() && !d.synopsis.paragraphs.is_empty());
        let first = d.episode_list.last().unwrap();
        assert_eq!(first.eps, Some(1.0));
        let ep = fetch_episode(&first.episode_id).unwrap();
        assert!(ep.next_episode.is_some());
        let (url, ..) = resolve_stream(&ep, None, None, |_| Some(())).unwrap();
        assert!(url.ends_with(".mpd"), "{url}");
        let probe = std::process::Command::new("ffprobe")
            .args(["-v", "error", "-show_entries", "format=duration", "-of", "default=nw=1:nk=1", &url])
            .output()
            .unwrap();
        let secs: f32 = String::from_utf8_lossy(&probe.stdout).trim().parse().unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&probe.stderr)));
        assert!(secs > 600.0, "{secs}");
        assert!(subtitle(&first.episode_id).is_some_and(|s| s.starts_with("https://")));
        // One Piece episode 1 is Premium-only.
        let op = fetch_anime("37976").unwrap();
        let e1 = op.episode_list.iter().find(|e| e.eps == Some(1.0)).unwrap();
        assert_eq!(e1.date.as_deref(), Some("Premium"));
        assert!(fetch_episode(&e1.episode_id).is_err());
    }
}
