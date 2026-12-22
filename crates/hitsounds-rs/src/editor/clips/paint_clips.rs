//! Drawing the strip, its clips and their previews.

use super::{
    Clips,
    clip_gestures::{Grip, STRETCH_EDGE, STRETCH_SHARE, Sweep},
    clip_layout::{overlaps, pack_rows, pattern_color, row_span},
    pattern_edits::shifted,
};
use crate::editor::timeline::{Canvas, Viewport};
use crate::{i18n, theme as t, widgets};
use eframe::egui::{
    self, Align2, Button, FontId, Id, Rect, RichText, Sense, StrokeKind, Ui, WidgetInfo,
    WidgetType, pos2, vec2,
};
use hs_core::{
    ChannelId, Clip, ClipId, Ms, PatternId,
    pattern::{TICKS_PER_BEAT, clip_end},
};
use std::collections::BTreeSet;

/// The active-pattern pill on the rack's Clips row (D-206), in points.
pub(crate) const PILL_WIDTH: f32 = 96.0;
const PILL_HEIGHT: f32 = 20.0;

impl Clips {
    /// Paints the strip: each clip on its row with its repeats and a preview of its
    /// hits, the overlap marks, and what a drag would do.
    pub(super) fn paint(
        &self,
        ui: &Ui,
        canvas: &Canvas<'_>,
        viewport: Viewport,
        divisor: u32,
        under: Option<(ClipId, Grip)>,
    ) {
        let g = canvas.geometry;
        let view = canvas.view;
        let strip = g.clips;
        let painter = ui.painter().with_clip_rect(strip.intersect(g.plot));
        painter.rect_filled(strip, 0, t::CHROME);
        painter.hline(
            strip.x_range(),
            strip.bottom() - t::HAIRLINE,
            t::stroke(t::EDGE),
        );
        let grid = &view.layer.grid;
        let (rows, count) = pack_rows(&view.project.clips);
        // The pattern of the selected clip: its other clips are marked too (D-183).
        let family = self
            .selected
            .and_then(|id| view.project.clip(id))
            .map(|c| c.pattern);
        let drag = self.drag.as_ref();
        for clip in &view.project.clips {
            let Some(&row) = rows.get(&clip.id) else {
                continue;
            };
            let (start, end, offset) = Self::placed(drag, view, divisor, clip);
            let span = row_span(strip, row, count);
            let look = ClipLook {
                selected: self.selection.contains(&clip.id),
                sibling: !self.selection.contains(&clip.id) && family == Some(clip.pattern),
                hovered: under.is_some_and(|(id, _)| id == clip.id),
                ghost: false,
            };
            draw_clip(
                &painter,
                canvas,
                viewport,
                clip,
                (start, end, offset),
                span,
                look,
            );
        }
        // Shift+drag: where the copies go.
        if let Some(drag) = drag.filter(|d| d.clone) {
            let ticks = Self::drag_ticks(drag, view, divisor);
            for &id in &drag.ids {
                let (Some(clip), Some(&row)) = (view.project.clip(id), rows.get(&id)) else {
                    continue;
                };
                if let Some((start, end)) = shifted(grid, clip, ticks).filter(|_| ticks != 0) {
                    let look = ClipLook {
                        ghost: true,
                        ..ClipLook::default()
                    };
                    let span = row_span(strip, row, count);
                    draw_clip(
                        &painter,
                        canvas,
                        viewport,
                        clip,
                        (start, end, clip.offset_ticks),
                        span,
                        look,
                    );
                }
            }
        }
        // A paint or stamp under way: the copies it lays.
        if let Some(Sweep::Paint { at, to, single }) = self.sweep
            && let Some(pattern) = self.active.and_then(|id| view.project.pattern(id))
        {
            let copies = if single {
                1
            } else {
                self.paint_count(view, at, to)
            };
            let mut begin = grid.nearest_tick(f64::from(at), TICKS_PER_BEAT);
            for _ in 0..copies {
                let next = grid.advance(begin, TICKS_PER_BEAT, u64::from(pattern.length));
                let left = viewport.x(g.plot, begin);
                let right = viewport.x(g.plot, next);
                painter.rect(
                    Rect::from_min_max(
                        pos2(left, strip.top() + 2.0),
                        pos2(right, strip.bottom() - 2.0),
                    ),
                    t::SMALL,
                    pattern_color(pattern.id).gamma_multiply(0.18),
                    t::stroke(pattern_color(pattern.id)),
                    StrokeKind::Inside,
                );
                begin = next;
            }
        }
        if let Some(Sweep::Box {
            from_ms,
            from_y,
            to,
            ..
        }) = self.sweep
        {
            let from = pos2(viewport.x(g.plot, from_ms), from_y);
            painter.rect(
                Rect::from_two_pos(from, to),
                2,
                t::ACCENT.gamma_multiply(0.13),
                t::stroke(t::ACCENT),
                StrokeKind::Inside,
            );
        }
        // Where clips overlap, their hits mix: a warning bar along the strip's foot.
        for (start, end) in overlaps(&view.project.clips) {
            let left = viewport.x(g.plot, f64::from(start));
            let right = viewport.x(g.plot, f64::from(end)).max(left + 2.0);
            painter.rect_filled(
                Rect::from_min_max(
                    pos2(left, strip.bottom() - 3.0),
                    pos2(right, strip.bottom() - 1.0),
                ),
                0,
                t::WARNING,
            );
        }
        // The playhead runs through the strip as through the lanes.
        let x = viewport.x(g.plot, canvas.clock.position_ms);
        if g.plot.x_range().contains(x) {
            painter.vline(x, strip.y_range(), t::stroke(t::ACCENT));
        }
    }

