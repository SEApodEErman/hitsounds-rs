//! Scrolling while a drag is held at the edge of the plot (D-204).

use super::{Canvas, Timeline, geometry::Geometry, timeline_gestures::Gesture};
use crate::{theme as t, worker::ProjectView};
use eframe::egui::{self, Pos2, Rect};

/// While a drag is held, the view scrolls once the pointer is this close to an edge
/// (D-204).
const EDGE_ZONE: f32 = 32.0;
/// Edge scroll speed in points per second for each point the pointer is into the zone.
const EDGE_SPEED: f32 = 40.0;
/// The fastest edge scroll, in points per second.
const EDGE_MAX_SPEED: f32 = 6000.0;

/// How far `at` is into the edge zone at either end of `lo..hi` (D-204): below 0 at
/// `lo`'s end, above 0 at `hi`'s, more the further in or past it, and 0 between them.
fn edge_depth(lo: f32, hi: f32, at: f32) -> f32 {
    let zone = EDGE_ZONE.min((hi - lo).max(0.0) / 4.0);
    if at < lo + zone {
        at - (lo + zone)
    } else if at > hi - zone {
        at - (hi - zone)
    } else {
        0.0
    }
}

/// Whether a drag pressed at `press` and now at `at` may scroll toward the edge of
/// `lo..hi` it is near (D-204): only once it has gone [`t::DRAG_THRESHOLD`] that way, so
/// a box begun in an edge zone, or one dragged away from the edge, never jumps the view.
pub(in crate::editor) fn edge_armed(lo: f32, hi: f32, press: f32, at: f32) -> bool {
    let depth = edge_depth(lo, hi, at);
    let toward = if depth > 0.0 {
        at - press
    } else if depth < 0.0 {
        press - at
    } else {
        return false;
    };
    toward >= t::DRAG_THRESHOLD
}

impl Timeline {
    /// Scrolls the view while a drag is held into an edge (D-204): sideways for every
    /// drag on the plot, and up and down the rack for a box or a move. Returns whether
    /// anything scrolled, so the caller keeps repainting.
    pub(super) fn edge_scroll(&mut self, canvas: &Canvas<'_>, point: Pos2, dt: f32) -> bool {
        let g = canvas.geometry;
        let (press, vertical) = match &self.gesture {
            // Scrubbing the playhead scrolls at once: the press itself seeks.
            Some(Gesture::Seek {
                overview: false, ..
            }) => return self.edge_scroll_at(canvas.view, g.plot, point.x, dt),
            Some(Gesture::Box { start_screen, .. } | Gesture::Move { start_screen, .. }) => {
                (*start_screen, true)
            }
            Some(
                Gesture::ObjectBox { start_screen, .. }
                | Gesture::Paint {
                    press: start_screen,
                    ..
                }
                | Gesture::Erase {
                    press: start_screen,
                    ..
                }
                | Gesture::Volume {
                    start: start_screen,
                    ..
                },
            ) => (*start_screen, false),
            _ => return false,
        };
        let sideways = self.edge_scroll_armed(canvas.view, g.plot, press.x, point.x, dt);
        let down = vertical
            && edge_armed(g.lanes.top(), g.lanes.bottom(), press.y, point.y)
            && self.edge_scroll_rack(g, point.y, dt);
        sideways || down
    }

    /// Scrolls the view while `x` is in an edge zone of `plot`, faster the further in
    /// it goes (D-204). The piano roll and the Clips strip share it, on this view.
    /// Returns whether the view moved.
    pub(in crate::editor) fn edge_scroll_at(
        &mut self,
        view: &ProjectView,
        plot: Rect,
        x: f32,
        dt: f32,
    ) -> bool {
        let depth = edge_depth(plot.left(), plot.right(), x);
        if depth == 0.0 {
            return false;
        }
        let speed = (depth * EDGE_SPEED).clamp(-EDGE_MAX_SPEED, EDGE_MAX_SPEED);
        let before = self.viewport.left;
        self.tween = None;
        self.viewport.left += f64::from(speed * dt);
        self.viewport = self.viewport.bounded(view.length_ms, self.width);
        self.viewport.left != before
    }

    /// [`Self::edge_scroll_at`] for an edit drag pressed at `press`: only once it has
    /// gone [`t::DRAG_THRESHOLD`] toward the edge, so a drag begun in an edge zone doesn't
    /// jump the view (D-204).
    pub(in crate::editor) fn edge_scroll_armed(
        &mut self,
        view: &ProjectView,
        plot: Rect,
        press: f32,
        x: f32,
        dt: f32,
    ) -> bool {
        edge_armed(plot.left(), plot.right(), press, x) && self.edge_scroll_at(view, plot, x, dt)
    }

    /// Scrolls the rack while `y` is in the top or bottom edge zone of the lanes
    /// (D-204), when it has rows out of view.
    fn edge_scroll_rack(&mut self, g: Geometry<'_>, y: f32, dt: f32) -> bool {
        let max = g.max_scroll();
        let depth = edge_depth(g.lanes.top(), g.lanes.bottom(), y);
        if max <= 0.0 || depth == 0.0 {
            return false;
        }
        let speed = (depth * EDGE_SPEED).clamp(-EDGE_MAX_SPEED, EDGE_MAX_SPEED);
        let before = self.scroll;
        self.scroll = (self.scroll + speed * dt).clamp(0.0, max);
        self.scroll != before
    }

    /// The piano roll holds a drag this pass: Follow waits until it lets go (D-204).
    pub(in crate::editor) fn hold_for_roll(&mut self, ctx: &egui::Context) {
        self.roll_held = Some(ctx.cumulative_pass_nr());
    }
}
