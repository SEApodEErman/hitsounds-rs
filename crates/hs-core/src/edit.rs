//! Project edits and undo history.
//!
//! The UI never mutates a project directly: it sends an [`Edit`], the core applies it
//! and the UI reads the result (docs/architecture.md, "Editing"). Keeping edits
//! as data makes them testable here and gives undo/redo one place to live.

use crate::channel::ROW_HEIGHTS;
use crate::diff::{Override, TickPolicy};
use crate::instrument::{ChannelKind, InstrumentSource, Note, NoteKey};
use crate::mute::SliderEndMute;
use crate::project::{ExportSettings, StemOrigin};
use crate::{Channel, ChannelId, Ms, Project, SampleSource, VolumeEnvelope, VolumePoint};
use osu_format::{Hitsound, SampleSet};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum EditError {
    #[error("channel {0} does not exist")]
    NoChannel(ChannelId),
    #[error("difficulty {0:?} is not part of this project")]
    NoDiff(String),
    #[error("a channel needs a concrete sample set (normal, soft or drum)")]
    AutoSampleSet,
    #[error("override {0} does not exist")]
    NoOverride(usize),
    #[error("the move exceeds the supported range of event times")]
    TimeOverflow,
    #[error("the move puts events outside the channel list")]
    ChannelOutOfRange,
    #[error("channel {0} is not an instrument channel")]
    NotInstrument(ChannelId),
    #[error("a moment has no pitch: add notes to channel {0} in the piano roll")]
    InstrumentMoment(ChannelId),
    #[error("instrument moments and sample hits can't move between the two kinds of channel")]
    KindMismatch,
    #[error("a channel's kind can't change")]
    KindChange,
    #[error("an instrument channel can't be a fallback: a fallback has no pitch")]
    InstrumentFallback,
    #[error(
        "instrument channels are edited on the base layer; a difficulty can only remove a moment"
    )]
    InstrumentOverride,
    #[error("channel {channel} has no note at {time} ms on key {key}")]
    NoNote {
        channel: ChannelId,
        time: Ms,
        key: u8,
    },
    #[error("the move puts notes outside MIDI keys 0–127")]
    KeyOutOfRange,
    #[error("MIDI link {0} does not exist")]
    NoLink(usize),
    #[error("channel group {0} does not exist")]
    NoGroup(crate::GroupId),
    #[error("a group needs at least one channel")]
    EmptyGroup,
    #[error("pattern {0} does not exist")]
    NoPattern(crate::PatternId),
    #[error("clip {0} does not exist")]
    NoClip(crate::ClipId),
}

/// The editable properties of a channel (everything except its id, events and notes).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChannelProps {
    pub name: String,
    pub color: String,
    pub sample_set: SampleSet,
    pub hitsound: Hitsound,
    pub sample: SampleSource,
    pub volume: f32,
    /// Sample shaping (D-203), normalized when applied.
    #[serde(default)]
    pub sample_fx: crate::SampleFx,
    /// What the channel does when it shares a moment with a higher one (D-178).
    #[serde(default)]
    pub stacked: crate::Stacked,
    /// Set when the channel is added; [`Edit::SetChannel`] can't change it (D-96).
    #[serde(default)]
    pub kind: ChannelKind,
    /// An instrument channel's source. Replacing it keeps the notes (a kit swap, D-99).
    #[serde(default)]
    pub instrument: Option<InstrumentSource>,
}

impl From<&Channel> for ChannelProps {
    fn from(channel: &Channel) -> Self {
        Self {
            name: channel.name.clone(),
            color: channel.color.clone(),
            sample_set: channel.sample_set,
            hitsound: channel.hitsound,
            sample: channel.sample.clone(),
            volume: channel.volume,
            sample_fx: channel.sample_fx,
            stacked: channel.stacked,
            kind: channel.kind,
            instrument: channel.instrument.clone(),
        }
    }
}

/// The editable settings of a difficulty profile (everything except its overrides).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiffProps {
    pub enabled: bool,
    pub match_leniency_ms: f64,
    pub fallback: crate::FallbackTarget,
    pub tick_policy: TickPolicy,
    pub slider_end_mute: Option<SliderEndMute>,
}

impl From<&crate::DiffProfile> for DiffProps {
    fn from(profile: &crate::DiffProfile) -> Self {
        Self {
            enabled: profile.enabled,
            match_leniency_ms: profile.match_leniency_ms,
            fallback: profile.fallback,
            tick_policy: profile.tick_policy,
            slider_end_mute: profile.slider_end_mute.clone(),
        }
    }
}

/// One user action. `diff: None` edits the base layer; `diff: Some(file)` edits that
/// difficulty only, through overrides (D-17).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Edit {
    AddChannel {
        props: ChannelProps,
        /// Position in the priority order; `None` appends.
        #[serde(default)]
        index: Option<usize>,
        /// A sample channel's events. An instrument channel takes its moments from
        /// `notes` instead.
        #[serde(default)]
        events: Vec<Ms>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        notes: Vec<Note>,
    },
    SetChannel {
        id: ChannelId,
        props: ChannelProps,
    },
    /// Monitoring only (D-14a): never undoable, never affects export.
    SetMonitor {
        id: ChannelId,
        muted: bool,
        solo: bool,
    },
    RemoveChannel {
        id: ChannelId,
    },
    /// Sets a channel's row height in the editor (D-176), `None` for the default row.
    /// Layout only, like monitoring: never undoable and never affects export.
    SetRowHeight {
        id: ChannelId,
        height: Option<u16>,
    },
    /// Moves a channel to position `to` in the priority order (D-09). It joins a group
    /// it lands inside and leaves one none of whose members it is next to (D-177).
    MoveChannel {
        id: ChannelId,
        to: usize,
    },
    /// Makes a group of `channels`, gathered under the highest of them (D-177).
    AddGroup {
        name: String,
        channels: Vec<ChannelId>,
    },
    RenameGroup {
        id: crate::GroupId,
        name: String,
    },
    /// Folds or unfolds a group's rows. Layout only: never undoable (D-177).
    FoldGroup {
        id: crate::GroupId,
        folded: bool,
    },
    /// Ungroups: the channels stay where they are, out of any group.
    RemoveGroup {
        id: crate::GroupId,
    },
    /// Puts a channel at the end of a group's run, or takes it out to just below it.
    SetChannelGroup {
        channel: ChannelId,
        group: Option<crate::GroupId>,
    },
    /// Moves a group's whole run to start at `to` of the order without its members.
    MoveGroup {
        id: crate::GroupId,
        to: usize,
    },
    AddEvents {
        #[serde(default)]
        diff: Option<String>,
        events: Vec<(ChannelId, Ms)>,
    },
    RemoveEvents {
        #[serde(default)]
        diff: Option<String>,
        events: Vec<(ChannelId, Ms)>,
    },
    /// Shifts `events` by `delta` ms and `rows` channels down the priority order
    /// (negative = up), e.g. to fix events placed on the wrong channel.
    MoveEvents {
        #[serde(default)]
        diff: Option<String>,
        events: Vec<(ChannelId, Ms)>,
        delta: Ms,
        #[serde(default)]
        rows: i32,
    },
    /// Sets what objects no event lands on play (D-18, D-202). Format 4 journals wrote
    /// a channel id or `null` here, which still read.
    SetFallback {
        channel: crate::FallbackTarget,
    },
    SetDiff {
        file: String,
        props: DiffProps,
    },
    /// Drops a difficulty and its rules from the project, for a `.osu` file that left
    /// the mapset (D-173). A file still in the mapset comes back on the next refresh.
    RemoveDiff {
        file: String,
    },
    AddOverride {
        file: String,
        value: Override,
    },
    RemoveOverride {
        file: String,
        index: usize,
    },
    SetExport {
        export: ExportSettings,
    },
    /// Sets or clears the stem. `origin` is `None` for an imported stem (D-73).
    SetStem {
        path: Option<PathBuf>,
        #[serde(default)]
        origin: Option<StemOrigin>,
    },
    /// Chooses which difficulty's `AudioFilename` and redlines serve as the project's
    /// reference when a mapset has multiple song audio files.
    SetReferenceDiff {
        file: Option<String>,
    },
    /// Replaces a volume envelope (D-44). `diff: None` sets the base envelope (`None`
    /// points = empty). On a diff, `Some` sets its override and `None` removes it.
    SetVolume {
        #[serde(default)]
        diff: Option<String>,
        points: Option<Vec<VolumePoint>>,
    },
    /// Adds notes to an instrument channel on the base layer (D-96). A note on the
    /// time and key of an existing one replaces it.
    AddNotes {
        channel: ChannelId,
        notes: Vec<Note>,
    },
    /// Removes notes by identity; notes that aren't there are ignored.
    RemoveNotes {
        channel: ChannelId,
        notes: Vec<NoteKey>,
    },
    /// Shifts notes by `delta` ms and `keys` semitones. A moved note replaces any
    /// note it lands on.
    MoveNotes {
        channel: ChannelId,
        notes: Vec<NoteKey>,
        delta: Ms,
        #[serde(default)]
        keys: i32,
    },
    /// Sets the lengths of notes (at least 1 ms).
    ResizeNotes {
        channel: ChannelId,
        notes: Vec<(NoteKey, Ms)>,
    },
    /// Sets the hit volumes of notes, linear 0–1 (D-98).
    SetNoteVolumes {
        channel: ChannelId,
        notes: Vec<(NoteKey, f32)>,
    },
    /// Adds a MIDI link (`index` `None`), replaces one, or removes it (`link` `None`),
    /// so an import, a reload and Unlink are each one undo step (D-104).
    SetMidiLink {
        index: Option<usize>,
        link: Option<crate::midi::MidiLink>,
    },
    /// Adds or replaces a pattern and lays `clips` of it (D-181), each with the hits
    /// [`crate::Pattern::lay`] gave it: a clip that exists takes its old hits back out
    /// first. Editing a pattern sends every clip of it, so all of them follow. Id 0 (a
    /// pattern's, a clip's, or a clip's pattern) asks for a new id.
    PutPattern {
        pattern: crate::Pattern,
        clips: Vec<crate::Clip>,
    },
    /// Removes a clip. Its hits go with it, or stay as ordinary hits (`keep_hits`,
    /// *Unlink*).
    RemoveClip {
        id: crate::ClipId,
        #[serde(default)]
        keep_hits: bool,
    },
    /// Removes a pattern with its clips and their hits.
    RemovePattern {
        id: crate::PatternId,
    },
    /// Replaces a channel's level curve (D-179); no points removes it.
    SetLevel {
        channel: ChannelId,
        points: Vec<VolumePoint>,
    },
    /// Several edits as one undo step (paste, import).
    Batch {
        edits: Vec<Edit>,
    },
}

