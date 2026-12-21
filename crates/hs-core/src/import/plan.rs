//! Planning a hitsound import: merges taken apart (D-136 to D-138, design.md §13.3).
//!
//! The audio analysis says which parts each file holds (a [`Composition`]). From
//! that and the difficulty's edges, [`plan`]:
//!
//! 1. gives each part a **home slot**: the set where it plays alone most often,
//!    leaving out edges where another addition could have chosen the set, since one
//!    addition set covers all of an object's additions (findings §1);
//! 2. rebuilds the **rack order**: in a slot that played in set S, the parts whose
//!    home is S must rank above the parts moved into it (D-09);
//! 3. makes **one row per part**, a channel at the part's most common gain (D-138);
//! 4. **checks** the result by projecting the rows onto the source difficulty and
//!    comparing every edge's slots with what it played.

use super::source::{Mode, SlotSample, SourceDiff, SourceEdge};
use crate::instrument::{InstrumentSource, Kit, KitVariant, MiddleC, Note, VariantRule};
use crate::packing::{Source, packages_for, resolve};
use crate::projection::{Target, project};
use crate::{Channel, ChannelId, ChannelKind, DiffProfile, Ms, Project, SampleSource};
use osu_format::sample::sample_file_stem;
use osu_format::{Hitsound, SampleSet};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// Minimum distinct pitched keys on one hitsound slot before folding them into an
/// instrument channel (piano roll) instead of emitting separate sample channels.
pub const MIN_KEYSOUND_KEYS: usize = 6;

/// Maximum folded instrument layers created per hitsound slot when multiple timbres or
/// velocity layers collide on the same MIDI keys.
const MAX_INSTRUMENT_LAYERS: usize = 4;

/// Pitch and active duration detected for one audio part (`hs_audio::pitch::detect`),
/// used to fold keysounds into an instrument channel (piano roll).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetectedPitch {
    /// MIDI note number `0..=127` (60 = middle C).
    pub key: u8,
    /// Periodicity confidence `0.0..=1.0` (higher is a cleaner monophonic note).
    pub confidence: f32,
    /// Active sound duration in milliseconds.
    pub duration_ms: u32,
}

/// What a part sounds like: a sound the audio analysis found, or a skin sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PartSound {
    Audio(usize),
    Skin(SampleSet),
}

/// A part as a channel plays it. A merge never changes the sound type, so one audio
/// used as a whistle and as a clap is two parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PartKey {
    pub sound: PartSound,
    pub hitsound: Hitsound,
}

/// One row of the import, which becomes one channel. Mania keeps a row per part and
/// note volume (D-138); standard and catch have one per part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RowKey {
    pub part: PartKey,
    pub layer_volume: Option<u32>,
}

/// What the audio analysis found in the mapset's files (D-136).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Composition {
    /// Each file's parts as (audio part, gain against the part's reference file). A
    /// file that isn't here is silent or unreadable and plays nothing.
    pub files: BTreeMap<String, Vec<(usize, f32)>>,
    /// Audio parts that are mixes kept whole: they hold a sound never heard alone.
    pub unresolved: BTreeSet<usize>,
    /// Detected pitch of each audio part that behaves like a monophonic keysound.
    pub pitches: BTreeMap<usize, DetectedPitch>,
}

/// One entry in the unified import rack order (sample row or folded instrument).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RackEntry {
    Row(RowKey),
    Instrument(usize),
}

/// The changes made in the import tab.
#[derive(Debug, Clone, PartialEq)]
pub struct Choices {
    /// Home sets chosen by hand.
    pub homes: BTreeMap<PartKey, SampleSet>,
    /// Parts merged into another (two parts that are really one sound).
    pub merged: BTreeMap<PartKey, PartKey>,
    pub skipped: BTreeSet<RowKey>,
    /// The rack order rows were moved into. Rows it doesn't name follow in the
    /// planned order.
    pub order: Option<Vec<RowKey>>,
    /// Unified rack order interleaving sample rows and folded instruments when moved by hand.
    pub rack_order: Option<Vec<RackEntry>>,
    /// Channel names edited by hand.
    pub names: BTreeMap<RowKey, String>,
    /// Channel volumes edited by hand (linear 0.05..=1.0).
    pub volumes: BTreeMap<RowKey, f32>,
    /// Fold detected keysounds (groups of ≥ [`MIN_KEYSOUND_KEYS`] pitched parts on one
    /// hitsound slot) into instrument channels with a piano roll.
    pub group_keysounds: bool,
    /// Specific folded instruments unfolded back into individual sample rows by the user.
    pub unfolded_instruments: BTreeSet<usize>,
    /// Folded instrument rows skipped by the user (by [`InstrumentRow::id`]).
    pub skipped_instruments: BTreeSet<usize>,
    /// Folded instrument names edited by hand.
    pub instrument_names: BTreeMap<usize, String>,
    /// Folded instrument sample sets chosen by hand.
    pub instrument_sets: BTreeMap<usize, SampleSet>,
    /// Folded instrument channel volumes edited by hand (linear 0.05..=1.0).
    pub instrument_volumes: BTreeMap<usize, f32>,
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            homes: BTreeMap::new(),
            merged: BTreeMap::new(),
            skipped: BTreeSet::new(),
            order: None,
            rack_order: None,
            names: BTreeMap::new(),
            volumes: BTreeMap::new(),
            group_keysounds: true,
            unfolded_instruments: BTreeSet::new(),
            skipped_instruments: BTreeSet::new(),
            instrument_names: BTreeMap::new(),
            instrument_sets: BTreeMap::new(),
            instrument_volumes: BTreeMap::new(),
        }
    }
}

/// A group of pitched keysound parts folded into one instrument channel (piano roll).
#[derive(Debug, Clone, PartialEq)]
pub struct InstrumentRow {
    /// Stable identifier within the plan (`0, 1, ...`).
    pub id: usize,
    pub name: String,
    pub set: SampleSet,
    pub hitsound: Hitsound,
    /// MIDI key -> `(source mapset file name, original PartKey)`.
    pub keys: BTreeMap<u8, (String, PartKey)>,
    /// Sorted notes across all folded keys, each keeping its own length and volume.
    pub notes: Vec<Note>,
    /// Median active duration of the kit's key files (ms).
    pub length_ms: u32,
    /// Linear 0.05..=1.0 channel volume.
    pub volume: f32,
    /// Index into `Plan::rows` where this instrument sits in rack priority order
    /// (`0` = above all sample rows, `rows.len()` = below all sample rows).
    pub insert_at: usize,
    pub skipped: bool,
}

impl InstrumentRow {
    /// Distinct sorted event times (moments) of this instrument's notes.
    pub fn events(&self) -> Vec<Ms> {
        let mut times: Vec<Ms> = self.notes.iter().map(|n| n.time).collect();
        times.sort_unstable();
        times.dedup();
        times
    }
}

/// Why a part's home slot is what it is.
#[derive(Debug, Clone, PartialEq)]
pub enum Home {
    /// It played alone in its home set `count` times, and alone in other sets where it
    /// was moved.
    Alone {
        count: usize,
        moved: Vec<(SampleSet, usize)>,
    },
    /// It never plays alone; its home is the set it occurs in most (the user's
    /// answer, design.md §13.11).
    Guessed {
        count: usize,
    },
    /// A skin sound belongs to its own set.
    Skin,
    Chosen,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub key: RowKey,
    /// The home set; the slot is (set, `key.part.hitsound`).
    pub set: SampleSet,
    pub home: Home,
    /// The mapset file the channel plays, or `None` for the skin's sound.
    pub sample: Option<String>,
    pub name: String,
    /// Linear 0–1: the part's most common gain, rounded to 5 % (D-138).
    pub volume: f32,
    /// Sorted, unique.
    pub events: Vec<Ms>,
    /// The mixed files it is in.
    pub mixes: usize,
    /// A mix kept whole (it holds a sound never heard alone).
    pub unresolved: bool,
    /// Hits where the part sat at another gain, which come back at `volume`.
    pub off_volume: usize,
    pub skipped: bool,
}

/// An order constraint no rack order could keep, and the moments it affects.
#[derive(Debug, Clone, PartialEq)]
pub struct Broken {
    pub above: PartKey,
    pub below: PartKey,
    pub times: Vec<Ms>,
}

/// Why an edge in [`Check::different`] didn't match the source difficulty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffReason {
    /// A slot played in another sample set (usually from priority order or home choice).
    WrongSet {
        expected: SampleSet,
        got: SampleSet,
        sound: Hitsound,
    },
    /// A part from the source is missing in the rebuild.
    MissingPart,
    /// An extra part sounded in the rebuild (e.g. from an existing channel in the project).
    ExtraPart,
    /// A blank-file silent hitnormal in the source rebuilds as a skin hitnormal.
    UnmutedHitnormal,
}

impl DiffReason {
    pub fn describe(&self) -> String {
        let set_label = |s: SampleSet| match s {
            SampleSet::Normal => "Normal",
            SampleSet::Soft => "Soft",
            SampleSet::Drum => "Drum",
            SampleSet::Auto => "Auto",
        };
        let sound_label = |h: Hitsound| match h {
            Hitsound::Normal => "hitnormal",
            Hitsound::Whistle => "hitwhistle",
            Hitsound::Finish => "hitfinish",
            Hitsound::Clap => "hitclap",
        };
        match *self {
            Self::WrongSet {
                expected,
                got,
                sound,
            } => format!(
                "{} {} rebuilt in {}",
                set_label(expected),
                sound_label(sound),
                set_label(got)
            ),
            Self::MissingPart => "a sound is missing here".into(),
            Self::ExtraPart => "an extra sound plays here".into(),
            Self::UnmutedHitnormal => "blank hitnormal rebuilds as skin hitnormal".into(),
        }
    }
}

/// Open-project context so [`plan_with_context`] checks the actual post-commit project
/// (existing channels, their real slots/volumes/order, and `ExportSettings`).
pub struct CheckContext<'a> {
    pub project: &'a Project,
    /// Existing channel each non-skipped row targets (`None` = new channel).
    pub existing: BTreeMap<RowKey, ChannelId>,
    /// Whether reused existing channels are reordered with new channels to follow the
    /// planned rack order.
    pub reorder_existing: bool,
    /// Existing sample channels recognized as an imported part.
    pub channel_parts: BTreeMap<ChannelId, PartKey>,
}

/// How well the rows rebuild the source difficulty (§13.3).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Check {
    /// Edges that play a part, in the source or the rebuild.
    pub total: usize,
    pub matched: usize,
    /// The same parts in the same slots, with gains further off.
    pub close: Vec<Ms>,
    /// A part missing or extra, a slot in another set, or an unmuted blank hitnormal.
    pub different: Vec<(Ms, DiffReason)>,
    /// Edges where the source had a blank-file silent hitnormal that now plays a skin
    /// hitnormal.
    pub silent_normals: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// Sample rows in rack order, the highest priority first.
    pub rows: Vec<Row>,
    /// Pitched keysound groups folded into instrument channels (piano roll).
    pub instruments: Vec<InstrumentRow>,
    /// Number of audio parts that qualify for keysound folding (even when
    /// `Choices::group_keysounds` is turned off, so the tab can show the option).
    pub detected_keysounds: usize,
    /// Number of pitched sample rows that stayed unfolded due to key collisions or
    /// fewer than [`MIN_KEYSOUND_KEYS`] keys on their slot/layer.
    pub overflow_keysounds: usize,
    pub broken: Vec<Broken>,
    /// `None` for mania, whose notes aren't objects a re-export plays.
    pub check: Option<Check>,
}

