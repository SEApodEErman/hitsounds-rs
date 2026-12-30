//! Clipped timeline drawing. Expensive projection and waveform preparation are
//! performed before the frame, and only visible rows, buckets, and hits are drawn.

use crate::editor::{
    render_data::{IssueKind, Lane, Objects},
    ruler::{self, Ticks},
    timeline::{Canvas, Geometry, Timeline, Tool, Viewport, VolumeBubble, bubble_place, curve},
    timeline_rows::Slot,
};
use crate::{i18n, shortcuts, theme as t, worker::ProjectView};
use eframe::egui::{
    self, Align2, Color32, FontId, Id, LayerId, Mesh, Order, Painter, Pos2, Rect, Shape, Stroke,
    StrokeKind, Ui, pos2, vec2,
};
use hs_core::{Curve, EdgeKind, HitKind, Ms, Target, VolumeEnvelope};

/// One visible snap step, gathered once per frame for the ruler, the grid and the pads.
struct Step {
    x: f32,
    time: f64,
    alternate: bool,
}

pub fn timeline(ui: &Ui, state: &Timeline, canvas: &Canvas<'_>, hover: Option<Pos2>) {
    let g = canvas.geometry;
    let view = canvas.view;
    let painter = ui.painter().with_clip_rect(g.plot);
    painter.rect_filled(g.plot, 0, t::BASE);
    painter.rect_filled(g.ruler, 0, t::CHROME);
    painter.rect_filled(g.wave, 0, t::STAGE);
    painter.rect_filled(g.volume, 0, t::STAGE);
    painter.rect_filled(g.objects, 0, t::CHROME);

    let from = state.viewport.time(g.plot, g.plot.left());
    let until = state.viewport.time(g.plot, g.plot.right());
    let rows = g.rows(state.scroll);
    let lanes = painter.with_clip_rect(g.lanes);
    for &row in &rows {
        let channel = &view.project.channels[row];
        let area = g.row(row, state.scroll);
        // D-175: the whole row leans toward the channel's colour.
        let selected = Some(channel.id) == state.channel;
        let under = if selected { t::SURFACE } else { t::BASE };
        let fill = t::row_tint(
            under,
            t::channel_color(&channel.color),
            selected,
            channel.muted,
        );
        lanes.rect_filled(area, 0, fill);
        lanes.hline(
            area.x_range(),
            area.bottom() - t::HAIRLINE,
            t::stroke(t::GRID),
        );
    }
    for slot in g.slots(state.scroll) {
        if let Slot::Group(id) = slot.slot {
            group_lane(
                &lanes,
                g.place(*slot, state.scroll),
                state,
                view,
                id,
                (from, until),
            );
        }
    }
    let steps = ruler(&painter, g, state, view, from, until);
    pads(&lanes, g, state, view, &steps, &rows);
    clip_bands(&lanes, g, state, view);
    if state.options.show_wave {
        waveform(&painter, g, state.viewport, view, from, until);
    } else {
        painter.with_clip_rect(g.wave).text(
            pos2(g.plot.left() + t::SPACE, g.wave.center().y),
            Align2::LEFT_CENTER,
            i18n::t("lane-waveform-hidden"),
            FontId::proportional(t::META_SIZE),
            t::DIM,
        );
    }
    let accent = if view.layer.file.is_some() {
        t::DIFFICULTY
    } else {
        t::ACCENT
    };
    // D-179: a channel's level curve on the lane is drawn in the channel's colour.
    let lane_accent = state
        .level
        .and_then(|id| view.project.channel(id))
        .map_or(accent, |c| t::channel_color(&c.color));
    volume(
        &painter,
        g,
        state.viewport,
        state.draft().unwrap_or_else(|| curve(view, state.level)),
        (from, until),
        lane_accent,
        VolumeLane {
            lit: state.lit_segment(canvas, hover),
            plain_click_adds: state.options.plain_click_adds,
        },
    );
    if let Some(bubble) = state.volume_bubble(canvas, hover) {
        volume_bubble(ui, g, bubble, lane_accent);
    }
    if let Some(objects) = &view.layer.objects {
        object_lane(&painter, g, state, objects, (from, until), LaneLook::Edit);
    } else if g.objects.height() > 0.0 {
        guide_lane(&painter, g, state, canvas, (from, until), hover);
    }
    for strip in [g.ruler, g.wave, g.volume, g.objects] {
        if strip.height() > 0.0 {
            painter.hline(
                strip.x_range(),
                strip.bottom() - t::HAIRLINE,
                t::stroke(t::EDGE),
            );
        }
    }
    let hovered = hover.and_then(|point| state.hovered_hit(canvas, point));
    for &row in &rows {
        if view.project.channels[row].is_instrument() {
            note_row(&lanes, g, state, canvas, row, (from, until), hovered);
        } else {
            hit_row(&lanes, g, state, canvas, row, (from, until), hovered);
        }
    }
    let width = |time: Ms| state.pad_width(view, f64::from(time)).unwrap_or(MARK_WIDTH);
    in_place(&lanes, g, state, view, &width);
    if let Some(point) = hover
        && let Some((row, time)) = state.ghost(view, g, point)
    {
        let area = g.row(row, state.scroll);
        let pos = pos2(state.viewport.x(g.plot, f64::from(time)), area.center().y);
        let color = t::channel_color(&view.project.channels[row].color);
        hit(
            &lanes,
            pos,
            vec2(width(time), pad_height(area)),
            color.gamma_multiply(0.55),
            Look::Outline,
            0.0,
        );
    }
    if let Some((row, times)) = state.painting() {
        let color = t::channel_color(&view.project.channels[row].color);
        let area = g.row(row, state.scroll);
        let y = area.center().y;
        for &time in times {
            let x = state.viewport.x(g.plot, f64::from(time));
            if g.plot.x_range().contains(x) {
                hit(
                    &lanes,
                    pos2(x, y),
                    vec2(width(time), pad_height(area)),
                    color.gamma_multiply(0.7),
                    Look::Solid,
                    0.0,
                );
            }
        }
    }
    if let Some((delta, rows)) = state.move_delta() {
        for (id, time) in state.moved(view, delta, rows) {
            let x = state.viewport.x(g.plot, f64::from(time));
            if !g.plot.x_range().contains(x) {
                continue;
            }
            let row = view.layer.rows[&id];
            let rect = g.row(row, state.scroll);
            if !rect.intersects(g.lanes) {
                continue;
            }
            hit(
                &lanes,
                pos2(x, rect.center().y),
                vec2(width(time), pad_height(rect)),
                t::ACCENT,
                Look::Selected,
                0.0,
            );
        }
    }
    if let Some(rect) = state.marquee() {
        lanes.rect(
            rect,
            2,
            t::ACCENT.gamma_multiply(0.13),
            t::stroke(t::ACCENT),
            StrokeKind::Inside,
        );
    }
    // D-155: an empty timeline gets an interactive card, drawn by `Timeline::show`.
    if !view.project.channels.is_empty() && view.layer.lanes.iter().all(|lane| lane.hits.is_empty())
    {
        notice(&lanes, g, &i18n::t("lane-no-hits"));
    }
    let x = state.viewport.x(g.plot, canvas.clock.position_ms);
    if g.plot.x_range().contains(x) {
        painter.vline(x, g.plot.top()..=g.lanes.bottom(), t::stroke(accent));
        painter.add(Shape::convex_polygon(
            vec![
                pos2(x - 5.0, g.plot.top()),
                pos2(x + 5.0, g.plot.top()),
                pos2(x, g.plot.top() + t::GAP),
            ],
            accent,
            Stroke::NONE,
        ));
    }
}

