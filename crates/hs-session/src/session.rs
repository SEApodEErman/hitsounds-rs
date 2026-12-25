//! One open project, its undo history, and the editor's cached mapset and playback.

use crate::Notice;
use crate::keysounds::{InstrumentStatus, Keysounds};
use crate::mapset::{Mapset, is_osu};
use crate::midi_import::{ColourFor, PendingImport};
use crate::playback::Playback;
use hs_core::paths::NetworkTrust;
use hs_core::project::Monitor;
use hs_core::projection::{Redline, project};
use hs_core::{DiffTimeline, Edit, History, Ms, Project, Projection};
use hs_export::{ExportPlan, SampleLibrary};
use notify::RecommendedWatcher;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod apply_template;
mod audition;
mod hitsounds;
mod instruments;
mod links;
mod mapset_folder;
mod midi;
mod open;
mod pattern_loop;
mod preview;
mod project_samples;
mod run_export;
mod stem;
pub use apply_template::{AppliedTemplate, SavedSetup};
pub use links::LinkReport;
pub use mapset_folder::GuideCues;
pub use midi::ImportStatus;
pub use open::{MovedMapset, OpenOutcome, moved_mapset};
use pattern_loop::PatternLoop;
pub use preview::Transport;
pub use run_export::CompletedExport;

/// Called from the file watcher's thread with the mapset folder whenever a `.osu` in it
/// changes (D-20). The UI shell refreshes the session in response.
pub type OnMapsetChange = Arc<dyn Fn(&Path) + Send + Sync>;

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
    pub hs_import: Option<crate::hitsound_import::PendingHitsounds>,
    /// The project as if the pending import were done: what the editor shows and the
    /// preview plays, so its notes can be heard while the offset is nudged (keysounds.md
    /// keysounds.md §12.9).
    shown: Option<Project>,
    /// What the import summary reports beyond the import's own counts.
    pub import_status: ImportStatus,
    import_colour: ColourFor,
    /// Watches the linked MIDI files (D-104).
    link_watch: links::LinkWatch,
    /// Linked files that are missing or don't parse, by link index; the link is kept
    /// and tried again when the file changes (keysounds.md §12.12).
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

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Session {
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
            link_watch: links::LinkWatch::default(),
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
        self.link_watch = links::LinkWatch::default();
        self.pending_export = None;
        self.sync_playback();
    }

    fn root(&self) -> &Path {
        self.file.parent().expect("project file has a parent")
    }

    /// The project as shown: with a pending MIDI import applied (keysounds.md §12.9).
    pub fn shown(&self) -> &Project {
        self.shown.as_ref().unwrap_or(&self.project)
    }

    /// The silent playhead follows the same range as the timeline, even when the
    /// song is missing or ends before the last hit (D-209).
    fn layer_events_and_length(
        &self,
        profile: Option<&hs_core::DiffProfile>,
        timing: Option<&crate::mapset::Difficulty>,
    ) -> (Option<Vec<(u32, Ms)>>, f64) {
        let shown = self.shown();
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
        let length_ms = self
            .playback
            .length_ms()
            .max(f64::from(last_event.max(last_object)) + 1000.0);
        (events, length_ms)
    }

    pub fn workspace(&self) -> Workspace<'_> {
        let shown = self.shown();
        let profile = self.active.as_deref().and_then(|file| shown.diff(file));
        let difficulty = self
            .active
            .as_deref()
            .and_then(|file| self.mapset.diffs.get(file));
        let timing = difficulty.or_else(|| self.reference());
        let (events, length_ms) = self.layer_events_and_length(profile, timing);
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
            length_ms,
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
        self.link_watch = links::LinkWatch::default();
        self.sync_playback();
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
                        // Reverse the history step rather than mixing old diffs with the
                        // current mapset.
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

#[cfg(test)]
mod tests;
