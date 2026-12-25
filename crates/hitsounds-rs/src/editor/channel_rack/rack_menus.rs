//! The rack's menus: adding a channel, a channel's own menu, its sample, kit or SoundFont,
//! and an object's.

use super::{ChannelRack, groups::group_items, slider_menu::slider_body_menu_items};
use crate::editor::{
    EditorAction, Panel, preset_picker::PresetFor, ruler::timecode, template_menu::template_items,
    timeline::edit,
};
use crate::{
    app::Intent,
    i18n, theme as t,
    views::Emit,
    widgets,
    worker::{Job, ProjectView, SoundFonts},
};
use eframe::egui::{self, Button, Ui};
use hs_core::{Channel, ChannelId, ChannelProps, Edit, Override, SampleSource, Target, TimeRange};

/// What *Add channel* offers: a sample channel, a template's channels (D-216), or an
/// instrument from a library kit, a kit folder or a SoundFont preset (D-115).
pub(super) fn add_channel_items(
    ui: &mut Ui,
    rack: &ChannelRack,
    view: &ProjectView,
    emit: Emit<'_>,
) {
    ui.set_min_width(t::MENU_WIDTH - 40.0);
    if ui.button(i18n::t("rail-sample-channel")).clicked() {
        emit(Intent::Job(Job::AddChannel));
        ui.close();
    }
    // The starter drum kit is one of these (D-155, D-216).
    ui.menu_button(i18n::t("template-from"), |ui| {
        template_items(ui, &rack.templates, view, emit);
    });
    kit_menu(
        ui,
        rack.library.as_deref(),
        None,
        &i18n::t("rail-instrument-from-kit"),
        emit,
    );
    soundfont_menu(
        ui,
        &rack.soundfonts,
        PresetFor::Channel(None),
        &i18n::t("rail-instrument-from-soundfont"),
        emit,
    );
}

/// A menu of the library's keysound kits (D-99), then *Choose folder…*. Picking one
/// uses it on `channel`, or on a new instrument channel when that's `None`.
pub(in crate::editor) fn kit_menu(
    ui: &mut Ui,
    library: Option<&hs_session::library_folders::Libraries>,
    channel: Option<ChannelId>,
    label: &str,
    emit: Emit<'_>,
) {
    kit_menu_with(ui, library, label, emit, |path| {
        Some(Intent::Job(Job::UseKit { channel, path }))
    });
}

/// The kit menu with its own action: `pick` turns a kit folder, or `None` for
/// *Choose folder…*, into what to do. *Choose folder…* shows only when `pick(None)`
/// does something.
pub(in crate::editor) fn kit_menu_with(
    ui: &mut Ui,
    library: Option<&hs_session::library_folders::Libraries>,
    label: &str,
    emit: Emit<'_>,
    pick: impl Fn(Option<std::path::PathBuf>) -> Option<Intent>,
) {
    ui.menu_button(label, |ui| {
        ui.set_min_width(t::MENU_WIDTH - 40.0);
        let kits = library_kits(library);
        if kits.is_empty() {
            ui.label(t::muted(i18n::t("rail-no-kits")));
        }
        egui::ScrollArea::vertical()
            .max_height(360.0)
            .show(ui, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                for (path, name, summary) in kits {
                    let button = Button::new(name).right_text(t::meta(summary, t::MUTED));
                    if ui.add(button).clicked() {
                        if let Some(intent) = pick(Some(path)) {
                            emit(intent);
                        }
                        ui.close();
                    }
                }
            });
        if let Some(intent) = pick(None) {
            ui.separator();
            if ui.button(i18n::t("rail-choose-folder")).clicked() {
                emit(intent);
                ui.close();
            }
        }
    });
}

/// Every kit in the library folders as (folder, name, summary), named as the Browser
/// names it: *Piano › Half* for a kit kept in one subfolder (D-114).
pub(in crate::editor) fn library_kits(
    library: Option<&hs_session::library_folders::Libraries>,
) -> Vec<(std::path::PathBuf, String, String)> {
    library
        .into_iter()
        .flatten()
        .flat_map(|folder| {
            folder.kits.iter().map(|kit| {
                let path = crate::editor::browser::kit_path(&folder.root, &kit.path);
                let name = path.file_name().map_or_else(
                    || path.display().to_string(),
                    |n| n.to_string_lossy().into_owned(),
                );
                let name = match &kit.inner {
                    Some(inner) => format!("{name} › {inner}"),
                    None => name,
                };
                (path, name, kit_summary(kit))
            })
        })
        .collect()
}

