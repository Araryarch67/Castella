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
