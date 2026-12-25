//! The Channel settings tab: name, colour, sample, slot and stacking.

use super::{committed, instrument_settings::instrument_sound, shaping, text_field};
use crate::editor::{
    EditorAction,
    channel_rack::{sample_name, slot_file, slot_matrix},
    timeline::edit,
};
use crate::{
    app::Intent,
    i18n, theme as t,
    views::Emit,
    widgets::{self, Segment},
    worker::{Job, ProjectView, SoundFonts},
};
use eframe::egui::{self, Button, Color32, Label, RichText, Sense, Slider, StrokeKind, Ui, vec2};
use egui_phosphor::regular as icons;
use hs_core::{Channel, ChannelProps, Edit, SampleSource, Stacked};

const SWATCHES: [&str; 10] = [
    "#ED8B8F", "#F2BD76", "#E8DC7A", "#79D6A6", "#9ED4D8", "#7FB9F8", "#A6A8F5", "#C4A1F2",
    "#E7A8D5", "#B8B8BE",
];

#[allow(clippy::too_many_arguments)] // Frame inputs are passed flat, as in the other views.
pub(super) fn channel_settings(
    ui: &mut Ui,
    view: &ProjectView,
    soundfonts: &SoundFonts,
    library: Option<&hs_session::library_folders::Libraries>,
    channel: &Channel,
    level_open: bool,
    emit: Emit<'_>,
) {
    ui.push_id(channel.id, |ui| {
        let original = ChannelProps::from(channel);
        let mut props = original.clone();
        let colour = t::channel_color(&channel.color);
        ui.horizontal(|ui| {
            let (swatch, _) = ui.allocate_exact_size(vec2(6.0, 20.0), Sense::hover());
            ui.painter().rect_filled(swatch, 2, colour);
            ui.add(Label::new(t::display(&channel.name, 16.0)).truncate());
        });

        if channel.is_instrument() {
            instrument_sound(ui, view, soundfonts, library, channel, &mut props, emit);
        } else {
            sample_section(ui, view, channel, &mut props, emit);
        }

        widgets::section(ui, &i18n::t("channel-hitsound-in-osu"), |ui| {
            slot_matrix(ui, &view.project.channels, channel, emit);
            ui.add_space(2.0);
            widgets::help(
                ui,
                &i18n::tf(
                    "channel-exports-as",
                    &[(
                        "file",
                        slot_file(channel.sample_set, channel.hitsound).into(),
                    )],
                ),
            );
        });

        stacked_section(ui, view, channel, &mut props);

        widgets::section(ui, &i18n::t("channel-level"), |ui| {
            widgets::field(ui, &i18n::t("channel-volume"), |ui| {
                let percent = (props.volume * 100.0).round() as u32;
                if let Some(value) = committed(ui, "volume", percent, |ui, value| {
                    widgets::fill_percent_slider(ui);
                    ui.add(Slider::new(value, 0..=100).suffix("%"))
                }) {
                    props.volume = value as f32 / 100.0;
                }
            });
            level_curve(ui, view, channel, level_open, emit);
            widgets::field(ui, &i18n::t("channel-listening"), |ui| {
                let mut muted = channel.muted;
                let mut solo = channel.solo;
                let mute = ui.add(Button::selectable(muted, i18n::t("channel-mute")));
                if mute.clicked() {
                    muted = !muted;
                }
                let solo_button = ui.add(Button::selectable(solo, i18n::t("channel-solo")));
                if solo_button.clicked() {
                    solo = !solo;
                }
                if muted != channel.muted || solo != channel.solo {
                    edit(
                        emit,
                        Edit::SetMonitor {
                            id: channel.id,
                            muted,
                            solo,
                        },
                    );
                }
            });
            widgets::help(ui, &i18n::t("channel-listening-help"));
        });

        widgets::section(ui, &i18n::t("channel-appearance"), |ui| {
            if let Some(name) =
                text_field(ui, "channel-name", &i18n::t("channel-name"), &channel.name)
            {
                let name = name.trim();
                if !name.is_empty() {
                    props.name = name.into();
                }
            }
            widgets::field(ui, &i18n::t("channel-colour"), |ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for hex in SWATCHES {
                    let (rect, response) = ui.allocate_exact_size(vec2(16.0, 16.0), Sense::click());
                    let swatch = t::channel_color(hex);
                    ui.painter().rect_filled(rect, 3, swatch);
                    if props.color.eq_ignore_ascii_case(hex) {
                        ui.painter().rect_stroke(
                            rect.expand(1.5),
                            4,
                            t::stroke(t::TEXT),
                            StrokeKind::Outside,
                        );
                    } else if response.hovered() {
                        ui.painter().rect_stroke(
                            rect.expand(1.5),
                            4,
                            t::stroke(t::EDGE_STRONG),
                            StrokeKind::Outside,
                        );
                    }
                    if response.clicked() {
                        props.color = hex.into();
                    }
                }
                ui.add_space(3.0);
                custom_colour(ui, &mut props);
            });
        });

        if props != original {
            edit(
                emit,
                Edit::SetChannel {
                    id: channel.id,
                    props,
                },
            );
        }
        ui.add_space(t::GAP);
        let delete = ui.button((
            t::icon(icons::TRASH).size(13.0).color(t::ERROR),
            RichText::new(i18n::t("channel-delete")).color(t::ERROR),
        ));
        if widgets::describe(delete, &i18n::t("channel-delete-hint"), "").clicked() {
            edit(emit, Edit::RemoveChannel { id: channel.id });
        }
    });
}

