//! Loopback HTTP proxy for players that cannot send headers: Android hands streams to an
//! external app, and googlevideo links from Blogger answer 403 without Blogger as the referer.
//! The proxy forwards `Range` so seeking still works.

use std::io::{BufRead, BufReader, Write, copy};
use std::net::{TcpListener, TcpStream};
use std::sync::{Mutex, OnceLock};

use crate::api::agent;

/// The stream the proxy serves; only one plays at a time.
static TARGET: Mutex<String> = Mutex::new(String::new());

/// A URL an external player can open: `url` itself, or the proxy when the host needs a referer.
pub fn playable(url: &str) -> String {
    if !url.contains(".googlevideo.com/") {
        return url.to_owned();
    }
    static PORT: OnceLock<Option<u16>> = OnceLock::new();
    let port = PORT.get_or_init(|| {
        let listener = TcpListener::bind("127.0.0.1:0").ok()?;
        let port = listener.local_addr().ok()?.port();
        std::thread::spawn(move || {
            for s in listener.incoming().flatten() {
                std::thread::spawn(move || serve(s));
            }
        });
        Some(port)
    });
    match (port, TARGET.lock()) {
        (Some(p), Ok(mut t)) => {
            *t = url.to_owned();
            format!("http://127.0.0.1:{p}/video.mp4")
        }
        _ => url.to_owned(),
    }
}

fn serve(mut s: TcpStream) -> std::io::Result<()> {
    let mut reader = BufReader::new(s.try_clone()?);
    let (mut line, mut range) = (String::new(), None);
    reader.read_line(&mut line)?;
    let head = line.starts_with("HEAD ");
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
    let url = TARGET.lock().map(|t| t.clone()).unwrap_or_default();
    let mut req = agent().get(&url).header("User-Agent", "Mozilla/5.0").header("Referer", "https://www.blogger.com/");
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
        // A player without referer support (ffprobe sends none for loopback URLs) reads it all.
        assert!(super::super::probe_duration(&local).is_some_and(|d| d > 600.0));
    }
}
