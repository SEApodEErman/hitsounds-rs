//! Drawing the keys, grid, notes and velocity bars.

use super::{
    KEY_HEIGHT, PianoRoll,
    note_input::Gesture,
    roll_layout::{Frame, KEYBOARD_WIDTH, is_black, key_name},
};
use crate::editor::{
    ruler::{self, Ticks},
    timeline::{Timeline, Tool, Viewport},
};
use crate::{i18n, theme as t};
use eframe::egui::{
    self, Align2, Color32, FontId, Id, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Ui,
    pos2, vec2,
};
use hs_core::{Ms, Note, NoteKey};
use std::collections::BTreeSet;

pub(super) fn paint(
    ui: &Ui,
    roll: &PianoRoll,
    timeline: &Timeline,
    frame: &Frame<'_>,
    hover: Option<Pos2>,
    reduced: bool,
) {
    let layout = frame.layout;
    let channel = frame.channel;
    let painter = ui.painter();
    let viewport = timeline.viewport;
    let from = viewport.time(layout.notes, layout.notes.left());
    let until = viewport.time(layout.notes, layout.notes.right());
    let view = frame.view;
    let notes_p = painter.with_clip_rect(layout.notes);
    let color = t::channel_color(&channel.color);

    key_rows(painter, &notes_p, roll, frame, hover);
    // Beat lines, as on the timeline.
    view.layer
        .grid
        .colored_ticks(from, until, viewport.scale, timeline.divisor, |tick| {
            let x = viewport.x(layout.notes, tick.time);
            let color = if tick.bar.is_some() {
                t::EDGE_STRONG.gamma_multiply(0.75)
            } else if tick.beat {
                t::EDGE.gamma_multiply(0.7)
            } else {
                tick.color.gamma_multiply(0.07)
            };
            painter.vline(
                x,
                layout.notes.top()..=layout.velocity.bottom(),
                t::stroke(color),
            );
        });
    let guides = roll.guides(view);
    if let Some((times, _)) = &guides {
        guide_lines(
            &notes_p,
            frame,
            &viewport,
            &times[ruler::visible(times, from, until, |t| *t)],
        );
    }
    let heard = |time: Ms| -> bool {
        if view.layer.file.is_some() {
            return !view.layer.orphans.contains(&(channel.id, time));
        }
        let Some((times, leniency)) = &guides else {
            return true;
        };
        ruler::nearest(times, f64::from(time), |t| *t, leniency.max(0.5)).is_some()
    };
    let hovered = hover.and_then(|p| roll.note_at(timeline, frame, p));
    notes(
        &notes_p,
        roll,
        timeline,
        frame,
        hovered,
        (from, until),
        heard,
        reduced,
    );
    drafts(&notes_p, roll, timeline, frame, color);
    // A preview of where a click would place a note (Draw).
    if frame.editable
        && roll.gesture.is_none()
        && timeline.tool == Tool::Draw
        && let Some(point) = hover.filter(|p| layout.notes.contains(*p))
        && hovered.is_none()
        && let Some(key) = frame.key_at(point.y, roll.scroll)
    {
        let time = timeline.snap(view, viewport.time(layout.notes, point.x));
        let note = Note {
            time,
            key,
            length: roll.length(view, time),
            volume: 1.0,
        };
        if let Some(rect) = roll.note_rect(timeline, frame, &note) {
            // Amber where the sound has no sample, before the click makes a silent note.
            let has_sample = channel.instrument.as_ref().is_some_and(|s| s.has_key(key));
            let outline = if has_sample {
                color.gamma_multiply(0.55)
            } else {
                t::WARNING
            };
            notes_p.rect_stroke(rect, 2, t::stroke(outline), StrokeKind::Inside);
        }
    }
    if channel.notes.is_empty() {
        empty_hint(&notes_p, frame);
    }
    // D-117: in a difficulty, say what can be done here in a tinted strip over the
    // notes, where it has room, rather than cut short in the header.
    if let Some(file) = view.layer.file.as_deref() {
        difficulty_strip(ui, &notes_p, frame, file);
    }

    velocity(ui, roll, timeline, frame, hover, color);

    // Scrollbar and playhead.
    let max = frame.max_scroll();
    painter.rect_filled(layout.vscroll, 0, t::STAGE);
    if max > 0.0 {
        let rect = layout.vscroll;
        let height = (rect.height() / (rect.height() + max)).clamp(0.08, 1.0) * rect.height();
        let top = rect.top() + roll.scroll / max * (rect.height() - height).max(1.0);
        let grabbed = matches!(roll.gesture, Some(Gesture::Scroll { .. }));
        painter.rect_filled(
            Rect::from_min_size(
                pos2(rect.left() + 2.0, top),
                vec2(rect.width() - 4.0, height),
            ),
            t::SMALL,
            if grabbed { t::DIM } else { t::EDGE },
        );
    }
    let accent = if view.layer.file.is_some() {
        t::DIFFICULTY
    } else {
        t::ACCENT
    };
    let x = viewport.x(layout.notes, frame.clock.position_ms);
    if layout.notes.x_range().contains(x) {
        painter.vline(
            x,
            layout.notes.top()..=layout.velocity.bottom(),
            t::stroke(accent),
        );
    }
}

