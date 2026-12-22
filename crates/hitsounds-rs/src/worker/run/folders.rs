//! The folders the user picks: skin, Songs, projects and the sample library.

use super::{Outcome, Reply, said};
use crate::{
    i18n,
    worker::{
        folders::{detect_skins_dir, detect_songs_dir},
        state::State,
    },
};
use hs_session::{Session, library_folders};
use std::path::{Path, PathBuf};

impl State {
    /// Asks for the osu! skin folder.
    pub(super) fn choose_skin(&mut self, slot: &mut Option<Session>) -> Reply {
        // D-161: start in <osu!>/Skins when an install is detected.
        let mut dialog = self.dialog(&i18n::t("worker-dialog-skin"));
        if let Some(dir) = detect_skins_dir() {
            dialog = dialog.set_directory(dir);
        }
        let Some(path) = dialog.pick_folder() else {
            return Ok(None);
        };
        self.skin(slot, Some(readable_dir(path)?))?;
        said("worker-skin-set")
    }

    /// Asks for the osu! Songs folder.
    pub(super) fn choose_songs(&mut self) -> Reply {
        let mut dialog = self.dialog(&i18n::t("worker-dialog-songs"));
        if let Some(dir) = self.songs_dir().0 {
            dialog = dialog.set_directory(dir);
        }
        let Some(path) = dialog.pick_folder() else {
            return Ok(None);
        };
        let path = readable_dir(path)?;
        self.change_settings(|settings| settings.set_songs_dir(Some(path)))?;
        said("worker-songs-set")
    }

    /// Goes back to the Songs folder of the osu! that was found, if one was.
    pub(super) fn clear_songs(&mut self) -> Reply {
        self.detected_songs = detect_songs_dir();
        self.change_settings(|settings| settings.set_songs_dir(None))?;
        if self.detected_songs.is_some() {
            said("worker-songs-detected")
        } else {
            said("worker-songs-cleared")
        }
    }

    /// Asks where new projects go. Not inside Songs, where osu! would list them.
    pub(super) fn choose_projects_dir(&mut self) -> Reply {
        let mut dialog = self.dialog(&i18n::t("worker-dialog-projects"));
        if let Some(dir) = self
            .settings
            .value
            .projects_dir
            .clone()
            .or_else(dirs::document_dir)
        {
            dialog = dialog.set_directory(dir);
        }
        let Some(path) = dialog.pick_folder() else {
            return Ok(None);
        };
        let path = readable_dir(path)?;
        if self
            .songs_dir()
            .0
            .is_some_and(|songs| is_under(&path, &songs))
        {
            return Err(i18n::t("worker-projects-in-songs"));
        }
        self.change_settings(|settings| settings.set_projects_dir(Some(path)))?;
        said("worker-projects-set")
    }

    /// Asks for a sample library folder and adds it.
    pub(super) fn add_library(&mut self) -> Reply {
        let Some(path) = self.dialog(&i18n::t("worker-dialog-library")).pick_folder() else {
            return Ok(None);
        };
        let path = readable_dir(path)?;
        // D-195: a whole drive or the home folder is asked about first. The
        // picked folder is canonical, so the home folder is too (a symlinked
        // `/home` would otherwise slip past).
        let home = dirs::home_dir().is_some_and(|home| {
            let home = home.canonicalize().unwrap_or(home);
            hs_core::paths::host_key(&home) == hs_core::paths::host_key(&path)
        });
        if home || crate::platform::is_drive_root(&path) {
            // Shown as the user knows it, without the `\\?\` `canonicalize` adds.
            let path = PathBuf::from(hs_core::paths::strip_verbatim(&path.to_string_lossy()));
            return Ok(Some(Outcome::ConfirmLibrary { path, home }));
        }
        self.change_settings(|settings| settings.add_library(&path))?;
        said("worker-library-added")
    }

