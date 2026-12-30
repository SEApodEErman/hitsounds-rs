//! The pointer gestures. One is held in `Timeline::gesture` from press to release: `begin`
//! starts it, `drag` moves it, and `finish` sends its one edit (D-47).

use super::{
    Canvas, DOUBLE_CLICK_SECONDS, Timeline, Tool, edit,
    geometry::Geometry,
    seek,
    volume_lane::{VolumeEntry, curve, set_curve},
};
use crate::editor::{render_data::Hit, ruler, timeline_rows::Slot};
use crate::{app::Intent, theme as t, views::Emit, worker::ProjectView};
use eframe::egui::{self, Modifiers, Pos2, Rect, pos2};
use hs_core::{Channel, ChannelId, Curve, Edit, Ms, Target, VolumeEnvelope};
use hs_session::Transport;
use std::collections::BTreeSet;

/// A ramp/step switch waiting out the double-click time (D-93).
pub(super) struct PendingToggle {
    /// The curve as it was when clicked. If it changes meanwhile, the switch is dropped.
    base: VolumeEnvelope,
    draft: VolumeEnvelope,
    index: usize,
    at: f64,
}

pub(crate) enum Gesture {
    Box {
        /// D-204: the press's song time and its y in the lanes' content, so the box's
        /// first corner stays on its beat and channel while the view scrolls.
        start_time: f64,
        start_content_y: f32,
        /// Where the press was on screen: the drag threshold and edge arming count from it.
        start_screen: Pos2,
        /// The first corner on screen this frame, placed from the anchors above.
        start: Pos2,
        end: Pos2,
        /// The pointer went [`t::DRAG_THRESHOLD`] from the press: a box, not a click.
        dragged: bool,
        channel: ChannelId,
        time: Ms,
        additive: bool,
        /// A click without a drag places a hit (Draw) or only clears the selection (Select).
        place: bool,
    },
    Paint {
        channel: ChannelId,
        row: usize,
        times: BTreeSet<Ms>,
        last: f64,
        /// Where the press was on screen, for edge arming (D-204).
        press: Pos2,
    },
    Erase {
        hits: BTreeSet<Hit>,
        /// The song time the last frame scanned to, so a scrolling view misses no hit
        /// and scans none twice (D-204).
        last_time: f64,
        press: Pos2,
    },
    Move {
        start_screen: Pos2,
        /// The press's song time less the grabbed hit's (D-204): the hits glide with
        /// the pointer while the view scrolls under it.
        grab_offset_ms: f64,
        anchor: Hit,
        delta: Ms,
        rows: i32,
    },
    Volume {
        start: Pos2,
        draft: VolumeEnvelope,
        index: usize,
        changed: bool,
        /// A plain click on an existing point: released without a drag, it switches
        /// the point's segment between ramp and step (D-89).
        toggle: bool,
        /// The pointer went [`t::DRAG_THRESHOLD`] from the press.
        dragged: bool,
        /// While Shift is held (D-205): the pointer's y and the point's volume when it
        /// was pressed, which the fine drag counts from.
        fine: Option<(f32, u32)>,
    },
    /// Box selection across the Objects lane to multi-select slider bodies (D-147).
    ObjectBox {
        /// As on [`Gesture::Box`] (D-204); the Objects lane doesn't scroll up and down.
        start_time: f64,
        start_y: f32,
        start_screen: Pos2,
        start: Pos2,
        end: Pos2,
        dragged: bool,
        additive: bool,
    },
    /// Scrubbing the playhead. Playback pauses while the button is held, so the audio
    /// does not loop a frame-long slice under a stationary pointer, and resumes on release.
    Seek {
        resume: bool,
        /// The last time sent, so a held pointer seeks only when it moves. On the
        /// overview, the pointer's time, which a bookmark seek differs from (D-172).
        last: f64,
        /// Pressed on the song overview (D-172): the pointer maps onto the whole song
        /// and the view follows each seek, instead of scrubbing the plot.
        overview: bool,
        /// Pressed on an overview bookmark tick: the press's x, until the pointer moves
        /// [`t::DRAG_THRESHOLD`] from it, so a click that jitters keeps the bookmark's
        /// exact time (D-172).
        hold: Option<f32>,
    },
    /// Looking around the song on the overview with the playhead locked (D-194): the
    /// view centres on the pointer's time and nothing is sent to the transport.
    Browse {
        /// The last time the view was centred on, so a held pointer does nothing.
        last: f64,
        /// As on [`Gesture::Seek`]: a press on a bookmark tick keeps its exact time
        /// until the pointer moves [`t::DRAG_THRESHOLD`] from it.
        hold: Option<f32>,
    },
}

