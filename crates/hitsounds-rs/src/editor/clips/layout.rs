//! Where clips sit in the strip: rows that never overlap, and the strip's height (D-206).

use crate::{theme as t, worker::ProjectView};
use eframe::egui::{self, Rect};
use hs_core::{Clip, ClipId, Ms, PatternId};
use std::collections::BTreeMap;

/// The height of one row of the Clips strip once clips stack (D-206).
const ROW_PITCH: f32 = 22.0;
/// The most rows the strip grows to; more rows share its height (D-206).
const MAX_ROWS: usize = 4;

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
pub(super) fn row_span(strip: Rect, row: usize, rows: usize) -> (f32, f32) {
    if rows <= 1 {
        (strip.top() + 3.0, strip.bottom() - 3.0)
    } else {
        let pitch = (strip.height() - 6.0) / rows as f32;
        let top = strip.top() + 2.0 + pitch * row as f32;
        (top + 1.0, top + pitch - 1.0)
    }
}

/// Whether the Clips strip is shown: on Base, once the project has a pattern.
pub(crate) fn strip_shown(view: &ProjectView) -> bool {
    view.layer.file.is_none() && !view.project.patterns.is_empty()
}
