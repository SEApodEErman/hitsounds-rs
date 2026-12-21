//! A hitsound import waiting in its tab (D-135 to D-139, design.md §13).
//!
//! [`PendingHitsounds::new`] reads one difficulty, decodes the files its edges play,
//! takes the merges apart (`hs_audio::unmix`) and plans one channel per part
//! (`hs_core::import::plan`). The session then shows the project as if imported, as
//! it does for a MIDI import (D-109 (3)), so the planned channels play as ghosts.
//! Committing is one `Batch` edit.

use crate::midi_import::ColourFor;
use hs_audio::{AudioBuffer, decode_bytes, decode_file, pitch, unmix};
use hs_core::import::overrides::{self, OverridesPlan};
use hs_core::import::plan::{
    self, CheckContext, Choices, Composition, DetectedPitch, PartKey, PartSound, Plan, RackEntry,
    Row, RowKey,
};
use hs_core::import::source::{self, Folder, SliderBodies, SlotSample, SourceDiff};
use hs_core::instrument::{InstrumentSource, Kit, KitVariant, MiddleC, VariantRule};
use hs_core::packing::SliderSound;
use hs_core::{
    ChannelId, ChannelKind, ChannelProps, Curve, Edit, Ms, Override, Project, SampleSource,
    SliderSample, VolumePoint,
};
use osu_format::{OsuDocument, SampleSet};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// Where a row's hits go (design.md §13.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    New,
    Existing(ChannelId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Landed {
    Row {
        index: usize,
        id: ChannelId,
        new: bool,
    },
    Instrument {
        index: usize,
        id: ChannelId,
    },
}

/// A change made in the import tab.
#[derive(Debug, Clone, PartialEq)]
pub enum HsChange {
    /// Put a part on another home set.
    Home {
        part: PartKey,
        set: SampleSet,
    },
    /// Merge a part into another (two parts that are really one sound), or undo that
    /// with `None`.
    Merge {
        part: PartKey,
        into: Option<PartKey>,
    },
    Skip {
        row: RowKey,
        skip: bool,
    },
    /// Move a row to this place in the rack order.
    Move {
        row: RowKey,
        to: usize,
    },
    Target {
        row: RowKey,
        target: Target,
    },
    /// Rename a row before importing.
    Rename {
        row: RowKey,
        name: String,
    },
    /// Set a row's channel volume before importing (linear 0.05..=1.0).
    Volume {
        row: RowKey,
        volume: f32,
    },
    /// Reorder reused existing channels alongside new channels to match the planned
    /// rack priority.
    ReorderExisting(bool),
    /// Include or exclude another difficulty of the mapset as per-diff overrides.
    OverrideDiff {
        file: String,
        include: bool,
    },
    /// Replace the project's hit volume curve with the difficulty's greenlines.
    ReplaceVolume(bool),
    /// Import custom slider body sounds (slides, whistles and uniform ticks, D-148).
    ImportSliderBodies(bool),
    /// Fold detected pitched keysounds into instrument channels (piano roll).
    GroupKeysounds(bool),
    /// Skip or include a folded keysound instrument channel.
    SkipInstrument {
        id: usize,
        skip: bool,
    },
    /// Rename a folded keysound instrument channel before importing.
    RenameInstrument {
        id: usize,
        name: String,
    },
    /// Change a folded keysound instrument channel's sample set.
    InstrumentSet {
        id: usize,
        set: SampleSet,
    },
    /// Set a folded keysound instrument channel's volume before importing (linear 0.05..=1.0).
    InstrumentVolume {
        id: usize,
        volume: f32,
    },
    /// Move any entry (sample row or folded instrument) by `delta` steps in unified rack order.
    MoveRackEntry {
        entry: RackEntry,
        delta: isize,
    },
    /// Unfold one folded keysound instrument back into individual sample rows.
    UnfoldInstrument(usize),
    /// The split's thresholds (§13.3); the files are analysed again.
    Settings(unmix::Settings),
}

/// A mixed file and the parts it was split into, for the tab's Mixes section.
#[derive(Debug, Clone, PartialEq)]
pub struct MixInfo {
    pub file: String,
    /// (audio part, gain against the part's reference).
    pub parts: Vec<(usize, f32)>,
    /// The share of its energy the parts left over.
    pub residual: f32,
}

#[derive(Debug, Clone)]
pub struct PendingHitsounds {
    /// The `.osu` imported from (canonicalized when possible).
    pub path: PathBuf,
    /// Its folder, where the sample files are read from.
    pub dir: PathBuf,
    pub source: SourceDiff,
    /// Each readable file name and its decoded buffer's index; byte-identical files
    /// share one (keyed by SHA-256 digest so raw file bytes aren't retained in RAM).
    file_index: BTreeMap<String, usize>,
    /// Where each decoded file was read from (usually `self.dir`, or another diff's
    /// folder when an override diff came from the open mapset).
    file_dirs: BTreeMap<String, PathBuf>,
    by_hash: HashMap<[u8; 32], usize>,
    buffers: Vec<AudioBuffer>,
    /// Files that couldn't be read: they play nothing in the import.
    pub unreadable: Vec<String>,
    pub analysis: unmix::Analysis,
    pub settings: unmix::Settings,
    pub comp: Composition,
    pub choices: Choices,
    pub targets: BTreeMap<RowKey, Target>,
    /// The open project's channels each part sounds like (design.md §13.4).
    matches: BTreeMap<PartSound, Vec<ChannelId>>,
    /// Baseline display names of parts (kept even after a part is merged away).
    part_labels: BTreeMap<PartKey, String>,
    pub replace_volume: bool,
    /// Import custom slider body sounds onto matching project diffs (D-148).
    pub import_slider_bodies: bool,
    /// True when the imported source difficulty exists in the open project's `diffs`.
    pub source_in_project: bool,
    /// Reorder reused existing channels to follow the planned rack order.
    pub reorder_existing: bool,
    /// True when reused existing channels sit out of planned priority order.
    pub existing_order_conflict: bool,
    /// Extra difficulties decoded for per-diff overrides, keyed by `.osu` filename.
    extra_sources: BTreeMap<String, SourceDiff>,
    /// Extra difficulties currently selected to import as per-diff overrides.
    pub override_diffs: BTreeSet<String>,
    /// Planned per-diff overrides and diff-only channels.
    pub overrides: OverridesPlan,
    pub plan: Plan,
    /// Folder and decoded preview buffers for custom slider body/tick files (kept
    /// separate from `buffers` so `unmix::analyse` never touches them, D-148).
    slider_file_dirs: BTreeMap<String, PathBuf>,
    slider_buffers: BTreeMap<String, AudioBuffer>,
    /// Where each mapset file was copied into the project's `samples/` (D-45).
    /// Populated only at commit time so Cancel leaves no orphan files on disk.
    pub copies: BTreeMap<String, PathBuf>,
    /// Files whose copy failed; their channels play the skin's sound.
    pub copy_failed: Vec<String>,
    /// Lowercased kit folder names already present on disk (`samples/kits/`) or in undo
    /// history so committing never overwrites a deleted/undone kit (D-192).
    pub reserved_kit_names: BTreeSet<String>,
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Lowercased directory names already present under `<root>/samples/kits/` so importing
/// a new keysound kit never overwrites an existing or undone kit folder (D-192).
pub(crate) fn existing_kit_names_on_disk(root: &Path) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    let kits_dir = root.join("samples").join("kits");
    let Ok(entries) = std::fs::read_dir(&kits_dir) else {
        return names;
    };
    for entry in entries.flatten() {
        if let Some(name) = entry.file_name().to_str() {
            names.insert(name.to_ascii_lowercase());
        }
    }
    names
}

/// Reads a difficulty and the folder it sits in.
pub fn read_source(path: &Path) -> Result<(SourceDiff, PathBuf), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let doc = OsuDocument::parse(&text);
    if doc.format_version().is_none() {
        return Err(format!(
            "{} has no osu! file format header.",
            file_name(path)
        ));
    }
    let dir = path
        .parent()
        .ok_or("The difficulty has no parent folder.")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let mut files = Vec::new();
    for entry in std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        if let Ok(meta) = entry.metadata()
            && meta.is_file()
            && let Ok(name) = entry.file_name().into_string()
        {
            files.push((name, meta.len()));
        }
    }
    let source = source::read(&doc, &Folder::new(files)).map_err(|e| e.to_string())?;
    Ok((source, dir))
}

fn source_file_names(source: &SourceDiff) -> Vec<String> {
    let mut names: Vec<String> = source
        .edges
        .iter()
        .flat_map(|e| &e.slots)
        .filter_map(|s| match &s.sample {
            SlotSample::File(name) => Some(name.clone()),
            _ => None,
        })
        .collect();
    names.sort();
    names.dedup();
    names
}

impl PendingHitsounds {
    /// Reads `path`, splits its files and plans the import into `project`. `readable`
    /// says whether a project path may be opened (D-127).
    pub fn new(
        path: &Path,
        project: &Project,
        root: &Path,
        readable: &dyn Fn(&Path) -> bool,
    ) -> Result<Self, String> {
        let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let (source, dir) = read_source(&canonical)?;
        let mut pending = Self {
            path: canonical,
            dir,
            source,
            file_index: BTreeMap::new(),
            file_dirs: BTreeMap::new(),
            by_hash: HashMap::new(),
            buffers: Vec::new(),
            unreadable: Vec::new(),
            comp: Composition::default(),
            analysis: unmix::Analysis {
                files: Vec::new(),
                sounds: Vec::new(),
            },
            settings: unmix::Settings::default(),
            choices: Choices::default(),
            targets: BTreeMap::new(),
            matches: BTreeMap::new(),
            part_labels: BTreeMap::new(),
            replace_volume: project.volume.is_empty(),
            import_slider_bodies: true,
            source_in_project: false,
            reorder_existing: false,
            existing_order_conflict: false,
            extra_sources: BTreeMap::new(),
            override_diffs: BTreeSet::new(),
            overrides: OverridesPlan::default(),
            plan: Plan {
                rows: Vec::new(),
                instruments: Vec::new(),
                detected_keysounds: 0,
                overflow_keysounds: 0,
                broken: Vec::new(),
                check: None,
            },
            slider_file_dirs: BTreeMap::new(),
            slider_buffers: BTreeMap::new(),
            copies: BTreeMap::new(),
            copy_failed: Vec::new(),
            reserved_kit_names: existing_kit_names_on_disk(root),
        };
        let names = source_file_names(&pending.source);
        let dir = pending.dir.clone();
        pending.decode_names_in(&dir, names);
        let slider_files = pending.source.bodies.custom_files.clone();
        pending.decode_slider_files_in(&dir, &slider_files);
        pending.analysis =
            unmix::analyse(&pending.buffers, &pending.settings).map_err(|e| e.to_string())?;
        pending.split();
        pending.match_channels(project, root, readable);
        pending.run(project);
        Ok(pending)
    }

