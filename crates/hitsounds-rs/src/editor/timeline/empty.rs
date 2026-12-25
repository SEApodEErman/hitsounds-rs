//! The card over a timeline with nothing on it yet (D-155).

use super::{Canvas, Timeline};
use crate::editor::template_menu::{add, saved_items};
use crate::{
    app::Intent,
    i18n, theme as t,
    views::Emit,
    widgets,
    worker::{Job, TemplateSource},
};
use eframe::egui::{self, Align, Frame, Layout, Margin, Rect, Sense, Ui, UiBuilder, pos2};
use egui_phosphor::regular as icons;
use hs_core::BuiltinTemplate;
use hs_session::template_folder::Listing;

impl Timeline {
    /// The interactive card over an empty timeline (D-155).
    pub(super) fn empty_card(&self, ui: &mut Ui, canvas: &Canvas<'_>, emit: Emit<'_>) {
        let g = canvas.geometry;
        if !canvas.view.project.channels.is_empty() || g.lanes.height() < 24.0 {
            return;
        }
        // Centred in the lanes once its height is known (ux-and-onboarding.md §16.3), and
        // never higher than 16 pt below their top when they are short. When both docks are
        // open on a small window, tighten the padding and scroll so nothing clips.
        let tight = g.lanes.width() < 280.0;
        let outer = if tight { t::SMALL } else { t::SPACE };
        let inner = if tight { t::GAP } else { t::SPACE };
        let height_id = ui.id().with("empty-timeline-height");
        let height: Option<f32> = ui.data(|d| d.get_temp(height_id));
        let top = height.map_or(0.0, |height| {
            g.lanes.center().y - height / 2.0 - g.lanes.top()
        });
        let top_pad = if tight { t::GAP } else { 16.0 };
        let area = Rect::from_min_max(
            pos2(g.lanes.left() + outer, g.lanes.top() + top.max(top_pad)),
            pos2(g.lanes.right() - outer, g.lanes.bottom() - outer),
        );
        let max_inner_height = (g.lanes.height() - top_pad - outer - 2.0 * inner).max(40.0);
        let card_width = (area.width() - 2.0 * inner).clamp(120.0, 440.0);
        ui.scope_builder(
            UiBuilder::new()
                .id_salt("empty-timeline")
                .max_rect(area)
                .layout(Layout::top_down(Align::Center)),
            |ui| {
                ui.set_clip_rect(g.lanes.intersect(ui.clip_rect()));
                // The card takes the clicks and drags that miss its buttons, so they
                // don't seek or box-select the timeline behind it. Its sense sits below
                // the buttons' (egui's `UiBuilder::sense`).
                let card =
                    ui.scope_builder(UiBuilder::new().sense(Sense::click_and_drag()), |ui| {
                        ui.add_enabled_ui(canvas.ready, |ui| {
                            Frame::new()
                                .fill(t::SURFACE)
                                .stroke(t::stroke(t::EDGE))
                                .corner_radius(t::CARD_RADIUS)
                                .inner_margin(Margin::same(inner as i8))
                                .show(ui, |ui| {
                                    ui.set_width(card_width);
                                    if tight {
                                        // Wrap multi-word buttons instead of clipping at
                                        // 940×560 with both docks open.
                                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                                    }
                                    egui::ScrollArea::vertical()
                                        .id_salt("empty-timeline-scroll")
                                        .max_height(max_inner_height)
                                        .auto_shrink([false, true])
                                        .show(ui, |ui| {
                                            // The card sits centred, but reads from the
                                            // left like the Home cards: wrapped button
                                            // rows can't be centred.
                                            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                                                empty_card_body(ui, &self.rack.templates, emit);
                                            });
                                        });
                                })
                                .response
                                .rect
                                .height()
                        })
                        .inner
                    });
                let measured = card.inner;
                if height != Some(measured) {
                    ui.data_mut(|d| d.insert_temp(height_id, measured));
                    // Place the card again now that its height is known.
                    ui.ctx().request_repaint();
                }
            },
        );
    }
}

/// What the empty-timeline card says and offers (D-155): the starter kit first, the
/// user's own templates when there are any (D-216), then a blank channel and the two
/// imports.
fn empty_card_body(ui: &mut Ui, templates: &Listing, emit: Emit<'_>) {
    ui.label(t::display(i18n::t("canvas-start-title"), t::TITLE_SIZE));
    ui.add(egui::Label::new(t::muted(i18n::t("canvas-start-detail"))).wrap());
    ui.add_space(t::SMALL);
    ui.horizontal_wrapped(|ui| {
        let kit = t::primary(
            ui,
            (t::icon(icons::PLUS), i18n::t("canvas-add-starter-kit")),
        );
        if widgets::describe(kit, &i18n::t("canvas-add-starter-kit-hint"), "").clicked() {
            emit(add(TemplateSource::Builtin(
                BuiltinTemplate::StarterDrumKit,
            )));
        }
        if !templates.templates.is_empty() {
            let label = (i18n::t("template-use"), t::icon(icons::CARET_DOWN));
            ui.menu_button(label, |ui| saved_items(ui, templates, emit));
        }
        for (label, hint, job) in [
            (
                "canvas-add-blank-channel",
                "canvas-add-blank-channel-hint",
                Job::AddChannel,
            ),
            (
                "canvas-import-hitsounds",
                "canvas-import-hitsounds-hint",
                Job::HitsoundImport(None),
            ),
            (
                "canvas-import-midi",
                "canvas-import-midi-hint",
                Job::ImportMidi(None),
            ),
        ] {
            if widgets::describe(ui.button(i18n::t(label)), &i18n::t(hint), "").clicked() {
                emit(Intent::Job(job));
            }
        }
    });
}
