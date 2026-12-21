//! One open project, its undo history, and the editor's cached mapset and playback.

use crate::Notice;
use crate::keysounds::{InstrumentStatus, Keysounds};
use crate::mapset::{Mapset, is_filename, is_osu};
use crate::midi_import::{Choice, ColourFor, ImportChange, PendingImport};
use crate::playback::{Playback, Waveform};
use crate::separation::{self, SeparatedStem};
use crate::settings::{MidiMap, program_key};
use hs_audio::{Command, decode_file};
use hs_core::midi::SourceKey;
use hs_core::packing::Source;
use hs_core::paths::{NetworkTrust, untrusted_message};
use hs_core::project::Monitor;
use hs_core::projection::{Redline, project};
use hs_core::{DiffTimeline, Edit, History, Ms, Project, Projection, SampleSource, StemOrigin};
use hs_export::{ExportPlan, ExportReport, PreviewDiff, SampleLibrary};
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Called from the file watcher's thread with the mapset folder whenever a `.osu` in it
/// changes (D-20). The UI shell refreshes the session in response.
pub type OnMapsetChange = Arc<dyn Fn(&Path) + Send + Sync>;

/// One difficulty's editor bookmarks and Kiai ranges (D-159).
pub type GuideCues = (Arc<Vec<Ms>>, Arc<Vec<(Ms, Ms)>>);

pub struct Session {
    pub project: Project,
    saved: Project,
    file: PathBuf,
    history: History,
    mapset: Mapset,
    active: Option<String>,
    library: SampleLibrary,
    pub playback: Playback,
    pending_export: Option<ExportPlan>,
    watcher: Option<RecommendedWatcher>,
    watch_warning: Option<Notice>,
    on_change: OnMapsetChange,
    /// The app-wide skin folder (D-40), absolute.
    skin_dir: Option<PathBuf>,
    /// The song file's stamp and SHA-256, hashed only while the stem was separated in
    /// the app, to notice a changed song (D-73).
    song_hash: Option<(FileStamp, String)>,
    /// Copies kit keys and renders SoundFont notes as notes need them (D-99, D-100).
    keysounds: Keysounds,
    /// What instrument notes still lack after the last edit.
    pub instruments: InstrumentStatus,
    /// The silence the last sample load cut, for the app to say so (D-189).
    trimmed: Option<crate::trim::Trimmed>,
    /// A MIDI import waiting in the import tab (D-101).
    pub import: Option<PendingImport>,
    /// A hitsound import waiting in its tab (D-139). Only one import is pending at a
    /// time, since both are shown through `shown`.
    pub hs_import: Option<crate::hs_import::PendingHitsounds>,
    /// The project as if the pending import were done: what the editor shows and the
    /// preview plays, so its notes can be heard while the offset is nudged (§12.9).
    shown: Option<Project>,
    /// What the import summary reports beyond the import's own counts.
    pub import_status: ImportStatus,
    import_colour: ColourFor,
    /// Watches the linked MIDI files (D-104) and the paths it watches.
    link_watcher: Option<RecommendedWatcher>,
    watched_links: Vec<PathBuf>,
    /// Linked files that are missing or don't parse, by link index; the link is kept
    /// and tried again when the file changes (§12.12).
    pub link_warnings: std::collections::BTreeMap<usize, Notice>,
    /// The servers the project's own paths may reach (D-127): the project and mapset
    /// folders' and those the app trusts. Other network paths count as missing.
    trust: NetworkTrust,
    /// What every slider body in the open difficulty actually plays right now (D-148).
    slider_plays: std::collections::BTreeMap<Ms, hs_export::SliderBodyPlay>,
    /// Sample waveforms by stored path, with the stamp of the file they came from
    /// (D-203).
    waves: std::collections::HashMap<PathBuf, (Option<FileStamp>, Arc<crate::SampleWave>)>,
    /// The pattern looping in preview, if any (D-206).
    pattern_loop: Option<PatternLoop>,
}

/// A pattern looping in preview (D-206).
#[derive(Debug, Clone, Copy, PartialEq)]
struct PatternLoop {
    pattern: hs_core::PatternId,
    /// Where the tempo was read, in song ms.
    at_ms: f64,
    beat_ms: f64,
    length_ms: f64,
}

/// What reloading one linked MIDI file does or did (§12.12), for the toast.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LinkReport {
    pub index: usize,
    /// The file's name.
    pub name: String,
    pub added: usize,
    pub removed: usize,
    pub changed: usize,
    /// Items the file changed that the user had changed too, left alone.
    pub kept: usize,
    /// Items for deleted channels, skipped.
    pub missing: usize,
    /// Sources the link has no mapping for, such as a new drum key.
    pub new_sources: usize,
}

/// A link's file run through the stored import: its hash, the reload, and what it
/// produces now.
struct LinkRun {
    sha256: String,
    plan: hs_core::midi::ReloadPlan,
    produced: Vec<hs_core::midi::Produced>,
    new_sources: usize,
}

/// The parts of the import summary (§12.9) that need the project and mapset.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImportStatus {
    /// Notes on keys their channel's kit has no sample for.
    pub out_of_range: usize,
    /// Imported moments no object plays in the difficulty that misses the most, and its
    /// name.
    pub on_no_object: Option<(String, usize)>,
    /// Custom indices the enabled difficulties need now, and with the import.
    pub indices: (usize, usize),
}

/// Enough of a file's metadata to notice it was replaced.
#[derive(Debug, Clone, PartialEq)]
struct FileStamp {
    path: PathBuf,
    len: u64,
    modified: Option<std::time::SystemTime>,
}

impl FileStamp {
    fn of(path: &Path) -> Option<Self> {
        let meta = std::fs::metadata(path).ok()?;
        Some(Self {
            path: path.to_path_buf(),
            len: meta.len(),
            modified: meta.modified().ok(),
        })
    }
}

#[derive(Serialize)]
pub struct Workspace<'a> {
    project: &'a Project,
    file: &'a Path,
    pub active_diff: Option<&'a str>,
    pub available_diffs: Vec<&'a str>,
    pub redlines: &'a [Redline],
    pub timeline: Option<&'a DiffTimeline>,
    pub projection: Option<Projection>,
    pub events: Option<Vec<(u32, Ms)>>,
    pub length_ms: f64,
    waveform_version: u32,
    pub stem_ready: bool,
    /// The separated stem no longer matches the song: the song changed (D-73), or the
    /// stem came from an older decode with frames missing (D-111).
    pub stem_outdated: bool,
    /// True when the active difficulty plays a different audio file than the project's
    /// reference song (so the reference drum stem does not apply here, D-193).
    pub active_audio_differs: bool,
    /// File name of the active layer's song audio (e.g. `audio 0.9x.mp3`).
    pub active_audio_name: Option<String>,
    /// File name of the Base reference song audio (e.g. `audio.ogg`).
    pub reference_audio_name: Option<String>,
    pub can_undo: bool,
    pub can_redo: bool,
    pub dirty: bool,
    pub warnings: Vec<Notice>,
}

#[derive(Serialize)]
pub struct CompletedExport {
    pub report: ExportReport,
    pub warning: Option<Notice>,
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn directory(path: &Path) -> Result<PathBuf, String> {
    let resolved = path
        .canonicalize()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if !resolved.is_dir() {
        return Err(format!("{} is not a folder", path.display()));
    }
    Ok(resolved)
}

/// A project whose mapset folder is gone, as [`moved_mapset`] reports it.
#[derive(Debug, Clone, PartialEq)]
pub struct MovedMapset {
    pub name: String,
    /// The folder the project names, which no longer exists.
    pub mapset_dir: PathBuf,
    /// The project's difficulty files, to recognise the mapset elsewhere.
    pub diff_files: Vec<String>,
}

/// Outcome of [`Session::open_or_moved`]: either the opened session, or a missing/untrusted
/// mapset that the shell should locate first (D-82, D-127), without parsing `project.json` twice.
pub enum OpenOutcome {
    Opened(Box<Session>),
    Moved(MovedMapset),
}

/// `Some` when the project at `path` reads but its mapset folder is missing, so the
/// shell can look for the mapset before opening it (D-82). Any other problem is left
/// for [`Session::open`] to report. A mapset on a network server `trust` doesn't
/// allow counts as missing, and is never looked at (D-127).
pub fn moved_mapset(path: &Path, trust: &NetworkTrust) -> Option<MovedMapset> {
    let file = path.canonicalize().ok()?;
    let project = Project::load(&file).ok()?;
    moved_mapset_for(&file, &project, trust)
}

fn moved_mapset_for(file: &Path, project: &Project, trust: &NetworkTrust) -> Option<MovedMapset> {
    let mapset_dir = hs_core::paths::join_stored(file.parent()?, &project.mapset_dir);
    let mut trust = trust.clone();
    trust.trust(file);
    (!trust.allows(&mapset_dir) || !mapset_dir.is_dir()).then(|| MovedMapset {
        name: project.name.clone(),
        mapset_dir: project.mapset_dir.clone(),
        diff_files: project.diffs.iter().map(|d| d.file.clone()).collect(),
    })
}

/// `path` with symlinks resolved, as a file watcher may report it (macOS FSEvents says
/// `/private/var/…` for `/var/…`). A file that isn't there yet resolves through its
/// folder; with neither, there is nothing to report.
fn resolved(path: &Path) -> Option<PathBuf> {
    path.canonicalize().ok().or_else(|| {
        let folder = path.parent()?.canonicalize().ok()?;
        Some(folder.join(path.file_name()?))
    })
}

fn outside_mapset(dir: &Path, mapset: &Path) -> Result<(), String> {
    if dir.starts_with(mapset) {
        return Err("Choose a project location outside the mapset folder.".into());
    }
    Ok(())
}

impl Session {
    pub fn create(
        on_change: OnMapsetChange,
        mapset_dir: &Path,
        path: &Path,
        skin_dir: Option<PathBuf>,
    ) -> Result<Self, String> {
        Self::create_with_reference(on_change, mapset_dir, path, skin_dir, None)
    }

    /// Creates a new project, optionally locking its song audio and base timing to
    /// `reference_diff` (chosen by the user when the mapset has multiple song audio files).
    pub fn create_with_reference(
        on_change: OnMapsetChange,
        mapset_dir: &Path,
        path: &Path,
        skin_dir: Option<PathBuf>,
        reference_diff: Option<String>,
    ) -> Result<Self, String> {
        let mapset_dir = directory(mapset_dir)?;
        let mapset = read_targets(&mapset_dir)?;
        let reference_diff = reference_diff
            .filter(|f| is_filename(f) && is_osu(Path::new(f)))
            .and_then(|f| mapset.reference_file(Some(&f)).map(str::to_owned));
        let reference = mapset
            .reference_for(reference_diff.as_deref())
            .expect("read_targets found a difficulty");
        let parent = directory(path.parent().ok_or("Choose a project location.")?)?;
        outside_mapset(&parent, &mapset_dir)?;
        let mut folder = path
            .file_name()
            .ok_or("Choose a project name.")?
            .to_os_string();
        if !path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.eq_ignore_ascii_case("hsproj"))
        {
            folder.push(".hsproj");
        }
        let project_dir = parent.join(folder);
        let file = project_dir.join("project.json");
        let name = reference.title.clone().unwrap_or_else(|| {
            mapset_dir
                .file_name()
                .map_or_else(|| "Untitled".into(), |n| n.to_string_lossy().into_owned())
        });
        let mut project = Project::new(name, mapset_dir);
        project.audio.reference_diff = reference_diff;
        mapset.update_profiles(&mut project);
        std::fs::create_dir(&project_dir).map_err(|e| format!("{}: {e}", project_dir.display()))?;
        if let Err(e) = project.save(&file) {
            let _ = std::fs::remove_dir(&project_dir);
            return Err(err(e));
        }
        let trust = NetworkTrust::default();
        Ok(Self::new(
            on_change, file, project, mapset, skin_dir, &trust,
        ))
    }

    /// Opens a project. With no app-wide skin folder yet, a format-1 project's own
    /// `skin_dir` is used instead; the caller adopts it as the app setting (D-40).
    /// `trust` is the servers the project's network paths may reach (D-127).
    pub fn open(
        on_change: OnMapsetChange,
        path: &Path,
        skin_dir: Option<PathBuf>,
        trust: &NetworkTrust,
    ) -> Result<Self, String> {
        Self::open_at(on_change, path, skin_dir, None, trust)
    }

    /// Opens a project in a single `project.json` parse, returning [`OpenOutcome::Moved`]
    /// if its mapset folder is missing or untrusted (D-82, D-127).
    pub fn open_or_moved(
        on_change: OnMapsetChange,
        path: &Path,
        skin_dir: Option<PathBuf>,
        trust: &NetworkTrust,
    ) -> Result<OpenOutcome, String> {
        let file = path.canonicalize().map_err(err)?;
        let project = Project::load(&file).map_err(err)?;
        if let Some(moved) = moved_mapset_for(&file, &project, trust) {
            return Ok(OpenOutcome::Moved(moved));
        }
        Self::open_loaded(on_change, file, project, skin_dir, None, trust)
            .map(|s| OpenOutcome::Opened(Box::new(s)))
    }

    /// Opens a project whose mapset folder moved, with the mapset at `mapset` (D-82).
    /// The new folder is an unsaved change, so saving the project keeps it.
    pub fn open_relocated(
        on_change: OnMapsetChange,
        path: &Path,
        skin_dir: Option<PathBuf>,
        mapset: &Path,
        trust: &NetworkTrust,
    ) -> Result<Self, String> {
        Self::open_at(on_change, path, skin_dir, Some(mapset), trust)
    }

    fn open_at(
        on_change: OnMapsetChange,
        path: &Path,
        skin_dir: Option<PathBuf>,
        relocated: Option<&Path>,
        trust: &NetworkTrust,
    ) -> Result<Self, String> {
        let file = path.canonicalize().map_err(err)?;
        let project = Project::load(&file).map_err(err)?;
        Self::open_loaded(on_change, file, project, skin_dir, relocated, trust)
    }

    fn open_loaded(
        on_change: OnMapsetChange,
        file: PathBuf,
        mut project: Project,
        skin_dir: Option<PathBuf>,
        relocated: Option<&Path>,
        trust: &NetworkTrust,
    ) -> Result<Self, String> {
        let root = file.parent().ok_or("Project file has no parent folder.")?;
        let mut trust = trust.clone();
        trust.trust(root);
        if let Some(dir) = relocated {
            // The shell asked the user for this folder.
            trust.trust(dir);
        }
        let legacy = project
            .legacy_skin_dir
            .take()
            .map(|p| hs_core::paths::join_stored(root, &p))
            .filter(|p| trust.allows(p));
        let skin_dir = skin_dir.or(legacy);
        let stored_mapset = project.mapset_dir.clone();
        project.mapset_dir = match relocated {
            Some(dir) => {
                let dir = directory(dir)?;
                read_targets(&dir)?;
                dir
            }
            None => {
                let dir = hs_core::paths::join_stored(root, &project.mapset_dir);
                if !trust.allows(&dir) {
                    return Err(untrusted_message(&dir));
                }
                directory(&dir)?
            }
        };
        outside_mapset(root, &project.mapset_dir)?;
        if let Some(invalid) = project
            .diffs
            .iter()
            .find(|d| !is_filename(&d.file) || !is_osu(Path::new(&d.file)))
        {
            return Err(format!(
                "Invalid difficulty filename in project: {}",
                invalid.file
            ));
        }
        if let Some(ref_diff) = &project.audio.reference_diff
            && (!is_filename(ref_diff) || !is_osu(Path::new(ref_diff)))
        {
            return Err(format!(
                "Invalid reference difficulty filename in project: {ref_diff}"
            ));
        }
        let mapset = Mapset::read(&project.mapset_dir)?;
        let mut session = Self::new(on_change, file, project, mapset, skin_dir, &trust);
        if relocated.is_some() {
            session.saved.mapset_dir = stored_mapset;
        }
        Ok(session)
    }

    fn new(
        on_change: OnMapsetChange,
        file: PathBuf,
        mut project: Project,
        mapset: Mapset,
        skin_dir: Option<PathBuf>,
        trust: &NetworkTrust,
    ) -> Self {
        let mut trust = trust.clone();
        trust.trust(&file);
        trust.trust(&project.mapset_dir);
        mapset.update_profiles(&mut project);
        let mut library =
            SampleLibrary::new(file.parent().expect("project file has a parent"), None);
        library.set_trust(trust.clone());
        let mut keysounds = Keysounds::default();
        keysounds.set_trust(trust.clone());
        let mut session = Self {
            saved: project.clone(),
            project,
            file,
            history: History::default(),
            mapset,
            active: None,
            library,
            playback: Playback::new(),
            pending_export: None,
            watcher: None,
            watch_warning: None,
            on_change,
            skin_dir,
            song_hash: None,
            keysounds,
            instruments: InstrumentStatus::default(),
            import: None,
            hs_import: None,
            shown: None,
            import_status: ImportStatus::default(),
            trimmed: None,
            import_colour: |_| "#4dd6c8",
            link_watcher: None,
            watched_links: Vec::new(),
            link_warnings: std::collections::BTreeMap::new(),
            trust,
            slider_plays: std::collections::BTreeMap::new(),
            waves: std::collections::HashMap::new(),
            pattern_loop: None,
        };
        session.watch();
        session.sync_playback();
        session
    }

