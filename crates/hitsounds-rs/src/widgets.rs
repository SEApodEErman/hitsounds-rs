//! Hardware-style controls (D-63) and the hint bar (D-61) shared by the workspace.
//!
//! Everything here is presentation only: a control reports what the user asked for and
//! the caller turns that into an `Intent`, so no behaviour hides in a widget (D-48).

use crate::theme as t;
use eframe::egui::{
    self, Align, Align2, Button, Color32, Context, FontId, Frame, Id, Key, Label, Layout, Margin,
    Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, Ui, WidgetInfo, WidgetType,
    epaint::PathShape, pos2, vec2,
};

/// What the hint bar says about the thing under the pointer: a plain sentence, then the
/// keys or mouse gestures that act on it.
#[derive(Clone, Default, PartialEq)]
pub struct Hint {
    pub text: String,
    pub keys: Vec<(String, String)>,
}

impl Hint {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            keys: Vec::new(),
        }
    }

    pub fn key(mut self, key: impl Into<String>, action: impl Into<String>) -> Self {
        self.keys.push((key.into(), action.into()));
        self
    }
}

fn hint_ids() -> (Id, Id) {
    (Id::new("hint-next"), Id::new("hint-now"))
}

/// Offers a hint for the hint bar. The last widget to call this in a frame wins.
pub fn hint(ctx: &Context, hint: Hint) {
    let (next, now) = hint_ids();
    let changed = ctx.data_mut(|data| {
        let changed = data.get_temp::<Hint>(now).as_ref() != Some(&hint);
        data.insert_temp(next, hint);
        changed
    });
    if changed {
        ctx.request_repaint();
    }
}

/// Promotes the hint gathered during the previous frame. Call once, before any widget.
pub fn begin_hints(ctx: &Context) -> Hint {
    let (next, now) = hint_ids();
    ctx.data_mut(|data| {
        let hint = data.remove_temp::<Hint>(next).unwrap_or_default();
        data.insert_temp(now, hint.clone());
        hint
    })
}

/// Clears a stale hint once the pointer has left every widget. Call once, after all widgets.
pub fn end_hints(ctx: &Context) {
    let (next, now) = hint_ids();
    let stale = ctx.data(|data| {
        data.get_temp::<Hint>(next).is_none()
            && data
                .get_temp::<Hint>(now)
                .is_some_and(|hint| hint != Hint::default())
    });
    if stale {
        ctx.request_repaint();
    }
}

/// Gives a control its tooltip and its hint-bar line in one call.
pub fn describe(response: Response, text: &str, shortcut: &str) -> Response {
    if response.contains_pointer() {
        let mut line = Hint::new(text);
        if !shortcut.is_empty() {
            line = line.key(shortcut, "");
        }
        hint(&response.ctx, line);
    }
    let label = if shortcut.is_empty() {
        text.to_owned()
    } else {
        format!("{text}  ({shortcut})")
    };
    if response.enabled() {
        response.on_hover_text(label)
    } else {
        response.on_disabled_hover_text(label)
    }
}

pub fn keycap(ui: &mut Ui, key: &str) {
    Frame::new()
        .fill(t::RAISED)
        .stroke(t::stroke(t::EDGE))
        .corner_radius(t::SMALL as u8)
        .inner_margin(Margin::symmetric(5, 1))
        .show(ui, |ui| {
            ui.add(Label::new(t::meta(key, t::TEXT)).selectable(false));
        });
}

pub fn show_hint(ui: &mut Ui, hint: &Hint) {
    ui.spacing_mut().item_spacing.x = t::SMALL + 2.0;
    if !hint.text.is_empty() {
        ui.add(
            Label::new(RichText::new(&hint.text).color(t::TEXT))
                .selectable(false)
                .truncate(),
        );
        ui.add_space(t::SMALL);
    }
    for (key, action) in &hint.keys {
        if ui.available_width() < 40.0 {
            break;
        }
        keycap(ui, key);
        if !action.is_empty() {
            ui.add(Label::new(t::muted(action)).selectable(false));
            ui.add_space(t::SMALL);
        }
    }
}