/// D-206: a faint band in each clip's pattern colour behind the Base lanes it lays, so
/// the hits it owns read as one block, under the hit glyphs and their marks.
fn clip_bands(painter: &Painter, g: Geometry, state: &Timeline, view: &ProjectView) {
    if view.layer.file.is_some() || !state.options.show_clips {
        return;
    }
    for clip in &view.project.clips {
        let left = state.viewport.x(g.plot, f64::from(clip.start));
        let right = state.viewport.x(g.plot, f64::from(clip.end));
        if right < g.plot.left() || left > g.plot.right() {
            continue;
        }
        let band = Rect::from_min_max(pos2(left, g.lanes.top()), pos2(right, g.lanes.bottom()));
        let colour = crate::editor::clips::pattern_color(clip.pattern);
        painter.rect_filled(band, 0, colour.gamma_multiply(0.05));
        painter.vline(
            left,
            g.lanes.y_range(),
            Stroke::new(1.0_f32, colour.gamma_multiply(0.22)),
        );
    }
}

/// D-206: Edit in place spotlights a clip's first repeat on the Base lanes: the rest is
/// dimmed, the span is framed in the pattern's colour, and steps past the clip's end,
/// which it never lays, show as ghosts.
fn in_place(
    painter: &Painter,
    g: Geometry,
    state: &Timeline,
    view: &ProjectView,
    width: &dyn Fn(Ms) -> f32,
) {
    let Some(clip) = state.clips.in_place.and_then(|id| view.project.clip(id)) else {
        return;
    };
    let Some((from, until)) = crate::editor::clips::in_place_span(view, clip) else {
        return;
    };
    let left = state.viewport.x(g.plot, from);
    let right = state.viewport.x(g.plot, until);
    let shade = t::INSET.gamma_multiply(0.6);
    for (a, b) in [(g.lanes.left(), left), (right, g.lanes.right())] {
        if b > a {
            painter.rect_filled(
                Rect::from_min_max(pos2(a, g.lanes.top()), pos2(b, g.lanes.bottom())),
                0,
                shade,
            );
        }
    }
    let colour = crate::editor::clips::pattern_color(clip.pattern);
    painter.rect_stroke(
        Rect::from_min_max(pos2(left, g.lanes.top()), pos2(right, g.lanes.bottom())).shrink(1.0),
        2,
        Stroke::new(2.0_f32, colour),
        StrokeKind::Inside,
    );
    for (channel, time) in crate::editor::clips::ghost_steps(view, clip) {
        let Some(&row) = view.layer.rows.get(&channel) else {
            continue;
        };
        let area = g.row(row, state.scroll);
        let x = state.viewport.x(g.plot, time);
        if !area.intersects(g.lanes) || !g.plot.x_range().contains(x) {
            continue;
        }
        let at = time.max(0.0).floor() as Ms;
        hit(
            painter,
            pos2(x, area.center().y),
            vec2(width(at), pad_height(area)),
            colour.gamma_multiply(0.45),
            Look::Outline,
            0.0,
        );
    }
}

/// A group's header band across the lanes (D-177). Folded, it keeps a quiet summary of
/// its members' hits, one tick each in the member's colour, so the song's shape stays
/// visible; the ticks are not editable.
fn group_lane(
    painter: &Painter,
    area: Rect,
    state: &Timeline,
    view: &ProjectView,
    id: hs_core::GroupId,
    (from, until): (f64, f64),
) {
    painter.rect_filled(area, 0, t::CHROME);
    painter.hline(area.x_range(), area.top(), t::stroke(t::EDGE));
    painter.hline(
        area.x_range(),
        area.bottom() - t::HAIRLINE,
        t::stroke(t::GRID),
    );
    if !view.project.group(id).is_some_and(|g| g.folded) {
        return;
    }
    let mut mesh = Mesh::default();
    let height = (area.height() - t::PAD_INSET * 4.0).max(4.0);
    let any_solo = view.project.channels.iter().any(|c| c.solo);
    for row in view.project.group_run(id) {
        let (Some(channel), Some(lane)) =
            (view.project.channels.get(row), view.layer.lanes.get(row))
        else {
            continue;
        };
        // D-187: a member that isn't heard has faint ticks.
        let heard = !channel.muted && (!any_solo || channel.solo);
        let color = t::channel_color(&channel.color).gamma_multiply(if heard { 0.7 } else { 0.22 });
        let mut last_x = f32::NEG_INFINITY;
        for &time in &lane.hits[ruler::visible(&lane.hits, from, until, |t| *t)] {
            let x = state.viewport.x(area, f64::from(time));
            if x - last_x < 2.0 {
                continue;
            }
            last_x = x;
            mesh.add_colored_rect(
                Rect::from_center_size(pos2(x, area.center().y), vec2(1.5, height)),
                color,
            );
        }
    }
    if !mesh.is_empty() {
        painter.add(Shape::mesh(mesh));
    }
}

fn notice(painter: &Painter, g: Geometry, text: &str) {
    let galley = painter.layout_no_wrap(text.into(), FontId::proportional(t::BODY_SIZE), t::MUTED);
    let center = pos2(g.lanes.center().x, g.lanes.top() + 64.0);
    let rect = Rect::from_center_size(center, galley.size() + vec2(24.0, 14.0));
    painter.rect(
        rect,
        t::CARD_RADIUS,
        t::SURFACE,
        t::stroke(t::EDGE),
        StrokeKind::Inside,
    );
    painter.galley(rect.min + vec2(12.0, 7.0), galley, t::MUTED);
}

fn ruler(
    painter: &Painter,
    g: Geometry,
    state: &Timeline,
    view: &ProjectView,
    from: f64,
    until: f64,
) -> Vec<Step> {
    // Under the ticks and labels, so they stay readable over it.
    kiai_tint(painter, g, state, view, from, until);
    let mut steps = Vec::new();
    let mut last_label_x = f32::NEG_INFINITY;
    let padded = state.pad_width(view, from).is_some();
    let tempos = tempo_labels(view, from, until);
    view.layer
        .grid
        .colored_ticks(from, until, state.viewport.scale, state.divisor, |tick| {
            let x = state.viewport.x(g.plot, tick.time);
            let (length, ruler_alpha) = if tick.bar.is_some() {
                (g.ruler.height() - 2.0, 0.65)
            } else if tick.beat {
                (10.0, 0.44)
            } else {
                (5.0, 0.78)
            };
            painter.vline(
                x,
                (g.ruler.bottom() - length)..=g.ruler.bottom(),
                t::stroke(tick.color.gamma_multiply(ruler_alpha)),
            );
            // The pads already show every step, so the lanes keep only bar and beat lines.
            let line = if tick.bar.is_some() {
                Some(t::EDGE_STRONG.gamma_multiply(0.75))
            } else if tick.beat {
                Some(t::EDGE.gamma_multiply(0.7))
            } else if padded {
                None
            } else {
                Some(tick.color.gamma_multiply(0.07))
            };
            if let Some(color) = line {
                let top = if tick.every && padded && tick.bar.is_none() {
                    // Between pads the beat line would cut through a pad: keep it above the lanes.
                    g.ruler.bottom()..=g.lanes.top()
                } else {
                    g.ruler.bottom()..=g.lanes.bottom()
                };
                painter.vline(x, top, t::stroke(color));
            }
            if let Some(bar) = tick.bar
                && x - last_label_x >= 31.0
            {
                let number = painter.layout_no_wrap(
                    bar.to_string(),
                    FontId::monospace(t::META_SIZE),
                    t::MUTED,
                );
                let at = pos2(x + t::SMALL, g.ruler.top() + 2.0);
                let number_right = at.x + number.size().x;
                let center = at.y + number.size().y / 2.0;
                painter.galley(at, number, t::MUTED);
                last_label_x = x;
                // D-159: a red line starts a bar, so its tempo follows the bar number on
                // the same line, and only when it fits before the next bar's tick.
                if let Some(tempo) = tempos
                    .iter()
                    .find(|tempo| (tempo.time - tick.time).abs() < 0.5)
                {
                    let text = painter.layout_no_wrap(
                        tempo.text.clone(),
                        FontId::proportional(t::META_SIZE - 1.0),
                        t::DIM,
                    );
                    let left = number_right + t::SMALL;
                    let bar_end = state.viewport.x(g.plot, tick.time + tempo.bar_ms);
                    if left + text.size().x + t::SMALL <= bar_end {
                        let top = center - text.size().y / 2.0;
                        painter.galley(pos2(left, top), text, t::DIM);
                    }
                }
            }
            if tick.every {
                steps.push(Step {
                    x,
                    time: tick.time,
                    alternate: tick.alternate,
                });
            }
        });
    bookmark_ticks(painter, g, state, view, from, until);
    steps
}

