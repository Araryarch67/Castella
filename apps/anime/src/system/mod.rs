//! Desktop integration: custom window chrome, Discord Rich Presence, and what is kept on disk
//! between runs (local video folders, history).

use std::path::PathBuf;

#[cfg(target_os = "android")]
pub mod android;
pub mod bstation;
pub mod history;
pub mod local;
pub mod presence;
pub mod titlebar;

/// `%APPDATA%/castella-anime/<name>` (the temp dir where there is no APPDATA).
fn data_file(name: &str) -> PathBuf {
    std::env::var_os("APPDATA").map_or_else(std::env::temp_dir, PathBuf::from).join("castella-anime").join(name)
}

fn save_json(name: &str, value: &impl serde::Serialize) {
    let file = data_file(name);
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(file, serde_json::to_string(value).unwrap_or_default());
}

/// The app logo (straw hat on a castella cake), 256px.
const LOGO: &[u8] = include_bytes!("../../assets/icon.png");

fn logo_rgba() -> Option<image::RgbaImage> {
    image::load_from_memory(LOGO).ok().map(|i| i.to_rgba8())
}

/// Window and taskbar icon.
pub fn icon() -> Option<eframe::egui::IconData> {
    let img = logo_rgba()?;
    Some(eframe::egui::IconData { width: img.width(), height: img.height(), rgba: img.into_raw() })
}

/// The logo as a texture, decoded once per context.
pub fn logo(ctx: &eframe::egui::Context) -> Option<eframe::egui::TextureHandle> {
    let id = eframe::egui::Id::unique("app-logo");
    if let Some(t) = ctx.data(|d| d.get_temp::<eframe::egui::TextureHandle>(id)) {
        return Some(t);
    }
    let img = logo_rgba()?;
    let color = eframe::egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
    let t = ctx.load_texture("app-logo", color, eframe::egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    Some(t)
}

#[cfg(test)]
mod tests {
    #[test]
    fn logo_decodes() {
        let icon = super::icon().expect("logo png");
        assert_eq!((icon.width, icon.height, icon.rgba.len()), (256, 256, 256 * 256 * 4));
    }
}
