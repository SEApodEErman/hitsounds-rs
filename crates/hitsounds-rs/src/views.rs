//! The shell around the workspace: title bar with the menus and the hint bar, status
//! bar, home page, dialogs and toasts (D-57, D-61).

use crate::{
    app::{Decision, Dialog, Intent, SeparationCard, Toast, ToastAction},
    editor::{Act, Panel, Status, Tool, grid::DIVISORS},
    export_view::addition_only_label,
    i18n::{self, Locale},
    keys::{self, Action},
    platform, theme as t,
    widgets::{self, Hint},
    worker::{Busy, Job, ProjectView, Snapshot},
};
use eframe::egui::{
    self, Align, Align2, Button, Color32, Context, FontId, Frame, Id, Layout, Margin, Rect,
    Response, RichText, Sense, StrokeKind, TextureHandle, Ui, UiBuilder, ViewportCommand,
    WidgetInfo, WidgetType, containers::menu::MenuButton, pos2, vec2,
};
use egui_phosphor::regular as icons;
use hs_core::{
    Edit,
    project::{AdditionOnlyNormal, ExportSettings, Monitor},
};
use hs_session::Transport;
use std::path::Path;

pub type Emit<'a> = &'a mut dyn FnMut(Intent);

/// What the title bar needs to know to build the menus and the hint bar.
pub struct Shell<'a> {
    pub state: Option<&'a Snapshot>,
    pub available: bool,
    pub custom_frame: bool,
    /// The workspace summary while the editor is on screen (not on Home or in Export).
    pub editor: Option<Status>,
    pub exporting: bool,
    /// A drum separation is running (D-72).
    pub separating: bool,
    pub hint: &'a Hint,
}

impl Shell<'_> {
    fn project(&self) -> Option<&ProjectView> {
        self.state?.active.as_deref()
    }
}

/// The title bar: app mark, menus, the hint bar, the project name and the window buttons.
pub fn title_bar(ctx: &Context, logo: &TextureHandle, shell: &Shell<'_>, emit: Emit<'_>) {
    egui::TopBottomPanel::top("header")
        .exact_height(t::TITLE_HEIGHT)
        .frame(Frame::new().fill(t::CHROME))
        .show(ctx, |ui| {
            let (bar, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), t::TITLE_HEIGHT), Sense::hover());
            ui.painter().hline(
                bar.x_range(),
                bar.bottom() - t::HAIRLINE,
                t::stroke(t::EDGE),
            );
            // Room for the OS's own window buttons at the left: the traffic lights on
            // macOS, nothing elsewhere (D-164).
            let inset = platform::place_top_bar(ctx, bar);
            let left = ui
                .scope_builder(
                    UiBuilder::new()
                        .max_rect(bar)
                        .layout(Layout::left_to_right(Align::Center)),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        ui.add_space(inset + t::GAP + 2.0);
                        ui.image((logo.id(), vec2(18.0, 18.0)));
                        ui.add_space(t::SMALL + 2.0);
                        menus(ui, shell, emit);
                        ui.cursor().left()
                    },
                )
                .inner;

            let (right, max) = ui
                .scope_builder(
                    UiBuilder::new()
                        .max_rect(bar)
                        .layout(Layout::right_to_left(Align::Center)),
                    |ui| {
                        let max = if shell.custom_frame {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            if caption(
                                ui,
                                icons::X,
                                &i18n::t("menu-close"),
                                false,
                                Some(t::CLOSE_HOVER),
                            )
                            .clicked()
                            {
                                emit(Intent::Exit);
                            }
                            let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                            let (glyph, title) = if maximized {
                                (icons::COPY, i18n::t("menu-restore"))
                            } else {
                                (icons::SQUARE, i18n::t("menu-maximize"))
                            };
                            let max =
                                caption(ui, glyph, &title, platform::maximize_hovered(), None);
                            if max.clicked() {
                                ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                            }
                            if caption(ui, icons::MINUS, &i18n::t("menu-minimize"), false, None)
                                .clicked()
                            {
                                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                            }
                            max.rect
                        } else {
                            Rect::NOTHING
                        };
                        (ui.cursor().right(), max)
                    },
                )
                .inner;

            // Everything between the menus and the window buttons drags the window, so
            // the hint bar and the project name are painted, never interactive (D-57).
            let drag = Rect::from_min_max(pos2(left, bar.top()), pos2(right, bar.bottom()));
            let p = ui.painter().with_clip_rect(drag);
            let title = match shell.project() {
                Some(project) if project.dirty => format!("{}  •", project.project.name),
                Some(project) => project.project.name.clone(),
                None => "hitsounds-rs".to_owned(),
            };
            let galley = p.layout_no_wrap(
                title,
                egui::FontId::proportional(12.0),
                if shell.project().is_some_and(|project| project.dirty) {
                    t::TEXT
                } else {
                    t::MUTED
                },
            );
            let title_width = galley.size().x.min(drag.width() * 0.4);
            let title_left = drag.right() - t::SPACE - title_width;
            p.with_clip_rect(Rect::from_min_max(
                pos2(title_left, drag.top()),
                pos2(drag.right() - t::SPACE, drag.bottom()),
            ))
            .galley(
                pos2(title_left, drag.center().y - galley.size().y / 2.0),
                galley,
                t::MUTED,
            );
            let room = Rect::from_min_max(
                pos2(left + t::SPACE, bar.top()),
                pos2(title_left - t::GUTTER, bar.bottom()),
            );
            if room.width() > 120.0 {
                p.vline(
                    left + 5.0,
                    bar.shrink2(vec2(0.0, 9.0)).y_range(),
                    t::stroke(t::EDGE),
                );
                ui.scope_builder(
                    UiBuilder::new()
                        .max_rect(room)
                        .layout(Layout::left_to_right(Align::Center)),
                    |ui| {
                        ui.set_clip_rect(room);
                        widgets::show_hint(ui, shell.hint);
                    },
                );
            }
            if shell.custom_frame {
                platform::layout(drag, max, ctx.pixels_per_point());
            }
            if platform::BAR_MOVES_WINDOW {
                // macOS has no title bar left above the app, so the empty part of the top
                // bar moves the window, and a double-click zooms it, as a title bar does
                // (D-164). The hint bar and the name are painted, so they take part.
                let response =
                    ui.interact(drag, ui.id().with("window-drag"), Sense::click_and_drag());
                if response.double_clicked() {
                    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                } else if response.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                }
            }
        });
}

fn caption(
    ui: &mut Ui,
    glyph: &str,
    label: &str,
    native_hover: bool,
    hover_colour: Option<Color32>,
) -> Response {
    ui.scope(|ui| {
        let visuals = ui.visuals_mut();
        let hovered = hover_colour.unwrap_or(t::RAISED);
        visuals.widgets.inactive.weak_bg_fill = if native_hover { hovered } else { t::CHROME };
        visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
        visuals.widgets.inactive.corner_radius = 0.into();
        visuals.widgets.hovered.corner_radius = 0.into();
        visuals.widgets.active.corner_radius = 0.into();
        visuals.widgets.hovered.weak_bg_fill = hovered;
        visuals.widgets.hovered.bg_stroke = t::stroke(hovered);
        let response = ui.add(
            Button::new(t::icon(glyph).size(14.0))
                .min_size(vec2(t::CAPTION_WIDTH, t::TITLE_HEIGHT)),
        );
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
        response.on_hover_text(label)
    })
    .inner
}

/// A hover text with the action's current key, if it has one (D-92).
fn shortcut_hint(text: &str, action: Action) -> String {
    match keys::label(action) {
        "" => text.to_owned(),
        key => format!("{text} ({key})"),
    }
}

/// One menu row. Closes the menu when chosen.
fn item(ui: &mut Ui, label: &str, shortcut: &str, enabled: bool) -> bool {
    row(ui, false, label, shortcut, enabled)
}

/// A menu row with a check mark for a setting that is on.
fn check(ui: &mut Ui, on: bool, label: &str, shortcut: &str, enabled: bool) -> bool {
    row(ui, on, label, shortcut, enabled)
}

