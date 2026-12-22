//! The App settings dialog and its tabs, except the shortcuts tab (`keybinds`).

use super::{
    Emit,
    dialogs::tab_bar,
    keybinds::{keybinds_section, note_id, stop_capture},
    path_label,
};
use crate::{
    app::Intent,
    i18n::{self, Locale},
    shortcuts, theme as t, widgets,
    worker::{Job, Snapshot},
};
use eframe::egui::{self, Button, Context, Id, Ui};
use egui_phosphor::regular as icons;

/// D-150: the Language picker, pinned above the App settings tabs so it is on every
/// tab. Each language is listed in its own name, and the label keeps the English word
/// beside the translated one, so anyone lost in an unfamiliar language can get back.
pub(super) fn language_picker(ui: &mut Ui, state: &Snapshot, emit: Emit<'_>) {
    let chosen = state
        .settings
        .language
        .as_deref()
        .and_then(Locale::from_tag);
    let system = i18n::tf(
        "language-system-default",
        &[("language", i18n::system_locale().native_name().into())],
    );
    let label = i18n::t("language-label");
    let english = i18n::t_en("language-label");
    let label = if label == english {
        label
    } else {
        format!("{label} · {english}")
    };
    ui.horizontal(|ui| {
        ui.label(t::icon(icons::GLOBE).color(t::MUTED));
        ui.label(t::muted(label));
        let response = egui::ComboBox::from_id_salt("app-language")
            .selected_text(chosen.map_or(system.clone(), |l| l.native_name().to_owned()))
            .show_ui(ui, |ui| {
                if ui
                    .selectable_label(chosen.is_none(), system.as_str())
                    .clicked()
                    // Also clears a tag this build doesn't know, such as a hand edit.
                    && state.settings.language.is_some()
                {
                    ui.data_mut(|d| d.remove::<String>(note_id()));
                    emit(Intent::Job(Job::Language(None)));
                }
                for locale in Locale::ALL {
                    if ui
                        .selectable_label(chosen == Some(locale), locale.native_name())
                        .clicked()
                        && chosen != Some(locale)
                    {
                        // A keybind note is in the old language; drop it.
                        ui.data_mut(|d| d.remove::<String>(note_id()));
                        emit(Intent::Job(Job::Language(Some(locale.tag().to_owned()))));
                    }
                }
            })
            .response;
        widgets::describe(response, &i18n::t("language-hint"), "");
    });
    ui.add_space(t::SMALL);
}

/// The App settings tab bar, kept above the page's scroll area (D-161). Returns the
/// tab to show.
pub(super) fn settings_tab_bar(ui: &mut Ui) -> SettingsTab {
    widgets::help(ui, &i18n::t("settings-these-settings-apply-to-every"));
    ui.add_space(t::SMALL);
    // D-161: four tabs instead of one long scroll.
    let (tab, switched) = tab_bar(
        ui,
        settings_tab_id(),
        SettingsTab::Setup,
        &[
            (
                SettingsTab::Setup,
                i18n::t("settings-setup-libraries"),
                i18n::t("settings-skin-songs-and-projects-folders"),
            ),
            (
                SettingsTab::Editor,
                i18n::t("settings-editor-audio"),
                i18n::t("settings-playback-hit-volume-lane-interface"),
            ),
            (
                SettingsTab::Shortcuts,
                i18n::t("settings-shortcuts"),
                i18n::t("settings-search-and-change-every-keyboard"),
            ),
            (
                SettingsTab::Updates,
                i18n::t("settings-updates"),
                i18n::t("settings-check-for-and-install-updates"),
            ),
        ],
    );
    if switched {
        // A key capture left open on Shortcuts must not swallow keys on another tab.
        stop_capture(ui);
        ui.data_mut(|d| d.remove::<String>(note_id()));
    }
    ui.add_space(t::SMALL);
    tab
}

