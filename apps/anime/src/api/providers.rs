//! Content providers: where anime and manga come from. Each provider is one API with its own
//! request style; the Sanka Vollerei scrapers are the first anime and the first manga provider.

use super::BASE;

pub(crate) struct Provider {
    /// Site the content is scraped from, as users know it.
    pub(crate) name: &'static str,
    /// The API serving it.
    pub(crate) api: &'static str,
    pub(crate) base: &'static str,
    /// Path prefix of this provider's endpoints under `base`.
    pub(crate) path: &'static str,
}

impl Provider {
    pub(crate) fn endpoint(&self) -> String {
        format!("{}{}", self.base, self.path)
    }
}

pub(crate) const ANIME_PROVIDERS: &[Provider] = &[Provider { name: "Otakudesu", api: "Sanka Vollerei", base: BASE, path: "/anime" }];

pub(crate) const MANGA_PROVIDERS: &[Provider] = &[Provider { name: "Komiku", api: "Sanka Vollerei", base: BASE, path: "/comic" }];
