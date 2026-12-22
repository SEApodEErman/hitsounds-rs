//! Linked pattern clips on the Base layer (D-181, D-206): the Clips strip over the
//! lanes, where clips are stamped, painted, selected, moved, cloned, trimmed, stretched
//! and opened; the pattern editor, where a step changes every clip of the pattern at
//! once; and Edit in place, where a clip's first repeat is edited on the Base lanes.

use super::canvas::{Canvas, Tool, Viewport, edit};
use super::grid::{BeatGrid, DIVISORS};
use crate::{
    app::Intent,
    i18n, keys, theme as t,
    views::Emit,
    widgets::{self, Hint},
    worker::{Job, ProjectView},
};
use eframe::egui::{
    self, Align2, Button, ComboBox, CursorIcon, DragValue, FontId, Id, Pos2, Rect, RichText, Sense,
    StrokeKind, Ui, WidgetInfo, WidgetType, pos2, vec2,
};
use hs_core::{
    Channel, ChannelId, Clip, ClipId, Edit, Ms, Pattern, PatternId,
    pattern::{TICKS_PER_BEAT, clip_end},
};
use std::collections::{BTreeMap, BTreeSet};

/// How close to a clip's ends a press stretches or trims the clip, in points.
const STRETCH_EDGE: f32 = 6.0;
/// The most of a narrow clip's width each end handle takes, so it can still be moved
/// (D-183).
const STRETCH_SHARE: f32 = 0.3;
/// The height of one row of the Clips strip once clips stack (D-206).
const ROW_PITCH: f32 = 22.0;
/// The most rows the strip grows to; more rows share its height (D-206).
const MAX_ROWS: usize = 4;
/// The active-pattern pill on the rack's Clips row (D-206), in points.
pub(crate) const PILL_WIDTH: f32 = 96.0;
const PILL_HEIGHT: f32 = 20.0;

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

/// The row of the Clips strip each clip shows in, and how many rows there are (D-206):
/// by start, each clip takes the lowest row that is free by then. View state only; the
/// project file never holds it.
pub(crate) fn pack_rows(clips: &[Clip]) -> (BTreeMap<ClipId, usize>, usize) {
    let mut order: Vec<&Clip> = clips.iter().collect();
    order.sort_by_key(|c| (c.start, c.id));
    let mut ends: Vec<Ms> = Vec::new();
    let mut rows = BTreeMap::new();
    for clip in order {
        let end = clip.end.max(clip.start);
        let row = match ends.iter().position(|&e| e <= clip.start) {
            Some(row) => {
                ends[row] = end;
                row
            }
            None => {
                ends.push(end);
                ends.len() - 1
            }
        };
        rows.insert(clip.id, row);
    }
    (rows, ends.len())
}

/// The Clips strip's height (D-206): one row as before, growing a row at a time while
/// clips stack, up to [`MAX_ROWS`]; more rows share that height.
pub(crate) fn strip_height(view: &ProjectView) -> f32 {
    let rows = pack_rows(&view.project.clips).1;
    if rows <= 1 {
        t::CLIPS_HEIGHT
    } else {
        6.0 + ROW_PITCH * rows.min(MAX_ROWS) as f32
    }
}

/// The top and bottom of row `row` of `rows` on the strip.
fn row_span(strip: Rect, row: usize, rows: usize) -> (f32, f32) {
    if rows <= 1 {
        (strip.top() + 3.0, strip.bottom() - 3.0)
    } else {
        let pitch = (strip.height() - 6.0) / rows as f32;
        let top = strip.top() + 2.0 + pitch * row as f32;
        (top + 1.0, top + pitch - 1.0)
    }
}

/// The widest a pattern may be, in beats.
pub(crate) const MAX_BEATS: u32 = 64;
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

/// Lays `clips` (new ones with id 0) as one undo step (D-206): one `PutPattern` per
/// pattern, in order of first use. Also gives the ids the clips will have, new ones as
/// `hs-core` hands them out.
fn put_clips(view: &ProjectView, clips: Vec<Clip>) -> Option<(Edit, Vec<ClipId>)> {
    let mut groups: Vec<(Pattern, Vec<Clip>)> = Vec::new();
    for clip in clips {
        let pattern = view.project.pattern(clip.pattern)?;
        let clip = Clip {
            hits: clip.lay(pattern, &view.project, &view.layer.grid),
            ..clip
        };
        match groups.iter_mut().find(|(p, _)| p.id == pattern.id) {
            Some((_, list)) => list.push(clip),
            None => groups.push((pattern.clone(), vec![clip])),
        }
    }
    let mut next = view.project.next_clip_id.max(1);
    let mut ids = Vec::new();
    for clip in groups.iter().flat_map(|(_, list)| list) {
        if clip.id == 0 {
            ids.push(next);
            next += 1;
        } else {
            ids.push(clip.id);
        }
    }
    let mut edits: Vec<Edit> = groups
        .into_iter()
        .map(|(pattern, clips)| Edit::PutPattern { pattern, clips })
        .collect();
    let edit = match edits.len() {
        0 => return None,
        1 => edits.remove(0),
        _ => Edit::Batch { edits },
    };
    Some((edit, ids))
}

/// `time`, on a tick, moved `ticks` 1/48-beat steps along the grid, back for negative.
fn shift(grid: &BeatGrid, time: f64, ticks: i64) -> f64 {
    if ticks >= 0 {
        grid.advance(time, TICKS_PER_BEAT, ticks.unsigned_abs())
    } else {
        grid.step(
            time,
            TICKS_PER_BEAT,
            i32::try_from(ticks).unwrap_or(i32::MIN),
        )
    }
}

