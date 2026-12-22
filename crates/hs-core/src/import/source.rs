//! Reading a hitsounded difficulty into what each of its edges plays (D-135,
//! hitsound-import.md §13.3).
//!
//! Standard and catch edges resolve the way export verification reads a written
//! difficulty ([`crate::resolve::edge_sounds`]). A mania note is one edge of its own,
//! read the way stable plays mania (D-66, findings §10). The module stays pure: the
//! caller lists the mapset folder's files and their sizes in a [`Folder`].

use super::mania::{self, LayerSample};
use crate::Ms;
use crate::paths::NameIndex;
use crate::projection::{DiffTimeline, EdgeKind};
use crate::volume::{Curve, VolumeEnvelope, VolumePoint};
use osu_format::sample::{sample_file_stem, slider_file_stem};
use osu_format::timing::{HITSOUND_LOOKAHEAD_MS, active_point};
use osu_format::{HitObject, Hitsound, OsuDocument, SampleSet, TimingPoint};
use std::collections::{BTreeMap, BTreeSet};

/// Files under this size load as silence (findings §2).
pub const SILENT_BYTES: u64 = 1024;

/// The mapset folder's files and sizes, looked up as osu! does: ignoring case, with
/// an exact match first when two files differ only in case (D-166).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Folder {
    files: NameIndex<u64>,
}

impl Folder {
    pub fn new(files: impl IntoIterator<Item = (String, u64)>) -> Self {
        Self {
            files: NameIndex::new(files),
        }
    }

    /// The file's name as it is in the folder.
    pub fn find(&self, name: &str) -> Option<&str> {
        self.files.find(name).map(|(found, _)| found)
    }

