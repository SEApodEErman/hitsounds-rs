//! The Browser's Patterns list (D-206).

use super::Browser;
use crate::editor::{EditorAction, clips::Clips, timeline::edit};
use crate::{
    app::Intent,
    i18n, theme as t,
    views::Emit,
    widgets,
    worker::{Job, ProjectView},
};
use eframe::egui::{
    Align2, Button, FontId, Key, Rect, RichText, ScrollArea, Sense, StrokeKind, TextEdit, Ui,
    WidgetInfo, WidgetType, pos2, vec2,
};
use egui_phosphor::regular as icons;
use hs_core::{Edit, Pattern};

/// One row of the Patterns list, in points.
const PATTERN_ROW: f32 = 34.0;

impl Browser {
    /// The Patterns list (D-206): *New pattern*, then every pattern with its colour,
    /// length, clip count and loop button. A click makes it the brush the Clips strip
    /// stamps, a double-click opens it, and a right-click offers the rest.
    pub(crate) fn patterns(
        &mut self,
        ui: &mut Ui,
        view: &ProjectView,
        clips: &mut Clips,
        playhead: f64,
        ready: bool,
        emit: Emit<'_>,
    ) {
        self.has_focus = false;
        self.row_ids.clear();
        self.nav_ids.clear();
        let base = view.layer.file.is_none();
        if ui
            .add_enabled(
                ready && base,
                Button::new((t::icon(icons::PLUS), i18n::t("browser-new-pattern"))),
            )
            .clicked()
        {
            emit(Intent::Editor(EditorAction::NewPattern));
        }
        if !base {
            self.renaming = None;
            widgets::help(ui, &i18n::t("browser-patterns-base-only"));
        }
        ui.add_space(t::SMALL);
        if view.project.patterns.is_empty() {
            widgets::help(ui, &i18n::t("browser-no-patterns"));
            return;
        }
        ScrollArea::vertical()
            .id_salt("pattern-list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for pattern in &view.project.patterns {
                    self.pattern_row(ui, view, clips, pattern, (playhead, ready), emit);
                }
            });
    }

    /// One pattern of the Patterns list (D-206).
    fn pattern_row(
        &mut self,
        ui: &mut Ui,
        view: &ProjectView,
        clips: &mut Clips,
        pattern: &Pattern,
        (playhead, ready): (f64, bool),
        emit: Emit<'_>,
    ) {
        let base = view.layer.file.is_none();
        let uses = view
            .project
            .clips
            .iter()
            .filter(|c| c.pattern == pattern.id)
            .count();
        let active = clips.active == Some(pattern.id);
        let looping = clips.looping.is_some_and(|(id, _)| id == pattern.id);
        let width = ui.available_width();
        let (rect, response) = ui.allocate_exact_size(vec2(width, PATTERN_ROW), Sense::click());
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::SelectableLabel, ready, active, &pattern.name)
        });
        let colour = crate::editor::clips::pattern_color(pattern.id);
        let p = ui.painter();
        p.rect(
            rect,
            t::SMALL,
            if active {
                t::ACCENT_SURFACE
            } else if response.hovered() {
                t::HOVER
            } else {
                t::SURFACE
            },
            t::stroke(if active { t::ACCENT } else { t::EDGE }),
            StrokeKind::Inside,
        );
        p.rect_filled(
            Rect::from_min_size(rect.min + vec2(4.0, 6.0), vec2(4.0, rect.height() - 12.0)),
            1,
            colour,
        );
        // The loop preview at the row's end (D-206).
        let button =
            Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), vec2(24.0, 24.0));
        let text_width = button.left() - rect.left() - 20.0;
        let renaming = self.renaming.as_mut().filter(|(id, _)| *id == pattern.id);
        if let Some((_, name)) = renaming {
            let field = Rect::from_min_size(rect.min + vec2(14.0, 6.0), vec2(text_width, 22.0));
            let edited = ui.put(field, TextEdit::singleline(name).desired_width(text_width));
            if !edited.has_focus() && !edited.lost_focus() {
                edited.request_focus();
            }
            let enter = ui.input(|i| i.key_pressed(Key::Enter));
            let escape = ui.input(|i| i.key_pressed(Key::Escape));
            if escape {
                self.renaming = None;
            } else if edited.lost_focus() || enter {
                let name = name.trim().to_owned();
                self.renaming = None;
                if !name.is_empty() && name != pattern.name {
                    edit(
                        emit,
                        Edit::PutPattern {
                            pattern: Pattern {
                                name,
                                ..pattern.clone()
                            },
                            clips: Vec::new(),
                        },
                    );
                }
            }
        } else {
            let p = ui.painter();
            widgets::fitted_text(
                p,
                pos2(rect.left() + 14.0, rect.top() + 11.0),
                Align2::LEFT_CENTER,
                &pattern.name,
                FontId::proportional(t::BODY_SIZE),
                if active { t::TEXT } else { t::MUTED },
                text_width,
            );
            let beats = (pattern.length / hs_core::pattern::TICKS_PER_BEAT).max(1);
            let meta = format!(
                "{} · ×{uses}",
                i18n::tf("pattern-beats", &[("count", beats.into())])
            );
            widgets::fitted_text(
                p,
                pos2(rect.left() + 14.0, rect.bottom() - 9.0),
                Align2::LEFT_CENTER,
                meta,
                FontId::proportional(t::META_SIZE),
                t::DIM,
                text_width,
            );
        }
        let loop_label = if looping {
            i18n::tf(
                "browser-stop-loop",
                &[("pattern", pattern.name.as_str().into())],
            )
        } else {
            i18n::tf("browser-loop", &[("pattern", pattern.name.as_str().into())])
        };
        let looped = ui.interact(
            button,
            ui.id().with(("pattern-loop", pattern.id)),
            Sense::click(),
        );
        looped.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ready, &loop_label));
        ui.painter().circle_filled(
            button.center(),
            10.0,
            if looping {
                t::ACCENT_SURFACE
            } else if looped.hovered() {
                t::HOVER
            } else {
                t::RAISED
            },
        );
        ui.painter().text(
            button.center(),
            Align2::CENTER_CENTER,
            if looping { icons::STOP } else { icons::PLAY },
            FontId::new(12.0, t::icon_family()),
            if looping { t::ACCENT } else { t::MUTED },
        );
        if ready && widgets::describe(looped, &loop_label, "").clicked() {
            emit(Intent::Job(if looping {
                Job::StopPatternLoop
            } else {
                Job::StartPatternLoop(pattern.id, playhead)
            }));
        }
        let hint = i18n::tf("pattern-used-by", &[("count", uses.into())]);
        let response = widgets::describe(response, &hint, "");
        if response.clicked() {
            clips.active = Some(pattern.id);
        }
        if !base || !ready {
            return;
        }
        if response.double_clicked() {
            clips.open(pattern);
        }
        response.context_menu(|ui| {
            ui.set_min_width(t::MENU_WIDTH - 40.0);
            if ui.button(i18n::t("clips-edit-pattern")).clicked() {
                clips.open(pattern);
                ui.close();
            }
            if base && uses > 0 && ui.button(i18n::t("clips-edit-in-place")).clicked() {
                if let Some(clip) = clips.in_place_clip(view, pattern.id) {
                    clips.edit_in_place(view, clip);
                }
                ui.close();
            }
            if ui.button(i18n::t("browser-rename-pattern")).clicked() {
                self.renaming = Some((pattern.id, pattern.name.clone()));
                ui.close();
            }
            if ui.button(i18n::t("browser-duplicate-pattern")).clicked() {
                let (change, id) = crate::editor::clips::duplicate_pattern(view, pattern);
                edit(emit, change);
                clips.active = Some(id);
                ui.close();
            }
            ui.separator();
            if ui
                .button(RichText::new(i18n::t("pattern-delete")).color(t::ERROR))
                .clicked()
            {
                edit(emit, Edit::RemovePattern { id: pattern.id });
                ui.close();
            }
        });
    }
}