impl Timeline {
    /// How far from its own time, in ms, a hit can still be grabbed.
    pub(super) fn reach(&self, view: &ProjectView, time: f64) -> f64 {
        let half = self
            .pad_width(view, time)
            .map_or(t::HIT_RADIUS, |width| width / 2.0 + 1.0);
        f64::from(half) / self.viewport.scale
    }

    pub(super) fn begin(
        &mut self,
        canvas: &Canvas<'_>,
        point: Pos2,
        mods: Modifiers,
        now: f64,
        emit: Emit<'_>,
    ) {
        let view = canvas.view;
        let g = canvas.geometry;
        let time = self.viewport.time(g.plot, point.x);
        let ctrl = mods.ctrl || mods.command;
        if let Some(pending) = self.pending_toggle.take() {
            let again = !ctrl
                && !mods.shift
                && g.volume.contains(point)
                && now - pending.at < DOUBLE_CLICK_SECONDS
                && pending.base == *curve(view, self.level)
                && self.volume_point(g, &pending.draft, point) == Some(pending.index);
            if again {
                // D-93: a double-click types the point's value. The first click's
                // ramp/step switch was never sent, so it is simply dropped.
                self.volume_entry = Some(VolumeEntry {
                    time: pending.base.points[pending.index].time,
                    base: pending.base,
                    fresh: true,
                });
                return;
            }
            Self::send_toggle(pending, view, self.level, emit);
        }
        if g.hscroll.contains(point) && self.options.lock_playhead {
            // D-194 (issue #4): with the playhead locked the overview only moves the
            // view. Playback, the playhead and the selection are left alone.
            let under = Self::overview_time(canvas, point.x);
            let mark = self.overview_bookmark(canvas, point.x);
            self.gesture = Some(Gesture::Browse {
                last: under,
                hold: mark.map(|_| point.x),
            });
            self.browse_to(view, mark.map_or(under, f64::from));
        } else if g.hscroll.contains(point) {
            // D-172: the song overview seeks, like the ruler, and brings the view along.
            self.object = None;
            self.issue = None;
            let resume = canvas.clock.playing;
            if resume {
                emit(Intent::Transport(Transport::Pause));
            }
            let under = Self::overview_time(canvas, point.x);
            let mark = self.overview_bookmark(canvas, point.x);
            self.gesture = Some(Gesture::Seek {
                resume,
                last: under,
                overview: true,
                hold: mark.map(|_| point.x),
            });
            self.seek_into_view(view, mark.map_or(under, f64::from), emit);
        } else if g.volume.contains(point) {
            self.begin_volume(view, g, point, time, ctrl);
        } else if g.lanes.contains(point) {
            self.begin_on_lane(canvas, point, time, mods, emit);
        } else if g.objects.contains(point) && view.layer.file.is_none() {
            // D-154: the Base layer's Guide is read-only. A click on a tick seeks to it.
            if let Some((_, edge)) = self.guide_tick_at(canvas, point) {
                seek(emit, f64::from(edge.time));
            }
        } else if g.objects.contains(point) {
            self.begin_on_object(canvas, point, time, mods, emit);
        } else if let Some(mark) = self.bookmark_at(canvas, point) {
            // D-159: a click on a bookmark's ruler tick seeks to its exact time.
            seek(emit, f64::from(mark));
        } else {
            self.object = None;
            self.issue = None;
            let resume = canvas.clock.playing;
            if resume {
                emit(Intent::Transport(Transport::Pause));
            }
            let time = time.clamp(0.0, view.length_ms);
            self.gesture = Some(Gesture::Seek {
                resume,
                last: time,
                overview: false,
                hold: None,
            });
            seek(emit, time);
        }
    }

