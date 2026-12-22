//! What keys and menus do to the selected clips: copy, paste, duplicate and delete.

use super::{
    Clips,
    pattern_edits::{put_clips, shifted},
};
use crate::editor::timeline::edit;
use crate::{app::Intent, i18n, views::Emit, worker::ProjectView};
use hs_core::{Clip, Edit, Ms, PatternId, pattern::TICKS_PER_BEAT};

/// One copied clip (D-206): its pattern and where it lies, in ticks after the earliest
/// copied clip's start.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Copied {
    pattern: PatternId,
    after: u64,
    length: u64,
    offset_ticks: u32,
}

impl Clips {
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

    pub(super) fn lay_and_select(&mut self, view: &ProjectView, clips: Vec<Clip>, emit: Emit<'_>) {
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

    pub(super) fn remove_selected(&mut self, keep_hits: bool, emit: Emit<'_>) {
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
}
