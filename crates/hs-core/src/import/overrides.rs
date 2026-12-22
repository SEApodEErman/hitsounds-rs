//! Importing other difficulties' differences as per-diff overrides (D-141,
//! hitsound-import.md §13).
//!
//! When a mapset has a gimmicky or overmapped difficulty whose hitsounds differ from
//! the chosen Base difficulty, [`plan_overrides`] projects the planned Base onto each
//! selected extra difficulty (using its `match_leniency_ms`) and computes only the
//! minimal `AddEvent` / `RemoveEvent` overrides and differing volume curve.
//!
//! Sounds that appear only in an extra difficulty (never in Base) become channels with
//! empty base events (`events: []`), triggered solely through `Override::AddEvent` on
//! the difficulty that plays them.

use super::plan::{self, Choices, Composition, InstrumentRow, PartKey, Row};
use super::source::{Mode, SliderBodies, SourceDiff};
use crate::projection::{Target, project};
use crate::{Channel, ChannelId, DiffProfile, Ms, Project, VolumeEnvelope};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// Per-difficulty overrides planned for one extra difficulty.
#[derive(Debug, Clone, PartialEq)]
pub struct DiffOverridePlan {
    /// `.osu` filename matching [`DiffProfile::file`].
    pub file: String,
    /// `[Metadata] Version`.
    pub label: String,
    /// Events to add on this diff (`Override::AddEvent`).
    pub add: Vec<(PartKey, Ms)>,
    /// Base events to remove on this diff (`Override::RemoveEvent`), at the Base event's
    /// own timestamp so `DiffProfile::apply_overrides` cancels it cleanly.
    pub remove: Vec<(PartKey, Ms)>,
    /// Per-diff volume curve when it differs from Base's effective volume curve.
    pub volume: Option<VolumeEnvelope>,
}

/// Everything extra-difficulty override imports add alongside Base.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OverridesPlan {
    /// Diff-only channels (parts never heard in Base). Their `events` are always empty;
    /// their hits live solely in `diffs[..].add`.
    pub extra_rows: Vec<Row>,
    pub diffs: Vec<DiffOverridePlan>,
}

impl OverridesPlan {
    pub fn total_overrides(&self) -> usize {
        self.diffs
            .iter()
            .map(|d| d.add.len() + d.remove.len())
            .sum()
    }
}

