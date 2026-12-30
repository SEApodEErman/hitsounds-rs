//! What the Base layer borrows from a reference difficulty: its objects, bookmarks and Kiai
//! (D-154, D-159).

use super::{Canvas, Timeline};
use crate::editor::ruler;
use crate::{theme as t, worker::ProjectView};
use eframe::egui::Pos2;
use hs_core::{Edge, Ms};

/// The difficulty whose objects guide the Base layer, from the `setting` (D-154): `None`
/// picks the one with the most objects among difficulties sharing the reference song audio
/// (D-193, falling back to any diff if none have objects); `Some("")` is off; `Some(file)`
/// pins that difficulty while it still has objects.
pub(crate) fn guide_file<'a>(setting: Option<&str>, view: &'a ProjectView) -> Option<&'a str> {
    let has_objects = |file: &str| view.guides.get(file).is_some_and(|times| !times.is_empty());
    match setting {
        Some("") => None,
        Some(file) if has_objects(file) => view
            .guides
            .get_key_value(file)
            .map(|(file, _)| file.as_str()),
        _ => {
            let ref_files: Option<&[String]> = view.reference_diff.as_deref().and_then(|r| {
                view.audio_choices
                    .iter()
                    .find(|c| c.diff_files.iter().any(|f| f.eq_ignore_ascii_case(r)))
                    .map(|c| c.diff_files.as_slice())
            });
            let best_in = |only_ref: bool| {
                view.project
                    .diffs
                    .iter()
                    .filter(|diff| {
                        !only_ref
                            || ref_files.is_none_or(|files| {
                                files.iter().any(|f| f.eq_ignore_ascii_case(&diff.file))
                            })
                    })
                    .filter_map(|diff| {
                        Some((view.guides.get(&diff.file)?.len(), diff.file.as_str()))
                    })
                    .filter(|(count, _)| *count > 0)
                    .max_by_key(|(count, _)| *count)
                    .map(|(_, file)| file)
            };
            best_in(true).or_else(|| best_in(false))
        }
    }
}

impl Timeline {
    /// The reference difficulty and its objects behind the Base layer's Guide strip
    /// (D-154). `None` in a difficulty layer, with the guide off, or with nothing to show.
    pub(crate) fn resolved_guide<'a>(
        &self,
        view: &'a ProjectView,
    ) -> Option<(&'a str, &'a crate::editor::render_data::Objects)> {
        if view.layer.file.is_some() {
            return None;
        }
        let file = guide_file(self.options.guide_diff.as_deref(), view)?;
        Some((file, view.guide_objects.get(file)?))
    }

    /// The editor bookmarks and Kiai ranges the ruler shows (D-159): the shown difficulty's,
    /// or on Base the Guide difficulty's, so they match the Guide strip (D-154). Base
    /// with the guide off falls back to the reference difficulty's.
    pub(crate) fn cues<'a>(&self, view: &'a ProjectView) -> (&'a [Ms], &'a [(Ms, Ms)]) {
        self.resolved_guide(view)
            .and_then(|(file, _)| view.guide_cues.get(file))
            .map_or(
                (view.bookmarks.as_slice(), view.kiai_ranges.as_slice()),
                |(marks, kiai)| (marks.as_slice(), kiai.as_slice()),
            )
    }

    /// The reference object under `point` on the Base layer's Guide strip, with its
    /// difficulty's file (D-154).
    pub(in crate::editor) fn guide_tick_at<'a>(
        &self,
        canvas: &Canvas<'a>,
        point: Pos2,
    ) -> Option<(&'a str, Edge)> {
        let g = canvas.geometry;
        if !g.objects.contains(point) {
            return None;
        }
        let (file, objects) = self.resolved_guide(canvas.view)?;
        let edges = &objects.timeline.edges;
        let time = self.viewport.time(g.plot, point.x);
        let limit = f64::from(t::HIT_RADIUS) / self.viewport.scale;
        let index = ruler::nearest(edges, time, |edge| edge.time, limit)?;
        Some((file, edges[index]))
    }
}
