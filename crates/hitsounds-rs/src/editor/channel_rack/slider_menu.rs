//! The menu of a slider body: its slide, whistle and tick sounds (D-144, D-147).

use super::slots::set_name;
use crate::editor::{ruler::timecode, timeline::edit};
use crate::{
    app::Intent,
    i18n, theme as t,
    views::Emit,
    worker::{Job, ProjectView},
};
use eframe::egui::Ui;
use hs_core::{Edit, Override};
use osu_format::SampleSet;

/// Context menu for right-clicking a slider body capsule on the Objects lane (D-144, D-147).
pub fn slider_body_menu(
    ui: &mut Ui,
    view: &ProjectView,
    slider_times: &[hs_core::Ms],
    emit: Emit<'_>,
) {
    let Some(file) = view.layer.file.as_deref() else {
        return;
    };
    if slider_times.is_empty() {
        return;
    }
    let header = if slider_times.len() == 1 {
        i18n::tf(
            "rail-slider-body-at",
            &[("time", timecode(f64::from(slider_times[0])).into())],
        )
    } else {
        i18n::tf(
            "rail-selected-slider-bodies",
            &[("count", slider_times.len().into())],
        )
    };
    ui.label(t::meta(header, t::DIFFICULTY));
    slider_body_menu_items(ui, view, file, slider_times, emit);
}

type SliderBodyFields = (
    SampleSet,
    bool,
    Option<hs_core::SliderSample>,
    Option<hs_core::SliderSample>,
);

pub(super) fn slider_body_menu_items(
    ui: &mut Ui,
    view: &ProjectView,
    file: &str,
    slider_times: &[hs_core::Ms],
    emit: Emit<'_>,
) {
    let apply_body =
        |emit: Emit<'_>,
         update: &dyn Fn(hs_core::Ms, Option<SliderBodyFields>) -> Option<Override>| {
            let Some(diff) = view.project.diff(file) else {
                return;
            };
            let mut removals = Vec::new();
            let mut additions = Vec::new();
            for &time in slider_times {
                let prev = diff
                    .overrides
                    .iter()
                    .enumerate()
                    .rev()
                    .find_map(|(i, o)| match o {
                        Override::SliderBody {
                            slider_time,
                            sample_set,
                            whistle,
                            slide,
                            whistle_sample,
                        } if *slider_time == time => Some((
                            i,
                            (*sample_set, *whistle, slide.clone(), whistle_sample.clone()),
                        )),
                        _ => None,
                    });
                let state = prev.as_ref().map(|(_, s)| s.clone());
                if let Some((idx, _)) = prev {
                    removals.push(idx);
                }
                if let Some(value) = update(time, state) {
                    additions.push(value);
                }
            }
            removals.sort_unstable_by(|a, b| b.cmp(a));
            let mut edits: Vec<Edit> = removals
                .into_iter()
                .map(|index| Edit::RemoveOverride {
                    file: file.into(),
                    index,
                })
                .collect();
            edits.extend(additions.into_iter().map(|value| Edit::AddOverride {
                file: file.into(),
                value,
            }));
            if !edits.is_empty() {
                edit(emit, Edit::Batch { edits });
            }
        };

    for set in [
        SampleSet::Auto,
        SampleSet::Normal,
        SampleSet::Soft,
        SampleSet::Drum,
    ] {
        ui.menu_button(set_name(set), |ui| {
            for (label, whistle) in [("rail-slide", false), ("rail-slide-and-whistle", true)] {
                if ui.button(i18n::t(label)).clicked() {
                    apply_body(emit, &|slider_time, prev| {
                        let (_, _, slide, whistle_sample) =
                            prev.unwrap_or((SampleSet::Auto, false, None, None));
                        Some(Override::SliderBody {
                            slider_time,
                            sample_set: set,
                            whistle,
                            slide,
                            whistle_sample,
                        })
                    });
                    ui.close();
                }
            }
        });
    }
    ui.separator();
    if ui.button(i18n::t("rail-custom-slide")).clicked() {
        emit(Intent::Job(Job::UseSliderBodySample {
            file: file.into(),
            slider_times: slider_times.to_vec(),
            sound: hs_core::packing::SliderSound::Slide,
            path: None,
        }));
        ui.close();
    }
    if ui.button(i18n::t("rail-custom-whistle")).clicked() {
        emit(Intent::Job(Job::UseSliderBodySample {
            file: file.into(),
            slider_times: slider_times.to_vec(),
            sound: hs_core::packing::SliderSound::Whistle,
            path: None,
        }));
        ui.close();
    }
    if ui.button(i18n::t("rail-silent-slide")).clicked() {
        apply_body(emit, &|slider_time, prev| {
            let (sample_set, whistle, _, whistle_sample) =
                prev.unwrap_or((SampleSet::Auto, false, None, None));
            Some(Override::SliderBody {
                slider_time,
                sample_set,
                whistle,
                slide: Some(hs_core::SliderSample::Silent),
                whistle_sample,
            })
        });
        ui.close();
    }
    let has_any = view.project.diff(file).is_some_and(|diff| {
        slider_times.iter().any(|&t| {
            diff.overrides
                .iter()
                .any(|o| matches!(o, Override::SliderBody { slider_time, .. } if *slider_time == t))
        })
    });
    if has_any {
        ui.separator();
        if ui.button(i18n::t("body-clear-override")).clicked() {
            apply_body(emit, &|_, _| None);
            ui.close();
        }
    }
}
