//! Channel groups: a group's header row, and adding, naming and reordering (D-177).

use super::{ChannelRack, DragItem, row::STATE_MARK};
use crate::editor::timeline::{Canvas, edit};
use crate::{
    i18n, theme as t,
    views::Emit,
    widgets::{self, Hint},
    worker::ProjectView,
};
use eframe::egui::{
    self, Align2, CursorIcon, FontId, Id, Key, Painter, Rect, Response, Sense, TextEdit, Ui,
    UiBuilder, WidgetInfo, WidgetType, pos2,
    text::{LayoutJob, TextWrapping},
    vec2,
};
use egui_phosphor::regular as icons;
use hs_core::{Channel, ChannelGroup, Edit, GroupId, Project};

impl ChannelRack {
    /// A group's header row in the rack (D-177): a grip that drags the whole group, the
    /// fold caret, the name and the member count. A click folds or unfolds it; a
    /// channel dropped on it joins the group.
    pub(super) fn group_row(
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
        if self.rename_field(ui, id, group, rect, emit) {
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
        let grip_rect = paint_group(&p, view, id, group, rect);
        if !ready {
            return;
        }
        group_grip(ui, &p, id, group, grip_rect);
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
        self.group_menu(&response, id, group, emit);
    }

    /// The box that renames the group, while it is open. Returns whether it is.
    fn rename_field(
        &mut self,
        ui: &mut Ui,
        id: GroupId,
        group: &ChannelGroup,
        rect: Rect,
        emit: Emit<'_>,
    ) -> bool {
        let Some((_, draft, focus)) = self.group_rename.as_mut().filter(|r| r.0 == id) else {
            return false;
        };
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
        true
    }

    fn group_menu(
        &mut self,
        response: &Response,
        id: GroupId,
        group: &ChannelGroup,
        emit: Emit<'_>,
    ) {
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
    pub(super) fn name_new_group(&mut self, ctx: &egui::Context, project: &Project) {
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
}

/// A channel's group entries (D-177): a new group from it, another group to move it
/// into, or out of the one it is in.
pub(super) fn group_items(ui: &mut Ui, project: &Project, channel: &Channel, emit: Emit<'_>) {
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
pub(super) fn group_drop_index(project: &Project, group: GroupId, target: usize) -> usize {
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

/// Draws the header's caret, folder, name and member count, and returns where its grip goes.
/// A folded group still shows that members are muted or on solo (D-187).
fn paint_group(
    p: &Painter,
    view: &ProjectView,
    id: GroupId,
    group: &ChannelGroup,
    rect: Rect,
) -> Rect {
    let y = rect.center().y;
    let grip_rect = Rect::from_center_size(pos2(rect.left() + t::SMALL + 7.0, y), vec2(14.0, 20.0));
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
    grip_rect
}

/// The dots that drag the whole group.
fn group_grip(ui: &Ui, p: &Painter, id: GroupId, group: &ChannelGroup, grip_rect: Rect) {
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
}
