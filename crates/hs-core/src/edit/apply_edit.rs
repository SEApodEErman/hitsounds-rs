//! What each [`Edit`] does to the project.

use super::{ChannelProps, Edit, EditError, apply_props};
use crate::channel::ROW_HEIGHTS;
use crate::instrument::{Note, NoteKey};
use crate::pattern::{Clip, Pattern};
use crate::{Channel, ChannelId, Ms, Override, Project, VolumeEnvelope};
use osu_format::{Hitsound, SampleSet};

impl Project {
    pub(super) fn apply_in_place(&mut self, edit: &Edit) -> Result<(), EditError> {
        match edit {
            Edit::AddChannel {
                props,
                index,
                events,
                notes,
            } => {
                self.insert_channel(props, *index, events, notes)?;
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
            Edit::RemoveChannel { id } => self.delete_channel(*id)?,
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
                self.move_base_events(events, *delta, *rows)?;
            }
            Edit::AddEvents {
                diff: Some(file),
                events,
            } => {
                self.add_diff_events(file, events)?;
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
                    .ok_or_else(|| EditError::NoDiff(file.to_owned()))?;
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
                self.move_diff_events(file, events, *delta, *rows)?;
            }
            Edit::SetFallback { channel } => {
                self.check_fallback(*channel)?;
                self.fallback = *channel;
            }
            Edit::SetDiff { file, props } => {
                self.check_fallback(props.fallback)?;
                let d = self
                    .diff_mut(file)
                    .ok_or_else(|| EditError::NoDiff(file.to_owned()))?;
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
                    return Err(EditError::NoDiff(file.to_owned()));
                }
                self.diffs.retain(|d| d.file != *file);
            }
            Edit::AddOverride { file, value } => self.add_override(file, value)?,
            Edit::RemoveOverride { file, index } => {
                let d = self
                    .diff_mut(file)
                    .ok_or_else(|| EditError::NoDiff(file.to_owned()))?;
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
                    .ok_or_else(|| EditError::NoDiff(file.to_owned()))?;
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
                self.move_notes(*channel, notes, *delta, *keys)?;
            }
            Edit::ResizeNotes { channel, notes } => self.resize_notes(*channel, notes)?,
            Edit::SetNoteVolumes { channel, notes } => self.set_note_volumes(*channel, notes)?,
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
            Edit::PutPattern { pattern, clips } => self.put_pattern(pattern, clips)?,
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

    fn insert_channel(
        &mut self,
        props: &ChannelProps,
        index: Option<usize>,
        events: &[Ms],
        notes: &[Note],
    ) -> Result<(), EditError> {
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
            self.move_channel(id, to);
            if let Some(at) = self.priority(id) {
                self.settle_moved_channel(at);
            }
        }
        Ok(())
    }

    fn delete_channel(&mut self, id: ChannelId) -> Result<(), EditError> {
        if self.channel(id).is_none() {
            return Err(EditError::NoChannel(id));
        }
        self.channels.retain(|c| c.id != id);
        // Overrides that name the channel stay: ids are never reused, so they
        // are inert, and undo brings them back to life with the channel.
        let gone = crate::FallbackTarget::Channel(id);
        if self.fallback == gone {
            self.fallback = crate::FallbackTarget::None;
        }
        for d in &mut self.diffs {
            if d.fallback == gone {
                d.fallback = crate::FallbackTarget::None;
            }
        }
        Ok(())
    }

    fn move_base_events(
        &mut self,
        events: &[(ChannelId, Ms)],
        delta: Ms,
        rows: i32,
    ) -> Result<(), EditError> {
        let moved = self.moved_events(events, delta, rows)?;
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
                n.time = n.time.checked_add(delta).ok_or(EditError::TimeOverflow)?;
                shifted.push(n);
            }
            self.channel_mut(to)
                .ok_or(EditError::NoChannel(to))?
                .add_notes(shifted);
        }
        self.carry_removals(events, &moved, &on_kept, &vec![false; events.len()]);
        Ok(())
    }

    fn add_diff_events(&mut self, file: &str, events: &[(ChannelId, Ms)]) -> Result<(), EditError> {
        for &(id, t) in events {
            let channel = self.channel(id).ok_or(EditError::NoChannel(id))?;
            // A difficulty can bring back a base moment it removed, nothing else
            // (keysounds.md §12.13): a moment carries no pitch on its own.
            if channel.is_instrument() && !channel.events.contains(&t) {
                return Err(EditError::InstrumentOverride);
            }
        }
        let d = self
            .diff_mut(file)
            .ok_or_else(|| EditError::NoDiff(file.to_owned()))?;
        for &(id, t) in events {
            d.add_event(id, t);
        }
        Ok(())
    }

    fn move_diff_events(
        &mut self,
        file: &str,
        events: &[(ChannelId, Ms)],
        delta: Ms,
        rows: i32,
    ) -> Result<(), EditError> {
        let moved = self.moved_events(events, delta, rows)?;
        for &(id, _) in events.iter().chain(&moved) {
            if self.is_instrument(id)? {
                return Err(EditError::InstrumentOverride);
            }
        }
        let d = self
            .diff_mut(file)
            .ok_or_else(|| EditError::NoDiff(file.to_owned()))?;
        for &(id, t) in events {
            d.remove_event(id, t);
        }
        for (id, t) in moved {
            d.add_event(id, t);
        }
        Ok(())
    }

    fn add_override(&mut self, file: &str, value: &Override) -> Result<(), EditError> {
        // keysounds.md §12.13: no pitchless moments into or out of an instrument channel.
        let refused = match value {
            Override::AddEvent { channel, .. } => self.is_instrument(*channel)?,
            Override::RemoveEvent { channel, .. } | Override::MuteChannel { channel, .. } => {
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
            .ok_or_else(|| EditError::NoDiff(file.to_owned()))?;
        d.overrides.push(value.clone());
        Ok(())
    }

    fn move_notes(
        &mut self,
        id: ChannelId,
        notes: &[NoteKey],
        delta: Ms,
        keys: i32,
    ) -> Result<(), EditError> {
        // Notes a difficulty hid stay hidden where they land (D-120): each moment
        // the notes leave, where they land, and whether notes stay behind.
        let mut from: Vec<(ChannelId, Ms)> = notes.iter().map(|&(time, _)| (id, time)).collect();
        from.sort_unstable();
        from.dedup();
        let to: Vec<(ChannelId, Ms)> = from
            .iter()
            .filter_map(|&(c, t)| Some((c, t.checked_add(delta)?)))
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
        let vacated = |hit: (ChannelId, Ms)| from.iter().zip(&stays).any(|(&f, &s)| f == hit && !s);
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
            n.time = n.time.checked_add(delta).ok_or(EditError::TimeOverflow)?;
            n.key = u8::try_from(i32::from(n.key) + keys)
                .ok()
                .filter(|&k| k <= 127)
                .ok_or(EditError::KeyOutOfRange)?;
        }
        channel.add_notes(moved);
        if delta != 0 {
            self.carry_removals(&from, &to, &on_kept, &stays);
        }
        Ok(())
    }

    fn resize_notes(&mut self, id: ChannelId, notes: &[(NoteKey, Ms)]) -> Result<(), EditError> {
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
        Ok(())
    }

    fn set_note_volumes(
        &mut self,
        id: ChannelId,
        notes: &[(NoteKey, f32)],
    ) -> Result<(), EditError> {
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
        Ok(())
    }

    fn put_pattern(&mut self, pattern: &Pattern, clips: &[Clip]) -> Result<(), EditError> {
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
        Ok(())
    }
}