/// A round status light. `glow` (0–1) adds the flash used when a channel's hit plays.
pub fn led(ui: &Ui, rect: Rect, id: Id, on: bool, glow: f32, color: Color32) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    let center = rect.center();
    let radius = 4.5;
    let p = ui.painter();
    p.circle_filled(center, radius + 1.5, t::INSET);
    if on {
        if glow > 0.0 {
            p.circle_filled(
                center,
                radius + 2.0 + glow * 3.0,
                color.gamma_multiply(0.3 * glow),
            );
        }
        p.circle_filled(center, radius, color);
        p.circle_filled(
            center - vec2(1.3, 1.3),
            1.3,
            Color32::from_white_alpha(if glow > 0.0 { 190 } else { 90 }),
        );
    } else {
        p.circle_filled(center, radius, t::LED_OFF);
    }
    if response.hovered() {
        p.circle_stroke(center, radius + 2.0, t::stroke(t::EDGE_STRONG));
    }
    response
}

#[derive(Clone, Copy)]
struct Pending {
    value: f32,
    /// Infinite while the pointer is down. Afterwards the value is held until the
    /// worker's edit comes back, so the control never snaps to the old value.
    until: f64,
}

const SETTLE_SECONDS: f64 = 0.5;

fn settle(ui: &Ui, id: Id, current: f32, mut pending: Option<Pending>) -> f32 {
    let now = ui.input(|input| input.time);
    if let Some(held) = pending
        && held.until.is_finite()
    {
        if now > held.until || (held.value - current).abs() < 0.0005 {
            pending = None;
        } else {
            ui.ctx().request_repaint();
        }
    }
    ui.data_mut(|data| match pending {
        Some(value) => data.insert_temp(id, value),
        None => data.remove::<Pending>(id),
    });
    pending.map_or(current, |held| held.value)
}

/// A rotary control for a 0–1 value. Drag up or right to raise it, hold Shift for fine
/// steps, double-click to reset. Returns the value to draw and, on release, the value to
/// commit as one edit (D-47: one gesture, one undo step).
pub fn knob(
    ui: &Ui,
    rect: Rect,
    id: Id,
    current: f32,
    reset: f32,
    color: Color32,
) -> (Response, f32, Option<f32>) {
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let now = ui.input(|input| input.time);
    let mut pending = ui.data(|data| data.get_temp::<Pending>(id));
    let mut commit = None;
    if response.double_clicked() {
        commit = Some(reset);
        pending = Some(Pending {
            value: reset,
            until: now + SETTLE_SECONDS,
        });
    } else if response.dragged() {
        let from = pending
            .filter(|held| held.until.is_infinite())
            .map_or(current, |held| held.value);
        let delta = response.drag_delta();
        let fine = if ui.input(|input| input.modifiers.shift) {
            0.25
        } else {
            1.0
        };
        pending = Some(Pending {
            value: (from + (delta.x - delta.y) * 0.006 * fine).clamp(0.0, 1.0),
            until: f64::INFINITY,
        });
    } else if response.drag_stopped()
        && let Some(held) = pending
    {
        let value = (held.value * 100.0).round() / 100.0;
        if (value - current).abs() > 0.0005 {
            commit = Some(value);
        }
        pending = Some(Pending {
            value,
            until: now + SETTLE_SECONDS,
        });
    }
    let shown = settle(ui, id, current, pending);

    let center = rect.center();
    let radius = rect.width().min(rect.height()) / 2.0 - 1.0;
    let angle = |value: f32| (135.0 + 270.0 * value).to_radians();
    let at = |value: f32, radius: f32| {
        let a = angle(value);
        center + vec2(a.cos(), a.sin()) * radius
    };
    let arc = |until: f32| -> Vec<Pos2> {
        let steps = (until * 24.0).ceil().max(1.0) as usize;
        (0..=steps)
            .map(|i| at(until * i as f32 / steps as f32, radius))
            .collect()
    };
    let p = ui.painter();
    p.add(Shape::Path(PathShape::line(
        arc(1.0),
        Stroke::new(2.0_f32, t::LED_OFF),
    )));
    if shown > 0.005 {
        p.add(Shape::Path(PathShape::line(
            arc(shown),
            Stroke::new(2.0_f32, color),
        )));
    }
    let body = if response.hovered() || response.dragged() {
        t::HOVER
    } else {
        t::RAISED
    };
    p.circle(center, radius - 3.0, body, t::stroke(t::EDGE_STRONG));
    p.line_segment(
        [at(shown, radius * 0.25), at(shown, radius - 4.0)],
        Stroke::new(1.5_f32, t::TEXT),
    );
    (response, shown, commit)
}