impl Plan {
    pub fn hits(&self) -> usize {
        let sample_hits: usize = self
            .rows
            .iter()
            .filter(|r| !r.skipped)
            .map(|r| r.events.len())
            .sum();
        let inst_notes: usize = self
            .instruments
            .iter()
            .filter(|i| !i.skipped)
            .map(|i| i.notes.len())
            .sum();
        sample_hits + inst_notes
    }

    /// Unified rack order interleaving folded instruments at their `insert_at` indices
    /// with remaining sample rows, matching the channel rack and `check()` 1:1.
    pub fn rack_entries(&self) -> Vec<RackEntry> {
        let mut out = Vec::with_capacity(self.rows.len() + self.instruments.len());
        for row_idx in 0..=self.rows.len() {
            for inst in self.instruments.iter().filter(|i| i.insert_at == row_idx) {
                out.push(RackEntry::Instrument(inst.id));
            }
            if let Some(row) = self.rows.get(row_idx) {
                out.push(RackEntry::Row(row.key));
            }
        }
        out
    }
}

/// One slot of one edge: what it played, in parts.
#[derive(Debug, Clone)]
pub(super) struct Slot {
    pub(super) set: SampleSet,
    pub(super) sound: Hitsound,
    pub(super) parts: Vec<(PartKey, f32)>,
    pub(super) file: Option<String>,
    /// True when the slot played a file under `SILENT_BYTES` (44-byte blank).
    pub(super) silent: bool,
}

fn sound_rank(h: Hitsound) -> u8 {
    match h {
        Hitsound::Normal => 0,
        Hitsound::Whistle => 1,
        Hitsound::Finish => 2,
        Hitsound::Clap => 3,
    }
}

/// The slots of every edge in parts, with merged parts mapped onto their target.
pub(super) fn edge_slots(
    source: &SourceDiff,
    comp: &Composition,
    choices: &Choices,
) -> Vec<Vec<Slot>> {
    let remap = |key: PartKey| {
        let mut key = key;
        // A chain of merges ends somewhere; a cycle (impossible from the tab) stops.
        for _ in 0..8 {
            match choices.merged.get(&key) {
                Some(&to) if to != key => key = to,
                _ => break,
            }
        }
        key
    };
    source
        .edges
        .iter()
        .map(|edge| {
            edge.slots
                .iter()
                .map(|play| {
                    let silent = play.sample == SlotSample::Silent;
                    let (parts, file): (Vec<(PartKey, f32)>, Option<String>) = match &play.sample {
                        SlotSample::Silent => (Vec::new(), None),
                        // The plain hitnormal every object plays isn't a hitsound (D-91).
                        SlotSample::Skin
                            if play.sound == Hitsound::Normal && play.set == edge.point_set =>
                        {
                            (Vec::new(), None)
                        }
                        SlotSample::Skin => (
                            vec![(
                                PartKey {
                                    sound: PartSound::Skin(play.set),
                                    hitsound: play.sound,
                                },
                                1.0,
                            )],
                            None,
                        ),
                        SlotSample::File(name) => (
                            comp.files
                                .get(name)
                                .map(|c| {
                                    c.iter()
                                        .map(|&(p, g)| {
                                            (
                                                PartKey {
                                                    sound: PartSound::Audio(p),
                                                    hitsound: play.sound,
                                                },
                                                g,
                                            )
                                        })
                                        .collect()
                                })
                                .unwrap_or_default(),
                            Some(name.clone()),
                        ),
                    };
                    let mut merged: Vec<(PartKey, f32)> = Vec::new();
                    for (key, gain) in parts {
                        let key = remap(key);
                        match merged.iter_mut().find(|(k, _)| *k == key) {
                            Some((_, g)) => *g += gain,
                            None => merged.push((key, gain)),
                        }
                    }
                    Slot {
                        set: play.set,
                        sound: play.sound,
                        parts: merged,
                        file,
                        silent,
                    }
                })
                .collect()
        })
        .collect()
}

/// The sets ordered by how often the difficulty's greenlines use them, for ties.
fn preferred_sets(source: &SourceDiff, slots: &[Vec<Slot>]) -> Vec<SampleSet> {
    let mut count: BTreeMap<SampleSet, usize> = BTreeMap::new();
    for (edge, slots) in source.edges.iter().zip(slots) {
        if edge.point_set != SampleSet::Auto {
            *count.entry(edge.point_set).or_default() += 1;
        } else {
            for s in slots {
                *count.entry(s.set).or_default() += 1;
            }
        }
    }
    let mut sets = vec![SampleSet::Soft, SampleSet::Normal, SampleSet::Drum];
    sets.sort_by_key(|s| std::cmp::Reverse(count.get(s).copied().unwrap_or(0)));
    sets
}

fn argmax(
    counts: &BTreeMap<SampleSet, usize>,
    preferred: &[SampleSet],
) -> Option<(SampleSet, usize)> {
    preferred
        .iter()
        .filter_map(|s| counts.get(s).map(|&n| (*s, n)))
        .filter(|&(_, n)| n > 0)
        .max_by(|a, b| {
            a.1.cmp(&b.1).then_with(|| {
                // Earlier in `preferred` wins a tie.
                let pos = |s: SampleSet| preferred.iter().position(|&p| p == s);
                pos(b.0).cmp(&pos(a.0))
            })
        })
}

/// Home sets (§13.3, D-137).
fn homes(
    slots: &[Vec<Slot>],
    keys: &BTreeSet<PartKey>,
    choices: &Choices,
    preferred: &[SampleSet],
) -> BTreeMap<PartKey, (SampleSet, Home)> {
    // Solo plays: (edge, set) where a slot held only this part.
    // Pure solo plays: solo plays where no other addition sounded on the edge, so no
    // other addition could have moved this part's set.
    let mut solo: BTreeMap<PartKey, Vec<(usize, SampleSet)>> = BTreeMap::new();
    let mut pure_solo: BTreeMap<PartKey, BTreeMap<SampleSet, usize>> = BTreeMap::new();
    let mut occurs: BTreeMap<PartKey, BTreeMap<SampleSet, usize>> = BTreeMap::new();
    for (e, edge) in slots.iter().enumerate() {
        let addition_parts: usize = edge
            .iter()
            .filter(|s| s.sound.is_addition())
            .map(|s| s.parts.len())
            .sum();
        for slot in edge {
            for &(key, _) in &slot.parts {
                *occurs.entry(key).or_default().entry(slot.set).or_default() += 1;
            }
            if let [(key, _)] = slot.parts[..] {
                solo.entry(key).or_default().push((e, slot.set));
                if key.hitsound == Hitsound::Normal || addition_parts == 1 {
                    *pure_solo
                        .entry(key)
                        .or_default()
                        .entry(slot.set)
                        .or_default() += 1;
                }
            }
        }
    }
    let count = |plays: &mut dyn Iterator<Item = SampleSet>| {
        let mut m: BTreeMap<SampleSet, usize> = BTreeMap::new();
        for s in plays {
            *m.entry(s).or_default() += 1;
        }
        m
    };
    let mut home: BTreeMap<PartKey, SampleSet> = BTreeMap::new();
    for &key in keys {
        let set = match key.sound {
            PartSound::Skin(set) => set,
            PartSound::Audio(_) => choices.homes.get(&key).copied().unwrap_or_else(|| {
                let pure = pure_solo.get(&key).and_then(|m| argmax(m, preferred));
                let all = count(&mut solo.get(&key).into_iter().flatten().map(|&(_, s)| s));
                pure.or_else(|| argmax(&all, preferred))
                    .or_else(|| occurs.get(&key).and_then(|o| argmax(o, preferred)))
                    .map_or(preferred[0], |(s, _)| s)
            }),
        };
        home.insert(key, set);
    }
    // Parts with no pure-solo edges only ever co-occur with other additions. Drop edges
    // where another addition anchored in `s` (has pure-solo evidence there, or occurs
    // strictly more often in `s`) could have moved this part. Synchronous updates keep
    // the result independent of part numbering and prevent two equal same-home additions
    // from cancelling each other out.
    let anchored_in = |q: PartKey, s: SampleSet, against: PartKey| -> bool {
        if pure_solo
            .get(&q)
            .and_then(|m| m.get(&s))
            .copied()
            .unwrap_or(0)
            > 0
        {
            return true;
        }
        let q_occ = occurs.get(&q).and_then(|m| m.get(&s)).copied().unwrap_or(0);
        let k_occ = occurs
            .get(&against)
            .and_then(|m| m.get(&s))
            .copied()
            .unwrap_or(0);
        q_occ > k_occ
    };
    for _ in 0..6 {
        let mut next = home.clone();
        let mut changed = false;
        for &key in keys {
            if matches!(key.sound, PartSound::Skin(_))
                || choices.homes.contains_key(&key)
                || pure_solo.get(&key).is_some_and(|m| !m.is_empty())
            {
                continue;
            }
            let plays = solo.get(&key).into_iter().flatten().filter(|&&(e, s)| {
                key.hitsound == Hitsound::Normal
                    || !slots[e]
                        .iter()
                        .filter(|slot| slot.sound.is_addition())
                        .flat_map(|slot| &slot.parts)
                        .any(|&(q, _)| {
                            q != key && home.get(&q) == Some(&s) && anchored_in(q, s, key)
                        })
            });
            let counts = count(&mut plays.map(|&(_, s)| s));
            let all = count(&mut solo.get(&key).into_iter().flatten().map(|&(_, s)| s));
            if let Some((set, _)) = argmax(&counts, preferred).or_else(|| argmax(&all, preferred))
                && home[&key] != set
            {
                next.insert(key, set);
                changed = true;
            }
        }
        home = next;
        if !changed {
            break;
        }
    }
    keys.iter()
        .map(|&key| {
            let set = home[&key];
            let reason = match key.sound {
                PartSound::Skin(_) => Home::Skin,
                _ if choices.homes.contains_key(&key) => Home::Chosen,
                _ => {
                    let all = count(&mut solo.get(&key).into_iter().flatten().map(|&(_, s)| s));
                    match all.get(&set) {
                        Some(&n) if n > 0 => Home::Alone {
                            count: n,
                            moved: all
                                .iter()
                                .filter(|&(s, _)| *s != set)
                                .map(|(&s, &n)| (s, n))
                                .collect(),
                        },
                        _ => Home::Guessed {
                            count: occurs
                                .get(&key)
                                .and_then(|o| o.get(&set))
                                .copied()
                                .unwrap_or(0),
                        },
                    }
                }
            };
            (key, (set, reason))
        })
        .collect()
}

/// One hierarchy requirement (D-09): at least one part in `at_home` must rank above
/// every part in `moved` so the slot plays in `at_home`'s set.
#[derive(Debug, Clone)]
struct GroupRule {
    at_home: Vec<PartKey>,
    moved: Vec<PartKey>,
    times: Vec<Ms>,
}

/// Exact hierarchy constraints across non-skipped parts.
fn constraints(
    slots: &[Vec<Slot>],
    times: &[Ms],
    home: &BTreeMap<PartKey, (SampleSet, Home)>,
    skipped: &BTreeSet<PartKey>,
) -> Vec<GroupRule> {
    let mut grouped: BTreeMap<(Vec<PartKey>, Vec<PartKey>), Vec<Ms>> = BTreeMap::new();
    for (edge, &time) in slots.iter().zip(times) {
        for additions in [false, true] {
            let group: Vec<&Slot> = edge
                .iter()
                .filter(|s| s.sound.is_addition() == additions)
                .collect();
            let Some(set) = group.first().map(|s| s.set) else {
                continue;
            };
            let parts: BTreeSet<PartKey> = group
                .iter()
                .flat_map(|s| s.parts.iter().map(|&(k, _)| k))
                .filter(|k| !skipped.contains(k))
                .collect();
            let (at_home, moved): (Vec<PartKey>, Vec<PartKey>) =
                parts.into_iter().partition(|k| home[k].0 == set);
            if !at_home.is_empty() && !moved.is_empty() {
                grouped.entry((at_home, moved)).or_default().push(time);
            }
        }
    }
    grouped
        .into_iter()
        .map(|((at_home, moved), times)| GroupRule {
            at_home,
            moved,
            times,
        })
        .collect()
}

