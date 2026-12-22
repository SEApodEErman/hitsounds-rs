//! A MIDI import waiting in the import tab (D-101, keysounds.md §12.9). It keeps the
//! parsed file, the settings and one choice per source; the session shows the project
//! as if it were imported, so its notes play and show as ghosts, and the import is one
//! `Batch` edit when committed.

use crate::settings::{DrumSound, MidiMap, ProgramSound, program_key};
use hs_core::SampleSource;
use hs_core::midi::{
    self, Dest, ImportOutcome, ImportSettings, Mapping, Midi, MidiLink, Produced, SourceInfo,
    SourceKey, Target,
};
use hs_core::projection::Redline;
use hs_core::{Channel, ChannelId, ChannelProps, Edit, InstrumentSource, Ms, Note, Project};
use osu_format::{Hitsound, SampleSet};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The colour a channel with this id gets, from the app's palette.
pub type ColourFor = fn(ChannelId) -> &'static str;

/// What a mapping row imports into (keysounds.md §12.9).
#[derive(Debug, Clone, PartialEq)]
pub enum Choice {
    Skip,
    /// An existing channel of the right kind.
    Existing(ChannelId),
    /// A new sample channel for a drum source.
    NewSample {
        name: String,
        sample_set: SampleSet,
        hitsound: Hitsound,
        sample: SampleSource,
    },
    /// A new instrument channel; `None` until a kit or SoundFont preset is chosen.
    NewInstrument {
        name: String,
        source: Option<InstrumentSource>,
    },
}

impl Choice {
    pub fn is_new(&self) -> bool {
        matches!(self, Self::NewSample { .. } | Self::NewInstrument { .. })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub info: SourceInfo,
    pub choice: Choice,
}

/// A change made in the import tab.
#[derive(Debug, Clone, PartialEq)]
pub enum ImportChange {
    Timing(midi::Timing),
    Snap(midi::Snap),
    Grouping(f64),
    ScaleVelocity(bool),
    /// Switch a track between its instruments and one drum row per key.
    DrumTrack {
        track: u16,
        drums: bool,
    },
    Row {
        source: SourceKey,
        choice: Choice,
    },
    KeepLinked(bool),
    /// Set the offset so the first imported note lands on this time (keysounds.md §12.9).
    AlignFirstNote(f64),
}

#[derive(Debug, Clone)]
pub struct PendingImport {
    pub path: PathBuf,
    pub sha256: String,
    pub midi: Midi,
    pub settings: ImportSettings,
    pub rows: Vec<Row>,
    /// Stay linked for reload (D-104); on by default, never in a difficulty (OQ-9).
    pub keep_linked: bool,
    /// The difficulty the import lands in, or `None` for the base layer.
    pub layer: Option<String>,
    pub outcome: Result<ImportOutcome, String>,
    /// The library file each drum row's sample was copied from, so a saved mapping
    /// can use it in the next project (keysounds.md §12.9).
    pub library: BTreeMap<SourceKey, PathBuf>,
    /// The saved mapping applied, if any.
    pub map: Option<String>,
    /// The file's path as a link stores it: relative to the project folder when it is
    /// inside it (keysounds.md §12.12).
    pub stored_path: PathBuf,
    /// The link whose settings this edits (*Edit link settings*, keysounds.md §12.12):
    /// committing reloads it with these settings instead of importing from scratch.
    pub link: Option<usize>,
}

impl PendingImport {
    pub fn new(
        path: &Path,
        bytes: &[u8],
        sha256: String,
        project: &Project,
        layer: Option<String>,
    ) -> Result<Self, String> {
        // D-130: a parser panic on a damaged file is an error.
        let midi = hs_audio::catch_panic::catch("The MIDI file", || Midi::parse(bytes))?
            .map_err(|e| e.to_string())?;
        if midi.notes.is_empty() {
            return Err(format!("{} has no notes.", file_name(path)));
        }
        let settings = ImportSettings::new(project.export.grouping_leniency_ms);
        let mut pending = Self {
            path: path.to_path_buf(),
            sha256,
            midi,
            settings,
            rows: Vec::new(),
            keep_linked: layer.is_none(),
            layer,
            outcome: Ok(ImportOutcome::default()),
            library: BTreeMap::new(),
            map: None,
            stored_path: path.to_path_buf(),
            link: None,
        };
        pending.rows = pending.default_rows(project, &[]);
        Ok(pending)
    }

    pub fn file_name(&self) -> String {
        file_name(&self.path)
    }