    pub fn file_name(&self) -> String {
        file_name(&self.path)
    }

    /// Full on-disk path where a decoded sample `file` lives.
    pub fn sample_path(&self, file: &str) -> PathBuf {
        self.file_dirs
            .get(file)
            .or_else(|| self.slider_file_dirs.get(file))
            .unwrap_or(&self.dir)
            .join(file)
    }

    /// Decodes custom slider body/tick files for preview without touching `self.buffers`
    /// so `unmix::analyse` never wastes work on sustained slider audio (D-148).
    fn decode_slider_files_in(&mut self, dir: &Path, names: &BTreeSet<String>) {
        for name in names {
            if self.slider_file_dirs.contains_key(name) {
                continue;
            }
            self.slider_file_dirs
                .insert(name.clone(), dir.to_path_buf());
            let file = dir.join(name);
            match decode_file(&file) {
                Ok(audio) => {
                    self.slider_buffers.insert(name.clone(), audio);
                }
                Err(_) => {
                    if !self.unreadable.contains(name) {
                        self.unreadable.push(name.clone());
                    }
                }
            }
        }
    }

    /// `(slider_bodies_to_import, distinct_custom_files)` across the source difficulty
    /// (when it belongs to the project) and any checked override difficulties (D-148).
    pub fn slider_body_counts(&self) -> (usize, usize) {
        let mut sliders = 0usize;
        let mut files: BTreeSet<&str> = BTreeSet::new();
        let source_file = self.file_name();
        if self.source_in_project {
            sliders += self.source.bodies.sliders.len();
            for f in &self.source.bodies.custom_files {
                files.insert(f.as_str());
            }
        } else if let Some(tick) = &self.source.bodies.tick_file {
            files.insert(tick.as_str());
        }
        for file in &self.override_diffs {
            if file == &source_file {
                continue;
            }
            if let Some(extra) = self.extra_sources.get(file) {
                sliders += extra.bodies.sliders.len();
                for f in &extra.bodies.custom_files {
                    files.insert(f.as_str());
                }
            }
        }
        (sliders, files.len())
    }

    /// Custom slider body count in a checked override difficulty `file` (D-148).
    pub fn diff_slider_body_count(&self, file: &str) -> usize {
        self.extra_sources
            .get(file)
            .map_or(0, |s| s.bodies.sliders.len())
    }