/// Sorts `nodes` so every [`GroupRule`] has at least one `at_home` part placed before
/// every `moved` part (exact D-09 hierarchy). A true cycle drops the unsatisfied rule
/// affecting the fewest moments. Unconstrained nodes keep `rank` order.
fn order<R: Ord>(
    nodes: &[PartKey],
    rules: &[GroupRule],
    rank: impl Fn(&PartKey) -> R,
) -> Vec<PartKey> {
    let mut left: BTreeSet<PartKey> = nodes.iter().copied().collect();
    let mut active: Vec<GroupRule> = rules
        .iter()
        .filter(|g| {
            g.at_home.iter().any(|h| left.contains(h)) && g.moved.iter().any(|m| left.contains(m))
        })
        .cloned()
        .collect();
    let mut out = Vec::with_capacity(nodes.len());
    while !left.is_empty() {
        // Drop rules already satisfied (some `at_home` was placed) or with no `moved` left.
        active.retain(|g| {
            g.at_home.iter().all(|h| left.contains(h)) && g.moved.iter().any(|m| left.contains(m))
        });
        let free: Vec<PartKey> = left
            .iter()
            .copied()
            .filter(|n| !active.iter().any(|g| g.moved.contains(n)))
            .collect();
        if let Some(&next) = free.iter().min_by_key(|n| rank(n)) {
            left.remove(&next);
            out.push(next);
            continue;
        }
        // Every remaining node is blocked: break the cycle at the weakest unsatisfied rule.
        if let Some((idx, _)) = active.iter().enumerate().min_by(|(_, a), (_, b)| {
            a.times
                .len()
                .cmp(&b.times.len())
                .then_with(|| a.at_home.cmp(&b.at_home))
                .then_with(|| a.moved.cmp(&b.moved))
        }) {
            active.swap_remove(idx);
        } else {
            let first = *left.iter().next().expect("left is not empty");
            left.remove(&first);
            out.push(first);
        }
    }
    out
}

/// Reorders only the channels in `participating` so their relative order matches
/// `participating`, leaving untouched channels in their original positions.
pub fn reorder_participating_ids(
    current: &[ChannelId],
    participating: &[ChannelId],
) -> Vec<ChannelId> {
    let set: BTreeSet<ChannelId> = participating.iter().copied().collect();
    let mut ordered = participating
        .iter()
        .copied()
        .filter(|id| current.contains(id));
    current
        .iter()
        .map(|id| {
            if set.contains(id) {
                ordered.next().unwrap_or(*id)
            } else {
                *id
            }
        })
        .collect()
}

fn stem(name: &str) -> &str {
    match name.rfind('.') {
        Some(i) if i > 0 => &name[..i],
        _ => name,
    }
}

fn skin_name(set: SampleSet, sound: Hitsound) -> String {
    format!(
        "{} (skin)",
        sample_file_stem(set, sound, 1).unwrap_or_default()
    )
}

/// The most common value, rounded to 5 %, of `gains` (each capped to 0.05–1).
fn common_gain(gains: &[f32]) -> f32 {
    let mut count: BTreeMap<u32, usize> = BTreeMap::new();
    for &g in gains {
        let step = ((g.clamp(0.05, 1.0) * 20.0).round() as u32).max(1);
        *count.entry(step).or_default() += 1;
    }
    count
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)))
        .map_or(1.0, |(step, _)| step as f32 / 20.0)
}

/// Plans the import of `source`, whose files hold the parts `comp` says.
pub fn plan(source: &SourceDiff, comp: &Composition, choices: &Choices) -> Plan {
    plan_with_context(source, comp, choices, None)
}

