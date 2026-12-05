//! Discord Rich Presence over Discord's local IPC (no SDK): a named pipe on Windows or a Unix
//! socket elsewhere, carrying `[opcode u32 LE][length u32 LE][JSON]` frames. Runs on its own
//! thread; when Discord is not running it retries quietly.

use std::io::{Read, Write};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Discord application id. Leave empty to turn presence off; `CASTELLA_DISCORD_APP_ID` overrides it.
const APP_ID: &str = "1578834055099580559";

/// Discord activity types.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Playing = 0,
    Watching = 3,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Activity {
    pub kind: Kind,
    pub details: String,
    pub state: String,
    /// Unix seconds; with `end` Discord draws a progress bar.
    pub start: Option<i64>,
    pub end: Option<i64>,
    /// Image URL (Discord proxies https images) or an uploaded asset key.
    pub image: Option<String>,
    pub image_text: Option<String>,
}

pub fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// Handle to the presence thread. Dropping it closes the pipe, which clears the presence.
pub struct Presence {
    tx: Option<Sender<Option<Activity>>>,
    last: Option<Activity>,
}

impl Presence {
    pub fn start() -> Self {
        let id = std::env::var("CASTELLA_DISCORD_APP_ID").unwrap_or_else(|_| APP_ID.to_owned());
        if id.trim().is_empty() {
            return Self { tx: None, last: None };
        }
        let (tx, rx) = channel();
        std::thread::spawn(move || run(id.trim().to_owned(), rx));
        Self { tx: Some(tx), last: None }
    }

    /// Send `activity` if it differs from the last one. Timestamps within 3 s count as equal, so
    /// normal playback does not resend every frame but a seek does.
    pub fn set(&mut self, activity: Option<Activity>) {
        let Some(tx) = &self.tx else { return };
        let same = match (&self.last, &activity) {
            (Some(a), Some(b)) => {
                let close = |x: Option<i64>, y: Option<i64>| match (x, y) {
                    (Some(x), Some(y)) => (x - y).abs() <= 3,
                    (x, y) => x == y,
                };
                a.kind == b.kind && a.details == b.details && a.state == b.state && a.image == b.image && close(a.start, b.start) && close(a.end, b.end)
            }
            (None, None) => true,
            _ => false,
        };
        if !same {
            let _ = tx.send(activity.clone());
            self.last = activity;
        }
    }
}

