//! The modal dialogs: which one is open, the tab bar they share, and the small ones that
//! have no file of their own.

use super::{
    Emit,
    app_settings::{SettingsTab, language_picker, settings, settings_tab_bar, settings_tab_id},
    help::{HelpTab, help, help_tab_bar, help_tab_id},
    keybinds::capture_key,
    project_settings::project_settings,
};
use crate::{
    app::{Decision, Dialog, Intent},
    i18n, theme as t, widgets,
    worker::{Job, Snapshot},
};
use eframe::egui::{
    self, Align, Context, Frame, Id, Layout, Margin, RichText, Sense, TextureHandle, Ui, vec2,
};
use egui_phosphor::regular as icons;
use std::path::Path;

#[expect(
    clippy::too_many_arguments,
    reason = "one call site that passes app state through"
)]
pub fn dialog(
    ctx: &Context,
    dialog: Dialog,
    state: Option<&Snapshot>,
    available: bool,
    separating: bool,
    reduced: bool,
    logo: &TextureHandle,
    updates: &crate::update::Status,
    emit: Emit<'_>,
) {
    let title = match dialog {
        Dialog::Settings => i18n::t("dialog-app-settings"),
        Dialog::Project => i18n::t("dialog-project-settings"),
        Dialog::Help => i18n::t("dialog-gestures-and-shortcuts"),
        Dialog::About | Dialog::Encore => i18n::t("dialog-about-hitsounds-rs"),
        Dialog::Warnings => i18n::t("dialog-warnings"),
        Dialog::Confirm => i18n::t("dialog-save-your-changes"),
        Dialog::Palette => i18n::t("dialog-command-palette"),
        Dialog::Mapsets => i18n::t("dialog-choose-a-mapset"),
        Dialog::ChooseAudio => i18n::t("dialog-choose-song-audio"),
        Dialog::ConfirmLibrary => i18n::t("dialog-add-whole-drive"),
    };
    // A stable id, whatever the title says in the active language (D-151). About
    // and its encore share one, so the encore swaps in place.
    let id = Id::new((
        "dialog",
        match dialog {
            Dialog::Encore => Dialog::About,
            other => other,
        },
    ));
    let height = ctx.content_rect().height() * 0.67;
    let width = (ctx.content_rect().width() - t::PAGE_MARGIN * 2.0).min(t::MODAL_WIDTH);
    let frame = t::overlay();
    // D-63: the whole modal, pinned header and tabs included, fits the smallest window
    // with a page margin to spare.
    let room = ctx.content_rect().height() - t::PAGE_MARGIN * 2.0 - frame.total_margin().sum().y;
    let modal = egui::Modal::new(id)
        .area(
            egui::Modal::default_area(id)
                .default_size(vec2(width, height + t::TITLE_HEIGHT + t::GUTTER * 2.0)),
        )
        .frame(frame)
        .backdrop_color(t::SCRIM)
        .show(ctx, |ui| {
            ui.set_width(width);
            let top = ui.cursor().top();
            ui.horizontal(|ui| {
                ui.label(t::display(title, t::HEADING_SIZE));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if t::icon_button(ui, icons::X, &i18n::t("dialog-close-dialog-esc")).clicked() {
                        emit(Intent::DismissDialog);
                    }
                });
            });
            ui.add_space(t::GAP);
            // D-161: a modal's tab bar stays above the scroll area, so it is still there
            // when its page is long.
            let settings_tab = (dialog == Dialog::Settings && state.is_some()).then(|| {
                ui.add_enabled_ui(available, |ui| {
                    // Read the captured key before any widget sees it, the Language
                    // picker included (D-92).
                    capture_key(ui, emit);
                    if let Some(state) = state {
                        language_picker(ui, state, emit);
                    }
                    settings_tab_bar(ui)
                })
                .inner
            });
            let help_tab = (dialog == Dialog::Help).then(|| help_tab_bar(ui));
            // A tabbed modal keeps one height, so switching tabs or filtering shortcuts
            // doesn't re-centre it under the pointer (D-161).
            let tabbed = settings_tab.is_some() || help_tab.is_some();
            // The pinned chrome is the same on every tab, so this stays one height too.
            let chrome = ui.cursor().top() - top;
            let height = height.min(room - chrome).max(t::TITLE_HEIGHT);
            egui::ScrollArea::vertical()
                .max_height(height)
                .auto_shrink([!tabbed, !tabbed])
                .show(ui, |ui| match dialog {
                    Dialog::Settings => {
                        if let (Some(state), Some(tab)) = (state, settings_tab) {
                            ui.add_enabled_ui(available, |ui| {
                                settings(ui, state, reduced, updates, tab, emit)
                            });
                        } else {
                            ui.label(t::muted(i18n::t("dialog-settings-are-loading")));
                        }
                    }
                    Dialog::Project => {
                        if let Some(state) = state
                            && let Some(project) = state.active.as_deref()
                        {
                            project_settings(ui, state, project, available, separating, emit);
                        } else {
                            ui.label(t::muted(i18n::t("dialog-open-a-project-to-change")));
                        }
                    }
                    Dialog::Help => help(ui, help_tab.unwrap_or(HelpTab::Shortcuts), emit),
                    Dialog::About | Dialog::Encore => about(ui, logo, dialog == Dialog::Encore),
                    Dialog::Warnings => {
                        if let Some(state) = state {
                            for warning in state
                                .warning
                                .iter()
                                .chain(state.active.iter().flat_map(|p| &p.warnings))
                            {
                                ui.label(
                                    t::muted(crate::notice_text::session(warning))
                                        .color(t::WARNING),
                                );
                                ui.separator();
                            }
                        }
                    }
                    // Drawn by `Palette::show`, `Picker::show`, and `choose_audio_dialog`.
                    Dialog::Palette
                    | Dialog::Mapsets
                    | Dialog::ChooseAudio
                    | Dialog::ConfirmLibrary => {}
                    Dialog::Confirm => {
                        let name = state.and_then(|s| s.active.as_ref()).map_or_else(
                            || i18n::t("dialog-this-project"),
                            |p| p.project.name.clone(),
                        );
                        ui.label(t::muted(i18n::tf(
                            "dialog-save-before-leaving",
                            &[("project", name.into())],
                        )));
                        ui.add_space(t::SPACE);
                        ui.horizontal_wrapped(|ui| {
                            if t::primary(ui, i18n::t("dialog-save-and-continue")).clicked() {
                                emit(Intent::Confirm(Decision::Save));
                            }
                            if ui.button(i18n::t("dialog-discard-changes")).clicked() {
                                emit(Intent::Confirm(Decision::Discard));
                            }
                            if ui.button(i18n::t("dialog-cancel")).clicked() {
                                emit(Intent::DismissDialog);
                            }
                        });
                    }
                });
        });
    if modal.should_close() {
        emit(Intent::DismissDialog);
    }
}

