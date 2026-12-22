// SPDX-License-Identifier: MIT
// Copyright (c) 2026 hitsounds-rs contributors
// Parts ported from Mapping Tools, copyright (c) 2019-2026 OliBomby and contributors
// https://github.com/SEApodEErman/hitsounds-rs

//! Packing: turn "these channels sound at this moment" into osu! object fields plus
//! a mapset-wide set of custom indices whose sample files reproduce the mix.
//!
//! Ported from Mapping Tools (`SamplePackage.cs`, `CustomIndex.cs`,
//! `HitsoundStudioEngine.cs`); see THIRD_PARTY_NOTICES.md. Rules:
//!
//! * **Hierarchy (D-09).** Channel order is priority. The normal set at a moment is
//!   the set of the highest-priority hitnormal channel; every hitnormal channel at
//!   that moment is mixed into `<normalSet>-hitnormal<idx>`. The addition set is the
//!   set of the highest-priority addition channel; all whistles are mixed into
//!   `<additionSet>-hitwhistle<idx>`, and likewise for finish/clap.
//! * **Custom index.** 12 slots (3 sets x 4 sounds), each holding the set of sources
//!   that must be mixed into that file. Indices are merged greedily when compatible.
//! * **Volume.** The loudest sample at a moment sets the greenline volume; quieter
//!   samples are baked into the mix at their relative gain.

use crate::project::DefaultHitnormal;
use crate::projection::{HitKind, ProjectedHit, Projection, Target};
use crate::{Channel, ChannelId, Ms, Project, SampleFxKey, SampleSource, Stacked};
use osu_format::sample::{sample_file_stem, slider_file_stem};
use osu_format::{Hitsound, SampleSet};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

/// Audio identity of something that can be mixed into a sample file.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Source {
    /// osu! default sound from the user's skin folder.
    Skin {
        set: SampleSet,
        sound: Hitsound,
    },
    SkinSlider {
        set: SampleSet,
        sound: SliderSound,
    },
    File {
        path: PathBuf,
        /// The sample shaping baked into the file (D-203). Part of the identity: one
        /// file shaped two ways is two sources.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fx: Option<SampleFxKey>,
    },
    /// 44-byte silent file.
    Silent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SliderSound {
    Slide,
    Whistle,
    Tick,
}

impl SliderSound {
    pub fn stem(self, set: SampleSet, index: u32) -> Option<String> {
        slider_file_stem(
            set,
            match self {
                Self::Slide => "sliderslide",
                Self::Whistle => "sliderwhistle",
                Self::Tick => "slidertick",
            },
            index,
        )
    }
}

/// A source at a gain relative to the loudest sample of its moment.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SourceMix {
    pub source: Source,
    /// Whole percent (D-207).
    pub gain_pct: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PackedSample {
    /// 0 = highest. Synthetic fills use `usize::MAX`.
    pub priority: usize,
    pub set: SampleSet,
    pub sound: Hitsound,
    pub source: Source,
    /// Linear 0..=1.
    pub volume: f32,
}

/// Everything sounding at one target of one difficulty.
#[derive(Debug, Clone, PartialEq)]
pub struct Package {
    pub time: Ms,
    pub target: Target,
    pub samples: Vec<PackedSample>,
    /// An empty object whose fallback is the project's default hitnormal (D-202):
    /// [`resolve`] gives it that hitnormal.
    pub default_hitnormal: bool,
}

/// The 12-slot requirement or assignment for one custom index.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomIndex {
    pub index: Option<u32>,
    /// Keyed by slot stem, e.g. `soft-hitnormal`. Empty/absent = don't care.
    pub slots: BTreeMap<String, BTreeSet<SourceMix>>,
}

impl CustomIndex {
    fn get(&self, key: &str) -> Option<&BTreeSet<SourceMix>> {
        self.slots.get(key).filter(|s| !s.is_empty())
    }

    /// Every non-empty slot of `other` is exactly ours.
    pub fn fits(&self, other: &CustomIndex) -> bool {
        other
            .slots
            .iter()
            .filter(|(_, v)| !v.is_empty())
            .all(|(k, v)| self.get(k) == Some(v))
    }

    /// No slot where both are non-empty and differ.
    pub fn can_merge(&self, other: &CustomIndex) -> bool {
        other
            .slots
            .iter()
            .filter(|(_, v)| !v.is_empty())
            .all(|(k, v)| self.get(k).is_none_or(|mine| mine == v))
    }

    pub fn merge_with(&mut self, other: &CustomIndex) {
        for (k, v) in &other.slots {
            self.slots
                .entry(k.clone())
                .or_default()
                .extend(v.iter().cloned());
        }
        if self.index.is_none() {
            self.index = other.index;
        }
    }

    /// Whether `slot` needs a file in the beatmap folder. A slot whose only content
    /// is the matching skin sound at full gain needs none: osu! falls back to the skin
    /// when the indexed file is missing (D-144 extends this to `SkinSlider`).
    pub fn needs_file(slot: &str, mixes: &BTreeSet<SourceMix>) -> bool {
        match mixes.iter().collect::<Vec<_>>().as_slice() {
            [
                SourceMix {
                    source: Source::Skin { set, sound },
                    gain_pct: 100,
                },
            ] => sample_file_stem(*set, *sound, 1).as_deref() != Some(slot),
            [
                SourceMix {
                    source: Source::SkinSlider { set, sound },
                    gain_pct: 100,
                },
            ] => sound.stem(*set, 1).as_deref() != Some(slot),
            _ => true,
        }
    }
}

/// The object-level result for one package.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedPackage {
    pub time: Ms,
    pub target: Target,
    pub normal_set: SampleSet,
    pub addition_set: SampleSet,
    pub whistle: bool,
    pub finish: bool,
    pub clap: bool,
    /// osu! volume 5..=100 for the greenline.
    pub volume: u32,
    pub requirement: CustomIndex,
}

/// Builds packages for sounding edges and custom ticks. Muted ends are written
/// directly by export.
///
/// An instrument channel adds one sample per note of the moments that landed on the
/// hit, all on the channel's slot, at `channel.volume × note.volume` (D-98). The
/// loudest sample of the package then sets the greenline volume and the rest mix in
/// relative to it, as for any channel, so a lone note costs no extra file. A note
/// whose key the source lacks makes no sound (D-99).
pub fn packages_for(project: &Project, projection: &Projection) -> Vec<Package> {
    let channels = channel_index(project);
    sounding(projection)
        .map(|hit| package(&channels, hit))
        .collect()
}

/// The hits of a projection that play something.
fn sounding(projection: &Projection) -> impl Iterator<Item = &ProjectedHit> {
    projection
        .hits
        .iter()
        .filter(|h| matches!(h.kind, HitKind::Matched | HitKind::Fallback))
}

fn channel_index(project: &Project) -> HashMap<ChannelId, (usize, &Channel)> {
    project
        .channels
        .iter()
        .enumerate()
        .map(|(priority, ch)| (ch.id, (priority, ch)))
        .collect()
}

fn package(channels: &HashMap<ChannelId, (usize, &Channel)>, hit: &ProjectedHit) -> Package {
    let mut samples = Vec::new();
    // The rule of the channel each sample comes from, kept beside it (D-178).
    let mut rules = Vec::new();
    for &id in &hit.channels {
        let Some(&(priority, ch)) = channels.get(&id) else {
            continue;
        };
        let sample = |source, volume| PackedSample {
            priority,
            set: ch.sample_set,
            sound: ch.hitsound,
            source,
            volume,
        };
        if ch.is_instrument() {
            let Some(instrument) = &ch.instrument else {
                continue;
            };
            for &(c, t) in &hit.events {
                if c != id {
                    continue;
                }
                for note in ch.notes_at(t) {
                    if let Some(path) = instrument.note_file(note) {
                        let gain = ch.gain_at(hit.time) * note.volume;
                        samples.push(sample(Source::File { path, fx: None }, gain));
                        rules.push(ch.stacked);
                    }
                }
            }
        } else {
            let source = match &ch.sample {
                SampleSource::SkinDefault => Source::Skin {
                    set: ch.sample_set,
                    sound: ch.hitsound,
                },
                SampleSource::File { path } => Source::File {
                    path: path.clone(),
                    fx: ch.sample_fx.to_key(), // D-203
                },
            };
            // D-179: the level curve sets the channel's share of the mix at this hit.
            samples.push(sample(source, ch.gain_at(hit.time)));
            rules.push(ch.stacked);
        }
    }
    stack(&mut samples, &rules);
    Package {
        time: hit.time,
        target: hit.target,
        samples,
        // D-202: a fallback with no channel is the default hitnormal.
        default_hitnormal: hit.kind == HitKind::Fallback && hit.channels.is_empty(),
    }
}

/// Applies each channel's *when stacked* rule (D-178, refines D-09). A sample whose
/// channel shares the moment with a higher channel that sounds is kept (the hierarchy
/// merge), dropped, or moved into the slot of the moment's highest channel, so its audio
/// is mixed into that channel's sample file and it sets no hitsound of its own. The
/// highest channel, and a channel on its own, always play their own slot.
fn stack(samples: &mut Vec<PackedSample>, rules: &[Stacked]) {
    let Some(top) = samples.iter().min_by_key(|s| s.priority) else {
        return;
    };
    let (priority, set, sound) = (top.priority, top.set, top.sound);
    let mut rules = rules.iter();
    samples.retain_mut(|s| {
        let rule = rules.next().copied().unwrap_or_default();
        if s.priority == priority {
            return true;
        }
        match rule {
            Stacked::Keep => true,
            Stacked::Drop => false,
            Stacked::Mix => {
                s.set = set;
                s.sound = sound;
                true
            }
        }
    });
}

