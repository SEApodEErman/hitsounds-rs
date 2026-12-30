//! The labels and switches beside the ruler, waveform, Volume and Objects lanes.

use super::{ChannelRack, RackState, row::mini};
use crate::editor::{
    EditorAction,
    timeline::{Canvas, edit},
};
use crate::{
    app::Intent,
    i18n,
    shortcuts::{self, Shortcut},
    theme as t,
    views::{Emit, SettingsTab},
    widgets::{self, Segment},
    worker::Job,
};
use eframe::egui::{
    self, Align, Align2, Button, Color32, FontId, Id, Layout, Painter, Popup, PopupKind, Rect,
    Sense, SetOpenCommand, Ui, UiBuilder, pos2, vec2,
};
use egui_phosphor::regular as icons;
use hs_core::{Edit, project::Monitor};
use std::cell::RefCell;

/// Draws the words beside the lanes. A label stops short of the controls on its right,
/// ending in "…" with the whole text on hover, since a translation can run far longer
/// than the English (localization.md §15.3).
struct Labels {
    p: Painter,
    left: f32,
    right: f32,
    /// The labels that were cut, for their hover text.
    cut: RefCell<Vec<(Rect, String)>>,
}

impl Labels {
    fn fitted(
        &self,
        pos: egui::Pos2,
        align: Align2,
        label: &str,
        font: FontId,
        colour: Color32,
        until: f32,
    ) -> Rect {
        let (rect, was_cut) =
            widgets::fitted_text(&self.p, pos, align, label, font, colour, until - pos.x);
        if was_cut {
            self.cut.borrow_mut().push((rect, label.to_owned()));
        }
        rect
    }

    /// The first line of a lane's label.
    fn title(&self, rect: Rect, label: &str, colour: Color32, until: f32) {
        self.fitted(
            pos2(self.left, rect.top() + 6.0),
            Align2::LEFT_TOP,
            label,
            FontId::proportional(12.0),
            colour,
            until,
        );
    }

    /// The smaller line under it.
    fn note(&self, rect: Rect, label: &str, colour: Color32, until: f32) {
        self.fitted(
            pos2(self.left, rect.top() + 24.0),
            Align2::LEFT_TOP,
            label,
            FontId::proportional(t::META_SIZE),
            colour,
            until,
        );
    }

    /// The right-hand `width` points of a lane's row, for its control.
    fn cell(&self, rect: Rect, width: f32) -> Rect {
        Rect::from_min_max(
            pos2(self.right - width, rect.top()),
            pos2(self.right, rect.bottom() - t::HAIRLINE),
        )
    }
}

impl ChannelRack {
    /// The labels and switches beside the ruler, waveform, volume and objects lanes.
    /// Returns a new Reference Objects choice from the Base layer's picker (D-154).
    pub(super) fn header(
        &self,
        ui: &mut Ui,
        canvas: &Canvas<'_>,
        state: &RackState,
        emit: Emit<'_>,
    ) -> Option<Option<String>> {
        let g = canvas.geometry;
        let labels = Labels {
            p: ui.painter().with_clip_rect(g.rack),
            left: g.rack.left() + t::SPACE,
            right: g.rack.right() - t::GAP,
            cut: RefCell::default(),
        };
        ruler_row(ui, canvas, state, &labels, emit);
        audio_row(ui, canvas, state, &labels, emit);
        volume_row(ui, canvas, state, &labels, emit);
        let guide_pick = objects_row(ui, canvas, state, &labels);
        // D-181: the Clips strip's label, on its first row beside the active-pattern
        // pill the timeline draws (D-206).
        if g.clips.height() > 0.0 {
            labels.fitted(
                pos2(labels.left, g.clips.top() + t::CLIPS_HEIGHT / 2.0),
                Align2::LEFT_CENTER,
                &i18n::t("rail-clips"),
                FontId::proportional(12.0),
                t::MUTED,
                labels.right - crate::editor::clips::PILL_WIDTH - t::GAP,
            );
        }
        for y in [
            g.ruler.bottom(),
            g.wave.bottom(),
            g.volume.bottom(),
            g.objects.bottom(),
            g.clips.bottom(),
        ] {
            labels
                .p
                .hline(g.rack.x_range(), y - t::HAIRLINE, t::stroke(t::EDGE));
        }
        for (i, (rect, text)) in labels.cut.into_inner().into_iter().enumerate() {
            ui.interact(rect, Id::new(("rail-cut-label", i)), Sense::hover())
                .on_hover_text(text);
        }
        guide_pick
    }
}