    /// What every slider body in the open difficulty actually plays right now (D-148).
    pub fn slider_plays(&self) -> &std::collections::BTreeMap<Ms, hs_export::SliderBodyPlay> {
        &self.slider_plays
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    pub fn skin_dir(&self) -> Option<&Path> {
        self.skin_dir.as_deref()
    }

    pub fn set_skin_dir(&mut self, dir: Option<PathBuf>) {
        if self.skin_dir != dir {
            self.skin_dir = dir;
            self.pending_export = None;
            self.sync_playback();
        }
    }

    /// The servers the app trusts (D-127), when the user chooses something on a new
    /// one or changes a folder setting. The project and mapset folders' stay trusted.
    pub fn set_network_trust(&mut self, mut trust: NetworkTrust) {
        trust.trust(&self.file);
        trust.trust(&self.project.mapset_dir);
        if trust == self.trust {
            return;
        }
        self.trust = trust;
        self.library.set_trust(self.trust.clone());
        self.keysounds.set_trust(self.trust.clone());
        self.watched_links.clear();
        self.pending_export = None;
        self.sync_playback();
    }

    fn root(&self) -> &Path {
        self.file.parent().expect("project file has a parent")
    }

    fn watch(&mut self) {
        self.watcher = None;
        self.watch_warning = None;
        let on_change = Arc::clone(&self.on_change);
        let dir = self.project.mapset_dir.clone();
        let watch = notify::recommended_watcher(move |event: notify::Result<Event>| {
            let relevant = event.as_ref().map_or(true, |e| {
                !matches!(e.kind, EventKind::Access(_))
                    && (e.need_rescan()
                        || e.paths
                            .iter()
                            .any(|p| is_osu(p) || crate::library::is_audio(p)))
            });
            if relevant {
                on_change(&dir);
            }
        })
        .and_then(|mut watcher| {
            watcher.watch(&self.project.mapset_dir, RecursiveMode::NonRecursive)?;
            Ok(watcher)
        });
        match watch {
            Ok(watcher) => self.watcher = Some(watcher),
            Err(e) => {
                self.watch_warning = Some(Notice::LiveSyncUnavailable {
                    detail: e.to_string(),
                })
            }
        }
    }

    pub fn refresh(&mut self) -> Result<(), String> {
        let mapset = Mapset::read(&self.project.mapset_dir)?;
        self.load_mapset(mapset);
        Ok(())
    }

    fn clear_library(&mut self) {
        self.library.clear();
        self.waves.clear();
    }

    fn load_mapset(&mut self, mapset: Mapset) {
        self.stop_pattern_loop();
        self.pending_export = None;
        self.mapset = mapset;
        self.mapset.update_profiles(&mut self.project);
        if self
            .active
            .as_deref()
            .is_some_and(|f| self.project.diff(f).is_none())
        {
            self.active = None;
        }
        self.clear_library();
        self.playback.clear_samples();
        self.keysounds.forget();
        self.sync_playback();
    }

    /// Points the project at another mapset folder (D-67), e.g. the real mapset after
    /// working from a copy. Difficulties the new folder lacks lose their profile unless
    /// it holds settings or overrides. Channels, hits and the envelope are untouched.
    /// Undo moves back to the previous folder.
    pub fn set_mapset(&mut self, dir: &Path) -> Result<(), String> {
        let dir = directory(dir)?;
        if dir == self.project.mapset_dir {
            return Ok(());
        }
        outside_mapset(self.root(), &dir)?;
        let mapset = read_targets(&dir)?;
        let before = self.project.clone();
        self.trust.trust(&dir);
        self.library.set_trust(self.trust.clone());
        self.keysounds.set_trust(self.trust.clone());
        self.project.mapset_dir = dir;
        self.project.audio.reference_diff = None;
        self.project.diffs.retain(|d| {
            mapset.diffs.contains_key(&d.file) || *d != hs_core::DiffProfile::new(&d.file, &d.label)
        });
        self.history.record(before);
        self.load_mapset(mapset);
        self.watch();
        Ok(())
    }

    /// The project as shown: with a pending MIDI import applied (§12.9).
    pub fn shown(&self) -> &Project {
        self.shown.as_ref().unwrap_or(&self.project)
    }

    pub fn workspace(&self) -> Workspace<'_> {
        let shown = self.shown();
        let profile = self.active.as_deref().and_then(|file| shown.diff(file));
        let difficulty = self
            .active
            .as_deref()
            .and_then(|file| self.mapset.diffs.get(file));
        let reference = self.reference();
        let timing = difficulty.or(reference);
        let events = profile.map(|p| p.apply_overrides(shown.base_events()));
        let last_event = shown
            .base_events()
            .chain(events.iter().flatten().copied())
            .map(|(_, t)| t)
            .max()
            .unwrap_or_default();
        let last_object = timing
            .and_then(|d| d.timeline.edges.last())
            .map_or(0, |e| e.time);
        let mut warnings = self
            .mapset
            .warnings_for(self.project.audio.reference_diff.as_deref());
        warnings.extend(self.watch_warning.iter().cloned());
        warnings.extend(self.playback.warnings());
        warnings.extend(self.instruments.warnings(shown));
        warnings.extend(self.link_warnings.values().cloned());
        let song_changed = self.stem_song_changed();
        let length_differs = self.stem_length_differs();
        if song_changed {
            warnings.push(Notice::StemSongChanged);
        } else if length_differs {
            warnings.push(Notice::StemDrifted);
        }
        let stem_outdated = song_changed || length_differs;
        for d in &shown.diffs {
            if !self.mapset.diffs.contains_key(&d.file) {
                warnings.push(Notice::MissingDiff {
                    diff: d.label.clone(),
                });
            }
        }
        Workspace {
            project: shown,
            file: &self.file,
            active_diff: self.active.as_deref(),
            available_diffs: self.mapset.diffs.keys().map(String::as_str).collect(),
            redlines: timing.map_or(&[], |d| d.timeline.redlines.as_slice()),
            timeline: difficulty.map(|d| &d.timeline),
            projection: profile
                .zip(difficulty)
                .map(|(p, d)| project(shown, p, &d.timeline)),
            events,
            length_ms: self
                .playback
                .length_ms()
                .max(f64::from(last_event.max(last_object)) + 1000.0),
            waveform_version: self.playback.waveform_version,
            stem_ready: self.playback.stem_ready(),
            stem_outdated,
            active_audio_differs: self.active_audio_differs(),
            active_audio_name: self.active_audio_name(),
            reference_audio_name: self.reference_audio_name(),
            can_undo: self.history.can_undo(),
            can_redo: self.history.can_redo(),
            dirty: self.dirty(),
            warnings,
        }
    }

    /// The project's reference difficulty: `audio.reference_diff` when present in the
    /// mapset, else the mapset's majority-audio reference difficulty.
    fn reference(&self) -> Option<&crate::mapset::Difficulty> {
        self.mapset
            .reference_for(self.project.audio.reference_diff.as_deref())
    }

    /// Distinct song audio files in the open mapset (for Project settings when a mapset
    /// has rate-changed or alternate-audio diffs).
    pub fn audio_choices(&self) -> Vec<crate::mapset::AudioChoice> {
        self.mapset
            .audio_choices(self.project.audio.reference_diff.as_deref())
    }

    /// The reference difficulty's filename currently in use.
    pub fn reference_file(&self) -> Option<&str> {
        self.mapset
            .reference_file(self.project.audio.reference_diff.as_deref())
    }

    /// True when the active difficulty uses a different audio file than Base (D-193).
    pub fn active_audio_differs(&self) -> bool {
        self.active.is_some() && self.active_audio() != self.song()
    }

    /// File name of the active layer's song audio, if known.
    pub fn active_audio_name(&self) -> Option<String> {
        self.active_audio()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
    }

    /// File name of the Base reference song audio, if known.
    pub fn reference_audio_name(&self) -> Option<String> {
        self.song()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
    }

    /// The difficulty whose timing the timeline shows: the active one, or the
    /// reference difficulty on `Base` (D-159). An active difficulty missing from the
    /// mapset has none, rather than showing another difficulty's cues.
    fn timing_difficulty(&self) -> Option<&crate::mapset::Difficulty> {
        match self.active.as_deref() {
            Some(file) => self.mapset.diffs.get(file),
            None => self.reference(),
        }
    }

    /// What each channel's level curve costs (D-179): the custom indices the shown
    /// project needs, and how many it would need without that channel's curve. Only
    /// channels with a curve are listed; packing all difficulties once more per curve.
    pub fn level_costs(&self) -> std::collections::BTreeMap<hs_core::ChannelId, (usize, usize)> {
        self.costs(
            |c| !c.level.is_empty(),
            |c| c.level = hs_core::VolumeEnvelope::default(),
        )
    }

    /// What each *Mix in* rule costs (D-178, D-188): the custom indices the shown
    /// project needs, and how many it would need with that channel on Keep. Only
    /// channels on Mix in are listed.
    pub fn stacked_costs(&self) -> std::collections::BTreeMap<hs_core::ChannelId, (usize, usize)> {
        self.costs(
            |c| c.stacked == hs_core::Stacked::Mix,
            |c| c.stacked = hs_core::Stacked::Keep,
        )
    }

    /// The custom indices the shown project needs, and for each channel `chosen` picks,
    /// how many it would need with `undo` applied to that channel alone.
    fn costs(
        &self,
        chosen: impl Fn(&hs_core::Channel) -> bool,
        undo: impl Fn(&mut hs_core::Channel),
    ) -> std::collections::BTreeMap<hs_core::ChannelId, (usize, usize)> {
        let shown = self.shown();
        let picked: Vec<hs_core::ChannelId> = shown
            .channels
            .iter()
            .filter(|c| chosen(c))
            .map(|c| c.id)
            .collect();
        if picked.is_empty() {
            return Default::default();
        }
        let count = |p: &Project| {
            hs_export::custom_index_count(
                p,
                p.diffs
                    .iter()
                    .filter_map(|d| Some((d, &self.mapset.diffs.get(&d.file)?.timeline))),
            )
        };
        let with = count(shown);
        picked
            .into_iter()
            .map(|id| {
                let mut other = shown.clone();
                if let Some(channel) = other.channel_mut(id) {
                    undo(channel);
                }
                (id, (with, count(&other)))
            })
            .collect()
    }

    /// Editor bookmarks of the active difficulty, or of the reference on `Base`; sorted (D-159).
    pub fn bookmarks(&self) -> Arc<Vec<Ms>> {
        self.timing_difficulty()
            .map_or_else(Arc::default, |d| Arc::clone(&d.bookmarks))
    }

    /// Kiai ranges of the active difficulty, or of the reference on `Base`; an open
    /// range ends at `i32::MAX` (D-159).
    pub fn kiai_ranges(&self) -> Arc<Vec<(Ms, Ms)>> {
        self.timing_difficulty()
            .map_or_else(Arc::default, |d| Arc::clone(&d.kiai_ranges))
    }

    /// Every difficulty's bookmarks and Kiai ranges, so the Base layer's ruler can follow
    /// the difficulty its Guide strip shows (D-154, D-159).
    pub fn guide_cues(&self) -> std::collections::BTreeMap<String, GuideCues> {
        self.mapset
            .diffs
            .iter()
            .map(|(file, d)| {
                (
                    file.clone(),
                    (Arc::clone(&d.bookmarks), Arc::clone(&d.kiai_ranges)),
                )
            })
            .collect()
    }