    /// Decodes any files in `names` not yet decoded from `dir`; returns true if any new
    /// buffer was added (requiring re-analysis). Reads, hashes and decodes in parallel so
    /// keysounded mapsets with hundreds of `.ogg` files don't stall on one core.
    fn decode_names_in(&mut self, dir: &Path, names: Vec<String>) -> bool {
        let pending: Vec<String> = names
            .into_iter()
            .filter(|name| !self.file_index.contains_key(name) && !self.unreadable.contains(name))
            .collect();
        if pending.is_empty() {
            return false;
        }
        enum Decoded {
            Ok { hash: [u8; 32], audio: AudioBuffer },
            Err,
        }
        let decode_one = |name: &str| -> Decoded {
            let file = dir.join(name);
            let Ok(bytes) = std::fs::read(&file) else {
                return Decoded::Err;
            };
            let hash: [u8; 32] = Sha256::digest(&bytes).into();
            let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("");
            match decode_bytes(bytes, ext) {
                Ok(audio) => Decoded::Ok { hash, audio },
                Err(_) => Decoded::Err,
            }
        };
        let threads = if pending.len() < 8 {
            1
        } else {
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1)
                .min(pending.len())
        };
        let results: Vec<(String, Decoded)> = if threads <= 1 {
            pending
                .into_iter()
                .map(|name| {
                    let res = decode_one(&name);
                    (name, res)
                })
                .collect()
        } else {
            let chunk = pending.len().div_ceil(threads);
            let mut out: Vec<Option<(String, Decoded)>> =
                (0..pending.len()).map(|_| None).collect();
            std::thread::scope(|s| {
                let mut handles = Vec::new();
                for (idx, slice) in pending.chunks(chunk).enumerate() {
                    let offset = idx * chunk;
                    handles.push(s.spawn(move || {
                        slice
                            .iter()
                            .enumerate()
                            .map(|(k, name)| (offset + k, name.clone(), decode_one(name)))
                            .collect::<Vec<_>>()
                    }));
                }
                for h in handles {
                    for (i, name, res) in h.join().expect("decode worker") {
                        out[i] = Some((name, res));
                    }
                }
            });
            out.into_iter().map(Option::unwrap).collect()
        };
        let mut added = false;
        for (name, res) in results {
            match res {
                Decoded::Ok { hash, audio } => {
                    if let Some(&i) = self.by_hash.get(&hash) {
                        self.file_index.insert(name.clone(), i);
                        self.file_dirs.insert(name, dir.to_path_buf());
                    } else {
                        self.by_hash.insert(hash, self.buffers.len());
                        self.file_index.insert(name.clone(), self.buffers.len());
                        self.file_dirs.insert(name, dir.to_path_buf());
                        self.buffers.push(audio);
                        added = true;
                    }
                }
                Decoded::Err => self.unreadable.push(name),
            }
        }
        added
    }

    /// Display name for a part, even after it was merged into another part or folded into
    /// a keysound piano-roll instrument.
    pub fn part_label(&self, part: PartKey) -> String {
        for inst in &self.plan.instruments {
            if let Some((&midi_key, _)) = inst.keys.iter().find(|(_, (_, pk))| *pk == part) {
                let note = hs_core::kit::note_name(midi_key, Some(MiddleC::C4));
                return format!("{} ({note})", inst.name);
            }
        }
        if let Some(row) = self.plan.rows.iter().find(|r| r.key.part == part) {
            return row.name.clone();
        }
        if let Some(label) = self.part_labels.get(&part) {
            return label.clone();
        }
        match part.sound {
            PartSound::Audio(p) => self
                .part_file(p)
                .map(|f| f.rsplit_once('.').map_or(f, |(s, _)| s).to_owned())
                .unwrap_or_else(|| format!("part {}", p + 1)),
            PartSound::Skin(set) => format!(
                "{} (skin)",
                osu_format::sample::sample_file_stem(set, part.hitsound, 1).unwrap_or_default()
            ),
        }
    }

    /// Display name of the final active row a merged part resolves to.
    pub fn merge_target_label(&self, mut target: PartKey) -> String {
        for _ in 0..8 {
            match self.choices.merged.get(&target) {
                Some(&next) if next != target => target = next,
                _ => break,
            }
        }
        self.part_label(target)
    }

    /// The composition of every file from the analysis, plus monophonic pitch detection
    /// on every part so keysounds can fold into piano-roll instrument channels.
    fn split(&mut self) {
        let part_indices: Vec<usize> = self
            .analysis
            .sounds
            .iter()
            .enumerate()
            .filter(|(_, s)| s.is_part())
            .map(|(i, _)| i)
            .collect();
        let threads = if part_indices.len() < 8 {
            1
        } else {
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1)
                .min(part_indices.len())
        };
        let detected: Vec<(usize, DetectedPitch)> = if threads <= 1 {
            part_indices
                .into_iter()
                .filter_map(|i| {
                    let buf = &self.buffers[self.analysis.sounds[i].reference];
                    let p = pitch::detect(buf)?;
                    Some((
                        i,
                        DetectedPitch {
                            key: p.key,
                            confidence: p.confidence,
                            duration_ms: p.duration_ms,
                        },
                    ))
                })
                .collect()
        } else {
            let chunk = part_indices.len().div_ceil(threads);
            let buffers = &self.buffers;
            let sounds = &self.analysis.sounds;
            let mut out = Vec::new();
            std::thread::scope(|s| {
                let mut handles = Vec::new();
                for slice in part_indices.chunks(chunk) {
                    handles.push(s.spawn(move || {
                        slice
                            .iter()
                            .filter_map(|&i| {
                                let p = pitch::detect(&buffers[sounds[i].reference])?;
                                Some((
                                    i,
                                    DetectedPitch {
                                        key: p.key,
                                        confidence: p.confidence,
                                        duration_ms: p.duration_ms,
                                    },
                                ))
                            })
                            .collect::<Vec<_>>()
                    }));
                }
                for h in handles {
                    out.extend(h.join().expect("pitch detect worker"));
                }
            });
            out
        };
        self.comp = Composition {
            files: self
                .file_index
                .iter()
                .map(|(name, &i)| (name.clone(), self.analysis.composition(i)))
                .filter(|(_, c)| !c.is_empty())
                .collect(),
            unresolved: self
                .analysis
                .sounds
                .iter()
                .enumerate()
                .filter(|(_, s)| matches!(s.kind, unmix::SoundKind::Unresolved { .. }))
                .map(|(i, _)| i)
                .collect(),
            pitches: detected.into_iter().collect(),
        };
    }

    /// Finds the project's sample channels whose sample is one of the parts, by the
    /// same test the split groups copies with, and its skin channels by slot.
    fn match_channels(&mut self, project: &Project, root: &Path, readable: &dyn Fn(&Path) -> bool) {
        self.matches.clear();
        for channel in project
            .channels
            .iter()
            .filter(|c| c.kind == ChannelKind::Sample)
        {
            match &channel.sample {
                SampleSource::SkinDefault => {
                    self.matches
                        .entry(PartSound::Skin(channel.sample_set))
                        .or_default()
                        .push(channel.id);
                }
                SampleSource::File { path } => {
                    let path = hs_core::paths::join_stored(root, path);
                    if !readable(&path) {
                        continue;
                    }
                    let Ok(audio) = decode_file(&path) else {
                        continue;
                    };
                    for (s, sound) in self
                        .analysis
                        .sounds
                        .iter()
                        .enumerate()
                        .filter(|(_, s)| s.is_part())
                    {
                        if let Ok(Some(_)) = unmix::same_sound(
                            &audio,
                            &self.buffers[sound.reference],
                            &self.settings,
                        ) {
                            self.matches
                                .entry(PartSound::Audio(s))
                                .or_default()
                                .push(channel.id);
                        }
                    }
                }
            }
        }
    }

    /// Plans again with the current choices against `project` (for honest open-project
    /// checking and per-diff overrides).
    pub fn run(&mut self, project: &Project) {
        self.source_in_project = project.diff(&self.file_name()).is_some();
        let initial = plan::plan(&self.source, &self.comp, &self.choices);
        let mut existing: BTreeMap<RowKey, ChannelId> = BTreeMap::new();
        let mut channel_parts: BTreeMap<ChannelId, PartKey> = BTreeMap::new();
        for row in initial.rows.iter().filter(|r| !r.skipped) {
            if let Target::Existing(id) = self.target(row, project) {
                existing.insert(row.key, id);
                channel_parts.entry(id).or_insert(row.key.part);
            }
        }
        for (&sound, ids) in &self.matches {
            for &id in ids {
                if let Some(ch) = project.channel(id) {
                    channel_parts.entry(id).or_insert(PartKey {
                        sound,
                        hitsound: ch.hitsound,
                    });
                }
            }
        }
        let ctx = CheckContext {
            project,
            existing,
            reorder_existing: self.reorder_existing,
            channel_parts,
        };
        self.plan = plan::plan_with_context(&self.source, &self.comp, &self.choices, Some(&ctx));
        for row in &self.plan.rows {
            self.part_labels
                .entry(row.key.part)
                .or_insert_with(|| row.name.clone());
        }

        // Detect whether keeping reused existing channels in place inverts planned priority.
        let mut post_ids: Vec<ChannelId> = project.channels.iter().map(|c| c.id).collect();
        let landing = self.unified_landing(project);
        let mut has_reused = false;
        let mut planned_ids = Vec::with_capacity(landing.len());
        for item in &landing {
            let (id, new) = match *item {
                Landed::Row { id, new, .. } => (id, new),
                Landed::Instrument { id, .. } => (id, true),
            };
            if new {
                post_ids.push(id);
            } else {
                has_reused = true;
            }
            planned_ids.push(id);
        }
        let pos_of = |id: ChannelId| post_ids.iter().position(|&c| c == id).unwrap_or(usize::MAX);
        self.existing_order_conflict =
            has_reused && planned_ids.windows(2).any(|w| pos_of(w[0]) > pos_of(w[1]));

        // Compute minimal per-diff overrides for checked extra difficulties.
        let base_volume = if self.replace_volume {
            &self.source.volume
        } else {
            &project.volume
        };
        let extras: Vec<(String, &SourceDiff)> = self
            .override_diffs
            .iter()
            .filter_map(|file| self.extra_sources.get(file).map(|s| (file.clone(), s)))
            .collect();
        self.overrides = overrides::plan_overrides(
            &self.plan.rows,
            &self.plan.instruments,
            base_volume,
            &extras,
            &self.comp,
            &self.choices,
            |file| project.diff(file).map_or(5.0, |d| d.match_leniency_ms),
        );
    }

    /// Where a row's hits go: the user's choice, else the first existing channel on
    /// the row's slot that sounds like it, else a new channel (design.md §13.4).
    pub fn target(&self, row: &Row, project: &Project) -> Target {
        let fits = |id: ChannelId| {
            project.channel(id).is_some_and(|c| {
                c.kind == ChannelKind::Sample
                    && c.sample_set == row.set
                    && c.hitsound == row.key.part.hitsound
            })
        };
        match self.targets.get(&row.key) {
            Some(&Target::Existing(id))
                if project
                    .channel(id)
                    .is_some_and(|c| c.kind == ChannelKind::Sample) =>
            {
                Target::Existing(id)
            }
            Some(Target::New) => Target::New,
            _ => self
                .matches
                .get(&row.key.part.sound)
                .and_then(|ids| ids.iter().copied().find(|&id| fits(id)))
                .map_or(Target::New, Target::Existing),
        }
    }

    pub fn change(
        &mut self,
        change: HsChange,
        project: &Project,
        root: &Path,
        readable: &dyn Fn(&Path) -> bool,
    ) -> Result<(), String> {
        match change {
            HsChange::Home { part, set } => {
                if set == SampleSet::Auto {
                    return Err("A channel needs a sample set.".into());
                }
                self.choices.homes.insert(part, set);
                self.choices.rack_order = None;
            }
            HsChange::Merge {
                part,
                into: Some(into),
            } if into != part => {
                if part.hitsound != into.hitsound {
                    return Err("Parts can only merge within the same hitsound type.".into());
                }
                // Reject merge cycles (`A -> B -> ... -> A`).
                let mut cur = into;
                for _ in 0..=self.choices.merged.len() {
                    if cur == part {
                        return Err("Those parts already merge into each other.".into());
                    }
                    match self.choices.merged.get(&cur) {
                        Some(&next) => cur = next,
                        None => break,
                    }
                }
                self.choices.merged.insert(part, into);
                self.choices.rack_order = None;
            }
            HsChange::Merge { part, .. } => {
                self.choices.merged.remove(&part);
                self.choices.rack_order = None;
            }
            HsChange::Skip { row, skip } => {
                if skip {
                    self.choices.skipped.insert(row);
                } else {
                    self.choices.skipped.remove(&row);
                }
            }
            HsChange::Move { row, to } => {
                let mut order: Vec<RowKey> = self.plan.rows.iter().map(|r| r.key).collect();
                let from = order
                    .iter()
                    .position(|k| *k == row)
                    .ok_or("That row is gone.")?;
                let key = order.remove(from);
                order.insert(to.min(order.len()), key);
                self.choices.order = Some(order);
                self.choices.rack_order = None;
            }
            HsChange::MoveRackEntry { entry, delta } => {
                let mut order = self.plan.rack_entries();
                let from = order
                    .iter()
                    .position(|&e| e == entry)
                    .ok_or("That row is gone.")?;
                let to = (from as isize + delta).clamp(0, order.len().saturating_sub(1) as isize)
                    as usize;
                let item = order.remove(from);
                order.insert(to, item);
                self.choices.rack_order = Some(order);
            }
            HsChange::UnfoldInstrument(id) => {
                let last_folded = self.plan.instruments.len() <= 1
                    && self.plan.instruments.iter().all(|i| i.id == id);
                if last_folded {
                    self.choices.group_keysounds = false;
                    self.choices.unfolded_instruments.clear();
                } else {
                    self.choices.unfolded_instruments.insert(id);
                }
                self.choices.rack_order = None;
            }
            HsChange::Target { row, target } => {
                self.targets.insert(row, target);
            }
            HsChange::Rename { row, name } => {
                if name.trim().is_empty() {
                    self.choices.names.remove(&row);
                } else {
                    self.choices.names.insert(row, name);
                }
            }
            HsChange::Volume { row, volume } => {
                self.choices.volumes.insert(row, volume.clamp(0.05, 1.0));
            }
            HsChange::ReorderExisting(on) => self.reorder_existing = on,
            HsChange::OverrideDiff { file, include } => {
                if include {
                    if !hs_core::paths::is_plain_name(&file) {
                        return Err("That difficulty file name isn't a plain file name.".into());
                    }
                    if !self.extra_sources.contains_key(&file) {
                        let candidate = project.mapset_dir.join(&file);
                        let path = if readable(&candidate) && candidate.exists() {
                            candidate
                        } else {
                            self.dir.join(&file)
                        };
                        if !readable(&path) {
                            return Err(hs_core::paths::untrusted_message(&path));
                        }
                        let (extra, extra_dir) = read_source(&path)?;
                        let names = source_file_names(&extra);
                        let saved_file_index = self.file_index.clone();
                        let saved_file_dirs = self.file_dirs.clone();
                        let saved_by_hash = self.by_hash.clone();
                        let saved_buffers_len = self.buffers.len();
                        let saved_unreadable = self.unreadable.clone();
                        if self.decode_names_in(&extra_dir, names) {
                            match unmix::analyse(&self.buffers, &self.settings) {
                                Ok(analysis) => {
                                    self.analysis = analysis;
                                    self.choices = Choices::default();
                                    self.targets.clear();
                                    self.part_labels.clear();
                                    self.split();
                                    self.match_channels(project, root, readable);
                                }
                                Err(e) => {
                                    self.file_index = saved_file_index;
                                    self.file_dirs = saved_file_dirs;
                                    self.by_hash = saved_by_hash;
                                    self.buffers.truncate(saved_buffers_len);
                                    self.unreadable = saved_unreadable;
                                    return Err(e.to_string());
                                }
                            }
                        }
                        let extra_slider_files = extra.bodies.custom_files.clone();
                        self.decode_slider_files_in(&extra_dir, &extra_slider_files);
                        self.extra_sources.insert(file.clone(), extra);
                    }
                    self.override_diffs.insert(file);
                } else {
                    self.override_diffs.remove(&file);
                }
            }
            HsChange::ReplaceVolume(on) => self.replace_volume = on,
            HsChange::ImportSliderBodies(on) => self.import_slider_bodies = on,
            HsChange::GroupKeysounds(on) => {
                self.choices.group_keysounds = on;
                if on {
                    self.choices.unfolded_instruments.clear();
                }
                self.choices.rack_order = None;
            }
            HsChange::SkipInstrument { id, skip } => {
                if skip {
                    self.choices.skipped_instruments.insert(id);
                } else {
                    self.choices.skipped_instruments.remove(&id);
                }
            }
            HsChange::RenameInstrument { id, name } => {
                if name.trim().is_empty() {
                    self.choices.instrument_names.remove(&id);
                } else {
                    self.choices.instrument_names.insert(id, name);
                }
            }
            HsChange::InstrumentSet { id, set } => {
                if set == SampleSet::Auto {
                    return Err("A channel needs a sample set.".into());
                }
                self.choices.instrument_sets.insert(id, set);
            }
            HsChange::InstrumentVolume { id, volume } => {
                self.choices
                    .instrument_volumes
                    .insert(id, volume.clamp(0.05, 1.0));
            }
            HsChange::Settings(settings) => {
                let analysis =
                    unmix::analyse(&self.buffers, &settings).map_err(|e| e.to_string())?;
                self.settings = settings;
                self.analysis = analysis;
                // Part numbers change with the split, so choices, labels and matches refresh.
                self.choices = Choices::default();
                self.targets.clear();
                self.part_labels.clear();
                self.split();
                self.match_channels(project, root, readable);
            }
        }
        self.run(project);
        Ok(())
    }

    /// The mapset files the planned channels (including diff-only override channels and
    /// custom slider bodies) play that aren't copied into the project yet.
    pub fn samples_to_copy(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .plan
            .rows
            .iter()
            .filter(|r| !r.skipped)
            .chain(self.overrides.extra_rows.iter())
            .filter_map(|r| r.sample.clone())
            .collect();
        if self.import_slider_bodies {
            let source_file = self.file_name();
            if self.source_in_project {
                out.extend(self.source.bodies.custom_files.iter().cloned());
            } else if let Some(tick) = &self.source.bodies.tick_file {
                out.push(tick.clone());
            }
            for file in &self.override_diffs {
                if file == &source_file {
                    continue;
                }
                if let Some(extra) = self.extra_sources.get(file) {
                    out.extend(extra.bodies.custom_files.iter().cloned());
                }
            }
        }
        out.retain(|f| {
            !self.copies.contains_key(f)
                && !self.copy_failed.contains(f)
                && !self.unreadable.contains(f)
        });
        out.sort();
        out.dedup();
        out
    }

    /// Builds the self-contained [`Kit`] descriptor for every non-skipped folded
    /// instrument channel in `self.plan.instruments`, guaranteeing unique kit folder names
    /// under `samples/kits/` relative to `project`, disk, and undo history.
    pub fn instrument_kits(&self, project: &Project) -> Vec<(usize, Kit)> {
        let mut used_names: BTreeSet<String> = self.reserved_kit_names.clone();
        for c in &project.channels {
            if let Some(InstrumentSource::Kit(k)) = &c.instrument {
                used_names.insert(k.name.to_ascii_lowercase());
            }
        }
        let mut out = Vec::new();
        for (idx, inst) in self.plan.instruments.iter().enumerate() {
            if inst.skipped {
                continue;
            }
            let base: String = inst
                .name
                .chars()
                .map(|c| {
                    if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                        '_'
                    } else {
                        c
                    }
                })
                .collect();
            let base = base.trim_end_matches(['.', ' ']).trim().to_owned();
            let base = if base.is_empty() || !hs_core::paths::is_plain_name(&base) {
                "Imported keysounds".to_owned()
            } else {
                base
            };
            let kit_name = (1..)
                .map(|n| {
                    if n == 1 {
                        base.clone()
                    } else {
                        format!("{base} ({n})")
                    }
                })
                .find(|n| !used_names.contains(&n.to_ascii_lowercase()))
                .expect("unused kit name");
            used_names.insert(kit_name.to_ascii_lowercase());
            let mut keys = BTreeMap::new();
            for (&midi_key, (src_file, _)) in &inst.keys {
                let ext = Path::new(src_file)
                    .extension()
                    .and_then(|e| e.to_str())
                    .filter(|e| !e.is_empty())
                    .unwrap_or("wav");
                let note = hs_core::kit::note_name(midi_key, Some(MiddleC::C4));
                keys.insert(midi_key, format!("{note}.{ext}"));
            }
            let kit = Kit {
                library_path: PathBuf::from("samples").join("kits").join(&kit_name),
                name: kit_name,
                middle_c: Some(MiddleC::C4),
                variants: vec![KitVariant {
                    name: String::new(),
                    length_ms: inst.length_ms,
                    keys,
                }],
                variant_rule: VariantRule::ByLength,
                cut_at_note_end: false,
            };
            out.push((idx, kit));
        }
        out
    }

    /// `(project_relative_dest, source_file_path)` pairs to copy into `samples/kits/` at
    /// commit time for all non-skipped folded instrument channels.
    pub fn kit_files_to_copy(&self, project: &Project) -> Vec<(PathBuf, PathBuf)> {
        let mut out = Vec::new();
        for (idx, kit) in self.instrument_kits(project) {
            let inst = &self.plan.instruments[idx];
            let Some(variant) = kit.variants.first() else {
                continue;
            };
            for (&midi_key, (src_file, _)) in &inst.keys {
                if let Some(key_file) = variant.keys.get(&midi_key) {
                    out.push((kit.copy_path(variant, key_file), self.sample_path(src_file)));
                }
            }
        }
        out
    }

    /// Decoded buffers keyed by their preview paths, so preview playback reads directly
    /// from memory without copying files into `samples/` before commit.
    pub fn preview_buffers(&self, project: &Project) -> Vec<(PathBuf, AudioBuffer)> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for row in self
            .plan
            .rows
            .iter()
            .filter(|r| !r.skipped)
            .chain(self.overrides.extra_rows.iter())
        {
            if let Some(file) = &row.sample
                && seen.insert(file.clone())
                && let Some(buf) = self.buffer(file)
            {
                out.push((self.sample_path(file), buf.clone()));
            }
        }
        for (idx, kit) in self.instrument_kits(project) {
            let inst = &self.plan.instruments[idx];
            let Some(variant) = kit.variants.first() else {
                continue;
            };
            for (&midi_key, (src_file, _)) in &inst.keys {
                if let Some(key_file) = variant.keys.get(&midi_key)
                    && let Some(buf) = self.buffer(src_file)
                {
                    out.push((kit.copy_path(variant, key_file), buf.clone()));
                }
            }
        }
        if self.import_slider_bodies {
            for (file, buf) in &self.slider_buffers {
                if seen.insert(file.clone()) {
                    out.push((self.sample_path(file), buf.clone()));
                }
            }
        }
        out
    }

    /// Unified rack-order landing across sample rows and folded keysound instruments so
    /// assigned `ChannelId`s match `Edit::AddChannel` execution order identically.
    fn unified_landing(&self, project: &Project) -> Vec<Landed> {
        let mut next = project.next_channel_id;
        let mut out = Vec::new();
        for i in 0..=self.plan.rows.len() {
            for (inst_idx, inst) in self.plan.instruments.iter().enumerate() {
                if !inst.skipped && inst.insert_at == i {
                    out.push(Landed::Instrument {
                        index: inst_idx,
                        id: next,
                    });
                    next += 1;
                }
            }
            let Some(row) = self.plan.rows.get(i) else {
                continue;
            };
            if row.skipped {
                continue;
            }
            match self.target(row, project) {
                Target::Existing(id) => out.push(Landed::Row {
                    index: i,
                    id,
                    new: false,
                }),
                Target::New => {
                    out.push(Landed::Row {
                        index: i,
                        id: next,
                        new: true,
                    });
                    next += 1;
                }
            }
        }
        out
    }

    /// Landing for diff-only override channels (`overrides.extra_rows`).
    fn extra_landing(
        &self,
        project: &Project,
        mut next: ChannelId,
    ) -> Vec<(usize, ChannelId, bool)> {
        let mut out = Vec::new();
        for (i, row) in self.overrides.extra_rows.iter().enumerate() {
            match self.target(row, project) {
                Target::Existing(id) => out.push((i, id, false)),
                Target::New => {
                    out.push((i, next, true));
                    next += 1;
                }
            }
        }
        out
    }

    /// The channels that exist only once the import is done.
    pub fn new_ids(&self, project: &Project) -> Vec<ChannelId> {
        let base = self.unified_landing(project);
        let next = base
            .iter()
            .filter_map(|l| match *l {
                Landed::Row { id, new: true, .. } | Landed::Instrument { id, .. } => Some(id + 1),
                Landed::Row { new: false, .. } => None,
            })
            .max()
            .unwrap_or(project.next_channel_id);
        let extra = self.extra_landing(project, next);
        base.into_iter()
            .filter_map(|l| match l {
                Landed::Row { id, new: true, .. } | Landed::Instrument { id, .. } => Some(id),
                Landed::Row { new: false, .. } => None,
            })
            .chain(extra.into_iter().filter(|l| l.2).map(|l| l.1))
            .collect()
    }

    /// The hits the import adds to the base layer, as (channel, time), for ghosts and selection.
    pub fn placed(&self, project: &Project) -> Vec<(ChannelId, Ms)> {
        let mut out = Vec::new();
        for item in self.unified_landing(project) {
            match item {
                Landed::Row { index, id, new } => {
                    let existing = (!new).then(|| project.channel(id)).flatten();
                    for &t in &self.plan.rows[index].events {
                        if existing.is_none_or(|c| c.events.binary_search(&t).is_err()) {
                            out.push((id, t));
                        }
                    }
                }
                Landed::Instrument { index, id } => {
                    for t in self.plan.instruments[index].events() {
                        out.push((id, t));
                    }
                }
            }
        }
        out
    }

    /// Whether committing the import makes any change (channels, hits, overrides,
    /// volume curve, reorder, or slider mute flags).
    pub fn has_changes(&self, project: &Project) -> bool {
        self.preview_edit(project, |_| "#000000").is_some()
    }

    /// The import as an edit for in-memory preview (referencing source files directly).
    pub fn preview_edit(&self, project: &Project, colour: ColourFor) -> Option<Edit> {
        self.build_edit(project, colour, true)
    }

    /// The import as one commit edit (referencing copied `samples/` files), or `None`
    /// when it changes nothing.
    pub fn edit(&self, project: &Project, colour: ColourFor) -> Option<Edit> {
        self.build_edit(project, colour, false)
    }

    fn build_edit(&self, project: &Project, colour: ColourFor, preview: bool) -> Option<Edit> {
        let mut edits = Vec::new();
        let base_landing = self.unified_landing(project);
        let mut part_to_channel: BTreeMap<PartKey, ChannelId> = BTreeMap::new();
        let mut post_ids: Vec<ChannelId> = project.channels.iter().map(|c| c.id).collect();
        let mut participating: Vec<ChannelId> = Vec::new();
        let sample_for = |row: &Row| -> SampleSource {
            row.sample
                .as_ref()
                .and_then(|f| {
                    if preview {
                        Some(self.sample_path(f))
                    } else {
                        self.copies.get(f).cloned()
                    }
                })
                .map_or(SampleSource::SkinDefault, |path| SampleSource::File {
                    path,
                })
        };
        let kits_by_idx: BTreeMap<usize, Kit> = self.instrument_kits(project).into_iter().collect();
        let mut next = project.next_channel_id;
        for &item in &base_landing {
            match item {
                Landed::Instrument { index, id } => {
                    let inst = &self.plan.instruments[index];
                    let Some(kit) = kits_by_idx.get(&index).cloned() else {
                        continue;
                    };
                    next = next.max(id + 1);
                    post_ids.push(id);
                    participating.push(id);
                    edits.push(Edit::AddChannel {
                        props: ChannelProps {
                            name: inst.name.clone(),
                            color: colour(id).into(),
                            sample_set: inst.set,
                            hitsound: inst.hitsound,
                            sample: SampleSource::SkinDefault,
                            volume: inst.volume,
                            sample_fx: hs_core::SampleFx::default(),
                            stacked: Default::default(),
                            kind: ChannelKind::Instrument,
                            instrument: Some(InstrumentSource::Kit(kit)),
                        },
                        index: None,
                        events: inst.events(),
                        notes: inst.notes.clone(),
                    });
                }
                Landed::Row { index, id, new } => {
                    let row = &self.plan.rows[index];
                    part_to_channel.entry(row.key.part).or_insert(id);
                    if !participating.contains(&id) {
                        participating.push(id);
                    }
                    if new {
                        next = next.max(id + 1);
                        post_ids.push(id);
                        edits.push(Edit::AddChannel {
                            props: ChannelProps {
                                name: row.name.clone(),
                                color: colour(id).into(),
                                sample_set: row.set,
                                hitsound: row.key.part.hitsound,
                                sample: sample_for(row),
                                volume: row.volume,
                                sample_fx: hs_core::SampleFx::default(),
                                stacked: Default::default(),
                                kind: ChannelKind::Sample,
                                instrument: None,
                            },
                            index: None,
                            events: row.events.clone(),
                            notes: Vec::new(),
                        });
                    } else {
                        let channel = project.channel(id)?;
                        let events: Vec<(ChannelId, Ms)> = row
                            .events
                            .iter()
                            .filter(|t| channel.events.binary_search(t).is_err())
                            .map(|&t| (id, t))
                            .collect();
                        if !events.is_empty() {
                            edits.push(Edit::AddEvents { diff: None, events });
                        }
                    }
                }
            }
        }
        for (i, id, new) in self.extra_landing(project, next) {
            let row = &self.overrides.extra_rows[i];
            part_to_channel.entry(row.key.part).or_insert(id);
            if new {
                post_ids.push(id);
                edits.push(Edit::AddChannel {
                    props: ChannelProps {
                        name: row.name.clone(),
                        color: colour(id).into(),
                        sample_set: row.set,
                        hitsound: row.key.part.hitsound,
                        sample: sample_for(row),
                        volume: row.volume,
                        sample_fx: hs_core::SampleFx::default(),
                        stacked: Default::default(),
                        kind: ChannelKind::Sample,
                        instrument: None,
                    },
                    index: None,
                    events: Vec::new(),
                    notes: Vec::new(),
                });
            }
        }
        if self.reorder_existing {
            let desired = plan::reorder_participating_ids(&post_ids, &participating);
            if desired != post_ids {
                let mut cur = post_ids;
                for (to, &id) in desired.iter().enumerate() {
                    if let Some(from) = cur.iter().position(|&c| c == id)
                        && from != to
                    {
                        cur.remove(from);
                        cur.insert(to, id);
                        edits.push(Edit::MoveChannel { id, to });
                    }
                }
            }
        }
        for diff in &self.overrides.diffs {
            if project.diff(&diff.file).is_none() {
                continue;
            }
            let add: Vec<(ChannelId, Ms)> = diff
                .add
                .iter()
                .filter_map(|&(part, t)| part_to_channel.get(&part).map(|&id| (id, t)))
                .collect();
            if !add.is_empty() {
                edits.push(Edit::AddEvents {
                    diff: Some(diff.file.clone()),
                    events: add,
                });
            }
            let remove: Vec<(ChannelId, Ms)> = diff
                .remove
                .iter()
                .filter_map(|&(part, t)| part_to_channel.get(&part).map(|&id| (id, t)))
                .collect();
            if !remove.is_empty() {
                edits.push(Edit::RemoveEvents {
                    diff: Some(diff.file.clone()),
                    events: remove,
                });
            }
            if let Some(vol) = &diff.volume {
                // An empty `vol` means constant 100 % in the extra diff. When Base is not
                // constant 100 %, `Edit::SetVolume { points: None }` would inherit Base's
                // envelope instead of overriding it to 100 %, so emit an explicit 100 % point.
                let base_vol = if self.replace_volume {
                    &self.source.volume
                } else {
                    &project.volume
                };
                let target_points = if vol.is_empty() && !base_vol.is_empty() {
                    Some(vec![VolumePoint {
                        time: 0,
                        volume: 100,
                        curve: Curve::Step,
                    }])
                } else if vol.is_empty() {
                    None
                } else {
                    Some(vol.points.clone())
                };
                let current_points = project
                    .diff(&diff.file)
                    .and_then(|d| d.volume.as_ref())
                    .map(|v| v.points.clone());
                if current_points != target_points {
                    edits.push(Edit::SetVolume {
                        diff: Some(diff.file.clone()),
                        points: target_points,
                    });
                }
            }
        }
        if self.replace_volume && project.volume != self.source.volume {
            edits.push(Edit::SetVolume {
                diff: None,
                points: (!self.source.volume.is_empty()).then(|| self.source.volume.points.clone()),
            });
        }
        let bodies = &self.source.bodies;
        let mut export = project.export.clone();
        if bodies.mute_slides {
            if export.slider_samples.slide.all.is_skin_default() {
                export.slider_samples.slide.all = SliderSample::Silent;
            }
            if export.slider_samples.whistle.all.is_skin_default() {
                export.slider_samples.whistle.all = SliderSample::Silent;
            }
        }
        if bodies.mute_ticks && export.slider_samples.tick.all.is_skin_default() {
            export.slider_samples.tick.all = SliderSample::Silent;
        } else if self.import_slider_bodies
            && export.slider_samples.tick.all.is_skin_default()
            && let Some(tick_file) = &bodies.tick_file
            && let Some(path) = self.slider_file_dest(tick_file, preview)
        {
            export.slider_samples.tick.all = SliderSample::File { path, volume: 1.0 };
        }
        if export != project.export {
            edits.push(Edit::SetExport {
                export: export.clone(),
            });
        }
        if self.import_slider_bodies {
            let source_file = self.file_name();
            let mut body_diffs: Vec<(String, &SliderBodies)> = Vec::new();
            if project.diff(&source_file).is_some() {
                body_diffs.push((source_file.clone(), &self.source.bodies));
            }
            for file in &self.override_diffs {
                if file == &source_file || project.diff(file).is_none() {
                    continue;
                }
                if let Some(extra) = self.extra_sources.get(file) {
                    body_diffs.push((file.clone(), &extra.bodies));
                }
            }
            for (file, diff_bodies) in body_diffs {
                let Some(profile) = project.diff(&file) else {
                    continue;
                };
                let existing: BTreeMap<Ms, (usize, &Override)> = profile
                    .overrides
                    .iter()
                    .enumerate()
                    .filter_map(|(idx, ov)| match ov {
                        Override::SliderBody { slider_time, .. } => Some((*slider_time, (idx, ov))),
                        _ => None,
                    })
                    .collect();
                let mut removals: Vec<usize> = Vec::new();
                let mut additions: Vec<Override> = Vec::new();
                for sb in &diff_bodies.sliders {
                    let resolve_slot =
                        |slot: &SlotSample, sound: SliderSound| -> Option<SliderSample> {
                            let default = export.slider_samples.resolve(sound, sb.resolved_set);
                            match slot {
                                SlotSample::Skin => (!default.is_skin_default())
                                    .then_some(SliderSample::SkinDefault),
                                SlotSample::Silent => (*default != SliderSample::Silent)
                                    .then_some(SliderSample::Silent),
                                SlotSample::File(name) => {
                                    let path = self.slider_file_dest(name, preview)?;
                                    let sample = SliderSample::File { path, volume: 1.0 };
                                    (*default != sample).then_some(sample)
                                }
                            }
                        };
                    let slide = resolve_slot(&sb.slide, SliderSound::Slide);
                    let whistle_sample = sb
                        .whistle_sample
                        .as_ref()
                        .and_then(|w| resolve_slot(w, SliderSound::Whistle));
                    if sb.sample_set == SampleSet::Auto
                        && !sb.whistle
                        && slide.is_none()
                        && whistle_sample.is_none()
                    {
                        continue;
                    }
                    let desired = Override::SliderBody {
                        slider_time: sb.slider_time,
                        sample_set: sb.sample_set,
                        whistle: sb.whistle,
                        slide,
                        whistle_sample,
                    };
                    if let Some(&(idx, cur)) = existing.get(&sb.slider_time) {
                        if *cur == desired {
                            continue;
                        }
                        removals.push(idx);
                    }
                    additions.push(desired);
                }
                removals.sort_unstable_by(|a, b| b.cmp(a));
                for index in removals {
                    edits.push(Edit::RemoveOverride {
                        file: file.clone(),
                        index,
                    });
                }
                for value in additions {
                    edits.push(Edit::AddOverride {
                        file: file.clone(),
                        value,
                    });
                }
            }
        }
        if edits.is_empty() {
            return None;
        }
        Some(Edit::Batch { edits })
    }

    fn slider_file_dest(&self, name: &str, preview: bool) -> Option<PathBuf> {
        if preview {
            self.slider_buffers
                .contains_key(name)
                .then(|| self.sample_path(name))
        } else {
            self.copies.get(name).cloned()
        }
    }

    /// The mixed files and their parts, for the Mixes section.
    pub fn mixes(&self) -> Vec<MixInfo> {
        self.file_index
            .iter()
            .filter_map(|(name, &i)| {
                let fs = self.analysis.files.get(i).copied().flatten()?;
                match &self.analysis.sounds[fs.sound].kind {
                    unmix::SoundKind::Mix { parts, residual } => Some(MixInfo {
                        file: name.clone(),
                        parts: parts.iter().map(|&(p, g)| (p, g * fs.gain)).collect(),
                        residual: *residual,
                    }),
                    _ => None,
                }
            })
            .filter(|m| self.plan_uses(&m.file))
            .collect()
    }

    fn plan_uses(&self, file: &str) -> bool {
        let uses = |source: &SourceDiff| {
            source
                .edges
                .iter()
                .flat_map(|e| &e.slots)
                .any(|s| matches!(&s.sample, SlotSample::File(n) if n == file))
        };
        uses(&self.source)
            || self
                .override_diffs
                .iter()
                .filter_map(|f| self.extra_sources.get(f))
                .any(uses)
    }

    /// A part's reference file name, for the tab.
    pub fn part_file(&self, part: usize) -> Option<&str> {
        let reference = self.analysis.sounds.get(part)?.reference;
        self.file_index
            .iter()
            .find(|&(_, &i)| i == reference)
            .map(|(n, _)| n.as_str())
    }

    /// The decoded file `name` holds.
    pub fn buffer(&self, name: &str) -> Option<&AudioBuffer> {
        self.file_index.get(name).map(|&i| &self.buffers[i])
    }

    /// A mixed file as its parts rebuild it, to play next to the original.
    pub fn rebuilt(&self, name: &str) -> Option<AudioBuffer> {
        let parts = self.comp.files.get(name)?;
        let original = self.buffer(name)?;
        let peak = original.peak().max(1e-6);
        let rate = original.sample_rate;
        let mut conformed: Vec<(AudioBuffer, f32)> = Vec::with_capacity(parts.len());
        for &(p, g) in parts {
            let reference = &self.buffers[self.analysis.sounds.get(p)?.reference];
            conformed.push((hs_audio::conform(reference, rate, 2).ok()?, g));
        }
        let inputs: Vec<(&AudioBuffer, f32)> = conformed.iter().map(|(b, g)| (b, *g)).collect();
        let mut mixed = hs_audio::mix::mix(&inputs).ok()?;
        // The mix's own level, so the two compare by ear.
        let scale = peak / mixed.peak().max(1e-6);
        for s in &mut mixed.samples {
            *s *= scale;
        }
        Some(mixed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Session;
    use hs_core::import::plan::Home;
    use osu_format::Hitsound;
    use std::sync::Arc;

    /// A decaying tone with a noise attack, distinct per seed.
    fn hit(seed: u32, ms: usize, hz: f32, level: f32) -> AudioBuffer {
        let frames = ms * 44_100 / 1000;
        let mut state = seed.wrapping_mul(2_654_435_761).wrapping_add(1);
        let mut noise = move || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0
        };
        let samples = (0..frames)
            .map(|i| {
                let env = (-(i as f32) * 6.0 / frames as f32).exp();
                level
                    * env
                    * (0.6 * (i as f32 * hz * std::f32::consts::TAU / 44_100.0).sin()
                        + 0.4 * noise())
            })
            .collect();
        AudioBuffer {
            sample_rate: 44_100,
            channels: 1,
            samples,
        }
    }

    fn write_wav(path: &Path, audio: &AudioBuffer) {
        std::fs::write(path, hs_export::wav::encode_pcm16(audio)).unwrap();
    }

    const TIMING: &str = "[TimingPoints]\n0,500,4,2,1,100,1,0\n";

    /// A mapset with a played difficulty whose snare (soft clap) and tom (drum clap)
    /// are mixed into `drum-hitclap3`, and a hat moved to drum by the tom.
    fn mapset(root: &Path) -> PathBuf {
        let dir = root.join("Songs").join("1 Artist - Song");
        std::fs::create_dir_all(&dir).unwrap();
        let objects = [
            "256,192,1000,1,8,0:0:0:0:",
            "256,192,1500,1,8,0:0:0:0:",
            "256,192,2000,1,8,0:3:2:0:",
            "256,192,2500,1,8,0:3:3:0:",
            "256,192,3000,1,2,0:0:0:0:",
            "256,192,3500,1,2,0:0:0:0:",
            "256,192,4500,1,10,0:3:2:0:",
            // A plain slider, so its blank slides count.
            "0,0,5000,2,0,L|50:0,1,50",
        ]
        .join("\n");
        let osu = format!(
            "osu file format v14\n\n[General]\nAudioFilename: audio.mp3\nSampleSet: Soft\nMode: 0\n\n[Metadata]\nTitle:Song\nArtist:Artist\nVersion:Hitsounds\n\n{TIMING}\n[HitObjects]\n{objects}\n"
        );
        std::fs::write(dir.join("Artist - Song (me) [Hitsounds].osu"), osu).unwrap();
        let (snare, tom, hat) = (
            hit(1, 300, 220.0, 0.4),
            hit(2, 400, 90.0, 0.4),
            hit(3, 150, 3000.0, 0.3),
        );
        write_wav(&dir.join("soft-hitclap.wav"), &snare);
        write_wav(&dir.join("drum-hitclap2.wav"), &tom);
        write_wav(
            &dir.join("drum-hitclap3.wav"),
            &hs_audio::mix::mix(&[(&snare, 0.6), (&tom, 1.0)]).unwrap(),
        );
        write_wav(&dir.join("soft-hitwhistle.wav"), &hat);
        write_wav(&dir.join("drum-hitwhistle2.wav"), &hat);
        std::fs::write(
            dir.join("soft-sliderslide.wav"),
            hs_export::wav::blank_wav(),
        )
        .unwrap();
        dir.canonicalize().unwrap()
    }

    fn session(root: &Path, dir: &Path) -> Session {
        Session::create(Arc::new(|_| {}), dir, &root.join("p"), None).unwrap()
    }

    fn colour(_: ChannelId) -> &'static str {
        "#123456"
    }

    #[test]
    fn a_played_difficulty_imports_as_parts_and_rebuilds_every_hit() {
        let root = tempfile::tempdir().unwrap();
        let dir = mapset(root.path());
        let mut s = session(root.path(), &dir);
        s.begin_hitsound_import(&dir.join("Artist - Song (me) [Hitsounds].osu"), colour)
            .unwrap();
        let pending = s.hs_import.as_ref().unwrap();
        assert!(pending.unreadable.is_empty());
        let rows: Vec<(&str, SampleSet, Hitsound, Vec<Ms>)> = pending
            .plan
            .rows
            .iter()
            .map(|r| {
                (
                    r.name.as_str(),
                    r.set,
                    r.key.part.hitsound,
                    r.events.clone(),
                )
            })
            .collect();
        // The tom ranks above the snare and the hat it moved; both keep a Soft home.
        assert_eq!(
            rows,
            vec![
                (
                    "drum-hitclap2",
                    SampleSet::Drum,
                    Hitsound::Clap,
                    vec![2000, 2500, 4500]
                ),
                (
                    "soft-hitwhistle",
                    SampleSet::Soft,
                    Hitsound::Whistle,
                    vec![3000, 3500, 4500]
                ),
                (
                    "soft-hitclap",
                    SampleSet::Soft,
                    Hitsound::Clap,
                    vec![1000, 1500, 2500]
                ),
            ]
        );
        let check = pending.plan.check.as_ref().unwrap();
        // The snare sat at 60 % in its mix and comes back at 100 % (D-138): close.
        assert_eq!((check.matched, check.total), (6, 7), "{check:?}");
        assert_eq!(check.close, vec![2500]);
        assert!(check.different.is_empty());
        assert_eq!(pending.mixes().len(), 1);
        assert!(pending.rebuilt("drum-hitclap3.wav").is_some());
        // The shown project already has the channels; the real one gets them on Import.
        assert_eq!(s.shown().channels.len(), 3);
        assert!(s.project.channels.is_empty());
        let placed = s.commit_hitsound_import().unwrap();
        assert_eq!(placed.len(), 9);
        assert_eq!(s.project.channels.len(), 3);
        assert!(
            matches!(&s.project.channels[2].sample, SampleSource::File { path } if path.starts_with("samples"))
        );
        assert_eq!(
            s.project.export.slider_samples.slide.all,
            hs_core::SliderSample::Silent,
            "the blank slides mute slides (D-39, D-146)"
        );
        assert_eq!(
            s.project.export.slider_samples.whistle.all,
            hs_core::SliderSample::Silent,
            "the blank slides also silence whistles (D-146)"
        );
        assert!(s.hs_import.is_none());
        // One undo step takes it all back.
        s.step_history(false);
        assert!(s.project.channels.is_empty());
        assert_eq!(
            s.project.export.slider_samples.slide.all,
            hs_core::SliderSample::SkinDefault
        );
    }

    #[test]
    fn into_an_open_project_a_matching_channel_is_reused() {
        let root = tempfile::tempdir().unwrap();
        let dir = mapset(root.path());
        let mut s = session(root.path(), &dir);
        // An existing snare channel (the same sound, from another copy) on Soft clap,
        // and a hat channel on the wrong slot, which isn't reused.
        let snare = s
            .import_audio(&dir.join("soft-hitclap.wav"), false)
            .unwrap();
        let hat = s
            .import_audio(&dir.join("soft-hitwhistle.wav"), false)
            .unwrap();
        for (name, path, set, sound) in [
            ("My snare", snare, SampleSet::Soft, Hitsound::Clap),
            ("My hat", hat, SampleSet::Drum, Hitsound::Clap),
        ] {
            s.edit(&Edit::AddChannel {
                props: ChannelProps {
                    name: name.into(),
                    color: "#000000".into(),
                    sample_set: set,
                    hitsound: sound,
                    sample: SampleSource::File { path },
                    volume: 1.0,
                    sample_fx: hs_core::SampleFx::default(),
                    stacked: Default::default(),
                    kind: ChannelKind::Sample,
                    instrument: None,
                },
                index: None,
                events: vec![1000],
                notes: Vec::new(),
            })
            .unwrap();
        }
        s.begin_hitsound_import(&dir.join("Artist - Song (me) [Hitsounds].osu"), colour)
            .unwrap();
        let pending = s.hs_import.as_ref().unwrap();
        let snare_row = pending
            .plan
            .rows
            .iter()
            .find(|r| r.name == "soft-hitclap")
            .unwrap();
        assert_eq!(pending.target(snare_row, &s.project), Target::Existing(1));
        let hat_row = pending
            .plan
            .rows
            .iter()
            .find(|r| r.name == "soft-hitwhistle")
            .unwrap();
        assert_eq!(pending.target(hat_row, &s.project), Target::New);
        assert_eq!(pending.new_ids(&s.project), vec![3, 4]);
        // A project without a volume curve takes the difficulty's.
        assert!(pending.replace_volume);
        let key = snare_row.key;
        s.commit_hitsound_import().unwrap();
        // The existing snare gets the imported hits it didn't have, once each.
        assert_eq!(s.project.channel(1).unwrap().events, vec![1000, 1500, 2500]);
        assert_eq!(s.project.channels.len(), 4);
        let _ = key;
    }

    #[test]
    fn choices_in_the_tab_change_the_plan_and_the_ghosts() {
        let root = tempfile::tempdir().unwrap();
        let dir = mapset(root.path());
        let mut s = session(root.path(), &dir);
        s.begin_hitsound_import(&dir.join("Artist - Song (me) [Hitsounds].osu"), colour)
            .unwrap();
        let rows = s.hs_import.as_ref().unwrap().plan.rows.clone();
        let hat = rows[1].key;
        s.change_hitsound_import(HsChange::Skip {
            row: hat,
            skip: true,
        })
        .unwrap();
        assert_eq!(s.shown().channels.len(), 2);
        s.change_hitsound_import(HsChange::Move {
            row: rows[2].key,
            to: 0,
        })
        .unwrap();
        let pending = s.hs_import.as_ref().unwrap();
        assert_eq!(pending.plan.rows[0].key, rows[2].key);
        // The snare above the tom breaks the constraint the tom's moments came from.
        assert_eq!(pending.plan.broken.len(), 1);
        s.change_hitsound_import(HsChange::Home {
            part: rows[2].key.part,
            set: SampleSet::Drum,
        })
        .unwrap();
        assert_eq!(
            s.hs_import.as_ref().unwrap().plan.rows[0].home,
            Home::Chosen
        );
        s.cancel_hitsound_import();
        assert!(s.hs_import.is_none());
        assert!(s.shown().channels.is_empty());
    }

    #[test]
    fn a_mania_layer_diff_imports_into_an_open_project() {
        let root = tempfile::tempdir().unwrap();
        let dir = mapset(root.path());
        let copy = root.path().join("Songs").join("1 Artist - Song - hs");
        std::fs::create_dir_all(&copy).unwrap();
        let text = "osu file format v14\n\n[General]\nSampleSet: Soft\nMode: 3\n\n[Metadata]\nVersion:hs layers\n\n[TimingPoints]\n0,500,4,2,0,100,1,0\n1500,-100,4,2,0,60,0,0\n\n[HitObjects]\n64,192,1000,1,0,1:1:0:100:kick\n448,192,1500,1,8,2:2:0:100:snare\n64,192,2000,1,0,1:1:0:100:kick\n";
        std::fs::write(copy.join("layers.osu"), text).unwrap();
        write_wav(&copy.join("kick.wav"), &hit(4, 300, 60.0, 0.5));
        write_wav(&copy.join("snare.wav"), &hit(1, 300, 220.0, 0.4));
        let mut s = session(root.path(), &dir);
        s.begin_hitsound_import(&copy.join("layers.osu"), colour)
            .unwrap();
        let pending = s.hs_import.as_ref().unwrap();
        let rows: Vec<(&str, SampleSet, Hitsound)> = pending
            .plan
            .rows
            .iter()
            .map(|r| (r.name.as_str(), r.set, r.key.part.hitsound))
            .collect();
        assert_eq!(
            rows,
            vec![
                ("kick", SampleSet::Normal, Hitsound::Normal),
                ("snare", SampleSet::Soft, Hitsound::Clap)
            ]
        );
        assert!(pending.plan.check.is_none());
        s.commit_hitsound_import().unwrap();
        assert_eq!(s.project.channels[0].events, vec![1000, 2000]);
        assert_eq!(s.project.volume.scale_hit(100, 1500), 60);
    }

    /// Plans the import of a real difficulty and prints it. The `.osu` comes from
    /// `HITSOUNDS_RS_IMPORT_OSU`; nothing from it is kept (CLAUDE.md).
    #[test]
    #[ignore = "needs a difficulty in HITSOUNDS_RS_IMPORT_OSU"]
    fn a_real_difficulty_plans() {
        let osu = PathBuf::from(std::env::var_os("HITSOUNDS_RS_IMPORT_OSU").expect("set the .osu"));
        let started = std::time::Instant::now();
        let pending =
            PendingHitsounds::new(&osu, &Project::new("p", "."), Path::new("."), &|_| false)
                .unwrap();
        eprintln!(
            "planned in {:?}; rows={}, instruments={}, detected_keysounds={}, unreadable {:?}",
            started.elapsed(),
            pending.plan.rows.len(),
            pending.plan.instruments.len(),
            pending.plan.detected_keysounds,
            pending.unreadable
        );
        for inst in &pending.plan.instruments {
            let low = inst
                .keys
                .keys()
                .next()
                .map(|&k| hs_core::kit::note_name(k, Some(MiddleC::C4)));
            let high = inst
                .keys
                .keys()
                .next_back()
                .map(|&k| hs_core::kit::note_name(k, Some(MiddleC::C4)));
            eprintln!(
                "INSTRUMENT {:20} {:?}-{:?} keys {:2} ({:?}..{:?}) notes {:4} len {}ms",
                inst.name,
                inst.set,
                inst.hitsound,
                inst.keys.len(),
                low,
                high,
                inst.notes.len(),
                inst.length_ms,
            );
        }
        for row in &pending.plan.rows {
            eprintln!(
                "{:28} {:?}-{:?} vol {:.2} hits {:4} mixes {} off {} {:?}",
                row.name,
                row.set,
                row.key.part.hitsound,
                row.volume,
                row.events.len(),
                row.mixes,
                row.off_volume,
                row.home
            );
        }
        for b in &pending.plan.broken {
            eprintln!(
                "broken {:?} above {:?}: {} moments",
                b.above,
                b.below,
                b.times.len()
            );
        }
        for m in pending.mixes() {
            eprintln!("mix {} = {:?} (left {:.3})", m.file, m.parts, m.residual);
        }
        let check = pending.plan.check.as_ref().unwrap();
        eprintln!(
            "check: {} of {} match, {} close, different at {:?}",
            check.matched,
            check.total,
            check.close.len(),
            check.different
        );
    }

    #[test]
    fn a_difficulty_layer_and_a_pending_midi_import_refuse_it() {
        let root = tempfile::tempdir().unwrap();
        let dir = mapset(root.path());
        let mut s = session(root.path(), &dir);
        let file = s.project.diffs[0].file.clone();
        s.select_diff(Some(file.clone())).unwrap();
        let osu = dir.join("Artist - Song (me) [Hitsounds].osu");
        assert!(
            s.begin_hitsound_import(&osu, colour)
                .unwrap_err()
                .contains("base layer")
        );
        // Switching to a difficulty while an import is open is also refused.
        s.select_diff(None).unwrap();
        s.begin_hitsound_import(&osu, colour).unwrap();
        assert!(s.select_diff(Some(file)).is_err());
    }

    #[test]
    fn cancel_leaves_no_copied_samples_and_settings_re_matches_existing_channels() {
        let root = tempfile::tempdir().unwrap();
        let dir = mapset(root.path());
        let mut s = session(root.path(), &dir);
        let osu = dir.join("Artist - Song (me) [Hitsounds].osu");
        s.begin_hitsound_import(&osu, colour).unwrap();
        let samples_dir = root.path().join("p").join("samples");
        assert!(
            !samples_dir.exists() || std::fs::read_dir(&samples_dir).unwrap().next().is_none(),
            "preview must not copy files into samples/ before commit"
        );
        s.cancel_hitsound_import();
        assert!(!samples_dir.exists() || std::fs::read_dir(&samples_dir).unwrap().next().is_none());

        // Add an existing snare channel, open import, tweak settings -> still matches snare.
        let snare = s
            .import_audio(&dir.join("soft-hitclap.wav"), false)
            .unwrap();
        s.edit(&Edit::AddChannel {
            props: ChannelProps {
                name: "My snare".into(),
                color: "#000000".into(),
                sample_set: SampleSet::Soft,
                hitsound: Hitsound::Clap,
                sample: SampleSource::File { path: snare },
                volume: 1.0,
                sample_fx: hs_core::SampleFx::default(),
                stacked: Default::default(),
                kind: ChannelKind::Sample,
                instrument: None,
            },
            index: None,
            events: vec![1000],
            notes: Vec::new(),
        })
        .unwrap();
        s.begin_hitsound_import(&osu, colour).unwrap();
        let mut settings = s.hs_import.as_ref().unwrap().settings;
        settings.max_residual = 0.2;
        s.change_hitsound_import(HsChange::Settings(settings))
            .unwrap();
        let pending = s.hs_import.as_ref().unwrap();
        let snare_row = pending
            .plan
            .rows
            .iter()
            .find(|r| r.name == "soft-hitclap")
            .unwrap();
        assert_eq!(pending.target(snare_row, &s.project), Target::Existing(1));
        // Because existing snare (id 1) sits above new tom, existing_order_conflict is true.
        assert!(pending.existing_order_conflict);
        s.change_hitsound_import(HsChange::ReorderExisting(true))
            .unwrap();
        assert!(
            s.hs_import
                .as_ref()
                .unwrap()
                .plan
                .check
                .as_ref()
                .unwrap()
                .different
                .is_empty()
        );
        s.commit_hitsound_import().unwrap();
        // Tom is now ranked above existing My snare.
        let tom_pos = s
            .project
            .channels
            .iter()
            .position(|c| c.name == "drum-hitclap2")
            .unwrap();
        let snare_pos = s
            .project
            .channels
            .iter()
            .position(|c| c.name == "My snare")
            .unwrap();
        assert!(tom_pos < snare_pos);
    }

    #[test]
    fn extra_diff_imports_minimal_overrides_and_diff_only_channel() {
        let root = tempfile::tempdir().unwrap();
        let dir = mapset(root.path());
        // Add a second gimmicky difficulty with an extra clap at 1250 and a diff-only bell at 6000.
        let gimmick_objects = [
            "256,192,1000,1,8,0:0:0:0:", // same snare as Base
            "256,192,1250,1,8,0:0:0:0:", // extra snare -> AddEvent
            "256,192,1500,1,0,0:0:0:0:", // plain normal where Base has snare -> RemoveEvent
            "256,192,6000,1,4,0:3:4:0:", // diff-only finish bell -> extra channel + AddEvent
        ]
        .join("\n");
        let gimmick_osu = format!(
            "osu file format v14\n\n[General]\nAudioFilename: audio.mp3\nSampleSet: Soft\nMode: 0\n\n[Metadata]\nTitle:Song\nArtist:Artist\nVersion:Gimmick\n\n{TIMING}\n[HitObjects]\n{gimmick_objects}\n"
        );
        let gimmick_file = "Artist - Song (me) [Gimmick].osu";
        std::fs::write(dir.join(gimmick_file), gimmick_osu).unwrap();
        write_wav(&dir.join("drum-hitfinish4.wav"), &hit(7, 300, 1400.0, 0.4));

        let mut s = session(root.path(), &dir);
        let osu = dir.join("Artist - Song (me) [Hitsounds].osu");
        s.begin_hitsound_import(&osu, colour).unwrap();
        s.change_hitsound_import(HsChange::OverrideDiff {
            file: gimmick_file.into(),
            include: true,
        })
        .unwrap();
        let pending = s.hs_import.as_ref().unwrap();
        assert_eq!(pending.overrides.extra_rows.len(), 1);
        assert_eq!(pending.overrides.diffs.len(), 1);
        assert_eq!(pending.overrides.diffs[0].add.len(), 2);
        assert_eq!(pending.overrides.diffs[0].remove.len(), 1);
        s.commit_hitsound_import().unwrap();
        // Diff-only bell channel exists with 0 base events, and Gimmick has its overrides.
        let bell = s
            .project
            .channels
            .iter()
            .find(|c| c.name == "drum-hitfinish4")
            .unwrap();
        assert!(bell.events.is_empty());
        let diff = s.project.diff(gimmick_file).unwrap();
        assert!(diff.overrides.contains(&hs_core::Override::AddEvent {
            channel: bell.id,
            time: 6000
        }));
    }

    #[test]
    fn import_copies_custom_slider_body_samples_and_reports_active_playback() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("Songs").join("2 Artist - Sliders");
        std::fs::create_dir_all(&dir).unwrap();
        write_wav(&dir.join("soft-hitnormal.wav"), &hit(1, 200, 120.0, 0.7));
        std::fs::write(dir.join("normal-sliderslide16.wav"), vec![0u8; 44]).unwrap();
        write_wav(
            &dir.join("normal-sliderwhistle16.wav"),
            &hit(9, 400, 520.0, 0.5),
        );
        let osu_file = "Artist - Sliders (me) [Hard].osu";
        let osu = "\
osu file format v14

