//! Manga types and endpoints. Calls go to the selected provider (`manga_source`); Komiku is
//! served from here, other providers map their JSON in their adapter module.

use super::*;

#[derive(Deserialize, Clone)]
pub struct Comic {
    pub title: String,
    pub image: String,
    pub chapter: Option<String>,
    #[serde(default)]
    pub link: String,
}

impl Comic {
    /// Komiku slug from the link, e.g. `https://komiku.org/manga/<slug>/`.
    pub fn slug(&self) -> Option<String> {
        self.link.trim_end_matches('/').rsplit('/').next().filter(|s| !s.is_empty() && !s.contains(':')).map(str::to_owned)
    }
}

#[derive(Deserialize, Clone, Default)]
pub struct ComicMeta {
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub age_rating: String,
}

#[derive(Deserialize, Clone)]
pub struct ComicGenre {
    pub name: String,
}

#[derive(Deserialize, Clone)]
pub struct ChapterRef {
    pub chapter: String,
    pub slug: String,
    #[serde(default)]
    pub date: String,
}

#[derive(Deserialize)]
pub struct ComicDetail {
    pub title: String,
    #[serde(default)]
    pub title_indonesian: String,
    #[serde(default)]
    pub synopsis_full: String,
    #[serde(default)]
    pub metadata: ComicMeta,
    #[serde(default)]
    pub genres: Vec<ComicGenre>,
    /// Newest first.
    #[serde(default)]
    pub chapters: Vec<ChapterRef>,
}

pub fn fetch_comic(slug: &str) -> Result<ComicDetail, String> {
    match manga_source() {
        MangaSource::Komiku => get_json(&format!("/comic/comic/{slug}")),
        MangaSource::Komikindo => komikindo::comic(slug),
        MangaSource::Bacakomik => bacakomik::comic(slug),
    }
}

/// Manga whose title matches `query`, as Komiku lists them (one page).
// shortcut: only Komiku has a search endpoint here; add the scrapers' search if other sources need it.
pub fn search_manga(query: &str) -> Result<Vec<Comic>, String> {
    #[derive(Deserialize)]
    struct Hit {
        title: String,
        slug: String,
        #[serde(default)]
        thumbnail: String,
        #[serde(rename = "type", default)]
        kind: Option<String>,
    }
    if manga_source() != MangaSource::Komiku {
        return Err("Pencarian manga baru tersedia untuk provider Komiku. Ganti di Pengaturan > Provider.".to_owned());
    }
    let hits = get_json::<Envelope<Vec<Hit>>>(&format!("/comic/search?q={}", encode_query(query)))?.data;
    Ok(hits.into_iter().map(|h| Comic { title: h.title, image: h.thumbnail, chapter: h.kind, link: h.slug }).collect())
}

/// The manga row on the home page.
pub(crate) fn manga_home() -> Result<Vec<Comic>, String> {
    match manga_source() {
        MangaSource::Komiku => Ok(get_json::<Comics>("/comic/populer")?.comics.into_iter().map(|c| Comic { image: full_size_komiku(&c.image), ..c }).collect()),
        MangaSource::Komikindo => komikindo::home(),
        MangaSource::Bacakomik => bacakomik::home(),
    }
}

#[derive(Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct ChapterNav {
    pub previous_chapter: Option<String>,
    pub next_chapter: Option<String>,
}

#[derive(Deserialize, Clone)]
pub struct Chapter {
    #[serde(default)]
    pub chapter_title: String,
    #[serde(default)]
    pub navigation: ChapterNav,
    #[serde(default)]
    pub images: Vec<String>,
}

pub fn fetch_chapter(slug: &str) -> Result<Chapter, String> {
    match manga_source() {
        MangaSource::Komikindo => return komikindo::chapter(slug),
        MangaSource::Bacakomik => return bacakomik::chapter(slug),
        MangaSource::Komiku => {}
    }
    let mut c: Chapter = get_json(&format!("/comic/chapter/{slug}"))?;
    // Komiku prepends its own banner to every chapter.
    c.images.retain(|u| !u.contains("/asset/img/"));
    Ok(c)
}

/// Komiku thumbnails carry `?resize=450,235`, a landscape crop; the bare URL is the full poster.
pub(crate) fn full_size_komiku(url: &str) -> String {
    match url.split_once('?') {
        Some((base, _)) if url.contains("komiku.org") => base.to_owned(),
        _ => url.to_owned(),
    }
}

#[cfg(test)]
mod live {
    use super::*;

    /// Home row, a detail, a chapter and one page image per manga provider. `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn manga_providers_end_to_end() {
        for src in [MangaSource::Komikindo, MangaSource::Bacakomik] {
            set_manga_source(src);
            let home = manga_home().unwrap_or_else(|e| panic!("{src:?} home: {e}"));
            let slug = home[0].slug().unwrap();
            let d = fetch_comic(&slug).unwrap_or_else(|e| panic!("{src:?} detail {slug}: {e}"));
            let ch = &d.chapters[d.chapters.len() / 2];
            let c = fetch_chapter(&ch.slug).unwrap_or_else(|e| panic!("{src:?} chapter {}: {e}", ch.slug));
            assert!(!c.images.is_empty(), "{src:?} no images");
            assert!(fetch_bytes(&c.images[c.images.len() / 2]).is_some(), "{src:?} image did not load");
        }
    }
}