/// Where `clip` lies moved by `ticks`, as long in ticks as it was; `None` when that
/// would start before the song.
fn shifted(grid: &BeatGrid, clip: &Clip, ticks: i64) -> Option<(Ms, Ms)> {
    let first = grid.nearest_tick(f64::from(clip.start), TICKS_PER_BEAT);
    let length = grid
        .ticks_between(first, f64::from(clip.end), TICKS_PER_BEAT)
        .max(1)
        .unsigned_abs();
    let begin = shift(grid, first, ticks);
    if ticks < 0 && grid.ticks_between(begin, first, TICKS_PER_BEAT) != -ticks {
        return None;
    }
    let end = grid.advance(begin, TICKS_PER_BEAT, length);
    Some((begin.max(0.0).floor() as Ms, end.floor() as Ms))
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

/// A new, empty pattern of four beats with a clip from the beat at or before `at`, or
/// the song's first beat when `at` comes before it, and the id it will have (D-183). On
/// Base only; the editor opens on it once it exists.
pub(crate) fn new_pattern(view: &ProjectView, at: f64) -> Option<(Edit, PatternId)> {
    if view.layer.file.is_some() {
        return None;
    }
    let grid = &view.layer.grid;
    let mut origin = beat_before(grid, at.max(0.0));
    // `BeatGrid::step` stops at 0 ms, which is no beat when the song starts later.
    if origin < 0.0 || (grid.nearest_tick(origin, 1) - origin).abs() > 1.0 {
        origin = grid.step(origin.max(0.0), 1, 1);
    }
    let length = NEW_PATTERN_BEATS * TICKS_PER_BEAT;
    let start = origin.floor() as Ms;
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

/// A copy of `pattern` with no clips, and the id it will have (D-206).
pub(crate) fn duplicate_pattern(view: &ProjectView, pattern: &Pattern) -> (Edit, PatternId) {
    let id = view.project.next_pattern_id.max(1);
    let copy = Pattern {
        id: 0,
        name: i18n::tf(
            "clips-copy-name",
            &[("pattern", pattern.name.as_str().into())],
        ),
        ..pattern.clone()
    };
    (
        Edit::PutPattern {
            pattern: copy,
            clips: Vec::new(),
        },
        id,
    )
}

/// The span a clip edited in place shows on the lanes (D-206): its first repeat, from
/// its start to where the pattern starts over. It can run past the clip's end, whose
/// steps are then never laid and show as ghosts.
pub(crate) fn in_place_span(view: &ProjectView, clip: &Clip) -> Option<(f64, f64)> {
    let pattern = view.project.pattern(clip.pattern)?;
    let grid = &view.layer.grid;
    let length = pattern.length.max(1);
    let offset = clip.offset_ticks % length;
    let first = grid.nearest_tick(f64::from(clip.start), TICKS_PER_BEAT);
    let end = grid.advance(first, TICKS_PER_BEAT, u64::from(length - offset));
    Some((first, end))
}

/// The steps of a clip's first repeat that land at or past its end: drawn faint on the
/// lanes while it is edited in place, since the clip never lays them (D-206).
pub(crate) fn ghost_steps(view: &ProjectView, clip: &Clip) -> Vec<(ChannelId, f64)> {
    let Some(pattern) = view.project.pattern(clip.pattern) else {
        return Vec::new();
    };
    let grid = &view.layer.grid;
    let offset = clip.offset_ticks % pattern.length.max(1);
    let first = grid.nearest_tick(f64::from(clip.start), TICKS_PER_BEAT);
    let stop = clip_end(grid, clip.end);
    pattern
        .steps
        .iter()
        .filter(|s| s.at >= offset)
        .map(|s| {
            (
                s.channel,
                grid.advance(first, TICKS_PER_BEAT, u64::from(s.at - offset)),
            )
        })
        .filter(|&(_, time)| time >= stop)
        .collect()
}

/// The name of the pattern whose clip laid `hit`, for the lane's hover line (D-206).
pub(crate) fn owner(view: &ProjectView, hit: (ChannelId, Ms)) -> Option<&str> {
    if view.layer.file.is_some() {
        return None;
    }
    let clip = view
        .project
        .clips
        .iter()
        .find(|c| c.hits.binary_search(&hit).is_ok())?;
    view.project.pattern(clip.pattern).map(|p| p.name.as_str())
}

/// What an edit does to a pattern whose clip is edited in place.
#[derive(Debug, PartialEq)]
pub(crate) enum InPlace {
    /// It changes no hits: let it through as it is.
    Pass,
    /// Its hits inside the span become the pattern's steps: this edit instead.
    Steps(Box<Edit>),
    /// It changes hits only outside the span, which is locked.
    Locked,
}

/// Whether `edit` touches patterns or clips itself (the strip, the pattern editor).
fn edits_patterns(edit: &Edit) -> bool {
    match edit {
        Edit::PutPattern { .. } | Edit::RemoveClip { .. } | Edit::RemovePattern { .. } => true,
        Edit::Batch { edits } => edits.iter().any(edits_patterns),
        _ => false,
    }
}

/// D-206: while clip `id` is edited in place, a lane edit's hits inside the clip's first
/// repeat become steps of its pattern, rounded to 1/48 beat, and every clip of the
/// pattern is laid again; hits outside the span stay as they are.
pub(crate) fn in_place_edit(view: &ProjectView, id: ClipId, change: &Edit) -> InPlace {
    if view.layer.file.is_some() || edits_patterns(change) {
        return InPlace::Pass;
    }
    let before = &view.project;
    let Some((clip, pattern)) = before
        .clip(id)
        .and_then(|c| Some((c, before.pattern(c.pattern)?)))
    else {
        return InPlace::Pass;
    };
    let mut after = before.clone();
    if after.apply(change).is_err() {
        // The session reports the error as it would have.
        return InPlace::Pass;
    }
    let Some((from, until)) = in_place_span(view, clip) else {
        return InPlace::Pass;
    };
    let grid = &view.layer.grid;
    let offset = i64::from(clip.offset_ticks % pattern.length.max(1));
    // A step's time is truncated to whole ms (D-171): the span's first ms counts, and
    // the next repeat's first hit lands on the span end's ms.
    let (low, high) = (from.floor(), (until + 1e-6).floor());
    let inside = |time: Ms| (low..high).contains(&f64::from(time));
    // D-206: reject a move across the boundary as a whole. Dropping just its
    // destination would silently delete a step from every linked clip.
    if let Edit::MoveEvents { events, delta, .. } = change
        && events
            .iter()
            .any(|&(_, time)| !inside(time) || !inside(time.saturating_add(*delta)))
    {
        return InPlace::Locked;
    }
    let mut changed = false;
    let mut steps = pattern.steps.clone();
    let mut touched = false;
    for old in &before.channels {
        let Some(new) = after.channel(old.id) else {
            continue;
        };
        if old.events == new.events && old.notes == new.notes {
            continue;
        }
        changed = true;
        if old.is_instrument() {
            continue;
        }
        let was: BTreeSet<Ms> = old.events.iter().copied().collect();
        let now: BTreeSet<Ms> = new.events.iter().copied().collect();
        let at = |time: Ms| {
            let tick = offset + grid.ticks_between(from, f64::from(time), TICKS_PER_BEAT);
            u32::try_from(tick)
                .ok()
                .filter(|&tick| tick < pattern.length)
        };
        for &time in was.difference(&now).filter(|&&t| inside(t)) {
            if let Some(at) = at(time) {
                touched = true;
                steps.retain(|s| {
                    *s != hs_core::Step {
                        channel: old.id,
                        at,
                    }
                });
            }
        }
        for &time in now.difference(&was).filter(|&&t| inside(t)) {
            if let Some(at) = at(time) {
                touched = true;
                steps.push(hs_core::Step {
                    channel: old.id,
                    at,
                });
            }
        }
    }
    if !changed {
        return InPlace::Pass;
    }
    let next = Pattern {
        steps,
        ..pattern.clone()
    }
    .normalized();
    if !touched || next == *pattern {
        return InPlace::Locked;
    }
    InPlace::Steps(Box::new(relaid(view, next)))
}

/// Sends `intent` on, turned into pattern steps while a clip is edited in place
/// (D-206). Edits outside the spotlighted span are dropped with a notice.
pub(crate) fn guard(view: &ProjectView, in_place: Option<ClipId>, intent: Intent, emit: Emit<'_>) {
    if let Intent::Job(Job::Edit(change)) = intent {
        guard_edit(view, in_place, change, emit);
    } else {
        emit(intent);
    }
}

/// D-206: only move the lane selection to destinations the lock accepted.
pub(super) fn guard_edit(
    view: &ProjectView,
    in_place: Option<ClipId>,
    change: Edit,
    emit: Emit<'_>,
) -> bool {
    match in_place.map_or(InPlace::Pass, |id| in_place_edit(view, id, &change)) {
        InPlace::Pass => edit(emit, change),
        InPlace::Steps(steps) => edit(emit, *steps),
        InPlace::Locked => {
            emit(Intent::Notice(i18n::t("notice-in-place-locked")));
            return false;
        }
    }
    true
}

/// Which part of a clip a press took.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grip {
    Body,
    /// The left edge: trims the clip's start, keeping the pattern's phase (D-206).
    Start,
    /// The right edge: stretches its end.
    End,
}

/// A drag on a clip: moving or cloning the selection, or trimming or stretching one
/// clip's edge.
#[derive(Clone)]
struct Drag {
    id: ClipId,
    grip: Grip,
    /// Shift held: copies go where the drag ends and the clips stay (D-206).
    clone: bool,
    from_ms: f64,
    to_ms: f64,
    /// The clips it moves: the selection, or the pressed clip alone.
    ids: BTreeSet<ClipId>,
}

/// A drag on empty strip (D-206).
#[derive(Clone, Copy)]
enum Sweep {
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

/// What a right-click on the strip found: a clip, or a time on empty strip.
#[derive(Clone, Copy)]
enum Menu {
    Clip(ClipId),
    Empty(Ms),
}

/// One copied clip (D-206): its pattern and where it lies, in ticks after the earliest
/// copied clip's start.
#[derive(Clone, Debug, PartialEq)]
struct Copied {
    pattern: PatternId,
    after: u64,
    length: u64,
    offset_ticks: u32,
}

/// The Clips strip and the pattern editor's state, part of the timeline (D-181).
#[derive(Default)]
pub(crate) struct Clips {
    /// The clip clicked last, which the hover line and the menus speak of.
    pub selected: Option<ClipId>,
    /// Every selected clip (D-206), `selected` among them.
    pub selection: BTreeSet<ClipId>,
    /// The pattern a stamp or a paint lays (D-206): the brush.
    pub active: Option<PatternId>,
    /// The clip whose first repeat is edited on the lanes (D-206).
    pub in_place: Option<ClipId>,
    /// The pattern looping in preview and the beat it is on (D-206), from the session.
    pub looping: Option<(PatternId, f64)>,
    /// The strip owns the keyboard's selection: clicked last, and not the lanes since
    /// (D-206). Copy, cut and paste go to clips then.
    pub focused: bool,
    /// The strip as last drawn.
    pub strip: Option<Rect>,
    /// The playhead, for loops and pastes started from the strip's windows.
    playhead: f64,
    /// A time for the timeline to bring into view, such as a clip opened in place.
    pub reveal: Option<Ms>,
    clipboard: Vec<Copied>,
    /// D-204: hold Follow from the press, before egui reports a drag.
    pub(super) held: bool,
    drag: Option<Drag>,
    sweep: Option<Sweep>,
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

/// A drag across step cells: the cell it began on and what it would make of the others,
/// and once it reaches another cell, whether it turns cells on or off. A press that
/// never leaves its cell is a click.
#[derive(Clone, Default)]
struct Stroke {
    origin: Option<(ChannelId, u32, bool)>,
    paint: Option<bool>,
    /// Every cell the drag has painted. They are only drawn until the button is let go;
    /// then one edit lays them all, so the drag is one undo step (D-183).
    cells: Vec<hs_core::Step>,
    /// Where the pointer was a frame ago: a fast drag paints the cells between.
    last: Option<Pos2>,
    /// The button was let go: nothing more is painted.
    released: bool,
    /// The edit was sent; the cells stay drawn until the project has it.
    sent: bool,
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
        self.active = Some(pattern.id);
    }

    /// Selects one clip alone.
    pub fn select_only(&mut self, id: ClipId) {
        self.selected = Some(id);
        self.selection = [id].into();
        self.focused = true;
    }

    /// Adds a clip to the selection or takes it out (D-206), as Ctrl+click does on
    /// the lanes.
    pub fn toggle(&mut self, id: ClipId) {
        self.focused = true;
        if self.selection.remove(&id) {
            if self.selected == Some(id) {
                self.selected = self.selection.iter().next_back().copied();
            }
        } else {
            self.selection.insert(id);
            self.selected = Some(id);
        }
    }

    /// Lets go of every clip.
    pub fn deselect(&mut self) {
        self.selected = None;
        self.selection.clear();
    }

    /// A press on the lanes: the lanes own the selection from now on (D-183, D-206).
    pub fn release(&mut self) {
        self.deselect();
        self.focused = false;
    }

    /// Whether anything is selected on the strip.
    pub fn has_selection(&self) -> bool {
        !self.selection.is_empty()
    }

    /// Whether Ctrl+C and Ctrl+X go to the clips (D-206).
    pub fn owns_copy(&self, view: &ProjectView) -> bool {
        self.focused && view.layer.file.is_none() && self.has_selection()
    }

    /// Whether Ctrl+V goes to the clips (D-206): the strip was used last and has clips
    /// copied. On a difficulty the paste is refused there rather than pasting hits.
    pub fn owns_paste(&self) -> bool {
        self.focused && !self.clipboard.is_empty()
    }

    /// How many clips a paste would lay.
    pub fn clipboard_len(&self) -> usize {
        self.clipboard.len()
    }

    /// Opens clip `id` in place on the lanes (D-206): Base only.
    pub fn edit_in_place(&mut self, view: &ProjectView, id: ClipId) {
        if view.layer.file.is_some() {
            return;
        }
        if let Some(clip) = view.project.clip(id) {
            self.in_place = Some(id);
            self.active = Some(clip.pattern);
            self.reveal = Some(clip.start);
        }
    }

    /// The clip of `pattern` to edit in place: the selected one when it is of this
    /// pattern, else its first.
    pub fn in_place_clip(&self, view: &ProjectView, pattern: PatternId) -> Option<ClipId> {
        let of = |id: ClipId| view.project.clip(id).is_some_and(|c| c.pattern == pattern);
        self.selected.filter(|&id| of(id)).or_else(|| {
            view.project
                .clips
                .iter()
                .filter(|c| c.pattern == pattern)
                .min_by_key(|c| (c.start, c.id))
                .map(|c| c.id)
        })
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
        self.selection.retain(|&id| view.project.clip(id).is_some());
        if self
            .selected
            .is_some_and(|id| view.project.clip(id).is_none())
        {
            self.selected = self.selection.iter().next_back().copied();
        }
        if let Some(id) = self.selected {
            self.selection.insert(id);
        }
        if self
            .active
            .is_none_or(|id| view.project.pattern(id).is_none())
        {
            self.active = view.project.patterns.first().map(|p| p.id);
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
        if !base
            || self
                .drag
                .as_ref()
                .is_some_and(|d| d.ids.iter().any(|&id| view.project.clip(id).is_none()))
        {
            self.drag = None;
        }
        if !base {
            self.sweep = None;
            self.deselect();
        }
        // D-206: Edit in place ends on a difficulty layer, or once its clip is gone.
        if !base
            || self
                .in_place
                .is_some_and(|id| view.project.clip(id).is_none())
        {
            self.in_place = None;
        }
    }

    /// How far a body drag moves its clips, in ticks: the pressed clip's start moves
    /// by whole snaps of the current divisor.
    fn drag_ticks(drag: &Drag, view: &ProjectView, divisor: u32) -> i64 {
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
    fn placed(drag: Option<&Drag>, view: &ProjectView, divisor: u32, clip: &Clip) -> (Ms, Ms, u32) {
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
    fn at(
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
    fn stamp(&mut self, view: &ProjectView, at: Ms, count: u32, emit: Emit<'_>) {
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
    fn paint_count(&self, view: &ProjectView, at: Ms, to: f64) -> u32 {
        let Some(pattern) = self.active.and_then(|id| view.project.pattern(id)) else {
            return 0;
        };
        let grid = &view.layer.grid;
        let first = grid.nearest_tick(f64::from(at), TICKS_PER_BEAT);
        let ticks = grid.ticks_between(first, to, TICKS_PER_BEAT).max(0);
        let length = i64::from(pattern.length.max(1));
        (((ticks + length - 1) / length).clamp(1, 512)) as u32
    }

    fn lay_and_select(&mut self, view: &ProjectView, clips: Vec<Clip>, emit: Emit<'_>) {
        if let Some((change, ids)) = put_clips(view, clips) {
            edit(emit, change);
            self.selection = ids.iter().copied().collect();
            self.selected = ids.last().copied();
            self.focused = true;
        }
    }

    /// The selected clips, by start.
    fn chosen<'a>(&self, view: &'a ProjectView) -> Vec<&'a Clip> {
        let mut clips: Vec<&Clip> = self
            .selection
            .iter()
            .filter_map(|&id| view.project.clip(id))
            .collect();
        clips.sort_by_key(|c| (c.start, c.id));
        clips
    }

    /// Copies of the selected clips right after the selection's end (D-206, Ctrl+B), as
    /// one undo step. The copies become the selection, so Ctrl+B again goes on.
    pub fn duplicate(&mut self, view: &ProjectView, emit: Emit<'_>) {
        if view.layer.file.is_some() {
            return;
        }
        let chosen = self.chosen(view);
        let grid = &view.layer.grid;
        let (Some(first), Some(last)) = (
            chosen.iter().map(|c| c.start).min(),
            chosen.iter().map(|c| c.end).max(),
        ) else {
            return;
        };
        let begin = grid.nearest_tick(f64::from(first), TICKS_PER_BEAT);
        let end = grid.nearest_tick(f64::from(last), TICKS_PER_BEAT);
        let ticks = grid.ticks_between(begin, end, TICKS_PER_BEAT).max(1);
        let copies: Option<Vec<Clip>> = chosen
            .iter()
            .map(|c| {
                let (start, end) = shifted(grid, c, ticks)?;
                Some(Clip {
                    id: 0,
                    start,
                    end,
                    hits: Vec::new(),
                    ..(*c).clone()
                })
            })
            .collect();
        if let Some(copies) = copies {
            self.lay_and_select(view, copies, emit);
        }
    }

    /// Deletes every selected clip with its hits, as one undo step.
    pub fn delete_selected(&mut self, emit: Emit<'_>) {
        self.remove_selected(false, emit);
    }

    fn remove_selected(&mut self, keep_hits: bool, emit: Emit<'_>) {
        let mut edits: Vec<Edit> = self
            .selection
            .iter()
            .map(|&id| Edit::RemoveClip { id, keep_hits })
            .collect();
        match edits.len() {
            0 => {}
            1 => edit(emit, edits.remove(0)),
            _ => edit(emit, Edit::Batch { edits }),
        }
        self.deselect();
    }

    /// Copies the selected clips (D-206); the text for the system clipboard, without
    /// which no paste event comes.
    pub fn copy(&mut self, view: &ProjectView) -> Option<String> {
        let chosen = self.chosen(view);
        let grid = &view.layer.grid;
        let origin = grid.nearest_tick(f64::from(chosen.first()?.start), TICKS_PER_BEAT);
        self.clipboard = chosen
            .iter()
            .map(|c| {
                let first = grid.nearest_tick(f64::from(c.start), TICKS_PER_BEAT);
                Copied {
                    pattern: c.pattern,
                    after: grid
                        .ticks_between(origin, first, TICKS_PER_BEAT)
                        .max(0)
                        .unsigned_abs(),
                    length: grid
                        .ticks_between(first, f64::from(c.end), TICKS_PER_BEAT)
                        .max(1)
                        .unsigned_abs(),
                    offset_ticks: c.offset_ticks,
                }
            })
            .collect();
        Some(i18n::tf(
            "clips-copied",
            &[("count", self.clipboard.len().into())],
        ))
    }

    /// Lays the copied clips with the earliest at `at` (D-206), as one undo step. Clips
    /// live on Base, so a difficulty refuses them with a notice.
    pub fn paste(&mut self, view: &ProjectView, at: Ms, emit: Emit<'_>) {
        if view.layer.file.is_some() {
            emit(Intent::Notice(i18n::t("notice-clips-paste-base")));
            return;
        }
        let grid = &view.layer.grid;
        let origin = grid.nearest_tick(f64::from(at), TICKS_PER_BEAT);
        let clips: Vec<Clip> = self
            .clipboard
            .iter()
            // A pattern deleted since the copy is skipped; ids are never reused.
            .filter(|c| view.project.pattern(c.pattern).is_some())
            .map(|c| {
                let begin = grid.advance(origin, TICKS_PER_BEAT, c.after);
                let end = grid.advance(begin, TICKS_PER_BEAT, c.length);
                Clip {
                    id: 0,
                    pattern: c.pattern,
                    start: begin.max(0.0).floor() as Ms,
                    end: end.floor() as Ms,
                    offset_ticks: c.offset_ticks,
                    hits: Vec::new(),
                }
            })
            .collect();
        self.lay_and_select(view, clips, emit);
    }

    /// D-204, D-206: capture the grip and its song time before scrolling the shared
    /// viewport. Both the lanes and the strip then paint using the same new view.
    pub(super) fn begin(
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
            ui.memory_mut(|m| m.request_focus(super::canvas::surface_id()));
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

    pub(super) fn dragging(&self) -> bool {
        self.drag.is_some() || self.sweep.is_some()
    }

    pub(super) fn scrolls_at_edge(&self) -> bool {
        self.dragging() && !matches!(self.sweep, Some(Sweep::Paint { single: true, .. }))
    }

    /// Draws the strip and handles its clicks, drags and menus.
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        canvas: &Canvas<'_>,
        response: Option<egui::Response>,
        viewport: Viewport,
        (divisor, tool): (u32, Tool),
        emit: Emit<'_>,
    ) -> bool {
        let g = canvas.geometry;
        let view = canvas.view;
        let strip = g.clips;
        self.playhead = canvas.clock.position_ms;
        let Some(response) = response else {
            return false;
        };
        let pointer = response.interact_pointer_pos().or(response.hover_pos());
        let under = pointer.and_then(|p| self.at(view, viewport, g.plot, strip, p));
        let modifiers = ui.input(|i| i.modifiers);
        let grid = &view.layer.grid;
        if let Some(point) = pointer {
            if let Some(drag) = self.drag.as_mut() {
                drag.to_ms = viewport.time(g.plot, point.x);
            }
            match self.sweep.as_mut() {
                Some(Sweep::Box { to, .. }) => *to = point,
                Some(Sweep::Paint { to, .. }) => *to = viewport.time(g.plot, point.x),
                None => {}
            }
        }
        if response.drag_stopped() {
            self.finish_drag(view, divisor, emit);
            self.finish_sweep(view, viewport, g.plot, strip, emit);
        }
        if response.clicked() {
            self.focused = true;
            match under {
                Some((id, _)) if tool == Tool::Delete => {
                    edit(
                        emit,
                        Edit::RemoveClip {
                            id,
                            keep_hits: false,
                        },
                    );
                    self.deselect();
                }
                Some((id, _)) if modifiers.command => self.toggle(id),
                Some((id, _)) => self.select_only(id),
                // D-206: Draw and Paint stamp the active pattern on empty strip.
                None if matches!(tool, Tool::Draw | Tool::Paint) && !modifiers.command => {
                    if let Some(point) = pointer {
                        let at = grid.snap(viewport.time(g.plot, point.x), divisor);
                        self.stamp(view, at, 1, emit);
                    }
                }
                None => self.deselect(),
            }
            // Delete and Escape reach the timeline's keys from here (D-183).
            ui.memory_mut(|m| m.request_focus(super::canvas::surface_id()));
        }
        // Ctrl+clicks in a row pick clips rather than open them.
        if response.double_clicked()
            && tool != Tool::Delete
            && !modifiers.command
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
            self.focused = true;
            self.menu = Some(match under {
                Some((id, _)) => {
                    if !self.selection.contains(&id) {
                        self.select_only(id);
                    }
                    self.selected = Some(id);
                    Menu::Clip(id)
                }
                None => Menu::Empty(grid.snap(viewport.time(g.plot, point.x), divisor)),
            });
        }
        if let Some(menu) = self.menu {
            response.context_menu(|ui| self.menu(ui, view, menu, emit));
        }
        self.paint(ui, canvas, viewport, divisor, under);
        if let Some((id, grip)) = under {
            ui.ctx().set_cursor_icon(if tool == Tool::Delete {
                CursorIcon::NotAllowed
            } else if grip != Grip::Body {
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
                        .key(keys::t("key-ctrl-click"), i18n::t("clips-do-toggle"))
                        .key(keys::t("key-shift-drag"), i18n::t("clips-do-clone"))
                        .key(i18n::t("key-double-click"), i18n::t("clips-do-edit"))
                        .key(i18n::t("key-right-click"), i18n::t("rail-do-menu")),
                );
            }
        } else if response.hovered() {
            let hint = Hint::new(i18n::t("clips-strip-hint"));
            let hint = match tool {
                Tool::Draw => hint.key(i18n::t("key-click"), i18n::t("clips-do-stamp")),
                Tool::Paint => hint.key(i18n::t("key-drag"), i18n::t("clips-do-paint")),
                _ => hint.key(i18n::t("key-drag"), i18n::t("clips-do-box")),
            };
            widgets::hint(
                ui.ctx(),
                hint.key(i18n::t("key-right-click"), i18n::t("clips-do-place")),
            );
        }
        response.clicked() || response.drag_started() || response.secondary_clicked()
    }

    /// Lays the clips a drag moved, cloned, trimmed or stretched, as one undo step.
    fn finish_drag(&mut self, view: &ProjectView, divisor: u32, emit: Emit<'_>) {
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
    fn finish_sweep(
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

    /// Paints the strip: each clip on its row with its repeats and a preview of its
    /// hits, the overlap marks, and what a drag would do.
    fn paint(
        &self,
        ui: &Ui,
        canvas: &Canvas<'_>,
        viewport: Viewport,
        divisor: u32,
        under: Option<(ClipId, Grip)>,
    ) {
        let g = canvas.geometry;
        let view = canvas.view;
        let strip = g.clips;
        let painter = ui.painter().with_clip_rect(strip.intersect(g.plot));
        painter.rect_filled(strip, 0, t::CHROME);
        painter.hline(
            strip.x_range(),
            strip.bottom() - t::HAIRLINE,
            t::stroke(t::EDGE),
        );
        let grid = &view.layer.grid;
        let (rows, count) = pack_rows(&view.project.clips);
        // The pattern of the selected clip: its other clips are marked too (D-183).
        let family = self
            .selected
            .and_then(|id| view.project.clip(id))
            .map(|c| c.pattern);
        let drag = self.drag.as_ref();
        for clip in &view.project.clips {
            let Some(&row) = rows.get(&clip.id) else {
                continue;
            };
            let (start, end, offset) = Self::placed(drag, view, divisor, clip);
            let span = row_span(strip, row, count);
            let look = ClipLook {
                selected: self.selection.contains(&clip.id),
                sibling: !self.selection.contains(&clip.id) && family == Some(clip.pattern),
                hovered: under.is_some_and(|(id, _)| id == clip.id),
                ghost: false,
            };
            draw_clip(
                &painter,
                canvas,
                viewport,
                clip,
                (start, end, offset),
                span,
                look,
            );
        }
        // Shift+drag: where the copies go.
        if let Some(drag) = drag.filter(|d| d.clone) {
            let ticks = Self::drag_ticks(drag, view, divisor);
            for &id in &drag.ids {
                let (Some(clip), Some(&row)) = (view.project.clip(id), rows.get(&id)) else {
                    continue;
                };
                if let Some((start, end)) = shifted(grid, clip, ticks).filter(|_| ticks != 0) {
                    let look = ClipLook {
                        ghost: true,
                        ..ClipLook::default()
                    };
                    let span = row_span(strip, row, count);
                    draw_clip(
                        &painter,
                        canvas,
                        viewport,
                        clip,
                        (start, end, clip.offset_ticks),
                        span,
                        look,
                    );
                }
            }
        }
        // A paint or stamp under way: the copies it lays.
        if let Some(Sweep::Paint { at, to, single }) = self.sweep
            && let Some(pattern) = self.active.and_then(|id| view.project.pattern(id))
        {
            let copies = if single {
                1
            } else {
                self.paint_count(view, at, to)
            };
            let mut begin = grid.nearest_tick(f64::from(at), TICKS_PER_BEAT);
            for _ in 0..copies {
                let next = grid.advance(begin, TICKS_PER_BEAT, u64::from(pattern.length));
                let left = viewport.x(g.plot, begin);
                let right = viewport.x(g.plot, next);
                painter.rect(
                    Rect::from_min_max(
                        pos2(left, strip.top() + 2.0),
                        pos2(right, strip.bottom() - 2.0),
                    ),
                    t::SMALL,
                    pattern_color(pattern.id).gamma_multiply(0.18),
                    t::stroke(pattern_color(pattern.id)),
                    StrokeKind::Inside,
                );
                begin = next;
            }
        }
        if let Some(Sweep::Box {
            from_ms,
            from_y,
            to,
            ..
        }) = self.sweep
        {
            let from = pos2(viewport.x(g.plot, from_ms), from_y);
            painter.rect(
                Rect::from_two_pos(from, to),
                2,
                t::ACCENT.gamma_multiply(0.13),
                t::stroke(t::ACCENT),
                StrokeKind::Inside,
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
    }

    /// The active-pattern pill on the rack's Clips row (D-206): the pattern a stamp or a
    /// paint lays, picked here while the Browser is closed. Drawn after the rack.
    pub(super) fn rail_pill(&mut self, ui: &mut Ui, canvas: &Canvas<'_>) {
        let g = canvas.geometry;
        let view = canvas.view;
        if g.clips.height() < PILL_HEIGHT || view.project.patterns.is_empty() {
            return;
        }
        let right = g.rail.right() - t::GAP;
        let rect = Rect::from_min_size(
            pos2(right - PILL_WIDTH, g.clips.top() + 3.0),
            vec2(PILL_WIDTH, PILL_HEIGHT),
        );
        let active = self.active.and_then(|id| view.project.pattern(id));
        let label = i18n::tf(
            "clips-active-pattern",
            &[(
                "pattern",
                active.map_or(String::new(), |p| p.name.clone()).into(),
            )],
        );
        let response = ui.interact(rect, Id::new("clips-active-pill"), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::ComboBox, true, &label));
        let painter = ui.painter().with_clip_rect(g.rail);
        painter.rect(
            rect,
            rect.height() / 2.0,
            if response.hovered() {
                t::HOVER
            } else {
                t::RAISED
            },
            t::stroke(t::EDGE),
            StrokeKind::Inside,
        );
        if let Some(pattern) = active {
            painter.circle_filled(
                pos2(rect.left() + 9.0, rect.center().y),
                3.5,
                pattern_color(pattern.id),
            );
            widgets::fitted_text(
                &painter,
                pos2(rect.left() + 17.0, rect.center().y),
                Align2::LEFT_CENTER,
                &pattern.name,
                FontId::proportional(t::META_SIZE),
                t::TEXT,
                rect.width() - 30.0,
            );
        }
        painter.text(
            pos2(rect.right() - 9.0, rect.center().y),
            Align2::CENTER_CENTER,
            egui_phosphor::regular::CARET_DOWN,
            FontId::new(10.0, t::icon_family()),
            t::MUTED,
        );
        let response = widgets::describe(response, &i18n::t("clips-active-pattern-hint"), "");
        egui::Popup::menu(&response).show(|ui| {
            ui.set_min_width(t::MENU_WIDTH - 60.0);
            for pattern in &view.project.patterns {
                let picked = self.active == Some(pattern.id);
                let text =
                    RichText::new(&pattern.name).color(if picked { t::ACCENT } else { t::TEXT });
                if ui
                    .add(Button::selectable(picked, (swatch(pattern.id), text)))
                    .clicked()
                {
                    self.active = Some(pattern.id);
                    ui.close();
                }
            }
        });
    }

    /// D-206: keep both actions visible even when the pattern name is long.
    pub(super) fn banner(&mut self, ui: &mut Ui, view: &ProjectView, area: Rect) {
        let Some((clip, pattern)) = self
            .in_place
            .and_then(|id| view.project.clip(id))
            .and_then(|c| Some((c, view.project.pattern(c.pattern)?)))
        else {
            return;
        };
        let uses = view
            .project
            .clips
            .iter()
            .filter(|c| c.pattern == clip.pattern)
            .count();
        let colour = pattern_color(pattern.id);
        ui.painter().rect_filled(area, 0, t::SURFACE);
        ui.painter()
            .hline(area.x_range(), area.bottom() - 1.0, t::stroke(colour));
        let mut row = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(area.shrink2(vec2(t::GAP, 0.0)))
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        row.set_clip_rect(area.intersect(ui.clip_rect()));
        if row
            .button(i18n::tf("clips-in-place-done", &[("key", "Esc".into())]))
            .clicked()
        {
            self.in_place = None;
        }
        if row.button(i18n::t("clips-in-place-grid")).clicked() {
            self.open(pattern);
        }
        let label = i18n::tf(
            "clips-in-place-banner",
            &[
                ("pattern", pattern.name.as_str().into()),
                ("count", uses.into()),
            ],
        );
        row.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add(egui::Label::new(RichText::new(&label).color(t::TEXT)).truncate())
                .on_hover_text(label);
        });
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
                // D-206: the clip's first repeat, edited on the lanes themselves.
                if ui.button(i18n::t("clips-edit-in-place")).clicked() {
                    self.edit_in_place(view, id);
                    ui.close();
                }
                if widgets::describe(
                    ui.button(i18n::t("clips-duplicate")),
                    "",
                    keys::label(keys::Action::DuplicateClip),
                )
                .clicked()
                {
                    // Copies right after the selection, as long (D-206).
                    self.duplicate(view, emit);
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
                    if self.selection.contains(&id) {
                        self.remove_selected(true, emit);
                    } else {
                        edit(
                            emit,
                            Edit::RemoveClip {
                                id,
                                keep_hits: true,
                            },
                        );
                    }
                    ui.close();
                }
                if ui
                    .button(RichText::new(i18n::t("clips-delete")).color(t::ERROR))
                    .clicked()
                {
                    if self.selection.contains(&id) {
                        self.delete_selected(emit);
                    } else {
                        edit(
                            emit,
                            Edit::RemoveClip {
                                id,
                                keep_hits: false,
                            },
                        );
                    }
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
                if self.owns_paste()
                    && widgets::describe(
                        ui.button(i18n::t("clips-paste-here")),
                        "",
                        keys::paste_label(),
                    )
                    .clicked()
                {
                    self.paste(view, at, emit);
                    ui.close();
                }
                ui.label(t::meta(i18n::t("clips-place"), t::MUTED));
                for pattern in &view.project.patterns {
                    if ui.button(&pattern.name).clicked() {
                        self.active = Some(pattern.id);
                        self.stamp(view, at, 1, emit);
                        ui.close();
                    }
                }
            }
        }
    }

    /// The pattern editor (D-181, D-206): a step grid of the sample channels across the
    /// pattern's beats, with the pattern switcher, the loop, Edit in place, ×2 and
    /// Clear in its header. Every change lays every clip of the pattern again.
    pub fn editor(&mut self, ctx: &egui::Context, view: &ProjectView, ready: bool, emit: Emit<'_>) {
        let Some((id, divisor)) = self.editing else {
            self.audition = None;
            self.stroke = Stroke::default();
            return;
        };
        let Some(pattern) = view.project.pattern(id) else {
            self.editing = None;
            self.audition = None;
            self.stroke = Stroke::default();
            return;
        };
        let mut open = true;
        let mut divisor = divisor;
        let mut next = pattern.clone();
        let mut remove = false;
        let mut audition = None;
        let mut switch = None;
        let mut job = None;
        let mut in_place = false;
        let mut monitor = None;
        let looping = self.looping.filter(|(looped, _)| *looped == id);
        let live = looping.map(|(_, beat)| (beat.max(0.0) * f64::from(TICKS_PER_BEAT)) as u32);
        let uses = view
            .project
            .clips
            .iter()
            .filter(|c| c.pattern == id)
            .count();
        let playhead = self.playhead;
        // Once the app is free again, the project has the last drag's edit.
        if self.stroke.sent && ready {
            self.stroke = Stroke::default();
        }
        // A drag ends when every button is up.
        let up = !ctx.input(|i| i.pointer.any_down());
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
                    ui.horizontal(|ui| {
                        // D-206: jump between patterns without closing the window.
                        let label = i18n::t("pattern-switch");
                        let combo = ComboBox::from_id_salt("pattern-switch")
                            .selected_text(RichText::new(&pattern.name).color(pattern_color(id)))
                            .width(160.0)
                            .show_ui(ui, |ui| {
                                for other in &view.project.patterns {
                                    if ui
                                        .add(Button::selectable(
                                            other.id == id,
                                            (swatch(other.id), RichText::new(&other.name)),
                                        ))
                                        .clicked()
                                    {
                                        switch = Some(other.clone());
                                    }
                                }
                            });
                        combo.response.widget_info(|| {
                            WidgetInfo::labeled(WidgetType::ComboBox, true, &label)
                        });
                        let (glyph, text) = if looping.is_some() {
                            (egui_phosphor::regular::STOP, i18n::t("pattern-stop-loop"))
                        } else {
                            (egui_phosphor::regular::PLAY, i18n::t("pattern-loop"))
                        };
                        if widgets::describe(
                            ui.button((t::icon(glyph), text)),
                            &i18n::t("pattern-loop-hint"),
                            "",
                        )
                        .clicked()
                        {
                            job = Some(if looping.is_some() {
                                Job::StopPatternLoop
                            } else {
                                Job::StartPatternLoop(id, playhead)
                            });
                        }
                        if widgets::describe(
                            ui.add_enabled(
                                uses > 0 && view.layer.file.is_none(),
                                Button::new(i18n::t("clips-edit-in-place")),
                            ),
                            &i18n::t("pattern-in-place-hint"),
                            "",
                        )
                        .clicked()
                        {
                            in_place = true;
                        }
                        let doubled = pattern.length.saturating_mul(2);
                        if widgets::describe(
                            ui.add_enabled(
                                doubled <= MAX_BEATS * TICKS_PER_BEAT,
                                Button::new(i18n::t("pattern-double")),
                            ),
                            &i18n::t("pattern-double-hint"),
                            "",
                        )
                        .clicked()
                        {
                            next = doubled_pattern(pattern);
                        }
                        if widgets::describe(
                            ui.add_enabled(
                                !pattern.steps.is_empty(),
                                Button::new(i18n::t("pattern-clear")),
                            ),
                            &i18n::t("pattern-clear-hint"),
                            "",
                        )
                        .clicked()
                        {
                            next.steps.clear();
                        }
                    });
                    ui.add_space(t::SMALL);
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
                                step_grid(
                                    ui,
                                    &mut next,
                                    &channels,
                                    divisor,
                                    StepGrid {
                                        stroke,
                                        audition: &mut audition,
                                        monitor: &mut monitor,
                                        live,
                                    },
                                );
                            });
                    }
                    ui.add_space(t::GAP);
                    widgets::help(ui, &i18n::tf("pattern-used-by", &[("count", uses.into())]));
                    if ui
                        .button(RichText::new(i18n::t("pattern-delete")).color(t::ERROR))
                        .clicked()
                    {
                        remove = true;
                    }
                });
            });
        if looping.is_some() {
            ctx.request_repaint();
        }
        if remove {
            edit(emit, Edit::RemovePattern { id });
            self.editing = None;
            self.audition = None;
            self.stroke = Stroke::default();
            return;
        }
        if let Some(other) = switch {
            self.stroke = Stroke::default();
            self.open(&other);
            return;
        }
        if in_place && let Some(clip) = self.in_place_clip(view, id) {
            self.edit_in_place(view, clip);
            open = false;
        }
        // The edit goes first and the preview waits for a frame where the app is free:
        // the app runs one job at a time and drops a job sent while another runs.
        if audition.is_some() {
            self.audition = audition;
        }
        let next = next.normalized();
        let painted = self.stroke.paint.is_some();
        // A drag's cells wait for the button to be let go and the app to be free.
        let held = painted && (!up || !ready || self.stroke.sent);
        let changed = next != *pattern && !held;
        if up {
            self.stroke.released = true;
            if held {
                ctx.request_repaint();
            } else if painted && changed {
                self.stroke.sent = true;
            } else {
                self.stroke = Stroke::default();
            }
        }
        if changed {
            edit(emit, relaid(view, next));
        } else if let Some(change) = monitor {
            edit(emit, change);
        } else if let Some(job) = job {
            emit(Intent::Job(job));
        } else if ready && let Some(channel) = self.audition.take() {
            emit(Intent::Job(Job::AuditionChannel(channel)));
        }
        self.editing = open.then_some((id, divisor));
        if !open {
            self.audition = None;
        }
    }
}

