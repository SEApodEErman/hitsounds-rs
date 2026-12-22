//! The strip's pointer gestures: placing, moving, stretching, trimming and painting clips.

use super::{
    Clips,
    clip_layout::{pack_rows, row_span},
    pattern_edits::{put_clips, shift, shifted},
};
use crate::editor::timeline::{Canvas, Tool, Viewport, edit};
use crate::{app::Intent, i18n, views::Emit, worker::ProjectView};
use eframe::egui::{self, Id, Pos2, Rect, Sense, Ui, WidgetInfo, WidgetType, pos2};
use hs_core::{ChannelId, Clip, ClipId, Ms, pattern::TICKS_PER_BEAT};
use std::collections::BTreeSet;

/// How close to a clip's ends a press stretches or trims the clip, in points.
pub(super) const STRETCH_EDGE: f32 = 6.0;
/// The most of a narrow clip's width each end handle takes, so it can still be moved
/// (D-183).
pub(super) const STRETCH_SHARE: f32 = 0.3;

/// Which part of a clip a press took.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Grip {
    Body,
    /// The left edge: trims the clip's start, keeping the pattern's phase (D-206).
    Start,
    /// The right edge: stretches its end.
    End,
}

/// A drag on a clip: moving or cloning the selection, or trimming or stretching one
/// clip's edge.
#[derive(Clone)]
pub(super) struct Drag {
    id: ClipId,
    grip: Grip,
    /// Shift held: copies go where the drag ends and the clips stay (D-206).
    pub(super) clone: bool,
    from_ms: f64,
    pub(super) to_ms: f64,
    /// The clips it moves: the selection, or the pressed clip alone.
    pub(super) ids: BTreeSet<ClipId>,
}

/// A drag on empty strip (D-206).
#[derive(Clone, Copy)]
pub(super) enum Sweep {
    /// Selects the clips it touches; additive adds them to the selection.
    Box {
        from_ms: f64,
        from_y: f32,
        to: Pos2,
        additive: bool,
    },
    /// Lays copies of the active pattern back to back from `at` to the pointer, or one
    /// copy for the Draw tool.
    Paint { at: Ms, to: f64, single: bool },
}

/// A drag across step cells: the cell it began on and what it would make of the others,
/// and once it reaches another cell, whether it turns cells on or off. A press that
/// never leaves its cell is a click.
#[derive(Clone, Default)]
pub(super) struct Stroke {
    pub(super) origin: Option<(ChannelId, u32, bool)>,
    pub(super) paint: Option<bool>,
    /// Every cell the drag has painted. They are only drawn until the button is let go;
    /// then one edit lays them all, so the drag is one undo step (D-183).
    pub(super) cells: Vec<hs_core::Step>,
    /// Where the pointer was a frame ago: a fast drag paints the cells between.
    pub(super) last: Option<Pos2>,
    /// The button was let go: nothing more is painted.
    pub(super) released: bool,
    /// The edit was sent; the cells stay drawn until the project has it.
    pub(super) sent: bool,
}

impl Clips {
    /// How far a body drag moves its clips, in ticks: the pressed clip's start moves
    /// by whole snaps of the current divisor.
    pub(super) fn drag_ticks(drag: &Drag, view: &ProjectView, divisor: u32) -> i64 {
        let Some(clip) = view.project.clip(drag.id) else {
            return 0;
        };
        let grid = &view.layer.grid;
        let delta = drag.to_ms - drag.from_ms;
        let first = grid.nearest_tick(f64::from(clip.start), TICKS_PER_BEAT);
        let start = grid.snap(f64::from(clip.start) + delta, divisor);
        let begin = grid.nearest_tick(f64::from(start), TICKS_PER_BEAT);
        grid.ticks_between(first, begin, TICKS_PER_BEAT)
    }

    /// Where a clip shows while dragged: moved by whole snaps, its end stretched to a
    /// snap, or its start trimmed to one (D-206), each kept a step long; with the
    /// offset into its pattern its start has then.
    pub(super) fn placed(
        drag: Option<&Drag>,
        view: &ProjectView,
        divisor: u32,
        clip: &Clip,
    ) -> (Ms, Ms, u32) {
        let unchanged = (clip.start, clip.end, clip.offset_ticks);
        let Some(drag) = drag.filter(|d| !d.clone && d.ids.contains(&clip.id)) else {
            return unchanged;
        };
        let grid = &view.layer.grid;
        let delta = drag.to_ms - drag.from_ms;
        let first = grid.nearest_tick(f64::from(clip.start), TICKS_PER_BEAT);
        match drag.grip {
            Grip::Body => {
                let ticks = Self::drag_ticks(drag, view, divisor);
                // The whole selection moves, or none of it.
                let all = drag.ids.iter().all(|&id| {
                    view.project
                        .clip(id)
                        .is_some_and(|c| shifted(grid, c, ticks).is_some())
                });
                match shifted(grid, clip, ticks).filter(|_| all) {
                    Some((start, end)) => (start, end, clip.offset_ticks),
                    None => unchanged,
                }
            }
            Grip::End => {
                let least = grid.advance(first, TICKS_PER_BEAT, 1).ceil() as Ms;
                let end = grid.snap(f64::from(clip.end) + delta, divisor).max(least);
                (clip.start, end, clip.offset_ticks)
            }
            Grip::Start => {
                let length = view
                    .project
                    .pattern(clip.pattern)
                    .map_or(TICKS_PER_BEAT, |p| p.length.max(1));
                let last = grid.nearest_tick(f64::from(clip.end), TICKS_PER_BEAT);
                let latest = shift(grid, last, -1);
                let start = grid.snap(f64::from(clip.start) + delta, divisor);
                let begin = grid
                    .nearest_tick(f64::from(start), TICKS_PER_BEAT)
                    .min(latest)
                    .max(0.0);
                let moved = grid.ticks_between(first, begin, TICKS_PER_BEAT);
                let offset =
                    (i64::from(clip.offset_ticks) + moved).rem_euclid(i64::from(length)) as u32;
                (begin.floor() as Ms, clip.end, offset)
            }
        }
    }

