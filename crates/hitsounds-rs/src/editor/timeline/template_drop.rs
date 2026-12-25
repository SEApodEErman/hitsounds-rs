//! Dropping a hitsound template, or one of its channels, on the timeline (D-216). It
//! always goes below the last channel, so the rack's rows and the lanes are one target.

use super::Canvas;
use crate::editor::{channel_rack::DragItem, template_menu};
use crate::{
    i18n, theme as t,
    views::Emit,
    widgets::{self, Hint},
};
use eframe::egui::{DragAndDrop, Rect, Stroke, Ui, pos2};
use std::sync::Arc;

/// The template or template channel held over the rack's rows or the lanes. A window over
/// them, such as the pattern editor, isn't part of the target.
fn held(ui: &Ui, canvas: &Canvas<'_>) -> Option<Arc<DragItem>> {
    let g = canvas.geometry;
    let rows = Rect::from_min_max(pos2(g.rack.left(), g.lanes.top()), g.rack.max);
    if !canvas.ready || !(ui.rect_contains_pointer(rows) || ui.rect_contains_pointer(g.lanes)) {
        return None;
    }
    DragAndDrop::payload::<DragItem>(ui.ctx()).filter(|item| {
        matches!(
            **item,
            DragItem::Template(_) | DragItem::TemplateChannel { .. }
        )
    })
}

/// Adds what is let go of here. It runs before the rack is drawn, whose rows would take
/// the drop and do nothing with it.
pub(super) fn take(ui: &Ui, canvas: &Canvas<'_>, emit: Emit<'_>) {
    if !ui.input(|i| i.pointer.any_released()) {
        return;
    }
    let intent = match held(ui, canvas).as_deref() {
        Some(DragItem::Template(template)) => template_menu::add(template.clone()),
        Some(DragItem::TemplateChannel { template, channel }) => {
            template_menu::add_channel(template.clone(), *channel, true)
        }
        _ => return,
    };
    DragAndDrop::clear_payload(ui.ctx());
    emit(intent);
}

/// Shows where the new channels will go: *Add channel*'s row lights up, with a line under
/// the last channel. With that row scrolled out of view the line stays at the edge it is
/// past. It runs after the rack is drawn, so its hint is the one that shows.
pub(super) fn show(ui: &Ui, canvas: &Canvas<'_>, scroll: f32) {
    let Some(item) = held(ui, canvas) else {
        return;
    };
    let g = canvas.geometry;
    let Some(add) = g.layout.add().map(|row| g.place(row, scroll)) else {
        return;
    };
    let area = Rect::from_min_max(pos2(g.rack.left(), g.lanes.top()), g.lanes.max);
    let p = ui.painter().with_clip_rect(area);
    let row = Rect::from_x_y_ranges(area.x_range(), add.y_range());
    p.rect_filled(row, 0, t::ACCENT.gamma_multiply(0.18));
    let edge = area.y_range().shrink(1.0);
    p.hline(
        area.x_range(),
        edge.clamp(add.top()),
        Stroke::new(2.0_f32, t::ACCENT),
    );
    let hint = match *item {
        DragItem::TemplateChannel { .. } => "template-drop-channel",
        _ => "template-drop",
    };
    widgets::hint(ui.ctx(), Hint::new(i18n::t(hint)));
}
