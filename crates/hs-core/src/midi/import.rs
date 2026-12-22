//! The import pipeline (keysounds.md §12.10, §12.11): parse → ms → offset → group → snap
//! → round → merge duplicates. Times stay `f64` until rounding.

use super::{Midi, MidiError, SourceKey, Timing};
use crate::grid::{BeatGrid, DIVISORS};
use crate::projection::Redline;
use crate::{ChannelId, Ms, Note};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Snapping to the base layer's grid (keysounds.md §12.10): on by default, 5 ms
/// (*Claude's call*).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Snap {
    pub enabled: bool,
    pub tolerance_ms: f64,
}

impl Default for Snap {
    fn default() -> Self {
        Self {
            enabled: true,
            tolerance_ms: 5.0,
        }
    }
}

/// Every setting of an import, stored with a link so a reload repeats it (D-104).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImportSettings {
    pub timing: Timing,
    #[serde(default)]
    pub snap: Snap,
    /// Grouping leniency for this import (keysounds.md §12.11); 0 disables grouping.
    pub grouping_leniency_ms: f64,
    /// Scale so the loudest note is 100 % (D-98); on by default, as Mapping Tools does.
    #[serde(default = "on")]
    pub scale_velocity: bool,
    /// Tracks switched to *Drums*, which split into one row per key (keysounds.md §12.9).
    #[serde(default)]
    pub drum_tracks: BTreeSet<u16>,
}

fn on() -> bool {
    true
}

impl ImportSettings {
    /// Defaults for a new import; grouping starts at the project's export leniency.
    pub fn new(grouping_leniency_ms: f64) -> Self {
        Self {
            timing: Timing::default(),
            snap: Snap::default(),
            grouping_leniency_ms,
            scale_velocity: true,
            drum_tracks: BTreeSet::new(),
        }
    }
}

/// Where a source's notes go (keysounds.md §12.9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    Skip,
    /// An existing channel: a sample channel for a drum source, an instrument channel
    /// for an instrument source.
    Channel(ChannelId),
    /// The import's n-th new channel.
    New(usize),
}

/// One mapping row as stored in a link: `None` skips the source (keysounds.md §12.15).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mapping {
    pub source: SourceKey,
    pub target: Option<ChannelId>,
}

/// Where imported items land.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Dest {
    Channel(ChannelId),
    New(usize),
}

/// One imported item: a hit on a sample channel or a note on an instrument channel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImportItem {
    pub dest: Dest,
    pub time: Ms,
    /// The note, for an instrument source; `None` is a sample hit.
    pub note: Option<Note>,
    /// Moved by grouping, so the ghosts can mark it (keysounds.md §12.11).
    pub grouped: bool,
}

/// What the import's summary reports (keysounds.md §12.9).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Summary {
    /// Notes in the file whose source is mapped.
    pub mapped: usize,
    /// Notes of skipped sources.
    pub skipped: usize,
    pub hits: usize,
    pub notes: usize,
    /// Notes left where they were because no grid tick was within the tolerance.
    pub off_grid: usize,
    /// Moments that pulled notes from more than one time together, and the widest.
    pub chords_grouped: usize,
    pub widest_ms: f64,
    /// Dropped for starting before 0 ms or after the song.
    pub outside_song: usize,
    /// Duplicates merged after grouping and rounding.
    pub merged: usize,
    /// Red lines map timing found off the beat, in ms.
    pub off_beat: Vec<f64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImportOutcome {
    /// Sorted by destination, then time and key.
    pub items: Vec<ImportItem>,
    pub summary: Summary,
}

struct Raw {
    dest: Dest,
    drum: bool,
    start: f64,
    end: f64,
    key: u8,
    volume: f32,
}