/// Every row keeps the check column, so labels line up whether or not a menu has checks.
fn row(ui: &mut Ui, on: bool, label: &str, shortcut: &str, enabled: bool) -> bool {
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

/// File, Edit, View, Tools, Help. Every action in the app is listed here by name, with
/// its shortcut, so nothing depends on knowing an icon (D-61).
fn menus(ui: &mut Ui, shell: &Shell<'_>, emit: Emit<'_>) {
    let ok = shell.available;
    let project = shell.project();
    let open = ok && project.is_some();
    let editor = shell.editor.filter(|_| open);
    let editing = editor.is_some();

    menu(ui, &i18n::t("menu-file"), |ui| {
        if item(
            ui,
            &i18n::t("menu-new-project-from-mapset"),
            keys::label(Action::NewProject),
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
            keys::label(Action::OpenProject),
            ok,
        ) {
            emit(Intent::Job(Job::Open));
        }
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
        ui.separator();
        if item(
            ui,
            &i18n::t("menu-save-project"),
            keys::label(Action::Save),
            open,
        ) {
            emit(Intent::Job(Job::Save));
        }
        if item(
            ui,
            &i18n::t("menu-close-project"),
            keys::label(Action::CloseProject),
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
            keys::label(Action::Export),
            editing,
        ) {
            emit(Intent::OpenExport);
        }
        // §12.9: a MIDI file imports into the open project, on the open layer.
        if item(ui, &i18n::t("menu-import-midi"), "", editing) {
            emit(Intent::Job(Job::ImportMidi(None)));
        }
        // §13.4: a hitsounded difficulty imports into the open project's base layer.
        if item(
            ui,
            &i18n::t("menu-import-hitsounds-from-a-difficulty"),
            "",
            editing,
        ) {
            emit(Intent::Job(Job::HitsoundImport(None)));
        }
        // §12.12: reload, edit and unlink linked MIDI files.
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
            keys::label(Action::Settings),
            true,
        ) {
            emit(Intent::Show(Dialog::Settings));
        }
        ui.separator();
        if item(ui, &i18n::t("menu-exit"), keys::exit_label(), true) {
            emit(Intent::Exit);
        }
    });

    menu(ui, &i18n::t("menu-edit"), |ui| {
        if item(
            ui,
            &i18n::t("menu-undo"),
            keys::label(Action::Undo),
            open && project.is_some_and(|p| p.can_undo),
        ) {
            emit(Intent::Job(Job::History { redo: false }));
        }
        if item(
            ui,
            &i18n::t("menu-redo"),
            keys::label(Action::Redo),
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
            keys::label(Action::SelectAll),
            editing,
        ) {
            emit(Intent::Editor(Act::SelectAll));
        }
        if item(ui, &i18n::t("menu-deselect"), "Esc", selected) {
            emit(Intent::Editor(Act::Deselect));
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
            keys::label(Action::DeleteSelection),
            selected,
        ) {
            emit(Intent::Editor(Act::DeleteSelection));
        }
        ui.separator();
        if item(
            ui,
            &if clips {
                i18n::t("menu-cut-clips")
            } else {
                label("menu-cut-selected-hits", "piano-cut-selected")
            },
            keys::cut_label(),
            selected,
        ) {
            emit(Intent::Editor(Act::Cut));
        }
        if item(
            ui,
            &if clips {
                i18n::t("menu-copy-clips")
            } else {
                label("menu-copy-selected-hits", "piano-copy-selected")
            },
            keys::copy_label(),
            selected,
        ) {
            emit(Intent::Editor(Act::Copy));
        }
        let copied = editor.is_some_and(|status| status.copied > 0);
        if item(
            ui,
            &i18n::t("menu-paste-at-the-playhead"),
            keys::paste_label(),
            editing && copied,
        ) {
            emit(Intent::Editor(Act::Paste));
        }
        ui.separator();
        let channel = editor.and_then(|status| status.channel);
        if item(
            ui,
            &label("menu-place-hit-at-the-playhead", "piano-place-at-playhead"),
            keys::label(Action::PlaceHit),
            channel.is_some() && (!editing_notes || base),
        ) {
            emit(Intent::Editor(Act::PlaceAtPlayhead));
        }
        // §12.5: Group selection sits in the Edit menu while the piano roll is open.
        if editor.is_some_and(|status| status.piano) {
            let notes = editor.map_or(0, |status| status.notes);
            if item(
                ui,
                &i18n::t("menu-group-selected-notes-into-moments"),
                keys::label(Action::GroupNotes),
                base && notes >= 2,
            ) {
                emit(Intent::Editor(Act::GroupNotes));
            }
        }
        ui.separator();
        // D-183: patterns are found by name, not only by a right-click on empty lane.
        let hits = editor.is_some_and(|status| status.selected_hits > 0);
        if item(ui, &i18n::t("menu-make-pattern"), "", base && hits) {
            emit(Intent::Editor(Act::MakePattern));
        }
        if item(ui, &i18n::t("menu-new-pattern"), "", base) {
            emit(Intent::Editor(Act::NewPattern));
        }
        // D-206
        if item(
            ui,
            &i18n::t("menu-duplicate-clip"),
            keys::label(Action::DuplicateClip),
            base && clips,
        ) {
            emit(Intent::Editor(Act::DuplicateClip));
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
            emit(Intent::Editor(Act::LoopPattern));
        }
        ui.separator();
        if item(ui, &i18n::t("menu-add-channel"), "", editing) {
            emit(Intent::Job(Job::AddChannel));
        }
        // D-155: four skin-default channels in one undo step.
        if item(ui, &i18n::t("menu-add-starter-drum-kit"), "", editing) {
            emit(Intent::Job(Job::AddStarterKit));
        }
        if item(
            ui,
            &i18n::t("menu-rename-selected-channel"),
            "",
            channel.is_some(),
        ) && let Some(id) = channel
        {
            emit(Intent::Editor(Act::Rename(id)));
        }
        // D-179, D-185: the channel's volume curve on the Hit volume lane.
        if item(
            ui,
            &i18n::t("menu-edit-volume-curve"),
            "",
            channel.is_some(),
        ) && let Some(id) = channel
        {
            emit(Intent::Editor(Act::EditLevel(Some(id))));
        }
    });

    menu(ui, &i18n::t("menu-view"), |ui| {
        for panel in Panel::ALL {
            let on = editor.is_some_and(|status| status.open(panel));
            if check(ui, on, &panel.label(), panel.shortcut(), editing) {
                emit(Intent::Editor(Act::Toggle(panel)));
            }
        }
        ui.separator();
        if item(
            ui,
            &i18n::t("menu-zoom-in"),
            &keys::t("menu-zoom-in-gesture"),
            editing,
        ) {
            emit(Intent::Editor(Act::ZoomIn));
        }
        if item(
            ui,
            &i18n::t("menu-zoom-out"),
            &keys::t("menu-zoom-out-gesture"),
            editing,
        ) {
            emit(Intent::Editor(Act::ZoomOut));
        }
        if item(ui, &i18n::t("menu-fit-the-whole-song"), "", editing) {
            emit(Intent::Editor(Act::Fit));
        }
        if check(
            ui,
            editor.is_some_and(|status| status.follow),
            &i18n::t("menu-follow-the-playhead"),
            "",
            editing,
        ) {
            emit(Intent::Editor(Act::Follow));
        }
        // D-122: the lanes scroll under a still playhead, as in the osu! editor.
        if check(
            ui,
            editor.is_some_and(|status| status.keep_playhead),
            &i18n::t("menu-keep-the-playhead-in-place"),
            "",
            editing && editor.is_some_and(|status| status.follow),
        ) {
            emit(Intent::Editor(Act::KeepPlayhead));
        }
        if check(
            ui,
            editor.is_some_and(|status| status.waveform),
            &i18n::t("menu-show-the-waveform"),
            keys::label(Action::ToggleWaveform),
            editing,
        ) {
            emit(Intent::Editor(Act::Waveform));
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
            emit(Intent::Editor(Act::ClipsStrip));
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
            emit(Intent::Editor(Act::FoldGroups(true)));
        }
        if item(
            ui,
            &i18n::t("menu-expand-all-groups"),
            "",
            editing && groups.iter().any(|g| g.folded),
        ) {
            emit(Intent::Editor(Act::FoldGroups(false)));
        }
        let resized =
            project.is_some_and(|p| p.project.channels.iter().any(|c| c.row_height.is_some()));
        if item(
            ui,
            &i18n::t("menu-reset-all-row-heights"),
            "",
            editing && resized,
        ) {
            emit(Intent::Editor(Act::ResetRowHeights));
        }
        ui.separator();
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
        ui.separator();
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
                    keys::label(Action::ScaleUp),
                    next.is_some(),
                ) {
                    emit(Intent::Job(Job::UiScale(next)));
                }
                let next = t::step_scale(ui.ctx(), scale, false);
                if item(
                    ui,
                    &i18n::t("menu-smaller"),
                    keys::label(Action::ScaleDown),
                    next.is_some(),
                ) {
                    emit(Intent::Job(Job::UiScale(next)));
                }
                ui.separator();
                for option in t::UI_SCALES {
                    let shortcut = if option == 1.0 {
                        keys::label(Action::ScaleReset)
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
        ui.separator();
        if item(
            ui,
            &i18n::t("menu-command-palette"),
            keys::label(Action::Palette),
            true,
        ) {
            emit(Intent::Show(Dialog::Palette));
        }
    });

    menu(ui, &i18n::t("menu-tools"), |ui| {
        for tool in Tool::ALL {
            let on = editor.is_some_and(|status| status.tool == tool);
            if check(ui, on, &tool.label(), tool.shortcut(), editing) {
                emit(Intent::Editor(Act::Tool(tool)));
            }
        }
        ui.separator();
        ui.add_enabled_ui(editing, |ui| {
            submenu(ui, &i18n::t("menu-snap"), |ui| {
                for divisor in DIVISORS {
                    let on = editor.is_some_and(|status| status.divisor == divisor);
                    if check(ui, on, &format!("1/{divisor}"), "", true) {
                        emit(Intent::Editor(Act::Snap(divisor)));
                    }
                }
            });
            submenu(ui, &i18n::t("menu-listen-to"), |ui| {
                let Some(project) = project else {
                    return;
                };
                let stems = project.stem_ready && project.project.audio.monitor == Monitor::Stems;
                let toggle = keys::label(Action::ToggleMonitor);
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
            });
        });
        ui.separator();
        let reviewing = editing && project.is_some_and(|p| p.layer.file.is_some());
        if item(
            ui,
            &i18n::t("menu-next-issue"),
            keys::label(Action::NextIssue),
            reviewing,
        ) {
            emit(Intent::StepIssue { backwards: false });
        }
        if item(
            ui,
            &i18n::t("menu-previous-issue"),
            keys::label(Action::PreviousIssue),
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
            keys::label(Action::PreviousBookmark),
            bookmarked,
        ) {
            emit(Intent::Editor(Act::PreviousBookmark));
        }
        if item(
            ui,
            &i18n::t("menu-next-bookmark"),
            keys::label(Action::NextBookmark),
            bookmarked,
        ) {
            emit(Intent::Editor(Act::NextBookmark));
        }
        ui.separator();
        if item(
            ui,
            &i18n::t("menu-go-to-the-start"),
            keys::label(Action::GoToStart),
            editing,
        ) {
            emit(Intent::Transport(Transport::Seek { ms: 0.0 }));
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
    });

    menu(ui, &i18n::t("menu-help"), |ui| {
        if item(
            ui,
            &i18n::t("menu-gestures-and-shortcuts"),
            keys::label(Action::Help),
            true,
        ) {
            emit(Intent::Show(Dialog::Help));
        }
        if item(
            ui,
            &i18n::t("menu-command-palette"),
            keys::label(Action::Palette),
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
    });
}

pub fn path_label(ui: &mut Ui, path: &Path) {
    let path = path.to_string_lossy();
    let display = if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else {
        path.strip_prefix(r"\\?\").unwrap_or(&path).to_owned()
    };
    ui.add(egui::Label::new(t::muted(&display)).truncate())
        .on_hover_text(display);
}

pub fn status(
    ctx: &Context,
    state: Option<&Snapshot>,
    busy: Option<Busy>,
    reduced: bool,
    timeline: Option<(&str, Status)>,
    emit: Emit<'_>,
) {
    egui::TopBottomPanel::bottom("status")
        .exact_height(t::STATUS_HEIGHT)
        .frame(
            Frame::new()
                .fill(t::CHROME)
                .inner_margin(Margin::symmetric(t::SPACE as i8, 0)),
        )
        .show(ctx, |ui| {
            let bar = ui.max_rect();
            ui.painter().hline(
                bar.expand2(vec2(t::SPACE, 0.0)).x_range(),
                bar.top(),
                t::stroke(t::EDGE),
            );
            let width = ui.available_width();
            ui.allocate_ui_with_layout(
                vec2(width, t::STATUS_HEIGHT),
                Layout::left_to_right(Align::Center),
                |ui| {
                    if let Some(busy) = busy {
                        activity(ui, reduced);
                        ui.label(t::meta(busy.label(), t::MUTED));
                    } else if let Some(project) = state.and_then(|state| state.active.as_ref()) {
                        let (label, colour) = if project.dirty {
                            (i18n::t("status-unsaved-changes"), t::WARNING)
                        } else {
                            (i18n::t("status-saved"), t::DIM)
                        };
                        ui.label(t::meta(label, colour));
                    } else {
                        ui.label(t::meta(i18n::t("status-no-project-open"), t::DIM));
                    }
                    if let Some(state) = state {
                        let warnings = usize::from(state.warning.is_some())
                            + state.active.as_ref().map_or(0, |p| p.warnings.len());
                        if warnings > 0 {
                            let text = i18n::tf("status-warnings", &[("count", warnings.into())]);
                            let response = ui.add(
                                Button::new((
                                    t::icon(icons::WARNING).size(t::META_SIZE).color(t::WARNING),
                                    t::meta(text, t::WARNING),
                                ))
                                .frame(false),
                            );
                            if widgets::describe(response, &i18n::t("status-show-the-warnings"), "")
                                .clicked()
                            {
                                emit(Intent::Show(Dialog::Warnings));
                            }
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some((hover, status)) = timeline {
                            let snap =
                                i18n::tf("status-snap", &[("divisor", status.divisor.into())]);
                            ui.label(t::meta(snap, t::DIM));
                            ui.label(t::meta("·", t::EDGE_STRONG));
                            ui.label(t::meta(status.tool.label(), t::DIM));
                            if status.selected() > 0 {
                                ui.label(t::meta("·", t::EDGE_STRONG));
                                ui.label(t::meta(
                                    i18n::tf(
                                        "status-selected",
                                        &[("count", status.selected().into())],
                                    ),
                                    t::ACCENT,
                                ));
                            }
                            if !hover.is_empty() {
                                ui.label(t::meta("·", t::EDGE_STRONG));
                                ui.add(egui::Label::new(t::meta(hover, t::MUTED)).truncate());
                            }
                        }
                    });
                },
            );
        });
}

pub fn activity(ui: &mut Ui, reduced: bool) {
    if reduced {
        ui.label(t::icon(icons::CIRCLE_NOTCH).color(t::ACCENT));
    } else {
        ui.add(egui::Spinner::new().size(t::ICON_SIZE).color(t::ACCENT));
    }
}

pub fn landing(
    ui: &mut Ui,
    logo: &TextureHandle,
    state: &Snapshot,
    available: bool,
    entrance: f32,
    emit: Emit<'_>,
) {
    ui.add_space(t::SLIDE * (1.0 - entrance));
    ui.set_opacity(0.82 + entrance * 0.18);
    let wide = ui.available_width() >= t::TWO_COLUMN_WIDTH;
    t::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        if wide {
            ui.columns(2, |cols| {
                hero(&mut cols[0], state, available, emit);
                signal_art(&mut cols[1]);
            });
        } else {
            hero(ui, state, available, emit);
        }
    });
    ui.add_space(t::GAP);
    if wide {
        ui.columns(2, |cols| {
            cols[0].spacing_mut().item_spacing.x = t::GUTTER;
            setup(&mut cols[0], state, available, emit);
            recent(&mut cols[1], logo, state, available, emit);
        });
    } else {
        setup(ui, state, available, emit);
        recent(ui, logo, state, available, emit);
    }
}

fn hero(ui: &mut Ui, state: &Snapshot, available: bool, emit: Emit<'_>) {
    ui.set_min_height(t::HERO_HEIGHT);
    ui.add_space(t::GAP);
    ui.label(t::display("hitsounds-rs", t::HERO_SIZE));
    ui.label(t::muted(i18n::t("home-a-hitsound-workspace-for-osu")));
    ui.add_space(t::SPACE);
    ui.add_enabled_ui(available, |ui| {
        ui.horizontal_wrapped(|ui| {
            let (glyph, label, action) = if state.skin_ready {
                (
                    icons::FILE_PLUS,
                    i18n::t("home-new-project-from-mapset"),
                    Job::Create,
                )
            } else {
                (
                    icons::FOLDER_PLUS,
                    i18n::t("home-set-skin-folder"),
                    Job::ChooseSkin,
                )
            };
            if t::primary(ui, (t::icon(glyph), label)).clicked() {
                emit(Intent::Job(action));
            }
            if ui
                .button((t::icon(icons::FOLDER_OPEN), i18n::t("home-open-project")))
                .on_hover_text(shortcut_hint(
                    &i18n::t("home-open-project-json"),
                    Action::OpenProject,
                ))
                .clicked()
            {
                emit(Intent::Job(Job::Open));
            }
            if state.skin_ready
                && ui
                    .button((
                        t::icon(icons::FILE_ARROW_DOWN),
                        i18n::t("home-start-from-hitsounds"),
                    ))
                    .on_hover_text(i18n::t("home-start-a-project-from-a"))
                    .clicked()
            {
                emit(Intent::Job(Job::ImportHitsounds(None)));
            }
        });
    });
}

fn signal_art(ui: &mut Ui) {
    let (rect, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), t::HERO_HEIGHT), Sense::hover());
    let p = ui.painter();
    p.rect(
        rect,
        t::CARD_RADIUS,
        t::STAGE,
        t::stroke(t::EDGE),
        StrokeKind::Inside,
    );
    let plot = rect.shrink2(vec2(t::GUTTER, t::GUTTER + t::GAP));
    let cell = plot.width() / 16.0;
    for tick in 0..=16 {
        let x = plot.left() + cell * tick as f32;
        p.vline(
            x,
            plot.y_range(),
            t::stroke(if tick % 4 == 0 { t::EDGE } else { t::GRID }),
        );
    }
    for row in 0..=4 {
        let y = plot.top() + plot.height() * row as f32 / 4.0;
        p.hline(plot.x_range(), y, t::stroke(t::GRID));
    }
    for (row, beats) in [
        (0, &[0.7, 4.3, 8.7, 12.3][..]),
        (1, &[2.5, 6.5, 10.5, 14.5]),
        (2, &[0.7, 2.5, 4.3, 6.5, 8.7, 10.5, 12.3, 14.5]),
        (3, &[2.5, 6.5, 8.7, 14.5]),
    ] {
        let colour = if row == 3 { t::DIFFICULTY } else { t::ACCENT };
        for &beat in beats {
            let x = plot.left() + cell * beat;
            let y = plot.top() + plot.height() * (row as f32 + 0.5) / 4.0;
            let hit = Rect::from_center_size(
                pos2(x, y),
                vec2(t::SMALL + t::HAIRLINE, t::GUTTER - row as f32),
            );
            p.rect_filled(
                hit,
                t::SMALL,
                colour.gamma_multiply(if x < plot.center().x { 0.50 } else { 0.90 }),
            );
        }
    }
    let x = plot.left() + cell * 8.7;
    p.vline(x, plot.y_range(), t::stroke(t::ACCENT));
    p.text(
        pos2(plot.left(), rect.top() + t::SPACE),
        Align2::LEFT_TOP,
        i18n::t("home-base-layer"),
        egui::FontId::monospace(t::META_SIZE),
        t::DIM,
    );
    p.text(
        pos2(plot.right(), rect.bottom() - t::SPACE),
        Align2::RIGHT_BOTTOM,
        i18n::t("home-difficulty-layer"),
        egui::FontId::monospace(t::META_SIZE),
        t::DIFFICULTY,
    );
}

