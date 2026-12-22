//! The mapset folder: loading it, watching it for changes (D-20), and what its difficulties
//! offer the editor.

use super::{
    Session,
    open::{directory, outside_mapset},
    run_export::read_targets,
};
use crate::Notice;
use crate::mapset::{Mapset, is_osu};
use hs_core::{DiffTimeline, Ms};
use notify::{Event, EventKind, RecursiveMode, Watcher};
use std::path::Path;
use std::sync::Arc;

/// One difficulty's editor bookmarks and Kiai ranges (D-159).
pub type GuideCues = (Arc<Vec<Ms>>, Arc<Vec<(Ms, Ms)>>);

impl Session {
    pub(super) fn watch(&mut self) {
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
                            .any(|p| is_osu(p) || crate::library_folders::is_audio(p)))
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

    pub(super) fn clear_library(&mut self) {
        self.library.clear();
        self.waves.clear();
    }

    pub(super) fn load_mapset(&mut self, mapset: Mapset) {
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

    /// The project's reference difficulty: `audio.reference_diff` when present in the
    /// mapset, else the mapset's majority-audio reference difficulty.
    pub(super) fn reference(&self) -> Option<&crate::mapset::Difficulty> {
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
}
