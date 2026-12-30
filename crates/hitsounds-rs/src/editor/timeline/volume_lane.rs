//! The Volume lane: dragging its points and segments, and typing a value (D-93, D-179,
//! D-205).

use super::{Canvas, Timeline, edit, geometry::Geometry, timeline_gestures::Gesture};
use crate::editor::ruler;
use crate::{i18n, theme as t, views::Emit, widgets, worker::ProjectView};
use eframe::egui::{self, Id, Pos2, Rect, Sense, pos2, vec2};
use hs_core::{ChannelId, Curve, Edit, Ms, VolumeEnvelope, VolumePoint};

/// How much of the pointer's height a Shift+drag on a volume point turns into volume
/// (D-205): 1 % in about 2 pt on the Hit volume lane.
pub(super) const FINE_DRAG: f64 = 0.25;

/// A volume point's value being typed (D-93). The point is found again by its time.
pub(super) struct VolumeEntry {
    pub(super) base: VolumeEnvelope,
    pub(super) time: Ms,
    /// The field has yet to be opened with the point's value.
    pub(super) fresh: bool,
}

/// What the value bubble over the Hit volume lane shows (D-93): the curve's value where
/// it is anchored, and whether that is a point.
#[derive(Clone, Copy, Debug)]
pub(crate) struct VolumeBubble {
    pub at: Pos2,
    pub volume: f64,
    pub time: f64,
    pub point: bool,
}

impl Timeline {
    pub(super) fn begin_volume(
        &mut self,
        view: &ProjectView,
        g: Geometry,
        point: Pos2,
        time: f64,
        ctrl: bool,
    ) {
        let mut draft = curve(view, self.level).clone();
        let at = self.volume_point(g, &draft, point);
        // D-89: a plain click on a point grabs it, to drag it or to switch ramp and step
        // on release. Adding a point takes Ctrl+click, so a stray click can't change the
        // curve, unless App settings lets a plain click add one (D-123).
        if !ctrl && let Some(index) = at {
            self.gesture = Some(Gesture::Volume {
                start: point,
                draft,
                index,
                changed: false,
                toggle: true,
                dragged: false,
                fine: None,
            });
            return;
        }
        if !ctrl && !self.options.plain_click_adds {
            return;
        }
        let mut changed = false;
        let index = at.unwrap_or_else(|| {
            let time = view.layer.grid.snap(time, self.divisor);
            match draft.points.binary_search_by_key(&time, |p| p.time) {
                Ok(i) => i,
                Err(i) => {
                    // D-123: a new point keeps the shape of the segment it splits; the
                    // first one holds its value (a step) until a ramp is asked for.
                    let curve = i
                        .checked_sub(1)
                        .map_or(Curve::Step, |prev| draft.points[prev].curve);
                    draft.points.insert(
                        i,
                        VolumePoint {
                            time,
                            volume: g.volume_at(point.y),
                            curve,
                        },
                    );
                    changed = true;
                    i
                }
            }
        });
        self.gesture = Some(Gesture::Volume {
            start: point,
            draft,
            index,
            changed,
            toggle: false,
            dragged: false,
            fine: None,
        });
    }

    pub(super) fn volume_point(
        &self,
        g: Geometry,
        envelope: &VolumeEnvelope,
        point: Pos2,
    ) -> Option<usize> {
        let time = self.viewport.time(g.plot, point.x);
        let i = ruler::nearest(
            &envelope.points,
            time,
            |p| p.time,
            f64::from(t::HIT_RADIUS) / self.viewport.scale,
        )?;
        ((g.volume_y(f64::from(envelope.points[i].volume)) - point.y).abs() <= t::GAP).then_some(i)
    }

    /// The segment of the curve under `point`, named by the point it starts at, when the
    /// pointer is in the lane between two points and not on one (D-123).
    pub(super) fn volume_segment(
        &self,
        g: Geometry,
        envelope: &VolumeEnvelope,
        point: Pos2,
    ) -> Option<usize> {
        if !g.volume.contains(point) || self.volume_point(g, envelope, point).is_some() {
            return None;
        }
        let time = self.viewport.time(g.plot, point.x);
        let after = envelope
            .points
            .partition_point(|p| f64::from(p.time) <= time);
        (after > 0 && after < envelope.points.len()).then(|| after - 1)
    }

    /// The segment to light under the pointer (D-123), unless a gesture or a typed value
    /// is under way.
    pub(in crate::editor) fn lit_segment(
        &self,
        canvas: &Canvas<'_>,
        hover: Option<Pos2>,
    ) -> Option<usize> {
        if self.gesture.is_some() || self.volume_entry.is_some() {
            return None;
        }
        let envelope = self
            .draft()
            .unwrap_or_else(|| curve(canvas.view, self.level));
        self.volume_segment(canvas.geometry, envelope, hover?)
    }