/// How a clip block is drawn.
#[derive(Clone, Copy, Default)]
struct ClipLook {
    selected: bool,
    /// Another clip of the selected clip's pattern (D-183).
    sibling: bool,
    hovered: bool,
    /// Where a Shift+drag would put a copy (D-206).
    ghost: bool,
}

/// One clip block on its row (D-183, D-206): tinted in its pattern's colour, its
/// repeats marked, a small preview of its hits in each channel's colour, and the name
/// at its top left. Only a changed placement needs a fresh set of preview hits.
fn draw_clip(
    painter: &egui::Painter,
    canvas: &Canvas<'_>,
    viewport: Viewport,
    clip: &Clip,
    (start, end, offset_ticks): (Ms, Ms, u32),
    (top, bottom): (f32, f32),
    look: ClipLook,
) {
    let g = canvas.geometry;
    let view = canvas.view;
    let grid = &view.layer.grid;
    let left = viewport.x(g.plot, f64::from(start));
    let right = viewport.x(g.plot, f64::from(end)).max(left + 4.0);
    if right < g.plot.left() || left > g.plot.right() {
        return;
    }
    let Some(pattern) = view.project.pattern(clip.pattern) else {
        return;
    };
    let rect = Rect::from_min_max(pos2(left, top), pos2(right, bottom));
    let colour = pattern_color(pattern.id);
    let fill = t::tint(
        if look.hovered { t::HOVER } else { t::RAISED },
        colour,
        if look.sibling { 0.3 } else { 0.16 },
    );
    let edge = if look.selected {
        t::stroke(t::ACCENT)
    } else if look.sibling || look.ghost {
        t::stroke(colour)
    } else {
        t::stroke(t::EDGE_STRONG)
    };
    let fill = if look.ghost {
        fill.gamma_multiply(0.5)
    } else {
        fill
    };
    painter.rect(rect, t::SMALL, fill, edge, StrokeKind::Inside);
    // The pattern's colour down the clip's left edge.
    painter.rect_filled(
        Rect::from_min_size(rect.min, vec2(3.0_f32.min(rect.width()), rect.height())),
        t::SMALL,
        colour,
    );
    // The end handles show while the clip is under the pointer.
    if look.hovered {
        let width = STRETCH_EDGE.min(rect.width() * STRETCH_SHARE);
        for x in [rect.right() - width, rect.left() + 3.0] {
            painter.rect_filled(
                Rect::from_min_max(
                    pos2(x, rect.top() + 4.0),
                    pos2(
                        (x + width - 1.0).min(rect.right() - 1.0),
                        rect.bottom() - 4.0,
                    ),
                ),
                1,
                colour.gamma_multiply(0.6),
            );
        }
    }
    // Each repeat after the first starts at a faint line; a trimmed clip's first
    // repeat is short by its offset (D-206).
    let first = grid.nearest_tick(f64::from(start), TICKS_PER_BEAT);
    let length = u64::from(pattern.length.max(1));
    let offset = u64::from(offset_ticks) % length;
    let stop = clip_end(grid, end);
    for repeat in 1..512_u64 {
        let at = grid.advance(first, TICKS_PER_BEAT, repeat * length - offset);
        if at >= stop {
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
    // D-206: a tick for each hit, on a line per channel in channel order, in the
    // channel's colour. The clip's own hits are exact; while dragged they move with it.
    let mut channels: Vec<(usize, ChannelId, egui::Color32)> = pattern
        .steps
        .iter()
        .map(|s| s.channel)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter_map(|id| {
            let index = view.project.channels.iter().position(|c| c.id == id)?;
            let channel = &view.project.channels[index];
            (!channel.is_instrument()).then(|| (index, id, t::channel_color(&channel.color)))
        })
        .collect();
    channels.sort_unstable_by_key(|c| c.0);
    let area_top = (rect.top() + 13.0).min(rect.bottom() - 3.0);
    let area = Rect::from_min_max(
        pos2(rect.left() + 4.0, area_top),
        pos2(rect.right() - 1.0, rect.bottom() - 2.0),
    );
    if !channels.is_empty() && area.width() > 2.0 {
        let pitch = area.height() / channels.len() as f32;
        let tall = (pitch - 0.5).clamp(1.0, 4.0);
        // D-206: preserve phase through a left trim and show new repeats during
        // a stretch, including across tempo changes.
        let preview;
        let hits = if (start, end, offset_ticks) == (clip.start, clip.end, clip.offset_ticks) {
            &clip.hits
        } else {
            preview = pattern.lay_from(&view.project, start, end, offset_ticks, grid);
            &preview
        };
        for &(channel, time) in hits {
            let Some(line) = channels.iter().position(|c| c.1 == channel) else {
                continue;
            };
            let time = f64::from(time);
            if time < f64::from(start) || time >= f64::from(end) {
                continue;
            }
            let x = viewport.x(g.plot, time).max(area.left());
            if x > area.right() || !g.plot.x_range().contains(x) {
                continue;
            }
            let y = area.top() + pitch * line as f32 + (pitch - tall) / 2.0;
            painter.rect_filled(
                Rect::from_min_size(pos2(x - 0.75, y), vec2(1.5, tall)),
                0,
                channels[line]
                    .2
                    .gamma_multiply(if look.ghost { 0.5 } else { 0.95 }),
            );
        }
    }
    widgets::fitted_text(
        painter,
        pos2(left.max(g.plot.left()) + 6.0, rect.top() + 7.0),
        Align2::LEFT_CENTER,
        &pattern.name,
        FontId::proportional(t::META_SIZE),
        if look.selected { t::TEXT } else { t::MUTED },
        (right - left.max(g.plot.left()) - 10.0).max(0.0),
    );
}

/// A dot in a pattern's colour, for lists of patterns.
fn swatch(id: PatternId) -> RichText {
    t::icon(egui_phosphor::regular::CIRCLE)
        .size(10.0)
        .color(pattern_color(id))
}

/// `pattern` twice as long, its steps repeated in the new half (D-206).
pub(crate) fn doubled_pattern(pattern: &Pattern) -> Pattern {
    let length = pattern
        .length
        .saturating_mul(2)
        .min(MAX_BEATS * TICKS_PER_BEAT);
    let mut steps = pattern.steps.clone();
    steps.extend(pattern.steps.iter().map(|s| hs_core::Step {
        at: s.at + pattern.length,
        ..*s
    }));
    Pattern {
        length,
        steps,
        ..pattern.clone()
    }
    .normalized()
}

/// What the step grid reads and writes besides the pattern.
struct StepGrid<'a> {
    stroke: &'a mut Stroke,
    audition: &'a mut Option<ChannelId>,
    /// A mute or solo dot clicked: the edit to send (D-14a, D-206).
    monitor: &'a mut Option<Edit>,
    /// The tick a pattern loop is on, for the step under it to light (D-206).
    live: Option<u32>,
}

/// The pattern editor's grid (D-183): the channel names stay put on the left while the
/// beat ruler and the step rows scroll sideways together.
fn step_grid(
    ui: &mut Ui,
    pattern: &mut Pattern,
    channels: &[&Channel],
    divisor: u32,
    state: StepGrid<'_>,
) {
    let StepGrid {
        stroke,
        audition,
        monitor,
        live,
    } = state;
    // Cells painted earlier in this drag: the project doesn't have them yet.
    if let Some(on) = stroke.paint {
        for &step in &stroke.cells {
            set_step(&mut pattern.steps, step, on);
        }
    }
    let size = TICKS_PER_BEAT / divisor.max(1);
    let live = live.map(|tick| (tick % pattern.length.max(1)) / size);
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
                    if channel.muted { t::DIM } else { t::TEXT },
                    ROW_LABEL - 12.0 - 30.0,
                );
                if let Some(change) = monitor_dots(ui, label, channel) {
                    *monitor = Some(change);
                }
            }
        });
        egui::ScrollArea::horizontal()
            .id_salt("pattern-steps")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ruler(ui, pattern.length, divisor, live);
                    for channel in channels {
                        step_row(ui, pattern, channel, divisor, (stroke, audition), live);
                    }
                    if stroke.origin.is_some() {
                        stroke.last = ui.input(|i| i.pointer.interact_pos());
                    }
                });
            });
    });
}

