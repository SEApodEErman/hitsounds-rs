//! Recovery copies of unsaved projects (D-131). While a project has unsaved changes,
//! the app keeps a copy of it in a recovery folder of its own. A clean save, close or
//! exit removes the copy, so one that is still there at the next start means the app
//! ended without the user deciding, and it is offered back.
//!
//! The project file itself is never written by this module: restoring a copy opens
//! the project as it is on disk and puts the recovered state on top as unsaved
//! changes, so the user still chooses whether to save it.

use hs_core::Project;
use hs_core::paths::NetworkTrust;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};

const FORMAT: u32 = 1;

/// A recovery copy found in the folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recovery {
    /// The copy itself.
    pub path: PathBuf,
    /// The project file it belongs to.
    pub file: PathBuf,
    /// The project's name, for the offer.
    pub name: String,
    /// When the copy was written, in ms since the Unix epoch.
    pub saved_ms: u64,
    /// The process that wrote it, so a copy that is still running isn't offered.
    pub pid: u32,
}

#[derive(Serialize, Deserialize)]
struct Stored {
    format: u32,
    file: PathBuf,
    saved_ms: u64,
    pid: u32,
    project: serde_json::Value,
}

/// Where the copy for `project_file` goes: one file per project, named by a hash of
/// its path, compared without case or verbatim prefix on Windows and exactly elsewhere
/// (D-165).
pub fn path_for(dir: &Path, project_file: &Path) -> PathBuf {
    let key = hs_core::paths::host_key(project_file);
    let hash: String = Sha256::digest(key.as_bytes())
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect();
    dir.join(format!("{hash}.json"))
}

/// Writes the copy of `project` for `project_file`, atomically.
pub fn write(dir: &Path, project_file: &Path, project: &Project) -> Result<(), String> {
    let stored = Stored {
        format: FORMAT,
        file: project_file.to_path_buf(),
        saved_ms: now_ms(),
        pid: std::process::id(),
        project: serde_json::to_value(project).map_err(|e| e.to_string())?,
    };
    let json = serde_json::to_vec(&stored).map_err(|e| e.to_string())?;
    let shown = |e: std::io::Error| format!("{}: {e}", dir.display());
    std::fs::create_dir_all(dir).map_err(shown)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(shown)?;
    tmp.write_all(&json).map_err(shown)?;
    tmp.as_file().sync_all().map_err(shown)?;
    tmp.persist(path_for(dir, project_file))
        .map_err(|e| shown(e.error))?;
    Ok(())
}

/// Removes the copy for `project_file`, if there is one.
pub fn remove(dir: &Path, project_file: &Path) {
    let _ = std::fs::remove_file(path_for(dir, project_file));
}

/// The copies in `dir` whose project file still exists and whose project passes
/// [`Project::from_value`] (D-126), newest first. Local files only.
pub fn list(dir: &Path) -> Vec<Recovery> {
    list_trusted(dir, &NetworkTrust::default())
}

/// Like [`list`], allowing project files on network servers in `trust` (D-127).
pub fn list_trusted(dir: &Path, trust: &NetworkTrust) -> Vec<Recovery> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<Recovery> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "json"))
        .filter_map(|path| {
            let stored = read(&path).ok()?;
            if !trust.allows(&stored.file) {
                return None;
            }
            let project = Project::from_value(stored.project).ok()?;
            stored.file.is_file().then_some(Recovery {
                path,
                file: stored.file,
                name: project.name,
                saved_ms: stored.saved_ms,
                pid: stored.pid,
            })
        })
        .collect();
    found.sort_by_key(|copy| std::cmp::Reverse(copy.saved_ms));
    found
}

/// The project a copy holds, checked as a project file is (D-126), and the project
/// file it belongs to.
pub fn load(path: &Path) -> Result<(PathBuf, Project), String> {
    let stored = read(path)?;
    let project = Project::from_value(stored.project).map_err(|e| e.to_string())?;
    Ok((stored.file, project))
}

fn read(path: &Path) -> Result<Stored, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let stored: Stored = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    if stored.format != FORMAT {
        return Err("The recovery copy is from another version of hitsounds-rs.".into());
    }
    Ok(stored)
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_is_written_listed_loaded_and_removed() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("recovery");
        let file = root.path().join("p.hsproj").join("project.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let mut project = Project::new("Song", root.path().join("mapset"));
        project.save(&file).unwrap();
        project.name = "Song (edited)".into();

        write(&dir, &file, &project).unwrap();
        let found = list(&dir);
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].file.as_path(), found[0].name.as_str()),
            (file.as_path(), "Song (edited)")
        );
        assert_eq!(found[0].pid, std::process::id());
        let (back_file, back) = load(&found[0].path).unwrap();
        assert_eq!((back_file, back), (file.clone(), project.clone()));

        // One copy per project, whatever the case of its path, on Windows, which ignores
        // it. Elsewhere `A` and `a` are two files, so two copies (D-165).
        let upper = PathBuf::from(file.to_string_lossy().to_uppercase());
        if cfg!(windows) {
            assert_eq!(path_for(&dir, &upper), path_for(&dir, &file));
        } else {
            assert_ne!(path_for(&dir, &upper), path_for(&dir, &file));
        }
        write(&dir, &file, &project).unwrap();
        assert_eq!(list(&dir).len(), 1);

        remove(&dir, &file);
        assert!(list(&dir).is_empty());
    }

    #[test]
    fn copies_of_missing_projects_and_unsafe_copies_are_not_offered() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("recovery");
        let gone = root.path().join("gone").join("project.json");
        write(&dir, &gone, &Project::new("Gone", "m")).unwrap();
        assert!(list(&dir).is_empty(), "its project file is gone");
        std::fs::write(dir.join("junk.json"), "not json").unwrap();
        assert!(list(&dir).is_empty());

        // A copy is checked like a project file (D-126).
        let file = root.path().join("p").join("project.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let mut project = Project::new("Bad", "m");
        project.save(&file).unwrap();
        let kit = hs_core::instrument::Kit {
            library_path: "lib".into(),
            name: r"..\..\x".into(),
            middle_c: None,
            variants: Vec::new(),
            variant_rule: hs_core::instrument::VariantRule::ByLength,
            cut_at_note_end: false,
        };
        project.add_channel(hs_core::Channel::instrument(
            0,
            "Piano",
            Some(hs_core::InstrumentSource::Kit(kit)),
        ));
        write(&dir, &file, &project).unwrap();
        assert!(list(&dir).is_empty(), "unsafe copy must not be offered");
        assert!(load(&path_for(&dir, &file)).is_err());

        // Verbatim and plain Windows paths map to the same recovery file, on Windows.
        let same = |a: &str, b: &str| path_for(&dir, Path::new(a)) == path_for(&dir, Path::new(b));
        assert_eq!(
            same(r"\\?\C:\a\project.json", r"C:\a\project.json"),
            cfg!(windows)
        );
        assert_eq!(
            same(r"\\?\UNC\srv\share\p.json", r"\\srv\share\p.json"),
            cfg!(windows)
        );
    }
}
