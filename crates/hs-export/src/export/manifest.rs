//! The record of what earlier exports wrote into the mapset. Only files it lists are ever
//! overwritten or cleaned up without asking.

use crate::export_notice::Notice;
use crate::same_file::same_file;
use crate::sample_names::parse_sample_name;
use crate::slider_sounds;
use hs_core::paths::{claim_owned, is_plain_name};
use osu_format::TimingPoint;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// One timing point's baseline `(time, uninherited, clamped_volume)` before hitsounds-rs
/// wrote greenlines onto the difficulty (D-220).
pub(crate) type BaselinePoint = (f64, bool, u32);

/// Record of greenline volume changes hitsounds-rs wrote to each difficulty on its last
/// Direct export, so re-exports and post-export previews recover the mapper's baseline
/// volumes while respecting edits made in osu! since then (D-220).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct VolumeHistory {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub diffs: BTreeMap<String, Vec<VolumeEdit>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum VolumeEdit {
    /// A greenline hitsounds-rs inserted (not present in the baseline timing points).
    Inserted { time: f64, after: u32 },
    /// An existing timing point whose volume hitsounds-rs changed.
    Modified {
        time: f64,
        uninherited: bool,
        before: u32,
        after: u32,
    },
    /// A baseline timing point removed by `remove_redundant_greenlines` (D-80) whose
    /// volume differed from the preceding baseline point.
    Removed { time: f64, before: u32 },
}

impl VolumeHistory {
    pub fn is_empty(&self) -> bool {
        self.diffs.is_empty()
    }

    pub fn has_diff(&self, file: &str) -> bool {
        self.diffs.contains_key(file)
    }

