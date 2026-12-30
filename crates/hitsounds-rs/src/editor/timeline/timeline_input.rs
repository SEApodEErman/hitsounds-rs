//! Turns a frame's pointer input into the start, movement and end of a gesture.

use super::{
    Canvas, Timeline, Tool, edit,
    timeline_gestures::Gesture,
    volume_lane::{curve, set_curve},
};
use crate::editor::{channel_rack, render_data::Hit, ruler, timeline_rows::Slot};
use crate::{app::Intent, i18n, theme as t, views::Emit, widgets, worker::ProjectView};
use eframe::egui::{self, CursorIcon, PointerButton, Pos2, Response, Ui};
use hs_core::{Curve, Edit, Ms, Target};
use hs_session::Transport;
use std::collections::BTreeSet;

#[derive(Clone, Copy)]
pub(super) enum ContextTarget {
    Empty(Hit),
    Object(Target),
    SliderBody(Ms),
}

impl Timeline {
    pub(super) fn input(
        &mut self,
        ui: &mut Ui,
        response: &Response,
        canvas: &Canvas<'_>,
        now: f64,
        emit: Emit<'_>,
    ) -> Option<Pos2> {
        let Canvas {
            view, geometry: g, ..
        } = *canvas;
        let hovered = response.hovered().then(|| response.hover_pos()).flatten();
        self.hover.clear();
        if !canvas.ready {
            if matches!(
                self.gesture.take(),
                Some(Gesture::Seek { resume: true, .. })
            ) {
                emit(Intent::Transport(Transport::Play));
            }
            return None;
        }
        if !egui::Popup::is_any_open(ui.ctx())
            && self.gesture.is_none()
            && ui.rect_contains_pointer(g.body)
        {
            self.wheel(ui, canvas, now, emit);
        }
        let pointer = ui.input(|input| {
            let mouse = &input.pointer;
            (
                mouse.button_pressed(PointerButton::Primary),
                mouse.button_released(PointerButton::Primary),
                mouse.press_origin(),
                mouse.interact_pos(),
                input.modifiers,
            )
        });
        if self.slider_drop.is_none()
            && pointer.0
            && (response.is_pointer_button_down_on() || response.clicked())
            && let Some(origin) = pointer.2.or(pointer.3)
        {
            // D-172: seeking on the overview, ruler or waveform doesn't start
            // editing hits. Keep the roll as the target through a seek.
            let seeking = g.hscroll.contains(origin)
                || g.ruler.contains(origin)
                || g.wave.contains(origin)
                || (g.objects.contains(origin) && view.layer.file.is_none());
            // D-183, D-206: seeking keeps the clip clipboard as the paste target.
            if !seeking {
                self.clips.release();
            }
            if seeking && self.editing_notes {
                ui.memory_mut(|m| m.request_focus(crate::editor::piano_roll::surface_id()));
            } else {
                self.editing_notes = false;
                response.request_focus();
            }
            self.begin(canvas, origin, pointer.4, now, emit);
        }
        if let Some(position) = pointer.3 {
            // D-204: the view moves first, so the drag below reads this frame's view and
            // the box or the hits keep up with the pointer.
            let dt = ui.input(|input| input.stable_dt).min(0.1);
            if self.edge_scroll(canvas, position, dt) {
                ui.ctx().request_repaint();
            }
            self.drag(canvas, position, pointer.4.shift, emit);
        }
        let mut opened_piano = false;
        if pointer.1 {
            opened_piano = self.finish(canvas, now, emit);
        }
        // D-191: a double-click on a collapsed group's lane band expands it.
        if response.double_clicked()
            && let Some(point) = pointer.3
            && g.lanes.contains(point)
            && let Some(Slot::Group(id)) = g.slot_at(point.y, self.scroll).map(|row| row.slot)
            && view.project.group(id).is_some_and(|group| group.folded)
        {
            edit(emit, Edit::FoldGroup { id, folded: false });
        }
        // keysounds.md §12.4: a double-click on an instrument lane opens the piano roll
        // there.
        if !opened_piano
            && response.double_clicked()
            && let Some(point) = pointer.3
            && g.lanes.contains(point)
            && !g.hscroll.contains(point)
            && let Some(row) = g.row_at(point.y, self.scroll)
            && let Some(channel) = view.project.channels.get(row).filter(|c| c.is_instrument())
        {
            let time = self.hit_at(canvas, point).map_or_else(
                || self.snap(view, self.viewport.time(g.plot, point.x)),
                |hit| hit.1,
            );
            emit(Intent::Editor(crate::editor::EditorAction::OpenPiano(
                channel.id, time,
            )));
        }
        if response.secondary_clicked()
            && let Some(point) = pointer.3
        {
            self.editing_notes = false;
            response.request_focus();
            self.context = self.right_click(canvas, point, emit);
        }
        if let Some(target) = self.context {
            response.context_menu(|ui| match target {
                ContextTarget::Empty(hit) => {
                    if ui.button(i18n::t("canvas-place-hit-here")).clicked() {
                        self.place(view, hit, emit);
                        ui.close();
                    }
                    // D-181: the selected hits become a pattern with a clip where they
                    // are.
                    let selected: Vec<Hit> = self.selection.iter().copied().collect();
                    if crate::editor::clips::from_selection(view, &selected).is_some()
                        && widgets::describe(
                            ui.button(i18n::t("canvas-make-pattern")),
                            &i18n::t("canvas-make-pattern-hint"),
                            "",
                        )
                        .clicked()
                    {
                        emit(Intent::Editor(crate::editor::EditorAction::MakePattern));
                        ui.close();
                    }
                }
                ContextTarget::Object(target) => {
                    channel_rack::object_menu(ui, view, target, self.channel, emit)
                }
                ContextTarget::SliderBody(slider_time) => {
                    let times = if self.slider_bodies.contains(&slider_time) {
                        self.slider_bodies.iter().copied().collect()
                    } else {
                        vec![slider_time]
                    };
                    channel_rack::slider_body_menu(ui, view, &times, emit);
                }
            });
        }
        if let Some(point) = hovered {
            self.hover = self.readout(canvas, point);
            let lane_hit = g
                .lanes
                .contains(point)
                .then(|| self.hit_at(canvas, point))
                .flatten();
            let on_hit = lane_hit.is_some();
            // D-206: prefer the owner of a hit, then the band under empty lane space.
            if self.options.show_clips
                && view.layer.file.is_none()
                && g.lanes.contains(point)
                && let Some(pattern) =
                    lane_hit
                        .and_then(|hit| crate::editor::clips::owner(view, hit))
                        .or_else(|| {
                            let time = self.viewport.time(g.plot, point.x);
                            let clip =
                                view.project.clips.iter().rev().find(|c| {
                                    (f64::from(c.start)..f64::from(c.end)).contains(&time)
                                })?;
                            Some(view.project.pattern(clip.pattern)?.name.as_str())
                        })
            {
                let from = i18n::tf("canvas-from-pattern", &[("pattern", pattern.into())]);
                self.hover = format!("{} · {from}", self.hover);
            }
            let cursor = match (&self.gesture, self.tool) {
                (Some(Gesture::Move { .. }), _) => CursorIcon::Grabbing,
                (Some(Gesture::Seek { .. } | Gesture::Browse { .. }), _) => {
                    CursorIcon::ResizeHorizontal
                }
                _ if g.hscroll.contains(point) => CursorIcon::ResizeHorizontal,
                _ if !g.lanes.contains(point) => CursorIcon::PointingHand,
                (_, Tool::Paint) => CursorIcon::Crosshair,
                (_, Tool::Delete) => CursorIcon::NotAllowed,
                _ if on_hit => CursorIcon::Grab,
                (_, Tool::Draw) => CursorIcon::Crosshair,
                (_, Tool::Select) => CursorIcon::Default,
            };
            ui.ctx().set_cursor_icon(cursor);
            widgets::hint(ui.ctx(), self.hint(canvas, point, on_hit));
        }
        hovered
    }