/// D-195: asks before a whole drive or the home folder becomes a library folder, since
/// scanning one lists every audio file on it and can take minutes.
pub fn confirm_library_dialog(
    ctx: &Context,
    path: &Path,
    home: bool,
    available: bool,
    emit: Emit<'_>,
) {
    let id = Id::new("library-whole-drive");
    let width = (ctx.content_rect().width() - t::PAGE_MARGIN * 2.0).min(t::MODAL_WIDTH);
    let modal = egui::Modal::new(id)
        .frame(t::overlay())
        .backdrop_color(t::SCRIM)
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                ui.label(t::icon(icons::WARNING).size(18.0).color(t::WARNING));
                ui.label(t::display(
                    i18n::t(if home {
                        "dialog-add-home-folder"
                    } else {
                        "dialog-add-whole-drive"
                    }),
                    t::HEADING_SIZE,
                ));
            });
            ui.add_space(t::GAP);
            ui.label(t::meta(path.display().to_string(), t::TEXT));
            ui.add_space(t::SMALL);
            ui.label(t::muted(i18n::t(if home {
                "dialog-home-folder-scan"
            } else {
                "dialog-whole-drive-scan"
            })));
            ui.add_space(t::SPACE);
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(available, |ui| {
                    if t::primary(ui, i18n::t("dialog-add-anyway")).clicked() {
                        emit(Intent::Job(Job::AddLibraryFolder(path.to_path_buf())));
                        emit(Intent::DismissDialog);
                    }
                });
                if ui.button(i18n::t("dialog-cancel")).clicked() {
                    emit(Intent::DismissDialog);
                }
            });
        });
    if modal.should_close() {
        emit(Intent::DismissDialog);
    }
}

