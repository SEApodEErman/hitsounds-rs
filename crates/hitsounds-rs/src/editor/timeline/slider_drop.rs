//! Dropping a sample on a slider body, and choosing slide or whistle for it (D-147).

use super::{Canvas, Timeline, timeline_gestures::Gesture};
use crate::editor::{channel_rack, ruler};
use crate::{
    app::Intent,
    i18n, theme as t,
    views::Emit,
    widgets::{self, Hint},
    worker::Job,
};
use eframe::egui::{self, Id, Pos2, Rect, Ui, vec2};
use hs_core::Ms;
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Pending 2-button Slide / Whistle choice popped when dropping an audio file onto a
/// slider body (D-147).
pub(super) struct SliderDrop {
    pos: Pos2,
    slider_times: Vec<Ms>,
    path: PathBuf,
    opened_frame: u64,
}

impl Timeline {
    /// Slider body capsule under `point` on the Objects lane, returning its head time (D-147).
    pub(super) fn slider_body_at(&self, canvas: &Canvas<'_>, point: Pos2) -> Option<Ms> {
        let g = canvas.geometry;
        if !g.objects.contains(point) {
            return None;
        }
        let objects = canvas.view.layer.objects.as_ref()?;
        let time = self.viewport.time(g.plot, point.x);
        let pad_px = 6.0_f32;
        let pad_ms = f64::from(pad_px) / self.viewport.scale.max(1e-6);
        let first = objects.sliders.partition_point(|s| {
            f64::from(s.start) < time - f64::from(objects.max_slider_len) - pad_ms
        });
        for span in &objects.sliders[first..] {
            let x0 = self.viewport.x(g.plot, f64::from(span.start)) - pad_px;
            let x1 = self.viewport.x(g.plot, f64::from(span.end)) + pad_px;
            if x0 > point.x + pad_px {
                break;
            }
            if point.x >= x0 && point.x <= x1 {
                return Some(span.start);
            }
        }
        None
    }

    /// Active Objects-lane box-selection rectangle (D-147).
    pub(crate) fn object_box(&self) -> Option<Rect> {
        match self.gesture {
            Some(Gesture::ObjectBox {
                start,
                end,
                dragged: true,
                ..
            }) => Some(Rect::from_two_pos(start, end)),
            _ => None,
        }
    }

    /// Detects Browser or Explorer audio drops onto slider body capsules in the Objects
    /// lane and opens the 2-button Slide / Whistle popover (D-147).
    pub(super) fn handle_slider_drop(&mut self, ui: &Ui, canvas: &Canvas<'_>, emit: Emit<'_>) {
        self.drop_slider = None;
        if !canvas.ready
            || canvas.view.layer.file.is_none()
            || canvas.geometry.objects.height() <= 0.0
        {
            return;
        }
        let g = canvas.geometry;
        // 1. Browser sample drag (egui DragAndDrop payload).
        let browser_drag = egui::DragAndDrop::payload::<channel_rack::DragItem>(ui.ctx());
        if let Some(item) = browser_drag
            && let channel_rack::DragItem::Sample(path) = item.as_ref()
            && let Some(pos) = ui.input(|i| i.pointer.latest_pos())
            && g.objects.contains(pos)
            && let Some(slider_time) = self.slider_body_at(canvas, pos)
        {
            self.drop_slider = Some(slider_time);
            widgets::hint(
                ui.ctx(),
                Hint::new(i18n::tf(
                    "canvas-drop-on-body",
                    &[
                        (
                            "file",
                            path.file_name()
                                .map_or_else(
                                    || i18n::t("canvas-sample"),
                                    |n| n.to_string_lossy().into_owned(),
                                )
                                .into(),
                        ),
                        ("time", ruler::timecode(f64::from(slider_time)).into()),
                    ],
                ))
                .key(
                    i18n::t("key-release"),
                    i18n::t("canvas-do-choose-slide-or-whistle"),
                ),
            );
            if ui.input(|i| i.pointer.any_released()) {
                let path = path.clone();
                egui::DragAndDrop::clear_payload(ui.ctx());
                let slider_times = if self.slider_bodies.contains(&slider_time) {
                    self.slider_bodies.iter().copied().collect()
                } else {
                    self.slider_bodies = BTreeSet::from([slider_time]);
                    vec![slider_time]
                };
                self.slider_drop = Some(SliderDrop {
                    pos,
                    slider_times,
                    path,
                    opened_frame: ui.ctx().cumulative_frame_nr(),
                });
                emit(Intent::ShowDifficulty);
            }
            return;
        }

        // 2. The same for a file dragged in from another app (D-124, D-147).
        if let Some(pos) = self.rack.drag
            && g.objects.contains(pos)
            && let Some(slider_time) = self.slider_body_at(canvas, pos)
        {
            self.drop_slider = Some(slider_time);
            widgets::hint(
                ui.ctx(),
                Hint::new(i18n::tf(
                    "canvas-drop-audio-on-body",
                    &[("time", ruler::timecode(f64::from(slider_time)).into())],
                ))
                .key(
                    i18n::t("key-release"),
                    i18n::t("canvas-do-choose-slide-or-whistle"),
                ),
            );
        }
        if let Some(drop) = &self.rack.drop
            && g.objects.contains(drop.pos)
            && let Some(slider_time) = self.slider_body_at(canvas, drop.pos)
        {
            let drop = self.rack.drop.take().expect("checked Some");
            if let Some(path) = drop
                .files
                .into_iter()
                .find(|f| hs_session::library_folders::is_audio(f))
            {
                let slider_times = if self.slider_bodies.contains(&slider_time) {
                    self.slider_bodies.iter().copied().collect()
                } else {
                    self.slider_bodies = BTreeSet::from([slider_time]);
                    vec![slider_time]
                };
                self.slider_drop = Some(SliderDrop {
                    pos: drop.pos,
                    slider_times,
                    path,
                    opened_frame: ui.ctx().cumulative_frame_nr(),
                });
                emit(Intent::ShowDifficulty);
            } else {
                emit(Intent::Notice(i18n::t("canvas-drop-audio-kinds")));
            }
        }
    }

