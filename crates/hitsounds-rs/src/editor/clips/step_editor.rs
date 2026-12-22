//! The pattern editor window: a grid of steps for each channel (D-181).

use super::{
    Clips,
    gesture::Stroke,
    layout::pattern_color,
    paint::swatch,
    patterns::{doubled_pattern, relaid},
};
use crate::editor::ruler::DIVISORS;
use crate::editor::timeline::edit;
use crate::{
    app::Intent,
    i18n, theme as t,
    views::Emit,
    widgets,
    worker::{Job, ProjectView},
};
use eframe::egui::{
    self, Align2, Button, ComboBox, DragValue, FontId, Id, Pos2, Rect, RichText, Sense, Ui,
    WidgetInfo, WidgetType, pos2, vec2,
};
use hs_core::{Channel, ChannelId, Edit, Pattern, pattern::TICKS_PER_BEAT};

/// The widest a pattern may be, in beats.
pub(crate) const MAX_BEATS: u32 = 64;
/// One step cell of the pattern editor, in points.
pub(crate) const CELL: f32 = 18.0;
/// The width of a pattern editor row's channel name, in points.
const ROW_LABEL: f32 = 96.0;
/// The pattern editor's first width, wide enough for a 4-beat pattern at 1/4 (D-183).
const EDITOR_WIDTH: f32 = 680.0;
/// The height of the pattern editor's beat ruler, in points.
const RULER: f32 = 16.0;