    /// Copies files into a library folder (D-124).
    pub(super) fn add_to_library(&self, folder: PathBuf, files: Vec<PathBuf>) -> Reply {
        // D-124: only into a library folder, never anywhere else on disk.
        let folder = folder
            .canonicalize()
            .map_err(|e| format!("{}: {e}", folder.display()))?;
        if !self
            .settings
            .value
            .library
            .iter()
            .any(|root| is_under(&folder, root))
        {
            return Err(i18n::t("worker-not-in-library"));
        }
        let added = library_folders::add_files(&folder, &files)?;
        // D-195: the app's scanner re-reads just this folder, so the paths go
        // back as the library has them, not as `canonicalize` gave them.
        let roots = &self.settings.value.library;
        let plain = |path: &Path| as_library_has_it(path, roots);
        Ok(Some(Outcome::LibraryAdded {
            notice: added_notice(&added, &plain(&folder)),
            show: added
                .copied
                .first()
                .or(added.present.first())
                .map(|p| plain(p)),
            folder: plain(&folder),
        }))
    }
}

/// What copying files into a library folder did, in words (D-124).
pub(in crate::worker) fn added_notice(added: &library_folders::Added, folder: &Path) -> String {
    let folder = folder.file_name().map_or_else(
        || folder.display().to_string(),
        |n| n.to_string_lossy().into(),
    );
    let name = |path: &PathBuf| {
        path.file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    };
    let mut parts = Vec::new();
    match added.copied.as_slice() {
        [] => {}
        [one] => parts.push(i18n::tf(
            "worker-copied-one",
            &[
                ("file", name(one).into()),
                ("folder", folder.as_str().into()),
            ],
        )),
        many => parts.push(i18n::tf(
            "worker-copied-many",
            &[
                ("count", many.len().into()),
                ("folder", folder.as_str().into()),
            ],
        )),
    }
    match added.present.as_slice() {
        [] => {}
        [one] => parts.push(i18n::tf(
            "worker-present-one",
            &[("file", name(one).into())],
        )),
        many => parts.push(i18n::tf(
            "worker-present-many",
            &[("count", many.len().into())],
        )),
    }
    if added.skipped > 0 {
        parts.push(i18n::tf(
            "worker-skipped-not-audio",
            &[("count", added.skipped.into())],
        ));
    }
    if parts.is_empty() {
        return i18n::t("worker-nothing-to-copy");
    }
    parts.join(" · ")
}

/// `path` made absolute, if the folder can be read.
pub(super) fn readable_dir(path: PathBuf) -> Result<PathBuf, String> {
    let result = path
        .canonicalize()
        .and_then(|dir| std::fs::read_dir(&dir).map(|_| dir));
    result.map_err(|e| {
        i18n::tf(
            "worker-folder-unreadable",
            &[
                ("folder", path.display().to_string().into()),
                ("detail", e.to_string().into()),
            ],
        )
    })
}

/// Whether `child` is `parent` or inside it, resolving symlinks and `..` first. The
/// comparison itself is `hs_core::paths::is_under` (D-165).
pub(in crate::worker) fn is_under(child: &Path, parent: &Path) -> bool {
    let resolve = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    hs_core::paths::is_under(&resolve(child), &resolve(parent))
}

/// `path`, a canonical path inside a library folder, spelled under the library root it
/// is in as the settings hold that root (D-195). `canonicalize` resolves symlinks, such
/// as macOS's `/var` to `/private/var`, and on Windows adds `\\?\`, and the scanner
/// matches the folder against its roots as written.
pub(in crate::worker) fn as_library_has_it(path: &Path, roots: &[PathBuf]) -> PathBuf {
    let plain = |p: &Path| PathBuf::from(hs_core::paths::strip_verbatim(&p.to_string_lossy()));
    for root in roots {
        let Ok(canonical) = root.canonicalize() else {
            continue;
        };
        if let Ok(rest) = path.strip_prefix(&canonical) {
            let spelled = if rest.as_os_str().is_empty() {
                root.clone()
            } else {
                root.join(rest)
            };
            return plain(&spelled);
        }
    }
    plain(path)
}
