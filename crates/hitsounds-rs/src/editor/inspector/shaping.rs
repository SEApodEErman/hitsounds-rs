//! Channel settings → Sample: the sample's waveform and its shaping (D-203). Gain past
//! 100 %, clipping, trim, fades and speed, drawn over the file's float peaks, which
//! the worker reads so this never decodes audio (D-48). One drag is one undo step
//! (D-47); the inline box and the wider window share one draft.

use super::index_cost;
use crate::{
    app::Intent,
    i18n, theme as t,
    views::Emit,
    widgets,
    worker::{Job, ProjectView, SampleShape},
};
use eframe::egui::{
    self, CollapsingHeader, Color32, Context, CursorIcon, DragValue, FontId, Id, Rect, Response,
    Sense, Shape, Slider, Stroke, Ui, WidgetInfo, WidgetType, pos2, vec2,
};
use egui_phosphor::regular as icons;
use hs_core::{Channel, ChannelId, SampleFx, project::SampleFormat, sample_fx};

/// How tall the waveform is in Channel settings, and in its wider window.
const WAVE_HEIGHT: f32 = 72.0;
const EXPANDED_HEIGHT: f32 = 180.0;
const EXPANDED_WIDTH: f32 = 560.0;
/// Where ±1.0 sits, as a share of the half-height. The room above shows how far the
/// gain pushes past it.
const RAIL: f32 = 0.7;
/// The ranking criteria's limits (findings §RC): the impact within 5 ms, the file at
/// least 25 ms long.
const LATE_PEAK_MS: f64 = 5.0;
const SHORT_MS: f64 = 25.0;
/// Half the width a trim handle can be grabbed by.
const GRAB: f32 = 5.0;
/// The soft clip's knee (D-203), as `hs_audio::fx` bends it.
const SOFT_CLIP_KNEE: f32 = 0.75;

/// A shaping being dragged, or just sent and not yet back from the worker.
#[derive(Clone, Copy)]
struct Draft {
    fx: SampleFx,
    /// When a sent draft stops being shown; infinite while dragging.
    until: f64,
}

fn draft_id(channel: ChannelId) -> Id {
    Id::new(("sample-fx-draft", channel))
}

fn expanded_id(channel: ChannelId) -> Id {
    Id::new(("sample-fx-expanded", channel))
}

/// Where the wider window's channel and the pass that last drew it are kept.
fn shown_id() -> Id {
    Id::new("sample-fx-window-shown")
}

/// Closes the wider waveform window for Escape; false when none is on screen.
pub(in crate::editor) fn close_expanded(ctx: &Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| match d.get_temp::<(ChannelId, u64)>(shown_id()) {
        Some((channel, at)) if at + 1 >= pass => {
            d.insert_temp(expanded_id(channel), false);
            d.remove::<(ChannelId, u64)>(shown_id());
            true
        }
        _ => false,
    })
}

/// One view's editing of a channel's shaping in one frame: the value shown, and
/// whether a control was dragged or let go.
pub(super) struct FxEdit {
    original: SampleFx,
    pub(super) fx: SampleFx,
    dragging: bool,
    commit: bool,
    /// A waveform handle moved, so *Trim & speed* opens.
    handle: bool,
}

impl FxEdit {
    pub(super) fn load(ctx: &Context, channel: &Channel) -> Self {
        let original = channel.sample_fx;
        let now = ctx.input(|i| i.time);
        let id = draft_id(channel.id);
        let held = ctx.data(|d| d.get_temp::<Draft>(id));
        let fx = match held {
            Some(draft)
                if draft.until.is_finite()
                    && (draft.fx.normalized() == original.normalized() || now > draft.until) =>
            {
                ctx.data_mut(|d| d.remove::<Draft>(id));
                original
            }
            Some(draft) => {
                if draft.until.is_finite() {
                    ctx.request_repaint();
                }
                draft.fx
            }
            None => original,
        };
        Self {
            original,
            fx,
            dragging: false,
            commit: false,
            handle: false,
        }
    }

    /// Notes what a control did with the value it was given, `before`.
    fn track(&mut self, response: &Response, before: SampleFx) {
        if response.dragged() {
            self.dragging = true;
        } else if response.drag_stopped() || self.fx != before {
            self.commit = true;
        }
    }

    /// Whether what is shown is what the worker last measured.
    fn settled(&self) -> bool {
        self.fx.normalized() == self.original.normalized()
    }