    /// The value bubble over the Hit volume lane (D-93): the point being dragged, the
    /// point under the pointer, or the curve's value where the pointer is.
    pub(in crate::editor) fn volume_bubble(
        &self,
        canvas: &Canvas<'_>,
        hover: Option<Pos2>,
    ) -> Option<VolumeBubble> {
        let g = canvas.geometry;
        let bubble = |envelope: &VolumeEnvelope, index: usize| {
            let node = envelope.points[index];
            VolumeBubble {
                at: pos2(
                    self.viewport.x(g.plot, f64::from(node.time)),
                    g.volume_y(f64::from(node.volume)),
                ),
                volume: f64::from(node.volume),
                time: f64::from(node.time),
                point: true,
            }
        };
        if let Some(Gesture::Volume { draft, index, .. }) = &self.gesture {
            return Some(bubble(draft, *index));
        }
        if self.gesture.is_some() || self.volume_entry.is_some() {
            return None;
        }
        let point = hover.filter(|point| g.volume.contains(*point))?;
        let envelope = self
            .draft()
            .unwrap_or_else(|| curve(canvas.view, self.level));
        if let Some(index) = self.volume_point(g, envelope, point) {
            return Some(bubble(envelope, index));
        }
        let time = self.viewport.time(g.plot, point.x).max(0.0);
        let volume = envelope.at(time);
        Some(VolumeBubble {
            at: pos2(point.x, g.volume_y(volume)),
            volume,
            time,
            point: false,
        })
    }

    /// D-205: a tab on a hovered point's value bubble (D-93) saying a double-click types
    /// the value, flush with the bubble on its side away from the point.
    pub(super) fn type_caption(
        &self,
        ctx: &egui::Context,
        canvas: &Canvas<'_>,
        hover: Option<Pos2>,
    ) {
        let Some(bubble) = self
            .volume_bubble(canvas, hover)
            .filter(|bubble| bubble.point && self.gesture.is_none())
        else {
            return;
        };
        let g = canvas.geometry;
        let p = ctx
            .layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                Id::new("timeline-volume-bubble"),
            ))
            .with_clip_rect(g.plot);
        // The value bubble as the timeline's painter lays it out.
        let value = p.layout_no_wrap(
            format!("{:.0}%", bubble.volume),
            egui::FontId::monospace(t::META_SIZE + 1.0),
            t::TEXT,
        );
        let time = p.layout_no_wrap(
            ruler::timecode(bubble.time),
            egui::FontId::monospace(t::META_SIZE - 1.0),
            t::DIM,
        );
        let pad = vec2(6.0, 3.0);
        let above = vec2(
            value.size().x + 6.0 + time.size().x,
            value.size().y.max(time.size().y),
        ) + pad * 2.0;
        let caption = p.layout_no_wrap(
            i18n::t("canvas-bubble-type"),
            egui::FontId::proportional(t::META_SIZE - 1.0),
            t::DIM,
        );
        let size = vec2(
            (caption.size().x + pad.x * 2.0).max(above.x),
            caption.size().y + pad.y * 2.0,
        );
        let (pivot, anchor) = bubble_place(g, bubble.at, above.y);
        let top = if pivot == egui::Align2::CENTER_BOTTOM {
            let top = anchor.y - above.y - size.y + 1.0;
            if top >= g.plot.top() {
                top
            } else {
                // No room over the bubble: under the point instead.
                bubble.at.y + t::BUBBLE_OFFSET
            }
        } else {
            anchor.y + above.y - 1.0
        };
        let mut rect = Rect::from_min_size(pos2(bubble.at.x - size.x / 2.0, top), size);
        // Kept whole at the plot's edges, as the bubble is.
        let shift = (g.plot.left() + 2.0 - rect.left()).max(0.0)
            + (g.plot.right() - 2.0 - rect.right()).min(0.0);
        rect = rect.translate(vec2(shift, 0.0));
        p.rect(
            rect,
            t::SMALL,
            t::SURFACE,
            t::stroke(t::EDGE),
            egui::StrokeKind::Inside,
        );
        p.galley(
            pos2(
                rect.center().x - caption.size().x / 2.0,
                rect.center().y - caption.size().y / 2.0,
            ),
            caption,
            t::DIM,
        );
    }

    /// Whether a volume point's value is being typed (D-93).
    #[cfg(test)]
    pub(in crate::editor) fn typing_volume(&self) -> bool {
        self.volume_entry.is_some()
    }

    /// The field a double-click on a volume point opens over it (D-93). Enter or
    /// clicking away sets the typed value and Esc keeps the old one, as when typing a
    /// listening level (D-87).
    pub(super) fn volume_entry(
        &mut self,
        ctx: &egui::Context,
        canvas: &Canvas<'_>,
        emit: Emit<'_>,
    ) {
        let Some(entry) = &mut self.volume_entry else {
            return;
        };
        let view = canvas.view;
        let g = canvas.geometry;
        let current = curve(view, self.level);
        let index = (*current == entry.base)
            .then(|| {
                current
                    .points
                    .binary_search_by_key(&entry.time, |p| p.time)
                    .ok()
            })
            .flatten();
        let Some(index) = index else {
            // The curve changed under the field, by an undo say: there is nothing to set.
            self.volume_entry = None;
            return;
        };
        let node = current.points[index];
        let id = volume_entry_id();
        if entry.fresh {
            // Opened while the double-click's button is still down, the field would take
            // its release for a click elsewhere and close at once.
            if ctx.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
                ctx.request_repaint();
                return;
            }
            entry.fresh = false;
            widgets::open_percent_entry(ctx, id, node.volume as f32 / 100.0);
        }
        let at = pos2(
            self.viewport
                .x(g.plot, f64::from(node.time))
                .clamp(g.plot.left(), g.plot.right()),
            g.volume_y(f64::from(node.volume)),
        );
        let (pivot, anchor) = bubble_place(g, at, t::ENTRY_HEIGHT);
        let mut typed = None;
        egui::Area::new(id.with("area"))
            .order(egui::Order::Foreground)
            .pivot(pivot)
            .fixed_pos(anchor)
            .show(ctx, |ui| {
                t::bubble().show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(vec2(34.0, 18.0), Sense::hover());
                        typed = widgets::percent_entry(
                            ui,
                            rect,
                            id,
                            node.volume as f32 / 100.0,
                            t::TEXT,
                        )
                        .1;
                        ui.label(
                            egui::RichText::new("%")
                                .monospace()
                                .size(t::META_SIZE)
                                .color(t::DIM),
                        );
                    });
                });
            });
        if widgets::percent_entry_open(ctx, id) {
            return;
        }
        self.volume_entry = None;
        // osu! takes 5 % to 100 % (hs_core::VolumePoint).
        let Some(volume) = typed.map(|v| ((v * 100.0).round() as u32).clamp(5, 100)) else {
            return;
        };
        if volume != node.volume {
            let mut points = current.points.clone();
            points[index].volume = volume;
            set_curve(emit, view, self.level, points);
        }
    }
}

