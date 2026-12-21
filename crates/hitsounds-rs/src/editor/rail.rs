//! The channel rack: one compact row per channel with its mute light, solo, volume
//! knob, name button and osu! slot, plus the labels of the lanes above it (D-61).

use super::{
    Act, Panel,
    canvas::{Canvas, edit},
    grid::timecode,
    presets::PresetFor,
    rows::{self, Slot},
};
use crate::{
    app::Intent,
    i18n,
    keys::{self, Action},
    theme as t,
    views::{Emit, SettingsTab},
    widgets::{self, Hint, Segment},
    worker::{Job, ProjectView, SoundFonts},
};
use eframe::egui::{
    self, Align, Align2, Button, Color32, CursorIcon, FontId, Id, Key, Layout, Popup, PopupKind,
    Rect, Response, Sense, SetOpenCommand, StrokeKind, TextEdit, TextFormat, Ui, UiBuilder,
    WidgetInfo, WidgetType, pos2,
    text::{LayoutJob, TextWrapping},
    vec2,
};
use egui_phosphor::regular as icons;
use hs_core::{
    Channel, ChannelId, ChannelProps, Edit, GroupId, InstrumentSource, Override, Project,
    SampleSource, Target, TimeRange, project::Monitor,
};
use osu_format::{Hitsound, SampleSet};
use std::path::PathBuf;

pub const SETS: [SampleSet; 3] = [SampleSet::Normal, SampleSet::Soft, SampleSet::Drum];

#[derive(Clone)]
pub enum DragItem {
    Channel(ChannelId),
    /// A channel group's header, which moves the group's whole run (D-177).
    Group(GroupId),
    Sample(PathBuf),
    /// A keysound kit folder from the Browser (D-99).
    Kit(PathBuf),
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
        }
    }
}

#[derive(Default)]
pub struct Rail {
    rename: Option<Rename>,
    /// Where files from another app are being dragged, in points (D-124).
    pub drag: Option<egui::Pos2>,
    /// Files from another app dropped this frame, for a row to take (D-124).
    pub drop: Option<super::OsDrop>,
    /// The SoundFonts in App settings, for the *Add channel* menu (D-100).
    pub soundfonts: SoundFonts,
    /// The library listing, whose kits the *Add channel* menu offers (D-115).
    pub library: Option<std::sync::Arc<hs_session::library::Libraries>>,
    /// A row being resized by its bottom edge (D-176).
    resize: Option<Resize>,
    /// A group whose header is being renamed (D-177): its id, the draft, and whether
    /// the field still has to take focus.
    group_rename: Option<(GroupId, String, bool)>,
}

/// A drag on a row's bottom edge (D-176). The row shows `start + offset` while the
/// pointer is down, and keeps it after release until the project has the new height.
struct Resize {
    id: ChannelId,
    start: f32,
    offset: f32,
    /// Released: the edit is sent and the project should have the height soon.
    sent: Option<f64>,
}

