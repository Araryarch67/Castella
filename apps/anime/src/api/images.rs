//! Background image loading: worker pool, disk cache and textures.

use super::*;

/// Downloads and decodes images off the UI thread and uploads each as a texture.
#[derive(Default)]
pub struct Images {
    pub(crate) decoded: Arc<Mutex<HashMap<String, Option<ColorImage>>>>,
    pub(crate) textures: HashMap<String, TextureHandle>,
    pub(crate) requested: HashSet<String>,
    /// (frame number, textures uploaded in it), to spread uploads over frames.
    uploads: (u64, u32),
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
            // A screenful of posters landing at once would upload ~1.4 MB each in one frame and
            // stutter (100+ ms on phones); take two per frame and the rest on the next ones.
            let frame = ctx.cumulative_frame_nr();
            if self.uploads.0 != frame {
                self.uploads = (frame, 0);
            }
            if self.uploads.1 >= 2 {
                ctx.request_repaint();
                return None;
            }
            let img = self.decoded.lock().ok()?.remove(key).flatten()?;
            self.uploads.1 += 1;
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

pub(crate) type Job = Box<dyn FnOnce() + Send>;

/// Image jobs run on a few workers, newest request first: the pages just scrolled into view load
/// before ones queued earlier, and a 60-page chapter no longer starts 60 threads at once.
pub(crate) fn pool(job: Job) {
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
pub(crate) fn cache_path(url: &str) -> std::path::PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut h);
    std::env::temp_dir().join("castella-anime").join("img").join(format!("{:016x}", h.finish()))
}

pub(crate) fn fetch_bytes(url: &str) -> Option<Vec<u8>> {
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

pub(crate) fn download(url: &str, (w, h): (u32, u32)) -> Option<ColorImage> {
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
