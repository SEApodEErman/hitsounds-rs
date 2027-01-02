//! Writing one difficulty in memory, reading it back to check it, and noting which sample
//! files it needs.

use super::{DiffExport, DiffStats, ExportPlan, hitsound_diff::hitsound_only, planning::Prepared};
use crate::export_notice::Notice;
use crate::simulate::edge_sounds;
use crate::slider_sounds::{self, BodyOverride, SliderPlaying};
use crate::write_hits::{WrittenHit, apply_hits_with_default};
use hs_core::import::general_sample_set;
use hs_core::packing::{self, CustomIndex, SliderSound, Source, SourceMix};
use hs_core::project::WriteMode;
use hs_core::projection::{DiffTimeline, EdgeKind, HitKind, Target, Warning};
use hs_core::resolve::Playing;
use hs_core::{Project, SliderSample};
use osu_format::sample::sample_file_stem;
use osu_format::{HitObject, Hitsound, OsuDocument, SampleSet, TimingPoint};
use std::collections::{BTreeMap, BTreeSet};

/// What is the same for every difficulty of an export.
pub(super) struct Rules<'a> {
    pub project: &'a Project,
    /// Writing into the mapset, not hitsound-only copies.
    pub direct: bool,
    pub schema: &'a [CustomIndex],
    /// `schema` before the default hitnormal filled its empty slots (D-202).
    pub unfilled: &'a [CustomIndex],
    pub default_fill: Option<&'a Source>,
    /// What earlier exports changed on sliders, to be put back first.
    pub previous_sliders: &'a slider_sounds::History,
}

// Files the export needs, by name, with the content of each.
// Keyed by file stem (`soft-hitclap2`). The extension follows the export format and
// is chosen when the file is rendered (D-69).
#[derive(Default)]
pub(super) struct SampleNeeds {
    pub needed: BTreeMap<String, BTreeSet<SourceMix>>,
    /// Default slider samples at custom indices (D-142, D-143).
    pub default_sliders: BTreeMap<String, BTreeSet<SourceMix>>,
    pub used_indices: BTreeSet<u32>,
    /// The indices the base hitsound difficulty uses.
    pub base_indices: BTreeSet<u32>,
}

/// A difficulty as it was written, read back with stable's rules.
struct Written<'a> {
    p: &'a Prepared<'a>,
    /// The custom index of each resolved hit.
    indices: Vec<u32>,
    hits: Vec<WrittenHit>,
    /// What plays at each edge.
    sounds: Vec<Vec<Playing>>,
    objects: Vec<HitObject>,
    points: Vec<TimingPoint>,
    general_set: SampleSet,
}