/// Runs an import (keysounds.md §12.10, §12.11). `mapping` gives each source a target;
/// sources it doesn't name are skipped. `priority` lists the destinations in rack order
/// after the import (existing channels, then new ones in mapping order): grouping visits
/// notes in that order, so the highest-priority channel decides a group's time, as at
/// export. `lines` are the base layer's red lines (map timing and snap) and `song_ms` the
/// song's length.
pub fn import(
    midi: &Midi,
    settings: &ImportSettings,
    mapping: &BTreeMap<SourceKey, Target>,
    priority: &[Dest],
    lines: &[Redline],
    song_ms: f64,
) -> Result<ImportOutcome, MidiError> {
    let (time_of, off_beat) = settings.timing.converter(midi, lines)?;
    let mut summary = Summary {
        off_beat,
        ..Summary::default()
    };
    let mut raw = Vec::new();
    for note in &midi.notes {
        let source = Midi::source(note, &settings.drum_tracks);
        let dest = match mapping.get(&source).copied().unwrap_or(Target::Skip) {
            Target::Skip => {
                summary.skipped += 1;
                continue;
            }
            Target::Channel(id) => Dest::Channel(id),
            Target::New(n) => Dest::New(n),
        };
        summary.mapped += 1;
        raw.push(Raw {
            dest,
            drum: source.is_drum(),
            start: time_of(note.start),
            end: time_of(note.end),
            key: note.key,
            volume: f32::from(note.velocity) / 127.0,
        });
    }
    // D-98: velocity sets an instrument note's volume, scaled so the loudest is 100 %.
    // Drum hits ignore velocity (OQ-8).
    let loudest = raw
        .iter()
        .filter(|r| !r.drum)
        .map(|r| r.volume)
        .fold(0.0_f32, f32::max);
    if settings.scale_velocity && loudest > 0.0 {
        for r in raw.iter_mut().filter(|r| !r.drum) {
            r.volume = (r.volume / loudest).min(1.0);
        }
    }

    // keysounds.md §12.11: group across every target channel, visited by priority, then
    // time.
    let rank: HashMap<Dest, usize> = priority.iter().enumerate().map(|(i, d)| (*d, i)).collect();
    raw.sort_by(|a, b| {
        let ra = rank.get(&a.dest).copied().unwrap_or(usize::MAX);
        let rb = rank.get(&b.dest).copied().unwrap_or(usize::MAX);
        ra.cmp(&rb).then(a.start.total_cmp(&b.start))
    });
    let moments = zip(&raw, settings.grouping_leniency_ms.max(0.0));

    let grid = BeatGrid::new(lines.to_vec());
    let mut hits: BTreeMap<(Dest, Ms), ImportItem> = BTreeMap::new();
    let mut notes: BTreeMap<(Dest, Ms, u8), ImportItem> = BTreeMap::new();
    for (time, members) in moments {
        // A group snaps as one unit (keysounds.md §12.10).
        let snapped = settings
            .snap
            .enabled
            .then(|| grid.snap_within(time, &DIVISORS, settings.snap.tolerance_ms.clamp(0.0, 20.0)))
            .flatten()
            .map(|(tick, _)| tick);
        let shift = snapped.map_or(0.0, |tick| tick - time);
        // A snapped note is truncated as stable stores an object on that tick, so it
        // lands on the object, not 1 ms after it; an off-grid note rounds (D-171).
        let start = snapped.map_or_else(|| time.round(), f64::floor);
        if !start.is_finite() || start < 0.0 || start > song_ms || start > f64::from(Ms::MAX) {
            summary.outside_song += members.len();
            continue;
        }
        let starts: Vec<f64> = members.iter().map(|&i| raw[i].start).collect();
        let spread = starts.iter().copied().fold(f64::NEG_INFINITY, f64::max)
            - starts.iter().copied().fold(f64::INFINITY, f64::min);
        if spread > 0.0 {
            summary.chords_grouped += 1;
            summary.widest_ms = summary.widest_ms.max(spread);
        }
        if settings.snap.enabled && snapped.is_none() {
            summary.off_grid += members.len();
        }
        let at = start as Ms;
        for &i in &members {
            let r = &raw[i];
            // A moved note keeps its end time (keysounds.md §12.11), shifted with its
            // group's snap.
            let end = (r.end + shift)
                .round()
                .clamp(f64::from(Ms::MIN), f64::from(Ms::MAX)) as Ms;
            let item = ImportItem {
                dest: r.dest,
                time: at,
                note: (!r.drum).then(|| {
                    Note {
                        time: at,
                        key: r.key,
                        length: end.saturating_sub(at).max(1),
                        volume: r.volume,
                    }
                    .normalized()
                }),
                grouped: r.start != time,
            };
            match item.note {
                None => match hits.get_mut(&(r.dest, at)) {
                    Some(existing) => {
                        existing.grouped |= item.grouped;
                        summary.merged += 1;
                    }
                    None => {
                        hits.insert((r.dest, at), item);
                    }
                },
                Some(note) => match notes.get_mut(&(r.dest, at, r.key)) {
                    // Duplicates merge: the larger volume and the longer length.
                    Some(existing) => {
                        if let Some(kept) = existing.note.as_mut() {
                            kept.merge(&note);
                        }
                        existing.grouped |= item.grouped;
                        summary.merged += 1;
                    }
                    None => {
                        notes.insert((r.dest, at, r.key), item);
                    }
                },
            }
        }
    }
    summary.hits = hits.len();
    summary.notes = notes.len();
    let mut items: Vec<ImportItem> = hits.into_values().chain(notes.into_values()).collect();
    items.sort_by_key(|item| (item.dest, item.time, item.note.map(|n| n.key)));
    Ok(ImportOutcome { items, summary })
}

