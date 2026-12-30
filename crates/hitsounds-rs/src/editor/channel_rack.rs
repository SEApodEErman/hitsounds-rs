//! The channel rack: one compact row per channel with its mute light, solo, volume
//! knob, name button and osu! slot, plus the labels of the lanes above it (D-61).

use super::{
    timeline::{Canvas, edit},
    timeline_rows::Slot,
};
use crate::{
    app::Intent,
    i18n, theme as t,
    views::Emit,
    widgets::{self, Hint},
    worker::{Job, SoundFonts, TemplateSource},
};
use eframe::egui::{self, Button, FontId, Id, Rect, Sense, Ui, UiBuilder, pos2, vec2};
use egui_phosphor::regular as icons;
use hs_core::{Channel, ChannelId, Edit, GroupId, TimeRange};
use std::path::PathBuf;

mod groups;
mod lane_labels;
mod rack_menus;
mod resize;
mod row;
mod slider_menu;
mod slots;
use groups::group_drop_index;
pub use rack_menus::object_menu;
use rack_menus::{add_channel_items, channel_menu};
pub(super) use rack_menus::{kit_menu, kit_menu_with, kit_summary, soundfont_menu};
use resize::Resize;
pub(super) use row::{paint_state_marks, state_marks};
pub use slider_menu::slider_body_menu;
pub(super) use slots::slot_code;
#[cfg(test)]
pub(super) use slots::slot_sharers;
pub use slots::{SETS, sample_name, set_name, slot_file, slot_matrix, sound_name};

#[derive(Clone)]
pub enum DragItem {
    Channel(ChannelId),
    /// A channel group's header, which moves the group's whole run (D-177).
    Group(GroupId),
    Sample(PathBuf),
    /// A keysound kit folder from the Browser (D-99).
    Kit(PathBuf),
    /// A hitsound template from the Browser. Templates always go below the last channel,
    /// so the whole rack and the lanes take one, and no row does (D-216).
    Template(TemplateSource),
    /// One channel of a hitsound template, by its place in it (D-216).
    TemplateChannel {
        template: TemplateSource,
        channel: usize,
    },
}

impl DragItem {
    /// Whether dropping this on `channel`'s row does something: a sample goes on a
    /// sample channel, a kit on an instrument channel (D-96), a row moves anywhere.
    fn fits(&self, channel: &Channel) -> bool {
        match self {
            Self::Channel(id) => *id != channel.id,
            Self::Group(id) => channel.group != Some(*id),
            Self::Sample(_) => !channel.is_instrument(),
            Self::Kit(_) => channel.is_instrument(),
            Self::Template(_) | Self::TemplateChannel { .. } => false,
        }
    }
}

#[derive(Default)]
pub struct ChannelRack {
    /// A channel being renamed on its row.
    rename: Option<widgets::InlineRename<ChannelId>>,
    /// Where files from another app are being dragged, in points (D-124).
    pub drag: Option<egui::Pos2>,
    /// Files from another app dropped this frame, for a row to take (D-124).
    pub drop: Option<super::OsDrop>,
    /// The SoundFonts in App settings, for the *Add channel* menu (D-100).
    pub soundfonts: SoundFonts,
    /// The library listing, whose kits the *Add channel* menu offers (D-115).
    pub library: Option<std::sync::Arc<hs_session::library_folders::Libraries>>,
    /// The saved hitsound templates, for the *Add channel* menu (D-216).
    pub templates: std::sync::Arc<hs_session::template_folder::Listing>,
    /// A row being resized by its bottom edge (D-176).
    resize: Option<Resize>,
    /// A group being renamed on its header (D-177).
    group_rename: Option<widgets::InlineRename<GroupId>>,
}

