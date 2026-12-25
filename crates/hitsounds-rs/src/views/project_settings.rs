//! The Project settings dialog: fallbacks, the default hitnormal (D-202), slider sounds
//! (D-142) and the drum stem.

use super::{Emit, app_settings::SettingsTab, path_label};
use crate::{
    app::Intent,
    export_view::addition_only_label,
    i18n, shortcuts, theme as t, widgets,
    worker::{Job, ProjectView, Snapshot},
};
use eframe::egui::{self, Button, Response, Ui};
use egui_phosphor::regular as icons;
use hs_core::{
    Edit,
    project::{AdditionOnlyNormal, ExportSettings},
};

/// Settings that belong to this project file: its mapset, drum stem and fallback.
pub(super) fn project_settings(
    ui: &mut Ui,
    state: &Snapshot,
    project: &ProjectView,
    available: bool,
    separating: bool,
    emit: Emit<'_>,
) {
    widgets::help(ui, &i18n::t("project-these-settings-are-saved-in"));
    widgets::section(ui, &i18n::t("project-project-file"), |ui| {
        path_label(ui, &project.file);
    });
    ui.add_enabled_ui(available, |ui| {
        widgets::section(ui, &i18n::t("project-mapset"), |ui| {
            path_label(ui, &project.project.mapset_dir);
            widgets::help(ui, &i18n::t("project-the-osu-beatmap-folder-hitsounds"));
            ui.horizontal(|ui| {
                if ui
                    .button((
                        t::icon(icons::FOLDER_OPEN),
                        i18n::t("project-change-mapset"),
                    ))
                    .on_hover_text(i18n::t("project-point-this-project-at-another"))
                    .clicked()
                {
                    emit(Intent::Job(Job::ChangeMapset));
                }
                if ui
                    .button((
                        t::icon(icons::ARROWS_CLOCKWISE),
                        i18n::t("project-refresh-now"),
                    ))
                    .clicked()
                {
                    emit(Intent::Job(Job::Refresh { automatic: false }));
                }
            });
        });
        if project.audio_choices.len() > 1 {
            widgets::section(ui, &i18n::t("project-song-audio"), |ui| {
                let current_ref = project.reference_diff.as_deref();
                let current_choice = project
                    .audio_choices
                    .iter()
                    .find(|c| {
                        current_ref
                            .is_some_and(|r| c.diff_files.iter().any(|f| f.eq_ignore_ascii_case(r)))
                    })
                    .or_else(|| project.audio_choices.first());
                let current_label = current_choice.map_or("", |c| c.audio_name.as_str());
                let mut chosen = project.reference_diff.clone();
                let combo = egui::ComboBox::from_id_salt("project-song-audio")
                    .selected_text(current_label)
                    .width(260.0)
                    .show_ui(ui, |ui| {
                        for choice in &project.audio_choices {
                            let label = i18n::tf(
                                "audio-choice-combo-item",
                                &[
                                    ("file", choice.audio_name.as_str().into()),
                                    ("count", choice.diffs.len().into()),
                                ],
                            );
                            let selected = current_ref.is_some_and(|r| {
                                choice.diff_files.iter().any(|f| f.eq_ignore_ascii_case(r))
                            });
                            let item = ui
                                .selectable_label(selected, label)
                                .on_hover_text(choice.diffs.join(", "));
                            if item.clicked() && !selected {
                                chosen = Some(choice.reference_diff.clone());
                            }
                        }
                    });
                if !current_label.is_empty() {
                    combo.response.on_hover_text(current_label);
                }
                if let Some(choice) = current_choice {
                    let shown: Vec<&str> =
                        choice.diffs.iter().take(4).map(String::as_str).collect();
                    let mut names = shown.join(", ");
                    if choice.diffs.len() > 4 {
                        names.push_str(&format!(
                            " {}",
                            i18n::tf(
                                "hsimport-and-more",
                                &[("count", (choice.diffs.len() - 4).into())],
                            )
                        ));
                    }
                    let used = ui.label(t::meta(
                        i18n::tf(
                            "audio-choice-used-by",
                            &[
                                ("count", choice.diffs.len().into()),
                                ("diffs", names.into()),
                            ],
                        ),
                        t::DIM,
                    ));
                    if choice.diffs.len() > 4 {
                        used.on_hover_text(choice.diffs.join(", "));
                    }
                }
                if chosen != project.reference_diff {
                    emit(Intent::Job(Job::Edit(Edit::SetReferenceDiff {
                        file: chosen,
                    })));
                }
                widgets::help(ui, &i18n::t("project-song-audio-help"));
            });
        }
        widgets::section(ui, &i18n::t("project-drum-stem"), |ui| {
            drum_stem(ui, state, project, separating, emit);
        });
        widgets::section(ui, &i18n::t("project-fallback"), |ui| {
            fallback_section(ui, &project.project, emit);
        });
        widgets::section(ui, &i18n::t("project-default-hitnormal"), |ui| {
            default_hitnormal_section(ui, &project.project.export, emit);
        });
        widgets::section(ui, &i18n::t("project-slider-sounds"), |ui| {
            slider_defaults_section(ui, &project.project.export, emit);
        });
    });
}