/// The ruler's row: what the rows below are, and the view controls of the timeline.
fn ruler_row(ui: &mut Ui, canvas: &Canvas<'_>, state: &RackState, labels: &Labels, emit: Emit<'_>) {
    let g = canvas.geometry;
    let mut x = labels.right;
    for (glyph, label, shortcut, on, act) in [
        (
            icons::ARROWS_OUT_LINE_HORIZONTAL,
            i18n::t("rail-fit"),
            String::new(),
            false,
            EditorAction::Fit,
        ),
        (
            icons::MAGNIFYING_GLASS_PLUS,
            i18n::t("rail-zoom-in"),
            shortcuts::t("key-alt-wheel"),
            false,
            EditorAction::ZoomIn,
        ),
        (
            icons::MAGNIFYING_GLASS_MINUS,
            i18n::t("rail-zoom-out"),
            shortcuts::t("key-alt-wheel"),
            false,
            EditorAction::ZoomOut,
        ),
        (
            icons::CROSSHAIR_SIMPLE,
            i18n::t("rail-follow"),
            String::new(),
            state.follow,
            EditorAction::Follow,
        ),
        (
            icons::WAVEFORM,
            i18n::t("rail-show-waveform"),
            shortcuts::label(Shortcut::ToggleWaveform).to_owned(),
            state.wave,
            EditorAction::Waveform,
        ),
    ] {
        let rect = Rect::from_center_size(pos2(x - 11.0, g.ruler.center().y), vec2(22.0, 20.0));
        x -= 24.0;
        if mini(
            ui,
            rect,
            // By icon, not the localized label, so a language switch keeps the id.
            Id::new(("rail-view", glyph)),
            glyph,
            on,
            &label,
            &shortcut,
        )
        .clicked()
        {
            emit(Intent::Editor(act));
        }
    }
    // The count follows the word, however long it is in this language.
    let count = canvas.view.project.channels.len().to_string();
    let count_width = widgets::text_width(ui, &count, FontId::monospace(t::META_SIZE));
    let channels = labels.fitted(
        pos2(labels.left, g.ruler.center().y),
        Align2::LEFT_CENTER,
        &i18n::t("rail-channels"),
        FontId::proportional(12.0),
        t::TEXT,
        x - t::GAP - count_width - 6.0,
    );
    labels.p.text(
        pos2(channels.right() + 6.0, g.ruler.center().y),
        Align2::LEFT_CENTER,
        count,
        FontId::monospace(t::META_SIZE),
        t::DIM,
    );
    let info = ui.interact(
        Rect::from_min_max(
            pos2(g.rack.left(), g.ruler.top()),
            pos2(channels.right() + 6.0 + count_width, g.ruler.bottom()),
        ),
        Id::new("rail-priority-note"),
        Sense::hover(),
    );
    widgets::describe(info, &i18n::t("rail-priority-hint"), "");
}