impl Edit {
    /// Monitoring edits are not recorded in the undo history.
    pub fn undoable(&self) -> bool {
        match self {
            Edit::SetMonitor { .. } | Edit::SetRowHeight { .. } | Edit::FoldGroup { .. } => false,
            Edit::Batch { edits } => edits.iter().any(Edit::undoable),
            _ => true,
        }
    }
}

fn apply_props(channel: &mut Channel, props: &ChannelProps) -> Result<(), EditError> {
    if props.sample_set == SampleSet::Auto {
        return Err(EditError::AutoSampleSet);
    }
    channel.name = props.name.clone();
    channel.color = props.color.clone();
    channel.sample_set = props.sample_set;
    channel.hitsound = props.hitsound;
    channel.sample = props.sample.clone();
    channel.volume = if props.volume.is_finite() {
        props.volume.clamp(0.0, 1.0)
    } else {
        channel.volume
    };
    channel.stacked = props.stacked;
    if channel.is_instrument() {
        channel.instrument = props.instrument.clone();
    } else {
        channel.sample_fx = props.sample_fx.normalized(); // D-203
    }
    Ok(())
}

impl Project {
    /// Applies one edit. On error the project is left unchanged.
    pub fn apply(&mut self, edit: &Edit) -> Result<(), EditError> {
        let mut next = self.clone();
        next.apply_in_place(edit)?;
        next.tidy_groups();
        next.tidy_clips();
        next.drop_removals_of_deleted_hits(self);
        debug_assert!(
            next.channels.iter().all(Channel::moments_in_sync),
            "an edit broke the events invariant (D-96): {edit:?}"
        );
        *self = next;
        Ok(())
    }

    fn has_base_event(&self, (id, time): (ChannelId, Ms)) -> bool {
        self.channel(id)
            .is_some_and(|c| c.events.binary_search(&time).is_ok())
    }

    /// A difficulty's removal of a base hit follows the hit when it moves (D-119). Where
    /// the hit lands on a hit the difficulty already plays (a base hit that stays, one of
    /// its own, or another moved hit it doesn't hide), it keeps playing that one and the
    /// removal goes. Each removal is rewritten in place, so the order of overrides holds.
    /// Where part of a hit `stays` (notes left behind in a chord, D-120), the removal also
    /// stays and the landing one is added after it, so both parts stay hidden.
    fn carry_removals(
        &mut self,
        from: &[(ChannelId, Ms)],
        to: &[(ChannelId, Ms)],
        on_kept: &[bool],
        stays: &[bool],
    ) {
        for d in &mut self.diffs {
            let hidden: Vec<bool> = from
                .iter()
                .map(|&(channel, time)| {
                    d.overrides
                        .contains(&Override::RemoveEvent { channel, time })
                })
                .collect();
            if !hidden.contains(&true) {
                continue;
            }
            let landing: Vec<Option<Override>> = to
                .iter()
                .enumerate()
                .map(|(i, &(channel, time))| {
                    let played = on_kept[i]
                        || d.overrides.contains(&Override::AddEvent { channel, time })
                        || to
                            .iter()
                            .zip(&hidden)
                            .any(|(&hit, &h)| !h && hit == (channel, time));
                    (!played).then_some(Override::RemoveEvent { channel, time })
                })
                .collect();
            let mut seen = Vec::new();
            let mut overrides = Vec::with_capacity(d.overrides.len());
            for o in std::mem::take(&mut d.overrides) {
                let new: Vec<Override> = match o {
                    Override::RemoveEvent { channel, time } => {
                        match from
                            .iter()
                            .zip(&hidden)
                            .position(|(&hit, &h)| h && hit == (channel, time))
                        {
                            Some(i) if stays[i] => [Some(o)]
                                .into_iter()
                                .chain([landing[i].clone()])
                                .flatten()
                                .collect(),
                            Some(i) => landing[i].clone().into_iter().collect(),
                            None => vec![o],
                        }
                    }
                    other => {
                        overrides.push(other);
                        continue;
                    }
                };
                for removal in new {
                    // Two hidden hits landing together leave one removal.
                    if !seen.contains(&removal) {
                        seen.push(removal.clone());
                        overrides.push(removal);
                    }
                }
            }
            d.overrides = overrides;
        }
    }

    /// A removal goes with the base hit it hides (D-119). Only hits this edit deleted
    /// count: a hit taken out and put back at the same time (a paste, a MIDI reload)
    /// keeps its removals, removals that were already stale are left alone, and a removed
    /// channel's removals stay inert as `RemoveChannel` explains.
    fn drop_removals_of_deleted_hits(&mut self, before: &Project) {
        let channels = &self.channels;
        for d in &mut self.diffs {
            d.overrides.retain(|o| match *o {
                Override::RemoveEvent { channel, time } => {
                    let deleted = before.has_base_event((channel, time))
                        && channels
                            .iter()
                            .find(|c| c.id == channel)
                            .is_some_and(|c| c.events.binary_search(&time).is_err());
                    !deleted
                }
                _ => true,
            });
        }
    }

    fn instrument_mut(&mut self, id: ChannelId) -> Result<&mut Channel, EditError> {
        let channel = self.channel_mut(id).ok_or(EditError::NoChannel(id))?;
        if channel.is_instrument() {
            Ok(channel)
        } else {
            Err(EditError::NotInstrument(id))
        }
    }

    fn is_instrument(&self, id: ChannelId) -> Result<bool, EditError> {
        Ok(self
            .channel(id)
            .ok_or(EditError::NoChannel(id))?
            .is_instrument())
    }

    fn check_fallback(&self, fallback: crate::FallbackTarget) -> Result<(), EditError> {
        match fallback {
            crate::FallbackTarget::Channel(id) if self.is_instrument(id)? => {
                Err(EditError::InstrumentFallback)
            }
            _ => Ok(()),
        }
    }