/// The earliest unshifted song time (in ms, possibly negative in map mode) among mapped
/// MIDI notes, for *Align first note* without dropping pre-0 notes.
pub fn first_note_ms(
    midi: &Midi,
    settings: &ImportSettings,
    mapping: &BTreeMap<SourceKey, Target>,
    lines: &[Redline],
) -> Result<Option<f64>, MidiError> {
    let mut zero = settings.timing;
    zero.offset_ms = 0.0;
    let (time_of, _) = zero.converter(midi, lines)?;
    let earliest = midi
        .notes
        .iter()
        .filter(|n| {
            let key = Midi::source(n, &settings.drum_tracks);
            mapping.contains_key(&key)
        })
        .map(|n| time_of(n.start))
        .filter(|t| t.is_finite())
        .fold(None, |acc: Option<f64>, t| {
            Some(acc.map_or(t, |m| m.min(t)))
        });
    Ok(earliest)
}

/// Mapping Tools' `ZipLayers` rule over unrounded times, as `projection::zip_moments`
/// does for whole ms: items are visited in order and each joins the first-created
/// moment within `leniency`, else starts one at its own time.
fn zip(raw: &[Raw], leniency: f64) -> Vec<(f64, Vec<usize>)> {
    if leniency <= 0.0 {
        // Exact grouping only when leniency is 0, without collapsing sub-microsecond
        // diffs.
        let mut by_bits: BTreeMap<u64, usize> = BTreeMap::new();
        let mut moments: Vec<(f64, Vec<usize>)> = Vec::new();
        for (i, r) in raw.iter().enumerate() {
            let bits = if r.start == 0.0 {
                0.0f64.to_bits()
            } else {
                r.start.to_bits()
            };
            match by_bits.get(&bits).copied() {
                Some(m) => moments[m].1.push(i),
                None => {
                    by_bits.insert(bits, moments.len());
                    moments.push((r.start, vec![i]));
                }
            }
        }
        moments.sort_by(|a, b| a.0.total_cmp(&b.0));
        return moments;
    }
    // Keys in µs keep the ordered map exact enough for a range query.
    let key = |t: f64| (t * 1000.0).round() as i64;
    let reach = (leniency * 1000.0).round() as i64;
    let mut moments: Vec<(f64, Vec<usize>)> = Vec::new();
    let mut by_time: BTreeMap<i64, usize> = BTreeMap::new();
    for (i, r) in raw.iter().enumerate() {
        let t = key(r.start);
        let found = by_time
            .range(t.saturating_sub(reach)..=t.saturating_add(reach))
            .map(|(_, &m)| m)
            .min();
        match found {
            Some(m) => moments[m].1.push(i),
            None => {
                by_time.entry(t).or_insert(moments.len());
                moments.push((r.start, vec![i]));
            }
        }
    }
    moments.sort_by(|a, b| a.0.total_cmp(&b.0));
    moments
}