/// *Fallback* (D-18, D-202): what objects no hit lands on play. A difficulty can pick
/// its own in the Difficulty panel.
fn fallback_section(ui: &mut Ui, project: &hs_core::Project, emit: Emit<'_>) {
    use hs_core::FallbackTarget;
    let mut fallback = project.fallback;
    let current = crate::export_view::fallback_label(project, fallback, || i18n::t("project-none"));
    egui::ComboBox::from_id_salt("default-fallback")
        .selected_text(current)
        .width(220.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut fallback, FallbackTarget::None, i18n::t("project-none"));
            ui.selectable_value(
                &mut fallback,
                FallbackTarget::DefaultHitnormal,
                i18n::t("project-default-hitnormal"),
            );
            // D-202: a fallback plays a sample channel's sound; an instrument has no
            // one sound to play.
            let mut samples = project.channels.iter().filter(|c| !c.is_instrument());
            if let Some(first) = samples.next() {
                ui.separator();
                for channel in std::iter::once(first).chain(samples) {
                    ui.selectable_value(
                        &mut fallback,
                        FallbackTarget::Channel(channel.id),
                        &channel.name,
                    );
                }
            }
        });
    if fallback != project.fallback {
        emit(Intent::Job(Job::Fallback(fallback)));
    }
    widgets::help(ui, &i18n::t("project-plays-on-every-object-that"));
}