    /// Reconstructs the difficulty's baseline `(time, uninherited, volume)` entries from
    /// the `.osu` timing points currently on disk, undoing only our prior volume edits
    /// that still match what we wrote (leaving mapper edits made in osu! intact).
    /// Runs in O(N log N) using sorted time-window lookups.
    pub fn restore_baseline(&self, file: &str, raw_points: &[TimingPoint]) -> Vec<BaselinePoint> {
        let mut points: Vec<&TimingPoint> =
            raw_points.iter().filter(|p| p.time.is_finite()).collect();
        points.sort_by(|a, b| a.time.total_cmp(&b.time));

        let Some(edits) = self.diffs.get(file).filter(|e| !e.is_empty()) else {
            return points
                .into_iter()
                .map(|p| (p.time, p.uninherited, p.volume.clamp(5, 100)))
                .collect();
        };

        let mut inserted: Vec<(f64, u32)> = Vec::new();
        let mut modified: Vec<(f64, bool, u32, u32)> = Vec::new();
        let mut removed: Vec<(f64, u32)> = Vec::new();
        for edit in edits {
            match *edit {
                VolumeEdit::Inserted { time, after } if time.is_finite() => {
                    inserted.push((time, after.clamp(5, 100)));
                }
                VolumeEdit::Modified {
                    time,
                    uninherited,
                    before,
                    after,
                } if time.is_finite() => {
                    modified.push((time, uninherited, before.clamp(5, 100), after.clamp(5, 100)));
                }
                VolumeEdit::Removed { time, before } if time.is_finite() => {
                    removed.push((time, before.clamp(5, 100)));
                }
                _ => {}
            }
        }
        inserted.sort_by(|a, b| a.0.total_cmp(&b.0));
        modified.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut used_inserted = vec![false; inserted.len()];
        let mut used_modified = vec![false; modified.len()];

        let mut out: Vec<BaselinePoint> = Vec::with_capacity(points.len() + removed.len());
        let mut out_greenline_times: Vec<f64> = Vec::with_capacity(points.len());
        for point in &points {
            let vol = point.volume.clamp(5, 100);
            if let Some(i) = find_in_window(
                &modified,
                &used_modified,
                point.time,
                |e| e.0,
                |e| e.1 == point.uninherited && e.3 == vol,
            ) {
                used_modified[i] = true;
                out.push((point.time, point.uninherited, modified[i].2));
                if !point.uninherited {
                    out_greenline_times.push(point.time);
                }
            } else if !point.uninherited
                && let Some(i) = find_in_window(
                    &inserted,
                    &used_inserted,
                    point.time,
                    |e| e.0,
                    |e| e.1 == vol,
                )
            {
                used_inserted[i] = true;
            } else {
                out.push((point.time, point.uninherited, vol));
                if !point.uninherited {
                    out_greenline_times.push(point.time);
                }
            }
        }
        // Only suppress a restored Removed greenline if a surviving greenline (not a
        // redline, and not a stripped Inserted greenline) already exists at that time.
        for (time, before) in removed {
            let lo = out_greenline_times.partition_point(|&t| t < time - TIME_EPS);
            let has_greenline = out_greenline_times[lo..]
                .iter()
                .take_while(|&&t| t <= time + TIME_EPS)
                .any(|&t| (t - time).abs() < TIME_EPS);
            if !has_greenline {
                out.push((time, false, before));
            }
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out
    }

    /// Computes the `(time, volume)` list for [`hs_core::DiffTimeline::point_volumes`],
    /// falling back to `sliders.restore` for manifests saved before `VolumeHistory`
    /// existed so legacy custom-tick greenlines never leak into `point_volumes` (D-220).
    pub fn restored_point_volumes(
        &self,
        file: &str,
        raw_points: &[TimingPoint],
        sliders: &slider_sounds::History,
    ) -> Vec<(f64, u32)> {
        if self.has_diff(file) || sliders.tick_indices.is_empty() {
            self.restore_baseline(file, raw_points)
                .into_iter()
                .map(|(t, _, v)| (t, v))
                .collect()
        } else {
            let mut restored = raw_points.to_vec();
            sliders.restore(file, &mut [], &mut restored);
            let mut out: Vec<(f64, u32)> = restored
                .into_iter()
                .filter(|p| p.time.is_finite())
                .map(|p| (p.time, p.volume.clamp(5, 100)))
                .collect();
            out.sort_by(|a, b| a.0.total_cmp(&b.0));
            out
        }
    }

    /// Records the volume delta between `baseline` (original mapper volumes) and
    /// `after_points` (the final timing points written to disk by Direct export).
    /// Runs in O(N log N) using sorted time-window lookups.
    pub fn remember(
        &mut self,
        file: &str,
        baseline: &[BaselinePoint],
        after_points: &[TimingPoint],
    ) {
        let mut after: Vec<(f64, bool, u32)> = after_points
            .iter()
            .filter(|p| p.time.is_finite())
            .map(|p| (p.time, p.uninherited, p.volume.clamp(5, 100)))
            .collect();
        after.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut used_after = vec![false; after.len()];

        let mut edits = Vec::new();
        let mut prev_baseline_vol: Option<u32> = None;
        for &(time, uninherited, before_vol) in baseline {
            if let Some(i) =
                find_in_window(&after, &used_after, time, |e| e.0, |e| e.1 == uninherited)
            {
                used_after[i] = true;
                let (after_time, _, after_vol) = after[i];
                if after_vol != before_vol {
                    edits.push(VolumeEdit::Modified {
                        time: after_time,
                        uninherited,
                        before: before_vol,
                        after: after_vol,
                    });
                }
            } else if prev_baseline_vol != Some(before_vol) {
                edits.push(VolumeEdit::Removed {
                    time,
                    before: before_vol,
                });
            }
            prev_baseline_vol = Some(before_vol);
        }
        for (i, &(time, uninherited, after_vol)) in after.iter().enumerate() {
            if !used_after[i] && !uninherited {
                edits.push(VolumeEdit::Inserted {
                    time,
                    after: after_vol,
                });
            }
        }
        if edits.is_empty() {
            self.diffs.remove(file);
        } else {
            self.diffs.insert(file.to_owned(), edits);
        }
    }
}

const TIME_EPS: f64 = 0.01;

/// Finds the first unused entry in time-sorted `entries` within `±TIME_EPS` of `time`
/// matching `pred`.
fn find_in_window<T>(
    entries: &[T],
    used: &[bool],
    time: f64,
    time_of: impl Fn(&T) -> f64,
    pred: impl Fn(&T) -> bool,
) -> Option<usize> {
    let lo = entries.partition_point(|e| time_of(e) < time - TIME_EPS);
    for (offset, entry) in entries[lo..].iter().enumerate() {
        let t = time_of(entry);
        if t > time + TIME_EPS {
            break;
        }
        let i = lo + offset;
        if !used[i] && (t - time).abs() < TIME_EPS && pred(entry) {
            return Some(i);
        }
    }
    None
}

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
    /// Pre-export greenline volume deltas per difficulty (D-220).
    #[serde(default, skip_serializing_if = "VolumeHistory::is_empty")]
    pub(crate) volumes: VolumeHistory,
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
