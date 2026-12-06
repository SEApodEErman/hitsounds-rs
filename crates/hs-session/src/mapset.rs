//! Read-only mapset discovery and parsed views for the editor.

use crate::Notice;
use hs_core::{DiffProfile, DiffTimeline, Ms, Project};
use osu_format::{HitObject, OsuDocument, SampleSet, TimingPoint};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct Difficulty {
    pub label: String,
    pub title: Option<String>,
    pub audio: Option<PathBuf>,
    pub timeline: DiffTimeline,
    pub objects: Vec<HitObject>,
    pub points: Vec<TimingPoint>,
    pub general_set: SampleSet,
    /// `[Editor] Bookmarks`, sorted and unique (D-159). Shared, so a snapshot of the
    /// session clones a pointer instead of the list.
    pub bookmarks: Arc<Vec<Ms>>,
    /// Kiai time ranges `(start, end)`, sorted (D-159). A range still open after the
    /// last timing point ends at `i32::MAX`; the UI clamps it to the song length.
    pub kiai_ranges: Arc<Vec<(Ms, Ms)>>,
}

/// Kiai ranges from the timing points: on/off transitions of the kiai flag, in time
/// order (points at the same time keep file order). An open range ends at `i32::MAX`.
fn kiai_ranges(points: &[TimingPoint]) -> Vec<(Ms, Ms)> {
    let mut sorted: Vec<&TimingPoint> = points.iter().collect();
    sorted.sort_by(|a, b| a.time.total_cmp(&b.time));
    let mut ranges = Vec::new();
    let mut start: Option<Ms> = None;
    for point in sorted {
        let time = point.time.round() as Ms;
        match (point.kiai(), start) {
            (true, None) => start = Some(time),
            (false, Some(from)) => {
                if time > from {
                    ranges.push((from, time));
                }
                start = None;
            }
            _ => {}
        }
    }
    if let Some(from) = start {
        ranges.push((from, Ms::MAX));
    }
    ranges
}

impl Difficulty {
    fn read(path: &Path) -> Result<Option<Self>, String> {
        let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let doc = OsuDocument::parse(&text);
        if doc.format_version().is_none() {
            return Err("Missing osu! file format header.".into());
        }
        if !matches!(doc.value("General", "Mode"), None | Some("0") | Some("2")) {
            return Ok(None);
        }
        let points = doc.timing_points().map_err(|e| e.to_string())?;
        let objects = doc.hit_objects().map_err(|e| e.to_string())?;
        let timeline =
            DiffTimeline::from_parts(&doc, &points, &objects).map_err(|e| e.to_string())?;
        Ok(Some(Self {
            label: doc
                .value("Metadata", "Version")
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| {
                    path.file_stem()
                        .and_then(|n| n.to_str())
                        .unwrap_or("Difficulty")
                })
                .to_owned(),
            title: doc
                .value("Metadata", "Title")
                .filter(|v| !v.is_empty())
                .map(|title| {
                    doc.value("Metadata", "Artist")
                        .filter(|v| !v.is_empty())
                        .map_or_else(|| title.to_owned(), |artist| format!("{artist} - {title}"))
                }),
            // D-166: osu! finds the audio ignoring case, and a subfolder may be written
            // with `\` or `/`. The file must still be inside the mapset folder.
            audio: doc.value("General", "AudioFilename").and_then(|name| {
                let dir = path.parent()?.canonicalize().ok()?;
                let found = hs_export::lookup::resolve_relative(&dir, name.trim_matches('"'))?;
                let audio = found.canonicalize().ok()?;
                (audio.is_file() && audio.starts_with(&dir)).then_some(audio)
            }),
            timeline,
            objects,
            bookmarks: {
                let mut marks: Vec<Ms> = doc.bookmarks();
                marks.sort_unstable();
                marks.dedup();
                Arc::new(marks)
            },
            kiai_ranges: Arc::new(kiai_ranges(&points)),
            points,
            general_set: hs_core::import::general_sample_set(&doc),
        }))
    }
}

pub struct Mapset {
    pub diffs: BTreeMap<String, Difficulty>,
    pub warnings: Vec<Notice>,
}

/// Whether a folder listing's entry is a file, or a symlink to one. `DirEntry::file_type`
/// does not follow a link, and Wine setups link mapsets and Songs folders around (D-165).
/// Reading follows links; writing never does (D-126).
pub(crate) fn is_file_entry(entry: &std::fs::DirEntry) -> bool {
    match entry.file_type() {
        Ok(kind) if kind.is_file() => true,
        Ok(kind) if kind.is_symlink() => entry.path().is_file(),
        _ => false,
    }
}