    /// Tiny 2-button Slide / Whistle popover shown at the drop point (D-147).
    pub(super) fn show_slider_drop(
        &mut self,
        ctx: &egui::Context,
        canvas: &Canvas<'_>,
        emit: Emit<'_>,
    ) {
        let Some(drop) = &self.slider_drop else {
            return;
        };
        let Some(diff_file) = canvas.view.layer.file.clone() else {
            self.slider_drop = None;
            return;
        };
        let pos = drop.pos;
        let count = drop.slider_times.len();
        let name = drop.path.file_name().map_or_else(
            || i18n::t("canvas-sample"),
            |n| n.to_string_lossy().into_owned(),
        );
        let opened_frame = drop.opened_frame;
        let mut chosen: Option<hs_core::packing::SliderSound> = None;
        let mut cancel = false;
        let area = egui::Area::new(Id::new("slider-body-drop-choice"))
            .order(egui::Order::Foreground)
            .movable(false)
            .fixed_pos(pos + vec2(0.0, 12.0))
            .constrain(true)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .fill(t::SURFACE)
                    .stroke(t::stroke(t::DIFFICULTY))
                    .corner_radius(t::CARD_RADIUS)
                    .inner_margin(egui::Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.label(t::meta(
                                i18n::tf(
                                    "canvas-set-file-as",
                                    &[("file", name.as_str().into()), ("count", count.into())],
                                ),
                                t::MUTED,
                            ));
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                if ui.button(i18n::t("canvas-slide")).clicked() {
                                    chosen = Some(hs_core::packing::SliderSound::Slide);
                                }
                                if ui.button(i18n::t("canvas-whistle")).clicked() {
                                    chosen = Some(hs_core::packing::SliderSound::Whistle);
                                }
                                if ui.button(i18n::t("canvas-cancel")).clicked() {
                                    cancel = true;
                                }
                            });
                        });
                    });
            });
        // Dismiss on click outside (on release, after the drop release frame).
        if chosen.is_none()
            && ctx.cumulative_frame_nr() > opened_frame
            && area.response.clicked_elsewhere()
        {
            cancel = true;
        }
        if let Some(sound) = chosen {
            let drop = self.slider_drop.take().expect("checked Some");
            emit(Intent::Job(Job::UseSliderBodySample {
                file: diff_file,
                slider_times: drop.slider_times,
                sound,
                path: Some(drop.path),
            }));
        } else if cancel {
            self.slider_drop = None;
        }
    }
}
