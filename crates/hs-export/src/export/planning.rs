//! Step one: works out every difficulty and sample file in memory, and verifies them.

use super::{
    DiffExport, DiffStats, ExportPlan, SampleFile,
    hitsound_diff::{base_document, base_file_name, base_template, hitsound_only},
    manifest::Manifest,
    samples::{blank_sample, sample_file, single_source},
    write::audio_filename,
};
use crate::diff_plan::{DiffPlan, apply_body_anti_leakage, build_schema};
use crate::notice::Notice;
use crate::same_file::same_file;
use crate::sample_checks::{SampleIssue, auto_fix_with, is_sustained_stem};
use crate::sample_library::{SampleLibrary, describe};
use crate::sample_names::{SampleName, parse_sample_name};
use crate::simulate::edge_sounds;
use crate::slider_sounds::{self, SliderPlaying};
use crate::write_hits::apply_hits_with_default;
use hs_core::import::general_sample_set;
use hs_core::packing::{self, CustomIndex, SliderSound, Source, SourceMix};
use hs_core::paths::{claim_owned, name_key, owns, same_file_name};
use hs_core::project::WriteMode;
use hs_core::projection::{DiffTimeline, EdgeKind, HitKind, Target, Warning};
use hs_core::resolve::Playing;
use hs_core::{DiffProfile, Project, SliderSample};
use osu_format::sample::sample_file_stem;
use osu_format::{Hitsound, OsuDocument, SampleSet};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

/// A sample file in the mapset that hitsounds-rs did not write.
struct Foreign {
    file: String,
    name: SampleName,
}

struct Prepared<'a> {
    /// `None` for the base hitsound difficulty (D-95).
    profile: Option<&'a DiffProfile>,
    file: String,
    label: String,
    original: String,
    doc: OsuDocument,
    plan: DiffPlan,
}

pub(crate) fn osu_file(file: &str) -> bool {
    let mut parts = Path::new(file).components();
    matches!(parts.next(), Some(Component::Normal(part)) if part == file)
        && parts.next().is_none()
        && Path::new(file)
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("osu"))
}

pub(crate) struct ExistingSample {
    pub file: String,
    pub len: u64,
    pub name: SampleName,
}

pub(crate) fn existing_samples(
    project: &Project,
    manifest: &Manifest,
) -> BTreeMap<String, ExistingSample> {
    let taking_over =
        project.export.write_mode == WriteMode::Direct && project.export.take_over_samples;
    let mut samples = BTreeMap::new();
    let mut files: Vec<(String, u64)> = Vec::new();
    if let Ok(listing) = std::fs::read_dir(&project.mapset_dir) {
        for entry in listing.flatten() {
            let Ok(file) = entry.file_name().into_string() else {
                continue;
            };
            if !entry.file_type().is_ok_and(|t| t.is_file()) {
                continue;
            }
            let len = entry.metadata().map_or(0, |m| m.len());
            files.push((file, len));
        }
    }
    let ours = manifest.owned(
        &project.mapset_dir,
        files.iter().map(|(file, _)| file.as_str()),
    );
    files.retain(|(file, _)| !ours.contains(file));
    // Sort deterministically, putting osu!'s preferred extension (wav, mp3, ogg) first
    // so `or_insert` always picks the extension osu!stable plays.
    files.sort_by_key(|(f, _)| {
        let ext = f
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default();
        let rank = match ext.as_str() {
            "wav" => 0,
            "mp3" => 1,
            "ogg" => 2,
            _ => 3,
        };
        (rank, f.to_ascii_lowercase())
    });
    for (file, len) in files {
        if let Some(name) = parse_sample_name(&file).filter(|name| !taking_over || !name.is_hit()) {
            samples
                .entry(name.stem.clone())
                .or_insert(ExistingSample { file, len, name });
        }
    }
    samples
}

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

