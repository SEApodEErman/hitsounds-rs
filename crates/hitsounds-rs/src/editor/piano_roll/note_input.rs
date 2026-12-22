//! Turns pointer input into gestures on notes and velocity bars. One edit goes out on
//! release (D-47).

use super::{
    KEY_HEIGHT, PianoRoll,
    note_readout::VelocityEntry,
    roll_header::toggle,
    roll_layout::{Frame, key_name},
    surface_id,
};
use crate::editor::{
    ruler,
    timeline::{Timeline, Tool, WheelArea, edit},
};
use crate::{
    i18n,
    shortcuts::{self, Shortcut},
    theme as t,
    views::Emit,
    widgets::{self, Hint},
    worker::ProjectView,
};
use eframe::egui::{
    self, CursorIcon, Id, Modifiers, PointerButton, Pos2, Rect, Sense, Ui, pos2, vec2,
};
use hs_core::{Edit, Ms, Note, NoteKey};
use std::collections::{BTreeMap, BTreeSet};

/// How close to a note's right end a press resizes it.
const EDGE_GRAB: f32 = 5.0;
/// How long a key plays when it is clicked or a note is placed.
pub(super) const AUDITION_MS: Ms = 600;

pub(super) enum Gesture {
    /// Drag on empty space: box select. A click without a drag places a note (Draw).
    Box {
        /// D-204: the press's song time on the shared view, so the box's first corner
        /// stays on its beat while the view scrolls.
        start_time: f64,
        /// Where the press was on screen: the drag threshold and edge arming count from it.
        start_screen: Pos2,
        /// The first corner on screen this frame, placed from `start_time`.
        start: Pos2,
        end: Pos2,
        /// The pointer went [`t::DRAG_THRESHOLD`] from the press: a box, not a click.
        dragged: bool,
        additive: bool,
        place: Option<(Ms, u8)>,
    },
    Move {
        start: Pos2,
        /// The press's song time less the grabbed note's (D-204), so the notes glide
        /// with the pointer while the view scrolls under it.
        grab_offset_ms: f64,
        anchor: NoteKey,
        /// Snapshot of the key rows at drag start so folded-mode extra keys don't shift indices mid-drag.
        base_keys: Vec<u8>,
        delta: Ms,
        keys: i32,
    },
    Resize {
        anchor: NoteKey,
        delta: Ms,
        /// Where the press was on screen, for edge arming (D-204).
        press: Pos2,
    },
    Paint {
        key: u8,
        times: BTreeSet<Ms>,
        last: f64,
        press: Pos2,
    },
    Erase {
        notes: BTreeSet<NoteKey>,
        /// Where the last frame's scan ended: its song time and its height, so a
        /// scrolling view misses no note (D-204).
        last_time: f64,
        last_y: f32,
        press: Pos2,
    },
    Velocity {
        start: Pos2,
        last: Pos2,
        draft: BTreeMap<NoteKey, f32>,
        moved: bool,
    },
    /// The pitch scrollbar, grabbed this far below its handle's top.
    Scroll { grab: f32 },
}

impl PianoRoll {
    pub(super) fn note_at(
        &self,
        timeline: &Timeline,
        frame: &Frame<'_>,
        point: Pos2,
    ) -> Option<Note> {
        if !frame.layout.notes.contains(point) {
            return None;
        }
        let time = timeline.viewport.time(frame.layout.notes, point.x);
        let reach = f64::from(EDGE_GRAB) / timeline.viewport.scale;
        Self::visible(frame, time - reach, time + reach)
            .iter()
            .rev()
            .find(|note| {
                self.note_rect(timeline, frame, note)
                    .is_some_and(|rect| rect.expand2(vec2(1.0, 0.0)).contains(point))
            })
            .copied()
    }

