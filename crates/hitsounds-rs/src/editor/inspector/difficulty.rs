//! The rules of one difficulty: export, match leniency, empty objects and slider ticks.

use super::{committed, text_field};
use crate::editor::{
    channel_rack::{SETS, set_name},
    timeline::edit,
};
use crate::{
    i18n, theme as t,
    views::Emit,
    widgets::{self, Segment},
    worker::ProjectView,
};
use eframe::egui::{self, Button, ComboBox, DragValue, Ui};
use hs_core::{DiffProfile, DiffProps, Edit, HitKind, TickPolicy};
use osu_format::SampleSet;

pub(super) fn diff_settings(
    ui: &mut Ui,
    view: &ProjectView,
    profile: &DiffProfile,
    emit: Emit<'_>,
) {
    ui.push_id(&profile.file, |ui| {
        let original = DiffProps::from(profile);
        let mut props = original.clone();

        widgets::field(ui, &i18n::t("rules-export"), |ui| {
            ui.checkbox(&mut props.enabled, i18n::t("rules-include"));
        });

        widgets::field(ui, &i18n::t("rules-match-within"), |ui| {
            if let Some(value) = committed(ui, "leniency", props.match_leniency_ms, |ui, value| {
                ui.add(
                    DragValue::new(value)
                        .range(0.0..=250.0)
                        .suffix(" ms")
                        .speed(0.1)
                        .update_while_editing(false),
                )
            }) {
                props.match_leniency_ms = value;
            }
        });
        widgets::help(ui, &i18n::t("rules-match-within-help"));

        widgets::field(ui, &i18n::t("rules-empty-objects"), |ui| {
            let fallback =
                crate::export_view::fallback_label(&view.project, props.fallback, || {
                    i18n::t("rules-project-fallback")
                });
            ComboBox::from_id_salt("diff-fallback")
                .selected_text(fallback)
                .width(ui.available_width() - 8.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut props.fallback,
                        hs_core::FallbackTarget::None,
                        i18n::t("rules-project-fallback"),
                    );
                    // D-202: the per-difficulty choice mirrors Project settings.
                    ui.selectable_value(
                        &mut props.fallback,
                        hs_core::FallbackTarget::DefaultHitnormal,
                        i18n::t("project-default-hitnormal"),
                    );
                    let mut samples = view.project.channels.iter().filter(|c| !c.is_instrument());
                    if let Some(first) = samples.next() {
                        ui.separator();
                        for channel in std::iter::once(first).chain(samples) {
                            ui.selectable_value(
                                &mut props.fallback,
                                hs_core::FallbackTarget::Channel(channel.id),
                                &channel.name,
                            );
                        }
                    }
                });
        });
        widgets::help(ui, &i18n::t("rules-empty-objects-help"));

        widgets::field(ui, &i18n::t("rules-slider-ticks"), |ui| {
            let words = [
                (
                    i18n::t("rules-ticks-leave"),
                    i18n::t("rules-ticks-leave-hint"),
                ),
                (
                    i18n::t("rules-ticks-custom"),
                    i18n::t("rules-ticks-custom-hint"),
                ),
            ];
            let picked = widgets::segmented(
                ui,
                props.tick_policy,
                &[
                    Segment {
                        value: TickPolicy::Ignore,
                        icon: "",
                        label: &words[0].0,
                        hint: &words[0].1,
                        shortcut: "",
                        enabled: true,
                    },
                    Segment {
                        value: TickPolicy::Render,
                        icon: "",
                        label: &words[1].0,
                        hint: &words[1].1,
                        shortcut: "",
                        enabled: true,
                    },
                ],
                true,
            );
            if let Some(policy) = picked {
                props.tick_policy = policy;
            }
        });

        widgets::field(ui, &i18n::t("rules-slider-ends"), |ui| {
            let mut mute = props.slider_end_mute.is_some();
            if ui.checkbox(&mut mute, i18n::t("rules-mute-ends")).changed() {
                props.slider_end_mute = mute.then(Default::default);
            }
        });
        if let Some(rule) = &mut props.slider_end_mute {
            egui::Frame::new()
                .fill(t::STAGE)
                .stroke(t::stroke(t::EDGE))
                .corner_radius(t::CONTROL_RADIUS)
                .inner_margin(t::GAP)
                .show(ui, |ui| {
                    widgets::help(ui, &i18n::t("rules-mute-ends-help"));
                    widgets::field(ui, &i18n::t("rules-shortest-slider"), |ui| {
                        if let Some(value) =
                            committed(ui, "min-length", rule.min_length_beats, |ui, value| {
                                ui.add(
                                    DragValue::new(value)
                                        .range(0.0..=256.0)
                                        .speed(0.1)
                                        .suffix(i18n::t("rules-beats-suffix"))
                                        .update_while_editing(false),
                                )
                            })
                        {
                            rule.min_length_beats = value;
                        }
                    });
                    widgets::field(ui, &i18n::t("rules-spinners"), |ui| {
                        ui.checkbox(&mut rule.spinner_ends, i18n::t("rules-mute-spinners"));
                    });
                    let priority = rule
                        .divisors
                        .iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(", ");
                    if let Some(text) = text_field(
                        ui,
                        "snaps-to-test",
                        &i18n::t("rules-snaps-to-test"),
                        &priority,
                    ) {
                        let parsed: Option<Vec<u32>> = text
                            .split(',')
                            .map(|part| part.trim().parse::<u32>().ok().filter(|d| *d > 0))
                            .collect();
                        if let Some(divisors) = parsed {
                            ui.data_mut(|d| d.remove::<bool>(ui.id().with("bad-divisors")));
                            let mut seen = std::collections::BTreeSet::new();
                            rule.divisors = divisors
                                .into_iter()
                                .filter(|divisor| seen.insert(*divisor))
                                .collect();
                        } else {
                            ui.data_mut(|d| d.insert_temp(ui.id().with("bad-divisors"), true));
                        }
                    }
                    if ui.data(|d| d.get_temp::<bool>(ui.id().with("bad-divisors"))) == Some(true) {
                        ui.colored_label(t::WARNING, i18n::t("rules-snaps-invalid"));
                    }
                    widgets::help(ui, &i18n::t("rules-snaps-help"));
                    widgets::field(ui, &i18n::t("rules-mute-on"), |ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        for &divisor in &rule.divisors {
                            let selected = rule.muted.contains(&divisor);
                            if ui
                                .add(Button::selectable(selected, format!("1/{divisor}")))
                                .clicked()
                            {
                                if selected {
                                    rule.muted.retain(|&value| value != divisor);
                                } else {
                                    rule.muted.push(divisor);
                                }
                            }
                        }
                    });
                    widgets::field(ui, &i18n::t("rules-muted-set"), |ui| {
                        ComboBox::from_id_salt("muted-set")
                            .selected_text(set_name(rule.sample_set))
                            .show_ui(ui, |ui| {
                                for set in std::iter::once(SampleSet::Auto).chain(SETS) {
                                    ui.selectable_value(&mut rule.sample_set, set, set_name(set));
                                }
                            });
                    });
                    widgets::field(ui, &i18n::t("rules-muted-index"), |ui| {
                        let mut use_index = rule.index.is_some();
                        if ui
                            .checkbox(&mut use_index, i18n::t("rules-set-index"))
                            .changed()
                        {
                            rule.index = use_index.then_some(0);
                        }
                        if let Some(index) = rule.index
                            && let Some(value) = committed(ui, "muted-index", index, |ui, value| {
                                ui.add(
                                    DragValue::new(value)
                                        .range(0..=i32::MAX as u32)
                                        .update_while_editing(false),
                                )
                            })
                        {
                            rule.index = Some(value);
                        }
                    });
                    widgets::field(ui, &i18n::t("rules-muted-volume"), |ui| {
                        if let Some(value) =
                            committed(ui, "muted-volume", rule.volume, |ui, value| {
                                ui.add(
                                    DragValue::new(value)
                                        .range(5..=100)
                                        .suffix("%")
                                        .update_while_editing(false),
                                )
                            })
                        {
                            rule.volume = value;
                        }
                    });
                    let muted = view.layer.objects.as_ref().map_or(0, |o| {
                        o.edges
                            .iter()
                            .filter(|&&state| state == HitKind::Muted)
                            .count()
                    });
                    ui.label(t::meta(
                        i18n::tf("rules-ends-muted-now", &[("count", muted.into())]),
                        t::MUTED_HIT,
                    ));
                });
        }
        if props != original {
            edit(
                emit,
                Edit::SetDiff {
                    file: profile.file.clone(),
                    props,
                },
            );
        }
    });
}
