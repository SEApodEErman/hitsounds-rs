//! Moving the view and the playhead: jumps, zoom, the wheel, and going to the next issue,
//! merge or bookmark.

use super::{
    Canvas, END_PAD_MS, LEAD, MAX_SCALE, PLAYHEAD_ANCHOR, Timeline, edit,
    geometry::{Geometry, Viewport},
    seek,
};
use crate::editor::{
    render_data::{Issue, IssueKind},
    ruler,
    timeline_rows::Rows,
};
use crate::{app::Intent, i18n, theme as t, views::Emit, worker::ProjectView};
use eframe::egui::{self, Id, MouseWheelUnit, Pos2, Rect, Sense, Ui, pos2, vec2};
use hs_core::{ChannelId, Edit, Ms, TimeRange};
use hs_session::Clock;
use std::collections::BTreeSet;

/// A wheel step this soon after the last one continues from where that one went, since
/// the clock shows a seek only once it is heard (D-92). Longer than the output latency.
const WHEEL_CHAIN_SECONDS: f64 = 0.35;
/// How far the clock may be from where the last wheel step went for the next step to
/// still continue from it; further means something else moved the playhead.
const WHEEL_CHAIN_MS: f64 = 350.0;

pub(super) struct Zoom {
    pub(super) start: Viewport,
    pub(super) end: Viewport,
    pub(super) at: f64,
}

/// Where a wheel turn lands, for [`Timeline::wheel_over`].
pub(crate) struct WheelArea<'a> {
    pub view: &'a ProjectView,
    pub clock: &'a Clock,
    pub reduced: bool,
    /// The time axis's plot, whose left edge anchors Alt+Wheel zoom.
    pub plot: Rect,
    /// How far one page of wheel scrolls, in points.
    pub page: f32,
    /// A column whose plain wheel scrolls rows instead of seeking.
    pub rack: Option<Rect>,
}

impl Timeline {
    pub fn range(&self) -> Option<TimeRange> {
        let mut times = self.selection.iter().map(|&(_, time)| time);
        let first = times.next()?;
        let (start, end) = times.fold((first, first), |(lo, hi), t| (lo.min(t), hi.max(t)));
        Some(TimeRange { start, end })
    }

    pub fn jump(&mut self, view: &ProjectView, time: Ms) {
        self.tween = None;
        self.pin(view, f64::from(time));
    }

    /// Seeks to the next editor bookmark after `position`, or the previous one before it
    /// when `backwards`, wrapping round the song's ends (D-159). A bookmark within 1 ms
    /// of the playhead counts as the one it is already on.
    pub fn step_bookmark(
        &mut self,
        view: &ProjectView,
        position: f64,
        backwards: bool,
        emit: Emit<'_>,
    ) {
        let (marks, _) = self.cues(view);
        let target = if backwards {
            marks
                .iter()
                .rev()
                .find(|&&mark| f64::from(mark) < position - 1.0)
                .or_else(|| marks.last())
        } else {
            marks
                .iter()
                .find(|&&mark| f64::from(mark) > position + 1.0)
                .or_else(|| marks.first())
        };
        let Some(&mark) = target else {
            emit(Intent::Notice(i18n::t("canvas-no-bookmarks")));
            return;
        };
        self.jump(view, mark);
        seek(emit, f64::from(mark));
    }

    /// The editor bookmark whose ruler tick is within 6 pt of `point` (D-159).
    pub(super) fn bookmark_at(&self, canvas: &Canvas<'_>, point: Pos2) -> Option<Ms> {
        let g = canvas.geometry;
        let (marks, _) = self.cues(canvas.view);
        // Only the tick's own height, so scrubbing the rest of the ruler stays free.
        if marks.is_empty() || !g.ruler.contains(point) || point.y > g.ruler.top() + 10.0 {
            return None;
        }
        let time = self.viewport.time(g.plot, point.x);
        let limit = 6.0 / self.viewport.scale;
        ruler::nearest(marks, time, |mark| *mark, limit).map(|index| marks[index])
    }

    /// Seeks to `time` and brings the view along, the playhead at [`PLAYHEAD_ANCHOR`],
    /// with Follow on or off: the song overview's seek (D-172).
    pub(super) fn seek_into_view(&mut self, view: &ProjectView, time: f64, emit: Emit<'_>) {
        self.tween = None;
        self.pin(view, time);
        seek(emit, time);
    }

    /// Scrolls so `time` sits at [`PLAYHEAD_ANCHOR`] of the plot's width, or as near as
    /// the song's ends allow.
    pub(super) fn pin(&mut self, view: &ProjectView, time: f64) {
        self.anchor_view(view, time, PLAYHEAD_ANCHOR);
    }