impl Resize {
    fn height(&self) -> f32 {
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

struct Rename {
    id: ChannelId,
    draft: String,
    focus: bool,
}

/// What the rack needs to know about the timeline it sits beside.
pub(super) struct RailState {
    pub scroll: f32,
    pub selected: Option<ChannelId>,
    /// The channel whose level curve the Volume lane shows (D-179).
    pub level: Option<ChannelId>,
    pub range: Option<TimeRange>,
    pub follow: bool,
    pub wave: bool,
    /// The drums model is set up, for the Stem button's menu (D-158).
    pub model_ready: bool,
    /// `onnxruntime.dll` is present, for the Stem button's menu (D-158).
    pub runtime_ready: bool,
    /// A drum separation is running, for the Stem button's menu (D-158).
    pub separating: bool,
    /// The Base layer's Reference Objects choice: `None` auto-picks, `Some("")` is off,
    /// else a difficulty file (D-154).
    pub guide: Option<String>,
}

impl Rail {
    /// The row being resized and the height it shows (D-176).
    pub fn resizing(&self) -> Option<(ChannelId, f32)> {
        self.resize.as_ref().map(|r| (r.id, r.height()))
    }

    /// Lets go of a released resize once the project has its height, or the channel is
    /// gone, or the edit never arrived.
    fn settle_resize(&mut self, project: &hs_core::Project, now: f64) {
        let Some(resize) = &self.resize else {
            return;
        };
        let Some(sent) = resize.sent else {
            return;
        };
        let height = resize.height();
        let caught_up = project
            .channel(resize.id)
            .is_none_or(|c| (rows::channel_height(c.row_height) - height).abs() < 0.5);
        if caught_up || now - sent > RESIZE_SETTLE_SECONDS {
            self.resize = None;
        }
    }

    /// The bottom edge of a channel's rack row, which drags to resize the row and
    /// double-clicks back to the default height (D-176).
    fn resize_edge(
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

    /// A group's header row in the rack (D-177): a grip that drags the whole group, the
    /// fold caret, the name and the member count. A click folds or unfolds it; a
    /// channel dropped on it joins the group.
    fn group_row(
        &mut self,
        ui: &mut Ui,
        canvas: &Canvas<'_>,
        id: GroupId,
        rect: Rect,
        bounds: Rect,
        emit: Emit<'_>,
    ) {
        let view = canvas.view;
        let Some(group) = view.project.group(id) else {
            return;
        };
        let ready = canvas.ready;
        let area = rect.intersect(bounds);
        let p = ui.painter().with_clip_rect(bounds);
        if let Some((_, draft, focus)) = self.group_rename.as_mut().filter(|r| r.0 == id) {
            let field = rect.shrink2(vec2(t::GAP, 1.0));
            let field_id = Id::new(("rail-group-rename", id));
            let mut output = TextEdit::singleline(draft)
                .id(field_id)
                .desired_width(field.width())
                .show(&mut ui.new_child(UiBuilder::new().max_rect(field)));
            let response = output.response.clone();
            if *focus {
                *focus = false;
                response.request_focus();
                // The whole name is selected, so typing replaces it (D-191).
                let all = egui::text::CCursorRange::select_all(&output.galley);
                output.state.cursor.set_char_range(Some(all));
                output.state.store(ui.ctx(), field_id);
            } else {
                let escape = ui.input(|i| i.key_pressed(Key::Escape));
                let enter = ui.input(|i| i.key_pressed(Key::Enter));
                if escape || enter || response.lost_focus() {
                    let name = draft.trim().to_string();
                    if !escape && !name.is_empty() && name != group.name {
                        edit(emit, Edit::RenameGroup { id, name });
                    }
                    self.group_rename = None;
                }
            }
            return;
        }
        let response = ui.interact(
            area,
            Id::new(("rail-group", id)),
            if ready {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let label = if group.folded {
            i18n::tf(
                "rail-group-unfold",
                &[("group", group.name.as_str().into())],
            )
        } else {
            i18n::tf("rail-group-fold", &[("group", group.name.as_str().into())])
        };
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ready, &label));
        let droppable = |item: &DragItem| match item {
            DragItem::Channel(c) => view
                .project
                .channel(*c)
                .is_some_and(|c| c.group != Some(id)),
            DragItem::Group(g) => *g != id,
            DragItem::Sample(_) | DragItem::Kit(_) => false,
        };
        let lit = ready
            && response
                .dnd_hover_payload::<DragItem>()
                .is_some_and(|item| droppable(&item));
        let fill = if lit {
            t::ACCENT_SURFACE
        } else if response.hovered() {
            t::RAISED
        } else {
            t::CHROME
        };
        p.rect_filled(rect, 0, fill);
        p.hline(rect.x_range(), rect.top(), t::stroke(t::EDGE));
        p.hline(
            rect.x_range(),
            rect.bottom() - t::HAIRLINE,
            t::stroke(t::GRID),
        );
        let y = rect.center().y;
        let grip_rect =
            Rect::from_center_size(pos2(rect.left() + t::SMALL + 7.0, y), vec2(14.0, 20.0));
        let caret = pos2(grip_rect.right() + 10.0, y);
        p.text(
            caret,
            Align2::CENTER_CENTER,
            if group.folded {
                icons::CARET_RIGHT
            } else {
                icons::CARET_DOWN
            },
            FontId::new(12.0, t::icon_family()),
            t::MUTED,
        );
        p.text(
            pos2(caret.x + 10.0, y),
            Align2::LEFT_CENTER,
            icons::FOLDER_SIMPLE,
            FontId::new(13.0, t::icon_family()),
            t::DIM,
        );
        let run = view.project.group_run(id);
        let count = run.len().to_string();
        let count = p.layout_no_wrap(count, FontId::monospace(t::META_SIZE), t::DIM);
        let mut count_at = pos2(
            rect.right() - t::GAP - count.size().x,
            y - count.size().y / 2.0,
        );
        // D-187: a collapsed group still shows that members are soloed or muted.
        let members = &view.project.channels[run];
        let mut end = count_at.x - 4.0;
        if group.folded {
            if members.iter().any(|c| c.muted) {
                let all = members.iter().all(|c| c.muted);
                end -= STATE_MARK;
                p.text(
                    pos2(end + STATE_MARK / 2.0, y),
                    Align2::CENTER_CENTER,
                    icons::SPEAKER_SIMPLE_SLASH,
                    FontId::new(t::META_SIZE + 1.0, t::icon_family()),
                    if all { t::MUTED } else { t::DIM },
                );
            }
            if members.iter().any(|c| c.solo) {
                end -= STATE_MARK + 2.0;
                let tag = Rect::from_center_size(
                    pos2(end + STATE_MARK / 2.0, y),
                    vec2(STATE_MARK + 1.0, 14.0),
                );
                p.rect_filled(tag, t::SMALL, t::WARNING.gamma_multiply(0.22));
                p.text(
                    tag.center(),
                    Align2::CENTER_CENTER,
                    i18n::t("rail-solo-letter"),
                    FontId::monospace(t::META_SIZE),
                    t::WARNING,
                );
            }
            count_at.x = count_at.x.max(end);
        }
        let left = caret.x + 28.0;
        let mut job = LayoutJob::simple_singleline(
            group.name.clone(),
            FontId::proportional(t::BODY_SIZE),
            t::TEXT,
        );
        job.wrap = TextWrapping::truncate_at_width((end.min(count_at.x) - left - t::GAP).max(0.0));
        let name = p.layout_job(job);
        p.galley(pos2(left, y - name.size().y / 2.0), name, t::TEXT);
        p.galley(count_at, count, t::DIM);
        if !ready {
            return;
        }
        let grip = ui.interact(grip_rect, Id::new(("rail-group-grip", id)), Sense::drag());
        grip.widget_info(|| {
            WidgetInfo::labeled(
                WidgetType::Other,
                true,
                i18n::tf("rail-reorder", &[("channel", group.name.as_str().into())]),
            )
        });
        p.text(
            grip.rect.center(),
            Align2::CENTER_CENTER,
            icons::DOTS_SIX_VERTICAL,
            FontId::new(14.0, t::icon_family()),
            if grip.hovered() {
                t::MUTED
            } else {
                t::EDGE_STRONG
            },
        );
        grip.dnd_set_drag_payload(DragItem::Group(id));
        widgets::describe(
            grip.on_hover_cursor(CursorIcon::Grab),
            &i18n::t("rail-group-reorder-hint"),
            "",
        );
        if response.clicked() {
            edit(
                emit,
                Edit::FoldGroup {
                    id,
                    folded: !group.folded,
                },
            );
        }
        if let Some(item) = response.dnd_release_payload::<DragItem>()
            && droppable(&item)
        {
            match *item {
                DragItem::Channel(channel) => edit(
                    emit,
                    Edit::SetChannelGroup {
                        channel,
                        group: Some(id),
                    },
                ),
                DragItem::Group(other) => {
                    let first = view.project.group_run(id).start;
                    edit(
                        emit,
                        Edit::MoveGroup {
                            id: other,
                            to: group_drop_index(&view.project, other, first),
                        },
                    );
                }
                DragItem::Sample(_) | DragItem::Kit(_) => {}
            }
        }
        if response.contains_pointer() {
            let hint = match response.dnd_hover_payload::<DragItem>().as_deref() {
                Some(DragItem::Channel(_)) if lit => Hint::new(i18n::tf(
                    "rail-drop-into-group",
                    &[("group", group.name.as_str().into())],
                )),
                _ => Hint::new(i18n::t("rail-group-hint"))
                    .key(i18n::t("key-click"), i18n::t("rail-do-fold"))
                    .key(i18n::t("key-right-click"), i18n::t("rail-do-menu")),
            };
            widgets::hint(ui.ctx(), hint);
        }
        let folded = group.folded;
        let mut rename = false;
        response.context_menu(|ui| {
            ui.set_min_width(t::MENU_WIDTH - 40.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            if ui
                .button(i18n::t(if folded { "rail-unfold" } else { "rail-fold" }))
                .clicked()
            {
                edit(
                    emit,
                    Edit::FoldGroup {
                        id,
                        folded: !folded,
                    },
                );
                ui.close();
            }
            if ui.button(i18n::t("rail-rename")).clicked() {
                rename = true;
                ui.close();
            }
            ui.separator();
            if ui.button(i18n::t("rail-ungroup")).clicked() {
                edit(emit, Edit::RemoveGroup { id });
                ui.close();
            }
        });
        if rename {
            self.group_rename = Some((id, group.name.clone(), true));
        }
    }

    /// Opens a group made from the channel menu for renaming once the project has it
    /// (D-191).
    fn name_new_group(&mut self, ctx: &egui::Context, project: &Project) {
        let Some(id) = ctx.data(|d| d.get_temp::<GroupId>(new_group_id())) else {
            return;
        };
        if let Some(group) = project.group(id) {
            self.group_rename = Some((id, group.name.clone(), true));
            ctx.data_mut(|d| d.remove::<GroupId>(new_group_id()));
        } else if project.next_group_id > id {
            // Made and gone again before it showed.
            ctx.data_mut(|d| d.remove::<GroupId>(new_group_id()));
        }
    }

    pub fn start_rename(&mut self, channel: &Channel) {
        self.rename = Some(Rename {
            id: channel.id,
            draft: channel.name.clone(),
            focus: true,
        });
    }

    /// Draws the rack. Returns a new Reference Objects choice when the Base layer's
    /// guide picker was used (D-154).
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        canvas: &Canvas<'_>,
        state: &RailState,
        emit: Emit<'_>,
    ) -> Option<Option<String>> {
        let g = canvas.geometry;
        let view = canvas.view;
        self.settle_resize(&view.project, ui.input(|i| i.time));
        self.name_new_group(ui.ctx(), &view.project);
        ui.painter().rect_filled(g.rail, 0, t::CHROME);
        let guide_pick = self.header(ui, canvas, state, emit);
        let bounds = Rect::from_min_max(pos2(g.rail.left(), g.lanes.top()), g.rail.max);
        let any_solo = view.project.channels.iter().any(|channel| channel.solo);
        // Resize edges straddle the seam with the next row, so they take the pointer
        // after every row is laid out (D-184).
        let mut edges: Vec<(&Channel, Rect)> = Vec::new();
        for slot in g.slots(state.scroll) {
            let rect = g.place(*slot, state.scroll);
            let rect = Rect::from_min_max(
                pos2(g.rail.left(), rect.top()),
                pos2(g.rail.right() - t::HAIRLINE, rect.bottom()),
            );
            let row = match slot.slot {
                Slot::Channel(index) => index,
                Slot::Group(group) => {
                    self.group_row(ui, canvas, group, rect, bounds, emit);
                    continue;
                }
                Slot::Add => usize::MAX,
            };
            if let Some(channel) = view.project.channels.get(row) {
                let pending = view.pending_channel(channel.id);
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
                    response.context_menu(|ui| {
                        channel_menu(ui, view, row, state.range, self.library.as_deref(), emit)
                    });
                    if let Some(item) = response.dnd_release_payload::<DragItem>() {
                        match &*item {
                            _ if !item.fits(channel) => {}
                            DragItem::Channel(id) => {
                                edit(emit, Edit::MoveChannel { id: *id, to: row })
                            }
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
                        && !matches!(*item, DragItem::Channel(_) | DragItem::Group(_))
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
                ui.push_id(channel.id, |ui| {
                    ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
                        ui.set_clip_rect(bounds.intersect(rect));
                        ui.add_enabled_ui(row_ready, |ui| {
                            self.row(ui, canvas, row, state, any_solo, rect, emit)
                        });
                    });
                });
                if row_ready {
                    edges.push((channel, rect));
                }
            } else {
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
                                let arrow = ui.menu_button(
                                    t::icon(icons::CARET_DOWN).color(t::MUTED),
                                    |ui| add_channel_items(ui, self, emit),
                                );
                                widgets::describe(
                                    arrow.response,
                                    &i18n::t("rail-add-instrument-hint"),
                                    "",
                                );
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
                            ui.painter().rect_filled(
                                area,
                                t::SMALL,
                                t::ACCENT.gamma_multiply(0.18),
                            );
                            widgets::hint(ui.ctx(), Hint::new(i18n::t("rail-drop-channel-each")));
                        }
                        if self.drop.as_ref().is_some_and(|d| area.contains(d.pos)) {
                            let drop = self.drop.take().expect("checked above");
                            if canvas.ready {
                                load_dropped(emit, None, drop.files);
                            }
                        }
                        if canvas.ready {
                            response.context_menu(|ui| add_channel_items(ui, self, emit));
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
                                DragItem::Channel(_) => {}
                            }
                        }
                        widgets::describe(response, &i18n::t("rail-add-channel-hint"), "");
                    },
                );
            }
        }
        for (channel, rect) in edges {
            self.resize_edge(ui, channel, rect, bounds, emit);
        }
        // §12.9, §13.5: channels a pending import would create are dimmed and marked new.
        if view.import.is_some() || view.hs_import.is_some() {
            let p = ui.painter().with_clip_rect(bounds);
            for row in g.rows(state.scroll) {
                if !view.pending_channel(view.project.channels[row].id) {
                    continue;
                }
                let rect = g.row(row, state.scroll);
                let rect = Rect::from_min_max(
                    pos2(g.rail.left(), rect.top()),
                    pos2(g.rail.right() - t::HAIRLINE, rect.bottom() - t::HAIRLINE),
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
        ui.painter().vline(
            g.rail.right() - t::HAIRLINE,
            g.rail.y_range(),
            t::stroke(t::EDGE),
        );
        guide_pick
    }

    /// The labels and switches beside the ruler, waveform, volume and objects lanes.
    /// Returns a new Reference Objects choice from the Base layer's picker (D-154).
    fn header(
        &self,
        ui: &mut Ui,
        canvas: &Canvas<'_>,
        state: &RailState,
        emit: Emit<'_>,
    ) -> Option<Option<String>> {
        let mut guide_pick = None;
        let g = canvas.geometry;
        let view = canvas.view;
        let ready = canvas.ready;
        let left = g.rail.left() + t::SPACE;
        let right = g.rail.right() - t::GAP;
        let p = ui.painter().with_clip_rect(g.rail);
        // Row labels stop short of the controls on their right, ending in "…" with the
        // whole text on hover, since a translation can run far longer (§15.3).
        let cut = std::cell::RefCell::new(Vec::new());
        let fitted = |pos: egui::Pos2,
                      align: Align2,
                      label: &str,
                      font: FontId,
                      colour: Color32,
                      until: f32| {
            let (rect, was_cut) =
                widgets::fitted_text(&p, pos, align, label, font, colour, until - pos.x);
            if was_cut {
                cut.borrow_mut().push((rect, label.to_owned()));
            }
            rect
        };
        let title = |rect: Rect, label: &str, colour: Color32, until: f32| {
            fitted(
                pos2(left, rect.top() + 6.0),
                Align2::LEFT_TOP,
                label,
                FontId::proportional(12.0),
                colour,
                until,
            );
        };
        let note = |rect: Rect, label: &str, colour: Color32, until: f32| {
            fitted(
                pos2(left, rect.top() + 24.0),
                Align2::LEFT_TOP,
                label,
                FontId::proportional(t::META_SIZE),
                colour,
                until,
            );
        };
        let cell = |rect: Rect, width: f32| {
            Rect::from_min_max(
                pos2(right - width, rect.top()),
                pos2(right, rect.bottom() - t::HAIRLINE),
            )
        };

        // Ruler row: what the rows below are, and the view controls of the timeline.
        let mut x = right;
        for (glyph, label, shortcut, on, act) in [
            (
                icons::ARROWS_OUT_LINE_HORIZONTAL,
                i18n::t("rail-fit"),
                String::new(),
                false,
                Act::Fit,
            ),
            (
                icons::MAGNIFYING_GLASS_PLUS,
                i18n::t("rail-zoom-in"),
                keys::t("key-alt-wheel"),
                false,
                Act::ZoomIn,
            ),
            (
                icons::MAGNIFYING_GLASS_MINUS,
                i18n::t("rail-zoom-out"),
                keys::t("key-alt-wheel"),
                false,
                Act::ZoomOut,
            ),
            (
                icons::CROSSHAIR_SIMPLE,
                i18n::t("rail-follow"),
                String::new(),
                state.follow,
                Act::Follow,
            ),
            (
                icons::WAVEFORM,
                i18n::t("rail-show-waveform"),
                keys::label(Action::ToggleWaveform).to_owned(),
                state.wave,
                Act::Waveform,
            ),
        ] {
            let rect = Rect::from_center_size(pos2(x - 11.0, g.ruler.center().y), vec2(22.0, 20.0));
            x -= 24.0;
            if mini(
                ui,
                rect,
                // By icon, not the localized label, so a language switch keeps the id.
                Id::new(("rail-view", glyph)),
                glyph,
                on,
                &label,
                &shortcut,
            )
            .clicked()
            {
                emit(Intent::Editor(act));
            }
        }
        // The count follows the word, however long it is in this language.
        let count = view.project.channels.len().to_string();
        let count_width = widgets::text_width(ui, &count, FontId::monospace(t::META_SIZE));
        let channels = fitted(
            pos2(left, g.ruler.center().y),
            Align2::LEFT_CENTER,
            &i18n::t("rail-channels"),
            FontId::proportional(12.0),
            t::TEXT,
            x - t::GAP - count_width - 6.0,
        );
        p.text(
            pos2(channels.right() + 6.0, g.ruler.center().y),
            Align2::LEFT_CENTER,
            count,
            FontId::monospace(t::META_SIZE),
            t::DIM,
        );
        let info = ui.interact(
            Rect::from_min_max(
                pos2(g.rail.left(), g.ruler.top()),
                pos2(channels.right() + 6.0 + count_width, g.ruler.bottom()),
            ),
            Id::new("rail-priority-note"),
            Sense::hover(),
        );
        widgets::describe(info, &i18n::t("rail-priority-hint"), "");

        // Waveform row: which audio you hear behind the hitsounds.
        let stems = view.project.audio.monitor == Monitor::Stems && view.stem_ready;
        let current = if stems {
            Monitor::Stems
        } else {
            Monitor::Original
        };
        let stem_hint = if view.active_audio_differs {
            i18n::tf(
                "rail-stem-other-audio-hint",
                &[
                    (
                        "ref",
                        view.reference_audio_name.as_deref().unwrap_or("").into(),
                    ),
                    (
                        "diff",
                        view.active_audio_name.as_deref().unwrap_or("").into(),
                    ),
                ],
            )
        } else if view.stem_ready {
            i18n::t("rail-stem-hint")
        } else {
            i18n::t("rail-no-stem-hint")
        };
        let words = [
            i18n::t("rail-song"),
            i18n::t("rail-song-hint"),
            i18n::t("rail-stem"),
            stem_hint,
        ];
        let segments = [
            Segment {
                value: Monitor::Original,
                icon: "",
                label: &words[0],
                hint: &words[1],
                shortcut: keys::label(Action::ToggleMonitor),
                enabled: true,
            },
            Segment {
                value: Monitor::Stems,
                icon: "",
                label: &words[2],
                hint: &words[3],
                shortcut: if view.stem_ready {
                    keys::label(Action::ToggleMonitor)
                } else {
                    ""
                },
                enabled: !view.active_audio_differs,
            },
        ];
        // As wide as Song / Stem read in this language, so the switch never runs past
        // the rail (§15.3).
        let switch = widgets::segmented_width(ui, &segments, true);
        let until = right - switch - t::GAP;
        title(g.wave, &i18n::t("rail-listen-to"), t::TEXT, until);
        if state.wave {
            if view.active_audio_differs
                && let Some(audio_name) = view.active_audio_name.as_deref()
            {
                note(g.wave, audio_name, t::MUTED, until);
            } else {
                note(
                    g.wave,
                    &i18n::t(if stems {
                        "rail-stem-waveform"
                    } else {
                        "rail-song-waveform"
                    }),
                    t::DIM,
                    until,
                );
            }
        }
        // D-158: Stem stays clickable without a stem, and then offers to make one.
        // On a difficulty with a different audio file, Stem is disabled instead (D-193).
        let mut stem_setup = false;
        ui.scope_builder(
            UiBuilder::new()
                .id_salt("monitor-switch")
                .max_rect(cell(g.wave, switch))
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.add_enabled_ui(ready, |ui| {
                    let picked = widgets::segmented(ui, current, &segments, true);
                    match picked {
                        Some(Monitor::Stems) if !view.stem_ready && !view.active_audio_differs => {
                            stem_setup = true;
                        }
                        Some(source) => emit(Intent::Job(Job::Monitor(source))),
                        None => {}
                    }
                });
            },
        );
        if !view.stem_ready && !view.active_audio_differs {
            let popup_id = Id::new("stem-setup-popup");
            Popup::new(
                popup_id,
                ui.ctx().clone(),
                cell(g.wave, switch),
                ui.layer_id(),
            )
            .kind(PopupKind::Menu)
            .layout(Layout::top_down_justified(Align::Min))
            .gap(2.0)
            .open_memory(stem_setup.then_some(SetOpenCommand::Toggle))
            .show(|ui| {
                ui.set_width(t::MENU_WIDTH - 20.0);
                ui.label(t::display(i18n::t("rail-drum-stem"), t::TITLE_SIZE));
                if state.separating {
                    ui.label(t::meta(i18n::t("rail-separating"), t::ACCENT));
                    if ui
                        .button((t::icon(icons::STOP), i18n::t("rail-cancel")))
                        .clicked()
                    {
                        emit(Intent::CancelSeparation);
                        ui.close();
                    }
                } else if !state.runtime_ready {
                    ui.add_enabled(false, Button::new(i18n::t("rail-separate")));
                    ui.label(t::meta(crate::keys::t("rail-no-runtime"), t::WARNING));
                } else if state.model_ready {
                    if ui.button(i18n::t("rail-separate")).clicked() {
                        emit(Intent::Job(Job::Separate));
                        ui.close();
                    }
                } else if widgets::describe(
                    ui.button(i18n::t("rail-set-up-model")),
                    &i18n::t("rail-set-up-model-hint"),
                    "",
                )
                .clicked()
                {
                    emit(Intent::ShowSettings(SettingsTab::Setup));
                    ui.close();
                }
                if ui
                    .add_enabled(!state.separating, Button::new(i18n::t("rail-import-stem")))
                    .clicked()
                {
                    emit(Intent::Job(Job::ImportStem));
                    ui.close();
                }
            });
        }

        // D-179: a channel's level curve in place of the hit volume, with a way back.
        if let Some(channel) = state.level.and_then(|id| view.project.channel(id)) {
            let done = widgets::button_width(ui, &i18n::t("rail-level-done")).max(64.0);
            let until = right - done - t::GAP;
            title(
                g.volume,
                &i18n::tf(
                    "rail-level-title",
                    &[("channel", channel.name.as_str().into())],
                ),
                t::channel_color(&channel.color),
                until,
            );
            note(g.volume, &i18n::t("rail-level-note"), t::DIM, until);
            ui.scope_builder(
                UiBuilder::new()
                    .id_salt("volume-level-done")
                    .max_rect(cell(g.volume, done))
                    .layout(Layout::right_to_left(Align::Center)),
                |ui| {
                    let response = ui.add(Button::new(i18n::t("rail-level-done")));
                    if widgets::describe(response, &i18n::t("rail-level-done-hint"), "").clicked() {
                        emit(Intent::Editor(Act::EditLevel(None)));
                    }
                },
            );
        } else {
            // Volume row: the envelope every hit's volume follows (D-44).
            let own = view
                .layer
                .file
                .as_deref()
                .and_then(|file| view.project.diff(file))
                .filter(|diff| diff.volume.is_some());
            let use_shared = widgets::button_width(ui, &i18n::t("rail-use-shared")).max(96.0);
            let until = if own.is_some() {
                right - use_shared - t::GAP
            } else {
                right
            };
            title(g.volume, &i18n::t("rail-hit-volume"), t::TEXT, until);
            note(
                g.volume,
                &i18n::t(if own.is_some() {
                    "rail-own-curve"
                } else {
                    "rail-shared-curve"
                }),
                if own.is_some() { t::DIFFICULTY } else { t::DIM },
                until,
            );
            if own.is_some() {
                ui.scope_builder(
                    UiBuilder::new()
                        .id_salt("volume-shared")
                        .max_rect(cell(g.volume, use_shared))
                        .layout(Layout::right_to_left(Align::Center)),
                    |ui| {
                        let response =
                            ui.add_enabled(ready, Button::new(i18n::t("rail-use-shared")));
                        if widgets::describe(response, &i18n::t("rail-use-shared-hint"), "")
                            .clicked()
                        {
                            edit(
                                emit,
                                Edit::SetVolume {
                                    diff: view.layer.file.clone(),
                                    points: None,
                                },
                            );
                        }
                    },
                );
            }
        }

        // Objects row on Base: a read-only guide of a reference difficulty's objects, in
        // neutral chrome so Base never looks like a difficulty layer (D-154).
        if g.objects.height() > 0.0 && view.layer.file.is_none() {
            let resolved = super::canvas::guide_file(state.guide.as_deref(), view);
            fitted(
                pos2(left, g.objects.center().y),
                Align2::LEFT_CENTER,
                &i18n::t("rail-guide"),
                FontId::proportional(12.0),
                t::MUTED,
                right - 112.0 - t::GAP,
            );
            let diff_label = |file: &str| {
                view.project
                    .diff(file)
                    .map_or_else(|| file.to_owned(), |diff| diff.label.clone())
            };
            ui.scope_builder(
                UiBuilder::new()
                    .id_salt("guide-picker")
                    .max_rect(cell(g.objects, 112.0))
                    .layout(Layout::right_to_left(Align::Center)),
                |ui| {
                    ui.add_enabled_ui(ready, |ui| {
                        let shown = resolved.map_or_else(|| i18n::t("rail-guide-off"), diff_label);
                        let picker = egui::ComboBox::from_id_salt("guide-diff")
                            .selected_text(t::meta(shown, t::MUTED))
                            .width(88.0)
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(resolved.is_none(), i18n::t("rail-guide-off"))
                                    .clicked()
                                {
                                    guide_pick = Some(Some(String::new()));
                                }
                                for diff in &view.project.diffs {
                                    if !view
                                        .guides
                                        .get(&diff.file)
                                        .is_some_and(|times| !times.is_empty())
                                    {
                                        continue;
                                    }
                                    let active = resolved == Some(diff.file.as_str());
                                    if ui.selectable_label(active, &diff.label).clicked() {
                                        guide_pick = Some(Some(diff.file.clone()));
                                    }
                                }
                            })
                            .response;
                        widgets::describe(picker, &i18n::t("rail-guide-hint"), "");
                    });
                },
            );
        } else if g.objects.height() > 0.0 {
            // Objects row: only in a difficulty layer (D-50).
            fitted(
                pos2(left, g.objects.center().y),
                Align2::LEFT_CENTER,
                &i18n::t("rail-objects"),
                FontId::proportional(12.0),
                t::DIFFICULTY,
                right - 5.0 * 19.0 - t::GAP,
            );
            let mut x = right;
            for (mark, label, colour) in [
                (icons::DOT, "rail-legend-tick", t::TICK_HIT),
                (icons::X, "rail-legend-empty", t::EMPTY_HIT),
                (icons::MINUS, "rail-legend-muted", t::MUTED_HIT),
                (icons::CARET_RIGHT, "rail-legend-fallback", t::FALLBACK),
                (icons::CHECK, "rail-legend-matched", t::MATCHED),
            ] {
                let rect =
                    Rect::from_center_size(pos2(x - 9.0, g.objects.center().y), vec2(18.0, 18.0));
                x -= 19.0;
                let response = ui.interact(rect, Id::new(("legend", mark)), Sense::hover());
                p.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    mark,
                    FontId::new(12.0, t::icon_family()),
                    colour,
                );
                widgets::describe(response, &i18n::t(label), "");
            }
        }
        // D-181: the Clips strip's label, on its first row beside the active-pattern
        // pill the timeline draws (D-206).
        if g.clips.height() > 0.0 {
            fitted(
                pos2(left, g.clips.top() + t::CLIPS_HEIGHT / 2.0),
                Align2::LEFT_CENTER,
                &i18n::t("rail-clips"),
                FontId::proportional(12.0),
                t::MUTED,
                right - super::clips::PILL_WIDTH - t::GAP,
            );
        }
        for y in [
            g.ruler.bottom(),
            g.wave.bottom(),
            g.volume.bottom(),
            g.objects.bottom(),
            g.clips.bottom(),
        ] {
            p.hline(g.rail.x_range(), y - t::HAIRLINE, t::stroke(t::EDGE));
        }
        for (i, (rect, text)) in cut.into_inner().into_iter().enumerate() {
            ui.interact(rect, Id::new(("rail-cut-label", i)), Sense::hover())
                .on_hover_text(text);
        }
        guide_pick
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "a rack row shares the row geometry and the edit context"
    )]
    fn row(
        &mut self,
        ui: &mut Ui,
        canvas: &Canvas<'_>,
        row: usize,
        state: &RailState,
        any_solo: bool,
        rect: Rect,
        emit: Emit<'_>,
    ) {
        let view = canvas.view;
        let channel = &view.project.channels[row];
        let color = t::channel_color(&channel.color);
        // D-184: a tall row keeps its controls at the default height, at its top.
        let rect = Rect::from_min_size(
            rect.min,
            vec2(rect.width(), rect.height().min(t::ROW_HEIGHT)),
        );
        let y = rect.center().y;
        let mut x = rect.left() + t::SMALL;
        let mut take = |width: f32, height: f32| {
            let cell = Rect::from_center_size(pos2(x + width / 2.0, y), vec2(width, height));
            x += width + 2.0;
            cell
        };

        let grip = ui.interact(take(14.0, 22.0), ui.id().with("grip"), Sense::drag());
        grip.widget_info(|| {
            WidgetInfo::labeled(
                WidgetType::Other,
                ui.is_enabled(),
                i18n::tf("rail-reorder", &[("channel", channel.name.as_str().into())]),
            )
        });
        ui.painter().text(
            grip.rect.center(),
            Align2::CENTER_CENTER,
            icons::DOTS_SIX_VERTICAL,
            FontId::new(14.0, t::icon_family()),
            if grip.hovered() {
                t::MUTED
            } else {
                t::EDGE_STRONG
            },
        );
        grip.dnd_set_drag_payload(DragItem::Channel(channel.id));
        widgets::describe(
            grip.on_hover_cursor(CursorIcon::Grab),
            &i18n::t("rail-reorder-hint"),
            "",
        );

        // Mute light: lit while the channel is audible, flashing as its hits play.
        let audible = !canvas.all_muted && !channel.muted && (!any_solo || channel.solo);
        let glow = if audible && canvas.clock.playing && !canvas.reduced {
            let hits = &view.layer.lanes[row].hits;
            let played = hits.partition_point(|&time| f64::from(time) <= canvas.clock.position_ms);
            played.checked_sub(1).map_or(0.0, |i| {
                let age = canvas.clock.position_ms - f64::from(hits[i]);
                (1.0 - age / (t::HIT_PULSE_MS * canvas.clock.rate.max(0.25))).clamp(0.0, 1.0) as f32
            })
        } else {
            0.0
        };
        let led = widgets::led(
            ui,
            take(16.0, 22.0),
            ui.id().with("mute"),
            audible,
            glow,
            t::ACCENT,
        );
        led.widget_info(|| {
            WidgetInfo::selected(
                WidgetType::Button,
                ui.is_enabled(),
                channel.muted,
                i18n::tf(
                    "rail-mute-channel",
                    &[("channel", channel.name.as_str().into())],
                ),
            )
        });
        if led.clicked() || led.secondary_clicked() {
            let solo = led.secondary_clicked();
            edit(
                emit,
                Edit::SetMonitor {
                    id: channel.id,
                    muted: if solo { channel.muted } else { !channel.muted },
                    solo: if solo { !channel.solo } else { channel.solo },
                },
            );
        }
        if led.contains_pointer() {
            widgets::hint(
                ui.ctx(),
                Hint::new(i18n::t(if channel.muted {
                    "rail-muted-hint"
                } else {
                    "rail-audible"
                }))
                .key(i18n::t("key-click"), i18n::t("rail-do-mute"))
                .key(i18n::t("key-right-click"), i18n::t("rail-do-solo")),
            );
        }

        let solo = ui.interact(take(18.0, 18.0), ui.id().with("solo"), Sense::click());
        solo.widget_info(|| {
            WidgetInfo::selected(
                WidgetType::Button,
                ui.is_enabled(),
                channel.solo,
                i18n::tf(
                    "rail-solo-channel",
                    &[("channel", channel.name.as_str().into())],
                ),
            )
        });
        let (fill, text) = if channel.solo {
            (t::WARNING.gamma_multiply(0.22), t::WARNING)
        } else if solo.hovered() {
            (t::HOVER, t::TEXT)
        } else {
            (Color32::TRANSPARENT, t::DIM)
        };
        ui.painter().rect_filled(solo.rect, t::SMALL, fill);
        ui.painter().text(
            solo.rect.center(),
            Align2::CENTER_CENTER,
            i18n::t("rail-solo-letter"),
            FontId::monospace(t::META_SIZE),
            text,
        );
        if widgets::describe(solo, &i18n::t("rail-solo-hint"), "").clicked() {
            edit(
                emit,
                Edit::SetMonitor {
                    id: channel.id,
                    muted: channel.muted,
                    solo: !channel.solo,
                },
            );
        }

        x += 2.0;
        let (knob, shown, commit) = widgets::knob(
            ui,
            Rect::from_center_size(pos2(x + 11.0, y), vec2(22.0, 22.0)),
            ui.id().with("volume"),
            channel.volume.clamp(0.0, 1.0),
            1.0,
            color,
        );
        x += 22.0 + t::GAP;
        knob.widget_info(|| {
            WidgetInfo::labeled(
                WidgetType::Slider,
                ui.is_enabled(),
                i18n::tf(
                    "rail-volume-of",
                    &[("channel", channel.name.as_str().into())],
                ),
            )
        });
        // D-205: a right-click types an exact value; a double-click still resets.
        let entry = Id::new(("rail-volume-entry", channel.id));
        knob.context_menu(|ui| {
            if ui.button(i18n::t("rail-set-volume")).clicked() {
                ui.ctx()
                    .data_mut(|data| data.insert_temp(entry.with("fresh"), true));
                ui.close();
            }
        });
        let typed = if ui.is_enabled() {
            volume_entry(ui.ctx(), entry, knob.rect, channel, shown)
        } else {
            ui.data_mut(|data| data.remove::<bool>(entry.with("fresh")));
            widgets::cancel_percent_entry(ui.ctx(), entry);
            None
        };
        let typing = widgets::percent_entry_open(ui.ctx(), entry);
        if knob.contains_pointer() || knob.dragged() {
            widgets::hint(
                ui.ctx(),
                Hint::new(i18n::tf(
                    "rail-channel-volume",
                    &[("volume", (shown * 100.0).round().into())],
                ))
                .key(i18n::t("key-drag"), i18n::t("rail-do-change"))
                .key(keys::t("key-shift-drag"), i18n::t("rail-do-fine"))
                .key(i18n::t("key-double-click"), i18n::t("rail-do-reset"))
                .key(i18n::t("key-right-click"), i18n::t("mixer-do-type")),
            );
            if !typing {
                knob_readout(ui.ctx(), entry, knob.rect, shown);
            }
        }
        if let Some(volume) = commit.or(typed) {
            let mut props = ChannelProps::from(channel);
            props.volume = volume;
            edit(
                emit,
                Edit::SetChannel {
                    id: channel.id,
                    props,
                },
            );
        }

        let wide = rect.width() >= 280.0;
        // D-157: a narrow rack keeps a compact slot pill (`D·N`) instead of no chip at all.
        let chip_width = if wide { 96.0 } else { 36.0 };
        let name = Rect::from_min_max(
            pos2(x, rect.top() + 3.0),
            pos2(
                rect.right() - t::GAP - chip_width - t::SMALL,
                rect.bottom() - 4.0,
            ),
        );
        self.name(ui, view, channel, row, state, name, emit);
        let chip = Rect::from_min_max(
            pos2(rect.right() - t::GAP - chip_width, rect.top() + 5.0),
            pos2(rect.right() - t::GAP, rect.bottom() - 6.0),
        );
        let response = ui.interact(chip, ui.id().with("slot"), Sense::click());
        response.widget_info(|| {
            WidgetInfo::labeled(
                WidgetType::Button,
                ui.is_enabled(),
                i18n::tf("rail-slot-of", &[("channel", channel.name.as_str().into())]),
            )
        });
        ui.painter().rect(
            chip,
            t::SMALL,
            t::INSET,
            t::stroke(if response.hovered() {
                t::EDGE_STRONG
            } else {
                t::EDGE
            }),
            StrokeKind::Inside,
        );
        if wide {
            let mut job = LayoutJob::default();
            let font = FontId::proportional(t::META_SIZE);
            job.append(
                set_name(channel.sample_set),
                0.0,
                TextFormat::simple(font.clone(), t::TEXT),
            );
            job.append(
                sound_name(channel.hitsound),
                4.0,
                TextFormat::simple(font, t::MUTED),
            );
            job.wrap = TextWrapping::truncate_at_width((chip.width() - 12.0).max(0.0));
            let galley = ui.painter().layout_job(job);
            ui.painter().galley(
                pos2(chip.left() + 6.0, chip.center().y - galley.size().y / 2.0),
                galley,
                t::TEXT,
            );
        } else {
            ui.painter().text(
                chip.center(),
                Align2::CENTER_CENTER,
                slot_code(channel.sample_set, channel.hitsound),
                FontId::monospace(t::META_SIZE),
                t::TEXT,
            );
        }
        if response.contains_pointer() {
            widgets::hint(
                ui.ctx(),
                Hint::new(i18n::tf(
                    "rail-plays-as",
                    &[(
                        "file",
                        slot_file(channel.sample_set, channel.hitsound).into(),
                    )],
                ))
                .key(i18n::t("key-click"), i18n::t("rail-do-choose-slot")),
            );
        }
        slot_popup(&response, &view.project.channels, channel, emit);
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "inline row control shares the row geometry and edit context"
    )]
    fn name(
        &mut self,
        ui: &mut Ui,
        view: &ProjectView,
        channel: &Channel,
        row: usize,
        state: &RailState,
        rect: Rect,
        emit: Emit<'_>,
    ) {
        if let Some(rename) = self
            .rename
            .as_mut()
            .filter(|rename| rename.id == channel.id)
        {
            let response = ui.put(
                rect,
                TextEdit::singleline(&mut rename.draft)
                    .id(ui.id().with("rename"))
                    .desired_width(rect.width()),
            );
            let just_opened = rename.focus;
            if just_opened {
                rename.focus = false;
                response.request_focus();
            }
            if !just_opened {
                let escape = ui.input(|i| i.key_pressed(Key::Escape));
                let enter = ui.input(|i| i.key_pressed(Key::Enter));
                if escape || response.lost_focus() || enter {
                    let new = rename.draft.trim();
                    if !escape && !new.is_empty() && new != channel.name {
                        let mut props = ChannelProps::from(channel);
                        props.name = new.into();
                        edit(
                            emit,
                            Edit::SetChannel {
                                id: channel.id,
                                props,
                            },
                        );
                    }
                    self.rename = None;
                }
            }
            return;
        }
        // The channel button: FL's coloured name plate. Click selects, double-click renames.
        let response = ui.interact(rect, ui.id().with("name"), Sense::click());
        response.widget_info(|| {
            WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), &channel.name)
        });
        // D-134: hits whose sample set is merged get an amber mark at the plate's end.
        let merges = view
            .layer
            .merge_counts
            .get(&channel.id)
            .copied()
            .unwrap_or(0);
        let badge = (merges > 0).then(|| merge_badge_rect(rect, merges));
        let color = t::channel_color(&channel.color);
        let selected = state.selected == Some(channel.id);
        let tint = if selected {
            0.34
        } else if response.hovered() {
            0.26
        } else {
            0.16
        };
        let p = ui.painter();
        p.rect(
            rect,
            t::SMALL,
            t::RAISED.lerp_to_gamma(color, tint),
            t::stroke(if selected {
                color
            } else {
                t::EDGE.lerp_to_gamma(color, 0.25)
            }),
            StrokeKind::Inside,
        );
        p.rect_filled(
            Rect::from_min_max(
                rect.left_top() + vec2(2.0, 2.0),
                rect.left_bottom() + vec2(5.0, -2.0),
            ),
            1,
            if channel.muted {
                color.gamma_multiply(0.4)
            } else {
                color
            },
        );
        let mut left = rect.left() + 10.0;
        if channel.is_instrument() {
            // The keys icon marks an instrument channel (design.md §12.4).
            p.text(
                pos2(left, rect.center().y),
                Align2::LEFT_CENTER,
                icons::PIANO_KEYS,
                FontId::new(t::META_SIZE + 1.0, t::icon_family()),
                if channel.muted { t::DIM } else { t::MUTED },
            );
            left += t::META_SIZE + 5.0;
        }
        // D-187: the channel's rule and volume curve, before the merge badge, where the
        // plate has room for them beside some of the name.
        let marks = state_marks(channel);
        let end = badge.map_or(rect.right() - 3.0, |badge| badge.left() - 2.0);
        let end = if !marks.is_empty() && end - left >= 40.0 + STATE_MARK * marks.len() as f32 {
            paint_state_marks(
                p,
                &marks,
                end,
                rect.center().y,
                if channel.muted { t::DIM } else { t::MUTED },
            )
        } else {
            end
        };
        let mut job = LayoutJob::simple_singleline(
            channel.name.clone(),
            FontId::proportional(t::BODY_SIZE),
            if channel.muted { t::MUTED } else { t::TEXT },
        );
        job.wrap = TextWrapping::truncate_at_width((end - left - 3.0).max(0.0));
        let galley = p.layout_job(job);
        p.galley(
            pos2(left, rect.center().y - galley.size().y / 2.0),
            galley,
            t::TEXT,
        );
        let on_badge = badge
            .is_some_and(|badge| merge_badge(ui, badge, channel, merges, emit).contains_pointer());
        if response.clicked() {
            emit(Intent::SelectChannel(channel.id));
        }
        if response.double_clicked() {
            self.start_rename(channel);
            ui.ctx().request_repaint();
        }
        response.context_menu(|ui| {
            channel_menu(ui, view, row, state.range, self.library.as_deref(), emit)
        });
        // While something is dragged, the row's drop hint speaks instead (D-191).
        let dragging = egui::DragAndDrop::has_any_payload(ui.ctx());
        if response.contains_pointer() && !on_badge && !dragging {
            let mut line = format!(
                "{}  ·  {}  ·  {}",
                channel.name,
                slot_label(channel),
                sound_label(channel)
            );
            for (_, words) in &marks {
                line.push_str("  ·  ");
                line.push_str(words);
            }
            widgets::hint(
                ui.ctx(),
                Hint::new(line)
                    .key(i18n::t("key-click"), i18n::t("rail-do-select"))
                    .key(i18n::t("key-double-click"), i18n::t("rail-do-rename"))
                    .key(i18n::t("key-right-click"), i18n::t("rail-do-menu")),
            );
        }
    }
}

