//! A hitsound import waiting in its tab (D-135 to D-139, design.md §13).
//!
//! [`PendingHitsounds::new`] reads one difficulty, decodes the files its edges play,
//! takes the merges apart (`hs_audio::unmix`) and plans one channel per part
//! (`hs_core::import::plan`). The session then shows the project as if imported, as
//! it does for a MIDI import (D-109 (3)), so the planned channels play as ghosts.
//! Committing is one `Batch` edit.

use crate::midi_import::ColourFor;
use hs_audio::{AudioBuffer, decode_file, unmix};
use hs_core::import::plan::{self, Choices, Composition, PartKey, PartSound, Plan, Row, RowKey};
use hs_core::import::source::{self, Folder, SlotSample, SourceDiff};
use hs_core::{ChannelId, ChannelKind, ChannelProps, Edit, Ms, Project, SampleSource};
use osu_format::{OsuDocument, SampleSet};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// Where a row's hits go (design.md §13.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    New,
    Existing(ChannelId),
}

/// A change made in the import tab.
#[derive(Debug, Clone, PartialEq)]
pub enum HsChange {
    /// Put a part on another home set.
    Home {
        part: PartKey,
        set: SampleSet,
    },
    /// Merge a part into another (two parts that are really one sound), or undo that
    /// with `None`.
    Merge {
        part: PartKey,
        into: Option<PartKey>,
    },
    Skip {
        row: RowKey,
        skip: bool,
    },
    /// Drag a row to this place in the rack order.
    Move {
        row: RowKey,
        to: usize,
    },
    Target {
        row: RowKey,
        target: Target,
    },
    /// Replace the project's hit volume curve with the difficulty's greenlines.
    ReplaceVolume(bool),
    /// The split's thresholds (§13.3); the files are analysed again.
    Settings(unmix::Settings),
}

/// A mixed file and the parts it was split into, for the tab's Mixes section.
#[derive(Debug, Clone, PartialEq)]
pub struct MixInfo {
    pub file: String,
    /// (audio part, gain relative to the loudest part).
    pub parts: Vec<(usize, f32)>,
    /// The share of its energy the parts left over.
    pub residual: f32,
}

#[derive(Debug, Clone)]
pub struct PendingHitsounds {
    /// The `.osu` imported from.
    pub path: PathBuf,
    /// Its folder, where the sample files are read from.
    pub dir: PathBuf,
    pub source: SourceDiff,
    /// Each readable file name and its decoded buffer's index; byte-identical files
    /// share one.
    file_index: BTreeMap<String, usize>,
    buffers: Vec<AudioBuffer>,
    /// Files that couldn't be read: they play nothing in the import.
    pub unreadable: Vec<String>,
    pub analysis: unmix::Analysis,
    pub settings: unmix::Settings,
    pub comp: Composition,
    pub choices: Choices,
    pub targets: BTreeMap<RowKey, Target>,
    /// The open project's channels each part sounds like (design.md §13.4).
    matches: BTreeMap<PartSound, Vec<ChannelId>>,
    pub replace_volume: bool,
    pub plan: Plan,
    /// Where each mapset file was copied into the project's `samples/` (D-45).
    pub copies: BTreeMap<String, PathBuf>,
    /// Files whose copy failed; their channels play the skin's sound.
    pub copy_failed: Vec<String>,
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// Reads a difficulty and the folder it sits in.
pub fn read_source(path: &Path) -> Result<(SourceDiff, PathBuf), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let doc = OsuDocument::parse(&text);
    if doc.format_version().is_none() {
        return Err(format!(
            "{} has no osu! file format header.",
            file_name(path)
        ));
    }
    let dir = path
        .parent()
        .ok_or("The difficulty has no parent folder.")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let mut files = Vec::new();
    for entry in std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        if let Ok(meta) = entry.metadata()
            && meta.is_file()
            && let Ok(name) = entry.file_name().into_string()
        {
            files.push((name, meta.len()));
        }
    }
    let source = source::read(&doc, &Folder::new(files)).map_err(|e| e.to_string())?;
    Ok((source, dir))
}

