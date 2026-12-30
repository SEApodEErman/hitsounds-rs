//! The toolbar: transport, time and its jump box, speed, snap, tools, history, panel
//! switches and Export, and how many of its words fit.

use super::{
    Editor, EditorAction, Panel, ruler,
    timeline::{Timeline, Tool, seek},
};
use crate::{
    app::Intent,
    i18n,
    shortcuts::{self, Shortcut},
    theme as t,
    views::Emit,
    widgets::{self, Hint, Segment},
    worker::{Job, ProjectView},
};
use eframe::egui::{self, Align, Context, Frame, Label, Layout, Margin, Ui, vec2};
use egui_phosphor::regular as icons;
use hs_session::{Clock, Transport};

/// How much of the toolbar is spelled out, fewest words first. Each step adds words to
/// the one before it: the Export label, then the Speed and Snap captions, then the
/// tool names, then the panel names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Words {
    /// Icons only, packed a little tighter, so the toolbar fits the smallest window
    /// (D-63).
    Bare,
    Export,
    Captions,
    Tools,
    Panels,
}

impl Words {
    const ALL: [Self; 5] = [
        Self::Bare,
        Self::Export,
        Self::Captions,
        Self::Tools,
        Self::Panels,
    ];
}

/// The toolbar's measured fit (localization.md §15.3). Words fold by the room they need
/// in the language in use rather than at fixed window widths, since a translation can
/// run 40 % longer than English. The width each step took when last drawn is kept, so
/// a step is only guessed (from its text) until it has been seen once.
pub(super) struct ToolbarFit {
    locale: i18n::Locale,
    pub(super) words: Words,
    /// The width the toolbar's contents took at each step, once drawn.
    seen: [Option<f32>; 5],
}

impl Default for ToolbarFit {
    fn default() -> Self {
        Self {
            locale: i18n::current_locale(),
            words: Words::Bare,
            seen: [None; 5],
        }
    }
}

impl ToolbarFit {
    /// Records that the toolbar took `used` of its `room` with the current words, and
    /// picks the most words that fit. Returns true when that changed, so the frame can
    /// be drawn again before anyone sees the overflow.
    fn settle(&mut self, ui: &Ui, used: f32, room: f32) -> bool {
        self.seen[self.words as usize] = Some(used);
        // The extra width each step's words take over Bare, from their text.
        let text = |key: &str| {
            widgets::text_width(ui, &i18n::t(key), egui::FontId::proportional(t::BODY_SIZE))
        };
        let gap = ui.spacing().icon_spacing;
        let mut extra = [0.0; 5];
        let mut total = 0.0;
        for words in Words::ALL {
            total += match words {
                Words::Bare => 0.0,
                // Bare packs its 16 gaps 2 px tighter.
                Words::Export => text("editor-export") + gap + 32.0,
                Words::Captions => text("editor-speed") + text("editor-snap") + 2.0 * 6.0,
                // A labelled segment is also padded 8 px a side instead of 6.
                Words::Tools => Tool::ALL
                    .into_iter()
                    .map(|tool| text(tool.label_key()) + gap + 4.0)
                    .sum(),
                // So is a labelled `tool_button`.
                Words::Panels => Panel::ALL
                    .into_iter()
                    .map(|panel| text(panel.short_key()) + gap + 4.0)
                    .sum(),
            };
            extra[words as usize] = total;
        }
        let base = used - extra[self.words as usize];
        let best = Words::ALL
            .into_iter()
            .rev()
            .find(|&words| {
                let needs = self.seen[words as usize].unwrap_or(base + extra[words as usize]);
                needs <= room
            })
            .unwrap_or(Words::Bare);
        let changed = best != self.words;
        self.words = best;
        changed
    }
}

/// The jump box a click on the toolbar timecode opens (D-159).
pub(super) struct JumpEdit {
    text: String,
    /// The box has yet to be given the keyboard focus.
    focus: bool,
    /// The width of the timecode it replaced. The box must take exactly this: any wider
    /// and [`ToolbarFit`] folds the panel names, and remembers that they didn't fit.
    width: f32,
}

/// The inner margin either side of the toolbar timecode.
const TIMECODE_MARGIN: f32 = 10.0;