/// The marks a channel's row shows for what it does beyond its slot (D-187): its *On
/// shared hits* rule when that isn't Keep (D-178), and a volume curve (D-179). Each is
/// an icon and the words for it.
pub(super) fn state_marks(channel: &Channel) -> Vec<(&'static str, String)> {
    let mut marks = Vec::new();
    match channel.stacked {
        hs_core::Stacked::Keep => {}
        hs_core::Stacked::Drop => marks.push((icons::SPEAKER_SIMPLE_X, i18n::t("rail-state-drop"))),
        hs_core::Stacked::Mix => marks.push((icons::ARROWS_MERGE, i18n::t("rail-state-mix"))),
    }
    if !channel.level.is_empty() {
        marks.push((icons::CHART_LINE, i18n::t("rail-state-curve")));
    }
    marks
}

/// The width one state mark takes, in points (D-187).
pub(super) const STATE_MARK: f32 = 13.0;

/// Draws state marks right-aligned to end at `right`, returning where they begin.
pub(super) fn paint_state_marks(
    painter: &egui::Painter,
    marks: &[(&'static str, String)],
    right: f32,
    y: f32,
    colour: Color32,
) -> f32 {
    let mut x = right;
    for (icon, _) in marks.iter().rev() {
        x -= STATE_MARK;
        painter.text(
            pos2(x + STATE_MARK / 2.0, y),
            Align2::CENTER_CENTER,
            *icon,
            FontId::new(t::META_SIZE + 1.0, t::icon_family()),
            colour,
        );
    }
    x
}

/// Where a name plate's merge mark goes (D-134). Too narrow a plate keeps only the icon.
fn merge_badge_rect(plate: Rect, count: usize) -> Rect {
    let width = if plate.width() >= 96.0 {
        24.0 + 6.5 * count.to_string().len() as f32
    } else {
        20.0
    };
    Rect::from_min_max(
        pos2(plate.right() - 3.0 - width, plate.top() + 3.0),
        pos2(plate.right() - 3.0, plate.bottom() - 3.0),
    )
}

/// The amber mark at the end of a name plate counting the channel's hits whose sample
/// set is merged into a higher channel's (D-134). A click goes to the next one.
fn merge_badge(ui: &Ui, rect: Rect, channel: &Channel, count: usize, emit: Emit<'_>) -> Response {
    let label = count.to_string();
    // The badge's width shows whether the count fitted.
    let counted = rect.width() > 20.0;
    let response = ui.interact(rect, ui.id().with("merges"), Sense::click());
    let args = [
        ("count", count.into()),
        ("channel", channel.name.as_str().into()),
    ];
    response.widget_info(|| {
        WidgetInfo::labeled(
            WidgetType::Button,
            ui.is_enabled(),
            i18n::tf("rail-merged-label", &args),
        )
    });
    let p = ui.painter();
    p.rect_filled(
        rect,
        t::SMALL,
        t::WARNING.gamma_multiply(if response.hovered() { 0.3 } else { 0.16 }),
    );
    let icon = FontId::new(t::META_SIZE + 1.0, t::icon_family());
    if counted {
        p.text(
            pos2(rect.left() + 5.0, rect.center().y),
            Align2::LEFT_CENTER,
            icons::STACK,
            icon,
            t::WARNING,
        );
        p.text(
            pos2(rect.right() - 5.0, rect.center().y),
            Align2::RIGHT_CENTER,
            label,
            FontId::proportional(t::META_SIZE),
            t::WARNING,
        );
    } else {
        p.text(
            rect.center(),
            Align2::CENTER_CENTER,
            icons::STACK,
            icon,
            t::WARNING,
        );
    }
    if response.contains_pointer() {
        widgets::hint(
            ui.ctx(),
            Hint::new(i18n::tf("rail-merged-hint", &args))
                .key(i18n::t("key-click"), i18n::t("rail-do-next")),
        );
    }
    if response.clicked() {
        emit(Intent::Editor(Act::NextMerge(channel.id)));
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

fn mini(
    ui: &Ui,
    rect: Rect,
    id: Id,
    glyph: &str,
    on: bool,
    label: &str,
    shortcut: &str,
) -> Response {
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::Button, true, on, label));
    let fill = if on {
        t::ACCENT_SURFACE
    } else if response.hovered() {
        t::HOVER
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, t::SMALL, fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        glyph,
        FontId::new(15.0, t::icon_family()),
        if on {
            t::ACCENT
        } else if response.hovered() {
            t::TEXT
        } else {
            t::MUTED
        },
    );
    widgets::describe(response, label, shortcut)
}

/// What a channel sounds with: its sample file, or an instrument's kit or SoundFont.
pub fn sound_label(channel: &Channel) -> String {
    match &channel.instrument {
        _ if !channel.is_instrument() => sample_name(&channel.sample),
        None => i18n::t("rail-no-instrument"),
        Some(InstrumentSource::Kit(kit)) => {
            i18n::tf("rail-kit-named", &[("kit", kit.name.as_str().into())])
        }
        Some(InstrumentSource::SoundFont(sf)) => format!(
            "{} {}:{}",
            sf.path.file_stem().map_or_else(
                || i18n::t("channel-soundfont"),
                |stem| stem.to_string_lossy().into_owned()
            ),
            sf.bank,
            sf.preset
        ),
    }
}

pub fn sample_name(sample: &SampleSource) -> String {
    match sample {
        SampleSource::SkinDefault => i18n::t("rail-skin-sample"),
        SampleSource::File { path } => path
            .file_name()
            .and_then(|name| name.to_str())
            .map_or_else(|| i18n::t("rail-sample"), str::to_owned),
    }
}

/// An osu! sample set's name. These are osu! terms, kept as the game and the `.osu`
/// file spell them in every language (D-153).
pub fn set_name(set: SampleSet) -> &'static str {
    match set {
        SampleSet::Auto => "Auto",
        SampleSet::Normal => "Normal",
        SampleSet::Soft => "Soft",
        SampleSet::Drum => "Drum",
    }
}

/// An osu! hitsound's name, an osu! term kept in every language (D-153).
pub fn sound_name(sound: Hitsound) -> &'static str {
    match sound {
        Hitsound::Normal => "Normal",
        Hitsound::Whistle => "Whistle",
        Hitsound::Finish => "Finish",
        Hitsound::Clap => "Clap",
    }
}

