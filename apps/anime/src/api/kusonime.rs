//! Kusonime: batch downloads only (whole seasons as archives), no streaming. Feeds the Batch page.

use super::*;

const P: &str = "/anime/kusonime";

#[derive(Deserialize, Clone)]
pub struct Batch {
    pub title: String,
    pub slug: String,
    #[serde(default)]
    pub poster: String,
    #[serde(default)]
    pub genres: Vec<BatchGenre>,
}

#[derive(Deserialize, Clone)]
pub struct BatchGenre {
    pub name: String,
}

#[derive(Deserialize)]
struct List {
    #[serde(default)]
    anime_list: Vec<Batch>,
}

/// Newest batches, or those matching `query` when it is not empty.
pub fn fetch_batches(query: &str) -> Result<Vec<Batch>, String> {
    let q = query.trim();
    let path = if q.is_empty() { format!("{P}/latest") } else { format!("{P}/search/{}", q.replace(' ', "%20")) };
    Ok(get_json::<List>(&path)?.anime_list)
}

#[derive(Deserialize, Default)]
pub struct BatchInfo {
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub total_episode: Option<String>,
    pub score: Option<String>,
    pub released: Option<String>,
}

#[derive(Deserialize, Clone)]
pub struct DownloadLink {
    pub host: String,
    pub url: String,
}

#[derive(Deserialize)]
pub struct DownloadGroup {
    /// Kusonime calls this "resolution" but it holds the group heading ("Download X 01-10 Batch ...").
    #[serde(rename = "resolution")]
    pub title: String,
    #[serde(default)]
    pub links: Vec<DownloadLink>,
}

impl DownloadGroup {
    /// The links come as repeated runs of the same hosts, one run per file size; split at the
    /// first repeated host.
    pub fn sets(&self) -> Vec<&[DownloadLink]> {
        let mut out = Vec::new();
        let mut start = 0;
        for i in 0..self.links.len() {
            if self.links[start..i].iter().any(|l| l.host == self.links[i].host) {
                out.push(&self.links[start..i]);
                start = i;
            }
        }
        if start < self.links.len() {
            out.push(&self.links[start..]);
        }
        out
    }
}

#[derive(Deserialize)]
pub struct BatchDetail {
    #[serde(default)]
    pub info: BatchInfo,
    #[serde(default)]
    pub synopsis: String,
    #[serde(default)]
    pub download_links: Vec<DownloadGroup>,
}

#[derive(Deserialize)]
struct DetailEnvelope {
    detail: BatchDetail,
}

pub fn fetch_batch(slug: &str) -> Result<BatchDetail, String> {
    Ok(get_json::<DetailEnvelope>(&format!("{P}/detail/{slug}"))?.detail)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(host: &str) -> DownloadLink {
        DownloadLink { host: host.into(), url: String::new() }
    }

    #[test]
    fn splits_links_into_sets() {
        let g = DownloadGroup { title: String::new(), links: ["A", "B", "C", "A", "B", "C", "A"].map(link).to_vec() };
        let sizes: Vec<usize> = g.sets().iter().map(|s| s.len()).collect();
        assert_eq!(sizes, [3, 3, 1]);
    }

    /// Live: latest, search and a detail with links. `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn kusonime_end_to_end() {
        assert!(!fetch_batches("").unwrap().is_empty());
        let found = fetch_batches("one piece").unwrap();
        let d = fetch_batch(&found[0].slug).unwrap();
        assert!(d.download_links.iter().any(|g| !g.links.is_empty()));
    }
}