/// A hit whose channel's *when stacked* rule acted on it (D-178), for the editor's marks.
#[derive(Debug, Clone, PartialEq)]
pub struct StackedHit {
    /// The event as `(channel, event time)`.
    pub event: (ChannelId, Ms),
    pub target: Target,
    pub rule: Stacked,
    /// The moment's highest sounding channel: what it was dropped under or mixed into.
    pub under: ChannelId,
}

/// Every hit of a projection that a *drop* or *mix* rule acted on (D-178).
pub fn stacked_hits(project: &Project, projection: &Projection) -> Vec<StackedHit> {
    let channels = channel_index(project);
    let sounds = |id: &ChannelId, hit: &ProjectedHit| {
        let Some(&(_, ch)) = channels.get(id) else {
            return false;
        };
        match (&ch.instrument, ch.is_instrument()) {
            (_, false) => true,
            (None, true) => false,
            (Some(instrument), true) => hit.events.iter().any(|&(c, t)| {
                c == *id
                    && ch
                        .notes_at(t)
                        .iter()
                        .any(|n| instrument.note_file(n).is_some())
            }),
        }
    };
    let mut out = Vec::new();
    for hit in sounding(projection) {
        let Some(top) = hit
            .channels
            .iter()
            .filter(|id| sounds(id, hit))
            .min_by_key(|id| channels[id].0)
        else {
            continue;
        };
        for &(c, t) in &hit.events {
            let Some(&(_, ch)) = channels.get(&c) else {
                continue;
            };
            if c != *top && !ch.stacked.is_keep() && sounds(&c, hit) {
                out.push(StackedHit {
                    event: (c, t),
                    target: hit.target,
                    rule: ch.stacked,
                    under: *top,
                });
            }
        }
    }
    out
}

/// A moment where channels of different sample sets play the same kind of sound, so
/// the hierarchy (D-09) mixes the lower ones into the top one's set. In the map's own
/// samples it sounds as built; with the skin's samples (a player ignoring beatmap
/// hitsounds) only the top set's sound plays there (D-125).
#[derive(Debug, Clone, PartialEq)]
pub struct SetClash {
    pub time: Ms,
    pub target: Target,
    /// Additions (whistle, finish, clap) rather than hitnormals.
    pub additions: bool,
    /// The highest channel of the kind, whose set the others take.
    pub winner: ChannelId,
    /// Lower channels of another set, in priority order.
    pub merged: Vec<ChannelId>,
    /// The merged channels' events that landed here, as `(channel, event time)`, so the
    /// editor can mark those hits (D-134). None for a fallback.
    pub events: Vec<(ChannelId, Ms)>,
}

/// Every [`SetClash`] of a difficulty's projection, from the samples that actually
/// sound: a note on a key its kit lacks takes part in nothing.
pub fn set_clashes(project: &Project, projection: &Projection) -> Vec<SetClash> {
    let id = |priority: usize| project.channels.get(priority).map(|c| c.id);
    let channels = channel_index(project);
    let mut clashes = Vec::new();
    for hit in sounding(projection) {
        let package = package(&channels, hit);
        for additions in [false, true] {
            let group = || {
                package.samples.iter().filter(move |s| {
                    s.set != SampleSet::Auto && (s.sound != Hitsound::Normal) == additions
                })
            };
            let Some(top) = group().min_by_key(|s| s.priority) else {
                continue;
            };
            let mut merged: Vec<usize> = group()
                .filter(|s| s.set != top.set)
                .map(|s| s.priority)
                .collect();
            merged.sort_unstable();
            merged.dedup();
            if let (Some(winner), false) = (id(top.priority), merged.is_empty()) {
                let merged: Vec<ChannelId> = merged.into_iter().filter_map(id).collect();
                clashes.push(SetClash {
                    time: package.time,
                    target: package.target,
                    additions,
                    winner,
                    events: hit
                        .events
                        .iter()
                        .filter(|(c, _)| merged.contains(c))
                        .copied()
                        .collect(),
                    merged,
                });
            }
        }
    }
    clashes
}

fn top_set<'a>(samples: impl Iterator<Item = &'a PackedSample>) -> Option<SampleSet> {
    samples
        .filter(|s| s.set != SampleSet::Auto)
        .min_by_key(|s| s.priority)
        .map(|s| s.set)
}

/// Applies the hierarchy rule and volume balancing to one package. `point_set` is the
/// set the difficulty's greenlines give the edge ([`crate::projection::Edge::point_set`]).
/// `default_hitnormal` is what plays where no channel gives the hitnormal (D-202).
pub fn resolve(
    package: &Package,
    default_hitnormal: &DefaultHitnormal,
    point_set: SampleSet,
) -> ResolvedPackage {
    if package.default_hitnormal {
        return resolve_default_hitnormal(package, default_hitnormal, point_set);
    }
    let normals = || {
        package
            .samples
            .iter()
            .filter(|s| s.sound == Hitsound::Normal)
    };
    let additions = || package.samples.iter().filter(|s| s.sound.is_addition());
    let lone = normals().next().is_none();

    // With no hitnormal channel, the hitnormal takes the difficulty's set (D-91), the
    // project's fixed set (D-78) or the custom file's set (D-202), otherwise the top
    // addition's set as in Mapping Tools (D-31).
    let default_set = default_hitnormal.hitnormal_set(point_set);
    let normal_set = top_set(normals())
        .or(default_set)
        .or_else(|| top_set(additions()))
        .unwrap_or(SampleSet::Soft);
    let addition_set = top_set(additions()).unwrap_or(normal_set);

    // D-202: a fixed volume under lone additions takes part in the moment's volume; a
    // matched one (and any layered under real hitnormals) does not.
    let fixed = default_hitnormal.fixed_volume();
    let mut max_vol = max_volume(package);
    if lone && let Some(v) = fixed {
        max_vol = max_vol.max(v);
    }

    let mut requirement = CustomIndex::default();
    let mut put = |set: SampleSet, sound: Hitsound, mix: SourceMix| {
        if let Some(key) = sample_file_stem(set, sound, 1) {
            requirement.slots.entry(key).or_default().insert(mix);
        }
    };
    for s in package.samples.iter() {
        let slot_set = if s.sound == Hitsound::Normal {
            normal_set
        } else {
            addition_set
        };
        put(
            slot_set,
            s.sound,
            SourceMix {
                source: s.source.clone(),
                gain_pct: relative_gain(s.volume, max_vol),
            },
        );
    }
    let default_gain = fixed.map_or(100, |v| relative_gain(v, max_vol).min(100));
    if lone {
        // Hitnormal always plays in standard/catch; decide what it is.
        put(
            normal_set,
            Hitsound::Normal,
            SourceMix {
                source: default_hitnormal.source_in(normal_set),
                gain_pct: default_gain,
            },
        );
    } else if default_hitnormal.merge_with_hitnormals && !default_hitnormal.is_silent() {
        // D-202: layered under the winning hitnormal slot, here and not in `package()`
        // so set clashes and *when stacked* rules never see it.
        let source = default_hitnormal.source_in(default_set.unwrap_or(normal_set));
        if let Some(key) = sample_file_stem(normal_set, Hitsound::Normal, 1) {
            let slot = requirement.slots.entry(key).or_default();
            if !slot.iter().any(|m| m.source == source) {
                slot.insert(SourceMix {
                    source,
                    gain_pct: default_gain,
                });
            }
        }
    }

    let has = |h: Hitsound| package.samples.iter().any(|s| s.sound == h);
    ResolvedPackage {
        time: package.time,
        target: package.target,
        normal_set,
        addition_set,
        whistle: has(Hitsound::Whistle),
        finish: has(Hitsound::Finish),
        clap: has(Hitsound::Clap),
        volume: point_volume(max_vol),
        requirement,
    }
}

/// An empty object playing the default hitnormal (D-202): its own set, so a soft custom
/// file reaches normal-set sections too, at its fixed volume or full volume. The master
/// envelope scales the greenline afterwards (D-44).
fn resolve_default_hitnormal(
    package: &Package,
    default_hitnormal: &DefaultHitnormal,
    point_set: SampleSet,
) -> ResolvedPackage {
    let set = default_hitnormal
        .hitnormal_set(point_set)
        .or((point_set != SampleSet::Auto).then_some(point_set))
        .unwrap_or(SampleSet::Soft);
    let mut requirement = CustomIndex::default();
    if let Some(key) = sample_file_stem(set, Hitsound::Normal, 1) {
        requirement.slots.insert(
            key,
            BTreeSet::from([SourceMix {
                source: default_hitnormal.source_in(set),
                gain_pct: 100,
            }]),
        );
    }
    ResolvedPackage {
        time: package.time,
        target: package.target,
        normal_set: set,
        addition_set: set,
        whistle: false,
        finish: false,
        clap: false,
        volume: point_volume(default_hitnormal.fixed_volume().unwrap_or(1.0)),
        requirement,
    }
}

fn max_volume(package: &Package) -> f32 {
    package
        .samples
        .iter()
        .map(|s| s.volume)
        .fold(0.0_f32, f32::max)
        .max(1e-6)
}

/// The share of the loudest sample's volume, to a whole percent, so a mixed sample plays
/// at the volume its channel shows (D-207).
fn relative_gain(volume: f32, max_volume: f32) -> u8 {
    (volume / max_volume * 100.0).clamp(0.0, 100.0).round() as u8
}

fn point_volume(volume: f32) -> u32 {
    ((volume * 100.0).round() as u32).clamp(5, 100)
}