/// *Default hitnormal* (D-202): what plays under lone additions, on empty objects when
/// it is the fallback and, when asked, under other hitnormals. A custom file brings its
/// own sample set and volume.
fn default_hitnormal_section(ui: &mut Ui, export: &ExportSettings, emit: Emit<'_>) {
    use hs_core::project::DefaultHitnormalSource;
    use osu_format::SampleSet;
    let current = &export.default_hitnormal;
    let mut next = current.clone();
    let mut choose = false;
    widgets::field(ui, &i18n::t("project-dh-sound"), |ui| {
        let custom = current.file().is_some();
        egui::ComboBox::from_id_salt("addition-only-normal")
            .selected_text(addition_only_label(&current.source))
            .width(220.0)
            .show_ui(ui, |ui| {
                for option in AdditionOnlyNormal::ALL.map(DefaultHitnormalSource::from) {
                    let selected = option == current.source;
                    let label = addition_only_label(&option);
                    if ui.add(Button::selectable(selected, label)).clicked() && !selected {
                        next.source = option;
                    }
                }
                ui.separator();
                let label = i18n::t("project-dh-custom");
                if ui.add(Button::selectable(custom, label)).clicked() && !custom {
                    choose = true;
                }
            });
    });
    if let Some(path) = current.file() {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        let indent = widgets::field_column(ui) + ui.spacing().item_spacing.x;
        ui.horizontal(|ui| {
            ui.add_space(indent);
            let play = t::icon_button(ui, icons::PLAY, &i18n::t("project-dh-preview"));
            if play.clicked() {
                emit(Intent::Job(Job::AuditionDefaultHitnormal));
            }
            if ui.button(i18n::t("project-choose")).clicked() {
                choose = true;
            }
            ui.add(egui::Label::new(t::meta(&name, t::TEXT)).truncate())
                .on_hover_text(path.display().to_string());
        });
        widgets::field(ui, &i18n::t("project-dh-set"), |ui| {
            let words = [
                ("Auto".to_owned(), i18n::t("project-dh-set-auto-hint")),
                (i18n::t("project-normal"), i18n::t("project-normal")),
                (i18n::t("project-soft"), i18n::t("project-soft")),
                (i18n::t("project-drum"), i18n::t("project-drum")),
            ];
            let segments: Vec<widgets::Segment<'_, SampleSet>> = [
                SampleSet::Auto,
                SampleSet::Normal,
                SampleSet::Soft,
                SampleSet::Drum,
            ]
            .into_iter()
            .zip(&words)
            .map(|(set, (label, hint))| widgets::Segment {
                value: set,
                icon: "",
                label,
                hint,
                shortcut: "",
                enabled: true,
            })
            .collect();
            if let Some(set) = widgets::segmented(
                ui,
                current.sample_set,
                &segments,
                widgets::SegmentFit::IconAndLabel,
            ) {
                next.sample_set = set;
            }
        });
        widgets::field(ui, &i18n::t("project-dh-volume"), |ui| {
            let words = [
                (
                    i18n::t("project-dh-volume-match"),
                    i18n::t("project-dh-volume-match-hint"),
                ),
                (
                    i18n::t("project-dh-volume-fixed"),
                    i18n::t("project-dh-volume-fixed-hint"),
                ),
            ];
            let fixed = current.volume.is_some();
            let segments = [false, true].map(|value| {
                let (label, hint) = &words[usize::from(value)];
                widgets::Segment {
                    value,
                    icon: "",
                    label,
                    hint,
                    shortcut: "",
                    enabled: true,
                }
            });
            if let Some(fixed) =
                widgets::segmented(ui, fixed, &segments, widgets::SegmentFit::IconAndLabel)
            {
                next.volume = fixed.then_some(1.0);
            }
            if let Some(volume) = current.volume {
                let pct = (volume * 100.0).round().clamp(5.0, 100.0) as u32;
                if let Some(value) = released(ui, "dh-volume", pct, |ui, value| {
                    ui.add(
                        egui::DragValue::new(value)
                            .range(5..=100)
                            .suffix("%")
                            .update_while_editing(false),
                    )
                }) {
                    next.volume = Some(value as f32 / 100.0);
                }
            }
        });
    }
    if !current.is_silent() {
        ui.checkbox(&mut next.merge_with_hitnormals, i18n::t("project-dh-layer"))
            .on_hover_text(i18n::t("project-dh-layer-hint"));
    }
    widgets::help(ui, &i18n::t("project-dh-help"));
    if choose {
        emit(Intent::Job(Job::ImportDefaultHitnormal(None)));
    } else if next != *current {
        emit(Intent::Job(Job::Edit(Edit::SetExport {
            export: ExportSettings {
                default_hitnormal: next,
                ..export.clone()
            },
        })));
    }
}