/// The keyboard and the rows of its keys. A key the sound has no sample for is marked.
fn key_rows(
    painter: &Painter,
    notes_p: &Painter,
    roll: &PianoRoll,
    frame: &Frame<'_>,
    hover: Option<Pos2>,
) {
    let layout = frame.layout;
    let channel = frame.channel;
    let keys_p = painter.with_clip_rect(layout.keys);
    notes_p.rect_filled(layout.notes, 0, t::BASE);
    keys_p.rect_filled(layout.keys, 0, t::CHROME);
    let first = (roll.scroll / KEY_HEIGHT).floor().max(0.0) as usize;
    let last = (((roll.scroll + layout.notes.height()) / KEY_HEIGHT).ceil() as usize)
        .min(frame.rows.keys.len());
    let has = |key: u8| channel.instrument.as_ref().is_some_and(|s| s.has_key(key));
    let hovered_key = hover
        .filter(|p| layout.keys.contains(*p))
        .and_then(|p| frame.key_at(p.y, roll.scroll));
    for index in first..last {
        let key = frame.rows.keys[index];
        let top = frame.row_top(index, roll.scroll);
        let row = Rect::from_min_max(
            pos2(layout.notes.left(), top),
            pos2(layout.notes.right(), top + KEY_HEIGHT),
        );
        if is_black(key) {
            notes_p.rect_filled(row, 0, t::STAGE);
        }
        let line = if key.is_multiple_of(12) {
            t::EDGE
        } else {
            t::GRID
        };
        notes_p.hline(row.x_range(), row.bottom() - t::HAIRLINE, t::stroke(line));
        // The keyboard column: a strip of white and black keys at its right edge, with
        // each key's name in the source's convention beside it, greyed where the source
        // has no sample (keysounds.md §12.5).
        let strip = Rect::from_min_max(
            pos2(
                (layout.keys.right() - KEYBOARD_WIDTH).max(layout.keys.left()),
                top,
            ),
            pos2(layout.keys.right() - t::HAIRLINE, top + KEY_HEIGHT),
        );
        let present = has(key);
        let hovered = hovered_key == Some(key);
        let fill = match (is_black(key), present) {
            (false, true) => Color32::from_gray(200),
            (true, true) => Color32::from_gray(34),
            (false, false) => Color32::from_gray(78),
            (true, false) => Color32::from_gray(24),
        };
        let fill = if hovered {
            fill.lerp_to_gamma(t::ACCENT, 0.4)
        } else {
            fill
        };
        if is_black(key) {
            // A black key sits over the white ones: their colour shows past its end.
            keys_p.rect_filled(strip, 0, Color32::from_gray(if present { 200 } else { 78 }));
            let width = strip.width() * 0.6;
            keys_p.rect_filled(
                Rect::from_min_size(strip.min, vec2(width, strip.height())),
                1,
                fill,
            );
        } else {
            keys_p.rect_filled(strip, 0, fill);
        }
        // One row per key, so every key gets its edge; folded rows skip keys anyway.
        keys_p.hline(
            strip.x_range(),
            strip.bottom() - t::HAIRLINE,
            t::stroke(Color32::from_gray(if key.is_multiple_of(12) {
                90
            } else {
                140
            })),
        );
        let name = if is_black(key) { t::DIM } else { t::MUTED };
        keys_p.text(
            pos2(strip.left() - t::GAP, strip.center().y),
            Align2::RIGHT_CENTER,
            key_name(channel, key),
            FontId::monospace(t::META_SIZE - 1.0),
            if !present {
                t::DIM.gamma_multiply(0.6)
            } else if key.is_multiple_of(12) || hovered {
                t::TEXT
            } else {
                name
            },
        );
    }
    keys_p.vline(
        layout.keys.right() - t::HAIRLINE,
        layout.keys.y_range(),
        t::stroke(t::EDGE),
    );
}

