//! What keys and menus do to the selected notes: copy, paste, transpose, group and delete.

use super::{PianoRoll, note_input::AUDITION_MS, surface_id};
use crate::editor::{
    ruler,
    timeline::{self, Clip, Timeline, edit},
};
use crate::{
    app::Intent,
    i18n,
    shortcuts::{self, Shortcut},
    views::Emit,
    worker::ProjectView,
};
use eframe::egui::{self, Key};
use hs_core::{Channel, Edit, Ms, Note, NoteKey};
use hs_session::Clock;
use std::collections::BTreeSet;

impl PianoRoll {
    pub(in crate::editor) fn clipboard_len(&self) -> usize {
        self.clipboard.len()
    }

    /// Clipboard commands follow the last editing surface through seeks and channel
    /// switches. Delete, Ctrl+A, Enter and the arrows require focus (D-108, keysounds.md
    /// keysounds.md §12.5).
    pub fn keys(
        &mut self,
        ctx: &egui::Context,
        view: &ProjectView,
        clock: &Clock,
        timeline: &Timeline,
        emit: Emit<'_>,
    ) {
        let Some(channel) = timeline.instrument(view) else {
            return;
        };
        self.switch_channel(channel.id);
        let group = ctx.input_mut(|i| shortcuts::pressed(i, Shortcut::GroupNotes));
        if group {
            self.group(view, channel, emit);
        }
        // Esc clears the notes as it clears the hits, wherever focus is: egui drops a
        // widget's focus on Esc before this runs. It's left for the timeline too.
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.selection.clear();
        }
        if timeline.editing_notes {
            let clip = timeline::take_clipboard(ctx);
            match clip {
                Some(Clip::Copy) => self.copy_selection(channel),
                Some(Clip::Cut) => self.cut_selection(view, channel, emit),
                Some(Clip::Paste) => self.paste(view, channel, clock, timeline, emit),
                None => {}
            }
            // Keep the roll focused after a clipboard action so an immediate transpose
            // or Delete acts on the pasted notes without an extra click (keysounds.md
            // keysounds.md §12.5).
            if clip.is_some() {
                ctx.memory_mut(|m| m.request_focus(surface_id()));
            }
        }
        if !ctx.memory(|m| m.has_focus(surface_id())) {
            return;
        }
        let pressed = ctx.input_mut(|input| {
            [
                Shortcut::SelectAll,
                Shortcut::DeleteSelection,
                Shortcut::PlaceHit,
                Shortcut::NoteUp,
                Shortcut::NoteDown,
                Shortcut::OctaveUp,
                Shortcut::OctaveDown,
            ]
            .into_iter()
            .find(|&action| shortcuts::pressed(input, action))
        });
        match pressed {
            Some(Shortcut::SelectAll) => self.select_all(view, channel),
            Some(Shortcut::DeleteSelection) => self.delete_selection(view, channel, emit),
            Some(Shortcut::PlaceHit) => {
                self.place_at_playhead(view, channel, clock, timeline, emit)
            }
            Some(
                action @ (Shortcut::NoteUp
                | Shortcut::NoteDown
                | Shortcut::OctaveUp
                | Shortcut::OctaveDown),
            ) => {
                let keys = match action {
                    Shortcut::NoteUp => 1,
                    Shortcut::NoteDown => -1,
                    Shortcut::OctaveUp => 12,
                    _ => -12,
                };
                self.transpose(view, channel, keys, emit);
            }
            _ => {}
        }
    }

    pub fn delete_selection(&mut self, view: &ProjectView, channel: &Channel, emit: Emit<'_>) {
        if self.selection.is_empty() {
            return;
        }
        let notes: Vec<NoteKey> = self.selection.iter().copied().collect();
        self.selection.clear();
        match view.layer.file.clone() {
            None => edit(
                emit,
                Edit::RemoveNotes {
                    channel: channel.id,
                    notes,
                },
            ),
            Some(file) => {
                let moments: BTreeSet<Ms> = notes
                    .iter()
                    .map(|&(time, _)| time)
                    .filter(|&time| view.layer.contains(&(channel.id, time)))
                    .collect();
                if !moments.is_empty() {
                    edit(
                        emit,
                        Edit::RemoveEvents {
                            diff: Some(file),
                            events: moments.into_iter().map(|t| (channel.id, t)).collect(),
                        },
                    );
                }
            }
        }
    }

    /// Moves the selection by `keys` semitones (keysounds.md §12.5); refused past MIDI
    /// 0–127.
    pub fn transpose(&mut self, view: &ProjectView, channel: &Channel, keys: i32, emit: Emit<'_>) {
        if view.layer.file.is_some() || self.selection.is_empty() {
            return;
        }
        let low = self
            .selection
            .iter()
            .map(|&(_, k)| i32::from(k))
            .min()
            .unwrap_or(0);
        let high = self
            .selection
            .iter()
            .map(|&(_, k)| i32::from(k))
            .max()
            .unwrap_or(0);
        if low + keys < 0 || high + keys > 127 {
            return;
        }
        let notes: Vec<NoteKey> = self.selection.iter().copied().collect();
        edit(
            emit,
            Edit::MoveNotes {
                channel: channel.id,
                notes: notes.clone(),
                delta: 0,
                keys,
            },
        );
        self.selection = notes
            .into_iter()
            .map(|(time, key)| (time, (i32::from(key) + keys) as u8))
            .collect();
        if let Some(&(time, key)) = self.selection.iter().next() {
            self.last_key = key;
            let length = channel
                .note((time, (i32::from(key) - keys) as u8))
                .map_or(AUDITION_MS, |n| n.length);
            self.hear(channel.id, key, length);
        }
    }

    /// Copies the selected notes, timed from the earliest (D-88).
    pub fn copy_selection(&mut self, channel: &Channel) {
        let Some(start) = self.selection.iter().map(|&(time, _)| time).min() else {
            return;
        };
        self.clipboard = self
            .selection
            .iter()
            .filter_map(|&id| channel.note(id))
            .map(|n| Note {
                time: n.time - start,
                ..*n
            })
            .collect();
        if !self.clipboard.is_empty() {
            // Put marker text on the OS clipboard so Windows Ctrl+V triggers
            // Event::Paste.
            self.clipboard_text = Some(i18n::tf(
                "piano-notes-copied",
                &[("count", self.clipboard.len().into())],
            ));
        }
    }

    pub fn select_all(&mut self, view: &ProjectView, channel: &Channel) {
        self.selection = channel
            .notes
            .iter()
            .filter(|n| view.layer.file.is_none() || view.layer.contains(&(channel.id, n.time)))
            .map(Note::id)
            .collect();
    }

    pub fn cut_selection(&mut self, view: &ProjectView, channel: &Channel, emit: Emit<'_>) {
        self.copy_selection(channel);
        self.delete_selection(view, channel, emit);
    }

    pub fn place_at_playhead(
        &mut self,
        view: &ProjectView,
        channel: &Channel,
        clock: &Clock,
        timeline: &Timeline,
        emit: Emit<'_>,
    ) {
        if view.layer.file.is_some() {
            return;
        }
        let time = timeline.snap(view, clock.position_ms);
        let note = Note {
            time,
            key: self.last_key,
            length: self.length(view, time),
            volume: self.last_volume,
        }
        .normalized();
        edit(
            emit,
            Edit::AddNotes {
                channel: channel.id,
                notes: vec![note],
            },
        );
        self.hear(channel.id, note.key, note.length);
        self.selection = BTreeSet::from([note.id()]);
    }

    /// Pastes with the earliest note at the snapped playhead (D-88). On this channel the
    /// pasted span replaces the notes that start inside it, as one undo step.
    pub fn paste(
        &mut self,
        view: &ProjectView,
        channel: &Channel,
        clock: &Clock,
        timeline: &Timeline,
        emit: Emit<'_>,
    ) {
        if view.layer.file.is_some() || self.clipboard.is_empty() {
            return;
        }
        let at = timeline.snap(view, clock.position_ms);
        let pasted: Vec<Note> = self
            .clipboard
            .iter()
            .filter_map(|n| {
                Some(Note {
                    time: at.checked_add(n.time)?,
                    ..*n
                })
            })
            .collect();
        if pasted.is_empty() {
            return;
        }
        let end = pasted.iter().map(|n| n.time).max().unwrap_or(at);
        let ids: BTreeSet<NoteKey> = pasted.iter().map(Note::id).collect();
        let replaced: Vec<NoteKey> = channel.notes
            [ruler::visible(&channel.notes, f64::from(at), f64::from(end), |n| n.time)]
        .iter()
        .map(Note::id)
        .filter(|id| !ids.contains(id))
        .collect();
        let mut edits = Vec::new();
        if !replaced.is_empty() {
            edits.push(Edit::RemoveNotes {
                channel: channel.id,
                notes: replaced,
            });
        }
        edits.push(Edit::AddNotes {
            channel: channel.id,
            notes: pasted,
        });
        edit(emit, Edit::Batch { edits });
        self.selection = ids;
    }

    /// Group selection (keysounds.md §12.5, §12.11): the selected notes are grouped into
    /// moments as import and export group hits. One undo step; the selection follows the
    /// notes.
    pub fn group(&mut self, view: &ProjectView, channel: &Channel, emit: Emit<'_>) {
        if view.layer.file.is_some() || self.selection.len() < 2 {
            emit(Intent::Notice(i18n::t("piano-group-needs-two")));
            return;
        }
        let notes: Vec<Note> = self
            .selection
            .iter()
            .filter_map(|&id| channel.note(id).copied())
            .collect();
        let leniency = view.project.export.grouping_leniency_ms.round() as Ms;
        let (grouped, moments) = hs_core::instrument::group_notes(&notes, leniency);
        let mut before = notes.clone();
        before.sort_by_key(Note::id);
        if grouped == before {
            emit(Intent::Notice(i18n::t("piano-nothing-to-group")));
            return;
        }
        emit(Intent::Notice(i18n::tf(
            "piano-grouped",
            &[("notes", notes.len().into()), ("count", moments.into())],
        )));
        let ids: Vec<NoteKey> = notes.iter().map(Note::id).collect();
        self.selection = grouped.iter().map(Note::id).collect();
        edit(
            emit,
            Edit::Batch {
                edits: vec![
                    Edit::RemoveNotes {
                        channel: channel.id,
                        notes: ids,
                    },
                    Edit::AddNotes {
                        channel: channel.id,
                        notes: grouped,
                    },
                ],
            },
        );
    }
}