pub fn slot_label(channel: &Channel) -> String {
    format!(
        "{} · {}",
        set_name(channel.sample_set),
        sound_name(channel.hitsound)
    )
}

/// The osu! sample file name a slot stands for, such as `soft-hitwhistle`.
pub fn slot_file(set: SampleSet, sound: Hitsound) -> String {
    format!(
        "{}-hit{}",
        set_name(set).to_lowercase(),
        sound_name(sound).to_lowercase()
    )
}

/// osu!'s slot matrix: sample sets down, sounds across. One click picks a slot. A cell
/// that other channels already use carries a dot in each of their colours and names them
/// on hover, in priority order (D-157). It never auditions skin defaults (D-157).
pub fn slot_matrix(ui: &mut Ui, channels: &[Channel], channel: &Channel, emit: Emit<'_>) -> bool {
    let mut picked = false;
    egui::Grid::new(("osu-slot-matrix", channel.id))
        .spacing(vec2(3.0, 3.0))
        .min_col_width(0.0)
        .show(ui, |ui| {
            ui.label("");
            for sound in Hitsound::ALL {
                ui.add_sized(
                    vec2(50.0, 14.0),
                    egui::Label::new(t::meta(sound_name(sound), t::MUTED)),
                );
            }
            ui.end_row();
            for set in SETS {
                ui.add_sized(
                    vec2(46.0, 22.0),
                    egui::Label::new(t::meta(set_name(set), t::MUTED)),
                );
                for sound in Hitsound::ALL {
                    let selected = channel.sample_set == set && channel.hitsound == sound;
                    let (cell, response) = ui.allocate_exact_size(vec2(50.0, 22.0), Sense::click());
                    let (fill, edge) = if selected {
                        (t::ACCENT_SURFACE, t::ACCENT)
                    } else if response.hovered() {
                        (t::HOVER, t::EDGE_STRONG)
                    } else {
                        (t::RAISED, t::EDGE)
                    };
                    ui.painter()
                        .rect(cell, t::SMALL, fill, t::stroke(edge), StrokeKind::Inside);
                    if selected {
                        ui.painter().circle_filled(cell.center(), 4.0, t::ACCENT);
                    }
                    let others = slot_sharers(channels, channel, set, sound);
                    for (i, other) in others.iter().take(3).enumerate() {
                        ui.painter().circle_filled(
                            pos2(cell.right() - 5.0 - i as f32 * 5.5, cell.bottom() - 5.0),
                            2.2,
                            t::channel_color(&other.color),
                        );
                    }
                    let mut description = slot_file(set, sound);
                    if !others.is_empty() {
                        let names: Vec<String> = others.iter().map(|o| o.name.clone()).collect();
                        description = i18n::tf(
                            "rail-slot-shared",
                            &[
                                ("file", description.into()),
                                ("channels", crate::notices::list(&names).into()),
                            ],
                        );
                    }
                    response.widget_info(|| {
                        WidgetInfo::selected(
                            WidgetType::RadioButton,
                            ui.is_enabled(),
                            selected,
                            description.clone(),
                        )
                    });
                    if widgets::describe(response, &description, "").clicked() && !selected {
                        let mut props = ChannelProps::from(channel);
                        props.sample_set = set;
                        props.hitsound = sound;
                        edit(
                            emit,
                            Edit::SetChannel {
                                id: channel.id,
                                props,
                            },
                        );
                        picked = true;
                    }
                }
                ui.end_row();
            }
        });
    picked
}

