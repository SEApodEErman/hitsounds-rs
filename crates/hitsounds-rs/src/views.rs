//! The shell around the workspace: title bar with the menus and the hint bar, status
//! bar, home page, dialogs and toasts (D-57, D-61).

use crate::{
    app::{Decision, Dialog, Intent, SeparationCard, Toast, ToastAction},
    chrome,
    editor::{Act, Panel, Status, Tool, grid::DIVISORS},
    export_view::addition_only_label,
    i18n::{self, Locale},
    keys::{self, Action},
    theme as t,
    widgets::{self, Hint},
    worker::{Busy, Job, ProjectView, Snapshot},
};
use eframe::egui::{
    self, Align, Align2, Button, Color32, Context, Frame, Id, Layout, Margin, Rect, Response,
    RichText, Sense, StrokeKind, TextureHandle, Ui, UiBuilder, ViewportCommand, WidgetInfo,
    WidgetType, containers::menu::MenuButton, pos2, vec2,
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
            let left = ui
                .scope_builder(
                    UiBuilder::new()
                        .max_rect(bar)
                        .layout(Layout::left_to_right(Align::Center)),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        ui.add_space(t::GAP + 2.0);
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
                            if caption(ui, icons::X, "Close", false, Some(t::CLOSE_HOVER)).clicked()
                            {
                                emit(Intent::Exit);
                            }
                            let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                            let (glyph, title) = if maximized {
                                (icons::COPY, "Restore")
                            } else {
                                (icons::SQUARE, "Maximize")
                            };
                            let max = caption(ui, glyph, title, chrome::maximize_hovered(), None);
                            if max.clicked() {
                                ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                            }
                            if caption(ui, icons::MINUS, "Minimize", false, None).clicked() {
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
                chrome::layout(drag, max, ctx.pixels_per_point());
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

    menu(ui, "File", |ui| {
        if item(
            ui,
            "New project from mapset…",
            keys::label(Action::NewProject),
            ok,
        ) {
            emit(Intent::Job(Job::Create));
        }
        if item(ui, "New project from a hitsounded difficulty…", "", ok) {
            emit(Intent::Job(Job::ImportHitsounds(None)));
        }
        if item(ui, "Open project…", keys::label(Action::OpenProject), ok) {
            emit(Intent::Job(Job::Open));
        }
        let recent = shell
            .state
            .map(|state| (&state.settings.recent, &state.recent_exists));
        ui.add_enabled_ui(
            ok && recent.is_some_and(|(list, _)| !list.is_empty()),
            |ui| {
                submenu(ui, "Open recent", |ui| {
                    ui.set_min_width(t::MENU_WIDTH);
                    let Some((list, exists)) = recent else {
                        return;
                    };
                    for (recent, exists) in list.iter().zip(exists) {
                        let row = ui
                            .add_enabled(*exists, Button::new(recent.name.as_str()).truncate())
                            .on_disabled_hover_text("The project file could not be found");
                        if row.clicked() {
                            emit(Intent::Job(Job::OpenRecent(recent.file.clone())));
                            ui.close();
                        }
                    }
                });
            },
        );
        ui.separator();
        if item(ui, "Save project", keys::label(Action::Save), open) {
            emit(Intent::Job(Job::Save));
        }
        if item(ui, "Close project", keys::label(Action::CloseProject), open) {
            emit(Intent::Job(Job::Close));
        }
        ui.separator();
        if shell.exporting {
            if item(ui, "Back to the editor", "Esc", true) {
                emit(Intent::CloseExport);
            }
        } else if item(ui, "Export…", keys::label(Action::Export), editing) {
            emit(Intent::OpenExport);
        }
        // §12.9: a MIDI file imports into the open project, on the open layer.
        if item(ui, "Import MIDI…", "", editing) {
            emit(Intent::Job(Job::ImportMidi(None)));
        }
        // §13.4: a hitsounded difficulty imports into the open project's base layer.
        if item(ui, "Import hitsounds from a difficulty…", "", editing) {
            emit(Intent::Job(Job::HitsoundImport(None)));
        }
        // §12.12: reload, edit and unlink linked MIDI files.
        let links = project.map(|p| p.links.as_slice()).unwrap_or_default();
        if item(ui, "Reload MIDI", "", editing && !links.is_empty()) {
            emit(Intent::Job(Job::ReloadMidi(None)));
        }
        if !links.is_empty() {
            ui.add_enabled_ui(editing, |ui| {
                submenu(ui, "Linked MIDI", |ui| {
                    for (index, name) in links.iter().enumerate() {
                        submenu(ui, name, |ui| {
                            if item(ui, "Reload", "", true) {
                                emit(Intent::Job(Job::ReloadMidi(Some(index))));
                            }
                            if item(ui, "Edit link settings…", "", true) {
                                emit(Intent::Job(Job::EditMidiLink(index)));
                            }
                            if item(ui, "Unlink", "", true) {
                                emit(Intent::Job(Job::UnlinkMidi(index)));
                            }
                        });
                    }
                });
            });
        }
        ui.separator();
        if item(ui, "Project settings…", "", project.is_some()) {
            emit(Intent::Show(Dialog::Project));
        }
        if item(ui, "Change mapset…", "", open && !shell.exporting) {
            emit(Intent::Job(Job::ChangeMapset));
        }
        if item(ui, "App settings…", keys::label(Action::Settings), true) {
            emit(Intent::Show(Dialog::Settings));
        }
        ui.separator();
        if item(ui, "Exit", "Alt+F4", true) {
            emit(Intent::Exit);
        }
    });

    menu(ui, "Edit", |ui| {
        if item(
            ui,
            "Undo",
            keys::label(Action::Undo),
            open && project.is_some_and(|p| p.can_undo),
        ) {
            emit(Intent::Job(Job::History { redo: false }));
        }
        if item(
            ui,
            "Redo",
            keys::label(Action::Redo),
            open && project.is_some_and(|p| p.can_redo),
        ) {
            emit(Intent::Job(Job::History { redo: true }));
        }
        ui.separator();
        let selected = editor.is_some_and(|status| status.selected > 0);
        if item(
            ui,
            "Select all hits",
            keys::label(Action::SelectAll),
            editing,
        ) {
            emit(Intent::Editor(Act::SelectAll));
        }
        if item(ui, "Deselect", "Esc", selected) {
            emit(Intent::Editor(Act::Deselect));
        }
        if item(
            ui,
            "Delete selected hits",
            keys::label(Action::DeleteSelection),
            selected,
        ) {
            emit(Intent::Editor(Act::DeleteSelection));
        }
        ui.separator();
        if item(ui, "Cut selected hits", "Ctrl+X", selected) {
            emit(Intent::Editor(Act::Cut));
        }
        if item(ui, "Copy selected hits", "Ctrl+C", selected) {
            emit(Intent::Editor(Act::Copy));
        }
        let copied = editor.is_some_and(|status| status.copied > 0);
        if item(ui, "Paste at the playhead", "Ctrl+V", editing && copied) {
            emit(Intent::Editor(Act::Paste));
        }
        ui.separator();
        let channel = editor.and_then(|status| status.channel);
        if item(
            ui,
            "Place hit at the playhead",
            keys::label(Action::PlaceHit),
            channel.is_some(),
        ) {
            emit(Intent::Editor(Act::PlaceAtPlayhead));
        }
        // §12.5: Group selection sits in the Edit menu while the piano roll is open.
        if editor.is_some_and(|status| status.piano) {
            let notes = editor.map_or(0, |status| status.notes);
            if item(
                ui,
                "Group selected notes into moments",
                keys::label(Action::GroupNotes),
                notes >= 2,
            ) {
                emit(Intent::Editor(Act::GroupNotes));
            }
        }
        ui.separator();
        if item(ui, "Add channel", "", editing) {
            emit(Intent::Job(Job::AddChannel));
        }
        // D-155: four skin-default channels in one undo step.
        if item(ui, "Add starter drum kit", "", editing) {
            emit(Intent::Job(Job::AddStarterKit));
        }
        if item(ui, "Rename selected channel", "", channel.is_some())
            && let Some(id) = channel
        {
            emit(Intent::Editor(Act::Rename(id)));
        }
    });

    menu(ui, "View", |ui| {
        for panel in Panel::ALL {
            let on = editor.is_some_and(|status| status.open(panel));
            if check(ui, on, panel.label(), panel.shortcut(), editing) {
                emit(Intent::Editor(Act::Toggle(panel)));
            }
        }
        ui.separator();
        if item(ui, "Zoom in", "Alt+Wheel up", editing) {
            emit(Intent::Editor(Act::ZoomIn));
        }
        if item(ui, "Zoom out", "Alt+Wheel down", editing) {
            emit(Intent::Editor(Act::ZoomOut));
        }
        if item(ui, "Fit the whole song", "", editing) {
            emit(Intent::Editor(Act::Fit));
        }
        if check(
            ui,
            editor.is_some_and(|status| status.follow),
            "Follow the playhead",
            "",
            editing,
        ) {
            emit(Intent::Editor(Act::Follow));
        }
        // D-122: the lanes scroll under a still playhead, as in the osu! editor.
        if check(
            ui,
            editor.is_some_and(|status| status.keep_playhead),
            "Keep the playhead in place",
            "",
            editing && editor.is_some_and(|status| status.follow),
        ) {
            emit(Intent::Editor(Act::KeepPlayhead));
        }
        if check(
            ui,
            editor.is_some_and(|status| status.waveform),
            "Show the waveform",
            keys::label(Action::ToggleWaveform),
            editing,
        ) {
            emit(Intent::Editor(Act::Waveform));
        }
        ui.separator();
        ui.add_enabled_ui(editing, |ui| {
            submenu(ui, "Layer", |ui| {
                ui.set_min_width(t::MENU_WIDTH - 40.0);
                let Some(project) = project else {
                    return;
                };
                let layer = project.layer.file.as_deref();
                if check(ui, layer.is_none(), "Base (all difficulties)", "", true) {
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
            submenu(ui, "Interface scale", |ui| {
                ui.set_min_width(t::MENU_WIDTH - 40.0);
                let next = t::step_scale(ui.ctx(), scale, true);
                if item(ui, "Larger", keys::label(Action::ScaleUp), next.is_some()) {
                    emit(Intent::Job(Job::UiScale(next)));
                }
                let next = t::step_scale(ui.ctx(), scale, false);
                if item(
                    ui,
                    "Smaller",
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
        if item(ui, "Command palette…", keys::label(Action::Palette), true) {
            emit(Intent::Show(Dialog::Palette));
        }
    });

    menu(ui, "Tools", |ui| {
        for tool in Tool::ALL {
            let on = editor.is_some_and(|status| status.tool == tool);
            if check(ui, on, tool.label(), tool.shortcut(), editing) {
                emit(Intent::Editor(Act::Tool(tool)));
            }
        }
        ui.separator();
        ui.add_enabled_ui(editing, |ui| {
            submenu(ui, "Snap", |ui| {
                for divisor in DIVISORS {
                    let on = editor.is_some_and(|status| status.divisor == divisor);
                    if check(ui, on, &format!("1/{divisor}"), "", true) {
                        emit(Intent::Editor(Act::Snap(divisor)));
                    }
                }
            });
            submenu(ui, "Listen to", |ui| {
                let Some(project) = project else {
                    return;
                };
                let stems = project.stem_ready && project.project.audio.monitor == Monitor::Stems;
                let toggle = keys::label(Action::ToggleMonitor);
                if check(ui, !stems, "Song", toggle, true) && stems {
                    emit(Intent::Job(Job::Monitor(Monitor::Original)));
                }
                if check(ui, stems, "Drum stem", toggle, project.stem_ready) && !stems {
                    emit(Intent::Job(Job::Monitor(Monitor::Stems)));
                }
                if !project.stem_ready {
                    ui.label(t::meta(
                        "No stem yet: separate or import one in Tools",
                        t::DIM,
                    ));
                }
                // Listening mutes (D-77); the levels themselves are in the mixer (F9).
                if let Some(state) = shell.state {
                    ui.separator();
                    let levels = state.settings.levels;
                    if check(ui, levels.music_muted, "Mute music", "", true) {
                        emit(Intent::Job(Job::Levels(hs_session::Levels {
                            music_muted: !levels.music_muted,
                            ..levels
                        })));
                    }
                    if check(ui, levels.hits_muted, "Mute all channels", "", true) {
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
        if item(ui, "Next issue", keys::label(Action::NextIssue), reviewing) {
            emit(Intent::StepIssue { backwards: false });
        }
        if item(
            ui,
            "Previous issue",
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
            "Previous bookmark",
            keys::label(Action::PreviousBookmark),
            bookmarked,
        ) {
            emit(Intent::Editor(Act::PreviousBookmark));
        }
        if item(
            ui,
            "Next bookmark",
            keys::label(Action::NextBookmark),
            bookmarked,
        ) {
            emit(Intent::Editor(Act::NextBookmark));
        }
        ui.separator();
        if item(
            ui,
            "Go to the start",
            keys::label(Action::GoToStart),
            editing,
        ) {
            emit(Intent::Transport(Transport::Seek { ms: 0.0 }));
        }
        if item(ui, "Refresh from the mapset", "", open) {
            emit(Intent::Job(Job::Refresh { automatic: false }));
        }
        ui.separator();
        if shell.separating {
            if item(ui, "Cancel drum separation", "", true) {
                emit(Intent::CancelSeparation);
            }
        } else if item(ui, "Separate drum stem from the song", "", open) {
            emit(Intent::Job(Job::Separate));
        }
        if item(ui, "Import drum stem…", "", open) {
            emit(Intent::Job(Job::ImportStem));
        }
    });

    menu(ui, "Help", |ui| {
        if item(
            ui,
            "Gestures and shortcuts",
            keys::label(Action::Help),
            true,
        ) {
            emit(Intent::Show(Dialog::Help));
        }
        if item(ui, "Command palette…", keys::label(Action::Palette), true) {
            emit(Intent::Show(Dialog::Palette));
        }
        let warnings = shell.state.map_or(0, |state| {
            usize::from(state.warning.is_some())
                + state.active.as_ref().map_or(0, |p| p.warnings.len())
        });
        if item(ui, &format!("Warnings  {warnings}"), "", warnings > 0) {
            emit(Intent::Show(Dialog::Warnings));
        }
        ui.separator();
        if item(ui, "About hitsounds-rs", "", true) {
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
                            ("Unsaved changes", t::WARNING)
                        } else {
                            ("Saved", t::DIM)
                        };
                        ui.label(t::meta(label, colour));
                    } else {
                        ui.label(t::meta("No project open", t::DIM));
                    }
                    if let Some(state) = state {
                        let warnings = usize::from(state.warning.is_some())
                            + state.active.as_ref().map_or(0, |p| p.warnings.len());
                        if warnings > 0 {
                            let name = if warnings == 1 { "warning" } else { "warnings" };
                            let response = ui.add(
                                Button::new((
                                    t::icon(icons::WARNING).size(t::META_SIZE).color(t::WARNING),
                                    t::meta(format!("{warnings} {name}"), t::WARNING),
                                ))
                                .frame(false),
                            );
                            if widgets::describe(response, "Show the warnings", "").clicked() {
                                emit(Intent::Show(Dialog::Warnings));
                            }
                        }
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if let Some((hover, status)) = timeline {
                            ui.label(t::meta(format!("Snap 1/{}", status.divisor), t::DIM));
                            ui.label(t::meta("·", t::EDGE_STRONG));
                            ui.label(t::meta(status.tool.label(), t::DIM));
                            if status.selected > 0 {
                                ui.label(t::meta("·", t::EDGE_STRONG));
                                ui.label(t::meta(
                                    format!("{} selected", status.selected),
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
    ui.label(t::muted("A hitsound workspace for osu!stable"));
    ui.add_space(t::SPACE);
    ui.add_enabled_ui(available, |ui| {
        ui.horizontal_wrapped(|ui| {
            let (glyph, label, action) = if state.skin_ready {
                (icons::FILE_PLUS, "New project from mapset", Job::Create)
            } else {
                (icons::FOLDER_PLUS, "Set skin folder", Job::ChooseSkin)
            };
            if t::primary(ui, (t::icon(glyph), label)).clicked() {
                emit(Intent::Job(action));
            }
            if ui
                .button((t::icon(icons::FOLDER_OPEN), "Open project…"))
                .on_hover_text(shortcut_hint("Open project.json", Action::OpenProject))
                .clicked()
            {
                emit(Intent::Job(Job::Open));
            }
            if state.skin_ready
                && ui
                    .button((t::icon(icons::FILE_ARROW_DOWN), "Start from hitsounds…"))
                    .on_hover_text(
                        "Start a project from a hitsounded difficulty (standard, catch or a mania layer diff): merged samples are taken apart into one channel per sound",
                    )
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
        "Base layer",
        egui::FontId::monospace(t::META_SIZE),
        t::DIM,
    );
    p.text(
        pos2(plot.right(), rect.bottom() - t::SPACE),
        Align2::RIGHT_BOTTOM,
        "Difficulty layer",
        egui::FontId::monospace(t::META_SIZE),
        t::DIFFICULTY,
    );
}

/// One row of the Home setup card (D-161).
struct SetupRow {
    name: &'static str,
    detail: &'static str,
    done: bool,
    button: &'static str,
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
        let text_width =
            (ui.available_width() - t::SETUP_ACTION_WIDTH - t::GAP).max(t::MIN_ROW_LABEL_WIDTH);
        ui.allocate_ui_with_layout(
            vec2(text_width, t::ITEM_HEIGHT),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(text_width);
                ui.add_space(t::SMALL);
                ui.label(t::display(row.name, t::TITLE_SIZE));
                ui.add(egui::Label::new(t::muted(row.detail).size(t::META_SIZE)).truncate());
            },
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if row.done {
                ui.label(t::meta("Ready", t::MUTED));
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
                    ui.label(t::display("Setup · Ready", t::TITLE_SIZE));
                    ui.label(
                        t::muted(format!(
                            "{extras_done} of {} optional extras set up",
                            extras.len()
                        ))
                        .size(t::META_SIZE),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let label = if open { "Collapse" } else { "Configure" };
                    if ui.button(label).clicked() {
                        ui.data_mut(|d| d.insert_temp(expanded_id, !expanded));
                    }
                });
            });
        } else {
            ui.label(t::display("Get set up", t::HEADING_SIZE));
            ui.label(t::muted(
                "Choose your samples, then open or create a project",
            ));
        }
        if !open {
            return;
        }
        ui.add_space(t::SMALL);
        ui.label(t::meta("Required", t::DIM));
        setup_row(
            ui,
            available,
            true,
            SetupRow {
                name: "Skin samples",
                detail: if state.skin_ready {
                    "Default samples configured"
                } else {
                    "For default hitsounds in preview and export"
                },
                done: state.skin_ready,
                button: "Choose folder…",
                job: Job::ChooseSkin,
            },
            emit,
        );
        setup_row(
            ui,
            available,
            true,
            SetupRow {
                name: "osu! Songs folder",
                detail: if state.songs_dir.is_some() {
                    "Mapsets can be picked by name"
                } else {
                    "Pick mapsets by name instead of browsing for folders"
                },
                done: state.songs_dir.is_some(),
                button: "Choose folder…",
                job: Job::ChooseSongs,
            },
            emit,
        );
        ui.add_space(t::SPACE);
        ui.label(t::meta("Optional extras", t::DIM));
        setup_row(
            ui,
            available,
            false,
            SetupRow {
                name: "Sample library",
                detail: if has_library {
                    "Library folders configured"
                } else {
                    "Optional folders for your own samples"
                },
                done: has_library,
                button: "Add folder…",
                job: Job::AddLibrary,
            },
            emit,
        );
        setup_row(
            ui,
            available,
            false,
            SetupRow {
                name: "Drum separation",
                detail: if state.model_ready {
                    "Drums model configured"
                } else if state.made_model.is_some() {
                    "The model script made a model"
                } else {
                    "Separate drum stems in the app"
                },
                done: state.model_ready,
                // D-121: new users have no model file, so the row starts the script.
                button: if state.made_model.is_some() {
                    "Use model"
                } else {
                    "Make model…"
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
                name: "Keysounds",
                detail: match (has_kits, has_soundfonts) {
                    (true, true) => "Kits in your library and SoundFonts added",
                    (true, false) => "Keysound kits found in your library",
                    (false, true) => "SoundFonts added for instrument channels",
                    (false, false) => "Kits or a SoundFont for instruments and MIDI",
                },
                done: has_keysounds,
                button: "Add SoundFont…",
                job: Job::AddSoundFont(None),
            },
            emit,
        );
    });
}

fn recent(ui: &mut Ui, logo: &TextureHandle, state: &Snapshot, available: bool, emit: Emit<'_>) {
    t::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(t::display("Recent projects", t::HEADING_SIZE));
        if state.settings.recent.is_empty() {
            ui.label(t::muted("Projects you open will appear here."));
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
                            ui.label(t::display("Pick up where you left off", t::TITLE_SIZE));
                            ui.label(t::muted("Open a project.json to get started."));
                        });
                    });
                });
        } else {
            ui.label(t::muted("Open a saved session"));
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
                            response.on_disabled_hover_text("Project file is missing")
                        };
                        if response.clicked() {
                            emit(Intent::Job(Job::OpenRecent(project.file.clone())));
                        }
                        if ui
                            .add_enabled_ui(available, |ui| {
                                t::icon_button(ui, icons::X, "Remove from recent projects")
                            })
                            .inner
                            .clicked()
                        {
                            emit(Intent::Job(Job::ForgetRecent(project.file.clone())));
                        }
                    });
                    if !exists {
                        ui.label(t::meta("Project file missing", t::WARNING));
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
        Dialog::Settings => "App settings",
        Dialog::Project => "Project settings",
        Dialog::Help => "Gestures and shortcuts",
        Dialog::About | Dialog::Encore => "About hitsounds-rs",
        Dialog::Warnings => "Warnings",
        Dialog::Confirm => "Save your changes?",
        Dialog::Palette => "Command palette",
        Dialog::Mapsets => "Choose a mapset",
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
                    if t::icon_button(ui, icons::X, "Close dialog (Esc)").clicked() {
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
                            ui.label(t::muted("Settings are loading."));
                        }
                    }
                    Dialog::Project => {
                        if let Some(state) = state
                            && let Some(project) = state.active.as_deref()
                        {
                            project_settings(ui, state, project, available, separating, emit);
                        } else {
                            ui.label(t::muted("Open a project to change its settings."));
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
                                ui.label(t::muted(warning).color(t::WARNING));
                                ui.separator();
                            }
                        }
                    }
                    // Drawn by `Palette::show` and `Picker::show`, which have their own layout.
                    Dialog::Palette | Dialog::Mapsets => {}
                    Dialog::Confirm => {
                        let name = state
                            .and_then(|s| s.active.as_ref())
                            .map_or("this project", |p| p.project.name.as_str());
                        ui.label(t::muted(format!(
                            "Save the changes to {name} before leaving?"
                        )));
                        ui.add_space(t::SPACE);
                        ui.horizontal_wrapped(|ui| {
                            if t::primary(ui, "Save and continue").clicked() {
                                emit(Intent::Confirm(Decision::Save));
                            }
                            if ui.button("Discard changes").clicked() {
                                emit(Intent::Confirm(Decision::Discard));
                            }
                            if ui.button("Cancel").clicked() {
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

/// Settings that belong to this project file: its mapset, drum stem and fallback.
fn project_settings(
    ui: &mut Ui,
    state: &Snapshot,
    project: &ProjectView,
    available: bool,
    separating: bool,
    emit: Emit<'_>,
) {
    widgets::help(ui, "These settings are saved in this project only.");
    widgets::section(ui, "Project file", |ui| {
        path_label(ui, &project.file);
    });
    ui.add_enabled_ui(available, |ui| {
        widgets::section(ui, "Mapset", |ui| {
            path_label(ui, &project.project.mapset_dir);
            widgets::help(
                ui,
                "The osu! beatmap folder. hitsounds-rs reloads it when a difficulty changes on disk.",
            );
            ui.horizontal(|ui| {
                if ui
                    .button((t::icon(icons::FOLDER_OPEN), "Change mapset…"))
                    .on_hover_text("Point this project at another folder, such as the real mapset after working from a copy. Channels and hits stay; undo switches back.")
                    .clicked()
                {
                    emit(Intent::Job(Job::ChangeMapset));
                }
                if ui
                    .button((t::icon(icons::ARROWS_CLOCKWISE), "Refresh now"))
                    .clicked()
                {
                    emit(Intent::Job(Job::Refresh { automatic: false }));
                }
            });
        });
        widgets::section(ui, "Drum stem", |ui| {
            drum_stem(ui, state, project, separating, emit);
        });
        widgets::section(ui, "Fallback channel", |ui| {
            let mut fallback = project.project.fallback;
            let current = fallback
                .and_then(|id| project.project.channel(id))
                .map_or("None", |channel| channel.name.as_str());
            egui::ComboBox::from_id_salt("default-fallback")
                .selected_text(current)
                .width(220.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut fallback, None, "None");
                    for channel in &project.project.channels {
                        ui.selectable_value(&mut fallback, Some(channel.id), &channel.name);
                    }
                });
            if fallback != project.project.fallback {
                emit(Intent::Job(Job::Fallback(fallback)));
            }
            widgets::help(
                ui,
                "Plays on every object that no hit lands on. Each difficulty can choose its own in the Difficulty panel.",
            );
        });
        widgets::section(ui, "Hitnormal under lone additions", |ui| {
            let export = &project.project.export;
            let mut choice = export.addition_only_normal;
            egui::ComboBox::from_id_salt("addition-only-normal")
                .selected_text(addition_only_label(choice))
                .width(220.0)
                .show_ui(ui, |ui| {
                    for option in AdditionOnlyNormal::ALL {
                        ui.selectable_value(&mut choice, option, addition_only_label(option));
                    }
                });
            if choice != export.addition_only_normal {
                emit(Intent::Job(Job::Edit(Edit::SetExport {
                    export: ExportSettings {
                        addition_only_normal: choice,
                        ..export.clone()
                    },
                })));
            }
            widgets::help(
                ui,
                "osu! always plays a hitnormal. When a whistle, finish or clap has no hitnormal channel under it, this one plays, in preview and export. The difficulty's set is the one its greenlines give the object, so a lone drum clap on a soft map plays over soft-hitnormal. The base layer borrows the first difficulty's greenlines.",
            );
        });
        widgets::section(ui, "Slider sounds", |ui| {
            slider_defaults_section(ui, &project.project.export, emit);
        });
    });
}

/// Default slide, whistle and tick sounds at custom indices (D-142, D-143).
fn slider_defaults_section(ui: &mut Ui, export: &ExportSettings, emit: Emit<'_>) {
    use hs_core::packing::SliderSound;
    use osu_format::SampleSet;

    widgets::help(
        ui,
        "Applies wherever a slider plays on a custom index (sliders on index 0 keep the skin's sound). Custom ticks from Difficulty review, Slider ticks override this.",
    );
    for (sound, label) in [
        (SliderSound::Slide, "Slider slide"),
        (SliderSound::Whistle, "Slider whistle"),
        (SliderSound::Tick, "Slider tick"),
    ] {
        ui.push_id(("slider-default", sound), |ui| {
            let group = export.slider_samples.for_sound(sound);
            slider_sample_row(ui, label, sound, None, &group.all, false, export, emit);
            let override_count = [SampleSet::Normal, SampleSet::Soft, SampleSet::Drum]
                .into_iter()
                .filter(|&set| group.get(set).is_some())
                .count();
            let header = if override_count == 0 {
                "Per sample set (Normal / Soft / Drum)".to_owned()
            } else {
                format!("Per sample set ({override_count} overridden)")
            };
            egui::CollapsingHeader::new(t::meta(header, t::MUTED))
                .id_salt(("per-set", sound))
                .default_open(false)
                .show(ui, |ui| {
                    for (set, set_label) in [
                        (SampleSet::Normal, "Normal"),
                        (SampleSet::Soft, "Soft"),
                        (SampleSet::Drum, "Drum"),
                    ] {
                        ui.push_id(set, |ui| {
                            let current = group.get(set);
                            slider_sample_row(
                                ui,
                                set_label,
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
    fn label(self) -> &'static str {
        match self {
            Self::SameAsAll => "Same as all",
            Self::SkinDefault => "Skin default",
            Self::Silent => "Silent (blank)",
            Self::File => "Custom file",
        }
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
        ui.horizontal(|ui| {
            ui.add_space(t::FIELD_LABEL_WIDTH + t::GAP);
            if ui
                .button(t::icon(icons::PLAY).size(12.0))
                .on_hover_text("Play sample")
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
            if ui.button("Choose…").clicked() {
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
                    "Reset to Same as all"
                } else {
                    "Clear to Skin default"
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
                "Separated in hitsounds-rs"
            } else {
                "Imported file"
            };
            ui.label(t::meta(origin, t::DIM));
            if project.stem_outdated {
                ui.label(t::meta(
                    "This stem no longer matches the song. Separate it again.",
                    t::WARNING,
                ));
            } else if !project.stem_ready {
                ui.label(t::meta("This stem could not be read", t::WARNING));
            }
        }
        None => {
            ui.label(t::muted("No drum stem yet"));
        }
    }
    widgets::help(
        ui,
        "A drum-only track with the same length and offset as the song. Press T in the editor to listen to it instead of the song. Separate runs the HT-Demucs drums model on this computer, in about half the song's length; you can keep editing meanwhile. Import uses a stem made elsewhere, such as a website.",
    );
    ui.horizontal_wrapped(|ui| {
        if separating {
            ui.label(t::meta("Separating…", t::ACCENT));
            if ui.button((t::icon(icons::STOP), "Cancel")).clicked() {
                emit(Intent::CancelSeparation);
            }
        } else {
            let label = if audio.stem_origin.is_some() {
                "Separate again"
            } else {
                "Separate from song"
            };
            let can = state.model_ready && state.runtime_ready;
            let response = if audio.stem.is_none() || project.stem_outdated {
                ui.add_enabled_ui(can, |ui| t::primary(ui, (t::icon(icons::WAVEFORM), label)))
                    .inner
            } else {
                ui.add_enabled(can, Button::new((t::icon(icons::WAVEFORM), label)))
            };
            let why = if !state.runtime_ready {
                "ONNX Runtime (onnxruntime.dll) is missing next to hitsounds-rs. Reinstall it to separate."
            } else {
                "Choose the drums model in App settings first"
            };
            if response.on_disabled_hover_text(why).clicked() {
                emit(Intent::Job(Job::Separate));
            }
        }
        let label = if audio.stem.is_some() {
            "Replace with file…"
        } else {
            "Import file…"
        };
        if ui
            .add_enabled(!separating, Button::new((t::icon(icons::FILE_ARROW_DOWN), label)))
            .clicked()
        {
            emit(Intent::Job(Job::ImportStem));
        }
        if audio.stem.is_some() && ui.add_enabled(!separating, Button::new("Remove")).clicked() {
            emit(Intent::Job(Job::RemoveStem));
        }
    });
    if state.runtime_ready && !state.model_ready && !separating {
        ui.horizontal_wrapped(|ui| {
            ui.label(t::meta("Separation needs the drums model.", t::DIM));
            if ui.link("Set it up in App settings").clicked() {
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
                    emit(Intent::Job(Job::Language(None)));
                }
                for locale in Locale::ALL {
                    if ui
                        .selectable_label(chosen == Some(locale), locale.native_name())
                        .clicked()
                        && chosen != Some(locale)
                    {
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
    widgets::help(
        ui,
        "These settings apply to every project on this computer.",
    );
    ui.add_space(t::SMALL);
    // D-161: four tabs instead of one long scroll.
    let (tab, switched) = tab_bar(
        ui,
        settings_tab_id(),
        SettingsTab::Setup,
        &[
            (
                SettingsTab::Setup,
                "Setup & Libraries",
                "Skin, Songs and Projects folders, sample folders, SoundFonts and the drums model",
            ),
            (
                SettingsTab::Editor,
                "Editor & Audio",
                "Playback, hit volume lane, interface scale and motion",
            ),
            (
                SettingsTab::Shortcuts,
                "Shortcuts",
                "Search and change every keyboard shortcut",
            ),
            (
                SettingsTab::Updates,
                "Updates",
                "Check for and install updates",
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
fn tab_bar<T>(ui: &mut Ui, id: Id, default: T, tabs: &[(T, &str, &str)]) -> (T, bool)
where
    T: Copy + PartialEq + Send + Sync + 'static,
{
    let current = ui.data(|d| d.get_temp::<T>(id)).unwrap_or(default);
    let segments: Vec<widgets::Segment<'_, T>> = tabs
        .iter()
        .map(|&(value, label, hint)| widgets::Segment {
            value,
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
    widgets::section(ui, "Skin sample folder", |ui| {
        widgets::help(
            ui,
            "The folder with osu!'s default hitsounds (normal-hitnormal.wav and so on). Channels without their own sample play from here, in the editor and in exports.",
        );
        if let Some(path) = &state.settings.skin_dir {
            path_label(ui, path);
            if !state.skin_ready {
                ui.label(t::meta("This folder is not available", t::WARNING));
            }
        }
        ui.horizontal(|ui| {
            let label = if state.settings.skin_dir.is_some() {
                "Change folder…"
            } else {
                "Choose folder…"
            };
            if ui.button((t::icon(icons::FOLDER_OPEN), label)).clicked() {
                emit(Intent::Job(Job::ChooseSkin));
            }
            if state.settings.skin_dir.is_some() && ui.button("Clear").clicked() {
                emit(Intent::Job(Job::ClearSkin));
            }
        });
    });
    widgets::section(ui, "osu! Songs folder", |ui| {
        widgets::help(
            ui,
            "New project and Change mapset list the mapsets in this folder by name, as osu!'s song select does. The list is kept between runs and checked for changes each time it opens.",
        );
        match (&state.songs_dir, state.songs_detected) {
            (Some(path), true) => {
                path_label(ui, path);
                ui.label(t::meta("Found in your osu! install", t::MUTED));
            }
            (Some(path), false) => path_label(ui, path),
            (None, _) => {
                if let Some(path) = &state.settings.songs_dir {
                    path_label(ui, path);
                    ui.label(t::meta("This folder is not available", t::WARNING));
                } else {
                    ui.label(t::meta(
                        "No osu! install was found in the usual place",
                        t::MUTED,
                    ));
                }
            }
        }
        ui.horizontal(|ui| {
            let label = if state.songs_dir.is_some() {
                "Change folder…"
            } else {
                "Choose folder…"
            };
            if ui.button((t::icon(icons::FOLDER_OPEN), label)).clicked() {
                emit(Intent::Job(Job::ChooseSongs));
            }
            if state.settings.songs_dir.is_some()
                && ui
                    .button("Use the osu! install")
                    .on_hover_text("Forget this folder and use the Songs folder of your osu! install, if there is one")
                    .clicked()
            {
                emit(Intent::Job(Job::ClearSongs));
            }
        });
    });
    widgets::section(ui, "Projects folder", |ui| {
        widgets::help(
            ui,
            "New projects are created here, named after their mapset, without asking. Without a folder, hitsounds-rs asks where each one goes. Projects stay outside the mapset, since unused files must be removed before ranking.",
        );
        if let Some(path) = &state.settings.projects_dir {
            path_label(ui, path);
            if !state.projects_ready {
                ui.label(t::meta(
                    "This folder is not available, so new projects ask where to go",
                    t::WARNING,
                ));
            }
        }
        ui.horizontal(|ui| {
            let label = if state.settings.projects_dir.is_some() {
                "Change folder…"
            } else {
                "Choose folder…"
            };
            if ui.button((t::icon(icons::FOLDER_OPEN), label)).clicked() {
                emit(Intent::Job(Job::ChooseProjectsDir));
            }
            if state.settings.projects_dir.is_some() && ui.button("Ask each time").clicked() {
                emit(Intent::Job(Job::ClearProjectsDir));
            }
        });
    });
    widgets::section(ui, "Sample folders", |ui| {
        widgets::help(
            ui,
            "Folders with your own hitsound samples. They appear in the Browser.",
        );
        for path in &state.settings.library {
            ui.push_id(path, |ui| {
                ui.horizontal(|ui| {
                    if t::icon_button(ui, icons::X, "Remove this folder from the Browser").clicked()
                    {
                        emit(Intent::Job(Job::RemoveLibrary(path.clone())));
                    }
                    path_label(ui, path);
                });
            });
        }
        if ui
            .button((t::icon(icons::FOLDER_PLUS), "Add folder…"))
            .clicked()
        {
            emit(Intent::Job(Job::AddLibrary));
        }
    });
    // D-100: SoundFonts are a list in app settings, never bundled.
    widgets::section(ui, "SoundFonts", |ui| {
        widgets::help(
            ui,
            "SoundFont (.sf2) files whose presets instrument channels can play. Notes are rendered into the project once per key and length.",
        );
        for (path, presets) in state.soundfonts.iter() {
            ui.push_id(path, |ui| {
                ui.horizontal(|ui| {
                    if t::icon_button(ui, icons::X, "Remove this SoundFont from the list").clicked()
                    {
                        emit(Intent::Job(Job::RemoveSoundFont(path.clone())));
                    }
                    path_label(ui, path);
                });
                match presets {
                    Ok(presets) => {
                        ui.label(t::meta(format!("{} presets", presets.len()), t::MUTED));
                    }
                    Err(error) => {
                        ui.label(t::meta(error, t::WARNING));
                    }
                }
            });
        }
        if ui
            .button((t::icon(icons::FILE_PLUS), "Add SoundFont…"))
            .clicked()
        {
            emit(Intent::Job(Job::AddSoundFont(None)));
        }
    });
    widgets::section(ui, "Drum separation model", |ui| {
        widgets::help(
            ui,
            "The HT-Demucs FT drums model as an ONNX file, used by Separate from song in Project settings. hitsounds-rs can't include it, because the licence of the Demucs weights is unclear, so you make it once on this computer.",
        );
        if let Some(path) = &state.settings.separation_model {
            path_label(ui, path);
            if !state.model_ready {
                ui.label(t::meta("This file is not available", t::WARNING));
            }
        }
        if !state.runtime_ready {
            ui.label(t::meta(
                "ONNX Runtime (onnxruntime.dll) is missing next to hitsounds-rs, so separation is unavailable.",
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
            ui.label("make-drums-model.ps1 made a model:");
            path_label(ui, made);
            if ui
                .add_enabled(state.runtime_ready, |ui: &mut Ui| {
                    t::primary(ui, (t::icon(icons::CHECK), "Use this model"))
                })
                .on_hover_text("hitsounds-rs loads the file once to check it is the drums model")
                .clicked()
            {
                emit(Intent::Job(Job::ChooseModel(Some(made.clone()))));
            }
            ui.add_space(t::SMALL);
        } else if state.settings.separation_model.is_none() {
            ui.add_space(t::SMALL);
            ui.label("1. Write the script. Explorer opens on it.");
            if ui
                .button((t::icon(icons::TERMINAL_WINDOW), "Make the model script…"))
                .clicked()
            {
                emit(Intent::Job(Job::MakeModelScript));
            }
            ui.label("2. Right-click make-drums-model.ps1 and choose Run with PowerShell.");
            widgets::help(
                ui,
                "It downloads the official weights (80 MB) and the Python tools to convert them (about 1 GB), then removes the tools. Expect a few minutes.",
            );
            ui.label("3. When it says Done, Use this model appears here.");
            ui.add_space(t::SMALL);
            widgets::help(ui, "Already have the .onnx file? Choose it instead.");
        }
        ui.horizontal(|ui| {
            let label = if state.settings.separation_model.is_some() {
                "Change model…"
            } else {
                "Choose model…"
            };
            if ui
                .add_enabled(
                    state.runtime_ready,
                    Button::new((t::icon(icons::FOLDER_OPEN), label)),
                )
                .on_hover_text("hitsounds-rs loads the file once to check it is the drums model")
                .clicked()
            {
                emit(Intent::Job(Job::ChooseModel(None)));
            }
            if state.settings.separation_model.is_some() && ui.button("Clear").clicked() {
                emit(Intent::Job(Job::ClearModel));
            }
        });
    });
}

/// *Editor & Audio* tab (D-161).
fn editor_settings(ui: &mut Ui, state: &Snapshot, reduced: bool, emit: Emit<'_>) {
    // D-90: on, as in the osu! editor. Off is tape-style varispeed.
    widgets::section(ui, "Slowed playback", |ui| {
        widgets::help(
            ui,
            "Below 1.00× the song plays slower at its own pitch, so quiet and low parts stay audible. Turn this off to slow it like a tape instead: lower in pitch, but every attack stays as sharp as at full speed, which can make timing easier to judge.",
        );
        let mut on = state.settings.keeps_pitch();
        if ui
            .checkbox(&mut on, "Keep the song's pitch when slowed down")
            .changed()
        {
            emit(Intent::Job(Job::KeepPitch(on)));
        }
    });
    // D-125: off by default, since a merge is how the hierarchy works, not a fault.
    // D-134: on, the rack, the lanes and the review all show them.
    widgets::section(ui, "Sample set merges", |ui| {
        widgets::help(
            ui,
            "When channels of different sample sets play the same kind of sound at once, the higher channel's set wins and the others are mixed into it, as in Mapping Tools. The map sounds as you built it, but a player who ignores beatmap hitsounds hears only the winning set's skin sound there. Turn this on to see it in a difficulty: an amber mark on each merged channel's rack row and under each merged hit, and a Sets merged issue in the Difficulty review.",
        );
        let mut on = state.settings.warns_set_clashes();
        if ui
            .checkbox(&mut on, "Show where sample sets merge")
            .changed()
        {
            emit(Intent::Job(Job::SetClashWarnings(on)));
        }
    });
    // D-123: off by default, since stray clicks changed the curve (D-89).
    widgets::section(ui, "Hit volume lane", |ui| {
        widgets::help(
            ui,
            "Adding a volume point takes Ctrl+click, so a stray click can't change the curve. Turn this on to add points with a plain click; Ctrl+Z undoes one added by mistake.",
        );
        let mut on = state.settings.plain_click_adds_volume();
        if ui
            .checkbox(&mut on, "Add volume points with a plain click")
            .changed()
        {
            emit(Intent::Job(Job::PlainClickVolume(on)));
        }
    });
    widgets::section(ui, "Interface scale", |ui| {
        widgets::help(
            ui,
            "Makes text and controls larger or smaller, on top of the Windows display scale. The Larger and Smaller interface keys (Ctrl+= and Ctrl+- unless you changed them) step through the sizes.",
        );
        let current = state.settings.ui_scale.unwrap_or(1.0);
        ui.horizontal_wrapped(|ui| {
            for option in t::UI_SCALES {
                let fits = t::scale_fits(ui.ctx(), option);
                let response = ui
                    .add_enabled(
                        fits,
                        Button::selectable(current == option, t::scale_label(option)),
                    )
                    .on_disabled_hover_text(
                        "The window would not fit on this display at this size",
                    );
                if response.clicked() && current != option {
                    emit(Intent::Job(Job::UiScale(Some(option))));
                }
            }
        });
    });
    widgets::section(ui, "Motion", |ui| {
        let mut value = reduced;
        if ui.checkbox(&mut value, "Reduce motion").changed() {
            emit(Intent::Job(Job::ReduceMotion(Some(value))));
        }
        if state.settings.reduce_motion.is_some() {
            if ui.button("Follow the Windows setting").clicked() {
                emit(Intent::Job(Job::ReduceMotion(None)));
            }
        } else {
            widgets::help(ui, "Following the Windows animation setting.");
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
        format!("{} can't be used. {reason}", binding.display())
    } else {
        let mut map = keys::current();
        let taken = map.assign(action, binding);
        stop_capture(ui);
        emit(Intent::Job(Job::Keybinds(map.overrides())));
        match taken {
            Some(other) => format!(
                "{} moved here from {}, which has no key now.",
                binding.display(),
                other.label(),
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
    widgets::section(ui, "Keyboard shortcuts", |ui| {
        ui.horizontal(|ui| {
            let clear_width = t::CONTROL_HEIGHT + ui.spacing().item_spacing.x;
            // `desired_width` is the text's width; the box's margin comes on top, and
            // without it the row outgrows the page once the clear button shows,
            // widening the whole modal.
            let margin = egui::Margin::symmetric(4, 2);
            let response = ui.add(
                egui::TextEdit::singleline(&mut query)
                    .id(Id::new("shortcut-search-box"))
                    .hint_text("Search shortcuts")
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
            if !query.is_empty() && t::icon_button(ui, icons::X, "Clear the search").clicked() {
                query.clear();
            }
        });
        ui.data_mut(|d| d.insert_temp(search_id, query.clone()));
        let needle = query.trim().to_lowercase();
        let matches = |action: Action| {
            needle.is_empty()
                || action.label().to_lowercase().contains(&needle)
                || action.group().to_lowercase().contains(&needle)
                || map
                    .get(action)
                    .iter()
                    .any(|binding| binding.display().to_lowercase().contains(&needle))
        };
        ui.add_space(t::SMALL);
        widgets::help(
            ui,
            "Click Change and press the new key, with Ctrl, Shift or Alt if you like. A key that another action uses moves to the new one. Esc, Ctrl+C, Ctrl+X and Ctrl+V can't be changed.",
        );
        let note: String = ui.data(|d| d.get_temp(note_id())).unwrap_or_default();
        if !note.is_empty() {
            ui.label(t::meta(note, t::FALLBACK));
        }
        let mut group = "";
        let mut shown = 0;
        for action in Action::ALL.into_iter().filter(|&action| matches(action)) {
            shown += 1;
            if action.group() != group {
                group = action.group();
                ui.add_space(t::SMALL);
                ui.label(t::meta(group, t::DIM));
            }
            ui.push_id(action.id(), |ui| {
                ui.horizontal(|ui| keybind_row(ui, &map, action, waiting, emit));
            });
        }
        if shown == 0 {
            ui.add_space(t::SMALL);
            ui.label(t::muted("No shortcut matches that search."));
        }
        if !map.overrides().is_empty() {
            ui.add_space(t::SMALL);
            if ui.button("Reset every shortcut").clicked() {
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
        widgets::tag(ui, "Press a key (Esc cancels)", t::ACCENT);
    } else if bindings.is_empty() {
        ui.label(t::meta("No key", t::DIM));
    } else {
        for (i, binding) in bindings.iter().enumerate() {
            if i > 0 {
                ui.label(t::meta("or", t::DIM));
            }
            t::keycaps(ui, &binding.display());
        }
    }
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let mut changed = None;
        let response = ui.button(if listening { "Cancel" } else { "Change" });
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
        if !bindings.is_empty() && t::icon_button(ui, icons::X, "Remove the key").clicked() {
            let mut next = map.clone();
            next.clear(action);
            changed = Some(next);
        }
        if !map.is_default(action) {
            let defaults: Vec<_> = action.defaults().iter().map(|b| b.display()).collect();
            let hint = if defaults.is_empty() {
                "Back to no key, as it starts".to_owned()
            } else {
                format!("Back to the default: {}", defaults.join(" or "))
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
    widgets::section(ui, "Updates", |ui| {
        widgets::help(
            ui,
            "hitsounds-rs asks GitHub Releases for a newer version when it starts, downloads it in the background and installs it when you close the app. Nothing else is sent.",
        );
        let mut on = state.settings.checks_for_updates();
        if ui
            .checkbox(&mut on, "Check for updates when hitsounds-rs starts")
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
                if t::primary(ui, (t::icon(icons::ARROW_CLOCKWISE), "Restart to update"))
                    .on_hover_text(RESTART_HINT)
                    .clicked()
                {
                    emit(Intent::RestartToUpdate);
                }
                if ui.button("What's new").clicked() {
                    emit(Intent::UpdateNotes);
                }
            } else if !matches!(updates, Status::Unavailable(_))
                && ui
                    .add_enabled(!updates.busy(), Button::new("Check now"))
                    .clicked()
            {
                emit(Intent::CheckUpdates);
            }
        });
        ui.label(t::meta(format!("Version {}", update::VERSION), t::DIM));
    });
}

const RESTART_HINT: &str =
    "Close hitsounds-rs (asking to save first), install the update and open it again";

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
                "Shortcuts & gestures",
                "Every key and mouse gesture, with your own bindings",
            ),
            (
                HelpTab::HowItWorks,
                "How it works",
                "The four ideas behind a hitsound project",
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
    widgets::section(ui, "Base vs. Difficulty layers", |ui| {
        // D-92: the keys come from the keymap.
        let (next, previous) = (
            keys::label(Action::NextIssue),
            keys::label(Action::PreviousIssue),
        );
        let steps = if next.is_empty() || previous.is_empty() {
            String::new()
        } else {
            format!(" ({next} / {previous} step through them)")
        };
        widgets::help(
            ui,
            &format!(
                "Build your arrangement once on Base, and every difficulty starts from it. Switch to a difficulty tab to review its issues{steps} and to make changes that only that chart gets."
            ),
        );
    });
    widgets::section(ui, "3×4 osu! slots & priority", |ui| {
        widgets::help(
            ui,
            "osu! has twelve sounds: three sample sets in rows (Normal, Soft, Drum) and four sounds in columns (Normal, Whistle, Finish, Clap). Give sounds that play together different columns. When channels share a slot, the channel higher in the rack wins, so drag rack rows to set the priority.",
        );
    });
    widgets::section(ui, "Three volume controls", |ui| {
        widgets::help(
            ui,
            "Channel volume sets the balance between channels and is exported. The Hit volume lane shapes the volume over time and is exported as greenline volume. The Mixer's Listening levels only change what you hear while editing and are never exported.",
        );
    });
    widgets::section(ui, "Safe export & backups", |ui| {
        widgets::help(
            ui,
            "Direct export backs up every .osu and sample file it touches first, and you can restore them from Export › Backups. Hitsound-only copies never touch the mapset at all.",
        );
    });
    if crate::update::wiki_url().is_some() {
        ui.add_space(t::SMALL);
        if ui.link("Open the hitsounds-rs Wiki").clicked() {
            emit(Intent::OpenWiki);
        }
    }
}

fn shortcut_sheet(ui: &mut Ui) {
    // D-92: keys come from the keymap, so the sheet shows the user's own bindings.
    let k = |action| keys::label(action).to_owned();
    let both = |a: Action, b: Action| {
        let (a, b) = (keys::label(a), keys::label(b));
        match (a.is_empty(), b.is_empty()) {
            (false, false) => format!("{a} / {b}"),
            _ => format!("{a}{b}"),
        }
    };
    let text = |s: &str| s.to_owned();
    for (group, shortcuts) in [
        (
            "Placing hits",
            vec![
                ("Place a hit", text("Click a step")),
                ("Delete a hit", text("Right-click it")),
                ("Move hits", text("Drag, across time or channels")),
                ("Select hits", text("Drag a box")),
                ("Add to the selection", text("Ctrl+click")),
                ("Place at the playhead", k(Action::PlaceHit)),
                ("Delete the selection", k(Action::DeleteSelection)),
                ("Select all", k(Action::SelectAll)),
                ("Clear the selection", text("Esc")),
                ("Copy / cut the selection", text("Ctrl+C / Ctrl+X")),
                ("Paste at the playhead", text("Ctrl+V")),
            ],
        ),
        (
            "Tools",
            vec![
                ("Select: box select only", k(Action::ToolSelect)),
                ("Draw: place and move", k(Action::ToolDraw)),
                ("Paint: drag to fill every snap step", k(Action::ToolPaint)),
                ("Delete: click or drag over hits", k(Action::ToolDelete)),
            ],
        ),
        (
            "Listening",
            vec![
                ("Play / pause", k(Action::PlayPause)),
                ("Go to the start", k(Action::GoToStart)),
                // D-159
                (
                    "Previous / next bookmark",
                    both(Action::PreviousBookmark, Action::NextBookmark),
                ),
                (
                    "Bookmark keys on another keyboard layout",
                    text("Rebind in App settings › Shortcuts"),
                ),
                ("Song or drum stem", k(Action::ToggleMonitor)),
                ("Seek", text("Click the ruler or waveform")),
                ("Step by snap / four steps", text("Wheel / Shift+wheel")),
                ("Zoom at the pointer", text("Alt+wheel")),
                ("Change the snap divisor", text("Ctrl+wheel")),
            ],
        ),
        (
            "Channels",
            vec![
                ("Mute / solo", text("Click / right-click the light")),
                ("Volume", text("Drag the knob")),
                ("Rename", text("Double-click the name")),
                ("Change priority", text("Drag the row handle")),
                ("Channel menu", text("Right-click the name")),
                ("Scroll channels", text("Wheel over the rack")),
            ],
        ),
        (
            "Hit volume",
            vec![
                ("Add a point", text("Ctrl+click")),
                ("Move a point", text("Drag it")),
                ("Switch ramp and step", text("Click a point")),
                ("Delete a point", text("Right-click it")),
            ],
        ),
        (
            "Difficulties",
            vec![
                (
                    "Next / previous issue",
                    both(Action::NextIssue, Action::PreviousIssue),
                ),
                (
                    "Add a hit on an object",
                    text("Right-click the Objects lane"),
                ),
                ("Mute or replace a channel", text("Right-click its name")),
            ],
        ),
        (
            "Panels and files",
            vec![
                ("Channel settings", k(Action::PanelChannel)),
                ("Difficulty review", k(Action::PanelReview)),
                ("Browser", k(Action::PanelBrowser)),
                ("Mixer", k(Action::PanelMixer)),
                ("Piano roll", k(Action::PanelPiano)),
                ("Show or hide the waveform", k(Action::ToggleWaveform)),
                ("Export", k(Action::Export)),
                ("Command palette", k(Action::Palette)),
                (
                    "New / open project",
                    both(Action::NewProject, Action::OpenProject),
                ),
                (
                    "Save / close project",
                    both(Action::Save, Action::CloseProject),
                ),
                ("Undo / redo", both(Action::Undo, Action::Redo)),
                ("App settings", k(Action::Settings)),
                (
                    "Interface scale larger / smaller",
                    both(Action::ScaleUp, Action::ScaleDown),
                ),
                ("Interface scale 100%", k(Action::ScaleReset)),
                ("This sheet", k(Action::Help)),
            ],
        ),
    ] {
        ui.label(t::display(group, t::TITLE_SIZE));
        for (action, shortcut) in shortcuts {
            ui.columns(2, |columns| {
                columns[0].add(egui::Label::new(t::muted(action)).wrap());
                if shortcut.is_empty() {
                    columns[1].label(t::meta("No key", t::DIM));
                } else if shortcut.contains(' ') {
                    columns[1].add(egui::Label::new(t::meta(shortcut, t::MUTED)).wrap());
                } else {
                    t::keycaps(&mut columns[1], &shortcut);
                }
            });
        }
        ui.add_space(t::SPACE);
    }
    widgets::help(
        ui,
        "Change any key in App settings, under Keyboard shortcuts.",
    );
}

fn about(ui: &mut Ui, logo: &TextureHandle, encore: bool) {
    ui.horizontal(|ui| {
        ui.image((logo.id(), vec2(t::HERO_SIZE, t::HERO_SIZE)));
        ui.vertical(|ui| {
            ui.label(t::display("Introducing hitsounds-rs", t::HEADING_SIZE));
            ui.label(t::muted("Engineered for an audience of one."));
        });
    });
    ui.add_space(t::GAP);
    ui.label(t::meta(
        format!("Version {}  ·  Market of One", env!("CARGO_PKG_VERSION")),
        t::DIM,
    ));
    if encore {
        ui.horizontal_wrapped(|ui| {
            ui.label(t::icon(icons::SPARKLE).color(t::DIFFICULTY));
            ui.label(t::meta(
                "STANDING OVATION FROM 100% OF THE AUDIENCE",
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
                                "Cancelling separation…"
                            } else {
                                "Separating drums"
                            };
                            ui.label(RichText::new(title).color(t::TEXT));
                            ui.add(egui::Label::new(t::meta(&card.detail, t::MUTED)).truncate());
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let response = ui.add_enabled(!card.cancelling, Button::new("Cancel"));
                            if widgets::describe(
                                response,
                                "Stop the separation after the current segment",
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
                        if t::icon_button(ui, icons::X, "Dismiss message").clicked() {
                            emit(Intent::DismissToast);
                        }
                    });
                    if toast.action == Some(ToastAction::Update) {
                        ui.horizontal(|ui| {
                            if t::primary(ui, (t::icon(icons::ARROW_CLOCKWISE), "Restart now"))
                                .on_hover_text(RESTART_HINT)
                                .clicked()
                            {
                                emit(Intent::DismissToast);
                                emit(Intent::RestartToUpdate);
                            }
                            if ui.button("What's new").clicked() {
                                emit(Intent::UpdateNotes);
                            }
                            if ui.button("Later").clicked() {
                                emit(Intent::DismissToast);
                            }
                        });
                    }
                    if let Some(ToastAction::MidiChanged(index)) = toast.action {
                        ui.horizontal(|ui| {
                            if t::primary(ui, (t::icon(icons::ARROW_CLOCKWISE), "Reload"))
                                .on_hover_text("Apply what changed in the file. Anything you edited in the app stays as it is")
                                .clicked()
                            {
                                emit(Intent::Job(Job::ReloadMidi(None)));
                                emit(Intent::DismissToast);
                            }
                            if ui
                                .button("Review")
                                .on_hover_text("Open the import tab with the link's settings and see the changes as ghosts")
                                .clicked()
                            {
                                emit(Intent::Job(Job::EditMidiLink(index)));
                                emit(Intent::DismissToast);
                            }
                        });
                    }
                    if toast.action == Some(ToastAction::Recover) {
                        ui.horizontal(|ui| {
                            if t::primary(ui, (t::icon(icons::ARROW_COUNTER_CLOCKWISE), "Restore"))
                                .on_hover_text("Open the project with the changes it had. They stay unsaved until you save")
                                .clicked()
                            {
                                emit(Intent::DismissToast);
                                emit(Intent::Recover { restore: true });
                            }
                            if ui
                                .button("Discard")
                                .on_hover_text("Throw the unsaved changes away. The project keeps its last save")
                                .clicked()
                            {
                                emit(Intent::DismissToast);
                                emit(Intent::Recover { restore: false });
                            }
                        });
                    }
                    if toast.action == Some(ToastAction::Separate) {
                        ui.horizontal(|ui| {
                            if t::primary(ui, (t::icon(icons::WAVEFORM), "Separate drum stem"))
                                .on_hover_text("Run drum separation on the song now (Project settings has the same button)")
                                .clicked()
                            {
                                emit(Intent::Job(Job::Separate));
                                emit(Intent::DismissToast);
                            }
                            if ui.button("Not now").clicked() {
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

    /// App settings drawn alone in a window of `size`, recording picked languages.
    fn settings_harness(size: egui::Vec2) -> egui_kittest::Harness<'static, SettingsState> {
        use eframe::egui::{ColorImage, TextureOptions};
        let snapshot = Snapshot {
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
            soundfonts: Default::default(),
        };
        let mut harness = egui_kittest::Harness::builder()
            .with_size(size)
            .build_state(
                |ctx, s: &mut SettingsState| {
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
                        Dialog::Settings,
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
}