/// One row of the Home setup card (D-161).
struct SetupRow {
    name: String,
    detail: String,
    done: bool,
    button: String,
    job: Job,
}

/// Draws a setup row. A finished row gets a check; an unfinished required row a hollow
/// circle and an optional extra a dashed one, never a step number (D-161).
fn setup_row(ui: &mut Ui, available: bool, required: bool, row: SetupRow, emit: Emit<'_>) {
    ui.separator();
    ui.horizontal(|ui| {
        if row.done {
            ui.label(t::icon(icons::CHECK).size(t::META_SIZE).color(t::ACCENT));
        } else if required {
            ui.label(t::icon(icons::CIRCLE).size(t::META_SIZE).color(t::MUTED));
        } else {
            ui.label(
                t::icon(icons::CIRCLE_DASHED)
                    .size(t::META_SIZE)
                    .color(t::DIM),
            );
        }
        // Room for the action as it reads in this language, never less than the usual
        // column, so a longer button never covers the text (design.md §15.3).
        let action = if row.done {
            widgets::text_width(ui, &i18n::t("home-ready"), FontId::monospace(t::META_SIZE))
        } else {
            widgets::button_width(ui, &row.button)
        };
        let text_width = (ui.available_width() - action.max(t::SETUP_ACTION_WIDTH) - t::GAP)
            .max(t::MIN_ROW_LABEL_WIDTH);
        ui.allocate_ui_with_layout(
            vec2(text_width, t::ITEM_HEIGHT),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(text_width);
                ui.add_space(t::SMALL);
                ui.add(egui::Label::new(t::display(&row.name, t::TITLE_SIZE)).truncate());
                ui.add(egui::Label::new(t::muted(&row.detail).size(t::META_SIZE)).truncate());
            },
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if row.done {
                ui.label(t::meta(i18n::t("home-ready"), t::MUTED));
            } else if ui.add_enabled(available, Button::new(row.button)).clicked() {
                emit(Intent::Job(row.job));
            }
        });
    });
}