impl Clips {
    /// The pattern editor (D-181, D-206): a step grid of the sample channels across the
    /// pattern's beats, with the pattern switcher, the loop, Edit in place, ×2 and
    /// Clear in its header. Every change lays every clip of the pattern again.
    pub fn editor(&mut self, ctx: &egui::Context, view: &ProjectView, ready: bool, emit: Emit<'_>) {
        let Some((id, divisor)) = self.editing else {
            self.audition = None;
            self.stroke = Stroke::default();
            return;
        };
        let Some(pattern) = view.project.pattern(id) else {
            self.editing = None;
            self.audition = None;
            self.stroke = Stroke::default();
            return;
        };
        let mut open = true;
        let mut divisor = divisor;
        let mut next = pattern.clone();
        let mut remove = false;
        let mut audition = None;
        let mut switch = None;
        let mut job = None;
        let mut in_place = false;
        let mut monitor = None;
        let looping = self.looping.filter(|(looped, _)| *looped == id);
        let live = looping.map(|(_, beat)| (beat.max(0.0) * f64::from(TICKS_PER_BEAT)) as u32);
        let uses = view
            .project
            .clips
            .iter()
            .filter(|c| c.pattern == id)
            .count();
        let playhead = self.playhead;
        // Once the app is free again, the project has the last drag's edit.
        if self.stroke.sent && ready {
            self.stroke = Stroke::default();
        }
        // A drag ends when every button is up.
        let up = !ctx.input(|i| i.pointer.any_down());
        let stroke = &mut self.stroke;
        egui::Window::new(i18n::t("pattern-title"))
            .id(Id::new("pattern-editor"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_width(EDITOR_WIDTH)
            .min_width(t::MODAL_WIDTH * 0.75)
            .show(ctx, |ui| {
                ui.add_enabled_ui(ready, |ui| {
                    ui.horizontal(|ui| {
                        // D-206: jump between patterns without closing the window.
                        let label = i18n::t("pattern-switch");
                        let combo = ComboBox::from_id_salt("pattern-switch")
                            .selected_text(RichText::new(&pattern.name).color(pattern_color(id)))
                            .width(160.0)
                            .show_ui(ui, |ui| {
                                for other in &view.project.patterns {
                                    if ui
                                        .add(Button::selectable(
                                            other.id == id,
                                            (swatch(other.id), RichText::new(&other.name)),
                                        ))
                                        .clicked()
                                    {
                                        switch = Some(other.clone());
                                    }
                                }
                            });
                        combo.response.widget_info(|| {
                            WidgetInfo::labeled(WidgetType::ComboBox, true, &label)
                        });
                        let (glyph, text) = if looping.is_some() {
                            (egui_phosphor::regular::STOP, i18n::t("pattern-stop-loop"))
                        } else {
                            (egui_phosphor::regular::PLAY, i18n::t("pattern-loop"))
                        };
                        if widgets::describe(
                            ui.button((t::icon(glyph), text)),
                            &i18n::t("pattern-loop-hint"),
                            "",
                        )
                        .clicked()
                        {
                            job = Some(if looping.is_some() {
                                Job::StopPatternLoop
                            } else {
                                Job::StartPatternLoop(id, playhead)
                            });
                        }
                        if widgets::describe(
                            ui.add_enabled(
                                uses > 0 && view.layer.file.is_none(),
                                Button::new(i18n::t("clips-edit-in-place")),
                            ),
                            &i18n::t("pattern-in-place-hint"),
                            "",
                        )
                        .clicked()
                        {
                            in_place = true;
                        }
                        let doubled = pattern.length.saturating_mul(2);
                        if widgets::describe(
                            ui.add_enabled(
                                doubled <= MAX_BEATS * TICKS_PER_BEAT,
                                Button::new(i18n::t("pattern-double")),
                            ),
                            &i18n::t("pattern-double-hint"),
                            "",
                        )
                        .clicked()
                        {
                            next = doubled_pattern(pattern);
                        }
                        if widgets::describe(
                            ui.add_enabled(
                                !pattern.steps.is_empty(),
                                Button::new(i18n::t("pattern-clear")),
                            ),
                            &i18n::t("pattern-clear-hint"),
                            "",
                        )
                        .clicked()
                        {
                            next.steps.clear();
                        }
                    });
                    ui.add_space(t::SMALL);
                    if let Some(name) = crate::editor::inspector::text_field(
                        ui,
                        "pattern-name",
                        &i18n::t("pattern-name"),
                        &pattern.name,
                    ) {
                        let name = name.trim();
                        if !name.is_empty() {
                            next.name = name.to_owned();
                        }
                    }
                    let length_label = i18n::t("pattern-length");
                    widgets::field(ui, &length_label, |ui| {
                        // Applied once typing ends or a drag lets go: a shorter pattern
                        // drops the steps past its end, so typing `16` must not pass
                        // through `1` on the way, and one drag is one undo step.
                        let beats = (pattern.length / TICKS_PER_BEAT).max(1);
                        let committed = crate::editor::inspector::committed(
                            ui,
                            "pattern-length",
                            beats,
                            |ui, beats| {
                                let response = ui.add(
                                    DragValue::new(beats)
                                        .range(1..=MAX_BEATS)
                                        .update_while_editing(false)
                                        .custom_formatter(|n, _| {
                                            i18n::tf(
                                                "pattern-beats",
                                                &[("count", (n as u32).into())],
                                            )
                                        }),
                                );
                                response.widget_info(|| {
                                    WidgetInfo::labeled(WidgetType::DragValue, true, &length_label)
                                });
                                response
                            },
                        );
                        if let Some(beats) = committed {
                            next.length = beats * TICKS_PER_BEAT;
                        }
                    });
                    let snap_label = i18n::t("pattern-snap");
                    widgets::field(ui, &snap_label, |ui| {
                        let combo = ComboBox::from_id_salt("pattern-snap")
                            .selected_text(format!("1/{divisor}"))
                            .show_ui(ui, |ui| {
                                for d in DIVISORS {
                                    ui.selectable_value(&mut divisor, d, format!("1/{d}"));
                                }
                            });
                        combo.response.widget_info(|| {
                            WidgetInfo::labeled(WidgetType::ComboBox, true, &snap_label)
                        });
                    });
                    ui.add_space(t::GAP);
                    let channels: Vec<&Channel> = view
                        .project
                        .channels
                        .iter()
                        .filter(|c| !c.is_instrument())
                        .collect();
                    if channels.is_empty() {
                        widgets::help(ui, &i18n::t("pattern-no-channels"));
                    }
                    // Steps on a finer snap than the one shown are kept, but not drawn.
                    let size = TICKS_PER_BEAT / divisor.max(1);
                    let hidden = next.steps.iter().filter(|s| s.at % size != 0).count();
                    if hidden > 0 {
                        widgets::help(
                            ui,
                            &i18n::tf(
                                "pattern-hidden-steps",
                                &[
                                    ("count", hidden.into()),
                                    ("snap", format!("1/{divisor}").into()),
                                ],
                            ),
                        );
                    }
                    if !channels.is_empty() {
                        egui::ScrollArea::vertical()
                            .id_salt("pattern-rows")
                            .max_height(320.0)
                            .auto_shrink([false, true])
                            .show(ui, |ui| {
                                step_grid(
                                    ui,
                                    &mut next,
                                    &channels,
                                    divisor,
                                    StepGrid {
                                        stroke,
                                        audition: &mut audition,
                                        monitor: &mut monitor,
                                        live,
                                    },
                                );
                            });
                    }
                    ui.add_space(t::GAP);
                    widgets::help(ui, &i18n::tf("pattern-used-by", &[("count", uses.into())]));
                    if ui
                        .button(RichText::new(i18n::t("pattern-delete")).color(t::ERROR))
                        .clicked()
                    {
                        remove = true;
                    }
                });
            });
        if looping.is_some() {
            ctx.request_repaint();
        }
        if remove {
            edit(emit, Edit::RemovePattern { id });
            self.editing = None;
            self.audition = None;
            self.stroke = Stroke::default();
            return;
        }
        if let Some(other) = switch {
            self.stroke = Stroke::default();
            self.open(&other);
            return;
        }
        if in_place && let Some(clip) = self.in_place_clip(view, id) {
            self.edit_in_place(view, clip);
            open = false;
        }
        // The edit goes first and the preview waits for a frame where the app is free:
        // the app runs one job at a time and drops a job sent while another runs.
        if audition.is_some() {
            self.audition = audition;
        }
        let next = next.normalized();
        let painted = self.stroke.paint.is_some();
        // A drag's cells wait for the button to be let go and the app to be free.
        let held = painted && (!up || !ready || self.stroke.sent);
        let changed = next != *pattern && !held;
        if up {
            self.stroke.released = true;
            if held {
                ctx.request_repaint();
            } else if painted && changed {
                self.stroke.sent = true;
            } else {
                self.stroke = Stroke::default();
            }
        }
        if changed {
            edit(emit, relaid(view, next));
        } else if let Some(change) = monitor {
            edit(emit, change);
        } else if let Some(job) = job {
            emit(Intent::Job(job));
        } else if ready && let Some(channel) = self.audition.take() {
            emit(Intent::Job(Job::AuditionChannel(channel)));
        }
        self.editing = open.then_some((id, divisor));
        if !open {
            self.audition = None;
        }
    }
}

/// What the step grid reads and writes besides the pattern.
struct StepGrid<'a> {
    stroke: &'a mut Stroke,
    audition: &'a mut Option<ChannelId>,
    /// A mute or solo dot clicked: the edit to send (D-14a, D-206).
    monitor: &'a mut Option<Edit>,
    /// The tick a pattern loop is on, for the step under it to light (D-206).
    live: Option<u32>,
}

/// The pattern editor's grid (D-183): the channel names stay put on the left while the
/// beat ruler and the step rows scroll sideways together.
fn step_grid(
    ui: &mut Ui,
    pattern: &mut Pattern,
    channels: &[&Channel],
    divisor: u32,
    state: StepGrid<'_>,
) {
    let StepGrid {
        stroke,
        audition,
        monitor,
        live,
    } = state;
    // Cells painted earlier in this drag: the project doesn't have them yet.
    if let Some(on) = stroke.paint {
        for &step in &stroke.cells {
            set_step(&mut pattern.steps, step, on);
        }
    }
    let size = TICKS_PER_BEAT / divisor.max(1);
    let live = live.map(|tick| (tick % pattern.length.max(1)) / size);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.allocate_exact_size(vec2(ROW_LABEL, RULER), Sense::hover());
            for channel in channels {
                let (label, _) = ui.allocate_exact_size(vec2(ROW_LABEL, CELL), Sense::hover());
                let p = ui.painter();
                p.rect_filled(
                    Rect::from_min_size(label.min + vec2(0.0, 3.0), vec2(4.0, CELL - 6.0)),
                    1,
                    t::channel_color(&channel.color),
                );
                widgets::fitted_text(
                    p,
                    pos2(label.left() + 9.0, label.center().y),
                    Align2::LEFT_CENTER,
                    &channel.name,
                    FontId::proportional(t::META_SIZE + 1.0),
                    if channel.muted { t::DIM } else { t::TEXT },
                    ROW_LABEL - 12.0 - 30.0,
                );
                if let Some(change) = monitor_dots(ui, label, channel) {
                    *monitor = Some(change);
                }
            }
        });
        egui::ScrollArea::horizontal()
            .id_salt("pattern-steps")
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    ruler(ui, pattern.length, divisor, live);
                    for channel in channels {
                        step_row(ui, pattern, channel, divisor, (stroke, audition), live);
                    }
                    if stroke.origin.is_some() {
                        stroke.last = ui.input(|i| i.pointer.interact_pos());
                    }
                });
            });
    });
}

