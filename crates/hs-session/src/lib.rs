//! The editor session behind the hitsounds-rs UI: one open project with its undo history,
//! the cached mapset and its file watcher, playback, drum separation (D-70) and the
//! app-wide settings.
//!
//! This crate has no GUI dependency (D-48). The UI shell calls it directly and gets
//! told about outside changes through callbacks. See docs/architecture.md#app-shell.

mod copy_unique;
pub mod find_mapset;
pub mod hitsound_import;
pub mod keysounds;
pub mod library_folders;
pub mod mapset;
pub mod midi_import;
mod osudb;
pub mod playback;
pub mod recovery;
pub mod separation;
pub mod session;
pub mod session_notice;
pub mod settings;
pub mod songs;
pub mod template_folder;
mod trim;
pub mod wave;
pub use trim::{Cut, Trimmed};

/// For the app's panic hook and its own file readers (D-130).
pub use hs_audio::catch_panic;
pub use hs_audio::fx::ProcessStats;
pub use hs_audio::unmix;
pub use mapset::AudioChoice;
pub use playback::{Clock, Waveform};
pub use session::{
    AppliedTemplate, CompletedExport, GuideCues, ImportStatus, LinkReport, MovedMapset,
    OnMapsetChange, OpenOutcome, SavedSetup, Session, Transport, Workspace, moved_mapset,
};
pub use session_notice::Notice;
pub use settings::{Levels, Settings};
pub use wave::SampleWave;

/// Enables the virtual-clock audio pump for deterministic capture builds (`--features film-capture`).
#[cfg(feature = "film-capture")]
pub fn film_enable() {
    hs_audio::engine::film::enable();
}

/// Renders `frames` stereo frames at 48 kHz and advances the virtual audio clock.
#[cfg(feature = "film-capture")]
pub fn film_pump(frames: usize) -> Vec<f32> {
    hs_audio::engine::film::pump(frames)
}
