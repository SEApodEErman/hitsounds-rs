//! Channels: DAW-style tracks, one osu! sample slot each.

use crate::Ms;
use crate::instrument::{ChannelKind, InstrumentSource, Note, NoteKey};
use osu_format::{Hitsound, SampleSet};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// One channel of the starter drum kit (D-155): a name and its osu! slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StarterChannel {
    pub name: &'static str,
    pub sample_set: SampleSet,
    pub hitsound: Hitsound,
}

/// The four starter channels of a new project, in rack order (D-155).
pub fn starter_drum_kit() -> [StarterChannel; 4] {
    [
        StarterChannel {
            name: "Kick",
            sample_set: SampleSet::Drum,
            hitsound: Hitsound::Normal,
        },
        StarterChannel {
            name: "Snare",
            sample_set: SampleSet::Normal,
            hitsound: Hitsound::Clap,
        },
        StarterChannel {
            name: "Hat",
            sample_set: SampleSet::Soft,
            hitsound: Hitsound::Whistle,
        },
        StarterChannel {
            name: "Finish",
            sample_set: SampleSet::Soft,
            hitsound: Hitsound::Finish,
        },
    ]
}

const KICK_WORDS: &[&str] = &["kick", "bd", "bassdrum", "subkick"];
const SNARE_WORDS: &[&str] = &["snare", "sd", "clap", "rim", "rimshot", "sidestick", "snap"];
const HAT_WORDS: &[&str] = &[
    "hat",
    "hihat",
    "hh",
    "oh",
    "ch",
    "ride",
    "shaker",
    "tamb",
    "tambourine",
    "bell",
    "triangle",
    "cowbell",
    "tick",
    "woodblock",
];
const FINISH_WORDS: &[&str] = &[
    "crash", "cymbal", "cym", "finish", "fin", "splash", "china", "rev", "reverse", "gong", "swell",
];

/// Splits a name into lowercase ASCII tokens on non-alphanumeric characters, camelCase
/// humps (`HiHat` -> `hi`, `hat`; `HHClosed` -> `hh`, `closed`) and letter/digit
/// changes (`snare01` -> `snare`, `01`).
fn name_tokens(name: &str) -> Vec<String> {
    let chars: Vec<char> = name.chars().collect();
    let mut tokens = Vec::new();
    let mut current = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if !c.is_ascii_alphanumeric() {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current).to_ascii_lowercase());
            }
            continue;
        }
        if let Some(prev) = current.chars().last() {
            let next_lower = chars.get(i + 1).is_some_and(char::is_ascii_lowercase);
            let boundary = (prev.is_ascii_lowercase() && c.is_ascii_uppercase())
                || (prev.is_ascii_digit() != c.is_ascii_digit())
                || (prev.is_ascii_uppercase() && c.is_ascii_uppercase() && next_lower);
            if boundary {
                tokens.push(std::mem::take(&mut current).to_ascii_lowercase());
            }
        }
        current.push(c);
    }
    if !current.is_empty() {
        tokens.push(current.to_ascii_lowercase());
    }
    tokens
}

/// Whether `token` is `word`, or its plural (`kicks`, `crashes`).
fn is_word(token: &str, word: &str) -> bool {
    token == word
        || (token.len() > word.len()
            && token.starts_with(word)
            && matches!(&token[word.len()..], "s" | "es"))
}

/// The slot of the first category (kick, snare, hat, finish) whose words appear among
/// the tokens or among two neighbouring tokens joined (`bass drum` -> `bassdrum`).
fn slot_from_tokens(tokens: &[String]) -> Option<(SampleSet, Hitsound)> {
    let joined: Vec<String> = tokens
        .windows(2)
        .map(|w| format!("{}{}", w[0], w[1]))
        .collect();
    let has = |words: &[&str]| {
        tokens
            .iter()
            .chain(&joined)
            .any(|t| words.iter().any(|w| is_word(t, w)))
    };
    if has(KICK_WORDS) {
        Some((SampleSet::Drum, Hitsound::Normal))
    } else if has(SNARE_WORDS) {
        Some((SampleSet::Normal, Hitsound::Clap))
    } else if has(HAT_WORDS) {
        Some((SampleSet::Soft, Hitsound::Whistle))
    } else if has(FINISH_WORDS) {
        Some((SampleSet::Soft, Hitsound::Finish))
    } else {
        None
    }
}