/// The other channels exported to a slot, in rack (priority) order (D-157).
pub(super) fn slot_sharers<'a>(
    channels: &'a [Channel],
    channel: &Channel,
    set: SampleSet,
    sound: Hitsound,
) -> Vec<&'a Channel> {
    channels
        .iter()
        .filter(|other| {
            other.id != channel.id && other.sample_set == set && other.hitsound == sound
        })
        .collect()
}

/// The 2-letter slot code of a narrow rack row's pill, such as `D·N` for Drum Normal.
pub(super) fn slot_code(set: SampleSet, sound: Hitsound) -> String {
    let set = match set {
        SampleSet::Auto => 'A',
        SampleSet::Normal => 'N',
        SampleSet::Soft => 'S',
        SampleSet::Drum => 'D',
    };
    let sound = match sound {
        Hitsound::Normal => 'N',
        Hitsound::Whistle => 'W',
        Hitsound::Finish => 'F',
        Hitsound::Clap => 'C',
    };
    format!("{set}·{sound}")
}

pub fn slot_popup(response: &Response, channels: &[Channel], channel: &Channel, emit: Emit<'_>) {
    Popup::menu(response).show(|ui| {
        ui.label(t::display(
            i18n::t("channel-hitsound-in-osu"),
            t::TITLE_SIZE,
        ));
        if slot_matrix(ui, channels, channel, emit) {
            ui.close();
        }
        widgets::help(ui, &i18n::t("rail-slot-help"));
    });
}

