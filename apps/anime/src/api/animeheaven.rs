//! AnimeHeaven (animeheaven.me) adapter, ported from Anivexa-API's provider: the site is scraped
//! directly (HTML, not JSON), subtitles are English, and `gate.php` hands out direct MP4 files.
//! Episode ids are "{anime id}/{gate key}" so the episode page can find the next episode.

use super::*;

pub(crate) const SITE: &str = "https://animeheaven.me";

/// Body of `SITE/path`. `key` is the episode key `gate.php` reads from a cookie.
fn page(path: &str, key: Option<&str>) -> Result<String, String> {
    let mut req = agent().get(format!("{SITE}/{path}")).header("User-Agent", "Mozilla/5.0").header("Referer", format!("{SITE}/"));
    if let Some(k) = key {
        req = req.header("Cookie", format!("key={k}"));
    }
    req.call().and_then(|mut r| r.body_mut().read_to_string()).map_err(|e| friendly(path, e))
}

/// Text between the first `start` and the next `end` after it.
fn between<'a>(s: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let rest = &s[s.find(start)? + start.len()..];
    Some(&rest[..rest.find(end)?])
}

/// Value of attribute `name` in a tag, quoted with ' or ".
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let rest = &tag[tag.find(&format!(" {name}="))? + name.len() + 2..];
    let q = rest.chars().next().filter(|c| *c == '\'' || *c == '"')?;
    let rest = &rest[1..];
    Some(&rest[..rest.find(q)?])
}

fn decode(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find(';').filter(|e| *e <= 8);
        let ch = end.and_then(|e| match &rest[1..e] {
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "lt" => Some('<'),
            "gt" => Some('>'),
            n => n.strip_prefix('#').and_then(|d| d.parse().ok()).and_then(char::from_u32),
        });
        match (ch, end) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Visible text of an HTML fragment.
fn text(html: &str) -> String {
    let mut s = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => s.push(c),
            _ => {}
        }
    }
    decode(s.split_whitespace().collect::<Vec<_>>().join(" ").as_str())
}

/// Every poster card (`<a href='anime.php?ID'><img class='coverimg' ...>`) on a listing page.
fn cards(html: &str) -> Vec<Anime> {
    let mut out: Vec<Anime> = Vec::new();
    for part in html.split("anime.php?").skip(1) {
        let id = part.split(['\'', '"']).next().unwrap_or_default();
        let inner = part.split("</a>").next().unwrap_or_default();
        let Some(img) = between(inner, "<img", ">").filter(|i| i.contains("coverimg")) else { continue };
        let (Some(src), Some(alt)) = (attr(img, "src"), attr(img, "alt")) else { continue };
        if id.is_empty() || out.iter().any(|a| a.anime_id == id) {
            continue;
        }
        let episodes = between(inner, "chartepm", "</div>").and_then(|s| s.rsplit('>').next()?.trim().parse().ok());
        let poster = format!("{SITE}/{}", src.trim_start_matches('/'));
        out.push(Anime { title: decode(alt), poster, episodes, release_day: None, score: None, status: None, anime_id: id.to_owned() });
    }
    out
}

pub(crate) fn home() -> Result<(Vec<Anime>, Vec<Anime>), String> {
    Ok((cards(&page("", None)?), cards(&page("popular.php", None)?)))
}

/// `q` comes URL-encoded from `search_anime`. The site's search has a single page.
pub(crate) fn search(q: &str, page_no: u32) -> Result<Vec<Anime>, String> {
    if page_no > 1 {
        return Ok(Vec::new());
    }
    Ok(cards(&page(&format!("fastsearch.php?xhr=1&s={q}"), None)?))
}

/// Tag pages are not paginated.
pub(crate) fn genre(id: &str, page_no: u32) -> Result<Vec<Anime>, String> {
    if page_no > 1 {
        return Ok(Vec::new());
    }
    Ok(cards(&page(&format!("tags.php?tag={}", id.replace(' ', "%20")), None)?))
}

pub(crate) fn genres() -> Result<Vec<Genre>, String> {
    // shortcut: the site has no tag index page, so these are tags checked to have results; extend by hand.
    const TAGS: [&str; 18] = [
        "Action", "Adventure", "Comedy", "Drama", "Fantasy", "Historical", "Horror", "Isekai", "Martial Arts", "Mecha", "Military", "Music",
        "Mystery", "Psychological", "Romance", "Slice Of Life", "Sports", "Supernatural",
    ];
    Ok(TAGS.iter().map(|t| Genre { title: (*t).to_owned(), genre_id: (*t).to_owned() }).collect())
}

