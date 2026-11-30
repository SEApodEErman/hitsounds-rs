//! Reading a hitsounded difficulty into what each of its edges plays (D-135,
//! design.md §13.3).
//!
//! Standard and catch edges resolve the way export verification reads a written
//! difficulty ([`crate::resolve::edge_sounds`]). A mania note is one edge of its own,
//! read as D-66 reads it. The module stays pure: the caller lists the mapset folder's
//! files and their sizes in a [`Folder`].

use super::mania::{self, LayerSample};
use crate::Ms;
use crate::projection::{DiffTimeline, EdgeKind};
use crate::volume::{Curve, VolumeEnvelope, VolumePoint};
use osu_format::sample::sample_file_stem;
use osu_format::{Hitsound, OsuDocument, SampleSet};
use std::collections::BTreeMap;

/// Files under this size load as silence (findings §2).
pub const SILENT_BYTES: u64 = 1024;

/// The mapset folder's files and sizes, looked up without case, as osu! does on
/// Windows.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Folder {
    files: BTreeMap<String, (String, u64)>,
}

impl Folder {
    pub fn new(files: impl IntoIterator<Item = (String, u64)>) -> Self {
        Self {
            files: files
                .into_iter()
                .map(|(name, size)| (name.to_lowercase(), (name, size)))
                .collect(),
        }
    }

    /// The file's name as it is in the folder.
    pub fn find(&self, name: &str) -> Option<&str> {
        self.files
            .get(&name.to_lowercase())
            .map(|(n, _)| n.as_str())
    }

    pub fn size(&self, name: &str) -> Option<u64> {
        self.files.get(&name.to_lowercase()).map(|&(_, size)| size)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.files.values().map(|(n, _)| n.as_str())
    }