pub(super) fn settings(
    ui: &mut Ui,
    state: &Snapshot,
    reduced: bool,
    updates: &crate::update::Status,
    tab: SettingsTab,
    emit: Emit<'_>,
) {
    match tab {
        SettingsTab::Setup => library_settings(ui, state, emit),
        SettingsTab::Editor => editor_settings(ui, state, reduced, emit),
        SettingsTab::Shortcuts => keybinds_section(ui, emit),
        SettingsTab::Updates => updates_section(ui, state, updates, emit),
    }
}

/// The tabs of the App settings modal (D-161).
#[derive(Clone, Copy, PartialEq)]
pub enum SettingsTab {
    Setup,
    Editor,
    Shortcuts,
    Updates,
}

pub(super) fn settings_tab_id() -> Id {
    Id::new("settings-tab")
}

/// Makes App settings open on `tab` (D-161), for a link that points at one setting.
pub fn show_settings_tab(ctx: &Context, tab: SettingsTab) {
    ctx.data_mut(|d| d.insert_temp(settings_tab_id(), tab));
}

/// *Setup & Libraries* tab: every folder and file the app reads (D-161).
fn library_settings(ui: &mut Ui, state: &Snapshot, emit: Emit<'_>) {
    skin_section(ui, state, emit);
    songs_section(ui, state, emit);
    projects_section(ui, state, emit);
    sample_folders_section(ui, state, emit);
    soundfonts_section(ui, state, emit);
    drums_model_section(ui, state, emit);
}

fn skin_section(ui: &mut Ui, state: &Snapshot, emit: Emit<'_>) {
    widgets::section(ui, &i18n::t("settings-skin-sample-folder"), |ui| {
        widgets::help(ui, &i18n::t("settings-the-folder-with-osu-s"));
        if let Some(path) = &state.settings.skin_dir {
            path_label(ui, path);
            if !state.skin_ready {
                ui.label(t::meta(
                    i18n::t("settings-this-folder-is-not-available"),
                    t::WARNING,
                ));
            }
        }
        ui.horizontal(|ui| {
            let label = if state.settings.skin_dir.is_some() {
                i18n::t("settings-change-folder")
            } else {
                i18n::t("settings-choose-folder")
            };
            if ui.button((t::icon(icons::FOLDER_OPEN), label)).clicked() {
                emit(Intent::Job(Job::ChooseSkin));
            }
            if state.settings.skin_dir.is_some() && ui.button(i18n::t("settings-clear")).clicked() {
                emit(Intent::Job(Job::ClearSkin));
            }
        });
    });
}

fn songs_section(ui: &mut Ui, state: &Snapshot, emit: Emit<'_>) {
    widgets::section(ui, &i18n::t("settings-osu-songs-folder"), |ui| {
        widgets::help(ui, &i18n::t("settings-new-project-and-change-mapset"));
        match (&state.songs_dir, state.songs_detected) {
            (Some(path), true) => {
                path_label(ui, path);
                ui.label(t::meta(
                    i18n::t("settings-found-in-your-osu-install"),
                    t::MUTED,
                ));
            }
            (Some(path), false) => path_label(ui, path),
            (None, _) => {
                if let Some(path) = &state.settings.songs_dir {
                    path_label(ui, path);
                    ui.label(t::meta(
                        i18n::t("settings-this-folder-is-not-available"),
                        t::WARNING,
                    ));
                } else {
                    ui.label(t::meta(
                        shortcuts::t("settings-no-osu-install-was-found"),
                        t::MUTED,
                    ));
                }
            }
        }
        ui.horizontal(|ui| {
            let label = if state.songs_dir.is_some() {
                i18n::t("settings-change-folder")
            } else {
                i18n::t("settings-choose-folder")
            };
            if ui.button((t::icon(icons::FOLDER_OPEN), label)).clicked() {
                emit(Intent::Job(Job::ChooseSongs));
            }
            if state.settings.songs_dir.is_some()
                && ui
                    .button(shortcuts::t("settings-use-the-osu-install"))
                    .on_hover_text(shortcuts::t("settings-forget-this-folder-and-use"))
                    .clicked()
            {
                emit(Intent::Job(Job::ClearSongs));
            }
        });
    });
}