/// A wheel turn on a fader (D-200): the value it has reached and when the wheel last
/// moved, so a run of notches commits once, as one undo step (D-47).
#[derive(Clone, Copy)]
struct Wheeling {
    value: f32,
    last: f64,
    /// The pass the fader was last drawn in. A turn whose fader wasn't drawn in the
    /// pass before (the Mixer closed, its strip scrolled away, another project) is
    /// dropped, never committed later to whatever the fader shows by then.
    seen: u64,
}

/// How long after the last notch a wheel turn on a fader commits (D-200).
const WHEEL_SETTLE_SECONDS: f64 = 0.4;
/// One wheel notch on a fader, and one with Shift held (D-200).
const WHEEL_STEP: f32 = 0.01;
const WHEEL_SHIFT_STEP: f32 = 0.05;
/// Points of a smooth (touchpad) scroll that count as one notch, as on the timeline.
const POINTS_PER_NOTCH: f32 = 40.0;

fn wheel_ids(id: Id) -> (Id, Id) {
    (id.with("wheel"), id.with("wheel-carry"))
}

/// Whole wheel notches turned over a fader this frame, up positive, and whether Shift
/// was held. A touchpad's points gather in `carry` until they make a notch. Shift alone
/// turns some systems' wheel sideways, so a sideways turn counts then, as on the
/// timeline. Ctrl and Alt turns are left alone.
fn wheel_notches(ui: &Ui, carry: &mut f32) -> (i32, bool) {
    let mut shift = false;
    ui.input(|input| {
        for event in &input.events {
            let egui::Event::MouseWheel {
                unit,
                delta,
                modifiers,
            } = *event
            else {
                continue;
            };
            if modifiers.alt || modifiers.ctrl || modifiers.command {
                continue;
            }
            let y = if delta.y == 0.0 && modifiers.shift {
                delta.x
            } else {
                delta.y
            };
            let notches = match unit {
                egui::MouseWheelUnit::Point => y / POINTS_PER_NOTCH,
                egui::MouseWheelUnit::Line | egui::MouseWheelUnit::Page => y,
            };
            if notches == 0.0 {
                continue;
            }
            // Turning the other way drops what was gathered, so a touchpad reverses at once.
            if *carry != 0.0 && carry.signum() != notches.signum() {
                *carry = 0.0;
            }
            *carry += notches;
            shift |= modifiers.shift;
        }
    });
    let whole = carry.trunc();
    *carry -= whole;
    (whole as i32, shift)
}

/// Who a scroll over a fader belongs to, kept while egui spreads it over the frames
/// after its event (D-200).
#[derive(Clone, Copy)]
enum Taken {
    /// The fader turns: up and down are its, and sideways too for a Shift+wheel,
    /// which some systems send sideways.
    Fader { sideways: bool },
    /// A Ctrl, Alt or Cmd turn: left to the dock.
    Dock,
}

/// D-200: the wheel belongs to the fader under the pointer, so the dock around it
/// mustn't scroll as well. Only what the fader takes is swallowed, so a touchpad's
/// sideways pan, and a Ctrl or Alt turn, still reach the dock. A scroll keeps its
/// owner until it has run out, as Shift may be let go before it has.
fn swallow_wheel(ui: &Ui) {
    let id = Id::new("fader-wheel-taken");
    let mut taken = ui.data(|data| data.get_temp::<Taken>(id));
    ui.input(|input| {
        for event in &input.events {
            if let egui::Event::MouseWheel { modifiers, .. } = event {
                taken = Some(if modifiers.alt || modifiers.ctrl || modifiers.command {
                    Taken::Dock
                } else {
                    Taken::Fader {
                        sideways: modifiers.shift,
                    }
                });
            }
        }
    });
    let running = ui.ctx().input_mut(|input| {
        let running = input.smooth_scroll_delta != egui::Vec2::ZERO;
        if let Some(Taken::Fader { sideways }) = taken {
            input.smooth_scroll_delta.y = 0.0;
            input.raw_scroll_delta.y = 0.0;
            if sideways {
                input.smooth_scroll_delta.x = 0.0;
                input.raw_scroll_delta.x = 0.0;
            }
        }
        running
    });
    ui.data_mut(|data| match taken {
        Some(taken) if running => data.insert_temp(id, taken),
        _ => data.remove::<Taken>(id),
    });
}