/// Runs a value control and gives its value once the user lets go, so one drag is one
/// undo step (D-47), as Channel settings' fields do. The value is held until the
/// worker's edit comes back.
fn released<T: Copy + PartialEq + Send + Sync + 'static>(
    ui: &mut Ui,
    salt: &str,
    original: T,
    control: impl FnOnce(&mut Ui, &mut T) -> Response,
) -> Option<T> {
    let id = ui.id().with(("released", salt));
    let now = ui.input(|input| input.time);
    let held = ui
        .data(|data| data.get_temp::<(T, f64)>(id))
        .filter(|&(value, until)| !(until.is_finite() && (value == original || now > until)));
    let mut value = held.map_or(original, |held| held.0);
    let before = value;
    let response = control(ui, &mut value);
    let (held, commit) = if response.dragged() {
        (Some((value, f64::INFINITY)), None)
    } else if (response.drag_stopped() || value != before) && value != original {
        (Some((value, now + 0.5)), Some(value))
    } else if response.drag_stopped() || value != before {
        (None, None)
    } else {
        (held, None)
    };
    if held.is_some_and(|held| held.1.is_finite()) {
        ui.ctx().request_repaint();
    }
    ui.data_mut(|data| match held {
        Some(held) => data.insert_temp(id, held),
        None => data.remove::<(T, f64)>(id),
    });
    commit
}

