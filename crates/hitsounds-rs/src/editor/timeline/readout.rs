//! The words for what is under the pointer: the hint bar's hint and the readout.

use super::{Canvas, Timeline, Tool, gesture::Gesture, volume::curve};
use crate::editor::{channel_rack, ruler, timeline_rows::Slot};
use crate::{i18n, shortcuts, widgets::Hint};
use eframe::egui::Pos2;
use hs_core::{Channel, Override, SliderSample, Target};

impl Timeline {
    /// What the mouse does where it is now, for the hint bar (D-61).
    pub(super) fn hint(&self, canvas: &Canvas<'_>, point: Pos2, on_hit: bool) -> Hint {
        let g = canvas.geometry;
        let line = Hint::new(self.hover.clone());
        if g.hscroll.contains(point) {
            // D-194: with the playhead locked the bar moves only the view.
            let does = if self.lock_playhead {
                "canvas-do-move-view"
            } else {
                "canvas-do-seek"
            };
            Hint::new(i18n::t("canvas-song-overview"))
                .key(i18n::t("key-click-or-drag"), i18n::t(does))
                .key(shortcuts::t("key-alt-wheel"), i18n::t("canvas-do-zoom"))
        } else if g.volume.contains(point) {
            let on_point = self
                .volume_point(g, curve(canvas.view, self.level), point)
                .is_some();
            if on_point {
                line.key(i18n::t("key-click"), i18n::t("canvas-do-ramp-or-step"))
                    .key(i18n::t("key-double-click"), i18n::t("canvas-do-type-value"))
                    .key(i18n::t("key-drag"), i18n::t("canvas-do-move-point"))
                    // D-205: 1 % steps, apart from Shift+wheel's bigger ones (D-200).
                    .key(shortcuts::t("key-shift-drag"), i18n::t("rail-do-fine"))
                    .key(
                        i18n::t("key-right-click"),
                        i18n::t("canvas-do-delete-point"),
                    )
            } else {
                let add = if self.plain_click_adds {
                    i18n::t("key-click")
                } else {
                    shortcuts::t("key-ctrl-click")
                };
                let line = line.key(add, i18n::t("canvas-do-add-point"));
                if self
                    .volume_segment(g, curve(canvas.view, self.level), point)
                    .is_some()
                {
                    line.key(
                        i18n::t("key-right-click"),
                        i18n::t("canvas-do-ramp-or-step"),
                    )
                } else {
                    line
                }
            }
        } else if g.objects.contains(point) && canvas.view.layer.file.is_none() {
            // D-154: read-only, so the only action is a seek.
            if self.guide_tick_at(canvas, point).is_some() {
                // The readout already says "Click to seek".
                line
            } else {
                Hint::new(i18n::t("canvas-guide-hint"))
                    .key(i18n::t("key-wheel"), i18n::t("canvas-do-seek"))
                    .key(shortcuts::t("key-alt-wheel"), i18n::t("canvas-do-zoom"))
            }
        } else if g.objects.contains(point) {
            if self.object_at(canvas, point).is_some() {
                line.key(i18n::t("key-click"), i18n::t("canvas-do-select-and-seek"))
                    .key(i18n::t("key-right-click"), i18n::t("canvas-do-add-sound"))
            } else if self.slider_body_at(canvas, point).is_some() {
                line.key(i18n::t("key-click"), i18n::t("canvas-do-select-body"))
                    .key(
                        shortcuts::t("key-ctrl-click"),
                        i18n::t("canvas-do-multi-select"),
                    )
                    .key(
                        i18n::t("key-drop-sample"),
                        i18n::t("canvas-do-slide-or-whistle"),
                    )
                    .key(i18n::t("key-right-click"), i18n::t("canvas-do-body-sound"))
            } else {
                line.key(i18n::t("key-drag"), i18n::t("canvas-do-select-bodies"))
                    .key(i18n::t("key-click"), i18n::t("canvas-do-seek"))
            }
        } else if self.bookmark_at(canvas, point).is_some() {
            line
        } else if !g.lanes.contains(point) {
            line.key(i18n::t("key-click"), i18n::t("canvas-do-seek"))
                .key(i18n::t("key-wheel"), i18n::t("canvas-do-step-by-snap"))
                .key(shortcuts::t("key-alt-wheel"), i18n::t("canvas-do-zoom"))
                .key(
                    shortcuts::t("key-ctrl-wheel"),
                    i18n::t("canvas-do-change-snap"),
                )
        } else if matches!(
            g.slot_at(point.y, self.scroll).map(|row| row.slot),
            Some(Slot::Group(_))
        ) {
            // A group header's lane is a summary, not a channel (D-177); a collapsed
            // one expands on a double-click (D-191).
            let folded = match g.slot_at(point.y, self.scroll).map(|row| row.slot) {
                Some(Slot::Group(id)) => canvas.view.project.group(id).is_some_and(|g| g.folded),
                _ => false,
            };
            let hint = Hint::new(i18n::t("rail-group-hint"));
            let hint = if folded {
                hint.key(
                    i18n::t("key-double-click"),
                    i18n::t("canvas-do-expand-group"),
                )
            } else {
                hint
            };
            hint.key(i18n::t("key-wheel"), i18n::t("canvas-do-seek"))
                .key(shortcuts::t("key-alt-wheel"), i18n::t("canvas-do-zoom"))
        } else if g.row_at(point.y, self.scroll).is_none() {
            Hint::new(i18n::t("canvas-below-last-channel"))
                .key(i18n::t("key-wheel"), i18n::t("canvas-do-seek"))
                .key(shortcuts::t("key-alt-wheel"), i18n::t("canvas-do-zoom"))
        } else if g
            .row_at(point.y, self.scroll)
            .and_then(|row| canvas.view.project.channels.get(row))
            .is_some_and(Channel::is_instrument)
        {
            // An instrument lane's tools act on moments (design.md §12.4).
            match (self.tool, on_hit) {
                (Tool::Delete, _) => line.key(
                    i18n::t("key-click-or-drag"),
                    i18n::t("canvas-do-delete-moments"),
                ),
                (_, true) => line
                    .key(i18n::t("key-drag"), i18n::t("canvas-do-move"))
                    .key(i18n::t("key-double-click"), i18n::t("canvas-do-open-piano"))
                    .key(i18n::t("key-right-click"), i18n::t("canvas-do-delete")),
                // D-117: a Draw click opens the piano roll here.
                (Tool::Draw, false) => Hint::new(i18n::tf(
                    "canvas-notes-in-piano-roll",
                    &[("hover", self.hover.as_str().into())],
                ))
                .key(i18n::t("key-click"), i18n::t("canvas-do-open-piano"))
                .key(i18n::t("key-drag"), i18n::t("canvas-do-select-moments")),
                (_, false) => Hint::new(i18n::tf(
                    "canvas-notes-in-piano-roll",
                    &[("hover", self.hover.as_str().into())],
                ))
                .key(i18n::t("key-double-click"), i18n::t("canvas-do-open-piano"))
                .key(i18n::t("key-drag"), i18n::t("canvas-do-select-moments")),
            }
        } else {
            match (self.tool, on_hit) {
                (Tool::Paint, _) => line
                    .key(i18n::t("key-drag"), i18n::t("canvas-do-paint"))
                    .key(i18n::t("key-right-click"), i18n::t("canvas-do-delete")),
                (Tool::Delete, _) => line.key(
                    i18n::t("key-click-or-drag"),
                    i18n::t("canvas-do-delete-hits"),
                ),
                (_, true) => line
                    .key(i18n::t("key-drag"), i18n::t("canvas-do-move"))
                    .key(i18n::t("key-right-click"), i18n::t("canvas-do-delete"))
                    .key(
                        shortcuts::t("key-ctrl-click"),
                        i18n::t("canvas-do-add-to-selection"),
                    ),
                (Tool::Draw, false) => line
                    .key(i18n::t("key-click"), i18n::t("canvas-do-place-hit"))
                    .key(i18n::t("key-drag"), i18n::t("canvas-do-select"))
                    .key(i18n::t("key-wheel"), i18n::t("canvas-do-seek")),
                (Tool::Select, false) => line
                    .key(i18n::t("key-drag"), i18n::t("canvas-do-select-hits"))
                    .key(i18n::t("key-wheel"), i18n::t("canvas-do-seek")),
            }
        }
    }

