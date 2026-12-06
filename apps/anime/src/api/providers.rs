//! Content providers: where anime and manga come from. Most are Sanka Vollerei scrapers under
//! one base URL, each answering in its own JSON shape; AnimeHeaven, Oploverz and Bstation are read directly. Every
//! anime provider has an adapter that maps it onto the app's types (`Anime`, `AnimeDetail`, ...).

use std::sync::atomic::{AtomicU8, Ordering};

use super::BASE;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AnimeSource {
    Otakudesu,
    Samehadaku,
    Donghua,
    AnimeHeaven,
    Oploverz,
    Bstation,
}

impl AnimeSource {
    pub const ALL: [AnimeSource; 6] = [
        AnimeSource::Otakudesu,
        AnimeSource::Samehadaku,
        AnimeSource::Donghua,
        AnimeSource::AnimeHeaven,
        AnimeSource::Oploverz,
        AnimeSource::Bstation,
    ];

    pub fn name(self) -> &'static str {
        match self {
            AnimeSource::Otakudesu => "Otakudesu",
            AnimeSource::Samehadaku => "Samehadaku",
            AnimeSource::Donghua => "Anichin (Donghua)",
            AnimeSource::AnimeHeaven => "AnimeHeaven (English sub)",
            AnimeSource::Oploverz => "Oploverz",
            AnimeSource::Bstation => "Bstation",
        }
    }

    /// Path prefix of this provider's endpoints under `BASE`.
    pub(crate) fn prefix(self) -> &'static str {
        match self {
            AnimeSource::Otakudesu => "/anime",
            AnimeSource::Samehadaku => "/anime/samehadaku",
            AnimeSource::Donghua => "/anime/donghua",
            // Scraped directly, not through `BASE`; see `endpoint`.
            AnimeSource::AnimeHeaven | AnimeSource::Oploverz | AnimeSource::Bstation => "",
        }
    }

    pub fn endpoint(self) -> String {
        match self {
            AnimeSource::AnimeHeaven => super::animeheaven::SITE.to_owned(),
            AnimeSource::Oploverz => super::oploverz::SITE.to_owned(),
            AnimeSource::Bstation => format!("{}/id/anime", super::bstation::SITE),
            s => format!("{BASE}{}", s.prefix()),
        }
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