/// What the Stem button's menu can offer. The editor copies it from the app snapshot
/// every frame (D-158).
#[derive(Clone, Copy, Default)]
pub struct StemStatus {
    /// The drums model is set up, so the menu can separate.
    pub model_ready: bool,
    /// ONNX Runtime is present next to the app.
    pub runtime_ready: bool,
    /// A drum separation is running, so the menu shows its progress and cancel instead
    /// of starting another.
    pub separating: bool,
}

/// What the rack needs to know about the timeline it sits beside.
pub(super) struct RackState {
    pub scroll: f32,
    pub selected: Option<ChannelId>,
    /// The channel whose level curve the Volume lane shows (D-179).
    pub level: Option<ChannelId>,
    pub range: Option<TimeRange>,
    pub follow: bool,
    pub wave: bool,
    pub stem: StemStatus,
    /// The Base layer's Reference Objects choice: `None` auto-picks, `Some("")` is off,
    /// else a difficulty file (D-154).
    pub guide: Option<String>,
}

impl ChannelRack {
    pub fn start_rename(&mut self, channel: &Channel) {
        self.rename = Some(widgets::InlineRename::new(channel.id, &channel.name));
    }

    pub fn is_renaming(&self) -> bool {
        self.rename.is_some() || self.group_rename.is_some()
    }