/// *Volume over time* (D-179): the button that puts the channel's level curve on the
/// Volume lane, and once it has a curve, what it costs in custom indices.
fn level_curve(ui: &mut Ui, view: &ProjectView, channel: &Channel, open: bool, emit: Emit<'_>) {
    // Its own wrapping row: a translated label must never widen the panel.
    ui.horizontal_wrapped(|ui| {
        let label = if open {
            i18n::t("channel-level-curve-hide")
        } else if channel.level.is_empty() {
            i18n::t("channel-level-curve-add")
        } else {
            i18n::t("channel-level-curve-edit")
        };
        let button = ui.add(Button::selectable(
            open,
            (t::icon(icons::CHART_LINE).size(13.0), label),
        ));
        if widgets::describe(button, &i18n::t("channel-level-curve-hint"), "").clicked() {
            emit(Intent::Editor(EditorAction::EditLevel(
                (!open).then_some(channel.id),
            )));
        }
        if !channel.level.is_empty() {
            let remove = ui.add(Button::new(t::icon(icons::TRASH).size(13.0)));
            if widgets::describe(remove, &i18n::t("channel-level-curve-remove"), "").clicked() {
                edit(
                    emit,
                    Edit::SetLevel {
                        channel: channel.id,
                        points: Vec::new(),
                    },
                );
            }
        }
    });
    if channel.level.is_empty() {
        if open {
            widgets::help(ui, &i18n::t("channel-level-curve-help"));
        }
        return;
    }
    // The cost the user chose to see (D-179), as the change the curve makes (D-188).
    let text = match view.level_costs.get(&channel.id) {
        Some(&(with, without)) => index_cost(without, with),
        None => i18n::t("channel-level-curve-help"),
    };
    widgets::help(ui, &text);
}

/// What a choice does to the custom index count, `from` without it `to` with it, as a
/// short change: `+3 custom indices (4 → 7)` (D-188).
pub(in crate::editor) fn index_cost(from: usize, to: usize) -> String {
    let (change, count) = match to.cmp(&from) {
        std::cmp::Ordering::Greater => ("more", to - from),
        std::cmp::Ordering::Less => ("fewer", from - to),
        std::cmp::Ordering::Equal => ("same", 0),
    };
    i18n::tf(
        "channel-index-cost",
        &[
            ("change", change.into()),
            ("count", count.into()),
            ("from", from.into()),
            ("to", to.into()),
        ],
    )
}

