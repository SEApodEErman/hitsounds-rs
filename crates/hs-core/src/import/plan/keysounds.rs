//! Folding pitched samples into instrument channels, so a piano line becomes notes in one
//! channel rather than a channel for every key (D-192).

use super::{
    CheckContext, Choices, Composition, DetectedPitch, HeardMap, InstrumentRow,
    MAX_INSTRUMENT_LAYERS, MIN_KEYSOUND_KEYS, PartKey, PartSound, Row, RowKey, argmax,
};
use crate::Ms;
use crate::instrument::Note;
use osu_format::{Hitsound, SampleSet};
use std::collections::{BTreeMap, BTreeSet};

type PitchedPart<'a> = (PartKey, DetectedPitch, Vec<&'a Row>);
/// Groups pitched sample rows on the same `(SampleSet, Hitsound)` slot (with at least
/// [`MIN_KEYSOUND_KEYS`] distinct MIDI keys) into [`InstrumentRow`] piano-roll channels.
/// Returns `(instruments, folded_row_keys, qualifying_part_count, overflow_pitched_count)`.
#[allow(clippy::too_many_arguments)]
pub(super) fn fold_keysounds(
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
            let mut instrument = InstrumentRow {
                id,
                name: layer_name((slot_set, hitsound), (multi_set, multi_sound), layer),
                set: slot_set,
                hitsound,
                keys: BTreeMap::new(),
                notes: Vec::new(),
                length_ms: 500,
                volume: 1.0,
                insert_at: rows.len(),
                skipped: choices.skipped_instruments.contains(&id),
            };
            let mut notes_map: BTreeMap<(Ms, u8), Note> = BTreeMap::new();
            let mut set_counts: BTreeMap<SampleSet, usize> = BTreeMap::new();
            let mut durations: Vec<u32> = Vec::new();
            for k in layer_keys {
                let (part, pitch, part_rows) = by_key.get_mut(&k).unwrap().remove(0);
                let Some(sample_file) = part_rows.first().and_then(|r| r.sample.clone()) else {
                    continue;
                };
                instrument.keys.insert(k, (sample_file, part));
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
            if !durations.is_empty() {
                instrument.length_ms = durations[durations.len() / 2];
            }
            instrument.notes = notes_map.into_values().collect();
            let default_set = if slot_set != SampleSet::Auto {
                slot_set
            } else {
                argmax(&set_counts, preferred).map_or(preferred[0], |(s, _)| s)
            };
            instrument.set = choices
                .instrument_sets
                .get(&id)
                .copied()
                .filter(|&s| s != SampleSet::Auto)
                .unwrap_or(default_set);
            if let Some(name) = choices.instrument_names.get(&id).map(|s| s.trim())
                && !name.is_empty()
            {
                instrument.name = name.to_owned();
            }
            instrument.volume = choices
                .instrument_volumes
                .get(&id)
                .copied()
                .unwrap_or(1.0)
                .clamp(0.05, 1.0);
            instruments.push(instrument);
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

/// The default name of an instrument: the words that tell it from the others.
fn layer_name(
    (set, hitsound): (SampleSet, Hitsound),
    (multi_set, multi_sound): (bool, bool),
    layer: usize,
) -> String {
    let set_word = match set {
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
    if layer == 0 {
        base_name
    } else {
        format!("{base_name} {}", layer + 1)
    }
}
