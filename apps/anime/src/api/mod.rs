//! Sanka Vollerei API client (see bruno/ for every endpoint) and a background image loader,
//! split into `http`, `anime`, `comic`, `stream` and `images`.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, LazyLock, Mutex};
use std::time::{Duration, Instant};

use eframe::egui::{self, ColorImage, Context, TextureHandle, TextureOptions, load::SizedTexture};
use serde::{Deserialize, de::DeserializeOwned};

mod anilist;
mod anime;
mod animeheaven;
mod bacakomik;
mod bstation;
mod comic;
mod donghua;
mod html;
mod http;
mod images;
mod komikindo;
mod kusonime;
mod oploverz;
mod providers;
mod proxy;
mod sakuranovel;
mod samehadaku;
mod stream;

pub use anilist::*;
pub use anime::*;
pub use bstation::{BSTATION_LOGIN_URL, QrPoll, bstation_logged_in, bstation_qr, bstation_qr_poll, set_bstation_session};
pub use comic::*;
pub use http::*;
pub use images::*;
pub use kusonime::*;
pub use providers::*;
pub use proxy::dash_tracks;
#[cfg(target_os = "android")]
pub use proxy::{playable, watch_page};
pub use sakuranovel::*;
pub use stream::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_default_server_from_embed() {
        assert_eq!(embed_name("https://desustream.info/dstream/odcdn/?id=abc"), "odcdn");
        assert_eq!(embed_name("https://filedon.co/embed/xyz"), "xyz");
        assert_eq!(embed_name("https://mega.nz"), "mega.nz");
    }

    #[test]
    fn parses_anime_home_and_comics() {
        let home: Envelope<AnimeHome> = serde_json::from_str(
            r#"{"ok":true,"data":{
            "ongoing":{"animeList":[{"title":"A","poster":"p","episodes":9,"releaseDay":"Sabtu","animeId":"a"}]},
            "completed":{"animeList":[{"title":"B","poster":"q","episodes":12,"score":"8.1","animeId":"b"}]}}}"#,
        )
        .unwrap();
        assert_eq!(home.data.ongoing.anime_list[0].release_day.as_deref(), Some("Sabtu"));
        assert_eq!(home.data.completed.anime_list[0].score.as_deref(), Some("8.1"));
        let comics: Comics = serde_json::from_str(r#"{"comics":[{"title":"C","link":"l","image":"i","chapter":"Chapter 1"}]}"#).unwrap();
        assert_eq!(comics.comics[0].chapter.as_deref(), Some("Chapter 1"));
    }

    #[test]
    fn parses_anime_detail() {
        let d: Envelope<AnimeDetail> = serde_json::from_str(
            r#"{"data":{"title":"R","poster":"p","japanese":"J","score":"","type":"TV",
            "episodes":null,"synopsis":{"paragraphs":["a","b"],"connections":[]},"genreList":[{"title":"Action","genreId":"action"}],
            "episodeList":[{"title":"R Episode 9","eps":9,"date":"28 November,2026","episodeId":"e9"},{"title":"Recap","eps":1030.5,"date":"","episodeId":"r"}]}}"#,
        )
        .unwrap();
        assert_eq!(d.data.kind, "TV");
        assert_eq!(d.data.genre_list[0].title, "Action");
        assert_eq!(d.data.episode_list[0].eps, Some(9.0));
        assert_eq!(d.data.episode_list[0].eps.map(|n| n.to_string()).as_deref(), Some("9"));
        assert_eq!(d.data.episode_list[1].eps.map(|n| n.to_string()).as_deref(), Some("1030.5"));
    }

    #[test]
    fn finds_direct_mp4_in_embed() {
        let html = r#"<script>var a = "/x.mp4"; jwplayer().setup({file:"https://cdn.odcloud.net/anime/RMSK--09_720p.mp4",type:"mp4"})</script>"#;
        assert_eq!(find_mp4(html).as_deref(), Some("https://cdn.odcloud.net/anime/RMSK--09_720p.mp4"));
        assert_eq!(find_mp4("<video src='https://a.org/v.mp4?t=1'></video>").as_deref(), Some("https://a.org/v.mp4?t=1"));
        assert_eq!(find_mp4("no video here"), None);
        assert_eq!(find_mp4(r#"{"url":"https:\/\/cdn.rumble.cloud\/v\/a.mp4"}"#).as_deref(), Some("https://cdn.rumble.cloud/v/a.mp4"));
    }

    #[test]
    fn finds_720p_in_blogger_embed() {
        let html = r#"[[&quot;https://rr3.googlevideo.com/videoplayback?expire\u003d1\u0026itag\u003d18&quot;,[&quot;https://rr3.googlevideo.com/videoplayback?expire\u003d1\u0026itag\u003d22&quot;,:\&quot;https://rr3.googlevideo.com/videoplayback?x\\u003d1\&quot;"#;
        assert_eq!(find_blogger(html).as_deref(), Some("https://rr3.googlevideo.com/videoplayback?expire=1&itag=22"));
        assert_eq!(find_blogger("no video"), None);
    }

    #[test]
    fn comic_slug_from_link() {
        let c = Comic { title: String::new(), image: String::new(), chapter: None, link: "https://komiku.org/manga/the-legendary-hero/".into() };
        assert_eq!(c.slug().as_deref(), Some("the-legendary-hero"));
        let none = Comic { link: String::new(), ..c };
        assert_eq!(none.slug(), None);
    }

    #[test]
    fn strips_komiku_resize_only() {
        assert_eq!(full_size_komiku("https://thumbnail.komiku.org/a.png?resize=450,235&quality=60"), "https://thumbnail.komiku.org/a.png");
        assert_eq!(full_size_komiku("https://otakudesu.blog/x.jpg?v=2"), "https://otakudesu.blog/x.jpg?v=2");
    }
}