/// The waveform's row: which audio you hear behind the hitsounds.
fn audio_row(ui: &mut Ui, canvas: &Canvas<'_>, state: &RackState, labels: &Labels, emit: Emit<'_>) {
    let g = canvas.geometry;
    let view = canvas.view;
    let stems = view.project.audio.monitor == Monitor::Stems && view.stem_ready;
    let current = if stems {
        Monitor::Stems
    } else {
        Monitor::Original
    };
    let stem_hint = if view.active_audio_differs {
        i18n::tf(
            "rail-stem-other-audio-hint",
            &[
                (
                    "ref",
                    view.reference_audio_name.as_deref().unwrap_or("").into(),
                ),
                (
                    "diff",
                    view.active_audio_name.as_deref().unwrap_or("").into(),
                ),
            ],
        )
    } else if view.stem_ready {
        i18n::t("rail-stem-hint")
    } else {
        i18n::t("rail-no-stem-hint")
    };
    let words = [
        i18n::t("rail-song"),
        i18n::t("rail-song-hint"),
        i18n::t("rail-stem"),
        stem_hint,
    ];
    let segments = [
        Segment {
            value: Monitor::Original,
            icon: "",
            label: &words[0],
            hint: &words[1],
            shortcut: shortcuts::label(Shortcut::ToggleMonitor),
            enabled: true,
        },
        Segment {
            value: Monitor::Stems,
            icon: "",
            label: &words[2],
            hint: &words[3],
            shortcut: if view.stem_ready {
                shortcuts::label(Shortcut::ToggleMonitor)
            } else {
                ""
            },
            enabled: !view.active_audio_differs,
        },
    ];
    // As wide as Song / Stem read in this language, so the switch never runs past
    // the rack (localization.md §15.3).
    let switch = widgets::segmented_width(ui, &segments, widgets::SegmentFit::IconAndLabel);
    let until = labels.right - switch - t::GAP;
    labels.title(g.wave, &i18n::t("rail-listen-to"), t::TEXT, until);
    if state.wave {
        if view.active_audio_differs
            && let Some(audio_name) = view.active_audio_name.as_deref()
        {
            labels.note(g.wave, audio_name, t::MUTED, until);
        } else {
            labels.note(
                g.wave,
                &i18n::t(if stems {
                    "rail-stem-waveform"
                } else {
                    "rail-song-waveform"
                }),
                t::DIM,
                until,
            );
        }
    }
    // D-158: Stem stays clickable without a stem, and then offers to make one.
    // On a difficulty with a different audio file, Stem is disabled instead (D-193).
    let mut stem_setup = false;
    ui.scope_builder(
        UiBuilder::new()
            .id_salt("monitor-switch")
            .max_rect(labels.cell(g.wave, switch))
            .layout(Layout::left_to_right(Align::Center)),
        |ui| {
            ui.add_enabled_ui(canvas.ready, |ui| {
                let picked =
                    widgets::segmented(ui, current, &segments, widgets::SegmentFit::IconAndLabel);
                match picked {
                    Some(Monitor::Stems) if !view.stem_ready && !view.active_audio_differs => {
                        stem_setup = true;
                    }
                    Some(source) => emit(Intent::Job(Job::Monitor(source))),
                    None => {}
                }
            });
        },
    );
    if !view.stem_ready && !view.active_audio_differs {
        stem_popup(ui, labels.cell(g.wave, switch), stem_setup, state, emit);
    }
}