fn projects_section(ui: &mut Ui, state: &Snapshot, emit: Emit<'_>) {
    widgets::section(ui, &i18n::t("settings-projects-folder"), |ui| {
        widgets::help(ui, &i18n::t("settings-new-projects-are-created-here"));
        if let Some(path) = &state.settings.projects_dir {
            path_label(ui, path);
            if !state.projects_ready {
                ui.label(t::meta(
                    i18n::t("settings-this-folder-is-not-available-2"),
                    t::WARNING,
                ));
            }
        }
        ui.horizontal(|ui| {
            let label = if state.settings.projects_dir.is_some() {
                i18n::t("settings-change-folder")
            } else {
                i18n::t("settings-choose-folder")
            };
            if ui.button((t::icon(icons::FOLDER_OPEN), label)).clicked() {
                emit(Intent::Job(Job::ChooseProjectsDir));
            }
            if state.settings.projects_dir.is_some()
                && ui.button(i18n::t("settings-ask-each-time")).clicked()
            {
                emit(Intent::Job(Job::ClearProjectsDir));
            }
        });
    });
}

fn sample_folders_section(ui: &mut Ui, state: &Snapshot, emit: Emit<'_>) {
    widgets::section(ui, &i18n::t("settings-sample-folders"), |ui| {
        widgets::help(ui, &i18n::t("settings-folders-with-your-own-hitsound"));
        for path in &state.settings.library {
            ui.push_id(path, |ui| {
                ui.horizontal(|ui| {
                    if t::icon_button(
                        ui,
                        icons::X,
                        &i18n::t("settings-remove-this-folder-from-the"),
                    )
                    .clicked()
                    {
                        emit(Intent::Job(Job::RemoveLibrary(path.clone())));
                    }
                    path_label(ui, path);
                });
            });
        }
        if ui
            .button((t::icon(icons::FOLDER_PLUS), i18n::t("settings-add-folder")))
            .clicked()
        {
            emit(Intent::Job(Job::AddLibrary));
        }
    });
}

/// SoundFonts are a list in app settings, never bundled (D-100).
fn soundfonts_section(ui: &mut Ui, state: &Snapshot, emit: Emit<'_>) {
    widgets::section(ui, &i18n::t("settings-soundfonts"), |ui| {
        widgets::help(ui, &i18n::t("settings-soundfont-sf2-files-whose-presets"));
        for (path, presets) in state.soundfonts.iter() {
            ui.push_id(path, |ui| {
                ui.horizontal(|ui| {
                    if t::icon_button(
                        ui,
                        icons::X,
                        &i18n::t("settings-remove-this-soundfont-from-the"),
                    )
                    .clicked()
                    {
                        emit(Intent::Job(Job::RemoveSoundFont(path.clone())));
                    }
                    path_label(ui, path);
                });
                match presets {
                    Ok(presets) => {
                        let count = presets.len();
                        ui.label(t::meta(
                            i18n::tf("settings-presets", &[("count", count.into())]),
                            t::MUTED,
                        ));
                    }
                    Err(error) => {
                        ui.label(t::meta(error, t::WARNING));
                    }
                }
            });
        }
        if ui
            .button((t::icon(icons::FILE_PLUS), i18n::t("settings-add-soundfont")))
            .clicked()
        {
            emit(Intent::Job(Job::AddSoundFont(None)));
        }
    });
}

