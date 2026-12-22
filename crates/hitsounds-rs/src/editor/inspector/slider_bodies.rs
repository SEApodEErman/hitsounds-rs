//! The sounds of the selected slider bodies (D-144, D-147).

use super::committed;
use crate::editor::{
    channel_rack::{DragItem, set_name},
    render_data::Objects,
    ruler::timecode,
    timeline::{Timeline, edit},
};
use crate::{
    app::Intent,
    i18n, theme as t,
    views::Emit,
    widgets,
    worker::{Job, ProjectView},
};
use eframe::egui::{ComboBox, DragValue, Label, StrokeKind, Ui};
use egui_phosphor::regular as icons;
use hs_core::{DiffProfile, Edit, Ms, Override, SliderSample, packing::SliderSound};
use osu_format::SampleSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
enum BodySampleMode {
    Mixed,
    ProjectDefault,
    SkinDefault,
    Silent,
    File,
}

impl BodySampleMode {
    pub(super) fn label(self) -> String {
        i18n::t(match self {
            Self::Mixed => "body-mixed",
            Self::ProjectDefault => "body-project-default",
            Self::SkinDefault => "body-skin-default",
            Self::Silent => "body-silent-blank",
            Self::File => "body-custom-file",
        })
    }
}

#[derive(Clone)]
struct SliderBodyState {
    sample_set: SampleSet,
    whistle: bool,
    slide: Option<hs_core::SliderSample>,
    whistle_sample: Option<hs_core::SliderSample>,
    override_index: Option<usize>,
}

fn slider_body_state(profile: &DiffProfile, slider_time: Ms) -> SliderBodyState {
    profile
        .overrides
        .iter()
        .enumerate()
        .rev()
        .find_map(|(i, o)| match o {
            Override::SliderBody {
                slider_time: t,
                sample_set,
                whistle,
                slide,
                whistle_sample,
            } if *t == slider_time => Some(SliderBodyState {
                sample_set: *sample_set,
                whistle: *whistle,
                slide: slide.clone(),
                whistle_sample: whistle_sample.clone(),
                override_index: Some(i),
            }),
            _ => None,
        })
        .unwrap_or(SliderBodyState {
            sample_set: SampleSet::Auto,
            whistle: false,
            slide: None,
            whistle_sample: None,
            override_index: None,
        })
}

fn batch_update_slider_bodies(
    profile: &DiffProfile,
    slider_times: &[Ms],
    emit: Emit<'_>,
    mutate: impl Fn(Ms, SliderBodyState) -> Option<Override>,
) {
    let mut removals = Vec::new();
    let mut additions = Vec::new();
    for &time in slider_times {
        let state = slider_body_state(profile, time);
        if let Some(idx) = state.override_index {
            removals.push(idx);
        }
        if let Some(value) = mutate(time, state) {
            additions.push(value);
        }
    }
    removals.sort_unstable_by(|a, b| b.cmp(a));
    let mut edits: Vec<Edit> = removals
        .into_iter()
        .map(|index| Edit::RemoveOverride {
            file: profile.file.clone(),
            index,
        })
        .collect();
    edits.extend(additions.into_iter().map(|value| Edit::AddOverride {
        file: profile.file.clone(),
        value,
    }));
    if !edits.is_empty() {
        edit(emit, Edit::Batch { edits });
    }
}

/// Where a slider body's sample comes from, as its readout says (D-148).
fn origin_tag(from: hs_export::SliderSampleOrigin) -> String {
    i18n::t(match from {
        hs_export::SliderSampleOrigin::Override => "body-from-override",
        hs_export::SliderSampleOrigin::ProjectDefault => "body-from-project-default",
        hs_export::SliderSampleOrigin::Mapset => "body-from-mapset",
    })
}