/// Offers to make or import a drum stem, under the Stem switch. `toggle` opens or closes it.
fn stem_popup(ui: &mut Ui, under: Rect, toggle: bool, state: &RackState, emit: Emit<'_>) {
    let popup_id = Id::new("stem-setup-popup");
    Popup::new(popup_id, ui.ctx().clone(), under, ui.layer_id())
        .kind(PopupKind::Menu)
        .layout(Layout::top_down_justified(Align::Min))
        .gap(2.0)
        .open_memory(toggle.then_some(SetOpenCommand::Toggle))
        .show(|ui| {
            ui.set_width(t::MENU_WIDTH - 20.0);
            ui.label(t::display(i18n::t("rail-drum-stem"), t::TITLE_SIZE));
            if state.stem.separating {
                ui.label(t::meta(i18n::t("rail-separating"), t::ACCENT));
                if ui
                    .button((t::icon(icons::STOP), i18n::t("rail-cancel")))
                    .clicked()
                {
                    emit(Intent::CancelSeparation);
                    ui.close();
                }
            } else if !state.stem.runtime_ready {
                ui.add_enabled(false, Button::new(i18n::t("rail-separate")));
                ui.label(t::meta(crate::shortcuts::t("rail-no-runtime"), t::WARNING));
            } else if state.stem.model_ready {
                if ui.button(i18n::t("rail-separate")).clicked() {
                    emit(Intent::Job(Job::Separate));
                    ui.close();
                }
            } else if widgets::describe(
                ui.button(i18n::t("rail-set-up-model")),
                &i18n::t("rail-set-up-model-hint"),
                "",
            )
            .clicked()
            {
                emit(Intent::ShowSettings(SettingsTab::Setup));
                ui.close();
            }
            if ui
                .add_enabled(
                    !state.stem.separating,
                    Button::new(i18n::t("rail-import-stem")),
                )
                .clicked()
            {
                emit(Intent::Job(Job::ImportStem));
                ui.close();
            }
        });
}

/// The volume lane's row: the hit volume, or one channel's volume curve in its place with
/// a way back (D-179).
fn volume_row(
    ui: &mut Ui,
    canvas: &Canvas<'_>,
    state: &RackState,
    labels: &Labels,
    emit: Emit<'_>,
) {
    let g = canvas.geometry;
    let view = canvas.view;
    if let Some(channel) = state.level.and_then(|id| view.project.channel(id)) {
        let done = widgets::button_width(ui, &i18n::t("rail-level-done")).max(64.0);
        let until = labels.right - done - t::GAP;
        labels.title(
            g.volume,
            &i18n::tf(
                "rail-level-title",
                &[("channel", channel.name.as_str().into())],
            ),
            t::channel_color(&channel.color),
            until,
        );
        labels.note(g.volume, &i18n::t("rail-level-note"), t::DIM, until);
        ui.scope_builder(
            UiBuilder::new()
                .id_salt("volume-level-done")
                .max_rect(labels.cell(g.volume, done))
                .layout(Layout::right_to_left(Align::Center)),
            |ui| {
                let response = ui.add(Button::new(i18n::t("rail-level-done")));
                if widgets::describe(response, &i18n::t("rail-level-done-hint"), "").clicked() {
                    emit(Intent::Editor(EditorAction::EditLevel(None)));
                }
            },
        );
    } else {
        // Volume row: the envelope every hit's volume follows (D-44).
        let own = view
            .layer
            .file
            .as_deref()
            .and_then(|file| view.project.diff(file))
            .filter(|diff| diff.volume.is_some());
        let use_shared = widgets::button_width(ui, &i18n::t("rail-use-shared")).max(96.0);
        let until = if own.is_some() {
            labels.right - use_shared - t::GAP
        } else {
            labels.right
        };
        labels.title(g.volume, &i18n::t("rail-hit-volume"), t::TEXT, until);
        labels.note(
            g.volume,
            &i18n::t(if own.is_some() {
                "rail-own-curve"
            } else {
                "rail-shared-curve"
            }),
            if own.is_some() { t::DIFFICULTY } else { t::DIM },
            until,
        );
        if own.is_some() {
            ui.scope_builder(
                UiBuilder::new()
                    .id_salt("volume-shared")
                    .max_rect(labels.cell(g.volume, use_shared))
                    .layout(Layout::right_to_left(Align::Center)),
                |ui| {
                    let response =
                        ui.add_enabled(canvas.ready, Button::new(i18n::t("rail-use-shared")));
                    if widgets::describe(response, &i18n::t("rail-use-shared-hint"), "").clicked() {
                        edit(
                            emit,
                            Edit::SetVolume {
                                diff: view.layer.file.clone(),
                                points: None,
                            },
                        );
                    }
                },
            );
        }
    }
}