    pub fn size(&self, name: &str) -> Option<u64> {
        self.files.find(name).map(|(_, &size)| size)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.files.names()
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

/// What a single slider's body plays in the source difficulty (D-148).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceSliderBody {
    pub slider_time: Ms,
    /// Dominant sample set the slider body plays under (accounting for mid-slider
    /// greenlines).
    pub resolved_set: SampleSet,
    /// Object-level set to store on `Override::SliderBody`: `Auto` when the slider
    /// inherits the head greenline's set, or concrete when set explicitly on the object
    /// or switched by a mid-slider greenline.
    pub sample_set: SampleSet,
    pub whistle: bool,
    pub slide: SlotSample,
    pub whistle_sample: Option<SlotSample>,
}

/// Slider bodies and ticks don't become channels (D-135), but custom slides, whistles
/// and uniform ticks import into `export.slider_samples` and per-diff `SliderBody`
/// overrides (D-148).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SliderBodies {
    /// Every `sliderslide` file is a blank: the mapper muted slides (D-39).
    pub mute_slides: bool,
    /// Every `slidertick` file is a blank.
    pub mute_ticks: bool,
    /// Sliders in this difficulty carrying custom body settings (whistle, explicit or
    /// mid-slider-switched set, or silent/file slide or whistle sample, D-148).
    pub sliders: Vec<SourceSliderBody>,
    /// Distinct custom audio files referenced by `sliders` and `tick_file`.
    pub custom_files: BTreeSet<String>,
    /// Uniform non-blank `slidertick` file when every custom-indexed tick plays it.
    pub tick_file: Option<String>,
    /// Non-blank per-tick custom files that aren't uniform (not converted to channels).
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
    /// The difficulty's objects, for the check (hitsound-import.md §13.3). `None` for
    /// mania, whose notes aren't objects a re-export plays.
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
        return Ok(SourceDiff {
            mode,
            label,
            volume: mania::volume_envelope(&points),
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
    let volume = timing_envelope(&points, &timeline);
    let bodies = if sliders {
        read_slider_bodies(&timeline, &objects, &points, general, folder)
    } else {
        SliderBodies::default()
    };
    Ok(SourceDiff {
        mode,
        label,
        volume,
        bodies,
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

/// Turns the difficulty's timing points into step points of the base volume envelope
/// (D-44, D-138), skipping isolated 5 % slider-tail mutes so muted ends in the source
/// difficulty don't drag down keysounds or other difficulties between objects.
fn timing_envelope(points: &[TimingPoint], timeline: &DiffTimeline) -> VolumeEnvelope {
    let mut sorted: Vec<&TimingPoint> = points.iter().collect();
    sorted.sort_by(|a, b| a.time.total_cmp(&b.time));
    // At one instant the last point in file order wins (`active_point`).
    let mut by_time: Vec<(f64, u32)> = Vec::new();
    for p in sorted {
        match by_time.last_mut() {
            Some(last) if last.0 == p.time => last.1 = p.volume.min(100),
            _ => by_time.push((p.time, p.volume.min(100))),
        }
    }
    if by_time.is_empty() {
        return VolumeEnvelope::default();
    }
    // Check which edges hear each timing point (at `time + 5 ms`). A <= 5 % point heard
    // exclusively by slider tails is a slider-end mute, not a song volume section.
    let mut saw_tail = vec![false; by_time.len()];
    let mut saw_other = vec![false; by_time.len()];
    for edge in &timeline.edges {
        let t = f64::from(edge.time) + HITSOUND_LOOKAHEAD_MS;
        let idx = by_time
            .partition_point(|&(at, _)| at <= t)
            .saturating_sub(1);
        if edge.kind == EdgeKind::SliderTail {
            saw_tail[idx] = true;
        } else {
            saw_other[idx] = true;
        }
    }
    let mut changes: Vec<(f64, u32)> = Vec::new();
    for (i, &(time, volume)) in by_time.iter().enumerate() {
        if volume <= 5 && saw_tail[i] && !saw_other[i] {
            continue;
        }
        if changes.last().is_none_or(|&(_, v)| v != volume) {
            changes.push((time, volume));
        }
    }
    if changes.iter().all(|&(_, v)| v >= 100) {
        return VolumeEnvelope::default();
    }
    let mut out: Vec<VolumePoint> = Vec::with_capacity(changes.len());
    for (time, volume) in changes {
        // A hit reads the envelope at `hit + 5 ms`, as stable reads the greenline
        // (D-171), and `n + 5 >= time` holds for a whole `n` exactly when
        // `n + 5 >= ceil(time)`: the point is heard by the edges that heard the line.
        let at = time.ceil() as Ms;
        if let Some(previous) = out.last_mut()
            && at <= previous.time
        {
            // Two lines within one ms share a point; the later one wins, as in osu!.
            previous.volume = volume;
            continue;
        }
        out.push(VolumePoint {
            time: at,
            volume,
            curve: Curve::Step,
        });
    }
    VolumeEnvelope::new(out)
}

fn slider_index_sample(set: SampleSet, kind: &str, index: u32, folder: &Folder) -> SlotSample {
    if index == 0 {
        return SlotSample::Skin;
    }
    let Some(stem) = slider_file_stem(set, kind, index) else {
        return SlotSample::Skin;
    };
    ["wav", "mp3", "ogg"]
        .into_iter()
        .map(|ext| format!("{stem}.{ext}"))
        .find(|name| folder.find(name).is_some())
        .map_or(SlotSample::Skin, |name| folder.sample(&name))
}

fn has_blank_slider(folder: &Folder, set: SampleSet, kind: &str, index: u32) -> bool {
    slider_index_sample(set, kind, index, folder) == SlotSample::Silent
}

/// Reads per-slider body sounds (`sliderslide`, `sliderwhistle`), uniform `slidertick`
/// files, and mapset-wide blank slide/tick flags (D-135, D-148).
fn read_slider_bodies(
    timeline: &DiffTimeline,
    objects: &[HitObject],
    points: &[TimingPoint],
    general: SampleSet,
    folder: &Folder,
) -> SliderBodies {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a.time.total_cmp(&b.time));

    let mut heads: BTreeMap<usize, Ms> = BTreeMap::new();
    let mut tails: BTreeMap<usize, Ms> = BTreeMap::new();
    for edge in &timeline.edges {
        match edge.kind {
            EdgeKind::SliderHead => {
                heads.insert(edge.object, edge.time);
            }
            EdgeKind::SliderTail => {
                tails.insert(edge.object, edge.time);
            }
            _ => {}
        }
    }

    let mut reader = BodyReader {
        points: &sorted,
        general,
        folder,
        slots: BTreeSet::new(),
        out: SliderBodies::default(),
    };
    for (obj_idx, start_ms) in heads {
        let Some(obj) = objects.get(obj_idx) else {
            continue;
        };
        let end_ms = tails
            .get(&obj_idx)
            .copied()
            .unwrap_or(start_ms)
            .max(start_ms);
        reader.slider(obj, start_ms, end_ms);
    }
    reader.out.sliders.sort_by_key(|s| s.slider_time);
    reader.ticks(timeline, objects);
    reader.blanks();
    reader.out
}

struct BodyReader<'a> {
    /// The timing points, in order.
    points: &'a [TimingPoint],
    general: SampleSet,
    folder: &'a Folder,
    /// Every sample set and index a slider body uses.
    slots: BTreeSet<(SampleSet, u32)>,
    out: SliderBodies,
}

/// A part of a slider between two greenlines.
struct Segment {
    dur: f64,
    norm_set: SampleSet,
    add_set: SampleSet,
    slide: SlotSample,
    whistle_sample: Option<SlotSample>,
}

impl BodyReader<'_> {
    /// Reads one slider. Its body can change sound at greenlines inside it, so it counts as
    /// what plays the longest (D-148).
    fn slider(&mut self, obj: &HitObject, start_ms: Ms, end_ms: Ms) {
        let (sorted, general, folder) = (self.points, self.general, self.folder);
        let whistle = obj.hitsound.has(Hitsound::Whistle);
        let obj_norm = obj.hit_sample.normal_set;
        let obj_add = obj.hit_sample.addition_set;

        let resolve_point_set = |p: Option<&TimingPoint>| {
            p.map_or(general, |p| {
                if p.sample_set == SampleSet::Auto {
                    general
                } else {
                    p.sample_set
                }
            })
        };
        let head_point = active_point(sorted, f64::from(start_ms) + HITSOUND_LOOKAHEAD_MS);
        let head_point_set = resolve_point_set(head_point);
        if let Some(p) = head_point {
            let head_body_set = if obj_norm == SampleSet::Auto {
                head_point_set
            } else {
                obj_norm
            };
            self.slots.insert((head_body_set, p.sample_index));
        }

        // Split the slider into live segments at any mid-slider greenlines (matching
        // osu!stable's live `now + 5 ms` lookup, findings §3).
        let mut cuts: Vec<f64> = vec![f64::from(start_ms)];
        for p in sorted {
            if p.time > f64::from(start_ms) + HITSOUND_LOOKAHEAD_MS
                && p.time < f64::from(end_ms) - 2.0
                && cuts.last().is_none_or(|&prev| p.time > prev + 0.01)
            {
                cuts.push(p.time);
            }
        }
        let end_f = f64::from(end_ms);

        let rank = |s: &Segment| -> u8 {
            let score = |sample: &SlotSample| match sample {
                SlotSample::File(_) => 2,
                SlotSample::Silent => 1,
                SlotSample::Skin => 0,
            };
            let w = s.whistle_sample.as_ref().map_or(0, score);
            score(&s.slide).max(w)
        };

        let mut dominant: Option<Segment> = None;
        for (idx, &seg_start) in cuts.iter().enumerate() {
            let seg_end = cuts.get(idx + 1).copied().unwrap_or(end_f);
            let dur = (seg_end - seg_start).max(1.0);
            let pt = active_point(sorted, seg_start + HITSOUND_LOOKAHEAD_MS);
            let tp_set = resolve_point_set(pt);
            let tp_index = pt.map_or(0, |p| p.sample_index);
            let norm_set = if obj_norm == SampleSet::Auto {
                tp_set
            } else {
                obj_norm
            };
            let add_set = if obj_add == SampleSet::Auto {
                norm_set
            } else {
                obj_add
            };
            self.slots.insert((norm_set, tp_index));
            let seg = Segment {
                dur,
                norm_set,
                add_set,
                slide: slider_index_sample(norm_set, "sliderslide", tp_index, folder),
                whistle_sample: whistle
                    .then(|| slider_index_sample(add_set, "sliderwhistle", tp_index, folder)),
            };
            let better = match &dominant {
                None => true,
                Some(best) => {
                    seg.dur > best.dur + 0.5
                        || ((seg.dur - best.dur).abs() <= 0.5 && rank(&seg) > rank(best))
                }
            };
            if better {
                dominant = Some(seg);
            }
        }

        let Some(dom) = dominant else {
            return;
        };
        let effective_set = if dom.slide == SlotSample::Skin
            && matches!(
                dom.whistle_sample,
                Some(SlotSample::File(_) | SlotSample::Silent)
            ) {
            dom.add_set
        } else {
            dom.norm_set
        };
        let sample_set = if obj_norm != SampleSet::Auto || effective_set != head_point_set {
            effective_set
        } else {
            SampleSet::Auto
        };
        let has_non_skin_whistle = matches!(&dom.whistle_sample, Some(s) if *s != SlotSample::Skin);
        if sample_set != SampleSet::Auto
            || whistle
            || dom.slide != SlotSample::Skin
            || has_non_skin_whistle
        {
            if let SlotSample::File(name) = &dom.slide {
                self.out.custom_files.insert(name.clone());
            }
            if let Some(SlotSample::File(name)) = &dom.whistle_sample {
                self.out.custom_files.insert(name.clone());
            }
            self.out.sliders.push(SourceSliderBody {
                slider_time: start_ms,
                resolved_set: effective_set,
                sample_set,
                whistle,
                slide: dom.slide,
                whistle_sample: dom.whistle_sample,
            });
        }
    }

    /// The one custom file every slider tick plays, if they all play the same.
    fn ticks(&mut self, timeline: &DiffTimeline, objects: &[HitObject]) {
        let (sorted, general, folder) = (self.points, self.general, self.folder);
        // Inspect actual slider ticks (looked up at `tick + 2 ms`, findings §1).
        let mut tick_custom_files: BTreeSet<String> = BTreeSet::new();
        let mut tick_any_custom_index = false;
        let mut tick_all_same_file = true;
        for tick in &timeline.ticks {
            let Some(pt) = active_point(sorted, f64::from(tick.time) + 2.0) else {
                continue;
            };
            if pt.sample_index == 0 {
                continue;
            }
            tick_any_custom_index = true;
            let obj_norm = objects
                .get(tick.object)
                .map_or(SampleSet::Auto, |o| o.hit_sample.normal_set);
            let tp_set = if pt.sample_set == SampleSet::Auto {
                general
            } else {
                pt.sample_set
            };
            let tick_set = if obj_norm == SampleSet::Auto {
                tp_set
            } else {
                obj_norm
            };
            match slider_index_sample(tick_set, "slidertick", pt.sample_index, folder) {
                SlotSample::File(name) => {
                    tick_custom_files.insert(name);
                }
                SlotSample::Skin | SlotSample::Silent => {
                    tick_all_same_file = false;
                }
            }
        }
        if tick_any_custom_index && tick_all_same_file && tick_custom_files.len() == 1 {
            let name = tick_custom_files.into_iter().next().unwrap();
            self.out.custom_files.insert(name.clone());
            self.out.tick_file = Some(name);
        } else if !tick_custom_files.is_empty() {
            self.out.not_imported = tick_custom_files.len();
        }
    }

    /// Whether the mapset mutes every slide or tick with blank files.
    fn blanks(&mut self) {
        let folder = self.folder;
        let slider_slots = &self.slots;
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
            }
        }
        self.out.mute_slides = slides.0 > 0
            && slides.1 == 0
            && !slider_slots.is_empty()
            && slider_slots
                .iter()
                .all(|&(set, idx)| has_blank_slider(folder, set, "sliderslide", idx));
        self.out.mute_ticks = ticks.0 > 0
            && ticks.1 == 0
            && !slider_slots.is_empty()
            && slider_slots
                .iter()
                .all(|&(set, idx)| has_blank_slider(folder, set, "slidertick", idx));
    }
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
        assert_eq!(s.volume.scale_hit(100, 1000), 100);
        assert_eq!(s.volume.scale_hit(100, 1600), 60);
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

