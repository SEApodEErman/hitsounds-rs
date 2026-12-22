//! Checking a planned import: what the new channels would play on the difficulty, against
//! what it played before.

use super::{
    Check, CheckContext, Choices, DiffReason, InstrumentRow, PartKey, PartSound, Row, Slot,
    reorder_participating_ids,
};
use crate::import::source::SourceDiff;
use crate::instrument::{InstrumentSource, Kit, KitVariant, MiddleC, VariantRule};
use crate::packing::{Source, packages_for, resolve};
use crate::projection::{Target, project};
use crate::{Channel, ChannelId, ChannelKind, DiffProfile, Project, SampleSource};
use osu_format::{Hitsound, SampleSet};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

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

/// Projects the rows and folded instruments onto the source difficulty and compares every
/// edge (hitsound-import.md §13.3).
#[allow(clippy::too_many_arguments)]
pub(super) fn check(
    source: &SourceDiff,
    slots: &[Vec<Slot>],
    rows: &[Row],
    instruments: &[InstrumentRow],
    sample_of: &BTreeMap<PartKey, (String, f32)>,
    timeline: &crate::DiffTimeline,
    choices: &Choices,
    ctx: Option<&CheckContext<'_>>,
) -> Check {
    let (scratch, part_of) = trial_project(rows, instruments, ctx);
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
    let mut rebuilt = played_parts(&scratch, timeline, &part_of);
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
        // An edge not in `rebuilt` is Empty, which export resets to a plain skin
        // hitnormal.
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
        // copy, so the rebuilt audible amplitude is proportional to
        // `got_pct * reference`.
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

/// A copy of the project (or an empty one) with the import's channels in it, and which
/// part each sample path in it stands for.
fn trial_project(
    rows: &[Row],
    instruments: &[InstrumentRow],
    ctx: Option<&CheckContext<'_>>,
) -> (Project, BTreeMap<PathBuf, RebuiltPart>) {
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
    (scratch, part_of)
}

/// The parts each edge would play, by slot, and whether its hitnormal can be heard.
fn played_parts(
    scratch: &Project,
    timeline: &crate::DiffTimeline,
    part_of: &BTreeMap<PathBuf, RebuiltPart>,
) -> BTreeMap<usize, (RebuiltSlots, bool)> {
    let diff = DiffProfile::new("source", "source");
    let projection = project(scratch, &diff, timeline);
    let mut rebuilt: BTreeMap<usize, (RebuiltSlots, bool)> = BTreeMap::new();
    for package in packages_for(scratch, &projection) {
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
    rebuilt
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