/// Like [`is_file_entry`], for a folder.
pub(crate) fn is_dir_entry(entry: &std::fs::DirEntry) -> bool {
    match entry.file_type() {
        Ok(kind) if kind.is_dir() => true,
        Ok(kind) if kind.is_symlink() => entry.path().is_dir(),
        _ => false,
    }
}

pub fn is_osu(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("osu"))
}

pub fn is_filename(name: &str) -> bool {
    hs_core::paths::is_plain_name(name)
}

impl Mapset {
    pub fn read(dir: &Path) -> Result<Self, String> {
        let entries = std::fs::read_dir(dir)
            .map_err(|e| format!("Cannot open the mapset folder {}: {e}", dir.display()))?;
        let mut out = Self {
            diffs: BTreeMap::new(),
            warnings: Vec::new(),
        };
        for entry in entries {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            if !is_osu(&path) || !is_file_entry(&entry) {
                continue;
            }
            let Ok(file) = entry.file_name().into_string() else {
                continue;
            };
            // D-95: a base hitsound difficulty is export output, not one to hitsound.
            if hs_export::export::is_base_file(&file) {
                continue;
            }
            match Difficulty::read(&path) {
                Ok(Some(diff)) => {
                    out.diffs.insert(file, diff);
                }
                Ok(None) => out.warnings.push(Notice::SkippedMode { file }),
                Err(e) => out.warnings.push(Notice::DiffUnreadable {
                    file,
                    detail: e.to_string(),
                }),
            }
        }
        if let Some(reference) = out.reference() {
            let mut warnings = Vec::new();
            for diff in out.diffs.values().skip(1) {
                if diff.timeline.redlines != reference.timeline.redlines {
                    warnings.push(Notice::DifferentTiming {
                        diff: diff.label.clone(),
                        reference: reference.label.clone(),
                    });
                }
                if diff.audio != reference.audio {
                    warnings.push(Notice::DifferentAudio {
                        diff: diff.label.clone(),
                        reference: reference.label.clone(),
                    });
                }
            }
            out.warnings.extend(warnings);
        }
        // In the order of their English text, as before they had structure.
        out.warnings.sort_by_cached_key(Notice::to_string);
        Ok(out)
    }

    pub fn reference(&self) -> Option<&Difficulty> {
        self.diffs.values().next()
    }