/// Plans an export of every enabled difficulty. Reads the mapset, writes nothing.
pub fn plan(project: &Project, project_dir: &Path, library: &mut SampleLibrary) -> ExportPlan {
    let settings = &project.export;
    let mapset = &project.mapset_dir;
    let mut out = ExportPlan {
        mode: settings.write_mode,
        mapset_dir: mapset.clone(),
        diffs: Vec::new(),
        samples: Vec::new(),
        stale: Vec::new(),
        taken_over: Vec::new(),
        schema: Vec::new(),
        problems: Vec::new(),
        warnings: Vec::new(),
        inputs: BTreeMap::new(),
        retained: Vec::new(),
        targets: BTreeMap::new(),
        sliders: slider_sounds::History::default(),
    };

    if let (Ok(proj), Ok(ms)) = (project_dir.canonicalize(), mapset.canonicalize())
        && proj.starts_with(&ms)
    {
        out.problems.push(Notice::ProjectInsideMapset);
    }

    // What is in the mapset, and which of it is ours.
    let manifest = match Manifest::load_checked(project_dir) {
        Ok(manifest) => manifest,
        Err(warning) => {
            out.warnings.push(warning);
            Manifest::default()
        }
    };
    let previous_sliders = if manifest.applies_to(mapset) {
        manifest.sliders.clone()
    } else {
        slider_sounds::History::default()
    };
    out.sliders = previous_sliders.clone();
    out.inputs = match crate::safe_write::snapshot(mapset, |file| {
        osu_file(file) || parse_sample_name(file).is_some()
    }) {
        Ok(inputs) => inputs,
        Err(e) => {
            out.problems.push(Notice::MapsetUnreadable {
                dir: mapset.display().to_string(),
                detail: e.to_string(),
            });
            return out;
        }
    };
    // The files that are ours, spelled as the mapset spells them. On a case-sensitive
    // disk a file that only differs in case from one of ours is not (D-166).
    let ours = manifest.owned(mapset, out.inputs.keys().map(String::as_str));
    let direct = settings.write_mode == WriteMode::Direct;
    let foreign: Vec<Foreign> = out
        .inputs
        .keys()
        .filter(|f| direct && !ours.contains(f.as_str()))
        .filter_map(|f| {
            parse_sample_name(f).map(|name| Foreign {
                file: f.clone(),
                name,
            })
        })
        .collect();
    let take_over = settings.take_over_samples && direct;
    // D-95: the base hitsound difficulty borrows the settings and timing of the first
    // difficulty, the one the editor's base layer uses.
    let generated = manifest.hitsound_diff(mapset).map(str::to_owned);
    // Whether two names in the mapset are one file on its disk (D-166).
    let same = |a: &str, b: &str| same_file(mapset, a, b);
    // The file we wrote, spelled as the mapset has it, by the ownership rule: one that
    // differs only in case is ours only where the disk says it is the same file, and on a
    // case-sensitive disk is the user's, never rewritten or removed with ours (D-166).
    let owned_base: Option<String> = generated.as_deref().and_then(|g| {
        claim_owned([g], out.inputs.keys().map(String::as_str), same)
            .into_iter()
            .next()
            .map(str::to_owned)
    });
    let base = settings.base_hitsound_diff.then(|| {
        base_template(
            mapset,
            &out.inputs,
            generated.as_deref(),
            project.audio.reference_diff.as_deref(),
        )
    });
    let base_name = base
        .as_ref()
        .and_then(|t| t.as_ref().ok())
        .map(|t| base_file_name(&t.file));
    let ours_or_written = |file: &str| {
        [owned_base.as_deref(), base_name.as_deref()]
            .into_iter()
            .flatten()
            .any(|name| owns(name, file, same))
    };
    let enabled: BTreeSet<_> = project
        .diffs
        .iter()
        .filter(|d| d.enabled)
        .map(|d| d.file.as_str())
        .collect();
    // Keep generated samples still in use in difficulties outside this write.
    let unchanged: Vec<_> = out
        .inputs
        .keys()
        .filter(|file| osu_file(file) && !enabled.contains(file.as_str()) && !ours_or_written(file))
        .collect();
    let mut retained_indices = BTreeSet::new();
    let mut protected_audio = BTreeSet::new();
    for file in &unchanged {
        let parsed = std::fs::read_to_string(mapset.join(file))
            .ok()
            .and_then(|text| {
                let doc = OsuDocument::parse(&text);
                protected_audio.extend(audio_filename(&doc));
                Some((doc.timing_points().ok()?, doc.hit_objects().ok()?))
            });
        if direct && !take_over {
            if let Some((points, objects)) = parsed {
                retained_indices.extend(points.iter().map(|t| t.sample_index).filter(|&i| i != 0));
                retained_indices.extend(
                    objects
                        .iter()
                        .map(|o| o.hit_sample.index)
                        .filter(|&i| i != 0),
                );
            } else {
                retained_indices.extend(
                    out.inputs
                        .keys()
                        .filter_map(|f| parse_sample_name(f).map(|n| n.index)),
                );
                out.warnings.push(Notice::UsageUnknown {
                    file: file.to_string(),
                });
            }
        }
    }
    // Index numbers that already mean something in this mapset are never reused (D-38).
    let mut reserved = retained_indices.clone();
    if !take_over {
        reserved.extend(foreign.iter().map(|f| f.name.index));
    }

    // Project and pack every enabled difficulty (deduplicated case-insensitively on Windows).
    let mut prepared: Vec<Prepared<'_>> = Vec::new();
    let mut seen_diffs: BTreeSet<String> = BTreeSet::new();
    for profile in project.diffs.iter().filter(|d| d.enabled) {
        let file = &profile.file;
        let key = if cfg!(windows) {
            file.to_ascii_lowercase()
        } else {
            file.clone()
        };
        if !seen_diffs.insert(key) {
            continue;
        }
        if !osu_file(&profile.file) || !out.inputs.contains_key(&profile.file) {
            out.problems.push(Notice::NotADifficulty {
                file: profile.file.clone(),
            });
            continue;
        }
        let original = match std::fs::read(mapset.join(&profile.file)).map(String::from_utf8) {
            Ok(Ok(text)) => text,
            Ok(Err(_)) => {
                out.problems.push(Notice::NotUtf8 {
                    file: profile.file.clone(),
                });
                continue;
            }
            Err(e) => {
                out.problems.push(Notice::FileFailed {
                    file: profile.file.clone(),
                    detail: e.to_string(),
                });
                continue;
            }
        };
        let doc = OsuDocument::parse(&original);
        if doc.format_version().is_none() {
            out.problems
                .push(Notice::NoFormatHeader { file: file.clone() });
            continue;
        }
        if !matches!(doc.value("General", "Mode"), None | Some("0") | Some("2")) {
            out.problems.push(Notice::UnsupportedMode {
                file: profile.file.clone(),
            });
            continue;
        }
        match DiffTimeline::from_document(&doc) {
            Ok(timeline) => {
                protected_audio.extend(audio_filename(&doc));
                let plan = DiffPlan::for_diff(project, profile, timeline);
                if direct
                    && doc.format_version().is_some_and(|version| version < 14)
                    && !plan.bodies.is_empty()
                {
                    out.problems
                        .push(Notice::SliderBodiesNeedV14 { file: file.clone() });
                }
                prepared.push(Prepared {
                    profile: Some(profile),
                    file: profile.file.clone(),
                    label: profile.label.clone(),
                    original,
                    doc,
                    plan,
                });
            }
            Err(e) => out.problems.push(Notice::FileFailed {
                file: profile.file.clone(),
                detail: e.to_string(),
            }),
        }
    }
    match base {
        Some(Ok(template)) => {
            let plan = DiffPlan::for_base(project, Some(&template.timeline));
            let file = base_file_name(&template.file);
            // Ours, if it is the file this export writes, under its own spelling of the name.
            // osu! reads names by `name_key`, so that is the test, as it is for samples.
            let key = name_key(&file);
            let ours = owned_base.clone().filter(|o| name_key(o) == key);
            // Any other file that osu! would take for it, which only differs in case or
            // Unicode form, is not ours: it is another file on disk (a listing never holds
            // two names for one file), so the export is blocked rather than writing beside
            // it or over it (D-166).
            let other = out
                .inputs
                .keys()
                .find(|f| name_key(f) == key && Some(*f) != ours.as_ref())
                .cloned();
            if plan.timeline.edges.is_empty() {
                out.problems.push(Notice::BaseHasNoHits);
            } else if direct && let Some(other) = other {
                out.problems.push(Notice::BaseFileForeign { file: other });
            } else {
                let file = ours.clone().filter(|_| direct).unwrap_or(file);
                let original = if direct && ours.is_some() {
                    std::fs::read_to_string(mapset.join(&file)).unwrap_or_default()
                } else {
                    String::new()
                };
                prepared.push(Prepared {
                    profile: None,
                    file,
                    label: "Base hitsound difficulty".into(),
                    original,
                    doc: base_document(&template.doc, &plan.timeline),
                    plan,
                });
            }
        }
        Some(Err(problem)) => out.problems.push(problem),
        None => {}
    }
    // An earlier base hitsound difficulty that this export doesn't write again goes, as
    // generated samples do (findings 7, "no unused files"). It is backed up first.
    if direct
        && let Some(old) = &owned_base
        && !prepared
            .iter()
            .any(|p| p.profile.is_none() && p.file == *old)
    {
        out.stale.push(old.clone());
    }
    if project.diffs.iter().all(|d| !d.enabled) && !settings.base_hitsound_diff {
        out.problems.push(Notice::NothingEnabled);
    }
    let protected_audio: BTreeSet<_> = protected_audio
        .iter()
        .filter_map(|path| path.to_str())
        .filter(|name| parse_sample_name(name).is_some())
        .map(str::to_ascii_lowercase)
        .collect();
    reserved.extend(
        protected_audio
            .iter()
            .filter_map(|name| parse_sample_name(name).map(|n| n.index)),
    );

    // D-144: attach default slider slots to non-overridden sliders when any difficulty
    // overrides that `(set, sound)`, so custom slider indices cannot leak onto normal sliders.
    apply_body_anti_leakage(project, prepared.iter_mut().map(|p| &mut p.plan));

    // One custom-index schema for the whole mapset (findings 8).
    let mut schema = build_schema(
        prepared.iter().map(|p| &p.plan),
        &project.schema,
        settings,
        &reserved,
    );
    // D-202: a custom default hitnormal fills the empty hitnormal slots, so objects
    // riding an index without a hitnormal of their own play it. The saved schema keeps
    // only what the hits asked for, so later exports still merge freely.
    let unfilled = schema.clone();
    let default_hitnormal = &settings.default_hitnormal;
    let default_fill = crate::diff_plan::default_fill_source(default_hitnormal);
    crate::diff_plan::fill_default_hitnormals(
        &mut schema,
        default_hitnormal,
        &crate::diff_plan::default_fill_sets(default_hitnormal, false),
        None,
    );
    let mut base_indices: BTreeSet<u32> = BTreeSet::new();

    // Files the export needs, by name, with the content of each.
    // Keyed by file stem (`soft-hitclap2`). The extension follows the export format and
    // is chosen when the file is rendered (D-69).
    let mut needed: BTreeMap<String, BTreeSet<SourceMix>> = BTreeMap::new();
    let mut default_sliders: BTreeMap<String, BTreeSet<SourceMix>> = BTreeMap::new();
    let mut used_indices: BTreeSet<u32> = BTreeSet::new();

    for p in &prepared {
        let file = &p.file;
        let indices = match packing::assign(&p.plan.resolved, &schema) {
            Ok(i) => i,
            Err(e) => {
                out.problems.push(Notice::FileFailed {
                    file: file.clone(),
                    detail: e.to_string(),
                });
                continue;
            }
        };
        used_indices.extend(indices.iter().copied());
        if p.profile.is_none() {
            base_indices.extend(indices.iter().copied());
        }
        let hits = p.plan.written_hits(p.profile, &indices);

        let (mut objects, mut points) = match (p.doc.hit_objects(), p.doc.timing_points()) {
            (Ok(o), Ok(t)) => (o, t),
            (Err(e), _) | (_, Err(e)) => {
                out.problems.push(Notice::FileFailed {
                    file: file.clone(),
                    detail: e.to_string(),
                });
                continue;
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
            &schema,
            general_set,
            default_fill.as_ref(),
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
                continue;
            }
        };
        if let Some(edge) = sounds
            .iter()
            .zip(expected_edges)
            .position(|(now, before)| *now != before)
        {
            out.problems.push(Notice::SliderInterference {
                file: file.clone(),
                time: p.plan.timeline.edges[edge].time,
            });
        }
        let mut mismatches = 0;
        for (r, &index) in p.plan.resolved.iter().zip(&indices) {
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
        for hit in &hits {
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

        // Every sound that plays decides which files must exist. A muted end looks at
        // the unfilled schema: it never promotes a default-filled hitnormal on its own
        // (D-202). It still plays that file in game when another hit needs it.
        let muted = p.plan.muted_edges();
        for (edge, edge_sounds_now) in sounds.iter().enumerate() {
            let lookup = if muted.contains(&edge) {
                &unfilled
            } else {
                &schema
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
                    needed.insert(stem, mixes.clone());
                }
            }
        }

        let tl = &p.plan.timeline;
        let mut tick_circles = Vec::new();
        for (tick, hit, index) in slider_sounds::assigned_ticks(tl, &p.plan.resolved, &indices) {
            let expected = SliderPlaying {
                set: hit.normal_set,
                sound: SliderSound::Tick,
                index,
                volume: hit.volume,
            };
            let stem = if direct {
                let played =
                    slider_sounds::tick_at(tick, &written_objects, &written_points, general_set);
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
                needed.insert(stem, mixes.clone());
            }
        }
        let mut record_default_slider = |playing: SliderPlaying| {
            if playing.index == 0 {
                return;
            }
            let Some(stem) = playing.stem() else {
                return;
            };
            match settings.slider_samples.resolve(playing.sound, playing.set) {
                SliderSample::SkinDefault => {}
                sample @ (SliderSample::Silent | SliderSample::File { .. }) => {
                    default_sliders.entry(stem).or_insert_with(|| {
                        BTreeSet::from([sample.to_source_mix(playing.set, playing.sound)])
                    });
                }
            }
        };
        if direct {
            let slide_spans = slider_sounds::slides_with_object(
                tl,
                &written_objects,
                &written_points,
                general_set,
            );
            for &(_, _, _, playing) in &slide_spans {
                if playing.index == 0 {
                    continue;
                }
                let Some(slot) = playing.sound.stem(playing.set, 1) else {
                    continue;
                };
                let mixes = schema
                    .iter()
                    .find(|c| c.index == Some(playing.index))
                    .and_then(|c| c.slots.get(&slot));
                if let Some(mixes) = mixes {
                    if !mixes.is_empty()
                        && CustomIndex::needs_file(&slot, mixes)
                        && let Some(stem) = playing.stem()
                    {
                        needed.insert(stem, mixes.clone());
                    }
                } else {
                    record_default_slider(playing);
                }
            }
            for &tick in &tl.ticks {
                record_default_slider(slider_sounds::tick_at(
                    tick,
                    &written_objects,
                    &written_points,
                    general_set,
                ));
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
                            obj == object
                                && pl.sound == sound
                                && start < tail_time - TAIL_VERIFY_GUARD_MS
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
                        spans.iter().find_map(|&&(_, start, _, pl)| {
                            if body.sample_set != SampleSet::Auto && pl.set != body.sample_set {
                                return Some(format!(
                                    "at {start} ms resolved set {:?} instead of {:?}",
                                    pl.set, body.sample_set
                                ));
                            }
                            if pl.index == 0 {
                                return Some(format!("at {start} ms fell back to skin index 0"));
                            }
                            let expected = BTreeSet::from([sample.to_source_mix(pl.set, sound)]);
                            let Some(slot) = sound.stem(pl.set, 1) else {
                                return Some(format!("at {start} ms had invalid set {:?}", pl.set));
                            };
                            if !CustomIndex::needs_file(&slot, &expected) {
                                return pl.stem().and_then(|st| {
                                    (needed.contains_key(&st) || default_sliders.contains_key(&st))
                                        .then(|| {
                                            format!(
                                                "at {start} ms wrote {st} instead of skin default"
                                            )
                                        })
                                });
                            }
                            let ok = pl
                                .stem()
                                .and_then(|st| needed.get(&st))
                                .is_some_and(|got| got == &expected);
                            (!ok).then(|| {
                                format!(
                                    "at {start} ms played {:?} idx {} ({})",
                                    pl.set,
                                    pl.index,
                                    pl.stem().unwrap_or_default()
                                )
                            })
                        })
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
            WriteMode::HitsoundOnly => {
                hitsound_only(&new_doc, &p.plan.timeline, &hits, &tick_circles, file)
            }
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

    // D-202: the hitsound-only and base hitsound difficulty exports are copied onto
    // other difficulties (Hitsound Copier), so every index they use gets the default
    // hitnormal of its set, played here or not. A direct export writes only what plays.
    let coverage = if settings.write_mode == WriteMode::HitsoundOnly {
        Some(&used_indices)
    } else {
        (!base_indices.is_empty()).then_some(&base_indices)
    };
    if let Some(only) = coverage {
        for (stem, mixes) in crate::diff_plan::fill_default_hitnormals(
            &mut schema,
            default_hitnormal,
            &crate::diff_plan::default_fill_sets(default_hitnormal, true),
            Some(only),
        ) {
            needed.entry(stem).or_insert(mixes);
        }
    }
    out.schema = packing::prune_schema(unfilled, &used_indices);

    // Render the sample files.
    let mut render_slot = |stem: &str,
                           mixes: &BTreeSet<SourceMix>,
                           samples: &mut Vec<SampleFile>,
                           problems: &mut Vec<Notice>| {
        let silent = mixes.iter().all(|m| m.source == Source::Silent);
        if silent {
            samples.push(blank_sample(stem, "silence".into(), Vec::new(), vec![]));
            return;
        }
        let single = single_source(mixes, library);
        let format = if single.is_some() {
            settings.single_format
        } else {
            settings.mixed_format
        };
        let sustained = is_sustained_stem(stem);
        match library.render(mixes) {
            Ok(mut buf) => {
                let fixes = if settings.auto_fix {
                    auto_fix_with(&mut buf, sustained)
                } else {
                    Vec::new()
                };
                if settings.auto_fix && buf.peak() == 0.0 {
                    samples.push(blank_sample(
                        stem,
                        describe(mixes),
                        mixes.iter().cloned().collect(),
                        fixes,
                    ));
                    return;
                }
                match sample_file(stem, &buf, single, format, &fixes, sustained) {
                    Ok((name, bytes, issues, copied)) => samples.push(SampleFile {
                        name,
                        size: bytes.len(),
                        bytes,
                        content: if copied {
                            format!("{} (source file copied as is)", describe(mixes))
                        } else {
                            describe(mixes)
                        },
                        mixes: mixes.iter().cloned().collect(),
                        copied,
                        issues,
                        fixes,
                    }),
                    Err(e) => problems.push(Notice::FileFailed {
                        file: stem.to_owned(),
                        detail: e.to_string(),
                    }),
                }
            }
            Err(e) => problems.push(Notice::FileFailed {
                file: stem.to_owned(),
                detail: e.to_string(),
            }),
        }
    };
    for (stem, mixes) in &needed {
        render_slot(stem, mixes, &mut out.samples, &mut out.problems);
    }

    // Default slider samples at custom indices (D-142, D-143), unless already provided
    // by `needed` (custom tick or per-slider `SliderBody`) or protected/foreign.
    for (stem, mixes) in &default_sliders {
        let lower_stem = stem.to_ascii_lowercase();
        let protected = ["wav", "ogg", "mp3"]
            .iter()
            .any(|ext| protected_audio.contains(&format!("{lower_stem}.{ext}")));
        let wav_name = format!("{stem}.wav");
        if needed.contains_key(stem)
            || protected
            || parse_sample_name(&wav_name).is_some_and(|n| retained_indices.contains(&n.index))
        {
            continue;
        }
        if !take_over && foreign.iter().any(|f| f.name.stem == *stem) {
            continue;
        }
        render_slot(stem, mixes, &mut out.samples, &mut out.problems);
    }

    // Files that are not ours.
    let writing: BTreeSet<String> = out.samples.iter().map(|s| file_stem(&s.name)).collect();
    if take_over {
        // hitsounds-rs now owns the mapset's hit samples: any left behind would either
        // play instead of a skin sound we intend, or sit there unused.
        out.taken_over = foreign
            .iter()
            .filter(|f| !protected_audio.contains(&f.file.to_ascii_lowercase()))
            .filter(|f| f.name.is_hit() || writing.contains(&f.name.stem))
            .map(|f| f.file.clone())
            .collect();
        if !out.taken_over.is_empty() && !unchanged.is_empty() {
            out.warnings.push(Notice::TakeOverAffectsOthers);
        }
    } else {
        for f in foreign.iter().filter(|f| writing.contains(&f.name.stem)) {
            out.problems.push(Notice::ForeignSample {
                file: f.file.clone(),
            });
        }
        let hit_files = foreign.iter().filter(|f| f.name.is_hit()).count();
        if hit_files > 0 && settings.write_mode == WriteMode::Direct {
            out.warnings.push(Notice::ForeignHitsounds {
                count: hit_files,
                indices: reserved.iter().copied().collect(),
            });
        }
    }
    if settings.write_mode == WriteMode::Direct {
        // Where each sample is written: onto the file of its name (D-166).
        out.targets = out
            .samples
            .iter()
            .map(|s| {
                let existing = out.inputs.keys().map(String::as_str);
                let target = target_name(&s.name, existing, &ours, same);
                (s.name.clone(), target)
            })
            .collect();
        let written: BTreeSet<&str> = out.targets.values().map(String::as_str).collect();
        for file in out
            .inputs
            .keys()
            .filter(|f| ours.contains(f.as_str()) && !written.contains(f.as_str()))
        {
            // A sample of ours rewritten in another format must go: osu! looks for
            // .wav before .mp3 and .ogg, so an old WAV would shadow a new OGG (D-69).
            let replaced = writing.contains(&file_stem(file));
            if protected_audio.contains(&file.to_ascii_lowercase())
                || (!replaced
                    && parse_sample_name(file).is_some_and(|n| retained_indices.contains(&n.index)))
            {
                out.retained.push(file.clone());
            } else {
                out.stale.push(file.clone());
            }
        }
        let retained_ticks: BTreeSet<_> = out
            .samples
            .iter()
            .map(|s| s.name.as_str())
            .chain(out.retained.iter().map(String::as_str))
            .filter_map(|file| {
                parse_sample_name(file)
                    .filter(|name| name.kind == "slidertick")
                    .map(|name| name.index)
            })
            .collect();
        out.sliders
            .tick_indices
            .retain(|i| retained_ticks.contains(i));
    }

    let late: Vec<String> = out
        .samples
        .iter()
        .filter(|s| {
            s.issues
                .iter()
                .any(|i| matches!(i, SampleIssue::LatePeak { .. }))
        })
        .map(|s| s.name.clone())
        .collect();
    if !late.is_empty() {
        out.warnings.push(Notice::LatePeaks { files: late });
    }
    out.warnings.extend(silent_notes(project));
    out
}

/// One warning per instrument channel with notes its sound can't play: keys its kit
/// has no sample for, or no kit or SoundFont at all (design.md §12.6). They are left
/// out of the export, which goes ahead without them.
pub fn silent_notes(project: &Project) -> Vec<Notice> {
    project
        .channels
        .iter()
        .filter(|c| c.is_instrument() && !c.notes.is_empty())
        .filter_map(|channel| {
            let silent = match &channel.instrument {
                None => channel.notes.len(),
                Some(source) => channel
                    .notes
                    .iter()
                    .filter(|n| source.note_file(n).is_none())
                    .count(),
            };
            (silent > 0).then(|| Notice::SilentNotes {
                channel: channel.name.clone(),
                count: silent,
                kit: channel.instrument.is_some(),
            })
        })
        .collect()
}

/// The file in the mapset that a sample named `name` is written to (D-166): the mapset's
/// file that is the same file on disk, as `same` answers, so one file never gets both a
/// write and a delete. On a case-sensitive disk that is the file of exactly that name,
/// which is ours or new: a file that only differs in case is another file, the user's
/// (see [`hs_core::paths::owns`]), and the plan reports or takes it over but never writes
/// onto it. Where the disk ignores case the spellings are one file, so it is that file
/// under the spelling it has: the exact spelling, else one of ours, else any, and a file
/// that is not ours was already agreed to be taken over, or blocked the export.
pub(super) fn target_name<'a>(
    name: &str,
    existing: impl Iterator<Item = &'a str> + Clone,
    ours: &BTreeSet<String>,
    same: impl Fn(&str, &str) -> bool,
) -> String {
    // The exact spelling, then one of ours, then any: the same order as the comment. (A
    // disk that ignores case never holds two spellings, so the order only fixes the
    // meaning.)
    let mine = existing.clone().filter(|file| ours.contains(*file));
    existing
        .clone()
        .find(|file| *file == name)
        .or_else(|| same_file_name(mine, name, &same))
        .or_else(|| same_file_name(existing, name, &same))
        .unwrap_or(name)
        .to_owned()
}

/// Lower-cased file name without its extension.
pub(super) fn file_stem(name: &str) -> String {
    name.rsplit_once('.')
        .map_or(name, |(stem, _)| stem)
        .to_ascii_lowercase()
}