pub(crate) fn anime(id: &str) -> Result<AnimeDetail, String> {
    let h = page(&format!("anime.php?{id}"), None)?;
    let field = |class: &str| between(&h, &format!("class='{class}'>"), "</div>").map(text).unwrap_or_default();
    // "Episodes: 28 Year: 2023-2024 Score: 9.3/10"
    let info = between(&h, "class='infoyear c'>", "class='infobook").map(text).unwrap_or_default();
    let after = |label: &str| info.split_once(label).map(|(_, r)| r.split(':').next().unwrap_or(r).trim().to_owned());
    let year = after("Year:").map(|y| y.trim_end_matches("Score").trim().to_owned()).unwrap_or_default();
    let score = after("Score:").map(|s| s.trim_end_matches("/10").to_owned()).unwrap_or_default();
    let genre_list = h.split("class='boxitem").skip(1).filter_map(|s| between(s, ">", "<")).map(|t| Named { title: decode(t) }).collect();
    let episode_list = h
        .split("gatea(")
        .skip(1)
        .filter_map(|part| {
            let key = part.split('"').nth(1).filter(|k| k.chars().all(|c| c.is_ascii_alphanumeric()))?;
            let after = part.split_once("watch2")?.1;
            let eps = after.split_once('>')?.1.split('<').next()?.trim().parse().ok()?;
            let date = between(after, "watch1 bc c'>", "<").map(str::to_owned);
            Some(Episode { eps: Some(eps), date, episode_id: format!("{id}/{key}") })
        })
        .collect();
    Ok(AnimeDetail {
        title: field("infotitle c"),
        japanese: field("infotitlejp c"),
        score,
        studios: String::new(),
        aired: year,
        kind: String::new(),
        status: String::new(),
        synopsis: Synopsis { paragraphs: vec![field("infodes c")].into_iter().filter(|p| !p.is_empty()).collect() },
        genre_list,
        episode_list,
    })
}

pub(crate) fn episode(id: &str) -> Result<EpisodeDetail, String> {
    let (show, key) = id.split_once('/').ok_or("Episode ini tidak dikenali.")?;
    let h = page("gate.php", Some(key))?;
    let mut urls: Vec<String> = Vec::new();
    for src in h.split("<source").skip(1).filter_map(|s| attr(s, "src")) {
        let url = if src.starts_with("//") { format!("https:{src}") } else { src.to_owned() };
        if url.starts_with("http") && !urls.contains(&url) {
            urls.push(url);
        }
    }
    if urls.is_empty() {
        return Err("AnimeHeaven tidak memberi video untuk episode ini.".to_owned());
    }
    // Next episode is only a convenience: a failed lookup must not block playback.
    let list = anime(show).map(|d| d.episode_list).unwrap_or_default();
    let cur = list.iter().find(|e| e.episode_id == id).and_then(|e| e.eps);
    let next = cur.and_then(|c| list.iter().filter_map(|e| Some((e.eps.filter(|n| *n > c)?, e))).min_by(|a, b| a.0.total_cmp(&b.0)));
    let embeds = urls.into_iter().map(|u| (u.split('/').nth(2).unwrap_or("AnimeHeaven").to_owned(), u)).collect();
    Ok(embeds_episode(embeds, next.map(|(_, e)| e.episode_id.clone())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cards_and_entities() {
        let html = "<a class='ac' href='/anime.php?ak2gr'><div class='fastimg'><img class='coverimg' src='/image.php?z4mfi' alt='Frieren: Beyond Journey&#039;s End'></div></a>\
            <a href='anime.php?vm4bk'><img class='coverimg' src='image.php?x' alt='B &amp; C'><div class='chartepm bc2 c1'>10</div></a>\
            <a href='anime.php?vm4bk' class='c'>B</a><a href='anime.php?zz'><img class='bannerimg' src='image.php?y' alt='Banner'></a>";
        let c = cards(html);
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].title, "Frieren: Beyond Journey's End");
        assert_eq!(c[0].poster, "https://animeheaven.me/image.php?z4mfi");
        assert_eq!((c[1].title.as_str(), c[1].episodes), ("B & C", Some(10.0)));
    }

    /// Live: browse and resolve a playable stream. `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn animeheaven_end_to_end() {
        set_anime_source(AnimeSource::AnimeHeaven);
        let home = fetch_home().unwrap();
        assert!(!home.ongoing.is_empty() && !home.completed.is_empty());
        assert!(search_anime("frieren", 1).unwrap().iter().any(|a| a.anime_id == "ak2gr"));
        assert!(!genre_anime(&fetch_genres().unwrap()[0].genre_id, 1).unwrap().is_empty());
        let d = fetch_anime("ak2gr").unwrap();
        assert!(d.title.starts_with("Frieren") && !d.synopsis.paragraphs.is_empty() && !d.genre_list.is_empty() && !d.score.is_empty());
        let first = d.episode_list.last().unwrap();
        assert_eq!(first.eps, Some(1.0));
        let ep = fetch_episode(&first.episode_id).unwrap();
        assert!(ep.next_episode.is_some());
        let (url, _, label, _) = resolve_stream(&ep, None, None, |_| Some(())).unwrap();
        assert!(url.contains(".mp4"), "{url} via {label}");
    }
}