/// A channel row's mute and solo dots in the pattern editor (D-206), bound to the
/// channel's own monitor switches (D-14a), as the rack's are.
fn monitor_dots(ui: &Ui, label: Rect, channel: &Channel) -> Option<Edit> {
    let mut change = None;
    for (n, solo) in [(1.0, true), (2.0, false)] {
        let centre = pos2(label.right() - 15.0 * n + 7.0, label.center().y);
        let rect = Rect::from_center_size(centre, vec2(13.0, 13.0));
        let (key, on, colour, letter) = if solo {
            ("pattern-solo", channel.solo, t::ACCENT, "S")
        } else {
            ("pattern-mute", channel.muted, t::WARNING, "M")
        };
        let response = ui.interact(rect, ui.id().with((key, channel.id)), Sense::click());
        let name = i18n::tf(key, &[("channel", channel.name.as_str().into())]);
        response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, on, &name));
        let p = ui.painter();
        if on {
            p.circle_filled(centre, 6.0, colour);
        } else {
            p.circle_stroke(
                centre,
                5.5,
                t::stroke(if response.hovered() {
                    t::MUTED
                } else {
                    t::EDGE_STRONG
                }),
            );
        }
        p.text(
            centre,
            Align2::CENTER_CENTER,
            letter,
            FontId::proportional(8.5),
            if on { t::INSET } else { t::DIM },
        );
        if widgets::describe(response, &name, "").clicked() {
            change = Some(Edit::SetMonitor {
                id: channel.id,
                muted: if solo { channel.muted } else { !channel.muted },
                solo: if solo { !channel.solo } else { channel.solo },
            });
        }
    }
    change
}