/// Writes `p` in memory and adds it to `out`, with a problem for anything that would not
/// sound as planned.
pub(super) fn write_difficulty(
    p: &Prepared<'_>,
    rules: &Rules<'_>,
    needs: &mut SampleNeeds,
    out: &mut ExportPlan,
) {
    let Rules {
        project,
        direct,
        schema,
        previous_sliders,
        ..
    } = *rules;
    let settings = &project.export;
    let file = &p.file;
    let indices = match packing::assign(&p.plan.resolved, schema) {
        Ok(i) => i,
        Err(e) => {
            out.problems.push(Notice::FileFailed {
                file: file.clone(),
                detail: e.to_string(),
            });
            return;
        }
    };
    needs.used_indices.extend(indices.iter().copied());
    if p.profile.is_none() {
        needs.base_indices.extend(indices.iter().copied());
    }
    let hits = p.plan.written_hits(p.profile, &indices);

    let (mut objects, mut points) = match (p.doc.hit_objects(), p.doc.timing_points()) {
        (Ok(o), Ok(t)) => (o, t),
        (Err(e), _) | (_, Err(e)) => {
            out.problems.push(Notice::FileFailed {
                file: file.clone(),
                detail: e.to_string(),
            });
            return;
        }
    };
    let before: Vec<String> = objects.iter().map(|o| o.serialize()).collect();
    let greenlines_before = points.iter().filter(|t| !t.uninherited).count();
    previous_sliders.restore(file, &mut objects, &mut points);
    let body_fields: Vec<_> = objects
        .iter()
        .map(slider_sounds::BodyFields::read)
        .collect();
    let general_set = general_sample_set(&p.doc);
    apply_hits_with_default(
        &p.plan.timeline,
        &mut objects,
        &mut points,
        &hits,
        schema,
        general_set,
        rules.default_fill,
    );
    let expected_edges = edge_sounds(&p.plan.timeline, &objects, &points, general_set);
    if direct && p.profile.is_some() {
        let mid_edits = slider_sounds::apply(
            &p.plan.timeline,
            &mut objects,
            &mut points,
            &p.plan.bodies,
            &p.plan.resolved,
            &indices,
            general_set,
        );
        out.sliders.remember_bodies(file, &body_fields, &objects);
        out.sliders.remember_mid_points(file, mid_edits);
    } else if !p.plan.bodies.is_empty() {
        out.warnings
            .push(Notice::BodiesNeedDirect { file: file.clone() });
    }
    // D-80: drop greenlines that change nothing. The verification below reads the
    // cleaned text back, so it checks that every edge still sounds the same.
    let greenlines_removed = if settings.remove_redundant_greenlines {
        osu_format::timing::remove_redundant(&mut points)
    } else {
        0
    };
    if direct && p.profile.is_some() {
        out.volumes.remember(file, &p.baseline_volumes, &points);
    }
    let objects_changed = objects
        .iter()
        .zip(&before)
        .filter(|(o, b)| &o.serialize() != *b)
        .count();
    let greenlines_after = points.iter().filter(|t| !t.uninherited).count();

    let mut new_doc = p.doc.clone();
    new_doc.set_timing_points(&points);
    new_doc.set_hit_objects(&objects);
    let direct_text = new_doc.serialize();

    // Verify: read the written text back and resolve every edge with stable's rules.
    let check = OsuDocument::parse(&direct_text);
    let (sounds, written_objects, written_points) = match (
        DiffTimeline::from_document(&check),
        check.hit_objects(),
        check.timing_points(),
    ) {
        (Ok(tl), Ok(o), Ok(t))
            if tl.edges == p.plan.timeline.edges && tl.ticks == p.plan.timeline.ticks =>
        {
            (edge_sounds(&tl, &o, &t, general_set), o, t)
        }
        _ => {
            out.problems
                .push(Notice::ReadBackFailed { file: file.clone() });
            return;
        }
    };
    let written = Written {
        p,
        indices,
        hits,
        sounds,
        objects: written_objects,
        points: written_points,
        general_set,
    };
    if let Some(edge) = written
        .sounds
        .iter()
        .zip(expected_edges)
        .position(|(now, before)| *now != before)
    {
        out.problems.push(Notice::SliderInterference {
            file: file.clone(),
            time: p.plan.timeline.edges[edge].time,
        });
    }
    check_edges(&written, out);
    need_edge_samples(&written, rules, needs);
    let tick_circles = need_tick_samples(&written, direct, needs, out);
    if direct {
        check_sliders(&written, rules, needs, out);
    }

    let count = |kind: HitKind| {
        p.plan
            .projection
            .hits
            .iter()
            .filter(|h| h.kind == kind && matches!(h.target, Target::Edge(_)))
            .count()
    };
    let stats = DiffStats {
        edges: p.plan.timeline.edges.len(),
        matched: count(HitKind::Matched),
        fallback: count(HitKind::Fallback),
        muted: count(HitKind::Muted),
        empty: count(HitKind::Empty),
        orphaned: p
            .plan
            .projection
            .warnings
            .iter()
            .filter(|w| matches!(w, Warning::Orphaned { .. }))
            .count(),
        ticks: p
            .plan
            .resolved
            .iter()
            .filter(|r| matches!(r.target, Target::Tick(_)))
            .count(),
        slider_bodies: p.plan.bodies.len(),
        objects_changed,
        greenlines_before,
        greenlines_after,
        greenlines_removed,
    };
    let (out_file, updated) = match settings.write_mode {
        // The base hitsound difficulty is one already.
        WriteMode::Direct => (file.clone(), direct_text),
        WriteMode::HitsoundOnly if p.profile.is_none() => (file.clone(), direct_text),
        WriteMode::HitsoundOnly => hitsound_only(
            &new_doc,
            &p.plan.timeline,
            &written.hits,
            &tick_circles,
            file,
            settings.combo_length(),
        ),
    };
    out.diffs.push(DiffExport {
        file: file.clone(),
        base: p.profile.is_none(),
        out_file,
        label: p.label.clone(),
        changed: updated != p.original,
        original: p.original.clone(),
        updated,
        stats,
        warnings: p.plan.projection.warnings.clone(),
    });
}