/// Kiai time on the ruler (D-159): a warm tint over the ruler's whole height, with a
/// firmer line along its foot, so a Kiai section reads at a glance. The ruler draws its
/// ticks and labels over it.
fn kiai_tint(
    painter: &Painter,
    g: Geometry,
    state: &Timeline,
    view: &ProjectView,
    from: f64,
    until: f64,
) {
    let x = |time: f64| state.viewport.x(g.plot, time);
    let (_, kiai_ranges) = state.cues(view);
    for &(start, end) in kiai_ranges {
        let end = kiai_end(view, end);
        if f64::from(start) > until || end < from {
            continue;
        }
        let (left, right) = (
            x(f64::from(start)).max(g.plot.left()),
            x(end).min(g.plot.right()),
        );
        if right > left {
            painter.rect_filled(
                Rect::from_x_y_ranges(left..=right, g.ruler.y_range()),
                0,
                t::WARNING.gamma_multiply(0.13),
            );
            painter.rect_filled(
                Rect::from_min_max(
                    pos2(left, g.ruler.bottom() - 2.0),
                    pos2(right, g.ruler.bottom()),
                ),
                0,
                t::WARNING.gamma_multiply(0.6),
            );
        }
    }
}

/// Where a Kiai range ends: an open one runs to the song's end (D-159). The ruler and
/// the song overview (D-172) share it.
pub(in crate::editor) fn kiai_end(view: &ProjectView, end: Ms) -> f64 {
    if end == Ms::MAX {
        view.length_ms
    } else {
        f64::from(end)
    }
}

/// Editor bookmarks as blue ticks along the ruler's top (D-159). The tempo labels are
/// drawn with the bar numbers in [`ruler`].
fn bookmark_ticks(
    painter: &Painter,
    g: Geometry,
    state: &Timeline,
    view: &ProjectView,
    from: f64,
    until: f64,
) {
    let x = |time: f64| state.viewport.x(g.plot, time);
    let (marks, _) = state.cues(view);
    for i in ruler::visible(marks, from, until, |mark| *mark) {
        let at = x(f64::from(marks[i]));
        painter.vline(
            at,
            g.ruler.top()..=(g.ruler.top() + 7.0),
            Stroke::new(2.0_f32, t::BOOKMARK),
        );
    }
}

/// A red line's tempo for the ruler: where it starts, how long its bar is, and its label.
pub(in crate::editor) struct TempoLabel {
    pub(in crate::editor) time: f64,
    pub(in crate::editor) bar_ms: f64,
    pub(in crate::editor) text: String,
}

/// The tempo labels for the red lines in `from..=until` that change the tempo, so a
/// resnap that repeats `174 BPM` says it once (D-159). The red lines are in time order,
/// so a binary search finds the first visible one.
pub(in crate::editor) fn tempo_labels(
    view: &ProjectView,
    from: f64,
    until: f64,
) -> Vec<TempoLabel> {
    let lines = view.layer.grid.redlines();
    let first = lines.partition_point(|line| line.time < from);
    let bpm = |beat_length: f64| 60_000.0 / beat_length;
    let mut previous = first
        .checked_sub(1)
        .map(|before| bpm(lines[before].beat_length));
    let mut labels = Vec::new();
    for line in lines[first..].iter().take_while(|line| line.time <= until) {
        let tempo = bpm(line.beat_length);
        if previous.is_none_or(|before| (before - tempo).abs() > 0.01) {
            let tempo = (tempo * 10.0).round() / 10.0;
            labels.push(TempoLabel {
                time: line.time,
                bar_ms: line.beat_length * f64::from(line.meter),
                text: if tempo.fract() == 0.0 {
                    format!("{tempo:.0} BPM")
                } else {
                    format!("{tempo:.1} BPM")
                },
            });
        }
        previous = Some(tempo);
    }
    labels
}

/// The unlit step pads of the channel rack: one per snap step, shaded by beat (D-61).
fn pads(
    painter: &Painter,
    g: Geometry,
    state: &Timeline,
    view: &ProjectView,
    steps: &[Step],
    rows: &[usize],
) {
    let mut mesh = Mesh::default();
    for step in steps {
        let Some(width) = state.pad_width(view, step.time) else {
            continue;
        };
        let pad = if step.alternate { t::PAD_ALT } else { t::PAD };
        // An instrument lane has no steps to light: its notes are drawn by pitch.
        for &row in rows
            .iter()
            .filter(|&&row| !view.project.channels[row].is_instrument())
        {
            let channel = &view.project.channels[row];
            let selected = Some(channel.id) == state.channel;
            // D-175: unlit pads carry the row's tint too, or it would hide under them.
            let color = t::row_tint(
                pad,
                t::channel_color(&channel.color),
                selected,
                channel.muted,
            );
            let area = g.row(row, state.scroll);
            mesh.add_colored_rect(
                Rect::from_center_size(
                    pos2(step.x, area.center().y),
                    vec2(width, pad_height(area)),
                ),
                color,
            );
        }
    }
    if !mesh.is_empty() {
        painter.add(Shape::mesh(mesh));
    }
}

fn waveform(
    painter: &Painter,
    g: Geometry,
    viewport: Viewport,
    view: &ProjectView,
    from: f64,
    until: f64,
) {
    let wave = painter.with_clip_rect(g.wave);
    let y = g.wave.center().y;
    wave.hline(g.wave.x_range(), y, t::stroke(t::GRID));
    let Some((bucket, pairs)) = view.waveform.at_scale(1.0 / viewport.scale) else {
        wave.text(
            g.wave.center(),
            Align2::CENTER_CENTER,
            i18n::t("lane-no-waveform"),
            FontId::proportional(t::META_SIZE),
            t::DIM,
        );
        return;
    };
    if !bucket.is_finite() || bucket <= 0.0 || until < 0.0 {
        return;
    }
    let start = (from.max(0.0) / bucket).floor() as usize;
    let end = ((until / bucket).ceil() as usize + 1).min(pairs.len());
    let amplitude = (g.wave.height() * 0.46) / f32::from(i8::MAX);
    let width = (viewport.scale * bucket).clamp(1.0, 2.0) as f32;
    let mut mesh = Mesh::default();
    // Neutral, so the accent stays on the Hit volume curve below it (D-92).
    let color = t::WAVE;
    for (i, &[lo, hi]) in pairs.iter().enumerate().take(end).skip(start) {
        let x = viewport.x(g.plot, i as f64 * bucket);
        let top = y - f32::from(hi) * amplitude;
        let bottom = (y - f32::from(lo) * amplitude).max(top + t::HAIRLINE);
        mesh.add_colored_rect(
            Rect::from_min_max(pos2(x, top), pos2(x + width, bottom)),
            color,
        );
    }
    wave.add(Shape::mesh(mesh));
}

