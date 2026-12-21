//! Linked pattern clips on the Base layer (D-181): the Clips strip over the lanes,
//! where a clip is selected, moved, stretched and opened, and the pattern editor, where
//! a step changes every clip of the pattern at once.

use super::canvas::{Canvas, Viewport, edit};
use super::grid::{BeatGrid, DIVISORS};
use crate::{
    i18n, theme as t,
    views::Emit,
    widgets::{self, Hint},
    worker::ProjectView,
};
use eframe::egui::{
    self, Align2, ComboBox, CursorIcon, DragValue, FontId, Id, Pos2, Rect, RichText, Sense,
    StrokeKind, Ui, WidgetInfo, WidgetType, pos2, vec2,
};
use hs_core::{
    Channel, ChannelId, Clip, ClipId, Edit, Ms, Pattern, PatternId,
    pattern::{TICKS_PER_BEAT, clip_end},
};

/// How close to a clip's right end a press stretches the clip, in points.
const STRETCH_EDGE: f32 = 6.0;
/// The most of a narrow clip's width its stretch handle takes, so it can still be moved
/// (D-183).
const STRETCH_SHARE: f32 = 0.3;

/// A pattern's colour on the strip (D-183), from the channel palette by its id, so a
/// pattern keeps its colour and its clips read as one.
pub(crate) fn pattern_color(id: PatternId) -> egui::Color32 {
    t::channel_color(t::channel_default(id))
}

/// The spans of the song more than one clip covers (D-183): their hits mix, and an edit
/// to either pattern lays its clip over the other's.
pub(crate) fn overlaps(clips: &[Clip]) -> Vec<(Ms, Ms)> {
    let mut spans: Vec<(Ms, Ms)> = clips.iter().map(|c| (c.start, c.end)).collect();
    spans.sort_unstable();
    let mut out: Vec<(Ms, Ms)> = Vec::new();
    for (i, &(_, end)) in spans.iter().enumerate() {
        for &(other, other_end) in &spans[i + 1..] {
            if other >= end {
                break;
            }
            let span = (other, end.min(other_end));
            match out.last_mut() {
                Some(last) if span.0 <= last.1 => last.1 = last.1.max(span.1),
                _ => out.push(span),
            }
        }
    }
    out
}
/// The widest a pattern may be, in beats.
const MAX_BEATS: u32 = 64;
/// One step cell of the pattern editor, in points.
pub(crate) const CELL: f32 = 18.0;
/// The width of a pattern editor row's channel name, in points.
const ROW_LABEL: f32 = 96.0;
/// The pattern editor's first width, wide enough for a 4-beat pattern at 1/4 (D-183).
const EDITOR_WIDTH: f32 = 680.0;
/// The height of the pattern editor's beat ruler, in points.
const RULER: f32 = 16.0;

/// Whether the Clips strip is shown: on Base, once the project has a pattern.
pub(crate) fn strip_shown(view: &ProjectView) -> bool {
    view.layer.file.is_none() && !view.project.patterns.is_empty()
}

/// Every clip of `pattern`, laid again on the layer's beat grid: the edit that makes a
/// change to the pattern reach all of them (D-181).
pub(crate) fn relaid(view: &ProjectView, pattern: Pattern) -> Edit {
    let clips = view
        .project
        .clips
        .iter()
        .filter(|c| c.pattern == pattern.id)
        .map(|c| Clip {
            hits: c.lay(&pattern, &view.project, &view.layer.grid),
            ..c.clone()
        })
        .collect();
    Edit::PutPattern { pattern, clips }
}

/// One clip laid where `start` and `end` say.
fn moved(view: &ProjectView, clip: &Clip, start: Ms, end: Ms) -> Option<Edit> {
    let pattern = view.project.pattern(clip.pattern)?.clone();
    // D-206: a left-trimmed clip keeps its offset.
    let hits = pattern.lay_from(
        &view.project,
        start,
        end,
        clip.offset_ticks,
        &view.layer.grid,
    );
    Some(Edit::PutPattern {
        pattern,
        clips: vec![Clip {
            start,
            end,
            hits,
            ..clip.clone()
        }],
    })
}

/// The beat at or before `time`.
fn beat_before(grid: &BeatGrid, time: f64) -> f64 {
    let tick = grid.nearest_tick(time, 1);
    if tick > time + 1.0 {
        grid.step(tick, 1, -1)
    } else {
        tick
    }
}