impl Editor {
    /// Transport, time, speed, snap, tools, history, panel switches and Export.
    pub(super) fn toolbar(
        &mut self,
        ctx: &Context,
        view: &ProjectView,
        clock: &Clock,
        ready: bool,
        emit: Emit<'_>,
    ) {
        // A language switch changes every width the fit has seen.
        if self.words.locale != i18n::current_locale() {
            self.words = ToolbarFit {
                words: self.words.words,
                ..ToolbarFit::default()
            };
        }
        let words = self.words.words;
        let (export_label, captions, tool_labels, panel_labels) = (
            words >= Words::Export,
            words >= Words::Captions,
            words >= Words::Tools,
            words >= Words::Panels,
        );
        let spacing = if words == Words::Bare { 4.0 } else { 6.0 };
        let status = self.status(view);
        egui::TopBottomPanel::top("toolbar")
            .exact_height(t::TOOLBAR_HEIGHT)
            .frame(
                Frame::new()
                    .fill(t::SURFACE)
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
                    ui.spacing_mut().item_spacing.x = spacing;
                    transport(
                        ui,
                        view,
                        clock,
                        ready,
                        (&mut self.jump, &mut self.timeline),
                        emit,
                    );
                    widgets::divider(ui);

                    if captions {
                        ui.label(t::muted(i18n::t("editor-speed")));
                    }
                    let rate = if clock.rate > 0.0 { clock.rate } else { 1.0 };
                    let speed = egui::ComboBox::from_id_salt("playback-speed")
                        .selected_text(t::meta(format!("{rate:.2}×"), t::TEXT))
                        .width(64.0)
                        .show_ui(ui, |ui| {
                            for value in [0.25_f64, 0.5, 0.75, 1.0] {
                                if ui
                                    .selectable_label(
                                        (rate - value).abs() < 0.001,
                                        format!("{value:.2}×"),
                                    )
                                    .clicked()
                                    && ready
                                {
                                    emit(Intent::Transport(Transport::Rate { rate: value }));
                                }
                            }
                        })
                        .response;
                    widgets::describe(speed, &i18n::t("editor-speed-hint"), "");

                    if captions {
                        ui.label(t::muted(i18n::t("editor-snap")));
                    }
                    let snap = egui::ComboBox::from_id_salt("snap-divisor")
                        .selected_text(t::meta(format!("1/{}", self.timeline.divisor), t::TEXT))
                        .width(56.0)
                        .show_ui(ui, |ui| {
                            for choice in ruler::DIVISORS {
                                ui.selectable_value(
                                    &mut self.timeline.divisor,
                                    choice,
                                    format!("1/{choice}"),
                                );
                            }
                        })
                        .response;
                    widgets::describe(
                        snap,
                        &i18n::t("editor-snap-hint"),
                        &shortcuts::t("key-ctrl-wheel"),
                    );
                    widgets::divider(ui);

                    let words: Vec<_> = Tool::ALL
                        .into_iter()
                        .map(|tool| (tool.label(), tool.summary()))
                        .collect();
                    let tools: Vec<_> = Tool::ALL
                        .into_iter()
                        .zip(&words)
                        .map(|(tool, (label, hint))| Segment {
                            value: tool,
                            icon: tool_icon(tool),
                            label,
                            hint,
                            shortcut: tool.shortcut(),
                            enabled: true,
                        })
                        .collect();
                    let fit = if tool_labels {
                        widgets::SegmentFit::IconAndLabel
                    } else {
                        widgets::SegmentFit::IconOnly
                    };
                    if let Some(tool) = widgets::segmented(ui, self.timeline.tool, &tools, fit) {
                        self.timeline.tool = tool;
                    }
                    widgets::divider(ui);

                    for (redo, enabled, glyph, label, shortcut) in [
                        (
                            false,
                            view.can_undo,
                            icons::ARROW_U_UP_LEFT,
                            i18n::t("editor-undo"),
                            shortcuts::label(Shortcut::Undo),
                        ),
                        (
                            true,
                            view.can_redo,
                            icons::ARROW_U_UP_RIGHT,
                            i18n::t("editor-redo"),
                            shortcuts::label(Shortcut::Redo),
                        ),
                    ] {
                        let response = ui
                            .add_enabled_ui(ready && enabled, |ui| {
                                widgets::tool_button(ui, glyph, &label, false, None)
                            })
                            .inner;
                        if widgets::describe(response, &label, shortcut).clicked() {
                            emit(Intent::Job(Job::History { redo }));
                        }
                    }
                    let left_end = ui.min_rect().right();

                    let right = ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let label = i18n::t("editor-export");
                        let export = ui
                            .add_enabled_ui(ready, |ui| {
                                let icon = t::icon(icons::EXPORT);
                                if export_label {
                                    t::primary(ui, (icon, label.as_str()))
                                } else {
                                    t::primary(ui, icon)
                                }
                            })
                            .inner;
                        export.widget_info(|| {
                            egui::WidgetInfo::labeled(egui::WidgetType::Button, ready, &label)
                        });
                        if widgets::describe(
                            export,
                            &i18n::t("editor-export-hint"),
                            shortcuts::label(Shortcut::Export),
                        )
                        .clicked()
                        {
                            emit(Intent::OpenExport);
                        }
                        widgets::divider(ui);
                        for panel in Panel::ALL.into_iter().rev() {
                            let response = widgets::tool_button(
                                ui,
                                panel.icon(),
                                &panel.short(),
                                panel_labels,
                                Some(status.open(panel)),
                            );
                            if widgets::describe(response, &panel.summary(), panel.shortcut())
                                .clicked()
                            {
                                emit(Intent::Editor(EditorAction::Toggle(panel)));
                            }
                        }
                        ui.min_rect().left()
                    });
                    // Both groups and a gap between them, against the bar's width.
                    let used = (left_end - bar.left()) + (bar.right() - right.inner) + t::SPACE;
                    if self.words.settle(ui, used, bar.width()) {
                        ui.ctx().request_discard("toolbar words changed");
                    }
                });
            });
    }
}

