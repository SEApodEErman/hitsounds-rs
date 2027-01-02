//! Step two: writes a finished plan into the mapset or a new folder, after a backup.

use super::{
    DiffExport, ExportError, ExportPlan, ExportReport, manifest::Manifest, planning::osu_file,
};
use crate::export_notice::Notice;
use crate::safe_write::write_atomic;
use crate::safe_write::{Change, commit, snapshot};
use crate::sample_names::parse_sample_name;
use hs_core::project::WriteMode;
use osu_format::OsuDocument;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(crate) fn unix_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default()
}

/// Writes a plan. The caller stores `plan.schema` in the project afterwards.
pub fn execute(plan: &ExportPlan, project_dir: &Path) -> Result<ExportReport, ExportError> {
    if !plan.problems.is_empty() {
        let problems: Vec<String> = plan.problems.iter().map(Notice::to_string).collect();
        return Err(ExportError::Blocked(problems.join("; ")));
    }
    if project_dir
        .canonicalize()?
        .starts_with(plan.mapset_dir.canonicalize()?)
    {
        return Err(ExportError::Blocked(
            "the project folder must be outside the mapset".into(),
        ));
    }
    check_inputs(plan)?;
    match plan.mode {
        WriteMode::Direct => execute_direct(plan, project_dir),
        WriteMode::HitsoundOnly => execute_hitsound_only(plan, project_dir),
    }
}

fn check_inputs(plan: &ExportPlan) -> Result<(), ExportError> {
    let mapset = &plan.mapset_dir;
    let now = snapshot(mapset, |file| {
        osu_file(file) || parse_sample_name(file).is_some()
    })?;
    if now != plan.inputs {
        let changed = now
            .keys()
            .chain(plan.inputs.keys())
            .find(|file| now.get(*file) != plan.inputs.get(*file));
        return Err(ExportError::Changed(
            changed.cloned().unwrap_or_else(|| "the mapset".into()),
        ));
    }
    for d in plan.diffs.iter().filter(|d| !d.base) {
        let now = std::fs::read(mapset.join(&d.file))?;
        if now != d.original.as_bytes() {
            return Err(ExportError::Changed(d.file.clone()));
        }
    }
    Ok(())
}

fn execute_direct(plan: &ExportPlan, project_dir: &Path) -> Result<ExportReport, ExportError> {
    let mapset = &plan.mapset_dir;
    let changed: Vec<&DiffExport> = plan.diffs.iter().filter(|d| d.changed).collect();
    let mut changes = Vec::new();
    // D-166: a sample is written onto the file the plan chose for it, the mapset's file
    // that is the same file on disk. Where the disk ignores case that is the one file of
    // the name in any spelling, so a file taken over or stale under that spelling is
    // replaced, not also deleted. On a case-sensitive disk it is the exact name, and a
    // variant is its own file, kept or removed on its own account.
    let targets: Vec<&str> = plan
        .samples
        .iter()
        .map(|sample| plan.target_of(&sample.name))
        .collect();
    let replacing: BTreeSet<&str> = targets.iter().copied().collect();
    let mut removed = 0;
    for file in plan.taken_over.iter().chain(&plan.stale) {
        if !replacing.contains(file.as_str()) {
            changes.push(Change::prepare(mapset.join(file), None)?);
            removed += 1;
        }
    }
    for (sample, name) in plan.samples.iter().zip(&targets) {
        changes.push(Change::prepare(mapset.join(name), Some(&sample.bytes))?);
    }
    for d in &changed {
        changes.push(Change::prepare(
            mapset.join(&d.file),
            Some(d.updated.as_bytes()),
        )?);
    }

    // All replacements are staged before the first write. Check again after staging
    // so changes while preparing backups never enter the write transaction.
    let mut backup_dir = None;
    if changes.iter().any(Change::replaces_file) {
        let root = project_dir.join("backups");
        std::fs::create_dir_all(&root)?;
        let backup = tempfile::Builder::new()
            .prefix(&format!("{}-", unix_ms()))
            .tempdir_in(root)?;
        for change in &changes {
            change.backup(backup.path())?;
        }
        backup_dir = Some(backup.keep());
    }
    let manifest = Manifest {
        // The names as written, so that a file of ours is found again by its own spelling
        // even where the mapset holds another that differs only in case (D-166).
        files: targets
            .iter()
            .map(|target| (*target).to_owned())
            .chain(plan.retained.iter().cloned())
            .collect(),
        mapset_dir: Some(mapset.clone()),
        sliders: plan.sliders.clone(),
        volumes: plan.volumes.clone(),
        hitsound_diff: plan.diffs.iter().find(|d| d.base).map(|d| d.file.clone()),
    };
    let manifest_bytes = serde_json::to_vec_pretty(&manifest).map_err(std::io::Error::other)?;
    let path = Manifest::path(project_dir);
    std::fs::create_dir_all(path.parent().expect("manifest has a parent folder"))?;
    changes.push(Change::prepare(path, Some(&manifest_bytes))?);
    check_inputs(plan)?;
    commit(&mut changes, backup_dir.as_deref())?;

    Ok(ExportReport {
        out_dir: mapset.clone(),
        backup_dir,
        diffs_written: changed.len(),
        samples_written: plan.samples.len(),
        files_removed: removed,
    })
}