    /// A press on a channel's lane: paint, erase, move, select or start a box.
    fn begin_on_lane(
        &mut self,
        canvas: &Canvas<'_>,
        point: Pos2,
        time: f64,
        mods: Modifiers,
        emit: Emit<'_>,
    ) {
        let view = canvas.view;
        let g = canvas.geometry;
        let ctrl = mods.ctrl || mods.command;
        let row = g.row_at(point.y, self.scroll).unwrap_or(usize::MAX);
        let Some(channel) = view.project.channels.get(row).map(|c| c.id) else {
            if !mods.shift && !ctrl {
                self.selection.clear();
            }
            return;
        };
        self.channel = Some(channel);
        emit(Intent::SelectChannel(channel));
        let hit = self.hit_at(canvas, point);
        // Draw and Paint place nothing on an instrument lane; they select there.
        let instrument = view.project.channels[row].is_instrument();
        match self.tool {
            Tool::Paint if !ctrl && !mods.shift && !instrument => {
                self.selection.clear();
                let first = hit.map_or_else(|| self.snap(view, time), |hit| hit.1);
                self.gesture = Some(Gesture::Paint {
                    channel,
                    row,
                    times: BTreeSet::from([first]),
                    last: time,
                    press: point,
                });
                return;
            }
            Tool::Delete if !ctrl && !mods.shift => {
                self.selection.clear();
                self.gesture = Some(Gesture::Erase {
                    hits: hit.into_iter().collect(),
                    last_time: time,
                    press: point,
                });
                return;
            }
            _ => {}
        }
        if let Some(hit) = hit
            && ctrl
        {
            if !self.selection.remove(&hit) {
                self.selection.insert(hit);
            }
        } else if let Some(hit) = hit
            && !mods.shift
        {
            if !self.selection.contains(&hit) {
                self.selection = BTreeSet::from([hit]);
            }
            self.gesture = Some(Gesture::Move {
                start_screen: point,
                grab_offset_ms: time - f64::from(hit.1),
                anchor: hit,
                delta: 0,
                rows: 0,
            });
        } else {
            self.gesture = Some(Gesture::Box {
                start_time: time,
                start_content_y: point.y - g.lanes.top() + self.scroll,
                start_screen: point,
                start: point,
                end: point,
                dragged: false,
                channel,
                time: self.snap(view, time),
                additive: mods.shift || ctrl,
                place: self.tool == Tool::Draw,
            });
        }
    }