/// Computes minimal per-diff overrides for each `(file, SourceDiff)` in `extras` against
/// the planned Base `base_rows`, `base_instruments` and `base_volume`.
pub fn plan_overrides(
    base_rows: &[Row],
    base_instruments: &[InstrumentRow],
    base_volume: &VolumeEnvelope,
    extras: &[(String, &SourceDiff)],
    comp: &Composition,
    choices: &Choices,
    leniency_for: impl Fn(&str) -> f64,
) -> OverridesPlan {
    if extras.is_empty() {
        return OverridesPlan::default();
    }

    // Build a scratch project representing what Base will project (non-skipped rows and
    // folded keysound instruments).
    let mut scratch = Project::new("overrides-base", PathBuf::new());
    let mut part_of_ch: BTreeMap<ChannelId, PartKey> = BTreeMap::new();
    let mut base_parts: BTreeSet<PartKey> = BTreeSet::new();
    let mut skipped_parts: BTreeSet<PartKey> = BTreeSet::new();
    for row in base_rows {
        if row.skipped {
            skipped_parts.insert(row.key.part);
            continue;
        }
        base_parts.insert(row.key.part);
        let mut ch = Channel::new(0, row.name.clone(), row.set, row.key.part.hitsound);
        ch.volume = row.volume;
        ch.events = row.events.clone();
        let id = scratch.add_channel(ch);
        part_of_ch.insert(id, row.key.part);
    }
    // Parts folded into a Base instrument channel are already owned by Base; treat them
    // as base parts (or skipped if the instrument is skipped) so extra diffs don't spawn
    // duplicate diff-only sample channels for them.
    let mut instrument_parts: BTreeSet<PartKey> = BTreeSet::new();
    for inst in base_instruments {
        for &(_, part_key) in inst.keys.values() {
            instrument_parts.insert(part_key);
            if inst.skipped {
                skipped_parts.insert(part_key);
            } else {
                base_parts.insert(part_key);
            }
        }
    }
    // Parts that appear in any non-skipped base row aren't skipped.
    skipped_parts.retain(|p| !base_parts.contains(p));

    // Resolve every extra diff into edge parts and collect diff-only parts across all
    // extra diffs so their home slot/sample/volume can be planned cleanly.
    let mut extra_edges = Vec::new();
    let mut resolved_extras: Vec<(&str, &SourceDiff, Vec<Vec<plan::Slot>>)> = Vec::new();
    for (file, diff) in extras {
        if diff.mode == Mode::Mania {
            continue;
        }
        let slots = plan::edge_slots(diff, comp, choices);
        for edge in &diff.edges {
            extra_edges.push(edge.clone());
        }
        resolved_extras.push((file.as_str(), *diff, slots));
    }

    let mut extra_rows: Vec<Row> = Vec::new();
    if !extra_edges.is_empty() {
        extra_edges.sort_by_key(|e| e.time);
        let combined = SourceDiff {
            mode: Mode::Standard,
            label: "extras".into(),
            edges: extra_edges,
            volume: VolumeEnvelope::default(),
            bodies: SliderBodies::default(),
            timeline: None,
        };
        let flat_choices = Choices {
            group_keysounds: false,
            ..choices.clone()
        };
        let combined_plan = plan::plan(&combined, comp, &flat_choices);
        let mut used_names: BTreeSet<String> = base_rows
            .iter()
            .map(|r| r.name.to_ascii_lowercase())
            .chain(base_instruments.iter().map(|i| i.name.to_ascii_lowercase()))
            .collect();
        for mut row in combined_plan.rows {
            if !base_parts.contains(&row.key.part) && !skipped_parts.contains(&row.key.part) {
                row.events.clear();
                if used_names.contains(&row.name.to_ascii_lowercase()) {
                    let base = row.name.clone();
                    for n in 2.. {
                        let candidate = format!("{base} {n}");
                        if !used_names.contains(&candidate.to_ascii_lowercase()) {
                            row.name = candidate;
                            break;
                        }
                    }
                }
                used_names.insert(row.name.to_ascii_lowercase());
                extra_rows.push(row);
            }
        }
    }

    // Diff each extra difficulty against what Base projects onto its timeline.
    let mut diffs = Vec::new();
    for (file, diff, slots) in resolved_extras {
        let Some(timeline) = diff.timeline.as_ref() else {
            continue;
        };
        let mut profile = DiffProfile::new(file, &diff.label);
        profile.match_leniency_ms = leniency_for(file);
        let projection = project(&scratch, &profile, timeline);
        // Map each timeline edge index to the `(PartKey, base_event_time)` pairs Base
        // projected onto it.
        let mut projected: BTreeMap<usize, Vec<(PartKey, Ms)>> = BTreeMap::new();
        for hit in &projection.hits {
            let Target::Edge(i) = hit.target else {
                continue;
            };
            let list = projected.entry(i).or_default();
            for &(ch_id, ev_time) in &hit.events {
                if let Some(&part) = part_of_ch.get(&ch_id) {
                    list.push((part, ev_time));
                }
            }
        }

        let mut add: Vec<(PartKey, Ms)> = Vec::new();
        let mut remove: Vec<(PartKey, Ms)> = Vec::new();
        let mut seen_edges: BTreeSet<usize> = BTreeSet::new();
        for (edge, edge_slots) in diff.edges.iter().zip(&slots) {
            let Some(i) = edge.edge else {
                continue;
            };
            seen_edges.insert(i);
            let want: BTreeSet<PartKey> = edge_slots
                .iter()
                .flat_map(|s| s.parts.iter().map(|&(k, _)| k))
                .filter(|k| !skipped_parts.contains(k) && !instrument_parts.contains(k))
                .collect();
            let base_here = projected.get(&i).map(Vec::as_slice).unwrap_or(&[]);
            for &(part, ev_time) in base_here {
                if !want.contains(&part) {
                    remove.push((part, ev_time));
                }
            }
            for &part in &want {
                if !base_here.iter().any(|&(p, _)| p == part) {
                    add.push((part, edge.time));
                }
            }
        }
        // Any edge that had no source slots at all (e.g. plain skin normal only) where
        // Base still projected something needs a RemoveEvent.
        for (i, base_here) in &projected {
            if seen_edges.contains(i) {
                continue;
            }
            for &(part, ev_time) in base_here {
                remove.push((part, ev_time));
            }
        }
        add.sort_unstable();
        add.dedup();
        remove.sort_unstable();
        remove.dedup();

        let volume = (diff.volume != *base_volume).then(|| diff.volume.clone());
        diffs.push(DiffOverridePlan {
            file: file.to_owned(),
            label: diff.label.clone(),
            add,
            remove,
            volume,
        });
    }

    OverridesPlan { extra_rows, diffs }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::plan::{PartSound, plan};
    use crate::import::source::{self, Folder};
    use osu_format::{Hitsound, OsuDocument};

    fn folder(names: &[&str]) -> Folder {
        Folder::new(names.iter().map(|&n| (n.to_owned(), 5000)))
    }

    fn doc(version: &str, timing: &str, objects: &str) -> String {
        format!(
            "osu file format v14\n\n[General]\nSampleSet: Soft\nMode: 0\n\n[Metadata]\nVersion:{version}\n\n[TimingPoints]\n{timing}\n\n[HitObjects]\n{objects}"
        )
    }

    #[test]
    fn gimmicky_diff_produces_only_minimal_add_remove_and_diff_only_channels() {
        // Base diff: clap at 1000, kick at 2000, clap at 3000.
        let base_doc = doc(
            "Insane",
            "0,500,4,2,1,100,1,0",
            "256,192,1000,1,8,0:0:0:0:\n256,192,2000,1,0,0:0:2:0:\n256,192,3000,1,8,0:0:0:0:\n",
        );
        // Gimmick diff:
        // - 1001: clap (within 5 ms of Base's 1000 -> no override!)
        // - 1500: extra clap (Base has none -> AddEvent)
        // - 2000: plain skin normal (Base had kick -> RemoveEvent(kick, 2000))
        // - 2500: diff-only bell (not in Base -> extra channel with 0 base events +
        //   AddEvent)
        // - 3000: no object at all (projection drops Base naturally -> no override!)
        let gimmick_doc = doc(
            "Gimmick",
            "0,500,4,2,1,80,1,0",
            "256,192,1001,1,8,0:0:0:0:\n256,192,1500,1,8,0:0:0:0:\n256,192,2000,1,0,0:0:0:0:\n256,192,2500,1,2,0:3:3:0:\n",
        );
        let f = folder(&[
            "soft-hitclap.wav",
            "soft-hitnormal2.wav",
            "drum-hitwhistle3.wav",
        ]);
        let base = source::read(&OsuDocument::parse(&base_doc), &f).unwrap();
        let gimmick = source::read(&OsuDocument::parse(&gimmick_doc), &f).unwrap();
        let comp = Composition {
            files: BTreeMap::from([
                ("soft-hitclap.wav".into(), vec![(0, 1.0)]),
                ("soft-hitnormal2.wav".into(), vec![(1, 1.0)]),
                ("drum-hitwhistle3.wav".into(), vec![(2, 1.0)]),
            ]),
            unresolved: BTreeSet::new(),
            pitches: BTreeMap::new(),
        };
        let choices = Choices::default();
        let base_plan = plan(&base, &comp, &choices);
        let overrides = plan_overrides(
            &base_plan.rows,
            &base_plan.instruments,
            &base.volume,
            &[("gimmick.osu".into(), &gimmick)],
            &comp,
            &choices,
            |_| 5.0,
        );

        // One diff-only channel for the drum whistle bell, with 0 base events.
        assert_eq!(overrides.extra_rows.len(), 1);
        let bell = PartKey {
            sound: PartSound::Audio(2),
            hitsound: Hitsound::Whistle,
        };
        assert_eq!(overrides.extra_rows[0].key.part, bell);
        assert!(overrides.extra_rows[0].events.is_empty());

        let clap = PartKey {
            sound: PartSound::Audio(0),
            hitsound: Hitsound::Clap,
        };
        let kick = PartKey {
            sound: PartSound::Audio(1),
            hitsound: Hitsound::Normal,
        };
        assert_eq!(overrides.diffs.len(), 1);
        let d = &overrides.diffs[0];
        assert_eq!(d.add, vec![(clap, 1500), (bell, 2500)]);
        assert_eq!(d.remove, vec![(kick, 2000)]);
        assert!(
            d.volume.is_some(),
            "gimmick volume 80% differs from base 100%"
        );
    }
}