fn execute_hitsound_only(
    plan: &ExportPlan,
    project_dir: &Path,
) -> Result<ExportReport, ExportError> {
    let root = project_dir.join("exports").join("hitsound-only");
    std::fs::create_dir_all(&root)?;
    let staged = tempfile::Builder::new()
        .prefix(".export-")
        .tempdir_in(&root)?;
    for s in &plan.samples {
        write_atomic(&staged.path().join(&s.name), &s.bytes)?;
    }
    // Every spelling of the audio file the difficulties use. Two spellings that differ
    // only in case may be two files on a case-sensitive disk, so they are told apart by
    // the file on disk below, not by their text (D-166).
    let mut audio: BTreeSet<PathBuf> = BTreeSet::new();
    for d in &plan.diffs {
        write_atomic(&staged.path().join(&d.out_file), d.updated.as_bytes())?;
        if let Some(relative) = audio_filename(&OsuDocument::parse(&d.updated)) {
            audio.insert(relative);
        }
    }
    let mapset = plan.mapset_dir.canonicalize()?;
    // The files copied, by identity on disk. A resolved path is not enough: Linux keeps
    // the spelling it was given on a mount that ignores case, so `audio.wav` and
    // `AUDIO.WAV` resolve to two paths for one file. The identities hold their handles
    // until the copy is done (see `FileId`).
    let mut copied_ids: Vec<crate::same_file::FileId> = Vec::new();
    let mut copied: BTreeSet<PathBuf> = BTreeSet::new();
    for name in audio {
        let Some(source) = name
            .to_str()
            .and_then(|name| crate::file_lookup::resolve_relative(&mapset, name))
            .and_then(|found| found.canonicalize().ok())
        else {
            continue;
        };
        if !source.starts_with(&mapset) || !source.is_file() || !copied.insert(source.clone()) {
            continue;
        }
        let id = crate::same_file::FileId::of(&source);
        if id.as_ref().is_some_and(|id| copied_ids.contains(id)) {
            continue;
        }
        copied_ids.extend(id);
        // The name as the difficulty writes it, with its `\` read as a separator.
        let target = staged.path().join(hs_core::paths::from_stored(&name));
        std::fs::create_dir_all(target.parent().expect("audio has a parent folder"))?;
        let mut output = match std::fs::File::create_new(&target) {
            Ok(output) => output,
            // The export folder ignores case and already holds this name in another
            // spelling: the same song (its identity unknown) is copied once, and two
            // different files that only one name can hold are an error, as before.
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                if std::fs::read(&target)? == std::fs::read(&source)? {
                    continue;
                }
                return Err(e.into());
            }
            Err(e) => return Err(e.into()),
        };
        std::io::copy(&mut std::fs::File::open(source)?, &mut output)?;
    }
    let name = staged
        .path()
        .file_name()
        .expect("staging folder has a name")
        .to_string_lossy()
        .into_owned();
    let dir = root.join(format!(
        "{}{}",
        unix_ms(),
        name.trim_start_matches(".export")
    ));
    let staged_path = staged.keep();
    if let Err(e) = std::fs::rename(&staged_path, &dir) {
        let _ = std::fs::remove_dir_all(&staged_path);
        return Err(e.into());
    }
    Ok(ExportReport {
        out_dir: dir,
        backup_dir: None,
        diffs_written: plan.diffs.len(),
        samples_written: plan.samples.len(),
        files_removed: 0,
    })
}

/// The audio file a difficulty names, if it is a plain relative path with `\` or `/`
/// between its names (D-166). Nothing here checks the disk.
pub(crate) fn audio_filename(doc: &OsuDocument) -> Option<PathBuf> {
    let path = Path::new(doc.value("General", "AudioFilename")?.trim_matches('"'));
    hs_core::paths::is_inside(path).then(|| path.to_path_buf())
}
