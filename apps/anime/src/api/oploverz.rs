//! Oploverz adapter: an Indonesian-sub WordPress "AnimeStream" site scraped directly.
//! oploverz.am has the full catalog (One Piece from episode 1) and is browsed; anime ids are
//! series slugs (`/anime/{id}/`), episode ids are post slugs. Episode mirrors are base64
//! `<iframe>`s: Blogger ones become MP4s in `mp4_from_embed`.

use super::html::{attr, base64, between, decode, text};
use super::*;

pub(crate) const SITE: &str = "https://oploverz.am";
/// Sister site: new uploads on .am only have upbolt (no direct video for us), while .ch puts
/// them on Blogger, often under the same post slug.
const MIRROR: &str = "https://oploverz.ch";

fn fetch_from(base: &str, path: &str) -> Result<String, ureq::Error> {
    agent().get(format!("{base}/{path}")).header("User-Agent", "Mozilla/5.0").call()?.body_mut().read_to_string()
}

fn fetch(path: &str) -> Result<String, ureq::Error> {
    fetch_from(SITE, path)
}

fn page(path: &str) -> Result<String, String> {
    fetch(path).map_err(|e| friendly(path, e))
}

/// Series cards on a listing page; past the last page the site answers 404, which ends the list.
fn listing(path: &str) -> Result<Vec<Anime>, String> {
    match fetch(path) {
        Err(ureq::Error::StatusCode(404)) => Ok(Vec::new()),
        r => Ok(cards(&r.map_err(|e| friendly(path, e))?)),
    }
}

fn cards(html: &str) -> Vec<Anime> {
    html.split("class=\"bsx\"")
        .skip(1)
        .filter_map(|c| {
            let a = between(c, "<a", ">")?;
            let id = attr(a, "href")?.split("/anime/").nth(1)?.trim_end_matches('/');
            let img = between(c, "<img", ">")?;
            // "Ep 9", or "Completed" on finished series.
            let episodes = between(c, "class=\"epx\">", "<").and_then(|e| e.trim().trim_start_matches(|c: char| !c.is_ascii_digit()).parse().ok());
            Some(Anime {
                title: decode(attr(a, "title")?),
                poster: attr(img, "src")?.to_owned(),
                episodes,
                release_day: None,
                score: None,
                status: between(c, "class=\"status ", "\"").map(str::to_owned),
                anime_id: id.to_owned(),
            })
        })
        .collect()
}

pub(crate) fn home() -> Result<(Vec<Anime>, Vec<Anime>), String> {
    Ok((listing("anime/?status=ongoing&order=update")?, listing("anime/?status=completed&order=update")?))
}

/// `q` comes URL-encoded from `search_anime`.
pub(crate) fn search(q: &str, page_no: u32) -> Result<Vec<Anime>, String> {
    listing(&format!("page/{page_no}/?s={q}"))
}

pub(crate) fn genre(id: &str, page_no: u32) -> Result<Vec<Anime>, String> {
    listing(&format!("genres/{id}/page/{page_no}/"))
}

/// The genre filter on the series list: `<input name="genre[]" value="action"> <label ...>Action</label>`.
pub(crate) fn genres() -> Result<Vec<Genre>, String> {
    let h = page("anime/")?;
    Ok(h.split("name=\"genre[]\" value=\"")
        .skip(1)
        .filter_map(|s| {
            let id = s.split('"').next()?;
            let label = between(s, "<label", "</label>")?.split_once('>')?.1;
            Some(Genre { title: decode(label.trim()), genre_id: id.to_owned() })
        })
        .collect())
}