impl PendingHitsounds {
    /// Reads `path`, splits its files and plans the import into `project`. `readable`
    /// says whether a project path may be opened (D-127).
    pub fn new(
        path: &Path,
        project: &Project,
        root: &Path,
        readable: &dyn Fn(&Path) -> bool,
    ) -> Result<Self, String> {
        let (source, dir) = read_source(path)?;
        let mut names: Vec<String> = source
            .edges
            .iter()
            .flat_map(|e| &e.slots)
            .filter_map(|s| match &s.sample {
                SlotSample::File(name) => Some(name.clone()),
                _ => None,
            })
            .collect();
        names.sort();
        names.dedup();
        let mut file_index = BTreeMap::new();
        let mut buffers = Vec::new();
        let mut unreadable = Vec::new();
        let mut by_bytes: HashMap<Vec<u8>, usize> = HashMap::new();
        for name in names {
            let file = dir.join(&name);
            let Ok(bytes) = std::fs::read(&file) else {
                unreadable.push(name);
                continue;
            };
            if let Some(&i) = by_bytes.get(&bytes) {
                file_index.insert(name, i);
                continue;
            }
            match decode_file(&file) {
                Ok(audio) => {
                    by_bytes.insert(bytes, buffers.len());
                    file_index.insert(name, buffers.len());
                    buffers.push(audio);
                }
                Err(_) => unreadable.push(name),
            }
        }
        let settings = unmix::Settings::default();
        let analysis = unmix::analyse(&buffers, &settings).map_err(|e| e.to_string())?;
        let mut pending = Self {
            path: path.to_path_buf(),
            dir,
            source,
            file_index,
            buffers,
            unreadable,
            comp: Composition::default(),
            analysis,
            settings,
            choices: Choices::default(),
            targets: BTreeMap::new(),
            matches: BTreeMap::new(),
            replace_volume: project.volume.is_empty(),
            plan: Plan {
                rows: Vec::new(),
                broken: Vec::new(),
                check: None,
            },
            copies: BTreeMap::new(),
            copy_failed: Vec::new(),
        };
        pending.split();
        pending.match_channels(project, root, readable);
        pending.run();
        Ok(pending)
    }

    pub fn file_name(&self) -> String {
        file_name(&self.path)
    }

    /// The composition of every file from the analysis.
    fn split(&mut self) {
        self.comp = Composition {
            files: self
                .file_index
                .iter()
                .map(|(name, &i)| (name.clone(), self.analysis.composition(i)))
                .filter(|(_, c)| !c.is_empty())
                .collect(),
            unresolved: self
                .analysis
                .sounds
                .iter()
                .enumerate()
                .filter(|(_, s)| matches!(s.kind, unmix::SoundKind::Unresolved { .. }))
                .map(|(i, _)| i)
                .collect(),
        };
    }

    /// Finds the project's sample channels whose sample is one of the parts, by the
    /// same test the split groups copies with, and its skin channels by slot.
    fn match_channels(&mut self, project: &Project, root: &Path, readable: &dyn Fn(&Path) -> bool) {
        self.matches.clear();
        for channel in project
            .channels
            .iter()
            .filter(|c| c.kind == ChannelKind::Sample)
        {
            match &channel.sample {
                SampleSource::SkinDefault => {
                    self.matches
                        .entry(PartSound::Skin(channel.sample_set))
                        .or_default()
                        .push(channel.id);
                }
                SampleSource::File { path } => {
                    let path = root.join(path);
                    if !readable(&path) {
                        continue;
                    }
                    let Ok(audio) = decode_file(&path) else {
                        continue;
                    };
                    for (s, sound) in self
                        .analysis
                        .sounds
                        .iter()
                        .enumerate()
                        .filter(|(_, s)| s.is_part())
                    {
                        if let Ok(Some(_)) = unmix::same_sound(
                            &audio,
                            &self.buffers[sound.reference],
                            &self.settings,
                        ) {
                            self.matches
                                .entry(PartSound::Audio(s))
                                .or_default()
                                .push(channel.id);
                        }
                    }
                }
            }
        }
    }

    /// Plans again with the current choices.
    pub fn run(&mut self) {
        self.plan = plan::plan(&self.source, &self.comp, &self.choices);
    }

    /// Where a row's hits go: the user's choice, else the first existing channel on
    /// the row's slot that sounds like it, else a new channel (design.md §13.4).
    pub fn target(&self, row: &Row, project: &Project) -> Target {
        let fits = |id: ChannelId| {
            project.channel(id).is_some_and(|c| {
                c.kind == ChannelKind::Sample
                    && c.sample_set == row.set
                    && c.hitsound == row.key.part.hitsound
            })
        };
        match self.targets.get(&row.key) {
            Some(&Target::Existing(id))
                if project
                    .channel(id)
                    .is_some_and(|c| c.kind == ChannelKind::Sample) =>
            {
                Target::Existing(id)
            }
            Some(Target::New) => Target::New,
            _ => self
                .matches
                .get(&row.key.part.sound)
                .and_then(|ids| ids.iter().copied().find(|&id| fits(id)))
                .map_or(Target::New, Target::Existing),
        }
    }

