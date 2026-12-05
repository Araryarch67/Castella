//! Sanka Vollerei API client (see bruno/ for every endpoint) and a background image loader.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, LazyLock, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, ColorImage, Context, TextureHandle, TextureOptions, load::SizedTexture};
use serde::{Deserialize, de::DeserializeOwned};

pub const BASE: &str = "https://www.sankavollerei.web.id";

/// One agent for the whole app, so requests reuse pooled keep-alive connections instead of a
/// fresh TCP + TLS handshake each time.
pub fn agent() -> &'static ureq::Agent {
    static AGENT: LazyLock<ureq::Agent> = LazyLock::new(ureq::Agent::new_with_defaults);
    &AGENT
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Anime {
    pub title: String,
    pub poster: String,
    pub episodes: Option<u32>,
    pub release_day: Option<String>,
    pub score: Option<String>,
    pub status: Option<String>,
    pub anime_id: String,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Genre {
    pub title: String,
    pub genre_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Genres {
    genre_list: Vec<Genre>,
}

/// Anime whose title matches `query` (Otakudesu search).
pub fn search_anime(query: &str) -> Result<Vec<Anime>, String> {
    let q: String = query
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_string()
            } else if c == ' ' {
                "%20".to_owned()
            } else {
                String::new()
            }
        })
        .collect();
    Ok(get_json::<Envelope<AnimeList>>(&format!("/anime/search/{q}"))?.data.anime_list)
}

/// First page of anime in a genre (`genre_id` from [`fetch_genres`], e.g. "action").
pub fn genre_anime(genre_id: &str) -> Result<Vec<Anime>, String> {
    Ok(get_json::<Envelope<AnimeList>>(&format!("/anime/genre/{genre_id}?page=1"))?.data.anime_list)
}

pub fn fetch_genres() -> Result<Vec<Genre>, String> {
    Ok(get_json::<Envelope<Genres>>("/anime/genre")?.data.genre_list)
}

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

pub struct Home {
    pub ongoing: Vec<Anime>,
    pub completed: Vec<Anime>,
    pub manga: Vec<Comic>,
}

