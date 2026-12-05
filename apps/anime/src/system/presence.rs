//! Discord Rich Presence over Discord's local IPC (no SDK): a named pipe on Windows or a Unix
//! socket elsewhere, carrying `[opcode u32 LE][length u32 LE][JSON]` frames. Runs on its own
//! thread; when Discord is not running it retries quietly.

use std::io::{Read, Write};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Discord application id. Leave empty to turn presence off; `CASTELLA_DISCORD_APP_ID` overrides it.
const APP_ID: &str = "";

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
                want = a;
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

fn open(i: u8) -> Option<Pipe> {
    #[cfg(windows)]
    {
        std::fs::OpenOptions::new().read(true).write(true).open(format!(r"\\.\pipe\discord-ipc-{i}")).ok()
    }
    #[cfg(unix)]
    {
        let dir = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"].iter().find_map(|k| std::env::var(k).ok()).unwrap_or_else(|| "/tmp".to_owned());
        std::os::unix::net::UnixStream::connect(format!("{dir}/discord-ipc-{i}")).ok()
    }
}

fn connect(id: &str) -> Option<Pipe> {
    let mut pipe = (0..10).find_map(open)?;
    write_frame(&mut pipe, 0, &serde_json::json!({ "v": 1, "client_id": id })).ok()?;
    // READY (or an error frame for a bad id; then the next write fails and we retry later).
    read_frame(&mut pipe).ok()?;
    Some(pipe)
}

fn send_activity(pipe: &mut Pipe, activity: &Option<Activity>) -> std::io::Result<()> {
    let act = activity.as_ref().map(|a| {
        let mut v = serde_json::json!({ "type": a.kind as u8, "details": clip(&a.details), "state": clip(&a.state) });
        if a.start.is_some() || a.end.is_some() {
            v["timestamps"] = serde_json::json!({ "start": a.start, "end": a.end });
        }
        if let Some(img) = &a.image {
            v["assets"] = serde_json::json!({ "large_image": img, "large_text": a.image_text.as_deref().map(clip) });
        }
        v
    });
    let nonce = format!("{}", Instant::now().elapsed().as_nanos() ^ unix_now() as u128);
    write_frame(pipe, 1, &serde_json::json!({ "cmd": "SET_ACTIVITY", "args": { "pid": std::process::id(), "activity": act }, "nonce": nonce }))?;
    read_frame(pipe).map(|_| ())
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