/// What the Hit volume lane shows besides the curve (D-123).
struct VolumeLane {
    /// The segment under the pointer, by the point it starts at.
    lit: Option<usize>,
    /// A plain click adds a point, so the empty-curve hint says so.
    plain_click_adds: bool,
}

fn volume(
    painter: &Painter,
    g: Geometry,
    viewport: Viewport,
    envelope: &VolumeEnvelope,
    (from, until): (f64, f64),
    color: Color32,
    lane: VolumeLane,
) {
    // D-92: the lane must not read as part of the waveform above it. It gets its own
    // tinted ground and edge, a filled band under a bold curve, and scale labels, so
    // even the flat 100 % curve of a new project is plainly a control.
    let p = painter.with_clip_rect(g.volume);
    p.rect_filled(g.volume, 0, color.gamma_multiply(0.04));
    p.hline(
        g.volume.x_range(),
        g.volume.top() + 0.5,
        Stroke::new(1.0_f32, color.gamma_multiply(0.45)),
    );
    let y = |value: f64| g.volume_y(value);
    let point = |time: f64, value: f64| pos2(viewport.x(g.plot, time), y(value));
    for value in [50.0, 100.0] {
        p.hline(g.volume.x_range(), y(value), t::stroke(t::GRID));
    }
    let floor = g.volume.bottom();
    let fill = color.gamma_multiply(0.16);
    let area_slot = p.add(Shape::Noop);
    let mut area = Mesh::default();
    // D-123: the segment under the pointer is lit, since a right-click switches it.
    let lit = Stroke::new(3.5_f32, t::TEXT);
    let mut segment = |a: Pos2, b: Pos2, starts: Option<usize>| {
        let base = area.vertices.len() as u32;
        for corner in [a, b, pos2(b.x, floor), pos2(a.x, floor)] {
            area.colored_vertex(corner, fill);
        }
        area.add_triangle(base, base + 1, base + 2);
        area.add_triangle(base, base + 2, base + 3);
        let stroke = if starts.is_some() && starts == lane.lit {
            lit
        } else {
            Stroke::new(2.0_f32, color)
        };
        p.line_segment([a, b], stroke);
    };
    let points = &envelope.points;
    let visible = ruler::visible(points, from, until, |point| point.time);
    let mut last = point(from, envelope.at(from));
    // The point the segment being drawn starts at, if any.
    let mut starts = points
        .partition_point(|p| f64::from(p.time) <= from)
        .checked_sub(1);
    let mut nodes = Vec::new();
    for i in visible {
        let node = points[i];
        let at = point(f64::from(node.time), f64::from(node.volume));
        if i > 0 && points[i - 1].curve == Curve::Step {
            let corner = pos2(at.x, last.y);
            segment(last, corner, starts);
            segment(corner, at, starts);
        } else {
            segment(last, at, starts);
        }
        nodes.push(at);
        last = at;
        starts = Some(i);
    }
    segment(last, point(until, envelope.at(until)), starts);
    p.set(area_slot, Shape::mesh(area));
    for at in nodes {
        p.circle(at, 4.0, t::STAGE, Stroke::new(2.0_f32, color));
    }
    let label = |value: f64, text: &str| {
        p.text(
            pos2(g.plot.right() - t::GAP, y(value) + 1.0),
            Align2::RIGHT_TOP,
            text,
            FontId::monospace(t::META_SIZE - 1.0),
            t::DIM,
        );
    };
    label(100.0, "100%");
    label(50.0, "50%");
    if envelope.points.is_empty() {
        // A new project's curve: say what it is and how to change it.
        p.text(
            pos2(g.plot.left() + t::SPACE, (y(100.0) + floor) / 2.0),
            Align2::LEFT_CENTER,
            if lane.plain_click_adds {
                i18n::t("lane-volume-empty-click")
            } else {
                shortcuts::t("lane-volume-empty-ctrl-click")
            },
            FontId::proportional(t::META_SIZE),
            t::TEXT.gamma_multiply(0.8),
        );
    }
}

/// The value under the pointer in the Hit volume lane, shown where the eye already is
/// (D-93): the hovered or dragged point is lit, or a dot marks the curve under the
/// pointer, and a bubble above it gives the percent and the time.
fn volume_bubble(ui: &Ui, g: Geometry, bubble: VolumeBubble, color: Color32) {
    let lane = ui.painter().with_clip_rect(g.volume);
    if bubble.point {
        lane.circle(bubble.at, 5.5, color, Stroke::new(1.5_f32, t::TEXT));
    } else {
        lane.vline(
            bubble.at.x,
            g.volume.y_range(),
            Stroke::new(1.0_f32, color.gamma_multiply(0.35)),
        );
        lane.circle(bubble.at, 3.5, color, Stroke::new(1.5_f32, t::STAGE));
    }
    let p = ui
        .ctx()
        .layer_painter(LayerId::new(
            Order::Tooltip,
            Id::new("timeline-volume-bubble"),
        ))
        .with_clip_rect(g.plot);
    let value = p.layout_no_wrap(
        format!("{:.0}%", bubble.volume),
        FontId::monospace(t::META_SIZE + 1.0),
        t::TEXT,
    );
    let time = p.layout_no_wrap(
        ruler::timecode(bubble.time),
        FontId::monospace(t::META_SIZE - 1.0),
        t::DIM,
    );
    let pad = vec2(6.0, 3.0);
    let gap = 6.0;
    let inner = vec2(
        value.size().x + gap + time.size().x,
        value.size().y.max(time.size().y),
    );
    let size = inner + pad * 2.0;
    let (pivot, anchor) = bubble_place(g, bubble.at, size.y);
    let mut rect = pivot.anchor_size(anchor, size);
    // Keep it whole at the plot's edges.
    let shift = (g.plot.left() + 2.0 - rect.left()).max(0.0)
        + (g.plot.right() - 2.0 - rect.right()).min(0.0);
    rect = rect.translate(vec2(shift, 0.0));
    p.rect(
        rect,
        t::SMALL,
        t::RAISED,
        Stroke::new(1.0_f32, color.gamma_multiply(0.6)),
        StrokeKind::Inside,
    );
    let left = rect.left() + pad.x;
    let middle = rect.center().y;
    p.galley(
        pos2(left, middle - value.size().y / 2.0),
        value.clone(),
        t::TEXT,
    );
    p.galley(
        pos2(left + value.size().x + gap, middle - time.size().y / 2.0),
        time,
        t::DIM,
    );
}

pub fn hit_color(kind: HitKind) -> Color32 {
    match kind {
        HitKind::Matched => t::MATCHED,
        HitKind::Fallback => t::FALLBACK,
        HitKind::Muted => t::MUTED_HIT,
        HitKind::Empty => t::EMPTY_HIT,
    }
}