fn resolved_slider_label(sample: &hs_export::ResolvedSliderSample) -> String {
    match sample {
        hs_export::ResolvedSliderSample::Skin => i18n::t("body-skin-default"),
        hs_export::ResolvedSliderSample::Silent { from } => {
            i18n::tf("body-silent-from", &[("from", origin_tag(*from).into())])
        }
        hs_export::ResolvedSliderSample::File {
            path,
            volume_pct,
            from,
        } => {
            let name = path.file_name().map_or_else(
                || path.display().to_string(),
                |n| n.to_string_lossy().into_owned(),
            );
            if *volume_pct < 100 {
                i18n::tf(
                    "body-file-gain-from",
                    &[
                        ("file", name.into()),
                        ("volume", (*volume_pct).into()),
                        ("from", origin_tag(*from).into()),
                    ],
                )
            } else {
                i18n::tf(
                    "body-file-from",
                    &[("file", name.into()), ("from", origin_tag(*from).into())],
                )
            }
        }
    }
}

fn resolved_slider_audition(
    sample: &hs_export::ResolvedSliderSample,
) -> Option<hs_core::SliderSample> {
    match sample {
        hs_export::ResolvedSliderSample::Skin => Some(hs_core::SliderSample::SkinDefault),
        hs_export::ResolvedSliderSample::Silent { .. } => None,
        hs_export::ResolvedSliderSample::File {
            path, volume_pct, ..
        } => Some(hs_core::SliderSample::File {
            path: path.clone(),
            volume: f32::from(*volume_pct) / 100.0,
        }),
    }
}

/// The slider bodies selected on the timeline, with what each has set.
struct Selected<'a> {
    profile: &'a DiffProfile,
    times: Vec<Ms>,
    states: Vec<SliderBodyState>,
    /// What the slider plays in game, when there is only one.
    single_play: Option<&'a hs_export::SliderBodyPlay>,
    /// The sample set of them all, if they share one.
    common_set: Option<SampleSet>,
}

/// Selected slider body (single or batch) section in Difficulty review (D-144, D-147, D-148).
pub(super) fn selected_slider_bodies(
    ui: &mut Ui,
    view: &ProjectView,
    profile: &DiffProfile,
    timeline: &Timeline,
    ready: bool,
    emit: Emit<'_>,
) {
    let times: Vec<Ms> = timeline.slider_bodies.iter().copied().collect();
    if times.is_empty() {
        return;
    }
    let states: Vec<SliderBodyState> = times
        .iter()
        .map(|&t| slider_body_state(profile, t))
        .collect();
    let single_play = (times.len() == 1)
        .then(|| {
            view.layer
                .objects
                .as_ref()
                .and_then(|o| o.slider_plays.get(&times[0]))
        })
        .flatten();
    let common_set = {
        let first = states[0].sample_set;
        states
            .iter()
            .all(|s| s.sample_set == first)
            .then_some(first)
    };
    let title = if times.len() == 1 {
        i18n::tf(
            "body-selected-one",
            &[("time", timecode(f64::from(times[0])).into())],
        )
    } else {
        i18n::tf("body-selected-many", &[("count", times.len().into())])
    };
    let selected = Selected {
        profile,
        times,
        states,
        single_play,
        common_set,
    };
    widgets::section(ui, &title, |ui| {
        ui.add_enabled_ui(ready, |ui| selected.show(ui, view, emit));
    });
}

