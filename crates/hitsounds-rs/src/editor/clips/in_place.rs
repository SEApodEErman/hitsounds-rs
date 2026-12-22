//! Editing a pattern through one of its clips on the timeline: hits drawn inside the clip
//! change the pattern (D-206).

use super::{Clips, clip_layout::pattern_color, pattern_edits::relaid};
use crate::editor::timeline::edit;
use crate::{
    app::Intent,
    i18n, theme as t,
    views::Emit,
    worker::{Job, ProjectView},
};
use eframe::egui::{self, Rect, RichText, Ui, vec2};
use hs_core::{
    ChannelId, Clip, ClipId, Edit, Ms, Pattern, PatternId,
    pattern::{TICKS_PER_BEAT, clip_end},
};
use std::collections::BTreeSet;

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
pub(in crate::editor) fn guard_edit(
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

impl Clips {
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

    /// D-206: keep both actions visible even when the pattern name is long.
    pub(in crate::editor) fn banner(&mut self, ui: &mut Ui, view: &ProjectView, area: Rect) {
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
}
