//! What Discord Rich Presence shows for the current screen.

use super::*;

impl App {
    /// What Discord shows: the anime being watched (with a progress bar while playing), the manga
    /// being read, or the page being browsed.
    pub(crate) fn activity(&self) -> Option<presence::Activity> {
        use presence::{Activity, Kind, unix_now};
        if let Some(r) = &self.reader {
            return Some(Activity { kind: Kind::Playing, details: format!("Membaca {}", r.manga), state: r.label(), start: None, end: None, image: None, image_text: None });
        }
        if let Some(p) = &self.player {
            let image = Some(p.poster.clone()).filter(|u| u.starts_with("https://"));
            let ep = format!("Episode {}", p.number());
            return Some(match p.playback.as_ref().filter(|pb| pb.duration > 0.0) {
                Some(pb) if pb.is_playing() => {
                    let start = unix_now() - pb.position() as i64;
                    Activity {
                        kind: Kind::Watching,
                        details: p.anime.clone(),
                        state: ep,
                        start: Some(start),
                        end: Some(start + pb.duration as i64),
                        image,
                        image_text: Some(p.anime.clone()),
                    }
                }
                _ => Activity { kind: Kind::Watching, details: p.anime.clone(), state: format!("{ep} - dijeda"), start: None, end: None, image, image_text: Some(p.anime.clone()) },
            });
        }
        let page = if let Some(c) = &self.comic {
            format!("Melihat {}", c.title())
        } else if let Some(d) = &self.detail {
            format!("Melihat {}", d.title())
        } else {
            ["Di beranda", "Mencari anime", "Mencari batch", "Di pustaka", "Di profil"][self.tab.min(SETTINGS_TAB)].to_owned()
        };
        Some(Activity { kind: Kind::Playing, details: "Menjelajah".to_owned(), state: page, start: None, end: None, image: None, image_text: None })
    }
}