/// Plans the import of `source`, verifying against `ctx` (the real open project) when
/// provided so priority inversions, existing channels and export settings are checked
/// honestly.
pub fn plan_with_context(
    source: &SourceDiff,
    comp: &Composition,
    choices: &Choices,
    ctx: Option<&CheckContext<'_>>,
) -> Plan {
    let slots = edge_slots(source, comp, choices);
    let times: Vec<Ms> = source.edges.iter().map(|e| e.time).collect();
    let keys: BTreeSet<PartKey> = slots
        .iter()
        .flatten()
        .flat_map(|s| s.parts.iter().map(|&(k, _)| k))
        .collect();
    let preferred = preferred_sets(source, &slots);
    let home = homes(&slots, &keys, choices, &preferred);

    // Where each part was heard, at what gain, in which file.
    let mania = source.mode == Mode::Mania;
    let row_of = |edge: &SourceEdge, key: PartKey| RowKey {
        part: key,
        layer_volume: mania.then_some(edge.volume),
    };
    let mut heard: BTreeMap<RowKey, Vec<(Ms, f32, Option<String>)>> = BTreeMap::new();
    let mut first_time: BTreeMap<PartKey, (i32, Ms)> = BTreeMap::new();
    let mut file_uses: BTreeMap<String, usize> = BTreeMap::new();
    let mut file_slot: BTreeMap<String, BTreeSet<(SampleSet, Hitsound)>> = BTreeMap::new();
    for (edge, edge_slots) in source.edges.iter().zip(&slots) {
        for slot in edge_slots {
            if let Some(file) = &slot.file {
                *file_uses.entry(file.clone()).or_default() += 1;
                file_slot
                    .entry(file.clone())
                    .or_default()
                    .insert((slot.set, slot.sound));
            }
            for &(key, gain) in &slot.parts {
                heard.entry(row_of(edge, key)).or_default().push((
                    edge.time,
                    gain,
                    slot.file.clone(),
                ));
                let at = (edge.column_x, edge.time);
                first_time
                    .entry(key)
                    .and_modify(|t| *t = (*t).min(at))
                    .or_insert(at);
            }
        }
    }

    // A part is skipped for ordering/broken checks when every row for it is skipped.
    let mut skipped_parts: BTreeSet<PartKey> = keys
        .iter()
        .copied()
        .filter(|&p| {
            heard
                .keys()
                .filter(|rk| rk.part == p)
                .all(|rk| choices.skipped.contains(rk))
        })
        .collect();
    let mut rules = constraints(&slots, &times, &home, &skipped_parts);

    // The sample each audio part plays: a file holding it alone, preferring one heard
    // in its home slot (or used in this diff), then WAV, then the most used.
    let mut sample_of: BTreeMap<PartKey, (String, f32)> = BTreeMap::new();
    for &key in &keys {
        let PartSound::Audio(part) = key.sound else {
            continue;
        };
        let set = home[&key].0;
        let solo_files = comp
            .files
            .iter()
            .filter(|(_, c)| matches!(c[..], [(p, _)] if p == part));
        let best = solo_files.max_by(|(a, _), (b, _)| {
            let score = |name: &str| {
                (
                    file_slot
                        .get(name)
                        .is_some_and(|s| s.contains(&(set, key.hitsound))),
                    file_slot
                        .get(name)
                        .is_some_and(|s| s.iter().any(|&(_, h)| h == key.hitsound)),
                    file_uses.contains_key(name),
                    name.to_ascii_lowercase().ends_with(".wav"),
                    file_uses.get(name).copied().unwrap_or(0),
                )
            };
            score(a).cmp(&score(b)).then_with(|| b.cmp(a))
        });
        if let Some((name, c)) = best {
            sample_of.insert(key, (name.clone(), c[0].1));
        }
    }

    let mixes_of = |part: usize| {
        comp.files
            .iter()
            .filter(|(name, c)| {
                c.len() > 1 && c.iter().any(|&(p, _)| p == part) && file_uses.contains_key(*name)
            })
            .count()
    };
    let mut rows: Vec<Row> = heard
        .iter()
        .map(|(&key, hits)| {
            let (set, reason) = home[&key.part].clone();
            let reference = sample_of.get(&key.part).map_or(1.0, |&(_, g)| g).max(1e-6);
            let raw_gains: Vec<f32> = hits.iter().map(|&(_, g, _)| g / reference).collect();
            let gains: Vec<f32> = raw_gains.iter().map(|&g| g.min(1.0)).collect();
            let gain = common_gain(&gains);
            let default_volume = match key.layer_volume {
                Some(v) => (gain * v as f32 / 100.0).clamp(0.05, 1.0),
                None => gain,
            };
            let volume = choices
                .volumes
                .get(&key)
                .map_or(default_volume, |&v| v.clamp(0.05, 1.0));
            let off_volume = raw_gains
                .iter()
                .filter(|&&g| (g.max(0.05) - volume).abs() > 0.051)
                .count();
            let mut events: Vec<Ms> = hits.iter().map(|&(t, ..)| t).collect();
            events.sort_unstable();
            events.dedup();
            let (sample, mixes, unresolved) = match key.part.sound {
                PartSound::Audio(p) => (
                    sample_of.get(&key.part).map(|(n, _)| n.clone()),
                    mixes_of(p),
                    comp.unresolved.contains(&p),
                ),
                PartSound::Skin(_) => (None, 0, false),
            };
            let name = match (&sample, key.part.sound) {
                (Some(file), _) => stem(file).to_owned(),
                (None, PartSound::Skin(s)) => skin_name(s, key.part.hitsound),
                (None, PartSound::Audio(p)) => format!("part {}", p + 1),
            };
            Row {
                key,
                set,
                home: reason,
                sample,
                name,
                volume,
                events,
                mixes,
                unresolved,
                off_volume,
                skipped: choices.skipped.contains(&key),
            }
        })
        .collect();

    // Names that repeat get the volume (when split by layer volume) and, if still
    // repeated, the slot or a number so every row gets a distinct default name.
    let names: Vec<String> = rows.iter().map(|r| r.name.clone()).collect();
    for (i, row) in rows.iter_mut().enumerate() {
        let same: Vec<usize> = (0..names.len()).filter(|&j| names[j] == names[i]).collect();
        if same.len() > 1 {
            row.name = match row.key.layer_volume {
                Some(v) => format!("{} {v}%", names[i]),
                None => format!(
                    "{} {}",
                    names[i],
                    same.iter().position(|&j| j == i).unwrap_or(0) + 1
                ),
            };
        }
    }
    let post_names: Vec<String> = rows.iter().map(|r| r.name.clone()).collect();
    for (i, row) in rows.iter_mut().enumerate() {
        let same: Vec<usize> = (0..post_names.len())
            .filter(|&j| post_names[j] == post_names[i])
            .collect();
        if same.len() > 1 {
            row.name = format!(
                "{} ({})",
                post_names[i],
                row.key.part.hitsound.file_suffix()
            );
        }
        if let Some(custom) = choices
            .names
            .get(&row.key)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
        {
            row.name = custom.to_owned();
        }
    }

    // The order: by part, then a part's rows by volume, loudest first.
    let parts: Vec<PartKey> = keys.iter().copied().collect();
    let part_order = order(&parts, &rules, |k| {
        let (column, first) = first_time.get(k).copied().unwrap_or((0, 0));
        if mania {
            (column, 0, first, *k)
        } else {
            (0, sound_rank(k.hitsound), first, *k)
        }
    });
    let position = |k: &PartKey| part_order.iter().position(|p| p == k).unwrap_or(usize::MAX);
    rows.sort_by_key(|r| (position(&r.key.part), std::cmp::Reverse(r.key.layer_volume)));
    if let Some(dragged) = &choices.order {
        let at = |k: &RowKey| dragged.iter().position(|d| d == k).unwrap_or(usize::MAX);
        rows.sort_by_key(|r| at(&r.key));
    }

    // Fold detected pitched keysounds into instrument channels (piano roll) instead of
    // emitting one sample channel per key. We always count qualifying keysounds so the UI
    // can offer the toggle even when the user turns grouping off.
    let (mut instruments, folded_rows, detected_keysounds, overflow_keysounds) = fold_keysounds(
        &rows, &heard, &sample_of, comp, choices, ctx, mania, &preferred,
    );
    if choices.group_keysounds && !folded_rows.is_empty() {
        // If the user skipped any folded instruments, exclude their parts from the
        // priority constraints so remaining sample rows aren't constrained by skipped
        // instruments (D-192).
        let inst_skipped: BTreeSet<PartKey> = instruments
            .iter()
            .filter(|i| i.skipped)
            .flat_map(|i| i.keys.values().map(|&(_, pk)| pk))
            .collect();
        if !inst_skipped.is_empty() {
            skipped_parts.extend(inst_skipped);
            rules = constraints(&slots, &times, &home, &skipped_parts);
            if choices.order.is_none() && choices.rack_order.is_none() {
                let reordered = order(&parts, &rules, |k| {
                    let (column, first) = first_time.get(k).copied().unwrap_or((0, 0));
                    if mania {
                        (column, 0, first, *k)
                    } else {
                        (0, sound_rank(k.hitsound), first, *k)
                    }
                });
                let pos = |k: &PartKey| reordered.iter().position(|p| p == k).unwrap_or(usize::MAX);
                rows.sort_by_key(|r| (pos(&r.key.part), std::cmp::Reverse(r.key.layer_volume)));
            }
        }
        // Compute each instrument's optimal rack position relative to the remaining sample
        // rows: minimize weighted broken D-09 priority constraints against kept rows,
        // breaking ties by placing near the instrument's median original topological rank.
        let orig_pos: BTreeMap<PartKey, usize> = rows
            .iter()
            .enumerate()
            .map(|(i, r)| (r.key.part, i))
            .collect();
        let kept_orig_positions: Vec<usize> = rows
            .iter()
            .enumerate()
            .filter(|(_, r)| !folded_rows.contains(&r.key))
            .map(|(i, _)| i)
            .collect();
        rows.retain(|r| !folded_rows.contains(&r.key));
        let kept_idx: BTreeMap<PartKey, usize> = rows
            .iter()
            .enumerate()
            .map(|(i, r)| (r.key.part, i))
            .collect();
        for inst in &mut instruments {
            let inst_parts: BTreeSet<PartKey> = inst.keys.values().map(|&(_, pk)| pk).collect();
            let mut orig_ranks: Vec<usize> = inst_parts
                .iter()
                .filter_map(|pk| orig_pos.get(pk).copied())
                .collect();
            orig_ranks.sort_unstable();
            let target_orig = orig_ranks
                .get(orig_ranks.len() / 2)
                .copied()
                .unwrap_or(rows.len());
            let target_pos = kept_orig_positions
                .iter()
                .filter(|&&p| p < target_orig)
                .count();
            let mut best_pos = target_pos;
            let mut best_cost = usize::MAX;
            let mut best_dist = usize::MAX;
            for pos in 0..=rows.len() {
                let mut cost = 0usize;
                for rule in &rules {
                    let w = rule.times.len();
                    let inst_moved = rule.moved.iter().any(|m| inst_parts.contains(m));
                    if inst_moved {
                        let min_home = rule
                            .at_home
                            .iter()
                            .filter_map(|h| kept_idx.get(h).copied())
                            .min();
                        if let Some(h_idx) = min_home
                            && h_idx >= pos
                        {
                            cost += w;
                        }
                    }
                    let inst_home = rule.at_home.iter().any(|h| inst_parts.contains(h));
                    if inst_home {
                        let min_other_home = rule
                            .at_home
                            .iter()
                            .filter_map(|h| kept_idx.get(h).copied())
                            .min();
                        let best_home_pos = min_other_home.map_or(pos, |h| h.min(pos));
                        for m in &rule.moved {
                            if let Some(&m_idx) = kept_idx.get(m)
                                && best_home_pos > m_idx
                            {
                                cost += w;
                            }
                        }
                    }
                }
                let dist = pos.abs_diff(target_pos);
                if cost < best_cost || (cost == best_cost && dist < best_dist) {
                    best_cost = cost;
                    best_dist = dist;
                    best_pos = pos;
                }
            }
            inst.insert_at = best_pos;
        }
    }
    if let Some(rack_ord) = &choices.rack_order {
        let entry_pos = |entry: RackEntry| {
            rack_ord
                .iter()
                .position(|&e| e == entry)
                .unwrap_or(usize::MAX)
        };
        rows.sort_by_key(|r| entry_pos(RackEntry::Row(r.key)));
        instruments.sort_by_key(|i| entry_pos(RackEntry::Instrument(i.id)));
        for inst in &mut instruments {
            let ipos = entry_pos(RackEntry::Instrument(inst.id));
            if ipos != usize::MAX {
                inst.insert_at = rows
                    .iter()
                    .take_while(|r| entry_pos(RackEntry::Row(r.key)) < ipos)
                    .count();
            }
        }
    }

    // Constraints the final order actually breaks: a rule is broken only when EVERY
    // at-home part of the edge ranks below a moved part (D-09). Skipped rows are
    // excluded. Unified rank interleaves `instruments` at their `insert_at` positions.
    let mut rank: BTreeMap<PartKey, usize> = BTreeMap::new();
    let mut unified_pos = 0usize;
    for row_idx in 0..=rows.len() {
        for inst in instruments
            .iter()
            .filter(|i| !i.skipped && i.insert_at == row_idx)
        {
            for &(_, part_key) in inst.keys.values() {
                rank.entry(part_key).or_insert(unified_pos);
            }
            unified_pos += 1;
        }
        if let Some(r) = rows.get(row_idx)
            && !r.skipped
        {
            rank.entry(r.key.part).or_insert(unified_pos);
            unified_pos += 1;
        }
    }
    let mut broken_map: BTreeMap<(PartKey, PartKey), Vec<Ms>> = BTreeMap::new();
    for rule in &rules {
        let Some((&best_home, best_rank)) = rule
            .at_home
            .iter()
            .filter_map(|h| rank.get(h).map(|&r| (h, r)))
            .min_by_key(|&(_, r)| r)
        else {
            continue;
        };
        for &m in &rule.moved {
            if let Some(&m_rank) = rank.get(&m)
                && best_rank > m_rank
            {
                broken_map
                    .entry((best_home, m))
                    .or_default()
                    .extend(&rule.times);
            }
        }
    }
    let broken = broken_map
        .into_iter()
        .map(|((above, below), mut times)| {
            times.sort_unstable();
            times.dedup();
            Broken {
                above,
                below,
                times,
            }
        })
        .collect();

    let check = source.timeline.as_ref().map(|timeline| {
        check(
            source,
            &slots,
            &rows,
            &instruments,
            &sample_of,
            timeline,
            choices,
            ctx,
        )
    });
    Plan {
        rows,
        instruments,
        detected_keysounds,
        overflow_keysounds,
        broken,
        check,
    }
}

type HeardMap = BTreeMap<RowKey, Vec<(Ms, f32, Option<String>)>>;
type PitchedPart<'a> = (PartKey, DetectedPitch, Vec<&'a Row>);

