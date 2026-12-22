//! Project edits and undo history.
//!
//! The UI never mutates a project directly: it sends an [`Edit`], the core applies it
//! and the UI reads the result (docs/architecture.md, "Editing"). Keeping edits
//! as data makes them testable here and gives undo/redo one place to live.

use crate::channel::ROW_HEIGHTS;
use crate::diff_profile::{Override, TickPolicy};
use crate::instrument::{ChannelKind, InstrumentSource, Note, NoteKey};
use crate::project::{ExportSettings, StemOrigin};
use crate::slider_end_mute::SliderEndMute;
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
mod tests;
