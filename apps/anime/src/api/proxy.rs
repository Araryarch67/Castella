//! Loopback HTTP server for streams a player cannot open as given:
//! - googlevideo links from Blogger answer 403 without Blogger as the referer, which Android's
//!   external players cannot send; `playable` forwards them with it (and `Range`, for seeking).
//! - Bstation serves video and audio as separate DASH files, 403 without its own referer;
//!   `forward` relays each and `manifest` serves an `.mpd` that joins them, so ffmpeg and
//!   external players open one URL.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write, copy};
use std::net::{TcpListener, TcpStream};
use std::sync::{LazyLock, Mutex, OnceLock};

use super::agent;

#[derive(Clone)]
enum Route {
    /// Fetch this URL with this referer.
    Forward(String, &'static str),
    /// Answer with this body and content type.
    Text(&'static str, String),
}

static ROUTES: LazyLock<Mutex<HashMap<String, Route>>> = LazyLock::new(Mutex::default);

/// `http://127.0.0.1:{port}/{name}`, now answering with `route`.
fn route(name: &str, route: Route) -> Option<String> {
    static PORT: OnceLock<Option<u16>> = OnceLock::new();
    let port = (*PORT.get_or_init(|| {
        let listener = TcpListener::bind("127.0.0.1:0").ok()?;
        let port = listener.local_addr().ok()?.port();
        std::thread::spawn(move || {
            for s in listener.incoming().flatten() {
                std::thread::spawn(move || serve(s));
            }
        });
        Some(port)
    }))?;
    ROUTES.lock().ok()?.insert(name.to_owned(), route);
    Some(format!("http://127.0.0.1:{port}/{name}"))
}

/// A URL an external player can open: `url` itself, or the proxy when the host needs a referer.
// Only Android hands URLs to another app; desktop ffmpeg sends the referer itself.
#[cfg_attr(not(any(target_os = "android", test)), allow(dead_code))]
pub fn playable(url: &str) -> String {
    if !url.contains(".googlevideo.com/") {
        return url.to_owned();
    }
    forward("video.mp4", url, "https://www.blogger.com/").unwrap_or_else(|| url.to_owned())
}

/// Relay `url` as `name`, sending `referer`.
pub(crate) fn forward(name: &str, url: &str, referer: &'static str) -> Option<String> {
    route(name, Route::Forward(url.to_owned(), referer))
}

/// Serve a DASH manifest as `{name}.mpd`; one per episode, so prefetching the next one does not
/// replace the one playing.
pub(crate) fn manifest(name: &str, mpd: String) -> Option<String> {
    route(&format!("{name}.mpd"), Route::Text("application/dash+xml", mpd))
}

fn serve(mut s: TcpStream) -> std::io::Result<()> {
    let mut reader = BufReader::new(s.try_clone()?);
    let (mut line, mut range) = (String::new(), None);
    reader.read_line(&mut line)?;
    let head = line.starts_with("HEAD ");
    let name = line.split_whitespace().nth(1).unwrap_or_default().trim_start_matches('/').to_owned();
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':')
            && k.eq_ignore_ascii_case("range")
        {
            range = Some(v.trim().to_owned());
        }
    }
    let (url, referer) = match ROUTES.lock().ok().and_then(|r| r.get(&name).cloned()) {
        Some(Route::Forward(url, referer)) => (url, referer),
        Some(Route::Text(mime, body)) => {
            write!(s, "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len())?;
            return if head { Ok(()) } else { s.write_all(body.as_bytes()) };
        }
        None => return s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
    };
    let mut req = agent().get(&url).header("User-Agent", "Mozilla/5.0").header("Referer", referer);
    if let Some(r) = &range {
        req = req.header("Range", r);
    }
    let mut resp = match req.call() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("proxy: {e}");
            return s.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
    };
    let status = resp.status();
    let mut out = format!("HTTP/1.1 {} {}\r\n", status.as_u16(), status.canonical_reason().unwrap_or(""));
    for k in ["content-type", "content-length", "content-range", "accept-ranges"] {
        if let Some(v) = resp.headers().get(k).and_then(|v| v.to_str().ok()) {
            out += &format!("{k}: {v}\r\n");
        }
    }
    out += "Connection: close\r\n\r\n";
    s.write_all(out.as_bytes())?;
    if !head {
        copy(&mut resp.body_mut().as_reader(), &mut s)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn leaves_other_hosts_alone() {
        assert_eq!(playable("https://ci.animeheaven.me/video.mp4?a"), "https://ci.animeheaven.me/video.mp4?a");
    }

    #[test]
    fn serves_manifest_text() {
        let url = manifest("t1", "<MPD/>".to_owned()).unwrap();
        let body = ureq::get(&url).call().unwrap().body_mut().read_to_string().unwrap();
        assert_eq!(body, "<MPD/>");
        let missing = url.replace("t1.mpd", "nope.mpd");
        assert!(matches!(ureq::get(&missing).call(), Err(ureq::Error::StatusCode(404))));
    }

    /// Live: a Blogger stream through the proxy answers a range request. `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn proxies_blogger_range() {
        crate::api::set_anime_source(crate::api::AnimeSource::Oploverz);
        let d = crate::api::fetch_anime("one-piece").unwrap();
        let old = d.episode_list.iter().find(|e| e.eps == Some(1000.0)).unwrap();
        let ep = crate::api::fetch_episode(&old.episode_id).unwrap();
        let (url, ..) = crate::api::resolve_stream(&ep, None, None, |_| Some(())).unwrap();
        let local = playable(&url);
        assert!(local.starts_with("http://127.0.0.1:"), "{local}");
        let mut resp = ureq::get(&local).header("Range", "bytes=0-99").call().unwrap();
        assert_eq!(resp.status().as_u16(), 206);
        assert!(resp.headers().get("content-range").is_some());
        let mut body = Vec::new();
        resp.body_mut().as_reader().read_to_end(&mut body).unwrap();
        assert_eq!(body.len(), 100);
    }
}