    /// Keeps the draft, and gives the shaping to send once the user let go.
    pub(super) fn finish(self, ctx: &Context, channel: ChannelId) -> Option<SampleFx> {
        let id = draft_id(channel);
        if self.dragging {
            ctx.data_mut(|d| {
                d.insert_temp(
                    id,
                    Draft {
                        fx: self.fx,
                        until: f64::INFINITY,
                    },
                );
            });
            return None;
        }
        if !self.commit {
            return None;
        }
        let fx = self.fx.normalized();
        if fx == self.original.normalized() {
            ctx.data_mut(|d| d.remove::<Draft>(id));
            return None;
        }
        let until = ctx.input(|i| i.time) + 0.5;
        ctx.data_mut(|d| d.insert_temp(id, Draft { fx, until }));
        ctx.request_repaint();
        Some(fx)
    }
}

/// What the shaped sample comes to: the worker's measure when it is current, else a
/// reading of the waveform while a control moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Telemetry {
    /// The loudest point after gain, before clipping (1.0 = 0 dBFS).
    pub(super) pre_clip_peak: f32,
    /// When the impact plays, in ms from the shaped sample's start.
    pub(super) peak_ms: f64,
    pub(super) duration_ms: f64,
}

impl Telemetry {
    fn of(shape: &SampleShape, edit: &FxEdit) -> Self {
        match shape.stats {
            Some(stats) if edit.settled() => Self {
                pre_clip_peak: stats.pre_clip_peak,
                peak_ms: stats.peak_ms,
                duration_ms: stats.duration_ms,
            },
            _ => estimate(&shape.wave, &edit.fx),
        }
    }

    fn clipped(&self) -> bool {
        self.pre_clip_peak > 1.0
    }
}

/// The soft clip's curve (D-203): linear to the knee, then a `tanh` towards ±1.0.
fn soft_clip(s: f32) -> f32 {
    let a = s.abs();
    if a <= SOFT_CLIP_KNEE {
        return s;
    }
    let room = 1.0 - SOFT_CLIP_KNEE;
    s.signum() * (SOFT_CLIP_KNEE + room * ((a - SOFT_CLIP_KNEE) / room).tanh())
}

fn clip(fx: &SampleFx, s: f32) -> f32 {
    if fx.soft_clip {
        soft_clip(s)
    } else {
        s.clamp(-1.0, 1.0)
    }
}

/// The trimmed range in source ms, never empty.
fn trim(fx: &SampleFx, duration_ms: f64) -> (f64, f64) {
    let end = fx
        .end_ms
        .map_or(duration_ms, |e| f64::from(e).min(duration_ms));
    let start = f64::from(fx.start_ms).min(end);
    (start, end)
}

/// How much the fades leave of the sound at source time `ms`, as `hs_audio::fx` fades:
/// a 2 ms ramp in, and a raised cosine out.
fn envelope(fx: &SampleFx, (start, end): (f64, f64), ms: f64) -> f32 {
    let mut gain = 1.0;
    if fx.anti_click_in && ms < start + 2.0 {
        gain *= ((ms - start) / 2.0).clamp(0.0, 1.0) as f32;
    }
    let fade = f64::from(fx.fade_out_ms).min(end - start);
    if fade > 0.0 && ms > end - fade {
        let k = ((ms - (end - fade)) / fade).clamp(0.0, 1.0);
        gain *= (0.5 * (1.0 + (std::f64::consts::PI * k).cos())) as f32;
    }
    gain
}

/// Reads the shaping off the waveform (D-203): close to what the export renders, and
/// immediate while a control moves. Speed is taken as a change of length.
pub(super) fn estimate(wave: &hs_session::SampleWave, fx: &SampleFx) -> Telemetry {
    let fx = fx.normalized();
    let n = wave.peaks.len().max(1);
    let duration = wave.duration_ms.max(0.0);
    let range = trim(&fx, duration);
    let bucket = duration / n as f64;
    let amps: Vec<(f64, f32)> = wave
        .peaks
        .iter()
        .enumerate()
        .filter_map(|(i, &(lo, hi))| {
            let (from, to) = (i as f64 * bucket, (i + 1) as f64 * bucket);
            (to > range.0 && from < range.1).then(|| {
                let mid = ((from + to) / 2.0).clamp(range.0, range.1);
                (
                    from.max(range.0),
                    lo.abs().max(hi.abs()) * fx.gain * envelope(&fx, range, mid),
                )
            })
        })
        .collect();
    let pre_clip_peak = amps.iter().fold(0.0f32, |peak, &(_, a)| peak.max(a));
    let after = clip(&fx, pre_clip_peak);
    let impact = amps
        .iter()
        .find(|&&(_, a)| after > 0.0 && clip(&fx, a) >= after * 0.5)
        .map_or(range.0, |&(ms, _)| ms);
    let speed = f64::from(fx.speed);
    Telemetry {
        pre_clip_peak,
        peak_ms: (impact - range.0) / speed,
        duration_ms: (range.1 - range.0) / speed,
    }
}

