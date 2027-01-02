//! hitsounds-rs export, and the preview that shares its pipeline.
//!
//! Export order (see `docs/architecture.md#export-pipeline`):
//! 1. project every enabled diff, resolve packages, build one mapset-wide schema ([`plan`]);
//! 2. [`apply`] the hits to each diff in memory;
//! 3. read the result back with stable's rules ([`simulate`]) and verify every hit;
//! 4. render the sample files that are actually played ([`library`], [`wav`]) and run
//!    the ranking checks ([`checks`]);
//! 5. on [`export::execute`]: back up, write, remove stale files, save the manifest.
//!
//! This is the only crate that writes into a mapset.

pub mod backup;
pub mod diff_plan;
pub mod encode;
pub mod export;
pub mod export_notice;
pub mod file_lookup;
mod safe_write;
mod same_file;
pub mod sample_checks;
pub mod sample_library;
pub mod sample_names;
pub mod simulate;
mod slider_sounds;
pub mod wav;
pub mod write_hits;

pub use backup::{BackupEntry, RestoreReport, list_backups, restore_backup};
pub use diff_plan::{
    DiffPlan, PreviewDiff, PreviewHit, PreviewSound, ResolvedSliderSample, SliderBodyPlay,
    SliderSampleOrigin, custom_index_count, preview, preview_in_project,
    preview_in_project_with_sliders,
};
pub use export::{
    ExportError, ExportPlan, ExportReport, Manifest, SlotHandling, execute, slot_handling,
};
pub use export_notice::Notice;
pub use sample_checks::{
    SampleFix, SampleIssue, auto_fix, auto_fix_with, check_sample, check_sample_with,
    is_sustained_stem,
};
pub use sample_library::{RenderError, SampleLibrary};
pub use write_hits::{WrittenHit, apply_hits, apply_hits_with_default};