/// What *Add channel* offers: a sample channel, or an instrument from a library kit,
/// a kit folder or a SoundFont preset (D-115).
fn add_channel_items(ui: &mut Ui, rail: &Rail, emit: Emit<'_>) {
    ui.set_min_width(t::MENU_WIDTH - 40.0);
    if ui.button(i18n::t("rail-sample-channel")).clicked() {
        emit(Intent::Job(Job::AddChannel));
        ui.close();
    }
    // D-155: four skin-sample channels in one undo step.
    if ui.button(i18n::t("rail-starter-kit")).clicked() {
        emit(Intent::Job(Job::AddStarterKit));
        ui.close();
    }
    kit_menu(
        ui,
        rail.library.as_deref(),
        None,
        &i18n::t("rail-instrument-from-kit"),
        emit,
    );
    soundfont_menu(
        ui,
        &rail.soundfonts,
        PresetFor::Channel(None),
        &i18n::t("rail-instrument-from-soundfont"),
        emit,
    );
}

/// A menu of the library's keysound kits (D-99), then *Choose folder…*. Picking one
/// uses it on `channel`, or on a new instrument channel when that's `None`.
pub(super) fn kit_menu(
    ui: &mut Ui,
    library: Option<&hs_session::library::Libraries>,
    channel: Option<ChannelId>,
    label: &str,
    emit: Emit<'_>,
) {
    kit_menu_with(ui, library, label, emit, |path| {
        Some(Intent::Job(Job::UseKit { channel, path }))
    });
}

/// The kit menu with its own action: `pick` turns a kit folder, or `None` for
/// *Choose folder…*, into what to do. *Choose folder…* shows only when `pick(None)`
/// does something.
pub(super) fn kit_menu_with(
    ui: &mut Ui,
    library: Option<&hs_session::library::Libraries>,
    label: &str,
    emit: Emit<'_>,
    pick: impl Fn(Option<std::path::PathBuf>) -> Option<Intent>,
) {
    ui.menu_button(label, |ui| {
        ui.set_min_width(t::MENU_WIDTH - 40.0);
        let kits = library_kits(library);
        if kits.is_empty() {
            ui.label(t::muted(i18n::t("rail-no-kits")));
        }
        egui::ScrollArea::vertical()
            .max_height(360.0)
            .show(ui, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                for (path, name, summary) in kits {
                    let button = Button::new(name).right_text(t::meta(summary, t::MUTED));
                    if ui.add(button).clicked() {
                        if let Some(intent) = pick(Some(path)) {
                            emit(intent);
                        }
                        ui.close();
                    }
                }
            });
        if let Some(intent) = pick(None) {
            ui.separator();
            if ui.button(i18n::t("rail-choose-folder")).clicked() {
                emit(intent);
                ui.close();
            }
        }
    });
}