/// The gain that brings the trimmed sample's peak to 0 dBFS (D-203), in 1 % steps
/// that never pass it.
pub(super) fn normalized_gain(fx: &SampleFx, pre_clip_peak: f32) -> f32 {
    if !(pre_clip_peak.is_finite() && pre_clip_peak > 0.0) {
        return fx.gain;
    }
    let gain = fx.gain / pre_clip_peak;
    let (low, high) = (*sample_fx::GAIN_RANGE.start(), *sample_fx::GAIN_RANGE.end());
    ((gain * 100.0 + 1e-3).floor() / 100.0).clamp(low, high)
}

fn db(ratio: f32) -> f32 {
    20.0 * ratio.max(1e-6).log10()
}

/// `-3.2`, `+4.1`, with a real minus sign.
fn signed(value: f32) -> String {
    if value.abs() < 0.05 {
        return "0.0".into();
    }
    let text = format!("{value:+.1}");
    text.replace('-', "\u{2212}")
}

/// The Sample section's shaping for a sample channel playing a file (D-203): the
/// waveform, gain, *Trim & speed* and what the shaping costs. Changes go into `props`.
pub(super) fn sample_shaping(
    ui: &mut Ui,
    view: &ProjectView,
    channel: &Channel,
    props: &mut hs_core::ChannelProps,
    emit: Emit<'_>,
) {
    let Some(shape) = view.samples.get(&channel.id) else {
        return;
    };
    let mut edit = FxEdit::load(ui.ctx(), channel);
    let tint = t::channel_color(&channel.color);
    ui.add_space(t::SMALL);
    waveform(ui, channel.id, shape, &mut edit, tint, WAVE_HEIGHT, emit);
    let telemetry = Telemetry::of(shape, &edit);
    let expand = footer(ui, &telemetry, true);
    gain_row(ui, &mut edit, &telemetry);
    trim_section(ui, channel.id, shape, &mut edit);
    if !channel.sample_fx.is_default() {
        if let Some((with, without)) = shape.fx_file_cost {
            widgets::help(ui, &index_cost(without, with));
        }
        // D-188: a shaped sample is rendered, so *Same as source* can't copy it.
        if view.project.export.single_format == SampleFormat::Source {
            widgets::help(ui, &i18n::t("channel-fx-rendered"));
        }
    }
    if let Some(fx) = edit.finish(ui.ctx(), channel.id) {
        props.sample_fx = fx;
    }
    let ctx = ui.ctx().clone();
    let open_id = expanded_id(channel.id);
    let mut open = expand || ctx.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(false);
    if open {
        let pass = ctx.cumulative_pass_nr();
        ctx.data_mut(|d| d.insert_temp(shown_id(), (channel.id, pass)));
        let enabled = ui.is_enabled();
        let mut sent = None;
        egui::Window::new(i18n::tf(
            "channel-fx-window",
            &[("name", channel.name.as_str().into())],
        ))
        .id(Id::new(("sample-fx-window", channel.id)))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(EXPANDED_WIDTH)
        .max_width((ctx.content_rect().width() - 80.0).max(EXPANDED_WIDTH))
        .show(&ctx, |ui| {
            ui.add_enabled_ui(enabled, |ui| {
                let mut edit = FxEdit::load(ui.ctx(), channel);
                waveform(
                    ui,
                    channel.id,
                    shape,
                    &mut edit,
                    tint,
                    EXPANDED_HEIGHT,
                    emit,
                );
                let telemetry = Telemetry::of(shape, &edit);
                footer(ui, &telemetry, false);
                gain_row(ui, &mut edit, &telemetry);
                trim_fields(ui, shape, &mut edit);
                sent = edit.finish(ui.ctx(), channel.id);
            });
        });
        if let Some(fx) = sent {
            props.sample_fx = fx;
        }
    }
    ctx.data_mut(|d| d.insert_temp(open_id, open));
}

