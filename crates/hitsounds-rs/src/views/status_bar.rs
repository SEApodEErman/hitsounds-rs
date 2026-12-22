//! The status bar under the workspace, and the job it says is running.

use super::Emit;
use crate::{
    app::{Dialog, Intent},
    editor::Status,
    i18n, theme as t, widgets,
    worker::{Busy, Snapshot},
};
use eframe::egui::{self, Align, Button, Context, Frame, Layout, Margin, Ui, vec2};
use egui_phosphor::regular as icons;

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