#[derive(Deserialize)]
struct Envelope<T> {
    data: T,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnimeList {
    anime_list: Vec<Anime>,
}

#[derive(Deserialize)]
struct AnimeHome {
    ongoing: AnimeList,
    completed: AnimeList,
}

#[derive(Deserialize)]
struct Comics {
    comics: Vec<Comic>,
}

/// API responses are kept this long, so going back to a page (or reopening an episode) is instant.
const JSON_TTL: Duration = Duration::from_secs(10 * 60);

fn get_json<T: DeserializeOwned>(path: &str) -> Result<T, String> {
    type Cache = LazyLock<Mutex<HashMap<String, (Instant, Arc<str>)>>>;
    static CACHE: Cache = LazyLock::new(Mutex::default);
    let hit = CACHE.lock().ok().and_then(|c| c.get(path).filter(|(at, _)| at.elapsed() < JSON_TTL).map(|(_, b)| b.clone()));
    let body = match hit {
        Some(b) => b,
        None => {
            let b: Arc<str> =
                agent().get(format!("{BASE}{path}")).call().map_err(|e| format!("{path}: {e}"))?.body_mut().read_to_string().map_err(|e| format!("{path}: {e}"))?.into();
            if let Ok(mut c) = CACHE.lock() {
                c.insert(path.to_owned(), (Instant::now(), b.clone()));
            }
            b
        }
    };
    serde_json::from_str(&body).map_err(|e| format!("{path}: {e}"))
}

pub fn fetch_home() -> Result<Home, String> {
    let anime: Envelope<AnimeHome> = get_json("/anime/home")?;
    let manga: Comics = get_json("/comic/populer")?;
    Ok(Home {
        ongoing: anime.data.ongoing.anime_list,
        completed: anime.data.completed.anime_list,
        manga: manga.comics.into_iter().map(|c| Comic { image: full_size_komiku(&c.image), ..c }).collect(),
    })
}

#[derive(Deserialize, Clone)]
pub struct Named {
    pub title: String,
}

#[derive(Deserialize, Clone)]
pub struct Episode {
    pub eps: Option<u32>,
    pub date: Option<String>,
    #[serde(rename = "episodeId")]
    pub episode_id: String,
}

#[derive(Deserialize, Default)]
pub struct Synopsis {
    pub paragraphs: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnimeDetail {
    pub title: String,
    #[serde(default)]
    pub japanese: String,
    #[serde(default)]
    pub score: String,
    #[serde(default)]
    pub studios: String,
    #[serde(default)]
    pub aired: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub synopsis: Synopsis,
    #[serde(default)]
    pub genre_list: Vec<Named>,
    #[serde(default)]
    pub episode_list: Vec<Episode>,
}

pub fn fetch_anime(id: &str) -> Result<AnimeDetail, String> {
    Ok(get_json::<Envelope<AnimeDetail>>(&format!("/anime/anime/{id}"))?.data)
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    pub server_id: String,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Quality {
    pub title: String,
    pub server_list: Vec<Server>,
}

#[derive(Deserialize, Clone, Default)]
pub struct Servers {
    #[serde(default)]
    pub qualities: Vec<Quality>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EpisodeRef {
    pub episode_id: String,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EpisodeDetail {
    pub default_streaming_url: Option<String>,
    #[serde(default)]
    pub server: Servers,
    pub next_episode: Option<EpisodeRef>,
}

pub fn fetch_episode(id: &str) -> Result<EpisodeDetail, String> {
    Ok(get_json::<Envelope<EpisodeDetail>>(&format!("/anime/episode/{id}"))?.data)
}

#[derive(Deserialize)]
struct EmbedUrl {
    url: String,
}

/// First absolute `.mp4` URL in an embed page (odcdn / archive.org embeds link the file directly).
fn find_mp4(html: &str) -> Option<String> {
    html.match_indices(".mp4").find_map(|(i, _)| {
        let start = html[..i].rfind(['"', '\'', ' ', '(', '='])? + 1;
        let end = i + html[i..].find(['"', '\'', ' ', ')', '<']).unwrap_or(html.len() - i);
        let url = &html[start..end];
        url.starts_with("http").then(|| url.to_owned())
    })
}

fn mp4_from_embed(embed: &str) -> Option<String> {
    let html = agent().get(embed).header("User-Agent", "Mozilla/5.0").call().ok()?.body_mut().read_to_string().ok()?;
    find_mp4(&html)
}

/// A playable direct video URL for `ep`. `quality` limits the search to one entry of
/// `ep.server.qualities`; `None` tries the default embed, then every quality from best to worst.
/// Each MP4 found is passed to `accept` (e.g. a probe); the first it accepts wins, so one dead
/// CDN link falls through to the next server. Returns the URL, its embed page and `accept`'s value.
pub fn resolve_stream<T>(ep: &EpisodeDetail, quality: Option<usize>, mut accept: impl FnMut(&str) -> Option<T>) -> Result<(String, String, T), String> {
    let mut last_embed = ep.default_streaming_url.clone().unwrap_or_default();
    let mut found_any = false;
    let mut try_embed = |embed: &str, found_any: &mut bool| -> Option<(String, T)> {
        let url = mp4_from_embed(embed)?;
        *found_any = true;
        accept(&url).map(|v| (url, v))
    };
    if quality.is_none()
        && let Some((url, v)) = ep.default_streaming_url.clone().and_then(|e| try_embed(&e, &mut found_any))
    {
        return Ok((url, last_embed, v));
    }
    let qualities: Vec<&Quality> = match quality {
        Some(i) => ep.server.qualities.get(i).into_iter().collect(),
        None => ep.server.qualities.iter().rev().collect(),
    };
    for q in qualities {
        for s in &q.server_list {
            let Ok(embed) = get_json::<Envelope<EmbedUrl>>(&format!("/anime/server/{}", s.server_id)) else {
                continue;
            };
            last_embed = embed.data.url;
            if let Some((url, v)) = try_embed(&last_embed, &mut found_any) {
                return Ok((url, last_embed, v));
            }
        }
    }
    let why = if found_any { "Server video tidak merespons. Coba lagi atau pilih kualitas lain." } else { "Tidak ada server dengan video langsung untuk episode ini." };
    Err(format!(
        "{why}
{last_embed}"
    ))
}

/// Komiku thumbnails carry `?resize=450,235`, a landscape crop; the bare URL is the full poster.
fn full_size_komiku(url: &str) -> String {
    match url.split_once('?') {
        Some((base, _)) if url.contains("komiku.org") => base.to_owned(),
        _ => url.to_owned(),
    }
}

/// Result of a background job, filled in by the worker thread.
pub type Slot<T> = Arc<Mutex<Option<Result<T, String>>>>;

/// Run `job` on a thread and repaint when it finishes.
pub fn spawn<T: Send + 'static>(ctx: &Context, job: impl FnOnce() -> Result<T, String> + Send + 'static) -> Slot<T> {
    let slot: Slot<T> = Arc::default();
    let (out, ctx) = (slot.clone(), ctx.clone());
    std::thread::spawn(move || {
        let result = job();
        if let Ok(mut s) = out.lock() {
            *s = Some(result);
        }
        ctx.request_repaint();
    });
    slot
}

/// Downloads and decodes images off the UI thread and uploads each as a texture.
#[derive(Default)]
pub struct Images {
    decoded: Arc<Mutex<HashMap<String, Option<ColorImage>>>>,
    textures: HashMap<String, TextureHandle>,
    requested: HashSet<String>,
}

impl Images {
    /// The image at `url` once loaded, as a 600px thumbnail; `None` while loading or if it
    /// failed (callers draw a placeholder).
    pub fn get(&mut self, ctx: &Context, url: &str) -> Option<SizedTexture> {
        self.load(ctx, url, url, (600, 600))
    }

    /// A manga page at reading resolution (up to 1000px wide; 8192px is the GPU texture limit).
    pub fn get_page(&mut self, ctx: &Context, url: &str) -> Option<SizedTexture> {
        self.load(ctx, &format!("page:{url}"), url, (1000, 8192))
    }

    /// Free the textures of manga pages (e.g. when leaving a chapter).
    pub fn forget_pages(&mut self, urls: &[String]) {
        for u in urls {
            let key = format!("page:{u}");
            self.textures.remove(&key);
            self.requested.remove(&key);
        }
    }

    fn load(&mut self, ctx: &Context, key: &str, url: &str, bounds: (u32, u32)) -> Option<SizedTexture> {
        if !self.textures.contains_key(key) {
            if self.requested.insert(key.to_owned()) {
                let (decoded, ctx, key, url) = (self.decoded.clone(), ctx.clone(), key.to_owned(), url.to_owned());
                pool(Box::new(move || {
                    let img = download(&url, bounds);
                    if let Ok(mut d) = decoded.lock() {
                        d.insert(key, img);
                    }
                    ctx.request_repaint();
                }));
            }
            let img = self.decoded.lock().ok()?.remove(key).flatten()?;
            self.textures.insert(key.to_owned(), ctx.load_texture(key, img, TextureOptions::LINEAR));
        }
        self.textures.get(key).map(SizedTexture::from_handle)
    }
}

/// Fetch a chapter's listing and its first pages into the caches ahead of time (the next chapter
/// while the current one is being read), so turning the chapter shows pages right away.
pub fn warm_chapter(slug: String) {
    std::thread::spawn(move || {
        if let Ok(ch) = fetch_chapter(&slug) {
            for url in ch.images.into_iter().take(4) {
                pool(Box::new(move || {
                    let _ = fetch_bytes(&url);
                }));
            }
        }
    });
}

type Job = Box<dyn FnOnce() + Send>;

/// Image jobs run on a few workers, newest request first: the pages just scrolled into view load
/// before ones queued earlier, and a 60-page chapter no longer starts 60 threads at once.
fn pool(job: Job) {
    const WORKERS: usize = 6;
    static QUEUE: LazyLock<Arc<(Mutex<Vec<Job>>, Condvar)>> = LazyLock::new(|| {
        let q: Arc<(Mutex<Vec<Job>>, Condvar)> = Arc::default();
        for _ in 0..WORKERS {
            let q = q.clone();
            std::thread::spawn(move || {
                loop {
                    let job = {
                        let mut jobs = q.0.lock().unwrap();
                        loop {
                            match jobs.pop() {
                                Some(j) => break j,
                                None => jobs = q.1.wait(jobs).unwrap(),
                            }
                        }
                    };
                    job();
                }
            });
        }
        q
    });
    QUEUE.0.lock().unwrap().push(job);
    QUEUE.1.notify_one();
}

/// Raw image bytes are cached on disk, so posters and manga pages seen before load without the network.
// shortcut: the cache is never pruned (OS temp cleanup only); add an LRU size cap if it grows too big.
fn cache_path(url: &str) -> std::path::PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut h);
    std::env::temp_dir().join("castella-anime").join("img").join(format!("{:016x}", h.finish()))
}

fn fetch_bytes(url: &str) -> Option<Vec<u8>> {
    let path = cache_path(url);
    if let Ok(b) = std::fs::read(&path) {
        return Some(b);
    }
    // One retry: a dropped connection should not leave a permanent placeholder.
    let bytes = (0..2).find_map(|_| agent().get(url).call().ok()?.body_mut().with_config().limit(32 << 20).read_to_vec().ok())?;
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
        // Write then rename, so a crash never leaves a truncated file that later reads as cached.
        let tmp = path.with_extension("part");
        if std::fs::write(&tmp, &bytes).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
    Some(bytes)
}

fn download(url: &str, (w, h): (u32, u32)) -> Option<ColorImage> {
    let bytes = fetch_bytes(url)?;
    // Decode by content, not extension: komiku serves JPEG behind .png URLs.
    let Ok(img) = image::load_from_memory(&bytes) else {
        let _ = std::fs::remove_file(cache_path(url));
        return None;
    };
    let img = if img.width() > w || img.height() > h { img.thumbnail(w, h) } else { img }.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_anime_home_and_comics() {
        let home: Envelope<AnimeHome> = serde_json::from_str(
            r#"{"ok":true,"data":{
            "ongoing":{"animeList":[{"title":"A","poster":"p","episodes":9,"releaseDay":"Sabtu","animeId":"a"}]},
            "completed":{"animeList":[{"title":"B","poster":"q","episodes":12,"score":"8.1","animeId":"b"}]}}}"#,
        )
        .unwrap();
        assert_eq!(home.data.ongoing.anime_list[0].release_day.as_deref(), Some("Sabtu"));
        assert_eq!(home.data.completed.anime_list[0].score.as_deref(), Some("8.1"));
        let comics: Comics = serde_json::from_str(r#"{"comics":[{"title":"C","link":"l","image":"i","chapter":"Chapter 1"}]}"#).unwrap();
        assert_eq!(comics.comics[0].chapter.as_deref(), Some("Chapter 1"));
    }