/// The times of the objects behind the notes (keysounds.md §12.5).
fn guide_lines(notes_p: &Painter, frame: &Frame<'_>, viewport: &Viewport, times: &[Ms]) {
    let layout = frame.layout;
    let tint = if frame.view.layer.file.is_some() {
        t::DIFFICULTY
    } else {
        t::MATCHED
    };
    let mut last_x = f32::NEG_INFINITY;
    for &time in times {
        let x = viewport.x(layout.notes, f64::from(time));
        if x - last_x >= 2.0 {
            notes_p.vline(
                x,
                layout.notes.y_range(),
                Stroke::new(1.0_f32, tint.gamma_multiply(0.22)),
            );
            last_x = x;
        }
    }
}

/// The notes in view. `heard` says whether a note lands on an object.
#[allow(clippy::too_many_arguments)] // Frame inputs are passed flat, as in the other views.
fn notes(
    notes_p: &Painter,
    roll: &PianoRoll,
    timeline: &Timeline,
    frame: &Frame<'_>,
    hovered: Option<Note>,
    (from, until): (f64, f64),
    heard: impl Fn(Ms) -> bool,
    reduced: bool,
) {
    let layout = frame.layout;
    let viewport = timeline.viewport;
    let view = frame.view;
    let channel = frame.channel;
    let color = t::channel_color(&channel.color);
    let missing: BTreeSet<NoteKey> = view
        .missing_keys
        .get(&channel.id)
        .map(|keys| keys.iter().copied().collect())
        .unwrap_or_default();
    let (_, removed) = frame.lane();
    let moving = roll.move_draft();
    let resizing = roll.resize_draft();
    let erasing: BTreeSet<NoteKey> = match &roll.gesture {
        Some(Gesture::Erase { notes, .. }) => notes.clone(),
        _ => BTreeSet::new(),
    };
    let mut mesh = Mesh::default();
    let mut outlines = Vec::new();
    let mut missing_marks = Vec::new();
    for note in PianoRoll::visible(frame, from, until) {
        let Some(mut rect) = roll.note_rect(timeline, frame, note) else {
            continue;
        };
        if rect.bottom() < layout.notes.top() || rect.top() > layout.notes.bottom() {
            continue;
        }
        let selected = roll.selection.contains(&note.id());
        if selected && let Some(delta) = resizing {
            let end = viewport.x(
                layout.notes,
                f64::from(note.time + (note.length + delta).max(1)),
            );
            rect.max.x = end.max(rect.min.x + 3.0);
        }
        let ghost = removed.binary_search(&note.time).is_ok();
        let doomed = erasing.contains(&note.id())
            || timeline.tool == Tool::Delete && hovered.is_some_and(|h| h.id() == note.id());
        let level = 0.45 + 0.55 * note.volume.clamp(0.0, 1.0);
        let fill = if ghost {
            None
        } else if selected && moving.is_some() || doomed {
            Some(color.gamma_multiply(0.3))
        } else if !heard(note.time) {
            // Orphaned: no object under it, so it's never heard there (workspace.md
            // workspace.md §5.3).
            None
        } else {
            Some(color.gamma_multiply(level))
        };
        match fill {
            Some(fill) => mesh.add_colored_rect(rect, fill),
            None => outlines.push((rect, color.gamma_multiply(if ghost { 0.3 } else { 0.8 }))),
        }
        if missing.contains(&note.id()) {
            outlines.push((rect, t::WARNING));
            missing_marks.push(pos2(rect.left() + 2.0, rect.center().y));
        }
        if doomed {
            outlines.push((rect.expand(1.0), t::ERROR));
        } else if selected {
            outlines.push((rect.expand(1.0), t::TEXT));
        }
        // A moment flashes as the playhead crosses it, as on the timeline.
        let age = frame.clock.position_ms - f64::from(note.time);
        let pulse_ms = t::HIT_PULSE_MS * frame.clock.rate.max(0.25);
        if !reduced && frame.clock.playing && (0.0..pulse_ms).contains(&age) {
            let pulse = (1.0 - age / pulse_ms) as f32;
            notes_p.rect_filled(
                rect.expand(pulse * 3.0),
                2,
                color.gamma_multiply(pulse * 0.3),
            );
        }
    }
    notes_p.add(Shape::mesh(mesh));
    for (rect, color) in outlines {
        notes_p.rect_stroke(rect, 2, t::stroke(color), StrokeKind::Inside);
    }
    for at in missing_marks {
        notes_p.text(
            at,
            Align2::LEFT_CENTER,
            "!",
            FontId::monospace(t::META_SIZE),
            t::WARNING,
        );
    }
}