/// Default slide, whistle and tick sounds at custom indices (D-142, D-143).
fn slider_defaults_section(ui: &mut Ui, export: &ExportSettings, emit: Emit<'_>) {
    use hs_core::packing::SliderSound;
    use osu_format::SampleSet;

    widgets::help(ui, &i18n::t("project-applies-wherever-a-slider-plays"));
    for (sound, label) in [
        (SliderSound::Slide, i18n::t("project-slider-slide")),
        (SliderSound::Whistle, i18n::t("project-slider-whistle")),
        (SliderSound::Tick, i18n::t("project-slider-tick")),
    ] {
        ui.push_id(("slider-default", sound), |ui| {
            let group = export.slider_samples.for_sound(sound);
            slider_sample_row(ui, &label, sound, None, &group.all, false, export, emit);
            let override_count = [SampleSet::Normal, SampleSet::Soft, SampleSet::Drum]
                .into_iter()
                .filter(|&set| group.get(set).is_some())
                .count();
            let header = if override_count == 0 {
                i18n::t("project-per-sample-set-normal-soft")
            } else {
                i18n::tf(
                    "project-per-sample-set-overridden",
                    &[("count", override_count.into())],
                )
            };
            egui::CollapsingHeader::new(t::meta(header, t::MUTED))
                .id_salt(("per-set", sound))
                .default_open(false)
                .show(ui, |ui| {
                    for (set, set_label) in [
                        (SampleSet::Normal, i18n::t("project-normal")),
                        (SampleSet::Soft, i18n::t("project-soft")),
                        (SampleSet::Drum, i18n::t("project-drum")),
                    ] {
                        ui.push_id(set, |ui| {
                            let current = group.get(set);
                            slider_sample_row(
                                ui,
                                &set_label,
                                sound,
                                Some(set),
                                current.unwrap_or(&group.all),
                                current.is_none(),
                                export,
                                emit,
                            );
                        });
                    }
                });
        });
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DefaultMode {
    SameAsAll,
    SkinDefault,
    Silent,
    File,
}

impl DefaultMode {
    pub(super) fn label(self) -> String {
        i18n::t(match self {
            Self::SameAsAll => "project-same-as-all",
            Self::SkinDefault => "project-skin-default",
            Self::Silent => "project-silent-blank",
            Self::File => "project-custom-file",
        })
    }
}

fn emit_slider_default(
    export: &ExportSettings,
    sound: hs_core::packing::SliderSound,
    set: Option<osu_format::SampleSet>,
    next: Option<hs_core::SliderSample>,
    emit: Emit<'_>,
) {
    let mut updated = export.clone();
    let group = updated.slider_samples.for_sound_mut(sound);
    match set {
        None => {
            group.all = next.unwrap_or(hs_core::SliderSample::SkinDefault);
        }
        Some(s) => group.set(s, next),
    }
    emit(Intent::Job(Job::Edit(Edit::SetExport { export: updated })));
}

#[expect(clippy::too_many_arguments)]
fn slider_sample_row(
    ui: &mut Ui,
    label: &str,
    sound: hs_core::packing::SliderSound,
    set: Option<osu_format::SampleSet>,
    sample: &hs_core::SliderSample,
    same_as_all: bool,
    export: &ExportSettings,
    emit: Emit<'_>,
) {
    let mode = if set.is_some() && same_as_all {
        DefaultMode::SameAsAll
    } else {
        match sample {
            hs_core::SliderSample::SkinDefault => DefaultMode::SkinDefault,
            hs_core::SliderSample::Silent => DefaultMode::Silent,
            hs_core::SliderSample::File { .. } => DefaultMode::File,
        }
    };
    let mut picked = mode;
    widgets::field(ui, label, |ui| {
        egui::ComboBox::from_id_salt(("mode", sound, set))
            .selected_text(picked.label())
            .width(150.0)
            .show_ui(ui, |ui| {
                if set.is_some() {
                    ui.selectable_value(
                        &mut picked,
                        DefaultMode::SameAsAll,
                        DefaultMode::SameAsAll.label(),
                    );
                }
                ui.selectable_value(
                    &mut picked,
                    DefaultMode::SkinDefault,
                    DefaultMode::SkinDefault.label(),
                );
                ui.selectable_value(
                    &mut picked,
                    DefaultMode::Silent,
                    DefaultMode::Silent.label(),
                );
                ui.selectable_value(&mut picked, DefaultMode::File, DefaultMode::File.label());
            });
    });
    if picked != mode {
        match picked {
            DefaultMode::SameAsAll => emit_slider_default(export, sound, set, None, emit),
            DefaultMode::SkinDefault => emit_slider_default(
                export,
                sound,
                set,
                Some(hs_core::SliderSample::SkinDefault),
                emit,
            ),
            DefaultMode::Silent => emit_slider_default(
                export,
                sound,
                set,
                Some(hs_core::SliderSample::Silent),
                emit,
            ),
            DefaultMode::File => emit(Intent::Job(Job::UseSliderDefaultSample {
                sound,
                set,
                path: None,
            })),
        }
    }
    if mode == DefaultMode::File
        && let hs_core::SliderSample::File { path, volume } = sample
    {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        let indent = widgets::field_column(ui) + ui.spacing().item_spacing.x;
        ui.horizontal(|ui| {
            ui.add_space(indent);
            if ui
                .button(t::icon(icons::PLAY).size(12.0))
                .on_hover_text(i18n::t("project-play-sample"))
                .clicked()
            {
                emit(Intent::Job(Job::AuditionSliderSample {
                    sample: sample.clone(),
                    set: set.unwrap_or(osu_format::SampleSet::Soft),
                    sound,
                }));
            }
            ui.add(egui::Label::new(t::meta(&name, t::TEXT)).truncate())
                .on_hover_text(path.display().to_string());
            if ui.button(i18n::t("project-choose")).clicked() {
                emit(Intent::Job(Job::UseSliderDefaultSample {
                    sound,
                    set,
                    path: None,
                }));
            }
            let pct = ((*volume * 100.0).round() as u8).clamp(5, 100);
            let mut next_pct = pct;
            let drag = ui.add(
                egui::DragValue::new(&mut next_pct)
                    .range(5..=100)
                    .suffix("%")
                    .update_while_editing(false),
            );
            if drag.changed() && next_pct != pct {
                emit_slider_default(
                    export,
                    sound,
                    set,
                    Some(hs_core::SliderSample::File {
                        path: path.clone(),
                        volume: f32::from(next_pct) / 100.0,
                    }),
                    emit,
                );
            }
            if ui
                .button(t::icon(icons::X).size(12.0))
                .on_hover_text(if set.is_some() {
                    i18n::t("project-reset-to-same-as-all")
                } else {
                    i18n::t("project-clear-to-skin-default")
                })
                .clicked()
            {
                emit_slider_default(
                    export,
                    sound,
                    set,
                    if set.is_some() {
                        None
                    } else {
                        Some(hs_core::SliderSample::SkinDefault)
                    },
                    emit,
                );
            }
        });
    }
}

/// The project's one stem (D-22, D-34): separated in the app (D-70) or imported.
fn drum_stem(
    ui: &mut Ui,
    state: &Snapshot,
    project: &ProjectView,
    separating: bool,
    emit: Emit<'_>,
) {
    let audio = &project.project.audio;
    match &audio.stem {
        Some(stem) => {
            path_label(ui, stem);
            let origin = if audio.stem_origin.is_some() {
                i18n::t("project-separated-in-hitsounds-rs")
            } else {
                i18n::t("project-imported-file")
            };
            ui.label(t::meta(origin, t::DIM));
            if project.stem_outdated {
                ui.label(t::meta(
                    i18n::t("project-this-stem-no-longer-matches"),
                    t::WARNING,
                ));
            } else if !project.stem_ready && project.active_audio_differs {
                ui.label(t::meta(
                    i18n::tf(
                        "project-stem-inactive-on-diff",
                        &[
                            (
                                "ref",
                                project.reference_audio_name.as_deref().unwrap_or("").into(),
                            ),
                            (
                                "diff",
                                project.active_audio_name.as_deref().unwrap_or("").into(),
                            ),
                        ],
                    ),
                    t::DIM,
                ));
            } else if !project.stem_ready {
                ui.label(t::meta(
                    i18n::t("project-this-stem-could-not-be"),
                    t::WARNING,
                ));
            }
        }
        None => {
            ui.label(t::muted(i18n::t("project-no-drum-stem-yet")));
        }
    }
    widgets::help(ui, &i18n::t("project-a-drum-only-track-with"));
    ui.horizontal_wrapped(|ui| {
        if separating {
            ui.label(t::meta(i18n::t("project-separating"), t::ACCENT));
            if ui
                .button((t::icon(icons::STOP), i18n::t("dialog-cancel")))
                .clicked()
            {
                emit(Intent::CancelSeparation);
            }
        } else {
            let label = if audio.stem_origin.is_some() {
                i18n::t("project-separate-again")
            } else {
                i18n::t("project-separate-from-song")
            };
            let can = state.model_ready && state.runtime_ready;
            let response = if audio.stem.is_none() || project.stem_outdated {
                ui.add_enabled_ui(can, |ui| t::primary(ui, (t::icon(icons::WAVEFORM), label)))
                    .inner
            } else {
                ui.add_enabled(can, Button::new((t::icon(icons::WAVEFORM), label)))
            };
            let why = if !state.runtime_ready {
                shortcuts::t("project-onnx-runtime-onnxruntime-dll-is")
            } else {
                i18n::t("project-choose-the-drums-model-in")
            };
            if response.on_disabled_hover_text(why).clicked() {
                emit(Intent::Job(Job::Separate));
            }
        }
        let label = if audio.stem.is_some() {
            i18n::t("project-replace-with-file")
        } else {
            i18n::t("project-import-file")
        };
        if ui
            .add_enabled(
                !separating,
                Button::new((t::icon(icons::FILE_ARROW_DOWN), label)),
            )
            .clicked()
        {
            emit(Intent::Job(Job::ImportStem));
        }
        if audio.stem.is_some()
            && ui
                .add_enabled(!separating, Button::new(i18n::t("project-remove")))
                .clicked()
        {
            emit(Intent::Job(Job::RemoveStem));
        }
    });
    if state.runtime_ready && !state.model_ready && !separating {
        ui.horizontal_wrapped(|ui| {
            ui.label(t::meta(
                i18n::t("project-separation-needs-the-drums-model"),
                t::DIM,
            ));
            if ui.link(i18n::t("project-set-it-up-in-app")).clicked() {
                emit(Intent::ShowSettings(SettingsTab::Setup));
            }
        });
    }
}