/// D-161: *Required* (skin samples, Songs folder) and *Optional extras* (library, drum
/// separation, keysounds). Once the required part is ready the card folds into one
/// summary row, so *Recent projects* is what a returning user sees first.
fn setup(ui: &mut Ui, state: &Snapshot, available: bool, emit: Emit<'_>) {
    let has_library = !state.settings.library.is_empty();
    // D-115: keysounds are optional, but a new user should learn they exist here.
    let has_kits = state
        .library
        .as_ref()
        .is_some_and(|folders| folders.iter().any(|f| !f.kits.is_empty()));
    let has_soundfonts = !state.soundfonts.is_empty();
    let has_keysounds = has_kits || has_soundfonts;
    // Both Required rows are checked, so the summary never says Ready over an unchecked one.
    let required_ready = state.skin_ready && state.songs_dir.is_some();
    let extras = [has_library, state.model_ready, has_keysounds];
    let extras_done = extras.iter().filter(|&&done| done).count();
    // The viewer's choice while setup is ready; an unfinished setup is always open.
    let expanded_id = Id::new("home-setup-expanded");
    let expanded: bool = ui.data(|d| d.get_temp(expanded_id)).unwrap_or(false);
    let open = !required_ready || expanded;
    t::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        if required_ready {
            ui.horizontal(|ui| {
                ui.label(t::icon(icons::CHECK).color(t::ACCENT));
                ui.vertical(|ui| {
                    ui.label(t::display(i18n::t("home-setup-ready"), t::TITLE_SIZE));
                    ui.label(
                        t::muted(i18n::tf(
                            "home-extras-set-up",
                            &[("done", extras_done.into()), ("total", extras.len().into())],
                        ))
                        .size(t::META_SIZE),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = if open {
                        i18n::t("home-collapse")
                    } else {
                        i18n::t("home-configure")
                    };
                    if ui.button(label).clicked() {
                        ui.data_mut(|d| d.insert_temp(expanded_id, !expanded));
                    }
                });
            });
        } else {
            ui.label(t::display(i18n::t("home-get-set-up"), t::HEADING_SIZE));
            ui.label(t::muted(i18n::t("home-choose-your-samples-then-open")));
        }
        if !open {
            return;
        }
        ui.add_space(t::SMALL);
        ui.label(t::meta(i18n::t("home-required"), t::DIM));
        setup_row(
            ui,
            available,
            true,
            SetupRow {
                name: i18n::t("home-skin-samples"),
                detail: if state.skin_ready {
                    i18n::t("home-default-samples-configured")
                } else {
                    i18n::t("home-for-default-hitsounds-in-preview")
                },
                done: state.skin_ready,
                button: i18n::t("home-choose-folder"),
                job: Job::ChooseSkin,
            },
            emit,
        );
        setup_row(
            ui,
            available,
            true,
            SetupRow {
                name: i18n::t("home-osu-songs-folder"),
                detail: if state.songs_dir.is_some() {
                    i18n::t("home-mapsets-can-be-picked-by")
                } else {
                    i18n::t("home-pick-mapsets-by-name-instead")
                },
                done: state.songs_dir.is_some(),
                button: i18n::t("home-choose-folder"),
                job: Job::ChooseSongs,
            },
            emit,
        );
        ui.add_space(t::SPACE);
        ui.label(t::meta(i18n::t("home-optional-extras"), t::DIM));
        setup_row(
            ui,
            available,
            false,
            SetupRow {
                name: i18n::t("home-sample-library"),
                detail: if has_library {
                    i18n::t("home-library-folders-configured")
                } else {
                    i18n::t("home-optional-folders-for-your-own")
                },
                done: has_library,
                button: i18n::t("home-add-folder"),
                job: Job::AddLibrary,
            },
            emit,
        );
        setup_row(
            ui,
            available,
            false,
            SetupRow {
                name: i18n::t("home-drum-separation"),
                detail: if state.model_ready {
                    i18n::t("home-drums-model-configured")
                } else if state.made_model.is_some() {
                    i18n::t("home-the-model-script-made-a")
                } else {
                    i18n::t("home-separate-drum-stems-in-the")
                },
                done: state.model_ready,
                // D-121: new users have no model file, so the row starts the script.
                button: if state.made_model.is_some() {
                    i18n::t("home-use-model")
                } else {
                    i18n::t("home-make-model")
                },
                job: state
                    .made_model
                    .clone()
                    .map_or(Job::MakeModelScript, |made| Job::ChooseModel(Some(made))),
            },
            emit,
        );
        setup_row(
            ui,
            available,
            false,
            SetupRow {
                name: i18n::t("home-keysounds"),
                detail: match (has_kits, has_soundfonts) {
                    (true, true) => i18n::t("home-kits-in-your-library-and"),
                    (true, false) => i18n::t("home-keysound-kits-found-in-your"),
                    (false, true) => i18n::t("home-soundfonts-added-for-instrument-channels"),
                    (false, false) => i18n::t("home-kits-or-a-soundfont-for"),
                },
                done: has_keysounds,
                button: i18n::t("home-add-soundfont"),
                job: Job::AddSoundFont(None),
            },
            emit,
        );
    });
}

fn recent(ui: &mut Ui, logo: &TextureHandle, state: &Snapshot, available: bool, emit: Emit<'_>) {
    t::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(t::display(i18n::t("home-recent-projects"), t::HEADING_SIZE));
        if state.settings.recent.is_empty() {
            ui.label(t::muted(i18n::t("home-projects-you-open-will-appear")));
            ui.add_space(t::SPACE);
            Frame::new()
                .fill(t::STAGE)
                .corner_radius(t::CONTROL_RADIUS)
                .inner_margin(t::GUTTER)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.image((logo.id(), vec2(t::CONTROL_HEIGHT, t::CONTROL_HEIGHT)));
                        ui.vertical(|ui| {
                            ui.label(t::display(
                                i18n::t("home-pick-up-where-you-left"),
                                t::TITLE_SIZE,
                            ));
                            ui.label(t::muted(i18n::t("home-open-a-project-json-to")));
                        });
                    });
                });
        } else {
            ui.label(t::muted(i18n::t("home-open-a-saved-session")));
            ui.add_space(t::SMALL);
            for (project, exists) in state.settings.recent.iter().zip(&state.recent_exists) {
                ui.push_id(&project.file, |ui| {
                    ui.separator();
                    ui.horizontal(|ui| {
                        let width = (ui.available_width() - t::CONTROL_HEIGHT - t::GAP)
                            .max(t::MIN_ROW_LABEL_WIDTH);
                        let glyph = if *exists {
                            icons::FILE_AUDIO
                        } else {
                            icons::WARNING
                        };
                        let response = ui.add_enabled(
                            available && *exists,
                            Button::new((t::icon(glyph), project.name.as_str()))
                                .min_size(vec2(width, t::CONTROL_HEIGHT))
                                .truncate(),
                        );
                        let response = if *exists {
                            response.on_hover_text(project.file.display().to_string())
                        } else {
                            response.on_disabled_hover_text(i18n::t("home-project-file-is-missing"))
                        };
                        if response.clicked() {
                            emit(Intent::Job(Job::OpenRecent(project.file.clone())));
                        }
                        if ui
                            .add_enabled_ui(available, |ui| {
                                t::icon_button(
                                    ui,
                                    icons::X,
                                    &i18n::t("home-remove-from-recent-projects"),
                                )
                            })
                            .inner
                            .clicked()
                        {
                            emit(Intent::Job(Job::ForgetRecent(project.file.clone())));
                        }
                    });
                    if !exists {
                        ui.label(t::meta(i18n::t("home-project-file-missing"), t::WARNING));
                    }
                });
            }
        }
    });
}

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
                                    t::muted(crate::notices::session(warning)).color(t::WARNING),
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

/// Settings that belong to this project file: its mapset, drum stem and fallback.
fn project_settings(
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
            if let Some(set) = widgets::segmented(ui, current.sample_set, &segments, true) {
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
            if let Some(fixed) = widgets::segmented(ui, fixed, &segments, true) {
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
    fn label(self) -> String {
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
                keys::t("project-onnx-runtime-onnxruntime-dll-is")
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

/// D-150: the Language picker, pinned above the App settings tabs so it is on every
/// tab. Each language is listed in its own name, and the label keeps the English word
/// beside the translated one, so anyone lost in an unfamiliar language can get back.
fn language_picker(ui: &mut Ui, state: &Snapshot, emit: Emit<'_>) {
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
fn settings_tab_bar(ui: &mut Ui) -> SettingsTab {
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

fn settings(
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

fn settings_tab_id() -> Id {
    Id::new("settings-tab")
}

fn help_tab_id() -> Id {
    Id::new("help-tab")
}

/// Forgets which tab each modal was left on, so the next one opens on its first tab:
/// *Setup & Libraries* for App settings, *Shortcuts & gestures* for Help (D-161).
pub fn reset_modal_tabs(ctx: &Context) {
    ctx.data_mut(|d| {
        d.remove::<SettingsTab>(settings_tab_id());
        d.remove::<HelpTab>(help_tab_id());
    });
}

/// Makes App settings open on `tab` (D-161), for a link that points at one setting.
pub fn show_settings_tab(ctx: &Context, tab: SettingsTab) {
    ctx.data_mut(|d| d.insert_temp(settings_tab_id(), tab));
}

/// A modal's row of tabs. The choice lives in egui temp data under `id`, so it is kept
/// while the modal stays open. Returns the shown tab and whether the click changed it.
fn tab_bar<T>(ui: &mut Ui, id: Id, default: T, tabs: &[(T, String, String)]) -> (T, bool)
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

/// *Setup & Libraries* tab: every folder and file the app reads (D-161).
fn library_settings(ui: &mut Ui, state: &Snapshot, emit: Emit<'_>) {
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
                        keys::t("settings-no-osu-install-was-found"),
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
                    .button(keys::t("settings-use-the-osu-install"))
                    .on_hover_text(keys::t("settings-forget-this-folder-and-use"))
                    .clicked()
            {
                emit(Intent::Job(Job::ClearSongs));
            }
        });
    });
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
    // D-100: SoundFonts are a list in app settings, never bundled.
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
                keys::t("settings-onnx-runtime-onnxruntime-dll-is"),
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
            ui.label(keys::t("settings-make-drums-model-ps1-made"));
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
            ui.label(keys::t("settings-1-write-the-script-explorer"));
            if ui
                .button((
                    t::icon(icons::TERMINAL_WINDOW),
                    i18n::t("settings-make-the-model-script"),
                ))
                .clicked()
            {
                emit(Intent::Job(Job::MakeModelScript));
            }
            ui.label(keys::t("settings-2-right-click-make-drums"));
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
        widgets::help(ui, &keys::t("settings-adding-a-volume-point-takes"));
        let mut on = state.settings.plain_click_adds_volume();
        if ui
            .checkbox(&mut on, i18n::t("settings-add-volume-points-with-a"))
            .changed()
        {
            emit(Intent::Job(Job::PlainClickVolume(on)));
        }
    });
    // D-194 (issue #4): off by default, so the bar seeks as D-172 built it.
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
        widgets::help(ui, &keys::t("settings-makes-text-and-controls-larger"));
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

/// The action waiting for a new key, with the pass it was last drawn in, so a capture
/// left open when the dialog closed does not come back with it.
fn capture_id() -> Id {
    Id::new("keybind-capture")
}

fn note_id() -> Id {
    Id::new("keybind-note")
}

fn capturing(ui: &Ui) -> Option<Action> {
    let pass = ui.ctx().cumulative_pass_nr();
    ui.data(|d| d.get_temp::<(Action, u64)>(capture_id()))
        .filter(|&(_, seen)| seen + 1 >= pass)
        .map(|(action, _)| action)
}

fn stop_capture(ui: &Ui) {
    ui.data_mut(|d| d.remove::<(Action, u64)>(capture_id()));
}

/// While a row waits for a key, takes the next key press out of the frame's input and
/// binds it (D-92). Esc cancels; clipboard keys and other fixed keys are refused with
/// a note.
fn capture_key(ui: &mut Ui, emit: Emit<'_>) {
    let Some(action) = capturing(ui) else {
        stop_capture(ui);
        return;
    };
    let pass = ui.ctx().cumulative_pass_nr();
    ui.data_mut(|d| d.insert_temp(capture_id(), (action, pass)));
    enum Pressed {
        Key(egui::Key, egui::Modifiers),
        Clipboard,
    }
    let pressed = ui.input_mut(|i| {
        let mut pressed = None;
        i.events.retain(|event| match event {
            egui::Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } => {
                pressed.get_or_insert(Pressed::Key(*key, *modifiers));
                false
            }
            egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_) => {
                pressed.get_or_insert(Pressed::Clipboard);
                false
            }
            egui::Event::Key { .. } | egui::Event::Text(_) => false,
            _ => true,
        });
        pressed
    });
    let binding = match pressed {
        None => return,
        Some(Pressed::Key(egui::Key::Escape, modifiers)) if modifiers.is_none() => {
            stop_capture(ui);
            return;
        }
        Some(Pressed::Key(key, modifiers)) => keys::Binding::from_press(key, modifiers),
        Some(Pressed::Clipboard) => keys::Binding::ctrl(egui::Key::C),
    };
    let note = if let Some(reason) = binding.reserved() {
        i18n::tf(
            "settings-key-reserved",
            &[("key", binding.display().into()), ("reason", reason.into())],
        )
    } else {
        let mut map = keys::current();
        let taken = map.assign(action, binding);
        stop_capture(ui);
        emit(Intent::Job(Job::Keybinds(map.overrides())));
        match taken {
            Some(other) => i18n::tf(
                "settings-key-moved",
                &[
                    ("key", binding.display().into()),
                    ("action", other.label().into()),
                ],
            ),
            None => String::new(),
        }
    };
    ui.data_mut(|d| d.insert_temp(note_id(), note));
}