    /// One row per source, keeping any choice already made for it. A drum source
    /// goes to an existing sample channel of the same name, else to a new one named
    /// after its GM key on the user's slot (keysounds.md §12.9); an instrument source
    /// goes to an existing instrument channel of the same name, else to a new one. In a
    /// difficulty, instrument sources are skipped: notes live on the base layer.
    fn default_rows(&self, project: &Project, keep: &[Row]) -> Vec<Row> {
        self.midi
            .sources(&self.settings.drum_tracks)
            .into_iter()
            .map(|info| {
                if let Some(old) = keep.iter().find(|r| r.info.key == info.key) {
                    return Row {
                        info,
                        choice: old.choice.clone(),
                    };
                }
                let named = |instrument: bool, extra_name: Option<&str>| {
                    project
                        .channels
                        .iter()
                        .find(|c| {
                            c.is_instrument() == instrument
                                && (c.name.eq_ignore_ascii_case(&info.name)
                                    || extra_name.is_some_and(|n| c.name.eq_ignore_ascii_case(n)))
                        })
                        .map(|c| Choice::Existing(c.id))
                };
                let choice = match info.key {
                    SourceKey::Drum { key, .. } => named(false, None).unwrap_or_else(|| {
                        let (sample_set, hitsound) = midi::gm::drum_slot(key);
                        Choice::NewSample {
                            name: info.name.clone(),
                            sample_set,
                            hitsound,
                            sample: SampleSource::SkinDefault,
                        }
                    }),
                    SourceKey::Instrument { .. } if self.layer.is_some() => Choice::Skip,
                    SourceKey::Instrument { track, program, .. } => {
                        let track_name = self
                            .midi
                            .tracks
                            .get(usize::from(track).saturating_sub(1))
                            .map(|t| t.name.trim())
                            .filter(|n| !n.is_empty());
                        let default_name = track_name.map_or_else(
                            || midi::gm::program_name(program).to_owned(),
                            str::to_owned,
                        );
                        named(true, Some(&default_name)).unwrap_or(Choice::NewInstrument {
                            name: default_name,
                            source: None,
                        })
                    }
                };
                Row { info, choice }
            })
            .collect()
    }

    /// Applies a change from the import tab.
    pub fn change(&mut self, change: ImportChange, project: &Project, lines: &[Redline]) {
        match change {
            ImportChange::Timing(timing) => self.settings.timing = timing,
            ImportChange::Snap(snap) => self.settings.snap = snap,
            ImportChange::Grouping(ms) => self.settings.grouping_leniency_ms = ms.clamp(0.0, 50.0),
            ImportChange::ScaleVelocity(on) => self.settings.scale_velocity = on,
            ImportChange::DrumTrack { track, drums } => {
                if drums {
                    self.settings.drum_tracks.insert(track);
                } else {
                    self.settings.drum_tracks.remove(&track);
                }
                let keep = std::mem::take(&mut self.rows);
                self.rows = self.default_rows(project, &keep);
            }
            ImportChange::Row { source, choice } => {
                // Notes stay on the base layer (keysounds.md §12.13): a difficulty skips
                // instruments.
                let allowed = self.layer.is_none() || source.is_drum();
                if let Some(row) = self.rows.iter_mut().find(|r| r.info.key == source)
                    && (allowed || choice == Choice::Skip)
                {
                    row.choice = choice;
                }
            }
            ImportChange::KeepLinked(on) => self.keep_linked = on && self.layer.is_none(),
            ImportChange::AlignFirstNote(at) => {
                let (mapping, _) = self.mapping(project);
                if let Ok(Some(first)) =
                    midi::first_note_ms(&self.midi, &self.settings, &mapping, lines)
                {
                    self.settings.timing.offset_ms = (at - first).round();
                }
            }
        }
    }

    /// Every row back to its default choice, as before a saved mapping was applied.
    pub fn reset_rows(&mut self, project: &Project) {
        self.rows = self.default_rows(project, &[]);
        self.library.clear();
        self.map = None;
    }