    /// The active-pattern pill on the rack's Clips row (D-206): the pattern a stamp or a
    /// paint lays, picked here while the Browser is closed. Drawn after the rack.
    pub(in crate::editor) fn rack_pill(&mut self, ui: &mut Ui, canvas: &Canvas<'_>) {
        let g = canvas.geometry;
        let view = canvas.view;
        if g.clips.height() < PILL_HEIGHT || view.project.patterns.is_empty() {
            return;
        }
        let right = g.rack.right() - t::GAP;
        let rect = Rect::from_min_size(
            pos2(right - PILL_WIDTH, g.clips.top() + 3.0),
            vec2(PILL_WIDTH, PILL_HEIGHT),
        );
        let active = self.active.and_then(|id| view.project.pattern(id));
        let label = i18n::tf(
            "clips-active-pattern",
            &[(
                "pattern",
                active.map_or(String::new(), |p| p.name.clone()).into(),
            )],
        );
        let response = ui.interact(rect, Id::new("clips-active-pill"), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::ComboBox, true, &label));
        let painter = ui.painter().with_clip_rect(g.rack);
        painter.rect(
            rect,
            rect.height() / 2.0,
            if response.hovered() {
                t::HOVER
            } else {
                t::RAISED
            },
            t::stroke(t::EDGE),
            StrokeKind::Inside,
        );
        if let Some(pattern) = active {
            painter.circle_filled(
                pos2(rect.left() + 9.0, rect.center().y),
                3.5,
                pattern_color(pattern.id),
            );
            widgets::fitted_text(
                &painter,
                pos2(rect.left() + 17.0, rect.center().y),
                Align2::LEFT_CENTER,
                &pattern.name,
                FontId::proportional(t::META_SIZE),
                t::TEXT,
                rect.width() - 30.0,
            );
        }
        painter.text(
            pos2(rect.right() - 9.0, rect.center().y),
            Align2::CENTER_CENTER,
            egui_phosphor::regular::CARET_DOWN,
            FontId::new(10.0, t::icon_family()),
            t::MUTED,
        );
        let response = widgets::describe(response, &i18n::t("clips-active-pattern-hint"), "");
        egui::Popup::menu(&response).show(|ui| {
            ui.set_min_width(t::MENU_WIDTH - 60.0);
            for pattern in &view.project.patterns {
                let picked = self.active == Some(pattern.id);
                let text =
                    RichText::new(&pattern.name).color(if picked { t::ACCENT } else { t::TEXT });
                if ui
                    .add(Button::selectable(picked, (swatch(pattern.id), text)))
                    .clicked()
                {
                    self.active = Some(pattern.id);
                    ui.close();
                }
            }
        });
    }
}

/// How a clip block is drawn.
#[derive(Clone, Copy, Default)]
struct ClipLook {
    selected: bool,
    /// Another clip of the selected clip's pattern (D-183).
    sibling: bool,
    hovered: bool,
    /// Where a Shift+drag would put a copy (D-206).
    ghost: bool,
}