    fn sample(&self, name: &str) -> SlotSample {
        match self.size(name) {
            Some(size) if size < SILENT_BYTES => SlotSample::Silent,
            _ => SlotSample::File(self.find(name).unwrap_or(name).to_owned()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Standard,
    Catch,
    Mania,
}

/// What a slot of an edge plays.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlotSample {
    /// The skin's sound: no file for the index, or index 0 (findings §2).
    Skin,
    /// A mapset file, named as it is in the folder.
    File(String),
    /// A file under 1024 bytes, which loads as silence.
    Silent,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlotPlay {
    pub set: SampleSet,
    pub sound: Hitsound,
    pub sample: SlotSample,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SourceEdge {
    pub time: Ms,
    /// What a hitnormal with an Auto set plays here (D-91): an edge's plain hitnormal.
    /// `Auto` for mania, where a hitnormal plays only when asked for.
    pub point_set: SampleSet,
    pub slots: Vec<SlotPlay>,
    /// 0–100. The hit's volume in standard and catch; a mania note's own volume,
    /// which becomes its channel's volume (D-66, D-138).
    pub volume: u32,
    /// A mania note's column x, which keeps the lane order. 0 otherwise.
    pub column_x: i32,
    /// The edge's index in [`SourceDiff::timeline`].
    pub edge: Option<usize>,
}

/// Slider bodies and ticks don't become channels (D-135).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SliderBodies {
    /// Every `sliderslide` file is a blank: the mapper muted slides (D-39).
    pub mute_slides: bool,
    /// Every `slidertick` file is a blank.
    pub mute_ticks: bool,
    /// Slider slide, whistle and tick files that hold a sound, not imported.
    pub not_imported: usize,
}

#[derive(Debug, Clone)]
pub struct SourceDiff {
    pub mode: Mode,
    /// `[Metadata] Version`.
    pub label: String,
    /// Sorted by time.
    pub edges: Vec<SourceEdge>,
    /// The hits' volumes as step points of the base volume envelope (D-44, D-138).
    /// Empty when every hit is at 100 %.
    pub volume: VolumeEnvelope,
    pub bodies: SliderBodies,
    /// The difficulty's objects, for the check (§13.3). `None` for mania, whose
    /// notes aren't objects a re-export plays.
    pub timeline: Option<DiffTimeline>,
}

#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    #[error("Taiko difficulties can't be imported. Choose a standard, catch or mania difficulty.")]
    Taiko,
    #[error("This difficulty has no objects to import.")]
    Empty,
    #[error(transparent)]
    Parse(#[from] osu_format::ParseError),
}

/// Reads what every edge of `doc` plays, with its files looked up in `folder`.
pub fn read(doc: &OsuDocument, folder: &Folder) -> Result<SourceDiff, SourceError> {
    let mode = match doc.value("General", "Mode").map(str::trim) {
        Some("1") => return Err(SourceError::Taiko),
        Some("2") => Mode::Catch,
        Some("3") => Mode::Mania,
        _ => Mode::Standard,
    };
    let label = doc
        .value("Metadata", "Version")
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or("difficulty")
        .to_owned();
    let points = doc.timing_points()?;
    let objects = doc.hit_objects()?;
    if objects.is_empty() {
        return Err(SourceError::Empty);
    }
    let general = mania::general_sample_set(doc);
    if mode == Mode::Mania {
        let exists = |name: &str| folder.find(name).map(str::to_owned);
        let mut edges: Vec<SourceEdge> = objects
            .iter()
            .map(|o| {
                let (sounds, volume) = mania::note_sounds(o, &points, general, &exists);
                let slots = sounds
                    .into_iter()
                    .map(|(set, sound, sample)| SlotPlay {
                        set,
                        sound,
                        sample: match sample {
                            LayerSample::Skin => SlotSample::Skin,
                            LayerSample::File(name) => folder.sample(&name),
                        },
                    })
                    .collect();
                SourceEdge {
                    time: o.time,
                    point_set: SampleSet::Auto,
                    slots,
                    volume,
                    column_x: o.x,
                    edge: None,
                }
            })
            .collect();
        edges.sort_by_key(|e| (e.time, e.column_x));
        let times: Vec<Ms> = edges.iter().map(|e| e.time).collect();
        return Ok(SourceDiff {
            mode,
            label,
            volume: mania::volume_envelope(&points, &times),
            edges,
            bodies: SliderBodies::default(),
            timeline: None,
        });
    }

    let timeline = DiffTimeline::from_document(doc)?;
    // Catch also loads a circle's `filename` (findings §3); the import reads its index
    // sounds, as standard plays them.
    let sounds = crate::resolve::edge_sounds(&timeline, &objects, &points, general);
    let edges: Vec<SourceEdge> = timeline
        .edges
        .iter()
        .zip(sounds)
        .enumerate()
        .filter(|(_, (_, playing))| !playing.is_empty())
        .map(|(i, (edge, playing))| SourceEdge {
            time: edge.time,
            point_set: edge.point_set,
            volume: playing[0].volume.min(100),
            slots: playing
                .iter()
                .map(|p| SlotPlay {
                    set: p.set,
                    sound: p.sound,
                    sample: index_sample(p.set, p.sound, p.index, folder),
                })
                .collect(),
            column_x: 0,
            edge: Some(i),
        })
        .collect();
    let sliders = timeline
        .edges
        .iter()
        .any(|e| e.kind == EdgeKind::SliderHead);
    Ok(SourceDiff {
        mode,
        label,
        volume: hit_envelope(&edges),
        bodies: if sliders {
            slider_bodies(folder)
        } else {
            SliderBodies::default()
        },
        edges,
        timeline: Some(timeline),
    })
}

/// The file an indexed slot plays: `.wav`, `.mp3`, then `.ogg` (findings §2). Index 0
/// never reads the mapset, and a missing file falls back to the skin.
fn index_sample(set: SampleSet, sound: Hitsound, index: u32, folder: &Folder) -> SlotSample {
    if index == 0 {
        return SlotSample::Skin;
    }
    let Some(stem) = sample_file_stem(set, sound, index) else {
        return SlotSample::Skin;
    };
    ["wav", "mp3", "ogg"]
        .into_iter()
        .map(|ext| format!("{stem}.{ext}"))
        .find(|name| folder.find(name).is_some())
        .map_or(SlotSample::Skin, |name| folder.sample(&name))
}

/// Each hit's volume as a step point where it changes, so every hit keeps the volume
/// it had, whether a greenline or the object gave it (D-138).
fn hit_envelope(edges: &[SourceEdge]) -> VolumeEnvelope {
    if edges.iter().all(|e| e.volume >= 100) {
        return VolumeEnvelope::default();
    }
    let mut points: Vec<VolumePoint> = Vec::new();
    for e in edges {
        let changed = points
            .last()
            .is_none_or(|p| p.volume != e.volume && p.time < e.time);
        if changed {
            points.push(VolumePoint {
                time: e.time,
                volume: e.volume,
                curve: Curve::Step,
            });
        }
    }
    VolumeEnvelope::new(points)
}

/// Whether the mapset's slider body files are all blanks, and how many hold a sound.
fn slider_bodies(folder: &Folder) -> SliderBodies {
    let mut out = SliderBodies::default();
    let (mut slides, mut ticks) = ((0, 0), (0, 0));
    for name in folder.names() {
        let lower = name.to_ascii_lowercase();
        let Some((stem, ext)) = lower.rsplit_once('.') else {
            continue;
        };
        if !matches!(ext, "wav" | "ogg" | "mp3") {
            continue;
        }
        let kind = ["normal-", "soft-", "drum-"]
            .iter()
            .find_map(|set| stem.strip_prefix(set))
            .map(|rest| rest.trim_end_matches(|c: char| c.is_ascii_digit()));
        let blank = folder.size(name).is_some_and(|s| s < SILENT_BYTES);
        let counter = match kind {
            Some("sliderslide") | Some("sliderwhistle") => &mut slides,
            Some("slidertick") => &mut ticks,
            _ => continue,
        };
        if blank {
            counter.0 += 1;
        } else {
            counter.1 += 1;
            out.not_imported += 1;
        }
    }
    out.mute_slides = slides.0 > 0 && slides.1 == 0;
    out.mute_ticks = ticks.0 > 0 && ticks.1 == 0;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(files: &[(&str, u64)]) -> Folder {
        Folder::new(files.iter().map(|&(n, s)| (n.to_owned(), s)))
    }

    const STANDARD: &str = "osu file format v14\n\n[General]\nSampleSet: Soft\nMode: 0\n\n[Metadata]\nVersion:Hard\n\n[Difficulty]\nSliderMultiplier:1\nSliderTickRate:1\n\n[TimingPoints]\n0,500,4,2,1,100,1,0\n1500,-100,4,2,2,60,0,0\n\n[HitObjects]\n256,192,1000,1,2,0:0:0:0:\n256,192,1600,1,8,0:3:0:0:\n0,0,2000,2,0,L|50:0,1,50,0|8,0:0|0:0,0:0:0:0:\n";

    #[test]
    fn standard_edges_resolve_their_files_and_volumes() {
        let f = folder(&[
            ("soft-hitwhistle.wav", 5000),
            ("Drum-HitClap2.ogg", 5000),
            ("soft-hitclap2.wav", 44),
            ("soft-sliderslide.wav", 44),
            ("soft-sliderslide2.wav", 44),
        ]);
        let s = read(&OsuDocument::parse(STANDARD), &f).unwrap();
        assert_eq!(s.mode, Mode::Standard);
        assert_eq!(s.label, "Hard");
        let plays = |i: usize| {
            s.edges[i]
                .slots
                .iter()
                .map(|p| (p.set, p.sound, p.sample.clone()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            plays(0),
            vec![
                (SampleSet::Soft, Hitsound::Normal, SlotSample::Skin),
                (
                    SampleSet::Soft,
                    Hitsound::Whistle,
                    SlotSample::File("soft-hitwhistle.wav".into())
                ),
            ]
        );
        // The object's own Drum addition set; the folder's own spelling is kept.
        assert_eq!(
            plays(1)[1],
            (
                SampleSet::Drum,
                Hitsound::Clap,
                SlotSample::File("Drum-HitClap2.ogg".into())
            )
        );
        // The slider tail's clap at index 2 is a blank: silence.
        assert_eq!(
            plays(3)[1],
            (SampleSet::Soft, Hitsound::Clap, SlotSample::Silent)
        );
        assert_eq!(s.edges[0].point_set, SampleSet::Soft);
        assert_eq!(s.edges[1].volume, 60);
        assert_eq!(s.volume.scale(100, 1000), 100);
        assert_eq!(s.volume.scale(100, 1600), 60);
        assert!(s.bodies.mute_slides && !s.bodies.mute_ticks);
        assert_eq!(s.bodies.not_imported, 0);
        assert!(s.timeline.is_some());
    }

    #[test]
    fn mania_notes_are_edges_of_their_own() {
        let text = "osu file format v14\n\n[General]\nSampleSet: Soft\nMode: 3\n\n[TimingPoints]\n0,500,4,2,0,100,1,0\n\n[HitObjects]\n64,192,1000,1,0,1:1:0:70:kick\n192,192,1000,1,8,0:0:0:0:\n";
        let s = read(&OsuDocument::parse(text), &folder(&[("kick.wav", 9000)])).unwrap();
        assert_eq!(s.mode, Mode::Mania);
        assert_eq!(s.edges.len(), 2);
        assert_eq!(
            s.edges[0].slots[0].sample,
            SlotSample::File("kick.wav".into())
        );
        assert_eq!((s.edges[0].volume, s.edges[0].column_x), (70, 64));
        assert_eq!(s.edges[1].slots[0].sound, Hitsound::Clap);
        assert!(s.timeline.is_none());
    }

    #[test]
    fn taiko_and_empty_difficulties_are_refused() {
        let taiko = "osu file format v14\n\n[General]\nMode: 1\n\n[HitObjects]\n256,192,1000,1,0,0:0:0:0:\n";
        assert!(matches!(
            read(&OsuDocument::parse(taiko), &Folder::default()),
            Err(SourceError::Taiko)
        ));
        let empty = "osu file format v14\n\n[General]\nMode: 0\n\n[HitObjects]\n";
        assert!(matches!(
            read(&OsuDocument::parse(empty), &Folder::default()),
            Err(SourceError::Empty)
        ));
    }
}