    /// The rows as a saved mapping named `name` (keysounds.md §12.9): each drum key's
    /// channel name, slot and library sample, and each program's channel name and kit or
    /// SoundFont preset. Skipped rows are left out.
    pub fn to_map(&self, name: &str, project: &Project) -> MidiMap {
        let mut map = MidiMap {
            name: name.to_owned(),
            ..MidiMap::default()
        };
        for row in &self.rows {
            match (row.info.key, &row.choice) {
                (_, Choice::Skip) => {}
                (SourceKey::Drum { key, .. }, Choice::Existing(id)) => {
                    if let Some(c) = project.channel(*id) {
                        map.drums.insert(
                            key,
                            DrumSound {
                                channel: c.name.clone(),
                                sample_set: c.sample_set,
                                hitsound: c.hitsound,
                                sample: None,
                            },
                        );
                    }
                }
                (
                    SourceKey::Drum { key, .. },
                    Choice::NewSample {
                        name,
                        sample_set,
                        hitsound,
                        ..
                    },
                ) => {
                    map.drums.insert(
                        key,
                        DrumSound {
                            channel: name.clone(),
                            sample_set: *sample_set,
                            hitsound: *hitsound,
                            sample: self.library.get(&row.info.key).cloned(),
                        },
                    );
                }
                (SourceKey::Instrument { bank, program, .. }, Choice::Existing(id)) => {
                    if let Some(c) = project.channel(*id) {
                        map.programs.insert(
                            program_key(bank, program),
                            ProgramSound {
                                channel: c.name.clone(),
                                kit: None,
                                soundfont: None,
                            },
                        );
                    }
                }
                (
                    SourceKey::Instrument { bank, program, .. },
                    Choice::NewInstrument { name, source },
                ) => {
                    let (kit, soundfont) = match source {
                        Some(InstrumentSource::Kit(kit)) => (Some(kit.library_path.clone()), None),
                        Some(InstrumentSource::SoundFont(sf)) => {
                            (None, Some((sf.path.clone(), sf.bank, sf.preset)))
                        }
                        None => (None, None),
                    };
                    map.programs.insert(
                        program_key(bank, program),
                        ProgramSound {
                            channel: name.clone(),
                            kit,
                            soundfont,
                        },
                    );
                }
                _ => {}
            }
        }
        map
    }

    /// A new sample channel for a drum row playing `sample`, keeping the name and slot
    /// the row already has for a new channel (keysounds.md §12.9: drop a Browser sample
    /// on a row).
    pub fn with_sample(&self, source: SourceKey, sample: SampleSource) -> Option<Choice> {
        let row = self.rows.iter().find(|r| r.info.key == source)?;
        let SourceKey::Drum { key, .. } = source else {
            return None;
        };
        Some(match &row.choice {
            Choice::NewSample {
                name,
                sample_set,
                hitsound,
                ..
            } => Choice::NewSample {
                name: name.clone(),
                sample_set: *sample_set,
                hitsound: *hitsound,
                sample,
            },
            _ => {
                let (sample_set, hitsound) = midi::gm::drum_slot(key);
                Choice::NewSample {
                    name: row.info.name.clone(),
                    sample_set,
                    hitsound,
                    sample,
                }
            }
        })
    }

    /// A new instrument channel for an instrument row sounding with `source` (a kit
    /// dropped on the row, or a SoundFont preset), keeping the row's name.
    pub fn with_instrument(&self, source: SourceKey, sound: InstrumentSource) -> Option<Choice> {
        let row = self.rows.iter().find(|r| r.info.key == source)?;
        if source.is_drum() || self.layer.is_some() {
            return None;
        }
        let name = match &row.choice {
            Choice::NewInstrument { name, .. } => name.clone(),
            _ => row.info.name.clone(),
        };
        Some(Choice::NewInstrument {
            name,
            source: Some(sound),
        })
    }

    /// The mapping for [`midi::import`], and the destinations in rack order after the
    /// import: existing channels, then the new ones in row order.
    pub fn mapping(&self, project: &Project) -> (BTreeMap<SourceKey, Target>, Vec<Dest>) {
        let mut mapping = BTreeMap::new();
        let mut new = 0;
        for row in &self.rows {
            let target = match &row.choice {
                Choice::Skip => Target::Skip,
                // A drum source needs a sample channel, an instrument an instrument one.
                Choice::Existing(id)
                    if project
                        .channel(*id)
                        .is_some_and(|c| c.is_instrument() != row.info.key.is_drum()) =>
                {
                    Target::Channel(*id)
                }
                Choice::Existing(_) => Target::Skip,
                Choice::NewSample { .. } | Choice::NewInstrument { .. } => {
                    new += 1;
                    Target::New(new - 1)
                }
            };
            mapping.insert(row.info.key, target);
        }
        let priority = project
            .channels
            .iter()
            .map(|c| Dest::Channel(c.id))
            .chain((0..new).map(Dest::New))
            .collect();
        (mapping, priority)
    }

