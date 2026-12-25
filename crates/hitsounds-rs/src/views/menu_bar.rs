//! The File, Edit, View and other menus of the title bar, and the rows they are made of.

use super::{Emit, Shell};
use crate::{
    app::{Dialog, Intent},
    editor::{
        EditorAction, Panel, Status, Tool,
        ruler::DIVISORS,
        template_menu::{can_save, template_items},
    },
    i18n,
    shortcuts::{self, Shortcut},
    theme as t,
    worker::{Job, ProjectView},
};
use eframe::egui::{Button, Color32, Ui, containers::menu::MenuButton};
use egui_phosphor::regular as icons;
use hs_core::project::Monitor;

/// A hover text with the action's current key, if it has one (D-92).
pub(super) fn shortcut_hint(text: &str, action: Shortcut) -> String {
    match shortcuts::label(action) {
        "" => text.to_owned(),
        key => format!("{text} ({key})"),
    }
}

/// One menu row. Closes the menu when chosen.
pub(super) fn item(ui: &mut Ui, label: &str, shortcut: &str, enabled: bool) -> bool {
    row(ui, false, label, shortcut, enabled)
}

/// A menu row with a check mark for a setting that is on.
fn check(ui: &mut Ui, on: bool, label: &str, shortcut: &str, enabled: bool) -> bool {
    row(ui, on, label, shortcut, enabled)
}

/// Every row keeps the check column, so labels line up whether or not a menu has checks.
pub(super) fn row(ui: &mut Ui, on: bool, label: &str, shortcut: &str, enabled: bool) -> bool {
    ui.spacing_mut().item_spacing.y = 0.0;
    let mark =
        t::icon(icons::CHECK)
            .size(12.0)
            .color(if on { t::ACCENT } else { Color32::TRANSPARENT });
    let clicked = ui
        .add_enabled(
            enabled,
            Button::new((mark, label)).shortcut_text(t::meta(shortcut, t::DIM)),
        )
        .clicked();
    if clicked {
        ui.close();
    }
    clicked
}

/// A nested menu, indented like the rows around it.
fn submenu(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    let blank = t::icon(icons::CHECK).size(12.0).color(Color32::TRANSPARENT);
    ui.menu_button((blank, label), |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        add(ui);
    });
}

fn menu(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    MenuButton::from_button(Button::new(title).frame_when_inactive(false)).ui(ui, |ui| {
        ui.set_min_width(t::MENU_WIDTH);
        ui.spacing_mut().item_spacing.y = 0.0;
        add(ui);
    });
}

/// What every menu needs to know to list its rows.
#[derive(Clone, Copy)]
struct Menus<'a> {
    shell: &'a Shell<'a>,
    project: Option<&'a ProjectView>,
    editor: Option<Status>,
    /// The worker is free.
    ok: bool,
    /// A project is open, too.
    open: bool,
    /// Its editor shows, too, not the export page.
    editing: bool,
}

/// File, Edit, View, Tools, Help. Every action in the app is listed here by name, with
/// its shortcut, so nothing depends on knowing an icon (D-61).
pub(super) fn menus(ui: &mut Ui, shell: &Shell<'_>, emit: Emit<'_>) {
    let ok = shell.available;
    let project = shell.project();
    let open = ok && project.is_some();
    let editor = shell.editor.filter(|_| open);
    let editing = editor.is_some();
    let menus = Menus {
        shell,
        project,
        editor,
        ok,
        open,
        editing,
    };
    menu(ui, &i18n::t("menu-file"), |ui| menus.file(ui, emit));
    menu(ui, &i18n::t("menu-edit"), |ui| menus.edit(ui, emit));
    menu(ui, &i18n::t("menu-view"), |ui| menus.view(ui, emit));
    menu(ui, &i18n::t("menu-tools"), |ui| menus.tools(ui, emit));
    menu(ui, &i18n::t("menu-help"), |ui| menus.help(ui, emit));
}

