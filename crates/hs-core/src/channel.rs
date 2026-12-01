//! Channels: DAW-style tracks, one osu! sample slot each.

use crate::Ms;
use crate::instrument::{ChannelKind, InstrumentSource, Note, NoteKey};
use osu_format::{Hitsound, SampleSet};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Stable identifier; never reused within a project so overrides stay valid.
pub type ChannelId = u32;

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
}

impl Channel {
    pub fn new(id: ChannelId, name: impl Into<String>, sample_set: SampleSet, hitsound: Hitsound) -> Self {
        Self {
            id,
            name: name.into(),
            color: "#8899aa".into(),
            sample_set,
            hitsound,
            sample: SampleSource::SkinDefault,
            volume: 1.0,
            muted: false,
            solo: false,
            events: Vec::new(),
            kind: ChannelKind::Sample,
            instrument: None,
            notes: Vec::new(),
        }
    }

    /// A new instrument channel starts on Soft hitwhistle (OQ-13, D-96).
    pub fn instrument(id: ChannelId, name: impl Into<String>, source: Option<InstrumentSource>) -> Self {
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
        let (taken, kept) = std::mem::take(&mut self.notes).into_iter().partition(|n| ids.contains(&n.id()));
        self.notes = kept;
        self.sync_moments();
        taken
    }

    /// Removes every note starting at one of `times` and returns them.
    pub fn take_moments(&mut self, times: &[Ms]) -> Vec<Note> {
        let ids: Vec<NoteKey> = self.notes.iter().filter(|n| times.contains(&n.time)).map(Note::id).collect();
        self.take_notes(&ids)
    }

    pub fn note(&self, id: NoteKey) -> Option<&Note> {
        self.notes.binary_search_by_key(&id, Note::id).ok().map(|i| &self.notes[i])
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

    /// `soft-hitclap`-style label for UI and diagnostics.
    pub fn slot_label(&self) -> String {
        osu_format::sample::sample_file_stem(self.sample_set, self.hitsound, 1).unwrap_or_else(|| "auto".into())
    }
}