    /// Re-runs the import against the current project and red lines.
    pub fn run(&mut self, project: &Project, lines: &[Redline], song_ms: f64) {
        let (mapping, priority) = self.mapping(project);
        self.outcome = midi::import(
            &self.midi,
            &self.settings,
            &mapping,
            &priority,
            lines,
            song_ms,
        )
        .map_err(|e| e.to_string());
    }

    /// The new channels in row order.
    fn new_rows(&self) -> impl Iterator<Item = &Choice> {
        self.rows.iter().map(|r| &r.choice).filter(|c| c.is_new())
    }

    /// The ids new channels get when the import's edit is applied to `project`.
    pub fn new_ids(&self, project: &Project) -> Vec<ChannelId> {
        let first = project.next_channel_id;
        (0..self.new_rows().count())
            .map(|i| first + i as ChannelId)
            .collect()
    }

    /// Where each item lands, by channel id in `project` after the import.
    pub fn placed(&self, project: &Project) -> Vec<(ChannelId, Ms, Option<Note>, bool)> {
        let ids = self.new_ids(project);
        let Ok(outcome) = &self.outcome else {
            return Vec::new();
        };
        outcome
            .items
            .iter()
            .filter_map(|item| {
                let id = match item.dest {
                    Dest::Channel(id) => id,
                    Dest::New(n) => *ids.get(n)?,
                };
                Some((id, item.time, item.note, item.grouped))
            })
            .collect()
    }

    /// The link this import leaves behind (D-104): its settings, the mapping by channel
    /// id after the import, and what it produced.
    pub fn to_link(&self, project: &Project) -> MidiLink {
        let ids = self.new_ids(project);
        let (mapping, _) = self.mapping(project);
        let mapping = self
            .rows
            .iter()
            .map(|row| Mapping {
                source: row.info.key,
                target: match mapping.get(&row.info.key) {
                    Some(Target::Channel(id)) => Some(*id),
                    Some(Target::New(n)) => ids.get(*n).copied(),
                    _ => None,
                },
            })
            .collect();
        let produced = self
            .placed(project)
            .into_iter()
            .map(|(id, time, note, _)| match note {
                Some(note) => Produced::from_note(id, &note),
                None => Produced::Hit(id, time),
            })
            .collect();
        MidiLink {
            path: self.stored_path.clone(),
            sha256: self.sha256.clone(),
            settings: self.settings.clone(),
            mapping,
            produced,
        }
    }

    /// Starts from a stored link (*Edit link settings*, keysounds.md §12.12): its
    /// settings, and its mapping where the channels still exist. Sources the link doesn't
    /// know keep their defaults.
    pub fn restore_link(&mut self, project: &Project, link: &MidiLink, index: usize) {
        self.settings = link.settings.clone();
        self.rows = self.default_rows(project, &[]);
        for row in &mut self.rows {
            if let Some(m) = link.mapping.iter().find(|m| m.source == row.info.key) {
                row.choice = match m.target {
                    Some(id)
                        if project
                            .channel(id)
                            .is_some_and(|c| c.is_instrument() != row.info.key.is_drum()) =>
                    {
                        Choice::Existing(id)
                    }
                    _ => Choice::Skip,
                };
            }
        }
        self.link = Some(index);
        self.keep_linked = true;
        self.stored_path = link.path.clone();
    }

    fn new_channel(choice: &Choice, id: ChannelId, colour: ColourFor) -> Option<Channel> {
        let mut channel = match choice {
            Choice::NewSample {
                name,
                sample_set,
                hitsound,
                sample,
            } => {
                let mut c = Channel::new(id, name.clone(), *sample_set, *hitsound);
                c.sample = sample.clone();
                c
            }
            Choice::NewInstrument { name, source } => {
                Channel::instrument(id, name.clone(), source.clone())
            }
            _ => return None,
        };
        channel.color = colour(id).to_owned();
        Some(channel)
    }

    /// Edit link settings as one edit: the new channels, then only what changed since
    /// the link's last import (keysounds.md §12.12), and the link with its new settings.
    fn reload_edit(&self, project: &Project, colour: ColourFor, index: usize) -> Option<Edit> {
        let old = project.midi_links.get(index)?;
        let mut base = project.clone();
        let mut edits = Vec::new();
        for (choice, id) in self.new_rows().zip(self.new_ids(project)) {
            let channel = Self::new_channel(choice, id, colour)?;
            let add = Edit::AddChannel {
                props: ChannelProps::from(&channel),
                index: None,
                events: Vec::new(),
                notes: Vec::new(),
            };
            base.apply(&add).ok()?;
            edits.push(add);
        }
        let link = self.to_link(project);
        edits.extend(midi::reload(&base, &old.produced, &link.produced).edits);
        edits.push(Edit::SetMidiLink {
            index: Some(index),
            link: Some(MidiLink {
                path: old.path.clone(),
                ..link
            }),
        });
        Some(Edit::Batch { edits })
    }