/// Which part of the waveform a drag moves.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Handle {
    Start,
    End,
    Fade,
}

/// The waveform box (D-203): ±1.0 rails, the gain-scaled sample with its clipped part
/// in red (amber when soft clipped), dimmed cut-away ends, Start and End curtains and
/// the Fade-out corner. A click plays the channel.
fn waveform(
    ui: &mut Ui,
    channel: ChannelId,
    shape: &SampleShape,
    edit: &mut FxEdit,
    tint: Color32,
    height: f32,
    emit: Emit<'_>,
) {
    let wave = &shape.wave;
    let duration = wave.duration_ms.max(1.0);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let id = ui.id().with(("sample-wave", channel));
    let x_of = |ms: f64| rect.left() + (ms / duration).clamp(0.0, 1.0) as f32 * rect.width();
    let ms_of = |x: f32| f64::from((x - rect.left()) / rect.width().max(1.0)) * duration;

    // The body is a picture that plays the shaped sample when clicked; the handles
    // drawn over it win their strips.
    let body = ui.interact(rect, id.with("body"), Sense::click());
    body.widget_info(|| {
        WidgetInfo::labeled(
            WidgetType::Image,
            ui.is_enabled(),
            i18n::t("channel-fx-wave"),
        )
    });
    let body = widgets::describe(body, &i18n::t("channel-fx-wave-hint"), "");
    if body.clicked() {
        emit(Intent::Job(Job::AuditionChannel(channel)));
    }

    let range = trim(&edit.fx.normalized(), duration);
    let fade_ms = f64::from(edit.fx.fade_out_ms).min(range.1 - range.0);
    let handles = [
        (
            Handle::Start,
            Rect::from_x_y_ranges(
                x_of(range.0) - GRAB..=x_of(range.0) + GRAB,
                rect.top() + 12.0..=rect.bottom(),
            ),
            "channel-fx-start-handle",
            range.0,
        ),
        (
            Handle::End,
            Rect::from_x_y_ranges(
                x_of(range.1) - GRAB..=x_of(range.1) + GRAB,
                rect.top() + 12.0..=rect.bottom(),
            ),
            "channel-fx-end-handle",
            range.1,
        ),
        (
            Handle::Fade,
            Rect::from_center_size(
                pos2(x_of(range.1 - fade_ms), rect.top() + 6.0),
                vec2(14.0, 12.0),
            ),
            "channel-fx-fade-handle",
            fade_ms,
        ),
    ];
    let mut hot = None;
    for (handle, area, key, value) in handles {
        let response = ui.interact(area.intersect(rect), id.with(handle), Sense::drag());
        let label = i18n::t(key);
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(WidgetType::Slider, ui.is_enabled(), &label);
            info.value = Some(value);
            info
        });
        let response = widgets::describe(response, &label, "");
        if response.hovered() || response.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
            hot = Some(handle);
        }
        let before = edit.fx;
        if response.dragged()
            && let Some(pointer) = response.interact_pointer_pos()
        {
            let at = ms_of(pointer.x).clamp(0.0, duration).round();
            let fx = &mut edit.fx;
            match handle {
                Handle::Start => {
                    fx.start_ms = at.min(range.1 - 1.0).max(0.0) as u32;
                    let room = range.1 - f64::from(fx.start_ms);
                    fx.fade_out_ms = f64::from(fx.fade_out_ms).min(room) as u32;
                }
                Handle::End => {
                    let end = at.max(range.0 + 1.0).min(duration);
                    fx.end_ms = (end < duration - 0.5).then_some(end as u32);
                    let room = end - range.0;
                    fx.fade_out_ms = f64::from(fx.fade_out_ms).min(room) as u32;
                }
                Handle::Fade => {
                    fx.fade_out_ms = (range.1 - at).clamp(0.0, range.1 - range.0) as u32;
                }
            }
            edit.handle = true;
        }
        edit.track(&response, before);
    }

    let painter = ui.painter_at(rect);
    paint_wave(&painter, rect, wave, &edit.fx, tint);
    // The handles, over the cut-away ends.
    let range = trim(&edit.fx.normalized(), duration);
    let fade_ms = f64::from(edit.fx.fade_out_ms).min(range.1 - range.0);
    let colour = |handle| {
        if hot == Some(handle) {
            t::ACCENT_HOVER
        } else {
            t::ACCENT
        }
    };
    for (handle, ms) in [(Handle::Start, range.0), (Handle::End, range.1)] {
        let x = x_of(ms).clamp(rect.left() + 1.0, rect.right() - 1.0);
        painter.vline(x, rect.y_range(), Stroke::new(1.5_f32, colour(handle)));
        let grip = Rect::from_center_size(pos2(x, rect.bottom() - 7.0), vec2(5.0, 12.0));
        painter.rect_filled(grip, 2, colour(handle));
    }
    let fade_x = x_of(range.1 - fade_ms).clamp(rect.left() + 5.0, rect.right() - 5.0);
    let top = rect.top() + 1.0;
    painter.add(Shape::convex_polygon(
        vec![
            pos2(fade_x - 5.0, top),
            pos2(fade_x + 5.0, top),
            pos2(fade_x, top + 8.0),
        ],
        colour(Handle::Fade),
        Stroke::NONE,
    ));

    // Telemetry, bottom left: the peak and the length.
    let telemetry = Telemetry::of(shape, edit);
    let (text, colour) = pill(edit, &telemetry);
    let font = FontId::monospace(t::META_SIZE);
    let galley = painter.layout_no_wrap(text, font, colour);
    let at = pos2(rect.left() + 6.0, rect.bottom() - 4.0 - galley.size().y);
    let back = Rect::from_min_size(at, galley.size()).expand2(vec2(4.0, 1.0));
    painter.rect_filled(back, 3, t::RAISED.gamma_multiply(0.9));
    painter.galley(at, galley, colour);

    painter.rect_stroke(
        rect,
        t::CONTROL_RADIUS,
        t::stroke(t::EDGE),
        egui::StrokeKind::Inside,
    );
}

