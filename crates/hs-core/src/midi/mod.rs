//! MIDI import (D-101 to D-104, keysounds.md §12.9 to §12.12): reading a Standard MIDI
//! File into notes and a tempo map, turning them into project times, and grouping,
//! snapping and mapping them onto channels. Pure: it parses bytes it is given and
//! never touches the file system.

pub mod gm;
mod import;
mod link;
mod midi_timing;

pub use import::{
    Dest, ImportItem, ImportOutcome, ImportSettings, Mapping, Snap, Summary, Target, first_note_ms,
    import,
};
pub use link::{MidiLink, Produced, ReloadPlan, reload};
pub use midi_timing::{Anchor, Timing, TimingMode};

use midly::{MetaMessage, MidiMessage, Smf, TrackEventKind};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use thiserror::Error;

/// A note waiting for its note-off: start tick, velocity, bank and program.
type Open = (u64, u8, u16, u8);

/// 120 BPM, the tempo before a file's first tempo event (keysounds.md §12.10).
pub const DEFAULT_TEMPO: u32 = 500_000;

#[derive(Debug, Error, PartialEq)]
pub enum MidiError {
    #[error("this isn't a MIDI file this app can read: {0}")]
    Parse(String),
    #[error("format 2 MIDI files (independent sequences) aren't supported; export format 0 or 1")]
    Format2,
    #[error(
        "this file is timed in SMPTE frames, so map timing can't place its beats; use absolute timing"
    )]
    SmpteMapTiming,
}

/// How the file counts time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Division {
    /// Ticks per quarter note.
    Ticks(u16),
    /// SMPTE frames per second and ticks per frame: ticks convert straight to ms.
    Smpte { fps: f32, per_frame: u8 },
}

/// One note, paired from its note-on and note-off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNote {
    /// 1-based track number.
    pub track: u16,
    /// 1-based MIDI channel; 10 is drums in General MIDI.
    pub channel: u8,
    pub key: u8,
    pub velocity: u8,
    pub start: u64,
    pub end: u64,
    /// Bank (CC 0 × 128 + CC 32) and program in force at the note-on.
    pub bank: u16,
    pub program: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackInfo {
    pub name: String,
    pub notes: usize,
}

/// A parsed MIDI file.
#[derive(Debug, Clone, PartialEq)]
pub struct Midi {
    pub format: u8,
    pub division: Division,
    pub tracks: Vec<TrackInfo>,
    /// Sorted by start, then track, channel and key.
    pub notes: Vec<MidiNote>,
    /// Tempo changes from every track as (tick, µs per quarter note), sorted, starting
    /// at tick 0 (120 BPM until the first event).
    pub tempo: Vec<(u64, u32)>,
    /// Cumulative ms at each tempo change `(tick, ms_at_tick, us_per_quarter)` for O(log T) lookup.
    tempo_ms: Vec<(u64, f64, f64)>,
    /// Time signatures as (tick, numerator, denominator), starting at 4/4 on tick 0.
    pub signatures: Vec<(u64, u8, u8)>,
    /// The last event tick of any track.
    pub end_tick: u64,
}

/// What a group of MIDI notes is imported as: one row of the import tab (keysounds.md
/// keysounds.md §12.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SourceKey {
    /// One drum sound: a key on channel 10, or on a track switched to *Drums*.
    Drum { track: u16, channel: u8, key: u8 },
    /// One instrument: a track, channel, bank and program.
    Instrument {
        track: u16,
        channel: u8,
        bank: u16,
        program: u8,
    },
}

impl SourceKey {
    pub fn is_drum(self) -> bool {
        matches!(self, Self::Drum { .. })
    }

    pub fn track(self) -> u16 {
        match self {
            Self::Drum { track, .. } | Self::Instrument { track, .. } => track,
        }
    }
}

/// A mapping row's facts (keysounds.md §12.9).
#[derive(Debug, Clone, PartialEq)]
pub struct SourceInfo {
    pub key: SourceKey,
    /// The GM drum name, or the track name and GM program.
    pub name: String,
    pub notes: usize,
    pub velocity: (u8, u8),
    pub keys: (u8, u8),
}

