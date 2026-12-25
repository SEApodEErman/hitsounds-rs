//! Project edits and undo history.
//!
//! The UI never mutates a project directly: it sends an [`Edit`], the core applies it
//! and the UI reads the result (docs/architecture.md, "Editing"). Keeping edits
//! as data makes them testable here and gives undo/redo one place to live.

use crate::diff_profile::{Override, TickPolicy};
use crate::instrument::{ChannelKind, InstrumentSource, Note, NoteKey};
use crate::project::{ExportSettings, StemOrigin};
use crate::slider_end_mute::SliderEndMute;
use crate::{Channel, ChannelId, Ms, Project, SampleSource, VolumePoint};
use osu_format::{Hitsound, SampleSet};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

mod apply_edit;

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
    #[serde(default, skip_serializing_if = "ChannelKind::is_sample")]
    pub kind: ChannelKind,
    /// An instrument channel's source. Replacing it keeps the notes (a kit swap, D-99).
    #[serde(default, skip_serializing_if = "Option::is_none")]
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
        // Values out of range are brought into it (D-203).
        channel.sample_fx = props.sample_fx.normalized();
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