/// One clip block on its row (D-183, D-206): tinted in its pattern's colour, its
/// repeats marked, a small preview of its hits in each channel's colour, and the name
/// at its top left. Only a changed placement needs a fresh set of preview hits.
fn draw_clip(
    painter: &egui::Painter,
    canvas: &Canvas<'_>,
    viewport: Viewport,
    clip: &Clip,
    (start, end, offset_ticks): (Ms, Ms, u32),
    (top, bottom): (f32, f32),
    look: ClipLook,
) {
    let g = canvas.geometry;
    let view = canvas.view;
    let grid = &view.layer.grid;
    let left = viewport.x(g.plot, f64::from(start));
    let right = viewport.x(g.plot, f64::from(end)).max(left + 4.0);
    if right < g.plot.left() || left > g.plot.right() {
        return;
    }
    let Some(pattern) = view.project.pattern(clip.pattern) else {
        return;
    };
    let rect = Rect::from_min_max(pos2(left, top), pos2(right, bottom));
    let colour = pattern_color(pattern.id);
    let fill = t::tint(
        if look.hovered { t::HOVER } else { t::RAISED },
        colour,
        if look.sibling { 0.3 } else { 0.16 },
    );
    let edge = if look.selected {
        t::stroke(t::ACCENT)
    } else if look.sibling || look.ghost {
        t::stroke(colour)
    } else {
        t::stroke(t::EDGE_STRONG)
    };
    let fill = if look.ghost {
        fill.gamma_multiply(0.5)
    } else {
        fill
    };
    painter.rect(rect, t::SMALL, fill, edge, StrokeKind::Inside);
    // The pattern's colour down the clip's left edge.
    painter.rect_filled(
        Rect::from_min_size(rect.min, vec2(3.0_f32.min(rect.width()), rect.height())),
        t::SMALL,
        colour,
    );
    // The end handles show while the clip is under the pointer.
    if look.hovered {
        let width = STRETCH_EDGE.min(rect.width() * STRETCH_SHARE);
        for x in [rect.right() - width, rect.left() + 3.0] {
            painter.rect_filled(
                Rect::from_min_max(
                    pos2(x, rect.top() + 4.0),
                    pos2(
                        (x + width - 1.0).min(rect.right() - 1.0),
                        rect.bottom() - 4.0,
                    ),
                ),
                1,
                colour.gamma_multiply(0.6),
            );
        }
    }
    // Each repeat after the first starts at a faint line; a trimmed clip's first
    // repeat is short by its offset (D-206).
    let first = grid.nearest_tick(f64::from(start), TICKS_PER_BEAT);
    let length = u64::from(pattern.length.max(1));
    let offset = u64::from(offset_ticks) % length;
    let stop = clip_end(grid, end);
    for repeat in 1..512_u64 {
        let at = grid.advance(first, TICKS_PER_BEAT, repeat * length - offset);
        if at >= stop {
            break;
        }
        let x = viewport.x(g.plot, at);
        if x > g.plot.right() {
            break;
        }
        painter.vline(
            x,
            (rect.top() + 3.0)..=(rect.bottom() - 3.0),
            t::stroke(t::EDGE_STRONG),
        );
    }
    // D-206: a tick for each hit, on a line per channel in channel order, in the
    // channel's colour. The clip's own hits are exact; while dragged they move with it.
    let mut channels: Vec<(usize, ChannelId, egui::Color32)> = pattern
        .steps
        .iter()
        .map(|s| s.channel)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter_map(|id| {
            let index = view.project.channels.iter().position(|c| c.id == id)?;
            let channel = &view.project.channels[index];
            (!channel.is_instrument()).then(|| (index, id, t::channel_color(&channel.color)))
        })
        .collect();
    channels.sort_unstable_by_key(|c| c.0);
    let area_top = (rect.top() + 13.0).min(rect.bottom() - 3.0);
    let area = Rect::from_min_max(
        pos2(rect.left() + 4.0, area_top),
        pos2(rect.right() - 1.0, rect.bottom() - 2.0),
    );
    if !channels.is_empty() && area.width() > 2.0 {
        let pitch = area.height() / channels.len() as f32;
        let tall = (pitch - 0.5).clamp(1.0, 4.0);
        // D-206: preserve phase through a left trim and show new repeats during
        // a stretch, including across tempo changes.
        let preview;
        let hits = if (start, end, offset_ticks) == (clip.start, clip.end, clip.offset_ticks) {
            &clip.hits
        } else {
            preview = pattern.lay_from(&view.project, start, end, offset_ticks, grid);
            &preview
        };
        for &(channel, time) in hits {
            let Some(line) = channels.iter().position(|c| c.1 == channel) else {
                continue;
            };
            let time = f64::from(time);
            if time < f64::from(start) || time >= f64::from(end) {
                continue;
            }
            let x = viewport.x(g.plot, time).max(area.left());
            if x > area.right() || !g.plot.x_range().contains(x) {
                continue;
            }
            let y = area.top() + pitch * line as f32 + (pitch - tall) / 2.0;
            painter.rect_filled(
                Rect::from_min_size(pos2(x - 0.75, y), vec2(1.5, tall)),
                0,
                channels[line]
                    .2
                    .gamma_multiply(if look.ghost { 0.5 } else { 0.95 }),
            );
        }
    }
    widgets::fitted_text(
        painter,
        pos2(left.max(g.plot.left()) + 6.0, rect.top() + 7.0),
        Align2::LEFT_CENTER,
        &pattern.name,
        FontId::proportional(t::META_SIZE),
        if look.selected { t::TEXT } else { t::MUTED },
        (right - left.max(g.plot.left()) - 10.0).max(0.0),
    );
}

/// A dot in a pattern's colour, for lists of patterns.
pub(super) fn swatch(id: PatternId) -> RichText {
    t::icon(egui_phosphor::regular::CIRCLE)
        .size(10.0)
        .color(pattern_color(id))
}