    pub(super) fn readout(&self, canvas: &Canvas<'_>, point: Pos2) -> String {
        let view = canvas.view;
        let g = canvas.geometry;
        let time = self.viewport.time(g.plot, point.x);
        if let Some(Gesture::Volume { draft, index, .. }) = &self.gesture {
            let node = draft.points[*index];
            return i18n::tf(
                "canvas-volume-at",
                &[
                    ("volume", node.volume.into()),
                    ("time", ruler::timecode(f64::from(node.time)).into()),
                ],
            );
        }
        if g.hscroll.contains(point) {
            // D-172: where a click on the song overview would seek, or with the playhead
            // locked, the time the view would centre on (D-194).
            return match self.overview_bookmark(canvas, point.x) {
                Some(mark) => i18n::tf(
                    "canvas-bookmark-at",
                    &[("time", ruler::timecode(f64::from(mark)).into())],
                ),
                None => ruler::timecode(Self::overview_time(canvas, point.x)),
            };
        }
        if g.volume.contains(point) {
            return i18n::tf(
                "canvas-volume-at",
                &[
                    ("volume", curve(view, self.level).at(time).round().into()),
                    ("time", ruler::timecode(time).into()),
                ],
            );
        }
        if let Some(mark) = self.bookmark_at(canvas, point) {
            return i18n::tf(
                "canvas-bookmark-at",
                &[("time", ruler::timecode(f64::from(mark)).into())],
            );
        }
        if let Some((file, edge)) = self.guide_tick_at(canvas, point) {
            let label = view
                .project
                .diff(file)
                .map_or(file, |diff| diff.label.as_str());
            return i18n::tf(
                "canvas-guide-object",
                &[
                    ("time", ruler::timecode(f64::from(edge.time)).into()),
                    ("object", crate::editor::edge_name(edge.kind).into()),
                    ("difficulty", label.into()),
                ],
            );
        }
        if g.objects.contains(point)
            && let Some(objects) = &view.layer.objects
        {
            if let Some(target) = self.object_at(canvas, point) {
                let label = match target {
                    Target::Edge(i) => crate::editor::edge_name(objects.timeline.edges[i].kind),
                    Target::Tick(_) => i18n::t("edge-slider-tick"),
                };
                return i18n::tf(
                    "canvas-object-at",
                    &[
                        ("object", label.into()),
                        (
                            "time",
                            ruler::timecode(f64::from(objects.time(target).unwrap_or_default()))
                                .into(),
                        ),
                    ],
                );
            }
            if let Some(slider_time) = self.slider_body_at(canvas, point)
                && let Some(span) = objects.slider_by_time(slider_time)
            {
                let dur = span.end.saturating_sub(span.start);
                let detail = objects
                    .slider_plays
                    .get(&slider_time)
                    .map(|play| {
                        let label = |s: &hs_export::ResolvedSliderSample| match s {
                            hs_export::ResolvedSliderSample::Skin => i18n::t("canvas-body-skin"),
                            hs_export::ResolvedSliderSample::Silent { .. } => {
                                i18n::t("canvas-body-silent")
                            }
                            hs_export::ResolvedSliderSample::File {
                                path, volume_pct, ..
                            } => {
                                let name = path.file_name().map_or_else(
                                    || i18n::t("canvas-body-file"),
                                    |n| n.to_string_lossy().into_owned(),
                                );
                                if *volume_pct < 100 {
                                    file_gain(name, u32::from(*volume_pct))
                                } else {
                                    name
                                }
                            }
                        };
                        body_sounds(
                            channel_rack::set_name(play.set),
                            label(&play.slide),
                            play.whistle_sample.as_ref().map(label),
                        )
                    })
                    .or_else(|| {
                        view.layer
                            .file
                            .as_deref()
                            .and_then(|f| view.project.diff(f))
                            .and_then(|d| {
                                d.overrides.iter().rev().find_map(|o| match o {
                                    Override::SliderBody {
                                        slider_time: t,
                                        sample_set,
                                        whistle,
                                        slide,
                                        whistle_sample,
                                    } if *t == slider_time => {
                                        let name = |s: &Option<SliderSample>| match s {
                                            Some(SliderSample::File { path, volume }) => file_gain(
                                                path.file_name().map_or_else(
                                                    || i18n::t("canvas-body-file"),
                                                    |n| n.to_string_lossy().into_owned(),
                                                ),
                                                (volume * 100.0).round() as u32,
                                            ),
                                            Some(SliderSample::Silent) => {
                                                i18n::t("canvas-body-silent")
                                            }
                                            Some(SliderSample::SkinDefault) => {
                                                i18n::t("canvas-body-skin")
                                            }
                                            None => i18n::t("canvas-body-default"),
                                        };
                                        Some(body_sounds(
                                            channel_rack::set_name(*sample_set),
                                            name(slide),
                                            whistle.then(|| name(whistle_sample)),
                                        ))
                                    }
                                    _ => None,
                                })
                            })
                    });
                let at = ruler::timecode(f64::from(slider_time));
                return match detail {
                    Some(desc) => i18n::tf(
                        "canvas-slider-body-sounds",
                        &[
                            ("time", at.into()),
                            ("duration", dur.into()),
                            ("sounds", desc.into()),
                        ],
                    ),
                    None => i18n::tf(
                        "canvas-slider-body",
                        &[("time", at.into()), ("duration", dur.into())],
                    ),
                };
            }
        }
        if let Some(row) = g.row_at(point.y, self.scroll)
            && let Some(channel) = view.project.channels.get(row)
        {
            let hit = self.hit_at(canvas, point);
            let at = hit.map_or_else(|| self.snap(view, time), |hit| hit.1);
            let at = ruler::timecode(f64::from(at));
            // D-178: a dropped or mixed hit says under whom.
            if let Some(&(rule, under)) = hit.and_then(|hit| view.layer.stacked.get(&hit)) {
                let under = view.project.channel(under).map_or("", |c| c.name.as_str());
                let key = match rule {
                    hs_core::Stacked::Drop => "canvas-stacked-drop",
                    _ => "canvas-stacked-mix",
                };
                return i18n::tf(
                    "canvas-hit-at-merged",
                    &[
                        ("channel", channel.name.as_str().into()),
                        ("time", at.into()),
                        ("merge", i18n::tf(key, &[("channel", under.into())]).into()),
                    ],
                );
            }
            // D-134: a merged hit says which set it plays in, and under whom.
            return match hit.and_then(|hit| view.layer.merged.get(&hit)) {
                Some(merge) => i18n::tf(
                    "canvas-hit-at-merged",
                    &[
                        ("channel", channel.name.as_str().into()),
                        ("time", at.into()),
                        ("merge", merge.note().into()),
                    ],
                ),
                None => i18n::tf(
                    "canvas-hit-at",
                    &[
                        ("channel", channel.name.as_str().into()),
                        ("time", at.into()),
                    ],
                ),
            };
        }
        ruler::timecode(time)
    }
}

/// A slider body sample file at a reduced volume, such as `slide.wav 60%`.
fn file_gain(name: String, volume: u32) -> String {
    i18n::tf(
        "canvas-body-file-gain",
        &[("file", name.into()), ("volume", volume.into())],
    )
}

/// A slider body's sounds for the readout: its set's slide, and its whistle if it has one.
fn body_sounds(set: &str, slide: String, whistle: Option<String>) -> String {
    match whistle {
        Some(whistle) => i18n::tf(
            "canvas-body-slide-whistle",
            &[
                ("set", set.into()),
                ("slide", slide.into()),
                ("whistle", whistle.into()),
            ],
        ),
        None => i18n::tf(
            "canvas-body-slide",
            &[("set", set.into()), ("slide", slide.into())],
        ),
    }
}