fn run(id: String, rx: Receiver<Option<Activity>>) {
    let mut conn: Option<Pipe> = None;
    let mut want: Option<Activity> = None;
    let mut dirty = false;
    let mut next_try = Instant::now();
    loop {
        match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(a) => {
                want = a.map(with_cover);
                dirty = true;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if conn.is_none() && Instant::now() >= next_try {
            conn = connect(&id);
            // A fresh connection has no activity yet.
            dirty |= conn.is_some();
            next_try = Instant::now() + Duration::from_secs(15);
        }
        if dirty && let Some(c) = &mut conn {
            if send_activity(c, &want).is_ok() {
                dirty = false;
            } else {
                conn = None;
            }
        }
    }
}

#[cfg(windows)]
type Pipe = std::fs::File;
#[cfg(unix)]
type Pipe = std::os::unix::net::UnixStream;

/// Every place a Discord client may listen: pipes 0-9, and on Unix also the Flatpak and Snap
/// sandboxes' sub-directories. Several clients (stable, PTB, Canary) take the low numbers in turn.
fn endpoints() -> Vec<String> {
    #[cfg(windows)]
    {
        (0..10).map(|i| format!(r"\\.\pipe\discord-ipc-{i}")).collect()
    }
    #[cfg(unix)]
    {
        let dir = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"].iter().find_map(|k| std::env::var(k).ok()).unwrap_or_else(|| "/tmp".to_owned());
        let subs = ["", "app/com.discordapp.Discord/", "app/com.discordapp.DiscordCanary/", "snap.discord/", "snap.discord-canary/", ".flatpak/dev.vencord.Vesktop/xdg-run/"];
        let dir = &dir;
        subs.iter().flat_map(|sub| (0..10).map(move |i| format!("{dir}/{sub}discord-ipc-{i}"))).collect()
    }
}

fn open(path: &str) -> Option<Pipe> {
    #[cfg(windows)]
    {
        std::fs::OpenOptions::new().read(true).write(true).open(path).ok()
    }
    #[cfg(unix)]
    {
        std::os::unix::net::UnixStream::connect(path).ok()
    }
}

/// First endpoint that completes the handshake: an open pipe can still belong to a client that
/// rejects us or never answers, so the next one is tried instead of giving up.
fn connect(id: &str) -> Option<Pipe> {
    endpoints().iter().find_map(|path| {
        let mut pipe = open(path)?;
        write_frame(&mut pipe, 0, &serde_json::json!({ "v": 1, "client_id": id })).ok()?;
        // READY, or a CLOSE frame (read_frame errors) for a bad id.
        read_frame(&mut pipe).ok()?;
        Some(pipe)
    })
}

/// Swap the source poster for the AniList cover: Discord's image proxy often cannot fetch the
/// sources' CDNs (the card then shows "?") and rejects URLs over 256 characters. Runs on the
/// presence thread, so the lookup never blocks the UI; AniList answers are cached per title.
fn with_cover(mut a: Activity) -> Activity {
    if a.image.is_some()
        && let Some(cover) = crate::api::fetch_anilist(&a.details).ok().and_then(|m| m.cover_image.extra_large)
    {
        a.image = Some(cover);
    }
    a.image = a.image.filter(|u| u.len() <= 256);
    a
}

/// The SET_ACTIVITY payload. Discord rejects `null` for any optional field ("end must be a
/// number"), so absent values are left out instead.
fn activity_json(a: &Activity) -> serde_json::Value {
    let mut v = serde_json::json!({ "type": a.kind as u8, "details": clip(&a.details), "state": clip(&a.state) });
    let mut times = serde_json::Map::new();
    for (key, t) in [("start", a.start), ("end", a.end)] {
        if let Some(t) = t {
            times.insert(key.into(), t.into());
        }
    }
    if !times.is_empty() {
        v["timestamps"] = times.into();
    }
    if let Some(img) = &a.image {
        v["assets"] = serde_json::json!({ "large_image": img });
        if let Some(text) = &a.image_text {
            v["assets"]["large_text"] = clip(text).into();
        }
    }
    v
}

fn send_activity(pipe: &mut Pipe, activity: &Option<Activity>) -> std::io::Result<()> {
    let act = activity.as_ref().map(activity_json);
    let nonce = format!("{}", Instant::now().elapsed().as_nanos() ^ unix_now() as u128);
    write_frame(pipe, 1, &serde_json::json!({ "cmd": "SET_ACTIVITY", "args": { "pid": std::process::id(), "activity": act }, "nonce": nonce }))?;
    let (_, body) = read_frame(pipe)?;
    // A rejected payload still arrives as a normal frame, with "evt":"ERROR"; resending the same
    // payload would fail again, so it is only logged and the connection kept.
    let reply: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
    if reply["evt"] == "ERROR" {
        eprintln!("discord presence rejected: {}", reply["data"]["message"]);
    }
    Ok(())
}

/// Discord rejects text fields over 128 characters (and under 2).
fn clip(s: &str) -> String {
    let mut t: String = s.chars().take(128).collect();
    while t.chars().count() < 2 {
        t.push(' ');
    }
    t
}

fn write_frame(pipe: &mut Pipe, op: u32, body: &serde_json::Value) -> std::io::Result<()> {
    let data = body.to_string();
    let mut buf = Vec::with_capacity(8 + data.len());
    buf.extend_from_slice(&op.to_le_bytes());
    buf.extend_from_slice(&(data.len() as u32).to_le_bytes());
    buf.extend_from_slice(data.as_bytes());
    pipe.write_all(&buf)?;
    pipe.flush()
}

fn read_frame(pipe: &mut Pipe) -> std::io::Result<(u32, Vec<u8>)> {
    let mut head = [0u8; 8];
    pipe.read_exact(&mut head)?;
    let op = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
    let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
    if len > 1 << 20 {
        return Err(std::io::Error::other("oversized discord frame"));
    }
    let mut body = vec![0u8; len];
    pipe.read_exact(&mut body)?;
    // Opcode 2 is CLOSE: Discord rejected us (e.g. unknown application id).
    if op == 2 {
        return Err(std::io::Error::other(String::from_utf8_lossy(&body).into_owned()));
    }
    Ok((op, body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activity_json_has_no_nulls() {
        let a = Activity {
            kind: Kind::Watching,
            details: "One Piece".into(),
            state: "Episode 1".into(),
            start: Some(100),
            end: None,
            image: Some("https://x/y.jpg".into()),
            image_text: None,
        };
        let v = activity_json(&a);
        assert_eq!(v["timestamps"], serde_json::json!({ "start": 100 }));
        assert_eq!(v["assets"], serde_json::json!({ "large_image": "https://x/y.jpg" }));
        assert!(!v.to_string().contains("null"));
    }

    #[test]
    #[ignore = "needs a running Discord client"]
    fn shows_in_discord() {
        let mut p = connect(APP_ID).expect("no Discord IPC pipe completed the handshake");
        let a = Activity { kind: Kind::Watching, details: "One Piece".into(), state: "Episode 1".into(), start: Some(unix_now()), end: None, image: None, image_text: None };
        write_frame(&mut p, 1, &serde_json::json!({ "cmd": "SET_ACTIVITY", "args": { "pid": std::process::id(), "activity": activity_json(&a) }, "nonce": "1" })).unwrap();
        let (_, body) = read_frame(&mut p).unwrap();
        assert!(!String::from_utf8_lossy(&body).contains("\"evt\":\"ERROR\""), "{}", String::from_utf8_lossy(&body));
    }

    #[test]
    fn clips_text_to_discord_limits() {
        assert_eq!(clip("a").chars().count(), 2);
        assert_eq!(clip(&"x".repeat(300)).chars().count(), 128);
    }

    #[test]
    fn dedupes_small_timestamp_drift() {
        // No app id, so nothing is sent; exercise only the comparison via a fake sender.
        let (tx, rx) = channel();
        let mut p = Presence { tx: Some(tx), last: None };
        let a = |start| Activity { kind: Kind::Watching, details: "A".into(), state: "Episode 1".into(), start: Some(start), end: None, image: None, image_text: None };
        p.set(Some(a(100)));
        p.set(Some(a(102)));
        p.set(Some(a(110)));
        assert_eq!(rx.try_iter().count(), 2);
    }
}