/// A channel row's mute and solo dots in the pattern editor (D-206), bound to the
/// channel's own monitor switches (D-14a), as the rack's are.
fn monitor_dots(ui: &Ui, label: Rect, channel: &Channel) -> Option<Edit> {
    let mut change = None;
    for (n, solo) in [(1.0, true), (2.0, false)] {
        let centre = pos2(label.right() - 15.0 * n + 7.0, label.center().y);
        let rect = Rect::from_center_size(centre, vec2(13.0, 13.0));
        let (key, on, colour, letter) = if solo {
            ("pattern-solo", channel.solo, t::ACCENT, "S")
        } else {
            ("pattern-mute", channel.muted, t::WARNING, "M")
        };
        let response = ui.interact(rect, ui.id().with((key, channel.id)), Sense::click());
        let name = i18n::tf(key, &[("channel", channel.name.as_str().into())]);
        response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, on, &name));
        let p = ui.painter();
        if on {
            p.circle_filled(centre, 6.0, colour);
        } else {
            p.circle_stroke(
                centre,
                5.5,
                t::stroke(if response.hovered() {
                    t::MUTED
                } else {
                    t::EDGE_STRONG
                }),
            );
        }
        p.text(
            centre,
            Align2::CENTER_CENTER,
            letter,
            FontId::proportional(8.5),
            if on { t::INSET } else { t::DIM },
        );
        if widgets::describe(response, &name, "").clicked() {
            change = Some(Edit::SetMonitor {
                id: channel.id,
                muted: if solo { channel.muted } else { !channel.muted },
                solo: if solo { !channel.solo } else { channel.solo },
            });
        }
    }
    change
}