    /// Scrolls so `time` sits at `anchor` (0 to 1) across the plot, or as near as the
    /// song's ends allow.
    pub(super) fn anchor_view(&mut self, view: &ProjectView, time: f64, anchor: f64) {
        self.viewport.left =
            (time * self.viewport.scale + LEAD - f64::from(self.width) * anchor).max(0.0);
        self.viewport = self.viewport.bounded(view.length_ms, self.width);
    }

    /// Shows the song's start, for *Go to the start* (D-207). A seek alone moves the view
    /// only when the playhead moves and Follow is on.
    pub(crate) fn show_start(&mut self) {
        self.tween = None;
        self.viewport.left = 0.0;
    }

    /// Centres the view on `time` without touching the playhead: the song overview's
    /// move with the playhead locked (D-194), so the outline lands where it was clicked.
    pub(super) fn browse_to(&mut self, view: &ProjectView, time: f64) {
        self.tween = None;
        self.anchor_view(view, time, 0.5);
    }

    pub fn next_issue(
        &mut self,
        view: &ProjectView,
        position: f64,
        backwards: bool,
        emit: Emit<'_>,
    ) {
        let issues = &view.layer.issues;
        if issues.is_empty() {
            return;
        }
        let index = self
            .issue
            .and_then(|current| issues.iter().position(|issue| *issue == current));
        let next = if backwards {
            index
                .unwrap_or_else(|| issues.partition_point(|issue| f64::from(issue.time) < position))
                .checked_sub(1)
                .unwrap_or(issues.len() - 1)
        } else {
            index.map_or_else(
                || issues.partition_point(|issue| f64::from(issue.time) <= position),
                |i| i + 1,
            ) % issues.len()
        };
        self.select_issue(view, issues[next], emit);
    }

    /// Selects `channel`'s first merged hit after `position`, wrapping round, and seeks
    /// to it (D-134). The row stays where it is, since its rack mark was just clicked.
    pub fn next_merge(
        &mut self,
        view: &ProjectView,
        position: f64,
        channel: ChannelId,
        emit: Emit<'_>,
    ) {
        let hits = || {
            view.layer
                .merged
                .range((channel, Ms::MIN)..=(channel, Ms::MAX))
        };
        let Some((&hit, merge)) = hits()
            .find(|((_, time), _)| f64::from(*time) > position + 0.5)
            .or_else(|| hits().next())
        else {
            return;
        };
        self.channel = Some(channel);
        self.editing_notes = false;
        self.selection = BTreeSet::from([hit]);
        self.object = Some(merge.target);
        // The review's list follows along when this moment is one of its issues.
        self.issue = view
            .layer
            .issues
            .iter()
            .find(|i| i.kind == IssueKind::SetsMerged && i.target == Some(merge.target))
            .copied();
        self.jump(view, hit.1);
        seek(emit, f64::from(hit.1));
    }

    pub fn select_issue(&mut self, view: &ProjectView, issue: Issue, emit: Emit<'_>) {
        self.editing_notes = false;
        self.issue = Some(issue);
        self.object = issue.target;
        if let Some(channel) = issue.channel {
            self.channel = Some(channel);
            self.reveal(view, channel, true, emit);
        }
        if issue.kind == IssueKind::MissingKey {
            self.selection = issue.channel.map(|c| (c, issue.time)).into_iter().collect();
        } else if issue.target.is_none() {
            self.selection = view
                .project
                .channels
                .iter()
                .map(|c| (c.id, issue.time))
                .filter(|hit| view.layer.orphans.contains(hit))
                .collect();
        }
        self.jump(view, issue.time);
        seek(emit, f64::from(issue.time));
    }

    /// Brings a channel's row into view: a folded group opens to show it (D-177), and
    /// the lanes scroll to it: to its top when `to_top` (an issue jump), otherwise only
    /// as far as it takes, so picking a row that shows never moves the lanes.
    pub fn reveal(&mut self, view: &ProjectView, channel: ChannelId, to_top: bool, emit: Emit<'_>) {
        let Some(&index) = view.layer.rows.get(&channel) else {
            return;
        };
        let row = match Rows::new(&view.project, None).channel(index) {
            Some(row) => row,
            None => {
                let Some(group) = view.project.channels[index].group else {
                    return;
                };
                let open = Edit::FoldGroup {
                    id: group,
                    folded: false,
                };
                // Scroll to where the channel will be once it is open.
                let mut unfolded = view.project.clone();
                let row = unfolded
                    .apply(&open)
                    .ok()
                    .and_then(|_| Rows::new(&unfolded, None).channel(index));
                edit(emit, open);
                if let Some(row) = row {
                    self.scroll = row.top;
                }
                return;
            }
        };
        // Out of view below: scroll just far enough to show the whole row.
        let below = row.bottom() - self.lanes_height;
        if to_top || row.top < self.scroll || below > row.top {
            self.scroll = row.top;
        } else if below > self.scroll {
            self.scroll = below;
        }
    }