    /// The whole import as one edit (D-101): new channels with their hits or notes,
    /// hits added to existing sample channels and notes to instrument channels, and the
    /// link when it stays linked (D-104). In a difficulty, hits become that
    /// difficulty's overrides as a paste does (D-88).
    pub fn edit(&self, project: &Project, colour: ColourFor) -> Option<Edit> {
        if let Some(index) = self.link {
            return self.reload_edit(project, colour, index);
        }
        let placed = self.placed(project);
        if placed.is_empty() {
            return None;
        }
        let diff = self.layer.clone();
        let ids = self.new_ids(project);
        let mut edits = Vec::new();
        let mut hits: Vec<(ChannelId, Ms)> = Vec::new();
        let mut notes: BTreeMap<ChannelId, Vec<Note>> = BTreeMap::new();
        for &(id, time, note, _) in &placed {
            match note {
                Some(note) => notes.entry(id).or_default().push(note),
                None => hits.push((id, time)),
            }
        }
        for (choice, &id) in self.new_rows().zip(&ids) {
            let Some(channel) = Self::new_channel(choice, id, colour) else {
                continue;
            };
            let (events, new_notes) = match (&diff, channel.is_instrument()) {
                (_, true) => (Vec::new(), notes.remove(&id).unwrap_or_default()),
                // A new channel in a difficulty starts empty on the base layer; its
                // hits are overrides like the rest (keysounds.md §12.9).
                (Some(_), false) => (Vec::new(), Vec::new()),
                (None, false) => (
                    hits.iter().filter(|h| h.0 == id).map(|h| h.1).collect(),
                    Vec::new(),
                ),
            };
            if diff.is_none() {
                hits.retain(|h| h.0 != id);
            }
            edits.push(Edit::AddChannel {
                props: ChannelProps::from(&channel),
                index: None,
                events,
                notes: new_notes,
            });
        }
        if !hits.is_empty() {
            edits.push(Edit::AddEvents { diff, events: hits });
        }
        for (channel, notes) in notes {
            edits.push(Edit::AddNotes { channel, notes });
        }
        if self.keep_linked && self.layer.is_none() {
            edits.push(Edit::SetMidiLink {
                index: None,
                link: Some(self.to_link(project)),
            });
        }
        Some(Edit::Batch { edits })
    }

    /// What the import adds, as (channel, time) moments in `project` after it.
    pub fn moments(&self, project: &Project) -> BTreeSet<(ChannelId, Ms)> {
        self.placed(project)
            .into_iter()
            .map(|(id, time, ..)| (id, time))
            .collect()
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Session;
    use midly::num::{u4, u7, u15, u28};
    use midly::{Format, Header, MetaMessage, MidiMessage, Smf, TrackEvent, TrackEventKind};
    use std::sync::Arc;

    const HARD: &str = "A - B (me) [Hard].osu";

    /// A mapset with one Hard difficulty at 120 BPM and a circle at 1000 ms.
    fn session(root: &Path) -> Session {
        let dir = root.join("1 A - B");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join(HARD),
            "osu file format v14\n\n[General]\nMode: 0\n\n[Metadata]\nVersion:Hard\n\n[TimingPoints]\n0,500,4,2,0,100,1,0\n\n[HitObjects]\n256,192,1000,1,0,0:0:0:0:\n",
        )
        .unwrap();
        Session::create(
            Arc::new(|_| {}),
            &dir.canonicalize().unwrap(),
            &root.join("p"),
            None,
        )
        .unwrap()
    }

    fn note(channel: u8, key: u8, on: bool) -> TrackEventKind<'static> {
        let (key, vel) = (u7::new(key), u7::new(if on { 100 } else { 0 }));
        TrackEventKind::Midi {
            channel: u4::new(channel - 1),
            message: if on {
                MidiMessage::NoteOn { key, vel }
            } else {
                MidiMessage::NoteOff { key, vel }
            },
        }
    }

