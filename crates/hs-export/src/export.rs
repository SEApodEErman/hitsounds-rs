//! The export: plan everything in memory, verify it, then write.
//!
//! [`plan`] never touches the mapset. It returns the new text of every difficulty, the
//! bytes of every sample file, and a list of problems; the UI shows that as a preview.
//! [`execute`] writes a plan that has no problems, after backing up what it replaces
//! (D-19). See docs/architecture.md, "Export pipeline".

use crate::apply::apply_hits_with_default;
use crate::checks::{SampleFix, SampleIssue, auto_fix_with, check_sample_with, is_sustained_stem};
use crate::disk::same_file;
use crate::encode::{SourceKind, encode, extension};
use crate::library::{SampleLibrary, describe};
use crate::names::{SampleName, parse_sample_name};
use crate::plan::{DiffPlan, apply_body_anti_leakage, build_schema};
use crate::simulate::edge_sounds;
use crate::slider::{self, SliderPlaying};
use crate::wav::blank_wav;
pub use crate::write::write_atomic;
use crate::write::{Change, commit, snapshot};
use hs_core::import::general_sample_set;
use hs_core::packing::{self, CustomIndex, SliderSound, Source, SourceMix};
use hs_core::paths::{claim_owned, is_plain_name, name_key, owns, same_file_name};
use hs_core::project::{SampleFormat, WriteMode};
use hs_core::projection::{DiffTimeline, EdgeKind, HitKind, Target, Warning};
use hs_core::resolve::Playing;
use hs_core::{DiffProfile, Project, SliderSample};
use osu_format::sample::sample_file_stem;
use osu_format::{Hitsound, OsuDocument, SampleSet};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

use crate::notice::Notice;

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("i/o: {0}")]
    Io(#[from] std::io::Error),
    #[error("the export has problems that must be fixed first: {0}")]
    Blocked(String),
    #[error("{0} changed on disk since the export was previewed. Build a new preview.")]
    Changed(String),
    #[error(
        "export failed ({error}). Some files could not be restored ({files}). Backups are at {backup}."
    )]
    Rollback {
        error: String,
        files: String,
        backup: String,
    },
}

/// The sample files hitsounds-rs wrote into the mapset last time. Only these are ever
/// overwritten or cleaned up without asking (findings 7, "no unused files").
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    #[serde(default)]
    pub files: Vec<String>,
    /// Ownership belongs to this mapset, even if the project is later pointed elsewhere.
    #[serde(default)]
    pub mapset_dir: Option<PathBuf>,
    #[serde(default)]
    pub(crate) sliders: slider::History,
    /// The base hitsound difficulty written into the mapset last time (D-95).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hitsound_diff: Option<String>,
}

impl Manifest {
    pub fn path(project_dir: &Path) -> PathBuf {
        project_dir.join("exports").join("manifest.json")
    }

    pub fn load(project_dir: &Path) -> Self {
        Self::load_checked(project_dir).unwrap_or_default()
    }

    /// Loads the manifest, returning `Err` if a manifest file exists on disk but could
    /// not be read or parsed (as opposed to no manifest existing yet).
    pub(crate) fn load_checked(project_dir: &Path) -> Result<Self, Notice> {
        let path = Self::path(project_dir);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => {
                return Err(Notice::ManifestReadFailed {
                    path: path.display().to_string(),
                    detail: e.to_string(),
                });
            }
        };
        serde_json::from_str(&text).map_err(|e| Notice::ManifestInvalid {
            path: path.display().to_string(),
            detail: e.to_string(),
        })
    }

    /// The files in `names` (the mapset's file names) that this manifest wrote, as they
    /// are spelled in the mapset, by [`hs_core::paths::claim_owned`] (D-166). A file is
    /// ours under exactly the name recorded, or under a spelling the disk says is the same
    /// file. On a case-sensitive disk one that differs only in case is the user's, and is
    /// reported or asked about rather than deleted or overwritten. Where the disk ignores
    /// case (Windows, default macOS, NTFS on Linux) the spellings are one file, so a
    /// manifest written before names were recorded as written (lower-cased) still finds
    /// its files.
    pub(crate) fn owned<'a>(
        &self,
        mapset: &Path,
        names: impl IntoIterator<Item = &'a str>,
    ) -> BTreeSet<String> {
        if !self.applies_to(mapset) {
            return BTreeSet::new();
        }
        let entries = self
            .files
            .iter()
            .map(String::as_str)
            .filter(|f| is_plain_name(f) && parse_sample_name(f).is_some());
        claim_owned(entries, names, |a, b| same_file(mapset, a, b))
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    pub(crate) fn applies_to(&self, mapset: &Path) -> bool {
        self.mapset_dir
            .as_deref()
            .is_some_and(|p| same_mapset_path(p, mapset))
    }

    /// The base hitsound difficulty hitsounds-rs wrote into `mapset`, if any (D-95).
    fn hitsound_diff(&self, mapset: &Path) -> Option<&str> {
        self.hitsound_diff
            .as_deref()
            .filter(|_| self.applies_to(mapset))
    }
}

/// Whether two mapset folders are one, as this computer keys paths (D-165): on Windows
/// ignoring case, slash style and the verbatim prefix; elsewhere by the text, where `\`
/// is a character of a name, not a separator.
fn same_mapset_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        let resolved = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        let key = hs_core::paths::host_key(&resolved);
        let separator = if cfg!(windows) { '\\' } else { '/' };
        // A root (`/`) stays itself rather than becoming "".
        match key.trim_end_matches(separator) {
            "" => key,
            trimmed => trimmed.to_owned(),
        }
    };
    norm(a) == norm(b)
}

/// The `[Metadata] Version` of the base hitsound difficulty (D-95).
pub const BASE_VERSION: &str = "Hitsounds (base layer)";

/// Whether `file` is named as a base hitsound difficulty (D-95). Such a file is output,
/// never a difficulty to hitsound.
pub fn is_base_file(file: &str) -> bool {
    file.to_ascii_lowercase()
        .ends_with(&format!("[{}].osu", BASE_VERSION.to_ascii_lowercase()))
}

