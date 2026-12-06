//! List and restore direct-export backups from `<project_dir>/backups/` (D-19, D-149).

use crate::export::{ExportError, Manifest, audio_filename, osu_file, unix_ms};
use crate::names::parse_sample_name;
use crate::slider;
use crate::write::{Change, commit, snapshot};
use hs_core::paths::is_plain_name;
use osu_format::OsuDocument;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// One backup folder under `<project_dir>/backups/<id>/` (D-19, D-149).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BackupEntry {
    /// Folder name under `<project_dir>/backups/`.
    pub id: String,
    /// Full path to the backup folder.
    pub path: PathBuf,
    /// Creation time in Unix milliseconds (from the folder prefix, or directory mtime).
    pub created_ms: u64,
    /// `.osu` difficulty filenames stored in this backup, sorted.
    pub diffs: Vec<String>,
    /// Gameplay sample filenames stored in this backup, sorted.
    pub samples: Vec<String>,
}

/// Outcome of restoring a backup into the mapset (D-149).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RestoreReport {
    pub backup_id: String,
    pub mapset_dir: PathBuf,
    /// Safety backup created from replaced/removed files before restoring, if any changed.
    pub safety_backup: Option<PathBuf>,
    pub diffs_restored: usize,
    pub samples_restored: usize,
    pub files_removed: usize,
    /// Backed-up files that already matched the mapset byte-for-byte.
    pub unchanged: usize,
}

impl RestoreReport {
    pub fn changed(&self) -> bool {
        self.diffs_restored > 0 || self.samples_restored > 0 || self.files_removed > 0
    }
}

/// Lists non-empty backups under `<project_dir>/backups/`, newest first (D-149).
pub fn list_backups(project_dir: &Path) -> Vec<BackupEntry> {
    let root = project_dir.join("backups");
    let Ok(entries) = fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut backups = Vec::new();
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if !ft.is_dir() || ft.is_symlink() {
            continue;
        }
        let Ok(id) = entry.file_name().into_string() else {
            continue;
        };
        if !is_plain_name(&id) {
            continue;
        }
        let path = entry.path();
        let Ok(files) = fs::read_dir(&path) else {
            continue;
        };
        let mut diffs = Vec::new();
        let mut samples = Vec::new();
        for file in files.flatten() {
            let Ok(file_type) = file.file_type() else {
                continue;
            };
            if !file_type.is_file() || file_type.is_symlink() {
                continue;
            }
            let Ok(name) = file.file_name().into_string() else {
                continue;
            };
            if !is_plain_name(&name) {
                continue;
            }
            if osu_file(&name) {
                diffs.push(name);
            } else if parse_sample_name(&name).is_some() {
                samples.push(name);
            }
        }
        if diffs.is_empty() && samples.is_empty() {
            continue;
        }
        diffs.sort_by_key(|name| name.to_ascii_lowercase());
        samples.sort_by_key(|name| name.to_ascii_lowercase());
        let created_ms = parse_created_ms(&id).unwrap_or_else(|| {
            entry
                .metadata()
                .ok()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        });
        backups.push(BackupEntry {
            id,
            path,
            created_ms,
            diffs,
            samples,
        });
    }
    backups.sort_by(|a, b| {
        b.created_ms
            .cmp(&a.created_ms)
            .then_with(|| b.id.cmp(&a.id))
    });
    backups
}

fn parse_created_ms(id: &str) -> Option<u64> {
    let prefix = id.split('-').next()?;
    if prefix.len() < 10 {
        return None;
    }
    prefix.parse::<u64>().ok()
}