    pub(super) fn target_at(&self, view: &ProjectView, time: f64, limit: f64) -> Option<Target> {
        let objects = view.layer.objects.as_ref()?;
        let edges = &objects.timeline.edges;
        let ticks = &objects.timeline.ticks;
        [
            ruler::nearest(edges, time, |edge| edge.time, limit).map(Target::Edge),
            ruler::nearest(ticks, time, |tick| tick.time, limit).map(Target::Tick),
        ]
        .into_iter()
        .flatten()
        .min_by(|a, b| {
            let distance =
                |target| (f64::from(objects.time(target).unwrap_or_default()) - time).abs();
            distance(*a).total_cmp(&distance(*b))
        })
    }

    pub(super) fn hit_at(&self, canvas: &Canvas<'_>, point: Pos2) -> Option<Hit> {
        let g = canvas.geometry;
        let row = g.row_at(point.y, self.scroll)?;
        let channel = canvas.view.project.channels.get(row)?;
        let hits = &canvas.view.layer.lanes[row].hits;
        let time = self.viewport.time(g.plot, point.x);
        let index =
            ruler::nearest(hits, time, |t| *t, self.reach(canvas.view, time)).or_else(|| {
                // On an instrument lane a moment also reaches along its notes' dashes,
                // to the end of its longest note (keysounds.md §12.4).
                if !channel.is_instrument() {
                    return None;
                }
                let before = hits.partition_point(|&t| f64::from(t) <= time);
                (0..before).rev().take(64).find(|&i| {
                    let longest = channel.notes_at(hits[i]).iter().map(|n| n.length).max();
                    f64::from(hits[i].saturating_add(longest.unwrap_or(0))) >= time
                })
            })?;
        Some((channel.id, hits[index]))
    }