/// The pill's words and colour: the peak, or how far it clips, and the length.
fn pill(edit: &FxEdit, telemetry: &Telemetry) -> (String, Color32) {
    let level = db(telemetry.pre_clip_peak);
    let (peak, colour) = if !telemetry.clipped() {
        (
            i18n::tf("channel-fx-peak", &[("db", signed(level).into())]),
            t::MUTED,
        )
    } else if edit.fx.soft_clip {
        (
            i18n::tf("channel-fx-soft", &[("db", format!("{level:.1}").into())]),
            t::WARNING,
        )
    } else {
        (
            i18n::tf("channel-fx-clip", &[("db", format!("{level:.1}").into())]),
            t::ERROR,
        )
    };
    let length = i18n::tf(
        "channel-fx-length",
        &[("ms", (telemetry.duration_ms.round() as u64).into())],
    );
    (format!("{peak} · {length}"), colour)
}

/// Paints the rails, the sample scaled by the gain with its clipped part marked, the
/// fade's envelope and the dimmed cut-away ends.
fn paint_wave(
    painter: &egui::Painter,
    rect: Rect,
    wave: &hs_session::SampleWave,
    fx: &SampleFx,
    tint: Color32,
) {
    let fx = fx.normalized();
    painter.rect_filled(rect, t::CONTROL_RADIUS, t::INSET);
    let mid = rect.center().y;
    let half = rect.height() / 2.0 - 2.0;
    let y_of = |v: f32| mid - (v * RAIL).clamp(-1.0, 1.0) * half;
    painter.hline(rect.x_range(), mid, Stroke::new(1.0_f32, t::GRID));
    for rail in [1.0, -1.0] {
        painter.extend(Shape::dashed_line(
            &[
                pos2(rect.left(), y_of(rail)),
                pos2(rect.right(), y_of(rail)),
            ],
            Stroke::new(1.0_f32, t::EDGE_STRONG),
            4.0,
            3.0,
        ));
    }
    let duration = wave.duration_ms.max(1.0);
    let range = trim(&fx, duration);
    let n = wave.peaks.len();
    let columns = rect.width().max(1.0) as usize;
    let over = if fx.soft_clip { t::WARNING } else { t::ERROR };
    let x_of = |ms: f64| rect.left() + (ms / duration) as f32 * rect.width();
    for c in 0..columns {
        let (from, to) = (c as f64 / columns as f64, (c + 1) as f64 / columns as f64);
        let first = ((from * n as f64).floor() as usize).min(n.saturating_sub(1));
        let last = ((to * n as f64).ceil() as usize).clamp(first + 1, n.max(1));
        let Some((lo, hi)) = wave.peaks.get(first..last).map(|b| {
            b.iter()
                .fold((0.0f32, 0.0f32), |(lo, hi), &(l, h)| (lo.min(l), hi.max(h)))
        }) else {
            continue;
        };
        let ms = (from + to) / 2.0 * duration;
        let inside = ms >= range.0 && ms <= range.1;
        let gain = fx.gain
            * if inside {
                envelope(&fx, range, ms)
            } else {
                1.0
            };
        let (lo, hi) = (lo * gain, hi * gain);
        let x = rect.left() + c as f32 + 0.5;
        let (top, bottom) = (y_of(clip(&fx, hi)), y_of(clip(&fx, lo)));
        let colour = if inside {
            tint
        } else {
            tint.gamma_multiply(0.3)
        };
        painter.vline(
            x,
            top.min(mid - 0.5)..=bottom.max(mid + 0.5),
            Stroke::new(1.0_f32, colour),
        );
        if inside {
            if hi > 1.0 {
                painter.vline(x, y_of(hi)..=y_of(1.0), Stroke::new(1.0_f32, over));
            }
            if lo < -1.0 {
                painter.vline(x, y_of(-1.0)..=y_of(lo), Stroke::new(1.0_f32, over));
            }
        }
    }
    // The fade-out's envelope over the kept sound.
    let fade = f64::from(fx.fade_out_ms).min(range.1 - range.0);
    if fade > 0.0 {
        let steps = 24;
        let points: Vec<_> = (0..=steps)
            .map(|i| {
                let ms = range.1 - fade + fade * f64::from(i) / f64::from(steps);
                pos2(x_of(ms), y_of(envelope(&fx, range, ms)))
            })
            .collect();
        painter.add(Shape::line(
            points,
            Stroke::new(1.0_f32, t::TEXT.gamma_multiply(0.55)),
        ));
    }
    // The cut-away ends.
    let shade = Color32::from_black_alpha(120);
    if range.0 > 0.0 {
        painter.rect_filled(
            Rect::from_x_y_ranges(rect.left()..=x_of(range.0), rect.y_range()),
            0,
            shade,
        );
    }
    if range.1 < duration {
        painter.rect_filled(
            Rect::from_x_y_ranges(x_of(range.1)..=rect.right(), rect.y_range()),
            0,
            shade,
        );
    }
}

