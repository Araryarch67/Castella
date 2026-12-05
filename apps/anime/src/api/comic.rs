//! Komiku (`/comic/*`) types and endpoints.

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
    get_json(&format!("/comic/comic/{slug}"))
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
