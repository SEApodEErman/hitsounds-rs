//! Warnings a session or the app settings raise for the Warnings dialog.
//!
//! Structured so the interface can say each one in the user's language (D-48, D-153).
//! [`std::fmt::Display`] gives the English text, for tests and logs. Low-level details
//! (I/O, decoder and parser errors) stay as text in `detail`.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// A difficulty in a mode other than standard or catch (D-04).
    SkippedMode {
        file: String,
    },
    DiffUnreadable {
        file: String,
        detail: String,
    },
    /// A difficulty's redlines differ from the reference difficulty's.
    DifferentTiming {
        diff: String,
        reference: String,
    },
    DifferentAudio {
        diff: String,
        reference: String,
    },
    /// The audio device could not be opened.
    AudioOutput {
        detail: String,
    },
    /// The reference difficulty names no audio file that can be read.
    NoAudioFilename,
    /// The song or the drum stem could not be decoded.
    TrackFailed {
        stem: bool,
        detail: String,
    },
    /// The song and the drum stem differ in length, in milliseconds.
    LengthDiffers {
        ms: u32,
    },
    LiveSyncUnavailable {
        detail: String,
    },
    /// The song changed since the drum stem was separated from it (D-73).
    StemSongChanged,
    /// The stem came from an older decode with frames missing (D-111).
    StemDrifted,
    /// A project difficulty is missing from the mapset folder.
    MissingDiff {
        diff: String,
    },
    /// Notes need keys their kit folder no longer has (D-99).
    UnavailableKeys {
        channel: String,
        count: usize,
    },
    /// A linked MIDI file on a network location the user hasn't chosen (D-127).
    UntrustedLink {
        path: String,
    },
    LinkMissing {
        name: String,
    },
    /// A linked MIDI file failed to reload.
    LinkFailed {
        detail: String,
    },
    /// `settings.json` was unreadable and has been reset.
    SettingsReset {
        detail: String,
    },
    SettingsUnreadable {
        detail: String,
    },
    /// The export went through but the project, with its new index schema, didn't save.
    SchemaNotSaved {
        detail: String,
    },
    /// Already a sentence: a render, copy or save error from below.
    Other(String),
}

impl fmt::Display for Notice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SkippedMode { file } => {
                write!(f, "Skipped {file} (only standard and catch are supported).")
            }
            Self::DiffUnreadable { file, detail } => write!(f, "Could not read {file}: {detail}"),
            Self::DifferentTiming { diff, reference } => write!(
                f,
                "{diff} has different timing. The base layer uses {reference}'s redlines."
            ),
            Self::DifferentAudio { diff, reference } => write!(
                f,
                "{diff} uses a different audio file. Monitoring uses {reference}'s song."
            ),
            Self::AudioOutput { detail } => {
                write!(f, "No sound: {detail}. Reopen the project to try again.")
            }
            Self::NoAudioFilename => write!(
                f,
                "The reference difficulty has no readable AudioFilename. Hitsound preview can play on its own."
            ),
            Self::TrackFailed { stem, detail } => {
                let label = if *stem { "Stem" } else { "Song" };
                write!(f, "{label}: {detail}")
            }
            Self::LengthDiffers { ms } => write!(
                f,
                "The song and stem differ in length by {ms} ms. Check that the stem is aligned."
            ),
            Self::LiveSyncUnavailable { detail } => write!(
                f,
                "Live sync unavailable: {detail}. Use Refresh mapset to rescan."
            ),
            Self::StemSongChanged => write!(
                f,
                "The song changed since the drum stem was separated from it. Separate it again in Project settings."
            ),
            Self::StemDrifted => write!(
                f,
                "The drum stem is not the song's length: an older build decoded the song with frames missing, so the stem drifts from it. Separate it again in Project settings."
            ),
            Self::MissingDiff { diff } => write!(
                f,
                "{diff} is missing or unreadable. Refresh after restoring it, or remove it from the project on its Difficulty panel or the Export page."
            ),
            Self::UnavailableKeys { channel, count } => write!(
                f,
                "{channel}: {count} {} keys the kit folder no longer has. Choose the kit again from the channel menu.",
                if *count == 1 {
                    "note needs"
                } else {
                    "notes need"
                }
            ),
            Self::UntrustedLink { path } => f.write_str(&hs_core::paths::untrusted_message(
                std::path::Path::new(path),
            )),
            Self::LinkMissing { name } => write!(
                f,
                "{name} is missing. Its link is kept; Unlink it in the File menu if it's gone for good."
            ),
            Self::LinkFailed { detail } => {
                write!(f, "{detail}. It's tried again when the file changes.")
            }
            Self::SettingsReset { detail } => write!(
                f,
                "App settings were unreadable and have been reset: {detail}"
            ),
            Self::SettingsUnreadable { detail } => {
                write!(f, "App settings could not be read: {detail}")
            }
            Self::SchemaNotSaved { detail } => write!(
                f,
                "Export succeeded. The index schema still needs to be saved: {detail}"
            ),
            Self::Other(text) => f.write_str(text),
        }
    }
}

impl Notice {
    /// Whether the English text mentions `needle`, for tests.
    pub fn contains(&self, needle: &str) -> bool {
        self.to_string().contains(needle)
    }
}

/// Serialized as its English text, as the warnings were before they had structure.
impl serde::Serialize for Notice {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}