/// Modal warning that a mapset uses multiple song audio files (e.g. rate-changed
/// practice diffs) and letting the user choose which one to use during project creation.
pub fn choose_audio_dialog(
    ctx: &Context,
    prompt: &crate::worker::PendingAudioChoice,
    selected: &mut usize,
    available: bool,
    emit: Emit<'_>,
) {
    let id = Id::new(("dialog", Dialog::ChooseAudio));
    let width = (ctx.content_rect().width() - t::PAGE_MARGIN * 2.0).min(t::MODAL_WIDTH);
    let max_h = (ctx.content_rect().height() * 0.67).max(160.0);
    let frame = t::overlay();
    let mut confirm = false;
    let mut cancel_or_close_focused = false;
    let mut moved_by_key = false;
    if available && !prompt.choices.is_empty() {
        let len = prompt.choices.len();
        if ctx.input(|i| i.key_pressed(egui::Key::ArrowDown)) {
            *selected = (*selected + 1).min(len - 1);
            moved_by_key = true;
        } else if ctx.input(|i| i.key_pressed(egui::Key::ArrowUp)) {
            *selected = selected.saturating_sub(1);
            moved_by_key = true;
        }
    }
    let modal = egui::Modal::new(id)
        .frame(frame)
        .backdrop_color(t::SCRIM)
        .show(ctx, |ui| {
            ui.set_width(width);
            ui.horizontal(|ui| {
                ui.label(t::icon(icons::WARNING).size(18.0).color(t::WARNING));
                ui.label(t::display(
                    i18n::t("dialog-choose-song-audio"),
                    t::HEADING_SIZE,
                ));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let close = t::icon_button(ui, icons::X, &i18n::t("dialog-close-dialog-esc"));
                    if close.has_focus() {
                        cancel_or_close_focused = true;
                    }
                    if close.clicked() {
                        emit(Intent::DismissDialog);
                    }
                });
            });
            ui.add_space(t::GAP);
            ui.label(t::muted(i18n::t("audio-choice-warning")));
            ui.add_space(t::SPACE);

            let has_clear_majority = prompt.choices.len() >= 2
                && prompt.choices[0].diffs.len() > prompt.choices[1].diffs.len();
            egui::ScrollArea::vertical()
                .id_salt("choose-audio-scroll")
                .max_height((max_h - 140.0).max(120.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.add_enabled_ui(available, |ui| {
                        for (idx, choice) in prompt.choices.iter().enumerate() {
                            let active = *selected == idx;
                            let card_id = ui.make_persistent_id(("audio-choice-card", idx));
                            let hovered = ui
                                .ctx()
                                .data(|d| d.get_temp::<bool>(card_id))
                                .unwrap_or(false);
                            let fill = if active {
                                t::ACCENT_SURFACE
                            } else if hovered {
                                t::HOVER
                            } else {
                                t::RAISED
                            };
                            let stroke = t::stroke(if active { t::ACCENT } else { t::EDGE });
                            let resp = Frame::new()
                                .fill(fill)
                                .stroke(stroke)
                                .corner_radius(t::CONTROL_RADIUS)
                                .inner_margin(Margin::symmetric(t::SPACE as i8, t::GAP as i8))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        let glyph = if active {
                                            icons::RADIO_BUTTON
                                        } else {
                                            icons::CIRCLE
                                        };
                                        ui.label(t::icon(glyph).size(15.0).color(if active {
                                            t::ACCENT
                                        } else {
                                            t::DIM
                                        }));
                                        let badge = if prompt.imported_index == Some(idx) {
                                            Some(i18n::t("audio-choice-from-imported"))
                                        } else if idx == 0 && has_clear_majority {
                                            Some(i18n::t("audio-choice-most-diffs"))
                                        } else {
                                            None
                                        };
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                if let Some(tag) = badge {
                                                    ui.label(t::meta(tag, t::ACCENT));
                                                    ui.add_space(t::GAP);
                                                }
                                                ui.with_layout(
                                                    Layout::left_to_right(Align::Center),
                                                    |ui| {
                                                        ui.add(
                                                            egui::Label::new(
                                                                RichText::new(&choice.audio_name)
                                                                    .strong()
                                                                    .color(t::TEXT),
                                                            )
                                                            .truncate(),
                                                        )
                                                        .on_hover_text(&choice.audio_name);
                                                    },
                                                );
                                            },
                                        );
                                    });
                                    ui.add_space(2.0);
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
                                    let used_resp = ui.label(t::meta(
                                        i18n::tf(
                                            "audio-choice-used-by",
                                            &[
                                                ("count", choice.diffs.len().into()),
                                                ("diffs", names.into()),
                                            ],
                                        ),
                                        t::MUTED,
                                    ));
                                    if choice.diffs.len() > 4 {
                                        used_resp.on_hover_text(choice.diffs.join(", "));
                                    }
                                })
                                .response
                                .interact(Sense::click())
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            ui.ctx()
                                .data_mut(|d| d.insert_temp(card_id, resp.hovered()));
                            if active && moved_by_key {
                                resp.scroll_to_me(None);
                            }
                            if resp.clicked() {
                                *selected = idx;
                            }
                            if resp.double_clicked() {
                                *selected = idx;
                                confirm = true;
                            }
                            ui.add_space(t::SMALL);
                        }
                    });
                });

            ui.add_space(t::SPACE);
            ui.horizontal(|ui| {
                let btn_label = if prompt.import_osu.is_some() {
                    i18n::t("audio-choice-continue")
                } else {
                    i18n::t("audio-choice-create")
                };
                if ui
                    .add_enabled_ui(available && *selected < prompt.choices.len(), |ui| {
                        t::primary(ui, btn_label)
                    })
                    .inner
                    .clicked()
                {
                    confirm = true;
                }
                let cancel = ui.button(i18n::t("dialog-cancel"));
                if cancel.has_focus() {
                    cancel_or_close_focused = true;
                }
                if cancel.clicked() {
                    emit(Intent::DismissDialog);
                }
            });
        });
    if available && !cancel_or_close_focused && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
        confirm = true;
    }
    if confirm && let Some(choice) = prompt.choices.get(*selected) {
        emit(Intent::Pick(Job::CreateWithAudio {
            mapset: prompt.mapset.clone(),
            reference_diff: choice.reference_diff.clone(),
            import_osu: prompt.import_osu.clone(),
        }));
    } else if modal.should_close() {
        emit(Intent::DismissDialog);
    }
}

