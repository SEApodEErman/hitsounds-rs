//! The home page: the first-run setup steps and the recent projects.

use super::{Emit, menu_bar::shortcut_hint};
use crate::{
    app::Intent,
    i18n,
    shortcuts::Shortcut,
    theme as t, widgets,
    worker::{Job, Snapshot},
};
use eframe::egui::{
    self, Align, Align2, Button, FontId, Frame, Id, Layout, Rect, Sense, StrokeKind, TextureHandle,
    Ui, pos2, vec2,
};
use egui_phosphor::regular as icons;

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
                    Shortcut::OpenProject,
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
        // column, so a longer button never covers the text (localization.md §15.3).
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

pub(super) fn recent(
    ui: &mut Ui,
    logo: &TextureHandle,
    state: &Snapshot,
    available: bool,
    emit: Emit<'_>,
) {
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