/// A new pattern from the selected hits of sample channels on Base, with a clip where
/// they are (D-181): from the beat at or before the first hit, as many whole beats as
/// they need. The hits are taken out and laid again by the clip, in one undo step.
pub(crate) fn from_selection(view: &ProjectView, hits: &[(ChannelId, Ms)]) -> Option<Edit> {
    if view.layer.file.is_some() {
        return None;
    }
    let hits: Vec<(ChannelId, Ms)> = hits
        .iter()
        .copied()
        .filter(|&(c, _)| view.project.channel(c).is_some_and(|c| !c.is_instrument()))
        .collect();
    let first = hits.iter().map(|h| h.1).min()?;
    let last = hits.iter().map(|h| h.1).max()?;
    let grid = &view.layer.grid;
    let origin = beat_before(grid, f64::from(first));
    let span = grid
        .ticks_between(origin, f64::from(last), TICKS_PER_BEAT)
        .max(0) as u32;
    let beats = (span / TICKS_PER_BEAT + 1).min(MAX_BEATS);
    let length = beats * TICKS_PER_BEAT;
    let start = origin.max(0.0).floor() as Ms;
    let end = grid
        .advance(origin, TICKS_PER_BEAT, u64::from(length))
        .floor() as Ms;
    // A selection longer than MAX_BEATS: only the hits the pattern holds move into it;
    // the rest stay where they are.
    let stop = clip_end(grid, end);
    let hits: Vec<(ChannelId, Ms)> = hits
        .into_iter()
        .filter(|&(_, time)| f64::from(time) < stop)
        .collect();
    let name = i18n::tf(
        "pattern-default-name",
        &[("number", view.project.next_pattern_id.into())],
    );
    let pattern = Pattern::from_hits(0, name, &hits, start, length, grid);
    let laid = pattern.lay(&view.project, start, end, grid);
    Some(Edit::Batch {
        edits: vec![
            Edit::RemoveEvents {
                diff: None,
                events: hits,
            },
            Edit::PutPattern {
                pattern,
                clips: vec![Clip {
                    id: 0,
                    pattern: 0,
                    start,
                    end,
                    offset_ticks: 0,
                    hits: laid,
                }],
            },
        ],
    })
}

/// The beats a new empty pattern has (D-183).
const NEW_PATTERN_BEATS: u32 = 4;

/// A new, empty pattern of four beats with a clip from the beat at or before `at`, and
/// the id it will have (D-183). On Base only; the editor opens on it once it exists.
pub(crate) fn new_pattern(view: &ProjectView, at: f64) -> Option<(Edit, PatternId)> {
    if view.layer.file.is_some() {
        return None;
    }
    let grid = &view.layer.grid;
    let origin = beat_before(grid, at.max(0.0));
    let length = NEW_PATTERN_BEATS * TICKS_PER_BEAT;
    let start = origin.max(0.0).floor() as Ms;
    let end = grid
        .advance(origin, TICKS_PER_BEAT, u64::from(length))
        .floor() as Ms;
    // hs-core gives a new pattern the next id (D-181), so the editor knows what to open.
    let id = view.project.next_pattern_id.max(1);
    let pattern = Pattern {
        id: 0,
        name: i18n::tf("pattern-default-name", &[("number", id.into())]),
        length,
        steps: Vec::new(),
    };
    let edit = Edit::PutPattern {
        pattern,
        clips: vec![Clip {
            id: 0,
            pattern: 0,
            start,
            end,
            offset_ticks: 0,
            hits: Vec::new(),
        }],
    };
    Some((edit, id))
}

/// A drag on a clip: moving it, or stretching its end.
#[derive(Clone, Copy)]
struct Drag {
    id: ClipId,
    stretch: bool,
    from: Pos2,
    to: Pos2,
}

/// What a right-click on the strip found: a clip, or a time on empty strip.
#[derive(Clone, Copy)]
enum Menu {
    Clip(ClipId),
    Empty(Ms),
}

/// The Clips strip and the pattern editor's state, part of the timeline (D-181).
#[derive(Default)]
pub(crate) struct Clips {
    pub selected: Option<ClipId>,
    drag: Option<Drag>,
    menu: Option<Menu>,
    /// The pattern open in the pattern editor, and the snap its grid shows.
    pub editing: Option<(PatternId, u32)>,
    /// A pattern just asked for, opened in the editor once the project has it (D-183).
    pub opening: Option<PatternId>,
    /// A drag across the pattern editor's cells (D-183).
    stroke: Stroke,
    /// A channel to hear once the step edit that lit it has gone. The app runs one job
    /// at a time, so a preview sent with the edit would make it drop the edit.
    audition: Option<ChannelId>,
}

/// A drag across step cells: the cell it began on, and once it reaches another cell,
/// whether it turns cells on or off. A press that never leaves its cell is a click.
#[derive(Clone, Default)]
struct Stroke {
    origin: Option<(ChannelId, u32, bool)>,
    paint: Option<bool>,
    /// Every cell the drag has painted. The app runs one job at a time and drops an
    /// edit sent while another runs, so each frame lays them all again: an edit lost
    /// mid-drag is sent again once the app is free.
    cells: Vec<hs_core::Step>,
}