/// A kit's keys in the user's language, such as *88 keys · A1–C9 · 2 lengths* (D-153).
pub(in crate::editor) fn kit_summary(kit: &hs_session::keysounds::KitFolder) -> String {
    let keys = match &kit.range {
        Some((low, high)) => i18n::tf(
            "kit-keys-range",
            &[
                ("count", kit.keys.into()),
                ("low", low.as_str().into()),
                ("high", high.as_str().into()),
            ],
        ),
        None => i18n::tf("kit-keys", &[("count", kit.keys.into())]),
    };
    if kit.variants > 1 {
        i18n::tf(
            "kit-lengths",
            &[("keys", keys.into()), ("count", kit.variants.into())],
        )
    } else {
        keys
    }
}

/// A menu of the SoundFonts in App settings (D-100), then *Add SoundFont…*. Picking
/// one opens the searchable preset picker for `target` (D-116); adding one opens it
/// once the file is in the list.
pub(in crate::editor) fn soundfont_menu(
    ui: &mut Ui,
    soundfonts: &SoundFonts,
    target: PresetFor,
    label: &str,
    emit: Emit<'_>,
) {
    ui.menu_button(label, |ui| {
        ui.set_min_width(t::MENU_WIDTH - 40.0);
        if soundfonts.is_empty() {
            ui.label(t::muted(i18n::t("rail-no-soundfonts")));
        }
        for (index, (path, presets)) in soundfonts.iter().enumerate() {
            let name = path.file_stem().map_or_else(
                || path.display().to_string(),
                |stem| stem.to_string_lossy().into_owned(),
            );
            match presets {
                Ok(presets) => {
                    let button = Button::new(name).right_text(t::meta(
                        i18n::tf("rail-presets", &[("count", presets.len().into())]),
                        t::MUTED,
                    ));
                    if ui.add(button).clicked() {
                        emit(Intent::Editor(EditorAction::PickPreset(index, target)));
                        ui.close();
                    }
                }
                Err(error) => {
                    ui.add_enabled(false, Button::new(name))
                        .on_disabled_hover_text(error);
                }
            }
        }
        ui.separator();
        if ui.button(i18n::t("rail-add-soundfont")).clicked() {
            emit(Intent::Job(Job::AddSoundFont(Some(target))));
            ui.close();
        }
    });
}

/// The channel menu's items for a sample channel's file.
fn sample_items(ui: &mut Ui, channel: &Channel, emit: Emit<'_>) {
    if ui.button(i18n::t("rail-preview-sample")).clicked() {
        emit(Intent::Job(Job::AuditionChannel(channel.id)));
        ui.close();
    }
    if ui.button(i18n::t("rail-choose-sample")).clicked() {
        emit(Intent::Job(Job::UseSample {
            channel: Some(channel.id),
            path: None,
        }));
        ui.close();
    }
    // D-189: a load trims silence; a sound whose quiet start or tail was wanted can be
    // chosen again and kept whole.
    if widgets::describe(
        ui.button(i18n::t("rail-choose-sample-whole")),
        &i18n::t("rail-choose-sample-whole-hint"),
        "",
    )
    .clicked()
    {
        emit(Intent::Job(Job::UseSampleWhole(channel.id)));
        ui.close();
    }
    if channel.sample != SampleSource::SkinDefault
        && ui.button(i18n::t("rail-use-skin-sample")).clicked()
    {
        let mut props = ChannelProps::from(channel);
        props.sample = SampleSource::SkinDefault;
        props.sample_fx = crate::worker::replaced_sample_fx(props.sample_fx);
        edit(
            emit,
            Edit::SetChannel {
                id: channel.id,
                props,
            },
        );
        ui.close();
    }
}

