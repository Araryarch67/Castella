//! Anime types and endpoints. Calls go to the selected provider (`anime_source`); Otakudesu
//! is served from here, other providers map their own JSON in their adapter module.

use super::*;
use serde_json::Value;

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Anime {
    pub title: String,
    pub poster: String,
    pub episodes: Option<f64>,
    pub release_day: Option<String>,
    pub score: Option<String>,
    pub status: Option<String>,
    pub anime_id: String,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Genre {
    pub title: String,
    pub genre_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Genres {
    pub(crate) genre_list: Vec<Genre>,
}

/// `query` for a URL: letters, digits and `%20`, the rest dropped.
pub(crate) fn encode_query(query: &str) -> String {
    query
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_string()
            } else if c == ' ' {
                "%20".to_owned()
            } else {
                String::new()
            }
        })
        .collect()
}

/// Anime whose title matches `query`, one page (from 1) at a time; an empty page ends the list.
pub fn search_anime(query: &str, page: u32) -> Result<Vec<Anime>, String> {
    let q = encode_query(query);
    match anime_source() {
        // Otakudesu search has a single page.
        AnimeSource::Otakudesu if page > 1 => Ok(Vec::new()),
        AnimeSource::Otakudesu => Ok(get_json::<Envelope<AnimeList>>(&format!("/anime/search/{q}"))?.data.anime_list),
        AnimeSource::Samehadaku => samehadaku::search(&q, page),
        AnimeSource::Donghua => donghua::search(&q, page),
        AnimeSource::AnimeHeaven => animeheaven::search(&q, page),
        AnimeSource::Oploverz => oploverz::search(&q, page),
        AnimeSource::Bstation => bstation::search(&q, page),
    }
}

/// One page (from 1) of anime in a genre (`genre_id` from [`fetch_genres`], e.g. "action").
pub fn genre_anime(genre_id: &str, page: u32) -> Result<Vec<Anime>, String> {
    match anime_source() {
        AnimeSource::Otakudesu => Ok(get_json::<Envelope<AnimeList>>(&format!("/anime/genre/{genre_id}?page={page}"))?.data.anime_list),
        AnimeSource::Samehadaku => samehadaku::genre(genre_id, page),
        AnimeSource::Donghua => donghua::genre(genre_id, page),
        AnimeSource::AnimeHeaven => animeheaven::genre(genre_id, page),
        AnimeSource::Oploverz => oploverz::genre(genre_id, page),
        AnimeSource::Bstation => bstation::genre(genre_id, page),
    }
}

pub fn fetch_genres() -> Result<Vec<Genre>, String> {
    match anime_source() {
        AnimeSource::Otakudesu => Ok(get_json::<Envelope<Genres>>("/anime/genre")?.data.genre_list),
        AnimeSource::Samehadaku => samehadaku::genres(),
        AnimeSource::Donghua => donghua::genres(),
        AnimeSource::AnimeHeaven => animeheaven::genres(),
        AnimeSource::Oploverz => oploverz::genres(),
        AnimeSource::Bstation => bstation::genres(),
    }
}