    pub fn zoom(&mut self, view: &ProjectView, factor: f64, anchor: f32, now: f64, reduced: bool) {
        let width = self.width;
        let anchor = f64::from(anchor.clamp(0.0, width)) - LEAD;
        let from = self.tween.as_ref().map_or(self.viewport, |tween| tween.end);
        let min = Self::fit_scale(view, width);
        let scale = (from.scale * factor).clamp(min, MAX_SCALE);
        let anchor_time = (from.left + anchor) / from.scale;
        let end = Viewport {
            scale,
            left: anchor_time * scale - anchor,
        }
        .bounded(view.length_ms, width);
        self.set_view(end, now, reduced);
    }

    pub fn zoom_center(&mut self, view: &ProjectView, factor: f64, now: f64, reduced: bool) {
        self.zoom(view, factor, self.width / 2.0, now, reduced);
    }

    pub fn fit(&mut self, view: &ProjectView, now: f64, reduced: bool) {
        let scale = Self::fit_scale(view, self.width);
        self.set_view(Viewport { scale, left: 0.0 }, now, reduced);
    }

    fn fit_scale(view: &ProjectView, width: f32) -> f64 {
        ((f64::from(width) - LEAD).max(1.0) / (view.length_ms + END_PAD_MS)).min(MAX_SCALE)
    }

    fn set_view(&mut self, end: Viewport, now: f64, reduced: bool) {
        if reduced {
            self.viewport = end;
            self.tween = None;
        } else {
            self.tween = Some(Zoom {
                start: self.viewport,
                end,
                at: now,
            });
        }
    }

    pub(super) fn scrollbar(&mut self, ui: &mut Ui, geo: Geometry<'_>, max_scroll: f32) {
        let rect = Rect::from_min_max(pos2(geo.plot.right(), geo.lanes.top()), geo.body.max);
        if rect.height() <= 0.0 {
            return;
        }
        let response = ui.interact(
            rect,
            Id::new("timeline-channel-scroll"),
            Sense::click_and_drag(),
        );
        let fraction = (rect.height() / (rect.height() + max_scroll)).clamp(0.08, 1.0);
        let height = fraction * rect.height();
        let span = (rect.height() - height).max(1.0);
        if (response.clicked() || response.dragged())
            && let Some(point) = response.interact_pointer_pos()
        {
            self.scroll =
                ((point.y - rect.top() - height / 2.0) / span).clamp(0.0, 1.0) * max_scroll;
        }
        let top = rect.top() + self.scroll / max_scroll * span;
        let handle = Rect::from_min_size(
            pos2(rect.left() + 2.0, top),
            vec2(rect.width() - 4.0, height),
        );
        ui.painter().rect_filled(rect, 0, t::STAGE);
        ui.painter().rect_filled(
            handle,
            t::SMALL,
            if response.hovered() { t::DIM } else { t::EDGE },
        );
    }

    pub(super) fn wheel(&mut self, ui: &Ui, canvas: &Canvas<'_>, now: f64, emit: Emit<'_>) {
        let g = canvas.geometry;
        let rack = self.wheel_over(
            ui,
            WheelArea {
                view: canvas.view,
                clock: canvas.clock,
                reduced: canvas.reduced,
                plot: g.plot,
                page: g.lanes.height(),
                rack: Some(g.rack),
            },
            now,
            emit,
        );
        if rack != 0.0 {
            self.scroll = (self.scroll - rack).clamp(0.0, g.max_scroll());
        }
    }