/// The base hitsound difficulty's file name, after the template's
/// `Artist - Title (Creator) [Version].osu`.
fn base_file_name(template: &str) -> String {
    let stem = template.rsplit_once('.').map_or(template, |(stem, _)| stem);
    match stem.rfind('[').filter(|_| stem.ends_with(']')) {
        Some(open) => format!("{}[{BASE_VERSION}].osu", &stem[..open]),
        None => format!("{stem} [{BASE_VERSION}].osu"),
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct DiffStats {
    pub edges: usize,
    pub matched: usize,
    pub fallback: usize,
    pub muted: usize,
    /// Edges with no event and no fallback: reset to a plain default hit (D-36).
    pub empty: usize,
    /// Events with no object to play on in this difficulty.
    pub orphaned: usize,
    pub ticks: usize,
    pub slider_bodies: usize,
    pub objects_changed: usize,
    pub greenlines_before: usize,
    pub greenlines_after: usize,
    /// Greenlines removed because they changed nothing (D-80), counted in `greenlines_after`.
    pub greenlines_removed: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct DiffExport {
    /// The difficulty's file name in the mapset. For the base hitsound difficulty, the
    /// name it is written under in the mapset.
    pub file: String,
    /// This is the base hitsound difficulty (D-95), not one of the mapset's.
    pub base: bool,
    /// The file name written: the same in direct mode, a new one in hitsound-only mode.
    pub out_file: String,
    pub label: String,
    #[serde(skip)]
    pub original: String,
    #[serde(skip)]
    pub updated: String,
    pub changed: bool,
    pub stats: DiffStats,
    pub warnings: Vec<Warning>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SampleFile {
    pub name: String,
    #[serde(skip)]
    pub bytes: Vec<u8>,
    pub size: usize,
    /// What the file is a mix of, in English, for logs and tests.
    pub content: String,
    /// The sources mixed into it, for the preview to describe in the user's language
    /// (D-153). Empty for a silent file.
    #[serde(skip)]
    pub mixes: Vec<SourceMix>,
    /// The single source file was copied as is rather than re-encoded.
    #[serde(skip)]
    pub copied: bool,
    pub issues: Vec<SampleIssue>,
    pub fixes: Vec<SampleFix>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ExportPlan {
    pub mode: WriteMode,
    pub mapset_dir: PathBuf,
    pub diffs: Vec<DiffExport>,
    pub samples: Vec<SampleFile>,
    /// Files from the last export that nothing uses any more; deleted on export.
    pub stale: Vec<String>,
    /// Sample files hitsounds-rs did not write that this export replaces. They are
    /// moved to the backup folder first. Only with `take_over_samples`.
    pub taken_over: Vec<String>,
    pub schema: Vec<CustomIndex>,
    /// Anything listed here blocks the export.
    pub problems: Vec<Notice>,
    pub warnings: Vec<Notice>,
    #[serde(skip)]
    inputs: BTreeMap<String, crate::write::FileStamp>,
    #[serde(skip)]
    retained: Vec<String>,
    /// The file each sample is written to, by the sample's name (direct export only).
    /// It is the mapset's own spelling of the name when the mapset has the file.
    #[serde(skip)]
    targets: BTreeMap<String, String>,
    #[serde(skip)]
    sliders: slider::History,
}

impl ExportPlan {
    /// The file in the mapset that the sample called `name` is written to.
    fn target_of<'a>(&'a self, name: &'a str) -> &'a str {
        self.targets.get(name).map_or(name, String::as_str)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ExportReport {
    /// Where the files went: the mapset, or the hitsound-only folder.
    pub out_dir: PathBuf,
    pub backup_dir: Option<PathBuf>,
    pub diffs_written: usize,
    pub samples_written: usize,
    pub files_removed: usize,
}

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
        sliders: slider::History::default(),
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
        slider::History::default()
    };
    out.sliders = previous_sliders.clone();
    out.inputs = match crate::write::snapshot(mapset, |file| {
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
    let default_fill = crate::plan::default_fill_source(default_hitnormal);
    crate::plan::fill_default_hitnormals(
        &mut schema,
        default_hitnormal,
        &crate::plan::default_fill_sets(default_hitnormal, false),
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
        let body_fields: Vec<_> = objects.iter().map(slider::BodyFields::read).collect();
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
            let mid_edits = slider::apply(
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
        for (tick, hit, index) in slider::assigned_ticks(tl, &p.plan.resolved, &indices) {
            let expected = SliderPlaying {
                set: hit.normal_set,
                sound: SliderSound::Tick,
                index,
                volume: hit.volume,
            };
            let stem = if direct {
                let played = slider::tick_at(tick, &written_objects, &written_points, general_set);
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
            let slide_spans =
                slider::slides_with_object(tl, &written_objects, &written_points, general_set);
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
                record_default_slider(slider::tick_at(
                    tick,
                    &written_objects,
                    &written_points,
                    general_set,
                ));
            }
            // D-144: verify every custom SliderBody span resolved to its intended sample.
            // A tail greenline within `apply_hits`'s 2 ms fuzziness activates up to
            // `HITSOUND_LOOKAHEAD_MS + 2` ms before `tail_time`, matching `slider::apply`'s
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
        for (stem, mixes) in crate::plan::fill_default_hitnormals(
            &mut schema,
            default_hitnormal,
            &crate::plan::default_fill_sets(default_hitnormal, true),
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
fn target_name<'a>(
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
fn file_stem(name: &str) -> String {
    name.rsplit_once('.')
        .map_or(name, |(stem, _)| stem)
        .to_ascii_lowercase()
}

/// The 44-byte silent file, which the ranking criteria require as WAV in every format.
fn blank_sample(
    stem: &str,
    content: String,
    mixes: Vec<SourceMix>,
    fixes: Vec<SampleFix>,
) -> SampleFile {
    let bytes = blank_wav();
    SampleFile {
        name: format!("{stem}.wav"),
        size: bytes.len(),
        bytes,
        content,
        mixes,
        copied: false,
        issues: vec![],
        fixes,
    }
}

/// The one audible source of a slot, if it has exactly one: Mapping Tools exports such
/// a sample with the single-sample format, and copies it unchanged only at full gain
/// (`SampleGeneratingArgs.CanCopyPaste`).
struct Single {
    path: PathBuf,
    bytes: Vec<u8>,
    kind: SourceKind,
    /// Whether the source file is what plays, unchanged: full gain and no shaping
    /// (D-203). Only then may it be copied as it is.
    full_gain: bool,
    /// A kit key or SoundFont render (D-99, D-100), which *Same as source* writes as
    /// 16-bit PCM WAV unless it already is one (OQ-12).
    keysound: bool,
}

/// Whether a project-relative sample path is a kit copy or a render (D-106). The path
/// is read with both separators, as a project saved on Windows stores `samples\kits\…`
/// (D-165).
fn is_keysound(path: &Path) -> bool {
    let parts = hs_core::paths::stored_parts(path);
    parts.first().is_some_and(|p| p == "samples")
        && parts.get(1).is_some_and(|p| p == "kits" || p == "rendered")
}

fn single_source(mixes: &BTreeSet<SourceMix>, library: &SampleLibrary) -> Option<Single> {
    let mut audible = mixes.iter().filter(|m| m.source != Source::Silent);
    let mix = audible.next()?;
    if audible.next().is_some() {
        return None;
    }
    let keysound = matches!(&mix.source, Source::File { path, .. } if is_keysound(path));
    // D-203: a shaped sample is still one source, so it takes the single-sample
    // format, but it is rendered, never copied unchanged.
    let (path, shaped) = match &mix.source {
        Source::File { path, fx } => (library.resolve_path(path), fx.is_some()),
        Source::Skin { set, sound } => (library.skin_file(*set, *sound).ok()?, false),
        Source::SkinSlider { .. } | Source::Silent => return None,
    };
    // D-127: an untrusted network file is left to `library.load`, which reports it.
    if !library.allows(&path) {
        return None;
    }
    let bytes = std::fs::read(&path).ok()?;
    let kind = SourceKind::of(&path, &bytes);
    Some(Single {
        path,
        bytes,
        kind,
        full_gain: mix.gain_pct == 100 && !shaped,
        keysound,
    })
}

/// Picks the bytes and name of one sample file (D-69): the source copied unchanged
/// when it already is what `format` asks for and no auto-fix touched it, otherwise
/// `buf` encoded. An encoded OGG is decoded again so the ranking checks judge the
/// audio osu! will play, and a file that came back shifted or cut is refused.
fn sample_file(
    stem: &str,
    buf: &hs_audio::AudioBuffer,
    single: Option<Single>,
    format: SampleFormat,
    fixes: &[SampleFix],
    sustained: bool,
) -> Result<(String, Vec<u8>, Vec<SampleIssue>, bool), String> {
    let mut format = format;
    if let Some(Single {
        path,
        bytes,
        kind,
        full_gain,
        keysound,
    }) = single
    {
        if keysound && format == SampleFormat::Source && kind != SourceKind::Wav16 {
            format = SampleFormat::Wav16;
        }
        if full_gain && fixes.is_empty() && kind.copies_as(format) {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("wav")
                .to_ascii_lowercase();
            let issues = if buf.frames() == 0 && bytes.len() == 44 {
                Vec::new()
            } else {
                let mut issues = check_sample_with(buf, false, sustained);
                too_small(&bytes, &mut issues);
                issues
            };
            return Ok((format!("{stem}.{ext}"), bytes, issues, true));
        }
        if format == SampleFormat::Source {
            format = kind.source_format();
        }
    }
    let bytes = encode(buf, format)?;
    let ext = extension(format);
    let mut issues = if format == SampleFormat::Ogg {
        let decoded = hs_audio::decode_bytes(bytes.clone(), "ogg")
            .map_err(|e| format!("the encoded OGG does not decode: {e}"))?;
        let shift = onset_shift_ms(buf, &decoded);
        // Frame count must stay exact (within 1 frame); allow modest lossy MDCT onset
        // threshold jitter on soft attacks while still catching framing/delay bugs.
        if decoded.frames().abs_diff(buf.frames()) > 1 || (!sustained && shift > 5.0) {
            return Err(format!(
                "the encoded OGG plays {} frames (expected {}) with its onset moved {shift:.1} ms",
                decoded.frames(),
                buf.frames()
            ));
        }
        check_sample_with(&decoded, false, sustained)
    } else {
        check_sample_with(buf, false, sustained)
    };
    too_small(&bytes, &mut issues);
    Ok((format!("{stem}.{ext}"), bytes, issues, false))
}

/// How far the first audible frame moved between two renderings of one sample.
fn onset_shift_ms(a: &hs_audio::AudioBuffer, b: &hs_audio::AudioBuffer) -> f64 {
    let onset = |x: &hs_audio::AudioBuffer| x.first_frame_above(x.peak() * 0.1).unwrap_or(0);
    onset(a).abs_diff(onset(b)) as f64 * 1000.0 / f64::from(a.sample_rate.max(1))
}

/// osu! loads a sample file under 1024 bytes as silence (findings §2).
fn too_small(bytes: &[u8], issues: &mut Vec<SampleIssue>) {
    if bytes.len() < crate::checks::MIN_AUDIBLE_BYTES {
        issues.push(SampleIssue::TooSmall { bytes: bytes.len() });
    }
}

/// A copy of the difficulty holding nothing but its timing and one circle per hit,
/// for mappers who copy hitsounds by hand (D-19).
fn hitsound_only(
    written: &OsuDocument,
    timeline: &DiffTimeline,
    hits: &[crate::WrittenHit],
    ticks: &[(hs_core::Ms, SliderPlaying)],
    file: &str,
) -> (String, String) {
    let mut doc = written.clone();
    let mut circles: Vec<_> = hits
        .iter()
        .map(|h| {
            let flags = u8::from(h.whistle) * 2 + u8::from(h.finish) * 4 + u8::from(h.clap) * 8;
            (
                timeline.edges[h.edge].time,
                flags,
                h.normal_set.index(),
                h.addition_set.index(),
                0,
                0,
            )
        })
        .chain(
            ticks
                .iter()
                .map(|(time, tick)| (*time, 0, tick.set.index(), 0, tick.index, tick.volume)),
        )
        .collect();
    circles.sort_by_key(|circle| circle.0);
    let lines = circles
        .iter()
        .enumerate()
        .map(|(i, &(time, flags, set, addition, index, volume))| {
            let kind = if i == 0 { 5 } else { 1 };
            format!("256,192,{time},{kind},{flags},{set}:{addition}:{index}:{volume}:")
        })
        .collect();
    if let Some(section) = doc.section_mut("HitObjects") {
        section.replace_lines(lines);
    }
    if let Some(section) = doc.section_mut("Events") {
        section.replace_lines(vec![String::new()]);
    }
    rename(&mut doc, |version| format!("{version} (hitsounds)"));
    let out_file = match file.rsplit_once('.') {
        Some((stem, ext)) if stem.ends_with(']') => {
            format!("{} (hitsounds)].{ext}", &stem[..stem.len() - 1])
        }
        Some((stem, ext)) => format!("{stem} (hitsounds).{ext}"),
        None => format!("{file} (hitsounds)"),
    };
    (out_file, doc.serialize())
}

/// Sets `[Metadata] Version` from the old one and clears `BeatmapID`, so osu! treats
/// the file as a new difficulty of the set.
fn rename(doc: &mut OsuDocument, version: impl Fn(&str) -> String) {
    if let Some(section) = doc.section_mut("Metadata") {
        for line in &mut section.lines {
            if let Some((key, value)) = line.split_once(':') {
                match key.trim() {
                    "Version" => *line = format!("Version:{}", version(value.trim())),
                    "BeatmapID" => *line = "BeatmapID:0".into(),
                    _ => {}
                }
            }
        }
    }
}

/// The difficulty the base hitsound difficulty is made from (D-95).
struct Template {
    file: String,
    doc: OsuDocument,
    timeline: DiffTimeline,
}

/// The difficulty the base hitsound difficulty copies its settings and timing from
/// (D-95). Honors `preferred` (`project.audio.reference_diff`) when readable; otherwise
/// prefers the majority `AudioFilename` across readable standard/catch difficulties,
/// breaking ties by file name. An earlier base hitsound difficulty is never one.
fn base_template(
    mapset: &Path,
    inputs: &BTreeMap<String, crate::write::FileStamp>,
    generated: Option<&str>,
    preferred: Option<&str>,
) -> Result<Template, Notice> {
    let readable: Vec<Template> = inputs
        .keys()
        .filter(|f| osu_file(f) && !is_base_file(f))
        .filter(|f| generated.is_none_or(|g| name_key(g) != name_key(f)))
        .filter_map(|file| {
            let text = std::fs::read_to_string(mapset.join(file)).ok()?;
            let doc = OsuDocument::parse(&text);
            doc.format_version()?;
            if !matches!(doc.value("General", "Mode"), None | Some("0") | Some("2")) {
                return None;
            }
            let timeline = DiffTimeline::from_document(&doc).ok()?;
            Some(Template {
                file: file.clone(),
                doc,
                timeline,
            })
        })
        .collect();
    if readable.is_empty() {
        return Err(Notice::NoBaseTemplate);
    }
    if let Some(pref) = preferred
        && let Some(pos) = readable
            .iter()
            .position(|t| name_key(&t.file) == name_key(pref))
    {
        return Ok(readable.into_iter().nth(pos).unwrap());
    }
    // Group by case-insensitive AudioFilename so a lone rate-changed practice diff
    // doesn't hijack the base hitsound difficulty when it happens to sort first.
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for t in &readable {
        let key = t
            .doc
            .value("General", "AudioFilename")
            .unwrap_or("")
            .trim_matches('"')
            .to_ascii_lowercase();
        *counts.entry(key).or_default() += 1;
    }
    let best_idx = (0..readable.len())
        .max_by(|&a, &b| {
            let key_of = |i: usize| {
                readable[i]
                    .doc
                    .value("General", "AudioFilename")
                    .unwrap_or("")
                    .trim_matches('"')
                    .to_ascii_lowercase()
            };
            counts[&key_of(a)]
                .cmp(&counts[&key_of(b)])
                .then_with(|| b.cmp(&a))
        })
        .unwrap_or(0);
    Ok(readable.into_iter().nth(best_idx).unwrap())
}

/// The base layer as a difficulty of its own (D-95): the template's settings and timing,
/// no storyboard or breaks, and one circle per base-layer moment, as in a hitsound
/// difficulty made by hand. Its hitsounds are then applied like any difficulty's.
fn base_document(template: &OsuDocument, timeline: &DiffTimeline) -> OsuDocument {
    let mut doc = template.clone();
    let circles = timeline
        .edges
        .iter()
        .enumerate()
        .map(|(i, edge)| {
            let kind = if i == 0 { 5 } else { 1 };
            format!("256,192,{},{kind},0,0:0:0:0:", edge.time)
        })
        .collect();
    if let Some(section) = doc.section_mut("HitObjects") {
        section.replace_lines(circles);
    }
    if let Some(section) = doc.section_mut("Events") {
        // Keep the blank line that separates it from the next section.
        section.replace_lines(vec![String::new()]);
    }
    rename(&mut doc, |_| BASE_VERSION.into());
    doc
}

pub(crate) fn unix_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default()
}

/// Writes a plan. The caller stores `plan.schema` in the project afterwards.
pub fn execute(plan: &ExportPlan, project_dir: &Path) -> Result<ExportReport, ExportError> {
    if !plan.problems.is_empty() {
        let problems: Vec<String> = plan.problems.iter().map(Notice::to_string).collect();
        return Err(ExportError::Blocked(problems.join("; ")));
    }
    if project_dir
        .canonicalize()?
        .starts_with(plan.mapset_dir.canonicalize()?)
    {
        return Err(ExportError::Blocked(
            "the project folder must be outside the mapset".into(),
        ));
    }
    check_inputs(plan)?;
    match plan.mode {
        WriteMode::Direct => execute_direct(plan, project_dir),
        WriteMode::HitsoundOnly => execute_hitsound_only(plan, project_dir),
    }
}

fn check_inputs(plan: &ExportPlan) -> Result<(), ExportError> {
    let mapset = &plan.mapset_dir;
    let now = snapshot(mapset, |file| {
        osu_file(file) || parse_sample_name(file).is_some()
    })?;
    if now != plan.inputs {
        let changed = now
            .keys()
            .chain(plan.inputs.keys())
            .find(|file| now.get(*file) != plan.inputs.get(*file));
        return Err(ExportError::Changed(
            changed.cloned().unwrap_or_else(|| "the mapset".into()),
        ));
    }
    for d in plan.diffs.iter().filter(|d| !d.base) {
        let now = std::fs::read(mapset.join(&d.file))?;
        if now != d.original.as_bytes() {
            return Err(ExportError::Changed(d.file.clone()));
        }
    }
    Ok(())
}

fn execute_direct(plan: &ExportPlan, project_dir: &Path) -> Result<ExportReport, ExportError> {
    let mapset = &plan.mapset_dir;
    let changed: Vec<&DiffExport> = plan.diffs.iter().filter(|d| d.changed).collect();
    let mut changes = Vec::new();
    // D-166: a sample is written onto the file the plan chose for it, the mapset's file
    // that is the same file on disk. Where the disk ignores case that is the one file of
    // the name in any spelling, so a file taken over or stale under that spelling is
    // replaced, not also deleted. On a case-sensitive disk it is the exact name, and a
    // variant is its own file, kept or removed on its own account.
    let targets: Vec<&str> = plan
        .samples
        .iter()
        .map(|sample| plan.target_of(&sample.name))
        .collect();
    let replacing: BTreeSet<&str> = targets.iter().copied().collect();
    let mut removed = 0;
    for file in plan.taken_over.iter().chain(&plan.stale) {
        if !replacing.contains(file.as_str()) {
            changes.push(Change::prepare(mapset.join(file), None)?);
            removed += 1;
        }
    }
    for (sample, name) in plan.samples.iter().zip(&targets) {
        changes.push(Change::prepare(mapset.join(name), Some(&sample.bytes))?);
    }
    for d in &changed {
        changes.push(Change::prepare(
            mapset.join(&d.file),
            Some(d.updated.as_bytes()),
        )?);
    }

    // All replacements are staged before the first write. Check again after staging
    // so changes while preparing backups never enter the write transaction.
    let mut backup_dir = None;
    if changes.iter().any(Change::replaces_file) {
        let root = project_dir.join("backups");
        std::fs::create_dir_all(&root)?;
        let backup = tempfile::Builder::new()
            .prefix(&format!("{}-", unix_ms()))
            .tempdir_in(root)?;
        for change in &changes {
            change.backup(backup.path())?;
        }
        backup_dir = Some(backup.keep());
    }
    let manifest = Manifest {
        // The names as written, so that a file of ours is found again by its own spelling
        // even where the mapset holds another that differs only in case (D-166).
        files: targets
            .iter()
            .map(|target| (*target).to_owned())
            .chain(plan.retained.iter().cloned())
            .collect(),
        mapset_dir: Some(mapset.clone()),
        sliders: plan.sliders.clone(),
        hitsound_diff: plan.diffs.iter().find(|d| d.base).map(|d| d.file.clone()),
    };
    let manifest_bytes = serde_json::to_vec_pretty(&manifest).map_err(std::io::Error::other)?;
    let path = Manifest::path(project_dir);
    std::fs::create_dir_all(path.parent().expect("manifest has a parent folder"))?;
    changes.push(Change::prepare(path, Some(&manifest_bytes))?);
    check_inputs(plan)?;
    commit(&mut changes, backup_dir.as_deref())?;

    Ok(ExportReport {
        out_dir: mapset.clone(),
        backup_dir,
        diffs_written: changed.len(),
        samples_written: plan.samples.len(),
        files_removed: removed,
    })
}

fn execute_hitsound_only(
    plan: &ExportPlan,
    project_dir: &Path,
) -> Result<ExportReport, ExportError> {
    let root = project_dir.join("exports").join("hitsound-only");
    std::fs::create_dir_all(&root)?;
    let staged = tempfile::Builder::new()
        .prefix(".export-")
        .tempdir_in(&root)?;
    for s in &plan.samples {
        write_atomic(&staged.path().join(&s.name), &s.bytes)?;
    }
    // Every spelling of the audio file the difficulties use. Two spellings that differ
    // only in case may be two files on a case-sensitive disk, so they are told apart by
    // the file on disk below, not by their text (D-166).
    let mut audio: BTreeSet<PathBuf> = BTreeSet::new();
    for d in &plan.diffs {
        write_atomic(&staged.path().join(&d.out_file), d.updated.as_bytes())?;
        if let Some(relative) = audio_filename(&OsuDocument::parse(&d.updated)) {
            audio.insert(relative);
        }
    }
    let mapset = plan.mapset_dir.canonicalize()?;
    // The files copied, by identity on disk. A resolved path is not enough: Linux keeps
    // the spelling it was given on a mount that ignores case, so `audio.wav` and
    // `AUDIO.WAV` resolve to two paths for one file. The identities hold their handles
    // until the copy is done (see `FileId`).
    let mut copied_ids: Vec<crate::disk::FileId> = Vec::new();
    let mut copied: BTreeSet<PathBuf> = BTreeSet::new();
    for name in audio {
        let Some(source) = name
            .to_str()
            .and_then(|name| crate::lookup::resolve_relative(&mapset, name))
            .and_then(|found| found.canonicalize().ok())
        else {
            continue;
        };
        if !source.starts_with(&mapset) || !source.is_file() || !copied.insert(source.clone()) {
            continue;
        }
        let id = crate::disk::FileId::of(&source);
        if id.as_ref().is_some_and(|id| copied_ids.contains(id)) {
            continue;
        }
        copied_ids.extend(id);
        // The name as the difficulty writes it, with its `\` read as a separator.
        let target = staged.path().join(hs_core::paths::from_stored(&name));
        std::fs::create_dir_all(target.parent().expect("audio has a parent folder"))?;
        let mut output = match std::fs::File::create_new(&target) {
            Ok(output) => output,
            // The export folder ignores case and already holds this name in another
            // spelling: the same song (its identity unknown) is copied once, and two
            // different files that only one name can hold are an error, as before.
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if std::fs::read(&target)? == std::fs::read(&source)? {
                    continue;
                }
                return Err(e.into());
            }
            Err(e) => return Err(e.into()),
        };
        std::io::copy(&mut std::fs::File::open(source)?, &mut output)?;
    }
    let name = staged
        .path()
        .file_name()
        .expect("staging folder has a name")
        .to_string_lossy()
        .into_owned();
    let dir = root.join(format!(
        "{}{}",
        unix_ms(),
        name.trim_start_matches(".export")
    ));
    let staged_path = staged.keep();
    if let Err(e) = std::fs::rename(&staged_path, &dir) {
        let _ = std::fs::remove_dir_all(&staged_path);
        return Err(e.into());
    }
    Ok(ExportReport {
        out_dir: dir,
        backup_dir: None,
        diffs_written: plan.diffs.len(),
        samples_written: plan.samples.len(),
        files_removed: 0,
    })
}

/// The audio file a difficulty names, if it is a plain relative path with `\` or `/`
/// between its names (D-166). Nothing here checks the disk.
pub(crate) fn audio_filename(doc: &OsuDocument) -> Option<PathBuf> {
    let path = Path::new(doc.value("General", "AudioFilename")?.trim_matches('"'));
    hs_core::paths::is_inside(path).then(|| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wav::encode_pcm16;
    use hs_audio::AudioBuffer;
    use hs_core::{Channel, Override, SampleSource, TickPolicy};
    use osu_format::SampleSet;
    use std::fs;

    #[test]
    fn notes_without_a_sample_are_an_export_warning() {
        use hs_core::instrument::{Kit, KitVariant, VariantRule};
        let mut project = Project::new("Synthetic", "mapset");
        let note = |key| hs_core::Note {
            time: 1000,
            key,
            length: 100,
            volume: 1.0,
        };
        let kit = Kit {
            library_path: "lib/Piano".into(),
            name: "Piano".into(),
            middle_c: None,
            variants: vec![KitVariant {
                name: String::new(),
                length_ms: 500,
                keys: [(60, "60.wav".to_owned())].into(),
            }],
            variant_rule: VariantRule::ByLength,
            cut_at_note_end: true,
        };
        let source = hs_core::InstrumentSource::Kit(kit);
        let mut piano = Channel::instrument(0, "Piano", Some(source));
        piano.add_notes([note(60), note(61), note(62)]);
        project.add_channel(piano);
        let mut bare = Channel::instrument(0, "Strings", None);
        bare.add_notes([note(60)]);
        project.add_channel(bare);
        project.add_channel(Channel::instrument(0, "Empty", None));
        let notes: Vec<String> = silent_notes(&project)
            .iter()
            .map(Notice::to_string)
            .collect();
        assert_eq!(
            notes,
            [
                "Piano: 2 notes on keys its kit has no sample for make no sound",
                "Strings: 1 note with no kit or SoundFont chosen makes no sound",
            ]
        );
    }

    const MAP: &str = "osu file format v14\r\n\r\n[General]\r\nAudioFilename: audio.wav\r\nMode: 0\r\nSampleSet: Soft\r\n\r\n[Metadata]\r\nVersion: Hard\r\n\r\n[Difficulty]\r\nSliderMultiplier:1\r\nSliderTickRate:1\r\n\r\n[TimingPoints]\r\n0,500,4,2,0,75,1,0\r\n// keep this comment\r\n2000,-100,4,2,0,75,0,1\r\n\r\n[HitObjects]\r\n256,192,1000,1,0,0:0:0:0:\r\n256,192,2000,2,0,L|456:192,1,200,0|0,0:0|0:0,0:0:0:0:\r\n256,192,4500,1,0,0:0:0:0:\r\n";

    struct Fixture {
        _temp: tempfile::TempDir,
        root: PathBuf,
        project: Project,
        library: SampleLibrary,
    }

    impl Fixture {
        fn new() -> Self {
            let temp = tempfile::tempdir().unwrap();
            let root = temp.path().join("project");
            let mapset = temp.path().join("mapset");
            fs::create_dir(&root).unwrap();
            fs::create_dir(&mapset).unwrap();
            fs::write(mapset.join("Hard.osu"), MAP).unwrap();
            let sample = encode_pcm16(&AudioBuffer {
                sample_rate: 44_100,
                channels: 1,
                samples: vec![0.125; 400],
            });
            fs::write(mapset.join("audio.wav"), &sample).unwrap();
            fs::write(mapset.join("drum-hitfinish.ogg"), b"foreign sample").unwrap();
            fs::write(root.join("kick.wav"), &sample).unwrap();
            let mut project = Project::new("Fixture", mapset);
            let mut kick = Channel::new(0, "Kick", SampleSet::Drum, Hitsound::Normal);
            kick.sample = SampleSource::File {
                path: "kick.wav".into(),
            };
            kick.add_event(1000);
            kick.add_event(2500);
            project.add_channel(kick);
            let mut diff = DiffProfile::new("Hard.osu", "Hard");
            diff.tick_policy = TickPolicy::Render;
            diff.overrides.push(Override::SliderBody {
                slider_time: 2000,
                sample_set: SampleSet::Drum,
                whistle: true,
                slide: None,
                whistle_sample: None,
            });
            project.diffs.push(diff);
            let library = SampleLibrary::new(&root, None);
            Self {
                _temp: temp,
                root,
                project,
                library,
            }
        }

        fn plan(&mut self) -> ExportPlan {
            plan(&self.project, &self.root, &mut self.library)
        }

        fn map(&self) -> PathBuf {
            self.project.mapset_dir.join("Hard.osu")
        }
    }

    #[test]
    fn direct_export_writes_and_verifies_ticks_bodies_and_backups() {
        let mut fixture = Fixture::new();
        fixture.project.export.slider_samples.tick.all = SliderSample::Silent;
        let plan = fixture.plan();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        assert_eq!(fs::read_to_string(fixture.map()).unwrap(), MAP);
        assert_eq!(plan.diffs[0].stats.ticks, 1);
        assert_eq!(plan.diffs[0].stats.slider_bodies, 1);
        assert!(
            plan.samples
                .iter()
                .any(|s| s.name == "drum-hitnormal2.wav" && !s.fixes.is_empty())
        );
        assert!(
            plan.samples
                .iter()
                .any(|s| s.name == "drum-slidertick100.wav" && s.size > 44)
        );
        let report = execute(&plan, &fixture.root).unwrap();
        let written = fs::read_to_string(fixture.map()).unwrap();
        assert_eq!(written, plan.diffs[0].updated);
        assert!(written.contains("// keep this comment\r\n"));
        assert!(written.contains("2500,-100,4,3,100,100,0,1\r\n"));
        assert!(written.contains("2505,-100,4,2,0,75,0,1\r\n"));
        let doc = OsuDocument::parse(&written);
        let objects = doc.hit_objects().unwrap();
        assert!(objects[1].hitsound.has(Hitsound::Whistle));
        assert!(!objects[1].edge_sounds[0].has(Hitsound::Whistle));
        assert_eq!(
            fs::read_to_string(report.backup_dir.unwrap().join("Hard.osu")).unwrap(),
            MAP
        );
        assert_eq!(
            fs::read(fixture.project.mapset_dir.join("drum-hitfinish.ogg")).unwrap(),
            b"foreign sample"
        );

        fixture.project.schema = plan.schema;
        let unchanged = fixture.plan();
        assert!(!unchanged.diffs[0].changed);
        fixture.project.channels[0].remove_event(2500);
        fixture.project.diffs[0].overrides.clear();
        let updated = fixture.plan();
        assert!(updated.stale.contains(&"drum-slidertick100.wav".into()));
        assert!(
            !OsuDocument::parse(&updated.diffs[0].updated)
                .hit_objects()
                .unwrap()[1]
                .hitsound
                .has(Hitsound::Whistle)
        );
        execute(&updated, &fixture.root).unwrap();
        assert!(
            !fixture
                .project
                .mapset_dir
                .join("drum-slidertick100.wav")
                .exists()
        );
    }

    #[test]
    fn redundant_greenlines_are_removed_only_when_asked() {
        // D-80: the mapper's 3000 ms greenline repeats the 2000 ms one exactly.
        let mut fixture = Fixture::new();
        let map = MAP.replace(
            "2000,-100,4,2,0,75,0,1\r\n",
            "2000,-100,4,2,0,75,0,1\r\n3000,-100,4,2,0,75,0,1\r\n",
        );
        fs::write(fixture.map(), &map).unwrap();
        let plan = fixture.plan();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        assert!(plan.diffs[0].stats.greenlines_removed >= 1);
        assert!(!plan.diffs[0].updated.contains("\r\n3000,-100,"));
        assert!(plan.diffs[0].updated.contains("// keep this comment\r\n"));

        fixture.project.export.remove_redundant_greenlines = false;
        let kept = fixture.plan();
        assert!(kept.problems.is_empty(), "{:?}", kept.problems);
        assert_eq!(kept.diffs[0].stats.greenlines_removed, 0);
        assert!(
            kept.diffs[0]
                .updated
                .contains("\r\n3000,-100,4,2,0,75,0,1\r\n")
        );
    }

    #[test]
    fn stale_preview_rejects_new_mapset_sample_before_mutating_anything() {
        let mut fixture = Fixture::new();
        let plan = fixture.plan();
        let new = fixture.project.mapset_dir.join("normal-hitclap5.wav");
        fs::write(&new, b"new user's sample").unwrap();
        assert!(matches!(
            execute(&plan, &fixture.root),
            Err(ExportError::Changed(_))
        ));
        assert_eq!(fs::read_to_string(fixture.map()).unwrap(), MAP);
        assert_eq!(fs::read(new).unwrap(), b"new user's sample");
    }

    #[test]
    fn hitsound_only_export_isolated_and_includes_song_and_tick_circle() {
        let mut fixture = Fixture::new();
        fixture.project.export.write_mode = WriteMode::HitsoundOnly;
        let plan = fixture.plan();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        let report = execute(&plan, &fixture.root).unwrap();
        let output = report.out_dir.join(&plan.diffs[0].out_file);
        let doc = OsuDocument::parse(&fs::read_to_string(output).unwrap());
        let circle = doc
            .hit_objects()
            .unwrap()
            .into_iter()
            .find(|object| object.time == 2500)
            .unwrap();
        assert_eq!(circle.kind, osu_format::HitObjectKind::Circle);
        assert_eq!(circle.hit_sample.index, 100);
        assert!(report.out_dir.join("drum-hitnormal100.wav").is_file());
        assert!(report.out_dir.join("audio.wav").is_file());
        assert_eq!(fs::read_to_string(fixture.map()).unwrap(), MAP);
        let next = execute(&plan, &fixture.root).unwrap();
        assert_ne!(next.out_dir, report.out_dir);
        assert!(report.out_dir.is_dir());
    }

    /// FNV-1a, so a digest stays the same across Rust releases.
    fn fnv(hash: &mut u64, bytes: &[u8]) {
        for &b in bytes {
            *hash ^= u64::from(b);
            *hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }

    /// A format-4 project: lone additions under a fixed soft hitnormal, a quieter hat
    /// mixed into the kick, a fallback channel and an empty object left to reset.
    fn format_4_fixture() -> (Fixture, serde_json::Value) {
        let fixture = Fixture::new();
        let tone = |amp: f32, len: usize| {
            encode_pcm16(&AudioBuffer {
                sample_rate: 44_100,
                channels: 1,
                samples: (0..len)
                    .map(|i| amp * if i % 7 < 3 { 1.0 } else { -0.5 })
                    .collect(),
            })
        };
        fs::write(fixture.root.join("hat.wav"), tone(0.5, 2205)).unwrap();
        fs::write(fixture.root.join("snare.wav"), tone(0.8, 3300)).unwrap();
        fs::write(fixture.root.join("pad.wav"), tone(0.3, 4410)).unwrap();
        let mut project = fixture.project.clone();
        let mut hat = Channel::new(0, "Hat", SampleSet::Normal, Hitsound::Whistle);
        hat.sample = SampleSource::File {
            path: "hat.wav".into(),
        };
        hat.volume = 0.6;
        hat.add_event(1000);
        hat.add_event(2000);
        project.add_channel(hat);
        let mut snare = Channel::new(0, "Snare", SampleSet::Drum, Hitsound::Clap);
        snare.sample = SampleSource::File {
            path: "snare.wav".into(),
        };
        snare.add_event(3000);
        project.add_channel(snare);
        let mut pad = Channel::new(0, "Pad", SampleSet::Soft, Hitsound::Normal);
        pad.sample = SampleSource::File {
            path: "pad.wav".into(),
        };
        pad.volume = 0.4;
        let pad = project.add_channel(pad);
        let mut json = serde_json::to_value(&project).unwrap();
        json["format_version"] = 4.into();
        let export = json["export"].as_object_mut().unwrap();
        export.remove("default_hitnormal");
        export.insert("addition_only_normal".into(), "skin_soft".into());
        json["diffs"][0]["fallback"] = pad.into();
        (fixture, json)
    }

    fn export_digest(plan: &ExportPlan) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for d in &plan.diffs {
            fnv(&mut hash, d.out_file.as_bytes());
            fnv(&mut hash, d.updated.as_bytes());
        }
        for s in &plan.samples {
            fnv(&mut hash, s.name.as_bytes());
            fnv(&mut hash, &s.bytes);
        }
        hash
    }

    #[test]
    fn a_format_4_project_exports_bit_for_bit_as_before() {
        // D-202: the digests are of this export made by the format-4 build (1a65c2d),
        // direct, and hitsound-only with a base hitsound difficulty.
        let (mut fixture, json) = format_4_fixture();
        fixture.project = Project::from_value(json).unwrap();
        assert_eq!(
            fixture.project.format_version,
            hs_core::project::FORMAT_VERSION
        );
        assert_eq!(
            fixture.project.export.default_hitnormal.source,
            hs_core::DefaultHitnormalSource::SkinSoft
        );
        let direct = fixture.plan();
        assert!(direct.problems.is_empty(), "{:?}", direct.problems);
        assert_eq!(export_digest(&direct), 0xe2d1_be18_856d_aa04);
        fixture.project.export.write_mode = WriteMode::HitsoundOnly;
        fixture.project.export.base_hitsound_diff = true;
        let hitsound_only = fixture.plan();
        assert!(
            hitsound_only.problems.is_empty(),
            "{:?}",
            hitsound_only.problems
        );
        assert_eq!(export_digest(&hitsound_only), 0xdf08_193e_1abf_4e4c);
    }

    /// The fixture with a custom soft default hitnormal file (D-202).
    fn custom_default_fixture(merge: bool) -> Fixture {
        let mut fixture = Fixture::new();
        let tone = encode_pcm16(&AudioBuffer {
            sample_rate: 44_100,
            channels: 1,
            samples: (0..2205)
                .map(|i| if i % 5 < 2 { 0.3 } else { -0.2 })
                .collect(),
        });
        fs::create_dir_all(fixture.root.join("samples")).unwrap();
        fs::write(fixture.root.join("samples/soft-hn.wav"), tone).unwrap();
        fixture.project.export.default_hitnormal = hs_core::DefaultHitnormal {
            source: hs_core::DefaultHitnormalSource::File {
                path: "samples/soft-hn.wav".into(),
            },
            sample_set: SampleSet::Soft,
            volume: None,
            merge_with_hitnormals: merge,
        };
        fixture
    }

    fn is_default_hn(s: &SampleFile) -> bool {
        s.mixes.iter().any(|m| {
            m.source
                == Source::File {
                    path: "samples/soft-hn.wav".into(),
                    fx: None,
                }
        })
    }

    /// The stems of every hit sound the written difficulty plays at a custom index.
    fn played_stems(plan: &ExportPlan, d: usize) -> BTreeSet<String> {
        let doc = OsuDocument::parse(&plan.diffs[d].updated);
        let timeline = DiffTimeline::from_document(&doc).unwrap();
        let sounds = edge_sounds(
            &timeline,
            &doc.hit_objects().unwrap(),
            &doc.timing_points().unwrap(),
            general_sample_set(&doc),
        );
        sounds
            .iter()
            .flatten()
            .filter(|p| p.index != 0)
            .filter_map(|p| sample_file_stem(p.set, p.sound, p.index))
            .collect()
    }

    #[test]
    fn a_direct_export_writes_the_custom_default_hitnormal_only_where_it_plays() {
        // D-202: with no fallback the empty slider and circle reset. Under the mapper's
        // own index-0 greenline they play the skin, so no default file is written.
        let mut fixture = custom_default_fixture(false);
        let defaults_of = |plan: &ExportPlan| -> Vec<String> {
            assert!(plan.problems.is_empty(), "{:?}", plan.problems);
            let played = played_stems(plan, 0);
            let hit_samples: Vec<&SampleFile> = plan
                .samples
                .iter()
                .filter(|s| parse_sample_name(&s.name).is_some_and(|n| n.is_hit()))
                .collect();
            for s in &hit_samples {
                assert!(played.contains(&file_stem(&s.name)), "unplayed {}", s.name);
            }
            hit_samples
                .iter()
                .filter(|s| is_default_hn(s))
                .map(|s| s.name.clone())
                .collect()
        };
        assert_eq!(defaults_of(&fixture.plan()), Vec::<String>::new());
        // Without it they keep the kick's index (D-81), whose empty soft hitnormal is
        // now the custom default: written for that index alone.
        let map = MAP.replace("// keep this comment\r\n2000,-100,4,2,0,75,0,1\r\n", "");
        fs::write(fixture.map(), &map).unwrap();
        let plan = fixture.plan();
        assert_eq!(defaults_of(&plan), ["soft-hitnormal2.wav"]);
        let doc = OsuDocument::parse(&plan.diffs[0].updated);
        assert!(
            doc.timing_points()
                .unwrap()
                .iter()
                .all(|t| t.uninherited || t.sample_index != 0),
            "no reset back to index 0"
        );
        // The saved schema keeps only what the hits asked for.
        assert!(plan.schema.iter().all(|c| {
            c.slots
                .values()
                .flatten()
                .all(|m| !matches!(&m.source, Source::File { path, .. } if path.ends_with("soft-hn.wav")))
        }));
        // As a fallback the empty objects play it in its own set, verified too.
        fixture.project.diffs[0].fallback = hs_core::FallbackTarget::DefaultHitnormal;
        let plan = fixture.plan();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        assert_eq!(plan.diffs[0].stats.fallback, 3);
        let played = played_stems(&plan, 0);
        for s in plan
            .samples
            .iter()
            .filter(|s| parse_sample_name(&s.name).is_some_and(|n| n.is_hit()))
        {
            assert!(played.contains(&file_stem(&s.name)), "unplayed {}", s.name);
        }
        assert!(
            plan.samples
                .iter()
                .any(|s| is_default_hn(s) && s.name.starts_with("soft-hitnormal"))
        );
        // The preview hears the same: the empty circle plays the custom file.
        let doc = OsuDocument::parse(&fs::read_to_string(fixture.map()).unwrap());
        let timeline = DiffTimeline::from_document(&doc).unwrap();
        let hits = crate::plan::preview(
            &fixture.project,
            Some(&crate::plan::PreviewDiff {
                profile: &fixture.project.diffs[0],
                timeline: &timeline,
                objects: &doc.hit_objects().unwrap(),
                points: &doc.timing_points().unwrap(),
                general_set: SampleSet::Soft,
            }),
        )
        .unwrap();
        let last = hits.iter().find(|h| h.time == 4500).unwrap();
        assert!(last.sounds[0].content.iter().any(|m| matches!(
            &m.source,
            Source::File { path, .. } if path.ends_with("soft-hn.wav")
        )));
    }

    #[test]
    fn a_muted_slider_end_never_promotes_the_default_hitnormal_on_its_own() {
        // D-202 (5): the muted tail keeps the kick's index, whose empty soft hitnormal
        // is default-filled. No other hit plays it, so no file is written for it and
        // the preview plays the skin there, as the game would.
        let mut fixture = custom_default_fixture(false);
        let kick = &mut fixture.project.channels[0];
        kick.remove_event(2500);
        kick.add_event(2000);
        kick.add_event(4500);
        let diff = &mut fixture.project.diffs[0];
        diff.overrides.clear();
        diff.slider_end_mute = Some(hs_core::SliderEndMute {
            muted: vec![1],
            ..hs_core::SliderEndMute::default()
        });
        let plan = fixture.plan();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        assert_eq!(plan.diffs[0].stats.muted, 1);
        let kick_stem = plan
            .samples
            .iter()
            .find(|s| s.name.starts_with("drum-hitnormal"))
            .map(|s| file_stem(&s.name))
            .unwrap();
        let index = parse_sample_name(&format!("{kick_stem}.wav"))
            .unwrap()
            .index;
        let tail = sample_file_stem(SampleSet::Soft, Hitsound::Normal, index).unwrap();
        assert!(played_stems(&plan, 0).contains(&tail), "the tail rides it");
        assert!(
            !plan.samples.iter().any(is_default_hn),
            "{:?}",
            plan.samples.iter().map(|s| &s.name).collect::<Vec<_>>()
        );

        let doc = OsuDocument::parse(&fs::read_to_string(fixture.map()).unwrap());
        let timeline = DiffTimeline::from_document(&doc).unwrap();
        let hits = crate::plan::preview(
            &fixture.project,
            Some(&crate::plan::PreviewDiff {
                profile: &fixture.project.diffs[0],
                timeline: &timeline,
                objects: &doc.hit_objects().unwrap(),
                points: &doc.timing_points().unwrap(),
                general_set: SampleSet::Soft,
            }),
        )
        .unwrap();
        let tail = hits.iter().find(|h| h.time == 3000).unwrap();
        assert!(
            tail.sounds.iter().all(|s| !s.generated
                && s.content
                    .iter()
                    .all(|m| matches!(m.source, Source::Skin { .. }))),
            "{:?}",
            tail.sounds
        );
    }

    #[test]
    fn a_hitsound_only_export_fills_the_default_hitnormal_on_every_index() {
        // D-202: Hitsound Copier copies these, so every exported index gets the soft
        // default; an explicit normal hitnormal gets it mixed in only when asked.
        for merge in [false, true] {
            let mut fixture = custom_default_fixture(merge);
            let mut normal = Channel::new(0, "Normal kick", SampleSet::Normal, Hitsound::Normal);
            normal.sample = SampleSource::File {
                path: "kick.wav".into(),
            };
            normal.add_event(4500);
            fixture.project.add_channel(normal);
            fixture.project.export.write_mode = WriteMode::HitsoundOnly;
            let plan = fixture.plan();
            assert!(plan.problems.is_empty(), "{:?}", plan.problems);
            let indices: BTreeSet<u32> = plan
                .schema
                .iter()
                .filter(|c| !c.slots.keys().any(|k| k.ends_with("-slidertick")))
                .filter_map(|c| c.index)
                .collect();
            assert!(!indices.is_empty(), "{indices:?}");
            for index in &indices {
                let name = format!(
                    "{}.wav",
                    sample_file_stem(SampleSet::Soft, Hitsound::Normal, *index).unwrap()
                );
                let sample = plan.samples.iter().find(|s| s.name == name);
                assert!(sample.is_some_and(is_default_hn), "{name} ({merge})");
            }
            let normal_hn: Vec<&SampleFile> = plan
                .samples
                .iter()
                .filter(|s| s.name.starts_with("normal-hitnormal"))
                .collect();
            assert!(!normal_hn.is_empty());
            assert!(
                normal_hn.iter().all(|s| is_default_hn(s) == merge),
                "layered only when asked ({merge})"
            );
        }
    }

    #[test]
    fn a_boosted_sample_is_rendered_louder_and_clipped_never_copied() {
        // D-203: one source shaped past 100 % is not copied as it is, and mixing never
        // pulls it back down.
        let peak_of = |plan: &ExportPlan| {
            let s = plan
                .samples
                .iter()
                .find(|s| s.name.starts_with("drum-hitnormal") && !s.name.contains("100"))
                .unwrap();
            let buf = hs_audio::decode_bytes(s.bytes.clone(), "wav").unwrap();
            (buf.peak(), s.copied)
        };
        let mut fixture = Fixture::new();
        fixture.project.export.single_format = SampleFormat::Source;
        fixture.project.export.auto_fix = false;
        let (plain, copied) = peak_of(&fixture.plan());
        assert!(copied, "an unshaped source is copied as it is");
        assert!((plain - 0.125).abs() < 1e-3);
        fixture.project.channels[0].sample_fx.gain = 2.0;
        let plan = fixture.plan();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        let (loud, copied) = peak_of(&plan);
        assert!(!copied);
        assert!((loud - 0.25).abs() < 1e-3, "{loud}");
        fixture.project.channels[0].sample_fx.gain = 4.0;
        let tone = encode_pcm16(&AudioBuffer {
            sample_rate: 44_100,
            channels: 1,
            samples: (0..1000)
                .map(|i| if i % 2 == 0 { 0.5 } else { -0.5 })
                .collect(),
        });
        fs::write(fixture.root.join("kick.wav"), tone).unwrap();
        fixture.library.clear();
        let (clipped, _) = peak_of(&fixture.plan());
        assert!(clipped > 0.999, "clipped at full scale: {clipped}");
    }

    use crate::disk::ignores_case;

    /// The sample files in `dir`, by name, with their bytes.
    fn samples_in(dir: &Path) -> BTreeMap<String, Vec<u8>> {
        fs::read_dir(dir)
            .unwrap()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok().map(|n| (n, e.path())))
            .filter(|(name, _)| parse_sample_name(name).is_some())
            .map(|(name, path)| (name, fs::read(path).unwrap()))
            .collect()
    }

    /// The bytes of the sample `name` that `plan` writes.
    fn planned(plan: &ExportPlan, name: &str) -> Vec<u8> {
        plan.samples
            .iter()
            .find(|s| s.name == name)
            .unwrap()
            .bytes
            .clone()
    }

    #[test]
    fn hitsound_only_export_copies_one_song_once_however_the_difficulties_spell_it() {
        // D-166, round 4: `Easy.osu` names `audio.wav` and `Hard.osu` names `AUDIO.WAV`,
        // one file in the mapset. Where the disk ignores case, Linux resolves the two
        // spellings to two paths, and the second copy failed with AlreadyExists; on a
        // case-sensitive export folder the song was copied twice. It is one file, so it
        // is copied once, on either disk.
        let mut fixture = Fixture::new();
        fixture.project.export.write_mode = WriteMode::HitsoundOnly;
        let mapset = fixture.project.mapset_dir.clone();
        fs::write(mapset.join("Easy.osu"), MAP).unwrap();
        fs::write(fixture.map(), MAP.replace("audio.wav", "AUDIO.WAV")).unwrap();
        fixture
            .project
            .diffs
            .push(DiffProfile::new("Easy.osu", "Easy"));
        let plan = fixture.plan();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        let report = execute(&plan, &fixture.root).unwrap();
        let songs: Vec<String> = fs::read_dir(&report.out_dir)
            .unwrap()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|name| name.eq_ignore_ascii_case("audio.wav"))
            .collect();
        assert_eq!(songs.len(), 1, "{songs:?}");
        assert_eq!(
            fs::read(report.out_dir.join(&songs[0])).unwrap(),
            fs::read(mapset.join("audio.wav")).unwrap()
        );
    }

    #[test]
    fn hitsound_only_export_copies_audio_found_ignoring_case_in_a_subfolder() {
        // D-166: `Audio\SONG.WAV` is the file `Audio/song.wav`, as osu! reads it.
        let mut fixture = Fixture::new();
        fixture.project.export.write_mode = WriteMode::HitsoundOnly;
        let mapset = fixture.project.mapset_dir.clone();
        fs::create_dir(mapset.join("Audio")).unwrap();
        fs::rename(
            mapset.join("audio.wav"),
            mapset.join("Audio").join("song.wav"),
        )
        .unwrap();
        fs::write(fixture.map(), MAP.replace("audio.wav", r"Audio\SONG.WAV")).unwrap();
        let plan = fixture.plan();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        let report = execute(&plan, &fixture.root).unwrap();
        let copied = report.out_dir.join("Audio").join("SONG.WAV");
        assert_eq!(
            fs::read(copied).unwrap(),
            fs::read(mapset.join("Audio").join("song.wav")).unwrap()
        );
        // The difficulty keeps the name it had.
        let diff = fs::read_to_string(report.out_dir.join(&plan.diffs[0].out_file)).unwrap();
        assert!(diff.contains(r"AudioFilename: Audio\SONG.WAV"));
    }

    #[test]
    fn taking_over_two_samples_that_differ_only_in_case_removes_both_and_writes_our_own() {
        // D-166: only a case-sensitive disk can hold both, and neither is ours, so both
        // are taken over (backed up, then removed) and the sample is written under its
        // own name rather than onto either of them. Where the disk ignores case the two
        // writes make one file, which is taken over and written onto in place.
        let mut fixture = Fixture::new();
        let mapset = fixture.project.mapset_dir.clone();
        fixture.project.export.take_over_samples = true;
        fs::write(mapset.join("DRUM-HITNORMAL.WAV"), b"foreign upper").unwrap();
        fs::write(mapset.join("Drum-HitNormal.wav"), b"foreign mixed").unwrap();
        let plan = fixture.plan();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        assert!(plan.taken_over.contains(&"DRUM-HITNORMAL.WAV".to_owned()));
        let ours = planned(&plan, HITNORMAL);
        execute(&plan, &fixture.root).unwrap();
        let samples = samples_in(&mapset);
        let manifest = Manifest::load(&fixture.root);
        if ignores_case(&mapset) {
            assert_eq!(samples["DRUM-HITNORMAL.WAV"], ours);
            assert!(!samples.contains_key(HITNORMAL));
            assert!(manifest.files.contains(&"DRUM-HITNORMAL.WAV".to_owned()));
        } else {
            assert!(plan.taken_over.contains(&"Drum-HitNormal.wav".to_owned()));
            assert!(!samples.contains_key("DRUM-HITNORMAL.WAV"));
            assert!(!samples.contains_key("Drum-HitNormal.wav"));
            assert_eq!(samples[HITNORMAL], ours);
            assert!(manifest.files.contains(&HITNORMAL.to_owned()));
        }
    }

    #[test]
    fn taking_over_a_sample_in_another_case_writes_onto_it_where_the_disk_ignores_case() {
        // Round 3, finding 2 (D-166): with take-over, an existing `DRUM-HITNORMAL.WAV` is
        // taken over and `drum-hitnormal.wav` written. Where the disk ignores case they
        // are one file, which got both a delete and a write and failed. Now it is written
        // onto in place and recorded as spelled; on a case-sensitive disk it is removed
        // and ours is written beside where it was.
        let mut fixture = Fixture::new();
        let mapset = fixture.project.mapset_dir.clone();
        let theirs = HITNORMAL.to_uppercase();
        fs::write(mapset.join(&theirs), b"theirs").unwrap();
        fixture.project.export.take_over_samples = true;
        let plan = fixture.plan();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        assert!(plan.taken_over.contains(&theirs), "{:?}", plan.taken_over);
        let ours = planned(&plan, HITNORMAL);
        let report = execute(&plan, &fixture.root).unwrap();
        let samples = samples_in(&mapset);
        let manifest = Manifest::load(&fixture.root);
        let written = if ignores_case(&mapset) {
            assert!(!plan.stale.contains(&theirs), "{:?}", plan.stale);
            assert!(!samples.contains_key(HITNORMAL));
            &theirs
        } else {
            assert!(!samples.contains_key(&theirs));
            HITNORMAL
        };
        assert_eq!(samples[written], ours);
        assert!(
            manifest.files.contains(&written.to_owned()),
            "{:?}",
            manifest.files
        );
        // The user's bytes are in the backup either way.
        let backup = report.backup_dir.unwrap();
        assert_eq!(fs::read(backup.join(&theirs)).unwrap(), b"theirs");
    }

    #[test]
    fn samples_are_written_onto_the_file_the_disk_says_is_theirs() {
        // Pure: both kinds of disk run on every OS.
        let inputs = ["DRUM-HITNORMAL.WAV", "other.wav"];
        let none = BTreeSet::new();
        let ours: BTreeSet<String> = ["DRUM-HITNORMAL.WAV".to_owned()].into();
        let target = |name: &str, ours: &BTreeSet<String>, one_file: bool| {
            target_name(name, inputs.iter().copied(), ours, |_, _| one_file)
        };
        // On a case-sensitive disk the variant is another file, the user's or ours, and
        // never written onto.
        assert_eq!(target(HITNORMAL, &none, false), HITNORMAL);
        assert_eq!(target(HITNORMAL, &ours, false), HITNORMAL);
        assert_eq!(
            target("DRUM-HITNORMAL.WAV", &ours, false),
            "DRUM-HITNORMAL.WAV"
        );
        // Where the disk ignores case it is the one file there is, whatever its spelling.
        assert_eq!(target(HITNORMAL, &none, true), "DRUM-HITNORMAL.WAV");
        assert_eq!(target(HITNORMAL, &ours, true), "DRUM-HITNORMAL.WAV");
        assert_eq!(target("new.wav", &none, true), "new.wav");
        assert_eq!(target("other.wav", &none, true), "other.wav");
    }

    #[test]
    fn a_mapset_is_the_same_path_as_this_computer_keys_it() {
        // The folders do not exist, so `canonicalize` leaves the text as it is.
        let same = |a: &str, b: &str| same_mapset_path(Path::new(a), Path::new(b));
        if cfg!(windows) {
            // Any spelling of the verbatim prefix, any case, either slash (D-165).
            assert!(same(r"\\?\UNC\NAS\Songs\Map", r"\\NAS\Songs\Map"));
            assert!(same(r"\\?\unc\NAS\Songs\Map", r"\\NAS\Songs\Map"));
            assert!(same(r"\\?\Unc\NAS\Songs\Map\", r"\\NAS\Songs\Map"));
            assert!(same(r"\\?\C:\Songs\Map", r"C:\Songs\Map"));
            assert!(same(r"C:\Songs\CAFÉ", "c:/songs/café/"));
            assert!(!same(r"\\?\unc\NAS\Songs\Map", r"\\NAS\Songs\Other"));
        } else {
            // `\` is a character of a name here, and case is part of the name.
            assert!(same("/songs/map/", "/songs/map"));
            assert!(!same("/tmp/a\\b", "/tmp/a/b"));
            assert!(!same("/songs/Map", "/songs/map"));
            // The root is not shortened to "", which would match an empty path.
            assert!(same("/", "/"));
            assert!(!same("/", ""));
        }
    }

    #[test]
    fn a_manifest_claims_the_exact_file_first_and_one_file_per_entry() {
        // D-166. Pure, so it runs on every OS.
        let mapset = Path::new("mapset");
        let manifest = |files: &[&str]| Manifest {
            files: files.iter().map(|f| (*f).to_owned()).collect(),
            mapset_dir: Some(mapset.to_path_buf()),
            ..Manifest::default()
        };
        let owned = |manifest: &Manifest, names: &[&str]| -> Vec<String> {
            manifest
                .owned(mapset, names.iter().copied())
                .into_iter()
                .collect()
        };
        let lower = "soft-hitclap.wav";
        let upper = "SOFT-HITCLAP.WAV";
        // Both spellings are there: only the recorded one is ours, on every OS.
        assert_eq!(owned(&manifest(&[lower]), &[upper, lower]), [lower]);
        assert_eq!(owned(&manifest(&[upper]), &[upper, lower]), [upper]);
        assert_eq!(
            owned(&manifest(&[lower, upper]), &[upper, lower]),
            [upper, lower]
        );
        // Ours is gone and a variant is named that is not on disk: nothing says it is the
        // same file, so it is not ours.
        assert!(owned(&manifest(&[lower]), &[upper]).is_empty());
        // Not a sample, not the same mapset, or not there: nothing.
        assert!(owned(&manifest(&["notes.txt"]), &["notes.txt"]).is_empty());
        assert!(owned(&manifest(&[lower]), &["other.wav"]).is_empty());
        let elsewhere = Manifest {
            mapset_dir: Some(PathBuf::from("elsewhere")),
            ..manifest(&[lower])
        };
        assert!(owned(&elsewhere, &[lower]).is_empty());
    }

    #[test]
    fn a_manifest_claims_a_variant_only_where_the_disk_makes_it_the_same_file() {
        // D-166: ours is gone and a variant is there. On a case-sensitive disk it is the
        // user's, so it is not ours (it is never deleted or overwritten). Where the disk
        // ignores case the spellings are one file, and a manifest written lower-cased
        // finds it, as on Windows before.
        let temp = tempfile::tempdir().unwrap();
        let mapset = temp.path();
        fs::write(mapset.join("Soft-HitClap.wav"), b"x").unwrap();
        fs::write(mapset.join("z.wav"), b"z").unwrap();
        let manifest = Manifest {
            files: vec!["soft-hitclap.wav".into()],
            mapset_dir: Some(mapset.to_path_buf()),
            ..Manifest::default()
        };
        let owned: Vec<String> = manifest
            .owned(mapset, ["Soft-HitClap.wav", "z.wav"])
            .into_iter()
            .collect();
        if ignores_case(mapset) {
            assert_eq!(owned, ["Soft-HitClap.wav"]);
        } else {
            assert!(owned.is_empty(), "{owned:?}");
        }
    }

    /// The sample of the first export that the case tests copy the name of.
    const HITNORMAL: &str = "drum-hitnormal.wav";

    #[test]
    fn a_foreign_file_differing_only_in_case_survives_when_ours_goes_stale() {
        // D-166, reported as case A: this used to delete the user's file. On a
        // case-sensitive disk both are there and only ours goes. Where the disk ignores
        // case the user's write lands on our file, which stays ours: it goes, backed up.
        let mut fixture = Fixture::new();
        let mapset = fixture.project.mapset_dir.clone();
        fixture.project.export.take_over_samples = true;
        let first = fixture.plan();
        assert!(first.problems.is_empty(), "{:?}", first.problems);
        assert!(first.samples.iter().any(|s| s.name == HITNORMAL));
        execute(&first, &fixture.root).unwrap();
        // The export is done with take-over; the user's file arrives afterwards, and the
        // next export no longer takes over.
        let theirs = HITNORMAL.to_uppercase();
        fs::write(mapset.join(&theirs), b"theirs").unwrap();
        fixture.project.export.take_over_samples = false;
        fixture.project.channels.clear();
        let second = fixture.plan();
        assert!(
            second.stale.contains(&HITNORMAL.to_owned()),
            "{:?}",
            second.stale
        );
        assert!(!second.stale.contains(&theirs), "{:?}", second.stale);
        assert!(
            !second.taken_over.contains(&theirs),
            "{:?}",
            second.taken_over
        );
        let report = execute(&second, &fixture.root).unwrap();
        let samples = samples_in(&mapset);
        assert!(
            !samples.contains_key(HITNORMAL),
            "our own file is cleaned up"
        );
        if ignores_case(&mapset) {
            assert!(!samples.contains_key(&theirs));
            let backup = report.backup_dir.unwrap();
            assert_eq!(fs::read(backup.join(HITNORMAL)).unwrap(), b"theirs");
        } else {
            assert_eq!(samples[&theirs], b"theirs");
        }
    }

    #[test]
    fn a_foreign_file_differing_only_in_case_is_reported_or_taken_over() {
        // D-166, reported as case B: it used to be neither taken over nor reported. Where
        // the disk ignores case the user's write lands on our file, which stays ours and
        // is rewritten in place under its own spelling either way.
        let mut fixture = Fixture::new();
        let mapset = fixture.project.mapset_dir.clone();
        fixture.project.export.take_over_samples = true;
        let first = fixture.plan();
        execute(&first, &fixture.root).unwrap();
        let theirs = HITNORMAL.to_uppercase();
        fs::write(mapset.join(&theirs), b"theirs").unwrap();
        let one_file = ignores_case(&mapset);

        // Without take-over it is a foreign hitsound: reported, and its index is kept free.
        fixture.project.export.take_over_samples = false;
        let kept = fixture.plan();
        let reported = kept
            .warnings
            .iter()
            .any(|w| matches!(w, Notice::ForeignHitsounds { count: 1, .. }));
        assert_eq!(reported, !one_file, "{:?}", kept.warnings);
        assert_eq!(kept.samples.iter().any(|s| s.name == HITNORMAL), one_file);
        assert!(!kept.stale.contains(&theirs) && !kept.taken_over.contains(&theirs));

        // With take-over it goes, and our file is rewritten in place.
        fixture.project.export.take_over_samples = true;
        let second = fixture.plan();
        assert!(second.problems.is_empty(), "{:?}", second.problems);
        assert_eq!(
            second.taken_over.contains(&theirs),
            !one_file,
            "{:?}",
            second.taken_over
        );
        assert!(!second.taken_over.contains(&HITNORMAL.to_owned()));
        let ours = planned(&second, HITNORMAL);
        execute(&second, &fixture.root).unwrap();
        let samples = samples_in(&mapset);
        assert!(!samples.contains_key(&theirs));
        assert_eq!(samples[HITNORMAL], ours);
        assert!(
            Manifest::load(&fixture.root)
                .files
                .contains(&HITNORMAL.to_owned())
        );
    }

    #[test]
    fn a_taken_over_variant_is_backed_up_and_a_restore_brings_it_back() {
        // D-166: on a case-sensitive disk the export does not write onto
        // `DRUM-HITNORMAL.WAV`. It takes it over, writes `drum-hitnormal.wav`, and records
        // that name; restoring the backup removes ours and puts the user's file back.
        // Where the disk ignores case it is one file: written onto, recorded as spelled,
        // and restored in place (round 3, findings 1 and 2).
        let mut fixture = Fixture::new();
        let mapset = fixture.project.mapset_dir.clone();
        let existing = HITNORMAL.to_uppercase();
        fs::write(mapset.join(&existing), b"theirs").unwrap();
        fixture.project.export.take_over_samples = true;
        let plan = fixture.plan();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        let ours = planned(&plan, HITNORMAL);
        let report = execute(&plan, &fixture.root).unwrap();
        let one_file = ignores_case(&mapset);
        let written = if one_file {
            existing.as_str()
        } else {
            HITNORMAL
        };
        let samples = samples_in(&mapset);
        assert_eq!(samples[written], ours);
        let manifest = Manifest::load(&fixture.root);
        assert!(
            manifest.files.contains(&written.to_owned()),
            "{:?}",
            manifest.files
        );
        if !one_file {
            assert!(!samples.contains_key(&existing), "taken over");
            assert!(!manifest.files.contains(&existing), "{:?}", manifest.files);
        }

        let backup = report.backup_dir.unwrap();
        let id = backup.file_name().unwrap().to_str().unwrap();
        crate::backup::restore_backup(&fixture.root, &mapset, id).unwrap();
        let samples = samples_in(&mapset);
        assert_eq!(samples[&existing], b"theirs");
        assert!(!samples.contains_key(HITNORMAL), "ours is removed");
        let manifest = Manifest::load(&fixture.root);
        if one_file {
            // The entry names the file the backup put back, as the mapset spells it.
            assert_eq!(manifest.files, [existing.as_str()]);
        } else {
            assert!(manifest.files.is_empty(), "{:?}", manifest.files);
        }
    }

    /// An export with take-over that wrote `HITNORMAL`, then our file deleted outside the
    /// app and the user's `DRUM-HITNORMAL.WAV` put in its place. Where the disk ignores
    /// case the new file is, by its name, the file we recorded. Returns the id of the
    /// export's backup.
    fn ours_deleted_and_a_variant_added(fixture: &mut Fixture) -> String {
        let mapset = fixture.project.mapset_dir.clone();
        fixture.project.export.take_over_samples = true;
        let first = fixture.plan();
        assert!(first.samples.iter().any(|s| s.name == HITNORMAL));
        let report = execute(&first, &fixture.root).unwrap();
        fs::remove_file(mapset.join(HITNORMAL)).unwrap();
        fs::write(mapset.join(HITNORMAL.to_uppercase()), b"users").unwrap();
        fixture.project.export.take_over_samples = false;
        let backup = report.backup_dir.unwrap();
        backup.file_name().unwrap().to_str().unwrap().to_owned()
    }

    #[test]
    fn a_variant_added_after_ours_was_deleted_is_not_cleaned_up() {
        // D-166: ours is recorded but gone, and on a case-sensitive disk the user's
        // `DRUM-HITNORMAL.WAV` must not be taken for it. This used to delete it. Where the
        // disk ignores case it is the recorded file (as on Windows): it goes, backed up.
        let mut fixture = Fixture::new();
        let mapset = fixture.project.mapset_dir.clone();
        ours_deleted_and_a_variant_added(&mut fixture);
        fixture.project.channels.clear();
        let plan = fixture.plan();
        let theirs = HITNORMAL.to_uppercase();
        let one_file = ignores_case(&mapset);
        assert_eq!(plan.stale.contains(&theirs), one_file, "{:?}", plan.stale);
        let report = execute(&plan, &fixture.root).unwrap();
        if one_file {
            let samples = samples_in(&mapset);
            assert!(!samples.contains_key(&theirs) && !samples.contains_key(HITNORMAL));
            let backup = report.backup_dir.unwrap();
            assert_eq!(fs::read(backup.join(&theirs)).unwrap(), b"users");
        } else {
            assert_eq!(fs::read(mapset.join(&theirs)).unwrap(), b"users");
        }
    }

    #[test]
    fn a_variant_added_after_ours_was_deleted_is_not_overwritten() {
        // The same, with the channel kept: on a case-sensitive disk the user's file is
        // foreign, so the export keeps its index free and writes ours beside it. It used
        // to overwrite it. Where the disk ignores case it is ours and is rewritten in
        // place, under the spelling it has.
        let mut fixture = Fixture::new();
        let mapset = fixture.project.mapset_dir.clone();
        ours_deleted_and_a_variant_added(&mut fixture);
        let plan = fixture.plan();
        let theirs = HITNORMAL.to_uppercase();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        assert!(!plan.stale.contains(&theirs) && !plan.taken_over.contains(&theirs));
        let one_file = ignores_case(&mapset);
        assert_eq!(plan.samples.iter().any(|s| s.name == HITNORMAL), one_file);
        execute(&plan, &fixture.root).unwrap();
        let samples = samples_in(&mapset);
        if one_file {
            assert_eq!(samples[&theirs], planned(&plan, HITNORMAL));
            assert!(Manifest::load(&fixture.root).files.contains(&theirs));
        } else {
            assert_eq!(samples[&theirs], b"users");
        }
    }

    #[test]
    fn a_variant_added_after_ours_was_deleted_survives_a_restore() {
        // D-166: restoring the pre-export backup removes what the manifest says we wrote
        // and that is still there. On a case-sensitive disk ours is gone, so nothing
        // goes, least of all the user's. Where the disk ignores case the file is ours by
        // its name, so it goes, into the restore's safety backup.
        let mut fixture = Fixture::new();
        let mapset = fixture.project.mapset_dir.clone();
        let id = ours_deleted_and_a_variant_added(&mut fixture);
        let report = crate::backup::restore_backup(&fixture.root, &mapset, &id).unwrap();
        let theirs = HITNORMAL.to_uppercase();
        if ignores_case(&mapset) {
            let samples = samples_in(&mapset);
            assert!(!samples.contains_key(&theirs) && !samples.contains_key(HITNORMAL));
            let safety = report.safety_backup.unwrap();
            assert_eq!(fs::read(safety.join(&theirs)).unwrap(), b"users");
        } else {
            assert_eq!(fs::read(mapset.join(&theirs)).unwrap(), b"users");
        }
        // The entry for the file that is gone does not stay to claim the user's.
        let manifest = Manifest::load(&fixture.root);
        assert!(manifest.files.is_empty(), "{:?}", manifest.files);
    }

    /// An export that wrote the base difficulty, then the user's `HARD [...].osu` written
    /// beside it (onto it, where the disk ignores case). Returns the id of the export's
    /// backup and the user's name.
    fn base_diff_and_a_variant(fixture: &mut Fixture) -> (String, String) {
        let mapset = fixture.project.mapset_dir.clone();
        fixture.project.export.base_hitsound_diff = true;
        let first = fixture.plan();
        assert!(first.problems.is_empty(), "{:?}", first.problems);
        assert!(first.diffs.iter().any(|d| d.base && d.file == BASE));
        let report = execute(&first, &fixture.root).unwrap();
        // `HARD [...]` sorts before `Hard [...]`, so a lookup that ignores case and takes
        // the first finds the user's file.
        let theirs = format!("HARD{}", &BASE[4..]);
        fs::write(mapset.join(&theirs), b"users difficulty").unwrap();
        let backup = report.backup_dir.unwrap();
        let id = backup.file_name().unwrap().to_str().unwrap().to_owned();
        (id, theirs)
    }

    /// The `.osu` files in `dir`, by name.
    fn osu_files_in(dir: &Path) -> BTreeSet<String> {
        fs::read_dir(dir)
            .unwrap()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|name| osu_file(name))
            .collect()
    }

    #[test]
    fn a_variant_of_the_base_difficulty_is_not_removed_with_ours() {
        // D-166: turning the base layer off removes the file we wrote, not a file of the
        // user's that only differs in case. This used to delete the user's. Where the
        // disk ignores case there is one file, ours, and it goes.
        let mut fixture = Fixture::new();
        let mapset = fixture.project.mapset_dir.clone();
        let (_, theirs) = base_diff_and_a_variant(&mut fixture);
        fixture.project.export.base_hitsound_diff = false;
        let plan = fixture.plan();
        assert!(plan.stale.contains(&BASE.to_owned()), "{:?}", plan.stale);
        assert!(!plan.stale.contains(&theirs), "{:?}", plan.stale);
        execute(&plan, &fixture.root).unwrap();
        let files = osu_files_in(&mapset);
        assert!(!files.contains(BASE));
        if ignores_case(&mapset) {
            assert_eq!(files, BTreeSet::from(["Hard.osu".to_owned()]));
        } else {
            assert_eq!(fs::read(mapset.join(&theirs)).unwrap(), b"users difficulty");
        }
    }

    #[test]
    fn a_variant_of_the_base_difficulty_blocks_the_export_instead_of_being_overwritten() {
        // On a case-sensitive disk the user's variant blocks the export. Where the disk
        // ignores case it is our file, which is written again in place.
        let mut fixture = Fixture::new();
        let mapset = fixture.project.mapset_dir.clone();
        let (_, theirs) = base_diff_and_a_variant(&mut fixture);
        let plan = fixture.plan();
        let blocked = plan
            .problems
            .iter()
            .any(|p| matches!(p, Notice::BaseFileForeign { file } if *file == theirs));
        if ignores_case(&mapset) {
            assert!(plan.problems.is_empty(), "{:?}", plan.problems);
            assert!(plan.diffs.iter().any(|d| d.base && d.file == BASE));
            execute(&plan, &fixture.root).unwrap();
            assert_eq!(
                osu_files_in(&mapset),
                BTreeSet::from(["Hard.osu".to_owned(), BASE.to_owned()])
            );
            assert_ne!(fs::read(mapset.join(BASE)).unwrap(), b"users difficulty");
        } else {
            assert!(blocked, "{:?}", plan.problems);
            assert_eq!(fs::read(mapset.join(&theirs)).unwrap(), b"users difficulty");
        }
    }

    #[test]
    fn a_variant_of_the_base_difficulty_survives_a_restore_when_ours_is_gone() {
        // Ours is recorded in the manifest but deleted outside the app; a restore must not
        // take the user's variant for it. Where the disk ignores case the user's write
        // was onto ours, so deleting ours deletes both, and the restore has nothing to do
        // with either.
        let mut fixture = Fixture::new();
        let mapset = fixture.project.mapset_dir.clone();
        let (id, theirs) = base_diff_and_a_variant(&mut fixture);
        fs::remove_file(mapset.join(BASE)).unwrap();
        crate::backup::restore_backup(&fixture.root, &mapset, &id).unwrap();
        if ignores_case(&mapset) {
            assert_eq!(
                osu_files_in(&mapset),
                BTreeSet::from(["Hard.osu".to_owned()])
            );
        } else {
            assert_eq!(fs::read(mapset.join(&theirs)).unwrap(), b"users difficulty");
        }
        assert_eq!(Manifest::load(&fixture.root).hitsound_diff, None);
    }

    #[test]
    fn a_base_difficulty_differing_beyond_ascii_case_is_one_rule_with_samples() {
        // Round 3, finding 3 (D-166): the base difficulty is matched by `name_key`, as
        // samples are, so a variant in non-ASCII case is caught too. Ours is
        // `Café [...]`. On a case-sensitive disk the user's `CAFÉ [...]` is another file
        // and blocks the export. Where the disk ignores case it is ours under another
        // spelling: one entry, written in place, not written beside and also deleted.
        let mut fixture = Fixture::new();
        let mapset = fixture.project.mapset_dir.clone();
        fs::rename(mapset.join("Hard.osu"), mapset.join("Café.osu")).unwrap();
        fixture.project.diffs[0].file = "Café.osu".into();
        fixture.project.export.base_hitsound_diff = true;
        let first = fixture.plan();
        assert!(first.problems.is_empty(), "{:?}", first.problems);
        let ours = "Café [Hitsounds (base layer)].osu";
        assert!(first.diffs.iter().any(|d| d.base && d.file == ours));
        execute(&first, &fixture.root).unwrap();
        let theirs = "CAFÉ [Hitsounds (base layer)].osu";
        if ignores_case(&mapset) {
            // The user (or another tool) renames ours: it is still ours.
            fs::rename(mapset.join(ours), mapset.join(theirs)).unwrap();
            let plan = fixture.plan();
            assert!(plan.problems.is_empty(), "{:?}", plan.problems);
            assert!(plan.stale.is_empty(), "{:?}", plan.stale);
            assert!(plan.diffs.iter().any(|d| d.base && d.file == theirs));
            execute(&plan, &fixture.root).unwrap();
            assert_eq!(
                osu_files_in(&mapset),
                BTreeSet::from(["Café.osu".to_owned(), theirs.to_owned()])
            );
            let manifest = Manifest::load(&fixture.root);
            assert_eq!(manifest.hitsound_diff.as_deref(), Some(theirs));
        } else {
            fs::write(mapset.join(theirs), b"users difficulty").unwrap();
            let plan = fixture.plan();
            assert!(
                plan.problems
                    .iter()
                    .any(|p| matches!(p, Notice::BaseFileForeign { file } if file == theirs)),
                "{:?}",
                plan.problems
            );
        }
    }

    const BASE: &str = "Hard [Hitsounds (base layer)].osu";

    #[test]
    fn base_file_names_follow_the_template_difficulty() {
        assert_eq!(base_file_name("Hard.osu"), BASE);
        assert_eq!(
            base_file_name("A - B (C) [Insane].osu"),
            "A - B (C) [Hitsounds (base layer)].osu"
        );
        assert!(is_base_file("a - b (c) [HITSOUNDS (BASE LAYER)].OSU"));
        assert!(!is_base_file("A - B (C) [Hitsounds].osu"));
    }

    #[test]
    fn base_document_drops_events_and_objects_but_keeps_its_sections_apart() {
        let template = OsuDocument::parse(
            "osu file format v14\r\n\r\n[Metadata]\r\nVersion:Insane\r\nBeatmapID:123\r\n\r\n[Events]\r\n0,0,\"bg.jpg\",0,0\r\n2,1000,2000\r\n\r\n[TimingPoints]\r\n0,500,4,2,0,75,1,0\r\n\r\n[HitObjects]\r\n64,64,700,2,0,L|128:64,1,60\r\n",
        );
        let mut timeline = DiffTimeline::default();
        for (i, time) in [500, 750].into_iter().enumerate() {
            timeline.edges.push(hs_core::Edge {
                time,
                kind: hs_core::EdgeKind::Circle,
                object: i,
                edge: 0,
                slides: 0,
                object_duration_ms: 0.0,
                point_set: SampleSet::Auto,
                combo_number: (i + 1) as u32,
            });
        }
        assert_eq!(
            base_document(&template, &timeline).serialize(),
            "osu file format v14\r\n\r\n[Metadata]\r\nVersion:Hitsounds (base layer)\r\nBeatmapID:0\r\n\r\n[Events]\r\n\r\n[TimingPoints]\r\n0,500,4,2,0,75,1,0\r\n\r\n[HitObjects]\r\n256,192,500,5,0,0:0:0:0:\r\n256,192,750,1,0,0:0:0:0:\r\n"
        );
    }

    #[test]
    fn base_hitsound_difficulty_is_written_beside_untouched_difficulties() {
        let mut fixture = Fixture::new();
        fixture.project.export.base_hitsound_diff = true;
        fixture.project.diffs[0].enabled = false;
        let plan = fixture.plan();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        let [base] = plan.diffs.as_slice() else {
            panic!("expected only the base difficulty: {:?}", plan.diffs);
        };
        assert!(base.base && base.changed);
        assert_eq!((base.file.as_str(), base.stats.edges), (BASE, 2));

        execute(&plan, &fixture.root).unwrap();
        let mapset = &fixture.project.mapset_dir.clone();
        assert_eq!(fs::read_to_string(fixture.map()).unwrap(), MAP);
        let written = fs::read_to_string(mapset.join(BASE)).unwrap();
        assert_eq!(written, base.updated);
        assert!(written.contains("Version:Hitsounds (base layer)\r\n"));
        let doc = OsuDocument::parse(&written);
        let objects = doc.hit_objects().unwrap();
        assert_eq!(
            objects.iter().map(|o| (o.time, o.kind)).collect::<Vec<_>>(),
            [
                (1000, osu_format::HitObjectKind::Circle),
                (2500, osu_format::HitObjectKind::Circle)
            ]
        );
        assert!(
            objects
                .iter()
                .all(|o| o.hit_sample.normal_set == SampleSet::Drum)
        );
        let sample = &plan.samples[0].name;
        assert!(mapset.join(sample).is_file(), "{sample}");
        let manifest = Manifest::load(&fixture.root);
        assert_eq!(manifest.hitsound_diff.as_deref(), Some(BASE));

        // A second export rewrites nothing; leaving the base out removes it.
        fixture.project.schema = plan.schema;
        let again = fixture.plan();
        assert!(again.problems.is_empty(), "{:?}", again.problems);
        assert!(!again.diffs[0].changed);
        assert!(again.stale.is_empty(), "{:?}", again.stale);
        fixture.project.export.base_hitsound_diff = false;
        fixture.project.diffs[0].enabled = true;
        let without = fixture.plan();
        assert!(without.problems.is_empty(), "{:?}", without.problems);
        assert!(without.diffs.iter().all(|d| !d.base));
        assert!(
            without.stale.contains(&BASE.to_owned()),
            "{:?}",
            without.stale
        );
        let report = execute(&without, &fixture.root).unwrap();
        assert!(!mapset.join(BASE).exists());
        assert_eq!(
            fs::read_to_string(report.backup_dir.unwrap().join(BASE)).unwrap(),
            written
        );
        assert_eq!(Manifest::load(&fixture.root).hitsound_diff, None);
    }

    #[test]
    fn base_hitsound_difficulty_never_replaces_a_mappers_file() {
        let mut fixture = Fixture::new();
        fixture.project.export.base_hitsound_diff = true;
        fs::write(fixture.project.mapset_dir.join(BASE), MAP).unwrap();
        let plan = fixture.plan();
        assert!(
            plan.problems
                .iter()
                .any(|p| p.to_string().contains("was not written by hitsounds-rs")),
            "{:?}",
            plan.problems
        );
    }

    #[test]
    fn base_hitsound_difficulty_goes_to_the_export_folder_in_hitsound_only_mode() {
        let mut fixture = Fixture::new();
        fixture.project.export.write_mode = WriteMode::HitsoundOnly;
        fixture.project.export.base_hitsound_diff = true;
        let plan = fixture.plan();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        assert_eq!(plan.diffs.len(), 2);
        let report = execute(&plan, &fixture.root).unwrap();
        assert!(report.out_dir.join(BASE).is_file());
        assert!(report.out_dir.join("audio.wav").is_file());
        assert!(!fixture.project.mapset_dir.join(BASE).exists());
        assert_eq!(fs::read_to_string(fixture.map()).unwrap(), MAP);
    }

    #[test]
    fn hierarchy_export_matches_mapping_tools_reference() {
        // Mapping Tools 1.12.20 Hitsound Studio, with the same synthetic layers.
        // Compare the files and playback fields. Each writer formats timing differently.
        let mut fixture = Fixture::new();
        fs::remove_file(fixture.project.mapset_dir.join("drum-hitfinish.ogg")).unwrap();
        let (header, _) = MAP.split_once("[HitObjects]").unwrap();
        let times = [1000, 1500, 2000, 3000];
        let circles: String = times
            .iter()
            .map(|t| format!("256,192,{t},1,0,0:0:0:0:\r\n"))
            .collect();
        fs::write(fixture.map(), format!("{header}[HitObjects]\r\n{circles}")).unwrap();
        let kick = &mut fixture.project.channels[0];
        kick.events = times.to_vec();
        kick.volume = 0.75;
        fixture.project.diffs[0].overrides.clear();
        fixture.project.export.auto_fix = false;

        for (path, set, sound, events) in [
            ("pad.wav", SampleSet::Soft, Hitsound::Normal, [1003, 2000]),
            ("clap.wav", SampleSet::Soft, Hitsound::Clap, [1000, 2000]),
            (
                "whistle.wav",
                SampleSet::Normal,
                Hitsound::Whistle,
                [1000, 2000],
            ),
        ] {
            fs::copy(fixture.root.join("kick.wav"), fixture.root.join(path)).unwrap();
            let mut channel = Channel::new(0, path, set, sound);
            channel.sample = SampleSource::File { path: path.into() };
            channel.events = events.to_vec();
            channel.volume = 0.75;
            fixture.project.add_channel(channel);
        }

        let plan = fixture.plan();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        let samples: Vec<_> = plan.samples.iter().map(|file| file.name.as_str()).collect();
        assert_eq!(
            samples,
            [
                "drum-hitnormal.wav",
                "drum-hitnormal2.wav",
                "soft-hitclap.wav",
                "soft-hitwhistle.wav"
            ]
        );
        let doc = OsuDocument::parse(&plan.diffs[0].updated);
        let timeline = DiffTimeline::from_document(&doc).unwrap();
        let resolved = edge_sounds(
            &timeline,
            &doc.hit_objects().unwrap(),
            &doc.timing_points().unwrap(),
            SampleSet::Soft,
        );
        for (i, sounds) in resolved.iter().enumerate() {
            let mixed = i % 2 == 0;
            let normal = Playing {
                set: SampleSet::Drum,
                sound: Hitsound::Normal,
                index: if mixed { 1 } else { 2 },
                volume: 75,
            };
            let expected = if mixed {
                vec![
                    normal,
                    Playing {
                        set: SampleSet::Soft,
                        sound: Hitsound::Whistle,
                        index: 1,
                        volume: 75,
                    },
                    Playing {
                        set: SampleSet::Soft,
                        sound: Hitsound::Clap,
                        index: 1,
                        volume: 75,
                    },
                ]
            } else {
                vec![normal]
            };
            assert_eq!(*sounds, expected, "at {} ms", times[i]);
        }
    }

    /// A 100 ms drum-like hit that needs no auto-fix, so it can be copied as is.
    fn tone() -> AudioBuffer {
        let samples = (0..4_410)
            .map(|i| {
                let t = i as f32 / 44_100.0;
                0.8 * (-t * 40.0).exp() * (2.0 * std::f32::consts::PI * 180.0 * t).sin()
            })
            .collect();
        AudioBuffer {
            sample_rate: 44_100,
            channels: 1,
            samples,
        }
    }

    fn by_ext<'a>(plan: &'a ExportPlan, ext: &str) -> Vec<&'a SampleFile> {
        plan.samples
            .iter()
            .filter(|s| s.name.ends_with(ext))
            .collect()
    }

    #[test]
    fn ogg_export_writes_vorbis_and_replaces_the_previous_wav() {
        let mut fixture = Fixture::new();
        fs::write(fixture.root.join("kick.wav"), encode_pcm16(&tone())).unwrap();
        let wav = fixture.plan();
        assert!(wav.problems.is_empty(), "{:?}", wav.problems);
        assert!(
            by_ext(&wav, ".ogg").is_empty(),
            "16-bit WAV stays the default"
        );
        execute(&wav, &fixture.root).unwrap();
        fixture.project.schema = wav.schema.clone();

        fixture.project.export.single_format = SampleFormat::Ogg;
        fixture.project.export.mixed_format = SampleFormat::Ogg;
        let ogg = fixture.plan();
        assert!(ogg.problems.is_empty(), "{:?}", ogg.problems);
        let encoded = by_ext(&ogg, ".ogg");
        assert!(!encoded.is_empty());
        for sample in &encoded {
            assert_eq!(&sample.bytes[..4], b"OggS");
            assert!(sample.size >= crate::checks::MIN_AUDIBLE_BYTES);
            let decoded = hs_audio::decode_bytes(sample.bytes.clone(), "ogg").unwrap();
            assert!(decoded.peak() > 0.1, "{}", sample.name);
        }
        // Blanks stay the 44-byte WAV in every format.
        assert!(by_ext(&ogg, ".wav").iter().all(|s| s.size == 44));
        // Every WAV the first export wrote under a stem that is now OGG is removed, so it
        // cannot shadow the OGG (osu! looks for .wav first).
        for sample in by_ext(&wav, ".wav").into_iter().filter(|s| s.size > 44) {
            let stem = file_stem(&sample.name);
            assert!(
                encoded.iter().any(|s| file_stem(&s.name) == stem),
                "{stem} was rewritten"
            );
            assert!(ogg.stale.contains(&sample.name), "{} is stale", sample.name);
        }
        execute(&ogg, &fixture.root).unwrap();
        for sample in &encoded {
            let stem = file_stem(&sample.name);
            assert!(fixture.project.mapset_dir.join(&sample.name).is_file());
            assert!(
                !fixture
                    .project
                    .mapset_dir
                    .join(format!("{stem}.wav"))
                    .exists()
            );
        }
    }

    #[test]
    fn same_as_source_copies_an_unchanged_ogg_and_re_encodes_otherwise() {
        let mut fixture = Fixture::new();
        fixture.project.diffs[0].overrides.clear();
        fixture.project.diffs[0].tick_policy = TickPolicy::Ignore;
        let source = crate::encode::encode_vorbis(&tone()).unwrap();
        fs::write(fixture.root.join("kick.ogg"), &source).unwrap();
        fixture.project.channels[0].sample = SampleSource::File {
            path: "kick.ogg".into(),
        };
        fixture.project.export.single_format = SampleFormat::Source;
        let plan = fixture.plan();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        let copied = by_ext(&plan, ".ogg");
        assert_eq!(copied.len(), 1);
        assert_eq!(copied[0].bytes, source, "copied byte for byte");
        assert!(copied[0].content.ends_with("(source file copied as is)"));
        assert!(copied[0].copied);

        // Asking for 16-bit WAV re-encodes the same source.
        fixture.project.export.single_format = SampleFormat::Wav16;
        let plan = fixture.plan();
        let wav = by_ext(&plan, ".wav");
        assert_eq!(wav.len(), 1);
        assert_eq!(crate::wav::wav_encoding(&wav[0].bytes), Some((1, 16)));

        // Channel volume goes to the greenline (D-44), not into the file: still a copy.
        fixture.project.channels[0].volume = 0.5;
        fixture.project.export.single_format = SampleFormat::Source;
        assert_eq!(by_ext(&fixture.plan(), ".ogg")[0].bytes, source);

        // An auto-fix (here: 20 ms of leading silence trimmed) changes the audio, so it
        // is re-encoded, and an OGG source stays OGG.
        let mut late = tone();
        late.samples.splice(0..0, std::iter::repeat_n(0.0, 882));
        fs::write(
            fixture.root.join("kick.ogg"),
            crate::encode::encode_vorbis(&late).unwrap(),
        )
        .unwrap();
        fixture.library.clear();
        let plan = fixture.plan();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        let encoded = by_ext(&plan, ".ogg");
        assert_eq!(encoded.len(), 1);
        assert!(!encoded[0].fixes.is_empty());
        assert!(!encoded[0].content.contains("copied"));
        let decoded = hs_audio::decode_bytes(encoded[0].bytes.clone(), "ogg").unwrap();
        assert!(crate::checks::impact_delay_ms(&decoded) <= crate::checks::MAX_PEAK_DELAY_MS);
    }

    #[test]
    fn same_as_source_writes_float_kit_keys_and_renders_as_16_bit() {
        // OQ-12: what people expect a hitsound file to be.
        let mut fixture = Fixture::new();
        fixture.project.diffs[0].overrides.clear();
        fixture.project.diffs[0].tick_policy = TickPolicy::Ignore;
        fixture.project.export.single_format = SampleFormat::Source;
        let float = crate::wav::encode_float32(&tone());
        for (path, expect) in [
            ("samples/kits/Piano/C5.wav", (1, 16)),
            ("samples/rendered/0123/b0-p0-k60-v127-500ms.wav", (1, 16)),
            ("samples/float.wav", (3, 32)),
        ] {
            fs::create_dir_all(fixture.root.join(path).parent().unwrap()).unwrap();
            fs::write(fixture.root.join(path), &float).unwrap();
            fixture.project.channels[0].sample = SampleSource::File { path: path.into() };
            fixture.library.clear();
            let plan = fixture.plan();
            assert!(plan.problems.is_empty(), "{:?}", plan.problems);
            let wav = by_ext(&plan, ".wav");
            assert_eq!(wav.len(), 1, "{path}");
            assert_eq!(
                crate::wav::wav_encoding(&wav[0].bytes),
                Some(expect),
                "{path}"
            );
        }
        // A 16-bit kit key is still copied byte for byte.
        let pcm = encode_pcm16(&tone());
        fs::write(fixture.root.join("samples/kits/Piano/C5.wav"), &pcm).unwrap();
        fixture.project.channels[0].sample = SampleSource::File {
            path: "samples/kits/Piano/C5.wav".into(),
        };
        fixture.library.clear();
        assert_eq!(by_ext(&fixture.plan(), ".wav")[0].bytes, pcm);
    }

    #[test]
    fn a_single_source_below_full_gain_uses_the_single_format_but_is_not_copied() {
        let mut fixture = Fixture::new();
        fixture.project.diffs[0].overrides.clear();
        fixture.project.diffs[0].tick_policy = TickPolicy::Ignore;
        fs::write(fixture.root.join("kick.wav"), encode_pcm16(&tone())).unwrap();
        fs::write(
            fixture.root.join("clap.ogg"),
            crate::encode::encode_vorbis(&tone()).unwrap(),
        )
        .unwrap();
        // A quieter clap on the kick's hit: its slot holds one source at 50 % of the
        // hit's greenline volume (the kick sets that volume).
        let mut clap = Channel::new(0, "Clap", SampleSet::Soft, Hitsound::Clap);
        clap.sample = SampleSource::File {
            path: "clap.ogg".into(),
        };
        clap.volume = 0.5;
        clap.add_event(1000);
        fixture.project.add_channel(clap);
        fixture.project.export.single_format = SampleFormat::Source;
        fixture.project.export.mixed_format = SampleFormat::Wav16;
        let plan = fixture.plan();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        let clap = plan
            .samples
            .iter()
            .find(|s| s.name.starts_with("soft-hitclap"))
            .unwrap();
        assert!(clap.content.contains("50%"), "{}", clap.content);
        assert!(
            clap.name.ends_with(".ogg"),
            "single source, so the OGG source keeps OGG: {}",
            clap.name
        );
        assert!(
            !clap.content.contains("copied"),
            "its gain is baked in, so it is re-encoded"
        );
    }

    #[test]
    fn a_shaped_single_source_uses_the_single_format_and_is_re_encoded() {
        // D-203: a boosted kick is still one source. It takes the single-sample
        // format (OGG), not the mixed one (WAV), and is never copied as it is.
        let mut fixture = Fixture::new();
        fixture.project.diffs[0].overrides.clear();
        fixture.project.diffs[0].tick_policy = TickPolicy::Ignore;
        fs::write(
            fixture.root.join("kick.ogg"),
            crate::encode::encode_vorbis(&tone()).unwrap(),
        )
        .unwrap();
        fixture.project.channels[0].sample = SampleSource::File {
            path: "kick.ogg".into(),
        };
        fixture.project.channels[0].sample_fx.gain = 1.5;
        fixture.project.export.single_format = SampleFormat::Ogg;
        fixture.project.export.mixed_format = SampleFormat::Wav16;
        let plan = fixture.plan();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        let kick = plan
            .samples
            .iter()
            .find(|s| s.name.starts_with("drum-hitnormal"))
            .unwrap();
        assert!(kick.name.ends_with(".ogg"), "{}", kick.name);
        assert!(!kick.copied, "shaped, so re-encoded");
        let source = fs::read(fixture.root.join("kick.ogg")).unwrap();
        assert_ne!(kick.bytes, source);
    }

    #[test]
    fn custom_slider_defaults_render_at_custom_indices_and_match_preview() {
        use crate::plan::{PreviewDiff, preview};
        let mut fixture = Fixture::new();
        // Two sliders: one at 2000 (head gets kick -> custom index), plus a tick at 2500.
        // Put a custom slide loop (slow swell > 5 ms peak) as mapset default, and a
        // per-set Normal override, plus a custom tick default.
        let mut swell = AudioBuffer::silent(44_100, 1, 2205); // 50 ms
        for i in 0..swell.samples.len() {
            swell.samples[i] = (i as f32 / swell.samples.len() as f32) * 0.5;
        }
        let swell_wav = encode_pcm16(&swell);
        let tick_wav = encode_pcm16(&tone());
        fs::write(fixture.root.join("slide_loop.wav"), &swell_wav).unwrap();
        fs::write(fixture.root.join("tick_def.wav"), &tick_wav).unwrap();

        fixture.project.channels[0].add_event(2000);
        fixture.project.diffs[0].overrides.clear();
        fixture.project.diffs[0].tick_policy = TickPolicy::Ignore;
        fixture.project.export.single_format = SampleFormat::Source;
        fixture.project.export.slider_samples.slide.all = SliderSample::File {
            path: "slide_loop.wav".into(),
            volume: 1.0,
        };
        fixture.project.export.slider_samples.tick.all = SliderSample::File {
            path: "tick_def.wav".into(),
            volume: 0.75,
        };

        let plan = fixture.plan();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        let slide = plan
            .samples
            .iter()
            .find(|s| s.name.contains("-sliderslide"))
            .expect("default custom sliderslide exported");
        assert!(
            slide.issues.is_empty(),
            "sustained slide skips LatePeak: {:?}",
            slide.issues
        );
        assert!(
            slide.fixes.is_empty(),
            "sustained slide skips TrimmedLeadingSilence: {:?}",
            slide.fixes
        );
        assert_eq!(slide.bytes, swell_wav, "100% WAV copied unchanged (D-69)");

        let tick = plan
            .samples
            .iter()
            .find(|s| s.name.contains("-slidertick"))
            .expect("default custom slidertick exported");
        assert!(tick.content.contains("75%"), "baked gain: {}", tick.content);

        // Preview resolves the exact same custom slide and tick samples.
        let doc = OsuDocument::parse(MAP);
        let tl = DiffTimeline::from_document(&doc).unwrap();
        let objs = doc.hit_objects().unwrap();
        let pts = doc.timing_points().unwrap();
        let preview_hits = preview(
            &fixture.project,
            Some(&PreviewDiff {
                profile: &fixture.project.diffs[0],
                timeline: &tl,
                objects: &objs,
                points: &pts,
                general_set: SampleSet::Soft,
            }),
        )
        .unwrap();
        let has_slide = preview_hits.iter().flat_map(|h| &h.sounds).any(|s| {
            s.end_ms.is_some()
                && s.content.iter().any(|m| {
                    m.source
                        == Source::File {
                            path: "slide_loop.wav".into(),
                            fx: None,
                        }
                })
        });
        assert!(has_slide, "preview hears custom default sliderslide");
        let has_tick = preview_hits.iter().flat_map(|h| &h.sounds).any(|s| {
            s.end_ms.is_none()
                && s.content.iter().any(|m| {
                    m.source
                        == Source::File {
                            path: "tick_def.wav".into(),
                            fx: None,
                        }
                        && m.gain_pct == 75
                })
        });
        assert!(has_tick, "preview hears custom default slidertick at 75%");
    }

    #[test]
    fn per_slider_custom_body_isolates_from_normal_sliders_and_handles_empty_head_and_mid_sv() {
        let map = "osu file format v14\n\n[General]\nSampleSet: Soft\n\n[Difficulty]\nSliderMultiplier: 1\nSliderTickRate: 1\n\n[TimingPoints]\n0,500,4,2,0,70,1,0\n2250,-50,4,2,0,70,0,0\n\n[HitObjects]\n256,192,1000,1,0,0:0:0:0:\n256,192,2000,2,0,L|456:192,1,200,0|0,0:0|0:0,0:0:0:0:\n256,192,4000,2,0,L|456:192,1,200,0|0,0:0|0:0,0:0:0:0:\n256,192,6000,2,0,L|456:192,1,200,0|0,0:0|0:0,0:0:0:0:\n";
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().to_path_buf();
        let mapset = root.join("mapset");
        fs::create_dir_all(&mapset).unwrap();
        fs::write(mapset.join("Hard.osu"), map).unwrap();
        fs::write(root.join("kick.wav"), encode_pcm16(&tone())).unwrap();
        fs::write(root.join("synth.wav"), encode_pcm16(&tone())).unwrap();

        let mut project = Project::new("test", &mapset);
        let mut kick = Channel::new(0, "Kick", SampleSet::Drum, Hitsound::Normal);
        kick.sample = SampleSource::File {
            path: "kick.wav".into(),
        };
        // Circle at 1000, overridden slider at 2000, normal slider at 4000; slider at 6000 has an EMPTY head.
        kick.events = vec![1000, 2000, 4000];
        project.add_channel(kick);
        let mut diff = DiffProfile::new("Hard.osu", "Hard");
        diff.overrides.push(Override::SliderBody {
            slider_time: 2000,
            sample_set: SampleSet::Auto,
            whistle: true,
            slide: Some(SliderSample::File {
                path: "synth.wav".into(),
                volume: 0.8,
            }),
            whistle_sample: Some(SliderSample::File {
                path: "synth.wav".into(),
                volume: 0.6,
            }),
        });
        diff.overrides.push(Override::SliderBody {
            slider_time: 6000,
            sample_set: SampleSet::Auto,
            whistle: false,
            slide: Some(SliderSample::File {
                path: "synth.wav".into(),
                volume: 1.0,
            }),
            whistle_sample: None,
        });
        project.diffs.push(diff);

        let mut library = SampleLibrary::new(&root, None);
        let first = plan(&project, &root, &mut library);
        assert!(first.problems.is_empty(), "{:?}", first.problems);

        // Verify indices: slider at 2000 and normal slider at 4000 MUST get distinct indices
        // so synth.wav never leaks onto the 4000 slider.
        let doc = OsuDocument::parse(&first.diffs[0].updated);
        let tl = DiffTimeline::from_document(&doc).unwrap();
        let objs = doc.hit_objects().unwrap();
        let pts = doc.timing_points().unwrap();
        let slides = slider::slides_with_object(&tl, &objs, &pts, SampleSet::Soft);
        let idx_at = |obj: usize, sound: SliderSound| {
            slides
                .iter()
                .find(|&&(o, _, _, p)| o == obj && p.sound == sound)
                .map(|&(_, _, _, p)| p)
                .unwrap()
        };
        let s2000 = idx_at(1, SliderSound::Slide);
        let w2000 = idx_at(1, SliderSound::Whistle);
        let s4000 = idx_at(2, SliderSound::Slide);
        let s6000 = idx_at(3, SliderSound::Slide);
        assert_ne!(
            s2000.index, s4000.index,
            "custom slider must not leak onto normal slider"
        );
        assert_eq!(s2000.index, w2000.index);
        assert_ne!(
            s6000.index, 0,
            "empty-head overridden slider gets a custom index"
        );
        assert_eq!(
            s6000.volume, 100,
            "empty-head slider keeps active greenline volume"
        );
        // Mid-slider SV greenline at 2250 inherited slider 2000's custom index.
        let sv = pts.iter().find(|p| (p.time - 2250.0).abs() < 0.1).unwrap();
        assert_eq!(sv.sample_index, s2000.index);
        assert!((sv.beat_length - (-50.0)).abs() < 1e-6, "SV preserved");

        // Circle at 1000 shares an index with either the 2000 or 4000 slider (total edge
        // indices <= 3, not 4).
        assert!(
            first.schema.len() <= 3,
            "circle still shares index: {:?}",
            first.schema
        );

        // Execute, then clear the 2000 override and re-export: stale slider files go away
        // and the mid-slider SV greenline restores its original index.
        execute(&first, &root).unwrap();
        project.schema = first.schema.clone();
        project.diffs[0].overrides.clear();
        let second = plan(&project, &root, &mut library);
        assert!(second.problems.is_empty(), "{:?}", second.problems);
        assert!(
            second
                .samples
                .iter()
                .all(|s| !s.name.contains("-sliderslide") && !s.name.contains("-sliderwhistle")),
            "custom slider samples cleared: {:?}",
            second.samples.iter().map(|s| &s.name).collect::<Vec<_>>()
        );
        assert!(
            second.stale.iter().any(|s| s.contains("-sliderslide")),
            "previous sliderslide marked stale: {:?}",
            second.stale
        );
        let doc2 = OsuDocument::parse(&second.diffs[0].updated);
        let pts2 = doc2.timing_points().unwrap();
        let sv2 = pts2.iter().find(|p| (p.time - 2250.0).abs() < 0.1).unwrap();
        assert_eq!(
            sv2.sample_index, 0,
            "mid-slider greenline restored on re-export"
        );
    }

    #[test]
    fn auto_set_custom_slider_propagates_and_restores_mid_slider_sample_set() {
        // Head is Soft (from [TimingPoints] at 0), mid-slider SV greenline at 2250 switches
        // sample_set to Normal (1). Empty tail at 3000 and circle at 3500 follow it.
        let map = "osu file format v14\n\n[General]\nSampleSet: Soft\n\n[Difficulty]\nSliderMultiplier: 1\nSliderTickRate: 1\n\n[TimingPoints]\n0,500,4,2,0,70,1,0\n2250,-50,4,1,0,70,0,0\n\n[HitObjects]\n256,192,2000,2,0,L|456:192,1,200,0|0,0:0|0:0,0:0:0:0:\n256,192,3500,1,0,0:0:0:0:\n";
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().to_path_buf();
        let mapset = root.join("mapset");
        fs::create_dir_all(&mapset).unwrap();
        fs::write(mapset.join("Hard.osu"), map).unwrap();
        fs::write(root.join("synth.wav"), encode_pcm16(&tone())).unwrap();

        let mut project = Project::new("test", &mapset);
        let mut diff = DiffProfile::new("Hard.osu", "Hard");
        diff.overrides.push(Override::SliderBody {
            slider_time: 2000,
            sample_set: SampleSet::Auto,
            whistle: false,
            slide: Some(SliderSample::File {
                path: "synth.wav".into(),
                volume: 1.0,
            }),
            whistle_sample: None,
        });
        project.diffs.push(diff);

        let mut library = SampleLibrary::new(&root, None);
        let first = plan(&project, &root, &mut library);
        assert!(first.problems.is_empty(), "{:?}", first.problems);

        let doc = OsuDocument::parse(&first.diffs[0].updated);
        let tl = DiffTimeline::from_document(&doc).unwrap();
        let objs = doc.hit_objects().unwrap();
        let pts = doc.timing_points().unwrap();
        let slides = slider::slides_with_object(&tl, &objs, &pts, SampleSet::Soft);
        let slider_spans: Vec<_> = slides
            .iter()
            .filter(|&&(o, start, _, _)| o == 0 && start < 2995)
            .collect();
        assert_eq!(
            slider_spans.len(),
            1,
            "custom slider stays one seamless span across mid-slider SV: {slider_spans:?}"
        );
        assert_eq!(slider_spans[0].1, 2000);
        assert_eq!(slider_spans[0].2, 2995);
        assert_eq!(slider_spans[0].3.set, SampleSet::Soft);
        let sv = pts.iter().find(|p| (p.time - 2250.0).abs() < 0.1).unwrap();
        assert_eq!(sv.sample_set, SampleSet::Soft);
        assert_eq!(sv.sample_index, slider_spans[0].3.index);
        assert!((sv.beat_length - (-50.0)).abs() < 1e-6);
        // Empty slider tail and post-slider circle still resolve to Normal.
        let edges = edge_sounds(&tl, &objs, &pts, SampleSet::Soft);
        assert_eq!(edges[1][0].set, SampleSet::Normal);
        assert_eq!(edges[2][0].set, SampleSet::Normal);

        // Execute, clear override, and re-export: mid-slider SV restores Normal + index 0.
        execute(&first, &root).unwrap();
        project.schema = first.schema.clone();
        project.diffs[0].overrides.clear();
        let second = plan(&project, &root, &mut library);
        assert!(second.problems.is_empty(), "{:?}", second.problems);
        let doc2 = OsuDocument::parse(&second.diffs[0].updated);
        let pts2 = doc2.timing_points().unwrap();
        let sv2 = pts2.iter().find(|p| (p.time - 2250.0).abs() < 0.1).unwrap();
        assert_eq!(sv2.sample_set, SampleSet::Normal);
        assert_eq!(sv2.sample_index, 0);
    }

    #[test]
    fn custom_slider_body_handles_zero_ms_redlines_tail_fuzz_ticks_short_and_skin_override() {
        // Exercises six tricky custom-slider edge cases in one map:
        // 1. Slider at 0 ms before the first timing point (at 100 ms, Soft) with a Drum head hit.
        // 2. Slider at 1000..2000 crossing an uninherited BPM redline at 1500 ms.
        // 3. Slider at 3000..4000 with an SV greenline at 3996.5 (tail - 3.5 ms) and another
        //    slider at 5000..6000 with an existing tail greenline at 5998.5 (tail - 1.5 ms).
        // 4. Slider at 7000..8000 carrying both a custom body and a custom tick at 7500 ms.
        // 5. Short 5 ms slider at 9000..9005 (length 1 px at SM=1, beat=500 -> 5 ms).
        // 6. Slider at 10000..11000 overriding project Silent default back to SkinDefault.
        let map = "\
osu file format v14

[General]
SampleSet: Soft

[Difficulty]
SliderMultiplier: 1
SliderTickRate: 1

[TimingPoints]
100,500,4,2,0,70,1,0
1500,500,4,1,0,70,1,0
3996.5,-50,4,2,0,70,0,0
5998.5,-50,4,2,0,70,0,0

[HitObjects]
256,192,0,2,0,L|356:192,1,10,0|0,0:0|0:0,0:0:0:0:
256,192,1000,2,0,L|456:192,1,200,0|0,0:0|0:0,0:0:0:0:
256,192,3000,2,0,L|456:192,1,200,0|0,0:0|0:0,0:0:0:0:
256,192,5000,2,0,L|456:192,1,200,0|0,0:0|0:0,0:0:0:0:
256,192,7000,2,0,L|456:192,1,200,0|0,0:0|0:0,0:0:0:0:
256,192,9000,2,0,L|257:192,1,1,0|0,0:0|0:0,0:0:0:0:
256,192,10000,2,0,L|456:192,1,200,0|0,0:0|0:0,0:0:0:0:
256,192,12000,1,0,0:0:0:0:
";
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().to_path_buf();
        let mapset = root.join("mapset");
        fs::create_dir_all(&mapset).unwrap();
        fs::write(mapset.join("Hard.osu"), map).unwrap();
        fs::write(root.join("kick.wav"), encode_pcm16(&tone())).unwrap();
        fs::write(root.join("slide.wav"), encode_pcm16(&tone())).unwrap();

        let mut project = Project::new("test", &mapset);
        project.export.slider_samples.slide.all = SliderSample::Silent;

        let mut ch = Channel::new(0, "DrumKick", SampleSet::Drum, Hitsound::Normal);
        ch.sample = SampleSource::File {
            path: "kick.wav".into(),
        };
        // Hits the 0 ms slider head (Drum normal vs Soft mapset set), the 7500 ms slider tick,
        // and the 6000 ms slider tail (editing 5998.5 in place via 2 ms fuzziness).
        ch.events = vec![0, 6000, 7500];
        project.add_channel(ch);

        let mut diff = DiffProfile::new("Hard.osu", "Hard");
        let custom_slide = SliderSample::File {
            path: "slide.wav".into(),
            volume: 1.0,
        };
        for t in [0, 1000, 3000, 5000, 7000, 9000] {
            diff.overrides.push(Override::SliderBody {
                slider_time: t,
                sample_set: SampleSet::Auto,
                whistle: false,
                slide: Some(custom_slide.clone()),
                whistle_sample: None,
            });
        }
        diff.overrides.push(Override::SliderBody {
            slider_time: 10000,
            sample_set: SampleSet::Auto,
            whistle: false,
            slide: Some(SliderSample::SkinDefault),
            whistle_sample: None,
        });
        project.diffs.push(diff);

        let mut library = SampleLibrary::new(&root, None);
        let first = plan(&project, &root, &mut library);
        assert!(first.problems.is_empty(), "{:?}", first.problems);

        // Mid-slider redline at 1500 kept uninherited=true and BPM=500 while adopting custom index.
        let doc = OsuDocument::parse(&first.diffs[0].updated);
        let pts = doc.timing_points().unwrap();
        let red = pts.iter().find(|p| (p.time - 1500.0).abs() < 0.1).unwrap();
        assert!(red.uninherited);
        assert!((red.beat_length - 500.0).abs() < 1e-6);
        assert_ne!(red.sample_index, 0);

        // Execute, clear overrides, re-export: mid-slider redline restores index 0 and Normal set.
        execute(&first, &root).unwrap();
        project.schema = first.schema.clone();
        project.diffs[0].overrides.clear();
        let second = plan(&project, &root, &mut library);
        assert!(second.problems.is_empty(), "{:?}", second.problems);
        let doc2 = OsuDocument::parse(&second.diffs[0].updated);
        let pts2 = doc2.timing_points().unwrap();
        let red2 = pts2.iter().find(|p| (p.time - 1500.0).abs() < 0.1).unwrap();
        assert_eq!(red2.sample_index, 0);
        assert_eq!(red2.sample_set, SampleSet::Normal);
    }

    #[test]
    fn keysound_paths_are_read_with_either_separator() {
        // D-165: a project saved on Windows stores `samples\kits\…`.
        for path in [
            r"samples\kits\Piano\C4.wav",
            "samples/kits/Piano/C4.wav",
            r"samples\rendered\0123456789abcdef\b0.wav",
            r".\samples/kits\Piano\C4.wav",
        ] {
            assert!(is_keysound(Path::new(path)), "{path}");
        }
        for path in [r"samples\kick.wav", "kick.wav", r"stems\kits\x.wav", ""] {
            assert!(!is_keysound(Path::new(path)), "{path}");
        }
    }
}
