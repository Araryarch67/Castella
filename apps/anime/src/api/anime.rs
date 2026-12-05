//! Otakudesu (`/anime/*`) types and endpoints.

use super::*;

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

/// Anime whose title matches `query` (Otakudesu search).
pub fn search_anime(query: &str) -> Result<Vec<Anime>, String> {
    let q: String = query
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
        .collect();
    Ok(get_json::<Envelope<AnimeList>>(&format!("/anime/search/{q}"))?.data.anime_list)
}

/// First page of anime in a genre (`genre_id` from [`fetch_genres`], e.g. "action").
pub fn genre_anime(genre_id: &str) -> Result<Vec<Anime>, String> {
    Ok(get_json::<Envelope<AnimeList>>(&format!("/anime/genre/{genre_id}?page=1"))?.data.anime_list)
}

pub fn fetch_genres() -> Result<Vec<Genre>, String> {
    Ok(get_json::<Envelope<Genres>>("/anime/genre")?.data.genre_list)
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
    let anime: Envelope<AnimeHome> = get_json("/anime/home")?;
    let manga: Comics = get_json("/comic/populer")?;
    Ok(Home {
        ongoing: anime.data.ongoing.anime_list,
        completed: anime.data.completed.anime_list,
        manga: manga.comics.into_iter().map(|c| Comic { image: full_size_komiku(&c.image), ..c }).collect(),
    })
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
    Ok(get_json::<Envelope<AnimeDetail>>(&format!("/anime/anime/{id}"))?.data)
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    /// Host name as the site labels it ("odstream", "filedon", ...); may carry stray spaces.
    #[serde(default)]
    pub title: String,
    pub server_id: String,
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
    Ok(get_json::<Envelope<EpisodeDetail>>(&format!("/anime/episode/{id}"))?.data)
}