    pub fn waveform(&self) -> Waveform<'_> {
        self.playback.waveform(self.project.audio.monitor)
    }

    /// Used for layer badges and review outside the active difficulty (D-49, D-50).
    pub fn projection_for(&self, file: &str) -> Option<Projection> {
        let shown = self.shown();
        let profile = shown.diff(file)?;
        let difficulty = self.mapset.diffs.get(file)?;
        Some(project(shown, profile, &difficulty.timeline))
    }

    pub fn save(&mut self) -> Result<(), String> {
        self.project.save(&self.file).map_err(err)?;
        self.saved.clone_from(&self.project);
        Ok(())
    }

    /// Whether the project has changes that aren't saved. Monitoring-only controls
    /// (mute, solo, monitor source; D-14a), layout (row heights, D-176; folded groups,
    /// D-177) and the monotonic id counters don't mark a saved project dirty.
    pub fn dirty(&self) -> bool {
        !projects_same_saved(&self.project, &self.saved)
    }

    /// Puts a recovered project (D-131) on top of the one on disk, as unsaved changes
    /// that the user may save or discard. The mapset folder stays the one this session
    /// opened; undo starts afresh.
    pub fn restore(&mut self, mut project: Project) {
        self.stop_pattern_loop();
        project.mapset_dir = self.project.mapset_dir.clone();
        project
            .diffs
            .retain(|d| crate::mapset::is_filename(&d.file) && is_osu(Path::new(&d.file)));
        if project
            .audio
            .reference_diff
            .as_deref()
            .is_some_and(|f| !crate::mapset::is_filename(f) || !is_osu(Path::new(f)))
        {
            project.audio.reference_diff = None;
        }
        self.mapset.update_profiles(&mut project);
        self.project = project;
        self.history = History::default();
        self.pending_export = None;
        self.import = None;
        if self.hs_import.take().is_some() {
            self.clear_library();
        }
        self.shown = None;
        self.link_warnings.clear();
        if self
            .active
            .as_deref()
            .is_some_and(|f| self.project.diff(f).is_none())
        {
            self.active = None;
        }
        self.watched_links.clear();
        self.sync_playback();
    }

    pub fn select_diff(&mut self, file: Option<String>) -> Result<(), String> {
        if self.hs_import.is_some() && file.is_some() {
            return Err(
                "Finish or cancel the hitsound import before switching to a difficulty.".into(),
            );
        }
        if file
            .as_deref()
            .is_some_and(|f| self.project.diff(f).is_none())
        {
            return Err("This difficulty is outside the project.".into());
        }
        self.active = file;
        self.sync_tracks();
        self.sync_preview();
        Ok(())
    }

    pub fn edit(&mut self, edit: &Edit) -> Result<(), String> {
        let before = self.project.clone();
        if let Err(e) = self.project.apply(edit) {
            // The import's new channels exist only in the shown project until Import.
            if let hs_core::EditError::NoChannel(id) = e
                && id >= self.project.next_channel_id
            {
                if self.import.is_some() {
                    return Err("That channel comes with the MIDI import. Import it first, or cancel the import.".into());
                }
                if self.hs_import.is_some() {
                    return Err("That channel comes with the hitsound import. Import it first, or cancel the import.".into());
                }
            }
            return Err(err(e));
        }
        if self.project != before {
            if edit.undoable() {
                self.history.record(before);
                self.pending_export = None;
            }
            // A removed difficulty can't stay open (D-173).
            if self
                .active
                .as_deref()
                .is_some_and(|f| self.project.diff(f).is_none())
            {
                self.active = None;
            }
            self.sync_playback();
        }
        Ok(())
    }

    pub fn step_history(&mut self, redo: bool) {
        let before = self.project.clone();
        let changed = if redo {
            self.history.redo(&mut self.project)
        } else {
            self.history.undo(&mut self.project)
        };
        if changed {
            // Disk discoveries, exports, monitor controls and row heights (D-176) live
            // outside edit history.
            self.project.audio.monitor = before.audio.monitor;
            self.project.schema.clone_from(&before.schema);
            self.project.next_channel_id = self.project.next_channel_id.max(before.next_channel_id);
            // Ids are never reused (D-177, D-181), across undo too.
            self.project.next_group_id = self.project.next_group_id.max(before.next_group_id);
            self.project.next_pattern_id = self.project.next_pattern_id.max(before.next_pattern_id);
            self.project.next_clip_id = self.project.next_clip_id.max(before.next_clip_id);
            for channel in &mut self.project.channels {
                if let Some(current) = before.channels.iter().find(|c| c.id == channel.id) {
                    channel.muted = current.muted;
                    channel.solo = current.solo;
                    channel.row_height = current.row_height;
                }
            }
            // A group's fold is layout too (D-177).
            for group in &mut self.project.groups {
                if let Some(current) = before.groups.iter().find(|g| g.id == group.id) {
                    group.folded = current.folded;
                }
            }
            if self.project.mapset_dir != before.mapset_dir {
                // D-67: the mapset folder is part of the history, so follow it on disk.
                match Mapset::read(&self.project.mapset_dir) {
                    Ok(mapset) => {
                        self.link_warnings
                            .retain(|&i, _| i < self.project.midi_links.len());
                        self.load_mapset(mapset);
                        self.watch();
                        return;
                    }
                    Err(_) => {
                        // Reverse the history step rather than mixing old diffs with the current mapset.
                        if redo {
                            self.history.undo(&mut self.project);
                        } else {
                            self.history.redo(&mut self.project);
                        }
                        self.project = before;
                        return;
                    }
                }
            }
            self.link_warnings
                .retain(|&i, _| i < self.project.midi_links.len());
            self.mapset.update_profiles(&mut self.project);
            self.pending_export = None;
            self.sync_playback();
        }
    }

    fn sync_playback(&mut self) {
        self.sync_import();
        self.watch_links();
        // Runs on the worker thread, so a render shows as the app's busy state (§6).
        self.keysounds.forget_failures();
        let shown = self.shown.as_ref().unwrap_or(&self.project);
        // While a hitsound import is open, its preview instrument kits are seeded
        // directly in memory (D-141), so `keysounds.prepare` only touches the committed
        // project's instruments until the user clicks Import.
        let instruments_project = if self.hs_import.is_some() {
            &self.project
        } else {
            shown
        };
        self.instruments = self.keysounds.prepare(
            self.file.parent().expect("project file has a parent"),
            instruments_project,
        );
        self.library.forget_failures();
        self.playback.forget_failures();
        if self.library.skin_dir() != self.skin_dir.as_deref() {
            self.library.set_skin_dir(self.skin_dir.clone());
            self.playback.clear_samples();
        }
        self.hash_song();
        self.sync_tracks();
        self.sync_preview();
    }

    /// Loads the active layer's song audio track (and drum stem when the active layer
    /// shares the project's reference song). Switching between difficulties that share
    /// the same audio file is a no-op because `Track::load` caches by path and stamp.
    fn sync_tracks(&mut self) {
        let original = self.active_audio().map(Path::to_path_buf);
        let same_song = original.as_deref() == self.song();
        let stem_matches_song = same_song
            && self
                .stem_song_hashes(original.as_deref())
                .is_some_and(|(stem_hash, song_hash)| stem_hash == song_hash);
        let stem = same_song
            .then(|| {
                self.project
                    .audio
                    .stem
                    .as_ref()
                    .map(|p| hs_core::paths::join_stored(self.root(), p))
                    .filter(|p| self.trust.allows(p))
            })
            .flatten();
        self.playback.sync_project_tracks(
            original.as_deref(),
            stem.as_deref(),
            self.project.audio.monitor,
            stem_matches_song,
        );
    }

    /// The song the stem is separated from and monitored against on `Base`.
    fn song(&self) -> Option<&Path> {
        self.reference().and_then(|d| d.audio.as_deref())
    }

    /// The audio track for the active layer: the active difficulty's own `AudioFilename`
    /// when viewing a difficulty, else the project's reference song on `Base`.
    fn active_audio(&self) -> Option<&Path> {
        self.active
            .as_deref()
            .and_then(|file| self.mapset.diffs.get(file))
            .and_then(|d| d.audio.as_deref())
            .or_else(|| self.song())
    }

    /// Re-hashes the song when the stem is a separated one and the song file changed.
    fn hash_song(&mut self) {
        if self.project.audio.stem_origin.is_none() {
            return;
        }
        let stamp = self.song().and_then(FileStamp::of);
        if self.song_hash.as_ref().map(|(s, _)| s) == stamp.as_ref() {
            return;
        }
        self.song_hash = stamp.and_then(|stamp| {
            let hash = separation::sha256_file(&stamp.path).ok()?;
            Some((stamp, hash))
        });
    }

    fn stem_song_hashes(&self, song: Option<&Path>) -> Option<(&str, &str)> {
        let StemOrigin::Separated { song_sha256, .. } = self.project.audio.stem_origin.as_ref()?;
        let (stamp, hash) = self.song_hash.as_ref()?;
        (stamp.path == song?).then_some((song_sha256.as_str(), hash.as_str()))
    }

    /// The song changed since its stem was separated (D-73).
    fn stem_song_changed(&self) -> bool {
        self.stem_song_hashes(self.song())
            .is_some_and(|(stem_hash, song_hash)| stem_hash != song_hash)
    }

    /// The stem was separated from this song but is not its length: it came from an
    /// older decode that dropped frames, so it drifts against the song (D-111).
    fn stem_length_differs(&self) -> bool {
        self.stem_song_hashes(self.song())
            .is_some_and(|(stem_hash, song_hash)| stem_hash == song_hash)
            && self.playback.stem_length_differs()
    }

    /// What a drum separation needs (D-70). `model` is the user's ONNX export (D-71),
    /// `runtime` the bundled `onnxruntime.dll`. Run the request on its own thread
    /// ([`separation::Separation`]) and pass its result to [`Self::apply_separation`].
    pub fn separation_request(
        &self,
        model: &Path,
        runtime: &Path,
    ) -> Result<separation::Request, String> {
        let song = self
            .song()
            .ok_or("The reference difficulty has no readable song (AudioFilename) to separate.")?;
        if !model.is_file() {
            return Err(format!(
                "The drums model {} is missing. Choose it again in Settings.",
                model.display()
            ));
        }
        if !runtime.is_file() {
            return Err(format!(
                "ONNX Runtime is missing ({}). Reinstall hitsounds-rs to separate stems.",
                runtime.display()
            ));
        }
        let known = std::iter::once(&self.project)
            .chain(std::iter::once(&self.saved))
            .chain(self.history.states())
            .filter_map(|p| Some((p.audio.stem.clone()?, p.audio.stem_origin.clone()?)))
            .filter(|(p, _)| {
                self.trust
                    .allows(&hs_core::paths::join_stored(self.root(), p))
            })
            .collect();
        Ok(separation::Request {
            root: self.root().to_path_buf(),
            song: song.to_path_buf(),
            model: model.to_path_buf(),
            runtime: runtime.to_path_buf(),
            known,
        })
    }

    /// Makes a finished separation the project's stem, as one undo step (D-72).
    pub fn apply_separation(&mut self, stem: &SeparatedStem) -> Result<(), String> {
        if stem.root != self.root() {
            return Err("The separated stem belongs to another project.".into());
        }
        if self.song() != Some(stem.song.as_path()) {
            return Err("The song changed while separating. Separate it again.".into());
        }
        self.edit(&Edit::SetStem {
            path: Some(stem.path.clone()),
            origin: Some(stem.origin.clone()),
        })
    }

    fn sync_preview(&mut self) {
        let shown = self.shown.as_ref().unwrap_or(&self.project);
        let diff = self.active.as_ref().and_then(|f| {
            let profile = shown.diff(f)?;
            let d = self.mapset.diffs.get(f)?;
            Some(PreviewDiff {
                profile,
                timeline: &d.timeline,
                objects: &d.objects,
                points: &d.points,
                general_set: d.general_set,
            })
        });
        // The base layer borrows the greenline sets of the reference difficulty (honoring
        // `audio.reference_diff` / majority audio, D-193), falling back to the first
        // enabled difficulty so lone additions sound as they will in export (D-91).
        let base_sets = self
            .reference()
            .or_else(|| {
                shown
                    .diffs
                    .iter()
                    .filter(|d| d.enabled)
                    .chain(&shown.diffs)
                    .find_map(|d| self.mapset.diffs.get(&d.file))
            })
            .map(|d| &d.timeline);
        let (mut preview, slider_plays) = match hs_export::preview_in_project_with_sliders(
            shown,
            diff.as_ref(),
            base_sets,
            self.root(),
        ) {
            Ok((hits, plays)) => (Ok(hits), plays),
            Err(e) => (Err(e), std::collections::BTreeMap::new()),
        };
        if self.active.is_some() && diff.is_none() {
            preview = Ok(Vec::new());
            self.slider_plays.clear();
        } else {
            self.slider_plays = slider_plays;
        }
        self.playback
            .set_schedule(preview, &mut self.library, shown.export.auto_fix);
        self.refresh_pattern_loop();
    }

    pub fn set_monitor(&mut self, monitor: Monitor) -> Result<(), String> {
        if monitor == Monitor::Stems && self.active_audio_differs() {
            return Err("This difficulty uses a different audio file than the drum stem.".into());
        }
        if monitor == Monitor::Stems && !self.playback.stem_ready() {
            return Err("Separate or import a drum stem in Project settings first.".into());
        }
        self.project.audio.monitor = monitor;
        self.playback.monitor(monitor);
        Ok(())
    }

    /// A sample file's waveform (D-203), read once and kept until the file changes.
    /// `path` is as a channel stores it. `None` when it can't be read.
    pub fn sample_wave(&mut self, path: &Path) -> Option<Arc<crate::SampleWave>> {
        let stamp = FileStamp::of(&self.library.resolve_path(path));
        if let Some((seen, wave)) = self.waves.get(path)
            && *seen == stamp
        {
            return Some(Arc::clone(wave));
        }
        // A file replaced on disk is decoded again, shaped copies and all.
        if self.waves.remove(path).is_some() {
            self.library.forget_file(path);
        }
        let raw = self
            .library
            .load(&Source::File {
                path: path.to_path_buf(),
                fx: None,
            })
            .ok()?;
        let wave = Arc::new(crate::SampleWave::of(&raw));
        self.waves
            .insert(path.to_path_buf(), (stamp, Arc::clone(&wave)));
        Some(wave)
    }

    /// What shaping `path` by `fx` gives (D-203): its pre-clip peak, whether it clips,
    /// when its peak plays and how long it lasts, for the Sample section's badges.
    pub fn sample_fx_stats(
        &mut self,
        path: &Path,
        fx: &hs_core::SampleFx,
    ) -> Option<crate::ProcessStats> {
        let wave = self.sample_wave(path)?;
        match fx.to_key() {
            Some(key) => self.library.load_shaped(path, &key).ok().map(|(_, s)| s),
            None => Some(wave.raw_stats),
        }
    }

    /// D-188, D-203: count the shown project once, then undo each shaped file in turn.
    pub fn fx_file_costs(&self) -> std::collections::BTreeMap<hs_core::ChannelId, (usize, usize)> {
        self.shaping_costs(None)
    }

    /// The cost of a single channel's shaping, if it changes the rendered file.
    pub fn fx_file_cost(&self, channel: hs_core::ChannelId) -> Option<(usize, usize)> {
        self.shaping_costs(Some(channel)).get(&channel).copied()
    }

    fn shaping_costs(
        &self,
        only: Option<hs_core::ChannelId>,
    ) -> std::collections::BTreeMap<hs_core::ChannelId, (usize, usize)> {
        self.costs(
            |c| {
                only.is_none_or(|id| id == c.id)
                    && !c.is_instrument()
                    && matches!(c.sample, SampleSource::File { .. })
                    && c.sample_fx.to_key().is_some()
            },
            |c| c.sample_fx = hs_core::SampleFx::default(),
        )
    }

    /// Plays the project's default hitnormal once (D-202): its custom file at its
    /// volume, or the skin hitnormal it stands for. Silence plays nothing.
    pub fn audition_default_hitnormal(&mut self) -> Result<(), String> {
        let default = self.shown().export.default_hitnormal.clone();
        if default.is_silent() {
            return Ok(());
        }
        let point_set = self
            .reference()
            .map_or(osu_format::SampleSet::Auto, |d| d.timeline.point_set_at(0));
        let set = default
            .hitnormal_set(point_set)
            .unwrap_or(osu_format::SampleSet::Soft);
        let audio = self.library.load(&default.source_in(set)).map_err(err)?;
        self.playback
            .audition(&audio, default.fixed_volume().unwrap_or(1.0))
    }

    /// Makes a copy of `path` in `samples/`, silence trimmed (D-180), the project's
    /// default hitnormal (D-202). With no fallback set, empty objects play it too. One
    /// undo step.
    pub fn import_default_hitnormal(&mut self, path: &Path) -> Result<PathBuf, String> {
        let resolved = self.library.resolve_path(path);
        if !self.library.allows(&resolved) {
            return Err(untrusted_message(&resolved));
        }
        let rel = self.copy_audio(&resolved, false, true)?;
        let mut export = self.project.export.clone();
        export.default_hitnormal.source =
            hs_core::DefaultHitnormalSource::File { path: rel.clone() };
        let mut edits = vec![Edit::SetExport { export }];
        if self.project.fallback.is_none() {
            edits.push(Edit::SetFallback {
                channel: hs_core::FallbackTarget::DefaultHitnormal,
            });
        }
        self.library.forget_file(&rel);
        self.waves.remove(&rel);
        self.playback.forget_failures();
        self.edit(&Edit::Batch { edits })?;
        Ok(rel)
    }

    /// Loops `pattern` in preview at the tempo of the red line at `bpm_at_ms` (the
    /// first red line, or 120 BPM, when there is none), through the same packing as
    /// an export (D-26, D-206): mute and solo, shaping, merges, *when stacked* rules and
    /// the default hitnormal all apply. The song pauses; [`Session::stop_pattern_loop`]
    /// or playing the song ends it.
    pub fn start_pattern_loop(
        &mut self,
        pattern: hs_core::PatternId,
        bpm_at_ms: f64,
    ) -> Result<(), String> {
        let resume = self.playback.clock().position_ms;
        let (hits, state) = self.pattern_loop_hits(pattern, bpm_at_ms)?;
        let fix = self.shown().export.auto_fix;
        self.playback
            .start_loop(hits, &mut self.library, fix, state.length_ms, resume)?;
        self.pattern_loop = Some(state);
        Ok(())
    }

    /// Ends a pattern loop and puts the song back where it was (D-206).
    pub fn stop_pattern_loop(&mut self) {
        self.pattern_loop = None;
        self.playback.stop_loop(true);
    }

    /// The pattern looping and the beat it is on, in `[0, beats)` (D-206).
    pub fn pattern_loop(&self) -> Option<(hs_core::PatternId, f64)> {
        let state = self.pattern_loop?;
        self.playback.loop_length_ms()?;
        let at = self
            .playback
            .clock()
            .position_ms
            .rem_euclid(state.length_ms);
        Some((state.pattern, at / state.beat_ms))
    }

    /// Lays a pattern loop again after an edit, or ends it when its pattern is gone.
    fn refresh_pattern_loop(&mut self) {
        let Some(state) = self.pattern_loop else {
            return;
        };
        if self.playback.loop_length_ms().is_none() {
            self.pattern_loop = None;
            return;
        }
        match self.pattern_loop_hits(state.pattern, state.at_ms) {
            Ok((hits, fresh)) => {
                let fix = self.shown().export.auto_fix;
                if self
                    .playback
                    .refresh_loop(hits, &mut self.library, fix, fresh.length_ms)
                    .is_ok()
                {
                    self.pattern_loop = Some(fresh);
                }
            }
            Err(_) => self.stop_pattern_loop(),
        }
    }

    /// The tempo a pattern loop plays at: the red line at `at_ms`, else the first one,
    /// else 120 BPM, as one beat in ms.
    fn loop_beat_ms(&self, at_ms: f64) -> f64 {
        let lines = self.base_redlines();
        let pos = lines.partition_point(|r| r.time <= at_ms);
        lines
            .get(pos.saturating_sub(1))
            .map(|r| r.beat_length)
            .filter(|b| b.is_finite() && *b > 0.0)
            .unwrap_or(500.0)
    }

    /// The previewed hits of one pass of `pattern`, laid from 0 on a virtual project
    /// that holds only them (D-206), and the loop it makes.
    fn pattern_loop_hits(
        &self,
        id: hs_core::PatternId,
        at_ms: f64,
    ) -> Result<(Vec<hs_export::PreviewHit>, PatternLoop), String> {
        let shown = self.shown();
        let pattern = shown
            .pattern(id)
            .ok_or("This pattern no longer exists.")?
            .clone();
        let beat_ms = self.loop_beat_ms(at_ms);
        let length_ms =
            f64::from(pattern.length) / f64::from(hs_core::pattern::TICKS_PER_BEAT) * beat_ms;
        let mut virtual_project = shown.clone();
        virtual_project.clips.clear();
        // The song's own curves are read at song times, which the loop doesn't have.
        virtual_project.volume = hs_core::VolumeEnvelope::default();
        for channel in &mut virtual_project.channels {
            channel.events.clear();
            channel.notes.clear();
            channel.level = hs_core::VolumeEnvelope::default();
        }
        let grid = hs_core::grid::BeatGrid::new(vec![Redline {
            time: 0.0,
            beat_length: beat_ms,
            meter: 4,
        }]);
        let end = length_ms.round() as Ms;
        for (channel, time) in pattern.lay(&virtual_project, 0, end, &grid) {
            if let Some(c) = virtual_project.channel_mut(channel) {
                c.add_event(time);
            }
        }
        // D-91: the base layer's hitnormals take the set the reference gives the song
        // where the loop's tempo was read.
        let sets = DiffTimeline {
            sample_sets: vec![(
                0.0,
                self.reference().map_or(osu_format::SampleSet::Auto, |d| {
                    d.timeline.point_set_at(at_ms.max(0.0) as Ms)
                }),
            )],
            ..DiffTimeline::default()
        };
        let hits = hs_export::preview_in_project(&virtual_project, None, Some(&sets), self.root())
            .map_err(err)?;
        Ok((
            hits,
            PatternLoop {
                pattern: id,
                at_ms,
                beat_ms,
                length_ms,
            },
        ))
    }

    pub fn audition(&mut self, id: u32) -> Result<(), String> {
        let channel = self
            .shown()
            .channel(id)
            .ok_or("This channel no longer exists.")?;
        let source = match &channel.sample {
            SampleSource::SkinDefault => Source::Skin {
                set: channel.sample_set,
                sound: channel.hitsound,
            },
            // D-203: the channel's shaping is heard, as it is exported.
            SampleSource::File { path } => Source::File {
                path: path.clone(),
                fx: channel.sample_fx.to_key(),
            },
        };
        let volume = channel.volume;
        let audio = self.library.load(&source).map_err(err)?;
        self.playback.audition(&audio, volume)
    }

    /// Makes a kit folder the sound of `channel`, keeping its notes (D-99), or of a new
    /// instrument channel on Soft hitwhistle (OQ-13) when `channel` is `None`. The kit's
    /// convention is `middle_c` when the user chose one for it before.
    pub fn use_kit(
        &mut self,
        channel: Option<hs_core::ChannelId>,
        dir: &Path,
        middle_c: Option<hs_core::instrument::MiddleC>,
        color: &str,
    ) -> Result<(hs_core::ChannelId, crate::keysounds::KitScan), String> {
        let mut scan = crate::keysounds::scan_kit(dir, middle_c)?;
        scan.kit.name = crate::keysounds::unique_kit_name(&self.project, &scan.kit.name, dir);
        let name = dir
            .file_name()
            .map_or_else(|| "Instrument".into(), |n| n.to_string_lossy().into_owned());
        let source = hs_core::InstrumentSource::Kit(scan.kit.clone());
        let id = self.use_instrument(channel, source, name, color)?;
        Ok((id, scan))
    }

    /// Makes a SoundFont preset the sound of `channel`, or of a new instrument channel
    /// (D-100).
    pub fn use_soundfont(
        &mut self,
        channel: Option<hs_core::ChannelId>,
        path: &Path,
        bank: u16,
        preset: u8,
        color: &str,
    ) -> Result<hs_core::ChannelId, String> {
        let (source, presets) = crate::keysounds::soundfont_source(path, bank, preset)?;
        let name = presets
            .iter()
            .find(|p| p.bank == bank && p.preset == preset)
            .map_or_else(|| format!("Preset {bank}:{preset}"), |p| p.name.clone());
        self.use_instrument(
            channel,
            hs_core::InstrumentSource::SoundFont(source),
            name,
            color,
        )
    }

    fn use_instrument(
        &mut self,
        channel: Option<hs_core::ChannelId>,
        source: hs_core::InstrumentSource,
        name: String,
        color: &str,
    ) -> Result<hs_core::ChannelId, String> {
        if let Some(id) = channel {
            let current = self
                .project
                .channel(id)
                .ok_or("This channel no longer exists.")?;
            if !current.is_instrument() {
                return Err(
                    "Drop a kit on an instrument channel, or on Add channel to make one.".into(),
                );
            }
            let mut props = hs_core::ChannelProps::from(current);
            props.instrument = Some(source);
            self.edit(&Edit::SetChannel { id, props })?;
            return Ok(id);
        }
        let id = self.project.next_channel_id;
        let mut new = hs_core::Channel::instrument(0, name, Some(source));
        new.color = color.to_owned();
        self.edit(&Edit::AddChannel {
            props: hs_core::ChannelProps::from(&new),
            index: None,
            events: Vec::new(),
            notes: Vec::new(),
        })?;
        Ok(id)
    }

    /// Reads a kit channel's files under another middle-C convention (D-99).
    pub fn set_kit_middle_c(
        &mut self,
        id: hs_core::ChannelId,
        middle_c: hs_core::instrument::MiddleC,
    ) -> Result<PathBuf, String> {
        let channel = self
            .project
            .channel(id)
            .ok_or("This channel no longer exists.")?;
        let Some(hs_core::InstrumentSource::Kit(kit)) = &channel.instrument else {
            return Err("Only a keysound kit has a middle-C convention.".into());
        };
        let library = kit.library_path.clone();
        let mut props = hs_core::ChannelProps::from(channel);
        props.instrument = Some(hs_core::InstrumentSource::Kit(kit.with_middle_c(middle_c)));
        self.edit(&Edit::SetChannel { id, props })?;
        Ok(library)
    }

    /// Plays one key of an instrument channel once, as a note of `length` ms would.
    pub fn audition_note(
        &mut self,
        id: hs_core::ChannelId,
        key: u8,
        length: Ms,
    ) -> Result<(), String> {
        let channel = self
            .shown()
            .channel(id)
            .ok_or("This channel no longer exists.")?;
        let source = channel
            .instrument
            .clone()
            .ok_or("Choose a kit or SoundFont preset for this channel first.")?;
        let volume = channel.volume;
        // Pending hitsound-import kits are seeded directly in `self.library` before commit
        // copies them to `samples/kits/` (D-192). Serve them from memory so clicking keys
        // in the Piano Roll auditions cleanly during preview.
        if self.hs_import.is_some()
            && let hs_core::InstrumentSource::Kit(kit) = &source
            && let Some(variant) = kit.variant_for(length)
            && let Some(key_file) = variant.keys.get(&key)
        {
            let preview_source = Source::File {
                path: kit.copy_path(variant, key_file),
                fx: None,
            };
            if let Ok(audio) = self.library.load(&preview_source) {
                return self.playback.audition(&audio, volume);
            }
        }
        let root = self.root().to_path_buf();
        let file = self.keysounds.file_for(&root, &source, key, length)?;
        let audio = self
            .library
            .load(&Source::File {
                path: file,
                fx: None,
            })
            .map_err(err)?;
        self.playback.audition(&audio, volume)
    }

    /// The object times of every difficulty, for the piano roll's guide lines (D-97).
    /// Reads a MIDI file into the import tab (D-101). It lands on the open layer; in a
    /// difficulty only drums import, as that difficulty's hits (§12.13).
    pub fn begin_import(&mut self, path: &Path, colour: ColourFor) -> Result<(), String> {
        if self.hs_import.is_some() {
            return Err("Finish or cancel the hitsound import first.".into());
        }
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let sha256 = separation::sha256_bytes(&bytes);
        let mut pending =
            PendingImport::new(path, &bytes, sha256, &self.project, self.active.clone())?;
        pending.stored_path = self.link_store_path(path);
        self.import = Some(pending);
        self.import_colour = colour;
        self.sync_playback();
        Ok(())
    }

    /// Applies a change made in the import tab and runs the import again.
    pub fn change_import(&mut self, change: ImportChange) -> Result<(), String> {
        let lines = self.base_redlines();
        let pending = self.import.as_mut().ok_or("There's no MIDI import open.")?;
        pending.change(change, &self.project, &lines);
        self.sync_playback();
        Ok(())
    }

    /// Plays a library sample on a drum row's new channel (§12.9). Like any channel
    /// sample it is copied into the project once used (D-45).
    pub fn import_sample(&mut self, source: SourceKey, library: &Path) -> Result<(), String> {
        // Validate before copying into `samples/` so invalid drops never leak orphan files.
        let pending = self.import.as_ref().ok_or("There's no MIDI import open.")?;
        if pending
            .with_sample(source, SampleSource::SkinDefault)
            .is_none()
        {
            return Err("Drop a sample on a drum row.".into());
        }
        let path = self.import_audio(library, false)?;
        let pending = self.import.as_mut().expect("checked above");
        let choice = pending
            .with_sample(source, SampleSource::File { path })
            .ok_or("Drop a sample on a drum row.")?;
        pending.library.insert(source, library.to_path_buf());
        self.change_import(ImportChange::Row { source, choice })
    }

    /// Applies a saved mapping to the rows whose drum key or program it names
    /// (§12.9). A channel of the right kind with the mapping's name is used as it is;
    /// otherwise a new one gets the mapping's slot and sound. Returns what couldn't be
    /// used, such as a library file that's gone; those rows keep a sound-less channel.
    pub fn apply_midi_map(
        &mut self,
        map: &MidiMap,
        middle_c: &dyn Fn(&Path) -> Option<hs_core::instrument::MiddleC>,
    ) -> Result<Vec<String>, String> {
        let rows: Vec<SourceKey> = self
            .import
            .as_ref()
            .ok_or("There's no MIDI import open.")?
            .rows
            .iter()
            .map(|r| r.info.key)
            .collect();
        let in_difficulty = self.import.as_ref().is_some_and(|p| p.layer.is_some());
        let mut problems = Vec::new();
        let mut chosen = Vec::new();
        let mut library = Vec::new();
        for source in rows {
            let named = |instrument: bool, name: &str| {
                self.project
                    .channels
                    .iter()
                    .find(|c| c.is_instrument() == instrument && c.name.eq_ignore_ascii_case(name))
                    .map(|c| Choice::Existing(c.id))
            };
            match source {
                SourceKey::Drum { key, .. } => {
                    let Some(drum) = map.drums.get(&key) else {
                        continue;
                    };
                    let choice = match named(false, &drum.channel) {
                        Some(existing) => existing,
                        None => {
                            let sample = match &drum.sample {
                                None => SampleSource::SkinDefault,
                                Some(file) => match self.import_audio(file, false) {
                                    Ok(path) => {
                                        library.push((source, file.clone()));
                                        SampleSource::File { path }
                                    }
                                    Err(e) => {
                                        problems.push(e);
                                        SampleSource::SkinDefault
                                    }
                                },
                            };
                            Choice::NewSample {
                                name: drum.channel.clone(),
                                sample_set: drum.sample_set,
                                hitsound: drum.hitsound,
                                sample,
                            }
                        }
                    };
                    chosen.push((source, choice));
                }
                SourceKey::Instrument { bank, program, .. } => {
                    if in_difficulty {
                        continue;
                    }
                    let Some(sound) = map.programs.get(&program_key(bank, program)) else {
                        continue;
                    };
                    let choice = match named(true, &sound.channel) {
                        Some(existing) => existing,
                        None => {
                            let mut source = None;
                            if let Some(dir) = &sound.kit {
                                match crate::keysounds::scan_kit(dir, middle_c(dir)) {
                                    Ok(mut scan) => {
                                        scan.kit.name = crate::keysounds::unique_kit_name(
                                            &self.project,
                                            &scan.kit.name,
                                            dir,
                                        );
                                        source = Some(hs_core::InstrumentSource::Kit(scan.kit));
                                    }
                                    Err(e) => problems.push(e),
                                }
                            } else if let Some((path, bank, preset)) = &sound.soundfont {
                                match crate::keysounds::soundfont_source(path, *bank, *preset) {
                                    Ok((preset, _)) => {
                                        source = Some(hs_core::InstrumentSource::SoundFont(preset))
                                    }
                                    Err(e) => problems.push(e),
                                }
                            }
                            Choice::NewInstrument {
                                name: sound.channel.clone(),
                                source,
                            }
                        }
                    };
                    chosen.push((source, choice));
                }
            }
        }
        let pending = self.import.as_mut().ok_or("There's no MIDI import open.")?;
        pending.reset_rows(&self.project);
        for (source, choice) in chosen {
            if let Some(row) = pending.rows.iter_mut().find(|r| r.info.key == source) {
                row.choice = choice;
            }
        }
        pending.library.extend(library);
        pending.map = Some(map.name.clone());
        self.sync_playback();
        Ok(problems)
    }

    /// Puts every row back to its default, with no saved mapping.
    pub fn clear_midi_map(&mut self) -> Result<(), String> {
        let pending = self.import.as_mut().ok_or("There's no MIDI import open.")?;
        pending.reset_rows(&self.project);
        self.sync_playback();
        Ok(())
    }

    /// Imports as one undo step (D-101) and returns the moments it added, to select.
    pub fn commit_import(&mut self) -> Result<Vec<(hs_core::ChannelId, Ms)>, String> {
        let pending = self.import.as_ref().ok_or("There's no MIDI import open.")?;
        if let Err(e) = &pending.outcome {
            return Err(e.clone());
        }
        let moments = pending.moments(&self.project);
        let Some(edit) = pending.edit(&self.project, self.import_colour) else {
            return Err(
                "Nothing to import: every sound is skipped, or no note lands in the song.".into(),
            );
        };
        let held = self.import.take();
        self.shown = None;
        if let Err(e) = self.edit(&edit) {
            self.import = held;
            self.sync_playback();
            return Err(e);
        }
        Ok(moments.into_iter().collect())
    }

    pub fn cancel_import(&mut self) {
        if self.import.take().is_some() {
            self.shown = None;
            self.sync_playback();
        }
    }

    /// Reads a hitsounded difficulty into the hitsound import tab (D-139). It lands on
    /// the base layer, which the difficulties project from.
    pub fn begin_hitsound_import(&mut self, path: &Path, colour: ColourFor) -> Result<(), String> {
        if self.import.is_some() {
            return Err("Finish or cancel the MIDI import first.".into());
        }
        if self.active.is_some() {
            return Err("Hitsounds import into the base layer. Switch to Base first.".into());
        }
        let root = self.root().to_path_buf();
        let trust = self.trust.clone();
        let pending = crate::hs_import::PendingHitsounds::new(path, &self.project, &root, &|p| {
            trust.allows(p)
        })?;
        if self.hs_import.is_some() {
            self.clear_library();
        }
        self.hs_import = Some(pending);
        self.import_colour = colour;
        self.sync_playback();
        Ok(())
    }

    /// Applies a change made in the hitsound import tab and plans again.
    pub fn change_hitsound_import(
        &mut self,
        change: crate::hs_import::HsChange,
    ) -> Result<(), String> {
        let root = self.root().to_path_buf();
        let trust = self.trust.clone();
        let project = &self.project;
        let pending = self
            .hs_import
            .as_mut()
            .ok_or("There's no hitsound import open.")?;
        let result = pending.change(change, project, &root, &|p| trust.allows(p));
        self.sync_playback();
        result
    }

    /// Copies the needed samples into `samples/` (D-45), imports as one undo step and
    /// returns the base hits it added, to select.
    pub fn commit_hitsound_import(&mut self) -> Result<Vec<(hs_core::ChannelId, Ms)>, String> {
        let (files, kit_files, has_changes) = {
            let pending = self
                .hs_import
                .as_ref()
                .ok_or("There's no hitsound import open.")?;
            let files: Vec<(String, PathBuf)> = pending
                .samples_to_copy()
                .into_iter()
                .map(|f| {
                    let path = pending.sample_path(&f);
                    (f, path)
                })
                .collect();
            let kit_files = pending.kit_files_to_copy(&self.project);
            (files, kit_files, pending.has_changes(&self.project))
        };
        if !has_changes {
            return Err("Nothing to import: every sound is skipped or already there.".into());
        }
        let mut failed: Vec<(String, String)> = Vec::new();
        for (file, path) in files {
            let copied = self.import_audio(&path, false);
            let pending = self.hs_import.as_mut().expect("checked above");
            match copied {
                Ok(dest) => {
                    pending.copies.insert(file, dest);
                }
                Err(reason) => {
                    if !pending.copy_failed.contains(&file) {
                        pending.copy_failed.push(file.clone());
                    }
                    failed.push((file, reason));
                }
            }
        }
        let root = self.root().to_path_buf();
        for (dest_rel, src_path) in kit_files {
            if !hs_core::paths::is_inside(&dest_rel) {
                failed.push((
                    dest_rel.display().to_string(),
                    "not a file inside the project folder".into(),
                ));
                continue;
            }
            let target = root.join(&dest_rel);
            let copy_res = (|| -> Result<(), String> {
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent).map_err(err)?;
                }
                let bytes = std::fs::read(&src_path).map_err(err)?;
                let mut tmp = tempfile::NamedTempFile::new_in(target.parent().ok_or("no folder")?)
                    .map_err(err)?;
                std::io::Write::write_all(&mut tmp, &bytes).map_err(err)?;
                tmp.as_file().sync_all().map_err(err)?;
                tmp.persist(&target).map_err(|e| err(e.error))?;
                Ok(())
            })();
            if let Err(reason) = copy_res {
                failed.push((dest_rel.display().to_string(), reason));
            }
        }
        if !failed.is_empty() {
            let names: Vec<&str> = failed.iter().map(|(f, _)| f.as_str()).collect();
            return Err(format!(
                "Couldn't copy {} into the project: {}",
                names.join(", "),
                failed[0].1
            ));
        }
        let pending = self.hs_import.as_ref().expect("checked above");
        let placed = pending.placed(&self.project);
        let edit = pending
            .edit(&self.project, self.import_colour)
            .ok_or("Nothing to import: every sound is skipped or already there.")?;
        let held = self.hs_import.take();
        self.shown = None;
        self.clear_library();
        if let Err(e) = self.edit(&edit) {
            self.hs_import = held;
            self.sync_playback();
            return Err(e);
        }
        Ok(placed)
    }

    pub fn cancel_hitsound_import(&mut self) {
        if self.hs_import.take().is_some() {
            self.shown = None;
            self.clear_library();
            self.sync_playback();
        }
    }

    /// Plays a row's sound as its channel will.
    pub fn audition_import_row(
        &mut self,
        row: hs_core::import::plan::RowKey,
    ) -> Result<(), String> {
        let pending = self
            .hs_import
            .as_ref()
            .ok_or("There's no hitsound import open.")?;
        let planned = pending
            .plan
            .rows
            .iter()
            .find(|r| r.key == row)
            .ok_or("That row is gone.")?;
        let (volume, set, sound) = (planned.volume, planned.set, planned.key.part.hitsound);
        let audio = match &planned.sample {
            Some(file) => pending
                .buffer(file)
                .cloned()
                .ok_or("That file couldn't be read.")?,
            None => self
                .library
                .load(&Source::Skin { set, sound })
                .map_err(err)?
                .as_ref()
                .clone(),
        };
        self.playback.audition(&audio, volume)
    }

    /// Plays a short rising preview of up to 4 keys from a folded keysound instrument.
    pub fn audition_import_instrument(&self, id: usize) -> Result<(), String> {
        const STEP_MS: usize = 160;
        const RATE: u32 = 44_100;
        let pending = self
            .hs_import
            .as_ref()
            .ok_or("There's no hitsound import open.")?;
        let inst = pending
            .plan
            .instruments
            .iter()
            .find(|i| i.id == id)
            .ok_or("That instrument row is gone.")?;
        let keys: Vec<u8> = inst.keys.keys().copied().collect();
        if keys.is_empty() {
            return Err("This instrument has no keys to play.".into());
        }
        // Pick up to 4 evenly spaced keys across the kit's range so the preview reads as a
        // clear rising arpeggio rather than an adjacent chromatic cluster.
        let pick: Vec<u8> = if keys.len() <= 4 {
            keys
        } else {
            let last = keys.len() - 1;
            let mut chosen: Vec<u8> = (0..4).map(|i| keys[i * last / 3]).collect();
            chosen.dedup();
            chosen
        };
        let mut parts = Vec::new();
        for (i, key) in pick.into_iter().enumerate() {
            let Some((file, _)) = inst.keys.get(&key) else {
                continue;
            };
            let Some(buf) = pending.buffer(file) else {
                continue;
            };
            let audio = hs_audio::conform(buf, RATE, 2).map_err(err)?;
            let lead = i * STEP_MS * RATE as usize / 1000;
            let mut part = hs_audio::AudioBuffer::silent(RATE, 2, lead);
            part.samples.extend_from_slice(&audio.samples);
            parts.push(part);
        }
        if parts.is_empty() {
            return Err("No readable keys to play.".into());
        }
        let inputs: Vec<(&hs_audio::AudioBuffer, f32)> = parts.iter().map(|p| (p, 1.0)).collect();
        let mixed = hs_audio::mix::mix(&inputs).map_err(err)?;
        self.playback.audition(&mixed, inst.volume)
    }

    /// Plays a mixed file of the import, or its rebuild from the parts.
    pub fn audition_import_mix(&self, file: &str, rebuilt: bool) -> Result<(), String> {
        let pending = self
            .hs_import
            .as_ref()
            .ok_or("There's no hitsound import open.")?;
        let audio = if rebuilt {
            pending
                .rebuilt(file)
                .ok_or("That mix couldn't be rebuilt.")?
        } else {
            pending
                .buffer(file)
                .cloned()
                .ok_or("That file couldn't be read.")?
        };
        self.playback.audition(&audio, 1.0)
    }

    /// Seeds preview playback directly from the decoded in-memory buffers (leaving
    /// `samples/` untouched on disk until Import) and builds the project as shown.
    fn sync_hitsound_import(&mut self) {
        if self.hs_import.is_none() {
            return;
        }
        let mut reserved = crate::hs_import::existing_kit_names_on_disk(self.root());
        for state in std::iter::once(&self.saved).chain(self.history.states()) {
            for ch in &state.channels {
                if let Some(hs_core::InstrumentSource::Kit(k)) = &ch.instrument {
                    reserved.insert(k.name.to_ascii_lowercase());
                }
            }
        }
        let pending = self.hs_import.as_mut().expect("checked above");
        pending.reserved_kit_names = reserved;
        pending.run(&self.project);
        let preview = pending.preview_buffers(&self.project);
        for (path, buf) in preview {
            self.library
                .insert(Source::File { path, fx: None }, Arc::new(buf));
        }
        let pending = self.hs_import.as_ref().expect("checked above");
        let mut shown = self.project.clone();
        if let Some(edit) = pending.preview_edit(&self.project, self.import_colour)
            && shown.apply(&edit).is_err()
        {
            shown = self.project.clone();
        }
        self.import_status = ImportStatus::default();
        self.shown = Some(shown);
    }

    /// Where a link's file is: its stored path, under the project folder when relative.
    pub fn link_path(&self, link: &hs_core::midi::MidiLink) -> PathBuf {
        if link.path.is_absolute() {
            link.path.clone()
        } else {
            hs_core::paths::join_stored(self.root(), &link.path)
        }
    }

    /// The bytes of a link's file, unless it is on a network server the user hasn't
    /// chosen (D-127).
    fn read_link(&self, path: &Path, name: &str) -> Result<Vec<u8>, String> {
        if !self.trust.allows(path) {
            return Err(untrusted_message(path));
        }
        std::fs::read(path).map_err(|e| format!("{name} can't be read: {e}"))
    }

    /// How a link stores `path`: relative to the project folder when inside it, else
    /// absolute, as `mapset_dir` is (§12.12).
    fn link_store_path(&self, path: &Path) -> PathBuf {
        path.strip_prefix(self.root())
            .map_or_else(|_| path.to_path_buf(), Path::to_path_buf)
    }

    /// Watches the folders of the linked files, and calls the change callback with the
    /// file's path when one of them changes (D-104). Rebuilt only when the links do.
    fn watch_links(&mut self) {
        let paths: Vec<PathBuf> = self
            .project
            .midi_links
            .iter()
            .map(|l| self.link_path(l))
            .filter(|p| self.trust.allows(p))
            .collect();
        if paths == self.watched_links {
            return;
        }
        self.link_watcher = None;
        self.watched_links.clear();
        if paths.is_empty() {
            return;
        }
        let on_change = Arc::clone(&self.on_change);
        // Windows paths compare without case, slash style, or verbatim prefix (D-165).
        let key = |p: &Path| hs_core::paths::host_key(p);
        // macOS FSEvents reports the resolved path (`/private/var/…` for `/var/…`), so a
        // link is matched by its resolved path as well as by the one it is stored with
        // (the folder is watched under the stored path, which a Windows junction keeps).
        let wanted: Vec<String> = paths
            .iter()
            .flat_map(|p| [Some(key(p)), resolved(p).map(|c| key(&c))])
            .flatten()
            .collect();
        let fallback_path = paths[0].clone();
        let mut all_watched = true;
        let watch = notify::recommended_watcher(move |event: notify::Result<Event>| {
            let Ok(event) = event else { return };
            if matches!(event.kind, EventKind::Access(_)) {
                return;
            }
            if event.need_rescan() {
                on_change(&fallback_path);
                return;
            }
            if let Some(path) = event.paths.iter().find(|p| wanted.contains(&key(p))) {
                on_change(path);
            }
        })
        .map(|mut watcher| {
            let mut dirs: Vec<&Path> = paths.iter().filter_map(|p| p.parent()).collect();
            dirs.sort();
            dirs.dedup();
            for dir in dirs {
                // A missing folder is reported by the next check; keep retrying watch setup.
                if watcher.watch(dir, RecursiveMode::NonRecursive).is_err() {
                    all_watched = false;
                }
            }
            watcher
        });
        if let Ok(watcher) = watch {
            self.link_watcher = Some(watcher);
            if all_watched {
                self.watched_links = paths;
            }
        }
    }

    fn link_name(&self, index: usize) -> String {
        self.project
            .midi_links
            .get(index)
            .and_then(|l| l.path.file_name())
            .map_or_else(
                || "The MIDI file".into(),
                |n| n.to_string_lossy().into_owned(),
            )
    }

    /// Runs link `index`'s file through its stored settings and mapping, and works
    /// out what a reload changes (§12.12).
    fn run_link(&self, index: usize) -> Result<LinkRun, String> {
        use hs_core::midi::{self, Dest, Midi, Produced, Target};
        let link = self
            .project
            .midi_links
            .get(index)
            .ok_or("This MIDI link no longer exists.")?;
        let path = self.link_path(link);
        let name = self.link_name(index);
        let bytes = self.read_link(&path, &name)?;
        let sha256 = separation::sha256_bytes(&bytes);
        let midi = hs_audio::guard::catch(&name, || Midi::parse(&bytes))?
            .map_err(|e| format!("{name}: {e}"))?;
        let mapping: std::collections::BTreeMap<_, _> = link
            .mapping
            .iter()
            .map(|m| {
                let target = match m.target {
                    Some(id) if self.project.channel(id).is_some() => Target::Channel(id),
                    _ => Target::Skip,
                };
                (m.source, target)
            })
            .collect();
        let new_sources = midi
            .sources(&link.settings.drum_tracks)
            .iter()
            .filter(|row| !mapping.contains_key(&row.key))
            .count();
        let priority: Vec<Dest> = self
            .project
            .channels
            .iter()
            .map(|c| Dest::Channel(c.id))
            .collect();
        let length = self.playback.length_ms();
        let song = if length > 0.0 { length } else { f64::MAX };
        let out = midi::import(
            &midi,
            &link.settings,
            &mapping,
            &priority,
            &self.base_redlines(),
            song,
        )
        .map_err(|e| format!("{name}: {e}"))?;
        let produced: Vec<Produced> = out
            .items
            .iter()
            .filter_map(|item| match item.dest {
                Dest::Channel(id) => Some(match item.note {
                    Some(note) => Produced::from_note(id, &note),
                    None => Produced::Hit(id, item.time),
                }),
                Dest::New(_) => None,
            })
            .collect();
        let plan = midi::reload(&self.project, &link.produced, &produced);
        Ok(LinkRun {
            sha256,
            plan,
            produced,
            new_sources,
        })
    }

    fn report(&self, index: usize, run: &LinkRun) -> LinkReport {
        LinkReport {
            index,
            name: self.link_name(index),
            added: run.plan.added,
            removed: run.plan.removed,
            changed: run.plan.changed,
            kept: run.plan.kept,
            missing: run.plan.missing,
            new_sources: run.new_sources,
        }
    }

    /// Looks at every linked file and reports those that changed since they were last
    /// imported (§12.12). A file whose hash is unchanged is ignored; one that is gone
    /// or doesn't parse leaves a warning and is tried again on its next change.
    pub fn check_links(&mut self) -> Vec<LinkReport> {
        let mut changed = Vec::new();
        for index in 0..self.project.midi_links.len() {
            let link = &self.project.midi_links[index];
            let path = self.link_path(link);
            if !self.trust.allows(&path) {
                self.link_warnings.insert(
                    index,
                    Notice::UntrustedLink {
                        path: path.display().to_string(),
                    },
                );
                continue;
            }
            let sha = match std::fs::read(&path) {
                Ok(bytes) => separation::sha256_bytes(&bytes),
                Err(_) => {
                    let name = self.link_name(index);
                    self.link_warnings
                        .insert(index, Notice::LinkMissing { name });
                    continue;
                }
            };
            if sha == link.sha256 {
                self.link_warnings.remove(&index);
                continue;
            }
            match self.run_link(index) {
                Ok(run) => {
                    self.link_warnings.remove(&index);
                    changed.push(self.report(index, &run));
                }
                Err(e) => {
                    self.link_warnings.insert(
                        index,
                        Notice::LinkFailed {
                            detail: e.to_string(),
                        },
                    );
                }
            }
        }
        changed
    }

    /// Reloads link `index` (§12.12): applies only what changed in its file, as one
    /// undo step with the updated link.
    pub fn reload_link(&mut self, index: usize) -> Result<LinkReport, String> {
        let run = self.run_link(index)?;
        let report = self.report(index, &run);
        let mut link = self.project.midi_links[index].clone();
        link.sha256 = run.sha256;
        link.produced = run.produced;
        let mut edits = run.plan.edits;
        edits.push(Edit::SetMidiLink {
            index: Some(index),
            link: Some(link),
        });
        self.edit(&Edit::Batch { edits })?;
        self.link_warnings.remove(&index);
        Ok(report)
    }

    /// Opens the import tab on link `index` with its stored settings (*Edit link
    /// settings*, and *Review* from the change toast). Applying it is a reload with the
    /// settings as they are then (§12.12).
    pub fn edit_link(&mut self, index: usize, colour: ColourFor) -> Result<(), String> {
        if self.hs_import.is_some() {
            return Err("Finish or cancel the hitsound import first.".into());
        }
        let link = self
            .project
            .midi_links
            .get(index)
            .ok_or("This MIDI link no longer exists.")?
            .clone();
        let path = self.link_path(&link);
        let name = self.link_name(index);
        let bytes = self.read_link(&path, &name)?;
        let sha256 = separation::sha256_bytes(&bytes);
        let mut pending = PendingImport::new(&path, &bytes, sha256, &self.project, None)?;
        pending.restore_link(&self.project, &link, index);
        self.import = Some(pending);
        self.import_colour = colour;
        self.sync_playback();
        Ok(())
    }

    /// Drops link `index`, keeping everything it imported (§12.12).
    pub fn unlink(&mut self, index: usize) -> Result<(), String> {
        self.edit(&Edit::SetMidiLink {
            index: Some(index),
            link: None,
        })?;
        self.link_warnings.clear();
        Ok(())
    }

    /// The base layer's red lines: from the project's reference difficulty (D-95).
    fn base_redlines(&self) -> Vec<hs_core::projection::Redline> {
        self.reference()
            .map(|d| d.timeline.redlines.clone())
            .unwrap_or_default()
    }

    /// Runs the pending import against the project as it is now, and builds the
    /// project as shown with it and the summary's extra counts.
    fn sync_import(&mut self) {
        if self.hs_import.is_some() {
            self.sync_hitsound_import();
            return;
        }
        let lines = self.base_redlines();
        let length = self.playback.length_ms();
        let song = if length > 0.0 { length } else { f64::MAX };
        let Some(pending) = self.import.as_mut() else {
            self.shown = None;
            self.import_status = ImportStatus::default();
            return;
        };
        pending.run(&self.project, &lines, song);
        let mut shown = self.project.clone();
        if let Some(edit) = pending.edit(&self.project, self.import_colour)
            && shown.apply(&edit).is_err()
        {
            shown = self.project.clone();
        }
        let placed = pending.placed(&self.project);
        let moments = pending.moments(&self.project);
        let out_of_range = placed
            .iter()
            .filter(|(id, _, note, _)| {
                note.is_some_and(|n| {
                    shown
                        .channel(*id)
                        .and_then(|c| c.instrument.as_ref())
                        .is_some_and(|s| s.note_file(&n).is_none())
                })
            })
            .count();
        let on_no_object = shown
            .diffs
            .iter()
            .filter(|d| d.enabled)
            .filter_map(|d| {
                let timeline = &self.mapset.diffs.get(&d.file)?.timeline;
                let projection = project(&shown, d, timeline);
                let missed = projection
                    .warnings
                    .iter()
                    .filter_map(|w| match w {
                        hs_core::Warning::Orphaned { time, channels } => Some((time, channels)),
                        _ => None,
                    })
                    .flat_map(|(time, channels)| channels.iter().map(move |c| (*c, *time)))
                    .filter(|moment| moments.contains(moment))
                    .count();
                Some((d.label.clone(), missed))
            })
            .max_by_key(|(_, missed)| *missed);
        let timelines = |p: &Project| -> usize {
            hs_export::custom_index_count(
                p,
                p.diffs
                    .iter()
                    .filter_map(|d| Some((d, &self.mapset.diffs.get(&d.file)?.timeline))),
            )
        };
        self.import_status = ImportStatus {
            out_of_range,
            on_no_object,
            indices: (timelines(&self.project), timelines(&shown)),
        };
        self.shown = Some(shown);
    }

    /// Where the preview of the active layer cuts a sample short because 8 playbacks of
    /// its file already ring (OQ-11, design.md §12.8).
    pub fn cut_short(&self) -> &[Ms] {
        self.playback.cut_short()
    }

    pub fn object_times(&self) -> std::collections::BTreeMap<String, Vec<Ms>> {
        self.mapset
            .diffs
            .iter()
            .map(|(file, d)| {
                (
                    file.clone(),
                    d.timeline.edges.iter().map(|e| e.time).collect(),
                )
            })
            .collect()
    }

    /// Every difficulty's object timeline (circles, slider spans, repeats, ticks), so the
    /// Base layer's Guide strip can draw a reference difficulty the way the osu! editor
    /// does (D-154).
    pub fn object_timelines(&self) -> std::collections::BTreeMap<String, DiffTimeline> {
        self.mapset
            .diffs
            .iter()
            .map(|(file, d)| (file.clone(), d.timeline.clone()))
            .collect()
    }

    /// Plays a kit from the Browser before it's used (D-114): a short rising arpeggio
    /// around middle C, under `middle_c` when the user chose one for the kit.
    pub fn audition_kit(
        &self,
        dir: &Path,
        middle_c: Option<hs_core::instrument::MiddleC>,
    ) -> Result<(), String> {
        const STEP_MS: usize = 160;
        const RATE: u32 = 44_100;
        let scan = crate::keysounds::scan_kit(dir, middle_c)?;
        let files = crate::keysounds::preview_files(&scan.kit);
        if files.is_empty() {
            return Err("This kit has no keys to play.".into());
        }
        let mut parts = Vec::new();
        for (i, file) in files.iter().enumerate() {
            let audio =
                hs_audio::conform(&decode_file(file).map_err(err)?, RATE, 2).map_err(err)?;
            let lead = i * STEP_MS * RATE as usize / 1000;
            let mut part = hs_audio::AudioBuffer::silent(RATE, 2, lead);
            part.samples.extend_from_slice(&audio.samples);
            parts.push(part);
        }
        let inputs: Vec<(&hs_audio::AudioBuffer, f32)> = parts.iter().map(|p| (p, 0.8)).collect();
        let mixed = hs_audio::mix::mix(&inputs).map_err(err)?;
        self.playback.audition(&mixed, 1.0)
    }

    pub fn audition_file(&self, path: &Path) -> Result<(), String> {
        if !crate::library::is_audio(path) {
            return Err("Choose a WAV, OGG, MP3 or FLAC file.".into());
        }
        let audio = decode_file(path).map_err(err)?;
        self.playback.audition(&audio, 1.0)
    }

    /// Auditions a configured [`hs_core::SliderSample`] for `(set, sound)` (D-142, D-144).
    pub fn audition_slider_sample(
        &mut self,
        sample: &hs_core::SliderSample,
        set: osu_format::SampleSet,
        sound: hs_core::packing::SliderSound,
    ) -> Result<(), String> {
        match sample {
            hs_core::SliderSample::Silent => Ok(()),
            hs_core::SliderSample::SkinDefault => {
                let set = if set == osu_format::SampleSet::Auto {
                    osu_format::SampleSet::Soft
                } else {
                    set
                };
                let audio = self
                    .library
                    .load(&hs_core::packing::Source::SkinSlider { set, sound })
                    .map_err(err)?;
                self.playback.audition(&audio, 1.0)
            }
            hs_core::SliderSample::File { path, volume } => {
                let audio = self
                    .library
                    .load(&hs_core::packing::Source::File {
                        path: path.clone(),
                        fx: None,
                    })
                    .map_err(err)?;
                let gain = if volume.is_finite() {
                    volume.clamp(0.05, 1.0)
                } else {
                    1.0
                };
                self.playback.audition(&audio, gain)
            }
        }
    }

    /// Copies a slider sample into the project's `samples/` folder, reusing an identical
    /// copy when present and respecting [`NetworkTrust`] (D-45, D-127, D-142).
    pub fn import_slider_sample(&mut self, path: &Path) -> Result<PathBuf, String> {
        let resolved = self.library.resolve_path(path);
        if !self.library.allows(&resolved) {
            return Err(hs_core::paths::untrusted_message(&resolved));
        }
        // D-180: slider bodies loop, so their ends set the loop (D-145): never trimmed.
        let rel = self.copy_audio(&resolved, false, false)?;
        self.library.forget_failures();
        self.playback.forget_failures();
        Ok(rel)
    }

    /// Copies a channel sample (trimmed, D-180) or a stem (as it is) into the project.
    /// [`Session::take_trimmed`] then says what a trim cut (D-189).
    pub fn import_audio(&mut self, path: &Path, stem: bool) -> Result<PathBuf, String> {
        self.copy_audio(path, stem, !stem)
    }

    /// Copies a channel sample into the project whole, its silence kept: for a sound
    /// whose quiet start or tail was wanted (D-189).
    pub fn import_audio_whole(&mut self, path: &Path) -> Result<PathBuf, String> {
        self.copy_audio(path, false, false)
    }

    /// What the last sample load trimmed, once (D-189).
    pub fn take_trimmed(&mut self) -> Option<crate::trim::Trimmed> {
        self.trimmed.take()
    }

    fn copy_audio(&mut self, path: &Path, stem: bool, trim: bool) -> Result<PathBuf, String> {
        self.trimmed = None;
        let extension = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !matches!(extension.as_str(), "wav" | "ogg" | "mp3" | "flac") {
            return Err("Choose a WAV, OGG, MP3 or FLAC file.".into());
        }
        // Validate before copying so a bad choice never replaces the current stem/sample.
        let audio = decode_file(path).map_err(err)?;
        if audio.frames() == 0 && stem {
            return Err("A stem must contain audio.".into());
        }
        // D-180: a sample loads without its leading and trailing silence; a stem keeps
        // every frame, since it lines up with the song, and isn't even scanned for it.
        let trimmed = if trim {
            crate::trim::trim(path, &audio, true)?
        } else {
            crate::trim::Loaded::Unchanged
        };
        let (content, extension) = match trimmed {
            crate::trim::Loaded::Trimmed {
                bytes,
                extension,
                cut,
            } => {
                self.trimmed = Some(crate::trim::Trimmed {
                    name: path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    cut,
                });
                (Some(bytes), extension.to_owned())
            }
            crate::trim::Loaded::Unchanged => (None, extension),
        };
        drop(audio);
        let same = |target: &Path| match &content {
            Some(bytes) => std::fs::read(target).is_ok_and(|b| &b == bytes),
            None => same_contents(path, target),
        };
        let mut source = std::fs::File::open(path).map_err(err)?;
        let dir = if stem { "stems" } else { "samples" };
        let dest_dir = self.root().join(dir);
        std::fs::create_dir_all(&dest_dir).map_err(err)?;
        let name = path
            .file_stem()
            .and_then(|n| n.to_str())
            .ok_or("This file has no name.")?;
        let mut staged: Option<tempfile::NamedTempFile> = None;
        for number in 1.. {
            let filename = if number == 1 {
                format!("{name}.{extension}")
            } else {
                format!("{name} ({number}).{extension}")
            };
            let relative = Path::new(dir).join(filename);
            let target = self.root().join(&relative);
            if target.is_file() {
                if same(&target) {
                    if stem {
                        self.edit(&Edit::SetStem {
                            path: Some(relative.clone()),
                            origin: None,
                        })?;
                    }
                    return Ok(relative);
                }
                continue;
            }
            let tmp = match staged.take() {
                Some(t) => t,
                None => {
                    let mut t = tempfile::NamedTempFile::new_in(&dest_dir).map_err(err)?;
                    match &content {
                        Some(bytes) => std::io::Write::write_all(&mut t, bytes).map_err(err)?,
                        None => {
                            std::io::copy(&mut source, &mut t).map_err(err)?;
                        }
                    }
                    t.as_file().sync_all().map_err(err)?;
                    t
                }
            };
            match tmp.persist_noclobber(&target) {
                Ok(_) => {
                    if stem {
                        self.edit(&Edit::SetStem {
                            path: Some(relative.clone()),
                            origin: None,
                        })?;
                    }
                    return Ok(relative);
                }
                // The same file imported again (e.g. from the library) reuses the copy.
                Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => {
                    staged = Some(e.file);
                    if same(&target) {
                        if stem {
                            self.edit(&Edit::SetStem {
                                path: Some(relative.clone()),
                                origin: None,
                            })?;
                        }
                        return Ok(relative);
                    }
                }
                Err(e) => return Err(err(e.error)),
            }
        }
        unreachable!()
    }

    pub fn plan_export(&mut self) -> &ExportPlan {
        self.clear_library();
        self.playback.clear_samples();
        let root = self.root().to_path_buf();
        let plan = hs_export::export::plan(&self.project, &root, &mut self.library);
        self.pending_export.insert(plan)
    }

    pub fn pending_export(&self) -> Result<&ExportPlan, String> {
        self.pending_export
            .as_ref()
            .ok_or_else(|| "The export preview is out of date. Generate it again.".into())
    }

    pub fn export(&mut self) -> Result<CompletedExport, String> {
        self.pending_export()?;
        self.save()?;
        let plan = self
            .pending_export
            .take()
            .ok_or("The export preview is out of date. Generate it again.")?;
        let report = hs_export::execute(&plan, self.root()).map_err(err)?;
        let schema_changed =
            plan.mode == hs_core::project::WriteMode::Direct && self.project.schema != plan.schema;
        let warning = if schema_changed {
            self.project.schema = plan.schema;
            self.save()
                .err()
                .map(|detail| Notice::SchemaNotSaved { detail })
        } else {
            None
        };
        Ok(CompletedExport { report, warning })
    }

    /// Direct-export backups stored in `<project>/backups/`, newest first (D-149).
    pub fn backups(&self) -> Vec<hs_export::BackupEntry> {
        hs_export::list_backups(self.root())
    }

    /// Restores one backup into the mapset and reloads the mapset state (D-149).
    pub fn restore_backup(&mut self, backup_id: &str) -> Result<hs_export::RestoreReport, String> {
        let report = hs_export::restore_backup(self.root(), &self.project.mapset_dir, backup_id)
            .map_err(err)?;
        self.refresh()?;
        Ok(report)
    }

    /// Applies the listening levels to playback (D-77). Monitoring only.
    pub fn set_levels(&self, levels: &crate::settings::Levels) -> Result<(), String> {
        let (music, hitsounds, auditions) = levels.gains();
        self.playback.command(Command::SetVolumes {
            music,
            hitsounds,
            auditions,
        })
    }

    /// D-90: whether the song keeps its pitch below 1x. Monitoring only.
    pub fn set_keep_pitch(&self, on: bool) -> Result<(), String> {
        self.playback.command(Command::SetKeepPitch(on))
    }

    pub fn transport(&self, action: Transport) -> Result<(), String> {
        // D-206: the song taking over ends a pattern loop. Play goes on from where the
        // song was and pause leaves it there; a seek goes where it asks.
        match action {
            Transport::Play | Transport::Pause => {
                self.playback.stop_loop(true);
            }
            Transport::Seek { .. } => {
                self.playback.stop_loop(false);
            }
            Transport::Rate { .. } => {}
        }
        self.playback.command(match action {
            Transport::Play => Command::Play,
            Transport::Pause => Command::Pause,
            Transport::Seek { ms } => Command::Seek(if ms.is_finite() { ms.max(0.0) } else { 0.0 }),
            Transport::Rate { rate } => Command::SetRate(if rate.is_finite() {
                rate.clamp(0.25, 1.0)
            } else {
                1.0
            }),
        })
    }
}

