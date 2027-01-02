//! Step one: works out every difficulty and sample file in memory, and verifies them.

use super::{
    ExportPlan,
    difficulty::{Rules, SampleNeeds, write_difficulty},
    hitsound_diff::{Template, base_document, base_file_name, base_template},
    manifest::{BaselinePoint, Manifest, VolumeHistory},
    samples::render_slot,
    write::audio_filename,
};
use crate::diff_plan::{DiffPlan, apply_body_anti_leakage, build_schema};
use crate::export_notice::Notice;
use crate::same_file::same_file;
use crate::sample_checks::SampleIssue;
use crate::sample_library::SampleLibrary;
use crate::sample_names::{SampleName, parse_sample_name};
use crate::slider_sounds;
use hs_core::packing;
use hs_core::paths::{claim_owned, name_key, owns, same_file_name};
use hs_core::project::WriteMode;
use hs_core::projection::DiffTimeline;
use hs_core::{DiffProfile, Project};
use osu_format::OsuDocument;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

/// A sample file in the mapset that hitsounds-rs did not write.
struct Foreign {
    file: String,
    name: SampleName,
}

pub(super) struct Prepared<'a> {
    /// `None` for the base hitsound difficulty (D-95).
    pub profile: Option<&'a DiffProfile>,
    pub file: String,
    pub label: String,
    pub original: String,
    pub doc: OsuDocument,
    pub plan: DiffPlan,
    /// Pre-export baseline `(time, uninherited, volume)` entries restored from disk and
    /// the prior manifest, used to record the next volume delta after Direct export (D-220).
    pub baseline_volumes: Vec<BaselinePoint>,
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