    /// Draws the rack. Returns a new Reference Objects choice when the Base layer's
    /// guide picker was used (D-154).
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        canvas: &Canvas<'_>,
        state: &RackState,
        emit: Emit<'_>,
    ) -> Option<Option<String>> {
        let g = canvas.geometry;
        let view = canvas.view;
        self.settle_resize(&view.project, ui.input(|i| i.time));
        self.name_new_group(ui.ctx(), &view.project);
        ui.painter().rect_filled(g.rack, 0, t::CHROME);
        let guide_pick = self.header(ui, canvas, state, emit);
        let bounds = Rect::from_min_max(pos2(g.rack.left(), g.lanes.top()), g.rack.max);
        let any_solo = view.project.channels.iter().any(|channel| channel.solo);
        // Resize edges straddle the seam with the next row, so they take the pointer
        // after every row is laid out (D-184).
        let mut edges: Vec<(&Channel, Rect)> = Vec::new();
        for slot in g.slots(state.scroll) {
            let rect = g.place(*slot, state.scroll);
            let rect = Rect::from_min_max(
                pos2(g.rack.left(), rect.top()),
                pos2(g.rack.right() - t::HAIRLINE, rect.bottom()),
            );
            let row = match slot.slot {
                Slot::Channel(index) => index,
                Slot::Group(group) => {
                    self.group_row(ui, canvas, group, rect, bounds, emit);
                    continue;
                }
                Slot::Add => usize::MAX,
            };
            let place = Place {
                row,
                rect,
                bounds,
                any_solo,
            };
            if let Some(channel) = view.project.channels.get(row) {
                if self.channel_slot(ui, canvas, state, channel, place, emit) {
                    edges.push((channel, rect));
                }
            } else {
                self.add_slot(ui, canvas, rect, bounds, emit);
            }
        }
        for (channel, rect) in edges {
            self.resize_edge(ui, channel, rect, bounds, emit);
        }
        // keysounds.md §12.9, hitsound-import.md §13.5: channels a pending import would
        // create are dimmed and marked new.
        if view.import.is_some() || view.hs_import.is_some() {
            mark_pending(ui, canvas, state, bounds);
        }
        ui.painter().vline(
            g.rack.right() - t::HAIRLINE,
            g.rack.y_range(),
            t::stroke(t::EDGE),
        );
        guide_pick
    }

    /// One channel's row, with what can be dropped on it. Returns whether it can be used:
    /// a channel that a pending import would create can't yet.
    fn channel_slot(
        &mut self,
        ui: &mut Ui,
        canvas: &Canvas<'_>,
        state: &RackState,
        channel: &Channel,
        place: Place,
        emit: Emit<'_>,
    ) -> bool {
        let Place {
            row,
            rect,
            bounds,
            any_solo,
        } = place;
        let pending = canvas.view.pending_channel(channel.id);
        let row_ready = canvas.ready && !pending;
        let response = ui.interact(
            rect.intersect(bounds),
            Id::new(("rail-row", channel.id)),
            if pending {
                Sense::hover()
            } else {
                Sense::click()
            },
        );
        // D-124: files dragged in from Explorer light a sample row too.
        let row_area = rect.intersect(bounds);
        let os_over = !pending && self.drag.is_some_and(|at| row_area.contains(at));
        if os_over {
            widgets::hint(
                ui.ctx(),
                Hint::new(if channel.is_instrument() {
                    i18n::t("rail-instrument-no-sample")
                } else {
                    i18n::tf(
                        "rail-drop-into",
                        &[("channel", channel.name.as_str().into())],
                    )
                }),
            );
        }
        if !pending && self.drop.as_ref().is_some_and(|d| row_area.contains(d.pos)) {
            let drop = self.drop.take().expect("checked above");
            if row_ready && !channel.is_instrument() {
                load_dropped(emit, Some(channel), drop.files);
            } else if channel.is_instrument() {
                emit(Intent::Notice(i18n::t("rail-drop-samples-where")));
            }
        }
        let fill = if !pending
            && (response
                .dnd_hover_payload::<DragItem>()
                .is_some_and(|item| item.fits(channel))
                || (os_over && !channel.is_instrument()))
        {
            t::ACCENT_SURFACE
        } else {
            // D-175: the rack row carries the channel's colour, as its lane does.
            let selected = state.selected == Some(channel.id);
            let under = if selected { t::RAISED } else { t::SURFACE };
            t::row_tint(
                under,
                t::channel_color(&channel.color),
                selected,
                channel.muted,
            )
        };
        let p = ui.painter().with_clip_rect(bounds);
        p.rect_filled(rect, 0, fill);
        p.hline(
            rect.x_range(),
            rect.bottom() - t::HAIRLINE,
            t::stroke(t::GRID),
        );
        if row_ready && response.clicked() {
            emit(Intent::SelectChannel(channel.id));
        }
        if row_ready {
            self.channel_menu_and_drops(ui, canvas, state, channel, place, &response, emit);
        }
        ui.push_id(channel.id, |ui| {
            ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
                ui.set_clip_rect(bounds.intersect(rect));
                ui.add_enabled_ui(row_ready, |ui| {
                    self.row(ui, canvas, row, state, any_solo, rect, emit)
                });
            });
        });
        row_ready
    }

    /// The row's menu, what a drop on it does, and the hints while something is dragged
    /// over it.
    #[expect(clippy::too_many_arguments, reason = "the row's own parts, passed on")]
    fn channel_menu_and_drops(
        &self,
        ui: &Ui,
        canvas: &Canvas<'_>,
        state: &RackState,
        channel: &Channel,
        place: Place,
        response: &egui::Response,
        emit: Emit<'_>,
    ) {
        let view = canvas.view;
        let Place {
            row, rect, bounds, ..
        } = place;
        response.context_menu(|ui| {
            channel_menu(ui, view, row, state.range, self.library.as_deref(), emit)
        });
        if let Some(item) = response.dnd_release_payload::<DragItem>() {
            match &*item {
                _ if !item.fits(channel) => {}
                DragItem::Channel(id) => edit(emit, Edit::MoveChannel { id: *id, to: row }),
                DragItem::Group(id) => edit(
                    emit,
                    Edit::MoveGroup {
                        id: *id,
                        to: group_drop_index(&view.project, *id, row),
                    },
                ),
                DragItem::Sample(path) => emit(Intent::Job(Job::UseSample {
                    channel: Some(channel.id),
                    path: Some(path.clone()),
                })),
                DragItem::Kit(path) => emit(Intent::Job(Job::UseKit {
                    channel: Some(channel.id),
                    path: Some(path.clone()),
                })),
                DragItem::Template(_) | DragItem::TemplateChannel { .. } => {}
            }
        }
        // D-191: a channel dragged over a row shows where it lands, and
        // whether that puts it into a group or out of one.
        if let Some(item) = response.dnd_hover_payload::<DragItem>()
            && let DragItem::Channel(dragged) = *item
            && dragged != channel.id
            && let Some(from) = view.project.priority(dragged)
        {
            let y = if from > row {
                rect.top()
            } else {
                rect.bottom()
            };
            ui.painter().with_clip_rect(bounds).hline(
                rect.x_range(),
                y,
                egui::Stroke::new(2.0_f32, t::ACCENT),
            );
            let own = view.project.channels[from].group;
            let lands = view.project.group_after_move(dragged, row);
            let group_name = |id| {
                view.project
                    .group(id)
                    .map_or_else(String::new, |g| g.name.clone())
            };
            let note = match (own, lands) {
                (_, Some(g)) if lands != own => Some(i18n::tf(
                    "rail-drop-to-join",
                    &[("group", group_name(g).into())],
                )),
                (Some(g), None) => Some(i18n::tf(
                    "rail-drop-to-leave",
                    &[("group", group_name(g).into())],
                )),
                _ => None,
            };
            if let Some(note) = note {
                widgets::hint(ui.ctx(), Hint::new(note));
            }
        }
        if let Some(item) = response.dnd_hover_payload::<DragItem>()
            && !item.fits(channel)
            && matches!(*item, DragItem::Sample(_) | DragItem::Kit(_))
        {
            widgets::hint(
                ui.ctx(),
                Hint::new(i18n::t(if channel.is_instrument() {
                    "rail-instrument-no-sample"
                } else {
                    "rail-kit-on-add-channel"
                })),
            );
        }
    }

    /// *Add channel*, under the last row: a split button (D-115).
    fn add_slot(
        &mut self,
        ui: &mut Ui,
        canvas: &Canvas<'_>,
        rect: Rect,
        bounds: Rect,
        emit: Emit<'_>,
    ) {
        ui.scope_builder(
            UiBuilder::new()
                .id_salt("add-channel")
                .max_rect(rect.shrink2(vec2(t::GAP, 2.0))),
            |ui| {
                ui.set_clip_rect(bounds);
                // D-115: a split button. The main part adds a sample channel in
                // one click; the arrow (or a right-click) offers instruments.
                let arrow_width = t::CONTROL_HEIGHT;
                let mut response = None;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let main = ui.add_enabled(
                        canvas.ready,
                        Button::new((
                            t::icon(icons::PLUS).color(t::MUTED),
                            t::muted(i18n::t("rail-add-channel")),
                        ))
                        // An empty grow on the right keeps the label left.
                        .right_text("")
                        .frame_when_inactive(false)
                        .min_size(vec2(
                            (ui.available_width() - arrow_width).max(0.0),
                            t::CONTROL_HEIGHT,
                        )),
                    );
                    ui.add_enabled_ui(canvas.ready, |ui| {
                        let arrow = ui
                            .menu_button(t::icon(icons::CARET_DOWN).color(t::MUTED), |ui| {
                                add_channel_items(ui, self, canvas.view, emit)
                            });
                        widgets::describe(arrow.response, &i18n::t("rail-add-instrument-hint"), "");
                    });
                    response = Some(main);
                });
                let response = response.expect("drawn above");
                if response.clicked() {
                    emit(Intent::Job(Job::AddChannel));
                }
                // D-124: files from Explorer each become a channel.
                let area = response.rect.intersect(bounds);
                if self.drag.is_some_and(|at| area.contains(at)) {
                    ui.painter()
                        .rect_filled(area, t::SMALL, t::ACCENT.gamma_multiply(0.18));
                    widgets::hint(ui.ctx(), Hint::new(i18n::t("rail-drop-channel-each")));
                }
                if self.drop.as_ref().is_some_and(|d| area.contains(d.pos)) {
                    let drop = self.drop.take().expect("checked above");
                    if canvas.ready {
                        load_dropped(emit, None, drop.files);
                    }
                }
                if canvas.ready {
                    response.context_menu(|ui| add_channel_items(ui, self, canvas.view, emit));
                }
                if canvas.ready
                    && let Some(item) = response.dnd_release_payload::<DragItem>()
                {
                    match &*item {
                        DragItem::Sample(path) => emit(Intent::Job(Job::UseSample {
                            channel: None,
                            path: Some(path.clone()),
                        })),
                        DragItem::Kit(path) => emit(Intent::Job(Job::UseKit {
                            channel: None,
                            path: Some(path.clone()),
                        })),
                        DragItem::Group(id) => edit(
                            emit,
                            Edit::MoveGroup {
                                id: *id,
                                to: usize::MAX,
                            },
                        ),
                        DragItem::Channel(_)
                        | DragItem::Template(_)
                        | DragItem::TemplateChannel { .. } => {}
                    }
                }
                widgets::describe(response, &i18n::t("rail-add-channel-hint"), "");
            },
        );
    }
}