impl Clips {
    /// Opens a pattern in the pattern editor, at a snap fine enough for every step.
    pub fn open(&mut self, pattern: &Pattern) {
        let fits = |d: u32| {
            pattern
                .steps
                .iter()
                .all(|s| s.at % (TICKS_PER_BEAT / d) == 0)
        };
        let divisor = DIVISORS
            .iter()
            .copied()
            .filter(|&d| d >= 4)
            .find(|&d| fits(d))
            .unwrap_or(16);
        self.editing = Some((pattern.id, divisor));
    }

    /// Forgets clips and patterns that are gone.
    pub fn adopt(&mut self, view: &ProjectView) {
        if let Some(id) = self.opening {
            if let Some(pattern) = view.project.pattern(id) {
                let pattern = pattern.clone();
                self.open(&pattern);
                self.opening = None;
            } else if view.project.next_pattern_id > id {
                // Made and gone again before it showed.
                self.opening = None;
            }
        }
        if self
            .selected
            .is_some_and(|id| view.project.clip(id).is_none())
        {
            self.selected = None;
        }
        // D-181: patterns are Base only, so a difficulty layer closes the editor and
        // ends a drag, which would otherwise lay Base hits on that layer's grid.
        let base = view.layer.file.is_none();
        if !base
            || self
                .editing
                .is_some_and(|(id, _)| view.project.pattern(id).is_none())
        {
            self.editing = None;
        }
        if !base || self.drag.is_some_and(|d| view.project.clip(d.id).is_none()) {
            self.drag = None;
        }
    }

    /// Where a clip shows while dragged: moved by whole snaps, or its end stretched to
    /// a snap but kept a step past its start.
    fn placed(
        drag: Option<Drag>,
        view: &ProjectView,
        viewport: Viewport,
        divisor: u32,
        clip: &Clip,
    ) -> (Ms, Ms) {
        let Some(drag) = drag.filter(|d| d.id == clip.id) else {
            return (clip.start, clip.end);
        };
        let grid = &view.layer.grid;
        let delta = f64::from(drag.to.x - drag.from.x) / viewport.scale;
        if drag.stretch {
            let first = grid.nearest_tick(f64::from(clip.start), TICKS_PER_BEAT);
            let least = grid.advance(first, TICKS_PER_BEAT, 1).ceil() as Ms;
            let end = grid.snap(f64::from(clip.end) + delta, divisor).max(least);
            (clip.start, end)
        } else {
            let first = grid.nearest_tick(f64::from(clip.start), TICKS_PER_BEAT);
            let ticks = grid
                .ticks_between(first, f64::from(clip.end), TICKS_PER_BEAT)
                .max(1) as u64;
            let start = grid.snap(f64::from(clip.start) + delta, divisor);
            let begin = grid.nearest_tick(f64::from(start), TICKS_PER_BEAT);
            let end = grid.advance(begin, TICKS_PER_BEAT, ticks).floor() as Ms;
            (start, end)
        }
    }

    /// The clip under `point` on the strip, and whether it is at the clip's end.
    fn at(
        &self,
        view: &ProjectView,
        viewport: Viewport,
        plot: Rect,
        strip: Rect,
        point: Pos2,
    ) -> Option<(ClipId, bool)> {
        if !strip.contains(point) {
            return None;
        }
        view.project.clips.iter().rev().find_map(|clip| {
            let left = viewport.x(plot, f64::from(clip.start));
            let right = viewport.x(plot, f64::from(clip.end)).max(left + 4.0);
            let edge = STRETCH_EDGE.min((right - left) * STRETCH_SHARE);
            (point.x >= left && point.x <= right + 2.0)
                .then_some((clip.id, point.x >= right - edge))
        })
    }