/// Beat numbers over the step cells, one at each beat's first cell (D-183), and the
/// step a pattern loop is on (D-206).
fn ruler(ui: &mut Ui, length: u32, divisor: u32, live: Option<u32>) {
    let size = TICKS_PER_BEAT / divisor.max(1);
    let cells = length / size;
    // The step rows' pitch: a cell and the gap after it.
    let step = CELL - 4.0 + 2.0;
    let width = (cells as f32 * step - 2.0).max(0.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, RULER), Sense::hover());
    let p = ui.painter();
    if let Some(cell) = live {
        p.rect_filled(
            Rect::from_min_size(
                pos2(rect.left() + cell as f32 * step, rect.bottom() - 3.0),
                vec2(CELL - 4.0, 3.0),
            ),
            1,
            t::ACCENT,
        );
    }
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
/// as the first one became, or clears them with the right button (D-183). The column a
/// pattern loop is on is lit (D-206).
fn step_row(
    ui: &mut Ui,
    pattern: &mut Pattern,
    channel: &Channel,
    divisor: u32,
    (stroke, audition): (&mut Stroke, &mut Option<ChannelId>),
    live: Option<u32>,
) {
    let colour = t::channel_color(&channel.color);
    let size = TICKS_PER_BEAT / divisor.max(1);
    let cells = pattern.length / size;
    let (pointer, primary) = ui.input(|i| (i.pointer.interact_pos(), i.pointer.primary_down()));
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
            stroke.origin = Some((channel.id, at, primary && !lit));
        }
        // The frame that lets go still paints what the pointer passed on its way.
        let over = pointer.is_some_and(|p| crosses(rect, stroke.last.unwrap_or(p), p));
        if !stroke.released && over {
            if let Some((origin_channel, origin_at, on)) = stroke.origin
                && (origin_channel, origin_at) != (channel.id, at)
                && stroke.paint.is_none()
            {
                // The drag has left its first cell: it paints from now on, and the
                // first cell takes the same change.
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
        let fill = if live == Some(cell) {
            t::tint(fill, t::TEXT, if lit { 0.35 } else { 0.12 })
        } else {
            fill
        };
        ui.painter().rect_filled(rect, 2, fill);
    }
}

/// Whether the line from `a` to `b` passes through `rect`.
fn crosses(rect: Rect, a: Pos2, b: Pos2) -> bool {
    let (mut enter, mut leave) = (0.0_f32, 1.0_f32);
    for (from, to, min, max) in [
        (a.x, b.x, rect.min.x, rect.max.x),
        (a.y, b.y, rect.min.y, rect.max.y),
    ] {
        let along = to - from;
        if along == 0.0 {
            if from < min || from > max {
                return false;
            }
            continue;
        }
        let (near, far) = ((min - from) / along, (max - from) / along);
        enter = enter.max(near.min(far));
        leave = leave.min(near.max(far));
    }
    enter <= leave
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