/// Stable plays a single slidertick at this moment (D-05). Bake its contributing
/// channel samples into that one slot. There is no additional hitnormal at a tick.
pub fn resolve_tick(package: &Package, body_set: SampleSet) -> ResolvedPackage {
    let normal_set = if body_set == SampleSet::Auto {
        top_set(package.samples.iter()).unwrap_or(SampleSet::Soft)
    } else {
        body_set
    };
    let max = max_volume(package);
    let slot = SliderSound::Tick
        .stem(normal_set, 1)
        .expect("tick set is concrete");
    let mixes = package
        .samples
        .iter()
        .map(|s| SourceMix {
            source: s.source.clone(),
            gain_pct: relative_gain(s.volume, max),
        })
        .collect();
    ResolvedPackage {
        time: package.time,
        target: package.target,
        normal_set,
        addition_set: normal_set,
        whistle: false,
        finish: false,
        clap: false,
        volume: point_volume(max),
        requirement: CustomIndex {
            index: None,
            slots: BTreeMap::from([(slot, mixes)]),
        },
    }
}

#[derive(Debug, thiserror::Error)]
pub enum PackingError {
    #[error("the saved index schema cannot express a mix at {time} ms and growth is disabled")]
    SchemaTooSmall { time: Ms },
}

/// Builds the mapset-wide index schema from every difficulty's requirements.
///
/// With a `previous` schema, existing indices keep their numbers so re-exports don't
/// churn sample files; `allow_growth` permits adding new indices.
///
/// `reserved` lists index numbers that must not be handed out because the mapset
/// already holds sample files with that number which hitsounds-rs did not write (D-38).
/// A previous index that has become reserved is renumbered. A schema saved when mixes were
/// kept to 5 % steps takes the exact ones first ([`exact_gains`]).
pub fn build_schema(
    requirements: &[CustomIndex],
    previous: Option<&[CustomIndex]>,
    allow_growth: bool,
    first_index: u32,
    reserved: &BTreeSet<u32>,
) -> Vec<CustomIndex> {
    let unreserve = |mut c: CustomIndex| {
        if c.index.is_some_and(|i| reserved.contains(&i)) {
            c.index = None;
        }
        c
    };
    let previous = previous.map(|prev| exact_gains(prev, requirements));
    match previous.as_deref() {
        None => give_indices(optimize(requirements), first_index, reserved),
        Some(prev) if allow_growth => {
            let all: Vec<CustomIndex> = prev
                .iter()
                .cloned()
                .map(unreserve)
                .chain(requirements.iter().cloned())
                .collect();
            give_indices(optimize(&all), first_index, reserved)
        }
        Some(prev) => give_indices(
            prev.iter().cloned().map(unreserve).collect(),
            first_index,
            reserved,
        ),
    }
}

/// `previous` with each mix nothing needs any more replaced by one that is needed and
/// differs from it only by the rounding to 5 % that exports had before D-207. Otherwise a
/// project's first export since then would pack its exact mixes around the rounded ones,
/// with new index numbers and many more greenlines, or fail with growth disabled.
fn exact_gains(previous: &[CustomIndex], requirements: &[CustomIndex]) -> Vec<CustomIndex> {
    let mut wanted: BTreeMap<&str, BTreeSet<&BTreeSet<SourceMix>>> = BTreeMap::new();
    for (slot, mixes) in requirements.iter().flat_map(|r| &r.slots) {
        wanted.entry(slot).or_default().insert(mixes);
    }
    let rounded = |mixes: &BTreeSet<SourceMix>| -> BTreeSet<SourceMix> {
        mixes
            .iter()
            .map(|m| SourceMix {
                source: m.source.clone(),
                gain_pct: (f32::from(m.gain_pct) / 5.0).round() as u8 * 5,
            })
            .collect()
    };
    let mut previous = previous.to_vec();
    for (slot, mixes) in previous.iter_mut().flat_map(|c| &mut c.slots) {
        if let Some(wanted) = wanted.get(slot.as_str())
            && !mixes.is_empty()
            && !wanted.contains(mixes)
            && let Some(exact) = wanted.iter().find(|w| rounded(w) == *mixes)
        {
            *mixes = (*exact).clone();
        }
    }
    previous
}

/// Drops schema entries no package was assigned to, so their numbers can be reused
/// and no file is kept alive for them (RC: no unused files).
pub fn prune_schema(schema: Vec<CustomIndex>, used: &BTreeSet<u32>) -> Vec<CustomIndex> {
    schema
        .into_iter()
        .filter(|c| c.index.is_some_and(|i| used.contains(&i)))
        .collect()
}

const STANDARD_SLOTS: [&str; 21] = [
    "normal-hitnormal",
    "normal-hitwhistle",
    "normal-hitfinish",
    "normal-hitclap",
    "normal-sliderslide",
    "normal-sliderwhistle",
    "normal-slidertick",
    "soft-hitnormal",
    "soft-hitwhistle",
    "soft-hitfinish",
    "soft-hitclap",
    "soft-sliderslide",
    "soft-sliderwhistle",
    "soft-slidertick",
    "drum-hitnormal",
    "drum-hitwhistle",
    "drum-hitfinish",
    "drum-hitclap",
    "drum-sliderslide",
    "drum-sliderwhistle",
    "drum-slidertick",
];

fn standard_slot(name: &str) -> Option<usize> {
    let (base, rest) = match name.split_once('-') {
        Some(("normal", r)) => (0usize, r),
        Some(("soft", r)) => (7usize, r),
        Some(("drum", r)) => (14usize, r),
        _ => return None,
    };
    let sound = match rest {
        "hitnormal" => 0,
        "hitwhistle" => 1,
        "hitfinish" => 2,
        "hitclap" => 3,
        "sliderslide" => 4,
        "sliderwhistle" => 5,
        "slidertick" => 6,
        _ => return None,
    };
    Some(base + sound)
}

/// Bitmask + interned-ID view of a [`CustomIndex`], turning repeated `BTreeMap<String,
/// BTreeSet<SourceMix>>` comparisons during packing and assignment into integer ops.
#[derive(Clone, PartialEq, Eq, Hash)]
struct CompactIndex {
    mask: u32,
    slots: [u32; 21],
    /// Non-standard slot names (empty for all normal osu! slots), sorted by slot ID.
    extra: Vec<(u32, u32)>,
}

impl CompactIndex {
    #[inline]
    fn fits(&self, req: &Self) -> bool {
        if (self.mask & req.mask) != req.mask {
            return false;
        }
        let mut m = req.mask;
        while m != 0 {
            let bit = m.trailing_zeros() as usize;
            if self.slots[bit] != req.slots[bit] {
                return false;
            }
            m &= m - 1;
        }
        if !req.extra.is_empty() {
            return req.extra.iter().all(|&(k, v)| {
                self.extra
                    .binary_search_by_key(&k, |&(ek, _)| ek)
                    .is_ok_and(|i| self.extra[i].1 == v)
            });
        }
        true
    }

    #[inline]
    fn can_merge(&self, other: &Self) -> bool {
        let mut overlap = self.mask & other.mask;
        while overlap != 0 {
            let bit = overlap.trailing_zeros() as usize;
            if self.slots[bit] != other.slots[bit] {
                return false;
            }
            overlap &= overlap - 1;
        }
        if !self.extra.is_empty() && !other.extra.is_empty() {
            for &(k, v) in &other.extra {
                if let Ok(i) = self.extra.binary_search_by_key(&k, |&(ek, _)| ek)
                    && self.extra[i].1 != v
                {
                    return false;
                }
            }
        }
        true
    }

    fn merge_with(&mut self, other: &Self) {
        let mut add = other.mask & !self.mask;
        while add != 0 {
            let bit = add.trailing_zeros() as usize;
            self.slots[bit] = other.slots[bit];
            add &= add - 1;
        }
        self.mask |= other.mask;
        if !other.extra.is_empty() {
            for &(k, v) in &other.extra {
                if let Err(i) = self.extra.binary_search_by_key(&k, |&(ek, _)| ek) {
                    self.extra.insert(i, (k, v));
                }
            }
        }
    }
}

struct CompactPool<'a> {
    /// Fast path: maps raw `OsStr` -> canonical source ID, avoiding repeated Windows
    /// `Path::components()` parsing when identical `PathBuf`s are cloned across hits.
    /// Keyed with the sample shaping too: one file shaped two ways is two sources (D-203).
    os_to_source_id: HashMap<(&'a OsStr, Option<&'a SampleFxKey>), u32>,
    /// Canonical path map preserving `Path::eq` equivalence (e.g. `/` vs `\\`) on misses.
    path_to_source_id: HashMap<(&'a Path, Option<&'a SampleFxKey>), u32>,
    next_source_id: u32,
    mix_to_id: HashMap<Vec<(u32, u8)>, u32>,
    id_to_mix: Vec<&'a BTreeSet<SourceMix>>,
    mix_scratch: Vec<(u32, u8)>,
    extra_name_to_id: HashMap<&'a str, u32>,
    extra_id_to_name: Vec<&'a str>,
}

impl<'a> CompactPool<'a> {
    fn new() -> Self {
        Self {
            os_to_source_id: HashMap::new(),
            path_to_source_id: HashMap::new(),
            next_source_id: 32,
            mix_to_id: HashMap::new(),
            id_to_mix: Vec::new(),
            mix_scratch: Vec::new(),
            extra_name_to_id: HashMap::new(),
            extra_id_to_name: Vec::new(),
        }
    }