    /// The clip under `point` on the strip, and the part of it.
    pub(super) fn at(
        &self,
        view: &ProjectView,
        viewport: Viewport,
        plot: Rect,
        strip: Rect,
        point: Pos2,
    ) -> Option<(ClipId, Grip)> {
        if !strip.contains(point) {
            return None;
        }
        let (rows, count) = pack_rows(&view.project.clips);
        view.project.clips.iter().rev().find_map(|clip| {
            let (top, bottom) = row_span(strip, rows.get(&clip.id).copied()?, count);
            if point.y < top - 1.0 || point.y > bottom + 1.0 {
                return None;
            }
            let left = viewport.x(plot, f64::from(clip.start));
            let right = viewport.x(plot, f64::from(clip.end)).max(left + 4.0);
            let edge = STRETCH_EDGE.min((right - left) * STRETCH_SHARE);
            (point.x >= left && point.x <= right + 2.0).then_some((
                clip.id,
                if point.x >= right - edge {
                    Grip::End
                } else if point.x <= left + edge {
                    Grip::Start
                } else {
                    Grip::Body
                },
            ))
        })
    }

    /// Lays `count` copies of the active pattern back to back from `at` (D-206), as one
    /// undo step, and selects them.
    pub(super) fn stamp(&mut self, view: &ProjectView, at: Ms, count: u32, emit: Emit<'_>) {
        if view.layer.file.is_some() {
            return;
        }
        let Some(pattern) = self.active.and_then(|id| view.project.pattern(id)) else {
            emit(Intent::Notice(i18n::t("notice-pick-a-pattern")));
            return;
        };
        let grid = &view.layer.grid;
        let mut begin = grid.nearest_tick(f64::from(at), TICKS_PER_BEAT);
        let mut clips = Vec::new();
        for _ in 0..count.max(1) {
            let end = grid.advance(begin, TICKS_PER_BEAT, u64::from(pattern.length));
            clips.push(Clip {
                id: 0,
                pattern: pattern.id,
                start: begin.max(0.0).floor() as Ms,
                end: end.floor() as Ms,
                offset_ticks: 0,
                hits: Vec::new(),
            });
            begin = end;
        }
        self.lay_and_select(view, clips, emit);
    }

    /// How many back-to-back copies of the active pattern a paint from `at` to `to`
    /// lays: enough to reach the pointer, at least one.
    pub(super) fn paint_count(&self, view: &ProjectView, at: Ms, to: f64) -> u32 {
        let Some(pattern) = self.active.and_then(|id| view.project.pattern(id)) else {
            return 0;
        };
        let grid = &view.layer.grid;
        let first = grid.nearest_tick(f64::from(at), TICKS_PER_BEAT);
        let ticks = grid.ticks_between(first, to, TICKS_PER_BEAT).max(0);
        let length = i64::from(pattern.length.max(1));
        (((ticks + length - 1) / length).clamp(1, 512)) as u32
    }