/// What the difficulties this export doesn't write still use. Their sample files stay.
#[derive(Default)]
struct InUse {
    indices: BTreeSet<u32>,
    /// Song files named like samples are never treated as ours, in any difficulty.
    audio: BTreeSet<PathBuf>,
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
        volumes: VolumeHistory::default(),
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
    let previous_volumes = if manifest.applies_to(mapset) {
        manifest.volumes.clone()
    } else {
        VolumeHistory::default()
    };
    out.sliders = previous_sliders.clone();
    out.volumes = previous_volumes.clone();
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
    if direct {
        out.volumes
            .diffs
            .retain(|file, _| out.inputs.contains_key(file));
    }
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
        .cloned()
        .collect();
    // The song files of every difficulty end up in here too, written or not.
    let mut in_use = still_in_use(mapset, &unchanged, direct && !take_over, &mut out);
    // Index numbers that already mean something in this mapset are never reused (D-38).
    let mut reserved = in_use.indices.clone();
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
        prepared.extend(read_difficulty(
            project,
            profile,
            direct,
            &previous_sliders,
            &previous_volumes,
            &mut in_use,
            &mut out,
        ));
    }
    match base {
        Some(Ok(template)) => prepared.extend(prepare_base(
            project,
            &template,
            owned_base.as_deref(),
            direct,
            &mut out,
        )),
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
    let protected_audio: BTreeSet<_> = in_use
        .audio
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

    let rules = Rules {
        project,
        direct,
        schema: &schema,
        unfilled: &unfilled,
        default_fill: default_fill.as_ref(),
        previous_sliders: &previous_sliders,
    };
    let mut needs = SampleNeeds::default();
    for p in &prepared {
        write_difficulty(p, &rules, &mut needs, &mut out);
    }
    let SampleNeeds {
        mut needed,
        default_sliders,
        used_indices,
        base_indices,
    } = needs;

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
    for (stem, mixes) in &needed {
        render_slot(stem, mixes, settings, library, &mut out);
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
            || parse_sample_name(&wav_name).is_some_and(|n| in_use.indices.contains(&n.index))
        {
            continue;
        }
        if !take_over && foreign.iter().any(|f| f.name.stem == *stem) {
            continue;
        }
        render_slot(stem, mixes, settings, library, &mut out);
    }

    let mapset_files = MapsetFiles {
        foreign: &foreign,
        ours: &ours,
        protected_audio: &protected_audio,
        in_use: &in_use.indices,
        reserved: &reserved,
        others: !unchanged.is_empty(),
        take_over,
    };
    settle_files(&mapset_files, settings.write_mode, &mut out);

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

/// Reads the difficulties this export leaves alone, for the sample files and songs they
/// use. `keep_samples` is off when the export takes the mapset's samples over.
fn still_in_use(
    mapset: &Path,
    unchanged: &[String],
    keep_samples: bool,
    out: &mut ExportPlan,
) -> InUse {
    let mut in_use = InUse::default();
    for file in unchanged {
        let parsed = std::fs::read_to_string(mapset.join(file))
            .ok()
            .and_then(|text| {
                let doc = OsuDocument::parse(&text);
                in_use.audio.extend(audio_filename(&doc));
                Some((doc.timing_points().ok()?, doc.hit_objects().ok()?))
            });
        if keep_samples {
            if let Some((points, objects)) = parsed {
                in_use
                    .indices
                    .extend(points.iter().map(|t| t.sample_index).filter(|&i| i != 0));
                in_use.indices.extend(
                    objects
                        .iter()
                        .map(|o| o.hit_sample.index)
                        .filter(|&i| i != 0),
                );
            } else {
                in_use.indices.extend(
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
    in_use
}

/// Reads one enabled difficulty and works out its hitsounds. `None`, with the problem
/// noted, if it can't be exported.
fn read_difficulty<'a>(
    project: &Project,
    profile: &'a DiffProfile,
    direct: bool,
    previous_sliders: &slider_sounds::History,
    previous_volumes: &VolumeHistory,
    in_use: &mut InUse,
    out: &mut ExportPlan,
) -> Option<Prepared<'a>> {
    let file = &profile.file;
    if !osu_file(&profile.file) || !out.inputs.contains_key(&profile.file) {
        out.problems.push(Notice::NotADifficulty {
            file: profile.file.clone(),
        });
        return None;
    }
    let original =
        match std::fs::read(project.mapset_dir.join(&profile.file)).map(String::from_utf8) {
            Ok(Ok(text)) => text,
            Ok(Err(_)) => {
                out.problems.push(Notice::NotUtf8 {
                    file: profile.file.clone(),
                });
                return None;
            }
            Err(e) => {
                out.problems.push(Notice::FileFailed {
                    file: profile.file.clone(),
                    detail: e.to_string(),
                });
                return None;
            }
        };
    let doc = OsuDocument::parse(&original);
    if doc.format_version().is_none() {
        out.problems
            .push(Notice::NoFormatHeader { file: file.clone() });
        return None;
    }
    if !matches!(doc.value("General", "Mode"), None | Some("0") | Some("2")) {
        out.problems.push(Notice::UnsupportedMode {
            file: profile.file.clone(),
        });
        return None;
    }
    let raw_points = match doc.timing_points() {
        Ok(p) => p,
        Err(e) => {
            out.problems.push(Notice::FileFailed {
                file: profile.file.clone(),
                detail: e.to_string(),
            });
            return None;
        }
    };
    let raw_objects = match doc.hit_objects() {
        Ok(o) => o,
        Err(e) => {
            out.problems.push(Notice::FileFailed {
                file: profile.file.clone(),
                detail: e.to_string(),
            });
            return None;
        }
    };
    match DiffTimeline::from_parts(&doc, &raw_points, &raw_objects) {
        Ok(mut timeline) => {
            // D-220: restore the mapper's pre-export greenline volumes so re-exports
            // never bake our own previous export greenlines into `point_volumes`.
            let baseline_volumes =
                if previous_volumes.has_diff(file) || previous_sliders.tick_indices.is_empty() {
                    previous_volumes.restore_baseline(file, &raw_points)
                } else {
                    let mut restored = raw_points.clone();
                    previous_sliders.restore(file, &mut [], &mut restored);
                    previous_volumes.restore_baseline(file, &restored)
                };
            timeline.point_volumes = baseline_volumes.iter().map(|&(t, _, v)| (t, v)).collect();
            in_use.audio.extend(audio_filename(&doc));
            let plan = DiffPlan::for_diff(project, profile, timeline);
            if direct
                && doc.format_version().is_some_and(|version| version < 14)
                && !plan.bodies.is_empty()
            {
                out.problems
                    .push(Notice::SliderBodiesNeedV14 { file: file.clone() });
            }
            Some(Prepared {
                profile: Some(profile),
                file: profile.file.clone(),
                label: profile.label.clone(),
                original,
                doc,
                plan,
                baseline_volumes,
            })
        }
        Err(e) => {
            out.problems.push(Notice::FileFailed {
                file: profile.file.clone(),
                detail: e.to_string(),
            });
            None
        }
    }
}

/// The base hitsound difficulty (D-95), built on the difficulty `template` was read from.
fn prepare_base<'a>(
    project: &Project,
    template: &Template,
    owned_base: Option<&str>,
    direct: bool,
    out: &mut ExportPlan,
) -> Option<Prepared<'a>> {
    let mut plan = DiffPlan::for_base(project, Some(&template.timeline));
    // Combos are written anew (D-214, D-217), and the read-back check compares combo
    // numbers too.
    let combo_length = project.export.combo_length();
    for (i, edge) in plan.timeline.edges.iter_mut().enumerate() {
        edge.combo_number = (i % combo_length) as u32 + 1;
    }
    let file = base_file_name(&template.file);
    // Ours, if it is the file this export writes, under its own spelling of the name.
    // osu! reads names by `name_key`, so that is the test, as it is for samples.
    let key = name_key(&file);
    let ours = owned_base.filter(|o| name_key(o) == key).map(str::to_owned);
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
        return None;
    }
    if direct && let Some(other) = other {
        out.problems.push(Notice::BaseFileForeign { file: other });
        return None;
    }
    let file = ours.clone().filter(|_| direct).unwrap_or(file);
    let original = if direct && ours.is_some() {
        std::fs::read_to_string(project.mapset_dir.join(&file)).unwrap_or_default()
    } else {
        String::new()
    };
    Some(Prepared {
        profile: None,
        file,
        label: "Base hitsound difficulty".into(),
        original,
        doc: base_document(&template.doc, &plan.timeline, combo_length),
        plan,
        baseline_volumes: Vec::new(),
    })
}