/// Beat numbers over the step cells, one at each beat's first cell (D-183), and the
/// step a pattern loop is on (D-206).
fn ruler(ui: &mut Ui, length: u32, divisor: u32, live: Option<u32>) {
    let size = TICKS_PER_BEAT / divisor.max(1);
    let cells = length / size;
    // The step rows' pitch: a cell and the gap after it.
    let step = CELL - 4.0 + 2.0;
    let width = (cells as f32 * step - 2.0).max(0.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, RULER), Sense::hover());
    let p = ui.painter();
    if let Some(cell) = live {
        p.rect_filled(
            Rect::from_min_size(
                pos2(rect.left() + cell as f32 * step, rect.bottom() - 3.0),
                vec2(CELL - 4.0, 3.0),
            ),
            1,
            t::ACCENT,
        );
    }
    for beat in 0..length / TICKS_PER_BEAT {
        let x = rect.left() + (beat * divisor) as f32 * step;
        p.vline(x, rect.y_range(), t::stroke(t::EDGE_STRONG));
        p.text(
            pos2(x + 3.0, rect.center().y),
            Align2::LEFT_CENTER,
            (beat + 1).to_string(),
            FontId::proportional(t::META_SIZE),
            t::MUTED,
        );
    }
}

/// One channel's row of step cells: a cell per snap step across the pattern, shaded by
/// beat as the rack's pads are, lit in the channel's colour where it has a step. A click
/// toggles a cell and a right-click clears it; a drag paints every cell it passes over
/// as the first one became, or clears them with the right button (D-183). The column a
/// pattern loop is on is lit (D-206).
fn step_row(
    ui: &mut Ui,
    pattern: &mut Pattern,
    channel: &Channel,
    divisor: u32,
    (stroke, audition): (&mut Stroke, &mut Option<ChannelId>),
    live: Option<u32>,
) {
    let colour = t::channel_color(&channel.color);
    let size = TICKS_PER_BEAT / divisor.max(1);
    let cells = pattern.length / size;
    let (pointer, primary) = ui.input(|i| (i.pointer.interact_pos(), i.pointer.primary_down()));
    // The row takes exactly CELL points, as its name on the left does. A horizontal
    // layout would grow it to the control height and the rows would drift away from
    // their names. The cells sit on the same pitch as the ruler's.
    let pitch = CELL - 4.0 + 2.0;
    let width = (cells as f32 * pitch - 2.0).max(0.0);
    let (row, _) = ui.allocate_exact_size(vec2(width, CELL), Sense::hover());
    for cell in 0..cells {
        let at = cell * size;
        let step = hs_core::Step {
            channel: channel.id,
            at,
        };
        let lit = pattern.steps.contains(&step);
        let rect = Rect::from_min_size(
            row.min + vec2(cell as f32 * pitch, 0.0),
            vec2(CELL - 4.0, CELL),
        );
        // A drag over the cells paints them rather than moving the window.
        let response = ui.interact(
            rect,
            ui.id().with(("pattern-cell", channel.id, at)),
            Sense::click_and_drag(),
        );
        let beat = at / TICKS_PER_BEAT;
        let label = i18n::tf(
            "pattern-cell",
            &[
                ("channel", channel.name.as_str().into()),
                ("beat", (beat + 1).into()),
                ("step", (cell % divisor + 1).into()),
            ],
        );
        response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, true, lit, &label));
        if response.is_pointer_button_down_on() && stroke.origin.is_none() {
            stroke.origin = Some((channel.id, at, primary && !lit));
        }
        // The frame that lets go still paints what the pointer passed on its way.
        let over = pointer.is_some_and(|p| crosses(rect, stroke.last.unwrap_or(p), p));
        if !stroke.released && over {
            if let Some((origin_channel, origin_at, on)) = stroke.origin
                && (origin_channel, origin_at) != (channel.id, at)
                && stroke.paint.is_none()
            {
                // The drag has left its first cell: it paints from now on, and the
                // first cell takes the same change.
                stroke.paint = Some(on);
                let first = hs_core::Step {
                    channel: origin_channel,
                    at: origin_at,
                };
                set_step(&mut pattern.steps, first, on);
                stroke.cells.push(first);
            }
            if let Some(on) = stroke.paint {
                if !stroke.cells.contains(&step) {
                    stroke.cells.push(step);
                }
                if set_step(&mut pattern.steps, step, on) {
                    *audition = Some(channel.id);
                }
            }
        }
        if stroke.paint.is_none() {
            if response.clicked() {
                if set_step(&mut pattern.steps, step, !lit) {
                    *audition = Some(channel.id);
                }
            } else if response.secondary_clicked() {
                set_step(&mut pattern.steps, step, false);
            }
        }
        let lit = pattern.steps.contains(&step);
        let pad = if beat % 2 == 1 { t::PAD_ALT } else { t::PAD };
        let fill = if lit {
            colour
        } else if response.hovered() {
            t::HOVER
        } else {
            pad
        };
        let fill = if live == Some(cell) {
            t::tint(fill, t::TEXT, if lit { 0.35 } else { 0.12 })
        } else {
            fill
        };
        ui.painter().rect_filled(rect, 2, fill);
    }
}

/// Whether the line from `a` to `b` passes through `rect`.
fn crosses(rect: Rect, a: Pos2, b: Pos2) -> bool {
    let (mut enter, mut leave) = (0.0_f32, 1.0_f32);
    for (from, to, min, max) in [
        (a.x, b.x, rect.min.x, rect.max.x),
        (a.y, b.y, rect.min.y, rect.max.y),
    ] {
        let along = to - from;
        if along == 0.0 {
            if from < min || from > max {
                return false;
            }
            continue;
        }
        let (near, far) = ((min - from) / along, (max - from) / along);
        enter = enter.max(near.min(far));
        leave = leave.min(near.max(far));
    }
    enter <= leave
}

/// Turns a step on or off; true when it was off and is now on, so it can be heard.
fn set_step(steps: &mut Vec<hs_core::Step>, step: hs_core::Step, on: bool) -> bool {
    let had = steps.contains(&step);
    if on && !had {
        steps.push(step);
        true
    } else {
        if !on {
            steps.retain(|s| *s != step);
        }
        false
    }
}
