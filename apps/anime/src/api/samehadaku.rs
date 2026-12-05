//! Samehadaku adapter. Same envelope and episode/server shape as Otakudesu, but list items carry
//! episode counts as text, scores as "6.59" with a star or as `{value, users}`, and episode
//! numbers in `title`, so lists and the detail page are mapped here.

use super::*;
use serde_json::Value;

const P: &str = "/anime/samehadaku";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    title: String,
    #[serde(default)]
    poster: String,
    #[serde(default)]
    episodes: Value,
    #[serde(default)]
    score: Value,
    status: Option<String>,
    released_on: Option<String>,
    anime_id: String,
}

impl From<Item> for Anime {
    fn from(i: Item) -> Anime {
        Anime { title: i.title, poster: i.poster, episodes: number(&i.episodes), release_day: i.released_on, score: score(&i.score), status: i.status, anime_id: i.anime_id }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct List {
    anime_list: Vec<Item>,
}

fn list(path: &str) -> Result<Vec<Anime>, String> {
    Ok(get_json::<Envelope<List>>(path)?.data.anime_list.into_iter().map(Anime::from).collect())
}

#[derive(Deserialize)]
struct HomeData {
    recent: List,
}

/// Recently updated (all ongoing) and the latest completed series.
pub(crate) fn home() -> Result<(Vec<Anime>, Vec<Anime>), String> {
    let recent = get_json::<Envelope<HomeData>>(&format!("{P}/home"))?.data.recent.anime_list.into_iter().map(Anime::from).collect();
    Ok((recent, list(&format!("{P}/completed?order=latest"))?))
}

/// Samehadaku search returns one post per episode ("one-piece-episode-1180") and batch posts;
/// fold episodes into their series and drop batches, which cannot be streamed.
pub(crate) fn search(q: &str, page: u32) -> Result<Vec<Anime>, String> {
    Ok(series_only(list(&format!("{P}/search?q={q}&page={page}"))?))
}

pub(crate) fn series_only(found: Vec<Anime>) -> Vec<Anime> {
    let mut out: Vec<Anime> = Vec::new();
    for mut a in found {
        if a.anime_id.contains("-batch") {
            continue;
        }
        if let Some((series, _)) = a.anime_id.split_once("-episode-") {
            a.anime_id = series.to_owned();
            a.title = a.title.split(" Episode ").next().unwrap_or(&a.title).to_owned();
            a.status = None;
        }
        if !out.iter().any(|o| o.anime_id == a.anime_id) {
            out.push(a);
        }
    }
    out
}

pub(crate) fn genre(id: &str, page: u32) -> Result<Vec<Anime>, String> {
    list(&format!("{P}/genres/{id}?page={page}"))
}

pub(crate) fn genres() -> Result<Vec<Genre>, String> {
    Ok(get_json::<Envelope<Genres>>(&format!("{P}/genres"))?.data.genre_list)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ep {
    #[serde(default)]
    title: Value,
    episode_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Detail {
    title: String,
    japanese: Option<String>,
    #[serde(default)]
    score: Value,
    studios: Option<String>,
    aired: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    status: Option<String>,
    #[serde(default)]
    synopsis: Synopsis,
    #[serde(default)]
    genre_list: Vec<Named>,
    #[serde(default)]
    episode_list: Vec<Ep>,
}

pub(crate) fn anime(id: &str) -> Result<AnimeDetail, String> {
    let d = get_json::<Envelope<Detail>>(&format!("{P}/anime/{id}"))?.data;
    Ok(AnimeDetail {
        title: d.title,
        japanese: d.japanese.unwrap_or_default(),
        score: score(&d.score).unwrap_or_default(),
        studios: d.studios.unwrap_or_default(),
        aired: d.aired.unwrap_or_default(),
        kind: d.kind.unwrap_or_default(),
        status: d.status.unwrap_or_default(),
        synopsis: d.synopsis,
        genre_list: d.genre_list,
        episode_list: d.episode_list.into_iter().map(|e| Episode { eps: number(&e.title), date: None, episode_id: e.episode_id }).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn anime(id: &str, title: &str) -> Anime {
        Anime { title: title.into(), poster: String::new(), episodes: None, release_day: None, score: None, status: Some("2 Bulan yang lalu".into()), anime_id: id.into() }
    }

    #[test]
    fn folds_episode_posts_into_series() {
        let found = vec![
            anime("one-piece-batch-part-2", "One Piece [BATCH] Part 2"),
            anime("one-piece-episode-1180", "One Piece Episode 1180"),
            anime("one-piece-episode-1179", "One Piece Episode 1179"),
            anime("one-piece-film-red", "One Piece Film Red"),
        ];
        let out = series_only(found);
        let ids: Vec<&str> = out.iter().map(|a| a.anime_id.as_str()).collect();
        assert_eq!(ids, ["one-piece", "one-piece-film-red"]);
        assert_eq!(out[0].title, "One Piece");
        assert!(out[0].status.is_none());
    }

    #[test]
    fn reads_loose_numbers_and_scores() {
        assert_eq!(number(&json!(1180)), Some(1180.0));
        assert_eq!(number(&json!("Ep 02")), Some(2.0));
        assert_eq!(number(&json!("10")), Some(10.0));
        assert_eq!(number(&json!(null)), None);
        assert_eq!(score(&json!("\u{2605} 6.95")).as_deref(), Some("6.95"));
        assert_eq!(score(&json!({"value": "8.11", "users": ""})).as_deref(), Some("8.11"));
        assert_eq!(score(&json!("")), None);
    }

    /// Live: the whole Samehadaku path down to a playable MP4. `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn samehadaku_end_to_end() {
        set_anime_source(AnimeSource::Samehadaku);
        let home = fetch_home().unwrap();
        assert!(!home.ongoing.is_empty() && !home.completed.is_empty());
        assert!(!search_anime("one piece", 1).unwrap().is_empty());
        assert!(!genre_anime("action", 2).unwrap().is_empty());
        assert!(!fetch_genres().unwrap().is_empty());
        let d = fetch_anime("one-piece").unwrap();
        assert!(d.episode_list.iter().any(|e| e.eps.is_some()));
        // Newest episodes may only have Mega/Filedon (no direct file); 1141 has a "Premium" MP4.
        let ep = fetch_episode("one-piece-episode-1141").unwrap();
        let (url, _, label, _) = resolve_stream(&ep, None, None, |_| Some(())).unwrap();
        assert!(url.contains(".mp4"), "{url} via {label}");
    }
}
