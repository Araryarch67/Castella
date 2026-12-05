//! Local video folders for the Pustaka tab: the folder list saved between runs, and a scan for
//! video files to play with the same player as streams.

use std::path::{Path, PathBuf};

use crate::api::{EpisodeDetail, EpisodeRef};

const VIDEO: [&str; 7] = ["mkv", "mp4", "avi", "webm", "mov", "m4v", "ts"];

/// One imported folder and the videos found in it, in name order.
pub struct Shelf {
    pub path: PathBuf,
    pub files: Vec<PathBuf>,
}

impl Shelf {
    pub fn scan(path: PathBuf) -> Self {
        let mut files = Vec::new();
        walk(&path, &mut files);
        files.sort();
        Self { path, files }
    }

    pub fn name(&self) -> String {
        self.path.file_name().map_or_else(|| self.path.display().to_string(), |n| n.to_string_lossy().into_owned())
    }
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, out);
        } else if p.extension().is_some_and(|x| VIDEO.iter().any(|v| x.eq_ignore_ascii_case(v))) {
            out.push(p);
        }
    }
}

/// Native folder dialog. Blocks until closed, so run it off the UI thread.
#[cfg(not(target_os = "android"))]
pub fn pick_folder() -> Result<PathBuf, String> {
    rfd::FileDialog::new().set_title("Pilih folder video").pick_folder().ok_or_else(String::new)
}

/// Show a folder in the system file manager.
#[cfg(not(target_os = "android"))]
pub fn reveal(path: &Path) {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(program).arg(path).spawn();
}

/// Saved folders, rescanned.
pub fn load() -> Vec<Shelf> {
    let paths: Vec<PathBuf> = std::fs::read_to_string(super::data_file("library.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    paths.into_iter().map(Shelf::scan).collect()
}

pub fn save(shelves: &[Shelf]) {
    let paths: Vec<&Path> = shelves.iter().map(|s| s.path.as_path()).collect();
    super::save_json("library.json", &paths);
}

/// A local file as the player's episode: the path is the stream itself, the next file is next.
/// `None` when `id` is not a video file on disk.
pub fn episode(id: &str) -> Option<EpisodeDetail> {
    let path = Path::new(id);
    if !path.is_file() {
        return None;
    }
    let mut siblings = Vec::new();
    walk(path.parent()?, &mut siblings);
    siblings.sort();
    let next = siblings.iter().position(|p| p == path).and_then(|i| siblings.get(i + 1));
    Some(EpisodeDetail { default_streaming_url: None, server: Default::default(), next_episode: next.map(|p| EpisodeRef { episode_id: p.display().to_string() }) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_videos_in_order_and_links_next() {
        let dir = std::env::temp_dir().join("castella-local-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        for f in ["b.mkv", "a.MP4", "notes.txt", "sub/c.mkv"] {
            std::fs::write(dir.join(f), b"").unwrap();
        }
        let s = Shelf::scan(dir.clone());
        let names: Vec<_> = s.files.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["a.MP4", "b.mkv", "c.mkv"]);
        let a = episode(&dir.join("a.MP4").display().to_string()).unwrap();
        assert_eq!(a.next_episode.map(|n| n.episode_id), Some(dir.join("b.mkv").display().to_string()));
        assert!(episode(&dir.join("missing.mkv").display().to_string()).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