    /// Add discoveries without throwing away the settings of temporarily missing files.
    pub fn update_profiles(&self, project: &mut Project) {
        for (file, diff) in &self.diffs {
            if let Some(profile) = project.diff_mut(file) {
                profile.label.clone_from(&diff.label);
            } else {
                project.diffs.push(DiffProfile::new(file, &diff.label));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(time: f64, uninherited: bool, kiai: bool) -> TimingPoint {
        TimingPoint {
            time,
            beat_length: if uninherited { 500.0 } else { -100.0 },
            meter: 4,
            sample_set: SampleSet::Soft,
            sample_index: 0,
            volume: 70,
            uninherited,
            effects: u8::from(kiai),
        }
    }

    #[test]
    fn kiai_ranges_follow_the_flag_transitions() {
        let points = [
            point(0.0, true, false),
            point(1000.0, false, true),
            point(2000.0, false, false),
            point(3000.0, false, true),
            point(3500.0, false, true),
            point(4000.0, false, false),
        ];
        assert_eq!(kiai_ranges(&points), vec![(1000, 2000), (3000, 4000)]);
    }

    #[test]
    fn kiai_ranges_sort_by_time_and_close_open_ranges_at_max() {
        let points = [
            point(5000.0, false, true),
            point(0.0, true, false),
            point(2000.5, false, true),
        ];
        assert_eq!(kiai_ranges(&points), vec![(2001, Ms::MAX)]);
        assert!(kiai_ranges(&[point(0.0, true, false)]).is_empty());
        assert!(kiai_ranges(&[]).is_empty());
    }

    /// The audio file a difficulty finds for `AudioFilename: <name>` in a folder with
    /// `files`, as a path relative to the (resolved) folder.
    fn audio_of(files: &[&str], name: &str) -> Option<(PathBuf, String)> {
        let dir = tempfile::tempdir().unwrap();
        for file in files {
            let path = dir.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, file).unwrap();
        }
        let text = format!(
            "osu file format v14\n\n[General]\nAudioFilename: {name}\n\n[Metadata]\nVersion: Easy\n\n[TimingPoints]\n0,500,4,2,0,70,1,0\n\n[HitObjects]\n256,192,0,1,0,0:0:0:0:\n"
        );
        let path = dir.path().join("a.osu");
        std::fs::write(&path, text).unwrap();
        let audio = Difficulty::read(&path).unwrap().unwrap().audio?;
        let content = std::fs::read_to_string(&audio).unwrap();
        let root = dir.path().canonicalize().unwrap();
        assert!(audio.starts_with(&root), "{audio:?} is outside {root:?}");
        Some((audio.strip_prefix(&root).unwrap().to_path_buf(), content))
    }

    #[test]
    fn audio_is_found_ignoring_case_and_in_subfolders_written_with_either_separator() {
        // D-166: osu! finds the file as Windows does, on every OS.
        let content = |found: Option<(PathBuf, String)>| found.map(|(_, content)| content);
        assert_eq!(
            content(audio_of(&["audio.mp3"], "Audio.MP3")).as_deref(),
            Some("audio.mp3")
        );
        assert_eq!(
            content(audio_of(&["Sound/Song.ogg"], r"sound\SONG.OGG")).as_deref(),
            Some("Sound/Song.ogg")
        );
        assert_eq!(
            content(audio_of(&["Sound/Song.ogg"], "sound/song.ogg")).as_deref(),
            Some("Sound/Song.ogg")
        );
        // A decomposed name (macOS) is the same file as its composed spelling.
        assert!(audio_of(&["\u{304B}\u{3099}.mp3"], "\u{304C}.mp3").is_some());
        // Nothing outside the mapset folder, and nothing that isn't a file.
        for name in [
            r"..\audio.mp3",
            "../audio.mp3",
            "/audio.mp3",
            r"C:\audio.mp3",
            "Sound",
            "gone.mp3",
        ] {
            assert_eq!(audio_of(&["audio.mp3", "Sound/x"], name), None, "{name}");
        }
    }

    #[test]
    fn an_exact_audio_name_wins_over_one_that_differs_in_case() {
        let probe = tempfile::tempdir().unwrap();
        std::fs::write(probe.path().join("A"), "").unwrap();
        if probe.path().join("a").exists() {
            return; // This disk ignores case, so it cannot hold both.
        }
        let both = ["audio.mp3", "Audio.mp3"];
        let content = |name| audio_of(&both, name).map(|(_, content)| content);
        assert_eq!(content("Audio.mp3").as_deref(), Some("Audio.mp3"));
        assert_eq!(content("audio.mp3").as_deref(), Some("audio.mp3"));
        // With no exact match the first in sorted order does, so the choice is stable.
        assert_eq!(content("AUDIO.MP3").as_deref(), Some("Audio.mp3"));
    }

    #[cfg(unix)]
    #[test]
    fn a_symlinked_difficulty_is_read() {
        // D-165: reading follows links (writing never does, D-126).
        let elsewhere = tempfile::tempdir().unwrap();
        let text = "osu file format v14

[Metadata]
Version: Easy

[TimingPoints]
0,500,4,2,0,70,1,0

[HitObjects]
256,192,0,1,0,0:0:0:0:
";
        std::fs::write(elsewhere.path().join("real.osu"), text).unwrap();
        let dir = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(elsewhere.path().join("real.osu"), dir.path().join("a.osu"))
            .unwrap();
        let mapset = Mapset::read(dir.path()).unwrap();
        assert_eq!(mapset.diffs.keys().collect::<Vec<_>>(), ["a.osu"]);
        assert_eq!(mapset.diffs["a.osu"].label, "Easy");
    }

    #[test]
    fn difficulty_reads_bookmarks_and_kiai() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.osu");
        let text = "osu file format v14\n\n[Editor]\nBookmarks: 3000,1000,3000, 2000\n\n[Metadata]\nVersion: Easy\n\n[TimingPoints]\n0,500,4,2,0,70,1,0\n1000,-100,4,2,0,70,0,1\n2000,-100,4,2,0,70,0,0\n\n[HitObjects]\n256,192,0,1,0,0:0:0:0:\n";
        std::fs::write(&path, text).unwrap();
        let diff = Difficulty::read(&path).unwrap().unwrap();
        assert_eq!(*diff.bookmarks, vec![1000, 2000, 3000]);
        assert_eq!(*diff.kiai_ranges, vec![(1000, 2000)]);
    }
}