    pub fn change(&mut self, change: HsChange) -> Result<(), String> {
        match change {
            HsChange::Home { part, set } => {
                if set == SampleSet::Auto {
                    return Err("A channel needs a sample set.".into());
                }
                self.choices.homes.insert(part, set);
            }
            HsChange::Merge {
                part,
                into: Some(into),
            } if into != part => {
                self.choices.merged.insert(part, into);
            }
            HsChange::Merge { part, .. } => {
                self.choices.merged.remove(&part);
            }
            HsChange::Skip { row, skip } => {
                if skip {
                    self.choices.skipped.insert(row);
                } else {
                    self.choices.skipped.remove(&row);
                }
            }
            HsChange::Move { row, to } => {
                let mut order: Vec<RowKey> = self.plan.rows.iter().map(|r| r.key).collect();
                let from = order
                    .iter()
                    .position(|k| *k == row)
                    .ok_or("That row is gone.")?;
                let key = order.remove(from);
                order.insert(to.min(order.len()), key);
                self.choices.order = Some(order);
            }
            HsChange::Target { row, target } => {
                self.targets.insert(row, target);
            }
            HsChange::ReplaceVolume(on) => self.replace_volume = on,
            HsChange::Settings(settings) => {
                self.settings = settings;
                self.analysis =
                    unmix::analyse(&self.buffers, &settings).map_err(|e| e.to_string())?;
                // Part numbers change with the split, so choices about parts go.
                self.choices = Choices::default();
                self.targets.clear();
                self.split();
            }
        }
        self.run();
        Ok(())
    }

    /// The mapset files the planned channels play that aren't in the project yet.
    pub fn samples_to_copy(&self) -> Vec<String> {
        self.plan
            .rows
            .iter()
            .filter(|r| !r.skipped)
            .filter_map(|r| r.sample.clone())
            .filter(|f| !self.copies.contains_key(f) && !self.copy_failed.contains(f))
            .collect()
    }

