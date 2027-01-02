//! The export: plan everything in memory, verify it, then write.
//!
//! [`plan`] never touches the mapset. It returns the new text of every difficulty, the
//! bytes of every sample file, and a list of problems; the UI shows that as a preview.
//! [`execute`] writes a plan that has no problems, after backing up what it replaces
//! (D-19). See docs/architecture.md, "Export pipeline".

pub use crate::safe_write::write_atomic;
use crate::sample_checks::{SampleFix, SampleIssue};
use crate::slider_sounds;
use hs_core::packing::{CustomIndex, SourceMix};
use hs_core::project::WriteMode;
use hs_core::projection::Warning;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::export_notice::Notice;

mod difficulty;
mod hitsound_diff;
mod manifest;
mod planning;
mod samples;
mod write;
pub use hitsound_diff::{BASE_VERSION, is_base_file};
pub use manifest::Manifest;
pub(crate) use planning::{ExistingSample, existing_samples, osu_file};
pub use planning::{plan, silent_notes};
pub use samples::{SlotHandling, slot_handling};
pub use write::execute;
pub(crate) use write::{audio_filename, unix_ms};

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("i/o: {0}")]
    Io(#[from] std::io::Error),
    #[error("the export has problems that must be fixed first: {0}")]
    Blocked(String),
    #[error("{0} changed on disk since the export was previewed. Build a new preview.")]
    Changed(String),
    #[error(
        "export failed ({error}). Some files could not be restored ({files}). Backups are at {backup}."
    )]
    Rollback {
        error: String,
        files: String,
        backup: String,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct DiffStats {
    pub edges: usize,
    pub matched: usize,
    pub fallback: usize,
    pub muted: usize,
    /// Edges with no event and no fallback: reset to a plain default hit (D-36).
    pub empty: usize,
    /// Events with no object to play on in this difficulty.
    pub orphaned: usize,
    pub ticks: usize,
    pub slider_bodies: usize,
    pub objects_changed: usize,
    pub greenlines_before: usize,
    pub greenlines_after: usize,
    /// Greenlines removed because they changed nothing (D-80), counted in `greenlines_after`.
    pub greenlines_removed: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiffExport {
    /// The difficulty's file name in the mapset. For the base hitsound difficulty, the
    /// name it is written under in the mapset.
    pub file: String,
    /// This is the base hitsound difficulty (D-95), not one of the mapset's.
    pub base: bool,
    /// The file name written: the same in direct mode, a new one in hitsound-only mode.
    pub out_file: String,
    pub label: String,
    #[serde(skip)]
    pub original: String,
    #[serde(skip)]
    pub updated: String,
    pub changed: bool,
    pub stats: DiffStats,
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SampleFile {
    pub name: String,
    #[serde(skip)]
    pub bytes: Vec<u8>,
    pub size: usize,
    /// What the file is a mix of, in English, for logs and tests.
    pub content: String,
    /// The sources mixed into it, for the preview to describe in the user's language
    /// (D-153). Empty for a silent file.
    #[serde(skip)]
    pub mixes: Vec<SourceMix>,
    /// The single source file was copied as is rather than re-encoded.
    #[serde(skip)]
    pub copied: bool,
    pub issues: Vec<SampleIssue>,
    pub fixes: Vec<SampleFix>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExportPlan {
    pub mode: WriteMode,
    pub mapset_dir: PathBuf,
    pub diffs: Vec<DiffExport>,
    pub samples: Vec<SampleFile>,
    /// Files from the last export that nothing uses any more; deleted on export.
    pub stale: Vec<String>,
    /// Sample files hitsounds-rs did not write that this export replaces. They are
    /// moved to the backup folder first. Only with `take_over_samples`.
    pub taken_over: Vec<String>,
    pub schema: Vec<CustomIndex>,
    /// Anything listed here blocks the export.
    pub problems: Vec<Notice>,
    pub warnings: Vec<Notice>,
    #[serde(skip)]
    inputs: BTreeMap<String, crate::safe_write::FileStamp>,
    #[serde(skip)]
    retained: Vec<String>,
    /// The file each sample is written to, by the sample's name (direct export only).
    /// It is the mapset's own spelling of the name when the mapset has the file.
    #[serde(skip)]
    targets: BTreeMap<String, String>,
    #[serde(skip)]
    sliders: slider_sounds::History,
    #[serde(skip)]
    volumes: manifest::VolumeHistory,
}

impl ExportPlan {
    /// The file in the mapset that the sample called `name` is written to.
    fn target_of<'a>(&'a self, name: &'a str) -> &'a str {
        self.targets.get(name).map_or(name, String::as_str)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ExportReport {
    /// Where the files went: the mapset, or the hitsound-only folder.
    pub out_dir: PathBuf,
    pub backup_dir: Option<PathBuf>,
    pub diffs_written: usize,
    pub samples_written: usize,
    pub files_removed: usize,
}

#[cfg(test)]
mod tests;