    pub(super) fn object_at(&self, canvas: &Canvas<'_>, point: Pos2) -> Option<Target> {
        self.target_at(
            canvas.view,
            self.viewport.time(canvas.geometry.plot, point.x),
            f64::from(t::HIT_RADIUS) / self.viewport.scale,
        )
    }

    fn right_click(
        &mut self,
        canvas: &Canvas<'_>,
        point: Pos2,
        emit: Emit<'_>,
    ) -> Option<ContextTarget> {
        let g = canvas.geometry;
        let view = canvas.view;
        // The overview's top edge is also the lanes' foot: it belongs to the overview,
        // which has no menu, as it does for a click, the cursor and the hint (D-172).
        if g.hscroll.contains(point) {
            return None;
        }
        if g.volume.contains(point) {
            let envelope = curve(view, self.level);
            if let Some(i) = self.volume_point(g, envelope, point) {
                let mut points = envelope.points.clone();
                points.remove(i);
                set_curve(emit, view, self.level, points);
            } else if let Some(i) = self.volume_segment(g, envelope, point) {
                // D-123: the segment itself switches between ramp and step, so the point
                // it starts at needn't be in view.
                let mut points = envelope.points.clone();
                points[i].curve = match points[i].curve {
                    Curve::Linear => Curve::Step,
                    Curve::Step => Curve::Linear,
                };
                set_curve(emit, view, self.level, points);
            }
            return None;
        }
        if g.objects.contains(point) {
            if let Some(target) = self.object_at(canvas, point) {
                return Some(ContextTarget::Object(target));
            }
            if let Some(slider_time) = self.slider_body_at(canvas, point) {
                if !self.slider_bodies.contains(&slider_time) {
                    self.slider_bodies = BTreeSet::from([slider_time]);
                }
                return Some(ContextTarget::SliderBody(slider_time));
            }
            return None;
        }
        if let Some(hit) = self.hit_at(canvas, point) {
            // D-51: a hit's secondary click deletes it; context menus are for the lane
            // and objects.
            edit(
                emit,
                Edit::RemoveEvents {
                    diff: view.layer.file.clone(),
                    events: vec![hit],
                },
            );
            self.selection.remove(&hit);
            return None;
        }
        let row = g.row_at(point.y, self.scroll)?;
        let channel = view.project.channels.get(row)?;
        if channel.is_instrument() {
            return None;
        }
        Some(ContextTarget::Empty((
            channel.id,
            self.snap(view, self.viewport.time(g.plot, point.x)),
        )))
    }
}