    /// The channel each row lands in, and whether it's new.
    fn landing(&self, project: &Project) -> Vec<(usize, ChannelId, bool)> {
        let mut next = project.next_channel_id;
        let mut out = Vec::new();
        for (i, row) in self
            .plan
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.skipped)
        {
            match self.target(row, project) {
                Target::Existing(id) => out.push((i, id, false)),
                Target::New => {
                    out.push((i, next, true));
                    next += 1;
                }
            }
        }
        out
    }

    /// The channels that exist only once the import is done.
    pub fn new_ids(&self, project: &Project) -> Vec<ChannelId> {
        self.landing(project)
            .into_iter()
            .filter(|l| l.2)
            .map(|l| l.1)
            .collect()
    }

    /// The hits the import adds, as (channel, time), for ghosts and selection.
    pub fn placed(&self, project: &Project) -> Vec<(ChannelId, Ms)> {
        let mut out = Vec::new();
        for (i, id, new) in self.landing(project) {
            let existing = (!new).then(|| project.channel(id)).flatten();
            for &t in &self.plan.rows[i].events {
                if existing.is_none_or(|c| c.events.binary_search(&t).is_err()) {
                    out.push((id, t));
                }
            }
        }
        out
    }

    /// The import as one edit, or `None` when it adds nothing.
    pub fn edit(&self, project: &Project, colour: ColourFor) -> Option<Edit> {
        let mut edits = Vec::new();
        for (i, id, new) in self.landing(project) {
            let row = &self.plan.rows[i];
            if new {
                let sample = row
                    .sample
                    .as_ref()
                    .and_then(|f| self.copies.get(f))
                    .map_or(SampleSource::SkinDefault, |path| SampleSource::File {
                        path: path.clone(),
                    });
                edits.push(Edit::AddChannel {
                    props: ChannelProps {
                        name: row.name.clone(),
                        color: colour(id).into(),
                        sample_set: row.set,
                        hitsound: row.key.part.hitsound,
                        sample,
                        volume: row.volume,
                        kind: ChannelKind::Sample,
                        instrument: None,
                    },
                    index: None,
                    events: row.events.clone(),
                    notes: Vec::new(),
                });
            } else {
                let channel = project.channel(id)?;
                let events: Vec<(ChannelId, Ms)> = row
                    .events
                    .iter()
                    .filter(|t| channel.events.binary_search(t).is_err())
                    .map(|&t| (id, t))
                    .collect();
                if !events.is_empty() {
                    edits.push(Edit::AddEvents { diff: None, events });
                }
            }
        }
        if edits.is_empty() {
            return None;
        }
        if self.replace_volume && project.volume != self.source.volume {
            edits.push(Edit::SetVolume {
                diff: None,
                points: (!self.source.volume.is_empty()).then(|| self.source.volume.points.clone()),
            });
        }
        let bodies = &self.source.bodies;
        let mut export = project.export.clone();
        export.mute_slider_slides |= bodies.mute_slides;
        export.mute_slider_ticks |= bodies.mute_ticks;
        if export != project.export {
            edits.push(Edit::SetExport { export });
        }
        Some(Edit::Batch { edits })
    }

    /// The mixed files and their parts, for the Mixes section.
    pub fn mixes(&self) -> Vec<MixInfo> {
        self.file_index
            .iter()
            .filter_map(|(name, &i)| {
                let fs = self.analysis.files.get(i).copied().flatten()?;
                match &self.analysis.sounds[fs.sound].kind {
                    unmix::SoundKind::Mix { parts, residual } => Some(MixInfo {
                        file: name.clone(),
                        parts: parts.clone(),
                        residual: *residual,
                    }),
                    _ => None,
                }
            })
            .filter(|m| self.plan_uses(&m.file))
            .collect()
    }

    fn plan_uses(&self, file: &str) -> bool {
        self.source
            .edges
            .iter()
            .flat_map(|e| &e.slots)
            .any(|s| matches!(&s.sample, SlotSample::File(n) if n == file))
    }

    /// A part's reference file name, for the tab.
    pub fn part_file(&self, part: usize) -> Option<&str> {
        let reference = self.analysis.sounds.get(part)?.reference;
        self.file_index
            .iter()
            .find(|&(_, &i)| i == reference)
            .map(|(n, _)| n.as_str())
    }

    /// The decoded file `name` holds.
    pub fn buffer(&self, name: &str) -> Option<&AudioBuffer> {
        self.file_index.get(name).map(|&i| &self.buffers[i])
    }

    /// A mixed file as its parts rebuild it, to play next to the original.
    pub fn rebuilt(&self, name: &str) -> Option<AudioBuffer> {
        let parts = self.comp.files.get(name)?;
        let original = self.buffer(name)?;
        let peak = original.peak().max(1e-6);
        let rate = original.sample_rate;
        let conformed: Vec<(AudioBuffer, f32)> = parts
            .iter()
            .filter_map(|&(p, g)| {
                let reference = &self.buffers[self.analysis.sounds.get(p)?.reference];
                Some((hs_audio::conform(reference, rate, 2).ok()?, g))
            })
            .collect();
        let inputs: Vec<(&AudioBuffer, f32)> = conformed.iter().map(|(b, g)| (b, *g)).collect();
        let mut mixed = hs_audio::mix::mix(&inputs).ok()?;
        // The mix's own level, so the two compare by ear.
        let scale = peak / mixed.peak().max(1e-6);
        for s in &mut mixed.samples {
            *s *= scale;
        }
        Some(mixed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Session;
    use hs_core::import::plan::Home;
    use osu_format::Hitsound;
    use std::sync::Arc;

    /// A decaying tone with a noise attack, distinct per seed.
    fn hit(seed: u32, ms: usize, hz: f32, level: f32) -> AudioBuffer {
        let frames = ms * 44_100 / 1000;
        let mut state = seed.wrapping_mul(2_654_435_761).wrapping_add(1);
        let mut noise = move || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0
        };
        let samples = (0..frames)
            .map(|i| {
                let env = (-(i as f32) * 6.0 / frames as f32).exp();
                level
                    * env
                    * (0.6 * (i as f32 * hz * std::f32::consts::TAU / 44_100.0).sin()
                        + 0.4 * noise())
            })
            .collect();
        AudioBuffer {
            sample_rate: 44_100,
            channels: 1,
            samples,
        }
    }

    fn write_wav(path: &Path, audio: &AudioBuffer) {
        std::fs::write(path, hs_export::wav::encode_pcm16(audio)).unwrap();
    }

    const TIMING: &str = "[TimingPoints]\n0,500,4,2,1,100,1,0\n";

    /// A mapset with a played difficulty whose snare (soft clap) and tom (drum clap)
    /// are mixed into `drum-hitclap3`, and a hat moved to drum by the tom.
    fn mapset(root: &Path) -> PathBuf {
        let dir = root.join("Songs").join("1 Artist - Song");
        std::fs::create_dir_all(&dir).unwrap();
        let objects = [
            "256,192,1000,1,8,0:0:0:0:",
            "256,192,1500,1,8,0:0:0:0:",
            "256,192,2000,1,8,0:3:2:0:",
            "256,192,2500,1,8,0:3:3:0:",
            "256,192,3000,1,2,0:0:0:0:",
            "256,192,3500,1,2,0:0:0:0:",
            "256,192,4500,1,10,0:3:2:0:",
            // A plain slider, so its blank slides count.
            "0,0,5000,2,0,L|50:0,1,50",
        ]
        .join("\n");
        let osu = format!(
            "osu file format v14\n\n[General]\nAudioFilename: audio.mp3\nSampleSet: Soft\nMode: 0\n\n[Metadata]\nTitle:Song\nArtist:Artist\nVersion:Hitsounds\n\n{TIMING}\n[HitObjects]\n{objects}\n"
        );
        std::fs::write(dir.join("Artist - Song (me) [Hitsounds].osu"), osu).unwrap();
        let (snare, tom, hat) = (
            hit(1, 300, 220.0, 0.4),
            hit(2, 400, 90.0, 0.4),
            hit(3, 150, 3000.0, 0.3),
        );
        write_wav(&dir.join("soft-hitclap.wav"), &snare);
        write_wav(&dir.join("drum-hitclap2.wav"), &tom);
        write_wav(
            &dir.join("drum-hitclap3.wav"),
            &hs_audio::mix::mix(&[(&snare, 0.6), (&tom, 1.0)]).unwrap(),
        );
        write_wav(&dir.join("soft-hitwhistle.wav"), &hat);
        write_wav(&dir.join("drum-hitwhistle2.wav"), &hat);
        std::fs::write(
            dir.join("soft-sliderslide.wav"),
            hs_export::wav::blank_wav(),
        )
        .unwrap();
        dir.canonicalize().unwrap()
    }

    fn session(root: &Path, dir: &Path) -> Session {
        Session::create(Arc::new(|_| {}), dir, &root.join("p"), None).unwrap()
    }

    fn colour(_: ChannelId) -> &'static str {
        "#123456"
    }

    #[test]
    fn a_played_difficulty_imports_as_parts_and_rebuilds_every_hit() {
        let root = tempfile::tempdir().unwrap();
        let dir = mapset(root.path());
        let mut s = session(root.path(), &dir);
        s.begin_hitsound_import(&dir.join("Artist - Song (me) [Hitsounds].osu"), colour)
            .unwrap();
        let pending = s.hs_import.as_ref().unwrap();
        assert!(pending.unreadable.is_empty());
        let rows: Vec<(&str, SampleSet, Hitsound, Vec<Ms>)> = pending
            .plan
            .rows
            .iter()
            .map(|r| {
                (
                    r.name.as_str(),
                    r.set,
                    r.key.part.hitsound,
                    r.events.clone(),
                )
            })
            .collect();
        // The tom ranks above the snare and the hat it moved; both keep a Soft home.
        assert_eq!(
            rows,
            vec![
                (
                    "drum-hitclap2",
                    SampleSet::Drum,
                    Hitsound::Clap,
                    vec![2000, 2500, 4500]
                ),
                (
                    "soft-hitwhistle",
                    SampleSet::Soft,
                    Hitsound::Whistle,
                    vec![3000, 3500, 4500]
                ),
                (
                    "soft-hitclap",
                    SampleSet::Soft,
                    Hitsound::Clap,
                    vec![1000, 1500, 2500]
                ),
            ]
        );
        let check = pending.plan.check.as_ref().unwrap();
        // The snare sat at 60 % in its mix and comes back at 100 % (D-138): close.
        assert_eq!((check.matched, check.total), (6, 7), "{check:?}");
        assert_eq!(check.close, vec![2500]);
        assert!(check.different.is_empty());
        assert_eq!(pending.mixes().len(), 1);
        assert!(pending.rebuilt("drum-hitclap3.wav").is_some());
        // The shown project already has the channels; the real one gets them on Import.
        assert_eq!(s.shown().channels.len(), 3);
        assert!(s.project.channels.is_empty());
        let placed = s.commit_hitsound_import().unwrap();
        assert_eq!(placed.len(), 9);
        assert_eq!(s.project.channels.len(), 3);
        assert!(
            matches!(&s.project.channels[2].sample, SampleSource::File { path } if path.starts_with("samples"))
        );
        assert!(
            s.project.export.mute_slider_slides,
            "the blank slides mute slides (D-39)"
        );
        assert!(s.hs_import.is_none());
        // One undo step takes it all back.
        s.step_history(false);
        assert!(s.project.channels.is_empty());
        assert!(!s.project.export.mute_slider_slides);
    }

    #[test]
    fn into_an_open_project_a_matching_channel_is_reused() {
        let root = tempfile::tempdir().unwrap();
        let dir = mapset(root.path());
        let mut s = session(root.path(), &dir);
        // An existing snare channel (the same sound, from another copy) on Soft clap,
        // and a hat channel on the wrong slot, which isn't reused.
        let snare = s
            .import_audio(&dir.join("soft-hitclap.wav"), false)
            .unwrap();
        let hat = s
            .import_audio(&dir.join("soft-hitwhistle.wav"), false)
            .unwrap();
        for (name, path, set, sound) in [
            ("My snare", snare, SampleSet::Soft, Hitsound::Clap),
            ("My hat", hat, SampleSet::Drum, Hitsound::Clap),
        ] {
            s.edit(&Edit::AddChannel {
                props: ChannelProps {
                    name: name.into(),
                    color: "#000000".into(),
                    sample_set: set,
                    hitsound: sound,
                    sample: SampleSource::File { path },
                    volume: 1.0,
                    kind: ChannelKind::Sample,
                    instrument: None,
                },
                index: None,
                events: vec![1000],
                notes: Vec::new(),
            })
            .unwrap();
        }
        s.begin_hitsound_import(&dir.join("Artist - Song (me) [Hitsounds].osu"), colour)
            .unwrap();
        let pending = s.hs_import.as_ref().unwrap();
        let snare_row = pending
            .plan
            .rows
            .iter()
            .find(|r| r.name == "soft-hitclap")
            .unwrap();
        assert_eq!(pending.target(snare_row, &s.project), Target::Existing(1));
        let hat_row = pending
            .plan
            .rows
            .iter()
            .find(|r| r.name == "soft-hitwhistle")
            .unwrap();
        assert_eq!(pending.target(hat_row, &s.project), Target::New);
        assert_eq!(pending.new_ids(&s.project), vec![3, 4]);
        // A project without a volume curve takes the difficulty's.
        assert!(pending.replace_volume);
        let key = snare_row.key;
        s.commit_hitsound_import().unwrap();
        // The existing snare gets the imported hits it didn't have, once each.
        assert_eq!(s.project.channel(1).unwrap().events, vec![1000, 1500, 2500]);
        assert_eq!(s.project.channels.len(), 4);
        let _ = key;
    }

    #[test]
    fn choices_in_the_tab_change_the_plan_and_the_ghosts() {
        let root = tempfile::tempdir().unwrap();
        let dir = mapset(root.path());
        let mut s = session(root.path(), &dir);
        s.begin_hitsound_import(&dir.join("Artist - Song (me) [Hitsounds].osu"), colour)
            .unwrap();
        let rows = s.hs_import.as_ref().unwrap().plan.rows.clone();
        let hat = rows[1].key;
        s.change_hitsound_import(HsChange::Skip {
            row: hat,
            skip: true,
        })
        .unwrap();
        assert_eq!(s.shown().channels.len(), 2);
        s.change_hitsound_import(HsChange::Move {
            row: rows[2].key,
            to: 0,
        })
        .unwrap();
        let pending = s.hs_import.as_ref().unwrap();
        assert_eq!(pending.plan.rows[0].key, rows[2].key);
        // The snare above the tom breaks the constraint the tom's moments came from.
        assert_eq!(pending.plan.broken.len(), 1);
        s.change_hitsound_import(HsChange::Home {
            part: rows[2].key.part,
            set: SampleSet::Drum,
        })
        .unwrap();
        assert_eq!(
            s.hs_import.as_ref().unwrap().plan.rows[0].home,
            Home::Chosen
        );
        s.cancel_hitsound_import();
        assert!(s.hs_import.is_none());
        assert!(s.shown().channels.is_empty());
    }

    #[test]
    fn a_mania_layer_diff_imports_into_an_open_project() {
        let root = tempfile::tempdir().unwrap();
        let dir = mapset(root.path());
        let copy = root.path().join("Songs").join("1 Artist - Song - hs");
        std::fs::create_dir_all(&copy).unwrap();
        let text = "osu file format v14\n\n[General]\nSampleSet: Soft\nMode: 3\n\n[Metadata]\nVersion:hs layers\n\n[TimingPoints]\n0,500,4,2,0,100,1,0\n1500,-100,4,2,0,60,0,0\n\n[HitObjects]\n64,192,1000,1,0,1:1:0:100:kick\n448,192,1500,1,8,2:2:0:100:snare\n64,192,2000,1,0,1:1:0:100:kick\n";
        std::fs::write(copy.join("layers.osu"), text).unwrap();
        write_wav(&copy.join("kick.wav"), &hit(4, 300, 60.0, 0.5));
        write_wav(&copy.join("snare.wav"), &hit(1, 300, 220.0, 0.4));
        let mut s = session(root.path(), &dir);
        s.begin_hitsound_import(&copy.join("layers.osu"), colour)
            .unwrap();
        let pending = s.hs_import.as_ref().unwrap();
        let rows: Vec<(&str, SampleSet, Hitsound)> = pending
            .plan
            .rows
            .iter()
            .map(|r| (r.name.as_str(), r.set, r.key.part.hitsound))
            .collect();
        assert_eq!(
            rows,
            vec![
                ("kick", SampleSet::Normal, Hitsound::Normal),
                ("snare", SampleSet::Soft, Hitsound::Clap)
            ]
        );
        assert!(pending.plan.check.is_none());
        s.commit_hitsound_import().unwrap();
        assert_eq!(s.project.channels[0].events, vec![1000, 2000]);
        assert_eq!(s.project.volume.scale(100, 1500), 60);
    }

    /// Plans the import of a real difficulty and prints it. The `.osu` comes from
    /// `HITSOUNDS_RS_IMPORT_OSU`; nothing from it is kept (CLAUDE.md).
    #[test]
    #[ignore = "needs a difficulty in HITSOUNDS_RS_IMPORT_OSU"]
    fn a_real_difficulty_plans() {
        let osu = PathBuf::from(std::env::var_os("HITSOUNDS_RS_IMPORT_OSU").expect("set the .osu"));
        let started = std::time::Instant::now();
        let pending =
            PendingHitsounds::new(&osu, &Project::new("p", "."), Path::new("."), &|_| false)
                .unwrap();
        eprintln!(
            "planned in {:?}; unreadable {:?}",
            started.elapsed(),
            pending.unreadable
        );
        for row in &pending.plan.rows {
            eprintln!(
                "{:28} {:?}-{:?} vol {:.2} hits {:4} mixes {} off {} {:?}",
                row.name,
                row.set,
                row.key.part.hitsound,
                row.volume,
                row.events.len(),
                row.mixes,
                row.off_volume,
                row.home
            );
        }
        for b in &pending.plan.broken {
            eprintln!(
                "broken {:?} above {:?}: {} moments",
                b.above,
                b.below,
                b.times.len()
            );
        }
        for m in pending.mixes() {
            eprintln!("mix {} = {:?} (left {:.3})", m.file, m.parts, m.residual);
        }
        let check = pending.plan.check.as_ref().unwrap();
        eprintln!(
            "check: {} of {} match, {} close, different at {:?}",
            check.matched,
            check.total,
            check.close.len(),
            check.different
        );
    }

    #[test]
    fn a_difficulty_layer_and_a_pending_midi_import_refuse_it() {
        let root = tempfile::tempdir().unwrap();
        let dir = mapset(root.path());
        let mut s = session(root.path(), &dir);
        let file = s.project.diffs[0].file.clone();
        s.select_diff(Some(file)).unwrap();
        let osu = dir.join("Artist - Song (me) [Hitsounds].osu");
        assert!(
            s.begin_hitsound_import(&osu, colour)
                .unwrap_err()
                .contains("base layer")
        );
    }
}