    fn apply_in_place(&mut self, edit: &Edit) -> Result<(), EditError> {
        match edit {
            Edit::AddChannel {
                props,
                index,
                events,
                notes,
            } => {
                let mut channel = Channel::new(0, "", SampleSet::Soft, Hitsound::Normal);
                channel.kind = props.kind;
                apply_props(&mut channel, props)?;
                if channel.is_instrument() {
                    channel.add_notes(notes.iter().copied());
                } else if !notes.is_empty() {
                    return Err(EditError::KindMismatch);
                } else {
                    for &t in events {
                        channel.add_event(t);
                    }
                }
                let id = self.add_channel(channel);
                if let Some(to) = index {
                    self.move_channel(id, *to);
                    if let Some(at) = self.priority(id) {
                        self.settle_moved_channel(at);
                    }
                }
            }
            Edit::SetChannel { id, props } => {
                let channel = self.channel_mut(*id).ok_or(EditError::NoChannel(*id))?;
                if channel.kind != props.kind {
                    return Err(EditError::KindChange);
                }
                apply_props(channel, props)?;
            }
            Edit::SetMonitor { id, muted, solo } => {
                let channel = self.channel_mut(*id).ok_or(EditError::NoChannel(*id))?;
                channel.muted = *muted;
                channel.solo = *solo;
            }
            Edit::SetRowHeight { id, height } => {
                let channel = self.channel_mut(*id).ok_or(EditError::NoChannel(*id))?;
                channel.row_height =
                    height.map(|h| h.clamp(*ROW_HEIGHTS.start(), *ROW_HEIGHTS.end()));
            }
            Edit::RemoveChannel { id } => {
                if self.channel(*id).is_none() {
                    return Err(EditError::NoChannel(*id));
                }
                self.channels.retain(|c| c.id != *id);
                // Overrides that name the channel stay: ids are never reused, so they
                // are inert, and undo brings them back to life with the channel.
                let gone = crate::FallbackTarget::Channel(*id);
                if self.fallback == gone {
                    self.fallback = crate::FallbackTarget::None;
                }
                for d in &mut self.diffs {
                    if d.fallback == gone {
                        d.fallback = crate::FallbackTarget::None;
                    }
                }
            }
            Edit::MoveChannel { id, to } => {
                if self.channel(*id).is_none() {
                    return Err(EditError::NoChannel(*id));
                }
                self.move_channel(*id, *to);
                if let Some(at) = self.priority(*id) {
                    self.settle_moved_channel(at);
                }
            }
            Edit::AddGroup { name, channels } => {
                if channels.is_empty() {
                    return Err(EditError::EmptyGroup);
                }
                for &id in channels {
                    self.channel(id).ok_or(EditError::NoChannel(id))?;
                }
                self.add_group(name, channels);
            }
            Edit::RenameGroup { id, name } => {
                self.group_mut(*id).ok_or(EditError::NoGroup(*id))?.name = name.clone();
            }
            Edit::FoldGroup { id, folded } => {
                self.group_mut(*id).ok_or(EditError::NoGroup(*id))?.folded = *folded;
            }
            Edit::RemoveGroup { id } => {
                self.group(*id).ok_or(EditError::NoGroup(*id))?;
                self.groups.retain(|g| g.id != *id);
            }
            Edit::SetChannelGroup { channel, group } => {
                self.channel(*channel)
                    .ok_or(EditError::NoChannel(*channel))?;
                if let Some(g) = group {
                    self.group(*g).ok_or(EditError::NoGroup(*g))?;
                }
                self.set_channel_group(*channel, *group);
            }
            Edit::MoveGroup { id, to } => {
                self.group(*id).ok_or(EditError::NoGroup(*id))?;
                self.move_group(*id, *to);
            }
            Edit::AddEvents { diff: None, events } => {
                for &(id, t) in events {
                    let channel = self.channel_mut(id).ok_or(EditError::NoChannel(id))?;
                    if channel.is_instrument() {
                        return Err(EditError::InstrumentMoment(id));
                    }
                    channel.add_event(t);
                }
            }
            Edit::RemoveEvents { diff: None, events } => {
                for &(id, t) in events {
                    let channel = self.channel_mut(id).ok_or(EditError::NoChannel(id))?;
                    if channel.is_instrument() {
                        // A moment goes with its notes (D-96).
                        channel.take_moments(&[t]);
                    } else {
                        channel.remove_event(t);
                    }
                }
            }
            Edit::MoveEvents {
                diff: None,
                events,
                delta,
                rows,
            } => {
                let moved = self.moved_events(events, *delta, *rows)?;
                for (&(from, _), &(to, _)) in events.iter().zip(&moved) {
                    if self.is_instrument(from)? != self.is_instrument(to)? {
                        return Err(EditError::KindMismatch);
                    }
                }
                // Hits that land on a base hit that stays where it is (D-119).
                let on_kept: Vec<bool> = moved
                    .iter()
                    .map(|&hit| self.has_base_event(hit) && !events.contains(&hit))
                    .collect();
                // Take everything first, so a moment moving onto another moved one
                // doesn't carry it along.
                let mut carried: Vec<(ChannelId, Vec<crate::Note>)> = Vec::new();
                let mut moved_samples: Vec<(ChannelId, Ms)> = Vec::new();
                for (&(id, t), &(to, dst)) in events.iter().zip(&moved) {
                    let channel = self.channel_mut(id).ok_or(EditError::NoChannel(id))?;
                    if channel.is_instrument() {
                        carried.push((to, channel.take_moments(&[t])));
                    } else if channel.remove_event(t) {
                        moved_samples.push((to, dst));
                    }
                }
                for (id, t) in moved_samples {
                    let channel = self.channel_mut(id).ok_or(EditError::NoChannel(id))?;
                    channel.add_event(t);
                }
                for (to, notes) in carried {
                    let mut shifted = Vec::with_capacity(notes.len());
                    for mut n in notes {
                        n.time = n.time.checked_add(*delta).ok_or(EditError::TimeOverflow)?;
                        shifted.push(n);
                    }
                    self.channel_mut(to)
                        .ok_or(EditError::NoChannel(to))?
                        .add_notes(shifted);
                }
                self.carry_removals(events, &moved, &on_kept, &vec![false; events.len()]);
            }
            Edit::AddEvents {
                diff: Some(file),
                events,
            } => {
                for &(id, t) in events {
                    let channel = self.channel(id).ok_or(EditError::NoChannel(id))?;
                    // A difficulty can bring back a base moment it removed, nothing else
                    // (§12.13): a moment carries no pitch on its own.
                    if channel.is_instrument() && !channel.events.contains(&t) {
                        return Err(EditError::InstrumentOverride);
                    }
                }
                let d = self
                    .diff_mut(file)
                    .ok_or_else(|| EditError::NoDiff(file.clone()))?;
                for &(id, t) in events {
                    d.add_event(id, t);
                }
            }
            Edit::RemoveEvents {
                diff: Some(file),
                events,
            } => {
                for &(id, _) in events {
                    if self.channel(id).is_none() {
                        return Err(EditError::NoChannel(id));
                    }
                }
                let d = self
                    .diff_mut(file)
                    .ok_or_else(|| EditError::NoDiff(file.clone()))?;
                for &(id, t) in events {
                    d.remove_event(id, t);
                }
            }
            Edit::MoveEvents {
                diff: Some(file),
                events,
                delta,
                rows,
            } => {
                let moved = self.moved_events(events, *delta, *rows)?;
                for &(id, _) in events.iter().chain(&moved) {
                    if self.is_instrument(id)? {
                        return Err(EditError::InstrumentOverride);
                    }
                }
                let d = self
                    .diff_mut(file)
                    .ok_or_else(|| EditError::NoDiff(file.clone()))?;
                for &(id, t) in events {
                    d.remove_event(id, t);
                }
                for (id, t) in moved {
                    d.add_event(id, t);
                }
            }
            Edit::SetFallback { channel } => {
                self.check_fallback(*channel)?;
                self.fallback = *channel;
            }
            Edit::SetDiff { file, props } => {
                self.check_fallback(props.fallback)?;
                let d = self
                    .diff_mut(file)
                    .ok_or_else(|| EditError::NoDiff(file.clone()))?;
                d.enabled = props.enabled;
                if props.match_leniency_ms.is_finite() {
                    d.match_leniency_ms = props.match_leniency_ms.clamp(0.0, 50.0);
                }
                d.fallback = props.fallback;
                d.tick_policy = props.tick_policy;
                d.slider_end_mute = props.slider_end_mute.clone();
            }
            Edit::RemoveDiff { file } => {
                if self.diff(file).is_none() {
                    return Err(EditError::NoDiff(file.clone()));
                }
                self.diffs.retain(|d| d.file != *file);
            }
            Edit::AddOverride { file, value } => {
                // §12.13: no pitchless moments into or out of an instrument channel.
                let refused = match value {
                    Override::AddEvent { channel, .. } => self.is_instrument(*channel)?,
                    Override::RemoveEvent { channel, .. }
                    | Override::MuteChannel { channel, .. } => {
                        self.channel(*channel)
                            .ok_or(EditError::NoChannel(*channel))?;
                        false
                    }
                    Override::ReplaceChannel { from, to, .. } => {
                        self.is_instrument(*from)? || self.is_instrument(*to)?
                    }
                    Override::SliderBody { .. } => false,
                };
                if refused {
                    return Err(EditError::InstrumentOverride);
                }
                let d = self
                    .diff_mut(file)
                    .ok_or_else(|| EditError::NoDiff(file.clone()))?;
                d.overrides.push(value.clone());
            }
            Edit::RemoveOverride { file, index } => {
                let d = self
                    .diff_mut(file)
                    .ok_or_else(|| EditError::NoDiff(file.clone()))?;
                if *index >= d.overrides.len() {
                    return Err(EditError::NoOverride(*index));
                }
                d.overrides.remove(*index);
            }
            Edit::SetExport { export } => {
                self.export = export.clone();
                // D-202: a format-4 recovery journal replays the old setting; migrate
                // it as `Project::upgrade` does on load.
                if let Some(old) = self.export.legacy_addition_only_normal.take() {
                    self.export.default_hitnormal.source = old.into();
                }
                self.export.default_hitnormal = self.export.default_hitnormal.normalized();
            }
            Edit::SetStem { path, origin } => {
                self.audio.stem = path.clone();
                self.audio.stem_origin = path.as_ref().and(origin.clone());
            }
            Edit::SetReferenceDiff { file } => {
                self.audio.reference_diff = file.clone();
            }
            Edit::SetVolume { diff: None, points } => {
                self.volume = VolumeEnvelope::new(points.clone().unwrap_or_default());
            }
            Edit::SetVolume {
                diff: Some(file),
                points,
            } => {
                let d = self
                    .diff_mut(file)
                    .ok_or_else(|| EditError::NoDiff(file.clone()))?;
                d.volume = points.clone().map(VolumeEnvelope::new);
            }
            Edit::AddNotes { channel, notes } => {
                self.instrument_mut(*channel)?
                    .add_notes(notes.iter().copied());
            }
            Edit::RemoveNotes { channel, notes } => {
                self.instrument_mut(*channel)?.take_notes(notes);
            }
            Edit::MoveNotes {
                channel,
                notes,
                delta,
                keys,
            } => {
                let id = *channel;
                // Notes a difficulty hid stay hidden where they land (D-120): each moment
                // the notes leave, where they land, and whether notes stay behind.
                let mut from: Vec<(ChannelId, Ms)> =
                    notes.iter().map(|&(time, _)| (id, time)).collect();
                from.sort_unstable();
                from.dedup();
                let to: Vec<(ChannelId, Ms)> = from
                    .iter()
                    .filter_map(|&(c, t)| Some((c, t.checked_add(*delta)?)))
                    .collect();
                let selected: std::collections::BTreeSet<NoteKey> = notes.iter().copied().collect();
                let stays: Vec<bool> = from
                    .iter()
                    .map(|&(_, t)| {
                        self.channel(id).is_some_and(|c| {
                            // Notes are sorted by time, then key.
                            let start = c.notes.partition_point(|n| n.time < t);
                            c.notes[start..]
                                .iter()
                                .take_while(|n| n.time == t)
                                .any(|n| !selected.contains(&n.id()))
                        })
                    })
                    .collect();
                let vacated =
                    |hit: (ChannelId, Ms)| from.iter().zip(&stays).any(|(&f, &s)| f == hit && !s);
                let on_kept: Vec<bool> = to
                    .iter()
                    .map(|&hit| self.has_base_event(hit) && !vacated(hit))
                    .collect();
                let channel = self.instrument_mut(id)?;
                for &(time, key) in notes {
                    channel.note((time, key)).ok_or(EditError::NoNote {
                        channel: id,
                        time,
                        key,
                    })?;
                }
                let mut moved = channel.take_notes(notes);
                for n in &mut moved {
                    n.time = n.time.checked_add(*delta).ok_or(EditError::TimeOverflow)?;
                    n.key = u8::try_from(i32::from(n.key) + keys)
                        .ok()
                        .filter(|&k| k <= 127)
                        .ok_or(EditError::KeyOutOfRange)?;
                }
                channel.add_notes(moved);
                if *delta != 0 {
                    self.carry_removals(&from, &to, &on_kept, &stays);
                }
            }
            Edit::ResizeNotes { channel, notes } => {
                let id = *channel;
                let channel = self.instrument_mut(id)?;
                for &((time, key), length) in notes {
                    let i = channel
                        .notes
                        .binary_search_by_key(&(time, key), crate::Note::id)
                        .map_err(|_| EditError::NoNote {
                            channel: id,
                            time,
                            key,
                        })?;
                    channel.notes[i].length = length.max(1);
                }
            }
            Edit::SetNoteVolumes { channel, notes } => {
                let id = *channel;
                let channel = self.instrument_mut(id)?;
                for &((time, key), volume) in notes {
                    let i = channel
                        .notes
                        .binary_search_by_key(&(time, key), crate::Note::id)
                        .map_err(|_| EditError::NoNote {
                            channel: id,
                            time,
                            key,
                        })?;
                    channel.notes[i] = crate::Note {
                        volume,
                        ..channel.notes[i]
                    }
                    .normalized();
                }
            }
            Edit::SetMidiLink { index, link } => match (index, link) {
                (None, Some(link)) => self.midi_links.push(link.clone()),
                (Some(i), Some(link)) => {
                    *self.midi_links.get_mut(*i).ok_or(EditError::NoLink(*i))? = link.clone();
                }
                (Some(i), None) => {
                    if *i >= self.midi_links.len() {
                        return Err(EditError::NoLink(*i));
                    }
                    self.midi_links.remove(*i);
                }
                (None, None) => {}
            },
            Edit::PutPattern { pattern, clips } => {
                let mut pattern = pattern.clone().normalized();
                if pattern.id == 0 {
                    pattern.id = self.next_pattern_id.max(1);
                    self.next_pattern_id = pattern.id + 1;
                }
                let mut laid = Vec::with_capacity(clips.len());
                for clip in clips {
                    let mut clip = clip.clone();
                    if clip.pattern == 0 {
                        clip.pattern = pattern.id;
                    }
                    if clip.pattern != pattern.id {
                        return Err(EditError::NoPattern(clip.pattern));
                    }
                    if clip.id == 0 {
                        clip.id = self.next_clip_id.max(1);
                        self.next_clip_id = clip.id + 1;
                    }
                    laid.push(clip);
                }
                let id = pattern.id;
                match self.patterns.iter_mut().find(|p| p.id == id) {
                    Some(old) => *old = pattern,
                    None => self.patterns.push(pattern),
                }
                for clip in laid {
                    self.put_clip(clip);
                }
            }
            Edit::RemoveClip { id, keep_hits } => {
                self.clip(*id).ok_or(EditError::NoClip(*id))?;
                if !keep_hits {
                    self.lift_clip(*id);
                }
                self.clips.retain(|c| c.id != *id);
            }
            Edit::RemovePattern { id } => {
                self.pattern(*id).ok_or(EditError::NoPattern(*id))?;
                let clips: Vec<crate::ClipId> = self
                    .clips
                    .iter()
                    .filter(|c| c.pattern == *id)
                    .map(|c| c.id)
                    .collect();
                for clip in clips {
                    self.lift_clip(clip);
                    self.clips.retain(|c| c.id != clip);
                }
                self.patterns.retain(|p| p.id != *id);
            }
            Edit::SetLevel { channel, points } => {
                let channel = self
                    .channel_mut(*channel)
                    .ok_or(EditError::NoChannel(*channel))?;
                channel.level = VolumeEnvelope::new(points.clone());
            }
            Edit::Batch { edits } => {
                for e in edits {
                    self.apply_in_place(e)?;
                }
            }
        }
        Ok(())
    }