pub(super) fn channel_menu(
    ui: &mut Ui,
    view: &ProjectView,
    row: usize,
    range: Option<TimeRange>,
    library: Option<&hs_session::library_folders::Libraries>,
    emit: Emit<'_>,
) {
    let channel = &view.project.channels[row];
    ui.set_min_width(t::MENU_WIDTH - 40.0);
    ui.spacing_mut().item_spacing.y = 0.0;
    if ui
        .add(Button::new(Panel::Channel.label()).shortcut_text(Panel::Channel.shortcut()))
        .clicked()
    {
        emit(Intent::Editor(EditorAction::Show(Panel::Channel)));
        emit(Intent::SelectChannel(channel.id));
        ui.close();
    }
    if ui.button(i18n::t("rail-rename")).clicked() {
        emit(Intent::Editor(EditorAction::Rename(channel.id)));
        ui.close();
    }
    ui.separator();
    if channel.is_instrument() {
        if ui
            .add(Button::new(i18n::t("rail-open-piano")).shortcut_text(Panel::Piano.shortcut()))
            .clicked()
        {
            let at = range.map_or(0, |range| range.start);
            emit(Intent::Editor(EditorAction::OpenPiano(channel.id, at)));
            ui.close();
        }
        kit_menu(ui, library, Some(channel.id), &i18n::t("channel-kit"), emit);
    } else {
        sample_items(ui, channel, emit);
    }
    ui.separator();
    for (target, label) in [
        (row.checked_sub(1), "rail-move-up"),
        (
            (row + 1 < view.project.channels.len()).then_some(row + 1),
            "rail-move-down",
        ),
    ] {
        if ui
            .add_enabled(target.is_some(), Button::new(i18n::t(label)))
            .clicked()
            && let Some(to) = target
        {
            edit(emit, Edit::MoveChannel { id: channel.id, to });
            ui.close();
        }
    }
    group_items(ui, &view.project, channel, emit);
    if let Some(file) = view.layer.file.as_deref() {
        let label = view.project.diff(file).map_or_else(
            || i18n::t("rail-this-difficulty"),
            |diff| diff.label.clone(),
        );
        let args = [("difficulty", label.into())];
        ui.separator();
        ui.menu_button(i18n::tf("rail-mute-in", &args), |ui| {
            ranges(ui, range, |range| {
                add_override(
                    emit,
                    file,
                    Override::MuteChannel {
                        channel: channel.id,
                        range,
                    },
                )
            });
        });
        ui.menu_button(i18n::tf("rail-replace-in", &args), |ui| {
            for target in view
                .project
                .channels
                .iter()
                .filter(|target| target.id != channel.id)
            {
                ui.menu_button(&target.name, |ui| {
                    ranges(ui, range, |range| {
                        add_override(
                            emit,
                            file,
                            Override::ReplaceChannel {
                                from: channel.id,
                                to: target.id,
                                range,
                            },
                        )
                    });
                });
            }
        });
    }
    ui.separator();
    if ui
        .button(egui::RichText::new(i18n::t("channel-delete")).color(t::ERROR))
        .clicked()
    {
        edit(emit, Edit::RemoveChannel { id: channel.id });
        ui.close();
    }
}

fn ranges(ui: &mut Ui, selected: Option<TimeRange>, mut apply: impl FnMut(Option<TimeRange>)) {
    if ui.button(i18n::t("rail-whole-difficulty")).clicked() {
        apply(None);
        ui.close();
    }
    if let Some(range) = selected {
        let label = i18n::tf(
            "rail-selected-range",
            &[
                ("start", timecode(f64::from(range.start)).into()),
                ("end", timecode(f64::from(range.end)).into()),
            ],
        );
        if ui.button(label).clicked() {
            apply(Some(range));
            ui.close();
        }
    }
}

pub fn object_menu(
    ui: &mut Ui,
    view: &ProjectView,
    target: Target,
    channel: Option<ChannelId>,
    emit: Emit<'_>,
) {
    let Some(file) = view.layer.file.as_deref() else {
        return;
    };
    let Some(objects) = &view.layer.objects else {
        return;
    };
    let Some(time) = objects.time(target) else {
        return;
    };
    ui.label(t::meta(timecode(f64::from(time)), t::DIFFICULTY));
    if let Some(channel) = channel
        .and_then(|id| view.project.channel(id))
        .filter(|c| !c.is_instrument())
        && ui
            .button(i18n::tf(
                "rail-add-here",
                &[("channel", channel.name.as_str().into())],
            ))
            .clicked()
    {
        add_hit(emit, file, channel.id, time);
        ui.close();
    }
    let sample_channels: Vec<&Channel> = view
        .project
        .channels
        .iter()
        .filter(|c| !c.is_instrument())
        .collect();
    if !sample_channels.is_empty() {
        ui.menu_button(i18n::t("rail-add-another-here"), |ui| {
            for channel in sample_channels {
                if ui.button(&channel.name).clicked() {
                    add_hit(emit, file, channel.id, time);
                    ui.close();
                }
            }
        });
    }
    if let Target::Edge(index) = target
        && let Some(span) = objects.slider_at_edge(index)
    {
        ui.menu_button(i18n::t("rail-slider-body-sound"), |ui| {
            slider_body_menu_items(ui, view, file, &[span.start], emit);
        });
    }
}

fn add_hit(emit: Emit<'_>, file: &str, channel: ChannelId, time: hs_core::Ms) {
    edit(
        emit,
        Edit::AddEvents {
            diff: Some(file.into()),
            events: vec![(channel, time)],
        },
    );
}

fn add_override(emit: Emit<'_>, file: &str, value: Override) {
    edit(
        emit,
        Edit::AddOverride {
            file: file.into(),
            value,
        },
    );
}