/// The files already in the mapset, for [`settle_files`].
struct MapsetFiles<'a> {
    /// Samples hitsounds-rs did not write.
    foreign: &'a [Foreign],
    /// Files it did.
    ours: &'a BTreeSet<String>,
    protected_audio: &'a BTreeSet<String>,
    /// Indices the difficulties outside this export still use.
    in_use: &'a BTreeSet<u32>,
    /// Indices this export kept away from.
    reserved: &'a BTreeSet<u32>,
    /// Whether the mapset has difficulties outside this export.
    others: bool,
    take_over: bool,
}

/// Decides what happens to the files already in the mapset: which are replaced, taken
/// over, kept or removed.
fn settle_files(files: &MapsetFiles<'_>, mode: WriteMode, out: &mut ExportPlan) {
    let MapsetFiles {
        foreign,
        ours,
        protected_audio,
        in_use,
        reserved,
        others,
        take_over,
    } = *files;
    let mapset = out.mapset_dir.clone();
    let same = |a: &str, b: &str| same_file(&mapset, a, b);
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
        if !out.taken_over.is_empty() && others {
            out.warnings.push(Notice::TakeOverAffectsOthers);
        }
    } else {
        for f in foreign.iter().filter(|f| writing.contains(&f.name.stem)) {
            out.problems.push(Notice::ForeignSample {
                file: f.file.clone(),
            });
        }
        let hit_files = foreign.iter().filter(|f| f.name.is_hit()).count();
        if hit_files > 0 && mode == WriteMode::Direct {
            out.warnings.push(Notice::ForeignHitsounds {
                count: hit_files,
                indices: reserved.iter().copied().collect(),
            });
        }
    }
    if mode == WriteMode::Direct {
        // Where each sample is written: onto the file of its name (D-166).
        out.targets = out
            .samples
            .iter()
            .map(|s| {
                let existing = out.inputs.keys().map(String::as_str);
                let target = target_name(&s.name, existing, ours, same);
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
                || (!replaced && parse_sample_name(file).is_some_and(|n| in_use.contains(&n.index)))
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
}

/// One warning per instrument channel with notes its sound can't play: keys its kit
/// has no sample for, or no kit or SoundFont at all (keysounds.md §12.6). They are left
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