/// *On shared hits* (D-178): what the channel does where a higher channel plays too.
/// The top channel has nothing above it, so its choice is shown but can't be changed
/// (D-188); *Mix in* shows what it costs in custom indices.
fn stacked_section(ui: &mut Ui, view: &ProjectView, channel: &Channel, props: &mut ChannelProps) {
    let top = view
        .project
        .channels
        .first()
        .is_some_and(|c| c.id == channel.id);
    widgets::section(ui, &i18n::t("channel-when-stacked"), |ui| {
        let words: Vec<(String, String)> = [
            ("channel-stacked-keep", "channel-stacked-keep-hint"),
            ("channel-stacked-drop", "channel-stacked-drop-hint"),
            ("channel-stacked-mix", "channel-stacked-mix-hint"),
        ]
        .iter()
        .map(|(label, hint)| (i18n::t(label), i18n::t(hint)))
        .collect();
        let segments: Vec<Segment<'_, Stacked>> = Stacked::ALL
            .iter()
            .zip(&words)
            .map(|(&rule, (label, hint))| Segment {
                value: rule,
                icon: "",
                label,
                hint,
                shortcut: "",
                enabled: !top,
            })
            .collect();
        if let Some(rule) = widgets::segmented(
            ui,
            props.stacked,
            &segments,
            widgets::SegmentFit::IconAndLabel,
        ) {
            props.stacked = rule;
        }
        ui.add_space(2.0);
        if top {
            widgets::help(ui, &i18n::t("channel-stacked-top"));
            return;
        }
        if props.stacked == Stacked::Mix
            && channel.stacked == Stacked::Mix
            && let Some(&(with, keep)) = view.stacked_costs.get(&channel.id)
        {
            widgets::help(ui, &index_cost(keep, with));
        }
        let help = match props.stacked {
            Stacked::Keep => "channel-stacked-keep-help",
            Stacked::Drop => "channel-stacked-drop-help",
            Stacked::Mix => "channel-stacked-mix-help",
        };
        widgets::help(
            ui,
            &i18n::tf(
                help,
                &[(
                    "file",
                    slot_file(channel.sample_set, channel.hitsound).into(),
                )],
            ),
        );
    });
}

fn sample_section(
    ui: &mut Ui,
    view: &ProjectView,
    channel: &Channel,
    props: &mut ChannelProps,
    emit: Emit<'_>,
) {
    widgets::section(ui, &i18n::t("channel-sample"), |ui| {
        widgets::field(ui, &i18n::t("channel-plays"), |ui| {
            ui.add(Label::new(sample_name(&channel.sample)).truncate())
                .on_hover_text(match &channel.sample {
                    SampleSource::SkinDefault => i18n::t("channel-skin-sample-hint"),
                    SampleSource::File { path } => path.display().to_string(),
                });
        });
        ui.horizontal_wrapped(|ui| {
            let preview = ui.button((t::icon(icons::PLAY).size(13.0), i18n::t("channel-preview")));
            if widgets::describe(preview, &i18n::t("channel-preview-hint"), "").clicked() {
                emit(Intent::Job(Job::AuditionChannel(channel.id)));
            }
            let browse = ui.button(i18n::t("channel-choose-file"));
            if widgets::describe(browse, &i18n::t("channel-choose-file-hint"), "").clicked() {
                emit(Intent::Job(Job::UseSample {
                    channel: Some(channel.id),
                    path: None,
                }));
            }
            if props.sample != SampleSource::SkinDefault {
                let skin = ui.button(i18n::t("channel-use-skin"));
                if widgets::describe(skin, &i18n::t("channel-use-skin-hint"), "").clicked() {
                    props.sample = SampleSource::SkinDefault;
                    // D-203: the old file's trims go with it.
                    props.sample_fx = crate::worker::replaced_sample_fx(props.sample_fx);
                }
            }
        });
        match &channel.sample {
            SampleSource::File { .. } => shaping::sample_shaping(ui, view, channel, props, emit),
            SampleSource::SkinDefault => shaping::file_only_note(ui),
        }
    });
}

fn custom_colour(ui: &mut Ui, props: &mut ChannelProps) {
    let id = ui.id().with("channel-colour");
    let original = t::channel_color(&props.color);
    let mut color = ui.data(|d| d.get_temp::<Color32>(id)).unwrap_or(original);
    let response = egui::color_picker::color_edit_button_srgba(
        ui,
        &mut color,
        egui::color_picker::Alpha::Opaque,
    );
    widgets::describe(response, &i18n::t("channel-pick-colour"), "");
    if ui.input(|i| i.pointer.any_down()) {
        ui.data_mut(|d| d.insert_temp(id, color));
    } else {
        ui.data_mut(|d| d.remove::<Color32>(id));
        if color != original {
            props.color = format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b());
        }
    }
}