    /// Draws the strip and handles its clicks, drags and menus. Called after the
    /// timeline's own surface, so the strip takes the pointer over its rect.
    /// Returns whether the user interacted with the strip.
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        canvas: &Canvas<'_>,
        viewport: Viewport,
        divisor: u32,
        emit: Emit<'_>,
    ) -> bool {
        let g = canvas.geometry;
        let view = canvas.view;
        let strip = g.clips;
        if strip.height() <= 0.0 {
            return false;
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
        let pointer = response.interact_pointer_pos().or(response.hover_pos());
        let under = pointer.and_then(|p| self.at(view, viewport, g.plot, strip, p));
        if response.drag_started()
            && let Some(origin) = ui.input(|i| i.pointer.press_origin())
            && let Some((id, stretch)) = self.at(view, viewport, g.plot, strip, origin)
        {
            self.selected = Some(id);
            self.drag = Some(Drag {
                id,
                stretch,
                from: origin,
                to: origin,
            });
        }
        if let (Some(drag), Some(point)) = (self.drag.as_mut(), pointer) {
            drag.to = point;
        }
        if response.drag_stopped()
            && let Some(drag) = self.drag.take()
            && let Some(clip) = view.project.clip(drag.id)
        {
            let (start, end) = Self::placed(Some(drag), view, viewport, divisor, clip);
            if (start, end) != (clip.start, clip.end)
                && let Some(change) = moved(view, clip, start, end)
            {
                edit(emit, change);
            }
        }
        if response.clicked() {
            self.selected = under.map(|(id, _)| id);
            // Delete and Escape reach the timeline's keys from here (D-183).
            ui.memory_mut(|m| m.request_focus(super::canvas::surface_id()));
        }
        if response.double_clicked()
            && let Some((id, _)) = under
            && let Some(pattern) = view
                .project
                .clip(id)
                .and_then(|c| view.project.pattern(c.pattern))
        {
            self.open(pattern);
        }
        if response.secondary_clicked()
            && let Some(point) = pointer
        {
            ui.memory_mut(|m| m.request_focus(super::canvas::surface_id()));
            self.menu = Some(match under {
                Some((id, _)) => {
                    self.selected = Some(id);
                    Menu::Clip(id)
                }
                None => Menu::Empty(
                    view.layer
                        .grid
                        .snap(viewport.time(g.plot, point.x), divisor),
                ),
            });
        }
        if let Some(menu) = self.menu {
            response.context_menu(|ui| self.menu(ui, view, menu, emit));
        }

        // Paint: the strip, then each clip with its repeats marked.
        let painter = ui.painter().with_clip_rect(strip.intersect(g.plot));
        painter.rect_filled(strip, 0, t::CHROME);
        painter.hline(
            strip.x_range(),
            strip.bottom() - t::HAIRLINE,
            t::stroke(t::EDGE),
        );
        let grid = &view.layer.grid;
        // The pattern of the selected clip: its other clips are marked too (D-183).
        let family = self
            .selected
            .and_then(|id| view.project.clip(id))
            .map(|c| c.pattern);
        for clip in &view.project.clips {
            let Some(pattern) = view.project.pattern(clip.pattern) else {
                continue;
            };
            let (start, end) = Self::placed(self.drag, view, viewport, divisor, clip);
            let left = viewport.x(g.plot, f64::from(start));
            let right = viewport.x(g.plot, f64::from(end)).max(left + 4.0);
            if right < g.plot.left() || left > g.plot.right() {
                continue;
            }
            let rect = Rect::from_min_max(
                pos2(left, strip.top() + 3.0),
                pos2(right, strip.bottom() - 3.0),
            );
            let selected = self.selected == Some(clip.id);
            let sibling = !selected && family == Some(clip.pattern);
            let hovered = under.is_some_and(|(id, _)| id == clip.id);
            let colour = pattern_color(clip.pattern);
            let fill = t::tint(
                if hovered { t::HOVER } else { t::RAISED },
                colour,
                if sibling { 0.3 } else { 0.16 },
            );
            let edge = if selected {
                t::stroke(t::ACCENT)
            } else if sibling {
                t::stroke(colour)
            } else {
                t::stroke(t::EDGE_STRONG)
            };
            painter.rect(rect, t::SMALL, fill, edge, StrokeKind::Inside);
            // The pattern's colour down the clip's left edge.
            painter.rect_filled(
                Rect::from_min_size(rect.min, vec2(3.0_f32.min(rect.width()), rect.height())),
                t::SMALL,
                colour,
            );
            // The stretch handle shows while the clip is under the pointer.
            if hovered {
                let width = STRETCH_EDGE.min(rect.width() * STRETCH_SHARE);
                painter.rect_filled(
                    Rect::from_min_max(
                        pos2(rect.right() - width, rect.top() + 4.0),
                        pos2(rect.right() - 1.0, rect.bottom() - 4.0),
                    ),
                    1,
                    colour.gamma_multiply(0.6),
                );
            }
            // Each repeat after the first starts at a faint line.
            let first = grid.nearest_tick(f64::from(start), TICKS_PER_BEAT);
            for repeat in 1..512_u64 {
                let at = grid.advance(first, TICKS_PER_BEAT, repeat * u64::from(pattern.length));
                if at >= clip_end(grid, end) {
                    break;
                }
                let x = viewport.x(g.plot, at);
                if x > g.plot.right() {
                    break;
                }
                painter.vline(
                    x,
                    (rect.top() + 3.0)..=(rect.bottom() - 3.0),
                    t::stroke(t::EDGE_STRONG),
                );
            }
            widgets::fitted_text(
                &painter,
                pos2(left.max(g.plot.left()) + 6.0, rect.center().y),
                Align2::LEFT_CENTER,
                &pattern.name,
                FontId::proportional(t::META_SIZE),
                if selected { t::TEXT } else { t::MUTED },
                (right - left.max(g.plot.left()) - 10.0).max(0.0),
            );
        }
        // Where clips overlap, their hits mix: a warning bar along the strip's foot.
        for (start, end) in overlaps(&view.project.clips) {
            let left = viewport.x(g.plot, f64::from(start));
            let right = viewport.x(g.plot, f64::from(end)).max(left + 2.0);
            painter.rect_filled(
                Rect::from_min_max(
                    pos2(left, strip.bottom() - 3.0),
                    pos2(right, strip.bottom() - 1.0),
                ),
                0,
                t::WARNING,
            );
        }
        // The playhead runs through the strip as through the lanes.
        let x = viewport.x(g.plot, canvas.clock.position_ms);
        if g.plot.x_range().contains(x) {
            painter.vline(x, strip.y_range(), t::stroke(t::ACCENT));
        }
        if let Some((id, stretch)) = under {
            ui.ctx().set_cursor_icon(if stretch {
                CursorIcon::ResizeHorizontal
            } else if self.drag.is_some() {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            });
            if let Some((clip, pattern)) = view
                .project
                .clip(id)
                .and_then(|c| Some((c, view.project.pattern(c.pattern)?)))
            {
                let overlapping = overlaps(&view.project.clips)
                    .iter()
                    .any(|&(start, end)| start < clip.end && clip.start < end);
                let key = if overlapping {
                    "clips-clip-overlap-hint"
                } else {
                    "clips-clip-hint"
                };
                widgets::hint(
                    ui.ctx(),
                    Hint::new(i18n::tf(key, &[("pattern", pattern.name.as_str().into())]))
                        .key(i18n::t("key-drag"), i18n::t("clips-do-move"))
                        .key(i18n::t("key-double-click"), i18n::t("clips-do-edit"))
                        .key(i18n::t("key-right-click"), i18n::t("rail-do-menu")),
                );
            }
        } else if response.hovered() {
            widgets::hint(
                ui.ctx(),
                Hint::new(i18n::t("clips-strip-hint"))
                    .key(i18n::t("key-right-click"), i18n::t("clips-do-place")),
            );
        }
        response.clicked() || response.drag_started() || response.secondary_clicked()
    }

    fn menu(&mut self, ui: &mut Ui, view: &ProjectView, menu: Menu, emit: Emit<'_>) {
        ui.set_min_width(t::MENU_WIDTH - 40.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        match menu {
            Menu::Clip(id) => {
                let Some(clip) = view.project.clip(id) else {
                    return;
                };
                let Some(pattern) = view.project.pattern(clip.pattern) else {
                    return;
                };
                if ui.button(i18n::t("clips-edit-pattern")).clicked() {
                    self.open(pattern);
                    ui.close();
                }
                if ui.button(i18n::t("clips-duplicate")).clicked() {
                    // A copy right after this one, as long.
                    let grid = &view.layer.grid;
                    let first = grid.nearest_tick(f64::from(clip.start), TICKS_PER_BEAT);
                    let last = grid.nearest_tick(f64::from(clip.end), TICKS_PER_BEAT);
                    let ticks = grid.ticks_between(first, last, TICKS_PER_BEAT).max(1) as u64;
                    let end = grid.advance(last, TICKS_PER_BEAT, ticks).floor() as Ms;
                    let copy = Clip {
                        id: 0,
                        start: clip.end,
                        end,
                        hits: Vec::new(),
                        ..clip.clone()
                    };
                    if let Some(change) = moved(view, &copy, copy.start, copy.end) {
                        edit(emit, change);
                    }
                    ui.close();
                }
                // D-183: a pattern with one clip is already unique.
                let siblings = view
                    .project
                    .clips
                    .iter()
                    .filter(|c| c.pattern == pattern.id)
                    .count();
                if siblings > 1 && ui.button(i18n::t("clips-make-unique")).clicked() {
                    // Its own copy of the pattern, so editing it changes only this clip.
                    let name = i18n::tf(
                        "clips-copy-name",
                        &[("pattern", pattern.name.as_str().into())],
                    );
                    let unique = Pattern {
                        id: 0,
                        name,
                        ..pattern.clone()
                    };
                    // D-181: the clip keeps its hits as they are, lane exceptions included,
                    // until the new pattern's first edit lays it again.
                    let hits = clip.hits.clone();
                    edit(
                        emit,
                        Edit::Batch {
                            edits: vec![
                                Edit::RemoveClip {
                                    id,
                                    keep_hits: false,
                                },
                                Edit::PutPattern {
                                    pattern: unique,
                                    clips: vec![Clip {
                                        id: 0,
                                        pattern: 0,
                                        hits,
                                        ..clip.clone()
                                    }],
                                },
                            ],
                        },
                    );
                    ui.close();
                }
                ui.separator();
                if widgets::describe(
                    ui.button(i18n::t("clips-unlink")),
                    &i18n::t("clips-unlink-hint"),
                    "",
                )
                .clicked()
                {
                    edit(
                        emit,
                        Edit::RemoveClip {
                            id,
                            keep_hits: true,
                        },
                    );
                    ui.close();
                }
                if ui
                    .button(RichText::new(i18n::t("clips-delete")).color(t::ERROR))
                    .clicked()
                {
                    edit(
                        emit,
                        Edit::RemoveClip {
                            id,
                            keep_hits: false,
                        },
                    );
                    ui.close();
                }
            }
            Menu::Empty(at) => {
                // D-183: a pattern no clip uses can still be opened or deleted here.
                let unused: Vec<&Pattern> = view
                    .project
                    .patterns
                    .iter()
                    .filter(|p| view.project.clips.iter().all(|c| c.pattern != p.id))
                    .collect();
                if !unused.is_empty() {
                    ui.label(t::meta(i18n::t("clips-unused"), t::MUTED));
                    for pattern in unused {
                        ui.horizontal(|ui| {
                            let edit_label = i18n::tf(
                                "clips-edit-named",
                                &[("pattern", pattern.name.as_str().into())],
                            );
                            if ui.button(edit_label).clicked() {
                                self.open(pattern);
                                ui.close();
                            }
                            let delete = ui.add(egui::Button::new(
                                t::icon(egui_phosphor::regular::TRASH)
                                    .size(13.0)
                                    .color(t::ERROR),
                            ));
                            let label = i18n::tf(
                                "clips-delete-named",
                                &[("pattern", pattern.name.as_str().into())],
                            );
                            delete.widget_info(|| {
                                WidgetInfo::labeled(WidgetType::Button, true, &label)
                            });
                            if widgets::describe(delete, &label, "").clicked() {
                                edit(emit, Edit::RemovePattern { id: pattern.id });
                                ui.close();
                            }
                        });
                    }
                    ui.separator();
                }
                ui.label(t::meta(i18n::t("clips-place"), t::MUTED));
                for pattern in &view.project.patterns {
                    if ui.button(&pattern.name).clicked() {
                        let grid = &view.layer.grid;
                        let first = grid.nearest_tick(f64::from(at), TICKS_PER_BEAT);
                        let end = grid
                            .advance(first, TICKS_PER_BEAT, u64::from(pattern.length))
                            .floor() as Ms;
                        let clip = Clip {
                            id: 0,
                            pattern: pattern.id,
                            start: at,
                            end,
                            offset_ticks: 0,
                            hits: Vec::new(),
                        };
                        if let Some(change) = moved(view, &clip, at, end) {
                            edit(emit, change);
                        }
                        ui.close();
                    }
                }
            }
        }
    }

    /// The pattern editor (D-181): a step grid of the sample channels across the
    /// pattern's beats. Every change lays every clip of the pattern again.
    pub fn editor(&mut self, ctx: &egui::Context, view: &ProjectView, ready: bool, emit: Emit<'_>) {
        let Some((id, divisor)) = self.editing else {
            self.audition = None;
            return;
        };
        let Some(pattern) = view.project.pattern(id) else {
            self.editing = None;
            self.audition = None;
            return;
        };
        let mut open = true;
        let mut divisor = divisor;
        let mut next = pattern.clone();
        let mut remove = false;
        let mut audition = None;
        // A drag ends when every button is up.
        if !ctx.input(|i| i.pointer.any_down()) {
            self.stroke = Stroke::default();
        }
        let stroke = &mut self.stroke;
        egui::Window::new(i18n::t("pattern-title"))
            .id(Id::new("pattern-editor"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(EDITOR_WIDTH)
            .min_width(t::MODAL_WIDTH * 0.75)
            .show(ctx, |ui| {
                ui.add_enabled_ui(ready, |ui| {
                    if let Some(name) = super::inspector::text_field(
                        ui,
                        "pattern-name",
                        &i18n::t("pattern-name"),
                        &pattern.name,
                    ) {
                        let name = name.trim();
                        if !name.is_empty() {
                            next.name = name.to_owned();
                        }
                    }
                    let length_label = i18n::t("pattern-length");
                    widgets::field(ui, &length_label, |ui| {
                        // Applied once typing ends or a drag lets go: a shorter pattern
                        // drops the steps past its end, so typing `16` must not pass
                        // through `1` on the way, and one drag is one undo step.
                        let beats = (pattern.length / TICKS_PER_BEAT).max(1);
                        let committed = super::inspector::committed(
                            ui,
                            "pattern-length",
                            beats,
                            |ui, beats| {
                                let response = ui.add(
                                    DragValue::new(beats)
                                        .range(1..=MAX_BEATS)
                                        .update_while_editing(false)
                                        .custom_formatter(|n, _| {
                                            i18n::tf(
                                                "pattern-beats",
                                                &[("count", (n as u32).into())],
                                            )
                                        }),
                                );
                                response.widget_info(|| {
                                    WidgetInfo::labeled(WidgetType::DragValue, true, &length_label)
                                });
                                response
                            },
                        );
                        if let Some(beats) = committed {
                            next.length = beats * TICKS_PER_BEAT;
                        }
                    });
                    let snap_label = i18n::t("pattern-snap");
                    widgets::field(ui, &snap_label, |ui| {
                        let combo = ComboBox::from_id_salt("pattern-snap")
                            .selected_text(format!("1/{divisor}"))
                            .show_ui(ui, |ui| {
                                for d in DIVISORS {
                                    ui.selectable_value(&mut divisor, d, format!("1/{d}"));
                                }
                            });
                        combo.response.widget_info(|| {
                            WidgetInfo::labeled(WidgetType::ComboBox, true, &snap_label)
                        });
                    });
                    ui.add_space(t::GAP);
                    let channels: Vec<&Channel> = view
                        .project
                        .channels
                        .iter()
                        .filter(|c| !c.is_instrument())
                        .collect();
                    if channels.is_empty() {
                        widgets::help(ui, &i18n::t("pattern-no-channels"));
                    }
                    // Steps on a finer snap than the one shown are kept, but not drawn.
                    let size = TICKS_PER_BEAT / divisor.max(1);
                    let hidden = next.steps.iter().filter(|s| s.at % size != 0).count();
                    if hidden > 0 {
                        widgets::help(
                            ui,
                            &i18n::tf(
                                "pattern-hidden-steps",
                                &[
                                    ("count", hidden.into()),
                                    ("snap", format!("1/{divisor}").into()),
                                ],
                            ),
                        );
                    }
                    if !channels.is_empty() {
                        egui::ScrollArea::vertical()
                            .id_salt("pattern-rows")
                            .max_height(320.0)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                step_grid(ui, &mut next, &channels, divisor, stroke, &mut audition);
                            });
                    }
                    ui.add_space(t::GAP);
                    let uses = view
                        .project
                        .clips
                        .iter()
                        .filter(|c| c.pattern == id)
                        .count();
                    widgets::help(ui, &i18n::tf("pattern-used-by", &[("count", uses.into())]));
                    if ui
                        .button(RichText::new(i18n::t("pattern-delete")).color(t::ERROR))
                        .clicked()
                    {
                        remove = true;
                    }
                });
            });
        if remove {
            edit(emit, Edit::RemovePattern { id });
            self.editing = None;
            self.audition = None;
            return;
        }
        // The edit goes first and the preview waits for a frame where the app is free:
        // the app runs one job at a time and drops a job sent while another runs.
        if audition.is_some() {
            self.audition = audition;
        }
        let next = next.normalized();
        let changed = next != *pattern;
        if changed {
            edit(emit, relaid(view, next));
        } else if ready && let Some(channel) = self.audition.take() {
            emit(crate::app::Intent::Job(
                crate::worker::Job::AuditionChannel(channel),
            ));
        }
        self.editing = open.then_some((id, divisor));
        if !open {
            self.audition = None;
        }
    }
}

/// The pattern editor's grid (D-183): the channel names stay put on the left while the
/// beat ruler and the step rows scroll sideways together.
fn step_grid(
    ui: &mut Ui,
    pattern: &mut Pattern,
    channels: &[&Channel],
    divisor: u32,
    stroke: &mut Stroke,
    audition: &mut Option<ChannelId>,
) {
    // Cells painted earlier in this drag, again, in case their edit was dropped.
    if let Some(on) = stroke.paint {
        for &step in &stroke.cells {
            set_step(&mut pattern.steps, step, on);
        }
    }
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.allocate_exact_size(vec2(ROW_LABEL, RULER), Sense::hover());
            for channel in channels {
                let (label, _) = ui.allocate_exact_size(vec2(ROW_LABEL, CELL), Sense::hover());
                let p = ui.painter();
                p.rect_filled(
                    Rect::from_min_size(label.min + vec2(0.0, 3.0), vec2(4.0, CELL - 6.0)),
                    1,
                    t::channel_color(&channel.color),
                );
                widgets::fitted_text(
                    p,
                    pos2(label.left() + 9.0, label.center().y),
                    Align2::LEFT_CENTER,
                    &channel.name,
                    FontId::proportional(t::META_SIZE + 1.0),
                    t::TEXT,
                    ROW_LABEL - 12.0,
                );
            }
        });
        egui::ScrollArea::horizontal()
            .id_salt("pattern-steps")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ruler(ui, pattern.length, divisor);
                    for channel in channels {
                        step_row(ui, pattern, channel, divisor, stroke, audition);
                    }
                });
            });
    });
}