impl Selected<'_> {
    fn show(&self, ui: &mut Ui, view: &ProjectView, emit: Emit<'_>) {
        let Self {
            profile,
            times,
            states,
            single_play,
            ..
        } = self;
        // What the slider plays now, whether that comes from an override, the project's
        // default, a mapset file or the skin (D-148).
        if let Some(play) = single_play {
            now_playing(ui, play, emit);
        } else if times.len() > 1
            && let Some(objects) = &view.layer.objects
        {
            summary(ui, objects, times);
        }
        self.set_field(ui, emit);
        // Whistle toggle
        let any_whistle = states.iter().any(|s| s.whistle);
        let all_whistle = states.iter().all(|s| s.whistle);
        let map_whistle = single_play.is_some_and(|p| p.whistle);
        self.whistle_field(ui, any_whistle, all_whistle, map_whistle, emit);

        // Slide and whistle sample rows
        for (sound, label, enabled) in [
            (SliderSound::Slide, i18n::t("body-slide-sample"), true),
            (
                SliderSound::Whistle,
                i18n::t("body-whistle-sample-row"),
                any_whistle || map_whistle,
            ),
        ] {
            ui.add_enabled_ui(enabled, |ui| {
                ui.push_id(("selected-slider-sample", sound), |ui| {
                    self.sample_field(ui, sound, &label, enabled, emit);
                });
            });
        }

        if states.iter().any(|s| s.override_index.is_some()) {
            ui.add_space(t::SMALL);
            if ui.button(i18n::t("body-clear-override")).clicked() {
                batch_update_slider_bodies(profile, times, emit, |_, _| None);
            }
        }
    }

    fn set_field(&self, ui: &mut Ui, emit: Emit<'_>) {
        let Self {
            profile,
            times,
            single_play,
            common_set,
            ..
        } = self;
        let common_set = *common_set;
        let set_label = match (common_set, *single_play) {
            (Some(SampleSet::Auto), Some(play)) => {
                i18n::tf("body-auto-set", &[("set", set_name(play.set).into())])
            }
            (Some(set), _) => set_name(set).to_owned(),
            (None, _) => i18n::t("body-mixed"),
        };
        let mut next_set = common_set;
        widgets::field(ui, &i18n::t("body-sample-set"), |ui| {
            ComboBox::from_id_salt("slider-body-set")
                .selected_text(set_label)
                .width(ui.available_width() - 8.0)
                .show_ui(ui, |ui| {
                    for set in [
                        SampleSet::Auto,
                        SampleSet::Normal,
                        SampleSet::Soft,
                        SampleSet::Drum,
                    ] {
                        ui.selectable_value(&mut next_set, Some(set), set_name(set));
                    }
                });
        });
        if next_set != common_set
            && let Some(set) = next_set
        {
            batch_update_slider_bodies(profile, times, emit, |slider_time, st| {
                Some(Override::SliderBody {
                    slider_time,
                    sample_set: set,
                    whistle: st.whistle,
                    slide: st.slide,
                    whistle_sample: st.whistle_sample,
                })
            });
        }
    }

    fn whistle_field(
        &self,
        ui: &mut Ui,
        any_whistle: bool,
        all_whistle: bool,
        map_whistle: bool,
        emit: Emit<'_>,
    ) {
        let Self { profile, times, .. } = self;
        let mut whistle = all_whistle;
        widgets::field(ui, &i18n::t("body-whistle"), |ui| {
            let label = i18n::t(if any_whistle && !all_whistle {
                "body-play-whistle-mixed"
            } else if !all_whistle && map_whistle {
                "body-play-whistle-in-osu"
            } else {
                "body-play-whistle-check"
            });
            if ui.checkbox(&mut whistle, label).changed() {
                batch_update_slider_bodies(profile, times, emit, |slider_time, st| {
                    Some(Override::SliderBody {
                        slider_time,
                        sample_set: st.sample_set,
                        whistle,
                        slide: st.slide,
                        whistle_sample: st.whistle_sample,
                    })
                });
            }
        });
    }

    /// The slide or whistle sample: what it is, and a row to change it. A sample dropped
    /// from the Browser lands here too.
    fn sample_field(
        &self,
        ui: &mut Ui,
        sound: SliderSound,
        label: &str,
        enabled: bool,
        emit: Emit<'_>,
    ) {
        let Self {
            states,
            single_play,
            ..
        } = self;
        let first = match sound {
            SliderSound::Whistle => &states[0].whistle_sample,
            _ => &states[0].slide,
        };
        let uniform = states.iter().all(|s| {
            let cur = match sound {
                SliderSound::Whistle => &s.whistle_sample,
                _ => &s.slide,
            };
            cur == first
        });
        let mode = if !uniform {
            BodySampleMode::Mixed
        } else {
            match first {
                None => BodySampleMode::ProjectDefault,
                Some(SliderSample::SkinDefault) => BodySampleMode::SkinDefault,
                Some(SliderSample::Silent) => BodySampleMode::Silent,
                Some(SliderSample::File { .. }) => BodySampleMode::File,
            }
        };
        let mut picked = mode;
        let drop_box = ui
            .group(|ui| {
                widgets::field(ui, label, |ui| {
                    ComboBox::from_id_salt(("body-sample-mode", sound))
                        .selected_text(picked.label())
                        .width(ui.available_width() - 8.0)
                        .show_ui(ui, |ui| {
                            for option in [
                                BodySampleMode::ProjectDefault,
                                BodySampleMode::SkinDefault,
                                BodySampleMode::Silent,
                                BodySampleMode::File,
                            ] {
                                ui.selectable_value(&mut picked, option, option.label());
                            }
                        });
                });
                if picked != mode {
                    match picked {
                        BodySampleMode::Mixed => {}
                        BodySampleMode::ProjectDefault => self.set_sample(sound, None, emit),
                        BodySampleMode::SkinDefault => {
                            self.set_sample(sound, Some(SliderSample::SkinDefault), emit);
                        }
                        BodySampleMode::Silent => {
                            self.set_sample(sound, Some(SliderSample::Silent), emit);
                        }
                        BodySampleMode::File => self.use_file(sound, None, emit),
                    }
                }
                if mode == BodySampleMode::File
                    && let Some(SliderSample::File { path, volume }) = first
                {
                    self.file_controls(ui, sound, path, *volume, emit);
                } else if mode == BodySampleMode::ProjectDefault
                    && let Some(play) = single_play
                {
                    let resolved = match sound {
                        SliderSound::Whistle => play.whistle_sample.as_ref(),
                        _ => Some(&play.slide),
                    };
                    if let Some(sample) = resolved {
                        ui.add(
                            Label::new(t::meta(
                                i18n::tf(
                                    "body-currently",
                                    &[("sample", resolved_slider_label(sample).into())],
                                ),
                                t::DIM,
                            ))
                            .truncate(),
                        );
                    }
                }
            })
            .response;
        // Browser sample drop directly onto this Slide or Whistle row.
        if enabled
            && let Some(item) = drop_box.dnd_hover_payload::<DragItem>()
            && matches!(*item, DragItem::Sample(_))
        {
            ui.painter().rect_stroke(
                drop_box.rect,
                t::CONTROL_RADIUS,
                t::stroke(t::ACCENT),
                StrokeKind::Inside,
            );
        }
        if enabled
            && let Some(item) = drop_box.dnd_release_payload::<DragItem>()
            && let DragItem::Sample(path) = item.as_ref()
        {
            self.use_file(sound, Some(path.clone()), emit);
        }
    }

    /// Hear, replace or set the volume of the sample file in use.
    fn file_controls(
        &self,
        ui: &mut Ui,
        sound: SliderSound,
        path: &Path,
        volume: f32,
        emit: Emit<'_>,
    ) {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        ui.horizontal(|ui| {
            if ui
                .button(t::icon(icons::PLAY).size(12.0))
                .on_hover_text(i18n::t("body-play-sample"))
                .clicked()
            {
                emit(Intent::Job(Job::AuditionSliderSample {
                    sample: SliderSample::File {
                        path: path.to_path_buf(),
                        volume,
                    },
                    set: self.common_set.unwrap_or(SampleSet::Soft),
                    sound,
                }));
            }
            ui.add(Label::new(t::meta(&name, t::TEXT)).truncate())
                .on_hover_text(path.display().to_string());
        });
        ui.horizontal(|ui| {
            if ui.button(i18n::t("body-choose")).clicked() {
                self.use_file(sound, None, emit);
            }
            let pct = ((volume * 100.0).round() as u8).clamp(5, 100);
            if let Some(next_pct) = committed(ui, "slider-body-vol", pct, |ui, value| {
                ui.add(
                    DragValue::new(value)
                        .range(5..=100)
                        .suffix("%")
                        .update_while_editing(false),
                )
            }) {
                let volume = f32::from(next_pct) / 100.0;
                let path = path.to_path_buf();
                self.set_sample(sound, Some(SliderSample::File { path, volume }), emit);
            }
        });
    }

    /// Asks the worker to use a sample file, or to ask for one.
    fn use_file(&self, sound: SliderSound, path: Option<PathBuf>, emit: Emit<'_>) {
        emit(Intent::Job(Job::UseSliderBodySample {
            file: self.profile.file.clone(),
            slider_times: self.times.clone(),
            sound,
            path,
        }));
    }

    /// Gives every selected slider this slide or whistle sample; `None` is the project's.
    fn set_sample(&self, sound: SliderSound, sample: Option<SliderSample>, emit: Emit<'_>) {
        batch_update_slider_bodies(self.profile, &self.times, emit, |slider_time, mut st| {
            match sound {
                SliderSound::Whistle => st.whistle_sample = sample.clone(),
                _ => st.slide = sample.clone(),
            }
            Some(Override::SliderBody {
                slider_time,
                sample_set: st.sample_set,
                whistle: st.whistle,
                slide: st.slide,
                whistle_sample: st.whistle_sample,
            })
        });
    }
}

