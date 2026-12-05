//! What the user keeps, saved between runs: the watch and read history (the last episode or
//! chapter opened per anime, manga and novel) and saved titles, both newest first.

use std::sync::{LazyLock, Mutex};

use serde::{Deserialize, Serialize};

use super::presence::unix_now;
use crate::api::{anime_source, manga_source};

/// Most entries per list; older ones fall off.
const MAX: usize = 100;
const HISTORY_FILE: &str = "history.json";
const SAVED_FILE: &str = "saved.json";

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Anime,
    Manga,
    Novel,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Anime => "Anime",
            Kind::Manga => "Manga",
            Kind::Novel => "Novel",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry {
    pub kind: Kind,
    /// Provider name at the time, so reopening can switch back to it.
    pub provider: String,
    /// Anime id, comic slug or novel slug.
    pub id: String,
    pub title: String,
    pub poster: String,
    /// "Episode 5", "Chapter 12".
    pub item: String,
    pub item_id: String,
    pub at: i64,
}

static HISTORY: LazyLock<Mutex<Vec<Entry>>> = LazyLock::new(|| load(HISTORY_FILE));
static SAVED: LazyLock<Mutex<Vec<Entry>>> = LazyLock::new(|| load(SAVED_FILE));

fn load(file: &str) -> Mutex<Vec<Entry>> {
    Mutex::new(std::fs::read_to_string(super::data_file(file)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
}

/// Change a list under its lock and save it.
fn update(list: &Mutex<Vec<Entry>>, file: &str, f: impl FnOnce(&mut Vec<Entry>)) {
    if let Ok(mut h) = list.lock() {
        f(&mut h);
        super::save_json(file, &*h);
    }
}

fn provider(kind: Kind) -> &'static str {
    match kind {
        Kind::Anime => anime_source().name(),
        Kind::Manga => manga_source().name(),
        Kind::Novel => "SakuraNovel",
    }
}

fn entry(kind: Kind, id: &str, title: &str, poster: &str, item: &str, item_id: &str) -> Entry {
    Entry {
        kind,
        provider: provider(kind).to_owned(),
        id: id.to_owned(),
        title: title.to_owned(),
        poster: poster.to_owned(),
        item: item.to_owned(),
        item_id: item_id.to_owned(),
        at: unix_now(),
    }
}

fn same(a: &Entry, kind: Kind, provider: &str, id: &str) -> bool {
    a.kind == kind && a.provider == provider && a.id == id
}

fn push(h: &mut Vec<Entry>, e: Entry) {
    h.retain(|x| !same(x, e.kind, &e.provider, &e.id));
    h.insert(0, e);
    h.truncate(MAX);
}

/// Note that `item` of `title` was opened just now; replaces the title's previous entry.
pub fn record(kind: Kind, id: &str, title: &str, poster: &str, item: &str, item_id: &str) {
    update(&HISTORY, HISTORY_FILE, |h| push(h, entry(kind, id, title, poster, item, item_id)));
}

/// History, newest first.
pub fn list() -> Vec<Entry> {
    HISTORY.lock().map(|h| h.clone()).unwrap_or_default()
}

pub fn clear() {
    update(&HISTORY, HISTORY_FILE, Vec::clear);
}

/// Drop one entry from the history, or from the saved titles.
pub fn remove(e: &Entry, saved: bool) {
    let (list, file) = if saved { (&SAVED, SAVED_FILE) } else { (&HISTORY, HISTORY_FILE) };
    update(list, file, |h| h.retain(|x| !same(x, e.kind, &e.provider, &e.id)));
}

/// Saved titles ("Simpan"), newest first.
pub fn saved() -> Vec<Entry> {
    SAVED.lock().map(|h| h.clone()).unwrap_or_default()
}

/// Whether the title is saved on the current provider.
pub fn is_saved(kind: Kind, id: &str) -> bool {
    SAVED.lock().is_ok_and(|h| h.iter().any(|x| same(x, kind, provider(kind), id)))
}

/// Save the title, or unsave it when it already is.
pub fn toggle_saved(kind: Kind, id: &str, title: &str, poster: &str) {
    let on = is_saved(kind, id);
    update(&SAVED, SAVED_FILE, |h| {
        if on {
            h.retain(|x| !same(x, kind, provider(kind), id));
        } else {
            push(h, entry(kind, id, title, poster, "", ""));
        }
    });
}

/// "baru saja", "5 menit lalu", "3 hari lalu".
pub fn ago(at: i64) -> String {
    let s = (unix_now() - at).max(0);
    match s {
        0..60 => "baru saja".to_owned(),
        60..3600 => format!("{} menit lalu", s / 60),
        3600..86400 => format!("{} jam lalu", s / 3600),
        _ => format!("{} hari lalu", s / 86400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, item: &str) -> Entry {
        Entry { kind: Kind::Anime, provider: "P".into(), id: id.into(), title: id.into(), poster: String::new(), item: item.into(), item_id: item.into(), at: 0 }
    }

    #[test]
    fn keeps_latest_per_title_newest_first() {
        let mut h = Vec::new();
        push(&mut h, entry("a", "Episode 1"));
        push(&mut h, entry("b", "Episode 1"));
        push(&mut h, entry("a", "Episode 2"));
        assert_eq!(h.iter().map(|e| (e.id.as_str(), e.item.as_str())).collect::<Vec<_>>(), [("a", "Episode 2"), ("b", "Episode 1")]);
        assert_eq!(ago(unix_now() - 7200), "2 jam lalu");
    }
}