/// Restores a backup folder from `<project_dir>/backups/<backup_id>/` into `mapset_dir`
/// (D-149).
///
/// Replaces every backed-up `.osu` and gameplay sample file atomically, removes any
/// hitsounds-rs-owned files recorded in the manifest that are not part of the backup,
/// backs up the replaced/removed files first so the restore itself is reversible, and
/// updates `exports/manifest.json` in the same transaction.
pub fn restore_backup(
    project_dir: &Path,
    mapset_dir: &Path,
    backup_id: &str,
) -> Result<RestoreReport, ExportError> {
    if !is_plain_name(backup_id) {
        return Err(ExportError::Blocked("invalid backup folder name".into()));
    }
    if project_dir
        .canonicalize()?
        .starts_with(mapset_dir.canonicalize()?)
    {
        return Err(ExportError::Blocked(
            "the project folder must be outside the mapset".into(),
        ));
    }

    let backup_dir = project_dir.join("backups").join(backup_id);
    let meta = fs::symlink_metadata(&backup_dir).map_err(|_| {
        ExportError::Blocked(format!("backup folder {backup_id} could not be found"))
    })?;
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Err(ExportError::Blocked(format!(
            "{backup_id} is not a regular backup folder"
        )));
    }

    // Read every restorable file from the backup folder, rejecting symlinks (D-126).
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut seen_lower: BTreeSet<String> = BTreeSet::new();
    for entry in fs::read_dir(&backup_dir)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if file_type.is_symlink() {
            return Err(ExportError::Blocked(format!(
                "backup contains a symbolic link ({name})"
            )));
        }
        if !file_type.is_file() || !is_plain_name(&name) {
            continue;
        }
        if !(osu_file(&name) || parse_sample_name(&name).is_some()) {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        if !seen_lower.insert(lower) {
            continue;
        }
        files.insert(name, fs::read(entry.path())?);
    }
    if files.is_empty() {
        return Err(ExportError::Blocked(format!(
            "backup {backup_id} has no restorable .osu or sample files"
        )));
    }

    let manifest =
        Manifest::load_checked(project_dir).map_err(|e| ExportError::Blocked(e.to_string()))?;
    let mapset_files = snapshot(mapset_dir, |file| {
        osu_file(file) || parse_sample_name(file).is_some()
    })?;
    let actual: BTreeMap<String, String> = mapset_files
        .keys()
        .map(|file| (file.to_ascii_lowercase(), file.clone()))
        .collect();

    // Never delete any song audio file referenced by an existing or restored `.osu`.
    let mut protected_audio = BTreeSet::new();
    for file in mapset_files.keys().filter(|f| osu_file(f)) {
        if let Ok(text) = fs::read_to_string(mapset_dir.join(file)) {
            let doc = OsuDocument::parse(&text);
            if let Some(audio) = audio_filename(&doc)
                && let Some(name) = audio.to_str()
            {
                protected_audio.insert(name.to_ascii_lowercase());
            }
        }
    }
    for (name, bytes) in &files {
        if osu_file(name)
            && let Ok(text) = std::str::from_utf8(bytes)
        {
            let doc = OsuDocument::parse(text);
            if let Some(audio) = audio_filename(&doc)
                && let Some(audio_name) = audio.to_str()
            {
                protected_audio.insert(audio_name.to_ascii_lowercase());
            }
        }
    }

    let mut changes: Vec<Change<'_>> = Vec::new();
    let mut files_removed = 0usize;
    let mut diffs_restored = 0usize;
    let mut samples_restored = 0usize;
    let mut unchanged = 0usize;

    let manifest_applies = manifest.applies_to(mapset_dir);
    let mut remove_candidates: BTreeSet<String> = BTreeSet::new();
    if manifest_applies {
        for file in &manifest.files {
            if is_plain_name(file) && parse_sample_name(file).is_some() {
                remove_candidates.insert(file.to_ascii_lowercase());
            }
        }
        if let Some(diff) = &manifest.hitsound_diff
            && osu_file(diff)
        {
            remove_candidates.insert(diff.to_ascii_lowercase());
        }
    }
    for lower in &remove_candidates {
        if seen_lower.contains(lower) || protected_audio.contains(lower) {
            continue;
        }
        if let Some(existing) = actual.get(lower)
            && let Some(change) = Change::prepare_if_changed(mapset_dir.join(existing), None)?
        {
            changes.push(change);
            files_removed += 1;
        }
    }

    for (name, bytes) in &files {
        let target = actual
            .get(&name.to_ascii_lowercase())
            .map_or(name.as_str(), String::as_str);
        if let Some(change) =
            Change::prepare_if_changed(mapset_dir.join(target), Some(bytes.as_slice()))?
        {
            changes.push(change);
            if osu_file(name) {
                diffs_restored += 1;
            } else {
                samples_restored += 1;
            }
        } else {
            unchanged += 1;
        }
    }

    // Back up anything this restore is about to overwrite or remove so restoring is reversible.
    let mut safety_backup = None;
    if changes.iter().any(Change::replaces_file) {
        let root = project_dir.join("backups");
        fs::create_dir_all(&root)?;
        let backup = tempfile::Builder::new()
            .prefix(&format!("{}-", unix_ms()))
            .tempdir_in(root)?;
        for change in &changes {
            change.backup(backup.path())?;
        }
        safety_backup = Some(backup.keep());
    }

    // Update the manifest to reflect the restored mapset state.
    let manifest_bytes = if manifest_applies {
        let updated = Manifest {
            files: manifest
                .files
                .iter()
                .filter(|f| {
                    let lower = f.to_ascii_lowercase();
                    seen_lower.contains(&lower) || protected_audio.contains(&lower)
                })
                .cloned()
                .collect(),
            mapset_dir: manifest.mapset_dir.clone(),
            sliders: slider::History::default(),
            hitsound_diff: manifest
                .hitsound_diff
                .clone()
                .filter(|d| seen_lower.contains(&d.to_ascii_lowercase())),
        };
        if updated != manifest {
            Some(serde_json::to_vec_pretty(&updated).map_err(std::io::Error::other)?)
        } else {
            None
        }
    } else {
        None
    };
    if let Some(bytes) = &manifest_bytes {
        let path = Manifest::path(project_dir);
        fs::create_dir_all(path.parent().expect("manifest has a parent folder"))?;
        if let Some(change) = Change::prepare_if_changed(path, Some(bytes.as_slice()))? {
            changes.push(change);
        }
    }

    if !changes.is_empty() {
        commit(&mut changes, safety_backup.as_deref())?;
    }

    Ok(RestoreReport {
        backup_id: backup_id.to_owned(),
        mapset_dir: mapset_dir.to_path_buf(),
        safety_backup,
        diffs_restored,
        samples_restored,
        files_removed,
        unchanged,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::{execute, plan};
    use crate::library::SampleLibrary;
    use crate::wav::encode_pcm16;
    use hs_audio::AudioBuffer;
    use hs_core::{Channel, DiffProfile, Project, SampleSource};
    use osu_format::{Hitsound, SampleSet};

    const MAP: &str = "osu file format v14\n\n[General]\nAudioFilename: audio.mp3\nSampleSet: Soft\n\n[Difficulty]\nSliderMultiplier: 1\nSliderTickRate: 1\n\n[TimingPoints]\n0,500,4,2,0,70,1,0\n\n[HitObjects]\n256,192,1000,1,0,0:0:0:0:\n";

    fn tone() -> AudioBuffer {
        let frames = 2205;
        let samples = (0..frames)
            .flat_map(|i| {
                let s = (i as f32 * 0.1).sin() * 0.6;
                [s, s]
            })
            .collect();
        AudioBuffer {
            sample_rate: 44_100,
            channels: 2,
            samples,
        }
    }

    #[test]
    fn list_backups_sorts_newest_first_and_skips_empty_or_non_backup_entries() {
        let root = tempfile::tempdir().unwrap();
        let backups = root.path().join("backups");
        fs::create_dir_all(backups.join("1700000000000-older")).unwrap();
        fs::write(backups.join("1700000000000-older/Hard.osu"), MAP).unwrap();
        fs::create_dir_all(backups.join("1700000005000-newer")).unwrap();
        fs::write(backups.join("1700000005000-newer/Hard.osu"), MAP).unwrap();
        fs::write(
            backups.join("1700000005000-newer/soft-hitclap.wav"),
            encode_pcm16(&tone()),
        )
        .unwrap();
        fs::write(backups.join("1700000005000-newer/desktop.ini"), b"ignored").unwrap();
        fs::create_dir_all(backups.join("1700000009000-empty")).unwrap();
        fs::write(backups.join("stray.txt"), b"not a dir").unwrap();

        let listed = list_backups(root.path());
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0].id, "1700000005000-newer");
        assert_eq!(listed[0].created_ms, 1700000005000);
        assert_eq!(listed[0].diffs, vec!["Hard.osu"]);
        assert_eq!(listed[0].samples, vec!["soft-hitclap.wav"]);
        assert_eq!(listed[1].id, "1700000000000-older");
    }

    #[test]
    fn restore_backup_reverts_export_removes_generated_files_and_keeps_foreign_files() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("proj.hsproj");
        let mapset = temp.path().join("mapset");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&mapset).unwrap();
        fs::write(mapset.join("Hard.osu"), MAP).unwrap();
        fs::write(mapset.join("audio.mp3"), b"song bytes").unwrap();
        fs::write(mapset.join("custom-bg.png"), b"bg bytes").unwrap();
        fs::write(root.join("clap.wav"), encode_pcm16(&tone())).unwrap();

        let mut project = Project::new("test", &mapset);
        let mut clap = Channel::new(0, "Clap", SampleSet::Soft, Hitsound::Clap);
        clap.sample = SampleSource::File {
            path: "clap.wav".into(),
        };
        clap.events = vec![1000];
        project.add_channel(clap);
        project.diffs.push(DiffProfile::new("Hard.osu", "Hard"));

        let mut library = SampleLibrary::new(&root, None);
        let planned = plan(&project, &root, &mut library);
        assert!(planned.problems.is_empty(), "{:?}", planned.problems);
        let report = execute(&planned, &root).unwrap();
        let backup_id = report
            .backup_dir
            .as_ref()
            .unwrap()
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        assert_ne!(fs::read_to_string(mapset.join("Hard.osu")).unwrap(), MAP);
        assert!(mapset.join("soft-hitclap.wav").exists());

        // Restore the pre-export backup.
        let restored = restore_backup(&root, &mapset, &backup_id).unwrap();
        assert_eq!(restored.diffs_restored, 1);
        assert_eq!(restored.samples_restored, 0);
        assert_eq!(restored.files_removed, 1);
        assert!(restored.safety_backup.is_some());
        assert_eq!(fs::read_to_string(mapset.join("Hard.osu")).unwrap(), MAP);
        assert!(!mapset.join("soft-hitclap.wav").exists());
        assert_eq!(fs::read(mapset.join("audio.mp3")).unwrap(), b"song bytes");
        assert_eq!(fs::read(mapset.join("custom-bg.png")).unwrap(), b"bg bytes");

        // Manifest reflects the restored state so re-exporting works cleanly.
        let manifest = Manifest::load(&root);
        assert!(manifest.files.is_empty());

        // Restoring the same backup again is a no-op with no extra safety backup.
        let again = restore_backup(&root, &mapset, &backup_id).unwrap();
        assert!(!again.changed());
        assert_eq!(again.unchanged, 1);
        assert!(again.safety_backup.is_none());

        // Re-exporting after restore succeeds cleanly.
        let planned2 = plan(&project, &root, &mut library);
        assert!(planned2.problems.is_empty(), "{:?}", planned2.problems);
        execute(&planned2, &root).unwrap();
        assert!(mapset.join("soft-hitclap.wav").exists());
    }

    #[test]
    fn restore_backup_rejects_traversal_and_missing_folder() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("proj.hsproj");
        let mapset = temp.path().join("mapset");
        fs::create_dir_all(&root).unwrap();
        fs::create_dir_all(&mapset).unwrap();

        assert!(matches!(
            restore_backup(&root, &mapset, "../mapset"),
            Err(ExportError::Blocked(_))
        ));
        assert!(matches!(
            restore_backup(&root, &mapset, "CON"),
            Err(ExportError::Blocked(_))
        ));
        assert!(matches!(
            restore_backup(&root, &mapset, "missing-backup"),
            Err(ExportError::Blocked(_))
        ));
    }
}