    /// A press on the Objects lane of a difficulty: select an object or slider bodies.
    fn begin_on_object(
        &mut self,
        canvas: &Canvas<'_>,
        point: Pos2,
        time: f64,
        mods: Modifiers,
        emit: Emit<'_>,
    ) {
        let view = canvas.view;
        let ctrl = mods.ctrl || mods.command;
        self.issue = None;
        let edge_target = self.object_at(canvas, point);
        let slider_hit = self.slider_body_at(canvas, point);
        if (ctrl || mods.shift)
            && let Some(slider_time) = slider_hit.or_else(|| {
                if let Some(Target::Edge(idx)) = edge_target {
                    view.layer
                        .objects
                        .as_ref()?
                        .slider_at_edge(idx)
                        .map(|s| s.start)
                } else {
                    None
                }
            })
        {
            if !self.slider_bodies.remove(&slider_time) {
                self.slider_bodies.insert(slider_time);
            }
            self.object = None;
            emit(Intent::ShowDifficulty);
        } else if let Some(target) = edge_target {
            self.object = Some(target);
            self.slider_bodies.clear();
            if let Target::Edge(idx) = target
                && let Some(span) = view
                    .layer
                    .objects
                    .as_ref()
                    .and_then(|o| o.slider_at_edge(idx))
            {
                // Short sliders: clicking the head/repeat/tail also opens Selected slider body (D-147).
                self.slider_bodies.insert(span.start);
            }
            emit(Intent::ShowDifficulty);
            seek(
                emit,
                f64::from(
                    view.layer
                        .objects
                        .as_ref()
                        .and_then(|o| o.time(target))
                        .unwrap_or_default(),
                ),
            );
        } else if let Some(slider_time) = slider_hit {
            self.object = None;
            self.slider_bodies = BTreeSet::from([slider_time]);
            emit(Intent::ShowDifficulty);
            seek(emit, f64::from(slider_time));
        } else {
            // Drag across empty Objects lane space to multi-select slider bodies (D-147).
            self.gesture = Some(Gesture::ObjectBox {
                start_time: time,
                start_y: point.y,
                start_screen: point,
                start: point,
                end: point,
                dragged: false,
                additive: mods.shift || ctrl,
            });
        }
    }

