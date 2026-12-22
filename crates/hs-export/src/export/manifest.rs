//! The record of what earlier exports wrote into the mapset. Only files it lists are ever
//! overwritten or cleaned up without asking.

use crate::export_notice::Notice;
use crate::same_file::same_file;
use crate::sample_names::parse_sample_name;
use crate::slider_sounds;
use hs_core::paths::{claim_owned, is_plain_name};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The sample files hitsounds-rs wrote into the mapset last time. Only these are ever
/// overwritten or cleaned up without asking (findings 7, "no unused files").
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    #[serde(default)]
    pub files: Vec<String>,
    /// Ownership belongs to this mapset, even if the project is later pointed elsewhere.
    #[serde(default)]
    pub mapset_dir: Option<PathBuf>,
    #[serde(default)]
    pub(crate) sliders: slider_sounds::History,
    /// The base hitsound difficulty written into the mapset last time (D-95).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hitsound_diff: Option<String>,
}

impl Manifest {
    pub fn path(project_dir: &Path) -> PathBuf {
        project_dir.join("exports").join("manifest.json")
    }

    pub fn load(project_dir: &Path) -> Self {
        Self::load_checked(project_dir).unwrap_or_default()
    }

    /// Loads the manifest, returning `Err` if a manifest file exists on disk but could
    /// not be read or parsed (as opposed to no manifest existing yet).
    pub(crate) fn load_checked(project_dir: &Path) -> Result<Self, Notice> {
        let path = Self::path(project_dir);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => {
                return Err(Notice::ManifestReadFailed {
                    path: path.display().to_string(),
                    detail: e.to_string(),
                });
            }
        };
        serde_json::from_str(&text).map_err(|e| Notice::ManifestInvalid {
            path: path.display().to_string(),
            detail: e.to_string(),
        })
    }

    /// The files in `names` (the mapset's file names) that this manifest wrote, as they
    /// are spelled in the mapset, by [`hs_core::paths::claim_owned`] (D-166). A file is
    /// ours under exactly the name recorded, or under a spelling the disk says is the same
    /// file. On a case-sensitive disk one that differs only in case is the user's, and is
    /// reported or asked about rather than deleted or overwritten. Where the disk ignores
    /// case (Windows, default macOS, NTFS on Linux) the spellings are one file, so a
    /// manifest written before names were recorded as written (lower-cased) still finds
    /// its files.
    pub(crate) fn owned<'a>(
        &self,
        mapset: &Path,
        names: impl IntoIterator<Item = &'a str>,
    ) -> BTreeSet<String> {
        if !self.applies_to(mapset) {
            return BTreeSet::new();
        }
        let entries = self
            .files
            .iter()
            .map(String::as_str)
            .filter(|f| is_plain_name(f) && parse_sample_name(f).is_some());
        claim_owned(entries, names, |a, b| same_file(mapset, a, b))
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    pub(crate) fn applies_to(&self, mapset: &Path) -> bool {
        self.mapset_dir
            .as_deref()
            .is_some_and(|p| same_mapset_path(p, mapset))
    }

    /// The base hitsound difficulty hitsounds-rs wrote into `mapset`, if any (D-95).
    pub(super) fn hitsound_diff(&self, mapset: &Path) -> Option<&str> {
        self.hitsound_diff
            .as_deref()
            .filter(|_| self.applies_to(mapset))
    }
}

/// Whether two mapset folders are one, as this computer keys paths (D-165): on Windows
/// ignoring case, slash style and the verbatim prefix; elsewhere by the text, where `\`
/// is a character of a name, not a separator.
pub(super) fn same_mapset_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        let resolved = p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        let key = hs_core::paths::host_key(&resolved);
        let separator = if cfg!(windows) { '\\' } else { '/' };
        // A root (`/`) stays itself rather than becoming "".
        match key.trim_end_matches(separator) {
            "" => key,
            trimmed => trimmed.to_owned(),
        }
    };
    norm(a) == norm(b)
}