/// Forgets which tab each modal was left on, so the next one opens on its first tab:
/// *Setup & Libraries* for App settings, *Shortcuts & gestures* for Help (D-161).
pub fn reset_modal_tabs(ctx: &Context) {
    ctx.data_mut(|d| {
        d.remove::<SettingsTab>(settings_tab_id());
        d.remove::<HelpTab>(help_tab_id());
    });
}

/// A modal's row of tabs. The choice lives in egui temp data under `id`, so it is kept
/// while the modal stays open. Returns the shown tab and whether the click changed it.
pub(super) fn tab_bar<T>(ui: &mut Ui, id: Id, default: T, tabs: &[(T, String, String)]) -> (T, bool)
where
    T: Copy + PartialEq + Send + Sync + 'static,
{
    let current = ui.data(|d| d.get_temp::<T>(id)).unwrap_or(default);
    let segments: Vec<widgets::Segment<'_, T>> = tabs
        .iter()
        .map(|(value, label, hint)| widgets::Segment {
            value: *value,
            icon: "",
            label,
            hint,
            shortcut: "",
            enabled: true,
        })
        .collect();
    let picked = widgets::segmented(ui, current, &segments, true);
    if let Some(tab) = picked {
        ui.data_mut(|d| d.insert_temp(id, tab));
    }
    (picked.unwrap_or(current), picked.is_some())
}

fn about(ui: &mut Ui, logo: &TextureHandle, encore: bool) {
    ui.horizontal(|ui| {
        ui.image((logo.id(), vec2(t::HERO_SIZE, t::HERO_SIZE)));
        ui.vertical(|ui| {
            ui.label(t::display(
                i18n::t("about-introducing-hitsounds-rs"),
                t::HEADING_SIZE,
            ));
            ui.label(t::muted(i18n::t("about-engineered-for-an-audience-of")));
        });
    });
    ui.add_space(t::GAP);
    ui.label(t::meta(
        i18n::tf(
            "about-version",
            &[("version", env!("CARGO_PKG_VERSION").into())],
        ),
        t::DIM,
    ));
    if encore {
        ui.horizontal_wrapped(|ui| {
            ui.label(t::icon(icons::SPARKLE).color(t::DIFFICULTY));
            ui.label(t::meta(
                i18n::t("about-standing-ovation-from-100-of"),
                t::DIFFICULTY,
            ));
        });
    }
}
