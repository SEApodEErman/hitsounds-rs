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
    /// How loud it is in the mix, to a whole percent (D-207).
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
                    // The same file shaped two ways is two sounds (D-203).
                    fx: ch.sample_fx.to_key(),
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
/// differs from it only by the rounding to 5 % that older versions exported with (D-207).
/// Otherwise such a project's next export would pack its exact mixes around the rounded
/// ones, with new index numbers and many more greenlines, or fail with growth disabled.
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
mod tests;