fn drums_model_section(ui: &mut Ui, state: &Snapshot, emit: Emit<'_>) {
    widgets::section(ui, &i18n::t("settings-drum-separation-model"), |ui| {
        widgets::help(ui, &i18n::t("settings-the-ht-demucs-ft-drums"));
        if let Some(path) = &state.settings.separation_model {
            path_label(ui, path);
            if !state.model_ready {
                ui.label(t::meta(
                    i18n::t("settings-this-file-is-not-available"),
                    t::WARNING,
                ));
            }
        }
        if !state.runtime_ready {
            ui.label(t::meta(
                shortcuts::t("settings-onnx-runtime-onnxruntime-dll-is"),
                t::WARNING,
            ));
        }
        // D-121: the script's model, offered once it exists and isn't the one in use.
        let made = state
            .made_model
            .as_ref()
            .filter(|made| state.settings.separation_model.as_ref() != Some(*made));
        if let Some(made) = made {
            ui.add_space(t::SMALL);
            ui.label(shortcuts::t("settings-make-drums-model-ps1-made"));
            path_label(ui, made);
            if ui
                .add_enabled(state.runtime_ready, |ui: &mut Ui| {
                    t::primary(
                        ui,
                        (t::icon(icons::CHECK), i18n::t("settings-use-this-model")),
                    )
                })
                .on_hover_text(i18n::t("settings-hitsounds-rs-loads-the-file"))
                .clicked()
            {
                emit(Intent::Job(Job::ChooseModel(Some(made.clone()))));
            }
            ui.add_space(t::SMALL);
        } else if state.settings.separation_model.is_none() {
            ui.add_space(t::SMALL);
            ui.label(shortcuts::t("settings-1-write-the-script-explorer"));
            if ui
                .button((
                    t::icon(icons::TERMINAL_WINDOW),
                    i18n::t("settings-make-the-model-script"),
                ))
                .clicked()
            {
                emit(Intent::Job(Job::MakeModelScript));
            }
            ui.label(shortcuts::t("settings-2-right-click-make-drums"));
            widgets::help(ui, &i18n::t("settings-it-downloads-the-official-weights"));
            ui.label(i18n::t("settings-3-when-it-says-done"));
            ui.add_space(t::SMALL);
            widgets::help(ui, &i18n::t("settings-already-have-the-onnx-file"));
        }
        ui.horizontal(|ui| {
            let label = if state.settings.separation_model.is_some() {
                i18n::t("settings-change-model")
            } else {
                i18n::t("settings-choose-model")
            };
            if ui
                .add_enabled(
                    state.runtime_ready,
                    Button::new((t::icon(icons::FOLDER_OPEN), label)),
                )
                .on_hover_text(i18n::t("settings-hitsounds-rs-loads-the-file"))
                .clicked()
            {
                emit(Intent::Job(Job::ChooseModel(None)));
            }
            if state.settings.separation_model.is_some()
                && ui.button(i18n::t("settings-clear")).clicked()
            {
                emit(Intent::Job(Job::ClearModel));
            }
        });
    });
}