/// Whether the fader `id` is being turned by the wheel and hasn't committed yet, so a
/// caller that previews while dragging can preview the turn too.
pub fn fader_wheeling(ui: &Ui, id: Id) -> bool {
    ui.data(|data| data.get_temp::<Wheeling>(wheel_ids(id).0).is_some())
}

/// Takes a fader's uncommitted wheel turn when the fader wasn't drawn in the current
/// pass (its panel closed, Export opened, the project closed), and drops its held
/// state so nothing lingers until the fader is drawn again (D-200).
pub fn take_stale_fader_wheel(ctx: &Context, id: Id) -> Option<f32> {
    let pass = ctx.cumulative_pass_nr();
    let (wheel_id, carry_id) = wheel_ids(id);
    ctx.data_mut(|data| {
        let turn = data.get_temp::<Wheeling>(wheel_id)?;
        if turn.seen >= pass {
            return None;
        }
        data.remove::<Wheeling>(wheel_id);
        data.remove::<Pending>(id);
        data.remove::<f32>(carry_id);
        Some(turn.value)
    })
}

/// A vertical fader for a 0–1 value: click or drag to set, drag with Shift to move it
/// finely from where it stands (D-205), double-click to reset, turn the wheel over it
/// for 1 % a notch (5 % with Shift, D-200) while `ready`.
pub fn fader(
    ui: &Ui,
    rect: Rect,
    id: Id,
    current: f32,
    reset: f32,
    color: Color32,
    ready: bool,
) -> (Response, f32, Option<f32>) {
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let now = ui.input(|input| input.time);
    let pass = ui.ctx().cumulative_pass_nr();
    let track = rect.shrink2(vec2(0.0, 8.0));
    let mut pending = ui.data(|data| data.get_temp::<Pending>(id));
    let (wheel_id, carry_id) = wheel_ids(id);
    let relative_id = id.with("relative-drag");
    let mut wheeling = ui.data(|data| data.get_temp::<Wheeling>(wheel_id));
    let mut commit = None;
    if wheeling.is_some_and(|turn| pass > turn.seen + 1) {
        // Not drawn since: the turn is stale, and so is the value it held up.
        wheeling = None;
        pending = None;
    }
    if response.double_clicked() || response.dragged() {
        wheeling = None;
    }
    if !response.hovered() || response.double_clicked() || response.dragged() {
        // A touchpad's part notch doesn't wait for the pointer to come back.
        ui.data_mut(|data| data.remove::<f32>(carry_id));
    }
    if response.double_clicked() {
        commit = Some(reset);
        pending = Some(Pending {
            value: reset,
            until: now + SETTLE_SECONDS,
        });
    } else if response.dragged()
        && let Some(point) = response.interact_pointer_pos()
    {
        // Once Shift is used the drag stays relative, or letting go of Shift before the
        // button would make the fader jump to the pointer.
        let shift = ui.input(|input| input.modifiers.shift);
        let relative = !response.drag_started()
            && ui.data(|data| data.get_temp::<bool>(relative_id).unwrap_or(false));
        ui.data_mut(|data| data.insert_temp(relative_id, relative || shift));
        let value = if relative || shift {
            let from = pending.map_or(current, |held| held.value);
            let fine = if shift { 0.25 } else { 1.0 };
            (from - response.drag_delta().y / track.height().max(1.0) * fine).clamp(0.0, 1.0)
        } else {
            let value = 1.0 - (point.y - track.top()) / track.height().max(1.0);
            (value.clamp(0.0, 1.0) * 100.0).round() / 100.0
        };
        pending = Some(Pending {
            value,
            until: f64::INFINITY,
        });
    } else if response.drag_stopped()
        && let Some(held) = pending
    {
        let value = (held.value * 100.0).round() / 100.0;
        if (value - current).abs() > 0.0005 {
            commit = Some(value);
        }
        pending = Some(Pending {
            value,
            until: now + SETTLE_SECONDS,
        });
    } else if ready && response.hovered() {
        swallow_wheel(ui);
        let mut carry = ui.data(|data| data.get_temp::<f32>(carry_id).unwrap_or(0.0));
        let (notches, shift) = wheel_notches(ui, &mut carry);
        ui.data_mut(|data| data.insert_temp(carry_id, carry));
        if notches != 0 {
            let from = wheeling.map_or_else(
                || pending.map_or(current, |held| held.value),
                |turn| turn.value,
            );
            let step = if shift { WHEEL_SHIFT_STEP } else { WHEEL_STEP };
            let value = ((from + notches as f32 * step).clamp(0.0, 1.0) * 100.0).round() / 100.0;
            wheeling = Some(Wheeling {
                value,
                last: now,
                seen: pass,
            });
            pending = Some(Pending {
                value,
                until: f64::INFINITY,
            });
        }
    }
    if let Some(turn) = wheeling {
        let quiet = now - turn.last;
        if quiet >= WHEEL_SETTLE_SECONDS || !response.hovered() {
            if (turn.value - current).abs() > 0.0005 {
                commit = Some(turn.value);
            }
            pending = Some(Pending {
                value: turn.value,
                until: now + SETTLE_SECONDS,
            });
            wheeling = None;
        } else {
            ui.ctx()
                .request_repaint_after_secs((WHEEL_SETTLE_SECONDS - quiet) as f32);
        }
    }
    ui.data_mut(|data| match wheeling {
        Some(turn) => data.insert_temp(wheel_id, Wheeling { seen: pass, ..turn }),
        None => data.remove::<Wheeling>(wheel_id),
    });
    let shown = settle(ui, id, current, pending);

    let p = ui.painter();
    let x = rect.center().x;
    let y = track.bottom() - track.height() * shown;
    p.rect_filled(
        Rect::from_min_max(pos2(x - 2.0, track.top()), pos2(x + 2.0, track.bottom())),
        2,
        t::INSET,
    );
    p.rect_filled(
        Rect::from_min_max(pos2(x - 2.0, y), pos2(x + 2.0, track.bottom())),
        2,
        color.gamma_multiply(0.75),
    );
    for mark in [0.0, 0.25, 0.5, 0.75, 1.0] {
        let y = track.bottom() - track.height() * mark;
        p.hline((x - 11.0)..=(x - 6.0), y, t::stroke(t::EDGE));
    }
    let cap = Rect::from_center_size(pos2(x, y), vec2(22.0, 11.0));
    let fill = if response.hovered() || response.dragged() {
        t::HOVER
    } else {
        t::RAISED
    };
    p.rect(cap, 3, fill, t::stroke(t::EDGE_STRONG), StrokeKind::Inside);
    p.hline(cap.shrink2(vec2(4.0, 0.0)).x_range(), y, t::stroke(t::TEXT));
    (response, shown, commit)
}