/// The row under the waveform: the ranking-criteria badges (a late impact, a short
/// file) and, at its right corner, Expand. Returns whether Expand was pressed.
fn footer(ui: &mut Ui, telemetry: &Telemetry, expandable: bool) -> bool {
    let late = telemetry.peak_ms > LATE_PEAK_MS;
    let short = telemetry.duration_ms < SHORT_MS;
    if !late && !short && !expandable {
        return false;
    }
    ui.horizontal(|ui| {
        if late {
            widgets::tag(ui, i18n::t("channel-fx-late-peak"), t::WARNING)
                .on_hover_text(i18n::t("channel-fx-late-peak-hint"));
        }
        if short {
            widgets::tag(ui, i18n::t("channel-fx-short"), t::WARNING)
                .on_hover_text(i18n::t("channel-fx-short-hint"));
        }
        expandable
            && ui
                .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    t::icon_button(ui, icons::ARROWS_OUT_SIMPLE, &i18n::t("channel-fx-expand"))
                        .clicked()
                })
                .inner
    })
    .inner
}

/// Gain (10–400 %), Normalize, Soft clip and Reset: always in view (D-203).
fn gain_row(ui: &mut Ui, edit: &mut FxEdit, telemetry: &Telemetry) {
    widgets::field(ui, &i18n::t("channel-fx-gain"), |ui| {
        let before = edit.fx;
        let mut pct = (edit.fx.gain * 100.0).round() as u32;
        widgets::fill_percent_slider(ui);
        let response = ui
            .add(
                Slider::new(&mut pct, 10..=400)
                    .logarithmic(true)
                    .update_while_editing(false)
                    .suffix("%"),
            )
            .on_hover_text(format!("{} dB", signed(db(pct as f32 / 100.0))));
        edit.fx.gain = pct as f32 / 100.0;
        edit.track(&response, before);
    });
    ui.horizontal_wrapped(|ui| {
        let normalize = ui.button((
            t::icon(icons::ARROWS_VERTICAL).size(13.0),
            i18n::t("channel-fx-normalize"),
        ));
        if widgets::describe(normalize, &i18n::t("channel-fx-normalize-hint"), "").clicked() {
            edit.fx.gain = normalized_gain(&edit.fx, telemetry.pre_clip_peak);
            edit.commit = true;
        }
        let soft = ui.checkbox(&mut edit.fx.soft_clip, i18n::t("channel-fx-soft-clip"));
        if widgets::describe(soft, &i18n::t("channel-fx-soft-clip-hint"), "").changed() {
            edit.commit = true;
        }
        if !edit.fx.is_default() {
            let reset = ui.button((
                t::icon(icons::ARROW_COUNTER_CLOCKWISE).size(13.0),
                i18n::t("channel-fx-reset"),
            ));
            if widgets::describe(reset, &i18n::t("channel-fx-reset-hint"), "").clicked() {
                edit.fx = SampleFx::default();
                edit.commit = true;
            }
        }
    });
}