    /// D-204, D-206: capture the grip and its song time before scrolling the shared
    /// viewport. Both the lanes and the strip then paint using the same new view.
    pub(in crate::editor) fn begin(
        &mut self,
        ui: &mut Ui,
        canvas: &Canvas<'_>,
        viewport: Viewport,
        (divisor, tool): (u32, Tool),
    ) -> Option<egui::Response> {
        let g = canvas.geometry;
        let view = canvas.view;
        let strip = g.clips;
        self.strip = Some(strip);
        if strip.height() <= 0.0 {
            self.held = false;
            self.drag = None;
            self.sweep = None;
            return None;
        }
        let response = ui.interact(
            strip,
            Id::new("clips-strip"),
            if canvas.ready {
                Sense::click_and_drag()
            } else {
                Sense::hover()
            },
        );
        response.widget_info(|| {
            WidgetInfo::labeled(WidgetType::Other, canvas.ready, i18n::t("clips-strip"))
        });
        self.held = response.is_pointer_button_down_on();
        let modifiers = ui.input(|i| i.modifiers);
        let grid = &view.layer.grid;
        if response.drag_started_by(egui::PointerButton::Primary)
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
        {
            ui.memory_mut(|m| m.request_focus(crate::editor::timeline::surface_id()));
            self.focused = true;
            match self.at(view, viewport, g.plot, strip, origin) {
                Some(_) if tool == Tool::Delete => {}
                Some((id, grip)) => {
                    if !self.selection.contains(&id) {
                        self.select_only(id);
                    } else {
                        self.selected = Some(id);
                    }
                    let ids = if grip == Grip::Body {
                        self.selection.clone()
                    } else {
                        [id].into()
                    };
                    self.drag = Some(Drag {
                        id,
                        grip,
                        clone: grip == Grip::Body && modifiers.shift,
                        from_ms: viewport.time(g.plot, origin.x),
                        to_ms: viewport.time(g.plot, origin.x),
                        ids,
                    });
                }
                None => {
                    let time = viewport.time(g.plot, origin.x);
                    self.sweep = Some(match tool {
                        Tool::Paint | Tool::Draw if !modifiers.command => Sweep::Paint {
                            at: grid.snap(time, divisor),
                            to: time,
                            single: tool == Tool::Draw,
                        },
                        _ => Sweep::Box {
                            from_ms: time,
                            from_y: origin.y,
                            to: origin,
                            additive: modifiers.command || modifiers.shift,
                        },
                    });
                }
            }
        }
        Some(response)
    }

    pub(in crate::editor) fn dragging(&self) -> bool {
        self.drag.is_some() || self.sweep.is_some()
    }

    pub(in crate::editor) fn scrolls_at_edge(&self) -> bool {
        self.dragging() && !matches!(self.sweep, Some(Sweep::Paint { single: true, .. }))
    }

    /// Lays the clips a drag moved, cloned, trimmed or stretched, as one undo step.
    pub(super) fn finish_drag(&mut self, view: &ProjectView, divisor: u32, emit: Emit<'_>) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        let grid = &view.layer.grid;
        if drag.clone {
            let ticks = Self::drag_ticks(&drag, view, divisor);
            if ticks == 0 {
                return;
            }
            let copies: Option<Vec<Clip>> = drag
                .ids
                .iter()
                .filter_map(|&id| view.project.clip(id))
                .map(|c| {
                    let (start, end) = shifted(grid, c, ticks)?;
                    Some(Clip {
                        id: 0,
                        start,
                        end,
                        hits: Vec::new(),
                        ..c.clone()
                    })
                })
                .collect();
            if let Some(copies) = copies {
                self.lay_and_select(view, copies, emit);
            }
            return;
        }
        let clips: Vec<Clip> = drag
            .ids
            .iter()
            .filter_map(|&id| view.project.clip(id))
            .filter_map(|c| {
                let (start, end, offset_ticks) = Self::placed(Some(&drag), view, divisor, c);
                ((start, end, offset_ticks) != (c.start, c.end, c.offset_ticks)).then(|| Clip {
                    start,
                    end,
                    offset_ticks,
                    ..c.clone()
                })
            })
            .collect();
        if !clips.is_empty()
            && let Some((change, _)) = put_clips(view, clips)
        {
            edit(emit, change);
        }
    }

    /// Ends a drag on empty strip: selects what a box touched, or lays the painted
    /// copies.
    pub(super) fn finish_sweep(
        &mut self,
        view: &ProjectView,
        viewport: Viewport,
        plot: Rect,
        strip: Rect,
        emit: Emit<'_>,
    ) {
        match self.sweep.take() {
            Some(Sweep::Box {
                from_ms,
                from_y,
                to,
                additive,
            }) => {
                let from = pos2(viewport.x(plot, from_ms), from_y);
                let area = Rect::from_two_pos(from, to);
                let (rows, count) = pack_rows(&view.project.clips);
                let hit: Vec<ClipId> = view
                    .project
                    .clips
                    .iter()
                    .filter(|clip| {
                        let Some(&row) = rows.get(&clip.id) else {
                            return false;
                        };
                        let (top, bottom) = row_span(strip, row, count);
                        let left = viewport.x(plot, f64::from(clip.start));
                        let right = viewport.x(plot, f64::from(clip.end)).max(left + 4.0);
                        area.intersects(Rect::from_min_max(pos2(left, top), pos2(right, bottom)))
                    })
                    .map(|c| c.id)
                    .collect();
                if !additive {
                    self.deselect();
                }
                self.selection.extend(hit.iter().copied());
                self.selected = hit.last().copied().or(self.selected);
            }
            Some(Sweep::Paint { at, to, single }) => {
                let count = if single {
                    1
                } else {
                    self.paint_count(view, at, to)
                };
                self.stamp(view, at, count, emit);
            }
            None => {}
        }
    }
}
