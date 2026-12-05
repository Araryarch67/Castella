//! SakuraNovel: Indonesian light-novel translations, read as text.

use super::*;

const P: &str = "/novel/sakuranovel";

#[derive(Deserialize, Clone)]
pub struct Novel {
    pub title: String,
    pub slug: String,
    #[serde(default)]
    pub poster: String,
    #[serde(default)]
    pub latest_chapter: String,
}

#[derive(Deserialize)]
struct Results {
    results: Vec<Novel>,
}

/// Latest updates, or search results for `query`.
pub fn fetch_novels(query: &str) -> Result<Vec<Novel>, String> {
    let path = if query.is_empty() { format!("{P}/home") } else { format!("{P}/search?q={}", query.replace(' ', "%20")) };
    Ok(get_json::<Envelope<Results>>(&path)?.data.results)
}

#[derive(Deserialize)]
pub struct NovelGenre {
    pub name: String,
}

#[derive(Deserialize)]
pub struct NovelChapter {
    pub title: String,
    pub slug: String,
    #[serde(default)]
    pub date: String,
}

#[derive(Deserialize)]
pub struct NovelDetail {
    #[serde(default)]
    pub rating: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub synopsis: String,
    #[serde(default)]
    pub genres: Vec<NovelGenre>,
    /// Newest first.
    #[serde(default)]
    pub chapters: Vec<NovelChapter>,
}

pub fn fetch_novel(slug: &str) -> Result<NovelDetail, String> {
    let mut d = get_json::<Envelope<NovelDetail>>(&format!("{P}/detail/{slug}"))?.data;
    for ch in &mut d.chapters {
        ch.title = chapter_name(&ch.title);
    }
    Ok(d)
}

#[derive(Deserialize, Default)]
struct Nav {
    prev_slug: Option<String>,
    next_slug: Option<String>,
}

#[derive(Deserialize)]
struct Read {
    #[serde(default)]
    title: String,
    #[serde(default)]
    content: String,
    #[serde(default)]
    navigation: Nav,
}

pub struct NovelText {
    pub title: String,
    pub paragraphs: Vec<String>,
    pub prev: Option<String>,
    pub next: Option<String>,
}

pub fn fetch_novel_chapter(slug: &str) -> Result<NovelText, String> {
    let r = get_json::<Envelope<Read>>(&format!("{P}/read/{slug}"))?.data;
    let nonempty = |s: Option<String>| s.filter(|s| !s.is_empty());
    Ok(NovelText { title: chapter_name(&r.title), paragraphs: paragraphs(&r.content), prev: nonempty(r.navigation.prev_slug), next: nonempty(r.navigation.next_slug) })
}

/// "Some Title Chapter 704 Bahasa Indonesia" -> "Chapter 704".
pub fn chapter_name(title: &str) -> String {
    let t = title.trim().trim_end_matches("Bahasa Indonesia").trim();
    t.rfind("Chapter ").map_or(t, |i| &t[i..]).to_owned()
}

/// The chapter HTML only uses `<p>` and `<br>`: one string per paragraph, `<br>` as a line
/// break, the site watermark paragraph dropped.
fn paragraphs(html: &str) -> Vec<String> {
    html.split("</p>")
        .map(|p| {
            let p = p.replace("<br>", "\n").replace("<br/>", "\n").replace("<br />", "\n");
            let mut out = String::new();
            let mut tag = false;
            for ch in p.chars() {
                match ch {
                    '<' => tag = true,
                    '>' => tag = false,
                    _ if !tag => out.push(ch),
                    _ => {}
                }
            }
            out.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
        })
        .filter(|p| !p.is_empty() && !p.contains("Sakuranovel.id"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_chapter_html_into_paragraphs() {
        let html = "<p>Satu<br>\ndua</p>\n<p> Tiga </p>\n<p></p>\n<p>\u{2014}\u{2014}\u{2013}Sakuranovel.id\u{2014}\u{2014}\u{2013}</p>";
        assert_eq!(paragraphs(html), ["Satu\ndua", "Tiga"]);
    }

    #[test]
    fn names_chapters() {
        assert_eq!(chapter_name("Lord of Mysteries Chapter 704 Bahasa Indonesia"), "Chapter 704");
        assert_eq!(chapter_name("Prolog"), "Prolog");
    }

    #[test]
    #[ignore]
    fn sakuranovel_end_to_end() {
        let list = fetch_novels("").unwrap();
        let n = &list[0];
        let d = fetch_novel(&n.slug).unwrap();
        let first = d.chapters.last().expect("chapters");
        let t = fetch_novel_chapter(&first.slug).unwrap();
        assert!(!t.paragraphs.is_empty(), "{}", n.slug);
        assert!(t.next.is_some());
        assert!(!fetch_novels("sword").unwrap().is_empty());
    }
}
