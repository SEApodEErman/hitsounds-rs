//! Selecting hits, and copying, cutting, pasting and deleting them.

use super::{Timeline, edit};
use crate::editor::{render_data::Hit, ruler};
use crate::{i18n, views::Emit, worker::ProjectView};
use eframe::egui;
use hs_core::{Channel, ChannelId, Edit, Note};
use hs_session::Clock;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy)]
pub(in crate::editor) enum Clip {
    Copy,
    Cut,
    Paste,
}

/// What was last copied from the lanes, ready to paste.
#[derive(Default)]
pub(super) struct HitClipboard {
    /// Copied hits as (channel, ms after the earliest copied hit) (D-88). It outlives
    /// layer switches, so hits copy between the base layer and difficulties.
    hits: Vec<Hit>,
    /// The notes of copied instrument moments, timed like `hits`, so a paste
    /// brings their pitches back (D-96).
    notes: Vec<(ChannelId, Note)>,
    /// Text for the system clipboard, written on the next frame. Without text there,
    /// egui-winit sends no paste event for Ctrl+V at all.
    pub(super) text: Option<String>,
}

/// egui-winit turns Ctrl+C/X/V into clipboard events. The app already leaves
/// these to a focused text field. Consume them once for the active surface.
pub(in crate::editor) fn take_clipboard(ctx: &egui::Context) -> Option<Clip> {
    ctx.input_mut(|input| {
        let mut found = None;
        input.events.retain(|event| {
            found = Some(match event {
                egui::Event::Copy => Clip::Copy,
                egui::Event::Cut => Clip::Cut,
                egui::Event::Paste(_) => Clip::Paste,
                _ => return true,
            });
            false
        });
        found
    })
}

impl Timeline {
    /// Selects every hit that shows: a folded group's hits stay out, as in a box
    /// select, so Delete or a drag never changes hits that can't be seen (D-177).
    pub fn select_all(&mut self, view: &ProjectView) {
        self.clips.release();
        self.editing_notes = false;
        let project = &view.project;
        self.selection = project
            .channels
            .iter()
            .zip(&view.layer.lanes)
            .filter(|(channel, _)| {
                !channel
                    .group
                    .and_then(|id| project.group(id))
                    .is_some_and(|group| group.folded)
            })
            .flat_map(|(channel, lane)| lane.hits.iter().map(move |&time| (channel.id, time)))
            .collect();
    }

    pub fn delete_selection(&mut self, view: &ProjectView, emit: Emit<'_>) {
        if self.selection.is_empty() {
            return;
        }
        edit(
            emit,
            Edit::RemoveEvents {
                diff: view.layer.file.clone(),
                events: self.selection.iter().copied().collect(),
            },
        );
        self.selection.clear();
    }

    /// Copies the selection, keeping each hit's channel and its distance from the
    /// earliest one (D-88).
    pub fn copy_selection(&mut self, view: &ProjectView) {
        let Some(range) = self.range() else {
            return;
        };
        self.clipboard.hits = self
            .selection
            .iter()
            .map(|&(id, time)| (id, time - range.start))
            .collect();
        self.clipboard.notes = self
            .selection
            .iter()
            .filter_map(|&(id, time)| Some((id, view.project.channel(id)?.notes_at(time))))
            .flat_map(|(id, notes)| {
                notes.iter().map(move |note| {
                    (
                        id,
                        Note {
                            time: note.time - range.start,
                            ..*note
                        },
                    )
                })
            })
            .collect();
        let count = self.clipboard.hits.len();
        self.clipboard.text = Some(i18n::tf("canvas-hits-copied", &[("count", count.into())]));
    }

    pub fn cut_selection(&mut self, view: &ProjectView, emit: Emit<'_>) {
        self.copy_selection(view);
        self.delete_selection(view, emit);
    }

    /// Copies the selected clips while the Clips strip owns the selection, else the
    /// selected hits (D-206).
    pub fn copy_any(&mut self, view: &ProjectView) {
        if self.clips.owns_copy(view) {
            if let Some(text) = self.clips.copy(view) {
                self.clipboard.text = Some(text);
            }
        } else {
            self.copy_selection(view);
        }
    }

