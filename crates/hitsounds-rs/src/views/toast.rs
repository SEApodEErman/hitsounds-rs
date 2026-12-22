//! The cards over the workspace: toasts, and the progress of a drum separation (D-72).

use super::{Emit, app_settings::restart_hint};
use crate::{
    app::{Intent, SeparationCard, Toast, ToastAction},
    i18n, theme as t, widgets,
    worker::Job,
};
use eframe::egui::{
    self, Align, Align2, Button, Context, Id, Layout, RichText, WidgetInfo, WidgetType, vec2,
};
use egui_phosphor::regular as icons;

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