    pub(super) fn drag(&mut self, canvas: &Canvas<'_>, point: Pos2, shift: bool, emit: Emit<'_>) {
        let Some(mut gesture) = self.gesture.take() else {
            return;
        };
        let g = canvas.geometry;
        let view = canvas.view;
        // A box, a paint stroke and the playhead stop at an edge while the view scrolls
        // past it (D-204).
        let x = point.x.clamp(g.plot.left(), g.plot.right());
        match &mut gesture {
            Gesture::Box {
                start_time,
                start_content_y,
                start_screen,
                start,
                end,
                dragged,
                ..
            } => {
                // D-204: the first corner is placed from its song time and channel row
                // every frame, so it stays put in the song while the view scrolls.
                *start = pos2(
                    self.viewport.x(g.plot, *start_time),
                    g.lanes.top() + *start_content_y - self.scroll,
                );
                *end = pos2(
                    x,
                    point
                        .y
                        .clamp(g.lanes.top(), g.lanes.bottom().max(g.lanes.top())),
                );
                *dragged |= point.distance(*start_screen) >= t::DRAG_THRESHOLD;
            }
            Gesture::ObjectBox {
                start_time,
                start_y,
                start_screen,
                start,
                end,
                dragged,
                ..
            } => {
                *start = pos2(self.viewport.x(g.plot, *start_time), *start_y);
                *end = pos2(x, point.y);
                *dragged |= point.distance(*start_screen) >= t::DRAG_THRESHOLD;
            }
            Gesture::Paint { times, last, .. } => {
                let time = self.viewport.time(g.plot, x).clamp(0.0, view.length_ms);
                // Fill every snap step the pointer crossed, so a fast drag leaves no gaps.
                let until = last.max(time);
                let mut tick = f64::from(view.layer.grid.snap(last.min(time), self.divisor));
                for _ in 0..4096 {
                    if tick > until {
                        break;
                    }
                    // Whole ms as a click there gives, truncated like stable (D-171).
                    times.insert(view.layer.grid.snap(tick, self.divisor));
                    tick = view.layer.grid.step(tick, self.divisor, 1);
                }
                times.insert(self.snap(view, time));
                *last = time;
            }
            Gesture::Erase {
                hits, last_time, ..
            } => {
                // Song times, not screen x: a view that scrolled since the last frame
                // still has every hit between the two scanned once (D-204).
                let time = self.viewport.time(g.plot, point.x);
                if let Some(row) = g.row_at(point.y, self.scroll)
                    && let Some(channel) = view.project.channels.get(row)
                {
                    let from = last_time.min(time);
                    let until = last_time.max(time);
                    let reach = self.reach(view, from);
                    let lane = &view.layer.lanes[row].hits;
                    hits.extend(
                        lane[ruler::visible(lane, from - reach, until + reach, |time| *time)]
                            .iter()
                            .map(|&time| (channel.id, time)),
                    );
                }
                *last_time = time;
            }
            Gesture::Move {
                grab_offset_ms,
                anchor,
                delta,
                rows,
                ..
            } => {
                // The rows are of their own heights (D-176): the move is to the channel
                // under the pointer, counted from the one the drag began on.
                let from = view.layer.rows.get(&anchor.0).copied().unwrap_or(0) as i32;
                // Past the lanes, the move is to the first or last channel shown, never
                // into a folded group (D-177). While the rack can still scroll that way,
                // it is to the row at the lanes' edge, which the rack brings in (D-204).
                let (top, bottom) = g.shown_ends().unwrap_or((0, 0));
                let y = if point.y < g.lanes.top() && self.scroll > 0.0 {
                    g.lanes.top()
                } else if point.y >= g.lanes.bottom() && self.scroll < g.max_scroll() {
                    g.lanes.bottom() - 0.5
                } else {
                    point.y
                };
                let moved = match g.slot_at(y, self.scroll).map(|row| row.slot) {
                    Some(Slot::Channel(index)) => index as i32 - from,
                    // A group's header keeps the last channel the pointer was over.
                    Some(Slot::Group(_)) => *rows,
                    Some(Slot::Add) => bottom as i32 - from,
                    None if y < g.lanes.top() => top as i32 - from,
                    None => bottom as i32 - from,
                };
                let mut earliest = Ms::MAX;
                let mut row_min = i32::MAX;
                let mut row_max = 0;
                for &(id, time) in &self.selection {
                    earliest = earliest.min(time);
                    if let Some(&row) = view.layer.rows.get(&id) {
                        row_min = row_min.min(row as i32);
                        row_max = row_max.max(row as i32);
                    }
                }
                *rows = moved.clamp(-row_min, view.project.channels.len() as i32 - 1 - row_max);
                // Moments and hits stay on their kind of channel (D-96): the core
                // refuses the move, so the drag doesn't offer it.
                let crosses = |&(id, _): &Hit| {
                    let from = view.layer.rows.get(&id).copied().unwrap_or(0);
                    let to = (from as i32 + *rows) as usize;
                    view.project.channels.get(to).map(Channel::is_instrument)
                        != view.project.channels.get(from).map(Channel::is_instrument)
                };
                if *rows != 0 && self.selection.iter().any(crosses) {
                    *rows = 0;
                }
                // D-204: where the grabbed hit is under the pointer in the song, so a
                // view scrolling under a still pointer moves the hits on.
                let time = self.viewport.time(g.plot, point.x) - *grab_offset_ms;
                let by = (time - f64::from(anchor.1)) * self.viewport.scale;
                *delta = if by.abs() >= f64::from(t::DRAG_THRESHOLD) {
                    self.snap(view, time)
                        .saturating_sub(anchor.1)
                        .max(earliest.saturating_neg())
                } else {
                    0
                };
            }
            Gesture::Volume {
                start,
                draft,
                index,
                changed,
                toggle,
                dragged,
                fine,
            } => {
                // D-205: Shift turns the drag fine from wherever it is held, at the
                // press if the point hasn't moved yet, and letting go goes back to the
                // pointer's own height.
                if !shift {
                    *fine = None;
                } else if fine.is_none() {
                    let y = if *dragged { point.y } else { start.y };
                    *fine = Some((y, draft.points[*index].volume));
                }
                *dragged |= point.distance(*start) >= t::DRAG_THRESHOLD;
                if *dragged {
                    *toggle = false;
                    let time = self.viewport.time(g.plot, point.x);
                    let before = index
                        .checked_sub(1)
                        .map_or(0, |i| draft.points[i].time.saturating_add(1));
                    let after = draft
                        .points
                        .get(*index + 1)
                        .map_or(Ms::MAX, |p| p.time.saturating_sub(1));
                    let value = &mut draft.points[*index];
                    value.time = view
                        .layer
                        .grid
                        .snap(time, self.divisor)
                        .clamp(before.min(after), after);
                    value.volume = match *fine {
                        Some((y, volume)) => g.fine_volume(y, volume, point.y),
                        None => g.volume_at(point.y),
                    };
                    *changed = true;
                }
            }
            Gesture::Seek {
                last,
                overview: true,
                hold,
                ..
            } => {
                // A click on a bookmark tick keeps its exact time until the pointer
                // really moves.
                if !hold.is_some_and(|x| (point.x - x).abs() < t::DRAG_THRESHOLD) {
                    *hold = None;
                    // D-172: the whole song under the bar, past its ends 0 or its end.
                    let time = Self::overview_time(canvas, point.x);
                    if (time - *last).abs() >= 1.0 {
                        *last = time;
                        self.seek_into_view(view, time, emit);
                    }
                }
            }
            Gesture::Browse { last, hold } => {
                // D-194: the overview's seek drag, moving only the view.
                if !hold.is_some_and(|x| (point.x - x).abs() < t::DRAG_THRESHOLD) {
                    *hold = None;
                    let time = Self::overview_time(canvas, point.x);
                    if (time - *last).abs() >= 1.0 {
                        *last = time;
                        self.browse_to(view, time);
                    }
                }
            }
            Gesture::Seek { last, .. } => {
                // Past an edge the playhead stays pinned to it while the view scrolls.
                let time = self.viewport.time(g.plot, x).clamp(0.0, view.length_ms);
                if (time - *last).abs() >= 1.0 {
                    *last = time;
                    seek(emit, time);
                }
            }
        }
        self.gesture = Some(gesture);
    }

