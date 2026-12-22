//! Creating and opening projects, and finding a mapset that moved.

use super::{OnMapsetChange, Session, err, run_export::read_targets};
use crate::mapset::{Mapset, is_filename, is_osu};
use hs_core::Project;
use hs_core::paths::{NetworkTrust, untrusted_message};
use std::path::{Path, PathBuf};

pub(super) fn directory(path: &Path) -> Result<PathBuf, String> {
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
pub(super) fn resolved(path: &Path) -> Option<PathBuf> {
    path.canonicalize().ok().or_else(|| {
        let folder = path.parent()?.canonicalize().ok()?;
        Some(folder.join(path.file_name()?))
    })
}

pub(super) fn outside_mapset(dir: &Path, mapset: &Path) -> Result<(), String> {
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
}