/// What the one selected slider plays, with a button to hear it.
fn now_playing(ui: &mut Ui, play: &hs_export::SliderBodyPlay, emit: Emit<'_>) {
    widgets::field(ui, &i18n::t("channel-plays"), |ui| {
        ui.vertical(|ui| {
            ui.horizontal(|ui| {
                if let Some(sample) = resolved_slider_audition(&play.slide)
                    && ui
                        .small_button(t::icon(icons::PLAY).size(11.0))
                        .on_hover_text(i18n::t("body-play-slide"))
                        .clicked()
                {
                    emit(Intent::Job(Job::AuditionSliderSample {
                        sample,
                        set: play.set,
                        sound: SliderSound::Slide,
                    }));
                }
                let text = i18n::tf(
                    "body-set-sample",
                    &[
                        ("set", set_name(play.set).into()),
                        ("sample", resolved_slider_label(&play.slide).into()),
                    ],
                );
                let lbl = ui.add(Label::new(t::meta(text, t::TEXT)).truncate());
                if let hs_export::ResolvedSliderSample::File { path, .. } = &play.slide {
                    lbl.on_hover_text(path.display().to_string());
                }
            });
            if let Some(whistle) = &play.whistle_sample {
                ui.horizontal(|ui| {
                    if let Some(sample) = resolved_slider_audition(whistle)
                        && ui
                            .small_button(t::icon(icons::PLAY).size(11.0))
                            .on_hover_text(i18n::t("body-play-whistle"))
                            .clicked()
                    {
                        emit(Intent::Job(Job::AuditionSliderSample {
                            sample,
                            set: play.set,
                            sound: SliderSound::Whistle,
                        }));
                    }
                    let text = i18n::tf(
                        "body-whistle-sample",
                        &[("sample", resolved_slider_label(whistle).into())],
                    );
                    let lbl = ui.add(Label::new(t::meta(text, t::TICK_HIT)).truncate());
                    if let hs_export::ResolvedSliderSample::File { path, .. } = whistle {
                        lbl.on_hover_text(path.display().to_string());
                    }
                });
            }
        });
    });
}