/// Beat numbers over the step cells, one at each beat's first cell (D-183).
fn ruler(ui: &mut Ui, length: u32, divisor: u32) {
    let size = TICKS_PER_BEAT / divisor.max(1);
    let cells = length / size;
    // The step rows' pitch: a cell and the gap after it.
    let step = CELL - 4.0 + 2.0;
    let width = (cells as f32 * step - 2.0).max(0.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, RULER), Sense::hover());
    let p = ui.painter();
    for beat in 0..length / TICKS_PER_BEAT {
        let x = rect.left() + (beat * divisor) as f32 * step;
        p.vline(x, rect.y_range(), t::stroke(t::EDGE_STRONG));
        p.text(
            pos2(x + 3.0, rect.center().y),
            Align2::LEFT_CENTER,
            (beat + 1).to_string(),
            FontId::proportional(t::META_SIZE),
            t::MUTED,
        );
    }
}

/// One channel's row of step cells: a cell per snap step across the pattern, shaded by
/// beat as the rack's pads are, lit in the channel's colour where it has a step. A click
/// toggles a cell and a right-click clears it; a drag paints every cell it passes over
/// as the first one became, or clears them with the right button (D-183).
fn step_row(
    ui: &mut Ui,
    pattern: &mut Pattern,
    channel: &Channel,
    divisor: u32,
    stroke: &mut Stroke,
    audition: &mut Option<ChannelId>,
) {
    let colour = t::channel_color(&channel.color);
    let size = TICKS_PER_BEAT / divisor.max(1);
    let cells = pattern.length / size;
    let (pointer, primary, secondary) = ui.input(|i| {
        (
            i.pointer.interact_pos(),
            i.pointer.primary_down(),
            i.pointer.secondary_down(),
        )
    });
    // The row takes exactly CELL points, as its name on the left does. A horizontal
    // layout would grow it to the control height and the rows would drift away from
    // their names. The cells sit on the same pitch as the ruler's.
    let pitch = CELL - 4.0 + 2.0;
    let width = (cells as f32 * pitch - 2.0).max(0.0);
    let (row, _) = ui.allocate_exact_size(vec2(width, CELL), Sense::hover());
    for cell in 0..cells {
        let at = cell * size;
        let step = hs_core::Step {
            channel: channel.id,
            at,
        };
        let lit = pattern.steps.contains(&step);
        let rect = Rect::from_min_size(
            row.min + vec2(cell as f32 * pitch, 0.0),
            vec2(CELL - 4.0, CELL),
        );
        // A drag over the cells paints them rather than moving the window.
        let response = ui.interact(
            rect,
            ui.id().with(("pattern-cell", channel.id, at)),
            Sense::click_and_drag(),
        );
        let beat = at / TICKS_PER_BEAT;
        let label = i18n::tf(
            "pattern-cell",
            &[
                ("channel", channel.name.as_str().into()),
                ("beat", (beat + 1).into()),
                ("step", (cell % divisor + 1).into()),
            ],
        );
        response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, lit, &label));
        if response.is_pointer_button_down_on() && stroke.origin.is_none() {
            stroke.origin = Some((channel.id, at, lit));
        }
        let over = pointer.is_some_and(|p| rect.contains(p));
        if (primary || secondary) && over {
            if let Some((origin_channel, origin_at, origin_lit)) = stroke.origin
                && (origin_channel, origin_at) != (channel.id, at)
                && stroke.paint.is_none()
            {
                // The drag has left its first cell: it paints from now on, and the
                // first cell takes the same change.
                let on = primary && !origin_lit;
                stroke.paint = Some(on);
                let first = hs_core::Step {
                    channel: origin_channel,
                    at: origin_at,
                };
                set_step(&mut pattern.steps, first, on);
                stroke.cells.push(first);
            }
            if let Some(on) = stroke.paint {
                if !stroke.cells.contains(&step) {
                    stroke.cells.push(step);
                }
                if set_step(&mut pattern.steps, step, on) {
                    *audition = Some(channel.id);
                }
            }
        }
        if stroke.paint.is_none() {
            if response.clicked() {
                if set_step(&mut pattern.steps, step, !lit) {
                    *audition = Some(channel.id);
                }
            } else if response.secondary_clicked() {
                set_step(&mut pattern.steps, step, false);
            }
        }
        let lit = pattern.steps.contains(&step);
        let pad = if beat % 2 == 1 { t::PAD_ALT } else { t::PAD };
        let fill = if lit {
            colour
        } else if response.hovered() {
            t::HOVER
        } else {
            pad
        };
        ui.painter().rect_filled(rect, 2, fill);
    }
}

/// Turns a step on or off; true when it was off and is now on, so it can be heard.
fn set_step(steps: &mut Vec<hs_core::Step>, step: hs_core::Step, on: bool) -> bool {
    let had = steps.contains(&step);
    if on && !had {
        steps.push(step);
        true
    } else {
        if !on {
            steps.retain(|s| *s != step);
        }
        false
    }
}