pub struct Home {
    pub ongoing: Vec<Anime>,
    pub completed: Vec<Anime>,
    pub manga: Vec<Comic>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AnimeList {
    pub(crate) anime_list: Vec<Anime>,
}

#[derive(Deserialize)]
pub(crate) struct AnimeHome {
    pub(crate) ongoing: AnimeList,
    pub(crate) completed: AnimeList,
}

#[derive(Deserialize)]
pub(crate) struct Comics {
    pub(crate) comics: Vec<Comic>,
}

pub fn fetch_home() -> Result<Home, String> {
    let (ongoing, completed) = match anime_source() {
        AnimeSource::Otakudesu => {
            let anime: Envelope<AnimeHome> = get_json("/anime/home")?;
            (anime.data.ongoing.anime_list, anime.data.completed.anime_list)
        }
        AnimeSource::Samehadaku => samehadaku::home()?,
        AnimeSource::Donghua => donghua::home()?,
        AnimeSource::AnimeHeaven => animeheaven::home()?,
        AnimeSource::Oploverz => oploverz::home()?,
        AnimeSource::Bstation => bstation::home()?,
    };
    Ok(Home { ongoing, completed, manga: manga_home()? })
}

#[derive(Deserialize, Clone)]
pub struct Named {
    pub title: String,
}

#[derive(Deserialize, Clone)]
pub struct Episode {
    /// Can be fractional (recaps/specials, e.g. One Piece 1030.5); `Display` prints 9.0 as "9".
    pub eps: Option<f64>,
    pub date: Option<String>,
    #[serde(rename = "episodeId")]
    pub episode_id: String,
}

#[derive(Deserialize, Default)]
pub struct Synopsis {
    pub paragraphs: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnimeDetail {
    pub title: String,
    #[serde(default)]
    pub japanese: String,
    #[serde(default)]
    pub score: String,
    #[serde(default)]
    pub studios: String,
    #[serde(default)]
    pub aired: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub synopsis: Synopsis,
    #[serde(default)]
    pub genre_list: Vec<Named>,
    #[serde(default)]
    pub episode_list: Vec<Episode>,
}

pub fn fetch_anime(id: &str) -> Result<AnimeDetail, String> {
    match anime_source() {
        AnimeSource::Otakudesu => Ok(get_json::<Envelope<AnimeDetail>>(&format!("/anime/anime/{id}"))?.data),
        AnimeSource::Samehadaku => samehadaku::anime(id),
        AnimeSource::Donghua => donghua::anime(id),
        AnimeSource::AnimeHeaven => animeheaven::anime(id),
        AnimeSource::Oploverz => oploverz::anime(id),
        AnimeSource::Bstation => bstation::anime(id),
    }
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    /// Host name as the site labels it ("odstream", "filedon", ...); may carry stray spaces.
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub server_id: String,
    /// Embed URL given up front (providers without a `/server/:id` lookup).
    #[serde(skip)]
    pub url: Option<String>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Quality {
    pub title: String,
    pub server_list: Vec<Server>,
}

#[derive(Deserialize, Clone, Default)]
pub struct Servers {
    #[serde(default)]
    pub qualities: Vec<Quality>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EpisodeRef {
    pub episode_id: String,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EpisodeDetail {
    pub default_streaming_url: Option<String>,
    #[serde(default)]
    pub server: Servers,
    pub next_episode: Option<EpisodeRef>,
}

pub fn fetch_episode(id: &str) -> Result<EpisodeDetail, String> {
    match anime_source() {
        AnimeSource::Donghua => donghua::episode(id),
        AnimeSource::AnimeHeaven => animeheaven::episode(id),
        AnimeSource::Oploverz => oploverz::episode(id),
        AnimeSource::Bstation => bstation::episode(id),
        // Otakudesu and Samehadaku share the episode and server shape.
        src => Ok(get_json::<Envelope<EpisodeDetail>>(&format!("{}/episode/{id}", src.prefix()))?.data),
    }
}

/// Subtitle file URL for an episode, from providers that keep subtitles apart from the video.
pub fn fetch_subtitle(id: &str) -> Option<String> {
    match anime_source() {
        AnimeSource::Bstation => bstation::subtitle(id),
        _ => None,
    }
}

// Loose parsers shared by the provider adapters, which disagree on JSON types.

/// Number from a JSON number or a string like "10" / "Ep 02".
pub(crate) fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.split(|c: char| !(c.is_ascii_digit() || c == '.')).find(|t| !t.is_empty()).and_then(|t| t.parse().ok()),
        _ => None,
    }
}

/// Score text from "6.59" with a leading star, or from `{"value": "8.11"}`.
pub(crate) fn score(v: &Value) -> Option<String> {
    let s = match v {
        Value::String(s) => s.as_str(),
        Value::Object(o) => o.get("value")?.as_str()?,
        _ => return None,
    };
    let s = s.trim_start_matches(|c: char| !c.is_ascii_digit()).trim();
    (!s.is_empty()).then(|| s.to_owned())
}