/// Every kit in the library folders as (folder, name, summary), named as the Browser
/// names it: *Piano › Half* for a kit kept in one subfolder (D-114).
pub(super) fn library_kits(
    library: Option<&hs_session::library::Libraries>,
) -> Vec<(std::path::PathBuf, String, String)> {
    library
        .into_iter()
        .flatten()
        .flat_map(|folder| {
            folder.kits.iter().map(|kit| {
                let path = super::library::kit_path(&folder.root, &kit.path);
                let name = path.file_name().map_or_else(
                    || path.display().to_string(),
                    |n| n.to_string_lossy().into_owned(),
                );
                let name = match &kit.inner {
                    Some(inner) => format!("{name} › {inner}"),
                    None => name,
                };
                (path, name, kit_summary(kit))
            })
        })
        .collect()
}

/// A kit's keys in the user's language, such as *88 keys · A1–C9 · 2 lengths* (D-153).
pub(super) fn kit_summary(kit: &hs_session::keysounds::KitFolder) -> String {
    let keys = match &kit.range {
        Some((low, high)) => i18n::tf(
            "kit-keys-range",
            &[
                ("count", kit.keys.into()),
                ("low", low.as_str().into()),
                ("high", high.as_str().into()),
            ],
        ),
        None => i18n::tf("kit-keys", &[("count", kit.keys.into())]),
    };
    if kit.variants > 1 {
        i18n::tf(
            "kit-lengths",
            &[("keys", keys.into()), ("count", kit.variants.into())],
        )
    } else {
        keys
    }
}

/// A menu of the SoundFonts in App settings (D-100), then *Add SoundFont…*. Picking
/// one opens the searchable preset picker for `target` (D-116); adding one opens it
/// once the file is in the list.
pub(super) fn soundfont_menu(
    ui: &mut Ui,
    soundfonts: &SoundFonts,
    target: PresetFor,
    label: &str,
    emit: Emit<'_>,
) {
    ui.menu_button(label, |ui| {
        ui.set_min_width(t::MENU_WIDTH - 40.0);
        if soundfonts.is_empty() {
            ui.label(t::muted(i18n::t("rail-no-soundfonts")));
        }
        for (index, (path, presets)) in soundfonts.iter().enumerate() {
            let name = path.file_stem().map_or_else(
                || path.display().to_string(),
                |stem| stem.to_string_lossy().into_owned(),
            );
            match presets {
                Ok(presets) => {
                    let button = Button::new(name).right_text(t::meta(
                        i18n::tf("rail-presets", &[("count", presets.len().into())]),
                        t::MUTED,
                    ));
                    if ui.add(button).clicked() {
                        emit(Intent::Editor(Act::PickPreset(index, target)));
                        ui.close();
                    }
                }
                Err(error) => {
                    ui.add_enabled(false, Button::new(name))
                        .on_disabled_hover_text(error);
                }
            }
        }
        ui.separator();
        if ui.button(i18n::t("rail-add-soundfont")).clicked() {
            emit(Intent::Job(Job::AddSoundFont(Some(target))));
            ui.close();
        }
    });
}

/// The channel menu's items for a sample channel's file.
fn sample_items(ui: &mut Ui, channel: &Channel, emit: Emit<'_>) {
    if ui.button(i18n::t("rail-preview-sample")).clicked() {
        emit(Intent::Job(Job::AuditionChannel(channel.id)));
        ui.close();
    }
    if ui.button(i18n::t("rail-choose-sample")).clicked() {
        emit(Intent::Job(Job::UseSample {
            channel: Some(channel.id),
            path: None,
        }));
        ui.close();
    }
    // D-189: a load trims silence; a sound whose quiet start or tail was wanted can be
    // chosen again and kept whole.
    if widgets::describe(
        ui.button(i18n::t("rail-choose-sample-whole")),
        &i18n::t("rail-choose-sample-whole-hint"),
        "",
    )
    .clicked()
    {
        emit(Intent::Job(Job::UseSampleWhole(channel.id)));
        ui.close();
    }
    if channel.sample != SampleSource::SkinDefault
        && ui.button(i18n::t("rail-use-skin-sample")).clicked()
    {
        let mut props = ChannelProps::from(channel);
        props.sample = SampleSource::SkinDefault;
        props.sample_fx = crate::worker::replaced_sample_fx(props.sample_fx);
        edit(
            emit,
            Edit::SetChannel {
                id: channel.id,
                props,
            },
        );
        ui.close();
    }
}

fn channel_menu(
    ui: &mut Ui,
    view: &ProjectView,
    row: usize,
    range: Option<TimeRange>,
    library: Option<&hs_session::library::Libraries>,
    emit: Emit<'_>,
) {
    let channel = &view.project.channels[row];
    ui.set_min_width(t::MENU_WIDTH - 40.0);
    ui.spacing_mut().item_spacing.y = 0.0;
    if ui
        .add(Button::new(Panel::Channel.label()).shortcut_text(Panel::Channel.shortcut()))
        .clicked()
    {
        emit(Intent::Editor(Act::Show(Panel::Channel)));
        emit(Intent::SelectChannel(channel.id));
        ui.close();
    }
    if ui.button(i18n::t("rail-rename")).clicked() {
        emit(Intent::Editor(Act::Rename(channel.id)));
        ui.close();
    }
    ui.separator();
    if channel.is_instrument() {
        if ui
            .add(Button::new(i18n::t("rail-open-piano")).shortcut_text(Panel::Piano.shortcut()))
            .clicked()
        {
            let at = range.map_or(0, |range| range.start);
            emit(Intent::Editor(Act::OpenPiano(channel.id, at)));
            ui.close();
        }
        kit_menu(ui, library, Some(channel.id), &i18n::t("channel-kit"), emit);
    } else {
        sample_items(ui, channel, emit);
    }
    ui.separator();
    for (target, label) in [
        (row.checked_sub(1), "rail-move-up"),
        (
            (row + 1 < view.project.channels.len()).then_some(row + 1),
            "rail-move-down",
        ),
    ] {
        if ui
            .add_enabled(target.is_some(), Button::new(i18n::t(label)))
            .clicked()
            && let Some(to) = target
        {
            edit(emit, Edit::MoveChannel { id: channel.id, to });
            ui.close();
        }
    }
    group_items(ui, &view.project, channel, emit);
    if let Some(file) = view.layer.file.as_deref() {
        let label = view.project.diff(file).map_or_else(
            || i18n::t("rail-this-difficulty"),
            |diff| diff.label.clone(),
        );
        let args = [("difficulty", label.into())];
        ui.separator();
        ui.menu_button(i18n::tf("rail-mute-in", &args), |ui| {
            ranges(ui, range, |range| {
                add_override(
                    emit,
                    file,
                    Override::MuteChannel {
                        channel: channel.id,
                        range,
                    },
                )
            });
        });
        ui.menu_button(i18n::tf("rail-replace-in", &args), |ui| {
            for target in view
                .project
                .channels
                .iter()
                .filter(|target| target.id != channel.id)
            {
                ui.menu_button(&target.name, |ui| {
                    ranges(ui, range, |range| {
                        add_override(
                            emit,
                            file,
                            Override::ReplaceChannel {
                                from: channel.id,
                                to: target.id,
                                range,
                            },
                        )
                    });
                });
            }
        });
    }
    ui.separator();
    if ui
        .button(egui::RichText::new(i18n::t("channel-delete")).color(t::ERROR))
        .clicked()
    {
        edit(emit, Edit::RemoveChannel { id: channel.id });
        ui.close();
    }
}

/// A channel's group entries (D-177): a new group from it, another group to move it
/// into, or out of the one it is in.
fn group_items(ui: &mut Ui, project: &Project, channel: &Channel, emit: Emit<'_>) {
    ui.separator();
    if channel.group.is_none() {
        if ui.button(i18n::t("rail-new-group")).clicked() {
            let name = i18n::tf(
                "rail-new-group-name",
                &[("number", project.next_group_id.into())],
            );
            // D-191: the rack opens the new group's name for typing once it exists.
            let id = project.next_group_id.max(1);
            ui.ctx().data_mut(|d| d.insert_temp(new_group_id(), id));
            edit(
                emit,
                Edit::AddGroup {
                    name,
                    channels: vec![channel.id],
                },
            );
            ui.close();
        }
    } else if ui.button(i18n::t("rail-remove-from-group")).clicked() {
        edit(
            emit,
            Edit::SetChannelGroup {
                channel: channel.id,
                group: None,
            },
        );
        ui.close();
    }
    // D-184: a resized row goes back to the default height.
    if channel.row_height.is_some() && ui.button(i18n::t("rail-reset-row-height")).clicked() {
        edit(
            emit,
            Edit::SetRowHeight {
                id: channel.id,
                height: None,
            },
        );
        ui.close();
    }
    let others: Vec<_> = project
        .groups
        .iter()
        .filter(|g| channel.group != Some(g.id))
        .collect();
    if !others.is_empty() {
        ui.menu_button(i18n::t("rail-move-to-group"), |ui| {
            for group in others {
                if ui.button(&group.name).clicked() {
                    edit(
                        emit,
                        Edit::SetChannelGroup {
                            channel: channel.id,
                            group: Some(group.id),
                        },
                    );
                    ui.close();
                }
            }
        });
    }
}

/// Where the channel menu leaves the id of a group it just made (D-191).
fn new_group_id() -> Id {
    Id::new("rail-new-group-id")
}

/// Where a group dragged onto the channel at `target` goes (D-177), as
/// [`Edit::MoveGroup`] counts: above that channel when moving up, below it when moving
/// down, as a dragged channel lands.
fn group_drop_index(project: &Project, group: GroupId, target: usize) -> usize {
    let run = project.group_run(group);
    if run.contains(&target) {
        return run.start;
    }
    if target < run.start {
        target
    } else {
        // Without the group's members the target sits `run.len()` higher.
        target + 1 - run.len()
    }
}