/// D-92: every shortcut, rebindable. A key in use elsewhere moves to the new action.
fn keybinds_section(ui: &mut Ui, emit: Emit<'_>) {
    let map = keys::current();
    let waiting = capturing(ui);
    // D-161: a live filter over the action, its group and its key text.
    let search_id = Id::new("shortcut-search");
    let mut query: String = ui.data(|d| d.get_temp(search_id)).unwrap_or_default();
    widgets::section(ui, &i18n::t("settings-keyboard-shortcuts"), |ui| {
        ui.horizontal(|ui| {
            let clear_width = t::CONTROL_HEIGHT + ui.spacing().item_spacing.x;
            // `desired_width` is the text's width; the box's margin comes on top, and
            // without it the row outgrows the page once the clear button shows,
            // widening the whole modal.
            let margin = egui::Margin::symmetric(4, 2);
            let response = ui.add(
                egui::TextEdit::singleline(&mut query)
                    .id(Id::new("shortcut-search-box"))
                    .hint_text(i18n::t("settings-search-shortcuts"))
                    .margin(margin)
                    .desired_width(
                        (ui.available_width() - clear_width - margin.sum().x)
                            .max(t::MIN_ROW_LABEL_WIDTH),
                    ),
            );
            if response.gained_focus() {
                // Typing here must not be taken as the new key of a waiting row.
                stop_capture(ui);
            }
            if !query.is_empty()
                && t::icon_button(ui, icons::X, &i18n::t("settings-clear-the-search")).clicked()
            {
                query.clear();
            }
        });
        ui.data_mut(|d| d.insert_temp(search_id, query.clone()));
        let needle = query.trim().to_lowercase();
        // D-153: the active language's names and the English ones both match.
        let matches = |action: Action| {
            needle.is_empty()
                || [
                    action.label(),
                    action.label_en(),
                    action.group(),
                    action.group_en(),
                ]
                .iter()
                .any(|text| text.to_lowercase().contains(&needle))
                // Also the modifier names, which macOS doesn't show in words.
                || map
                    .get(action)
                    .iter()
                    .any(|binding| binding.matches_search(&needle))
        };
        ui.add_space(t::SMALL);
        widgets::help(ui, &keys::t("settings-click-change-and-press-the"));
        let note: String = ui.data(|d| d.get_temp(note_id())).unwrap_or_default();
        if !note.is_empty() {
            ui.label(t::meta(note, t::FALLBACK));
        }
        let mut group = String::new();
        let mut shown = 0;
        for action in Action::ALL.into_iter().filter(|&action| matches(action)) {
            shown += 1;
            if action.group() != group {
                group = action.group();
                ui.add_space(t::SMALL);
                ui.label(t::meta(&group, t::DIM));
            }
            ui.push_id(action.id(), |ui| {
                ui.horizontal(|ui| keybind_row(ui, &map, action, waiting, emit));
            });
        }
        if shown == 0 {
            ui.add_space(t::SMALL);
            ui.label(t::muted(i18n::t(
                "settings-no-shortcut-matches-that-search",
            )));
        }
        if !map.overrides().is_empty() {
            ui.add_space(t::SMALL);
            if ui
                .button(i18n::t("settings-reset-every-shortcut"))
                .clicked()
            {
                ui.data_mut(|d| d.remove::<String>(note_id()));
                emit(Intent::Job(Job::Keybinds(Default::default())));
            }
        }
    });
}

const KEYBIND_LABEL_WIDTH: f32 = 196.0;

