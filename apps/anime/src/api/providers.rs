//! Content providers: where anime and manga come from. All are Sanka Vollerei scrapers under
//! one base URL, but each site answers in its own JSON shape, so every anime provider has an
//! adapter that maps it onto the app's types (`Anime`, `AnimeDetail`, `EpisodeDetail`, ...).

use std::sync::atomic::{AtomicU8, Ordering};

use super::BASE;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AnimeSource {
    Otakudesu,
    Samehadaku,
    Donghua,
}

impl AnimeSource {
    pub const ALL: [AnimeSource; 3] = [AnimeSource::Otakudesu, AnimeSource::Samehadaku, AnimeSource::Donghua];

    pub fn name(self) -> &'static str {
        match self {
            AnimeSource::Otakudesu => "Otakudesu",
            AnimeSource::Samehadaku => "Samehadaku",
            AnimeSource::Donghua => "Anichin (Donghua)",
        }
    }

    /// Path prefix of this provider's endpoints under `BASE`.
    pub(crate) fn prefix(self) -> &'static str {
        match self {
            AnimeSource::Otakudesu => "/anime",
            AnimeSource::Samehadaku => "/anime/samehadaku",
            AnimeSource::Donghua => "/anime/donghua",
        }
    }

    pub fn endpoint(self) -> String {
        format!("{BASE}{}", self.prefix())
    }
}

static ANIME: AtomicU8 = AtomicU8::new(0);

/// The anime provider every `api` call goes to.
pub fn anime_source() -> AnimeSource {
    AnimeSource::ALL.get(ANIME.load(Ordering::Relaxed) as usize).copied().unwrap_or(AnimeSource::Otakudesu)
}

pub fn set_anime_source(s: AnimeSource) {
    let i = AnimeSource::ALL.iter().position(|x| *x == s).unwrap_or(0);
    ANIME.store(i as u8, Ordering::Relaxed);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MangaSource {
    Komiku,
    Komikindo,
    Bacakomik,
}

impl MangaSource {
    pub const ALL: [MangaSource; 3] = [MangaSource::Komiku, MangaSource::Komikindo, MangaSource::Bacakomik];

    pub fn name(self) -> &'static str {
        match self {
            MangaSource::Komiku => "Komiku",
            MangaSource::Komikindo => "Komikindo",
            MangaSource::Bacakomik => "Bacakomik",
        }
    }

    pub fn endpoint(self) -> String {
        let path = match self {
            MangaSource::Komiku => "/comic",
            MangaSource::Komikindo => "/comic/komikindo",
            MangaSource::Bacakomik => "/comic/bacakomik",
        };
        format!("{BASE}{path}")
    }

    /// Home row title: Komikindo only offers latest updates with usable slugs.
    pub fn heading(self) -> &'static str {
        match self {
            MangaSource::Komikindo => "Manga terbaru",
            _ => "Manga populer",
        }
    }
}

static MANGA: AtomicU8 = AtomicU8::new(0);

pub fn manga_source() -> MangaSource {
    MangaSource::ALL.get(MANGA.load(Ordering::Relaxed) as usize).copied().unwrap_or(MangaSource::Komiku)
}

pub fn set_manga_source(s: MangaSource) {
    let i = MangaSource::ALL.iter().position(|x| *x == s).unwrap_or(0);
    MANGA.store(i as u8, Ordering::Relaxed);
}