fn tool_icon(tool: Tool) -> &'static str {
    match tool {
        Tool::Select => icons::SELECTION,
        Tool::Draw => icons::PENCIL_SIMPLE,
        Tool::Paint => icons::PAINT_BRUSH,
        Tool::Delete => icons::ERASER,
    }
}

fn transport(
    ui: &mut Ui,
    view: &ProjectView,
    clock: &Clock,
    ready: bool,
    (jump, timeline): (&mut Option<JumpEdit>, &mut Timeline),
    emit: Emit<'_>,
) {
    ui.add_enabled_ui(ready && clock.length_ms > 0.0, |ui| {
        let (icon, label) = if clock.playing {
            (icons::PAUSE, i18n::t("editor-pause"))
        } else {
            (icons::PLAY, i18n::t("editor-play"))
        };
        let play = ui
            .scope(|ui| {
                ui.spacing_mut().button_padding = vec2(9.0, 6.0);
                t::primary(ui, t::icon(icon).size(18.0))
            })
            .inner;
        play.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), &label)
        });
        if widgets::describe(play, &label, shortcuts::label(Shortcut::PlayPause)).clicked() {
            emit(Intent::TogglePlayback);
        }
        let stop = widgets::tool_button(ui, icons::STOP, &i18n::t("editor-stop"), false, None);
        if widgets::describe(
            stop,
            &i18n::t("editor-stop-hint"),
            shortcuts::label(Shortcut::GoToStart),
        )
        .clicked()
        {
            if clock.playing {
                emit(Intent::TogglePlayback);
            }
            emit(Intent::Editor(EditorAction::GoToStart));
        }
    });
    let (bar, beat) = view.layer.grid.bar_beat(clock.position_ms);
    let display = Frame::new()
        .fill(t::INSET)
        .stroke(t::stroke(t::EDGE))
        .corner_radius(t::CONTROL_RADIUS)
        .inner_margin(Margin::symmetric(TIMECODE_MARGIN as i8, 1))
        .show(ui, |ui| {
            let content = ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if let Some(edit) = jump.as_mut() {
                    jump_box(ui, view, clock, edit, timeline, emit)
                } else {
                    ui.add(
                        Label::new(t::mono_time(ruler::timecode(clock.position_ms)))
                            .selectable(false),
                    );
                    ui.add(
                        Label::new(t::meta(format!("{bar:03}:{beat}"), t::MUTED)).selectable(false),
                    );
                    false
                }
            });
            (content.inner, content.response.rect.width())
        });
    let (done, width) = display.inner;
    // D-159: a click opens the box, and Enter, Escape or leaving it closes it.
    if done {
        *jump = None;
    }
    let display = display.response;
    if jump.is_none() {
        let click = ui.interact(display.rect, ui.id().with("timecode"), egui::Sense::click());
        click.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ready, i18n::t("editor-jump"))
        });
        let click = if ready {
            click.on_hover_cursor(egui::CursorIcon::Text)
        } else {
            click
        };
        if ready && click.clicked() {
            *jump = Some(JumpEdit {
                text: String::new(),
                focus: true,
                width,
            });
        }
    }
    if display.contains_pointer() {
        let hint = Hint::new(i18n::t("editor-timecode-hint"))
            .key(i18n::t("key-wheel"), i18n::t("editor-timecode-wheel"));
        widgets::hint(
            ui.ctx(),
            if ready {
                hint.key(i18n::t("key-click"), i18n::t("editor-timecode-click"))
            } else {
                hint
            },
        );
    }
}

/// The text box in the toolbar's timecode (D-159). Returns true once it is done: a time
/// was entered and sought to, or Escape or leaving the box cancelled it.
fn jump_box(
    ui: &mut Ui,
    view: &ProjectView,
    clock: &Clock,
    edit: &mut JumpEdit,
    timeline: &mut Timeline,
    emit: Emit<'_>,
) -> bool {
    let response = ui.add(
        egui::TextEdit::singleline(&mut edit.text)
            .id(egui::Id::new("timecode-jump"))
            .font(egui::FontId::monospace(t::TIME_SIZE))
            .hint_text(t::meta(i18n::t("editor-jump-placeholder"), t::DIM))
            .desired_width(edit.width)
            .margin(Margin::ZERO)
            .frame(false),
    );
    let just_opened = edit.focus;
    if just_opened {
        edit.focus = false;
        response.request_focus();
        return false;
    }
    let (enter, escape) = ui.input(|input| {
        (
            input.key_pressed(egui::Key::Enter),
            input.key_pressed(egui::Key::Escape),
        )
    });
    if escape || (response.lost_focus() && !enter) {
        return true;
    }
    if enter {
        match ruler::parse_jump_target(&edit.text, &view.layer.grid) {
            Some(ms) => {
                let ms = ms.clamp(0.0, clock.length_ms.max(0.0));
                timeline.jump(view, ms.round() as hs_core::Ms);
                seek(emit, ms);
                return true;
            }
            None => {
                // Keep the box so the typo can be fixed.
                emit(Intent::Notice(i18n::t("editor-jump-invalid")));
                response.request_focus();
            }
        }
    }
    false
}