/// Every edge has to play what was planned for it.
fn check_edges(written: &Written<'_>, out: &mut ExportPlan) {
    let Written {
        p,
        indices,
        hits,
        sounds,
        ..
    } = written;
    let file = &p.file;
    let mut mismatches = 0;
    for (r, &index) in p.plan.resolved.iter().zip(indices) {
        let Target::Edge(edge) = r.target else {
            continue;
        };
        let expected = expected_sounds(r, index);
        let ok = if p.plan.body_only_edges.contains(&edge) {
            // D-144: empty slider heads promoted solely for a custom SliderBody
            // preserve the active greenline volume.
            sounds[edge].len() == expected.len()
                && sounds[edge]
                    .iter()
                    .zip(&expected)
                    .all(|(a, b)| a.set == b.set && a.sound == b.sound && a.index == b.index)
        } else {
            sounds[edge] == expected
        };
        if !ok {
            mismatches += 1;
            if mismatches <= 3 {
                out.problems.push(Notice::VerificationFailed {
                    file: file.clone(),
                    time: r.time,
                });
            }
        }
    }
    if mismatches > 3 {
        out.problems.push(Notice::MoreVerificationFailures {
            file: file.clone(),
            count: mismatches - 3,
        });
    }
    for hit in hits {
        let Some(sound) = sounds[hit.edge].first() else {
            continue;
        };
        if hit.index.is_some_and(|index| sound.index != index)
            || hit.volume.is_some_and(|volume| sound.volume != volume)
        {
            out.problems.push(Notice::TimingConflict {
                file: file.clone(),
                time: p.plan.timeline.edges[hit.edge].time,
            });
            break;
        }
    }
}

/// Notes the sample file behind every sound that plays.
fn need_edge_samples(written: &Written<'_>, rules: &Rules<'_>, needs: &mut SampleNeeds) {
    let Written { p, sounds, .. } = written;
    // Every sound that plays decides which files must exist. A muted end looks at
    // the unfilled schema: it never promotes a default-filled hitnormal on its own
    // (D-202). It still plays that file in game when another hit needs it.
    let muted = p.plan.muted_edges();
    for (edge, edge_sounds_now) in sounds.iter().enumerate() {
        let lookup = if muted.contains(&edge) {
            rules.unfilled
        } else {
            rules.schema
        };
        for playing in edge_sounds_now {
            if playing.index == 0 {
                continue;
            }
            let Some(slot) = sample_file_stem(playing.set, playing.sound, 1) else {
                continue;
            };
            let mixes = lookup
                .iter()
                .find(|c| c.index == Some(playing.index))
                .and_then(|c| c.slots.get(&slot));
            if let Some(mixes) =
                mixes.filter(|m| !m.is_empty() && CustomIndex::needs_file(&slot, m))
                && let Some(stem) = sample_file_stem(playing.set, playing.sound, playing.index)
            {
                needs.needed.insert(stem, mixes.clone());
            }
        }
    }
}

