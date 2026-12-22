//! Making, opening and closing projects, and pointing one at another mapset.

use super::{Outcome, Reply, active, said};
use crate::{
    i18n,
    worker::{autosave::Autosave, state::State},
};
use hs_session::{Session, find_mapset, recovery};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

impl State {
    /// Asks for a mapset folder and makes a project for it.
    pub(super) fn create_from_dialog(&mut self, slot: &mut Option<Session>) -> Reply {
        let mut dialog = self.dialog(&i18n::t("worker-dialog-mapset"));
        if let Some(songs) = self.songs_dir().0 {
            dialog = dialog.set_directory(songs);
        }
        let Some(mapset) = dialog.pick_folder() else {
            return Ok(None);
        };
        self.create(slot, &mapset, None)
    }

    /// Makes a project from a hitsounded difficulty, and opens the import tab on it (D-139).
    pub(super) fn create_from_hitsounds(
        &mut self,
        slot: &mut Option<Session>,
        path: Option<PathBuf>,
    ) -> Reply {
        let osu = match path {
            Some(path) => path,
            None => {
                let mut dialog = self
                    .dialog(&i18n::t("worker-dialog-hitsounded-diff"))
                    .add_filter(i18n::t("worker-filter-osu"), &["osu"]);
                if let Some(songs) = self.songs_dir().0 {
                    dialog = dialog.set_directory(songs);
                }
                let Some(osu) = dialog.pick_file() else {
                    return Ok(None);
                };
                osu
            }
        };
        // Read it before making a project, so a file that can't be imported
        // leaves nothing behind.
        let (_source, dir) = hs_session::hitsound_import::read_source(&osu)?;
        // D-66: the .osu's own folder, or its one sibling copy of the same set.
        let mapset = match find_mapset::find_mapset(&dir) {
            Some(dir) => dir,
            None => {
                let mut dialog = self.dialog(&i18n::t("worker-dialog-mapset-for-hitsounds"));
                if let Some(songs) = dir.parent() {
                    dialog = dialog.set_directory(songs);
                }
                let Some(dir) = dialog.pick_folder() else {
                    return Ok(None);
                };
                dir
            }
        };
        if let Some(prompt) = self.multi_audio_prompt(&mapset, Some(&osu))? {
            return Ok(Some(Outcome::ChooseAudio(prompt)));
        }
        self.create_and_import_hitsounds(slot, &mapset, &osu, None)
    }

    /// Asks for another mapset folder and points the open project at it (D-67).
    pub(super) fn change_mapset(&mut self, slot: &mut Option<Session>) -> Reply {
        let session = active(slot)?;
        let mut dialog = self.dialog(&i18n::t("worker-dialog-change-mapset"));
        if let Some(parent) = session.project.mapset_dir.parent() {
            dialog = dialog.set_directory(parent);
        }
        let Some(dir) = dialog.pick_folder() else {
            return Ok(None);
        };
        session.set_mapset(&dir)?;
        self.settings.touch_recent(
            session.file(),
            &session.project.name,
            &session.project.mapset_dir,
        );
        said("worker-mapset-changed")
    }

    /// Points the open project at another mapset folder (D-67).
    pub(super) fn set_mapset(&mut self, slot: &mut Option<Session>, dir: PathBuf) -> Reply {
        let session = active(slot)?;
        session.set_mapset(&dir)?;
        self.settings.touch_recent(
            session.file(),
            &session.project.name,
            &session.project.mapset_dir,
        );
        said("worker-mapset-changed")
    }

    /// Asks for a project file and opens it.
    pub(super) fn open_from_dialog(&mut self, slot: &mut Option<Session>) -> Reply {
        let Some(file) = self
            .dialog(&i18n::t("worker-dialog-open-project"))
            .add_filter(i18n::t("worker-filter-project-file"), &["json"])
            .pick_file()
        else {
            return Ok(None);
        };
        Ok(self
            .open(slot, &file)?
            .or_else(|| Some(Outcome::Notice(i18n::t("worker-project-opened")))))
    }

    /// Opens a project whose mapset folder moved, asking where it is now if need be (D-82).
    pub(super) fn open_moved(
        &mut self,
        slot: &mut Option<Session>,
        file: PathBuf,
        mapset: Option<PathBuf>,
    ) -> Reply {
        let mapset = match mapset {
            Some(dir) => dir,
            None => {
                let mut dialog = self.dialog(&i18n::t("worker-dialog-relocate"));
                if let Some(songs) = self.songs_dir().0 {
                    dialog = dialog.set_directory(songs);
                }
                let Some(dir) = dialog.pick_folder() else {
                    return Ok(None);
                };
                dir
            }
        };
        self.open_relocated(slot, &file, &mapset)?;
        said("worker-opened-relocated")
    }

    /// Closes the project and forgets what was prepared for drawing it.
    pub(super) fn close(&mut self, slot: &mut Option<Session>) -> Reply {
        *slot = None;
        self.waveform = None;
        self.guides = None;
        self.guide_cues = None;
        self.guide_objects = None;
        self.backups = None;
        self.diff_badges = None;
        self.midi_changed = Arc::default();
        said("worker-project-closed")
    }

    /// Reopens a project with the unsaved changes of a recovery copy (D-131).
    pub(super) fn recover(&mut self, slot: &mut Option<Session>, copy: PathBuf) -> Reply {
        let (file, project) = recovery::load(&copy)?;
        if let Some(outcome @ Outcome::MapsetMoved { .. }) = self.open(slot, &file)? {
            // The copy stays, and is offered again once the project opens.
            return Ok(Some(outcome));
        }
        active(slot)?.restore(project);
        // Its changes are in the project now, and this run's copy replaces it
        // when the job ends.
        if copy.parent() == self.recovery_dir.as_deref() {
            let _ = std::fs::remove_file(&copy);
        }
        // The restored changes are this run's now: kept current, and removed
        // once saved or discarded.
        self.autosave = Autosave {
            tracked: Some(file),
            ours: true,
            ..Autosave::default()
        };
        said("worker-recovery-restored")
    }
}

/// `<dir>/<name>.hsproj`, or `<name> (2).hsproj` and so on when that is taken. Characters
/// Windows forbids in file names become `_`.
pub(in crate::worker) fn free_project_path(dir: &Path, name: &str) -> PathBuf {
    let clean: String = name
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let clean = clean.trim_end_matches(['.', ' ']);
    let clean = if clean.is_empty() {
        "New project"
    } else {
        clean
    };
    (1..)
        .map(|n| match n {
            1 => dir.join(format!("{clean}.hsproj")),
            n => dir.join(format!("{clean} ({n}).hsproj")),
        })
        .find(|path| !path.exists())
        .expect("some numbered name is free")
}