/// Guesses the osu! slot for a new sample channel from a file name (D-156): the file
/// stem's tokens first, then the immediate parent folder's, case-insensitively. Anything
/// unrecognised is `Normal` / `Normal`. Pure: it reads the path text and never the disk.
pub fn infer_slot(path: &Path) -> (SampleSet, Hitsound) {
    let tokens_of = |s: Option<&std::ffi::OsStr>| {
        s.map(|s| name_tokens(&s.to_string_lossy()))
            .unwrap_or_default()
    };
    slot_from_tokens(&tokens_of(path.file_stem()))
        .or_else(|| slot_from_tokens(&tokens_of(path.parent().and_then(Path::file_name))))
        .unwrap_or((SampleSet::Normal, Hitsound::Normal))
}

/// Stable identifier; never reused within a project so overrides stay valid.
pub type ChannelId = u32;

/// The heights a channel's row may take in the editor, in points (D-176). The low end
/// is the default row, which the rack's controls need; the high end is four rows.
pub const ROW_HEIGHTS: std::ops::RangeInclusive<u16> = 30..=120;

/// What a channel does at a moment it shares with a higher channel (D-178). On its own
/// it always plays its own slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stacked {
    /// The hierarchy merge (D-09): its sound plays as its own hitsound, in the set of
    /// the highest channel of its kind.
    #[default]
    Keep,
    /// It stays silent: the higher channels play alone.
    Drop,
    /// Its audio is mixed into the highest channel's sample, in that channel's slot, so
    /// it sets no hitsound of its own there.
    Mix,
}

impl Stacked {
    pub const ALL: [Self; 3] = [Self::Keep, Self::Drop, Self::Mix];

    pub fn is_keep(&self) -> bool {
        *self == Self::Keep
    }
}

/// Where a channel's audio comes from.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SampleSource {
    /// The osu! default sound for this channel's sample set + hitsound, taken from
    /// the user's skin folder (decision D-30). Exports need no file for this.
    SkinDefault,
    /// A custom sample, path relative to the project directory (or absolute).
    File { path: PathBuf },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Channel {
    pub id: ChannelId,
    pub name: String,
    /// `#rrggbb`
    pub color: String,
    /// Normal / Soft / Drum. `Auto` is not valid for a channel.
    pub sample_set: SampleSet,
    pub hitsound: Hitsound,
    pub sample: SampleSource,
    /// Linear gain 0.0..=1.0, mapped to osu! volume on export.
    pub volume: f32,
    /// How a sample file is shaped before mixing (D-203): gain past 100 %, trim,
    /// fades and speed. Only used with [`SampleSource::File`].
    #[serde(default, skip_serializing_if = "crate::SampleFx::is_default")]
    pub sample_fx: crate::SampleFx,
    /// What it does at a moment it shares with a higher channel (D-178).
    #[serde(default, skip_serializing_if = "Stacked::is_keep")]
    pub stacked: Stacked,
    /// Its level over time, in percent of `volume` (D-179): a mix ratio that changes
    /// its share inside mixes. Empty is 100 % throughout. The greenline volume still
    /// follows the master envelope (D-44).
    #[serde(default, skip_serializing_if = "crate::VolumeEnvelope::is_empty")]
    pub level: crate::VolumeEnvelope,
    /// Monitoring only - never affects export (decision D-14a).
    #[serde(default)]
    pub muted: bool,
    /// Monitoring only - never affects export (decision D-14a).
    #[serde(default)]
    pub solo: bool,
    /// Base-layer event times, sorted and unique. On an instrument channel these are
    /// the distinct note times, the *moments* (D-96).
    #[serde(default)]
    pub events: Vec<Ms>,
    /// Format 1 files have no kind: every channel there is a sample channel (D-105).
    #[serde(default)]
    pub kind: ChannelKind,
    /// The sound source of an instrument channel; `None` until one is chosen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instrument: Option<InstrumentSource>,
    /// An instrument channel's notes, sorted by time, then key; unique per time and key.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<Note>,
    /// The row's height in the editor, in points, within [`ROW_HEIGHTS`]; `None` is the
    /// default row (D-176). Layout only: it never affects export.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row_height: Option<u16>,
    /// The group whose folder the channel sits in (D-177). Layout only: priority is
    /// still the channel order, and a group's members are always neighbours in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<crate::GroupId>,
}