fn volume_entry_id() -> Id {
    Id::new("timeline-volume-entry")
}

/// Where a bubble `height` tall goes for a point at `at` in the Hit volume lane (D-93):
/// above the point, or below it when the plot has no room above. Returns the bubble's
/// pivot and the position that pivot is placed at.
pub(crate) fn bubble_place(g: Geometry, at: Pos2, height: f32) -> (egui::Align2, Pos2) {
    if at.y - t::BUBBLE_OFFSET - height >= g.plot.top() {
        (
            egui::Align2::CENTER_BOTTOM,
            pos2(at.x, at.y - t::BUBBLE_OFFSET),
        )
    } else {
        (
            egui::Align2::CENTER_TOP,
            pos2(at.x, at.y + t::BUBBLE_OFFSET),
        )
    }
}

pub fn envelope(view: &ProjectView) -> &VolumeEnvelope {
    view.layer
        .file
        .as_deref()
        .and_then(|file| view.project.diff(file))
        .and_then(|diff| diff.volume.as_ref())
        .unwrap_or(&view.project.volume)
}

/// The curve the Volume lane shows and edits: a channel's level curve while one is open
/// there (D-179), else the hit volume (D-44).
pub fn curve(view: &ProjectView, level: Option<ChannelId>) -> &VolumeEnvelope {
    level
        .and_then(|id| view.project.channel(id))
        .map_or_else(|| envelope(view), |channel| &channel.level)
}

/// Sends a new curve for the Volume lane: the open channel's level (D-179), or the hit
/// volume.
pub(super) fn set_curve(
    emit: Emit<'_>,
    view: &ProjectView,
    level: Option<ChannelId>,
    points: Vec<VolumePoint>,
) {
    match level.filter(|&id| view.project.channel(id).is_some()) {
        Some(channel) => edit(emit, Edit::SetLevel { channel, points }),
        None => set_volume(emit, view, points),
    }
}

fn set_volume(emit: Emit<'_>, view: &ProjectView, points: Vec<VolumePoint>) {
    edit(
        emit,
        Edit::SetVolume {
            diff: view.layer.file.clone(),
            points: Some(points),
        },
    );
}