pub fn issue_color(kind: IssueKind) -> Color32 {
    match kind {
        IssueKind::Empty => t::EMPTY_HIT,
        IssueKind::Fallback => t::FALLBACK,
        IssueKind::Orphaned => t::ORPHAN_HIT,
        IssueKind::Tick => t::TICK_HIT,
        IssueKind::MissingKey => t::WARNING,
        IssueKind::CutShort => t::ERROR,
        // D-134: amber, as the rack row and the lane mark show it.
        IssueKind::SetsMerged => t::WARNING,
    }
}

/// Unit vertices for a flat-sided octagon, used to batch crowded object nodes into a
/// single `Mesh` without invoking egui's circle tessellator hundreds of times per frame.
const OCT_DIRS: [(f32, f32); 8] = [
    (0.923_879_5, 0.382_683_43),
    (0.382_683_43, 0.923_879_5),
    (-0.382_683_43, 0.923_879_5),
    (-0.923_879_5, 0.382_683_43),
    (-0.923_879_5, -0.382_683_43),
    (-0.382_683_43, -0.923_879_5),
    (0.382_683_43, -0.923_879_5),
    (0.923_879_5, -0.382_683_43),
];

fn add_oct(mesh: &mut Mesh, center: Pos2, radius: f32, color: Color32) {
    let base = mesh.vertices.len() as u32;
    for &(dx, dy) in &OCT_DIRS {
        mesh.colored_vertex(pos2(center.x + dx * radius, center.y + dy * radius), color);
    }
    for i in 1..7u32 {
        mesh.add_triangle(base, base + i, base + i + 1);
    }
}

/// The Base layer's read-only Guide strip (D-154, D-162): the reference difficulty's objects
/// drawn as the difficulty Objects lane draws them (circles, slider bodies, repeats,
/// ticks, combo numbers), so breaks and rhythm read at a glance. It stays neutral grey so
/// Base never looks like a difficulty layer (orchid), and a node with a Base hit within
/// 5 ms is brighter than one without.
fn guide_lane(
    painter: &Painter,
    g: Geometry,
    state: &Timeline,
    canvas: &Canvas<'_>,
    span: (f64, f64),
    hover: Option<Pos2>,
) {
    let Some((_, objects)) = state.resolved_guide(canvas.view) else {
        painter.with_clip_rect(g.objects).text(
            pos2(g.plot.left() + t::SPACE, g.objects.center().y),
            Align2::LEFT_CENTER,
            i18n::t("lane-guide-off"),
            FontId::proportional(t::META_SIZE),
            t::DIM,
        );
        return;
    };
    let lit = hover
        .and_then(|point| state.guide_tick_at(canvas, point))
        .map(|(_, edge)| edge.time);
    let look = LaneLook::Guide {
        lit,
        lanes: &canvas.view.layer.lanes,
    };
    object_lane(painter, g, state, objects, span, look);
}

/// How [`object_lane`] draws its objects.
#[derive(Clone, Copy)]
enum LaneLook<'a> {
    /// A difficulty layer's own objects: projection colours, selection, overrides (D-147).
    Edit,
    /// The Base layer's read-only Guide (D-154): neutral greys, no selection, `lit` is
    /// the hovered object's time, and `lanes` are Base's hits.
    Guide { lit: Option<Ms>, lanes: &'a [Lane] },
}

impl LaneLook<'_> {
    fn editable(self) -> bool {
        matches!(self, Self::Edit)
    }
}

/// osu!-editor-style object timeline (D-147): filled slider body capsules connecting
/// head → repeats → tail, round nodes with osu! combo numbers inside circles/slider
/// heads, and, on difficulty layers, projection state on the outer ring colour. The Base
/// layer's Guide draws through here too, read-only (D-154).
fn object_lane(
    painter: &Painter,
    g: Geometry,
    state: &Timeline,
    objects: &Objects,
    (from, until): (f64, f64),
    look: LaneLook<'_>,
) {
    let editable = look.editable();
    let p = painter.with_clip_rect(g.objects);
    slider_bodies(&p, g, state, objects, (from, until), editable);
    object_nodes(&p, g, state, objects, (from, until), look);

    // The box that selects several slider bodies (D-148).
    if editable && let Some(rect) = state.object_box() {
        p.rect(
            rect,
            2,
            t::DIFFICULTY.gamma_multiply(0.18),
            Stroke::new(1.0_f32, t::DIFFICULTY),
            StrokeKind::Inside,
        );
    }
}

/// The bodies, under the ticks and nodes. Zoomed out, small ones share one mesh, to avoid
/// tessellating hundreds of rounded rectangles per frame (D-55, D-147).
fn slider_bodies(
    p: &Painter,
    g: Geometry,
    state: &Timeline,
    objects: &Objects,
    (from, until): (f64, f64),
    editable: bool,
) {
    let y = g.objects.center().y;
    let x = |ms| state.viewport.x(g.plot, f64::from(ms));
    let dense_view = state.viewport.scale < 0.045;
    let body_slot = p.add(Shape::Noop);
    let mut body_mesh = Mesh::default();
    let capsule_half = 8.5_f32;
    let first_slider = objects
        .sliders
        .partition_point(|s| f64::from(s.start) < from - f64::from(objects.max_slider_len));
    let mut last_body_end = f32::NEG_INFINITY;
    for (offset, span) in objects.sliders[first_slider..].iter().enumerate() {
        if f64::from(span.start) > until {
            break;
        }
        if f64::from(span.end) < from {
            continue;
        }
        let x0 = x(span.start);
        let x1 = x(span.end);
        let selected = editable && state.slider_bodies.contains(&span.start);
        let drop_hot = editable && state.drop_slider == Some(span.start);
        let visual = objects.slider_visuals.get(first_slider + offset);
        let has_override = visual.is_some_and(|v| v.has_override);
        let has_custom = visual.is_some_and(|v| v.has_custom);
        let is_silent = visual.is_some_and(|v| v.is_silent);
        let has_whistle = visual.is_some_and(|v| v.has_whistle);
        let body_label = visual.and_then(|v| v.label.as_deref());

        let fill = if drop_hot {
            t::ACCENT_SURFACE
        } else if selected {
            t::DIFFICULTY.gamma_multiply(0.36)
        } else if has_custom {
            t::DIFFICULTY.gamma_multiply(0.24)
        } else if is_silent {
            t::STAGE
        } else if has_override {
            t::RAISED.gamma_multiply(1.15)
        } else {
            t::RAISED
        };
        let stroke_color = if drop_hot {
            t::ACCENT
        } else if selected {
            t::TEXT
        } else if has_custom {
            t::DIFFICULTY.gamma_multiply(0.9)
        } else if is_silent {
            t::DIM.gamma_multiply(0.5)
        } else if has_override {
            t::DIFFICULTY.gamma_multiply(0.65)
        } else {
            t::EDGE_STRONG
        };

        let compact_body = (dense_view || (x1 - x0) < 6.0) && !selected && !drop_hot;
        if compact_body {
            if x1 <= last_body_end + 1.0 && !has_custom && !has_override {
                continue;
            }
            let rect = Rect::from_min_max(pos2(x0 - 4.0, y - 7.5), pos2(x1 + 4.0, y + 7.5));
            body_mesh.add_colored_rect(rect, fill);
            compact_outline(&mut body_mesh, rect, stroke_color);
            if has_whistle && (x1 - x0) > 3.0 {
                body_mesh.add_colored_rect(
                    Rect::from_min_max(
                        pos2(x0 + 1.0, rect.top() + 1.5),
                        pos2(x1 - 1.0, rect.top() + 3.0),
                    ),
                    t::TICK_HIT.gamma_multiply(0.85),
                );
            }
            last_body_end = last_body_end.max(x1);
            continue;
        }

        let rect = Rect::from_min_max(
            pos2(x0 - capsule_half, y - capsule_half),
            pos2(x1 + capsule_half, y + capsule_half),
        );
        let stroke_w = if drop_hot || selected {
            2.0_f32
        } else if has_custom {
            1.3_f32
        } else if has_override {
            1.2_f32
        } else {
            1.0_f32
        };
        p.rect(
            rect,
            9,
            fill,
            Stroke::new(stroke_w, stroke_color),
            StrokeKind::Inside,
        );

        // Subtle whistle indicator line along the top of the body when whistle is enabled.
        let inner_w = x1 - x0 - 20.0;
        if has_whistle && inner_w > 6.0 {
            p.hline(
                (x0 + 10.0)..=(x1 - 10.0),
                rect.top() + 2.5,
                Stroke::new(1.5_f32, t::TICK_HIT.gamma_multiply(0.85)),
            );
        }
        // Print the custom sample stem inside the body when there is room.
        if let Some(label) = body_label
            && inner_w >= 34.0
        {
            let max_chars = ((inner_w / 5.5) as usize).max(3);
            if label.chars().count() > max_chars {
                let mut shown: String = label.chars().take(max_chars.saturating_sub(1)).collect();
                shown.push('…');
                p.text(
                    pos2((x0 + x1) * 0.5, y),
                    Align2::CENTER_CENTER,
                    shown,
                    FontId::proportional(10.0),
                    t::TEXT.gamma_multiply(0.92),
                );
            } else {
                p.text(
                    pos2((x0 + x1) * 0.5, y),
                    Align2::CENTER_CENTER,
                    label,
                    FontId::proportional(10.0),
                    t::TEXT.gamma_multiply(0.92),
                );
            }
        }
        last_body_end = last_body_end.max(x1);
    }
    if !body_mesh.is_empty() {
        p.set(body_slot, Shape::mesh(body_mesh));
    }
}