    fn intern_source(&mut self, source: &'a Source) -> u32 {
        match source {
            Source::Silent => 0,
            Source::Skin { set, sound } => {
                let s = match set {
                    SampleSet::Auto => 0,
                    SampleSet::Normal => 1,
                    SampleSet::Soft => 2,
                    SampleSet::Drum => 3,
                };
                let h = match sound {
                    Hitsound::Normal => 0,
                    Hitsound::Whistle => 1,
                    Hitsound::Finish => 2,
                    Hitsound::Clap => 3,
                };
                1 + s * 4 + h
            }
            Source::SkinSlider { set, sound } => {
                let s = match set {
                    SampleSet::Auto => 0,
                    SampleSet::Normal => 1,
                    SampleSet::Soft => 2,
                    SampleSet::Drum => 3,
                };
                let k = match sound {
                    SliderSound::Slide => 0,
                    SliderSound::Whistle => 1,
                    SliderSound::Tick => 2,
                };
                17 + s * 3 + k
            }
            Source::File { path, fx } => {
                let raw = (path.as_os_str(), fx.as_ref());
                if let Some(&id) = self.os_to_source_id.get(&raw) {
                    return id;
                }
                let p = (path.as_path(), fx.as_ref());
                let id = match self.path_to_source_id.get(&p) {
                    Some(&id) => id,
                    None => {
                        let id = self.next_source_id;
                        self.next_source_id += 1;
                        self.path_to_source_id.insert(p, id);
                        id
                    }
                };
                self.os_to_source_id.insert(raw, id);
                id
            }
        }
    }

    fn intern(&mut self, ci: &'a CustomIndex) -> CompactIndex {
        let mut mask = 0u32;
        let mut slots = [0u32; 21];
        let mut extra = Vec::new();
        for (name, mixes) in &ci.slots {
            if mixes.is_empty() {
                continue;
            }
            self.mix_scratch.clear();
            for m in mixes {
                let sid = self.intern_source(&m.source);
                self.mix_scratch.push((sid, m.gain_pct));
            }
            if self.mix_scratch.len() > 1 {
                self.mix_scratch.sort_unstable();
            }
            let id = match self.mix_to_id.get(self.mix_scratch.as_slice()) {
                Some(&id) => id,
                None => {
                    let id = (self.id_to_mix.len() + 1) as u32;
                    self.id_to_mix.push(mixes);
                    self.mix_to_id.insert(self.mix_scratch.clone(), id);
                    id
                }
            };
            if let Some(slot) = standard_slot(name) {
                mask |= 1u32 << slot;
                slots[slot] = id;
            } else {
                let key = match self.extra_name_to_id.get(name.as_str()) {
                    Some(&k) => k,
                    None => {
                        let k = self.extra_id_to_name.len() as u32;
                        self.extra_id_to_name.push(name.as_str());
                        self.extra_name_to_id.insert(name.as_str(), k);
                        k
                    }
                };
                extra.push((key, id));
            }
        }
        if extra.len() > 1 {
            extra.sort_unstable_by_key(|&(k, _)| k);
        }
        CompactIndex { mask, slots, extra }
    }

    fn materialize(&self, compact: &CompactIndex, index: Option<u32>) -> CustomIndex {
        let mut slots = BTreeMap::new();
        let mut m = compact.mask;
        while m != 0 {
            let bit = m.trailing_zeros() as usize;
            let mix_id = compact.slots[bit] as usize;
            slots.insert(
                STANDARD_SLOTS[bit].to_owned(),
                self.id_to_mix[mix_id - 1].clone(),
            );
            m &= m - 1;
        }
        for &(key, mix_id) in &compact.extra {
            slots.insert(
                self.extra_id_to_name[key as usize].to_owned(),
                self.id_to_mix[mix_id as usize - 1].clone(),
            );
        }
        CustomIndex { index, slots }
    }
}

fn optimize(indices: &[CustomIndex]) -> Vec<CustomIndex> {
    if indices.is_empty() {
        return Vec::new();
    }
    let mut pool = CompactPool::new();
    let compact: Vec<CompactIndex> = indices.iter().map(|ci| pool.intern(ci)).collect();

    let mut out_compact: Vec<CompactIndex> = Vec::new();
    let mut out_index: Vec<Option<u32>> = Vec::new();
    let mut seen_keys: HashSet<&CompactIndex> = HashSet::new();
    let mut unique_reqs: Vec<&CompactIndex> = Vec::new();

    for (idx, ci) in compact.iter().enumerate() {
        let orig_index = indices[idx].index;
        let is_new = seen_keys.insert(ci);
        if is_new {
            unique_reqs.push(ci);
        } else if orig_index.is_none() {
            // A duplicate requirement with no pre-assigned index is already satisfied by
            // the index its earlier copy merged into; since merged indices only gain slots,
            // no earlier index can become mergeable later, so merging again is a no-op.
            continue;
        }
        if let Some(pos) = out_compact.iter().position(|c| c.can_merge(ci)) {
            out_compact[pos].merge_with(ci);
            if out_index[pos].is_none() {
                out_index[pos] = orig_index;
            }
        } else {
            out_compact.push(ci.clone());
            out_index.push(orig_index);
        }
    }

    // Drop redundant indices one at a time in index order so two indices sharing a
    // requirement aren't both removed simultaneously. Precomputing `fit_count` turns the
    // O(M^2 * R) loop into O(M * R_unique).
    let mut fit_count: Vec<u32> = vec![0; unique_reqs.len()];
    for out in &out_compact {
        for (r, req) in unique_reqs.iter().enumerate() {
            if out.fits(req) {
                fit_count[r] += 1;
            }
        }
    }
    let mut alive = vec![true; out_compact.len()];
    for i in 0..out_compact.len() {
        let needed = unique_reqs
            .iter()
            .enumerate()
            .any(|(r, req)| fit_count[r] == 1 && out_compact[i].fits(req));
        if !needed {
            alive[i] = false;
            for (r, req) in unique_reqs.iter().enumerate() {
                if out_compact[i].fits(req) {
                    fit_count[r] -= 1;
                }
            }
        }
    }

    out_compact
        .iter()
        .zip(out_index)
        .zip(alive)
        .filter(|&(_, keep)| keep)
        .map(|((ci, idx), _)| pool.materialize(ci, idx))
        .collect()
}

fn give_indices(
    mut indices: Vec<CustomIndex>,
    first: u32,
    reserved: &BTreeSet<u32>,
) -> Vec<CustomIndex> {
    let mut used: BTreeSet<u32> = indices
        .iter()
        .filter_map(|c| c.index)
        .chain(reserved.iter().copied())
        .collect();
    let mut next = first.max(1);
    for ci in indices.iter_mut().filter(|c| c.index.is_none()) {
        while used.contains(&next) {
            next = next.checked_add(1).unwrap_or(1);
        }
        ci.index = Some(next);
        used.insert(next);
    }
    indices
}

