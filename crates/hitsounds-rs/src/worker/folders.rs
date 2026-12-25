//! Where the app keeps its own files, and where osu! keeps its Songs and Skins.

use std::path::PathBuf;

/// The Songs folder of the osu!stable install (D-82): the standard place, else
/// wherever the installer registered `osu!.exe` for `.osz` files, or the osu! app on
/// macOS (D-167).
pub(super) fn detect_songs_dir() -> Option<PathBuf> {
    hs_session::songs::detect_songs_dir().or_else(|| {
        let install = crate::platform::registered_osu_install()?;
        hs_session::songs::songs_dir_of(&install)
    })
}

/// The Skins folder of the same install, found the same way (D-161, D-167).
pub(super) fn detect_skins_dir() -> Option<PathBuf> {
    hs_session::songs::detect_skins_dir().or_else(|| {
        let install = crate::platform::registered_osu_install()?;
        hs_session::songs::skins_dir_of(&install)
    })
}

/// The cached list of the Songs folder (D-82).
pub fn songs_cache() -> Option<PathBuf> {
    config_folder().map(|dir| dir.join("songs.json"))
}

/// Where recovery copies of unsaved projects go (D-131).
pub(super) fn recovery_folder() -> Option<PathBuf> {
    local_folder().map(|d| d.join("recovery"))
}

/// Where the user's hitsound templates are kept, one folder each (D-216).
pub fn templates_folder() -> Option<PathBuf> {
    local_folder().map(|d| d.join("templates"))
}

/// The app's folder in local (not roaming) app data, for large or machine-bound files:
/// the drums model (D-121), downloaded updates (D-128) and templates (D-216).
pub fn local_folder() -> Option<PathBuf> {
    std::env::var_os("HITSOUNDS_RS_CONFIG_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| dirs::data_local_dir().map(|d| d.join("dev.hitsounds-rs.app")))
}

pub fn config_folder() -> Option<PathBuf> {
    std::env::var_os("HITSOUNDS_RS_CONFIG_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| dirs::config_dir().map(|d| d.join("dev.hitsounds-rs.app")))
}

/// App-wide settings (D-40), also peeked at by `main` for the language (D-150).
pub fn settings_file() -> Option<PathBuf> {
    config_folder().map(|d| d.join("settings.json"))
}