/// What the gesture in progress would do: the moved notes, the painted ones, or the box.
fn drafts(
    notes_p: &Painter,
    roll: &PianoRoll,
    timeline: &Timeline,
    frame: &Frame<'_>,
    color: Color32,
) {
    let view = frame.view;
    let channel = frame.channel;
    if let Some((delta, keys)) = roll.move_draft() {
        for &(time, key) in &roll.selection {
            let Some(note) = channel.note((time, key)) else {
                continue;
            };
            let moved = Note {
                time: time + delta,
                key: (i32::from(key) + keys).clamp(0, 127) as u8,
                ..*note
            };
            if let Some(rect) = roll.note_rect(timeline, frame, &moved) {
                notes_p.rect(
                    rect,
                    2,
                    t::ACCENT.gamma_multiply(0.5),
                    Stroke::new(1.5_f32, t::TEXT),
                    StrokeKind::Inside,
                );
            }
        }
    }
    if let Some(Gesture::Paint { key, times, .. }) = &roll.gesture {
        for &time in times {
            let step = view
                .layer
                .grid
                .step_ms(f64::from(time), timeline.divisor)
                .round() as Ms;
            let note = Note {
                time,
                key: *key,
                length: step.max(1),
                volume: 1.0,
            };
            if let Some(rect) = roll.note_rect(timeline, frame, &note) {
                notes_p.rect_filled(rect, 2, color.gamma_multiply(0.7));
            }
        }
    }
    if let Some(Gesture::Box {
        start,
        end,
        dragged: true,
        ..
    }) = roll.gesture
    {
        notes_p.rect(
            Rect::from_two_pos(start, end),
            2,
            t::ACCENT.gamma_multiply(0.13),
            t::stroke(t::ACCENT),
            StrokeKind::Inside,
        );
    }
}

fn empty_hint(notes_p: &Painter, frame: &Frame<'_>) {
    let layout = frame.layout;
    let text = i18n::t(if frame.editable {
        "piano-no-notes"
    } else {
        "piano-no-notes-diff"
    });
    notes_p.text(
        pos2(
            layout.notes.left() + t::SPACE,
            layout.notes.top() + t::SPACE,
        ),
        Align2::LEFT_TOP,
        text,
        FontId::proportional(t::BODY_SIZE),
        t::MUTED,
    );
}

/// Says over the notes what can be done to them in a difficulty (D-117).
fn difficulty_strip(ui: &Ui, notes_p: &Painter, frame: &Frame<'_>, file: &str) {
    let layout = frame.layout;
    let label = frame
        .view
        .project
        .diff(file)
        .map_or(file, |d| d.label.as_str());
    let strip = Rect::from_min_size(
        layout.notes.left_bottom() - vec2(0.0, 22.0),
        vec2(layout.notes.width(), 22.0),
    );
    notes_p.rect_filled(strip, 0, t::DIFFICULTY.gamma_multiply(0.14));
    let mut job = egui::text::LayoutJob::simple_singleline(
        i18n::tf("piano-diff-strip", &[("difficulty", label.into())]),
        FontId::proportional(t::META_SIZE),
        t::DIFFICULTY,
    );
    job.wrap =
        egui::text::TextWrapping::truncate_at_width((strip.width() - 2.0 * t::SPACE).max(0.0));
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    notes_p.galley(
        pos2(
            strip.left() + t::SPACE,
            strip.center().y - galley.size().y / 2.0,
        ),
        galley,
        t::DIFFICULTY,
    );
}

