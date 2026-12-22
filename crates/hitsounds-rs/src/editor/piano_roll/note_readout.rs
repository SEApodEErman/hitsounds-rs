//! The words for what is under the pointer, and the box that types a velocity.

use super::{
    PianoRoll,
    note_input::Gesture,
    roll_layout::{Frame, key_name},
};
use crate::editor::{
    ruler,
    timeline::{Timeline, Tool, edit},
};
use crate::{
    i18n, shortcuts, theme as t,
    views::Emit,
    widgets::{self, Hint},
};
use eframe::egui::{self, Align2, Id, Pos2, Sense, pos2, vec2};
use hs_core::{Edit, Note, NoteKey};

pub(super) struct VelocityEntry {
    pub(super) note: NoteKey,
    /// The field has yet to be opened with the note's value.
    pub(super) fresh: bool,
}

fn entry_id() -> Id {
    Id::new("piano-roll-velocity-entry")
}

impl PianoRoll {
    pub(super) fn readout(
        &self,
        timeline: &Timeline,
        frame: &Frame<'_>,
        point: Pos2,
        on: Option<Note>,
    ) -> String {
        let channel = frame.channel;
        if let Some(Gesture::Velocity {
            last, moved: true, ..
        }) = &self.gesture
        {
            let volume = frame.layout.velocity_at(last.y);
            return i18n::tf(
                "piano-velocity-value",
                &[("velocity", (volume * 100.0).round().into())],
            );
        }
        if frame.layout.velocity.contains(point) {
            return match self
                .bar_at(timeline, frame, point.x)
                .first()
                .and_then(|&id| channel.note(id))
            {
                Some(note) => i18n::tf(
                    "piano-note-velocity",
                    &[
                        ("note", key_name(channel, note.key).into()),
                        ("time", ruler::timecode(f64::from(note.time)).into()),
                        ("velocity", (note.volume * 100.0).round().into()),
                    ],
                ),
                None => i18n::t("piano-velocity"),
            };
        }
        if let Some(note) = on {
            return i18n::tf(
                "piano-note",
                &[
                    ("note", key_name(channel, note.key).into()),
                    ("time", ruler::timecode(f64::from(note.time)).into()),
                    ("length", note.length.into()),
                    ("velocity", (note.volume * 100.0).round().into()),
                ],
            );
        }
        let time = timeline.viewport.time(frame.layout.notes, point.x);
        match frame.key_at(point.y, self.scroll) {
            Some(key) => i18n::tf(
                if channel.instrument.as_ref().is_some_and(|s| s.has_key(key)) {
                    "piano-key-at"
                } else {
                    "piano-key-at-no-sample"
                },
                &[
                    ("note", key_name(channel, key).into()),
                    (
                        "time",
                        ruler::timecode(f64::from(timeline.snap(frame.view, time))).into(),
                    ),
                ],
            ),
            None => ruler::timecode(time),
        }
    }

    pub(super) fn hint(
        &self,
        timeline: &Timeline,
        frame: &Frame<'_>,
        point: Pos2,
        on: Option<Note>,
        edge: bool,
    ) -> Hint {
        let line = Hint::new(self.hover.clone());
        if !frame.editable {
            let label = frame
                .view
                .layer
                .file
                .as_deref()
                .and_then(|f| frame.view.project.diff(f))
                .map_or_else(|| i18n::t("piano-this-difficulty"), |d| d.label.clone());
            return Hint::new(i18n::tf(
                "piano-edited-on-base",
                &[("difficulty", label.into())],
            ))
            .key(
                i18n::t("key-delete-tool"),
                i18n::t("piano-do-remove-moment"),
            )
            .key(
                i18n::t("key-right-click"),
                i18n::t("piano-do-remove-moment"),
            );
        }
        if frame.layout.velocity.contains(point) {
            return line
                .key(i18n::t("key-drag"), i18n::t("piano-do-set-velocity"))
                .key(i18n::t("key-drag-across"), i18n::t("piano-do-draw-line"))
                .key(i18n::t("key-double-click"), i18n::t("canvas-do-type-value"));
        }
        match (timeline.tool, on) {
            (Tool::Delete, _) => line.key(
                i18n::t("key-click-or-drag"),
                i18n::t("piano-do-delete-notes"),
            ),
            (Tool::Paint, _) => line
                .key(i18n::t("key-drag"), i18n::t("piano-do-paint"))
                .key(i18n::t("key-right-click"), i18n::t("canvas-do-delete")),
            (_, Some(_)) if edge => line
                .key(i18n::t("key-drag"), i18n::t("piano-do-resize"))
                .key(i18n::t("key-right-click"), i18n::t("canvas-do-delete")),
            (_, Some(_)) => line
                .key(i18n::t("key-drag"), i18n::t("canvas-do-move"))
                .key(
                    shortcuts::t("key-ctrl-click"),
                    i18n::t("canvas-do-add-to-selection"),
                )
                .key(i18n::t("key-right-click"), i18n::t("canvas-do-delete")),
            (Tool::Draw, None) => line
                .key(i18n::t("key-click"), i18n::t("piano-do-place-note"))
                .key(i18n::t("key-drag"), i18n::t("canvas-do-select"))
                .key(i18n::t("key-wheel"), i18n::t("canvas-do-seek")),
            (Tool::Select, None) => line
                .key(i18n::t("key-drag"), i18n::t("piano-do-select-notes"))
                .key(i18n::t("key-wheel"), i18n::t("canvas-do-seek")),
        }
    }

    /// The field a double-click on a velocity bar opens over it (D-93).
    pub(super) fn velocity_entry(
        &mut self,
        ctx: &egui::Context,
        timeline: &Timeline,
        frame: &Frame<'_>,
        emit: Emit<'_>,
    ) {
        let Some(entry) = &mut self.entry else {
            return;
        };
        let Some(note) = frame.channel.note(entry.note).copied() else {
            self.entry = None;
            return;
        };
        let id = entry_id();
        if entry.fresh {
            if ctx.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
                ctx.request_repaint();
                return;
            }
            entry.fresh = false;
            widgets::open_percent_entry(ctx, id, note.volume);
        }
        let layout = frame.layout;
        let at = pos2(
            timeline
                .viewport
                .x(layout.velocity, f64::from(note.time))
                .clamp(layout.velocity.left(), layout.velocity.right()),
            layout.velocity_y(note.volume) - t::BUBBLE_OFFSET,
        );
        let mut typed = None;
        egui::Area::new(id.with("area"))
            .order(egui::Order::Foreground)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(at)
            .show(ctx, |ui| {
                t::bubble().show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(vec2(34.0, 18.0), Sense::hover());
                        typed = widgets::percent_entry(ui, rect, id, note.volume, t::TEXT).1;
                        ui.label(
                            egui::RichText::new("%")
                                .monospace()
                                .size(t::META_SIZE)
                                .color(t::DIM),
                        );
                    });
                });
            });
        if widgets::percent_entry_open(ctx, id) {
            return;
        }
        let key = entry.note;
        self.entry = None;
        if let Some(volume) = typed.map(|v| ((v * 100.0).round() / 100.0).clamp(0.0, 1.0))
            && volume != note.volume
        {
            self.last_volume = volume;
            edit(
                emit,
                Edit::SetNoteVolumes {
                    channel: frame.channel.id,
                    notes: vec![(key, volume)],
                },
            );
        }
    }
}