/// Compares two project states for unsaved changes, ignoring non-undoable monitoring
/// controls (D-14a) and the monotonic id counters.
fn projects_same_saved(a: &Project, b: &Project) -> bool {
    let normalize = |p: &Project| {
        let mut copy = p.clone();
        copy.next_channel_id = 0;
        copy.next_group_id = 0;
        copy.next_pattern_id = 0;
        copy.next_clip_id = 0;
        copy.audio.monitor = Monitor::Original;
        for ch in &mut copy.channels {
            ch.muted = false;
            ch.solo = false;
            // Layout, kept out of edit history like monitoring (D-176).
            ch.row_height = None;
        }
        // A group's fold is layout too (D-177).
        for group in &mut copy.groups {
            group.folded = false;
        }
        copy
    };
    normalize(a) == normalize(b)
}

/// Reads a mapset that has at least one standard or catch difficulty to hitsound.
fn read_targets(dir: &Path) -> Result<Mapset, String> {
    let mapset = Mapset::read(dir)?;
    if mapset.reference().is_none() {
        return Err(format!(
            "No readable standard or catch difficulties were found in {}. {}",
            dir.display(),
            mapset
                .warnings
                .iter()
                .map(Notice::to_string)
                .collect::<Vec<_>>()
                .join(" ")
        ));
    }
    Ok(mapset)
}