/// Notes the sample file of every slider tick that got a sound, and checks that the tick
/// plays it. A hitsound-only copy has circles in place of ticks: their times and sounds
/// are returned.
fn need_tick_samples(
    written: &Written<'_>,
    direct: bool,
    needs: &mut SampleNeeds,
    out: &mut ExportPlan,
) -> Vec<(hs_core::Ms, SliderPlaying)> {
    let Written {
        p,
        indices,
        objects,
        points,
        general_set,
        ..
    } = written;
    let file = &p.file;
    let tl = &p.plan.timeline;
    let mut tick_circles = Vec::new();
    for (tick, hit, index) in slider_sounds::assigned_ticks(tl, &p.plan.resolved, indices) {
        let expected = SliderPlaying {
            set: hit.normal_set,
            sound: SliderSound::Tick,
            index,
            volume: hit.volume,
        };
        let stem = if direct {
            let played = slider_sounds::tick_at(tick, objects, points, *general_set);
            if played != expected {
                out.problems.push(Notice::TickMismatch {
                    file: file.clone(),
                    time: tick.time,
                });
                continue;
            }
            out.sliders.tick_indices.insert(index);
            expected.stem()
        } else {
            tick_circles.push((tick.time, expected));
            sample_file_stem(hit.normal_set, Hitsound::Normal, index)
        };
        let tick_slot = SliderSound::Tick.stem(hit.normal_set, 1);
        if let Some(stem) = stem
            && let Some(slot) = tick_slot.as_deref()
            && let Some(mixes) = hit.requirement.slots.get(slot)
        {
            needs.needed.insert(stem, mixes.clone());
        }
    }
    tick_circles
}

impl SampleNeeds {
    /// Notes the project's default slider sample, if `playing` plays one.
    fn default_slider(&mut self, project: &Project, playing: SliderPlaying) {
        if playing.index == 0 {
            return;
        }
        let Some(stem) = playing.stem() else {
            return;
        };
        match project
            .export
            .slider_samples
            .resolve(playing.sound, playing.set)
        {
            SliderSample::SkinDefault => {}
            sample @ (SliderSample::Silent | SliderSample::File { .. }) => {
                self.default_sliders.entry(stem).or_insert_with(|| {
                    BTreeSet::from([sample.to_source_mix(playing.set, playing.sound)])
                });
            }
        }
    }
}

/// Notes the samples that slider bodies and ticks play, and checks that every slider with
/// a slide or whistle of its own plays that one.
fn check_sliders(
    written: &Written<'_>,
    rules: &Rules<'_>,
    needs: &mut SampleNeeds,
    out: &mut ExportPlan,
) {
    let Written {
        p,
        objects,
        points,
        general_set,
        ..
    } = written;
    let file = &p.file;
    let tl = &p.plan.timeline;
    let slide_spans = slider_sounds::slides_with_object(tl, objects, points, *general_set);
    for &(_, _, _, playing) in &slide_spans {
        if playing.index == 0 {
            continue;
        }
        let Some(slot) = playing.sound.stem(playing.set, 1) else {
            continue;
        };
        let mixes = rules
            .schema
            .iter()
            .find(|c| c.index == Some(playing.index))
            .and_then(|c| c.slots.get(&slot));
        if let Some(mixes) = mixes {
            if !mixes.is_empty()
                && CustomIndex::needs_file(&slot, mixes)
                && let Some(stem) = playing.stem()
            {
                needs.needed.insert(stem, mixes.clone());
            }
        } else {
            needs.default_slider(rules.project, playing);
        }
    }
    for &tick in &tl.ticks {
        let playing = slider_sounds::tick_at(tick, objects, points, *general_set);
        needs.default_slider(rules.project, playing);
    }
    // D-144: verify every custom SliderBody span resolved to its intended sample.
    // A tail greenline within `apply_hits`'s 2 ms fuzziness activates up to
    // `HITSOUND_LOOKAHEAD_MS + 2` ms before `tail_time`, matching `slider_sounds::apply`'s
    // mid-slider tail guard.
    const TAIL_VERIFY_GUARD_MS: hs_core::Ms =
        osu_format::timing::HITSOUND_LOOKAHEAD_MS as hs_core::Ms + 2;
    let slider_ends: BTreeMap<usize, hs_core::Ms> = tl
        .edges
        .iter()
        .filter(|e| e.kind == EdgeKind::SliderTail)
        .map(|e| (e.object, e.time))
        .collect();
    let slider_heads: BTreeMap<usize, hs_core::Ms> = tl
        .edges
        .iter()
        .filter(|e| e.kind == EdgeKind::SliderHead)
        .map(|e| (e.object, e.time))
        .collect();
    for (&object, body) in &p.plan.bodies {
        if !body.has_custom_sample() {
            continue;
        }
        let (Some(&head_time), Some(&tail_time)) =
            (slider_heads.get(&object), slider_ends.get(&object))
        else {
            continue;
        };
        if tail_time <= head_time {
            continue;
        }
        let checks = [
            body.slide.as_ref().map(|s| (SliderSound::Slide, s)),
            body.whistle
                .then_some(body.whistle_sample.as_ref())
                .flatten()
                .map(|s| (SliderSound::Whistle, s)),
        ];
        for (sound, sample) in checks.into_iter().flatten() {
            let mut spans: Vec<_> = slide_spans
                .iter()
                .filter(|&&(obj, start, _, pl)| {
                    obj == object && pl.sound == sound && start < tail_time - TAIL_VERIFY_GUARD_MS
                })
                .collect();
            if spans.is_empty() {
                spans = slide_spans
                    .iter()
                    .filter(|&&(obj, start, _, pl)| {
                        obj == object && pl.sound == sound && start == head_time
                    })
                    .collect();
            }
            let mismatch = if spans.is_empty() {
                Some("no playing slider segment".to_owned())
            } else {
                spans
                    .iter()
                    .find_map(|&&(_, start, _, pl)| body_mismatch(body, sample, start, pl, needs))
            };
            if let Some(reason) = mismatch {
                out.problems.push(Notice::SliderBodyMismatch {
                    file: file.clone(),
                    time: head_time,
                    reason,
                });
            }
        }
    }
}

