//! Komikindo adapter: titles padded with "Komik" and newlines, chapter images as objects.

use super::*;

const P: &str = "/comic/komikindo";

/// "Komik\n      Student Jo-Eun" -> "Student Jo-Eun".
fn clean(t: &str) -> String {
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    t.strip_prefix("Komik ").unwrap_or(&t).to_owned()
}

#[derive(Deserialize)]
struct Ref {
    title: String,
}

#[derive(Deserialize)]
struct Item {
    title: String,
    slug: String,
    #[serde(default)]
    image: String,
    #[serde(default)]
    chapters: Vec<Ref>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Latest {
    komik_list: Vec<Item>,
}

pub(crate) fn home() -> Result<Vec<Comic>, String> {
    let l = get_json::<Latest>(&format!("{P}/latest/1"))?;
    Ok(l.komik_list.into_iter().map(|i| Comic { title: i.title, image: i.image, chapter: i.chapters.into_iter().next().map(|c| c.title), link: i.slug }).collect())
}

#[derive(Deserialize, Default)]
struct Info {
    status: Option<String>,
    author: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    #[serde(rename = "alternativeTitle")]
    alternative: Option<String>,
}

#[derive(Deserialize)]
struct Genre {
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Chap {
    title: String,
    slug: String,
    #[serde(default)]
    release_time: String,
}

#[derive(Deserialize)]
struct Detail {
    title: String,
    #[serde(default)]
    detail: Info,
    #[serde(default)]
    genres: Vec<Genre>,
    #[serde(default)]
    description: String,
    #[serde(default)]
    chapters: Vec<Chap>,
}

#[derive(Deserialize)]
struct Data<T> {
    data: T,
}

pub(crate) fn comic(slug: &str) -> Result<ComicDetail, String> {
    let d = get_json::<Data<Detail>>(&format!("{P}/detail/{slug}"))?.data;
    Ok(ComicDetail {
        title: clean(&d.title),
        title_indonesian: d.detail.alternative.unwrap_or_default(),
        synopsis_full: d.description,
        metadata: ComicMeta {
            kind: d.detail.kind.unwrap_or_default(),
            author: d.detail.author.unwrap_or_default(),
            status: d.detail.status.unwrap_or_default(),
            age_rating: String::new(),
        },
        genres: d.genres.into_iter().map(|g| ComicGenre { name: g.name }).collect(),
        chapters: d.chapters.into_iter().map(|c| ChapterRef { chapter: clean(&c.title), slug: c.slug, date: c.release_time }).collect(),
    })
}

#[derive(Deserialize)]
struct Image {
    url: String,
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
    images: Vec<Image>,
}

pub(crate) fn chapter(slug: &str) -> Result<Chapter, String> {
    let p = get_json::<Data<Page>>(&format!("{P}/chapter/{slug}"))?.data;
    Ok(Chapter {
        chapter_title: clean(&p.title),
        navigation: ChapterNav { previous_chapter: p.navigation.prev, next_chapter: p.navigation.next },
        images: p.images.into_iter().map(|i| i.url).collect(),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn cleans_padded_titles() {
        assert_eq!(super::clean("Komik\n              Student Jo-Eun"), "Student Jo-Eun");
        assert_eq!(super::clean("Chapter\n   56"), "Chapter 56");
    }
}