/// How many of the selected sliders play a custom sample, nothing, or a whistle.
fn summary(ui: &mut Ui, objects: &Objects, times: &[Ms]) {
    let mut custom = 0usize;
    let mut silent = 0usize;
    let mut whistles = 0usize;
    for &t in times {
        if let Some(play) = objects.slider_plays.get(&t) {
            if matches!(play.slide, hs_export::ResolvedSliderSample::File { .. })
                || matches!(
                    play.whistle_sample,
                    Some(hs_export::ResolvedSliderSample::File { .. })
                )
            {
                custom += 1;
            } else if matches!(play.slide, hs_export::ResolvedSliderSample::Silent { .. }) {
                silent += 1;
            }
            if play.whistle {
                whistles += 1;
            }
        }
    }
    let mut summary = Vec::new();
    for (count, key) in [
        (custom, "body-count-custom"),
        (silent, "body-count-silent"),
        (whistles, "body-count-whistle"),
    ] {
        if count > 0 {
            summary.push(i18n::tf(key, &[("count", count.into())]));
        }
    }
    let text = if summary.is_empty() {
        i18n::t("body-skin-default")
    } else {
        summary.join(" · ")
    };
    widgets::field(ui, &i18n::t("channel-plays"), |ui| {
        ui.label(t::meta(text, t::MUTED));
    });
}