/// Where a channel's row is drawn.
#[derive(Clone, Copy)]
struct Place {
    row: usize,
    rect: Rect,
    /// The part of the rack that rows scroll in.
    bounds: Rect,
    /// Whether any channel is on solo, which silences the others.
    any_solo: bool,
}

/// Dims the channels a pending import would create, and tags them as new.
fn mark_pending(ui: &Ui, canvas: &Canvas<'_>, state: &RackState, bounds: Rect) {
    let g = canvas.geometry;
    let view = canvas.view;
    let p = ui.painter().with_clip_rect(bounds);
    for row in g.rows(state.scroll) {
        if !view.pending_channel(view.project.channels[row].id) {
            continue;
        }
        let rect = g.row(row, state.scroll);
        let rect = Rect::from_min_max(
            pos2(g.rack.left(), rect.top()),
            pos2(g.rack.right() - t::HAIRLINE, rect.bottom() - t::HAIRLINE),
        );
        p.rect_filled(rect, 0, t::CHROME.gamma_multiply(0.55));
        let tag = p.layout_no_wrap(
            i18n::t("rail-new"),
            FontId::monospace(t::META_SIZE),
            t::ACCENT,
        );
        // Over the drag handle and mute light, which a pending row can't use.
        let at = pos2(rect.left() + 6.0, rect.center().y - tag.size().y / 2.0);
        p.rect_filled(
            Rect::from_min_size(at, tag.size()).expand2(vec2(4.0, 1.0)),
            t::SMALL,
            t::ACCENT_SURFACE,
        );
        p.galley(at, tag, t::ACCENT);
    }
}

/// Files dropped from another app (D-124): the first sample loads into `channel`, or
/// each becomes a new channel. Only audio files count.
fn load_dropped(emit: Emit<'_>, channel: Option<&Channel>, files: Vec<PathBuf>) {
    // Filter by extension only on the UI thread; the worker verifies files on disk.
    let mut samples: Vec<PathBuf> = files
        .into_iter()
        .filter(|file| hs_session::library_folders::is_audio(file))
        .collect();
    if samples.is_empty() {
        emit(Intent::Notice(i18n::t("rail-audio-only")));
        return;
    }
    match channel {
        Some(channel) => {
            if samples.len() > 1 {
                emit(Intent::Notice(i18n::tf(
                    "rail-one-sample",
                    &[("channel", channel.name.as_str().into())],
                )));
            }
            emit(Intent::Job(Job::UseSample {
                channel: Some(channel.id),
                path: Some(samples.swap_remove(0)),
            }));
        }
        None if samples.len() == 1 => emit(Intent::Job(Job::UseSample {
            channel: None,
            path: samples.pop(),
        })),
        None => emit(Intent::Job(Job::NewChannels(samples))),
    }
}