/// How a slider body sounds wrong from `start` on, where it should play `sample`; `None`
/// if it is right.
fn body_mismatch(
    body: &BodyOverride,
    sample: &SliderSample,
    start: hs_core::Ms,
    pl: SliderPlaying,
    needs: &SampleNeeds,
) -> Option<String> {
    if body.sample_set != SampleSet::Auto && pl.set != body.sample_set {
        return Some(format!(
            "at {start} ms resolved set {:?} instead of {:?}",
            pl.set, body.sample_set
        ));
    }
    if pl.index == 0 {
        return Some(format!("at {start} ms fell back to skin index 0"));
    }
    let expected = BTreeSet::from([sample.to_source_mix(pl.set, pl.sound)]);
    let Some(slot) = pl.sound.stem(pl.set, 1) else {
        return Some(format!("at {start} ms had invalid set {:?}", pl.set));
    };
    if !CustomIndex::needs_file(&slot, &expected) {
        return pl.stem().and_then(|st| {
            (needs.needed.contains_key(&st) || needs.default_sliders.contains_key(&st))
                .then(|| format!("at {start} ms wrote {st} instead of skin default"))
        });
    }
    let ok = pl
        .stem()
        .and_then(|st| needs.needed.get(&st))
        .is_some_and(|got| got == &expected);
    (!ok).then(|| {
        format!(
            "at {start} ms played {:?} idx {} ({})",
            pl.set,
            pl.index,
            pl.stem().unwrap_or_default()
        )
    })
}

/// The sounds a planned hit should make once it is written.
fn expected_sounds(r: &packing::ResolvedPackage, index: u32) -> Vec<Playing> {
    let mut out = vec![Playing {
        set: r.normal_set,
        sound: Hitsound::Normal,
        index,
        volume: r.volume,
    }];
    for (on, sound) in [
        (r.whistle, Hitsound::Whistle),
        (r.finish, Hitsound::Finish),
        (r.clap, Hitsound::Clap),
    ] {
        if on {
            out.push(Playing {
                set: r.addition_set,
                sound,
                index,
                volume: r.volume,
            });
        }
    }
    out
}
