//! One channel's row: mute light, name, volume knob, solo and sound slot.

use super::{
    ChannelRack, DragItem, RackState,
    rack_menus::channel_menu,
    slots::{set_name, slot_code, slot_file, slot_label, slot_popup, sound_label, sound_name},
};
use crate::editor::{
    EditorAction,
    timeline::{Canvas, edit},
};
use crate::{
    app::Intent,
    i18n, shortcuts, theme as t,
    views::Emit,
    widgets::{self, Hint},
    worker::ProjectView,
};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontId, Id, Key, Pos2, Rect, Response, Sense, StrokeKind,
    TextEdit, TextFormat, Ui, WidgetInfo, WidgetType, pos2,
    text::{LayoutJob, TextWrapping},
    vec2,
};
use egui_phosphor::regular as icons;
use hs_core::{Channel, ChannelId, ChannelProps, Edit};

pub(super) struct Rename {
    pub(super) id: ChannelId,
    pub(super) draft: String,
    pub(super) focus: bool,
}

impl ChannelRack {
    #[expect(
        clippy::too_many_arguments,
        reason = "a rack row shares the row geometry and the edit context"
    )]
    pub(super) fn row(
        &mut self,
        ui: &mut Ui,
        canvas: &Canvas<'_>,
        row: usize,
        state: &RackState,
        any_solo: bool,
        rect: Rect,
        emit: Emit<'_>,
    ) {
        let view = canvas.view;
        let channel = &view.project.channels[row];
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

        reorder_grip(ui, channel, take(14.0, 22.0));
        mute_light(ui, canvas, row, any_solo, take(16.0, 22.0), emit);
        solo_button(ui, channel, take(18.0, 18.0), emit);

        x += 2.0;
        volume_knob(ui, channel, pos2(x + 11.0, y), emit);
        x += 22.0 + t::GAP;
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
        slot_chip(ui, view, channel, chip, wide, emit);
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "inline row control shares the row geometry and edit context"
    )]
    pub(super) fn name(
        &mut self,
        ui: &mut Ui,
        view: &ProjectView,
        channel: &Channel,
        row: usize,
        state: &RackState,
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
            // The keys icon marks an instrument channel (keysounds.md §12.4).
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
pub(in crate::editor) fn state_marks(channel: &Channel) -> Vec<(&'static str, String)> {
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
pub(in crate::editor) const STATE_MARK: f32 = 13.0;

/// Draws state marks right-aligned to end at `right`, returning where they begin.
pub(in crate::editor) fn paint_state_marks(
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
        emit(Intent::Editor(EditorAction::NextMerge(channel.id)));
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

pub(super) fn mini(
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

/// The dots at the row's left end: dragging them moves the channel.
fn reorder_grip(ui: &Ui, channel: &Channel, cell: Rect) {
    let grip = ui.interact(cell, ui.id().with("grip"), Sense::drag());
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
}

/// Lit while the channel is audible, flashing as its hits play. A click mutes the channel,
/// a right-click puts it on solo.
fn mute_light(
    ui: &mut Ui,
    canvas: &Canvas<'_>,
    row: usize,
    any_solo: bool,
    cell: Rect,
    emit: Emit<'_>,
) {
    let view = canvas.view;
    let channel = &view.project.channels[row];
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
    let led = widgets::led(ui, cell, ui.id().with("mute"), audible, glow, t::ACCENT);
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
}

fn solo_button(ui: &Ui, channel: &Channel, cell: Rect, emit: Emit<'_>) {
    let solo = ui.interact(cell, ui.id().with("solo"), Sense::click());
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
}

/// The channel's volume. A right-click types an exact value (D-205).
fn volume_knob(ui: &mut Ui, channel: &Channel, centre: Pos2, emit: Emit<'_>) {
    let (knob, shown, commit) = widgets::knob(
        ui,
        Rect::from_center_size(centre, vec2(22.0, 22.0)),
        ui.id().with("volume"),
        channel.volume.clamp(0.0, 1.0),
        1.0,
        t::channel_color(&channel.color),
    );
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
            .key(shortcuts::t("key-shift-drag"), i18n::t("rail-do-fine"))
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
}

/// The sound the channel plays as in osu!, such as *Soft Whistle*. A click changes it.
fn slot_chip(
    ui: &Ui,
    view: &ProjectView,
    channel: &Channel,
    chip: Rect,
    wide: bool,
    emit: Emit<'_>,
) {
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