    /// The wheel over a time axis (D-42): seek by snap, Alt zooms, Ctrl changes the snap
    /// divisor. The timeline and the piano roll share it (D-106 (8)). Turns over
    /// `area.rack` without Ctrl are returned in points for the caller to scroll with.
    pub(crate) fn wheel_over(
        &mut self,
        ui: &Ui,
        area: WheelArea<'_>,
        now: f64,
        emit: Emit<'_>,
    ) -> f32 {
        let WheelArea {
            view,
            clock,
            reduced,
            plot,
            page,
            rack,
        } = area;
        let mut rack_points = 0.0;
        let (hover, wheels) = ui.input(|input| {
            let events: Vec<_> = input
                .events
                .iter()
                .filter_map(|event| match *event {
                    egui::Event::MouseWheel {
                        unit,
                        delta,
                        modifiers,
                    } => Some((unit, delta, modifiers)),
                    _ => None,
                })
                .collect();
            (input.pointer.hover_pos(), events)
        });
        let Some(hover) = hover else {
            return 0.0;
        };
        let mut seek_to = None;
        for (unit, delta, mods) in wheels {
            let shift_only = mods.shift && !mods.alt && !mods.ctrl && !mods.command;
            let y = if delta.y == 0.0 && shift_only {
                delta.x
            } else {
                delta.y
            };
            let points = y * match unit {
                MouseWheelUnit::Point => 1.0,
                MouseWheelUnit::Line => 40.0,
                MouseWheelUnit::Page => page,
            };
            if points == 0.0 {
                continue;
            }
            if mods.alt {
                self.zoom(
                    view,
                    f64::from(points.clamp(-200.0, 200.0) * 0.0015).exp(),
                    hover.x - plot.left(),
                    now,
                    reduced,
                );
            } else if rack.is_some_and(|rack| rack.contains(hover)) && !mods.ctrl && !mods.command {
                rack_points += points;
            } else {
                // Turning the other way drops what was gathered the old way, so a
                // touchpad reverses at once instead of first undoing the carry.
                if self.wheel_carry != 0.0 && self.wheel_carry.signum() != points.signum() {
                    self.wheel_carry = 0.0;
                }
                self.wheel_carry += points;
                if self.wheel_carry.abs() < 40.0 {
                    continue;
                }
                let direction = self.wheel_carry.signum();
                self.wheel_carry = 0.0;
                if mods.ctrl || mods.command {
                    self.divisor = ruler::step_divisor(self.divisor, direction > 0.0);
                } else {
                    let steps = -(direction as i32) * if mods.shift { 4 } else { 1 };
                    seek_to = Some(self.snap_target(view, clock, now, seek_to, steps));
                }
            }
        }
        if let Some(time) = seek_to {
            self.seek_snapped(view, time, emit);
        }
        rack_points
    }

    /// Steps the playhead `steps` snaps as one wheel notch does (D-42): the arrow keys,
    /// as in osu!'s editor (D-174).
    pub(crate) fn step_snap(
        &mut self,
        view: &ProjectView,
        clock: &Clock,
        now: f64,
        steps: i32,
        emit: Emit<'_>,
    ) {
        let time = self.snap_target(view, clock, now, None, steps);
        self.seek_snapped(view, time, emit);
    }

    /// Where `steps` snaps from `from` (or from [`Self::wheel_from`]) land. While the song
    /// plays a step is a whole beat.
    fn snap_target(
        &mut self,
        view: &ProjectView,
        clock: &Clock,
        now: f64,
        from: Option<f64>,
        steps: i32,
    ) -> f64 {
        let divisor = if clock.playing { 1 } else { self.divisor };
        let from = from.unwrap_or_else(|| self.wheel_from(clock, now, steps > 0));
        let time = view
            .layer
            .grid
            .step(from, divisor, steps)
            .min(view.length_ms);
        self.wheel_seek = Some((time, now));
        time
    }

    fn seek_snapped(&mut self, view: &ProjectView, time: f64, emit: Emit<'_>) {
        seek(emit, time);
        if self.options.follow {
            self.jump(view, time as Ms);
        }
    }

    /// Where the next wheel step starts (D-92). A seek reaches the clock only once it is
    /// heard, one output latency later, so the clock alone would send a quick second
    /// step to the same beat. Steps soon after a wheel seek continue from it instead:
    /// forward from where playback has got to since, back from the beat it went to, so
    /// every notch moves a beat even while the song plays.
    fn wheel_from(&self, clock: &Clock, now: f64, forward: bool) -> f64 {
        let Some((target, at)) = self.wheel_seek else {
            return clock.position_ms;
        };
        let elapsed = now - at;
        let heard = if clock.playing {
            target + elapsed.max(0.0) * 1000.0 * clock.rate
        } else {
            target
        };
        if elapsed >= WHEEL_CHAIN_SECONDS || (clock.position_ms - heard).abs() > WHEEL_CHAIN_MS {
            clock.position_ms
        } else if forward {
            heard
        } else {
            target
        }
    }

    pub(crate) fn snap(&self, view: &ProjectView, time: f64) -> Ms {
        // D-206: preview a pattern step on the 1/48-beat grid, ignoring object magnets.
        if self.clips.in_place.is_some() && view.layer.file.is_none() {
            let grid = &view.layer.grid;
            return grid.snap(
                grid.nearest_tick(time, self.divisor),
                hs_core::pattern::TICKS_PER_BEAT,
            );
        }
        self.target_at(
            view,
            time,
            (f64::from(t::HIT_RADIUS) / self.viewport.scale).min(32.0),
        )
        .and_then(|target| view.layer.objects.as_ref()?.time(target))
        .unwrap_or_else(|| view.layer.grid.snap(time, self.divisor))
        .max(0)
    }
}
