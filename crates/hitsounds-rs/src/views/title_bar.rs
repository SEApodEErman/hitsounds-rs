//! The title bar: logo, menus, project name and window buttons (D-57).

use super::{Emit, Shell, menu_bar::menus};
use crate::{app::Intent, i18n, platform, theme as t, widgets};
use eframe::egui::{
    self, Align, Button, Color32, Context, Frame, Layout, Rect, Response, Sense, TextureHandle, Ui,
    UiBuilder, ViewportCommand, WidgetInfo, WidgetType, pos2, vec2,
};
use egui_phosphor::regular as icons;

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
