//! The song overview strip: a click or drag on it seeks (D-172, D-194).

use super::{Canvas, Timeline};
use crate::editor::ruler;
use crate::theme as t;
use eframe::egui::{self, Rect, Ui};
use hs_core::Ms;

/// How far the song overview's track sits in from each end of the bar, in points (D-172).
pub(super) const OVERVIEW_INSET: f32 = 3.0;

impl Timeline {
    /// The song time under `x` on the song overview, which spans the whole song, 0 at
    /// its track's left end and the song's length at its right (D-172).
    pub(super) fn overview_time(canvas: &Canvas<'_>, x: f32) -> f64 {
        let track = canvas.geometry.overview_track();
        let at = ((x - track.left()) / track.width().max(1.0)).clamp(0.0, 1.0);
        f64::from(at) * canvas.view.length_ms.max(0.0)
    }

    /// Where `time` sits on the song overview (D-172).
    fn overview_x(canvas: &Canvas<'_>, time: f64) -> f32 {
        let track = canvas.geometry.overview_track();
        let at = (time / canvas.view.length_ms.max(1.0)).clamp(0.0, 1.0);
        track.left() + at as f32 * track.width()
    }

    /// The bookmark whose overview tick is within 4 pt of `x`, a seek target like its
    /// ruler tick (D-172, D-159).
    pub(super) fn overview_bookmark(&self, canvas: &Canvas<'_>, x: f32) -> Option<Ms> {
        let (marks, _) = self.cues(canvas.view);
        // The nearest bookmark in time, then measured in points where it is drawn, so
        // a very short song or a bookmark past its end still needs the pointer on it.
        let time = Self::overview_time(canvas, x);
        let index = ruler::nearest(marks, time, |mark| *mark, f64::INFINITY)?;
        let mark = marks[index];
        ((Self::overview_x(canvas, f64::from(mark)) - x).abs() <= 4.0).then_some(mark)
    }

    /// The song overview under the lanes (D-172): the whole song with its Kiai and
    /// bookmarks (the ruler's cues, D-159), an outline of the part on screen, and the
    /// playhead. A click or drag on it seeks.
    pub(super) fn overview(&self, ui: &Ui, canvas: &Canvas<'_>) {
        let rect = canvas.geometry.hscroll;
        if rect.height() <= 0.0 || rect.width() <= 0.0 {
            return;
        }
        let view = canvas.view;
        let x = |time: f64| Self::overview_x(canvas, time);
        let p = ui.painter().with_clip_rect(rect);
        p.rect_filled(rect, 0, t::CHROME);
        p.hline(rect.x_range(), rect.top(), t::stroke(t::EDGE));
        let band = (rect.top() + 1.0)..=rect.bottom();
        let (marks, kiai_ranges) = self.cues(view);
        for &(start, end) in kiai_ranges {
            let (left, right) = (
                x(f64::from(start)),
                x(super::paint_timeline::kiai_end(view, end)),
            );
            if right > left {
                // The ruler's Kiai look: a warm tint with a firmer foot.
                p.rect_filled(
                    Rect::from_x_y_ranges(left..=right, band.clone()),
                    0,
                    t::WARNING.gamma_multiply(0.16),
                );
                p.rect_filled(
                    Rect::from_x_y_ranges(left..=right, (rect.bottom() - 3.0)..=rect.bottom()),
                    0,
                    t::WARNING.gamma_multiply(0.6),
                );
            }
        }
        // The part of the song on screen, for orientation only: it can't be grabbed.
        // At least 3 pt wide, and inside the track even when the view shows the song's
        // end and the padding past it.
        let plot = canvas.geometry.plot;
        let end = canvas.geometry.overview_track().right();
        let left = x(self.viewport.time(plot, plot.left()).max(0.0)).min(end - 3.0);
        let right = x(self.viewport.time(plot, plot.right())).max(left + 3.0);
        let window =
            Rect::from_x_y_ranges(left..=right, (rect.top() + 3.0)..=(rect.bottom() - 2.0));
        p.rect_filled(window, t::SMALL, t::EDGE.gamma_multiply(0.35));
        p.rect_stroke(
            window,
            t::SMALL,
            t::stroke(t::EDGE_STRONG),
            egui::StrokeKind::Inside,
        );
        for &mark in marks {
            p.vline(
                x(f64::from(mark)),
                band.clone(),
                egui::Stroke::new(2.0_f32, t::BOOKMARK),
            );
        }
        // Only where a click would seek: ready, and no other gesture under way.
        if canvas.ready
            && self.gesture.is_none()
            && ui.rect_contains_pointer(rect)
            && let Some(pointer) = ui.ctx().pointer_hover_pos()
        {
            p.vline(pointer.x, band.clone(), t::stroke(t::DIM));
        }
        p.vline(
            x(canvas.clock.position_ms),
            rect.y_range(),
            egui::Stroke::new(2.0_f32, t::ACCENT),
        );
    }
}