    pub(super) fn finish(&mut self, canvas: &Canvas<'_>, now: f64, emit: Emit<'_>) -> bool {
        let Some(gesture) = self.gesture.take() else {
            return false;
        };
        let g = canvas.geometry;
        let view = canvas.view;
        match gesture {
            Gesture::Box {
                start_time,
                start_content_y,
                end,
                dragged,
                channel,
                time,
                additive,
                place,
                ..
            } => {
                if !dragged {
                    let instrument = view
                        .project
                        .channel(channel)
                        .is_some_and(Channel::is_instrument);
                    if place && !additive && instrument {
                        // D-117: a Draw click on an instrument lane opens the piano roll
                        // there, since a moment has no pitch to place.
                        self.selection.clear();
                        emit(Intent::Editor(crate::editor::EditorAction::OpenPiano(
                            channel, time,
                        )));
                        return true;
                    } else if place && !additive {
                        self.place(view, (channel, time), emit);
                    } else if !additive {
                        self.selection.clear();
                    }
                    return false;
                }
                if !additive {
                    self.selection.clear();
                }
                // D-204: the box spans song time and the rack's content, so the parts
                // of it scrolled out of view select too.
                let end_time = self.viewport.time(g.plot, end.x);
                let (from, until) = (start_time.min(end_time), start_time.max(end_time));
                let end_y = end.y - g.lanes.top() + self.scroll;
                let (high, low) = (start_content_y.min(end_y), start_content_y.max(end_y));
                for row in 0..g.layout.channels().min(view.layer.lanes.len()) {
                    // A folded group's channels aren't shown, so they aren't boxed.
                    let Some(place) = g.layout.channel(row) else {
                        continue;
                    };
                    if place.top > low || place.bottom() < high {
                        continue;
                    }
                    let hits = &view.layer.lanes[row].hits;
                    let id = view.project.channels[row].id;
                    self.selection.extend(
                        hits[ruler::visible(hits, from, until, |time| *time)]
                            .iter()
                            .map(|&time| (id, time)),
                    );
                }
            }
            Gesture::Move { delta, rows, .. } if delta != 0 || rows != 0 => {
                let events: Vec<_> = self.selection.iter().copied().collect();
                if crate::editor::clips::guard_edit(
                    view,
                    self.clips.in_place,
                    Edit::MoveEvents {
                        diff: view.layer.file.clone(),
                        events,
                        delta,
                        rows,
                    },
                    emit,
                ) {
                    self.selection = self.moved(view, delta, rows).collect();
                }
            }
            Gesture::Volume {
                draft,
                changed: true,
                ..
            } => set_curve(emit, view, self.level, draft.points),
            Gesture::Volume {
                draft,
                index,
                toggle: true,
                ..
            } => {
                // The switch shows at once but is sent only once the double-click time
                // has passed (D-93). The last point's curve leads nowhere, so switching
                // it would change nothing, but its click still counts toward a double-click.
                let base = draft.clone();
                let mut draft = draft;
                if index + 1 < draft.points.len() {
                    let curve = &mut draft.points[index].curve;
                    *curve = if *curve == Curve::Linear {
                        Curve::Step
                    } else {
                        Curve::Linear
                    };
                }
                self.pending_toggle = Some(PendingToggle {
                    base,
                    draft,
                    index,
                    at: now,
                });
            }
            Gesture::Paint { channel, times, .. } => {
                let events: Vec<Hit> = times
                    .into_iter()
                    .map(|time| (channel, time))
                    .filter(|hit| !view.layer.contains(hit))
                    .collect();
                if !events.is_empty() {
                    edit(
                        emit,
                        Edit::AddEvents {
                            diff: view.layer.file.clone(),
                            events,
                        },
                    );
                }
            }
            Gesture::Erase { hits, .. } if !hits.is_empty() => {
                self.selection.retain(|hit| !hits.contains(hit));
                edit(
                    emit,
                    Edit::RemoveEvents {
                        diff: view.layer.file.clone(),
                        events: hits.into_iter().collect(),
                    },
                );
            }
            Gesture::ObjectBox {
                start_time,
                end,
                dragged,
                additive,
                ..
            } => {
                if !dragged {
                    if !additive {
                        self.object = None;
                        self.slider_bodies.clear();
                    }
                    seek(emit, start_time.clamp(0.0, view.length_ms));
                } else {
                    // D-204: from the press's song time, wherever the view has scrolled.
                    let end_time = self.viewport.time(g.plot, end.x);
                    let (from, until) = (start_time.min(end_time), start_time.max(end_time));
                    if !additive {
                        self.slider_bodies.clear();
                    }
                    self.object = None;
                    if let Some(objects) = &view.layer.objects {
                        for span in &objects.sliders {
                            if f64::from(span.end) >= from && f64::from(span.start) <= until {
                                self.slider_bodies.insert(span.start);
                            }
                        }
                    }
                    if !self.slider_bodies.is_empty() {
                        emit(Intent::ShowDifficulty);
                    }
                }
            }
            Gesture::Seek { resume: true, .. } => emit(Intent::Transport(Transport::Play)),
            _ => {}
        }
        false
    }