fn ranges(ui: &mut Ui, selected: Option<TimeRange>, mut apply: impl FnMut(Option<TimeRange>)) {
    if ui.button(i18n::t("rail-whole-difficulty")).clicked() {
        apply(None);
        ui.close();
    }
    if let Some(range) = selected {
        let label = i18n::tf(
            "rail-selected-range",
            &[
                ("start", timecode(f64::from(range.start)).into()),
                ("end", timecode(f64::from(range.end)).into()),
            ],
        );
        if ui.button(label).clicked() {
            apply(Some(range));
            ui.close();
        }
    }
}

pub fn object_menu(
    ui: &mut Ui,
    view: &ProjectView,
    target: Target,
    channel: Option<ChannelId>,
    emit: Emit<'_>,
) {
    let Some(file) = view.layer.file.as_deref() else {
        return;
    };
    let Some(objects) = &view.layer.objects else {
        return;
    };
    let Some(time) = objects.time(target) else {
        return;
    };
    ui.label(t::meta(timecode(f64::from(time)), t::DIFFICULTY));
    if let Some(channel) = channel
        .and_then(|id| view.project.channel(id))
        .filter(|c| !c.is_instrument())
        && ui
            .button(i18n::tf(
                "rail-add-here",
                &[("channel", channel.name.as_str().into())],
            ))
            .clicked()
    {
        add_hit(emit, file, channel.id, time);
        ui.close();
    }
    let sample_channels: Vec<&Channel> = view
        .project
        .channels
        .iter()
        .filter(|c| !c.is_instrument())
        .collect();
    if !sample_channels.is_empty() {
        ui.menu_button(i18n::t("rail-add-another-here"), |ui| {
            for channel in sample_channels {
                if ui.button(&channel.name).clicked() {
                    add_hit(emit, file, channel.id, time);
                    ui.close();
                }
            }
        });
    }
    if let Target::Edge(index) = target
        && let Some(span) = objects.slider_at_edge(index)
    {
        ui.menu_button(i18n::t("rail-slider-body-sound"), |ui| {
            slider_body_menu_items(ui, view, file, &[span.start], emit);
        });
    }
}

/// Context menu for right-clicking a slider body capsule on the Objects lane (D-144, D-147).
pub fn slider_body_menu(
    ui: &mut Ui,
    view: &ProjectView,
    slider_times: &[hs_core::Ms],
    emit: Emit<'_>,
) {
    let Some(file) = view.layer.file.as_deref() else {
        return;
    };
    if slider_times.is_empty() {
        return;
    }
    let header = if slider_times.len() == 1 {
        i18n::tf(
            "rail-slider-body-at",
            &[("time", timecode(f64::from(slider_times[0])).into())],
        )
    } else {
        i18n::tf(
            "rail-selected-slider-bodies",
            &[("count", slider_times.len().into())],
        )
    };
    ui.label(t::meta(header, t::DIFFICULTY));
    slider_body_menu_items(ui, view, file, slider_times, emit);
}

type SliderBodyFields = (
    SampleSet,
    bool,
    Option<hs_core::SliderSample>,
    Option<hs_core::SliderSample>,
);

fn slider_body_menu_items(
    ui: &mut Ui,
    view: &ProjectView,
    file: &str,
    slider_times: &[hs_core::Ms],
    emit: Emit<'_>,
) {
    let apply_body =
        |emit: Emit<'_>,
         update: &dyn Fn(hs_core::Ms, Option<SliderBodyFields>) -> Option<Override>| {
            let Some(diff) = view.project.diff(file) else {
                return;
            };
            let mut removals = Vec::new();
            let mut additions = Vec::new();
            for &time in slider_times {
                let prev = diff
                    .overrides
                    .iter()
                    .enumerate()
                    .rev()
                    .find_map(|(i, o)| match o {
                        Override::SliderBody {
                            slider_time,
                            sample_set,
                            whistle,
                            slide,
                            whistle_sample,
                        } if *slider_time == time => Some((
                            i,
                            (*sample_set, *whistle, slide.clone(), whistle_sample.clone()),
                        )),
                        _ => None,
                    });
                let state = prev.as_ref().map(|(_, s)| s.clone());
                if let Some((idx, _)) = prev {
                    removals.push(idx);
                }
                if let Some(value) = update(time, state) {
                    additions.push(value);
                }
            }
            removals.sort_unstable_by(|a, b| b.cmp(a));
            let mut edits: Vec<Edit> = removals
                .into_iter()
                .map(|index| Edit::RemoveOverride {
                    file: file.into(),
                    index,
                })
                .collect();
            edits.extend(additions.into_iter().map(|value| Edit::AddOverride {
                file: file.into(),
                value,
            }));
            if !edits.is_empty() {
                edit(emit, Edit::Batch { edits });
            }
        };

    for set in [
        SampleSet::Auto,
        SampleSet::Normal,
        SampleSet::Soft,
        SampleSet::Drum,
    ] {
        ui.menu_button(set_name(set), |ui| {
            for (label, whistle) in [("rail-slide", false), ("rail-slide-and-whistle", true)] {
                if ui.button(i18n::t(label)).clicked() {
                    apply_body(emit, &|slider_time, prev| {
                        let (_, _, slide, whistle_sample) =
                            prev.unwrap_or((SampleSet::Auto, false, None, None));
                        Some(Override::SliderBody {
                            slider_time,
                            sample_set: set,
                            whistle,
                            slide,
                            whistle_sample,
                        })
                    });
                    ui.close();
                }
            }
        });
    }
    ui.separator();
    if ui.button(i18n::t("rail-custom-slide")).clicked() {
        emit(Intent::Job(Job::UseSliderBodySample {
            file: file.into(),
            slider_times: slider_times.to_vec(),
            sound: hs_core::packing::SliderSound::Slide,
            path: None,
        }));
        ui.close();
    }
    if ui.button(i18n::t("rail-custom-whistle")).clicked() {
        emit(Intent::Job(Job::UseSliderBodySample {
            file: file.into(),
            slider_times: slider_times.to_vec(),
            sound: hs_core::packing::SliderSound::Whistle,
            path: None,
        }));
        ui.close();
    }
    if ui.button(i18n::t("rail-silent-slide")).clicked() {
        apply_body(emit, &|slider_time, prev| {
            let (sample_set, whistle, _, whistle_sample) =
                prev.unwrap_or((SampleSet::Auto, false, None, None));
            Some(Override::SliderBody {
                slider_time,
                sample_set,
                whistle,
                slide: Some(hs_core::SliderSample::Silent),
                whistle_sample,
            })
        });
        ui.close();
    }
    let has_any = view.project.diff(file).is_some_and(|diff| {
        slider_times.iter().any(|&t| {
            diff.overrides
                .iter()
                .any(|o| matches!(o, Override::SliderBody { slider_time, .. } if *slider_time == t))
        })
    });
    if has_any {
        ui.separator();
        if ui.button(i18n::t("body-clear-override")).clicked() {
            apply_body(emit, &|_, _| None);
            ui.close();
        }
    }
}

fn add_hit(emit: Emit<'_>, file: &str, channel: ChannelId, time: hs_core::Ms) {
    edit(
        emit,
        Edit::AddEvents {
            diff: Some(file.into()),
            events: vec![(channel, time)],
        },
    );
}

fn add_override(emit: Emit<'_>, file: &str, value: Override) {
    edit(
        emit,
        Edit::AddOverride {
            file: file.into(),
            value,
        },
    );
}

/// Files dropped from another app (D-124): the first sample loads into `channel`, or
/// each becomes a new channel. Only audio files count.
fn load_dropped(emit: Emit<'_>, channel: Option<&Channel>, files: Vec<PathBuf>) {
    // Filter by extension only on the UI thread; the worker verifies files on disk.
    let mut samples: Vec<PathBuf> = files
        .into_iter()
        .filter(|file| hs_session::library::is_audio(file))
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

/// The live value over a rack knob while it is hovered or turned (D-205), where the
/// eye already is rather than only in the hint bar.
fn knob_readout(ctx: &egui::Context, id: Id, knob: Rect, shown: f32) {
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, id.with("readout")));
    let galley = p.layout_no_wrap(
        format!("{:.0}%", shown * 100.0),
        FontId::monospace(t::META_SIZE),
        t::TEXT,
    );
    let size = galley.size() + vec2(10.0, 4.0);
    let rect = Align2::CENTER_BOTTOM.anchor_size(pos2(knob.center().x, knob.top() - 3.0), size);
    p.rect(
        rect,
        t::SMALL,
        t::RAISED,
        t::stroke(t::EDGE_STRONG),
        StrokeKind::Inside,
    );
    p.galley(rect.center() - galley.size() / 2.0, galley, t::TEXT);
}

/// The field *Set volume…* opens beside a rack knob (D-205): Enter or clicking away
/// sets the typed value, Esc keeps the old one, as on the Mixer (D-87). Returns a
/// typed value that differs from the channel's.
fn volume_entry(
    ctx: &egui::Context,
    id: Id,
    knob: Rect,
    channel: &Channel,
    shown: f32,
) -> Option<f32> {
    let fresh = id.with("fresh");
    if ctx.data(|data| data.get_temp::<bool>(fresh).is_some()) {
        // Opened from the menu while its click is still in flight, the field would take
        // that click for one elsewhere and close at once.
        if ctx.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
            ctx.request_repaint();
            return None;
        }
        ctx.data_mut(|data| data.remove::<bool>(fresh));
        widgets::open_percent_entry(ctx, id, shown);
    }
    if !widgets::percent_entry_open(ctx, id) {
        return None;
    }
    let mut typed = None;
    egui::Area::new(id.with("area"))
        .order(egui::Order::Foreground)
        .pivot(Align2::LEFT_CENTER)
        .fixed_pos(pos2(knob.right() + 2.0, knob.center().y))
        .show(ctx, |ui| {
            t::bubble().show(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(34.0, 18.0), Sense::hover());
                    let (field, value) = widgets::percent_entry(ui, rect, id, shown, t::TEXT);
                    field.widget_info(|| {
                        WidgetInfo::labeled(
                            WidgetType::TextEdit,
                            true,
                            i18n::tf(
                                "rail-volume-value-of",
                                &[("channel", channel.name.as_str().into())],
                            ),
                        )
                    });
                    typed = value;
                    ui.label(
                        egui::RichText::new("%")
                            .monospace()
                            .size(t::META_SIZE)
                            .color(t::DIM),
                    );
                });
            });
        });
    typed.filter(|v| (v - channel.volume).abs() > 0.0005)
}