/// What a percent readout is being typed into: the draft, and whether the field still
/// has to take focus (it appears one frame after the click).
#[derive(Clone)]
struct Typing {
    draft: String,
    focus: bool,
}

/// Turns the percent entry `id` into its text field at once, as a click on its readout
/// does, with `shown` (0 to 1) selected. The Hit volume lane opens it on a double-click.
pub fn open_percent_entry(ctx: &Context, id: Id, shown: f32) {
    ctx.data_mut(|data| {
        data.insert_temp(
            id,
            Typing {
                draft: format!("{:.0}", shown * 100.0),
                focus: true,
            },
        );
    });
    ctx.request_repaint();
}

/// Discard an unfinished value if the control becomes disabled.
pub fn cancel_percent_entry(ctx: &Context, id: Id) {
    ctx.data_mut(|data| data.remove::<Typing>(id));
    ctx.memory_mut(|memory| memory.surrender_focus(id.with("field")));
}

/// Whether the percent entry `id` is still being typed into.
pub fn percent_entry_open(ctx: &Context, id: Id) -> bool {
    ctx.data(|data| data.get_temp::<Typing>(id).is_some())
}

/// A percent readout under a fader that becomes a text field when clicked (D-87).
/// Enter or clicking away sets the typed value, Esc keeps the old one. Returns the
/// readout's response and the value typed, from 0 to 1.
pub fn percent_entry(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    shown: f32,
    color: Color32,
) -> (Response, Option<f32>) {
    let field = id.with("field");
    let font = FontId::monospace(t::META_SIZE);
    if let Some(mut typing) = ui.data(|data| data.get_temp::<Typing>(id)) {
        let mut output = egui::TextEdit::singleline(&mut typing.draft)
            .id(field)
            .font(font)
            .horizontal_align(Align::Center)
            .margin(Margin::symmetric(2, 0))
            .desired_width(rect.width())
            .char_limit(5)
            .show(&mut ui.new_child(egui::UiBuilder::new().max_rect(rect)));
        let response = output.response.clone();
        if typing.focus {
            typing.focus = false;
            response.request_focus();
            // Select the old value, so typing replaces it.
            let all = egui::text::CCursorRange::select_all(&output.galley);
            output.state.cursor.set_char_range(Some(all));
            output.state.store(ui.ctx(), field);
            ui.data_mut(|data| data.insert_temp(id, typing));
            return (response, None);
        }
        // egui unfocuses on Esc, so the editor's keys may have consumed its press by
        // now: it still shows as held this frame.
        let escape = ui.input(|i| i.key_pressed(Key::Escape) || i.key_down(Key::Escape));
        if escape || !response.has_focus() {
            ui.data_mut(|data| data.remove::<Typing>(id));
            let typed = typing
                .draft
                .trim()
                .trim_end_matches('%')
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|v| v.is_finite() && !escape)
                .map(|v| (v.clamp(0.0, 100.0)).round() / 100.0);
            return (response, typed);
        }
        ui.data_mut(|data| data.insert_temp(id, typing));
        return (response, None);
    }
    let response = ui.interact(rect, id, Sense::click());
    let p = ui.painter();
    if response.hovered() {
        p.rect_filled(rect, 3, t::HOVER);
        ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
    }
    p.text(
        rect.center(),
        Align2::CENTER_CENTER,
        format!("{:.0}%", shown * 100.0),
        font,
        color,
    );
    if response.clicked() {
        ui.data_mut(|data| {
            data.insert_temp(
                id,
                Typing {
                    draft: format!("{:.0}", shown * 100.0),
                    focus: true,
                },
            );
        });
        ui.ctx().request_repaint();
    }
    (response, None)
}