impl Menus<'_> {
    fn file(self, ui: &mut Ui, emit: Emit<'_>) {
        let Menus {
            shell,
            project,
            ok,
            open,
            editing,
            ..
        } = self;
        if item(
            ui,
            &i18n::t("menu-new-project-from-mapset"),
            shortcuts::label(Shortcut::NewProject),
            ok,
        ) {
            emit(Intent::Job(Job::Create));
        }
        if item(ui, &i18n::t("menu-new-project-from-a-hitsounded"), "", ok) {
            emit(Intent::Job(Job::ImportHitsounds(None)));
        }
        if item(
            ui,
            &i18n::t("menu-open-project"),
            shortcuts::label(Shortcut::OpenProject),
            ok,
        ) {
            emit(Intent::Job(Job::Open));
        }
        self.open_recent(ui, emit);
        ui.separator();
        if item(
            ui,
            &i18n::t("menu-save-project"),
            shortcuts::label(Shortcut::Save),
            open,
        ) {
            emit(Intent::Job(Job::Save));
        }
        if item(
            ui,
            &i18n::t("menu-close-project"),
            shortcuts::label(Shortcut::CloseProject),
            open,
        ) {
            emit(Intent::Job(Job::Close));
        }
        ui.separator();
        if shell.exporting {
            if item(ui, &i18n::t("menu-back-to-the-editor"), "Esc", true) {
                emit(Intent::CloseExport);
            }
        } else if item(
            ui,
            &i18n::t("menu-export"),
            shortcuts::label(Shortcut::Export),
            editing,
        ) {
            emit(Intent::OpenExport);
        }
        // keysounds.md §12.9: a MIDI file imports into the open project, on the open
        // layer.
        if item(ui, &i18n::t("menu-import-midi"), "", editing) {
            emit(Intent::Job(Job::ImportMidi(None)));
        }
        // hitsound-import.md §13.4: a hitsounded difficulty imports into the open
        // project's base layer.
        if item(
            ui,
            &i18n::t("menu-import-hitsounds-from-a-difficulty"),
            "",
            editing,
        ) {
            emit(Intent::Job(Job::HitsoundImport(None)));
        }
        self.linked_midi(ui, emit);
        ui.separator();
        if item(ui, &i18n::t("menu-project-settings"), "", project.is_some()) {
            emit(Intent::Show(Dialog::Project));
        }
        if item(
            ui,
            &i18n::t("menu-change-mapset"),
            "",
            open && !shell.exporting,
        ) {
            emit(Intent::Job(Job::ChangeMapset));
        }
        if item(
            ui,
            &i18n::t("menu-app-settings"),
            shortcuts::label(Shortcut::Settings),
            true,
        ) {
            emit(Intent::Show(Dialog::Settings));
        }
        ui.separator();
        if item(ui, &i18n::t("menu-exit"), shortcuts::exit_label(), true) {
            emit(Intent::Exit);
        }
    }

    /// The projects opened lately. One whose file is gone is greyed out.
    fn open_recent(self, ui: &mut Ui, emit: Emit<'_>) {
        let Menus { shell, ok, .. } = self;
        let recent = shell
            .state
            .map(|state| (&state.settings.recent, &state.recent_exists));
        ui.add_enabled_ui(
            ok && recent.is_some_and(|(list, _)| !list.is_empty()),
            |ui| {
                submenu(ui, &i18n::t("menu-open-recent"), |ui| {
                    ui.set_min_width(t::MENU_WIDTH);
                    let Some((list, exists)) = recent else {
                        return;
                    };
                    for (recent, exists) in list.iter().zip(exists) {
                        let row = ui
                            .add_enabled(*exists, Button::new(recent.name.as_str()).truncate())
                            .on_disabled_hover_text(i18n::t("menu-the-project-file-could-not"));
                        if row.clicked() {
                            emit(Intent::Job(Job::OpenRecent(recent.file.clone())));
                            ui.close();
                        }
                    }
                });
            },
        );
    }

    /// Reload, edit and unlink linked MIDI files (keysounds.md §12.12).
    fn linked_midi(self, ui: &mut Ui, emit: Emit<'_>) {
        let Menus {
            project, editing, ..
        } = self;
        let links = project.map(|p| p.links.as_slice()).unwrap_or_default();
        if item(
            ui,
            &i18n::t("menu-reload-midi"),
            "",
            editing && !links.is_empty(),
        ) {
            emit(Intent::Job(Job::ReloadMidi(None)));
        }
        if !links.is_empty() {
            ui.add_enabled_ui(editing, |ui| {
                submenu(ui, &i18n::t("menu-linked-midi"), |ui| {
                    for (index, name) in links.iter().enumerate() {
                        submenu(ui, name, |ui| {
                            if item(ui, &i18n::t("menu-reload"), "", true) {
                                emit(Intent::Job(Job::ReloadMidi(Some(index))));
                            }
                            if item(ui, &i18n::t("menu-edit-link-settings"), "", true) {
                                emit(Intent::Job(Job::EditMidiLink(index)));
                            }
                            if item(ui, &i18n::t("menu-unlink"), "", true) {
                                emit(Intent::Job(Job::UnlinkMidi(index)));
                            }
                        });
                    }
                });
            });
        }
    }

    fn edit(self, ui: &mut Ui, emit: Emit<'_>) {
        let Menus {
            shell,
            project,
            editor,
            open,
            editing,
            ..
        } = self;
        if item(
            ui,
            &i18n::t("menu-undo"),
            shortcuts::label(Shortcut::Undo),
            open && project.is_some_and(|p| p.can_undo),
        ) {
            emit(Intent::Job(Job::History { redo: false }));
        }
        if item(
            ui,
            &i18n::t("menu-redo"),
            shortcuts::label(Shortcut::Redo),
            open && project.is_some_and(|p| p.can_redo),
        ) {
            emit(Intent::Job(Job::History { redo: true }));
        }
        ui.separator();
        let base = editing && project.is_some_and(|p| p.layer.file.is_none());
        let selected = editor.is_some_and(|status| status.selected() > 0);
        let clips = editor.is_some_and(|s| !s.editing_notes && s.selected_clips > 0);
        let editing_notes = editor.is_some_and(|status| status.editing_notes);
        let label = |hits, notes| i18n::t(if editing_notes { notes } else { hits });
        if item(
            ui,
            &label("menu-select-all-hits", "piano-select-all"),
            shortcuts::label(Shortcut::SelectAll),
            editing,
        ) {
            emit(Intent::Editor(EditorAction::SelectAll));
        }
        if item(ui, &i18n::t("menu-deselect"), "Esc", selected) {
            emit(Intent::Editor(EditorAction::Deselect));
        }
        let delete_label = if clips {
            i18n::t("menu-delete-clips")
        } else if editing_notes && !base {
            i18n::t("piano-remove-moments")
        } else {
            label("menu-delete-selected-hits", "piano-delete-selected")
        };
        if item(
            ui,
            &delete_label,
            shortcuts::label(Shortcut::DeleteSelection),
            selected,
        ) {
            emit(Intent::Editor(EditorAction::DeleteSelection));
        }
        ui.separator();
        if item(
            ui,
            &if clips {
                i18n::t("menu-cut-clips")
            } else {
                label("menu-cut-selected-hits", "piano-cut-selected")
            },
            shortcuts::cut_label(),
            selected,
        ) {
            emit(Intent::Editor(EditorAction::Cut));
        }
        if item(
            ui,
            &if clips {
                i18n::t("menu-copy-clips")
            } else {
                label("menu-copy-selected-hits", "piano-copy-selected")
            },
            shortcuts::copy_label(),
            selected,
        ) {
            emit(Intent::Editor(EditorAction::Copy));
        }
        let copied = editor.is_some_and(|status| status.copied > 0);
        if item(
            ui,
            &i18n::t("menu-paste-at-the-playhead"),
            shortcuts::paste_label(),
            editing && copied,
        ) {
            emit(Intent::Editor(EditorAction::Paste));
        }
        ui.separator();
        let channel = editor.and_then(|status| status.channel);
        if item(
            ui,
            &label("menu-place-hit-at-the-playhead", "piano-place-at-playhead"),
            shortcuts::label(Shortcut::PlaceHit),
            channel.is_some() && (!editing_notes || base),
        ) {
            emit(Intent::Editor(EditorAction::PlaceAtPlayhead));
        }
        // keysounds.md §12.5: Group selection sits in the Edit menu while the piano roll
        // is open.
        if editor.is_some_and(|status| status.piano) {
            let notes = editor.map_or(0, |status| status.notes);
            if item(
                ui,
                &i18n::t("menu-group-selected-notes-into-moments"),
                shortcuts::label(Shortcut::GroupNotes),
                base && notes >= 2,
            ) {
                emit(Intent::Editor(EditorAction::GroupNotes));
            }
        }
        ui.separator();
        self.patterns(ui, emit, base, clips);
        ui.separator();
        if item(ui, &i18n::t("menu-add-channel"), "", editing) {
            emit(Intent::Job(Job::AddChannel));
        }
        // The starter drum kit and the user's templates (D-155, D-216).
        ui.add_enabled_ui(editing, |ui| {
            submenu(ui, &i18n::t("template-from"), |ui| {
                if let Some(state) = shell.state {
                    template_items(ui, &state.templates, emit);
                }
            });
        });
        if item(
            ui,
            &i18n::t("template-save-as"),
            "",
            editing && project.is_some_and(|p| can_save(p, None)),
        ) {
            emit(Intent::Job(Job::SaveTemplate { group: None }));
        }
        if item(
            ui,
            &i18n::t("menu-rename-selected-channel"),
            "",
            channel.is_some(),
        ) && let Some(id) = channel
        {
            emit(Intent::Editor(EditorAction::Rename(id)));
        }
        // D-179, D-185: the channel's volume curve on the Hit volume lane.
        if item(
            ui,
            &i18n::t("menu-edit-volume-curve"),
            "",
            channel.is_some(),
        ) && let Some(id) = channel
        {
            emit(Intent::Editor(EditorAction::EditLevel(Some(id))));
        }
    }

    /// Patterns are found by name here, not only by a right-click on an empty lane
    /// (D-183).
    fn patterns(self, ui: &mut Ui, emit: Emit<'_>, base: bool, clips: bool) {
        let Menus {
            project,
            editor,
            editing,
            ..
        } = self;
        let hits = editor.is_some_and(|status| status.selected_hits > 0);
        if item(ui, &i18n::t("menu-make-pattern"), "", base && hits) {
            emit(Intent::Editor(EditorAction::MakePattern));
        }
        if item(ui, &i18n::t("menu-new-pattern"), "", base) {
            emit(Intent::Editor(EditorAction::NewPattern));
        }
        if item(
            ui,
            &i18n::t("menu-duplicate-clip"),
            shortcuts::label(Shortcut::DuplicateClip),
            base && clips,
        ) {
            emit(Intent::Editor(EditorAction::DuplicateClip));
        }
        let looping = editor.is_some_and(|s| s.looping);
        if item(
            ui,
            &i18n::t(if looping {
                "palette-stop-pattern-loop"
            } else {
                "palette-loop-pattern"
            }),
            "",
            editing && (looping || project.is_some_and(|p| !p.project.patterns.is_empty())),
        ) {
            emit(Intent::Editor(EditorAction::LoopPattern));
        }
    }

    fn view(self, ui: &mut Ui, emit: Emit<'_>) {
        let Menus {
            project,
            editor,
            editing,
            ..
        } = self;
        for panel in Panel::ALL {
            let on = editor.is_some_and(|status| status.open(panel));
            if check(ui, on, &panel.label(), panel.shortcut(), editing) {
                emit(Intent::Editor(EditorAction::Toggle(panel)));
            }
        }
        ui.separator();
        if item(
            ui,
            &i18n::t("menu-zoom-in"),
            &shortcuts::t("menu-zoom-in-gesture"),
            editing,
        ) {
            emit(Intent::Editor(EditorAction::ZoomIn));
        }
        if item(
            ui,
            &i18n::t("menu-zoom-out"),
            &shortcuts::t("menu-zoom-out-gesture"),
            editing,
        ) {
            emit(Intent::Editor(EditorAction::ZoomOut));
        }
        if item(ui, &i18n::t("menu-fit-the-whole-song"), "", editing) {
            emit(Intent::Editor(EditorAction::Fit));
        }
        if check(
            ui,
            editor.is_some_and(|status| status.follow),
            &i18n::t("menu-follow-the-playhead"),
            "",
            editing,
        ) {
            emit(Intent::Editor(EditorAction::Follow));
        }
        // D-122: the lanes scroll under a still playhead, as in the osu! editor.
        if check(
            ui,
            editor.is_some_and(|status| status.keep_playhead),
            &i18n::t("menu-keep-the-playhead-in-place"),
            "",
            editing && editor.is_some_and(|status| status.follow),
        ) {
            emit(Intent::Editor(EditorAction::KeepPlayhead));
        }
        if check(
            ui,
            editor.is_some_and(|status| status.waveform),
            &i18n::t("menu-show-the-waveform"),
            shortcuts::label(Shortcut::ToggleWaveform),
            editing,
        ) {
            emit(Intent::Editor(EditorAction::Waveform));
        }
        // D-191: the Clips strip takes height on small windows; hide it here.
        let patterns = project.is_some_and(|p| !p.project.patterns.is_empty());
        if check(
            ui,
            editor.is_some_and(|status| status.clips),
            &i18n::t("menu-show-clips-strip"),
            "",
            editing && patterns,
        ) {
            emit(Intent::Editor(EditorAction::ClipsStrip));
        }
        ui.separator();
        // D-185: layout for every row at once.
        let groups = project.map_or(&[][..], |p| p.project.groups.as_slice());
        if item(
            ui,
            &i18n::t("menu-collapse-all-groups"),
            "",
            editing && groups.iter().any(|g| !g.folded),
        ) {
            emit(Intent::Editor(EditorAction::FoldGroups(true)));
        }
        if item(
            ui,
            &i18n::t("menu-expand-all-groups"),
            "",
            editing && groups.iter().any(|g| g.folded),
        ) {
            emit(Intent::Editor(EditorAction::FoldGroups(false)));
        }
        let resized =
            project.is_some_and(|p| p.project.channels.iter().any(|c| c.row_height.is_some()));
        if item(
            ui,
            &i18n::t("menu-reset-all-row-heights"),
            "",
            editing && resized,
        ) {
            emit(Intent::Editor(EditorAction::ResetRowHeights));
        }
        ui.separator();
        self.layer(ui, emit);
        ui.separator();
        self.interface_scale(ui, emit);
        ui.separator();
        if item(
            ui,
            &i18n::t("menu-command-palette"),
            shortcuts::label(Shortcut::Palette),
            true,
        ) {
            emit(Intent::Show(Dialog::Palette));
        }
    }

    /// Which layer is edited: Base, or one difficulty.
    fn layer(self, ui: &mut Ui, emit: Emit<'_>) {
        let Menus {
            project, editing, ..
        } = self;
        ui.add_enabled_ui(editing, |ui| {
            submenu(ui, &i18n::t("menu-layer"), |ui| {
                ui.set_min_width(t::MENU_WIDTH - 40.0);
                let Some(project) = project else {
                    return;
                };
                let layer = project.layer.file.as_deref();
                if check(
                    ui,
                    layer.is_none(),
                    &i18n::t("menu-base-all-difficulties"),
                    "",
                    true,
                ) {
                    emit(Intent::Job(Job::SelectLayer(None)));
                }
                for diff in &project.project.diffs {
                    let exists = project.available_diffs.contains(&diff.file);
                    if check(
                        ui,
                        layer == Some(diff.file.as_str()),
                        &diff.label,
                        "",
                        exists,
                    ) {
                        emit(Intent::Job(Job::SelectLayer(Some(diff.file.clone()))));
                    }
                }
            });
        });
    }

    fn interface_scale(self, ui: &mut Ui, emit: Emit<'_>) {
        let Menus { shell, ok, .. } = self;
        let scale = shell
            .state
            .and_then(|state| state.settings.ui_scale)
            .unwrap_or(1.0);
        ui.add_enabled_ui(ok, |ui| {
            submenu(ui, &i18n::t("menu-interface-scale"), |ui| {
                ui.set_min_width(t::MENU_WIDTH - 40.0);
                let next = t::step_scale(ui.ctx(), scale, true);
                if item(
                    ui,
                    &i18n::t("menu-larger"),
                    shortcuts::label(Shortcut::ScaleUp),
                    next.is_some(),
                ) {
                    emit(Intent::Job(Job::UiScale(next)));
                }
                let next = t::step_scale(ui.ctx(), scale, false);
                if item(
                    ui,
                    &i18n::t("menu-smaller"),
                    shortcuts::label(Shortcut::ScaleDown),
                    next.is_some(),
                ) {
                    emit(Intent::Job(Job::UiScale(next)));
                }
                ui.separator();
                for option in t::UI_SCALES {
                    let shortcut = if option == 1.0 {
                        shortcuts::label(Shortcut::ScaleReset)
                    } else {
                        ""
                    };
                    let fits = t::scale_fits(ui.ctx(), option);
                    if check(ui, scale == option, &t::scale_label(option), shortcut, fits) {
                        emit(Intent::Job(Job::UiScale(Some(option))));
                    }
                }
            });
        });
    }

    fn tools(self, ui: &mut Ui, emit: Emit<'_>) {
        let Menus {
            shell,
            project,
            editor,
            open,
            editing,
            ..
        } = self;
        for tool in Tool::ALL {
            let on = editor.is_some_and(|status| status.tool == tool);
            if check(ui, on, &tool.label(), tool.shortcut(), editing) {
                emit(Intent::Editor(EditorAction::Tool(tool)));
            }
        }
        ui.separator();
        ui.add_enabled_ui(editing, |ui| {
            submenu(ui, &i18n::t("menu-snap"), |ui| {
                for divisor in DIVISORS {
                    let on = editor.is_some_and(|status| status.divisor == divisor);
                    if check(ui, on, &format!("1/{divisor}"), "", true) {
                        emit(Intent::Editor(EditorAction::Snap(divisor)));
                    }
                }
            });
            submenu(ui, &i18n::t("menu-listen-to"), |ui| {
                self.listen_to(ui, emit)
            });
        });
        ui.separator();
        let reviewing = editing && project.is_some_and(|p| p.layer.file.is_some());
        if item(
            ui,
            &i18n::t("menu-next-issue"),
            shortcuts::label(Shortcut::NextIssue),
            reviewing,
        ) {
            emit(Intent::StepIssue { backwards: false });
        }
        if item(
            ui,
            &i18n::t("menu-previous-issue"),
            shortcuts::label(Shortcut::PreviousIssue),
            reviewing,
        ) {
            emit(Intent::StepIssue { backwards: true });
        }
        ui.separator();
        // D-159: jump between the osu! editor bookmarks of the shown difficulty.
        let bookmarked = editing && project.is_some_and(|p| !p.bookmarks.is_empty());
        if item(
            ui,
            &i18n::t("menu-previous-bookmark"),
            shortcuts::label(Shortcut::PreviousBookmark),
            bookmarked,
        ) {
            emit(Intent::Editor(EditorAction::PreviousBookmark));
        }
        if item(
            ui,
            &i18n::t("menu-next-bookmark"),
            shortcuts::label(Shortcut::NextBookmark),
            bookmarked,
        ) {
            emit(Intent::Editor(EditorAction::NextBookmark));
        }
        ui.separator();
        if item(
            ui,
            &i18n::t("menu-go-to-the-start"),
            shortcuts::label(Shortcut::GoToStart),
            editing,
        ) {
            emit(Intent::Editor(EditorAction::GoToStart));
        }
        if item(ui, &i18n::t("menu-refresh-from-the-mapset"), "", open) {
            emit(Intent::Job(Job::Refresh { automatic: false }));
        }
        ui.separator();
        if shell.separating {
            if item(ui, &i18n::t("menu-cancel-drum-separation"), "", true) {
                emit(Intent::CancelSeparation);
            }
        } else if item(ui, &i18n::t("menu-separate-drum-stem-from-the"), "", open) {
            emit(Intent::Job(Job::Separate));
        }
        if item(ui, &i18n::t("menu-import-drum-stem"), "", open) {
            emit(Intent::Job(Job::ImportStem));
        }
    }

    /// The song or its drum stem, and the listening mutes.
    fn listen_to(self, ui: &mut Ui, emit: Emit<'_>) {
        let Menus { shell, project, .. } = self;
        let Some(project) = project else {
            return;
        };
        let stems = project.stem_ready && project.project.audio.monitor == Monitor::Stems;
        let toggle = shortcuts::label(Shortcut::ToggleMonitor);
        if check(ui, !stems, &i18n::t("menu-song"), toggle, true) && stems {
            emit(Intent::Job(Job::Monitor(Monitor::Original)));
        }
        if check(
            ui,
            stems,
            &i18n::t("menu-drum-stem"),
            toggle,
            project.stem_ready,
        ) && !stems
        {
            emit(Intent::Job(Job::Monitor(Monitor::Stems)));
        }
        if !project.stem_ready {
            let note = if project.active_audio_differs {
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
                )
            } else {
                i18n::t("menu-no-stem-yet-separate-or")
            };
            ui.label(t::meta(note, t::DIM));
        }
        // Listening mutes (D-77); the levels themselves are in the mixer (F9).
        if let Some(state) = shell.state {
            ui.separator();
            let levels = state.settings.levels;
            if check(
                ui,
                levels.music_muted,
                &i18n::t("menu-mute-music"),
                "",
                true,
            ) {
                emit(Intent::Job(Job::Levels(hs_session::Levels {
                    music_muted: !levels.music_muted,
                    ..levels
                })));
            }
            if check(
                ui,
                levels.hits_muted,
                &i18n::t("menu-mute-all-channels"),
                "",
                true,
            ) {
                emit(Intent::Job(Job::Levels(hs_session::Levels {
                    hits_muted: !levels.hits_muted,
                    ..levels
                })));
            }
        }
    }

    fn help(self, ui: &mut Ui, emit: Emit<'_>) {
        let Menus { shell, .. } = self;
        if item(
            ui,
            &i18n::t("menu-gestures-and-shortcuts"),
            shortcuts::label(Shortcut::Help),
            true,
        ) {
            emit(Intent::Show(Dialog::Help));
        }
        if item(
            ui,
            &i18n::t("menu-command-palette"),
            shortcuts::label(Shortcut::Palette),
            true,
        ) {
            emit(Intent::Show(Dialog::Palette));
        }
        let warnings = shell.state.map_or(0, |state| {
            usize::from(state.warning.is_some())
                + state.active.as_ref().map_or(0, |p| p.warnings.len())
        });
        let label = i18n::tf("menu-warnings", &[("count", warnings.into())]);
        if item(ui, &label, "", warnings > 0) {
            emit(Intent::Show(Dialog::Warnings));
        }
        ui.separator();
        if item(ui, &i18n::t("menu-about-hitsounds-rs"), "", true) {
            emit(Intent::Show(Dialog::About));
        }
    }
}
