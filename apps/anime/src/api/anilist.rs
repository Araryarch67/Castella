//! AniList metadata (https://anilist.co, public GraphQL, no key): a sharper cover, the score and
//! when the next episode airs, matched to a source title by AniList's own search.

use super::*;

const URL: &str = "https://graphql.anilist.co";
const QUERY: &str = "query($q:String){Media(search:$q,type:ANIME){averageScore coverImage{extraLarge} nextAiringEpisode{episode airingAt}}}";

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AniList {
    /// 0..=100.
    pub average_score: Option<u32>,
    pub cover_image: Cover,
    pub next_airing_episode: Option<Airing>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Cover {
    pub extra_large: Option<String>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Airing {
    pub episode: u32,
    /// Unix seconds.
    pub airing_at: i64,
}

#[derive(Deserialize)]
struct Media {
    #[serde(rename = "Media")]
    media: AniList,
}

impl AniList {
    /// "8.1" from an average score of 81.
    pub fn score(&self) -> Option<String> {
        self.average_score.map(|s| format!("{:.1}", s as f32 / 10.0))
    }
}

/// Source titles carry subtitle notes and season tags AniList's search does not know.
fn search_title(title: &str) -> String {
    let t = title.replace(" Subtitle Indonesia", "").replace(" Sub Indo", "");
    t.split(['(', '[']).next().unwrap_or(&t).trim().to_owned()
}

/// AniList entry for `title`, cached per session (AniList allows ~30 requests a minute).
pub fn fetch_anilist(title: &str) -> Result<AniList, String> {
    type Cache = LazyLock<Mutex<HashMap<String, AniList>>>;
    static CACHE: Cache = LazyLock::new(Mutex::default);
    let q = search_title(title);
    if let Some(hit) = CACHE.lock().ok().and_then(|c| c.get(&q).cloned()) {
        return Ok(hit);
    }
    let body = serde_json::json!({ "query": QUERY, "variables": { "q": q } });
    let reply: Envelope<Media> = agent().post(URL).header("Accept", "application/json").send_json(&body).and_then(|mut r| r.body_mut().read_json()).map_err(|e| {
        eprintln!("anilist {q}: {e}");
        "Tidak ada data AniList untuk judul ini.".to_owned()
    })?;
    if let Ok(mut c) = CACHE.lock() {
        c.insert(q, reply.data.media.clone());
    }
    Ok(reply.data.media)
}

/// "2 hari 4 jam", "5 jam 12 menit", "12 menit" until `secs` from now.
pub fn countdown(secs: i64) -> String {
    let (d, h, m) = (secs / 86_400, secs / 3600 % 24, (secs / 60 % 60).max(if secs < 3600 { 1 } else { 0 }));
    match (d, h) {
        (0, 0) => format!("{m} menit"),
        (0, _) => format!("{h} jam {m} menit"),
        _ => format!("{d} hari {h} jam"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_search_title() {
        assert_eq!(search_title("One Piece Subtitle Indonesia"), "One Piece");
        assert_eq!(search_title("Kimetsu no Yaiba (Season 4) Sub Indo"), "Kimetsu no Yaiba");
    }

    #[test]
    fn parses_media() {
        let r: Envelope<Media> = serde_json::from_str(
            r#"{"data":{"Media":{"averageScore":81,"coverImage":{"extraLarge":"https://s4.anilist.co/x.jpg"},"nextAiringEpisode":{"episode":10,"airingAt":1765000000}}}}"#,
        )
        .unwrap();
        assert_eq!(r.data.media.score().as_deref(), Some("8.1"));
        assert_eq!(r.data.media.next_airing_episode.map(|a| a.episode), Some(10));
        let none: Envelope<Media> = serde_json::from_str(r#"{"data":{"Media":{"averageScore":null,"coverImage":{"extraLarge":null},"nextAiringEpisode":null}}}"#).unwrap();
        assert_eq!(none.data.media.score(), None);
    }

    #[test]
    fn countdown_formats() {
        assert_eq!(countdown(30), "1 menit");
        assert_eq!(countdown(12 * 60), "12 menit");
        assert_eq!(countdown(5 * 3600 + 12 * 60), "5 jam 12 menit");
        assert_eq!(countdown(2 * 86_400 + 4 * 3600 + 59), "2 hari 4 jam");
    }

    #[test]
    #[ignore = "network"]
    fn finds_a_known_title() {
        let a = fetch_anilist("One Piece Subtitle Indonesia").unwrap();
        assert!(a.cover_image.extra_large.is_some());
    }
}