/// Slider ticks, then circles and the heads, repeats and tails of sliders: combo numbers
/// inside, and what happened to the hit on the ring.
fn object_nodes(
    p: &Painter,
    g: Geometry,
    state: &Timeline,
    objects: &Objects,
    (from, until): (f64, f64),
    look: LaneLook<'_>,
) {
    let editable = look.editable();
    let y = g.objects.center().y;
    let x = |ms| state.viewport.x(g.plot, f64::from(ms));
    let dense_view = state.viewport.scale < 0.045;
    let node_slot = p.add(Shape::Noop);
    let mut node_mesh = Mesh::default();
    let mut last_x = f32::NEG_INFINITY;
    for i in ruler::visible(&objects.timeline.ticks, from, until, |tick| tick.time) {
        let tx = x(objects.timeline.ticks[i].time);
        let selected = editable && state.object == Some(Target::Tick(i));
        let custom = objects.ticks[i];
        if tx - last_x < 2.0 && !custom && !selected {
            continue;
        }
        let color = if custom || selected {
            t::TICK_HIT
        } else {
            t::DIM.gamma_multiply(0.45)
        };
        if selected {
            p.circle_filled(pos2(tx, y + 6.5), 3.2, color);
        } else {
            node_mesh.add_colored_rect(
                Rect::from_center_size(pos2(tx, y + 6.5), vec2(3.5, 3.5)),
                color,
            );
        }
        last_x = tx;
    }

    // 3. Object nodes (circles, slider heads/repeats/tails, spinner ends):
    // combo numbers inside circles & slider heads, projection state on outer ring (D-147).
    let edges = &objects.timeline.edges;
    let visible = ruler::visible(edges, from, until, |edge| edge.time);
    let min_node_gap = if dense_view { 3.5 } else { 2.5 };
    last_x = f32::NEG_INFINITY;
    for i in visible {
        let edge = edges[i];
        let ex = x(edge.time);
        let selected = editable && state.object == Some(Target::Edge(i));
        let kind = objects.edges[i];
        let (color, lit) = match look {
            LaneLook::Edit => (hit_color(kind), false),
            LaneLook::Guide { lit, lanes } => {
                let landed = lanes.iter().any(|lane| {
                    ruler::nearest(&lane.hits, f64::from(edge.time), |hit| *hit, 5.0).is_some()
                });
                let lit = lit == Some(edge.time);
                let color = if lit {
                    t::TEXT
                } else if landed {
                    t::TEXT.gamma_multiply(0.75)
                } else {
                    t::DIM
                };
                (color, lit)
            }
        };
        let notable =
            selected || lit || (editable && matches!(kind, HitKind::Empty | HitKind::Fallback));
        if ex - last_x < min_node_gap && !notable {
            continue;
        }
        let pos = pos2(ex, y);
        let crowded = (ex - last_x) < 13.0;
        let base_r = match edge.kind {
            EdgeKind::Circle | EdgeKind::SliderHead => {
                if crowded {
                    6.5
                } else {
                    9.0
                }
            }
            EdgeKind::SliderRepeat => 5.5,
            EdgeKind::SliderTail => {
                if crowded {
                    5.5
                } else {
                    7.5
                }
            }
            EdgeKind::SpinnerEnd => 7.0,
        };
        if (dense_view || crowded) && !selected && !lit {
            add_oct(&mut node_mesh, pos, base_r, color);
            add_oct(&mut node_mesh, pos, (base_r - 2.0).max(1.5), t::STAGE);
            if edge.kind == EdgeKind::SliderRepeat {
                node_mesh.add_colored_rect(Rect::from_center_size(pos, vec2(3.0, 3.0)), color);
            }
            last_x = ex;
            continue;
        }
        let emphasis = selected || lit;
        let r = if emphasis { base_r + 1.0 } else { base_r };
        let fill = if emphasis { t::RAISED } else { t::STAGE };
        let ring = Stroke::new(if emphasis { 2.5_f32 } else { 2.0_f32 }, color);
        p.circle(pos, r, fill, ring);
        if selected {
            p.circle_stroke(pos, r + 1.8, Stroke::new(1.2_f32, t::TEXT));
        }
        if edge.combo_number > 0 && !crowded {
            p.text(
                pos,
                Align2::CENTER_CENTER,
                edge.combo_number.to_string(),
                FontId::proportional(if edge.combo_number >= 100 { 8.5 } else { 10.5 }),
                t::TEXT,
            );
        } else if edge.kind == EdgeKind::SliderRepeat {
            p.circle_filled(pos, 1.8, color);
        }
        last_x = ex;
    }
    if !node_mesh.is_empty() {
        p.set(node_slot, Shape::mesh(node_mesh));
    }
}