    /// [`Timeline::copy_any`], then deletes what it copied.
    pub fn cut_any(&mut self, view: &ProjectView, emit: Emit<'_>) {
        if self.clips.owns_copy(view) {
            self.copy_any(view);
            self.clips.delete_selected(emit);
        } else {
            self.cut_selection(view, emit);
        }
    }

    /// Pastes clips at the snapped playhead when they were copied on the strip used
    /// last, else hits (D-206).
    pub fn paste_any(&mut self, view: &ProjectView, clock: &Clock, emit: Emit<'_>) {
        if self.clips.owns_paste() {
            let at = self.snap(view, clock.position_ms);
            self.clips.paste(view, at, emit);
        } else {
            self.paste(view, clock, emit);
        }
    }

    /// How many hits a paste would place.
    pub fn clipboard_len(&self) -> usize {
        self.clipboard.hits.len()
    }

    /// Pastes the copied hits with the earliest at the snapped playhead (D-88). On each
    /// channel the clipboard holds, the pasted span replaces what was there: hits
    /// between the first and last pasted time that are not part of the paste go. It is
    /// one edit, so one undo puts every replaced hit back. The pasted hits become the
    /// selection, ready to be dragged into place.
    pub fn paste(&mut self, view: &ProjectView, clock: &Clock, emit: Emit<'_>) {
        let at = self.snap(view, clock.position_ms);
        let diff = view.layer.file.clone();
        let instrument =
            |id: ChannelId| view.project.channel(id).is_some_and(Channel::is_instrument);
        let pasted: BTreeSet<Hit> = self
            .clipboard
            .hits
            .iter()
            // A channel deleted since the copy is skipped; ids are never reused.
            .filter(|(id, _)| view.layer.rows.contains_key(id))
            // Notes are written on the base layer only (keysounds.md §12.13).
            .filter(|(id, _)| diff.is_none() || !instrument(*id))
            .filter_map(|&(id, offset)| Some((id, at.checked_add(offset)?)))
            .collect();
        let Some(end) = pasted.iter().map(|&(_, time)| time).max() else {
            return;
        };
        let channels: BTreeSet<ChannelId> = pasted.iter().map(|&(id, _)| id).collect();
        let replaced: Vec<Hit> = channels
            .into_iter()
            .filter_map(|id| Some((id, &view.layer.lanes.get(*view.layer.rows.get(&id)?)?.hits)))
            .flat_map(|(id, hits)| {
                hits[ruler::visible(hits, f64::from(at), f64::from(end), |time| *time)]
                    .iter()
                    .map(move |&time| (id, time))
            })
            // A pasted moment replaces the notes already at its time.
            .filter(|hit| instrument(hit.0) || !pasted.contains(hit))
            .collect();
        let added: Vec<Hit> = pasted
            .iter()
            .copied()
            .filter(|hit| !instrument(hit.0) && !view.layer.contains(hit))
            .collect();
        let mut notes: BTreeMap<ChannelId, Vec<Note>> = BTreeMap::new();
        for &(id, note) in &self.clipboard.notes {
            if let Some(time) = at.checked_add(note.time)
                && pasted.contains(&(id, time))
            {
                notes.entry(id).or_default().push(Note { time, ..note });
            }
        }
        let mut edits = Vec::new();
        if !replaced.is_empty() {
            edits.push(Edit::RemoveEvents {
                diff: diff.clone(),
                events: replaced,
            });
        }
        if !added.is_empty() {
            edits.push(Edit::AddEvents {
                diff,
                events: added,
            });
        }
        edits.extend(
            notes
                .into_iter()
                .map(|(channel, notes)| Edit::AddNotes { channel, notes }),
        );
        if edits.is_empty()
            || crate::editor::clips::guard_edit(
                view,
                self.clips.in_place,
                Edit::Batch { edits },
                emit,
            )
        {
            self.selection = pasted;
        }
    }

    pub fn place_at_playhead(&mut self, view: &ProjectView, clock: &Clock, emit: Emit<'_>) {
        if let Some(channel) = self.channel {
            let time = self.snap(view, clock.position_ms);
            self.place(view, (channel, time), emit);
        }
    }
}
