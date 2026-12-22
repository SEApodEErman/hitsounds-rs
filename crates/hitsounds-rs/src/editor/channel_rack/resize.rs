//! Dragging a row's bottom edge to change its height (D-176).

use super::ChannelRack;
use crate::editor::{timeline::edit, timeline_rows};
use crate::{
    i18n, theme as t,
    views::Emit,
    widgets::{self, Hint},
};
use eframe::egui::{CursorIcon, Id, Rect, Sense, Ui, pos2};
use hs_core::{Channel, ChannelId, Edit};

/// A drag on a row's bottom edge (D-176). The row shows `start + offset` while the
/// pointer is down, and keeps it after release until the project has the new height.
pub(super) struct Resize {
    id: ChannelId,
    start: f32,
    offset: f32,
    /// Released: the edit is sent and the project should have the height soon.
    sent: Option<f64>,
}

impl Resize {
    pub(super) fn height(&self) -> f32 {
        let range = hs_core::channel::ROW_HEIGHTS;
        (self.start + self.offset)
            .round()
            .clamp(f32::from(*range.start()), f32::from(*range.end()))
    }
}

/// How much of a row's bottom edge grabs to resize it, in points, centred on the seam
/// with the next row (D-176, D-184).
const RESIZE_EDGE: f32 = 7.0;
/// How long a released resize waits for the project to catch up before letting go.
const RESIZE_SETTLE_SECONDS: f64 = 1.0;

impl ChannelRack {
    /// The row being resized and the height it shows (D-176).
    pub fn resizing(&self) -> Option<(ChannelId, f32)> {
        self.resize.as_ref().map(|r| (r.id, r.height()))
    }

    /// Lets go of a released resize once the project has its height, or the channel is
    /// gone, or the edit never arrived.
    pub(super) fn settle_resize(&mut self, project: &hs_core::Project, now: f64) {
        let Some(resize) = &self.resize else {
            return;
        };
        let Some(sent) = resize.sent else {
            return;
        };
        let height = resize.height();
        let caught_up = project
            .channel(resize.id)
            .is_none_or(|c| (timeline_rows::channel_height(c.row_height) - height).abs() < 0.5);
        if caught_up || now - sent > RESIZE_SETTLE_SECONDS {
            self.resize = None;
        }
    }

    /// The bottom edge of a channel's rack row, which drags to resize the row and
    /// double-clicks back to the default height (D-176).
    pub(super) fn resize_edge(
        &mut self,
        ui: &mut Ui,
        channel: &Channel,
        rect: Rect,
        bounds: Rect,
        emit: Emit<'_>,
    ) {
        let edge = Rect::from_min_max(
            pos2(rect.left(), rect.bottom() - RESIZE_EDGE / 2.0),
            pos2(rect.right(), rect.bottom() + RESIZE_EDGE / 2.0),
        );
        let response = ui.interact(
            edge.intersect(bounds),
            Id::new(("rail-row-height", channel.id)),
            Sense::click_and_drag(),
        );
        let active = self
            .resize
            .as_ref()
            .is_some_and(|r| r.id == channel.id && r.sent.is_none());
        if response.hovered() || active {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
            ui.painter().with_clip_rect(bounds).hline(
                rect.x_range(),
                rect.bottom() - t::HAIRLINE,
                t::stroke(t::EDGE_STRONG),
            );
        }
        if response.hovered() && !active {
            widgets::hint(
                ui.ctx(),
                Hint::new(i18n::t("rail-row-height"))
                    .key(i18n::t("key-drag"), i18n::t("rail-do-resize"))
                    .key(i18n::t("key-double-click"), i18n::t("rail-do-reset-height")),
            );
        }
        // D-184: the height being dragged to, in the hint bar.
        if active && let Some(resize) = &self.resize {
            widgets::hint(
                ui.ctx(),
                Hint::new(i18n::tf(
                    "rail-row-height-value",
                    &[("height", (resize.height() as u32).into())],
                )),
            );
        }
        if response.drag_started() {
            self.resize = Some(Resize {
                id: channel.id,
                start: rect.height(),
                offset: 0.0,
                sent: None,
            });
        }
        if response.dragged()
            && let Some(resize) = self.resize.as_mut().filter(|r| r.id == channel.id)
        {
            resize.offset += response.drag_delta().y;
        }
        if response.drag_stopped()
            && let Some(resize) = self
                .resize
                .as_mut()
                .filter(|r| r.id == channel.id && r.sent.is_none())
        {
            let height = resize.height() as u16;
            resize.sent = Some(ui.input(|i| i.time));
            let default = t::ROW_HEIGHT as u16;
            edit(
                emit,
                Edit::SetRowHeight {
                    id: channel.id,
                    height: (height != default).then_some(height),
                },
            );
        } else if response.double_clicked() && channel.row_height.is_some() {
            self.resize = None;
            edit(
                emit,
                Edit::SetRowHeight {
                    id: channel.id,
                    height: None,
                },
            );
        }
    }
}
