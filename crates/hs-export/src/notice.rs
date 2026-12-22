//! What an export plan reports: problems that block it and warnings that don't.
//!
//! Structured so the interface can say each one in the user's language (D-48, D-153).
//! [`std::fmt::Display`] gives the English text, for tests, logs and `Blocked` errors.
//! Low-level details (I/O and parser errors) stay as text in `detail`.

use serde::{Serialize, Serializer};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// The project folder sits inside the mapset folder.
    ProjectInsideMapset,
    /// No difficulty is enabled and the base hitsound difficulty is off.
    NothingEnabled,
    /// The mapset folder could not be listed.
    MapsetUnreadable {
        dir: String,
        detail: String,
    },
    /// An enabled difficulty is missing or isn't an `.osu` file.
    NotADifficulty {
        file: String,
    },
    NotUtf8 {
        file: String,
    },
    NoFormatHeader {
        file: String,
    },
    /// Only osu!standard and catch difficulties can be exported (D-04).
    UnsupportedMode {
        file: String,
    },
    /// Slider body overrides need the v14 beatmap format.
    SliderBodiesNeedV14 {
        file: String,
    },
    /// A file failed for a low-level reason: I/O, parsing, packing or rendering.
    FileFailed {
        file: String,
        detail: String,
    },
    BaseHasNoHits,
    /// A base hitsound difficulty of the mapper's own is in the way (D-95).
    BaseFileForeign {
        file: String,
    },
    /// No difficulty can serve as the base hitsound difficulty's template (D-95).
    NoBaseTemplate,
    ReadBackFailed {
        file: String,
    },
    SliderInterference {
        file: String,
        time: i32,
    },
    VerificationFailed {
        file: String,
        time: i32,
    },
    MoreVerificationFailures {
        file: String,
        count: usize,
    },
    TimingConflict {
        file: String,
        time: i32,
    },
    TickMismatch {
        file: String,
        time: i32,
    },
    /// `reason` is a technical trace of what played instead.
    SliderBodyMismatch {
        file: String,
        time: i32,
        reason: String,
    },
    /// A sample file hitsounds-rs did not write would be overwritten.
    ForeignSample {
        file: String,
    },
    ManifestReadFailed {
        path: String,
        detail: String,
    },
    ManifestInvalid {
        path: String,
        detail: String,
    },
    UsageUnknown {
        file: String,
    },
    /// Slider body settings only apply to direct export.
    BodiesNeedDirect {
        file: String,
    },
    TakeOverAffectsOthers,
    ForeignHitsounds {
        count: usize,
        indices: Vec<u32>,
    },
    LatePeaks {
        files: Vec<String>,
    },
    /// An instrument channel's notes that make no sound (keysounds.md §12.6).
    SilentNotes {
        channel: String,
        count: usize,
        kit: bool,
    },
}

impl fmt::Display for Notice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ProjectInsideMapset => write!(f, "the project folder must be outside the mapset"),
            Self::NothingEnabled => write!(f, "no difficulty is enabled for export"),
            Self::MapsetUnreadable { dir, detail } => {
                write!(f, "cannot read the mapset folder {dir}: {detail}")
            }
            Self::NotADifficulty { file } => {
                write!(f, "{file} is not a readable difficulty in the mapset")
            }
            Self::NotUtf8 { file } => write!(f, "{file}: not valid UTF-8"),
            Self::NoFormatHeader { file } => write!(f, "{file}: missing osu! file format header"),
            Self::UnsupportedMode { file } => write!(
                f,
                "{file}: only osu!standard and catch difficulties can be exported (D-04)"
            ),
            Self::SliderBodiesNeedV14 { file } => write!(
                f,
                "{file}: slider body overrides require the v14 beatmap format"
            ),
            Self::FileFailed { file, detail } => write!(f, "{file}: {detail}"),
            Self::BaseHasNoHits => write!(
                f,
                "the base layer has no hits, so there is no hitsound difficulty to write"
            ),
            Self::BaseFileForeign { file } => write!(
                f,
                "{file} already exists in the mapset and was not written by hitsounds-rs. Rename or remove it to write the base hitsound difficulty"
            ),
            Self::NoBaseTemplate => write!(
                f,
                "the mapset has no readable difficulty to base the hitsound difficulty on"
            ),
            Self::ReadBackFailed { file } => {
                write!(f, "{file}: the written difficulty could not be read back")
            }
            Self::SliderInterference { file, time } => write!(
                f,
                "{file}: slider changes interfere with the hit at {time} ms"
            ),
            Self::VerificationFailed { file, time } => write!(
                f,
                "{file}: verification failed at {time} ms: the written hit does not resolve to the intended sounds"
            ),
            Self::MoreVerificationFailures { file, count } => {
                write!(f, "{file}: ...and {count} more verification failures")
            }
            Self::TimingConflict { file, time } => {
                write!(
                    f,
                    "{file}: neighboring timing changes conflict at {time} ms"
                )
            }
            Self::TickMismatch { file, time } => write!(
                f,
                "{file}: custom tick at {time} ms did not resolve to its assigned sample"
            ),
            Self::SliderBodyMismatch { file, time, reason } => write!(
                f,
                "{file}: custom slider body at {time} ms did not resolve to its assigned sample ({reason})"
            ),
            Self::ForeignSample { file } => write!(
                f,
                "{file} already exists in the mapset and was not written by hitsounds-rs"
            ),
            Self::ManifestReadFailed { path, detail } => {
                write!(f, "could not read {path}: {detail}")
            }
            Self::ManifestInvalid { path, detail } => {
                write!(f, "export manifest {path} is unreadable: {detail}")
            }
            Self::UsageUnknown { file } => write!(
                f,
                "Could not read {file} to determine sample usage. Existing indices are preserved."
            ),
            Self::BodiesNeedDirect { file } => write!(
                f,
                "{file}: hitsound-only circles carry edge and tick hitsounds. Slider body settings apply to direct export."
            ),
            Self::TakeOverAffectsOthers => write!(
                f,
                "taking over the mapset's sample files can change difficulties that are not enabled for export"
            ),
            Self::ForeignHitsounds { count, indices } => {
                let numbers: Vec<String> = indices.iter().map(u32::to_string).collect();
                write!(
                    f,
                    "the mapset has {count} hitsound files hitsounds-rs did not write; their index numbers ({}) are avoided. \
                     Files no difficulty uses any more must be removed before ranking, or turn on \"take over existing sample files\"",
                    numbers.join(", ")
                )
            }
            Self::LatePeaks { files } => write!(
                f,
                "{} sample file(s) reach their impact later than 5 ms (RC): {}",
                files.len(),
                files.join(", ")
            ),
            Self::SilentNotes {
                channel,
                count,
                kit,
            } => {
                let (notes, make) = if *count == 1 {
                    ("note", "makes")
                } else {
                    ("notes", "make")
                };
                if *kit {
                    write!(
                        f,
                        "{channel}: {count} {notes} on keys its kit has no sample for {make} no sound"
                    )
                } else {
                    write!(
                        f,
                        "{channel}: {count} {notes} with no kit or SoundFont chosen {make} no sound"
                    )
                }
            }
        }
    }
}

/// Serialized as its English text, as the plan's lists were before they had structure.
impl Serialize for Notice {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}