    #[test]
    fn isolated_five_percent_slider_tail_mutes_do_not_pollute_volume_curve() {
        // Slider 1000..1250 has a 5 % greenline at its tail (1250) and restores 80 % at
        // 2000; another slider at the end (3000..3250) ends with a 5 % mute at 3250.
        let text = "osu file format v14\n\n[General]\nSampleSet: Soft\nMode: 0\n\n[Metadata]\nVersion:Hard\n\n[Difficulty]\nSliderMultiplier:1\nSliderTickRate:1\n\n[TimingPoints]\n0,500,4,2,1,80,1,0\n1250,-100,4,2,1,5,0,0\n2000,-100,4,2,1,80,0,0\n3250,-100,4,2,1,5,0,0\n\n[HitObjects]\n0,0,1000,2,0,L|50:0,1,50\n256,192,2000,1,0,0:0:0:0:\n0,0,3000,2,0,L|50:0,1,50\n";
        let s = read(&OsuDocument::parse(text), &Folder::default()).unwrap();
        // Neither muted tail drops the base envelope to 5 % in the gaps or at the end.
        assert_eq!(s.volume.scale_hit(100, 1000), 80);
        assert_eq!(s.volume.scale_hit(100, 1500), 80);
        assert_eq!(s.volume.scale_hit(100, 3500), 80);
    }