/// Picks an index for each package of one difficulty, preferring long runs of the
/// same index (fewer greenline changes).
pub fn assign(
    packages: &[ResolvedPackage],
    schema: &[CustomIndex],
) -> Result<Vec<u32>, PackingError> {
    let mut pool = CompactPool::new();
    let schema_compact: Vec<(CompactIndex, u32)> = schema
        .iter()
        .map(|c| {
            (
                pool.intern(c),
                c.index.expect("schema indices are assigned"),
            )
        })
        .collect();
    let reqs: Vec<CompactIndex> = packages
        .iter()
        .map(|p| pool.intern(&p.requirement))
        .collect();

    let mut out = Vec::with_capacity(packages.len());
    let mut i = 0;
    while i < reqs.len() {
        // The first schema entry with the longest run wins, as in MT `MatchPackages`
        // (`count > bestCount`), so ties resolve to the lower schema position.
        let mut best: Option<(u32, usize)> = None;
        for (c, index) in &schema_compact {
            let run = reqs[i..].iter().take_while(|req| c.fits(req)).count();
            if run > best.map_or(0, |(_, r)| r) {
                best = Some((*index, run));
            }
        }
        let Some((index, run)) = best else {
            return Err(PackingError::SchemaTooSmall {
                time: packages[i].time,
            });
        };
        out.extend(std::iter::repeat_n(index, run));
        i += run;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::DefaultHitnormalSource;

    #[test]
    fn set_clashes_name_the_top_channel_and_the_ones_merged_into_its_set() {
        use crate::{Channel, ProjectedHit};
        let mut p = Project::new("t", ".");
        for (name, set, sound) in [
            ("Kick", SampleSet::Normal, Hitsound::Normal),
            ("Pad", SampleSet::Soft, Hitsound::Normal),
            ("Clap", SampleSet::Drum, Hitsound::Clap),
            ("Hat", SampleSet::Soft, Hitsound::Whistle),
            ("Kick 2", SampleSet::Normal, Hitsound::Normal),
        ] {
            p.add_channel(Channel::new(0, name, set, sound));
        }
        let ids: Vec<ChannelId> = p.channels.iter().map(|c| c.id).collect();
        // Events sit at times of their own (`time * 10 - 1`), not the object's time.
        let hit = |time: Ms, rows: &[usize]| ProjectedHit {
            time,
            target: Target::Edge(time as usize),
            channels: rows.iter().map(|&r| ids[r]).collect(),
            kind: HitKind::Matched,
            events: rows.iter().map(|&r| (ids[r], time * 10 - 1)).collect(),
        };
        let projection = Projection {
            hits: vec![
                hit(1, &[1, 0]),       // soft hitnormal under a normal one: merged
                hit(2, &[3, 2]),       // soft whistle under a drum clap: merged
                hit(3, &[1, 2]),       // soft hitnormal, drum clap: two kinds, no clash
                hit(4, &[0, 4]),       // two normal hitnormals: the same set
                hit(5, &[4, 1, 3, 2]), // both kinds at once
            ],
            warnings: Vec::new(),
        };
        let clashes = set_clashes(&p, &projection);
        let summary: Vec<_> = clashes
            .iter()
            .map(|c| (c.time, c.additions, c.winner, c.merged.clone()))
            .collect();
        assert_eq!(
            summary,
            [
                (1, false, ids[0], vec![ids[1]]),
                (2, true, ids[2], vec![ids[3]]),
                (5, false, ids[1], vec![ids[4]]),
                (5, true, ids[2], vec![ids[3]]),
            ]
        );
        // Only the merged channels' events, for the editor's marks (D-134).
        let events: Vec<_> = clashes.iter().map(|c| c.events.clone()).collect();
        assert_eq!(
            events,
            [
                vec![(ids[1], 9)],
                vec![(ids[3], 19)],
                vec![(ids[4], 49)],
                vec![(ids[3], 49)]
            ]
        );
    }

    /// Kick (drum hitnormal), snare (normal hitclap) and hat (drum hitwhistle), with the
    /// hat's *when stacked* rule, and hits at 1: kick + hat, 2: snare + hat, 3: hat alone,
    /// 4: kick + snare + hat (D-178).
    fn drum_kit(hat: Stacked) -> (Project, Projection) {
        use crate::{Channel, ProjectedHit};
        let mut p = Project::new("t", ".");
        for (name, set, sound, file) in [
            ("Kick", SampleSet::Drum, Hitsound::Normal, "kick.wav"),
            ("Snare", SampleSet::Normal, Hitsound::Clap, "snare.wav"),
            ("Hat", SampleSet::Drum, Hitsound::Whistle, "hat.wav"),
        ] {
            let mut c = Channel::new(0, name, set, sound);
            c.sample = SampleSource::File { path: file.into() };
            if name == "Hat" {
                c.stacked = hat;
            }
            p.add_channel(c);
        }
        let ids: Vec<ChannelId> = p.channels.iter().map(|c| c.id).collect();
        let hit = |time: Ms, rows: &[usize]| ProjectedHit {
            time,
            target: Target::Edge(time as usize),
            channels: rows.iter().map(|&r| ids[r]).collect(),
            kind: HitKind::Matched,
            events: rows.iter().map(|&r| (ids[r], time)).collect(),
        };
        let projection = Projection {
            hits: vec![
                hit(1, &[0, 2]),
                hit(2, &[1, 2]),
                hit(3, &[2]),
                hit(4, &[0, 1, 2]),
            ],
            warnings: Vec::new(),
        };
        (p, projection)
    }

    fn resolved(p: &Project, projection: &Projection) -> Vec<ResolvedPackage> {
        packages_for(p, projection)
            .iter()
            .map(|pkg| {
                resolve(
                    pkg,
                    &DefaultHitnormal::new(DefaultHitnormalSource::Difficulty),
                    SampleSet::Soft,
                )
            })
            .collect()
    }

    fn files(r: &ResolvedPackage, slot: &str) -> Vec<String> {
        r.requirement
            .slots
            .get(slot)
            .map_or_else(Vec::new, |mixes| {
                mixes
                    .iter()
                    .filter_map(|m| match &m.source {
                        Source::File { path, .. } => Some(path.display().to_string()),
                        _ => None,
                    })
                    .collect()
            })
    }

    #[test]
    fn a_mixed_channel_joins_the_top_channels_sample_and_plays_its_own_slot_alone() {
        // The tester's case: hats absorbed into the kick or snare, Drum hitwhistle alone,
        // so the map still sounds right with beatmap hitsounds off.
        let (p, projection) = drum_kit(Stacked::Mix);
        let r = resolved(&p, &projection);
        // Kick + hat: one drum hitnormal holding both, no whistle.
        assert!(!r[0].whistle && !r[0].clap);
        assert_eq!(files(&r[0], "drum-hitnormal"), ["hat.wav", "kick.wav"]);
        assert!(!r[0].requirement.slots.contains_key("drum-hitwhistle"));
        // Snare + hat: the hat rides in the clap.
        assert!(r[1].clap && !r[1].whistle);
        assert_eq!(files(&r[1], "normal-hitclap"), ["hat.wav", "snare.wav"]);
        // Hat alone: its own Drum hitwhistle.
        assert!(r[2].whistle);
        assert_eq!(r[2].addition_set, SampleSet::Drum);
        assert_eq!(files(&r[2], "drum-hitwhistle"), ["hat.wav"]);
        // Kick + snare + hat: into the top channel, the kick.
        assert!(r[3].clap && !r[3].whistle);
        assert_eq!(files(&r[3], "drum-hitnormal"), ["hat.wav", "kick.wav"]);
        assert_eq!(files(&r[3], "normal-hitclap"), ["snare.wav"]);
        // No set merge to warn about: the hat takes no set of its own there (D-125).
        assert!(set_clashes(&p, &projection).is_empty());
    }

    #[test]
    fn a_dropped_channel_is_silent_under_a_higher_one_and_plays_alone() {
        let (p, projection) = drum_kit(Stacked::Drop);
        let r = resolved(&p, &projection);
        assert!(!r[0].whistle);
        assert_eq!(files(&r[0], "drum-hitnormal"), ["kick.wav"]);
        assert!(r[1].clap && !r[1].whistle);
        assert_eq!(files(&r[1], "normal-hitclap"), ["snare.wav"]);
        assert!(r[2].whistle);
        assert_eq!(files(&r[2], "drum-hitwhistle"), ["hat.wav"]);
    }

    #[test]
    fn keep_is_the_hierarchy_merge_as_before() {
        // D-09: the hat whistles on every hit, in the set of the top addition.
        let (p, projection) = drum_kit(Stacked::Keep);
        let r = resolved(&p, &projection);
        assert!(r.iter().all(|r| r.whistle));
        assert_eq!(files(&r[1], "normal-hitwhistle"), ["hat.wav"]);
        assert_eq!(files(&r[0], "drum-hitwhistle"), ["hat.wav"]);
    }

    #[test]
    fn stacked_hits_name_the_channel_they_went_under() {
        let (p, projection) = drum_kit(Stacked::Mix);
        let ids: Vec<ChannelId> = p.channels.iter().map(|c| c.id).collect();
        let marks: Vec<_> = stacked_hits(&p, &projection)
            .into_iter()
            .map(|h| (h.event, h.rule, h.under))
            .collect();
        assert_eq!(
            marks,
            [
                ((ids[2], 1), Stacked::Mix, ids[0]),
                ((ids[2], 2), Stacked::Mix, ids[1]),
                ((ids[2], 4), Stacked::Mix, ids[0]),
            ]
        );
        let (p, projection) = drum_kit(Stacked::Keep);
        assert!(stacked_hits(&p, &projection).is_empty());
    }

    #[test]
    fn a_level_curve_sets_a_channels_share_inside_a_mix_and_its_lone_volume() {
        // D-179: the hat's level steps to 50 % at 8 ms, which the hits at 3 and 4 see 5 ms
        // ahead (D-171). Inside a mix with the kick its share halves; alone at 3 its
        // level sets the greenline, costing no new file.
        let (mut p, projection) = drum_kit(Stacked::Keep);
        p.channels[2].level = crate::VolumeEnvelope::new(vec![
            crate::VolumePoint {
                time: 0,
                volume: 100,
                curve: crate::Curve::Step,
            },
            crate::VolumePoint {
                time: 8,
                volume: 50,
                curve: crate::Curve::Step,
            },
        ]);
        let r = resolved(&p, &projection);
        let share = |r: &ResolvedPackage, slot: &str| {
            r.requirement.slots[slot]
                .iter()
                .map(|m| m.gain_pct)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            share(&r[0], "drum-hitwhistle"),
            [100],
            "before the point, full share"
        );
        assert_eq!(
            (r[2].volume, share(&r[2], "drum-hitwhistle")),
            (50, vec![100])
        );
        assert_eq!(
            share(&r[3], "normal-hitwhistle"),
            [50],
            "in a mix, half its share"
        );
        assert_eq!(
            r[3].volume, 100,
            "the loudest sample still sets the greenline"
        );
        assert!((p.channels[2].gain_at(2) - 1.0).abs() < 1e-6);
        assert!((p.channels[2].gain_at(3) - 0.5).abs() < 1e-6);
        let json = serde_json::to_value(&p).unwrap();
        assert_eq!(json["channels"][2]["level"].as_array().unwrap().len(), 2);
        assert!(
            json["channels"][0].get("level").is_none(),
            "no curve is not written"
        );
        assert_eq!(Project::from_value(json).unwrap(), p);
    }

    #[test]
    fn stacked_rules_survive_the_project_file() {
        let (p, _) = drum_kit(Stacked::Mix);
        let json = serde_json::to_value(&p).unwrap();
        assert_eq!(json["channels"][2]["stacked"], "mix");
        assert!(
            json["channels"][0].get("stacked").is_none(),
            "keep is not written"
        );
        assert_eq!(Project::from_value(json).unwrap(), p);
    }

    fn sample(priority: usize, set: SampleSet, sound: Hitsound, file: &str) -> PackedSample {
        PackedSample {
            priority,
            set,
            sound,
            source: Source::File {
                path: file.into(),
                fx: None,
            },
            volume: 1.0,
        }
    }

    fn pkg(time: Ms, samples: Vec<PackedSample>) -> Package {
        Package {
            time,
            target: Target::Edge(0),
            samples,
            default_hitnormal: false,
        }
    }

    #[test]
    fn lower_hitnormal_mixes_into_upper_set() {
        // normal-hitnormal is above soft-hitnormal: both end up in normal-hitnormal.
        let p = pkg(
            0,
            vec![
                sample(0, SampleSet::Normal, Hitsound::Normal, "kick.wav"),
                sample(1, SampleSet::Soft, Hitsound::Normal, "pad.wav"),
            ],
        );
        let r = resolve(
            &p,
            &DefaultHitnormal::new(DefaultHitnormalSource::AdditionsSet),
            SampleSet::Auto,
        );
        assert_eq!(r.normal_set, SampleSet::Normal);
        let slot = &r.requirement.slots["normal-hitnormal"];
        assert_eq!(slot.len(), 2);
        assert!(!r.requirement.slots.contains_key("soft-hitnormal"));
    }

    #[test]
    fn addition_clash_uses_top_addition_set() {
        // drum-hitclap above soft-hitwhistle: additions become drum, whistle goes to drum-hitwhistle.
        let p = pkg(
            0,
            vec![
                sample(0, SampleSet::Soft, Hitsound::Normal, "n.wav"),
                sample(1, SampleSet::Drum, Hitsound::Clap, "snare.wav"),
                sample(2, SampleSet::Soft, Hitsound::Whistle, "hat.wav"),
            ],
        );
        let r = resolve(
            &p,
            &DefaultHitnormal::new(DefaultHitnormalSource::AdditionsSet),
            SampleSet::Auto,
        );
        assert_eq!(
            (r.normal_set, r.addition_set),
            (SampleSet::Soft, SampleSet::Drum)
        );
        assert!(r.clap && r.whistle && !r.finish);
        assert!(r.requirement.slots.contains_key("drum-hitwhistle"));
        assert!(r.requirement.slots.contains_key("drum-hitclap"));
    }

    #[test]
    fn addition_only_gets_skin_normal_of_addition_set() {
        let p = pkg(
            0,
            vec![sample(0, SampleSet::Drum, Hitsound::Clap, "snare.wav")],
        );
        let r = resolve(
            &p,
            &DefaultHitnormal::new(DefaultHitnormalSource::AdditionsSet),
            SampleSet::Auto,
        );
        assert_eq!(r.normal_set, SampleSet::Drum);
        let normal = &r.requirement.slots["drum-hitnormal"];
        assert!(!CustomIndex::needs_file("drum-hitnormal", normal));
    }

    #[test]
    fn addition_only_with_several_additions_adds_one_skin_hitnormal() {
        // OQ-1: several additions at once must not stack hitnormals.
        let p = pkg(
            0,
            vec![
                sample(0, SampleSet::Drum, Hitsound::Clap, "snare.wav"),
                sample(1, SampleSet::Soft, Hitsound::Whistle, "hat.wav"),
                sample(2, SampleSet::Normal, Hitsound::Finish, "crash.wav"),
            ],
        );
        let r = resolve(
            &p,
            &DefaultHitnormal::new(DefaultHitnormalSource::AdditionsSet),
            SampleSet::Auto,
        );
        let normal_slots: Vec<_> = r
            .requirement
            .slots
            .iter()
            .filter(|(k, _)| k.ends_with("-hitnormal"))
            .collect();
        assert_eq!(normal_slots.len(), 1);
        let (key, mixes) = normal_slots[0];
        assert_eq!(key, "drum-hitnormal");
        assert_eq!(mixes.len(), 1);
        assert!(
            !CustomIndex::needs_file(key, mixes),
            "plain skin hitnormal needs no file"
        );
    }

    #[test]
    fn addition_only_takes_the_fixed_hitnormal_set() {
        // D-78: a normal-set crash over a soft-hitnormal project default.
        let p = pkg(
            0,
            vec![
                sample(0, SampleSet::Normal, Hitsound::Finish, "crash.wav"),
                sample(1, SampleSet::Soft, Hitsound::Clap, "snare.wav"),
            ],
        );
        let r = resolve(
            &p,
            &DefaultHitnormal::new(DefaultHitnormalSource::SkinSoft),
            SampleSet::Auto,
        );
        assert_eq!(
            (r.normal_set, r.addition_set),
            (SampleSet::Soft, SampleSet::Normal)
        );
        let normal = &r.requirement.slots["soft-hitnormal"];
        assert!(
            !CustomIndex::needs_file("soft-hitnormal", normal),
            "plain skin hitnormal needs no file"
        );
        assert!(!r.requirement.slots.contains_key("normal-hitnormal"));
        assert!(r.requirement.slots.contains_key("normal-hitfinish"));
        assert!(
            r.requirement.slots.contains_key("normal-hitclap"),
            "additions still share the top addition set"
        );
    }

    #[test]
    fn addition_only_takes_the_difficultys_set() {
        // D-91: a lone drum clap on a soft greenline plays over soft-hitnormal.
        let p = pkg(
            0,
            vec![sample(0, SampleSet::Drum, Hitsound::Clap, "snare.wav")],
        );
        let r = resolve(
            &p,
            &DefaultHitnormal::new(DefaultHitnormalSource::Difficulty),
            SampleSet::Soft,
        );
        assert_eq!(
            (r.normal_set, r.addition_set),
            (SampleSet::Soft, SampleSet::Drum)
        );
        let normal = &r.requirement.slots["soft-hitnormal"];
        assert!(
            !CustomIndex::needs_file("soft-hitnormal", normal),
            "plain skin hitnormal needs no file"
        );
        assert!(r.requirement.slots.contains_key("drum-hitclap"));

        // A real hitnormal channel still wins.
        let with_kick = pkg(
            0,
            vec![
                sample(0, SampleSet::Drum, Hitsound::Clap, "snare.wav"),
                sample(1, SampleSet::Normal, Hitsound::Normal, "kick.wav"),
            ],
        );
        let r = resolve(
            &with_kick,
            &DefaultHitnormal::new(DefaultHitnormalSource::Difficulty),
            SampleSet::Soft,
        );
        assert_eq!(r.normal_set, SampleSet::Normal);

        // Without a difficulty (the base layer) it follows the additions, as D-31.
        let r = resolve(
            &p,
            &DefaultHitnormal::new(DefaultHitnormalSource::Difficulty),
            SampleSet::Auto,
        );
        assert_eq!(r.normal_set, SampleSet::Drum);
    }

    #[test]
    fn a_fixed_hitnormal_set_leaves_real_hitnormals_alone() {
        let p = pkg(
            0,
            vec![
                sample(0, SampleSet::Normal, Hitsound::Finish, "crash.wav"),
                sample(1, SampleSet::Drum, Hitsound::Normal, "kick.wav"),
            ],
        );
        let r = resolve(
            &p,
            &DefaultHitnormal::new(DefaultHitnormalSource::SkinSoft),
            SampleSet::Auto,
        );
        assert_eq!(
            (r.normal_set, r.addition_set),
            (SampleSet::Drum, SampleSet::Normal)
        );
        let normal = &r.requirement.slots["drum-hitnormal"];
        assert_eq!(
            normal.len(),
            1,
            "no skin hitnormal is added under a real one"
        );
    }

    #[test]
    fn compatible_requirements_share_an_index() {
        let a = resolve(
            &pkg(
                0,
                vec![sample(0, SampleSet::Soft, Hitsound::Normal, "kick.wav")],
            ),
            &DefaultHitnormal::new(DefaultHitnormalSource::AdditionsSet),
            SampleSet::Auto,
        );
        let b = resolve(
            &pkg(
                10,
                vec![
                    sample(0, SampleSet::Soft, Hitsound::Normal, "kick.wav"),
                    sample(1, SampleSet::Soft, Hitsound::Clap, "snare.wav"),
                ],
            ),
            &DefaultHitnormal::new(DefaultHitnormalSource::AdditionsSet),
            SampleSet::Auto,
        );
        let c = resolve(
            &pkg(
                20,
                vec![sample(0, SampleSet::Soft, Hitsound::Normal, "other.wav")],
            ),
            &DefaultHitnormal::new(DefaultHitnormalSource::AdditionsSet),
            SampleSet::Auto,
        );
        let reqs: Vec<_> = [&a, &b, &c].iter().map(|r| r.requirement.clone()).collect();
        let schema = build_schema(&reqs, None, false, 1, &BTreeSet::new());
        assert_eq!(schema.len(), 2);
        let idx = assign(&[a, b, c], &schema).unwrap();
        assert_eq!(idx[0], idx[1]);
        assert_ne!(idx[1], idx[2]);
    }

    mod instruments {
        use super::*;
        use crate::instrument::{Kit, KitVariant, MiddleC, Note, VariantRule};
        use crate::{Channel, InstrumentSource, projection};

        fn piano() -> InstrumentSource {
            let keys = [(60, "C5.wav"), (64, "E5.wav"), (67, "G5.wav")];
            InstrumentSource::Kit(Kit {
                library_path: "lib/Piano".into(),
                name: "Piano".into(),
                middle_c: Some(MiddleC::C5),
                variants: vec![KitVariant {
                    name: String::new(),
                    length_ms: 900,
                    keys: keys.iter().map(|&(k, f)| (k, f.to_string())).collect(),
                }],
                variant_rule: VariantRule::ByLength,
                cut_at_note_end: false,
            })
        }

        fn n(time: Ms, key: u8, volume: f32) -> Note {
            Note {
                time,
                key,
                length: 400,
                volume,
            }
        }

        /// Packages of the base layer with a Piano channel (volume 0.8) holding `notes`.
        fn packages(notes: Vec<Note>) -> Vec<Package> {
            let mut p = Project::new("t", ".");
            let mut c = Channel::instrument(0, "Piano", Some(piano()));
            c.volume = 0.8;
            c.add_notes(notes);
            p.add_channel(c);
            let (_, projection) = projection::base_view(&p, None);
            packages_for(&p, &projection)
        }

        fn file(sample: &PackedSample) -> String {
            match &sample.source {
                Source::File { path, .. } => {
                    path.file_name().unwrap().to_string_lossy().into_owned()
                }
                other => panic!("{other:?}"),
            }
        }

        #[test]
        fn a_chord_is_one_package_with_one_sample_per_note() {
            let pkgs = packages(vec![
                n(1000, 60, 1.0),
                n(1000, 64, 0.5),
                n(1000, 67, 0.5),
                n(2000, 60, 1.0),
            ]);
            assert_eq!(pkgs.len(), 2);
            let chord = &pkgs[0];
            assert_eq!(
                chord.samples.iter().map(file).collect::<Vec<_>>(),
                vec!["C5.wav", "E5.wav", "G5.wav"]
            );
            assert!(
                chord
                    .samples
                    .iter()
                    .all(|s| (s.set, s.sound) == (SampleSet::Soft, Hitsound::Whistle))
            );
            assert_eq!(
                chord.samples.iter().map(|s| s.volume).collect::<Vec<_>>(),
                vec![0.8, 0.4, 0.4]
            );

            // All on the channel's slot, with the quieter notes at half the loudest.
            let r = resolve(
                chord,
                &DefaultHitnormal::new(DefaultHitnormalSource::Difficulty),
                SampleSet::Soft,
            );
            assert_eq!(r.volume, 80);
            let whistle = &r.requirement.slots["soft-hitwhistle"];
            assert_eq!(
                whistle.iter().map(|m| m.gain_pct).collect::<Vec<_>>(),
                vec![100, 50, 50]
            );
        }

        #[test]
        fn gains_keep_the_exact_percent() {
            let pkgs = packages(vec![n(1000, 60, 1.0), n(1000, 64, 0.33)]);
            let r = resolve(
                &pkgs[0],
                &DefaultHitnormal::new(DefaultHitnormalSource::Difficulty),
                SampleSet::Soft,
            );
            let gains: Vec<u8> = r.requirement.slots["soft-hitwhistle"]
                .iter()
                .map(|m| m.gain_pct)
                .collect();
            assert_eq!(gains, vec![100, 33]);
        }

        #[test]
        fn a_lone_note_sets_the_greenline_volume_and_needs_no_mix() {
            let quiet = packages(vec![n(1000, 60, 0.5)]);
            let loud = packages(vec![n(1000, 60, 1.0)]);
            let (rq, rl) = (
                resolve(
                    &quiet[0],
                    &DefaultHitnormal::new(DefaultHitnormalSource::Difficulty),
                    SampleSet::Soft,
                ),
                resolve(
                    &loud[0],
                    &DefaultHitnormal::new(DefaultHitnormalSource::Difficulty),
                    SampleSet::Soft,
                ),
            );
            assert_eq!((rq.volume, rl.volume), (40, 80));
            // Same file at full relative gain: one requirement, so one custom index.
            assert_eq!(rq.requirement, rl.requirement);
        }

        #[test]
        fn a_missing_key_makes_no_sound() {
            let pkgs = packages(vec![n(1000, 61, 1.0), n(1000, 60, 1.0)]);
            assert_eq!(
                pkgs[0].samples.iter().map(file).collect::<Vec<_>>(),
                vec!["C5.wav"]
            );
        }

        #[test]
        fn a_difficulty_hears_every_moment_that_lands_on_its_object() {
            // A chord drawn 3 ms apart: two moments, both matched to the circle at 1000.
            let mut p = Project::new("t", ".");
            let mut c = Channel::instrument(0, "Piano", Some(piano()));
            c.add_notes([n(1000, 60, 1.0), n(1003, 64, 1.0), n(1400, 67, 1.0)]);
            p.add_channel(c);
            let timeline = crate::DiffTimeline {
                edges: vec![crate::Edge {
                    time: 1000,
                    kind: crate::EdgeKind::Circle,
                    object: 0,
                    edge: 0,
                    slides: 0,
                    object_duration_ms: 0.0,
                    point_set: SampleSet::Soft,
                    combo_number: 1,
                }],
                ..crate::DiffTimeline::default()
            };
            let projection =
                projection::project(&p, &crate::DiffProfile::new("a.osu", "A"), &timeline);
            let pkgs = packages_for(&p, &projection);
            assert_eq!(
                pkgs[0].samples.iter().map(file).collect::<Vec<_>>(),
                vec!["C5.wav", "E5.wav"]
            );
            assert!(
                projection
                    .warnings
                    .iter()
                    .any(|w| matches!(w, crate::Warning::Orphaned { time: 1400, .. }))
            );
        }
    }

    #[test]
    fn needs_file_skips_matching_skin_slider_at_full_gain() {
        let mix = |source, gain_pct| BTreeSet::from([SourceMix { source, gain_pct }]);
        let matching = mix(
            Source::SkinSlider {
                set: SampleSet::Soft,
                sound: SliderSound::Slide,
            },
            100,
        );
        assert!(!CustomIndex::needs_file("soft-sliderslide", &matching));
        assert!(CustomIndex::needs_file("normal-sliderslide", &matching));
        assert!(CustomIndex::needs_file("soft-sliderwhistle", &matching));

        let quiet = mix(
            Source::SkinSlider {
                set: SampleSet::Soft,
                sound: SliderSound::Slide,
            },
            80,
        );
        assert!(CustomIndex::needs_file("soft-sliderslide", &quiet));
        assert!(CustomIndex::needs_file(
            "soft-sliderslide",
            &mix(Source::Silent, 100)
        ));
        assert!(CustomIndex::needs_file(
            "soft-sliderslide",
            &mix(
                Source::File {
                    path: "samples/s.wav".into(),
                    fx: None,
                },
                100
            ),
        ));
    }

    #[test]
    fn quieter_samples_are_baked_relative_to_loudest() {
        let mut quiet = sample(1, SampleSet::Soft, Hitsound::Clap, "snare.wav");
        quiet.volume = 0.4;
        let mut loud = sample(0, SampleSet::Soft, Hitsound::Normal, "kick.wav");
        loud.volume = 0.8;
        let r = resolve(
            &pkg(0, vec![loud, quiet]),
            &DefaultHitnormal::new(DefaultHitnormalSource::AdditionsSet),
            SampleSet::Auto,
        );
        assert_eq!(r.volume, 80);
        let clap = r.requirement.slots["soft-hitclap"].iter().next().unwrap();
        assert_eq!(clap.gain_pct, 50);
    }

    #[test]
    fn a_schema_saved_with_rounded_gains_takes_the_exact_ones() {
        // D-207: index 1 was exported when 47 % was kept as 45 %.
        let mix = |path: &str, gain_pct| {
            BTreeSet::from([SourceMix {
                source: Source::File {
                    path: path.into(),
                    fx: None,
                },
                gain_pct,
            }])
        };
        let index = |index, slots: &[(&str, &BTreeSet<SourceMix>)]| CustomIndex {
            index,
            slots: slots
                .iter()
                .map(|&(k, v)| (k.to_owned(), v.clone()))
                .collect(),
        };
        let kick = mix("kick.wav", 100);
        let hat = |gain| mix("hat.wav", gain);
        let previous = [
            index(
                Some(1),
                &[("drum-hitnormal", &kick), ("soft-hitwhistle", &hat(45))],
            ),
            index(Some(2), &[("soft-hitwhistle", &hat(100))]),
        ];
        let needs = [
            index(
                None,
                &[("drum-hitnormal", &kick), ("soft-hitwhistle", &hat(47))],
            ),
            index(None, &[("soft-hitwhistle", &hat(100))]),
        ];
        let want = vec![
            index(
                Some(1),
                &[("drum-hitnormal", &kick), ("soft-hitwhistle", &hat(47))],
            ),
            index(Some(2), &[("soft-hitwhistle", &hat(100))]),
        ];
        for growth in [true, false] {
            let schema = build_schema(&needs, Some(&previous), growth, 1, &BTreeSet::new());
            assert_eq!(schema, want, "growth {growth}");
        }
        // A mix still needed, or one at another gain altogether, is left alone.
        let mut both = needs.to_vec();
        both.push(index(None, &[("soft-hitwhistle", &hat(45))]));
        assert_eq!(exact_gains(&previous, &both), previous);
        let other = [index(None, &[("soft-hitwhistle", &hat(60))])];
        assert_eq!(exact_gains(&previous, &other), previous);
    }

    #[test]
    fn optimize_does_not_drop_both_indices_covering_a_shared_requirement() {
        let req = |slots: &[(&str, &str)]| -> CustomIndex {
            let mut ci = CustomIndex::default();
            for &(slot, file) in slots {
                let mut set = BTreeSet::new();
                set.insert(SourceMix {
                    source: Source::File {
                        path: file.into(),
                        fx: None,
                    },
                    gain_pct: 100,
                });
                ci.slots.insert(slot.into(), set);
            }
            ci
        };
        let reqs = vec![
            req(&[("a", "1")]),
            req(&[("b", "1")]),
            req(&[("c", "1")]),
            req(&[("b", "1"), ("c", "1")]),
            req(&[("a", "2"), ("b", "1")]),
            req(&[("a", "2"), ("c", "1")]),
            req(&[("a", "1"), ("b", "2"), ("c", "2")]),
            req(&[("a", "2"), ("b", "1"), ("c", "2")]),
            req(&[("a", "2"), ("b", "2"), ("c", "1")]),
        ];
        let schema = build_schema(&reqs, None, true, 1, &BTreeSet::new());
        for r in &reqs {
            assert!(
                schema.iter().any(|c| c.fits(r)),
                "uncovered requirement: {r:?}"
            );
        }
    }

    #[test]
    fn build_schema_without_growth_still_renumbers_reserved_and_unassigned() {
        let prev = CustomIndex {
            index: Some(2),
            ..CustomIndex::default()
        };
        let unassigned = CustomIndex {
            index: None,
            ..CustomIndex::default()
        };
        let reserved: BTreeSet<u32> = [2].into_iter().collect();
        let schema = build_schema(&[], Some(&[prev, unassigned]), false, 1, &reserved);
        assert!(schema.iter().all(|c| c.index.is_some()));
        assert!(schema.iter().all(|c| c.index != Some(2)));
    }

    #[test]
    fn compact_pool_deduplicates_equivalent_paths() {
        let mut a = CustomIndex::default();
        a.slots.insert(
            "soft-hitnormal".into(),
            BTreeSet::from([SourceMix {
                source: Source::File {
                    path: "samples/kick.wav".into(),
                    fx: None,
                },
                gain_pct: 100,
            }]),
        );
        let mut b = CustomIndex::default();
        b.slots.insert(
            "soft-hitnormal".into(),
            BTreeSet::from([SourceMix {
                source: Source::File {
                    path: "samples\\kick.wav".into(),
                    fx: None,
                },
                gain_pct: 100,
            }]),
        );
        let schema = build_schema(&[a, b], None, true, 1, &BTreeSet::new());
        #[cfg(windows)]
        assert_eq!(
            schema.len(),
            1,
            "slash and backslash paths merge on Windows"
        );
        #[cfg(not(windows))]
        assert_eq!(schema.len(), 2);
    }

    fn custom_default(set: SampleSet, volume: Option<f32>, merge: bool) -> DefaultHitnormal {
        DefaultHitnormal {
            source: DefaultHitnormalSource::File {
                path: "samples/soft-hn.wav".into(),
            },
            sample_set: set,
            volume,
            merge_with_hitnormals: merge,
        }
    }

    fn custom_hn() -> Source {
        Source::File {
            path: "samples/soft-hn.wav".into(),
            fx: None,
        }
    }

    #[test]
    fn one_file_shaped_two_ways_is_two_indices() {
        // C1, D-203: the pool keys a file on its path and its shaping.
        let shaped = |gain: f32| {
            let fx = crate::SampleFx {
                gain,
                ..crate::SampleFx::default()
            };
            let mut ci = CustomIndex::default();
            ci.slots.insert(
                "soft-hitnormal".into(),
                BTreeSet::from([SourceMix {
                    source: Source::File {
                        path: "samples/kick.wav".into(),
                        fx: fx.to_key(),
                    },
                    gain_pct: 100,
                }]),
            );
            ci
        };
        let reqs = [shaped(1.0), shaped(2.0), shaped(1.5), shaped(2.0)];
        let schema = build_schema(&reqs, None, true, 1, &BTreeSet::new());
        assert_eq!(schema.len(), 3, "plain, x2 and x1.5 each need a file");
        let packages: Vec<ResolvedPackage> = reqs
            .iter()
            .enumerate()
            .map(|(i, r)| ResolvedPackage {
                time: i as Ms * 100,
                target: Target::Edge(i),
                normal_set: SampleSet::Soft,
                addition_set: SampleSet::Soft,
                whistle: false,
                finish: false,
                clap: false,
                volume: 100,
                requirement: r.clone(),
            })
            .collect();
        let idx = assign(&packages, &schema).unwrap();
        assert_ne!(idx[0], idx[1]);
        assert_ne!(idx[1], idx[2]);
        assert_eq!(idx[1], idx[3]);
    }

    #[test]
    fn a_shaped_channel_packs_its_fx_key() {
        let (mut p, projection) = drum_kit(Stacked::Keep);
        p.channels[0].sample_fx.gain = 2.0;
        let pkgs = packages_for(&p, &projection);
        let kick = &pkgs[0].samples[0];
        assert!(matches!(&kick.source, Source::File { fx: Some(k), .. } if k.gain_pct == 200));
        let hat = &pkgs[0].samples[1];
        assert!(matches!(&hat.source, Source::File { fx: None, .. }));
    }

    #[test]
    fn a_custom_default_hitnormal_plays_under_lone_additions_in_its_set() {
        // D-202: a soft custom file under a drum clap on a normal greenline.
        let clap = pkg(
            0,
            vec![sample(0, SampleSet::Drum, Hitsound::Clap, "snare.wav")],
        );
        let r = resolve(
            &clap,
            &custom_default(SampleSet::Soft, None, false),
            SampleSet::Normal,
        );
        assert_eq!(
            (r.normal_set, r.addition_set),
            (SampleSet::Soft, SampleSet::Drum)
        );
        let normal = &r.requirement.slots["soft-hitnormal"];
        assert_eq!(
            normal.iter().cloned().collect::<Vec<_>>(),
            vec![SourceMix {
                source: custom_hn(),
                gain_pct: 100
            }]
        );
        assert_eq!(r.volume, 100, "a matched volume leaves the moment alone");
        // An Auto set follows the difficulty, like `Difficulty`.
        let r = resolve(
            &clap,
            &custom_default(SampleSet::Auto, None, false),
            SampleSet::Normal,
        );
        assert_eq!(r.normal_set, SampleSet::Normal);
        assert!(
            r.requirement.slots["normal-hitnormal"]
                .iter()
                .any(|m| m.source == custom_hn())
        );
    }

    #[test]
    fn a_fixed_default_volume_takes_part_in_the_moment() {
        let mut quiet = sample(0, SampleSet::Drum, Hitsound::Clap, "snare.wav");
        quiet.volume = 0.4;
        let p = pkg(0, vec![quiet]);
        // Louder than the clap: it sets the greenline and the clap mixes in below it.
        let r = resolve(
            &p,
            &custom_default(SampleSet::Soft, Some(0.8), false),
            SampleSet::Soft,
        );
        assert_eq!(r.volume, 80);
        assert_eq!(
            r.requirement.slots["drum-hitclap"]
                .iter()
                .next()
                .unwrap()
                .gain_pct,
            50
        );
        assert_eq!(
            r.requirement.slots["soft-hitnormal"]
                .iter()
                .next()
                .unwrap()
                .gain_pct,
            100
        );
        // Quieter than the clap: baked in at its share.
        let r = resolve(
            &p,
            &custom_default(SampleSet::Soft, Some(0.2), false),
            SampleSet::Soft,
        );
        assert_eq!(r.volume, 40);
        assert_eq!(
            r.requirement.slots["soft-hitnormal"]
                .iter()
                .next()
                .unwrap()
                .gain_pct,
            50
        );
    }

    #[test]
    fn layering_under_real_hitnormals_is_opt_in() {
        let mut kick = sample(0, SampleSet::Drum, Hitsound::Normal, "kick.wav");
        kick.volume = 0.5;
        let p = pkg(0, vec![kick]);
        let off = resolve(
            &p,
            &custom_default(SampleSet::Soft, None, false),
            SampleSet::Soft,
        );
        assert_eq!(off.requirement.slots["drum-hitnormal"].len(), 1);
        let on = resolve(
            &p,
            &custom_default(SampleSet::Soft, None, true),
            SampleSet::Soft,
        );
        // Into the winning drum slot, at full share; the moment's volume is the kick's.
        assert_eq!(on.normal_set, SampleSet::Drum);
        assert_eq!(on.volume, 50);
        let slot = &on.requirement.slots["drum-hitnormal"];
        assert!(slot.contains(&SourceMix {
            source: custom_hn(),
            gain_pct: 100
        }));
        assert!(!on.requirement.slots.contains_key("soft-hitnormal"));
        // A fixed volume never raises the moment: capped at the loudest hit.
        let fixed = resolve(
            &p,
            &custom_default(SampleSet::Soft, Some(1.0), true),
            SampleSet::Soft,
        );
        assert_eq!(fixed.volume, 50);
        assert!(
            fixed.requirement.slots["drum-hitnormal"]
                .iter()
                .any(|m| m.source == custom_hn() && m.gain_pct == 100)
        );
        // Silence is never layered.
        let silent = DefaultHitnormal {
            source: DefaultHitnormalSource::Silent,
            merge_with_hitnormals: true,
            ..DefaultHitnormal::default()
        };
        assert_eq!(
            resolve(&p, &silent, SampleSet::Soft).requirement.slots["drum-hitnormal"].len(),
            1
        );
        // Not in the package, so set clashes and stacking never see it.
        assert_eq!(p.samples.len(), 1);
    }

    #[test]
    fn an_empty_object_plays_the_default_hitnormal_in_its_own_set() {
        // D-202: a default hitnormal fallback on a normal greenline.
        use crate::ProjectedHit;
        let mut project = Project::new("t", ".");
        project.export.default_hitnormal = custom_default(SampleSet::Soft, Some(0.6), false);
        let projection = Projection {
            hits: vec![ProjectedHit {
                time: 500,
                target: Target::Edge(0),
                channels: Vec::new(),
                kind: HitKind::Fallback,
                events: Vec::new(),
            }],
            warnings: Vec::new(),
        };
        let pkgs = packages_for(&project, &projection);
        assert!(pkgs[0].default_hitnormal && pkgs[0].samples.is_empty());
        let r = resolve(
            &pkgs[0],
            &project.export.default_hitnormal,
            SampleSet::Normal,
        );
        assert_eq!(
            (r.normal_set, r.addition_set),
            (SampleSet::Soft, SampleSet::Soft)
        );
        assert!(!r.whistle && !r.finish && !r.clap);
        assert_eq!(r.volume, 60);
        assert_eq!(
            r.requirement.slots["soft-hitnormal"]
                .iter()
                .cloned()
                .collect::<Vec<_>>(),
            vec![SourceMix {
                source: custom_hn(),
                gain_pct: 100
            }]
        );
        assert!(set_clashes(&project, &projection).is_empty());
        // A skin default plays the difficulty's own hitnormal at full volume.
        let skin = resolve(&pkgs[0], &DefaultHitnormal::default(), SampleSet::Drum);
        assert_eq!((skin.normal_set, skin.volume), (SampleSet::Drum, 100));
        assert!(!CustomIndex::needs_file(
            "drum-hitnormal",
            &skin.requirement.slots["drum-hitnormal"]
        ));
    }
}