/// The Objects lane's row. On Base it picks the difficulty whose objects are shown as a
/// guide, and returns a new choice (D-154); in a difficulty it is the marks' legend.
fn objects_row(
    ui: &mut Ui,
    canvas: &Canvas<'_>,
    state: &RackState,
    labels: &Labels,
) -> Option<Option<String>> {
    let g = canvas.geometry;
    let view = canvas.view;
    let mut guide_pick = None;
    // Objects row on Base: a read-only guide of a reference difficulty's objects, in
    // neutral chrome so Base never looks like a difficulty layer (D-154).
    if g.objects.height() > 0.0 && view.layer.file.is_none() {
        let resolved = crate::editor::timeline::guide_file(state.guide.as_deref(), view);
        labels.fitted(
            pos2(labels.left, g.objects.center().y),
            Align2::LEFT_CENTER,
            &i18n::t("rail-guide"),
            FontId::proportional(12.0),
            t::MUTED,
            labels.right - 112.0 - t::GAP,
        );
        let diff_label = |file: &str| {
            view.project
                .diff(file)
                .map_or_else(|| file.to_owned(), |diff| diff.label.clone())
        };
        ui.scope_builder(
            UiBuilder::new()
                .id_salt("guide-picker")
                .max_rect(labels.cell(g.objects, 112.0))
                .layout(Layout::right_to_left(Align::Center)),
            |ui| {
                ui.add_enabled_ui(canvas.ready, |ui| {
                    let shown = resolved.map_or_else(|| i18n::t("rail-guide-off"), diff_label);
                    let picker = egui::ComboBox::from_id_salt("guide-diff")
                        .selected_text(t::meta(shown, t::MUTED))
                        .width(88.0)
                        .show_ui(ui, |ui| {
                            if ui
                                .selectable_label(resolved.is_none(), i18n::t("rail-guide-off"))
                                .clicked()
                            {
                                guide_pick = Some(Some(String::new()));
                            }
                            for diff in &view.project.diffs {
                                if !view
                                    .guides
                                    .get(&diff.file)
                                    .is_some_and(|times| !times.is_empty())
                                {
                                    continue;
                                }
                                let active = resolved == Some(diff.file.as_str());
                                if ui.selectable_label(active, &diff.label).clicked() {
                                    guide_pick = Some(Some(diff.file.clone()));
                                }
                            }
                        })
                        .response;
                    widgets::describe(picker, &i18n::t("rail-guide-hint"), "");
                });
            },
        );
    } else if g.objects.height() > 0.0 {
        // In a difficulty the row is the legend of what happened to each hit (D-50).
        labels.fitted(
            pos2(labels.left, g.objects.center().y),
            Align2::LEFT_CENTER,
            &i18n::t("rail-objects"),
            FontId::proportional(12.0),
            t::DIFFICULTY,
            labels.right - 5.0 * 19.0 - t::GAP,
        );
        let mut x = labels.right;
        for (mark, label, colour) in [
            (icons::DOT, "rail-legend-tick", t::TICK_HIT),
            (icons::X, "rail-legend-empty", t::EMPTY_HIT),
            (icons::MINUS, "rail-legend-muted", t::MUTED_HIT),
            (icons::CARET_RIGHT, "rail-legend-fallback", t::FALLBACK),
            (icons::CHECK, "rail-legend-matched", t::MATCHED),
        ] {
            let rect =
                Rect::from_center_size(pos2(x - 9.0, g.objects.center().y), vec2(18.0, 18.0));
            x -= 19.0;
            let response = ui.interact(rect, Id::new(("legend", mark)), Sense::hover());
            labels.p.text(
                rect.center(),
                Align2::CENTER_CENTER,
                mark,
                FontId::new(12.0, t::icon_family()),
                colour,
            );
            widgets::describe(response, &i18n::t(label), "");
        }
    }
    guide_pick
}
