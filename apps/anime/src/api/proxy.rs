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
            for s in listener.incoming() {
                eprintln!("TMPPROXY accept {:?}", s.as_ref().map(|s| s.peer_addr().ok()));
                let Ok(s) = s else { continue };
                std::thread::spawn(move || eprintln!("TMPPROXY served {:?}", serve(s)));
            }
            eprintln!("TMPPROXY accept loop ended");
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
    // One route per URL, so resolving the next episode ahead does not replace the playing one.
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    url.hash(&mut h);
    forward(&format!("{:016x}.mp4", h.finish()), url, "https://www.blogger.com/").unwrap_or_else(|| url.to_owned())
}

/// A page that plays `url` (from [`playable`]) in a browser, for phones without a video player
/// app: one `<video>`, or for a DASH manifest its video with the audio track kept in step.
// shortcut: no subtitles here (browsers want WebVTT); convert the .ass if browser playback sticks.
#[cfg(any(target_os = "android", test))]
pub fn watch_page(url: &str) -> String {
    let body = match dash_tracks(url) {
        Some((v, a)) => format!(
            "<video id=v src='{v}' controls autoplay playsinline></video><audio id=a src='{a}'></audio><script>             const v=document.getElementById('v'),a=document.getElementById('a');             const sync=()=>{{if(Math.abs(a.currentTime-v.currentTime)>0.3)a.currentTime=v.currentTime}};             v.onplay=()=>{{sync();a.play()}};v.onpause=v.onwaiting=()=>a.pause();v.onplaying=()=>{{sync();a.play()}};             v.onseeked=sync;v.onvolumechange=()=>{{a.volume=v.volume;a.muted=v.muted}};setInterval(sync,1000);</script>"
        ),
        None => format!("<video src='{url}' controls autoplay playsinline></video>"),
    };
    let html = format!(
        "<!DOCTYPE html><meta name=viewport content='width=device-width'><style>body{{margin:0;background:#000}}video{{width:100vw;height:100vh}}</style>{body}"
    );
    route("watch.html", Route::Text("text/html; charset=utf-8", html)).unwrap_or_else(|| url.to_owned())
}

/// Relay `url` as `name`, sending `referer`.
pub(crate) fn forward(name: &str, url: &str, referer: &'static str) -> Option<String> {
    route(name, Route::Forward(url.to_owned(), referer))
}

/// Route name of one track of manifest `name`; `kind` is "video" or "audio".
pub(crate) fn track(name: &str, kind: &str) -> String {
    format!("{name}-{kind}.m4s")
}

/// Video and audio track URLs behind a manifest URL from `manifest`. ffmpeg seeks them one by
/// one in a second or two; through its DASH demuxer it reads up to the seek point.
pub fn dash_tracks(url: &str) -> Option<(String, String)> {
    let (port, name) = url.strip_prefix("http://127.0.0.1:")?.strip_suffix(".mpd")?.split_once('/')?;
    let at = |kind| format!("http://127.0.0.1:{port}/{}", track(name, kind));
    Some((at("video"), at("audio")))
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
    eprintln!("TMPPROXY req {}", line.trim());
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
    fn watch_page_pairs_dash_audio_with_the_video() {
        let get = |url: &str| ureq::get(url).call().unwrap().into_body().read_to_string().unwrap();
        let dash = get(&watch_page("http://127.0.0.1:5000/123-32.mpd"));
        assert!(dash.contains("src='http://127.0.0.1:5000/123-32-video.m4s'") && dash.contains("<audio id=a src='http://127.0.0.1:5000/123-32-audio.m4s'"));
        let mp4 = get(&watch_page("https://x.test/a.mp4"));
        assert!(mp4.contains("<video src='https://x.test/a.mp4'") && !mp4.contains("<audio"));
    }

    #[test]
    fn finds_tracks_behind_a_manifest() {
        let (v, a) = dash_tracks("http://127.0.0.1:5000/123-32.mpd").unwrap();
        assert_eq!((v.as_str(), a.as_str()), ("http://127.0.0.1:5000/123-32-video.m4s", "http://127.0.0.1:5000/123-32-audio.m4s"));
        assert!(dash_tracks("https://cdn.example/a.mpd").is_none());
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
