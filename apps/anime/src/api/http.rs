//! HTTP plumbing: the shared agent, the cached JSON getter and background jobs.

use super::*;

pub const BASE: &str = "https://www.sankavollerei.web.id";

/// One agent for the whole app, so requests reuse pooled keep-alive connections instead of a
/// fresh TCP + TLS handshake each time.
pub fn agent() -> &'static ureq::Agent {
    static AGENT: LazyLock<ureq::Agent> = LazyLock::new(ureq::Agent::new_with_defaults);
    &AGENT
}

#[derive(Deserialize)]
pub(crate) struct Envelope<T> {
    pub(crate) data: T,
}

/// API responses are kept this long, so going back to a page (or reopening an episode) is instant.
pub(crate) const JSON_TTL: Duration = Duration::from_secs(10 * 60);

pub(crate) fn get_json<T: DeserializeOwned>(path: &str) -> Result<T, String> {
    type Cache = LazyLock<Mutex<HashMap<String, (Instant, Arc<str>)>>>;
    static CACHE: Cache = LazyLock::new(Mutex::default);
    let hit = CACHE.lock().ok().and_then(|c| c.get(path).filter(|(at, _)| at.elapsed() < JSON_TTL).map(|(_, b)| b.clone()));
    let body = match hit {
        Some(b) => b,
        None => {
            let fail = |e: ureq::Error| friendly(path, e);
            let b: Arc<str> = agent().get(format!("{BASE}{path}")).call().map_err(fail)?.body_mut().read_to_string().map_err(fail)?.into();
            if let Ok(mut c) = CACHE.lock() {
                c.insert(path.to_owned(), (Instant::now(), b.clone()));
            }
            b
        }
    };
    serde_json::from_str(&body).map_err(|e| {
        eprintln!("{path}: {e}");
        "Data dari sumber tidak bisa dibaca. Coba lagi nanti, atau ganti provider di Pengaturan.".to_owned()
    })
}

/// A message for people, not developers; the technical cause goes to stderr.
pub(crate) fn friendly(path: &str, e: ureq::Error) -> String {
    eprintln!("{path}: {e}");
    match e {
        ureq::Error::StatusCode(404) => "Konten ini tidak ditemukan di sumbernya.",
        ureq::Error::StatusCode(500..) => "Server sumber sedang bermasalah. Coba lagi sebentar lagi, atau ganti provider di Pengaturan.",
        ureq::Error::StatusCode(_) => "Sumber menolak permintaan ini. Coba lagi nanti.",
        ureq::Error::Timeout(_) => "Server terlalu lama merespons. Coba lagi.",
        _ => "Tidak bisa terhubung ke server. Periksa koneksi internet lalu coba lagi.",
    }
    .to_owned()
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