pub(super) fn velocity(
    ui: &Ui,
    roll: &PianoRoll,
    timeline: &Timeline,
    frame: &Frame<'_>,
    hover: Option<Pos2>,
    color: Color32,
) {
    let layout = frame.layout;
    let p = ui.painter().with_clip_rect(layout.velocity);
    let viewport = timeline.viewport;
    p.rect_filled(layout.velocity, 0, t::STAGE);
    p.hline(
        layout.velocity.x_range(),
        layout.velocity.top() + 0.5,
        t::stroke(t::EDGE),
    );
    // The scale, as the Hit volume lane shows it.
    for (value, text) in [(0.5, "50%"), (1.0, "100%")] {
        let y = layout.velocity_y(value);
        p.hline(layout.velocity.x_range(), y, t::stroke(t::GRID));
        p.text(
            pos2(layout.velocity.right() - t::GAP, y + 1.0),
            Align2::RIGHT_TOP,
            text,
            FontId::monospace(t::META_SIZE - 1.0),
            t::DIM,
        );
    }
    let label = ui.painter().with_clip_rect(layout.label);
    label.rect_filled(layout.label, 0, t::CHROME);
    label.hline(
        layout.label.x_range(),
        layout.label.top() + 0.5,
        t::stroke(t::EDGE),
    );
    label.text(
        pos2(layout.label.left() + t::SPACE, layout.label.center().y),
        Align2::LEFT_CENTER,
        i18n::t("piano-velocity"),
        FontId::proportional(t::META_SIZE),
        t::MUTED,
    );
    label.vline(
        layout.label.right() - t::HAIRLINE,
        layout.label.y_range(),
        t::stroke(t::EDGE),
    );
    let from = viewport.time(layout.velocity, layout.velocity.left() - 4.0);
    let until = viewport.time(layout.velocity, layout.velocity.right() + 4.0);
    let draft = match &roll.gesture {
        Some(Gesture::Velocity {
            draft, moved: true, ..
        }) => Some(draft),
        _ => None,
    };
    let notes = &frame.channel.notes;
    let mut last_x = f32::NEG_INFINITY;
    for note in &notes[ruler::visible(notes, from, until, |n| n.time)] {
        let selected = roll.selection.contains(&note.id());
        let x = viewport.x(layout.velocity, f64::from(note.time));
        if x - last_x < 1.0 && !selected {
            continue;
        }
        last_x = x;
        let volume = draft
            .and_then(|d| d.get(&note.id()).copied())
            .unwrap_or(note.volume);
        let y = layout.velocity_y(volume);
        let tint = if selected {
            t::TEXT
        } else {
            color.gamma_multiply(if frame.live(note.time) { 0.9 } else { 0.3 })
        };
        p.vline(x, y..=layout.velocity.bottom(), Stroke::new(2.0_f32, tint));
        p.circle(pos2(x, y), 2.5, t::STAGE, Stroke::new(1.5_f32, tint));
    }
    // The value bubble (D-93): the value being drawn, or the bar under the pointer.
    let shown = match (&roll.gesture, hover) {
        (
            Some(Gesture::Velocity {
                moved: true, last, ..
            }),
            _,
        ) => {
            let v = layout.velocity_at(last.y);
            Some((pos2(last.x, layout.velocity_y(v)), v))
        }
        (None, Some(point)) if layout.velocity.contains(point) && roll.entry.is_none() => roll
            .bar_at(timeline, frame, point.x)
            .first()
            .and_then(|&id| frame.channel.note(id))
            .map(|n| {
                (
                    pos2(
                        viewport.x(layout.velocity, f64::from(n.time)),
                        layout.velocity_y(n.volume),
                    ),
                    n.volume,
                )
            }),
        _ => None,
    };
    if let Some((at, value)) = shown {
        let bubble = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            Id::new("piano-velocity-bubble"),
        ));
        let galley = bubble.layout_no_wrap(
            format!("{:.0}%", value * 100.0),
            FontId::monospace(t::META_SIZE + 1.0),
            t::TEXT,
        );
        let size = galley.size() + vec2(12.0, 6.0);
        let mut rect = Align2::CENTER_BOTTOM.anchor_size(pos2(at.x, at.y - t::BUBBLE_OFFSET), size);
        let shift = (layout.velocity.left() + 2.0 - rect.left()).max(0.0)
            + (layout.velocity.right() - 2.0 - rect.right()).min(0.0);
        rect = rect.translate(vec2(shift, 0.0));
        bubble.rect(
            rect,
            t::SMALL,
            t::RAISED,
            Stroke::new(1.0_f32, color.gamma_multiply(0.6)),
            StrokeKind::Inside,
        );
        bubble.galley(rect.min + vec2(6.0, 3.0), galley, t::TEXT);
    }
}