fn keybind_row(
    ui: &mut Ui,
    map: &keys::Keymap,
    action: Action,
    waiting: Option<Action>,
    emit: Emit<'_>,
) {
    let bindings = map.get(action);
    let listening = waiting == Some(action);
    ui.allocate_ui_with_layout(
        vec2(KEYBIND_LABEL_WIDTH, t::CONTROL_HEIGHT),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_width(KEYBIND_LABEL_WIDTH);
            ui.add(
                egui::Label::new(
                    RichText::new(action.label())
                        .size(t::BODY_SIZE)
                        .color(t::MUTED),
                )
                .truncate(),
            );
        },
    );
    if listening {
        widgets::tag(ui, i18n::t("settings-press-a-key-esc-cancels"), t::ACCENT);
    } else if bindings.is_empty() {
        ui.label(t::meta(i18n::t("settings-no-key"), t::DIM));
    } else {
        for (i, binding) in bindings.iter().enumerate() {
            if i > 0 {
                ui.label(t::meta(i18n::t("settings-or"), t::DIM));
            }
            t::keycaps(ui, &binding.display());
        }
    }
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let mut changed = None;
        let response = ui.button(if listening {
            i18n::t("dialog-cancel")
        } else {
            i18n::t("settings-change")
        });
        if response.clicked() {
            // Space or Enter on the focused button would press it again.
            response.surrender_focus();
            let pass = ui.ctx().cumulative_pass_nr();
            ui.data_mut(|d| {
                d.remove::<String>(note_id());
                if listening {
                    d.remove::<(Action, u64)>(capture_id());
                } else {
                    d.insert_temp(capture_id(), (action, pass));
                }
            });
        }
        if !bindings.is_empty()
            && t::icon_button(ui, icons::X, &i18n::t("settings-remove-the-key")).clicked()
        {
            let mut next = map.clone();
            next.clear(action);
            changed = Some(next);
        }
        if !map.is_default(action) {
            let defaults: Vec<_> = action.defaults().iter().map(|b| b.display()).collect();
            let hint = if defaults.is_empty() {
                i18n::t("settings-back-to-no-key-as")
            } else {
                let or = format!(" {} ", i18n::t("settings-or"));
                i18n::tf(
                    "settings-back-to-default",
                    &[("keys", defaults.join(&or).into())],
                )
            };
            if t::icon_button(ui, icons::ARROW_COUNTER_CLOCKWISE, &hint).clicked() {
                let mut next = map.clone();
                next.reset(action);
                changed = Some(next);
            }
        }
        if let Some(next) = changed {
            ui.data_mut(|d| d.remove::<String>(note_id()));
            emit(Intent::Job(Job::Keybinds(next.overrides())));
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

fn restart_hint() -> String {
    i18n::t("settings-close-hitsounds-rs-asking-to")
}

/// The tabs of the `F1` Help modal (D-161).
#[derive(Clone, Copy, PartialEq)]
enum HelpTab {
    Shortcuts,
    HowItWorks,
}

/// D-161: the shortcut sheet and a short, plain-language guide to the core ideas.
fn help_tab_bar(ui: &mut Ui) -> HelpTab {
    let (tab, _) = tab_bar(
        ui,
        help_tab_id(),
        HelpTab::Shortcuts,
        &[
            (
                HelpTab::Shortcuts,
                i18n::t("help-shortcuts-gestures"),
                i18n::t("help-every-key-and-mouse-gesture"),
            ),
            (
                HelpTab::HowItWorks,
                i18n::t("help-how-it-works"),
                i18n::t("help-the-four-ideas-behind-a"),
            ),
        ],
    );
    ui.add_space(t::GAP);
    tab
}

fn help(ui: &mut Ui, tab: HelpTab, emit: Emit<'_>) {
    match tab {
        HelpTab::Shortcuts => shortcut_sheet(ui),
        HelpTab::HowItWorks => how_it_works(ui, emit),
    }
}

/// D-161: four short concept cards for someone new to hitsounding in osu!stable.
fn how_it_works(ui: &mut Ui, emit: Emit<'_>) {
    widgets::section(ui, &i18n::t("help-base-vs-difficulty-layers"), |ui| {
        // D-92: the keys come from the keymap.
        let (next, previous) = (
            keys::label(Action::NextIssue),
            keys::label(Action::PreviousIssue),
        );
        let text = if next.is_empty() || previous.is_empty() {
            i18n::t("help-layers-body")
        } else {
            i18n::tf(
                "help-layers-body-keys",
                &[("next", next.into()), ("previous", previous.into())],
            )
        };
        widgets::help(ui, &text);
    });
    widgets::section(ui, &i18n::t("help-3-4-osu-slots-priority"), |ui| {
        widgets::help(ui, &i18n::t("help-osu-has-twelve-sounds-three"));
    });
    widgets::section(ui, &i18n::t("help-three-volume-controls"), |ui| {
        widgets::help(ui, &i18n::t("help-channel-volume-sets-the-balance"));
    });
    widgets::section(ui, &i18n::t("help-safe-export-backups"), |ui| {
        widgets::help(ui, &i18n::t("help-direct-export-backs-up-every"));
    });
    if crate::update::wiki_url().is_some() {
        ui.add_space(t::SMALL);
        if ui
            .link(i18n::t("help-open-the-hitsounds-rs-wiki"))
            .clicked()
        {
            emit(Intent::OpenWiki);
        }
    }
}

fn shortcut_sheet(ui: &mut Ui) {
    // D-92: keys come from the keymap, so the sheet shows the user's own bindings.
    // (what to show, whether it is key notation).
    let k = |action| (keys::label(action).to_owned(), true);
    let both = |a: Action, b: Action| {
        let (a, b) = (keys::label(a), keys::label(b));
        let keys = match (a.is_empty(), b.is_empty()) {
            (false, false) => format!("{a} / {b}"),
            _ => format!("{a}{b}"),
        };
        (keys, true)
    };
    let text = |s: String| (s, false);
    let keycap = |s: &str| (s.to_owned(), true);
    // A mouse gesture with a key, such as Ctrl+click: shown as a keycap, but its words
    // translate.
    let gesture = |key: &str| (keys::t(key), true);
    for (group, shortcuts) in [
        (
            i18n::t("help-sheet-placing-hits"),
            vec![
                (
                    i18n::t("help-sheet-place-a-hit"),
                    text(i18n::t("help-sheet-click-a-step")),
                ),
                (
                    i18n::t("help-sheet-delete-a-hit"),
                    text(i18n::t("help-sheet-right-click-it")),
                ),
                (
                    i18n::t("help-sheet-move-hits"),
                    text(i18n::t("help-sheet-drag-across-time-or-channels")),
                ),
                (
                    i18n::t("help-sheet-select-hits"),
                    text(i18n::t("help-sheet-drag-a-box")),
                ),
                (
                    i18n::t("help-sheet-add-to-the-selection"),
                    gesture("help-sheet-ctrl-click"),
                ),
                (
                    i18n::t("help-sheet-place-at-the-playhead"),
                    k(Action::PlaceHit),
                ),
                (
                    i18n::t("help-sheet-delete-the-selection"),
                    k(Action::DeleteSelection),
                ),
                (i18n::t("help-sheet-select-all"), k(Action::SelectAll)),
                (i18n::t("help-sheet-clear-the-selection"), keycap("Esc")),
                (
                    i18n::t("help-sheet-copy-cut-the-selection"),
                    keycap(&format!("{} / {}", keys::copy_label(), keys::cut_label())),
                ),
                (
                    i18n::t("help-sheet-paste-at-the-playhead"),
                    keycap(keys::paste_label()),
                ),
            ],
        ),
        (
            i18n::t("help-sheet-tools"),
            vec![
                (
                    i18n::t("help-sheet-select-box-select-only"),
                    k(Action::ToolSelect),
                ),
                (
                    i18n::t("help-sheet-draw-place-and-move"),
                    k(Action::ToolDraw),
                ),
                (
                    i18n::t("help-sheet-paint-drag-to-fill-every"),
                    k(Action::ToolPaint),
                ),
                (
                    i18n::t("help-sheet-delete-click-or-drag-over"),
                    k(Action::ToolDelete),
                ),
            ],
        ),
        (
            i18n::t("help-sheet-listening"),
            vec![
                (i18n::t("help-sheet-play-pause"), k(Action::PlayPause)),
                (i18n::t("help-sheet-go-to-the-start"), k(Action::GoToStart)),
                // D-174
                (
                    i18n::t("help-sheet-step-one-snap"),
                    both(Action::SeekBack, Action::SeekForward),
                ),
                // D-191
                (
                    i18n::t("help-sheet-step-four-snaps"),
                    both(Action::SeekBackFar, Action::SeekForwardFar),
                ),
                // D-159
                (
                    i18n::t("help-sheet-previous-next-bookmark"),
                    both(Action::PreviousBookmark, Action::NextBookmark),
                ),
                (
                    i18n::t("help-sheet-bookmark-keys-on-another-keyboard"),
                    text(i18n::t("help-sheet-rebind-in-app-settings-shortcuts")),
                ),
                (
                    i18n::t("help-sheet-song-or-drum-stem"),
                    k(Action::ToggleMonitor),
                ),
                (
                    i18n::t("help-sheet-seek"),
                    text(i18n::t("help-sheet-click-the-ruler-or-waveform")),
                ),
                (
                    i18n::t("help-sheet-step-by-snap-four-steps"),
                    text(keys::t("help-sheet-wheel-shift-wheel")),
                ),
                (
                    i18n::t("help-sheet-zoom-at-the-pointer"),
                    gesture("help-sheet-alt-wheel"),
                ),
                (
                    i18n::t("help-sheet-change-the-snap-divisor"),
                    gesture("help-sheet-ctrl-wheel"),
                ),
            ],
        ),
        (
            i18n::t("help-sheet-channels"),
            vec![
                (
                    i18n::t("help-sheet-mute-solo"),
                    text(i18n::t("help-sheet-click-right-click-the-light")),
                ),
                (
                    i18n::t("help-sheet-volume"),
                    text(i18n::t("help-sheet-drag-the-knob")),
                ),
                // D-200
                (
                    i18n::t("rail-set-volume"),
                    text(i18n::t("help-sheet-volume-entry")),
                ),
                (
                    i18n::t("help-sheet-volume-steps"),
                    text(keys::t("help-sheet-fine-volume")),
                ),
                (
                    i18n::t("help-sheet-nudge-a-mixer-level"),
                    text(keys::t("help-sheet-wheel-over-a-fader")),
                ),
                (
                    i18n::t("help-sheet-rename"),
                    text(i18n::t("help-sheet-double-click-the-name")),
                ),
                (
                    i18n::t("help-sheet-change-priority"),
                    text(i18n::t("help-sheet-drag-the-row-handle")),
                ),
                (
                    i18n::t("help-sheet-channel-menu"),
                    text(i18n::t("help-sheet-right-click-the-name")),
                ),
                (
                    i18n::t("help-sheet-scroll-channels"),
                    text(i18n::t("help-sheet-wheel-over-the-rack")),
                ),
                // D-176
                (
                    i18n::t("help-sheet-resize-a-row"),
                    text(i18n::t("help-sheet-drag-its-bottom-edge")),
                ),
                (
                    i18n::t("help-sheet-reset-a-row"),
                    text(i18n::t("help-sheet-double-click-its-bottom-edge")),
                ),
            ],
        ),
        // D-177, D-185
        (
            i18n::t("help-sheet-groups"),
            vec![
                (
                    i18n::t("help-sheet-new-group"),
                    text(i18n::t("help-sheet-right-click-its-name")),
                ),
                (
                    i18n::t("help-sheet-collapse-expand-group"),
                    text(i18n::t("help-sheet-click-its-header")),
                ),
                (
                    i18n::t("help-sheet-join-group"),
                    text(i18n::t("help-sheet-drag-it-onto-the-header")),
                ),
                (
                    i18n::t("help-sheet-group-menu"),
                    text(i18n::t("help-sheet-right-click-the-header")),
                ),
            ],
        ),
        // D-181, D-183
        (
            i18n::t("channel-sample"),
            vec![
                (
                    i18n::t("channel-fx-wave"),
                    text(i18n::t("channel-fx-wave-hint")),
                ),
                (
                    i18n::t("channel-fx-expand"),
                    text(i18n::t("help-sheet-expand-wave")),
                ),
                (i18n::t("channel-fx-gain"), text(i18n::t("help-sheet-gain"))),
                (
                    i18n::t("channel-fx-normalize"),
                    text(i18n::t("channel-fx-normalize-hint")),
                ),
                (
                    i18n::t("channel-fx-trim-speed"),
                    text(i18n::t("help-sheet-trim-speed")),
                ),
            ],
        ),
        (
            i18n::t("help-sheet-patterns"),
            vec![
                (
                    i18n::t("help-sheet-pattern-picker"),
                    text(i18n::t("help-sheet-picker-location")),
                ),
                (
                    i18n::t("clips-do-box"),
                    text(keys::t("help-sheet-clip-select")),
                ),
                (
                    i18n::t("help-sheet-clip-clipboard"),
                    keycap(&format!(
                        "{} / {} / {}",
                        keys::copy_label(),
                        keys::cut_label(),
                        keys::paste_label()
                    )),
                ),
                (i18n::t("menu-delete-clips"), k(Action::DeleteSelection)),
                (i18n::t("pattern-loop"), text(i18n::t("pattern-loop-hint"))),
                (
                    i18n::t("clips-edit-in-place"),
                    text(i18n::t("help-sheet-in-place")),
                ),
                (
                    i18n::t("pattern-double"),
                    text(i18n::t("pattern-double-hint")),
                ),
                (
                    i18n::t("pattern-clear"),
                    text(i18n::t("pattern-clear-hint")),
                ),
                (
                    i18n::t("help-sheet-make-pattern"),
                    text(i18n::t("help-sheet-select-then-right-click")),
                ),
                (
                    i18n::t("help-sheet-new-pattern"),
                    text(i18n::t("help-sheet-in-the-edit-menu")),
                ),
                (
                    i18n::t("help-sheet-edit-pattern"),
                    text(i18n::t("help-sheet-double-click-its-clip")),
                ),
                (
                    i18n::t("help-sheet-move-clip"),
                    text(i18n::t("help-sheet-drag-it-or-its-end")),
                ),
                (
                    i18n::t("help-sheet-place-pattern"),
                    text(i18n::t("help-sheet-right-click-the-clips-strip")),
                ),
                // D-206
                (
                    i18n::t("help-sheet-stamp-pattern"),
                    text(i18n::t("help-sheet-click-or-paint-the-clips-strip")),
                ),
                (i18n::t("help-sheet-clone-clip"), gesture("key-shift-drag")),
                (
                    i18n::t("help-sheet-duplicate-clip"),
                    k(Action::DuplicateClip),
                ),
                (
                    i18n::t("help-sheet-trim-clip"),
                    text(i18n::t("help-sheet-drag-its-left-edge")),
                ),
            ],
        ),
        (
            i18n::t("help-sheet-hit-volume"),
            vec![
                (
                    i18n::t("help-sheet-add-a-point"),
                    gesture("help-sheet-ctrl-click"),
                ),
                (
                    i18n::t("canvas-do-type-value"),
                    text(i18n::t("key-double-click")),
                ),
                (i18n::t("rail-do-fine"), gesture("key-shift-drag")),
                (
                    i18n::t("help-sheet-move-a-point"),
                    text(i18n::t("help-sheet-drag-it")),
                ),
                (
                    i18n::t("help-sheet-switch-ramp-and-step"),
                    text(i18n::t("help-sheet-click-a-point")),
                ),
                (
                    i18n::t("help-sheet-delete-a-point"),
                    text(i18n::t("help-sheet-right-click-it")),
                ),
                // D-179
                (
                    i18n::t("help-sheet-volume-curve"),
                    text(i18n::t("help-sheet-channel-settings-volume-curve")),
                ),
            ],
        ),
        (
            i18n::t("help-sheet-difficulties"),
            vec![
                (
                    i18n::t("help-sheet-next-previous-issue"),
                    both(Action::NextIssue, Action::PreviousIssue),
                ),
                (
                    i18n::t("help-sheet-add-a-hit-on-an"),
                    text(i18n::t("help-sheet-right-click-the-objects-lane")),
                ),
                (
                    i18n::t("help-sheet-mute-or-replace-a-channel"),
                    text(i18n::t("help-sheet-right-click-its-name")),
                ),
            ],
        ),
        (
            i18n::t("help-sheet-panels-and-files"),
            vec![
                (
                    i18n::t("help-sheet-channel-settings"),
                    k(Action::PanelChannel),
                ),
                (
                    i18n::t("help-sheet-difficulty-review"),
                    k(Action::PanelReview),
                ),
                (i18n::t("help-sheet-browser"), k(Action::PanelBrowser)),
                (i18n::t("help-sheet-mixer"), k(Action::PanelMixer)),
                (i18n::t("help-sheet-piano-roll"), k(Action::PanelPiano)),
                (
                    i18n::t("help-sheet-show-or-hide-the-waveform"),
                    k(Action::ToggleWaveform),
                ),
                (i18n::t("help-sheet-export"), k(Action::Export)),
                (i18n::t("help-sheet-command-palette"), k(Action::Palette)),
                (
                    i18n::t("help-sheet-new-open-project"),
                    both(Action::NewProject, Action::OpenProject),
                ),
                (
                    i18n::t("help-sheet-save-close-project"),
                    both(Action::Save, Action::CloseProject),
                ),
                (
                    i18n::t("help-sheet-undo-redo"),
                    both(Action::Undo, Action::Redo),
                ),
                (i18n::t("help-sheet-app-settings"), k(Action::Settings)),
                (
                    i18n::t("help-sheet-interface-scale-larger-smaller"),
                    both(Action::ScaleUp, Action::ScaleDown),
                ),
                (
                    i18n::t("help-sheet-interface-scale-100"),
                    k(Action::ScaleReset),
                ),
                (i18n::t("help-sheet-this-sheet"), k(Action::Help)),
            ],
        ),
    ] {
        ui.label(t::display(group, t::TITLE_SIZE));
        for (action, (shortcut, notation)) in shortcuts {
            ui.columns(2, |columns| {
                columns[0].add(egui::Label::new(t::muted(action)).wrap());
                if shortcut.is_empty() {
                    columns[1].label(t::meta(i18n::t("help-sheet-no-key"), t::DIM));
                } else if !notation || shortcut.contains(' ') {
                    columns[1].add(egui::Label::new(t::meta(shortcut, t::MUTED)).wrap());
                } else {
                    t::keycaps(&mut columns[1], &shortcut);
                }
            });
        }
        ui.add_space(t::SPACE);
    }
    widgets::help(ui, &i18n::t("help-sheet-change-any-key-in-app"));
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

/// The drum separation progress card (D-72), bottom right above the status bar.
/// Returns its height so the toast can sit above it.
pub fn separation(ctx: &Context, card: &SeparationCard, emit: Emit<'_>) -> f32 {
    let response = egui::Area::new(Id::new("separation"))
        .anchor(
            Align2::RIGHT_BOTTOM,
            vec2(-t::GUTTER, -t::STATUS_HEIGHT - t::SPACE),
        )
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            t::overlay()
                .stroke(t::stroke(t::ACCENT.gamma_multiply(0.45)))
                .show(ui, |ui| {
                    ui.set_width(t::TOAST_WIDTH);
                    ui.horizontal(|ui| {
                        ui.label(t::icon(icons::WAVEFORM).color(t::ACCENT));
                        ui.vertical(|ui| {
                            let title = if card.cancelling {
                                i18n::t("toast-cancelling-separation")
                            } else {
                                i18n::t("toast-separating-drums")
                            };
                            ui.label(RichText::new(title).color(t::TEXT));
                            ui.add(egui::Label::new(t::meta(&card.detail, t::MUTED)).truncate());
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let response = ui.add_enabled(
                                !card.cancelling,
                                Button::new(i18n::t("dialog-cancel")),
                            );
                            if widgets::describe(
                                response,
                                &i18n::t("toast-stop-the-separation-after-the"),
                                "",
                            )
                            .clicked()
                            {
                                emit(Intent::CancelSeparation);
                            }
                        });
                    });
                    ui.add_space(t::SMALL);
                    let bar = egui::ProgressBar::new(card.fraction)
                        .desired_height(t::SMALL)
                        .fill(t::ACCENT)
                        .corner_radius(t::SMALL);
                    ui.add(bar).widget_info(|| {
                        WidgetInfo::labeled(WidgetType::ProgressIndicator, true, &card.detail)
                    });
                });
        })
        .response;
    response.rect.height()
}

