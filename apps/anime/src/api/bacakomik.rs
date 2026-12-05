//! Bacakomik adapter: resized cover URLs, chapter names only in the slug, image URLs with raw spaces.

use super::*;

const P: &str = "/comic/bacakomik";

/// "solo-leveling-chapter-179-end" -> "Chapter 179 End".
fn chapter_name(slug: &str) -> String {
    let tail = slug.rsplit_once("-chapter-").map_or(slug, |(_, t)| t);
    let words: Vec<String> = tail
        .split('-')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
        })
        .collect();
    format!("Chapter {}", words.join(" "))
}

#[derive(Deserialize)]
struct Item {
    title: String,
    slug: String,
    #[serde(default)]
    cover: String,
    #[serde(rename = "type")]
    kind: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct List {
    komik_list: Vec<Item>,
}

pub(crate) fn home() -> Result<Vec<Comic>, String> {
    let l = get_json::<List>(&format!("{P}/populer"))?;
    // Covers come as `...jpg?resize=146,208`; the bare URL is the full-size poster.
    Ok(l.komik_list.into_iter().map(|i| Comic { title: i.title, image: i.cover.split('?').next().unwrap_or_default().to_owned(), chapter: i.kind, link: i.slug }).collect())
}

#[derive(Deserialize)]
struct Genre {
    title: String,
}

#[derive(Deserialize)]
struct Chap {
    #[serde(default)]
    title: String,
    slug: String,
    #[serde(default)]
    date: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Detail {
    title: String,
    #[serde(default)]
    other_title: String,
    #[serde(default)]
    synopsis: String,
    #[serde(default)]
    status: String,
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    author: String,
    #[serde(default)]
    genres: Vec<Genre>,
    #[serde(default)]
    chapters: Vec<Chap>,
}

#[derive(Deserialize)]
struct DetailEnvelope {
    detail: Detail,
}

pub(crate) fn comic(slug: &str) -> Result<ComicDetail, String> {
    let d = get_json::<DetailEnvelope>(&format!("{P}/detail/{slug}"))?.detail;
    Ok(ComicDetail {
        title: d.title,
        title_indonesian: d.other_title,
        synopsis_full: d.synopsis,
        metadata: ComicMeta { kind: d.kind, author: d.author, status: d.status, age_rating: String::new() },
        genres: d.genres.into_iter().map(|g| ComicGenre { name: g.title }).collect(),
        chapters: d
            .chapters
            .into_iter()
            .map(|c| ChapterRef { chapter: if c.title.trim().is_empty() { chapter_name(&c.slug) } else { c.title }, slug: c.slug, date: c.date })
            .collect(),
    })
}

#[derive(Deserialize, Default)]
struct Nav {
    prev: Option<String>,
    next: Option<String>,
}

#[derive(Deserialize)]
struct Page {
    #[serde(default)]
    title: String,
    #[serde(default)]
    navigation: Nav,
    #[serde(default)]
    images: Vec<String>,
}

pub(crate) fn chapter(slug: &str) -> Result<Chapter, String> {
    let p = get_json::<Page>(&format!("{P}/chapter/{slug}"))?;
    Ok(Chapter {
        chapter_title: p.title,
        navigation: ChapterNav { previous_chapter: p.navigation.prev, next_chapter: p.navigation.next },
        // Paths like ".../179 End/..." would be rejected by the HTTP client unencoded.
        images: p.images.into_iter().map(|u| u.replace(' ', "%20")).collect(),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_chapters_from_slugs() {
        assert_eq!(super::chapter_name("solo-leveling-chapter-179-end"), "Chapter 179 End");
        assert_eq!(super::chapter_name("solo-leveling-chapter-12"), "Chapter 12");
    }
}
