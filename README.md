<div align="center">

<img src="apps/anime/assets/icon.png" width="128" alt="Castella logo">

# Castella

**A native anime, manga and novel client written in Rust, on its own Material 3 design system.**

[![Windows](https://github.com/Araryarch67/Castella/actions/workflows/windows.yml/badge.svg)](https://github.com/Araryarch67/Castella/actions/workflows/windows.yml)
[![Android](https://github.com/Araryarch67/Castella/actions/workflows/android.yml/badge.svg)](https://github.com/Araryarch67/Castella/actions/workflows/android.yml)
[![Release](https://img.shields.io/github/v/release/Araryarch67/Castella?sort=semver)](https://github.com/Araryarch67/Castella/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Araryarch67/Castella/total)](https://github.com/Araryarch67/Castella/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust 2024](https://img.shields.io/badge/rust-2024_edition-orange.svg?logo=rust)](https://www.rust-lang.org)
[![egui 0.38](https://img.shields.io/badge/egui-0.38-6c5ce7.svg)](https://github.com/emilk/egui)

[Download](https://github.com/Araryarch67/Castella/releases/latest) - [Features](#features) - [Build from source](#build-from-source) - [Project layout](#project-layout) - [Contributing](#contributing)

</div>

---

Castella is two things in one repository:

- **`castella`**: a Material 3 (Material You) widget library for [egui](https://github.com/emilk/egui): dynamic color schemes, the M3 type scale, buttons, chips, cards, navigation bar and rail, bottom sheets, dialogs, skeleton loading and more.
- **`castella-anime`**: a desktop and Android app built on that library, for watching anime and reading manga and light novels from Indonesian sources, through the [Sanka Vollerei](https://www.sankavollerei.web.id) API.

No web views and no Electron: everything is drawn by egui and runs as one small native binary.

## Features

- **Anime**: home with ongoing and completed lists, search with infinite scroll, genre browser, detail pages and an in-app player with server and quality picker, autonext and a now-playing queue.
- **Manga**: popular and latest lists, chapter lists and a reader with continuous (webtoon) and page-by-page modes.
- **Novels**: light-novel translations with a clean, centred text reader.
- **Batch downloads**: whole-season download links from Kusonime, opened in your browser.
- **Pustaka (library)**: watch and read history, saved titles, and local video folders (pick a folder, or drop one onto the window, to play your own files and open it in Explorer).
- **Switchable providers**: pick where anime and manga come from in Settings.
- **Adaptive layout**: navigation rail and side panel on wide windows, phone layout with a floating bottom bar on narrow ones.
- **Discord Rich Presence** on desktop.

### Providers

| Content | Providers |
| --- | --- |
| Anime | Otakudesu, Samehadaku, Anichin (donghua) |
| Manga | Komiku, Komikindo, Bacakomik |
| Novel | SakuraNovel |
| Batch | Kusonime |

## Download

Grab the latest build from the [Releases page](https://github.com/Araryarch67/Castella/releases/latest).

| Platform | File | Notes |
| --- | --- | --- |
| Windows 10/11 (x64) | `castella-windows-x64.exe` | Needs [ffmpeg](https://ffmpeg.org) on `PATH` for video: `winget install ffmpeg` |
| Android 8.0+ (arm64) | `castella-android-arm64.apk` | Browsing, manga, novels and batch links work. In-app video playback is not available on Android yet. |

Windows SmartScreen may warn about an unsigned app the first time; choose "More info", then "Run anyway".

## Build from source

Requirements: a recent stable [Rust](https://rustup.rs) toolchain (2024 edition) and, for video playback, `ffmpeg`, `ffprobe` and `ffplay` on `PATH`.

```sh
git clone https://github.com/Araryarch67/Castella
cd Castella
cargo run -p castella-anime --release
```

Run the tests (add `-- --ignored` for the live API checks):

```sh
cargo test -p castella-anime
```

Browse every widget of the design system:

```sh
cargo run --example gallery
```

### Android

Install the Android SDK and NDK, then:

```sh
rustup target add aarch64-linux-android
cargo install cargo-apk
export ANDROID_HOME=/path/to/sdk ANDROID_NDK_ROOT=/path/to/sdk/ndk/<version>
cargo apk build -p castella-anime --release --lib
```

The APK lands in `target/release/apk/castella.apk`.

## Project layout

```text
src/                 castella: the Material 3 design system for egui
examples/gallery.rs  widget gallery
apps/anime/          castella-anime: the app
  src/api/           API client, one adapter per provider, image loader
  src/app/           state, routing, tabs and panels
  src/pages/         detail, reader, novel, batch and settings pages
  src/player/        stream resolving and ffmpeg playback
  src/system/        window chrome, Discord presence, local files and history
bruno/               API request collection (Bruno)
```

The code follows a modular-monolith layout: one crate per product, small focused modules per concern, shared helpers instead of duplication.

## Contributing

Issues and pull requests are welcome.

1. Fork the repository and create a branch.
2. Keep `cargo clippy --all-targets` clean and `cargo test` passing.
3. Use [Conventional Commits](https://www.conventionalcommits.org) for messages, for example `feat(anime): add a provider`.
4. Open a pull request describing what changed and why.

## Disclaimer

Castella does not host any content. Everything shown comes from third-party websites through a public scraping API, and all titles, artwork and media belong to their respective owners. Use it for personal purposes and support the official releases where you can.

## License

Released under the [MIT License](LICENSE).