pub fn toast(ctx: &Context, toast: &Toast, reduced: bool, now: f64, lift: f32, emit: Emit<'_>) {
    let age = now - toast.since;
    let enter = if reduced {
        1.0
    } else {
        t::ease_out((age / t::ENTER_SECONDS) as f32)
    };
    if enter < 1.0 {
        ctx.request_repaint();
    }
    let offset = vec2(
        -t::GUTTER,
        -t::STATUS_HEIGHT - t::SPACE - lift + t::SLIDE * (1.0 - enter),
    );
    egui::Area::new(Id::new("toast"))
        .anchor(Align2::RIGHT_BOTTOM, offset)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            ui.set_opacity(enter);
            let colour = if toast.error { t::ERROR } else { t::ACCENT };
            t::overlay()
                .stroke(t::stroke(colour.gamma_multiply(0.45)))
                .show(ui, |ui| {
                    ui.set_max_width(t::TOAST_WIDTH);
                    ui.horizontal_top(|ui| {
                        ui.label(
                            t::icon(if toast.error {
                                icons::WARNING
                            } else {
                                icons::CHECK
                            })
                            .color(colour),
                        );
                        let response = ui.add(
                            egui::Label::new(RichText::new(&toast.message).color(t::TEXT)).wrap(),
                        );
                        response.widget_info(|| {
                            WidgetInfo::labeled(WidgetType::Label, true, &toast.message)
                        });
                        if t::icon_button(ui, icons::X, &i18n::t("toast-dismiss-message")).clicked()
                        {
                            emit(Intent::DismissToast);
                        }
                    });
                    if toast.action == Some(ToastAction::Update) {
                        ui.horizontal(|ui| {
                            if t::primary(
                                ui,
                                (
                                    t::icon(icons::ARROW_CLOCKWISE),
                                    i18n::t("toast-restart-now"),
                                ),
                            )
                            .on_hover_text(restart_hint())
                            .clicked()
                            {
                                emit(Intent::DismissToast);
                                emit(Intent::RestartToUpdate);
                            }
                            if ui.button(i18n::t("toast-whats-new")).clicked() {
                                emit(Intent::UpdateNotes);
                            }
                            if ui.button(i18n::t("toast-later")).clicked() {
                                emit(Intent::DismissToast);
                            }
                        });
                    }
                    if toast.action == Some(ToastAction::Available) {
                        ui.horizontal(|ui| {
                            if t::primary(ui, i18n::t("toast-whats-new")).clicked() {
                                emit(Intent::DismissToast);
                                emit(Intent::UpdateNotes);
                            }
                            if ui.button(i18n::t("toast-later")).clicked() {
                                emit(Intent::DismissToast);
                            }
                        });
                    }
                    if let Some(ToastAction::MidiChanged(index)) = toast.action {
                        ui.horizontal(|ui| {
                            if t::primary(
                                ui,
                                (t::icon(icons::ARROW_CLOCKWISE), i18n::t("toast-reload")),
                            )
                            .on_hover_text(i18n::t("toast-apply-what-changed-in-the"))
                            .clicked()
                            {
                                emit(Intent::Job(Job::ReloadMidi(None)));
                                emit(Intent::DismissToast);
                            }
                            if ui
                                .button(i18n::t("toast-review"))
                                .on_hover_text(i18n::t("toast-open-the-import-tab-with"))
                                .clicked()
                            {
                                emit(Intent::Job(Job::EditMidiLink(index)));
                                emit(Intent::DismissToast);
                            }
                        });
                    }
                    if toast.action == Some(ToastAction::Recover) {
                        ui.horizontal(|ui| {
                            if t::primary(
                                ui,
                                (
                                    t::icon(icons::ARROW_COUNTER_CLOCKWISE),
                                    i18n::t("toast-restore"),
                                ),
                            )
                            .on_hover_text(i18n::t("toast-open-the-project-with-the"))
                            .clicked()
                            {
                                emit(Intent::DismissToast);
                                emit(Intent::Recover { restore: true });
                            }
                            if ui
                                .button(i18n::t("toast-discard"))
                                .on_hover_text(i18n::t("toast-throw-the-unsaved-changes-away"))
                                .clicked()
                            {
                                emit(Intent::DismissToast);
                                emit(Intent::Recover { restore: false });
                            }
                        });
                    }
                    if toast.action == Some(ToastAction::Separate) {
                        ui.horizontal(|ui| {
                            if t::primary(
                                ui,
                                (
                                    t::icon(icons::WAVEFORM),
                                    i18n::t("toast-separate-drum-stem"),
                                ),
                            )
                            .on_hover_text(i18n::t("toast-run-drum-separation-on-the"))
                            .clicked()
                            {
                                emit(Intent::Job(Job::Separate));
                                emit(Intent::DismissToast);
                            }
                            if ui.button(i18n::t("toast-not-now")).clicked() {
                                emit(Intent::DismissToast);
                            }
                        });
                    }
                });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// D-161: a modal opens on its first tab unless a link names one.
    #[test]
    fn modals_open_on_their_first_tab_unless_a_link_names_one() {
        let ctx = Context::default();
        let stored = |ctx: &Context| {
            ctx.data(|d| {
                (
                    d.get_temp::<SettingsTab>(settings_tab_id()),
                    d.get_temp::<HelpTab>(help_tab_id()),
                )
            })
        };
        ctx.data_mut(|d| {
            d.insert_temp(settings_tab_id(), SettingsTab::Updates);
            d.insert_temp(help_tab_id(), HelpTab::HowItWorks);
        });
        reset_modal_tabs(&ctx);
        assert!(matches!(stored(&ctx), (None, None)));
        show_settings_tab(&ctx, SettingsTab::Setup);
        assert!(matches!(stored(&ctx), (Some(SettingsTab::Setup), None)));
    }

    struct SettingsState {
        snapshot: Snapshot,
        logo: Option<TextureHandle>,
        picked: Vec<Option<String>>,
    }

    fn snapshot() -> Snapshot {
        Snapshot {
            settings: Default::default(),
            skin_ready: false,
            model_ready: false,
            made_model: None,
            runtime_ready: false,
            recent_exists: Vec::new(),
            songs_dir: None,
            songs_detected: false,
            projects_ready: false,
            warning: None,
            active: None,
            library: None,
            library_status: Vec::new(),
            soundfonts: Default::default(),
        }
    }

    /// App settings drawn alone in a window of `size`, recording picked languages.
    fn settings_harness(size: egui::Vec2) -> egui_kittest::Harness<'static, SettingsState> {
        dialog_harness(Dialog::Settings, size)
    }

    /// `shown` drawn alone in a window of `size`, recording picked languages.
    fn dialog_harness(
        shown: Dialog,
        size: egui::Vec2,
    ) -> egui_kittest::Harness<'static, SettingsState> {
        use eframe::egui::{ColorImage, TextureOptions};
        let snapshot = snapshot();
        let mut harness = egui_kittest::Harness::builder()
            .with_size(size)
            .build_state(
                move |ctx, s: &mut SettingsState| {
                    // Fonts apply from the next pass, so draw nothing until then.
                    if ctx.cumulative_pass_nr() == 0 {
                        t::install(ctx);
                        return;
                    }
                    let logo = s.logo.get_or_insert_with(|| {
                        ctx.load_texture("logo", ColorImage::example(), TextureOptions::LINEAR)
                    });
                    let updates = crate::update::Status::default();
                    dialog(
                        ctx,
                        shown,
                        Some(&s.snapshot),
                        true,
                        false,
                        true,
                        logo,
                        &updates,
                        &mut |intent| {
                            if let Intent::Job(Job::Language(tag)) = intent {
                                s.picked.push(tag);
                            }
                        },
                    );
                },
                SettingsState {
                    snapshot,
                    logo: None,
                    picked: Vec::new(),
                },
            );
        harness.run_steps(2);
        harness
    }

    /// D-150: the Language picker sits above the App settings tabs, lists every
    /// language in its own name, and saves the choice as a tag.
    #[test]
    fn language_picker_lists_native_names_and_saves_the_tag() {
        use egui_kittest::kittest::Queryable;
        let mut harness = settings_harness(vec2(t::INITIAL_WIDTH, t::INITIAL_HEIGHT));
        let system = format!("System default ({})", i18n::system_locale().native_name());
        // The closed picker shows the current choice: following Windows.
        harness.get_by_value(&system).click();
        harness.run_steps(2);
        for locale in Locale::ALL {
            harness.get_by_label(locale.native_name());
        }
        harness.get_by_label("日本語").click();
        harness.run_steps(2);
        assert_eq!(harness.state().picked, vec![Some("ja".to_owned())]);
    }

    /// D-63, D-161: App settings, with its pinned language picker and tabs, fits the
    /// smallest window with its page margin to spare, whether it opens there or the
    /// window shrinks while it is open.
    #[test]
    fn app_settings_fit_the_smallest_window() {
        let fits = |harness: &egui_kittest::Harness<'_, SettingsState>| {
            let id = Id::new(("dialog", Dialog::Settings));
            let rect = harness
                .ctx
                .memory(|m| m.area_rect(id))
                .expect("the modal was drawn");
            let room = harness.ctx.content_rect().shrink(t::PAGE_MARGIN - 0.5);
            assert!(room.contains_rect(rect), "{rect:?} in {room:?}");
        };
        fits(&settings_harness(vec2(t::MIN_WIDTH, t::MIN_HEIGHT)));
        let mut harness = settings_harness(vec2(t::INITIAL_WIDTH, t::INITIAL_HEIGHT));
        fits(&harness);
        harness.set_size(vec2(t::MIN_WIDTH, t::MIN_HEIGHT));
        harness.run_steps(4);
        fits(&harness);
    }

    /// The modal's content area: its rect inside the overlay frame's margins.
    fn modal_content(harness: &egui_kittest::Harness<'_, SettingsState>, shown: Dialog) -> Rect {
        let modal = harness
            .ctx
            .memory(|m| m.area_rect(Id::new(("dialog", shown))))
            .expect("the modal was drawn");
        let margin = t::overlay().total_margin();
        Rect::from_min_max(
            modal.min + vec2(margin.left, margin.top),
            modal.max - vec2(margin.right, margin.bottom),
        )
    }

    /// Checks a modal tab: everything inside the modal, nothing overlapping, the modal
    /// inside the window, and the tab bar on one line.
    fn check_modal_tab(
        problems: &mut crate::layout_check::Problems,
        harness: &egui_kittest::Harness<'_, SettingsState>,
        shown: Dialog,
        tabs: &[String],
    ) {
        use crate::layout_check::placed;
        let content = modal_content(harness, shown);
        let widgets = placed(harness);
        let room = harness.ctx.content_rect().shrink(t::PAGE_MARGIN - 0.5);
        if !room.contains_rect(content) {
            problems.fail(format_args!(
                "the modal {content:?} leaves the window {room:?}"
            ));
        }
        if content.width() > t::MODAL_WIDTH + 0.5 {
            problems.fail(format_args!(
                "the modal grew to {:.1} px, past MODAL_WIDTH",
                content.width()
            ));
        }
        problems.on_screen(&widgets, harness.ctx.content_rect().size());
        problems.inside(&widgets, content, "modal");
        problems.apart(&widgets, content);
        let tops: Vec<f32> = tabs
            .iter()
            .filter_map(|tab| widgets.iter().find(|w| &w.text == tab))
            .map(|w| w.rect.top())
            .collect();
        if tops.len() != tabs.len() {
            problems.fail(format_args!(
                "missing tabs: found {} of {tabs:?}",
                tops.len()
            ));
        } else if tops.iter().any(|top| (top - tops[0]).abs() > 0.5) {
            problems.fail(format_args!("the tabs {tabs:?} wrapped onto two lines"));
        }
    }

    /// design.md §15.3, §15.6: App settings, with its pinned Language picker and four
    /// tabs, fits inside MODAL_WIDTH on every tab in every language, at the default
    /// window and the D-63 minimum.
    #[test]
    fn app_settings_fit_in_every_language() {
        crate::layout_check::every_locale(|locale, size| {
            let mut problems = crate::layout_check::Problems::new("App settings", locale, size);
            let mut harness = settings_harness(size);
            let tabs = [
                "settings-setup-libraries",
                "settings-editor-audio",
                "settings-shortcuts",
                "settings-updates",
            ]
            .map(i18n::t);
            // The pinned picker reads in this language, with the English word beside.
            let label = i18n::t("language-label");
            if locale != Locale::En
                && !crate::layout_check::placed(&harness)
                    .iter()
                    .any(|w| w.text.contains(&label) && w.text.contains("Language"))
            {
                problems.fail(format_args!(
                    "the Language picker label lost its English word"
                ));
            }
            for tab in [
                SettingsTab::Setup,
                SettingsTab::Editor,
                SettingsTab::Shortcuts,
                SettingsTab::Updates,
            ] {
                show_settings_tab(&harness.ctx, tab);
                harness.run_steps(3);
                check_modal_tab(&mut problems, &harness, Dialog::Settings, &tabs);
            }
            problems.into_report()
        });
    }

    /// The check above is real: a tab name far too long for the modal is caught.
    #[test]
    fn the_layout_check_catches_an_overflowing_tab_bar() {
        let long = "settings-setup-libraries = Настройка, библиотеки, папки и все прочие пути\n";
        let report = i18n::with_test_catalog(Locale::Ru, long, || {
            let size = vec2(t::MIN_WIDTH, t::MIN_HEIGHT);
            let mut problems = crate::layout_check::Problems::new("App settings", Locale::Ru, size);
            let harness = settings_harness(size);
            let tabs = [
                "settings-setup-libraries",
                "settings-editor-audio",
                "settings-shortcuts",
                "settings-updates",
            ]
            .map(i18n::t);
            check_modal_tab(&mut problems, &harness, Dialog::Settings, &tabs);
            problems.into_report()
        });
        assert!(
            report.contains("past the modal") || report.contains("past MODAL_WIDTH"),
            "{report}"
        );
    }

    /// design.md §15.3, §15.6: the `F1` Help modal and its two tabs fit in every
    /// language.
    #[test]
    fn help_fits_in_every_language() {
        crate::layout_check::every_locale(|locale, size| {
            let mut problems = crate::layout_check::Problems::new("Help", locale, size);
            let mut harness = dialog_harness(Dialog::Help, size);
            let tabs = ["help-shortcuts-gestures", "help-how-it-works"].map(i18n::t);
            for tab in [HelpTab::Shortcuts, HelpTab::HowItWorks] {
                harness.ctx.data_mut(|d| d.insert_temp(help_tab_id(), tab));
                harness.run_steps(3);
                check_modal_tab(&mut problems, &harness, Dialog::Help, &tabs);
            }
            problems.into_report()
        });
    }

    /// design.md §15.3, §15.6: Home, with the title bar, the setup card and the status
    /// bar, fits in every language at the default window and the D-63 minimum.
    #[test]
    fn home_fits_in_every_language() {
        use eframe::egui::{ColorImage, TextureOptions};
        crate::layout_check::every_locale(|locale, size| {
            let mut problems = crate::layout_check::Problems::new("Home", locale, size);
            let mut harness = egui_kittest::Harness::builder()
                .with_size(size)
                .build_state(
                    |ctx, s: &mut SettingsState| {
                        if ctx.cumulative_pass_nr() == 0 {
                            t::install(ctx);
                            return;
                        }
                        let logo = s.logo.get_or_insert_with(|| {
                            ctx.load_texture("logo", ColorImage::example(), TextureOptions::LINEAR)
                        });
                        let hint = Hint::default();
                        let emit = &mut |_| {};
                        title_bar(
                            ctx,
                            logo,
                            &Shell {
                                state: Some(&s.snapshot),
                                available: true,
                                custom_frame: true,
                                editor: None,
                                exporting: false,
                                separating: false,
                                hint: &hint,
                            },
                            emit,
                        );
                        status(ctx, Some(&s.snapshot), None, true, None, emit);
                        // As the app lays out Home.
                        egui::CentralPanel::default().show(ctx, |ui| {
                            egui::ScrollArea::vertical().show(ui, |ui| {
                                ui.set_min_width(ui.available_width());
                                let width = (ui.available_width() - t::PAGE_MARGIN * 2.0)
                                    .min(t::PAGE_WIDTH);
                                ui.vertical_centered(|ui| {
                                    ui.add_space(t::PAGE_MARGIN);
                                    ui.allocate_ui_with_layout(
                                        vec2(width, 0.0),
                                        Layout::top_down(Align::Min),
                                        |ui| {
                                            ui.set_width(width);
                                            landing(ui, logo, &s.snapshot, true, 1.0, emit);
                                        },
                                    );
                                });
                            });
                        });
                    },
                    SettingsState {
                        snapshot: snapshot(),
                        logo: None,
                        picked: Vec::new(),
                    },
                );
            harness.run_steps(4);
            let widgets = crate::layout_check::placed(&harness);
            let window = harness.ctx.content_rect();
            problems.on_screen(&widgets, window.size());
            problems.apart(&widgets, window);
            problems.into_report()
        });
    }
}