    #[test]
    fn mute_slides_requires_blanks_on_every_slider_used_index() {
        // Two sliders: one on index 1, one on index 2. Only index 1 has a blank slide.
        let text = "osu file format v14\n\n[General]\nSampleSet: Soft\nMode: 0\n\n[Metadata]\nVersion:Hard\n\n[Difficulty]\nSliderMultiplier:1\nSliderTickRate:1\n\n[TimingPoints]\n0,500,4,2,1,100,1,0\n2000,-100,4,2,2,100,0,0\n\n[HitObjects]\n0,0,1000,2,0,L|50:0,1,50\n0,0,2000,2,0,L|50:0,1,50\n";
        let partial = read(
            &OsuDocument::parse(text),
            &folder(&[("soft-sliderslide.wav", 44)]),
        )
        .unwrap();
        assert!(!partial.bodies.mute_slides);

        let full = read(
            &OsuDocument::parse(text),
            &folder(&[("soft-sliderslide.wav", 44), ("soft-sliderslide2.wav", 44)]),
        )
        .unwrap();
        assert!(full.bodies.mute_slides);
    }

    #[test]
    fn slider_bodies_read_custom_whistles_and_mid_slider_greenline_switches() {
        // Slider 1 (1000..1500): Soft idx 2 with whistle -> soft-sliderwhistle2.ogg, Auto set.
        // Slider 2 (2000..3000): head greenline Soft idx 16, mid-slider greenline at 2020 switches
        // to Normal idx 16 with silent slide and custom normal-sliderwhistle16.ogg.
        let text = "osu file format v14\n\n[General]\nSampleSet: Soft\nMode: 0\n\n[Metadata]\nVersion:Hard\n\n[Difficulty]\nSliderMultiplier:1\nSliderTickRate:1\n\n[TimingPoints]\n0,500,4,2,2,100,1,0\n2000,-100,4,2,16,65,0,0\n2020,-100,4,1,16,45,0,0\n\n[HitObjects]\n0,0,1000,2,2,L|100:0,1,100,0|0,0:0|0:0,0:0:0:0:\n0,0,2000,2,2,L|200:0,1,200,0|0,0:0|0:0,0:0:0:0:\n";
        let f = folder(&[
            ("soft-sliderwhistle2.ogg", 5000),
            ("normal-sliderslide16.wav", 44),
            ("normal-sliderwhistle16.ogg", 5000),
        ]);
        let s = read(&OsuDocument::parse(text), &f).unwrap();
        assert_eq!(s.bodies.sliders.len(), 2);
        assert_eq!(
            s.bodies.sliders[0],
            SourceSliderBody {
                slider_time: 1000,
                resolved_set: SampleSet::Soft,
                sample_set: SampleSet::Auto,
                whistle: true,
                slide: SlotSample::Skin,
                whistle_sample: Some(SlotSample::File("soft-sliderwhistle2.ogg".into())),
            }
        );
        assert_eq!(
            s.bodies.sliders[1],
            SourceSliderBody {
                slider_time: 2000,
                resolved_set: SampleSet::Normal,
                sample_set: SampleSet::Normal,
                whistle: true,
                slide: SlotSample::Silent,
                whistle_sample: Some(SlotSample::File("normal-sliderwhistle16.ogg".into())),
            }
        );
        assert!(s.bodies.custom_files.contains("soft-sliderwhistle2.ogg"));
        assert!(s.bodies.custom_files.contains("normal-sliderwhistle16.ogg"));
        assert_eq!(s.bodies.not_imported, 0);
    }
}