/// Groups pitched sample rows on the same `(SampleSet, Hitsound)` slot (with at least
/// [`MIN_KEYSOUND_KEYS`] distinct MIDI keys) into [`InstrumentRow`] piano-roll channels.
/// Returns `(instruments, folded_row_keys, qualifying_part_count, overflow_pitched_count)`.
#[allow(clippy::too_many_arguments)]
fn fold_keysounds(
    rows: &[Row],
    heard: &HeardMap,
    sample_of: &BTreeMap<PartKey, (String, f32)>,
    comp: &Composition,
    choices: &Choices,
    ctx: Option<&CheckContext<'_>>,
    mania: bool,
    preferred: &[SampleSet],
) -> (Vec<InstrumentRow>, BTreeSet<RowKey>, usize, usize) {
    if comp.pitches.is_empty() {
        return (Vec::new(), BTreeSet::new(), 0, 0);
    }
    // Group pitched rows with a real sample file by their `(SampleSet, Hitsound)` slot so
    // folding never alters a part's home sample set (D-137, D-192). Rows explicitly reusing
    // an existing sample channel stay sample rows.
    let mut by_slot: BTreeMap<(SampleSet, Hitsound), Vec<(&Row, DetectedPitch)>> = BTreeMap::new();
    for row in rows {
        let PartSound::Audio(p) = row.key.part.sound else {
            continue;
        };
        let Some(&pitch) = comp.pitches.get(&p) else {
            continue;
        };
        if row.sample.is_none() {
            continue;
        }
        if ctx.is_some_and(|c| c.existing.contains_key(&row.key)) {
            continue;
        }
        by_slot
            .entry((row.set, row.key.part.hitsound))
            .or_default()
            .push((row, pitch));
    }

    let qualifying_slots: Vec<(SampleSet, Hitsound)> = by_slot
        .iter()
        .filter(|(_, list)| {
            let distinct: BTreeSet<u8> = list.iter().map(|(_, p)| p.key).collect();
            distinct.len() >= MIN_KEYSOUND_KEYS
        })
        .map(|(&slot, _)| slot)
        .collect();
    if qualifying_slots.is_empty() {
        return (Vec::new(), BTreeSet::new(), 0, 0);
    }

    let mut qualifying_parts = 0usize;
    let mut overflow_parts = 0usize;
    let mut next_layer_id = 0usize;
    let mut instruments = Vec::new();
    let mut folded_rows = BTreeSet::new();
    let distinct_sets: BTreeSet<SampleSet> = qualifying_slots.iter().map(|&(s, _)| s).collect();
    let distinct_sounds: BTreeSet<Hitsound> = qualifying_slots.iter().map(|&(_, h)| h).collect();
    let multi_set = distinct_sets.len() > 1;
    let multi_sound = distinct_sounds.len() > 1;

    for (slot_set, hitsound) in qualifying_slots {
        let mut remaining = by_slot.remove(&(slot_set, hitsound)).unwrap_or_default();
        // When Mania splits one part into multiple volume rows, group rows by PartKey so
        // all velocity hits of the same key fold into one kit key with per-note volume.
        let mut by_part: BTreeMap<PartKey, (DetectedPitch, Vec<&Row>)> = BTreeMap::new();
        for (row, pitch) in remaining.drain(..) {
            by_part
                .entry(row.key.part)
                .or_insert_with(|| (pitch, Vec::new()))
                .1
                .push(row);
        }
        // Group parts by detected MIDI key, sorting cleanest & most-used first.
        let mut by_key: BTreeMap<u8, Vec<PitchedPart<'_>>> = BTreeMap::new();
        for (part, (pitch, part_rows)) in by_part {
            by_key
                .entry(pitch.key)
                .or_default()
                .push((part, pitch, part_rows));
        }
        for candidates in by_key.values_mut() {
            candidates.sort_by(|a, b| {
                let a_unres = a.2.iter().any(|r| r.unresolved);
                let b_unres = b.2.iter().any(|r| r.unresolved);
                let a_hits: usize = a.2.iter().map(|r| r.events.len()).sum();
                let b_hits: usize = b.2.iter().map(|r| r.events.len()).sum();
                a_unres
                    .cmp(&b_unres)
                    .then_with(|| b.1.confidence.total_cmp(&a.1.confidence))
                    .then_with(|| b_hits.cmp(&a_hits))
                    .then_with(|| a.0.cmp(&b.0))
            });
        }

        // Pack into up to MAX_INSTRUMENT_LAYERS layers; each layer needs >= MIN_KEYSOUND_KEYS
        // distinct MIDI keys so stray key collisions remain lossless sample rows.
        for layer in 0..MAX_INSTRUMENT_LAYERS {
            let layer_keys: Vec<u8> = by_key
                .iter()
                .filter(|(_, cands)| !cands.is_empty())
                .map(|(&k, _)| k)
                .collect();
            if layer_keys.len() < MIN_KEYSOUND_KEYS {
                break;
            }
            let id = next_layer_id;
            next_layer_id += 1;
            qualifying_parts += layer_keys.len();
            if !choices.group_keysounds || choices.unfolded_instruments.contains(&id) {
                // Still consume the layer so subsequent layer IDs and `qualifying_parts` stay stable.
                for k in layer_keys {
                    if let Some(cands) = by_key.get_mut(&k) {
                        cands.remove(0);
                    }
                }
                continue;
            }
            let mut keys_map: BTreeMap<u8, (String, PartKey)> = BTreeMap::new();
            let mut notes_map: BTreeMap<(Ms, u8), Note> = BTreeMap::new();
            let mut set_counts: BTreeMap<SampleSet, usize> = BTreeMap::new();
            let mut durations: Vec<u32> = Vec::new();
            for k in layer_keys {
                let (part, pitch, part_rows) = by_key.get_mut(&k).unwrap().remove(0);
                let Some(sample_file) = part_rows.first().and_then(|r| r.sample.clone()) else {
                    continue;
                };
                keys_map.insert(k, (sample_file, part));
                durations.push(pitch.duration_ms);
                let reference = sample_of.get(&part).map_or(1.0, |&(_, g)| g).max(1e-6);
                let note_len = Ms::try_from(pitch.duration_ms)
                    .unwrap_or(500)
                    .clamp(125, 2000);
                for row in part_rows {
                    folded_rows.insert(row.key);
                    *set_counts.entry(row.set).or_default() += row.events.len().max(1);
                    if let Some(hits) = heard.get(&row.key) {
                        for &(time, gain, _) in hits {
                            let raw = if mania {
                                let lv = row.key.layer_volume.unwrap_or(100) as f32 / 100.0;
                                (gain / reference).min(1.0) * lv
                            } else {
                                gain / reference
                            };
                            // Quantise to 5 % steps so near-identical mix gains share
                            // custom indices cleanly on export.
                            let vol =
                                ((raw.clamp(0.05, 1.0) * 20.0).round() / 20.0).clamp(0.05, 1.0);
                            let note = Note {
                                time,
                                key: k,
                                length: note_len,
                                volume: vol,
                            };
                            notes_map
                                .entry(note.id())
                                .and_modify(|existing| existing.merge(&note))
                                .or_insert(note);
                        }
                    }
                }
            }
            durations.sort_unstable();
            let length_ms = if durations.is_empty() {
                500
            } else {
                durations[durations.len() / 2]
            };
            let default_set = if slot_set != SampleSet::Auto {
                slot_set
            } else {
                argmax(&set_counts, preferred).map_or(preferred[0], |(s, _)| s)
            };
            let set = choices
                .instrument_sets
                .get(&id)
                .copied()
                .filter(|&s| s != SampleSet::Auto)
                .unwrap_or(default_set);
            let set_word = match slot_set {
                SampleSet::Normal => "Normal",
                SampleSet::Soft => "Soft",
                SampleSet::Drum => "Drum",
                SampleSet::Auto => "Auto",
            };
            let sound_word = match hitsound {
                Hitsound::Normal => "Normal",
                Hitsound::Whistle => "Whistle",
                Hitsound::Finish => "Finish",
                Hitsound::Clap => "Clap",
            };
            let base_name = match (multi_set, multi_sound) {
                (false, false) => "Keysounds".to_owned(),
                (true, false) => format!("{set_word} keysounds"),
                (false, true) => format!("{sound_word} keysounds"),
                (true, true) => format!("{set_word} {} keysounds", sound_word.to_ascii_lowercase()),
            };
            let default_name = if layer == 0 {
                base_name
            } else {
                format!("{base_name} {}", layer + 1)
            };
            let name = choices
                .instrument_names
                .get(&id)
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map_or(default_name, str::to_owned);
            let volume = choices
                .instrument_volumes
                .get(&id)
                .copied()
                .unwrap_or(1.0)
                .clamp(0.05, 1.0);
            instruments.push(InstrumentRow {
                id,
                name,
                set,
                hitsound,
                keys: keys_map,
                notes: notes_map.into_values().collect(),
                length_ms,
                volume,
                insert_at: rows.len(),
                skipped: choices.skipped_instruments.contains(&id),
            });
        }
        if choices.group_keysounds {
            overflow_parts += by_key.values().map(Vec::len).sum::<usize>();
        }
    }
    if choices.group_keysounds {
        // Count distinct pitched parts on non-qualifying (< MIN_KEYSOUND_KEYS) slots too.
        overflow_parts += by_slot
            .values()
            .map(|list| {
                list.iter()
                    .map(|(r, _)| r.key.part)
                    .collect::<BTreeSet<_>>()
                    .len()
            })
            .sum::<usize>();
    }

    (instruments, folded_rows, qualifying_parts, overflow_parts)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum RebuiltPart {
    Imported(PartKey),
    Existing(ChannelId),
}

type RebuiltSlots = BTreeMap<(SampleSet, Hitsound), BTreeMap<RebuiltPart, (u8, usize)>>;

fn slot_of_stem(stem: &str) -> Option<(SampleSet, Hitsound)> {
    let (set, rest) = if let Some(r) = stem.strip_prefix("normal-") {
        (SampleSet::Normal, r)
    } else if let Some(r) = stem.strip_prefix("soft-") {
        (SampleSet::Soft, r)
    } else {
        let r = stem.strip_prefix("drum-")?;
        (SampleSet::Drum, r)
    };
    let sound = match rest {
        "hitnormal" => Hitsound::Normal,
        "hitwhistle" => Hitsound::Whistle,
        "hitfinish" => Hitsound::Finish,
        "hitclap" => Hitsound::Clap,
        _ => return None,
    };
    Some((set, sound))
}

/// Projects the rows and folded instruments onto the source difficulty and compares every edge (§13.3).
#[allow(clippy::too_many_arguments)]
fn check(
    source: &SourceDiff,
    slots: &[Vec<Slot>],
    rows: &[Row],
    instruments: &[InstrumentRow],
    sample_of: &BTreeMap<PartKey, (String, f32)>,
    timeline: &crate::DiffTimeline,
    choices: &Choices,
    ctx: Option<&CheckContext<'_>>,
) -> Check {
    let mut scratch = match ctx {
        Some(ctx) => ctx.project.clone(),
        None => Project::new("check", PathBuf::new()),
    };
    let mut part_of: BTreeMap<PathBuf, RebuiltPart> = BTreeMap::new();
    // Give each existing sample channel a unique synthetic path in `scratch` so `check`
    // can distinguish matched parts from unrelated existing channels.
    if let Some(ctx) = ctx {
        let mut target_part: BTreeMap<ChannelId, PartKey> = ctx.channel_parts.clone();
        for row in rows.iter().filter(|r| !r.skipped) {
            if let Some(&id) = ctx.existing.get(&row.key) {
                target_part.entry(id).or_insert(row.key.part);
            }
        }
        for ch in &mut scratch.channels {
            if ch.kind != ChannelKind::Sample {
                continue;
            }
            if matches!(ch.sample, SampleSource::File { .. }) {
                let path = PathBuf::from(format!("existing-{}", ch.id));
                let rp = target_part
                    .get(&ch.id)
                    .copied()
                    .map_or(RebuiltPart::Existing(ch.id), RebuiltPart::Imported);
                part_of.insert(path.clone(), rp);
                ch.sample = SampleSource::File { path };
            }
        }
    }
    let mut participating: Vec<ChannelId> = Vec::new();
    let add_instrument = |inst: &InstrumentRow,
                          scratch: &mut Project,
                          part_of: &mut BTreeMap<PathBuf, RebuiltPart>,
                          participating: &mut Vec<ChannelId>| {
        let mut variant_keys = BTreeMap::new();
        for (&midi_key, &(_, part_key)) in &inst.keys {
            let file = format!("k{midi_key}.wav");
            variant_keys.insert(midi_key, file);
            let path = PathBuf::from("samples")
                .join("kits")
                .join(format!("check-inst-{}", inst.id))
                .join(format!("k{midi_key}.wav"));
            part_of.insert(path, RebuiltPart::Imported(part_key));
        }
        let kit = Kit {
            library_path: PathBuf::new(),
            name: format!("check-inst-{}", inst.id),
            middle_c: Some(MiddleC::C4),
            variants: vec![KitVariant {
                name: String::new(),
                length_ms: inst.length_ms,
                keys: variant_keys,
            }],
            variant_rule: VariantRule::ByLength,
            cut_at_note_end: false,
        };
        let mut channel =
            Channel::instrument(0, inst.name.clone(), Some(InstrumentSource::Kit(kit)));
        channel.sample_set = inst.set;
        channel.hitsound = inst.hitsound;
        channel.volume = inst.volume;
        channel.notes = inst.notes.clone();
        channel.events = inst.events();
        let id = scratch.add_channel(channel);
        participating.push(id);
    };
    for i in 0..=rows.len() {
        for inst in instruments
            .iter()
            .filter(|inst| !inst.skipped && inst.insert_at == i)
        {
            add_instrument(inst, &mut scratch, &mut part_of, &mut participating);
        }
        let Some(row) = rows.get(i) else {
            continue;
        };
        if row.skipped {
            continue;
        }
        if let Some(ctx) = ctx
            && let Some(&id) = ctx.existing.get(&row.key)
            && let Some(ch) = scratch.channel_mut(id)
        {
            for &t in &row.events {
                if let Err(pos) = ch.events.binary_search(&t) {
                    ch.events.insert(pos, t);
                }
            }
            if !participating.contains(&id) {
                participating.push(id);
            }
            continue;
        }
        let mut channel = Channel::new(0, row.name.clone(), row.set, row.key.part.hitsound);
        channel.volume = row.volume;
        channel.events = row.events.clone();
        if row.sample.is_some() {
            let path = PathBuf::from(format!("row-{i}"));
            part_of.insert(path.clone(), RebuiltPart::Imported(row.key.part));
            channel.sample = SampleSource::File { path };
        }
        let id = scratch.add_channel(channel);
        participating.push(id);
    }
    if let Some(ctx) = ctx
        && ctx.reorder_existing
    {
        let current: Vec<ChannelId> = scratch.channels.iter().map(|c| c.id).collect();
        let new_order = reorder_participating_ids(&current, &participating);
        let mut by_id: BTreeMap<ChannelId, Channel> =
            scratch.channels.drain(..).map(|c| (c.id, c)).collect();
        for id in new_order {
            if let Some(c) = by_id.remove(&id) {
                scratch.channels.push(c);
            }
        }
    }
    let mut skipped: BTreeSet<PartKey> = rows
        .iter()
        .filter(|r| r.skipped)
        .map(|r| r.key.part)
        .collect();
    for inst in instruments.iter().filter(|i| i.skipped) {
        for &(_, part_key) in inst.keys.values() {
            skipped.insert(part_key);
        }
    }
    let diff = DiffProfile::new("source", "source");
    let projection = project(&scratch, &diff, timeline);
    // Rebuilt slots per edge, plus whether the edge's hitnormal is non-silent.
    let mut rebuilt: BTreeMap<usize, (RebuiltSlots, bool)> = BTreeMap::new();
    for package in packages_for(&scratch, &projection) {
        let Target::Edge(i) = package.target else {
            continue;
        };
        let point_set = timeline.edges[i].point_set;
        let resolved = resolve(&package, &scratch.export.default_hitnormal, point_set);
        let mut out: RebuiltSlots = BTreeMap::new();
        let mut non_silent_normal = false;
        for (stem, mixes) in resolved.requirement.slots {
            let Some((slot_set, slot_sound)) = slot_of_stem(&stem) else {
                continue;
            };
            for mix in mixes {
                if slot_sound == Hitsound::Normal && !matches!(mix.source, Source::Silent) {
                    non_silent_normal = true;
                }
                let key = match &mix.source {
                    Source::File { path, .. } => part_of.get(path).copied(),
                    Source::Skin { set, sound }
                        if !(*sound == Hitsound::Normal && *set == point_set) =>
                    {
                        Some(RebuiltPart::Imported(PartKey {
                            sound: PartSound::Skin(*set),
                            hitsound: *sound,
                        }))
                    }
                    _ => None,
                };
                if let Some(key) = key {
                    out.entry((slot_set, slot_sound))
                        .or_default()
                        .entry(key)
                        .and_modify(|(pct, count)| {
                            *pct = (*pct).saturating_add(mix.gain_pct);
                            *count += 1;
                        })
                        .or_insert((mix.gain_pct, 1));
                }
            }
        }
        rebuilt.insert(i, (out, non_silent_normal));
    }
    let mut result = Check::default();
    for (edge, edge_slots) in source.edges.iter().zip(slots) {
        let Some(i) = edge.edge else {
            continue;
        };
        let had_silent_normal = edge_slots
            .iter()
            .any(|s| s.sound == Hitsound::Normal && s.silent);
        let mut want: BTreeMap<(SampleSet, Hitsound), BTreeMap<PartKey, f32>> = BTreeMap::new();
        for slot in edge_slots {
            for &(key, gain) in &slot.parts {
                if !skipped.contains(&key) && !choices.merged.contains_key(&key) {
                    *want
                        .entry((slot.set, slot.sound))
                        .or_default()
                        .entry(key)
                        .or_default() += gain;
                }
            }
        }
        // An edge not in `rebuilt` is Empty, which export resets to a plain skin hitnormal.
        let (got, non_silent_normal) = rebuilt
            .remove(&i)
            .unwrap_or_else(|| (BTreeMap::new(), true));
        if want.is_empty() && got.is_empty() && !had_silent_normal {
            continue;
        }
        result.total += 1;
        if had_silent_normal && non_silent_normal {
            result.silent_normals += 1;
            result
                .different
                .push((edge.time, DiffReason::UnmutedHitnormal));
            continue;
        }
        let has_duplicates = got
            .values()
            .any(|parts| parts.values().any(|&(_, count)| count > 1));
        let same_parts = !has_duplicates
            && want.len() == got.len()
            && want.iter().all(|(slot_key, parts)| {
                got.get(slot_key).is_some_and(|g| {
                    g.len() == parts.len()
                        && parts
                            .keys()
                            .all(|k| g.contains_key(&RebuiltPart::Imported(*k)))
                })
            });
        if !same_parts {
            let reason = if has_duplicates {
                DiffReason::ExtraPart
            } else {
                classify_difference(&want, &got)
            };
            result.different.push((edge.time, reason));
            continue;
        }
        // Gains relative to the loudest part of the whole edge. A chosen sample file
        // carries its own baked amplitude `reference` relative to the sound's loudest
        // copy, so the rebuilt audible amplitude is proportional to `got_pct * reference`.
        let edge_loudest = want
            .values()
            .flat_map(|parts| parts.values())
            .copied()
            .fold(0.0f32, f32::max)
            .max(1e-6);
        let reference_of = |key: &PartKey| sample_of.get(key).map_or(1.0, |&(_, g)| g).max(1e-6);
        let got_loudest = want
            .iter()
            .flat_map(|(slot_key, parts)| {
                parts.keys().map(|key| {
                    f32::from(got[slot_key][&RebuiltPart::Imported(*key)].0) * reference_of(key)
                })
            })
            .fold(0.0f32, f32::max)
            .max(1e-6);
        let close = want.iter().any(|(slot_key, parts)| {
            parts.iter().any(|(key, &g)| {
                let want_pct = g / edge_loudest * 100.0;
                let got_amp =
                    f32::from(got[slot_key][&RebuiltPart::Imported(*key)].0) * reference_of(key);
                let got_pct = got_amp / got_loudest * 100.0;
                (want_pct - got_pct).abs() > 5.5
            })
        });
        if close {
            result.close.push(edge.time);
        } else {
            result.matched += 1;
        }
    }
    result
}

fn classify_difference(
    want: &BTreeMap<(SampleSet, Hitsound), BTreeMap<PartKey, f32>>,
    got: &RebuiltSlots,
) -> DiffReason {
    let want_parts: BTreeSet<PartKey> = want.values().flat_map(|m| m.keys().copied()).collect();
    let mut got_imported: BTreeSet<PartKey> = BTreeSet::new();
    for parts in got.values() {
        for &rp in parts.keys() {
            match rp {
                RebuiltPart::Existing(_) => return DiffReason::ExtraPart,
                RebuiltPart::Imported(k) => {
                    if !want_parts.contains(&k) {
                        return DiffReason::ExtraPart;
                    }
                    got_imported.insert(k);
                }
            }
        }
    }
    if want_parts.iter().any(|k| !got_imported.contains(k)) {
        return DiffReason::MissingPart;
    }
    // Same parts, moved to a different sample set.
    for (&(expected, sound), parts) in want {
        for &k in parts.keys() {
            if let Some(&(got_set, _)) = got
                .iter()
                .find(|&(_, m)| m.contains_key(&RebuiltPart::Imported(k)))
                .map(|(sk, _)| sk)
                && got_set != expected
            {
                return DiffReason::WrongSet {
                    expected,
                    got: got_set,
                    sound,
                };
            }
        }
    }
    DiffReason::MissingPart
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::source::{self, Folder};
    use osu_format::OsuDocument;

    fn folder(names: &[&str]) -> Folder {
        Folder::new(names.iter().map(|&n| (n.to_owned(), 5000)))
    }

    fn comp(files: &[(&str, &[(usize, f32)])], unresolved: &[usize]) -> Composition {
        Composition {
            files: files
                .iter()
                .map(|&(n, c)| (n.to_owned(), c.to_vec()))
                .collect(),
            unresolved: unresolved.iter().copied().collect(),
            pitches: BTreeMap::new(),
        }
    }

    fn doc(objects: &str) -> String {
        format!(
            "osu file format v14\n\n[General]\nSampleSet: Soft\nMode: 0\n\n[Metadata]\nVersion:hs\n\n[TimingPoints]\n0,500,4,2,1,100,1,0\n\n[HitObjects]\n{objects}"
        )
    }

    fn read(text: &str, files: &[&str]) -> SourceDiff {
        source::read(&OsuDocument::parse(text), &folder(files)).unwrap()
    }

    fn row<'a>(p: &'a Plan, name: &str) -> &'a Row {
        p.rows
            .iter()
            .find(|r| r.name == name)
            .unwrap_or_else(|| panic!("no row {name}: {:?}", p.rows))
    }

    const SNARE: usize = 0;
    const TOM: usize = 1;
    const HAT: usize = 2;

    /// A snare alone on Soft clap, a tom alone on Drum clap, both mixed into
    /// `drum-hitclap3`; a hat alone on Soft whistle, moved to Drum whistle by a drum
    /// clap on the same object.
    fn snare_and_tom() -> (SourceDiff, Composition) {
        let objects = [
            // Index 1: snare alone (soft clap), twice.
            "256,192,1000,1,8,0:0:0:0:",
            "256,192,1500,1,8,0:0:0:0:",
            // Index 2: tom alone (drum clap).
            "256,192,2000,1,8,0:3:2:0:",
            // Index 3: snare + tom, mixed into drum-hitclap3.
            "256,192,2500,1,8,0:3:3:0:",
            // Index 1: hat alone on soft whistle, three times.
            "256,192,3000,1,2,0:0:0:0:",
            "256,192,3500,1,2,0:0:0:0:",
            "256,192,4000,1,2,0:0:0:0:",
            // Index 2: hat + tom: the tom's drum set moves the hat to drum-hitwhistle2.
            "256,192,4500,1,10,0:3:2:0:",
        ]
        .join("\n");
        let s = read(
            &doc(&objects),
            &[
                "soft-hitclap.wav",
                "drum-hitclap2.wav",
                "drum-hitclap3.wav",
                "soft-hitwhistle.wav",
                "drum-hitwhistle2.wav",
            ],
        );
        let c = comp(
            &[
                ("soft-hitclap.wav", &[(SNARE, 1.0)]),
                ("drum-hitclap2.wav", &[(TOM, 1.0)]),
                ("drum-hitclap3.wav", &[(SNARE, 0.6), (TOM, 1.0)]),
                ("soft-hitwhistle.wav", &[(HAT, 1.0)]),
                ("drum-hitwhistle2.wav", &[(HAT, 1.0)]),
            ],
            &[],
        );
        (s, c)
    }

    #[test]
    fn a_mixed_snare_keeps_its_soft_home_and_the_tom_ranks_above_it() {
        let (s, c) = snare_and_tom();
        let p = plan(&s, &c, &Choices::default());
        let snare = row(&p, "soft-hitclap");
        assert_eq!(
            (snare.set, snare.key.part.hitsound),
            (SampleSet::Soft, Hitsound::Clap)
        );
        assert_eq!(snare.events, vec![1000, 1500, 2500]);
        assert_eq!(snare.mixes, 1);
        assert!(
            matches!(snare.home, Home::Alone { count: 2, .. }),
            "{:?}",
            snare.home
        );
        let tom = row(&p, "drum-hitclap2");
        assert_eq!(tom.set, SampleSet::Drum);
        assert_eq!(tom.events, vec![2000, 2500, 4500]);
        let pos = |n: &str| p.rows.iter().position(|r| r.name == n).unwrap();
        assert!(pos("drum-hitclap2") < pos("soft-hitclap"), "{:?}", p.rows);
        assert!(p.broken.is_empty());
        // The snare sat at 60 % in its one mix and comes back at 100 % there.
        assert_eq!(snare.volume, 1.0);
        assert_eq!(snare.off_volume, 1);
    }

    #[test]
    fn a_whistle_moved_to_drum_by_a_drum_clap_keeps_its_soft_home() {
        let (s, c) = snare_and_tom();
        let p = plan(&s, &c, &Choices::default());
        // The hat is one row, on Soft whistle, playing at every one of its times.
        let hats: Vec<&Row> = p
            .rows
            .iter()
            .filter(|r| r.key.part.sound == PartSound::Audio(HAT))
            .collect();
        assert_eq!(hats.len(), 1);
        assert_eq!(hats[0].set, SampleSet::Soft);
        assert_eq!(hats[0].events, vec![3000, 3500, 4000, 4500]);
        assert_eq!(hats[0].sample.as_deref(), Some("soft-hitwhistle.wav"));
        assert!(
            matches!(&hats[0].home, Home::Alone { count: 3, moved } if moved == &vec![(SampleSet::Drum, 1)])
        );
        // Rebuilt, every object plays what it did: the snare merges into drum again.
        let check = p.check.unwrap();
        assert!(check.different.is_empty(), "{:?}", check.different);
        assert_eq!(check.total, 8);
    }

    #[test]
    fn a_part_that_never_plays_alone_takes_the_set_it_occurs_in_most() {
        let objects = [
            "256,192,1000,1,2,0:3:2:0:",
            "256,192,1500,1,2,0:3:2:0:",
            "256,192,2000,1,2,0:0:3:0:",
        ]
        .join("\n");
        let s = read(
            &doc(&objects),
            &["drum-hitwhistle2.wav", "soft-hitwhistle3.wav"],
        );
        // Part 5 is only ever heard with part 6.
        let c = comp(
            &[
                ("drum-hitwhistle2.wav", &[(5, 1.0), (6, 0.8)]),
                ("soft-hitwhistle3.wav", &[(5, 1.0), (6, 1.0)]),
            ],
            &[],
        );
        let p = plan(&s, &c, &Choices::default());
        let five = p
            .rows
            .iter()
            .find(|r| r.key.part.sound == PartSound::Audio(5))
            .unwrap();
        assert_eq!(five.set, SampleSet::Drum);
        assert!(
            matches!(five.home, Home::Guessed { count: 2 }),
            "{:?}",
            five.home
        );
    }

    #[test]
    fn a_plain_skin_hitnormal_gets_no_row_but_another_set_does() {
        let objects = ["256,192,1000,1,0,0:0:0:0:", "256,192,1500,1,0,3:0:0:0:"].join("\n");
        let s = read(&doc(&objects), &[]);
        let p = plan(&s, &Composition::default(), &Choices::default());
        assert_eq!(p.rows.len(), 1);
        assert_eq!(p.rows[0].name, "drum-hitnormal (skin)");
        assert_eq!(p.rows[0].events, vec![1500]);
        assert_eq!(p.rows[0].sample, None);
    }

    #[test]
    fn a_priority_cycle_is_broken_and_listed() {
        // A (drum) moves B (soft) at 1000 and 1500; B moves A once at 2000.
        let objects = [
            "256,192,500,1,2,0:3:2:0:", // A alone on drum whistle
            "256,192,600,1,8,0:0:1:0:", // B alone on soft clap
            "256,192,700,1,8,0:0:1:0:",
            "256,192,1000,1,10,0:3:2:0:", // A + B on drum
            "256,192,1500,1,10,0:3:2:0:",
            "256,192,2000,1,10,0:2:4:0:", // B + A on soft
            "256,192,2100,1,2,0:3:2:0:",
        ]
        .join("\n");
        let s = read(
            &doc(&objects),
            &[
                "drum-hitwhistle2.wav",
                "drum-hitclap2.wav",
                "soft-hitclap.wav",
                "soft-hitwhistle4.wav",
                "soft-hitclap4.wav",
            ],
        );
        let c = comp(
            &[
                ("drum-hitwhistle2.wav", &[(0, 1.0)]),
                ("drum-hitclap2.wav", &[(1, 1.0)]),
                ("soft-hitclap.wav", &[(1, 1.0)]),
                ("soft-hitwhistle4.wav", &[(0, 1.0)]),
                ("soft-hitclap4.wav", &[(1, 1.0)]),
            ],
            &[],
        );
        let p = plan(&s, &c, &Choices::default());
        let a = p
            .rows
            .iter()
            .find(|r| r.key.part.sound == PartSound::Audio(0))
            .unwrap();
        let b = p
            .rows
            .iter()
            .find(|r| r.key.part.sound == PartSound::Audio(1))
            .unwrap();
        assert_eq!((a.set, b.set), (SampleSet::Drum, SampleSet::Soft));
        assert_eq!(
            p.rows[0].key.part.sound,
            PartSound::Audio(0),
            "the stronger constraint wins"
        );
        assert_eq!(p.broken.len(), 1);
        assert_eq!(p.broken[0].times, vec![2000]);
        let check = p.check.unwrap();
        assert_eq!(check.different.len(), 1);
        assert_eq!(check.different[0].0, 2000);
        assert!(matches!(
            check.different[0].1,
            DiffReason::WrongSet {
                expected: SampleSet::Soft,
                got: SampleSet::Drum,
                ..
            }
        ));
    }

    #[test]
    fn a_part_gets_its_most_common_gain_and_outliers_are_counted() {
        let objects = [
            "256,192,1000,1,2,0:0:2:0:",
            "256,192,1500,1,2,0:0:2:0:",
            "256,192,2000,1,2,0:0:3:0:",
        ]
        .join("\n");
        let s = read(
            &doc(&objects),
            &["soft-hitwhistle2.wav", "soft-hitwhistle3.wav"],
        );
        let c = comp(
            &[
                ("soft-hitwhistle2.wav", &[(0, 0.5)]),
                ("soft-hitwhistle3.wav", &[(0, 1.0)]),
            ],
            &[],
        );
        let p = plan(&s, &c, &Choices::default());
        assert_eq!(p.rows.len(), 1, "one channel, not one per volume (D-138)");
        // The 50 % copy is the most used, so it's the sample, and the louder copy is
        // the outlier.
        assert_eq!(p.rows[0].sample.as_deref(), Some("soft-hitwhistle2.wav"));
        assert_eq!(p.rows[0].volume, 1.0);
        assert_eq!(
            p.rows[0].off_volume, 1,
            "louder 200 % copy is counted as off-volume"
        );
    }

    #[test]
    fn choices_change_homes_merge_skip_and_reorder() {
        let (s, c) = snare_and_tom();
        let snare = PartKey {
            sound: PartSound::Audio(SNARE),
            hitsound: Hitsound::Clap,
        };
        let tom = PartKey {
            sound: PartSound::Audio(TOM),
            hitsound: Hitsound::Clap,
        };
        let mut choices = Choices::default();
        choices.homes.insert(snare, SampleSet::Drum);
        let p = plan(&s, &c, &choices);
        assert_eq!(row(&p, "soft-hitclap").set, SampleSet::Drum);
        assert_eq!(row(&p, "soft-hitclap").home, Home::Chosen);

        let mut choices = Choices::default();
        choices.merged.insert(snare, tom);
        let p = plan(&s, &c, &choices);
        assert!(p.rows.iter().all(|r| r.key.part != snare));
        assert_eq!(
            row(&p, "drum-hitclap2").events,
            vec![1000, 1500, 2000, 2500, 4500]
        );

        let snare_row = RowKey {
            part: snare,
            layer_volume: None,
        };
        let mut choices = Choices::default();
        choices.skipped.insert(snare_row);
        choices.order = Some(vec![snare_row]);
        let p = plan(&s, &c, &choices);
        assert!(p.rows[0].skipped && p.rows[0].key == snare_row);
        assert!(
            p.check.unwrap().different.is_empty(),
            "a skipped part isn't expected"
        );
    }

    #[test]
    fn mania_keeps_a_row_per_volume_in_column_order() {
        let text = "osu file format v14\n\n[General]\nSampleSet: Soft\nMode: 3\n\n[TimingPoints]\n0,500,4,2,0,100,1,0\n\n[HitObjects]\n448,192,1000,1,8,2:2:0:100:snare\n64,192,1000,1,0,1:1:0:100:kick\n64,192,2000,1,0,1:1:0:60:kick\n";
        let s = read(text, &["kick.wav", "snare.wav"]);
        let c = comp(
            &[("kick.wav", &[(0, 1.0)]), ("snare.wav", &[(1, 1.0)])],
            &[],
        );
        let p = plan(&s, &c, &Choices::default());
        let names: Vec<(&str, f32)> = p.rows.iter().map(|r| (r.name.as_str(), r.volume)).collect();
        assert_eq!(
            names,
            vec![("kick 100%", 1.0), ("kick 60%", 0.6), ("snare", 1.0)]
        );
        assert_eq!(p.rows[2].set, SampleSet::Soft);
        assert!(p.check.is_none());
    }

    #[test]
    fn disjunctive_constraints_avoid_spurious_priority_cycles() {
        // D1 (Drum whistle) + D2 (Drum finish) + S (Soft clap) play together on Drum
        // twice; S + D2 play together on Soft once. Order D1 > S > D2 satisfies BOTH
        // edges with zero broken constraints.
        let objects = [
            "256,192,100,1,2,0:3:2:0:",   // D1 alone on Drum whistle
            "256,192,200,1,4,0:3:2:0:",   // D2 alone on Drum finish
            "256,192,300,1,8,0:2:1:0:",   // S alone on Soft clap
            "256,192,1000,1,14,0:3:2:0:", // D1 + D2 + S on Drum
            "256,192,1500,1,14,0:3:2:0:", // D1 + D2 + S on Drum
            "256,192,2000,1,12,0:2:3:0:", // S + D2 on Soft
        ]
        .join("\n");
        let s = read(
            &doc(&objects),
            &[
                "drum-hitwhistle2.wav",
                "drum-hitfinish2.wav",
                "drum-hitclap2.wav",
                "soft-hitclap.wav",
                "soft-hitfinish3.wav",
                "soft-hitclap3.wav",
            ],
        );
        let c = comp(
            &[
                ("drum-hitwhistle2.wav", &[(0, 1.0)]),
                ("drum-hitfinish2.wav", &[(1, 1.0)]),
                ("drum-hitclap2.wav", &[(2, 1.0)]),
                ("soft-hitclap.wav", &[(2, 1.0)]),
                ("soft-hitfinish3.wav", &[(1, 1.0)]),
                ("soft-hitclap3.wav", &[(2, 1.0)]),
            ],
            &[],
        );
        let p = plan(&s, &c, &Choices::default());
        assert!(p.broken.is_empty(), "valid order exists: {:?}", p.broken);
        let pos = |audio: usize| {
            p.rows
                .iter()
                .position(|r| r.key.part.sound == PartSound::Audio(audio))
                .unwrap()
        };
        assert!(pos(0) < pos(2) && pos(2) < pos(1), "{:?}", p.rows);
        assert!(p.check.unwrap().different.is_empty());
    }

    #[test]
    fn same_home_additions_do_not_cancel_each_other_out() {
        // Soft clap plays 4x with Soft whistle on Soft, and 1x with Drum finish on Drum.
        // Whistle is anchored on Soft, finish is anchored on Drum. Clap's home stays Soft.
        let objects = [
            "256,192,100,1,2,0:2:1:0:",   // whistle alone Soft
            "256,192,200,1,4,0:3:2:0:",   // finish alone Drum
            "256,192,1000,1,10,0:2:1:0:", // whistle + clap on Soft
            "256,192,1500,1,10,0:2:1:0:",
            "256,192,2000,1,10,0:2:1:0:",
            "256,192,2500,1,10,0:2:1:0:",
            "256,192,3000,1,12,0:3:2:0:", // finish + clap on Drum
        ]
        .join("\n");
        let s = read(
            &doc(&objects),
            &[
                "soft-hitwhistle.wav",
                "soft-hitclap.wav",
                "drum-hitfinish2.wav",
                "drum-hitclap2.wav",
            ],
        );
        let c = comp(
            &[
                ("soft-hitwhistle.wav", &[(0, 1.0)]),
                ("soft-hitclap.wav", &[(1, 1.0)]),
                ("drum-hitfinish2.wav", &[(2, 1.0)]),
                ("drum-hitclap2.wav", &[(1, 1.0)]),
            ],
            &[],
        );
        let p = plan(&s, &c, &Choices::default());
        let clap = p
            .rows
            .iter()
            .find(|r| r.key.part.sound == PartSound::Audio(1))
            .unwrap();
        assert_eq!(clap.set, SampleSet::Soft);
    }

    #[test]
    fn check_reports_silent_hitnormals_and_uses_per_edge_gains() {
        // Edge 1000: 44-byte blank soft-hitnormal2 + soft-hitclap2.
        // Edge 2000: 100 % finish + 50 % clap on the same edge (exact match, not Close).
        let objects = [
            "256,192,1000,1,8,0:0:2:0:",
            "256,192,2000,1,12,0:0:3:0:",
            "256,192,2500,1,8,0:0:3:0:",
        ]
        .join("\n");
        let f = Folder::new([
            ("soft-hitnormal2.wav".into(), 44),
            ("soft-hitclap2.wav".into(), 5000),
            ("soft-hitfinish3.wav".into(), 5000),
            ("soft-hitclap3.wav".into(), 5000),
        ]);
        let s = source::read(&OsuDocument::parse(&doc(&objects)), &f).unwrap();
        let c = comp(
            &[
                ("soft-hitclap2.wav", &[(0, 0.5)]),
                ("soft-hitclap3.wav", &[(0, 0.5)]),
                ("soft-hitfinish3.wav", &[(1, 1.0)]),
            ],
            &[],
        );
        let p = plan(&s, &c, &Choices::default());
        let check = p.check.unwrap();
        assert_eq!(check.silent_normals, 1);
        assert_eq!(check.different, vec![(1000, DiffReason::UnmutedHitnormal)]);
        // Edge 2000 has finish at 1.0 and clap at 0.5; the chosen clap sample is already
        // baked at 0.5, so default channel volume 1.0 reproduces the exact 0.5 : 1.0 ratio.
        assert!(
            !check.close.contains(&2000),
            "default volume on 0.5 reference matches per-edge gain: {check:?}"
        );
        let clap_row = p
            .rows
            .iter()
            .find(|r| r.key.part.sound == PartSound::Audio(0))
            .unwrap()
            .key;
        let mut choices = Choices::default();
        choices.volumes.insert(clap_row, 0.5);
        let p2 = plan(&s, &c, &choices);
        let check2 = p2.check.unwrap();
        assert!(
            check2.close.contains(&2000),
            "setting 50 % channel volume on a 0.5 reference plays at 25 % (-6 dB): {check2:?}"
        );
    }

    #[test]
    fn check_with_context_catches_existing_channel_order_inversion_and_reorders() {
        let (s, c) = snare_and_tom();
        let mut project = Project::new("open", PathBuf::new());
        let mut existing_snare = Channel::new(0, "My Snare", SampleSet::Soft, Hitsound::Clap);
        existing_snare.sample = SampleSource::File {
            path: PathBuf::from("samples/snare.wav"),
        };
        let snare_id = project.add_channel(existing_snare);
        let snare_part = PartKey {
            sound: PartSound::Audio(SNARE),
            hitsound: Hitsound::Clap,
        };
        let snare_row = RowKey {
            part: snare_part,
            layer_volume: None,
        };
        let mut ctx = CheckContext {
            project: &project,
            existing: BTreeMap::from([(snare_row, snare_id)]),
            reorder_existing: false,
            channel_parts: BTreeMap::from([(snare_id, snare_part)]),
        };
        // Without reordering, existing snare stays above the new Drum tom -> 2500 & 4500 break?
        // At 2500, snare (Soft) beats tom (Drum), so drum-hitclap3 rebuilds as soft-hitclap!
        let p = plan_with_context(&s, &c, &Choices::default(), Some(&ctx));
        let check = p.check.unwrap();
        assert!(
            check.different.iter().any(|(t, _)| *t == 2500),
            "check catches snare above tom: {check:?}"
        );
        // With reorder_existing = true, tom moves above snare and 2500 rebuilds cleanly!
        ctx.reorder_existing = true;
        let p2 = plan_with_context(&s, &c, &Choices::default(), Some(&ctx));
        assert!(p2.check.unwrap().different.is_empty());
    }

    #[test]
    fn six_or_more_pitched_parts_fold_into_piano_roll_instrument_and_rebuild_exactly() {
        // 6 pitched soft-hitwhistle notes (C4..A4) + 1 unpitched drum-hitclap snare + 1 chord mix.
        let files = [
            "soft-hitwhistle2.wav",
            "soft-hitwhistle3.wav",
            "soft-hitwhistle4.wav",
            "soft-hitwhistle5.wav",
            "soft-hitwhistle6.wav",
            "soft-hitwhistle7.wav",
            "soft-hitwhistle8.wav", // chord of C4 + E4
            "drum-hitclap2.wav",
        ];
        let f = folder(&files);
        let objects = [
            "256,192,1000,1,2,0:0:2:0:", // C4
            "256,192,1500,1,2,0:0:3:0:", // D4
            "256,192,2000,1,2,0:0:4:0:", // E4
            "256,192,2500,1,2,0:0:5:0:", // F4
            "256,192,3000,1,2,0:0:6:0:", // G4
            "256,192,3500,1,2,0:0:7:0:", // A4
            "256,192,4000,1,2,0:0:8:0:", // chord C4 + E4
            "256,192,4500,1,8,0:3:2:0:", // drum clap
        ]
        .join("\n");
        let s = source::read(&OsuDocument::parse(&doc(&objects)), &f).unwrap();
        let midi_keys = [60u8, 62, 64, 65, 67, 69];
        let mut comp_files = BTreeMap::new();
        let mut pitches = BTreeMap::new();
        for (i, &k) in midi_keys.iter().enumerate() {
            comp_files.insert(format!("soft-hitwhistle{}.wav", i + 2), vec![(i, 1.0)]);
            pitches.insert(
                i,
                DetectedPitch {
                    key: k,
                    confidence: 0.95,
                    duration_ms: 400,
                },
            );
        }
        comp_files.insert("soft-hitwhistle8.wav".into(), vec![(0, 1.0), (2, 0.8)]);
        comp_files.insert("drum-hitclap2.wav".into(), vec![(6, 1.0)]);
        let c = Composition {
            files: comp_files,
            unresolved: BTreeSet::new(),
            pitches,
        };

        let p = plan(&s, &c, &Choices::default());
        assert_eq!(p.detected_keysounds, 6);
        assert_eq!(p.instruments.len(), 1);
        assert_eq!(
            p.rows.len(),
            1,
            "only the unpitched drum clap stays a sample row"
        );
        let inst = &p.instruments[0];
        assert_eq!(inst.set, SampleSet::Soft);
        assert_eq!(inst.hitsound, Hitsound::Whistle);
        assert_eq!(inst.keys.len(), 6);
        // 6 solo notes + 2 chord notes at 4000 ms = 8 notes.
        assert_eq!(inst.notes.len(), 8);
        assert_eq!(
            inst.notes.iter().filter(|n| n.time == 4000).count(),
            2,
            "chord at 4000 ms unfolds into two simultaneous piano-roll notes"
        );
        let chk = p.check.as_ref().unwrap();
        assert!(chk.different.is_empty(), "check should match: {chk:?}");
        assert_eq!(chk.matched, 8);

        // Turning off `group_keysounds` unfolds them back into 6 sample rows while keeping
        // `detected_keysounds == 6` so the toggle stays visible.
        let flat = Choices {
            group_keysounds: false,
            ..Choices::default()
        };
        let p_flat = plan(&s, &c, &flat);
        assert_eq!(p_flat.detected_keysounds, 6);
        assert!(p_flat.instruments.is_empty());
        assert_eq!(p_flat.rows.len(), 7);
    }

    #[test]
    fn keysound_folding_keeps_sample_sets_apart_and_honors_priority() {
        // 6 Soft-Whistle keys + 6 Drum-Whistle keys + 1 Drum-Clap that plays over a Soft key
        // at 7000 ms (forcing Drum-Clap to rank above the Soft instrument).
        let files = [
            "soft-hitwhistle2.wav",
            "soft-hitwhistle3.wav",
            "soft-hitwhistle4.wav",
            "soft-hitwhistle5.wav",
            "soft-hitwhistle6.wav",
            "soft-hitwhistle7.wav",
            "drum-hitwhistle2.wav",
            "drum-hitwhistle3.wav",
            "drum-hitwhistle4.wav",
            "drum-hitwhistle5.wav",
            "drum-hitwhistle6.wav",
            "drum-hitwhistle7.wav",
            "drum-hitwhistle8.wav", // Soft C4 moved to Drum when played with Drum-Clap
            "drum-hitclap2.wav",
            "drum-hitclap8.wav",
        ];
        let f = folder(&files);
        let objects = [
            "256,192,1000,1,2,0:2:2:0:",
            "256,192,1500,1,2,0:2:3:0:",
            "256,192,2000,1,2,0:2:4:0:",
            "256,192,2500,1,2,0:2:5:0:",
            "256,192,3000,1,2,0:2:6:0:",
            "256,192,3500,1,2,0:2:7:0:",
            "256,192,4000,1,2,0:3:2:0:",
            "256,192,4500,1,2,0:3:3:0:",
            "256,192,5000,1,2,0:3:4:0:",
            "256,192,5500,1,2,0:3:5:0:",
            "256,192,6000,1,2,0:3:6:0:",
            "256,192,6500,1,2,0:3:7:0:",
            "256,192,7000,1,8,0:3:2:0:",  // solo Drum-Clap
            "256,192,7500,1,10,0:3:8:0:", // Drum-Clap + Soft C4 on Drum addition set
        ]
        .join("\n");
        let s = source::read(&OsuDocument::parse(&doc(&objects)), &f).unwrap();
        let midi_keys = [60u8, 62, 64, 65, 67, 69];
        let mut comp_files = BTreeMap::new();
        let mut pitches = BTreeMap::new();
        for (i, &k) in midi_keys.iter().enumerate() {
            comp_files.insert(format!("soft-hitwhistle{}.wav", i + 2), vec![(i, 1.0)]);
            pitches.insert(
                i,
                DetectedPitch {
                    key: k,
                    confidence: 0.95,
                    duration_ms: 400,
                },
            );
            comp_files.insert(format!("drum-hitwhistle{}.wav", i + 2), vec![(6 + i, 1.0)]);
            pitches.insert(
                6 + i,
                DetectedPitch {
                    key: k,
                    confidence: 0.95,
                    duration_ms: 400,
                },
            );
        }
        comp_files.insert("drum-hitwhistle8.wav".into(), vec![(0, 1.0)]);
        comp_files.insert("drum-hitclap2.wav".into(), vec![(12, 1.0)]);
        comp_files.insert("drum-hitclap8.wav".into(), vec![(12, 1.0)]);
        let c = Composition {
            files: comp_files,
            unresolved: BTreeSet::new(),
            pitches,
        };
        let p = plan(&s, &c, &Choices::default());
        assert_eq!(p.instruments.len(), 2);
        let sets: BTreeSet<SampleSet> = p.instruments.iter().map(|i| i.set).collect();
        assert_eq!(sets, BTreeSet::from([SampleSet::Soft, SampleSet::Drum]));
        assert!(p.broken.is_empty(), "priority should hold: {:?}", p.broken);
        let chk = p.check.as_ref().unwrap();
        assert!(
            chk.different.is_empty(),
            "both sets and Drum-Clap over Soft keysound must rebuild cleanly: {chk:?}"
        );
    }
}