/// Whether trim, fades or speed differ from the file as it is.
fn trims(fx: &SampleFx) -> bool {
    let fx = fx.normalized();
    let plain = SampleFx {
        gain: fx.gain,
        soft_clip: fx.soft_clip,
        ..SampleFx::default()
    };
    fx != plain
}

/// *Trim & speed* (D-203): closed while nothing is trimmed or sped up, and opened by
/// a handle drag or as soon as a value differs.
fn trim_section(ui: &mut Ui, channel: ChannelId, shape: &SampleShape, edit: &mut FxEdit) {
    let changed = trims(&edit.fx);
    let seen = Id::new(("sample-fx-trimmed", channel));
    let was = ui.data(|d| d.get_temp::<bool>(seen)).unwrap_or(changed);
    ui.data_mut(|d| d.insert_temp(seen, changed));
    let mut header = CollapsingHeader::new(i18n::t("channel-fx-trim-speed"))
        .id_salt(("sample-fx-trim", channel))
        .default_open(changed);
    if edit.handle || (changed && !was) {
        header = header.open(Some(true));
    }
    header.show(ui, |ui| trim_fields(ui, shape, edit));
}

/// A length in ms, typed or dragged.
fn ms(value: &mut u32, range: std::ops::RangeInclusive<u32>) -> DragValue<'_> {
    DragValue::new(value)
        .range(range)
        .suffix(" ms")
        .speed(0.5)
        .update_while_editing(false)
}

/// Start, End and Fade out in ms, the 2 ms fade-in, Speed and Keep pitch.
fn trim_fields(ui: &mut Ui, shape: &SampleShape, edit: &mut FxEdit) {
    let duration = shape.wave.duration_ms.max(1.0).round() as u32;
    let (start, end) = {
        let (s, e) = trim(&edit.fx.normalized(), f64::from(duration));
        (s as u32, e as u32)
    };
    widgets::field(ui, &i18n::t("channel-fx-start"), |ui| {
        let before = edit.fx;
        let mut value = start;
        let response = ui.add(ms(&mut value, 0..=end.saturating_sub(1)));
        if value != start {
            edit.fx.start_ms = value;
            edit.fx.fade_out_ms = edit.fx.fade_out_ms.min(end.saturating_sub(value));
        }
        edit.track(&response, before);
    });
    widgets::field(ui, &i18n::t("channel-fx-end"), |ui| {
        let before = edit.fx;
        let mut value = end;
        let response = ui.add(ms(&mut value, (start + 1).min(duration)..=duration));
        if value != end {
            edit.fx.end_ms = (value < duration).then_some(value);
            edit.fx.fade_out_ms = edit.fx.fade_out_ms.min(value.saturating_sub(start));
        }
        edit.track(&response, before);
    });
    widgets::field(ui, &i18n::t("channel-fx-fade"), |ui| {
        let before = edit.fx;
        let mut value = edit.fx.fade_out_ms.min(end - start);
        let response = ui.add(ms(&mut value, 0..=end - start));
        if value != before.fade_out_ms.min(end - start) {
            edit.fx.fade_out_ms = value;
        }
        edit.track(&response, before);
    });
    let click = ui.checkbox(&mut edit.fx.anti_click_in, i18n::t("channel-fx-anti-click"));
    if widgets::describe(click, &i18n::t("channel-fx-anti-click-hint"), "").changed() {
        edit.commit = true;
    }
    widgets::field(ui, &i18n::t("channel-fx-speed"), |ui| {
        let before = edit.fx;
        let mut speed = edit.fx.speed;
        let response = ui.add(
            DragValue::new(&mut speed)
                .range(sample_fx::SPEED_RANGE)
                .speed(0.005)
                .fixed_decimals(2)
                .suffix("×")
                .update_while_editing(false),
        );
        edit.fx.speed = (speed * 100.0).round() / 100.0;
        edit.track(&response, before);
        // Varispeed moves the pitch with the speed (D-203).
        if !edit.fx.keep_pitch && (edit.fx.speed - 1.0).abs() > 1e-4 {
            let semitones = 12.0 * edit.fx.speed.log2();
            ui.label(t::meta(
                format!(
                    "· {}",
                    i18n::tf("channel-fx-semitones", &[("st", signed(semitones).into())])
                ),
                t::MUTED,
            ));
        }
    });
    let pitch = ui.checkbox(&mut edit.fx.keep_pitch, i18n::t("channel-fx-keep-pitch"));
    if widgets::describe(pitch, &i18n::t("channel-fx-keep-pitch-hint"), "").changed() {
        edit.commit = true;
    }
}