fn hit_row(
    painter: &Painter,
    g: Geometry,
    state: &Timeline,
    canvas: &Canvas<'_>,
    row: usize,
    (from, until): (f64, f64),
    hovered: Option<(hs_core::ChannelId, Ms)>,
) {
    let view = canvas.view;
    let channel = &view.project.channels[row];
    let lane = &view.layer.lanes[row];
    let area = g.row(row, state.scroll);
    let y = area.center().y;
    let pad_height = pad_height(area);
    let color = t::channel_color(&channel.color);
    let monitor_color = if channel.muted {
        color.gamma_multiply(0.35)
    } else {
        color
    };
    let x = |ms| state.viewport.x(g.plot, f64::from(ms));
    let width = |time: Ms| state.pad_width(view, f64::from(time)).unwrap_or(MARK_WIDTH);
    // D-55: at song scale (or narrow markers) a single mesh per visible row avoids
    // thousands of rounded-rectangle tessellations per frame.
    let dense = state.viewport.scale < 0.045;
    let batch = painter.add(Shape::Noop);
    let mut mesh = Mesh::default();
    let erasing = state.erasing();
    let moving = state.move_delta().is_some();
    let mut last_x = f32::NEG_INFINITY;
    for &time in &lane.removed[ruler::visible(&lane.removed, from, until, |t| *t)] {
        let x = x(time);
        if x - last_x >= 2.0 {
            let ghost_color = color.gamma_multiply(0.3);
            if dense {
                compact_hit(&mut mesh, pos2(x, y), ghost_color, true);
            } else {
                hit(
                    painter,
                    pos2(x, y),
                    vec2(width(time), pad_height),
                    ghost_color,
                    Look::Outline,
                    0.0,
                );
            }
            last_x = x;
        }
    }
    last_x = f32::NEG_INFINITY;
    for &time in &lane.hits[ruler::visible(&lane.hits, from, until, |t| *t)] {
        let x = x(time);
        let key = (channel.id, time);
        let selected = state.selection.contains(&key);
        let doomed = erasing.is_some_and(|hits| hits.contains(&key))
            || state.tool == Tool::Delete && hovered == Some(key);
        let age = canvas.clock.position_ms - f64::from(time);
        let pulse = if !canvas.reduced && canvas.clock.playing && age >= 0.0 {
            (1.0 - age / (t::HIT_PULSE_MS * canvas.clock.rate.max(0.25))).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        if x - last_x < 2.0 && !selected && !doomed && pulse == 0.0 {
            continue;
        }
        let outline = view.layer.file.is_some() && channel.events.binary_search(&time).is_err();
        let color = if selected && moving || doomed {
            monitor_color.gamma_multiply(0.3)
        } else {
            monitor_color
        };
        if dense && !selected && !doomed && pulse == 0.0 {
            compact_hit(&mut mesh, pos2(x, y), color, outline);
        } else {
            let w = width(time);
            if !doomed && !selected && !outline && pulse == 0.0 && w < 8.0 {
                mesh.add_colored_rect(
                    Rect::from_center_size(pos2(x, y), vec2(w, pad_height)),
                    color,
                );
            } else {
                let look = if doomed {
                    Look::Doomed
                } else if selected {
                    Look::Selected
                } else if outline {
                    Look::Added
                } else {
                    Look::Solid
                };
                hit(painter, pos2(x, y), vec2(w, pad_height), color, look, pulse);
            }
        }
        if view.layer.orphans.contains(&key) {
            painter.circle_filled(pos2(x, y - pad_height / 2.0 - 1.0), 1.8, t::ORPHAN_HIT);
        }
        if view.layer.merged.contains_key(&key) {
            merge_mark(painter, pos2(x, y + pad_height / 2.0 + 1.5));
        }
        if let Some(&(rule, under)) = view.layer.stacked.get(&key) {
            let pad = Rect::from_center_size(pos2(x, y), vec2(width(time), pad_height));
            stacked_mark(painter, view, pad, rule, under);
        }
        // A pending MIDI or hitsound import's hits (keysounds.md §12.9,
        // hitsound-import.md §13.5).
        if let Some(grouped) = view.ghost(&key) {
            let rect = Rect::from_center_size(pos2(x, y), vec2(width(time).max(3.0), pad_height));
            ghost(painter, rect, color, grouped);
        }
        last_x = x;
    }
    if !mesh.is_empty() {
        painter.set(batch, Shape::mesh(mesh));
    }
}

/// What an *on shared hits* rule did to a hit (D-178), over the pad or note as drawn,
/// so it fits at every zoom and never reaches a neighbour. Dropped: a dark veil over the
/// whole pad, so it reads as not sounding there. Mixed: a cap along the pad's top in
/// the colour of the channel whose sample it rides in, apart from the merge warning's
/// bar under the pad (D-134).
fn stacked_mark(
    painter: &Painter,
    view: &ProjectView,
    pad: Rect,
    rule: hs_core::Stacked,
    under: hs_core::ChannelId,
) {
    match rule {
        hs_core::Stacked::Keep => {}
        hs_core::Stacked::Drop => {
            painter.rect_filled(pad, 2, t::BASE.gamma_multiply(0.6));
        }
        hs_core::Stacked::Mix => {
            let color = view
                .project
                .channel(under)
                .map_or(t::MUTED, |c| t::channel_color(&c.color));
            let cap = Rect::from_min_max(
                pad.min,
                pos2(pad.right(), pad.top() + STACKED_CAP.min(pad.height() / 2.0)),
            );
            // A dark seam under the cap keeps it apart from a pad of a like colour.
            painter.rect_filled(
                cap.expand2(vec2(0.0, 0.5)).translate(vec2(0.0, 0.5)),
                1,
                t::BASE,
            );
            painter.rect_filled(cap, 1, color);
        }
    }
}

/// The height of the *Mix in* cap along a pad's top, in points (D-178).
const STACKED_CAP: f32 = 3.0;

/// The mark under a hit whose sample set is merged into a higher channel's (D-134): a
/// short amber bar, where an orphan's dot sits above.
fn merge_mark(painter: &Painter, center: Pos2) {
    painter.rect_filled(
        Rect::from_center_size(center, vec2(7.0, 2.0)),
        1,
        t::WARNING,
    );
}

/// A hit or moment a pending MIDI import adds (keysounds.md §12.9): a diagonal hatch over
/// it in the channel colour, and a dot when grouping moved it (keysounds.md §12.11).
fn ghost(painter: &Painter, rect: Rect, color: Color32, grouped: bool) {
    let visible = rect.intersect(painter.clip_rect());
    if !visible.is_positive() {
        return;
    }
    let p = painter.with_clip_rect(visible);
    p.rect_filled(rect, 2, t::BASE.gamma_multiply(0.55));
    let stroke = Stroke::new(1.0_f32, color);
    // Align hatch spacing to rect.left() while iterating only across the visible span.
    let start_x = rect.left() - rect.height();
    let min_x = visible.left() - rect.height();
    let step_offset = ((min_x - start_x) / 4.0).floor().max(0.0);
    let mut x = start_x + step_offset * 4.0;
    while x < visible.right() {
        p.line_segment(
            [pos2(x, rect.bottom()), pos2(x + rect.height(), rect.top())],
            stroke,
        );
        x += 4.0;
    }
    p.rect_stroke(rect, 2, t::stroke(color), StrokeKind::Inside);
    if grouped {
        painter.circle_filled(rect.left_top() + vec2(0.0, -2.0), 2.0, t::TICK_HIT);
    }
}

/// How far before the view a note may start and still reach into it.
const LONGEST_NOTE_MS: f64 = 4000.0;

/// An instrument lane: a mini piano roll with one dash per note, by pitch over the
/// channel's key range, in the channel colour (keysounds.md §12.4). The tools act on
/// moments, so selection, deletion and the playhead flash show on a moment as a whole.
fn note_row(
    painter: &Painter,
    g: Geometry,
    state: &Timeline,
    canvas: &Canvas<'_>,
    row: usize,
    (from, until): (f64, f64),
    hovered: Option<(hs_core::ChannelId, Ms)>,
) {
    let view = canvas.view;
    let channel = &view.project.channels[row];
    let lane = &view.layer.lanes[row];
    let area = g.row(row, state.scroll);
    let pad = area.shrink2(vec2(0.0, t::PAD_INSET + 2.0));
    let (low, high) = lane.keys.unwrap_or((60, 60));
    let span = f32::from(high - low);
    let dash = (pad.height() / (span + 1.0)).clamp(2.0, 4.0);
    let y = |key: u8| {
        if span == 0.0 {
            pad.center().y
        } else {
            pad.bottom() - dash / 2.0 - f32::from(key - low) / span * (pad.height() - dash)
        }
    };
    let color = t::channel_color(&channel.color);
    let monitor_color = if channel.muted {
        color.gamma_multiply(0.35)
    } else {
        color
    };
    let x = |ms: Ms| state.viewport.x(g.plot, f64::from(ms));
    let erasing = state.erasing();
    let moving = state.move_delta().is_some();
    // Reserve the mesh slot before outlines/ghosts/markers so note dashes paint
    // underneath.
    let mesh_slot = painter.add(Shape::Noop);
    let mut mesh = Mesh::default();
    let dashes = |mesh: &mut Mesh, time: Ms, color: Color32, hollow: bool| {
        let start = x(time);
        let mut bounds = Rect::NOTHING;
        for note in channel.notes_at(time) {
            let end = x(time.saturating_add(note.length)).max(start + 3.0);
            let rect = Rect::from_min_max(
                pos2(start, y(note.key) - dash / 2.0),
                pos2(end, y(note.key) + dash / 2.0),
            );
            if hollow {
                compact_outline(mesh, rect, color);
            } else {
                // Quieter notes are paler, so the velocity lane's shape shows here too.
                let level = 0.45 + 0.55 * note.volume.clamp(0.0, 1.0);
                mesh.add_colored_rect(rect, color.gamma_multiply(level));
            }
            bounds = bounds.union(rect);
        }
        if bounds.is_positive() {
            // The moment's start: one thin stem joins a chord's notes.
            mesh.add_colored_rect(
                Rect::from_min_max(
                    pos2(start, bounds.top()),
                    pos2(start + t::HAIRLINE, bounds.bottom()),
                ),
                color,
            );
        }
        bounds
    };
    for &time in &lane.removed[ruler::visible(&lane.removed, from - LONGEST_NOTE_MS, until, |t| *t)]
    {
        dashes(&mut mesh, time, color.gamma_multiply(0.3), true);
    }
    for &time in &lane.hits[ruler::visible(&lane.hits, from - LONGEST_NOTE_MS, until, |t| *t)] {
        let key = (channel.id, time);
        let selected = state.selection.contains(&key);
        let doomed = erasing.is_some_and(|hits| hits.contains(&key))
            || state.tool == Tool::Delete && hovered == Some(key);
        let age = canvas.clock.position_ms - f64::from(time);
        let pulse = if !canvas.reduced && canvas.clock.playing && age >= 0.0 {
            (1.0 - age / (t::HIT_PULSE_MS * canvas.clock.rate.max(0.25))).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        let fill = if selected && moving || doomed {
            monitor_color.gamma_multiply(0.3)
        } else {
            monitor_color
        };
        let bounds = dashes(&mut mesh, time, fill, false);
        if !bounds.is_positive() {
            continue;
        }
        let frame = bounds.expand(2.0);
        if pulse > 0.0 {
            painter.rect_filled(
                frame.expand(pulse * 3.0),
                t::SMALL,
                color.gamma_multiply(pulse * 0.3),
            );
        }
        if doomed {
            painter.rect_stroke(frame, 2, t::stroke(t::ERROR), StrokeKind::Outside);
        } else if selected {
            painter.rect_stroke(frame, 2, Stroke::new(1.5_f32, t::TEXT), StrokeKind::Outside);
        }
        if view.layer.orphans.contains(&key) {
            painter.circle_filled(pos2(bounds.left(), area.top() + 4.0), 1.8, t::ORPHAN_HIT);
        }
        if view.layer.merged.contains_key(&key) {
            merge_mark(painter, pos2(bounds.left(), area.bottom() - 2.5));
        }
        if let Some(&(rule, under)) = view.layer.stacked.get(&key) {
            stacked_mark(painter, view, bounds, rule, under);
        }
        if let Some(grouped) = view.ghost(&key) {
            ghost(painter, frame, color, grouped);
        }
    }
    if !mesh.is_empty() {
        painter.set(mesh_slot, Shape::mesh(mesh));
    }
}

/// A one-pixel outline added to a mesh: a note removed in this difficulty.
fn compact_outline(mesh: &mut Mesh, rect: Rect, color: Color32) {
    let border = t::HAIRLINE;
    for part in [
        Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + border)),
        Rect::from_min_max(pos2(rect.left(), rect.bottom() - border), rect.max),
        Rect::from_min_max(rect.min, pos2(rect.left() + border, rect.bottom())),
        Rect::from_min_max(pos2(rect.right() - border, rect.top()), rect.max),
    ] {
        mesh.add_colored_rect(part, color);
    }
}