    /// The hits a paint stroke will add: its row and their times.
    pub(crate) fn painting(&self) -> Option<(usize, &BTreeSet<Ms>)> {
        match &self.gesture {
            Some(Gesture::Paint { row, times, .. }) => Some((*row, times)),
            _ => None,
        }
    }

    /// The hits an erase stroke will remove.
    pub(crate) fn erasing(&self) -> Option<&BTreeSet<Hit>> {
        match &self.gesture {
            Some(Gesture::Erase { hits, .. }) => Some(hits),
            _ => None,
        }
    }

    /// The hit under the pointer, for the tools that act on existing hits.
    pub(in crate::editor) fn hovered_hit(&self, canvas: &Canvas<'_>, point: Pos2) -> Option<Hit> {
        (self.gesture.is_none() && canvas.geometry.lanes.contains(point))
            .then(|| self.hit_at(canvas, point))
            .flatten()
    }

    pub(crate) fn moved<'a>(
        &'a self,
        view: &'a ProjectView,
        delta: Ms,
        rows: i32,
    ) -> impl Iterator<Item = Hit> + 'a {
        self.selection.iter().filter_map(move |&(id, time)| {
            let row = *view.layer.rows.get(&id)? as i32 + rows;
            Some((
                view.project.channels.get(row as usize)?.id,
                time.checked_add(delta)?,
            ))
        })
    }

    pub(super) fn place(&mut self, view: &ProjectView, hit: Hit, emit: Emit<'_>) {
        // A moment has no pitch: notes are placed in the piano roll (keysounds.md §12.4).
        if view
            .project
            .channel(hit.0)
            .is_some_and(Channel::is_instrument)
        {
            return;
        }
        edit(
            emit,
            Edit::AddEvents {
                diff: view.layer.file.clone(),
                events: vec![hit],
            },
        );
        self.selection = BTreeSet::from([hit]);
    }

    pub(crate) fn draft(&self) -> Option<&VolumeEnvelope> {
        match &self.gesture {
            Some(Gesture::Volume { draft, .. }) => Some(draft),
            _ => self.pending_toggle.as_ref().map(|pending| &pending.draft),
        }
    }

    /// Sends a waiting ramp/step switch once the double-click time has passed (D-93).
    pub(super) fn settle_toggle(
        &mut self,
        ctx: &egui::Context,
        view: &ProjectView,
        now: f64,
        emit: Emit<'_>,
    ) {
        let Some(pending) = &self.pending_toggle else {
            return;
        };
        let left = DOUBLE_CLICK_SECONDS - (now - pending.at);
        if left > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
        } else if let Some(pending) = self.pending_toggle.take() {
            Self::send_toggle(pending, view, self.level, emit);
        }
    }

    fn send_toggle(
        pending: PendingToggle,
        view: &ProjectView,
        level: Option<ChannelId>,
        emit: Emit<'_>,
    ) {
        // Dropped if something else changed the curve meanwhile, such as an undo.
        if pending.draft != pending.base && pending.base == *curve(view, level) {
            set_curve(emit, view, level, pending.draft.points);
        }
    }

    pub(crate) fn marquee(&self) -> Option<Rect> {
        match self.gesture {
            Some(Gesture::Box {
                start,
                end,
                dragged: true,
                ..
            }) => Some(Rect::from_two_pos(start, end)),
            _ => None,
        }
    }

    pub(crate) fn move_delta(&self) -> Option<(Ms, i32)> {
        match self.gesture {
            Some(Gesture::Move { delta, rows, .. }) if delta != 0 || rows != 0 => {
                Some((delta, rows))
            }
            _ => None,
        }
    }

    pub(crate) fn ghost(
        &self,
        view: &ProjectView,
        geo: Geometry,
        point: Pos2,
    ) -> Option<(usize, Ms)> {
        if self.gesture.is_some() || !geo.lanes.contains(point) {
            return None;
        }
        let row = geo.row_at(point.y, self.scroll)?;
        let lane = view.layer.lanes.get(row)?;
        if matches!(self.tool, Tool::Delete | Tool::Select)
            || view.project.channels.get(row)?.is_instrument()
        {
            return None;
        }
        let time = self.viewport.time(geo.plot, point.x);
        let snapped = self.snap(view, time);
        if let Some(clip) = self.clips.in_place.and_then(|id| view.project.clip(id)) {
            let (first, end) = crate::editor::clips::in_place_span(view, clip)?;
            if !(first.floor()..end.floor()).contains(&f64::from(snapped)) {
                return None;
            }
        }
        ruler::nearest(&lane.hits, time, |t| *t, self.reach(view, time))
            .is_none()
            .then_some((row, snapped))
    }
}