pub(crate) fn anime(id: &str) -> Result<AnimeDetail, String> {
    let h = page(&format!("anime/{id}/"))?;
    // "Status: Ongoing", "Studio: Production I.G", "Released: 2026", "Type: Anime", ...
    let spe: Vec<String> = between(&h, "<div class=\"spe\">", "</div>").map(|s| s.split("<span").map(text).collect()).unwrap_or_default();
    let info = |label: &str| spe.iter().find_map(|s| s.strip_prefix(label)?.strip_prefix(':')).map(|v| v.trim().to_owned()).unwrap_or_default();
    let genre_list = between(&h, "<div class=\"genxed\">", "</div>")
        .map(|g| g.split("</a>").map(text).filter(|t| !t.is_empty()).map(|title| Named { title }).collect())
        .unwrap_or_default();
    let paragraphs = between(&h, "itemprop=\"description\">", "</div>")
        .map(|d| d.split("</p>").map(text).filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();
    let episode_list = between(&h, "class=\"eplister\"", "</ul>")
        .map(|l| {
            l.split("<li")
                .skip(1)
                .filter_map(|li| {
                    let episode_id = slug(attr(li, "href")?);
                    // "9", "001 REMASTERED", "277-278": the first number.
                    let eps = between(li, "class=\"epl-num\">", "<").and_then(|n| number(&serde_json::Value::String(n.to_owned())));
                    let date = between(li, "class=\"epl-date\">", "<").map(|d| d.trim().to_owned());
                    Some(Episode { eps, date, episode_id })
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(AnimeDetail {
        title: between(&h, "class=\"entry-title\"", "</h1>").and_then(|t| t.split_once('>')).map(|t| text(t.1)).unwrap_or_default(),
        japanese: between(&h, "class=\"alter\">", "</span>").map(text).unwrap_or_default(),
        score: String::new(),
        studios: info("Studio"),
        aired: info("Released"),
        kind: info("Type"),
        status: info("Status"),
        synopsis: Synopsis { paragraphs },
        genre_list,
        episode_list,
    })
}

/// Post slug of an `https://oploverz.am/{slug}/` link.
fn slug(url: &str) -> String {
    url.trim_start_matches(SITE).trim_matches('/').to_owned()
}

/// (server name, embed URL) of every mirror on an episode page, adding new ones to `embeds`.
fn mirrors(h: &str, embeds: &mut Vec<(String, String)>) {
    let mut found: Vec<(String, String)> = Vec::new();
    for opt in h.split("<option value=\"").skip(1) {
        let name = between(opt, ">", "<").map(str::trim).unwrap_or_default();
        if let Some(src) = opt.split('"').next().and_then(base64).and_then(|f| attr(&f, "src").map(str::to_owned)) {
            found.push((name.to_owned(), src));
        }
    }
    // No mirror list: the default player is a plain iframe.
    if found.is_empty()
        && let Some(src) = between(h, "id=\"pembed\"", "</iframe>").and_then(|f| attr(f, "src"))
    {
        found.push(("Default".to_owned(), src.to_owned()));
    }
    for e in found {
        if !embeds.iter().any(|(_, u)| *u == e.1) {
            embeds.push(e);
        }
    }
}

pub(crate) fn episode(id: &str) -> Result<EpisodeDetail, String> {
    let h = page(&format!("{id}/"))?;
    let mut embeds = Vec::new();
    mirrors(&h, &mut embeds);
    // Missing on the sister site (404 or other error) just means no extra servers.
    if let Ok(m) = fetch_from(MIRROR, &format!("{id}/")) {
        mirrors(&m, &mut embeds);
    }
    let next = h.split("<a ").find(|a| a.split('>').next().is_some_and(|t| t.contains("rel=\"next\""))).and_then(|a| attr(a, "href")).map(slug);
    Ok(embeds_episode(embeds, next))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Live: browse and resolve a playable stream. `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn oploverz_end_to_end() {
        set_anime_source(AnimeSource::Oploverz);
        let home = fetch_home().unwrap();
        assert!(!home.ongoing.is_empty() && !home.completed.is_empty());
        assert!(search_anime("frieren", 1).unwrap().iter().any(|a| a.title.contains("Frieren")));
        assert!(search_anime("frieren", 2).unwrap().is_empty());
        let g = fetch_genres().unwrap();
        assert!(g.iter().any(|g| g.genre_id == "action" && g.title == "Action"));
        assert!(!genre_anime("action", 2).unwrap().is_empty());
        let d = fetch_anime("one-piece").unwrap();
        assert!(!d.title.is_empty() && !d.status.is_empty() && !d.genre_list.is_empty() && !d.synopsis.paragraphs.is_empty());
        assert!(d.episode_list.len() > 1100 && d.episode_list.iter().any(|e| e.eps == Some(1.0)));
        let old = d.episode_list.iter().find(|e| e.eps == Some(1000.0)).unwrap();
        let ep = fetch_episode(&old.episode_id).unwrap();
        assert!(ep.next_episode.is_some(), "{}", old.episode_id);
        let (url, _, label, _) = resolve_stream(&ep, None, None, |_| Some(())).unwrap();
        assert!(url.contains("googlevideo"), "{url} via {label}");
        // Newest: upbolt-only on .am, Blogger through the .ch mirror.
        let ep = fetch_episode(&d.episode_list[0].episode_id).unwrap();
        let (url, _, label, _) = resolve_stream(&ep, None, None, |_| Some(())).unwrap();
        assert!(url.contains("googlevideo"), "{url} via {label}");
    }
}