    /// Where `events` land after moving `delta` ms and `rows` channels.
    fn moved_events(
        &self,
        events: &[(ChannelId, Ms)],
        delta: Ms,
        rows: i32,
    ) -> Result<Vec<(ChannelId, Ms)>, EditError> {
        events
            .iter()
            .map(|&(id, t)| {
                let row = self.priority(id).ok_or(EditError::NoChannel(id))?;
                let target =
                    i64::try_from(row).map_err(|_| EditError::ChannelOutOfRange)? + i64::from(rows);
                let channel = usize::try_from(target)
                    .ok()
                    .and_then(|r| self.channels.get(r))
                    .ok_or(EditError::ChannelOutOfRange)?;
                Ok((
                    channel.id,
                    t.checked_add(delta).ok_or(EditError::TimeOverflow)?,
                ))
            })
            .collect()
    }

    fn move_channel(&mut self, id: ChannelId, to: usize) {
        if let Some(from) = self.priority(id) {
            let channel = self.channels.remove(from);
            let to = to.min(self.channels.len());
            self.channels.insert(to, channel);
        }
    }
}

/// Snapshot undo/redo. A project is a few kilobytes of integers, so whole-project
/// snapshots are cheaper than getting inverse edits right.
#[derive(Debug, Clone, Default)]
pub struct History {
    undo: std::collections::VecDeque<Project>,
    redo: Vec<Project>,
}

const HISTORY_LIMIT: usize = 200;