impl Channel {
    pub fn new(
        id: ChannelId,
        name: impl Into<String>,
        sample_set: SampleSet,
        hitsound: Hitsound,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            color: "#8899aa".into(),
            sample_set,
            hitsound,
            sample: SampleSource::SkinDefault,
            volume: 1.0,
            sample_fx: crate::SampleFx::default(),
            stacked: Stacked::Keep,
            level: crate::VolumeEnvelope::default(),
            muted: false,
            solo: false,
            events: Vec::new(),
            kind: ChannelKind::Sample,
            instrument: None,
            notes: Vec::new(),
            row_height: None,
            group: None,
        }
    }

    /// A new instrument channel starts on Soft hitwhistle (OQ-13, D-96).
    pub fn instrument(
        id: ChannelId,
        name: impl Into<String>,
        source: Option<InstrumentSource>,
    ) -> Self {
        Self {
            kind: ChannelKind::Instrument,
            instrument: source,
            ..Self::new(id, name, SampleSet::Soft, Hitsound::Whistle)
        }
    }

    pub fn is_instrument(&self) -> bool {
        self.kind == ChannelKind::Instrument
    }

    /// Adds or replaces notes (a note landing on an existing time and key replaces it;
    /// see [`Channel::merge_notes`] to merge instead) and updates the moments.
    pub fn add_notes(&mut self, notes: impl IntoIterator<Item = Note>) {
        for note in notes {
            let note = note.normalized();
            match self.notes.binary_search_by_key(&note.id(), Note::id) {
                Ok(i) => self.notes[i] = note,
                Err(i) => self.notes.insert(i, note),
            }
        }
        self.sync_moments();
    }

    /// Like [`Channel::add_notes`], but a note landing on an existing one merges with
    /// it instead of replacing it (import and grouping, D-102, D-103).
    pub fn merge_notes(&mut self, notes: impl IntoIterator<Item = Note>) {
        for note in notes {
            let note = note.normalized();
            match self.notes.binary_search_by_key(&note.id(), Note::id) {
                Ok(i) => self.notes[i].merge(&note),
                Err(i) => self.notes.insert(i, note),
            }
        }
        self.sync_moments();
    }

    /// Removes the notes with these identities and returns them, in note order.
    pub fn take_notes(&mut self, ids: &[NoteKey]) -> Vec<Note> {
        let ids: std::collections::BTreeSet<NoteKey> = ids.iter().copied().collect();
        let (taken, kept) = std::mem::take(&mut self.notes)
            .into_iter()
            .partition(|n| ids.contains(&n.id()));
        self.notes = kept;
        self.sync_moments();
        taken
    }

    /// Removes every note starting at one of `times` and returns them.
    pub fn take_moments(&mut self, times: &[Ms]) -> Vec<Note> {
        let ids: Vec<NoteKey> = self
            .notes
            .iter()
            .filter(|n| times.contains(&n.time))
            .map(Note::id)
            .collect();
        self.take_notes(&ids)
    }

    pub fn note(&self, id: NoteKey) -> Option<&Note> {
        self.notes
            .binary_search_by_key(&id, Note::id)
            .ok()
            .map(|i| &self.notes[i])
    }

    /// The notes of one moment.
    pub fn notes_at(&self, time: Ms) -> &[Note] {
        let start = self.notes.partition_point(|n| n.time < time);
        let end = self.notes.partition_point(|n| n.time <= time);
        &self.notes[start..end]
    }

    /// Resets an instrument channel's moments to its distinct note times (D-96). A
    /// sample channel's events are its own and stay as they are.
    pub fn sync_moments(&mut self) {
        if self.is_instrument() {
            self.events = self.notes.iter().map(|n| n.time).collect();
            self.events.dedup();
        }
    }

    /// The events invariant (D-96): an instrument channel's moments are exactly its
    /// distinct note times, its notes are sorted and unique, and a sample channel has
    /// no notes.
    pub fn moments_in_sync(&self) -> bool {
        let sorted = self.notes.windows(2).all(|w| w[0].id() < w[1].id());
        if !self.is_instrument() {
            return self.notes.is_empty();
        }
        let mut times: Vec<Ms> = self.notes.iter().map(|n| n.time).collect();
        times.dedup();
        sorted && times == self.events
    }

    /// Inserts an event, keeping `events` sorted and unique. Returns false if present.
    pub fn add_event(&mut self, time: Ms) -> bool {
        match self.events.binary_search(&time) {
            Ok(_) => false,
            Err(pos) => {
                self.events.insert(pos, time);
                true
            }
        }
    }

    pub fn remove_event(&mut self, time: Ms) -> bool {
        match self.events.binary_search(&time) {
            Ok(pos) => {
                self.events.remove(pos);
                true
            }
            Err(_) => false,
        }
    }

    /// The channel's linear gain at `time` (ms): its volume times its level curve
    /// (D-179), read 5 ms ahead as stable reads a hit's greenline (D-171).
    pub fn gain_at(&self, time: Ms) -> f32 {
        if self.level.is_empty() {
            return self.volume;
        }
        let at = f64::from(time) + osu_format::timing::HITSOUND_LOOKAHEAD_MS;
        self.volume * (self.level.at(at) / 100.0) as f32
    }

    /// `soft-hitclap`-style label for UI and diagnostics.
    pub fn slot_label(&self) -> String {
        osu_format::sample::sample_file_stem(self.sample_set, self.hitsound, 1)
            .unwrap_or_else(|| "auto".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KICK: (SampleSet, Hitsound) = (SampleSet::Drum, Hitsound::Normal);
    const SNARE: (SampleSet, Hitsound) = (SampleSet::Normal, Hitsound::Clap);
    const HAT: (SampleSet, Hitsound) = (SampleSet::Soft, Hitsound::Whistle);
    const FINISH: (SampleSet, Hitsound) = (SampleSet::Soft, Hitsound::Finish);
    const FALLBACK: (SampleSet, Hitsound) = (SampleSet::Normal, Hitsound::Normal);

    fn slot(path: &str) -> (SampleSet, Hitsound) {
        infer_slot(Path::new(path))
    }

    #[test]
    fn starter_kit_has_four_distinct_slots() {
        let kit = starter_drum_kit();
        let slots: Vec<_> = kit
            .iter()
            .map(|c| (c.name, c.sample_set, c.hitsound))
            .collect();
        assert_eq!(
            slots,
            vec![
                ("Kick", SampleSet::Drum, Hitsound::Normal),
                ("Snare", SampleSet::Normal, Hitsound::Clap),
                ("Hat", SampleSet::Soft, Hitsound::Whistle),
                ("Finish", SampleSet::Soft, Hitsound::Finish),
            ]
        );
    }

    #[test]
    fn infers_each_category_from_the_stem() {
        for name in [
            "kick.wav",
            "BD.wav",
            "bassdrum.wav",
            "SubKick.wav",
            "Bass Drum.wav",
        ] {
            assert_eq!(slot(name), KICK, "{name}");
        }
        for name in [
            "snare.wav",
            "SD.wav",
            "clap.wav",
            "rim.wav",
            "rimshot.wav",
            "sidestick.wav",
            "snap.wav",
        ] {
            assert_eq!(slot(name), SNARE, "{name}");
        }
        for name in [
            "hat.wav",
            "hihat.wav",
            "hh.wav",
            "oh.wav",
            "ch.wav",
            "ride.wav",
            "shaker.wav",
            "tamb.wav",
            "tambourine.wav",
            "bell.wav",
            "triangle.wav",
            "cowbell.wav",
            "tick.wav",
            "woodblock.wav",
        ] {
            assert_eq!(slot(name), HAT, "{name}");
        }
        for name in [
            "crash.wav",
            "cymbal.wav",
            "cym.wav",
            "finish.wav",
            "fin.wav",
            "splash.wav",
            "china.wav",
            "rev.wav",
            "reverse.wav",
            "gong.wav",
            "swell.wav",
        ] {
            assert_eq!(slot(name), FINISH, "{name}");
        }
    }

    #[test]
    fn handles_case_separators_camel_case_and_digits() {
        assert_eq!(slot("KICK.WAV"), KICK);
        assert_eq!(slot("my_kick_01.wav"), KICK);
        assert_eq!(slot("my-kick.wav"), KICK);
        assert_eq!(slot("snare01.wav"), SNARE);
        assert_eq!(slot("Snare_2.ogg"), SNARE);
        assert_eq!(slot("SnareDrum.wav"), SNARE);
        assert_eq!(slot("HiHat.wav"), HAT);
        assert_eq!(slot("HHClosed.wav"), HAT);
        assert_eq!(slot("OpenHat03.wav"), HAT);
        assert_eq!(slot("CrashCymbal1.wav"), FINISH);
        assert_eq!(slot("kick2.wav"), KICK);
        assert_eq!(slot("kick.01.wav"), KICK);
    }

    #[test]
    fn tokens_do_not_match_inside_longer_words() {
        // "ticket" must not read as "tick"; "finale" must not read as "fin".
        assert_eq!(slot("ticket.wav"), FALLBACK);
        assert_eq!(slot("finale.wav"), FALLBACK);
        assert_eq!(slot("snarl.wav"), FALLBACK);
    }

    #[test]
    fn category_priority_follows_the_spec_order() {
        assert_eq!(slot("kick_snare.wav"), KICK);
        assert_eq!(slot("snare_hat.wav"), SNARE);
        assert_eq!(slot("hat_crash.wav"), HAT);
    }

    #[test]
    fn falls_back_to_the_parent_folder() {
        assert_eq!(slot("Kicks/01.wav"), KICK);
        assert_eq!(slot("Pack/Snares/take_3.wav"), SNARE);
        assert_eq!(slot("Pack/Hats/a.wav"), HAT);
        assert_eq!(slot("drums/Crashes/a.wav"), FINISH);
        assert_eq!(slot("C:/Library/Claps/12.wav"), SNARE);
    }

    #[test]
    fn stem_wins_over_the_parent_folder() {
        assert_eq!(slot("Kicks/snare01.wav"), SNARE);
    }

    #[test]
    fn only_the_immediate_parent_counts() {
        assert_eq!(slot("Kicks/Misc/01.wav"), FALLBACK);
    }

    #[test]
    fn unknown_names_fall_back_to_normal_normal() {
        assert_eq!(slot("sample.wav"), FALLBACK);
        assert_eq!(slot("01.wav"), FALLBACK);
        assert_eq!(slot("vocal chop.wav"), FALLBACK);
        assert_eq!(slot(""), FALLBACK);
        assert_eq!(slot("Samples/Misc/x.wav"), FALLBACK);
    }
}