[General]
SampleSet: Soft
Mode: 0

[Metadata]
Version:Hard

[Difficulty]
SliderMultiplier:1
SliderTickRate:1

[TimingPoints]
0,500,4,2,1,100,1,0
1000,-100,4,2,16,65,0,0
1020,-100,4,1,16,45,0,0

[HitObjects]
0,0,1000,2,2,L|200:0,1,200,0|0,0:0|0:0,0:0:0:0:
";
        std::fs::write(dir.join(osu_file), osu).unwrap();

        let mut s = session(root.path(), &dir);
        s.begin_hitsound_import(&dir.join(osu_file), colour)
            .unwrap();
        let pending = s.hs_import.as_ref().unwrap();
        assert_eq!(pending.slider_body_counts(), (1, 1));
        assert!(
            pending
                .samples_to_copy()
                .contains(&"normal-sliderwhistle16.wav".to_owned())
        );
        s.commit_hitsound_import().unwrap();

        let copied = s
            .file()
            .parent()
            .unwrap()
            .join("samples/normal-sliderwhistle16.wav");
        assert!(copied.is_file(), "slider whistle copied into samples/");
        let diff = s.project.diff(osu_file).unwrap();
        assert_eq!(
            diff.overrides,
            vec![Override::SliderBody {
                slider_time: 1000,
                sample_set: SampleSet::Normal,
                whistle: true,
                slide: Some(SliderSample::Silent),
                whistle_sample: Some(SliderSample::File {
                    path: PathBuf::from("samples/normal-sliderwhistle16.wav"),
                    volume: 1.0,
                }),
            }]
        );

        // Selecting the diff resolves live playback for the slider body.
        s.select_diff(Some(osu_file.into())).unwrap();
        let play = &s.slider_plays()[&1000];
        assert_eq!(play.set, SampleSet::Normal);
        assert!(play.whistle);
        assert_eq!(
            play.slide,
            hs_export::ResolvedSliderSample::Silent {
                from: hs_export::SliderSampleOrigin::Override
            }
        );
        assert_eq!(
            play.whistle_sample,
            Some(hs_export::ResolvedSliderSample::File {
                path: PathBuf::from("samples/normal-sliderwhistle16.wav"),
                volume_pct: 100,
                from: hs_export::SliderSampleOrigin::Override,
            })
        );
    }

    #[test]
    fn keysound_import_previews_in_memory_commits_instrument_kit_and_undoes() {
        let dir = tempfile::tempdir().unwrap();
        let mapset = dir.path().join("set");
        std::fs::create_dir_all(&mapset).unwrap();

        // Synthesize 6 clean harmonic piano-like tones (C4..A4) and 1 noisy drum clap.
        let piano = |midi: u8| -> AudioBuffer {
            let rate = 44_100u32;
            let hz = 440.0 * 2.0f32.powf((f32::from(midi) - 69.0) / 12.0);
            let frames = (rate as usize * 350) / 1000;
            let mut samples = Vec::with_capacity(frames * 2);
            for i in 0..frames {
                let t = i as f32 / rate as f32;
                let env = (-t * 4.5).exp();
                let v = 0.35
                    * env
                    * ((std::f32::consts::TAU * hz * t).sin()
                        + 0.4 * (std::f32::consts::TAU * 2.0 * hz * t).sin());
                samples.extend([v, v]);
            }
            AudioBuffer {
                sample_rate: rate,
                channels: 2,
                samples,
            }
        };
        let noise_clap = || -> AudioBuffer {
            let rate = 44_100u32;
            let frames = (rate as usize * 200) / 1000;
            let mut samples = Vec::with_capacity(frames * 2);
            let mut seed = 42u32;
            for i in 0..frames {
                let t = i as f32 / rate as f32;
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let n = (seed >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0;
                let v = 0.5 * n * (-t * 14.0).exp();
                samples.extend([v, v]);
            }
            AudioBuffer {
                sample_rate: rate,
                channels: 2,
                samples,
            }
        };

        let keys = [60u8, 62, 64, 65, 67, 69];
        for (i, &k) in keys.iter().enumerate() {
            let wav = hs_export::wav::encode_pcm16(&piano(k));
            std::fs::write(mapset.join(format!("soft-hitwhistle{}.wav", i + 2)), wav).unwrap();
        }
        std::fs::write(
            mapset.join("drum-hitclap2.wav"),
            hs_export::wav::encode_pcm16(&noise_clap()),
        )
        .unwrap();

        let osu_text = "\
osu file format v14

[General]
SampleSet: Soft
Mode: 0

[Metadata]
Title:Keys
Artist:Test
Version:Normal

[TimingPoints]
0,500,4,2,1,100,1,0

[HitObjects]
256,192,1000,1,2,0:0:2:0:
256,192,1500,1,2,0:0:3:0:
256,192,2000,1,2,0:0:4:0:
256,192,2500,1,2,0:0:5:0:
256,192,3000,1,2,0:0:6:0:
256,192,3500,1,2,0:0:7:0:
256,192,4000,1,8,0:3:2:0:
";
        let osu = mapset.join("Test - Keys (me) [Normal].osu");
        std::fs::write(&osu, osu_text).unwrap();

        let proj_path = dir.path().join("keys.hsproj");
        let mut session =
            crate::Session::create(std::sync::Arc::new(|_| {}), &mapset, &proj_path, None).unwrap();
        session.begin_hitsound_import(&osu, |_| "#4dd6c8").unwrap();

        // Preview leaves `samples/kits` untouched on disk while showing the folded instrument.
        assert!(!proj_path.join("samples").join("kits").exists());
        let pending = session.hs_import.as_ref().unwrap();
        assert_eq!(pending.plan.instruments.len(), 1);
        assert_eq!(pending.plan.instruments[0].keys.len(), 6);
        assert_eq!(pending.plan.rows.len(), 1);
        let preview_inst_id = session
            .shown()
            .channels
            .iter()
            .find(|c| c.is_instrument())
            .expect("folded instrument shown in preview")
            .id;
        // Clicking keys in the Piano Roll during preview must audition from memory (#2).
        // CI runners have no audio device. Playback reports the device's own error only
        // after the key's audio loaded; a key that failed to load gives another error.
        let device_error = session.playback.device_error().map(str::to_owned);
        match (
            session.audition_note(preview_inst_id, 60, 400),
            device_error,
        ) {
            (Ok(()), _) => {}
            (Err(e), Some(device)) if e == device => {}
            (Err(e), _) => panic!("preview piano-roll key audition failed to load the key: {e}"),
        }
        // Moving the folded instrument in unified rack order works (#3).
        let before_entries = session.hs_import.as_ref().unwrap().plan.rack_entries();
        assert_eq!(before_entries.len(), 2);
        let inst_entry = RackEntry::Instrument(0);
        let delta = if before_entries[0] == inst_entry {
            1
        } else {
            -1
        };
        session
            .change_hitsound_import(HsChange::MoveRackEntry {
                entry: inst_entry,
                delta,
            })
            .unwrap();
        let after_entries = session.hs_import.as_ref().unwrap().plan.rack_entries();
        assert_ne!(before_entries, after_entries);
        // Unfolding one instrument splits only that instrument back into sample rows (#16).
        session
            .change_hitsound_import(HsChange::UnfoldInstrument(0))
            .unwrap();
        assert!(
            session
                .hs_import
                .as_ref()
                .unwrap()
                .plan
                .instruments
                .is_empty()
        );
        assert_eq!(session.hs_import.as_ref().unwrap().plan.rows.len(), 7);
        // Re-enabling grouping folds it back cleanly.
        session
            .change_hitsound_import(HsChange::GroupKeysounds(true))
            .unwrap();
        assert_eq!(
            session.hs_import.as_ref().unwrap().plan.instruments.len(),
            1
        );

        // Commit writes the kit files under `samples/kits/` and creates 1 instrument + 1 drum.
        session.commit_hitsound_import().unwrap();
        let inst_ch = session
            .project
            .channels
            .iter()
            .find(|c| c.is_instrument())
            .expect("instrument channel committed");
        assert_eq!(inst_ch.notes.len(), 6);
        let Some(InstrumentSource::Kit(kit)) = &inst_ch.instrument else {
            panic!("expected Kit source");
        };
        let first_kit_name = kit.name.clone();
        assert_eq!(kit.variants[0].keys.len(), 6);
        for file in kit.variants[0].keys.values() {
            let p = proj_path.join(kit.copy_path(&kit.variants[0], file));
            assert!(p.is_file(), "kit key file missing: {}", p.display());
        }

        // One undo step removes both imported channels cleanly.
        session.step_history(false);
        assert!(session.project.channels.is_empty());

        // Re-importing after undo avoids colliding with the existing kit folder on disk (#4).
        session.begin_hitsound_import(&osu, |_| "#4dd6c8").unwrap();
        let second_kits = session
            .hs_import
            .as_ref()
            .unwrap()
            .instrument_kits(&session.project);
        assert_eq!(second_kits.len(), 1);
        assert_ne!(
            second_kits[0].1.name.to_ascii_lowercase(),
            first_kit_name.to_ascii_lowercase(),
            "re-imported kit must not overwrite the undone kit folder on disk"
        );
        session.cancel_hitsound_import();
    }
}
