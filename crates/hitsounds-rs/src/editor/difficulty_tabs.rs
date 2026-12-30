//! The strip under the toolbar: the Base and difficulty tabs, and what is left to review.

use crate::{
    app::Intent,
    i18n,
    shortcuts::{self, Shortcut},
    theme as t,
    views::Emit,
    widgets::{self, Hint},
    worker::{Job, ProjectView},
};
use eframe::egui::{
    self, Align, Button, Context, Frame, Label, Layout, Margin, RichText, ScrollArea, StrokeKind,
    Ui, vec2,
};
use egui_phosphor::regular as icons;

/// Which layer edits go to: the base (all difficulties) or one difficulty (D-50).
pub(super) fn layer_strip(ctx: &Context, view: &ProjectView, ready: bool, emit: Emit<'_>) {
    let diff = view
        .layer
        .file
        .as_deref()
        .and_then(|file| view.project.diff(file));
    let fill = if diff.is_some() {
        t::CHROME.lerp_to_gamma(t::DIFFICULTY, 0.07)
    } else {
        t::CHROME
    };
    egui::TopBottomPanel::top("layer-bar")
        .exact_height(t::LAYER_BAR_HEIGHT)
        .frame(
            Frame::new()
                .fill(fill)
                .inner_margin(Margin::symmetric(t::SPACE as i8, 0)),
        )
        .show(ctx, |ui| {
            let bar = ui.max_rect();
            ui.painter().hline(
                bar.expand2(vec2(t::SPACE, 0.0)).x_range(),
                bar.bottom() - t::HAIRLINE,
                t::stroke(t::EDGE),
            );
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = t::SMALL;
                ui.label(t::muted(i18n::t("editor-editing")));
                ui.add_space(t::SMALL);
                let tabs = (ui.available_width() * 0.6).max(200.0);
                ui.allocate_ui_with_layout(
                    vec2(tabs, t::LAYER_BAR_HEIGHT),
                    Layout::left_to_right(Align::Center),
                    |ui| layer_tabs(ui, view, ready, emit),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(diff) = diff {
                        let issues = view.layer.issues.len();
                        if issues > 0 {
                            for (glyph, label, shortcut, backwards) in [
                                (
                                    icons::CARET_DOWN,
                                    i18n::t("editor-next-issue"),
                                    shortcuts::label(Shortcut::NextIssue),
                                    false,
                                ),
                                (
                                    icons::CARET_UP,
                                    i18n::t("editor-previous-issue"),
                                    shortcuts::label(Shortcut::PreviousIssue),
                                    true,
                                ),
                            ] {
                                let response = ui
                                    .add_enabled_ui(ready, |ui| {
                                        widgets::tool_button(ui, glyph, &label, false, None)
                                    })
                                    .inner;
                                if widgets::describe(response, &label, shortcut).clicked() {
                                    emit(Intent::StepIssue { backwards });
                                }
                            }
                            widgets::tag(
                                ui,
                                i18n::tf("editor-to-review", &[("count", issues.into())]),
                                t::EMPTY_HIT,
                            );
                        } else {
                            widgets::tag(ui, i18n::t("editor-nothing-to-review"), t::MATCHED);
                        }
                        ui.add(
                            Label::new(
                                RichText::new(i18n::tf(
                                    "editor-changes-apply-to",
                                    &[("difficulty", diff.label.as_str().into())],
                                ))
                                .color(t::DIFFICULTY),
                            )
                            .truncate(),
                        );
                    } else {
                        ui.add(
                            Label::new(t::muted(i18n::t("editor-base-plays-everywhere")))
                                .truncate(),
                        );
                    }
                });
            });
        });
}

fn layer_tabs(ui: &mut Ui, view: &ProjectView, ready: bool, emit: Emit<'_>) {
    ScrollArea::horizontal()
        .id_salt("layer-tabs")
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                let base = view.layer.file.is_none();
                let response = layer_tab(ui, &i18n::t("editor-base"), None, base, t::ACCENT, ready);
                if widgets::describe(response, &i18n::t("editor-base-hint"), "").clicked() && !base
                {
                    emit(Intent::Job(Job::SelectLayer(None)));
                }
                for diff in &view.project.diffs {
                    let exists = view.available_diffs.contains(&diff.file);
                    let active = view.layer.file.as_ref() == Some(&diff.file);
                    let (badge, note) = if !exists {
                        (
                            Some((icons::WARNING.to_owned(), t::WARNING, true)),
                            "editor-diff-missing",
                        )
                    } else if !diff.enabled {
                        (None, "editor-diff-left-out")
                    } else {
                        match view.layer.badges.get(&diff.file).copied() {
                            Some(0) => (
                                Some((icons::CHECK.to_owned(), t::MATCHED, true)),
                                "editor-diff-nothing-left",
                            ),
                            Some(count) => (
                                Some((count.to_string(), t::EMPTY_HIT, false)),
                                "editor-diff-still-to-review",
                            ),
                            None => (None, "editor-diff-not-checked"),
                        }
                    };
                    let colour = if !diff.enabled || !exists {
                        t::DIM
                    } else {
                        t::DIFFICULTY
                    };
                    let response = layer_tab(ui, &diff.label, badge, active, colour, ready);
                    if response.contains_pointer() {
                        widgets::hint(
                            ui.ctx(),
                            Hint::new(i18n::tf(
                                note,
                                &[("difficulty", diff.label.as_str().into())],
                            ))
                            .key(i18n::t("key-click"), i18n::t("editor-diff-click")),
                        );
                    }
                    if response.on_hover_text(&diff.file).clicked() && !active {
                        emit(Intent::Job(Job::SelectLayer(Some(diff.file.clone()))));
                    }
                }
            });
        });
}

/// One layer tab: its name and, for a difficulty, a badge with its open issues.
fn layer_tab(
    ui: &mut Ui,
    title: &str,
    badge: Option<(String, egui::Color32, bool)>,
    active: bool,
    colour: egui::Color32,
    ready: bool,
) -> egui::Response {
    let text = RichText::new(title).color(if active { colour } else { t::MUTED });
    let button = match &badge {
        Some((label, tint, true)) => Button::selectable(
            active,
            (text, t::icon(label.as_str()).size(12.0).color(*tint)),
        ),
        Some((label, tint, false)) => {
            Button::selectable(active, (text, t::meta(label.as_str(), *tint)))
        }
        None => Button::selectable(active, text),
    };
    let fill = if active {
        colour.gamma_multiply(0.16)
    } else {
        egui::Color32::TRANSPARENT
    };
    let response = ui.add_enabled(
        ready,
        button
            .fill(fill)
            .frame_when_inactive(active)
            .min_size(vec2(0.0, t::CONTROL_HEIGHT)),
    );
    if active {
        let rect = response.rect;
        ui.painter().rect_stroke(
            rect,
            t::CONTROL_RADIUS,
            t::stroke(colour.gamma_multiply(0.6)),
            StrokeKind::Inside,
        );
    }
    response
}