/// *Editor & Audio* tab (D-161).
fn editor_settings(ui: &mut Ui, state: &Snapshot, reduced: bool, emit: Emit<'_>) {
    // D-90: on, as in the osu! editor. Off is tape-style varispeed.
    widgets::section(ui, &i18n::t("settings-slowed-playback"), |ui| {
        widgets::help(ui, &i18n::t("settings-below-1-00-the-song"));
        let mut on = state.settings.keeps_pitch();
        if ui
            .checkbox(&mut on, i18n::t("settings-keep-the-songs-pitch-when"))
            .changed()
        {
            emit(Intent::Job(Job::KeepPitch(on)));
        }
    });
    // D-125: off by default, since a merge is how the hierarchy works, not a fault.
    // D-134: on, the rack, the lanes and the review all show them.
    widgets::section(ui, &i18n::t("settings-sample-set-merges"), |ui| {
        widgets::help(ui, &i18n::t("settings-when-channels-of-different-sample"));
        let mut on = state.settings.warns_set_clashes();
        if ui
            .checkbox(&mut on, i18n::t("settings-show-where-sample-sets-merge"))
            .changed()
        {
            emit(Intent::Job(Job::SetClashWarnings(on)));
        }
    });
    // D-123: off by default, since stray clicks changed the curve (D-89).
    widgets::section(ui, &i18n::t("settings-hit-volume-lane"), |ui| {
        widgets::help(ui, &shortcuts::t("settings-adding-a-volume-point-takes"));
        let mut on = state.settings.plain_click_adds_volume();
        if ui
            .checkbox(&mut on, i18n::t("settings-add-volume-points-with-a"))
            .changed()
        {
            emit(Intent::Job(Job::PlainClickVolume(on)));
        }
    });
    // Off by default: a click on the song overview seeks (D-172). On, it only moves the
    // view (D-194, issue #4).
    widgets::section(ui, &i18n::t("canvas-song-overview"), |ui| {
        widgets::help(ui, &i18n::t("settings-overview-lock-help"));
        let mut on = state.settings.locks_overview_playhead();
        if ui
            .checkbox(&mut on, i18n::t("settings-overview-lock-playhead"))
            .changed()
        {
            emit(Intent::Job(Job::OverviewLockPlayhead(on)));
        }
    });
    widgets::section(ui, &i18n::t("settings-interface-scale"), |ui| {
        widgets::help(ui, &shortcuts::t("settings-makes-text-and-controls-larger"));
        let current = state.settings.ui_scale.unwrap_or(1.0);
        ui.horizontal_wrapped(|ui| {
            for option in t::UI_SCALES {
                let fits = t::scale_fits(ui.ctx(), option);
                let response = ui
                    .add_enabled(
                        fits,
                        Button::selectable(current == option, t::scale_label(option)),
                    )
                    .on_disabled_hover_text(i18n::t("settings-the-window-would-not-fit"));
                if response.clicked() && current != option {
                    emit(Intent::Job(Job::UiScale(Some(option))));
                }
            }
        });
    });
    widgets::section(ui, &i18n::t("settings-motion"), |ui| {
        let mut value = reduced;
        if ui
            .checkbox(&mut value, i18n::t("settings-reduce-motion"))
            .changed()
        {
            emit(Intent::Job(Job::ReduceMotion(Some(value))));
        }
        if state.settings.reduce_motion.is_some() {
            if ui
                .button(i18n::t("settings-follow-the-windows-setting"))
                .clicked()
            {
                emit(Intent::Job(Job::ReduceMotion(None)));
            }
        } else {
            widgets::help(
                ui,
                &i18n::t("settings-following-the-windows-animation-setting"),
            );
        }
    });
}

/// D-84: the startup check, its status, and the downloaded update.
fn updates_section(ui: &mut Ui, state: &Snapshot, updates: &crate::update::Status, emit: Emit<'_>) {
    use crate::update::{self, Status};
    widgets::section(ui, &i18n::t("settings-updates"), |ui| {
        widgets::help(ui, &i18n::t("settings-hitsounds-rs-asks-github-releases"));
        let mut on = state.settings.checks_for_updates();
        if ui
            .checkbox(
                &mut on,
                i18n::t("settings-check-for-updates-when-hitsounds"),
            )
            .changed()
        {
            emit(Intent::Job(Job::UpdateChecks(on)));
        }
        let colour = if matches!(updates, Status::Failed(_)) {
            t::WARNING
        } else {
            t::MUTED
        };
        ui.label(t::meta(update::describe(updates), colour));
        ui.horizontal_wrapped(|ui| {
            if updates.ready().is_some() {
                if t::primary(
                    ui,
                    (
                        t::icon(icons::ARROW_CLOCKWISE),
                        i18n::t("settings-restart-to-update"),
                    ),
                )
                .on_hover_text(restart_hint())
                .clicked()
                {
                    emit(Intent::RestartToUpdate);
                }
                if ui.button(i18n::t("settings-whats-new")).clicked() {
                    emit(Intent::UpdateNotes);
                }
            } else {
                // D-170: off Windows a new release is only announced.
                if matches!(updates, Status::Available { .. })
                    && ui.button(i18n::t("settings-whats-new")).clicked()
                {
                    emit(Intent::UpdateNotes);
                }
                if !matches!(updates, Status::Unavailable(_))
                    && ui
                        .add_enabled(!updates.busy(), Button::new(i18n::t("settings-check-now")))
                        .clicked()
                {
                    emit(Intent::CheckUpdates);
                }
            }
        });
        ui.label(t::meta(
            i18n::tf("settings-version", &[("version", update::VERSION.into())]),
            t::DIM,
        ));
    });
}

pub(super) fn restart_hint() -> String {
    i18n::t("settings-close-hitsounds-rs-asking-to")
}