    /// Writes a MIDI file with drum hits (time, key) on channel 10 and piano notes
    /// (time, key, length) on channel 1. One tick is one ms (500 per quarter at 120 BPM).
    fn write_mid(path: &Path, drums: &[(u32, u8)], piano: &[(u32, u8, u32)]) {
        let track = |mut list: Vec<(u32, TrackEventKind<'static>)>| -> Vec<TrackEvent<'static>> {
            list.sort_by_key(|e| e.0);
            let mut now = 0;
            let mut track: Vec<_> = list
                .into_iter()
                .map(|(at, kind)| {
                    let delta = at - now;
                    now = at;
                    TrackEvent {
                        delta: u28::new(delta),
                        kind,
                    }
                })
                .collect();
            track.push(TrackEvent {
                delta: u28::new(0),
                kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
            });
            track
        };
        let drums = track(
            drums
                .iter()
                .flat_map(|&(t, k)| [(t, note(10, k, true)), (t + 10, note(10, k, false))])
                .collect(),
        );
        let piano = track(
            piano
                .iter()
                .flat_map(|&(t, k, len)| [(t, note(1, k, true)), (t + len, note(1, k, false))])
                .collect(),
        );
        let smf = Smf {
            header: Header::new(Format::Parallel, midly::Timing::Metrical(u15::new(500))),
            tracks: vec![drums, piano],
        };
        let mut bytes = Vec::new();
        smf.write_std(&mut bytes).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    /// Kicks at 1000 and 1500 ms on channel 10, and a piano chord on channel 1 rolled
    /// over 1000 and 1006 ms, 200 ms long.
    fn song_mid(root: &Path) -> PathBuf {
        let path = root.join("song.mid");
        write_mid(
            &path,
            &[(1000, 36), (1500, 36)],
            &[(1000, 60, 200), (1006, 64, 200)],
        );
        path
    }

    fn colour(_: ChannelId) -> &'static str {
        "#4dd6c8"
    }

    #[test]
    fn an_import_shows_and_plays_before_it_commits_as_one_undo_step() {
        let root = tempfile::tempdir().unwrap();
        let mut s = session(root.path());
        let mid = song_mid(root.path());
        s.begin_import(&mid, colour).unwrap();
        let pending = s.import.as_ref().unwrap();
        let choices: Vec<_> = pending.rows.iter().map(|r| r.choice.clone()).collect();
        assert_eq!(
            choices,
            [
                Choice::NewSample {
                    name: "Bass Drum".into(),
                    sample_set: SampleSet::Normal,
                    hitsound: Hitsound::Normal,
                    sample: SampleSource::SkinDefault,
                },
                Choice::NewInstrument {
                    name: "Acoustic Grand Piano".into(),
                    source: None
                },
            ]
        );
        // Nothing is in the project yet, but the shown project has both channels, and
        // the chord is grouped onto the kick's time.
        assert!(s.project.channels.is_empty());
        let shown = s.shown();
        assert_eq!(shown.channels.len(), 2);
        assert_eq!(shown.channels[0].events, [1000, 1500]);
        assert_eq!(shown.channels[1].events, [1000]);
        assert_eq!(
            s.import_status.on_no_object,
            Some(("Hard".into(), 1)),
            "the kick at 1500 has no circle"
        );

        // Nudging the offset moves everything, then aligning puts the first note back.
        s.change_import(ImportChange::Timing(midi::Timing {
            offset_ms: 50.0,
            ..midi::Timing::default()
        }))
        .unwrap();
        assert_eq!(
            s.shown().channels[0].events,
            [1050, 1550],
            "no tick within 5 ms"
        );
        s.change_import(ImportChange::AlignFirstNote(1000.0))
            .unwrap();
        assert_eq!(s.shown().channels[0].events, [1000, 1500]);
        assert_eq!(s.import.as_ref().unwrap().settings.timing.offset_ms, 0.0);

        // The pending channels can't be edited before the import.
        let err = s.edit(&Edit::RemoveChannel { id: 1 }).unwrap_err();
        assert!(err.contains("MIDI import"), "{err}");

        let added = s.commit_import().unwrap();
        assert_eq!(added, [(1, 1000), (1, 1500), (2, 1000)]);
        assert!(s.import.is_none());
        assert_eq!(s.project.channels.len(), 2);
        let notes: Vec<_> = s.project.channels[1]
            .notes
            .iter()
            .map(|n| (n.time, n.key, n.length))
            .collect();
        assert_eq!(
            notes,
            [(1000, 60, 200), (1000, 64, 206)],
            "the rolled note keeps its end"
        );
        s.step_history(false);
        assert!(
            s.project.channels.is_empty(),
            "one undo takes the whole import back"
        );
    }

    #[test]
    fn cancelling_leaves_the_project_and_a_difficulty_import_is_drums_as_overrides() {
        let root = tempfile::tempdir().unwrap();
        let mut s = session(root.path());
        let mid = song_mid(root.path());
        s.begin_import(&mid, colour).unwrap();
        s.cancel_import();
        assert!(s.import.is_none() && s.shown().channels.is_empty());

        s.select_diff(Some(HARD.into())).unwrap();
        s.begin_import(&mid, colour).unwrap();
        let pending = s.import.as_ref().unwrap();
        assert!(
            !pending.keep_linked,
            "imports into a difficulty are one-off (OQ-9)"
        );
        assert_eq!(
            pending.rows[1].choice,
            Choice::Skip,
            "notes stay on the base layer"
        );
        // An instrument can't be picked in a difficulty.
        let piano = pending.rows[1].info.key;
        s.change_import(ImportChange::Row {
            source: piano,
            choice: Choice::NewInstrument {
                name: "Piano".into(),
                source: None,
            },
        })
        .unwrap();
        assert_eq!(s.import.as_ref().unwrap().rows[1].choice, Choice::Skip);
        s.commit_import().unwrap();
        let kick = &s.project.channels[0];
        assert!(
            kick.events.is_empty(),
            "the new channel is empty on the base layer"
        );
        let hard = s.project.diff(HARD).unwrap();
        let events = hard.apply_overrides(s.project.base_events());
        assert_eq!(events, [(1, 1000), (1, 1500)]);
    }

    #[test]
    fn a_saved_mapping_carries_samples_and_names_to_the_next_import() {
        let root = tempfile::tempdir().unwrap();
        let mut s = session(root.path());
        let mid = song_mid(root.path());
        let library = root.path().join("lib");
        std::fs::create_dir_all(&library).unwrap();
        let kick_wav = library.join("kick.wav");
        let audio = hs_audio::AudioBuffer {
            sample_rate: 44_100,
            channels: 1,
            samples: vec![0.5; 2205],
        };
        std::fs::write(&kick_wav, hs_export::wav::encode_pcm16(&audio)).unwrap();
        s.begin_import(&mid, colour).unwrap();
        let rows: Vec<SourceKey> = s
            .import
            .as_ref()
            .unwrap()
            .rows
            .iter()
            .map(|r| r.info.key)
            .collect();
        let (kick, piano) = (rows[0], rows[1]);
        s.import_sample(kick, &kick_wav).unwrap();
        s.change_import(ImportChange::Row {
            source: piano,
            choice: Choice::NewInstrument {
                name: "Keys".into(),
                source: None,
            },
        })
        .unwrap();
        let map = s.import.as_ref().unwrap().to_map("Band", &s.project);
        assert_eq!(map.drums[&36].channel, "Bass Drum");
        assert_eq!(map.drums[&36].sample.as_deref(), Some(kick_wav.as_path()));
        assert_eq!(map.programs["0:0"].channel, "Keys");
        s.cancel_import();

        // The next import starts from the map: the kick plays the library sample again.
        s.begin_import(&mid, colour).unwrap();
        let problems = s.apply_midi_map(&map, &|_| None).unwrap();
        assert!(problems.is_empty(), "{problems:?}");
        let pending = s.import.as_ref().unwrap();
        assert_eq!(pending.map.as_deref(), Some("Band"));
        assert!(matches!(
            &pending.rows[0].choice,
            Choice::NewSample {
                sample: SampleSource::File { .. },
                ..
            }
        ));
        assert_eq!(
            pending.rows[1].choice,
            Choice::NewInstrument {
                name: "Keys".into(),
                source: None
            }
        );
        assert_eq!(pending.library.get(&kick), Some(&kick_wav));
        s.commit_import().unwrap();

        // Now a channel of that name exists, so the map uses it.
        s.begin_import(&mid, colour).unwrap();
        s.apply_midi_map(&map, &|_| None).unwrap();
        let rows = &s.import.as_ref().unwrap().rows;
        assert_eq!(rows[0].choice, Choice::Existing(1));
        assert_eq!(rows[1].choice, Choice::Existing(2));
        // Clearing the map puts the defaults back; default-named channels still match by
        // name.
        s.clear_midi_map().unwrap();
        let pending = s.import.as_ref().unwrap();
        assert!(pending.map.is_none());
        assert_eq!(pending.rows[0].choice, Choice::Existing(1));

        // An instrument channel with the default program name matches too.
        s.cancel_import();
        s.project.add_channel(hs_core::Channel::instrument(
            0,
            "Acoustic Grand Piano",
            None,
        ));
        s.begin_import(&mid, colour).unwrap();
        assert_eq!(
            s.import.as_ref().unwrap().rows[1].choice,
            Choice::Existing(3)
        );
    }

    #[test]
    fn a_linked_file_reloads_only_what_changed_and_leaves_user_edits_alone() {
        let root = tempfile::tempdir().unwrap();
        let mut s = session(root.path());
        let mid = song_mid(root.path());
        s.begin_import(&mid, colour).unwrap();
        s.commit_import().unwrap();
        assert_eq!(
            s.project.midi_links.len(),
            1,
            "imports stay linked by default"
        );
        let link = &s.project.midi_links[0];
        assert_eq!(
            link.path, mid,
            "outside the project folder the path is absolute"
        );
        assert_eq!(link.produced.len(), 4);
        assert!(s.check_links().is_empty(), "an unchanged file is ignored");

        // In the app the user deletes the kick at 1500 and turns the 64 down.
        s.edit(&Edit::RemoveEvents {
            diff: None,
            events: vec![(1, 1500)],
        })
        .unwrap();
        s.edit(&Edit::SetNoteVolumes {
            channel: 2,
            notes: vec![((1000, 64), 0.2)],
        })
        .unwrap();
        // In the DAW: a kick at 2000, a clap (a new sound), the 64 longer, 60 gone.
        write_mid(
            &mid,
            &[(1000, 36), (1500, 36), (2000, 36), (2000, 39)],
            &[(1006, 64, 400)],
        );
        let reports = s.check_links();
        assert_eq!(reports.len(), 1);
        let r = &reports[0];
        assert_eq!(
            (r.added, r.removed, r.changed, r.kept, r.new_sources),
            (1, 1, 0, 1, 1)
        );
        let before = s.project.clone();
        s.reload_link(0).unwrap();
        assert_eq!(
            s.project.channels[0].events,
            [1000, 2000],
            "the deleted kick stays deleted"
        );
        let notes: Vec<_> = s.project.channels[1]
            .notes
            .iter()
            .map(|n| (n.time, n.key, n.length))
            .collect();
        assert_eq!(
            notes,
            [(1000, 64, 206)],
            "the turned-down note keeps the user's values"
        );
        assert!(s.check_links().is_empty(), "the link has the new hash");
        s.step_history(false);
        assert_eq!(s.project, before, "one undo takes the reload back");

        // A deleted target channel is skipped; a missing file is a warning, not an error.
        s.edit(&Edit::RemoveChannel { id: 1 }).unwrap();
        assert_eq!(s.check_links()[0].missing, 2, "both kicks it had imported");
        std::fs::remove_file(&mid).unwrap();
        assert!(s.check_links().is_empty());
        assert!(
            s.workspace()
                .warnings
                .iter()
                .any(|w| w.contains("song.mid is missing"))
        );
        s.unlink(0).unwrap();
        assert!(s.project.midi_links.is_empty());
        assert_eq!(
            s.project.channels.len(),
            1,
            "unlinking keeps what was imported"
        );
    }

    #[test]
    fn edit_link_settings_reloads_with_the_new_settings() {
        let root = tempfile::tempdir().unwrap();
        let mut s = session(root.path());
        // Inside the project folder the link stores a relative path.
        let mid = s.file().parent().unwrap().join("song.mid");
        write_mid(&mid, &[(1000, 36), (1500, 36)], &[]);
        s.begin_import(&mid, colour).unwrap();
        s.commit_import().unwrap();
        assert_eq!(s.project.midi_links[0].path, Path::new("song.mid"));
        s.edit_link(0, colour).unwrap();
        let pending = s.import.as_ref().unwrap();
        assert_eq!(pending.link, Some(0));
        assert_eq!(pending.rows[0].choice, Choice::Existing(1));
        s.change_import(ImportChange::Timing(midi::Timing {
            offset_ms: 50.0,
            ..midi::Timing::default()
        }))
        .unwrap();
        assert_eq!(
            s.shown().channels[0].events,
            [1050, 1550],
            "the shown project has the reload"
        );
        s.commit_import().unwrap();
        assert_eq!(s.project.channels.len(), 1, "no new channel");
        assert_eq!(s.project.channels[0].events, [1050, 1550]);
        assert_eq!(s.project.midi_links[0].settings.timing.offset_ms, 50.0);
        assert_eq!(s.project.midi_links.len(), 1, "the same link, updated");
    }
}