fn same_contents(a: &Path, b: &Path) -> bool {
    crate::library::same_bytes(a, b).unwrap_or(false)
}

#[derive(serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Transport {
    Play,
    Pause,
    Seek { ms: f64 },
    Rate { rate: f64 },
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diff(version: &str) -> String {
        format!(
            "osu file format v14\n\n[General]\nMode: 0\n\n[Metadata]\nVersion:{version}\n\n[TimingPoints]\n0,500,4,2,0,100,1,0\n\n[HitObjects]\n256,192,1000,1,0,0:0:0:0:\n"
        )
    }

    fn mapset(root: &Path, name: &str, diffs: &[&str]) -> PathBuf {
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        for version in diffs {
            std::fs::write(
                dir.join(format!("A - B (me) [{version}].osu")),
                diff(version),
            )
            .unwrap();
        }
        dir.canonicalize().unwrap()
    }

    /// D-159: the timeline's bookmarks and Kiai belong to the shown difficulty, the
    /// reference on Base, and nothing when the open layer's file has gone.
    #[test]
    fn ruler_cues_follow_the_shown_difficulty() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("1 A - B");
        std::fs::create_dir_all(&dir).unwrap();
        for (version, bookmarks, kiai) in [("Hard", "1000", 1), ("Insane", "2000,3000", 0)] {
            let text = diff(version).replace(
                "[Metadata]",
                &format!(
                    "[Editor]
Bookmarks: {bookmarks}

[Metadata]"
                ),
            );
            let text = text.replace(
                "0,500,4,2,0,100,1,0
",
                &format!(
                    "0,500,4,2,0,100,1,{kiai}
"
                ),
            );
            std::fs::write(dir.join(format!("A - B (me) [{version}].osu")), text).unwrap();
        }
        let dir = dir.canonicalize().unwrap();
        let mut session =
            Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
        // Base shows the reference, the first difficulty by file name.
        assert_eq!(*session.bookmarks(), vec![1000]);
        assert_eq!(*session.kiai_ranges(), vec![(0, Ms::MAX)]);
        session
            .select_diff(Some("A - B (me) [Insane].osu".into()))
            .unwrap();
        assert_eq!(*session.bookmarks(), vec![2000, 3000]);
        assert!(session.kiai_ranges().is_empty());
        let cues = session.guide_cues();
        assert_eq!(cues.len(), 2);
        assert_eq!(*cues["A - B (me) [Hard].osu"].0, vec![1000]);
        // An open layer whose file is gone has no cues, not another difficulty's.
        session.active = Some("A - B (me) [Gone].osu".into());
        assert!(session.bookmarks().is_empty());
        assert!(session.kiai_ranges().is_empty());
    }

    /// D-180: a sample loads into the project without its silence, a second load of
    /// the same file reuses that copy, the library file is untouched, and a stem keeps
    /// every frame.
    #[test]
    fn loaded_samples_lose_their_silence_but_stems_do_not() {
        let root = tempfile::tempdir().unwrap();
        let dir = mapset(root.path(), "1 A - B", &["Hard"]);
        let mut session =
            Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
        let mut samples = vec![0.0f32; 4410];
        samples.extend((0..4410).map(|i| 0.5 * (1.0 - i as f32 / 4410.0)));
        samples.extend(vec![0.0; 8820]);
        let audio = hs_audio::AudioBuffer {
            sample_rate: 44_100,
            channels: 1,
            samples,
        };
        let library = root.path().join("kick.wav");
        let original = hs_export::wav::encode_pcm16(&audio);
        std::fs::write(&library, &original).unwrap();
        let copy = session.import_audio(&library, false).unwrap();
        assert_eq!(copy, Path::new("samples").join("kick.wav"));
        let loaded = decode_file(&session.root().join(&copy)).unwrap();
        assert!(
            (loaded.duration_ms() - 100.0).abs() < 1.0,
            "100 ms of sound is left of 400 ms: {}",
            loaded.duration_ms()
        );
        assert!(loaded.samples[0] > 0.4, "it starts on the sound");
        let copied = std::fs::read(session.root().join(&copy)).unwrap();
        assert_eq!(
            hs_export::wav::wav_encoding(&copied),
            Some((1, 16)),
            "a 16-bit sample stays 16-bit (OQ-12)"
        );
        // D-145: a slider body loops, so its copy keeps every frame.
        let slide = session.import_slider_sample(&library).unwrap();
        assert_eq!(
            std::fs::read(session.root().join(slide)).unwrap(),
            original,
            "a slider body is copied as it is"
        );
        assert_eq!(
            session.import_audio(&library, false).unwrap(),
            copy,
            "reused"
        );
        assert_eq!(
            std::fs::read(&library).unwrap(),
            original,
            "the library is untouched"
        );
        let stem = session.import_audio(&library, true).unwrap();
        let stem = decode_file(&session.root().join(stem)).unwrap();
        assert_eq!(stem.frames(), audio.frames());
    }

    #[test]
    fn changing_the_mapset_keeps_hits_and_customised_profiles_and_undoes() {
        let root = tempfile::tempdir().unwrap();
        let copy = mapset(root.path(), "1 A - B - hs", &["Hard", "Old"]);
        let real = mapset(root.path(), "1 A - B", &["Hard", "Insane"]);
        let mut session =
            Session::create(Arc::new(|_| {}), &copy, &root.path().join("p"), None).unwrap();
        let old = "A - B (me) [Old].osu".to_owned();
        session
            .edit(&Edit::Batch {
                edits: vec![
                    Edit::AddChannel {
                        props: hs_core::ChannelProps::from(&hs_core::Channel::new(
                            0,
                            "Kick",
                            osu_format::SampleSet::Soft,
                            osu_format::Hitsound::Normal,
                        )),
                        index: None,
                        events: vec![1000],
                        notes: vec![],
                    },
                    Edit::AddEvents {
                        diff: Some("A - B (me) [Hard].osu".into()),
                        events: vec![(1, 2000)],
                    },
                ],
            })
            .unwrap();
        session.select_diff(Some(old.clone())).unwrap();

        session.set_mapset(&real).unwrap();
        assert_eq!(session.project.mapset_dir, real);
        let files: Vec<_> = session
            .project
            .diffs
            .iter()
            .map(|d| d.file.as_str())
            .collect();
        // Hard keeps its override, Old had nothing worth keeping, Insane is new.
        assert_eq!(files, ["A - B (me) [Hard].osu", "A - B (me) [Insane].osu"]);
        assert_eq!(
            session
                .project
                .diff("A - B (me) [Hard].osu")
                .unwrap()
                .overrides
                .len(),
            1
        );
        assert_eq!(session.project.channels[0].events, vec![1000]);
        assert_eq!(
            session.workspace().active_diff,
            None,
            "the open layer left with its file"
        );

        session.step_history(false);
        assert_eq!(session.project.mapset_dir, copy);
        assert!(session.project.diff(&old).is_some());
        assert_eq!(session.workspace().available_diffs.len(), 2);
    }

    #[test]
    fn a_dropped_kit_makes_an_instrument_channel_and_a_swap_keeps_its_notes() {
        use hs_core::instrument::MiddleC;
        let root = tempfile::tempdir().unwrap();
        let dir = mapset(root.path(), "1 A - B", &["Hard"]);
        let mut session =
            Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
        let wav = hs_export::wav::encode_pcm16(&hs_audio::AudioBuffer {
            sample_rate: 44_100,
            channels: 1,
            samples: vec![0.2; 441],
        });
        for (kit, octave) in [("Piano", 5), ("Rhodes", 5)] {
            let kit_dir = root.path().join("lib").join(kit);
            std::fs::create_dir_all(&kit_dir).unwrap();
            for name in [
                "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
            ] {
                std::fs::write(kit_dir.join(format!("{name}{octave}.wav")), &wav).unwrap();
            }
        }
        let piano = root.path().join("lib/Piano");
        let (id, scan) = session
            .use_kit(None, &piano, Some(MiddleC::C5), "#4dd6c8")
            .unwrap();
        assert!(!scan.needs_middle_c);
        let channel = session.project.channel(id).unwrap();
        assert!(channel.is_instrument());
        assert_eq!(
            (channel.sample_set, channel.hitsound),
            (osu_format::SampleSet::Soft, osu_format::Hitsound::Whistle)
        );
        assert_eq!(channel.name, "Piano");
        session
            .edit(&Edit::AddNotes {
                channel: id,
                notes: vec![hs_core::Note {
                    time: 1000,
                    key: 60,
                    length: 100,
                    volume: 1.0,
                }],
            })
            .unwrap();
        assert!(session.root().join("samples/kits/Piano/C5.wav").is_file());

        // Under C4, C5.wav is MIDI 72, so the note on 60 has no key.
        session.set_kit_middle_c(id, MiddleC::C4).unwrap();
        assert_eq!(session.instruments.missing_keys[&id], vec![(1000, 60)]);
        session.set_kit_middle_c(id, MiddleC::C5).unwrap();
        assert!(session.instruments.missing_keys.is_empty());

        // Dropping another kit on the channel swaps its sound and keeps the note.
        session
            .use_kit(
                Some(id),
                &root.path().join("lib/Rhodes"),
                Some(MiddleC::C5),
                "#fff",
            )
            .unwrap();
        let channel = session.project.channel(id).unwrap();
        assert_eq!(channel.notes.len(), 1);
        assert!(
            matches!(&channel.instrument, Some(hs_core::InstrumentSource::Kit(k)) if k.name == "Rhodes")
        );
        assert!(session.root().join("samples/kits/Rhodes/C5.wav").is_file());
        // A sample channel refuses a kit.
        let kick = session.project.next_channel_id;
        session
            .edit(&Edit::AddChannel {
                props: hs_core::ChannelProps::from(&hs_core::Channel::new(
                    0,
                    "Kick",
                    osu_format::SampleSet::Normal,
                    osu_format::Hitsound::Normal,
                )),
                index: None,
                events: vec![],
                notes: vec![],
            })
            .unwrap();
        assert!(session.use_kit(Some(kick), &piano, None, "#fff").is_err());
    }

    #[test]
    fn a_soundfont_channel_renders_its_notes_and_exports_a_chord_as_one_mix() {
        let root = tempfile::tempdir().unwrap();
        let dir = mapset(root.path(), "1 A - B", &["Hard"]);
        let mut session =
            Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
        let sf2 = root.path().join("sine.sf2");
        std::fs::write(&sf2, hs_audio::soundfont::test_sine_sf2()).unwrap();
        let (preset, _) = crate::keysounds::soundfont_source(&sf2, 0, 0).unwrap();
        let channel = hs_core::Channel::instrument(
            0,
            "Sine",
            Some(hs_core::InstrumentSource::SoundFont(preset.clone())),
        );
        let note = |key, volume| hs_core::Note {
            time: 1000,
            key,
            length: 300,
            volume,
        };
        session
            .edit(&Edit::AddChannel {
                props: hs_core::ChannelProps::from(&channel),
                index: None,
                events: vec![],
                notes: vec![note(69, 1.0), note(76, 0.5)],
            })
            .unwrap();
        assert_eq!(session.instruments, InstrumentStatus::default());
        let rendered = session
            .root()
            .join("samples/rendered")
            .join(&preset.sha256[..16]);
        assert!(rendered.join("b0-p0-k69-v127-500ms.wav").is_file());
        assert!(rendered.join("b0-p0-k76-v127-500ms.wav").is_file());

        // The chord on Hard's circle is one soft-hitwhistle mix at the louder note's volume.
        let plan = session.plan_export();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        let whistles: Vec<_> = plan
            .samples
            .iter()
            .filter(|s| s.name.starts_with("soft-hitwhistle"))
            .collect();
        assert_eq!(
            whistles.len(),
            1,
            "{:?}",
            plan.samples.iter().map(|s| &s.name).collect::<Vec<_>>()
        );
        assert!(
            whistles[0].content.contains("50%"),
            "{}",
            whistles[0].content
        );
        // Undo removes the channel; the cached renders stay for a redo.
        session.step_history(false);
        assert!(session.project.channels.is_empty());
        assert!(rendered.join("b0-p0-k69-v127-500ms.wav").is_file());
    }

    #[test]
    fn a_separated_stem_is_one_undo_step_and_goes_out_of_date_with_the_song() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("1 A - B");
        std::fs::create_dir_all(&dir).unwrap();
        let osu = diff("Hard").replace("Mode: 0", "AudioFilename: audio.wav\nMode: 0");
        std::fs::write(dir.join("A - B (me) [Hard].osu"), osu).unwrap();
        let song = |frames| {
            hs_export::wav::encode_pcm16(&hs_audio::AudioBuffer::silent(44_100, 2, frames))
        };
        std::fs::write(dir.join("audio.wav"), song(44_100)).unwrap();
        let dir = dir.canonicalize().unwrap();
        let mut session =
            Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
        let project = session.root().to_path_buf();
        let model = root.path().join("drums.onnx");
        std::fs::write(&model, b"model").unwrap();
        let runtime = root.path().join("onnxruntime.dll");
        std::fs::write(&runtime, b"dll").unwrap();

        let request = session.separation_request(&model, &runtime).unwrap();
        assert_eq!(request.song, dir.join("audio.wav"));
        assert!(request.known.is_empty());
        // Stand in for the thread's result: a real OGG at the song's length.
        std::fs::create_dir(project.join("stems")).unwrap();
        let ogg =
            hs_export::encode::encode_vorbis(&hs_audio::AudioBuffer::silent(44_100, 2, 44_100));
        std::fs::write(project.join("stems/drums.ogg"), ogg.unwrap()).unwrap();
        let origin = StemOrigin::Separated {
            model_sha256: separation::sha256_file(&model).unwrap(),
            song_sha256: separation::sha256_file(&request.song).unwrap(),
        };
        let stem = SeparatedStem {
            root: project.clone(),
            song: request.song.clone(),
            path: "stems/drums.ogg".into(),
            origin: origin.clone(),
            reused: false,
            scaled_db: None,
        };
        session.apply_separation(&stem).unwrap();
        assert_eq!(session.project.audio.stem_origin.as_ref(), Some(&origin));
        let view = session.workspace();
        assert!(view.stem_ready && !view.stem_outdated && view.can_undo);

        // The song is replaced in the mapset: the stem no longer matches it.
        std::fs::write(dir.join("audio.wav"), song(44_200)).unwrap();
        session.refresh().unwrap();
        let view = session.workspace();
        assert!(view.stem_outdated);
        assert!(
            view.warnings
                .iter()
                .any(|w| w.contains("Separate it again"))
        );

        // One undo step removes it; the history still offers it for reuse.
        session.step_history(false);
        assert_eq!(session.project.audio.stem, None);
        assert_eq!(session.project.audio.stem_origin, None);
        assert!(!session.workspace().stem_outdated);
        let again = session.separation_request(&model, &runtime).unwrap();
        assert_eq!(again.known, vec![("stems/drums.ogg".into(), origin)]);

        // A stem for another project is refused.
        let elsewhere = SeparatedStem {
            root: root.path().to_path_buf(),
            ..stem
        };
        assert!(session.apply_separation(&elsewhere).is_err());
    }

    #[test]
    fn a_separated_stem_shorter_than_its_song_is_out_of_date() {
        // D-111: an older build's Vorbis decode dropped frames, so a stem separated from
        // the same song file can be shorter than the song decodes to now.
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("1 A - B");
        std::fs::create_dir_all(&dir).unwrap();
        let osu = diff("Hard").replace("Mode: 0", "AudioFilename: audio.wav\nMode: 0");
        std::fs::write(dir.join("A - B (me) [Hard].osu"), osu).unwrap();
        let silence = |frames| hs_audio::AudioBuffer::silent(44_100, 2, frames);
        std::fs::write(
            dir.join("audio.wav"),
            hs_export::wav::encode_pcm16(&silence(44_100)),
        )
        .unwrap();
        let dir = dir.canonicalize().unwrap();
        let mut session =
            Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
        let project = session.root().to_path_buf();
        std::fs::create_dir(project.join("stems")).unwrap();
        let separated = |file: &str, frames| {
            let ogg = hs_export::encode::encode_vorbis(&silence(frames)).unwrap();
            std::fs::write(project.join("stems").join(file), ogg).unwrap();
            SeparatedStem {
                root: project.clone(),
                song: dir.join("audio.wav"),
                path: Path::new("stems").join(file),
                origin: StemOrigin::Separated {
                    model_sha256: "0".repeat(64),
                    song_sha256: separation::sha256_file(&dir.join("audio.wav")).unwrap(),
                },
                reused: false,
                scaled_db: None,
            }
        };

        session
            .apply_separation(&separated("short.ogg", 44_100 - 412))
            .unwrap();
        let view = session.workspace();
        assert!(view.stem_ready && view.stem_outdated);
        assert!(
            view.warnings
                .iter()
                .any(|w| w.contains("not the song's length")),
            "{:?}",
            view.warnings
        );

        session
            .apply_separation(&separated("drums.ogg", 44_100))
            .unwrap();
        let view = session.workspace();
        assert!(view.stem_ready && !view.stem_outdated);
        assert!(
            !view.warnings.iter().any(|w| w.contains("stem")),
            "{:?}",
            view.warnings
        );
    }

    #[test]
    fn importing_a_stem_clears_a_separated_origin() {
        let mut project = Project::new("t", "m");
        project.audio.stem_origin = Some(StemOrigin::Separated {
            model_sha256: "a".into(),
            song_sha256: "b".into(),
        });
        project.audio.stem = Some("stems/drums.ogg".into());
        project
            .apply(&Edit::SetStem {
                path: Some("stems/site.ogg".into()),
                origin: None,
            })
            .unwrap();
        assert_eq!(project.audio.stem_origin, None);
    }

    #[test]
    fn a_moved_mapset_is_reported_and_opens_at_its_new_folder_as_a_change() {
        let root = tempfile::tempdir().unwrap();
        let old = mapset(root.path(), "1 A - B", &["Hard"]);
        let mut session =
            Session::create(Arc::new(|_| {}), &old, &root.path().join("p"), None).unwrap();
        session.save().unwrap();
        let file = session.file().to_path_buf();
        drop(session);
        assert_eq!(moved_mapset(&file, &NetworkTrust::default()), None);

        let songs = root.path().join("Songs");
        std::fs::create_dir(&songs).unwrap();
        std::fs::rename(&old, songs.join("1 A - B")).unwrap();
        let moved = moved_mapset(&file, &NetworkTrust::default()).unwrap();
        assert_eq!(moved.diff_files, ["A - B (me) [Hard].osu"]);
        assert!(Session::open(Arc::new(|_| {}), &file, None, &NetworkTrust::default()).is_err());

        let new = songs.join("1 A - B").canonicalize().unwrap();
        let mut session = Session::open_relocated(
            Arc::new(|_| {}),
            &file,
            None,
            &new,
            &NetworkTrust::default(),
        )
        .unwrap();
        assert_eq!(session.project.mapset_dir, new);
        assert!(
            session.workspace().dirty,
            "the new folder is an unsaved change"
        );
        session.save().unwrap();
        drop(session);
        assert_eq!(moved_mapset(&file, &NetworkTrust::default()), None);
        // A folder without standard or catch difficulties is refused as before.
        let empty = root.path().join("empty");
        std::fs::create_dir(&empty).unwrap();
        assert!(
            Session::open_relocated(
                Arc::new(|_| {}),
                &file,
                None,
                &empty,
                &NetworkTrust::default()
            )
            .is_err()
        );
    }

    #[test]
    fn a_restored_project_is_an_unsaved_change_on_its_mapset() {
        // D-131.
        let root = tempfile::tempdir().unwrap();
        let dir = mapset(root.path(), "1 A - B", &["Hard"]);
        let mut session =
            Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
        assert!(!session.dirty());
        let mut recovered = session.project.clone();
        recovered.name = "Recovered".into();
        recovered.mapset_dir = root.path().join("elsewhere");
        let mut kick = hs_core::Channel::new(
            0,
            "Kick",
            osu_format::SampleSet::Drum,
            osu_format::Hitsound::Normal,
        );
        kick.add_event(1000);
        recovered.add_channel(kick);
        session.restore(recovered);
        assert!(session.dirty());
        assert_eq!(session.project.name, "Recovered");
        assert_eq!(
            session.project.mapset_dir,
            dir.canonicalize().unwrap(),
            "the opened mapset stays"
        );
        assert_eq!(session.project.channels.len(), 1);
        session.save().unwrap();
        assert!(!session.dirty());
    }

    #[test]
    fn network_paths_a_project_names_are_not_opened_unless_trusted() {
        // D-127: `.invalid` never resolves, so a lookup would fail slowly instead of
        // being refused at once with the network message.
        let share = r"\\hitsounds-rs-test.invalid\share";
        let root = tempfile::tempdir().unwrap();
        let dir = mapset(root.path(), "1 A - B", &["Hard"]);
        let mut session =
            Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
        let kit = hs_core::instrument::Kit {
            library_path: PathBuf::from(format!(r"{share}\Piano")),
            name: "Piano".into(),
            middle_c: None,
            variants: vec![hs_core::instrument::KitVariant {
                name: String::new(),
                length_ms: 500,
                keys: [(60, "60.wav".to_owned())].into(),
            }],
            variant_rule: hs_core::instrument::VariantRule::ByLength,
            cut_at_note_end: false,
        };
        let mut piano =
            hs_core::Channel::instrument(0, "Piano", Some(hs_core::InstrumentSource::Kit(kit)));
        piano.add_notes([hs_core::Note {
            time: 1000,
            key: 60,
            length: 100,
            volume: 1.0,
        }]);
        session.project.add_channel(piano);
        session.sync_playback();
        let untrusted = |text: &str| text.contains("network location you haven't chosen");
        assert!(
            session.instruments.errors.iter().any(|e| untrusted(e)),
            "{:?}",
            session.instruments.errors
        );
        assert!(
            !root.path().join("p.hsproj/samples").exists(),
            "nothing was copied"
        );
        session.save().unwrap();
        let file = session.file().to_path_buf();
        drop(session);

        let mut json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        json["mapset_dir"] = format!(r"{share}\1 A - B").into();
        std::fs::write(&file, json.to_string()).unwrap();
        // The shell is told the mapset is missing, so it asks the user for it.
        assert!(moved_mapset(&file, &NetworkTrust::default()).is_some());
        let opened = Session::open(Arc::new(|_| {}), &file, None, &NetworkTrust::default());
        assert!(opened.is_err_and(|e| untrusted(&e)));
    }

    #[test]
    fn a_project_saved_on_windows_opens_with_its_backslash_paths() {
        // D-165: `..\1 A - B` is two names on every OS, not one name with a backslash.
        let root = tempfile::tempdir().unwrap();
        let dir = mapset(root.path(), "1 A - B", &["Hard"]);
        let mut session =
            Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
        session.save().unwrap();
        let file = session.file().to_path_buf();
        drop(session);

        let mut json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        json["mapset_dir"] = r"..\1 A - B".into();
        std::fs::write(&file, json.to_string()).unwrap();
        assert_eq!(moved_mapset(&file, &NetworkTrust::default()), None);
        let opened =
            Session::open(Arc::new(|_| {}), &file, None, &NetworkTrust::default()).unwrap();
        assert_eq!(opened.project.mapset_dir, dir);
    }

    #[test]
    fn a_missing_link_resolves_through_its_folder() {
        // The watcher compares resolved paths, so a link that isn't there yet still
        // gets one (macOS reports `/private/var/…` for `/var/…`).
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().canonicalize().unwrap();
        let there = root.path().join("song.mid");
        std::fs::write(&there, b"").unwrap();
        assert_eq!(resolved(&there), Some(folder.join("song.mid")));
        assert_eq!(
            resolved(&root.path().join("later.mid")),
            Some(folder.join("later.mid"))
        );
        assert_eq!(resolved(&root.path().join("gone").join("a.mid")), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_file_behind_a_symlinked_folder_resolves_to_the_real_one() {
        let root = tempfile::tempdir().unwrap();
        let real = root.path().join("real");
        std::fs::create_dir(&real).unwrap();
        std::fs::write(real.join("song.mid"), b"").unwrap();
        let link = root.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert_eq!(
            resolved(&link.join("song.mid")),
            Some(real.canonicalize().unwrap().join("song.mid"))
        );
        // The key a watcher event for the real path produces is one of the wanted ones.
        let wanted = [
            hs_core::paths::host_key(&link.join("song.mid")),
            hs_core::paths::host_key(&resolved(&link.join("song.mid")).unwrap()),
        ];
        assert!(wanted.contains(&hs_core::paths::host_key(
            &real.canonicalize().unwrap().join("song.mid")
        )));
    }

    #[test]
    fn a_mapset_without_targets_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let real = mapset(root.path(), "1 A - B", &["Hard"]);
        let empty = mapset(root.path(), "2 Empty", &[]);
        let mut session =
            Session::create(Arc::new(|_| {}), &real, &root.path().join("p"), None).unwrap();
        assert!(
            session
                .set_mapset(&empty)
                .unwrap_err()
                .contains("No readable standard or catch")
        );
        assert_eq!(session.project.mapset_dir, real);
    }

    #[test]
    fn a_base_hitsound_difficulty_is_not_a_difficulty_to_hitsound() {
        let root = tempfile::tempdir().unwrap();
        // D-95: the export's own output, sorting before the real difficulty.
        let dir = mapset(
            root.path(),
            "1 A - B",
            &["Hitsounds (base layer)", "Insane"],
        );
        let session =
            Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
        let files: Vec<_> = session
            .project
            .diffs
            .iter()
            .map(|d| d.file.as_str())
            .collect();
        assert_eq!(files, ["A - B (me) [Insane].osu"]);
    }

    #[test]
    fn mix_in_lists_its_custom_index_cost() {
        // D-188: a channel on Mix in is priced against Keep. The hat shares 1000 ms
        // with the kick and plays alone at 2000 ms.
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("1 A - B");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("A - B (me) [Hard].osu"),
            diff("Hard").replace(
                "256,192,1000,1,0,0:0:0:0:\n",
                "256,192,1000,1,0,0:0:0:0:\n256,192,2000,1,0,0:0:0:0:\n",
            ),
        )
        .unwrap();
        let dir = dir.canonicalize().unwrap();
        let mut session =
            Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
        for (name, sound, events) in [
            ("Kick", osu_format::Hitsound::Normal, vec![1000]),
            ("Hat", osu_format::Hitsound::Whistle, vec![1000, 2000]),
        ] {
            let channel = hs_core::Channel::new(0, name, osu_format::SampleSet::Drum, sound);
            session
                .edit(&Edit::AddChannel {
                    props: hs_core::ChannelProps::from(&channel),
                    index: None,
                    events,
                    notes: Vec::new(),
                })
                .unwrap();
        }
        assert!(
            session.stacked_costs().is_empty(),
            "no channel is on Mix in"
        );
        let hat = session.project.channels[1].id;
        let mut props = hs_core::ChannelProps::from(&session.project.channels[1]);
        props.stacked = hs_core::Stacked::Mix;
        session.edit(&Edit::SetChannel { id: hat, props }).unwrap();
        let costs = session.stacked_costs();
        assert_eq!(costs.len(), 1, "only the hat is on Mix in");
        let count = |p: &Project| {
            hs_export::custom_index_count(
                p,
                p.diffs
                    .iter()
                    .filter_map(|d| Some((d, &session.mapset.diffs.get(&d.file)?.timeline))),
            )
        };
        let mut kept = session.project.clone();
        kept.channels[1].stacked = hs_core::Stacked::Keep;
        assert_eq!(costs[&hat], (count(&session.project), count(&kept)));
    }

    #[test]
    fn monitoring_toggles_and_undone_channel_addition_do_not_leave_project_dirty() {
        let root = tempfile::tempdir().unwrap();
        let dir = mapset(root.path(), "1 A - B", &["Hard"]);
        let mut session =
            Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
        assert!(!session.dirty());

        let kick = hs_core::Channel::new(
            0,
            "Kick",
            osu_format::SampleSet::Drum,
            osu_format::Hitsound::Normal,
        );
        session
            .edit(&Edit::AddChannel {
                props: hs_core::ChannelProps::from(&kick),
                index: None,
                events: Vec::new(),
                notes: Vec::new(),
            })
            .unwrap();
        assert!(session.dirty());

        // Undoing the only edit returns to the saved state even though next_channel_id advanced.
        session.step_history(false);
        assert!(
            !session.dirty(),
            "undoing back to saved state must clear dirty"
        );
        // A group id is never reused across undo either (D-177).
        session.step_history(true);
        let kick_id = session.project.channels[0].id;
        let group = |session: &mut Session| {
            session
                .edit(&Edit::AddGroup {
                    name: "Drums".into(),
                    channels: vec![kick_id],
                })
                .unwrap();
            session.project.groups.last().unwrap().id
        };
        let first = group(&mut session);
        session.step_history(false);
        assert_ne!(group(&mut session), first);
        session.step_history(false);
        session.step_history(false);
        assert!(!session.dirty(), "the counters don't make it unsaved");

        // Re-adding, saving, then toggling mute/solo (D-14a) does not mark the project dirty.
        session.step_history(true);
        session.save().unwrap();
        assert!(!session.dirty());
        let id = session.project.channels[0].id;
        session
            .edit(&Edit::SetMonitor {
                id,
                muted: true,
                solo: false,
            })
            .unwrap();
        assert!(!session.dirty(), "mute is monitoring-only (D-14a)");
        // Nor does layout: a row's height (D-176) or a folded group (D-177).
        session
            .edit(&Edit::SetRowHeight {
                id,
                height: Some(60),
            })
            .unwrap();
        assert!(!session.dirty(), "a row height is layout");
        session
            .edit(&Edit::AddGroup {
                name: "Drums".into(),
                channels: vec![id],
            })
            .unwrap();
        session.save().unwrap();
        let group = session.project.groups[0].id;
        session
            .edit(&Edit::FoldGroup {
                id: group,
                folded: true,
            })
            .unwrap();
        assert!(!session.dirty(), "a fold is layout");
    }

    /// D-189: a load says what it trimmed, once; a whole load keeps the file as it is.
    #[test]
    fn sample_loads_report_trims_and_can_keep_the_whole_file() {
        let root = tempfile::tempdir().unwrap();
        let dir = mapset(root.path(), "1 A - B", &["Hard"]);
        let mut session =
            Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
        let mut buf = hs_audio::AudioBuffer::silent(1000, 1, 100);
        buf.samples
            .extend((0..200).map(|i| 0.8 * (1.0 - i as f32 / 200.0)));
        buf.samples.extend(vec![0.0; 300]);
        let src = root.path().join("hat.wav");
        let bytes = hs_export::wav::encode_pcm16(&buf);
        std::fs::write(&src, &bytes).unwrap();
        session.import_audio(&src, false).unwrap();
        let trimmed = session.take_trimmed().expect("the load trimmed");
        assert_eq!(trimmed.name, "hat.wav");
        assert_eq!((trimmed.cut.start_ms, trimmed.cut.end_ms), (100.0, 300.0));
        assert!(session.take_trimmed().is_none(), "said once");
        let whole = session.import_audio_whole(&src).unwrap();
        assert!(session.take_trimmed().is_none());
        assert_eq!(std::fs::read(session.root().join(whole)).unwrap(), bytes);
    }

    #[test]
    fn import_slider_sample_copies_dedups_and_respects_network_trust() {
        let root = tempfile::tempdir().unwrap();
        let dir = mapset(root.path(), "1 A - B", &["Hard"]);
        let mut session =
            Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();

        let src = root.path().join("slide_loop.wav");
        let buf = hs_audio::AudioBuffer::silent(44_100, 1, 2205);
        std::fs::write(&src, hs_export::wav::encode_pcm16(&buf)).unwrap();

        let first = session.import_slider_sample(&src).unwrap();
        assert!(first.starts_with("samples"));
        let second = session.import_slider_sample(&src).unwrap();
        assert_eq!(
            first, second,
            "identical sample reuses existing copy (D-45)"
        );

        let untrusted = Path::new(r"\\hitsounds-rs-test.invalid\share\slide.wav");
        let err = session.import_slider_sample(untrusted).unwrap_err();
        assert!(err.contains("network location"), "{err}");
    }

    #[test]
    fn restore_backup_reloads_mapset_and_updates_backup_list() {
        let root = tempfile::tempdir().unwrap();
        let dir = mapset(root.path(), "1 A - B", &["Hard"]);
        let diff_path = dir.join("A - B (me) [Hard].osu");
        let original = std::fs::read_to_string(&diff_path).unwrap();
        let mut session =
            Session::create(Arc::new(|_| {}), &dir, &root.path().join("p"), None).unwrap();
        assert!(session.backups().is_empty());

        let sample_path = root.path().join("clap.wav");
        let frames = 2205;
        let pcm: Vec<f32> = (0..frames)
            .flat_map(|i| {
                let s = (i as f32 * 0.1).sin() * 0.6;
                [s, s]
            })
            .collect();
        std::fs::write(
            &sample_path,
            hs_export::wav::encode_pcm16(&hs_audio::AudioBuffer {
                sample_rate: 44_100,
                channels: 2,
                samples: pcm,
            }),
        )
        .unwrap();
        let mut clap = hs_core::Channel::new(
            0,
            "Clap",
            osu_format::SampleSet::Soft,
            osu_format::Hitsound::Clap,
        );
        clap.sample = hs_core::SampleSource::File { path: sample_path };
        session
            .edit(&Edit::AddChannel {
                props: hs_core::ChannelProps::from(&clap),
                index: None,
                events: vec![1000],
                notes: Vec::new(),
            })
            .unwrap();

        let plan = session.plan_export();
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        session.export().unwrap();
        assert_ne!(std::fs::read_to_string(&diff_path).unwrap(), original);
        let backups = session.backups();
        assert_eq!(backups.len(), 1);

        let restored = session.restore_backup(&backups[0].id).unwrap();
        assert_eq!(restored.diffs_restored, 1);
        assert_eq!(std::fs::read_to_string(&diff_path).unwrap(), original);
        assert!(session.pending_export().is_err());
        assert_eq!(session.backups().len(), 2);
    }

    fn tone_wav(amp: f32, frames: usize) -> Vec<u8> {
        hs_export::wav::encode_pcm16(&hs_audio::AudioBuffer {
            sample_rate: 44_100,
            channels: 1,
            samples: (0..frames)
                .map(|i| amp * if i % 4 < 2 { 1.0 } else { -1.0 })
                .collect(),
        })
    }

    /// A session on a one-difficulty mapset with a Kick sample channel hitting 1000.
    fn kick_session(root: &Path) -> (Session, PathBuf) {
        let dir = mapset(root, "1 A - B", &["Hard"]);
        let mut session = Session::create(Arc::new(|_| {}), &dir, &root.join("p"), None).unwrap();
        let file = root.join("kick.wav");
        std::fs::write(&file, tone_wav(0.5, 4410)).unwrap();
        let copy = session.import_audio_whole(&file).unwrap();
        let mut props = hs_core::ChannelProps::from(&hs_core::Channel::new(
            0,
            "Kick",
            osu_format::SampleSet::Drum,
            osu_format::Hitsound::Normal,
        ));
        props.sample = SampleSource::File { path: copy.clone() };
        session
            .edit(&Edit::AddChannel {
                props,
                index: None,
                events: vec![1000],
                notes: vec![],
            })
            .unwrap();
        (session, copy)
    }

    /// D-203: a sample's waveform is read once, read again when the file changes, and
    /// shaping is measured from the one decode.
    #[test]
    fn sample_waves_are_cached_and_shaping_is_measured() {
        let root = tempfile::tempdir().unwrap();
        let (mut session, copy) = kick_session(root.path());
        let wave = session.sample_wave(&copy).unwrap();
        assert!((wave.raw_peak - 0.5).abs() < 1e-3);
        assert!((wave.duration_ms - 100.0).abs() < 0.1);
        assert_eq!(wave.peaks.len(), crate::wave::WAVE_BUCKETS);
        assert!(Arc::ptr_eq(&wave, &session.sample_wave(&copy).unwrap()));

        let plain = session
            .sample_fx_stats(&copy, &hs_core::SampleFx::default())
            .unwrap();
        assert!(!plain.clipped && (plain.pre_clip_peak - 0.5).abs() < 1e-3);
        assert_eq!(plain, wave.raw_stats);
        let loud = hs_core::SampleFx {
            gain: 3.0,
            end_ms: Some(50),
            ..hs_core::SampleFx::default()
        };
        let stats = session.sample_fx_stats(&copy, &loud).unwrap();
        assert!(stats.clipped && (stats.pre_clip_peak - 1.5).abs() < 1e-2);
        assert!((stats.duration_ms - 50.0).abs() < 0.1);

        // Replaced on disk: a new wave, and shaping measured from the new file.
        std::fs::write(session.root().join(&copy), tone_wav(0.25, 8820)).unwrap();
        let again = session.sample_wave(&copy).unwrap();
        assert!(!Arc::ptr_eq(&wave, &again));
        assert!((again.duration_ms - 200.0).abs() < 0.1);
        let stats = session.sample_fx_stats(&copy, &loud).unwrap();
        assert!((stats.pre_clip_peak - 0.75).abs() < 1e-2);
        assert!(
            session
                .sample_wave(Path::new("samples/missing.wav"))
                .is_none()
        );

        // D-188: the file cost of shaping, only for a shaped channel.
        let id = session.project.channels[0].id;
        assert_eq!(session.fx_file_costs().get(&id), None);
        let mut props = hs_core::ChannelProps::from(&session.project.channels[0]);
        props.sample_fx = loud;
        session.edit(&Edit::SetChannel { id, props }).unwrap();
        assert_eq!(session.project.channels[0].sample_fx, loud.normalized());
        let (with, without) = session.fx_file_costs()[&id];
        assert_eq!(session.fx_file_cost(id), Some((with, without)));
        assert_eq!(with, without, "one shaped kick still needs one index");
        session.playback.fake_loop(4000.0, 1000.0);
        session.refresh().unwrap();
        assert!(session.playback.loop_length_ms().is_none());
        assert!(!Arc::ptr_eq(&again, &session.sample_wave(&copy).unwrap()));
        session.playback.fake_loop(4000.0, 1000.0);
        session.restore(session.project.clone());
        assert!(session.playback.loop_length_ms().is_none());
    }

    /// D-202: a chosen file becomes the default hitnormal, and empty objects play it
    /// when nothing else was set; one undo puts both back.
    #[test]
    fn importing_a_default_hitnormal_sets_it_and_the_fallback() {
        let root = tempfile::tempdir().unwrap();
        let (mut session, _) = kick_session(root.path());
        let file = root.path().join("soft-hn.wav");
        std::fs::write(&file, tone_wav(0.3, 2205)).unwrap();
        let copy = session.import_default_hitnormal(&file).unwrap();
        assert!(session.root().join(&copy).is_file());
        assert_eq!(
            session.project.export.default_hitnormal.source,
            hs_core::DefaultHitnormalSource::File { path: copy.clone() }
        );
        assert_eq!(
            session.project.fallback,
            hs_core::FallbackTarget::DefaultHitnormal
        );
        // Auditioning it needs an output device; without one it says so.
        let heard = session.audition_default_hitnormal();
        assert!(heard.is_ok() || session.playback.device_error().is_some());
        session.step_history(false);
        assert_eq!(
            session.project.export.default_hitnormal,
            hs_core::DefaultHitnormal::default()
        );
        assert_eq!(session.project.fallback, hs_core::FallbackTarget::None);
        // A fallback already chosen is left alone.
        let id = session.project.channels[0].id;
        session
            .edit(&Edit::SetFallback {
                channel: hs_core::FallbackTarget::Channel(id),
            })
            .unwrap();
        session.import_default_hitnormal(&file).unwrap();
        assert_eq!(
            session.project.fallback,
            hs_core::FallbackTarget::Channel(id)
        );
    }

    /// D-206: one pass of a pattern at the red line's tempo, through the export's
    /// packing: muted channels drop out and the loop is the pattern's length.
    #[test]
    fn a_pattern_loop_lays_one_pass_at_the_red_lines_tempo() {
        let root = tempfile::tempdir().unwrap();
        let (mut session, _) = kick_session(root.path());
        let kick = session.project.channels[0].id;
        let pattern = hs_core::Pattern {
            id: 0,
            name: "Beat".into(),
            length: 2 * hs_core::pattern::TICKS_PER_BEAT,
            steps: vec![
                hs_core::Step {
                    channel: kick,
                    at: 0,
                },
                hs_core::Step {
                    channel: kick,
                    at: 24,
                },
                hs_core::Step {
                    channel: kick,
                    at: 72,
                },
            ],
        };
        session
            .edit(&Edit::PutPattern {
                pattern,
                clips: vec![],
            })
            .unwrap();
        let id = session.project.patterns[0].id;
        // The mapset's red line is 500 ms a beat.
        let (hits, state) = session.pattern_loop_hits(id, 5000.0).unwrap();
        assert_eq!((state.beat_ms, state.length_ms), (500.0, 1000.0));
        assert_eq!(
            hits.iter().map(|h| h.time).collect::<Vec<_>>(),
            vec![0, 250, 750]
        );
        assert!(hits.iter().all(|h| h.sounds.iter().any(|s| {
            s.content
                .iter()
                .any(|m| matches!(&m.source, Source::File { .. }))
        })));
        // The song's own kick at 1000 is not in the loop.
        assert!(hits.iter().all(|h| h.time < 1000));
        assert!(session.pattern_loop_hits(99, 0.0).is_err());

        session
            .edit(&Edit::SetMonitor {
                id: kick,
                muted: true,
                solo: false,
            })
            .unwrap();
        let (hits, _) = session.pattern_loop_hits(id, 0.0).unwrap();
        assert!(hits.iter().all(|h| h.sounds.is_empty()), "{hits:?}");

        // Playing it needs an output device.
        if session.playback.device_error().is_some() {
            assert!(session.start_pattern_loop(id, 0.0).is_err());
            return;
        }
        session.start_pattern_loop(id, 0.0).unwrap();
        let (looping, beat) = session.pattern_loop().unwrap();
        assert_eq!(looping, id);
        assert!((0.0..2.0).contains(&beat));
        session.stop_pattern_loop();
        assert_eq!(session.pattern_loop(), None);
        // Playing the song ends a loop too.
        session.start_pattern_loop(id, 0.0).unwrap();
        session.transport(Transport::Play).unwrap();
        assert_eq!(session.pattern_loop(), None);
        session.transport(Transport::Pause).unwrap();
    }

    /// D-206: pausing during a pattern loop ends it, so it is never left looping with
    /// the song's transport stopped.
    #[test]
    fn pausing_ends_a_pattern_loop() {
        let root = tempfile::tempdir().unwrap();
        let (mut session, _) = kick_session(root.path());
        session.pattern_loop = Some(PatternLoop {
            pattern: 0,
            at_ms: 0.0,
            beat_ms: 500.0,
            length_ms: 1000.0,
        });
        session.playback.fake_loop(4000.0, 1000.0);
        assert_eq!(session.playback.loop_length_ms(), Some(1000.0));
        // Without an output device the pause itself fails, after the loop ends.
        let _ = session.transport(Transport::Pause);
        assert_eq!(session.playback.loop_length_ms(), None);
        assert_eq!(session.pattern_loop(), None);
        // A rate change leaves a loop alone.
        session.playback.fake_loop(4000.0, 1000.0);
        let _ = session.transport(Transport::Rate { rate: 0.5 });
        assert_eq!(session.playback.loop_length_ms(), Some(1000.0));
    }
}
