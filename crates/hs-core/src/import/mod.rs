//! Importing hitsounds from a difficulty (D-03, D-66, D-135 to D-139).
//!
//! * [`mania`]: Mapping Tools' mania layer diffs, read note by note (D-66).
//! * [`source`]: any hitsounded difficulty (standard, catch or mania) read into what
//!   each of its edges plays (D-135).
//! * [`plan`]: the merges taken apart: each part on its home slot, the rack order
//!   rebuilt from the merges, one channel per part, and a check against the source
//!   (D-136 to D-138, hitsound-import.md §13).

pub mod mania;
pub mod overrides;
pub mod plan;
pub mod source;

pub use mania::{
    ImportError, ImportedDiff, ImportedLayer, LayerSample, find_named_sample, general_sample_set,
    import_hitsound_diff, is_mania, layer_names,
};