/// The width of a hit marker when the view is too far out for step pads.
pub(in crate::editor) const MARK_WIDTH: f32 = 5.0;

fn compact_hit(mesh: &mut Mesh, at: Pos2, color: Color32, outline: bool) {
    let width = if outline { 3.0 } else { 1.4 };
    let rect = Rect::from_center_size(at, vec2(width, 16.0));
    if outline {
        compact_outline(mesh, rect, color);
    } else {
        mesh.add_colored_rect(rect, color);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    /// A lit pad in the channel colour.
    Solid,
    /// A hit that exists only in this difficulty (D-50): tinted, with an outline.
    Added,
    /// A placement preview, or a base hit removed in this difficulty.
    Outline,
    Selected,
    /// About to be erased.
    Doomed,
}

/// The height of the pads and lit hits in a lane `area` tall (D-176).
fn pad_height(area: Rect) -> f32 {
    (area.height() - t::PAD_INSET * 2.0).max(1.0)
}

fn hit(
    painter: &Painter,
    position: Pos2,
    size: egui::Vec2,
    color: Color32,
    look: Look,
    pulse: f32,
) {
    let width = size.x;
    let rect = Rect::from_center_size(position, size);
    if pulse > 0.0 {
        painter.rect_filled(
            rect.expand(1.0 + pulse * 4.0),
            t::SMALL,
            color.gamma_multiply(pulse * 0.3),
        );
    }
    let (fill, border) = match look {
        Look::Solid => (color, Stroke::NONE),
        Look::Added => (color.gamma_multiply(0.22), t::stroke(color)),
        Look::Outline => (Color32::TRANSPARENT, t::stroke(color)),
        Look::Selected => (color, Stroke::new(1.5_f32, t::TEXT)),
        Look::Doomed => (color, t::stroke(t::ERROR)),
    };
    painter.rect(rect, 2, fill, border, StrokeKind::Inside);
    if look == Look::Solid && width >= 8.0 {
        // A lit top edge, like the cap of a hardware step button.
        painter.hline(
            (rect.left() + 1.5)..=(rect.right() - 1.5),
            rect.top() + 1.5,
            t::stroke(Color32::from_white_alpha(70)),
        );
    }
}
