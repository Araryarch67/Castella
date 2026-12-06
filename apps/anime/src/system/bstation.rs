//! The user's own Bstation login (cookie header), kept between runs so Premium episodes play.

const FILE: &str = "bstation-session.txt";

/// Hand the saved session to the api at startup.
pub fn load() {
    if let Ok(s) = std::fs::read_to_string(super::data_file(FILE)) {
        crate::api::set_bstation_session(s.trim());
    }
}

pub fn save(cookies: &str) {
    let file = super::data_file(FILE);
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::write(file, cookies);
    crate::api::set_bstation_session(cookies);
}

pub fn logout() {
    let _ = std::fs::remove_file(super::data_file(FILE));
    crate::api::set_bstation_session("");
}