impl Midi {
    /// Reads a Standard MIDI File (keysounds.md §12.10). Formats 0 and 1; running status
    /// and note-on with velocity 0 are note-offs; notes pair first in, first out per
    /// track, channel and key; a note never released ends at its track's end.
    pub fn parse(bytes: &[u8]) -> Result<Self, MidiError> {
        let smf = Smf::parse(bytes).map_err(|e| MidiError::Parse(e.to_string()))?;
        let format = match smf.header.format {
            midly::Format::SingleTrack => 0,
            midly::Format::Parallel => 1,
            midly::Format::Sequential => return Err(MidiError::Format2),
        };
        let division = match smf.header.timing {
            midly::Timing::Metrical(ppq) => Division::Ticks(ppq.as_int().max(1)),
            midly::Timing::Timecode(fps, per_frame) => Division::Smpte {
                fps: fps.as_f32(),
                per_frame: per_frame.max(1),
            },
        };
        let mut tempo: BTreeMap<u64, u32> = BTreeMap::new();
        let mut signatures: BTreeMap<u64, (u8, u8)> = BTreeMap::new();
        let mut notes = Vec::new();
        let mut tracks = Vec::new();
        let mut end_tick = 0;
        for (index, events) in smf.tracks.iter().enumerate() {
            let track = u16::try_from(index + 1).unwrap_or(u16::MAX);
            let mut name = String::new();
            let mut tick: u64 = 0;
            // Per channel: bank MSB, LSB and program. Per (channel, key): open notes.
            let mut banks: HashMap<u8, (u8, u8, u8)> = HashMap::new();
            let mut open: HashMap<(u8, u8), VecDeque<Open>> = HashMap::new();
            let first = notes.len();
            for event in events {
                tick += u64::from(event.delta.as_int());
                match event.kind {
                    TrackEventKind::Meta(MetaMessage::TrackName(bytes)) if name.is_empty() => {
                        name = String::from_utf8_lossy(bytes).trim().to_owned();
                    }
                    TrackEventKind::Meta(MetaMessage::Tempo(us)) => {
                        tempo.insert(tick, us.as_int().max(1));
                    }
                    TrackEventKind::Meta(MetaMessage::TimeSignature(num, den, ..)) => {
                        let den = 1_u8.checked_shl(u32::from(den)).unwrap_or(4);
                        signatures.insert(tick, (num.max(1), den));
                    }
                    TrackEventKind::Midi { channel, message } => {
                        let channel = channel.as_int() + 1;
                        let state = banks.entry(channel).or_insert((0, 0, 0));
                        match message {
                            MidiMessage::Controller { controller, value } => {
                                match controller.as_int() {
                                    0 => state.0 = value.as_int(),
                                    32 => state.1 = value.as_int(),
                                    _ => {}
                                }
                            }
                            MidiMessage::ProgramChange { program } => state.2 = program.as_int(),
                            MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => {
                                let bank = u16::from(state.0) * 128 + u16::from(state.1);
                                open.entry((channel, key.as_int())).or_default().push_back((
                                    tick,
                                    vel.as_int(),
                                    bank,
                                    state.2,
                                ));
                            }
                            MidiMessage::NoteOn { key, .. } | MidiMessage::NoteOff { key, .. } => {
                                if let Some((start, velocity, bank, program)) = open
                                    .get_mut(&(channel, key.as_int()))
                                    .and_then(VecDeque::pop_front)
                                {
                                    notes.push(MidiNote {
                                        track,
                                        channel,
                                        key: key.as_int(),
                                        velocity,
                                        start,
                                        end: tick,
                                        bank,
                                        program,
                                    });
                                }
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
            // Notes never released end with their track (keysounds.md §12.10).
            for ((channel, key), starts) in open {
                for (start, velocity, bank, program) in starts {
                    notes.push(MidiNote {
                        track,
                        channel,
                        key,
                        velocity,
                        start,
                        end: tick,
                        bank,
                        program,
                    });
                }
            }
            end_tick = end_tick.max(tick);
            tracks.push(TrackInfo {
                name,
                notes: notes.len() - first,
            });
        }
        notes.sort_by_key(|n| (n.start, n.track, n.channel, n.key, n.end));
        let mut tempo: Vec<(u64, u32)> = tempo.into_iter().collect();
        if tempo.first().is_none_or(|&(tick, _)| tick > 0) {
            tempo.insert(0, (0, DEFAULT_TEMPO));
        }
        let mut signatures: Vec<(u64, u8, u8)> = signatures
            .into_iter()
            .map(|(t, (n, d))| (t, n, d))
            .collect();
        if signatures.first().is_none_or(|&(tick, ..)| tick > 0) {
            signatures.insert(0, (0, 4, 4));
        }
        let tempo_ms = match division {
            Division::Ticks(ppq) => {
                let ppq = f64::from(ppq);
                let mut acc = Vec::with_capacity(tempo.len());
                let mut ms = 0.0;
                let mut prev_tick = 0_u64;
                let mut prev_us = f64::from(DEFAULT_TEMPO);
                for &(change, us) in &tempo {
                    ms += (change.saturating_sub(prev_tick)) as f64 * prev_us / ppq / 1000.0;
                    prev_tick = change;
                    prev_us = f64::from(us);
                    acc.push((change, ms, prev_us));
                }
                acc
            }
            Division::Smpte { .. } => Vec::new(),
        };
        Ok(Self {
            format,
            division,
            tracks,
            notes,
            tempo,
            tempo_ms,
            signatures,
            end_tick,
        })
    }

    /// A tick's time in ms from the start of the file, through the tempo map.
    pub fn ms(&self, tick: u64) -> f64 {
        match self.division {
            Division::Smpte { fps, per_frame } => {
                tick as f64 * 1000.0 / (f64::from(fps) * f64::from(per_frame))
            }
            Division::Ticks(ppq) => {
                let ppq = f64::from(ppq);
                let idx = self
                    .tempo_ms
                    .partition_point(|&(change, _, _)| change <= tick)
                    .saturating_sub(1);
                match self.tempo_ms.get(idx) {
                    Some(&(at, ms, us)) => {
                        ms + (tick.saturating_sub(at)) as f64 * us / ppq / 1000.0
                    }
                    None => tick as f64 * f64::from(DEFAULT_TEMPO) / ppq / 1000.0,
                }
            }
        }
    }

    /// A tick in quarter notes; `None` for SMPTE files.
    pub fn quarters(&self, tick: u64) -> Option<f64> {
        match self.division {
            Division::Ticks(ppq) => Some(tick as f64 / f64::from(ppq)),
            Division::Smpte { .. } => None,
        }
    }

    /// The tick of a bar and beat (both 1-based), counted through the file's time
    /// signatures; the beat unit is the signature's denominator. `None` for SMPTE.
    pub fn tick_of(&self, bar: u32, beat: u32) -> Option<u64> {
        let Division::Ticks(ppq) = self.division else {
            return None;
        };
        let beat_ticks = |den: u8| f64::from(ppq) * 4.0 / f64::from(den.max(1));
        let mut bar_start = 0_u64;
        let mut current = 1_u32;
        let (mut num, mut den) = (4_u8, 4_u8);
        for (i, &(tick, n, d)) in self.signatures.iter().enumerate() {
            if i > 0 {
                // Bars of the old signature up to this change (rounded up: a change
                // mid-bar starts a new bar).
                let per_bar = (beat_ticks(den) * f64::from(num.max(1))).max(1.0);
                let bars = ((tick.saturating_sub(bar_start)) as f64 / per_bar - 1e-9)
                    .ceil()
                    .max(0.0) as u64;
                if u64::from(current) + bars > u64::from(bar) {
                    break;
                }
                current = current.saturating_add(u32::try_from(bars).unwrap_or(u32::MAX));
                bar_start = tick;
            }
            (num, den) = (n, d);
        }
        let bt = beat_ticks(den);
        let per_bar = bt * f64::from(num.max(1));
        let offset = (f64::from(bar.saturating_sub(current)) * per_bar
            + f64::from(beat.saturating_sub(1)) * bt)
            .round() as u64;
        Some(bar_start.saturating_add(offset))
    }

    /// The file's length in ms.
    pub fn length_ms(&self) -> f64 {
        self.ms(self.end_tick)
    }

    /// Which row a note belongs to. Channel 10, and tracks switched to *Drums*, are
    /// drums by key; everything else is an instrument by track, channel and program.
    pub fn source(note: &MidiNote, drum_tracks: &BTreeSet<u16>) -> SourceKey {
        if note.channel == gm::DRUM_CHANNEL || drum_tracks.contains(&note.track) {
            SourceKey::Drum {
                track: note.track,
                channel: note.channel,
                key: note.key,
            }
        } else {
            SourceKey::Instrument {
                track: note.track,
                channel: note.channel,
                bank: note.bank,
                program: note.program,
            }
        }
    }

    /// The mapping rows (keysounds.md §12.9): drum sources by key, then instruments, in
    /// file order.
    pub fn sources(&self, drum_tracks: &BTreeSet<u16>) -> Vec<SourceInfo> {
        let mut rows: BTreeMap<SourceKey, SourceInfo> = BTreeMap::new();
        for note in &self.notes {
            let key = Self::source(note, drum_tracks);
            let row = rows.entry(key).or_insert_with(|| SourceInfo {
                key,
                name: self.source_name(key),
                notes: 0,
                velocity: (note.velocity, note.velocity),
                keys: (note.key, note.key),
            });
            row.notes += 1;
            row.velocity = (
                row.velocity.0.min(note.velocity),
                row.velocity.1.max(note.velocity),
            );
            row.keys = (row.keys.0.min(note.key), row.keys.1.max(note.key));
        }
        let mut rows: Vec<SourceInfo> = rows.into_values().collect();
        rows.sort_by_key(|row| match row.key {
            SourceKey::Drum { track, key, .. } => (0, track, u16::from(key)),
            SourceKey::Instrument { track, channel, .. } => (1, track, u16::from(channel)),
        });
        rows
    }

    fn source_name(&self, key: SourceKey) -> String {
        let track = |t: u16| {
            self.tracks
                .get(usize::from(t).saturating_sub(1))
                .map(|info| info.name.as_str())
                .filter(|name| !name.is_empty())
                .map_or_else(|| format!("Track {t}"), str::to_owned)
        };
        match key {
            SourceKey::Drum { key, .. } => {
                gm::drum_name(key).map_or_else(|| format!("Drum key {key}"), str::to_owned)
            }
            SourceKey::Instrument {
                track: t, program, ..
            } => {
                format!("{} · {}", track(t), gm::program_name(program))
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