pub struct Segment<'a, T> {
    pub value: T,
    pub icon: &'a str,
    pub label: &'a str,
    pub hint: &'a str,
    pub shortcut: &'a str,
    pub enabled: bool,
}

/// How wide `text` is on one line in `font`.
pub fn text_width(ui: &Ui, text: &str, font: FontId) -> f32 {
    ui.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font, t::TEXT).size().x)
}

/// How wide a plain text button reading `text` is, so a caller can make room for it
/// before drawing it (localization.md §15.3).
pub fn button_width(ui: &Ui, text: &str) -> f32 {
    text_width(ui, text, FontId::proportional(t::BODY_SIZE)) + 2.0 * ui.spacing().button_padding.x
}

/// The width [`segmented`] takes, so a caller can make room for it before drawing it:
/// a translated label can be far wider than the English one (localization.md §15.3).
pub fn segmented_width<T>(ui: &Ui, segments: &[Segment<'_, T>], labels: bool) -> f32 {
    let measure = |text: &str, font: FontId| text_width(ui, text, font);
    let padding = if labels { 8.0 } else { 6.0 };
    let buttons: f32 = segments
        .iter()
        .map(|segment| {
            let icon = (!segment.icon.is_empty())
                .then(|| measure(segment.icon, FontId::new(t::ICON_SIZE, t::icon_family())));
            let label = (labels || segment.icon.is_empty())
                .then(|| measure(segment.label, FontId::proportional(t::BODY_SIZE)));
            let content = match (icon, label) {
                (Some(icon), Some(label)) => icon + ui.spacing().icon_spacing + label,
                (Some(only), None) | (None, Some(only)) => only,
                (None, None) => 0.0,
            };
            (content + 2.0 * padding).max(t::CONTROL_HEIGHT)
        })
        .sum();
    let gaps = 2.0 * segments.len().saturating_sub(1) as f32;
    // The well's 2 px margin and hairline border, both sides.
    buttons + gaps + 2.0 * (2.0 + t::HAIRLINE)
}

/// Paints one line of `text` anchored at `pos`, ending in "…" past `max_width` so a
/// long translation never runs under the control beside it (localization.md §15.3).
/// Returns where it went and whether it was cut short.
pub fn fitted_text(
    painter: &egui::Painter,
    pos: Pos2,
    align: Align2,
    text: impl Into<String>,
    font: FontId,
    colour: Color32,
    max_width: f32,
) -> (Rect, bool) {
    let mut job =
        egui::text::LayoutJob::single_section(text.into(), egui::TextFormat::simple(font, colour));
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width.max(0.0));
    let galley = painter.layout_job(job);
    let rect = align.anchor_size(pos, galley.size());
    let cut = galley.elided;
    painter.galley(rect.min, galley, colour);
    (rect, cut)
}