    #[test]
    fn parses_anime_detail() {
        let d: Envelope<AnimeDetail> = serde_json::from_str(
            r#"{"data":{"title":"R","poster":"p","japanese":"J","score":"","type":"TV",
            "episodes":null,"synopsis":{"paragraphs":["a","b"],"connections":[]},"genreList":[{"title":"Action","genreId":"action"}],
            "episodeList":[{"title":"R Episode 9","eps":9,"date":"28 November,2026","episodeId":"e9"}]}}"#,
        )
        .unwrap();
        assert_eq!(d.data.kind, "TV");
        assert_eq!(d.data.genre_list[0].title, "Action");
        assert_eq!(d.data.episode_list[0].eps, Some(9));
    }

    #[test]
    fn finds_direct_mp4_in_embed() {
        let html = r#"<script>var a = "/x.mp4"; jwplayer().setup({file:"https://cdn.odcloud.net/anime/RMSK--09_720p.mp4",type:"mp4"})</script>"#;
        assert_eq!(find_mp4(html).as_deref(), Some("https://cdn.odcloud.net/anime/RMSK--09_720p.mp4"));
        assert_eq!(find_mp4("<video src='https://a.org/v.mp4?t=1'></video>").as_deref(), Some("https://a.org/v.mp4?t=1"));
        assert_eq!(find_mp4("no video here"), None);
    }

    #[test]
    fn comic_slug_from_link() {
        let c = Comic { title: String::new(), image: String::new(), chapter: None, link: "https://komiku.org/manga/the-legendary-hero/".into() };
        assert_eq!(c.slug().as_deref(), Some("the-legendary-hero"));
        let none = Comic { link: String::new(), ..c };
        assert_eq!(none.slug(), None);
    }

    #[test]
    fn strips_komiku_resize_only() {
        assert_eq!(full_size_komiku("https://thumbnail.komiku.org/a.png?resize=450,235&quality=60"), "https://thumbnail.komiku.org/a.png");
        assert_eq!(full_size_komiku("https://otakudesu.blog/x.jpg?v=2"), "https://otakudesu.blog/x.jpg?v=2");
    }
}