    /// The notes whose velocity bar is under `x` in the velocity lane: the nearest
    /// within reach, preferring a selected one. Every bar answers (D-113): an
    /// unselected bar near no selected one gives its whole chord.
    pub(super) fn bar_at(&self, timeline: &Timeline, frame: &Frame<'_>, x: f32) -> Vec<NoteKey> {
        let time = timeline.viewport.time(frame.layout.velocity, x);
        let reach = f64::from(t::HIT_RADIUS) / timeline.viewport.scale;
        let notes = &frame.channel.notes;
        let near = &notes[ruler::visible(notes, time - reach, time + reach, |n| n.time)];
        let closest = |selected_only: bool| {
            near.iter()
                .filter(|n| !selected_only || self.selection.contains(&n.id()))
                .min_by(|a, b| {
                    (f64::from(a.time) - time)
                        .abs()
                        .total_cmp(&(f64::from(b.time) - time).abs())
                })
        };
        if let Some(best) = closest(true) {
            // A chord's bars share an x: its selected ones move together.
            return frame
                .channel
                .notes_at(best.time)
                .iter()
                .filter(|n| self.selection.contains(&n.id()))
                .map(Note::id)
                .collect();
        }
        let Some(best) = closest(false) else {
            return Vec::new();
        };
        frame
            .channel
            .notes_at(best.time)
            .iter()
            .map(Note::id)
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn input(
        &mut self,
        ui: &mut Ui,
        frame: &Frame<'_>,
        timeline: &mut Timeline,
        ready: bool,
        reduced: bool,
        now: f64,
        emit: Emit<'_>,
    ) -> Option<Pos2> {
        let layout = frame.layout;
        let area = layout.notes.union(layout.velocity);
        let response = ui.interact(area, surface_id(), Sense::click_and_drag());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Other, ready, i18n::t("panel-piano"))
        });
        let keys = ui.interact(layout.keys, Id::new("piano-roll-keys"), Sense::click());
        let bar = ui.interact(
            layout.vscroll,
            Id::new("piano-roll-scroll"),
            Sense::click_and_drag(),
        );
        if !ready {
            self.gesture = None;
            return None;
        }
        if response.has_focus() {
            // The arrows transpose here; they must not move keyboard focus away.
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    surface_id(),
                    egui::EventFilter {
                        vertical_arrows: true,
                        horizontal_arrows: true,
                        ..Default::default()
                    },
                )
            });
        }
        self.wheel(ui, frame, timeline, reduced, now, emit);
        self.press_keys(ui, frame, timeline, &keys, &response);
        self.scrollbar(&bar, frame);

        let pointer = ui.input(|i| {
            (
                i.pointer.button_pressed(PointerButton::Primary),
                i.pointer.button_released(PointerButton::Primary),
                i.pointer.press_origin(),
                i.pointer.interact_pos(),
                i.modifiers,
                // A third quick click still types: egui counts it as a triple click.
                i.pointer.button_double_clicked(PointerButton::Primary)
                    || i.pointer.button_triple_clicked(PointerButton::Primary),
            )
        });
        if pointer.5
            && let Some(point) = pointer.3
            && layout.velocity.contains(point)
            && frame.editable
        {
            // D-93: a double-click on a bar types its value. Its first click only
            // grabbed the bar, so nothing changed.
            self.gesture = None;
            if let Some(&note) = self.bar_at(timeline, frame, point.x).first() {
                self.entry = Some(VelocityEntry { note, fresh: true });
            }
        } else if pointer.0
            && (response.is_pointer_button_down_on() || response.clicked())
            && let Some(origin) = pointer.2.or(pointer.3)
        {
            timeline.editing_notes = true;
            response.request_focus();
            self.begin(timeline, frame, origin, pointer.4);
        }
        if self.gesture.is_some() {
            timeline.hold_for_roll(ui.ctx());
        }
        if let Some(point) = pointer.3 {
            // D-204: the shared view scrolls first, on the timeline's rule, so this
            // frame's drag reads where the view went.
            if let Some(press) = self.edge_press() {
                let dt = ui.input(|i| i.stable_dt).min(0.1);
                if timeline.edge_scroll_armed(frame.view, layout.notes, press.x, point.x, dt) {
                    ui.ctx().request_repaint();
                }
            }
            self.drag(timeline, frame, point);
        }
        if pointer.1 {
            self.finish(timeline, frame, emit);
        }
        if response.secondary_clicked()
            && let Some(point) = pointer.3
        {
            timeline.editing_notes = true;
            response.request_focus();
            if let Some(note) = self.note_at(timeline, frame, point) {
                // D-51: right-click deletes with every tool.
                self.delete(frame, &[note.id()], emit);
                self.menu = false;
            } else {
                // On empty space it opens the menu for the selection (keysounds.md
                // keysounds.md §12.5).
                self.menu = layout.notes.contains(point);
            }
        }
        if self.menu {
            self.notes_menu(&response, frame, emit);
        }
        let hovered = response.hover_pos();
        if let Some(point) = hovered {
            let grab = self.grab_at(timeline, frame, point);
            let on = grab.map(|(note, _)| note);
            let edge = grab.is_some_and(|(_, edge)| edge);
            let cursor = match (&self.gesture, timeline.tool) {
                (Some(Gesture::Move { .. }), _) => CursorIcon::Grabbing,
                (Some(Gesture::Resize { .. }), _) => CursorIcon::ResizeHorizontal,
                _ if layout.velocity.contains(point) => CursorIcon::ResizeVertical,
                (_, Tool::Delete) => CursorIcon::NotAllowed,
                _ if !frame.editable => CursorIcon::Default,
                _ if edge => CursorIcon::ResizeHorizontal,
                _ if on.is_some() => CursorIcon::Grab,
                (_, Tool::Draw | Tool::Paint) => CursorIcon::Crosshair,
                (_, Tool::Select) => CursorIcon::Default,
            };
            ui.ctx().set_cursor_icon(cursor);
            self.hover = self.readout(timeline, frame, point, on);
            widgets::hint(ui.ctx(), self.hint(timeline, frame, point, on, edge));
        }
        hovered
    }

    /// The wheel scrolls the keys over the keyboard, and the shared view over the notes.
    fn wheel(
        &mut self,
        ui: &Ui,
        frame: &Frame<'_>,
        timeline: &mut Timeline,
        reduced: bool,
        now: f64,
        emit: Emit<'_>,
    ) {
        let layout = frame.layout;
        let hover = ui.input(|i| i.pointer.hover_pos());
        let inside = hover.filter(|p| layout.body.contains(*p));
        if let Some(point) = inside
            && !egui::Popup::is_any_open(ui.ctx())
            && self.gesture.is_none()
        {
            let page = layout.notes.height();
            if layout.keys.contains(point) || layout.vscroll.contains(point) {
                let turned: f32 = ui.input(|i| {
                    i.events
                        .iter()
                        .filter_map(|e| match e {
                            egui::Event::MouseWheel {
                                unit,
                                delta,
                                modifiers,
                            } if !modifiers.alt => Some(
                                delta.y
                                    * match unit {
                                        egui::MouseWheelUnit::Point => 1.0,
                                        egui::MouseWheelUnit::Line => 40.0,
                                        egui::MouseWheelUnit::Page => page,
                                    },
                            ),
                            _ => None,
                        })
                        .sum()
                });
                self.scroll = (self.scroll - turned).clamp(0.0, frame.max_scroll());
            } else {
                timeline.wheel_over(
                    ui,
                    WheelArea {
                        view: frame.view,
                        clock: frame.clock,
                        reduced,
                        plot: layout.notes,
                        page,
                        rack: None,
                    },
                    now,
                    emit,
                );
            }
        }
    }

    /// A click on the keyboard plays the key.
    fn press_keys(
        &mut self,
        ui: &Ui,
        frame: &Frame<'_>,
        timeline: &mut Timeline,
        keys: &egui::Response,
        response: &egui::Response,
    ) {
        if keys.clicked()
            && let Some(point) = keys.interact_pointer_pos()
            && let Some(key) = frame.key_at(point.y, self.scroll)
        {
            timeline.editing_notes = true;
            response.request_focus();
            self.hear(frame.channel.id, key, AUDITION_MS);
        }
        if let Some(point) = keys.hover_pos()
            && let Some(key) = frame.key_at(point.y, self.scroll)
        {
            let name = key_name(frame.channel, key);
            self.hover = if frame
                .channel
                .instrument
                .as_ref()
                .is_some_and(|s| s.has_key(key))
            {
                i18n::tf("piano-key", &[("note", name.into()), ("key", key.into())])
            } else {
                i18n::tf(
                    "piano-key-no-sample",
                    &[("note", name.into()), ("key", key.into())],
                )
            };
            widgets::hint(
                ui.ctx(),
                Hint::new(self.hover.clone())
                    .key(i18n::t("key-click"), i18n::t("piano-do-play"))
                    .key(i18n::t("key-wheel"), i18n::t("piano-do-scroll-keys")),
            );
        }
    }

    /// The menu of the selected notes (keysounds.md §12.5).
    fn notes_menu(&mut self, response: &egui::Response, frame: &Frame<'_>, emit: Emit<'_>) {
        let channel = frame.channel;
        let view = frame.view;
        response.context_menu(|ui| {
            ui.set_min_width(t::MENU_WIDTH - 40.0);
            let base = view.layer.file.is_none();
            let group = ui.add_enabled(
                base && self.selection.len() >= 2,
                egui::Button::new(i18n::t("piano-group"))
                    .shortcut_text(shortcuts::label(Shortcut::GroupNotes)),
            );
            if group.clicked() {
                self.group(view, channel, emit);
                ui.close();
            }
            let delete = ui.add_enabled(
                !self.selection.is_empty(),
                egui::Button::new(i18n::t(if base {
                    "piano-delete-selected"
                } else {
                    "piano-remove-moments"
                }))
                .shortcut_text(shortcuts::label(Shortcut::DeleteSelection)),
            );
            if delete.clicked() {
                self.delete_selection(view, channel, emit);
                ui.close();
            }
            if ui.button(i18n::t("piano-select-all")).clicked() {
                self.select_all(view, channel);
                ui.close();
            }
        });
    }

    /// Whether `point` grabs `note`'s end: from EDGE_GRAB inside it, or its right half
    /// when it is shorter than that, to EDGE_GRAB past it. However short a note is drawn,
    /// its end can be grabbed, and the left part of it still moves it.
    fn on_edge(&self, timeline: &Timeline, frame: &Frame<'_>, note: &Note, point: Pos2) -> bool {
        self.note_rect(timeline, frame, note).is_some_and(|rect| {
            let inside = EDGE_GRAB.min(rect.width() / 2.0);
            rect.y_range().contains(point.y)
                && (rect.right() - inside..=rect.right() + EDGE_GRAB).contains(&point.x)
        })
    }

    /// The note under `point`, and whether the point grabs its end. A point on no note
    /// but just past a note's end grabs that end, so a short note can be lengthened.
    fn grab_at(&self, timeline: &Timeline, frame: &Frame<'_>, point: Pos2) -> Option<(Note, bool)> {
        if let Some(note) = self.note_at(timeline, frame, point) {
            return Some((note, self.on_edge(timeline, frame, &note, point)));
        }
        if !frame.layout.notes.contains(point) {
            return None;
        }
        let time = timeline.viewport.time(frame.layout.notes, point.x);
        let reach = f64::from(EDGE_GRAB) / timeline.viewport.scale;
        Self::visible(frame, time - reach, time)
            .iter()
            .rev()
            .find(|note| self.on_edge(timeline, frame, note, point))
            .map(|&note| (note, true))
    }

    fn scrollbar(&mut self, bar: &egui::Response, frame: &Frame<'_>) {
        let max = frame.max_scroll();
        let rect = frame.layout.vscroll;
        if max <= 0.0 || rect.height() <= 0.0 {
            return;
        }
        let height = (rect.height() / (rect.height() + max)).clamp(0.08, 1.0) * rect.height();
        let span = (rect.height() - height).max(1.0);
        let top = rect.top() + self.scroll / max * span;
        if bar.drag_started()
            && let Some(point) = bar.interact_pointer_pos()
        {
            let grab = if (top..=top + height).contains(&point.y) {
                point.y - top
            } else {
                height / 2.0
            };
            self.gesture = Some(Gesture::Scroll { grab });
        }
        if (bar.clicked() || bar.dragged())
            && let Some(point) = bar.interact_pointer_pos()
        {
            let grab = match self.gesture {
                Some(Gesture::Scroll { grab }) => grab,
                _ => height / 2.0,
            };
            self.scroll = ((point.y - rect.top() - grab) / span).clamp(0.0, 1.0) * max;
        }
        if bar.drag_stopped() {
            self.gesture = None;
        }
    }

    fn begin(&mut self, timeline: &Timeline, frame: &Frame<'_>, point: Pos2, mods: Modifiers) {
        let layout = frame.layout;
        let ctrl = mods.ctrl || mods.command;
        let view = frame.view;
        if layout.velocity.contains(point) {
            if !frame.editable {
                return;
            }
            let bars = self.bar_at(timeline, frame, point.x);
            // D-113: grabbing a bar outside the selection selects its chord instead, so
            // the drag changes that chord only, as the selection rule then says.
            if !self.selection.is_empty() && bars.iter().any(|id| !self.selection.contains(id)) {
                self.selection = bars.iter().copied().collect();
            }
            let draft = bars
                .into_iter()
                .filter_map(|id| Some((id, frame.channel.note(id)?.volume)))
                .collect();
            self.gesture = Some(Gesture::Velocity {
                start: point,
                last: point,
                draft,
                moved: false,
            });
            return;
        }
        if !layout.notes.contains(point) {
            return;
        }
        let time = timeline.viewport.time(layout.notes, point.x);
        let note = self.note_at(timeline, frame, point);
        let key = frame.key_at(point.y, self.scroll);
        if !frame.editable {
            // In a difficulty only removing a moment works (keysounds.md §12.13);
            // selecting shows them.
            if timeline.tool == Tool::Delete && !ctrl && !mods.shift {
                self.gesture = Some(Gesture::Erase {
                    notes: note.iter().map(Note::id).collect(),
                    last_time: time,
                    last_y: point.y,
                    press: point,
                });
                return;
            }
            if let Some(note) = note {
                if ctrl {
                    toggle(&mut self.selection, note.id());
                } else {
                    self.selection = BTreeSet::from([note.id()]);
                }
                return;
            }
            self.gesture = Some(Gesture::Box {
                start_time: time,
                start_screen: point,
                start: point,
                end: point,
                dragged: false,
                additive: mods.shift || ctrl,
                place: None,
            });
            return;
        }
        match timeline.tool {
            Tool::Paint if !ctrl && !mods.shift => {
                let Some(key) = note.map(|n| n.key).or(key) else {
                    return;
                };
                self.selection.clear();
                let first = timeline.snap(view, time);
                self.hear(frame.channel.id, key, self.length(view, first));
                self.gesture = Some(Gesture::Paint {
                    key,
                    times: BTreeSet::from([first]),
                    last: time,
                    press: point,
                });
                return;
            }
            Tool::Delete if !ctrl && !mods.shift => {
                self.selection.clear();
                self.gesture = Some(Gesture::Erase {
                    notes: note.iter().map(Note::id).collect(),
                    last_time: time,
                    last_y: point.y,
                    press: point,
                });
                return;
            }
            _ => {}
        }
        // Just past a note's end grabs that end too, so a short note can be lengthened.
        let grab = match note {
            Some(note) => Some((note, self.on_edge(timeline, frame, &note, point))),
            None if !ctrl => self.grab_at(timeline, frame, point),
            None => None,
        };
        if let Some((note, edge)) = grab {
            if ctrl {
                toggle(&mut self.selection, note.id());
                return;
            }
            if !self.selection.contains(&note.id()) {
                self.selection = BTreeSet::from([note.id()]);
            }
            self.gesture = Some(if edge {
                Gesture::Resize {
                    anchor: note.id(),
                    delta: 0,
                    press: point,
                }
            } else {
                Gesture::Move {
                    start: point,
                    grab_offset_ms: time - f64::from(note.time),
                    anchor: note.id(),
                    base_keys: frame.rows.keys.clone(),
                    delta: 0,
                    keys: 0,
                }
            });
            return;
        }
        let place = (timeline.tool == Tool::Draw && !ctrl && !mods.shift)
            .then_some(key)
            .flatten()
            .map(|key| (timeline.snap(view, time), key));
        self.gesture = Some(Gesture::Box {
            start_time: time,
            start_screen: point,
            start: point,
            end: point,
            dragged: false,
            additive: mods.shift || ctrl,
            place,
        });
    }

    /// Where the held drag was pressed, for one that scrolls the view at an edge
    /// (D-204): a box, a move, a resize, a paint or an erase stroke.
    fn edge_press(&self) -> Option<Pos2> {
        match &self.gesture {
            Some(
                Gesture::Box {
                    start_screen: press,
                    ..
                }
                | Gesture::Move { start: press, .. }
                | Gesture::Resize { press, .. }
                | Gesture::Paint { press, .. }
                | Gesture::Erase { press, .. },
            ) => Some(*press),
            _ => None,
        }
    }

    /// The length a placed note gets: the last used one, or one beat to start with
    /// (keysounds.md §12.5).
    pub(super) fn length(&self, view: &ProjectView, at: Ms) -> Ms {
        if self.last_length > 0 {
            self.last_length
        } else {
            (view.layer.grid.step_ms(f64::from(at), 1).round() as Ms).max(1)
        }
    }

    fn drag(&mut self, timeline: &Timeline, frame: &Frame<'_>, point: Pos2) {
        let Some(mut gesture) = self.gesture.take() else {
            return;
        };
        let layout = frame.layout;
        let view = frame.view;
        // A box and a paint stroke stop at an edge while the view scrolls past it
        // (D-204).
        let x = point.x.clamp(layout.notes.left(), layout.notes.right());
        match &mut gesture {
            Gesture::Box {
                start_time,
                start_screen,
                start,
                end,
                dragged,
                ..
            } => {
                // D-204: the first corner follows its song time as the view scrolls.
                *start = pos2(
                    timeline.viewport.x(layout.notes, *start_time),
                    start_screen.y,
                );
                *end = pos2(x, point.y);
                *dragged |= point.distance(*start_screen) >= t::DRAG_THRESHOLD;
            }
            Gesture::Scroll { .. } => {}
            Gesture::Paint { times, last, .. } => {
                let time = timeline
                    .viewport
                    .time(layout.notes, x)
                    .clamp(0.0, view.length_ms);
                let until = last.max(time);
                let mut tick = f64::from(view.layer.grid.snap(last.min(time), timeline.divisor));
                for _ in 0..4096 {
                    if tick > until {
                        break;
                    }
                    // Whole ms as a click there gives, truncated like stable (D-171).
                    times.insert(view.layer.grid.snap(tick, timeline.divisor));
                    tick = view.layer.grid.step(tick, timeline.divisor, 1);
                }
                times.insert(timeline.snap(view, time));
                *last = time;
            }
            Gesture::Erase {
                notes,
                last_time,
                last_y,
                ..
            } => {
                // Every note the pointer crossed since the last frame, so a fast stroke
                // leaves none behind. The last frame's end is placed again by its song
                // time, since the view may have scrolled since (D-204).
                // D-204: keep the stroke on the edge as new notes scroll under it.
                let point = pos2(
                    point.x.clamp(layout.notes.left(), layout.notes.right()),
                    point.y,
                );
                let last = pos2(timeline.viewport.x(layout.notes, *last_time), *last_y);
                let steps = (last.distance(point) / 2.0).ceil().clamp(1.0, 4096.0) as usize;
                for i in 0..=steps {
                    let at = last.lerp(point, i as f32 / steps as f32);
                    if let Some(note) = self.note_at(timeline, frame, at) {
                        notes.insert(note.id());
                    }
                }
                *last_time = timeline.viewport.time(layout.notes, point.x);
                *last_y = point.y;
            }
            Gesture::Move {
                start,
                grab_offset_ms,
                anchor,
                base_keys,
                delta,
                keys,
            } => {
                let by = point - *start;
                let earliest = self
                    .selection
                    .iter()
                    .map(|&(time, _)| time)
                    .min()
                    .unwrap_or(0);
                // D-204: where the grabbed note is under the pointer in the song, so a
                // view scrolling under a still pointer moves the notes on.
                let time = timeline.viewport.time(layout.notes, point.x) - *grab_offset_ms;
                let along = (time - f64::from(anchor.0)) * timeline.viewport.scale;
                *delta = if along.abs() >= f64::from(t::DRAG_THRESHOLD) {
                    timeline
                        .snap(view, time)
                        .saturating_sub(anchor.0)
                        .max(earliest.saturating_neg())
                } else {
                    0
                };
                // Resolve row movement against the drag-start key rows so folded mode's
                // dynamic extra keys never shift the anchor row index mid-drag.
                let from = base_keys.binary_search_by(|k| anchor.1.cmp(k)).unwrap_or(0) as i32;
                let rows = (by.y / KEY_HEIGHT).round() as i32;
                let to = (from + rows).clamp(0, base_keys.len().saturating_sub(1) as i32) as usize;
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
                let target_key = base_keys.get(to).copied().unwrap_or(anchor.1);
                let wanted = (i32::from(target_key) - i32::from(anchor.1)).clamp(-low, 127 - high);
                if wanted != *keys {
                    *keys = wanted;
                    // keysounds.md §12.5: moving a note to another key plays it once.
                    if let Some(note) = frame.channel.note(*anchor)
                        && let Ok(key) = u8::try_from(i32::from(anchor.1) + wanted)
                    {
                        self.hear(frame.channel.id, key, note.length);
                    }
                }
            }
            Gesture::Resize { anchor, delta, .. } => {
                if let Some(note) = frame.channel.note(*anchor) {
                    let time = timeline.viewport.time(layout.notes, point.x);
                    let end = timeline.snap(view, time);
                    let shortest = self
                        .selection
                        .iter()
                        .filter_map(|&id| frame.channel.note(id))
                        .map(|n| n.length)
                        .min()
                        .unwrap_or(note.length);
                    *delta = (end - note.end()).max(1 - shortest);
                }
            }
            Gesture::Velocity {
                start,
                last,
                draft,
                moved,
            } => {
                if !*moved && point.distance(*start) < t::DRAG_THRESHOLD {
                    self.gesture = Some(gesture);
                    return;
                }
                *moved = true;
                // Every bar between the last pointer x and this one gets the value on
                // the line between the two pointer positions (keysounds.md §12.5).
                let (a, b) = if last.x <= point.x {
                    (*last, point)
                } else {
                    (point, *last)
                };
                let from = timeline.viewport.time(layout.velocity, a.x - 1.0);
                let until = timeline.viewport.time(layout.velocity, b.x + 1.0);
                let notes = &frame.channel.notes;
                for note in &notes[ruler::visible(notes, from, until, |n| n.time)] {
                    if !self.selection.is_empty() && !self.selection.contains(&note.id()) {
                        continue;
                    }
                    let x = timeline.viewport.x(layout.velocity, f64::from(note.time));
                    let along = if b.x > a.x {
                        ((x - a.x) / (b.x - a.x)).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    let y = a.y + (b.y - a.y) * along;
                    draft.insert(note.id(), layout.velocity_at(y));
                }
                // The grabbed bars follow the pointer even when it doesn't move sideways.
                let held: Vec<NoteKey> = draft.keys().copied().collect();
                for id in held {
                    if let Some(note) = frame.channel.note(id) {
                        let x = timeline.viewport.x(layout.velocity, f64::from(note.time));
                        if (x - point.x).abs() <= t::HIT_RADIUS {
                            draft.insert(id, layout.velocity_at(point.y));
                        }
                    }
                }
                *last = point;
            }
        }
        self.gesture = Some(gesture);
    }

    fn finish(&mut self, timeline: &Timeline, frame: &Frame<'_>, emit: Emit<'_>) {
        let Some(gesture) = self.gesture.take() else {
            return;
        };
        let channel = frame.channel.id;
        let view = frame.view;
        match gesture {
            Gesture::Box {
                start,
                end,
                dragged,
                additive,
                place,
                ..
            } => {
                let rect = Rect::from_two_pos(start, end);
                if !dragged {
                    if let Some((time, key)) = place
                        && !additive
                    {
                        let note = Note {
                            time,
                            key,
                            length: self.length(view, time),
                            volume: self.last_volume,
                        }
                        .normalized();
                        edit(
                            emit,
                            Edit::AddNotes {
                                channel,
                                notes: vec![note],
                            },
                        );
                        self.hear(channel, key, note.length);
                        self.last_key = key;
                        self.selection = BTreeSet::from([note.id()]);
                    } else if !additive {
                        self.selection.clear();
                    }
                    return;
                }
                if !additive {
                    self.selection.clear();
                }
                let from = timeline.viewport.time(frame.layout.notes, rect.left());
                let until = timeline.viewport.time(frame.layout.notes, rect.right());
                for note in Self::visible(frame, from, until) {
                    if self
                        .note_rect(timeline, frame, note)
                        .is_some_and(|r| r.intersects(rect))
                        && frame.live(note.time)
                    {
                        self.selection.insert(note.id());
                    }
                }
            }
            Gesture::Move { delta, keys, .. } if delta != 0 || keys != 0 => {
                let notes: Vec<NoteKey> = self.selection.iter().copied().collect();
                edit(
                    emit,
                    Edit::MoveNotes {
                        channel,
                        notes: notes.clone(),
                        delta,
                        keys,
                    },
                );
                self.selection = notes
                    .into_iter()
                    .filter_map(|(time, key)| {
                        Some((
                            time.checked_add(delta)?,
                            u8::try_from(i32::from(key) + keys).ok()?,
                        ))
                    })
                    .collect();
                if let Some(&(_, key)) = self.selection.iter().next() {
                    self.last_key = key;
                }
            }
            Gesture::Resize { anchor, delta, .. } if delta != 0 => {
                let notes: Vec<(NoteKey, Ms)> = self
                    .selection
                    .iter()
                    .filter_map(|&id| Some((id, (frame.channel.note(id)?.length + delta).max(1))))
                    .collect();
                if let Some(&(_, length)) = notes.iter().find(|(id, _)| *id == anchor) {
                    self.last_length = length;
                }
                edit(emit, Edit::ResizeNotes { channel, notes });
            }
            Gesture::Paint { key, times, .. } => {
                let notes: Vec<Note> = times
                    .into_iter()
                    .filter(|&time| frame.channel.note((time, key)).is_none())
                    .map(|time| {
                        // Each painted note fills its snap step.
                        let step = view.layer.grid.step_ms(f64::from(time), timeline.divisor);
                        Note {
                            time,
                            key,
                            length: (step.round() as Ms).max(1),
                            volume: self.last_volume,
                        }
                        .normalized()
                    })
                    .collect();
                if !notes.is_empty() {
                    self.last_key = key;
                    edit(emit, Edit::AddNotes { channel, notes });
                }
            }
            Gesture::Erase { notes, .. } if !notes.is_empty() => {
                let notes: Vec<NoteKey> = notes.into_iter().collect();
                self.delete(frame, &notes, emit);
            }
            Gesture::Velocity {
                draft, moved: true, ..
            } => {
                let changed: Vec<(NoteKey, f32)> = draft
                    .into_iter()
                    .filter(|&(id, volume)| {
                        frame.channel.note(id).is_some_and(|n| n.volume != volume)
                    })
                    .collect();
                if let Some(&(_, volume)) = changed.last() {
                    self.last_volume = volume;
                }
                if !changed.is_empty() {
                    edit(
                        emit,
                        Edit::SetNoteVolumes {
                            channel,
                            notes: changed,
                        },
                    );
                }
            }
            _ => {}
        }
    }

    /// Deletes notes. In a difficulty a note can't go on its own: its whole moment is
    /// removed there instead (keysounds.md §12.13).
    fn delete(&mut self, frame: &Frame<'_>, notes: &[NoteKey], emit: Emit<'_>) {
        for id in notes {
            self.selection.remove(id);
        }
        let channel = frame.channel.id;
        match frame.view.layer.file.clone() {
            None => edit(
                emit,
                Edit::RemoveNotes {
                    channel,
                    notes: notes.to_vec(),
                },
            ),
            Some(file) => {
                let moments: BTreeSet<Ms> = notes
                    .iter()
                    .map(|&(time, _)| time)
                    .filter(|&time| frame.live(time))
                    .collect();
                if !moments.is_empty() {
                    edit(
                        emit,
                        Edit::RemoveEvents {
                            diff: Some(file),
                            events: moments.into_iter().map(|time| (channel, time)).collect(),
                        },
                    );
                }
            }
        }
    }

    /// The draft of a gesture, for drawing.
    pub(super) fn move_draft(&self) -> Option<(Ms, i32)> {
        match self.gesture {
            Some(Gesture::Move { delta, keys, .. }) if delta != 0 || keys != 0 => {
                Some((delta, keys))
            }
            _ => None,
        }
    }

    pub(super) fn resize_draft(&self) -> Option<Ms> {
        match self.gesture {
            Some(Gesture::Resize { delta, .. }) if delta != 0 => Some(delta),
            _ => None,
        }
    }
}