/// A row of mutually exclusive buttons in one recessed well. Returns the newly picked value.
pub fn segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    current: T,
    segments: &[Segment<'_, T>],
    labels: bool,
) -> Option<T> {
    let mut picked = None;
    Frame::new()
        .fill(t::INSET)
        .stroke(t::stroke(t::EDGE))
        .corner_radius(t::CONTROL_RADIUS + 1)
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.spacing_mut().button_padding = vec2(if labels { 8.0 } else { 6.0 }, 3.0);
                for segment in segments {
                    let selected = segment.value == current;
                    let colour = if selected { t::ACCENT } else { t::MUTED };
                    let button = match (segment.icon.is_empty(), labels || segment.icon.is_empty())
                    {
                        (true, _) => {
                            Button::selectable(selected, RichText::new(segment.label).color(colour))
                        }
                        (false, true) => Button::selectable(
                            selected,
                            (
                                t::icon(segment.icon).color(colour),
                                RichText::new(segment.label).color(colour),
                            ),
                        ),
                        (false, false) => {
                            Button::selectable(selected, t::icon(segment.icon).color(colour))
                        }
                    };
                    let response = ui.add_enabled(
                        segment.enabled,
                        button
                            .frame_when_inactive(false)
                            .min_size(vec2(t::CONTROL_HEIGHT, t::CONTROL_HEIGHT - 2.0)),
                    );
                    response.widget_info(|| {
                        WidgetInfo::selected(
                            WidgetType::Button,
                            segment.enabled,
                            selected,
                            segment.label,
                        )
                    });
                    if describe(response, segment.hint, segment.shortcut).clicked() && !selected {
                        picked = Some(segment.value);
                    }
                }
            });
        });
    picked
}

/// A titled block of a side panel. Sections are separated by one hairline.
pub fn section(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    ui.add_space(t::SMALL);
    ui.label(t::display(title, t::TITLE_SIZE));
    ui.add_space(2.0);
    add(ui);
    ui.add_space(t::SMALL);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .hline(rect.x_range(), rect.center().y, t::stroke(t::EDGE));
}

/// The label column shared by every [`field`] row drawn in one `Ui`.
#[derive(Clone, Copy, Default)]
struct FieldColumn {
    /// The pass `widest` was measured in.
    pass: u64,
    /// The widest one-line label seen so far in `pass`.
    widest: f32,
    /// The widest label of the pass before, so rows above the widest one line up too.
    settled: f32,
}

/// The share of a row the label column may take before long labels wrap.
const FIELD_LABEL_SHARE: f32 = 0.4;

/// How wide the [`field`] label column is in `ui` (localization.md §15.3): wide enough
/// for the widest label drawn there, from [`t::FIELD_LABEL_WIDTH`] up to 40 % of the row.
pub fn field_column(ui: &Ui) -> f32 {
    let column: FieldColumn = ui
        .data(|d| d.get_temp(field_column_id(ui)))
        .unwrap_or_default();
    column
        .settled
        .max(column.widest)
        .clamp(t::FIELD_LABEL_WIDTH, field_column_cap(ui))
}

fn field_column_id(ui: &Ui) -> Id {
    ui.id().with("field-label-column")
}

fn field_column_cap(ui: &Ui) -> f32 {
    (ui.available_width() * FIELD_LABEL_SHARE).max(t::FIELD_LABEL_WIDTH)
}

/// Sizes the next slider to fill its row beside a percent box of up to three digits.
/// Measured with the widest digit: a guess even 2 pt short makes a window or panel
/// around the slider grow on every frame.
pub fn fill_percent_slider(ui: &mut Ui) {
    let font = ui.style().drag_value_text_style.resolve(ui.style());
    let digit = (0..10)
        .map(|n| text_width(ui, &n.to_string().repeat(3), font.clone()))
        .fold(0.0, f32::max);
    let text = digit + text_width(ui, "%", font);
    let spacing = ui.spacing();
    let value = (text + 2.0 * spacing.button_padding.x).max(spacing.interact_size.x);
    let room = ui.available_width() - spacing.item_spacing.x - value.ceil() - 1.0;
    ui.spacing_mut().slider_width = room.max(60.0);
}