impl History {
    /// Records the state from before an undoable edit.
    pub fn record(&mut self, before: Project) {
        self.undo.push_back(before);
        if self.undo.len() > HISTORY_LIMIT {
            self.undo.pop_front();
        }
        self.redo.clear();
    }

    pub fn undo(&mut self, current: &mut Project) -> bool {
        let Some(previous) = self.undo.pop_back() else {
            return false;
        };
        self.redo.push(std::mem::replace(current, previous));
        true
    }

    pub fn redo(&mut self, current: &mut Project) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo.push_back(std::mem::replace(current, next));
        true
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Every state the history can return to, undo and redo alike.
    pub fn states(&self) -> impl Iterator<Item = &Project> {
        self.undo.iter().chain(&self.redo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DiffProfile;

    #[test]
    fn a_format_4_set_export_replays_its_addition_only_normal() {
        // D-202: a recovery journal written before format 5 still sets the default
        // hitnormal's source, and leaves nothing legacy behind.
        let mut export = serde_json::to_value(crate::project::ExportSettings::default()).unwrap();
        export["addition_only_normal"] = "skin_soft".into();
        let json = serde_json::json!({ "type": "set_export", "export": export });
        let edit: Edit = serde_json::from_value(json).unwrap();
        let mut project = Project::new("Journal", "mapset");
        project.apply(&edit).unwrap();
        assert_eq!(
            project.export.default_hitnormal.source,
            crate::DefaultHitnormalSource::SkinSoft
        );
        assert_eq!(project.export.legacy_addition_only_normal, None);
    }

    fn props(name: &str, set: SampleSet, sound: Hitsound) -> ChannelProps {
        ChannelProps {
            name: name.into(),
            color: "#ffffff".into(),
            sample_set: set,
            hitsound: sound,
            sample: SampleSource::SkinDefault,
            volume: 1.0,
            sample_fx: crate::SampleFx::default(),
            stacked: Default::default(),
            kind: ChannelKind::Sample,
            instrument: None,
        }
    }

    fn project() -> Project {
        let mut p = Project::new("t", ".");
        p.apply(&Edit::AddChannel {
            props: props("Kick", SampleSet::Drum, Hitsound::Normal),
            index: None,
            events: vec![],
            notes: vec![],
        })
        .unwrap();
        p.apply(&Edit::AddChannel {
            props: props("Snare", SampleSet::Drum, Hitsound::Clap),
            index: None,
            events: vec![],
            notes: vec![],
        })
        .unwrap();
        p.diffs.push(DiffProfile::new("hard.osu", "Hard"));
        p
    }

    #[test]
    fn base_events_add_move_remove() {
        let mut p = project();
        p.apply(&Edit::AddEvents {
            diff: None,
            events: vec![(1, 1000), (1, 1500), (2, 1250)],
        })
        .unwrap();
        p.apply(&Edit::MoveEvents {
            diff: None,
            events: vec![(1, 1000), (1, 1500)],
            delta: 500,
            rows: 0,
        })
        .unwrap();
        assert_eq!(p.channels[0].events, vec![1500, 2000]);
        p.apply(&Edit::RemoveEvents {
            diff: None,
            events: vec![(2, 1250)],
        })
        .unwrap();
        assert!(p.channels[1].events.is_empty());
    }

    #[test]
    fn events_move_to_another_channel() {
        let mut p = project();
        p.apply(&Edit::AddEvents {
            diff: None,
            events: vec![(1, 1000), (1, 1500), (2, 1250)],
        })
        .unwrap();
        // Kick events placed by mistake go one row down to Snare, and a beat later.
        p.apply(&Edit::MoveEvents {
            diff: None,
            events: vec![(1, 1000), (1, 1500)],
            delta: 0,
            rows: 1,
        })
        .unwrap();
        assert!(p.channels[0].events.is_empty());
        assert_eq!(p.channels[1].events, vec![1000, 1250, 1500]);
        // Off the end of the channel list: rejected and nothing changes.
        let before = p.clone();
        let err = p
            .apply(&Edit::MoveEvents {
                diff: None,
                events: vec![(2, 1000)],
                delta: 0,
                rows: 1,
            })
            .unwrap_err();
        assert_eq!(err, EditError::ChannelOutOfRange);
        assert_eq!(p, before);
    }

    #[test]
    fn diff_events_move_across_channels_as_overrides() {
        let mut p = project();
        p.apply(&Edit::AddEvents {
            diff: None,
            events: vec![(2, 1000)],
        })
        .unwrap();
        let diff = Some("hard.osu".to_string());
        p.apply(&Edit::MoveEvents {
            diff: diff.clone(),
            events: vec![(2, 1000)],
            delta: 10,
            rows: -1,
        })
        .unwrap();
        assert_eq!(
            p.channels[1].events,
            vec![1000],
            "the base layer is untouched"
        );
        let d = p.diff("hard.osu").unwrap();
        assert_eq!(d.apply_overrides(p.base_events()), vec![(1, 1010)]);
    }

    fn removed(channel: ChannelId, time: Ms) -> Override {
        Override::RemoveEvent { channel, time }
    }

    #[test]
    fn a_hidden_base_hit_stays_hidden_when_it_moves() {
        // D-119: Hard hides the kick at 1000. Nudging it on the base layer must not
        // bring it back on Hard, and must not leave a removal at the old time.
        let mut p = project();
        p.apply(&Edit::AddEvents {
            diff: None,
            events: vec![(1, 1000), (1, 2000)],
        })
        .unwrap();
        p.apply(&Edit::RemoveEvents {
            diff: Some("hard.osu".into()),
            events: vec![(1, 1000)],
        })
        .unwrap();
        p.apply(&Edit::MoveEvents {
            diff: None,
            events: vec![(1, 1000)],
            delta: 10,
            rows: 0,
        })
        .unwrap();
        let d = p.diff("hard.osu").unwrap();
        assert_eq!(d.overrides, vec![removed(1, 1010)]);
        assert_eq!(d.apply_overrides(p.base_events()), vec![(1, 2000)]);
        // Moving it to another channel carries the removal there too.
        p.apply(&Edit::MoveEvents {
            diff: None,
            events: vec![(1, 1010)],
            delta: 0,
            rows: 1,
        })
        .unwrap();
        assert_eq!(
            p.diff("hard.osu").unwrap().overrides,
            vec![removed(2, 1010)]
        );
        // A hit placed later at the old time plays on Hard.
        p.apply(&Edit::AddEvents {
            diff: None,
            events: vec![(1, 1000)],
        })
        .unwrap();
        let d = p.diff("hard.osu").unwrap();
        assert_eq!(
            d.apply_overrides(p.base_events()),
            vec![(1, 1000), (1, 2000)]
        );
    }

    #[test]
    fn a_shifted_run_keeps_each_removal_on_its_own_hit() {
        // Hits at 1000 and 1010 shift together by 10: the hidden one is now at 1010, and
        // the one that moved off 1010 to 1020 still plays.
        let mut p = project();
        p.apply(&Edit::AddEvents {
            diff: None,
            events: vec![(1, 1000), (1, 1010)],
        })
        .unwrap();
        p.apply(&Edit::RemoveEvents {
            diff: Some("hard.osu".into()),
            events: vec![(1, 1000)],
        })
        .unwrap();
        p.apply(&Edit::MoveEvents {
            diff: None,
            events: vec![(1, 1000), (1, 1010)],
            delta: 10,
            rows: 0,
        })
        .unwrap();
        let d = p.diff("hard.osu").unwrap();
        assert_eq!(d.overrides, vec![removed(1, 1010)]);
        assert_eq!(d.apply_overrides(p.base_events()), vec![(1, 1020)]);
    }

    #[test]
    fn a_hidden_hit_landing_on_a_played_one_keeps_it_playing() {
        let hard = || Some("hard.osu".to_string());
        // Onto a base hit that stays: the two merge, and Hard keeps playing it.
        let mut p = project();
        p.apply(&Edit::AddEvents {
            diff: None,
            events: vec![(1, 1000), (1, 1010)],
        })
        .unwrap();
        p.apply(&Edit::RemoveEvents {
            diff: hard(),
            events: vec![(1, 1000)],
        })
        .unwrap();
        p.apply(&Edit::MoveEvents {
            diff: None,
            events: vec![(1, 1000)],
            delta: 10,
            rows: 0,
        })
        .unwrap();
        let d = p.diff("hard.osu").unwrap();
        assert!(d.overrides.is_empty());
        assert_eq!(d.apply_overrides(p.base_events()), vec![(1, 1010)]);

        // Onto Hard's own hit: that hit keeps playing.
        let mut p = project();
        p.apply(&Edit::AddEvents {
            diff: None,
            events: vec![(1, 1000)],
        })
        .unwrap();
        p.apply(&Edit::RemoveEvents {
            diff: hard(),
            events: vec![(1, 1000)],
        })
        .unwrap();
        p.apply(&Edit::AddEvents {
            diff: hard(),
            events: vec![(1, 1500)],
        })
        .unwrap();
        p.apply(&Edit::MoveEvents {
            diff: None,
            events: vec![(1, 1000)],
            delta: 500,
            rows: 0,
        })
        .unwrap();
        let d = p.diff("hard.osu").unwrap();
        assert_eq!(
            d.overrides,
            vec![Override::AddEvent {
                channel: 1,
                time: 1500
            }]
        );
        assert_eq!(d.apply_overrides(p.base_events()), vec![(1, 1500)]);

        // Onto another moved hit that Hard plays: it keeps playing.
        let mut p = project();
        p.apply(&Edit::AddEvents {
            diff: None,
            events: vec![(1, 1000), (2, 1000)],
        })
        .unwrap();
        p.apply(&Edit::RemoveEvents {
            diff: hard(),
            events: vec![(1, 1000)],
        })
        .unwrap();
        p.apply(&Edit::MoveEvents {
            diff: None,
            events: vec![(1, 1000)],
            delta: 0,
            rows: 1,
        })
        .unwrap();
        let d = p.diff("hard.osu").unwrap();
        assert!(d.overrides.is_empty());
        assert_eq!(d.apply_overrides(p.base_events()), vec![(2, 1000)]);
    }

    #[test]
    fn deleting_a_base_hit_drops_its_removals() {
        let mut p = project();
        p.apply(&Edit::AddEvents {
            diff: None,
            events: vec![(1, 1000)],
        })
        .unwrap();
        p.apply(&Edit::RemoveEvents {
            diff: Some("hard.osu".into()),
            events: vec![(1, 1000)],
        })
        .unwrap();
        // Taken out and put back in one edit (as a paste does): still hidden.
        p.apply(&Edit::Batch {
            edits: vec![
                Edit::RemoveEvents {
                    diff: None,
                    events: vec![(1, 1000)],
                },
                Edit::AddEvents {
                    diff: None,
                    events: vec![(1, 1000)],
                },
            ],
        })
        .unwrap();
        assert_eq!(
            p.diff("hard.osu").unwrap().overrides,
            vec![removed(1, 1000)]
        );
        // Deleted: the removal goes, so a new hit there plays on Hard.
        p.apply(&Edit::RemoveEvents {
            diff: None,
            events: vec![(1, 1000)],
        })
        .unwrap();
        assert!(p.diff("hard.osu").unwrap().overrides.is_empty());
        p.apply(&Edit::AddEvents {
            diff: None,
            events: vec![(1, 1000)],
        })
        .unwrap();
        let d = p.diff("hard.osu").unwrap();
        assert_eq!(d.apply_overrides(p.base_events()), vec![(1, 1000)]);
    }

    #[test]
    fn removals_of_absent_hits_and_removed_channels_are_left_alone() {
        let mut p = project();
        // A removal that hides nothing, as an older project can hold.
        p.apply(&Edit::AddOverride {
            file: "hard.osu".into(),
            value: removed(1, 3000),
        })
        .unwrap();
        p.apply(&Edit::AddEvents {
            diff: None,
            events: vec![(2, 1000)],
        })
        .unwrap();
        p.apply(&Edit::RemoveEvents {
            diff: Some("hard.osu".into()),
            events: vec![(2, 1000)],
        })
        .unwrap();
        p.apply(&Edit::AddEvents {
            diff: None,
            events: vec![(1, 500)],
        })
        .unwrap();
        assert_eq!(
            p.diff("hard.osu").unwrap().overrides,
            vec![removed(1, 3000), removed(2, 1000)]
        );
        // Removing the channel keeps its removals inert, for undo.
        p.apply(&Edit::RemoveChannel { id: 2 }).unwrap();
        assert_eq!(
            p.diff("hard.osu").unwrap().overrides,
            vec![removed(1, 3000), removed(2, 1000)]
        );
    }

    #[test]
    fn volume_envelope_base_and_diff_override() {
        use crate::{Curve, VolumePoint};
        let mut p = project();
        let points = vec![
            VolumePoint {
                time: 2000,
                volume: 60,
                curve: Curve::Step,
            },
            VolumePoint {
                time: 0,
                volume: 100,
                curve: Curve::Linear,
            },
        ];
        p.apply(&Edit::SetVolume {
            diff: None,
            points: Some(points),
        })
        .unwrap();
        assert_eq!(
            p.volume.points.iter().map(|v| v.time).collect::<Vec<_>>(),
            vec![0, 2000],
            "sorted"
        );
        let hard = Some("hard.osu".to_string());
        assert_eq!(
            p.volume_for(p.diff("hard.osu")).at(1000.0),
            80.0,
            "diffs share the base"
        );
        p.apply(&Edit::SetVolume {
            diff: hard.clone(),
            points: Some(vec![VolumePoint {
                time: 0,
                volume: 50,
                curve: Curve::Step,
            }]),
        })
        .unwrap();
        assert_eq!(
            p.volume_for(p.diff("hard.osu")).at(1000.0),
            50.0,
            "the override replaces it"
        );
        p.apply(&Edit::SetVolume {
            diff: hard,
            points: None,
        })
        .unwrap();
        assert!(p.diff("hard.osu").unwrap().volume.is_none());
        p.apply(&Edit::SetVolume {
            diff: None,
            points: None,
        })
        .unwrap();
        assert!(p.volume.is_empty());
    }

    #[test]
    fn failed_edit_leaves_project_untouched() {
        let mut p = project();
        let before = p.clone();
        let err = p
            .apply(&Edit::AddEvents {
                diff: None,
                events: vec![(1, 1000), (99, 1000)],
            })
            .unwrap_err();
        assert_eq!(err, EditError::NoChannel(99));
        assert_eq!(p, before);
    }

    #[test]
    fn diff_events_become_overrides_and_cancel_out() {
        let mut p = project();
        p.apply(&Edit::AddEvents {
            diff: None,
            events: vec![(1, 1000)],
        })
        .unwrap();
        let hard = || Some("hard.osu".to_owned());

        // Removing a base event in the diff is a RemoveEvent override...
        p.apply(&Edit::RemoveEvents {
            diff: hard(),
            events: vec![(1, 1000)],
        })
        .unwrap();
        assert_eq!(
            p.diffs[0].overrides,
            vec![Override::RemoveEvent {
                channel: 1,
                time: 1000
            }]
        );
        // ...and adding it back cancels the override instead of stacking another.
        p.apply(&Edit::AddEvents {
            diff: hard(),
            events: vec![(1, 1000)],
        })
        .unwrap();
        assert!(p.diffs[0].overrides.is_empty());

        // A diff-only event is an AddEvent override, removed the same way.
        p.apply(&Edit::AddEvents {
            diff: hard(),
            events: vec![(2, 1250)],
        })
        .unwrap();
        assert_eq!(
            p.diffs[0].overrides,
            vec![Override::AddEvent {
                channel: 2,
                time: 1250
            }]
        );
        p.apply(&Edit::RemoveEvents {
            diff: hard(),
            events: vec![(2, 1250)],
        })
        .unwrap();
        assert!(p.diffs[0].overrides.is_empty());
        // The base layer never changed.
        assert_eq!(p.channels[0].events, vec![1000]);
    }

    #[test]
    fn removing_a_channel_clears_fallbacks() {
        let mut p = project();
        p.apply(&Edit::SetFallback {
            channel: crate::FallbackTarget::Channel(2),
        })
        .unwrap();
        p.diffs[0].fallback = crate::FallbackTarget::Channel(2);
        p.apply(&Edit::RemoveChannel { id: 2 }).unwrap();
        assert_eq!(
            (p.fallback, p.diffs[0].fallback),
            (crate::FallbackTarget::None, crate::FallbackTarget::None)
        );
        // The default hitnormal isn't a channel: removing one leaves it.
        p.apply(&Edit::SetFallback {
            channel: crate::FallbackTarget::DefaultHitnormal,
        })
        .unwrap();
        p.apply(&Edit::RemoveChannel { id: 1 }).unwrap();
        assert_eq!(p.fallback, crate::FallbackTarget::DefaultHitnormal);
        // Ids are never reused.
        p.apply(&Edit::AddChannel {
            props: props("Hat", SampleSet::Soft, Hitsound::Whistle),
            index: Some(0),
            events: vec![],
            notes: vec![],
        })
        .unwrap();
        assert_eq!(p.channels[0].id, 3);
    }

    #[test]
    fn channel_order_is_priority() {
        let mut p = project();
        p.apply(&Edit::MoveChannel { id: 2, to: 0 }).unwrap();
        assert_eq!(
            p.channels.iter().map(|c| c.id).collect::<Vec<_>>(),
            vec![2, 1]
        );
        assert_eq!(p.priority(2), Some(0));
    }

    #[test]
    fn auto_sample_set_is_rejected() {
        let mut p = project();
        let err = p
            .apply(&Edit::SetChannel {
                id: 1,
                props: props("Kick", SampleSet::Auto, Hitsound::Normal),
            })
            .unwrap_err();
        assert_eq!(err, EditError::AutoSampleSet);
    }

    #[test]
    fn undo_redo_round_trip() {
        let mut p = project();
        let mut h = History::default();
        let original = p.clone();
        h.record(p.clone());
        p.apply(&Edit::AddEvents {
            diff: None,
            events: vec![(1, 1000)],
        })
        .unwrap();
        let edited = p.clone();
        assert!(h.undo(&mut p));
        assert_eq!(p, original);
        assert!(h.redo(&mut p));
        assert_eq!(p, edited);
        assert!(!h.redo(&mut p));
    }

    #[test]
    fn remove_diff_drops_the_profile_and_undo_restores_it() {
        let mut p = project();
        let mut h = History::default();
        let original = p.clone();
        h.record(p.clone());
        p.apply(&Edit::RemoveDiff {
            file: "hard.osu".into(),
        })
        .unwrap();
        assert!(p.diff("hard.osu").is_none());
        assert_eq!(
            p.apply(&Edit::RemoveDiff {
                file: "hard.osu".into()
            }),
            Err(EditError::NoDiff("hard.osu".into()))
        );
        assert!(h.undo(&mut p));
        assert_eq!(p, original);
    }

    #[test]
    fn row_heights_clamp_and_are_not_undoable() {
        // D-176: layout only, kept within the rack's range.
        let mut p = project();
        let id = p.channels[0].id;
        assert!(
            !Edit::SetRowHeight {
                id,
                height: Some(60)
            }
            .undoable()
        );
        p.apply(&Edit::SetRowHeight {
            id,
            height: Some(60),
        })
        .unwrap();
        assert_eq!(p.channels[0].row_height, Some(60));
        p.apply(&Edit::SetRowHeight {
            id,
            height: Some(4),
        })
        .unwrap();
        assert_eq!(p.channels[0].row_height, Some(*ROW_HEIGHTS.start()));
        p.apply(&Edit::SetRowHeight {
            id,
            height: Some(u16::MAX),
        })
        .unwrap();
        assert_eq!(p.channels[0].row_height, Some(*ROW_HEIGHTS.end()));
        p.apply(&Edit::SetRowHeight { id, height: None }).unwrap();
        assert_eq!(p.channels[0].row_height, None);
        assert_eq!(
            p.apply(&Edit::SetRowHeight {
                id: 999,
                height: None
            }),
            Err(EditError::NoChannel(999))
        );
    }

    #[test]
    fn set_level_replaces_a_channels_curve_and_is_undoable() {
        let mut p = project();
        let id = p.channels[0].id;
        let point = |time, volume| VolumePoint {
            time,
            volume,
            curve: crate::Curve::Linear,
        };
        let set = Edit::SetLevel {
            channel: id,
            points: vec![point(500, 200), point(100, 40)],
        };
        assert!(set.undoable());
        p.apply(&set).unwrap();
        // Sorted and clamped as any envelope (D-179).
        assert_eq!(
            p.channels[0].level.points,
            vec![point(100, 40), point(500, 100)]
        );
        p.apply(&Edit::SetLevel {
            channel: id,
            points: Vec::new(),
        })
        .unwrap();
        assert!(p.channels[0].level.is_empty());
        assert_eq!(
            p.apply(&Edit::SetLevel {
                channel: 999,
                points: Vec::new()
            }),
            Err(EditError::NoChannel(999))
        );
    }

    #[test]
    fn monitoring_is_not_undoable() {
        assert!(
            !Edit::SetMonitor {
                id: 1,
                muted: true,
                solo: false
            }
            .undoable()
        );
        assert!(
            Edit::SetFallback {
                channel: crate::FallbackTarget::None
            }
            .undoable()
        );
    }

    fn note(time: Ms, key: u8) -> Note {
        Note {
            time,
            key,
            length: 100,
            volume: 1.0,
        }
    }

    /// Kick (1), Snare (2), then Piano (3) and Bass (4) instrument channels.
    fn with_instruments() -> Project {
        let mut p = project();
        for name in ["Piano", "Bass"] {
            let props = ChannelProps {
                kind: ChannelKind::Instrument,
                ..props(name, SampleSet::Soft, Hitsound::Whistle)
            };
            p.apply(&Edit::AddChannel {
                props,
                index: None,
                events: vec![],
                notes: vec![],
            })
            .unwrap();
        }
        p
    }

    fn keys(p: &Project, id: ChannelId) -> Vec<NoteKey> {
        p.channel(id).unwrap().notes.iter().map(Note::id).collect()
    }

    #[test]
    fn note_edits_keep_moments_equal_to_note_times() {
        let mut p = with_instruments();
        p.apply(&Edit::AddNotes {
            channel: 3,
            notes: vec![note(1000, 64), note(1000, 60), note(1500, 67)],
        })
        .unwrap();
        assert_eq!(keys(&p, 3), vec![(1000, 60), (1000, 64), (1500, 67)]);
        assert_eq!(p.channel(3).unwrap().events, vec![1000, 1500]);

        // Up an octave and later; the moment at 1000 moves with its last note.
        p.apply(&Edit::MoveNotes {
            channel: 3,
            notes: vec![(1000, 60), (1000, 64)],
            delta: 250,
            keys: 12,
        })
        .unwrap();
        assert_eq!(keys(&p, 3), vec![(1250, 72), (1250, 76), (1500, 67)]);
        assert_eq!(p.channel(3).unwrap().events, vec![1250, 1500]);

        p.apply(&Edit::ResizeNotes {
            channel: 3,
            notes: vec![((1250, 72), 0), ((1500, 67), 900)],
        })
        .unwrap();
        p.apply(&Edit::SetNoteVolumes {
            channel: 3,
            notes: vec![((1250, 76), 0.25), ((1500, 67), 7.0)],
        })
        .unwrap();
        let c = p.channel(3).unwrap();
        assert_eq!(c.note((1250, 72)).unwrap().length, 1, "at least 1 ms");
        assert_eq!(c.note((1500, 67)).unwrap().length, 900);
        assert_eq!(c.note((1250, 76)).unwrap().volume, 0.25);
        assert_eq!(c.note((1500, 67)).unwrap().volume, 1.0, "clamped");

        p.apply(&Edit::RemoveNotes {
            channel: 3,
            notes: vec![(1500, 67), (9999, 1)],
        })
        .unwrap();
        assert_eq!(p.channel(3).unwrap().events, vec![1250]);
        assert!(p.channels.iter().all(Channel::moments_in_sync));
    }

    #[test]
    fn note_edits_refuse_bad_targets_and_leave_the_project_alone() {
        let mut p = with_instruments();
        p.apply(&Edit::AddNotes {
            channel: 3,
            notes: vec![note(1000, 120)],
        })
        .unwrap();
        let before = p.clone();
        let cases = [
            (
                Edit::AddNotes {
                    channel: 1,
                    notes: vec![note(0, 60)],
                },
                EditError::NotInstrument(1),
            ),
            (
                Edit::MoveNotes {
                    channel: 3,
                    notes: vec![(1000, 120)],
                    delta: 0,
                    keys: 12,
                },
                EditError::KeyOutOfRange,
            ),
            (
                Edit::MoveNotes {
                    channel: 3,
                    notes: vec![(5, 5)],
                    delta: 10,
                    keys: 0,
                },
                EditError::NoNote {
                    channel: 3,
                    time: 5,
                    key: 5,
                },
            ),
            (
                Edit::ResizeNotes {
                    channel: 3,
                    notes: vec![((1, 1), 10)],
                },
                EditError::NoNote {
                    channel: 3,
                    time: 1,
                    key: 1,
                },
            ),
            (
                Edit::AddEvents {
                    diff: None,
                    events: vec![(3, 2000)],
                },
                EditError::InstrumentMoment(3),
            ),
            (
                Edit::SetFallback {
                    channel: crate::FallbackTarget::Channel(3),
                },
                EditError::InstrumentFallback,
            ),
            (
                Edit::AddChannel {
                    props: props("X", SampleSet::Soft, Hitsound::Normal),
                    index: None,
                    events: vec![],
                    notes: vec![note(0, 60)],
                },
                EditError::KindMismatch,
            ),
        ];
        for (edit, err) in cases {
            assert_eq!(p.apply(&edit).unwrap_err(), err, "{edit:?}");
            assert_eq!(p, before);
        }
        let mut sample_props = ChannelProps::from(p.channel(3).unwrap());
        sample_props.kind = ChannelKind::Sample;
        assert_eq!(
            p.apply(&Edit::SetChannel {
                id: 3,
                props: sample_props
            })
            .unwrap_err(),
            EditError::KindChange
        );
    }

    #[test]
    fn moments_move_and_delete_with_their_notes_but_not_across_kinds() {
        let mut p = with_instruments();
        p.apply(&Edit::AddEvents {
            diff: None,
            events: vec![(2, 1000)],
        })
        .unwrap();
        p.apply(&Edit::AddNotes {
            channel: 3,
            notes: vec![note(1000, 60), note(1000, 64), note(2000, 62)],
        })
        .unwrap();

        // The timeline drags the moment at 1000 a beat later, then down to Bass.
        p.apply(&Edit::MoveEvents {
            diff: None,
            events: vec![(3, 1000)],
            delta: 500,
            rows: 0,
        })
        .unwrap();
        assert_eq!(keys(&p, 3), vec![(1500, 60), (1500, 64), (2000, 62)]);
        p.apply(&Edit::MoveEvents {
            diff: None,
            events: vec![(3, 1500)],
            delta: 0,
            rows: 1,
        })
        .unwrap();
        assert_eq!(keys(&p, 3), vec![(2000, 62)]);
        assert_eq!(keys(&p, 4), vec![(1500, 60), (1500, 64)]);

        // Snare → Piano and Piano → Snare are refused.
        let before = p.clone();
        let err = p
            .apply(&Edit::MoveEvents {
                diff: None,
                events: vec![(2, 1000)],
                delta: 0,
                rows: 1,
            })
            .unwrap_err();
        assert_eq!(err, EditError::KindMismatch);
        let err = p
            .apply(&Edit::MoveEvents {
                diff: None,
                events: vec![(3, 2000)],
                delta: 0,
                rows: -1,
            })
            .unwrap_err();
        assert_eq!(err, EditError::KindMismatch);
        assert_eq!(p, before);

        // Deleting the moment deletes its notes.
        p.apply(&Edit::RemoveEvents {
            diff: None,
            events: vec![(4, 1500)],
        })
        .unwrap();
        assert!(p.channel(4).unwrap().notes.is_empty() && p.channel(4).unwrap().events.is_empty());
    }

    #[test]
    fn a_difficulty_can_only_remove_an_instrument_moment() {
        let mut p = with_instruments();
        p.apply(&Edit::AddNotes {
            channel: 3,
            notes: vec![note(1000, 60)],
        })
        .unwrap();
        let hard = || Some("hard.osu".to_string());
        p.apply(&Edit::RemoveEvents {
            diff: hard(),
            events: vec![(3, 1000)],
        })
        .unwrap();
        assert_eq!(
            p.diffs[0].overrides,
            vec![Override::RemoveEvent {
                channel: 3,
                time: 1000
            }]
        );
        // Bringing it back cancels the removal.
        p.apply(&Edit::AddEvents {
            diff: hard(),
            events: vec![(3, 1000)],
        })
        .unwrap();
        assert!(p.diffs[0].overrides.is_empty());

        let refused = [
            Edit::AddEvents {
                diff: hard(),
                events: vec![(3, 1250)],
            },
            Edit::MoveEvents {
                diff: hard(),
                events: vec![(3, 1000)],
                delta: 10,
                rows: 0,
            },
            Edit::AddOverride {
                file: "hard.osu".into(),
                value: Override::AddEvent {
                    channel: 3,
                    time: 5,
                },
            },
            Edit::AddOverride {
                file: "hard.osu".into(),
                value: Override::ReplaceChannel {
                    from: 1,
                    to: 3,
                    range: None,
                },
            },
            Edit::AddOverride {
                file: "hard.osu".into(),
                value: Override::ReplaceChannel {
                    from: 3,
                    to: 1,
                    range: None,
                },
            },
        ];
        for edit in refused {
            assert_eq!(
                p.apply(&edit).unwrap_err(),
                EditError::InstrumentOverride,
                "{edit:?}"
            );
        }
        p.apply(&Edit::AddOverride {
            file: "hard.osu".into(),
            value: Override::MuteChannel {
                channel: 3,
                range: None,
            },
        })
        .unwrap();
    }

    /// Piano (3) with a C-E chord at 1000, hidden on Hard, and a C at 2000.
    fn hidden_chord() -> Project {
        let mut p = with_instruments();
        p.apply(&Edit::AddNotes {
            channel: 3,
            notes: vec![note(1000, 60), note(1000, 64), note(2000, 60)],
        })
        .unwrap();
        p.apply(&Edit::RemoveEvents {
            diff: Some("hard.osu".into()),
            events: vec![(3, 1000)],
        })
        .unwrap();
        p
    }

    fn hard_plays(p: &Project) -> Vec<(ChannelId, Ms)> {
        p.diff("hard.osu").unwrap().apply_overrides(p.base_events())
    }

    #[test]
    fn dragged_notes_stay_hidden_where_they_land() {
        // D-120: the whole chord moves, and its removal with it.
        let mut p = hidden_chord();
        p.apply(&Edit::MoveNotes {
            channel: 3,
            notes: vec![(1000, 60), (1000, 64)],
            delta: 250,
            keys: 2,
        })
        .unwrap();
        assert_eq!(
            p.diff("hard.osu").unwrap().overrides,
            vec![removed(3, 1250)]
        );
        assert_eq!(hard_plays(&p), vec![(3, 2000)]);

        // Half the chord moves: both halves stay hidden.
        let mut p = hidden_chord();
        p.apply(&Edit::MoveNotes {
            channel: 3,
            notes: vec![(1000, 64)],
            delta: 250,
            keys: 0,
        })
        .unwrap();
        assert_eq!(
            p.diff("hard.osu").unwrap().overrides,
            vec![removed(3, 1000), removed(3, 1250)]
        );
        assert_eq!(hard_plays(&p), vec![(3, 2000)]);

        // Transposing alone keeps the moment where it is, hidden.
        let mut p = hidden_chord();
        p.apply(&Edit::MoveNotes {
            channel: 3,
            notes: vec![(1000, 60)],
            delta: 0,
            keys: 1,
        })
        .unwrap();
        assert_eq!(
            p.diff("hard.osu").unwrap().overrides,
            vec![removed(3, 1000)]
        );
    }

    #[test]
    fn dragged_notes_landing_on_a_moment_take_its_state() {
        // Onto a moment Hard plays: they merge into it, and Hard keeps playing it.
        let mut p = hidden_chord();
        p.apply(&Edit::MoveNotes {
            channel: 3,
            notes: vec![(1000, 60), (1000, 64)],
            delta: 1000,
            keys: 0,
        })
        .unwrap();
        assert!(p.diff("hard.osu").unwrap().overrides.is_empty());
        assert_eq!(hard_plays(&p), vec![(3, 2000)]);

        // A played note dragged onto the hidden chord joins it, hidden.
        let mut p = hidden_chord();
        p.apply(&Edit::MoveNotes {
            channel: 3,
            notes: vec![(2000, 60)],
            delta: -1000,
            keys: 7,
        })
        .unwrap();
        assert_eq!(
            p.diff("hard.osu").unwrap().overrides,
            vec![removed(3, 1000)]
        );
        assert!(hard_plays(&p).is_empty());
    }

    #[test]
    fn swapping_the_source_keeps_the_notes() {
        use crate::instrument::SoundFontPreset;
        let mut p = with_instruments();
        p.apply(&Edit::AddNotes {
            channel: 3,
            notes: vec![note(1000, 60)],
        })
        .unwrap();
        let mut props = ChannelProps::from(p.channel(3).unwrap());
        props.instrument = Some(InstrumentSource::SoundFont(SoundFontPreset {
            path: "gm.sf2".into(),
            sha256: "ab".into(),
            bank: 0,
            preset: 0,
            render_velocity: 127,
        }));
        p.apply(&Edit::SetChannel {
            id: 3,
            props: props.clone(),
        })
        .unwrap();
        assert_eq!(p.channel(3).unwrap().instrument, props.instrument);
        assert_eq!(keys(&p, 3), vec![(1000, 60)]);
    }

    #[test]
    fn edits_round_trip_through_json() {
        let e = Edit::AddEvents {
            diff: Some("hard.osu".into()),
            events: vec![(1, 1000)],
        };
        let json = serde_json::to_string(&e).unwrap();
        assert_eq!(
            json,
            r#"{"type":"add_events","diff":"hard.osu","events":[[1,1000]]}"#
        );
        assert_eq!(serde_json::from_str::<Edit>(&json).unwrap(), e);
    }
}
