//! Anichin (donghua) adapter: snake_case JSON, mostly without the `data` envelope, and episode
//! pages that list embed URLs directly instead of server ids.

use super::*;
use serde_json::Value;

const P: &str = "/anime/donghua";

#[derive(Deserialize)]
struct Item {
    title: String,
    slug: String,
    #[serde(default)]
    poster: String,
    status: Option<String>,
}

impl From<Item> for Anime {
    fn from(i: Item) -> Anime {
        Anime { title: i.title, poster: i.poster, episodes: None, release_day: None, score: None, status: i.status, anime_id: i.slug }
    }
}

fn items(v: Vec<Item>) -> Vec<Anime> {
    v.into_iter().map(Anime::from).collect()
}

#[derive(Deserialize)]
struct Ongoing {
    ongoing_donghua: Vec<Item>,
}

#[derive(Deserialize)]
struct Completed {
    completed_donghua: Vec<Item>,
}

#[derive(Deserialize)]
struct Data<T> {
    data: T,
}

pub(crate) fn home() -> Result<(Vec<Anime>, Vec<Anime>), String> {
    let ongoing = get_json::<Ongoing>(&format!("{P}/ongoing/1"))?.ongoing_donghua;
    let completed = get_json::<Completed>(&format!("{P}/completed/1"))?.completed_donghua;
    Ok((items(ongoing), items(completed)))
}

pub(crate) fn search(q: &str, page: u32) -> Result<Vec<Anime>, String> {
    Ok(items(get_json::<Data<Vec<Item>>>(&format!("{P}/search/{q}/{page}"))?.data))
}

pub(crate) fn genre(id: &str, page: u32) -> Result<Vec<Anime>, String> {
    Ok(items(get_json::<Data<Vec<Item>>>(&format!("{P}/genres/{id}/{page}"))?.data))
}

#[derive(Deserialize)]
struct GenreItem {
    name: String,
    slug: String,
}

pub(crate) fn genres() -> Result<Vec<Genre>, String> {
    Ok(get_json::<Data<Vec<GenreItem>>>(&format!("{P}/genres"))?.data.into_iter().map(|g| Genre { title: g.name, genre_id: g.slug }).collect())
}

#[derive(Deserialize)]
struct Ep {
    #[serde(default)]
    episode_number: Value,
    release_date: Option<String>,
    slug: String,
}

#[derive(Deserialize)]
struct Detail {
    title: String,
    alter_title: Option<String>,
    rating: Option<String>,
    studio: Option<String>,
    released: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    status: Option<String>,
    synopsis: Option<String>,
    #[serde(default)]
    genres: Vec<GenreItem>,
    #[serde(default)]
    episodes_list: Vec<Ep>,
}

pub(crate) fn anime(id: &str) -> Result<AnimeDetail, String> {
    let d = get_json::<Detail>(&format!("{P}/detail/{id}"))?;
    Ok(AnimeDetail {
        title: d.title,
        japanese: d.alter_title.unwrap_or_default(),
        score: d.rating.unwrap_or_default(),
        studios: d.studio.unwrap_or_default(),
        aired: d.released.unwrap_or_default(),
        kind: d.kind.unwrap_or_default(),
        status: d.status.unwrap_or_default(),
        synopsis: Synopsis { paragraphs: d.synopsis.into_iter().flat_map(|s| s.lines().map(str::to_owned).collect::<Vec<_>>()).filter(|l| !l.trim().is_empty()).collect() },
        genre_list: d.genres.into_iter().map(|g| Named { title: g.name }).collect(),
        episode_list: d.episodes_list.into_iter().map(|e| Episode { eps: number(&e.episode_number), date: e.release_date, episode_id: e.slug }).collect(),
    })
}

#[derive(Deserialize)]
struct Link {
    name: String,
    url: String,
}

#[derive(Deserialize, Default)]
struct Streaming {
    #[serde(default)]
    servers: Vec<Link>,
}

#[derive(Deserialize)]
struct Slug {
    slug: String,
}

#[derive(Deserialize, Default)]
struct Navigation {
    next_episode: Option<Slug>,
}

#[derive(Deserialize)]
struct EpisodePage {
    #[serde(default)]
    streaming: Streaming,
    #[serde(default)]
    navigation: Navigation,
}

pub(crate) fn episode(id: &str) -> Result<EpisodeDetail, String> {
    let e = get_json::<EpisodePage>(&format!("{P}/episode/{id}"))?;
    Ok(embeds_episode(e.streaming.servers.into_iter().map(|l| (l.name, l.url)).collect(), e.navigation.next_episode.map(|n| n.slug)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Live: browse and resolve a playable stream. `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn donghua_end_to_end() {
        set_anime_source(AnimeSource::Donghua);
        let home = fetch_home().unwrap();
        assert!(!home.ongoing.is_empty() && !home.completed.is_empty());
        assert!(!search_anime("little fairy yao", 1).unwrap().is_empty());
        let g = fetch_genres().unwrap();
        assert!(!genre_anime("action", 1).unwrap().is_empty() && !genre_anime("action", 2).unwrap().is_empty() && !g.is_empty());
        let d = fetch_anime("little-fairy-yao").unwrap();
        assert!(d.episode_list.iter().any(|e| e.eps.is_some()));
        let ep = fetch_episode("little-fairy-yao-episode-03-subtitle-indonesia").unwrap();
        assert!(ep.next_episode.is_some());
        let (url, _, label, _) = resolve_stream(&ep, None, None, |_| Some(())).unwrap();
        assert!(url.contains(".mp4"), "{url} via {label}");
    }
}
