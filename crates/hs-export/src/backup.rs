//! List and restore direct-export backups from `<project_dir>/backups/` (D-19, D-149).

use crate::export::{ExportError, Manifest, audio_filename, osu_file, unix_ms};
use crate::safe_write::{Change, commit, snapshot};
use crate::same_file::same_file;
use crate::sample_names::parse_sample_name;
use crate::slider_sounds;
use hs_core::paths::{claim_owned, is_plain_name, name_key, same_file_name};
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

    let files = read_backup(&backup_dir, backup_id)?;

    let manifest =
        Manifest::load_checked(project_dir).map_err(|e| ExportError::Blocked(e.to_string()))?;
    let mapset_files = snapshot(mapset_dir, |file| {
        osu_file(file) || parse_sample_name(file).is_some()
    })?;

    // Whether two names in the mapset are one file on its disk (D-166).
    let same = |a: &str, b: &str| same_file(mapset_dir, a, b);
    // Where each backed-up file goes in the mapset (D-166), and which mapset files that
    // takes. See `restore_targets`.
    let targets = restore_targets(
        files.keys().map(String::as_str),
        mapset_files.keys().map(String::as_str),
        same,
    );
    let claimed: BTreeSet<&str> = targets.values().copied().collect();

    let protected_audio = song_files(mapset_dir, mapset_files.keys(), &files);

    let mut changes: Vec<Change<'_>> = Vec::new();
    let mut files_removed = 0usize;
    let mut diffs_restored = 0usize;
    let mut samples_restored = 0usize;
    let mut unchanged = 0usize;

    let manifest_applies = manifest.applies_to(mapset_dir);
    // What the export wrote, by the ownership rule: the file of exactly the recorded name,
    // or one the disk says is the same file. On a case-sensitive disk a file that differs
    // only in case is the user's and stays (D-166).
    let mut removing: BTreeSet<String> =
        manifest.owned(mapset_dir, mapset_files.keys().map(String::as_str));
    if manifest_applies
        && let Some(diff) = &manifest.hitsound_diff
        && osu_file(diff)
    {
        removing.extend(
            claim_owned(
                [diff.as_str()],
                mapset_files.keys().map(String::as_str),
                same,
            )
            .into_iter()
            .map(str::to_owned),
        );
    }
    for existing in &removing {
        if claimed.contains(existing.as_str()) || protected_audio.contains(&name_key(existing)) {
            continue;
        }
        if let Some(change) = Change::prepare_if_changed(mapset_dir.join(existing), None)? {
            changes.push(change);
            files_removed += 1;
        }
    }

    for (name, bytes) in &files {
        let target = targets.get(name.as_str()).copied().unwrap_or(name);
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

    let manifest_bytes = if manifest_applies {
        let written: Vec<&str> = targets.values().copied().collect();
        restored_manifest(&manifest, &written, &protected_audio, same)?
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

/// Reads every file the backup can restore. A symbolic link in it is refused (D-126).
/// Names that differ only in case are separate files here: the folder was written from a
/// mapset, and a case-sensitive disk can hold both (D-166).
fn read_backup(
    backup_dir: &Path,
    backup_id: &str,
) -> Result<BTreeMap<String, Vec<u8>>, ExportError> {
    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for entry in fs::read_dir(backup_dir)? {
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
        files.insert(name.clone(), fs::read(entry.path())?);
    }
    if files.is_empty() {
        return Err(ExportError::Blocked(format!(
            "backup {backup_id} has no restorable .osu or sample files"
        )));
    }
    Ok(files)
}

/// The song files that the mapset's difficulties, or the backed-up ones, name. They are
/// never deleted.
fn song_files<'a>(
    mapset_dir: &Path,
    mapset_files: impl Iterator<Item = &'a String>,
    files: &BTreeMap<String, Vec<u8>>,
) -> BTreeSet<String> {
    let mut protected_audio = BTreeSet::new();
    for file in mapset_files.filter(|f| osu_file(f)) {
        if let Ok(text) = fs::read_to_string(mapset_dir.join(file)) {
            let doc = OsuDocument::parse(&text);
            if let Some(audio) = audio_filename(&doc)
                && let Some(name) = audio.to_str()
            {
                protected_audio.insert(name_key(name));
            }
        }
    }
    for (name, bytes) in files {
        if osu_file(name)
            && let Ok(text) = std::str::from_utf8(bytes)
        {
            let doc = OsuDocument::parse(text);
            if let Some(audio) = audio_filename(&doc)
                && let Some(audio_name) = audio.to_str()
            {
                protected_audio.insert(name_key(audio_name));
            }
        }
    }
    protected_audio
}

/// The manifest after the restore, as the bytes to write, or `None` if it stays the same.
/// An entry stays only while the file it recorded is one a backed-up file is `written` to,
/// so it is back (or never left), or is song audio that is protected. It is recorded as
/// the mapset spells the file. The ownership rule decides, not a folded name, so on a
/// case-sensitive disk a restored `SOFT-HITCLAP.WAV` does not keep `soft-hitclap.wav` on
/// the list (D-166).
fn restored_manifest(
    manifest: &Manifest,
    written: &[&str],
    protected_audio: &BTreeSet<String>,
    same: impl Fn(&str, &str) -> bool + Copy,
) -> Result<Option<Vec<u8>>, ExportError> {
    let restored_file = |recorded: &str| -> Option<String> {
        same_file_name(written.iter().copied(), recorded, same).map(str::to_owned)
    };
    let updated = Manifest {
        files: manifest
            .files
            .iter()
            .filter_map(|f| {
                restored_file(f)
                    .or_else(|| protected_audio.contains(&name_key(f)).then(|| f.clone()))
            })
            .collect(),
        mapset_dir: manifest.mapset_dir.clone(),
        sliders: slider_sounds::History::default(),
        volumes: Default::default(),
        hitsound_diff: manifest.hitsound_diff.as_deref().and_then(restored_file),
    };
    if updated == *manifest {
        return Ok(None);
    }
    Ok(Some(
        serde_json::to_vec_pretty(&updated).map_err(std::io::Error::other)?,
    ))
}

/// Where each backed-up file is written in the mapset (D-166), by name: the mapset's
/// file that is the same file on disk, as `same` answers, so one file never gets both a
/// write and a delete. On a case-sensitive disk that is the file of exactly that name: a
/// mapset file that only differs in case is another file, possibly the user's, and a
/// restore does not write onto it. Where the disk ignores case the spellings are one
/// file, so a backed-up file goes onto the mapset's file of its name in any case; the
/// exact name takes it first, each mapset file takes at most one backed-up file, and a
/// file with no match is written under its own name.
fn restore_targets<'a>(
    backup: impl IntoIterator<Item = &'a str>,
    mapset: impl IntoIterator<Item = &'a str>,
    same: impl Fn(&str, &str) -> bool,
) -> BTreeMap<&'a str, &'a str> {
    let backup: Vec<&str> = backup.into_iter().collect();
    let mapset: Vec<&str> = mapset.into_iter().collect();
    let mut claimed: BTreeSet<&str> = BTreeSet::new();
    let mut targets: BTreeMap<&str, &str> = BTreeMap::new();
    for name in backup.iter().copied().filter(|n| mapset.contains(n)) {
        claimed.insert(name);
        targets.insert(name, name);
    }
    let unplaced: Vec<&str> = backup
        .iter()
        .copied()
        .filter(|n| !targets.contains_key(n))
        .collect();
    for name in unplaced {
        let free = mapset.iter().copied().filter(|f| !claimed.contains(f));
        let target = same_file_name(free, name, &same).unwrap_or(name);
        claimed.insert(target);
        targets.insert(name, target);
    }
    targets
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::{execute, plan};
    use crate::sample_library::SampleLibrary;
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

    use crate::same_file::ignores_case;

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

    fn write_manifest(root: &Path, mapset: &Path, files: &[&str]) {
        let manifest = Manifest {
            files: files.iter().map(|f| (*f).to_owned()).collect(),
            mapset_dir: Some(mapset.to_path_buf()),
            ..Manifest::default()
        };
        let path = Manifest::path(root);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, serde_json::to_vec(&manifest).unwrap()).unwrap();
    }

    #[test]
    fn restore_keeps_both_of_two_backup_files_that_differ_only_in_case() {
        // D-166: a case-sensitive disk can hold both, and neither may be dropped. Each
        // is written under its own name, and the mapset's `Soft-hitclap.wav`, which is
        // neither, is left alone. Where the disk ignores case the backup holds only one,
        // and it goes onto the mapset's file of that name.
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("proj.hsproj");
        let mapset = temp.path().join("mapset");
        let backup = root.join("backups").join("1700000000000-case");
        fs::create_dir_all(&backup).unwrap();
        fs::create_dir_all(&mapset).unwrap();
        fs::write(backup.join("Hard.osu"), MAP).unwrap();
        fs::write(backup.join("SOFT-HITCLAP.wav"), b"upper").unwrap();
        fs::write(backup.join("soft-hitclap.wav"), b"lower").unwrap();
        fs::write(mapset.join("Soft-hitclap.wav"), b"old").unwrap();

        let report = restore_backup(&root, &mapset, "1700000000000-case").unwrap();
        let samples = samples_in(&mapset);
        if ignores_case(&mapset) {
            // One file in the backup (the first spelling, with the last bytes written).
            assert_eq!(report.samples_restored, 1, "{report:?}");
            assert_eq!(
                samples,
                BTreeMap::from([("Soft-hitclap.wav".to_owned(), b"lower".to_vec())])
            );
        } else {
            assert_eq!(report.samples_restored, 2, "{report:?}");
            assert_eq!(samples["SOFT-HITCLAP.wav"], b"upper");
            assert_eq!(samples["soft-hitclap.wav"], b"lower");
            assert_eq!(samples["Soft-hitclap.wav"], b"old");
        }
    }

    #[test]
    fn restore_onto_ours_in_another_case_keeps_the_file_on_either_disk() {
        // Round 3, finding 1 (D-166): the backup holds `SOFT-HITCLAP.WAV`; the mapset and
        // the manifest hold `soft-hitclap.wav`. Where the disk ignores case they are one
        // file, which must get one write and no delete: with the same bytes the restored
        // file was deleted, and with other bytes the restore failed. On a case-sensitive
        // disk they are two files: ours goes and the backed-up one comes back beside it.
        for (bytes_now, label) in [(&b"same"[..], "same bytes"), (b"ours", "other bytes")] {
            let temp = tempfile::tempdir().unwrap();
            let root = temp.path().join("proj.hsproj");
            let mapset = temp.path().join("mapset");
            let backup = root.join("backups").join("1700000000000-one");
            fs::create_dir_all(&backup).unwrap();
            fs::create_dir_all(&mapset).unwrap();
            fs::write(backup.join("Hard.osu"), MAP).unwrap();
            fs::write(mapset.join("Hard.osu"), MAP).unwrap();
            fs::write(backup.join("SOFT-HITCLAP.WAV"), b"same").unwrap();
            fs::write(mapset.join("soft-hitclap.wav"), bytes_now).unwrap();
            write_manifest(&root, &mapset, &["soft-hitclap.wav"]);

            let report = restore_backup(&root, &mapset, "1700000000000-one")
                .unwrap_or_else(|e| panic!("{label}: {e}"));
            let samples = samples_in(&mapset);
            let manifest = Manifest::load(&root);
            if ignores_case(&mapset) {
                assert_eq!(report.files_removed, 0, "{label}: {report:?}");
                // The file keeps the mapset's spelling, and the manifest records it.
                assert_eq!(
                    samples,
                    BTreeMap::from([("soft-hitclap.wav".to_owned(), b"same".to_vec())]),
                    "{label}"
                );
                assert_eq!(manifest.files, ["soft-hitclap.wav"], "{label}");
            } else {
                assert_eq!(report.files_removed, 1, "{label}: {report:?}");
                assert_eq!(
                    samples,
                    BTreeMap::from([("SOFT-HITCLAP.WAV".to_owned(), b"same".to_vec())]),
                    "{label}"
                );
                // The backed-up file was never recorded as ours.
                assert!(manifest.files.is_empty(), "{label}: {manifest:?}");
            }
        }
    }

    #[test]
    fn restore_writes_onto_the_file_of_that_name_and_only_a_case_blind_disk_ignores_case() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("proj.hsproj");
        let mapset = temp.path().join("mapset");
        let backup = root.join("backups").join("1700000000000-one");
        fs::create_dir_all(&backup).unwrap();
        fs::create_dir_all(&mapset).unwrap();
        fs::write(backup.join("Hard.osu"), MAP).unwrap();
        fs::write(backup.join("soft-hitclap.wav"), b"restored").unwrap();
        fs::write(mapset.join("Soft-HitClap.wav"), b"old").unwrap();

        let report = restore_backup(&root, &mapset, "1700000000000-one").unwrap();
        assert_eq!(report.samples_restored, 1, "{report:?}");
        let names = fs::read_dir(&mapset).unwrap().count();
        if ignores_case(&mapset) {
            // The disk makes them one file.
            assert_eq!(
                fs::read(mapset.join("Soft-HitClap.wav")).unwrap(),
                b"restored"
            );
            assert_eq!(names, 2);
        } else {
            // Another file, possibly the user's: it is not written onto (D-166).
            assert_eq!(fs::read(mapset.join("Soft-HitClap.wav")).unwrap(), b"old");
            assert_eq!(
                fs::read(mapset.join("soft-hitclap.wav")).unwrap(),
                b"restored"
            );
            assert_eq!(names, 3);
        }
    }

    #[test]
    fn restore_targets_follow_what_the_disk_says_is_one_file() {
        // Pure: both kinds of disk run on every OS.
        let backup = ["soft-hitclap.wav", "SOFT-HITCLAP.WAV", "new.wav"];
        let mapset = ["Soft-HitClap.wav", "soft-hitclap.wav"];
        // On a case-sensitive disk every file goes to its own name.
        let own: BTreeMap<&str, &str> = backup.iter().map(|n| (*n, *n)).collect();
        assert_eq!(restore_targets(backup, mapset, |_, _| false), own);
        // Where the disk ignores case the exact name takes its file first, the other the
        // first free file of another spelling, and a name with no match its own.
        let one = restore_targets(backup, mapset, |_, _| true);
        assert_eq!(one["soft-hitclap.wav"], "soft-hitclap.wav");
        assert_eq!(one["SOFT-HITCLAP.WAV"], "Soft-HitClap.wav");
        assert_eq!(one["new.wav"], "new.wav");
        let claimed: BTreeSet<&str> = one.values().copied().collect();
        assert_eq!(claimed.len(), 3, "no two files write to one path");
        // Round 3, finding 1: the variant in the mapset is the target, not a second file.
        let one = restore_targets(["SOFT-HITCLAP.WAV"], ["soft-hitclap.wav"], |_, _| true);
        assert_eq!(one["SOFT-HITCLAP.WAV"], "soft-hitclap.wav");
    }

    #[test]
    fn restore_prunes_the_manifest_by_the_files_that_are_back() {
        // D-166: ours is `soft-hitclap.wav` and the user has `SOFT-HITCLAP.WAV`. The
        // backup has the user's. Restoring removes ours, so the manifest must not keep
        // `soft-hitclap.wav`, or the next export would take the user's file for ours.
        // Where the disk ignores case the mapset can hold only one of them, so the second
        // write lands on ours: then it is one file, restored and still recorded.
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("proj.hsproj");
        let mapset = temp.path().join("mapset");
        let backup = root.join("backups").join("1700000000000-prune");
        fs::create_dir_all(&backup).unwrap();
        fs::create_dir_all(&mapset).unwrap();
        fs::write(backup.join("Hard.osu"), MAP).unwrap();
        fs::write(backup.join("SOFT-HITCLAP.WAV"), b"theirs from backup").unwrap();
        fs::write(mapset.join("soft-hitclap.wav"), b"ours").unwrap();
        fs::write(mapset.join("SOFT-HITCLAP.WAV"), b"theirs now").unwrap();
        write_manifest(&root, &mapset, &["soft-hitclap.wav"]);

        restore_backup(&root, &mapset, "1700000000000-prune").unwrap();
        let samples = samples_in(&mapset);
        if ignores_case(&mapset) {
            assert_eq!(
                samples,
                BTreeMap::from([(
                    "soft-hitclap.wav".to_owned(),
                    b"theirs from backup".to_vec()
                )])
            );
            assert_eq!(Manifest::load(&root).files, ["soft-hitclap.wav"]);
        } else {
            assert!(!samples.contains_key("soft-hitclap.wav"), "ours is removed");
            assert_eq!(samples["SOFT-HITCLAP.WAV"], b"theirs from backup");
            assert!(Manifest::load(&root).files.is_empty());
        }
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