/// The note on channels whose sound isn't a sample file: skin defaults and instruments.
pub(super) fn file_only_note(ui: &mut Ui) {
    widgets::help(ui, &i18n::t("channel-fx-file-only"));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wave(peaks: Vec<(f32, f32)>, duration_ms: f64) -> hs_session::SampleWave {
        hs_session::SampleWave {
            peaks,
            raw_peak: 0.0,
            raw_stats: Default::default(),
            duration_ms,
            sample_rate: 44_100,
        }
    }

    #[test]
    fn rounded_zero_has_no_sign() {
        for level in [-0.049, -0.0, 0.0, 0.049] {
            assert_eq!(signed(level), "0.0");
        }
        assert_eq!(signed(0.1), "+0.1");
        assert_eq!(signed(-0.1), "−0.1");
    }

    #[test]
    fn the_estimate_reads_gain_trim_and_speed_off_the_wave() {
        // 100 buckets over 100 ms: quiet, a 0.5 hit at 20 ms, then quieter.
        let peaks = (0..100)
            .map(|i| match i {
                20 => (-0.5, 0.5),
                i if i < 20 => (-0.05, 0.05),
                _ => (-0.2, 0.2),
            })
            .collect();
        let wave = wave(peaks, 100.0);
        let plain = estimate(&wave, &SampleFx::default());
        assert!((plain.pre_clip_peak - 0.5).abs() < 1e-6);
        assert!((plain.peak_ms - 20.0).abs() < 1e-6);
        assert_eq!(plain.duration_ms, 100.0);
        let shaped = SampleFx {
            gain: 3.0,
            start_ms: 15,
            end_ms: Some(65),
            speed: 2.0,
            ..SampleFx::default()
        };
        let t = estimate(&wave, &shaped);
        assert!((t.pre_clip_peak - 1.5).abs() < 1e-5 && t.clipped());
        assert!((t.duration_ms - 25.0).abs() < 1e-9);
        // Clipped to 1.0, half of it is 0.5: the 0.2 tail times 3 reaches it first
        // only after the hit, so the impact is still the hit, 5 ms in at double speed.
        assert!((t.peak_ms - 2.5).abs() < 1e-9, "{}", t.peak_ms);
    }

    #[test]
    fn normalize_brings_the_peak_to_full_scale_without_passing_it() {
        let fx = SampleFx::default();
        assert_eq!(normalized_gain(&fx, 0.5), 2.0);
        assert_eq!(normalized_gain(&fx, 0.3), 3.33);
        assert_eq!(normalized_gain(&fx, 0.01), 4.0);
        assert_eq!(normalized_gain(&fx, 0.0), 1.0);
        let loud = SampleFx {
            gain: 2.0,
            ..SampleFx::default()
        };
        assert_eq!(normalized_gain(&loud, 4.0), 0.5);
    }

    #[test]
    fn soft_clip_matches_the_dsp_curve() {
        assert_eq!(soft_clip(0.5), 0.5);
        assert!((soft_clip(1.0) - 0.9404).abs() < 1e-3);
        assert!(soft_clip(3.0) <= 1.0 && soft_clip(3.0) > 0.99);
        assert_eq!(soft_clip(-0.75), -0.75);
    }
}