/// One form row: a label on the left, the control on the right.
///
/// The labels of the rows in one `Ui` share a column that widens to the longest one,
/// so a translation that runs 40 % longer than English (localization.md §15.3) still
/// lines up instead of painting under its control. A label longer than the column's limit
/// wraps onto a second line, and one longer still ends in "…" with the whole label
/// on hover.
pub fn field<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let font = FontId::proportional(t::BODY_SIZE);
    let natural = text_width(ui, label, font.clone());
    let id = field_column_id(ui);
    let pass = ui.ctx().cumulative_pass_nr();
    let mut column: FieldColumn = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    if column.pass != pass {
        if column.widest > 0.0 {
            column.settled = column.widest;
        }
        column.widest = 0.0;
        column.pass = pass;
    }
    let cap = field_column_cap(ui);
    // A label wider than the rows above were laid out for: draw the pass again so
    // the column never shows misaligned. The column is never narrower than
    // FIELD_LABEL_WIDTH, so a label that fits in that needs no second pass.
    let laid_out = column.settled.max(column.widest).max(t::FIELD_LABEL_WIDTH);
    if natural > laid_out + 0.5 && column.settled < cap {
        ui.ctx().request_discard("field label column widened");
    }
    column.widest = column.widest.max(natural);
    ui.data_mut(|d| d.insert_temp(id, column));
    let width = column
        .settled
        .max(column.widest)
        .clamp(t::FIELD_LABEL_WIDTH, cap);

    ui.horizontal(|ui| {
        let mut job = egui::text::LayoutJob::single_section(
            label.to_owned(),
            egui::TextFormat::simple(font, t::MUTED),
        );
        job.wrap = egui::text::TextWrapping {
            max_width: width,
            max_rows: 2,
            break_anywhere: false,
            overflow_character: Some('…'),
        };
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        let (rect, response) = ui.allocate_exact_size(
            vec2(width, galley.size().y.max(t::CONTROL_HEIGHT)),
            Sense::hover(),
        );
        let at = Align2::LEFT_CENTER
            .anchor_size(rect.left_center(), galley.size())
            .min;
        let elided = galley.elided;
        ui.painter().galley(at, galley, t::MUTED);
        if elided {
            response.on_hover_text(label);
        }
        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
            // A control's own text, such as a checkbox's, wraps in the room left rather
            // than pushing the row, and with it a narrow panel, past its edge
            // (localization.md §15.3).
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
            add(ui)
        })
        .inner
    })
    .inner
}

/// A short explanation under a control or section title.
pub fn help(ui: &mut Ui, text: &str) {
    ui.add(Label::new(RichText::new(text).size(12.0).color(t::DIM)).wrap());
}

/// A small static tag, such as a count or a state.
pub fn tag(ui: &mut Ui, text: impl Into<String>, colour: Color32) -> Response {
    Frame::new()
        .fill(colour.gamma_multiply(0.14))
        .corner_radius(t::SMALL as u8)
        .inner_margin(Margin::symmetric(6, 1))
        .show(ui, |ui| {
            ui.add(Label::new(t::meta(text, colour)).selectable(false));
        })
        .response
}

/// A toolbar button: an icon with an optional text label, lit while `selected`.
pub fn tool_button(
    ui: &mut Ui,
    glyph: &str,
    label: &str,
    show_label: bool,
    selected: Option<bool>,
) -> Response {
    let on = selected == Some(true);
    let colour = if on { t::ACCENT } else { t::TEXT };
    let icon = t::icon(glyph).color(colour);
    let button = match (selected, show_label) {
        (Some(on), true) => Button::selectable(on, (icon, RichText::new(label).color(colour))),
        (Some(on), false) => Button::selectable(on, icon),
        (None, true) => Button::new((icon, label)),
        (None, false) => Button::new(icon),
    };
    // Padded like a `segmented` switch: 6 px a side around a bare icon, which fills the
    // square, and 8 px around icon and word. The style's 10 px made the icon-only
    // buttons 36 px wide and cost the toolbar its panel names at 1440 px (localization.md
    // localization.md §15.3).
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().button_padding.x = if show_label { 8.0 } else { 6.0 };
            ui.add(button.min_size(vec2(t::CONTROL_HEIGHT + 2.0, t::CONTROL_HEIGHT + 2.0)))
        })
        .inner;
    response.widget_info(|| match selected {
        Some(on) => WidgetInfo::selected(WidgetType::Button, ui.is_enabled(), on, label),
        None => WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label),
    });
    response
}

/// A vertical hairline between toolbar groups.
pub fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(9.0, t::CONTROL_HEIGHT), Sense::hover());
    ui.painter()
        .vline(rect.center().x, rect.y_range(), t::stroke(t::EDGE));
}
