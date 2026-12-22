//! The mixer dock: one strip per channel with a fader, mute and solo (D-61).
//!
//! A strip edits the same channel volume as the rack knob (D-14). The first strip holds
//! the listening levels (D-77): master, music and effects as in osu!'s options, with
//! mutes for the music and for every channel at once. They change only what you hear.
//! The hit volume itself is the envelope on the timeline (D-44), shown here as a meter.
//! Every fader here also turns with the wheel under the pointer (D-200).

use super::{
    channel_rack::{set_name, sound_name},
    timeline::{edit, envelope},
};
use crate::{
    app::Intent,
    i18n, shortcuts, theme as t,
    views::Emit,
    widgets::{self, Hint},
    worker::Job,
    worker::ProjectView,
};
use eframe::egui::{
    Align2, Color32, FontId, Id, Painter, Rect, Response, ScrollArea, Sense, StrokeKind, Ui,
    WidgetInfo, WidgetType, pos2, text::LayoutJob, text::TextWrapping, vec2,
};
use hs_core::{ChannelId, ChannelProps, Edit};
use hs_session::{Clock, Levels};

/// Width of one listening-level column.
const LEVEL_COLUMN: f32 = 44.0;

#[allow(clippy::too_many_arguments)] // Frame inputs are passed flat, as in the other views.
pub fn show(
    ui: &mut Ui,
    view: &ProjectView,
    levels: &Levels,
    selected: Option<ChannelId>,
    clock: &Clock,
    ready: bool,
    emit: Emit<'_>,
) {
    let height = ui.available_height();
    ScrollArea::horizontal()
        .id_salt("mixer-strips")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = t::SMALL;
                listening(ui, levels, height, ready, emit);
                master(ui, view, clock, height);
                let total = view.project.channels.len();
                if total == 0 {
                    ui.add_space(t::SPACE);
                    ui.label(t::muted(i18n::t("mixer-empty")));
                } else {
                    let pitch = t::STRIP_WIDTH + t::SMALL;
                    let origin_x = ui.cursor().left();
                    let clip = ui.clip_rect();
                    let first = ((clip.left() - origin_x) / pitch).floor().max(0.0) as usize;
                    let first = first.min(total);
                    let last = (((clip.right() - origin_x) / pitch).ceil().max(0.0) as usize + 1)
                        .min(total);
                    if first >= last {
                        ui.allocate_exact_size(
                            vec2((total as f32 * pitch - t::SMALL).max(0.0), height),
                            Sense::hover(),
                        );
                    } else {
                        if first > 0 {
                            ui.allocate_exact_size(
                                vec2((first as f32 * pitch - t::SMALL).max(0.0), height),
                                Sense::hover(),
                            );
                        }
                        for (offset, channel) in
                            view.project.channels[first..last].iter().enumerate()
                        {
                            let row = first + offset;
                            let (rect, response) = ui
                                .allocate_exact_size(vec2(t::STRIP_WIDTH, height), Sense::click());
                            let color = t::channel_color(&channel.color);
                            let active = selected == Some(channel.id);
                            let p = ui.painter().with_clip_rect(rect);
                            // D-191: tinted in the channel's colour, as its rack row is.
                            p.rect(
                                rect,
                                t::CONTROL_RADIUS,
                                t::strip_tint(
                                    if active { t::RAISED } else { t::SURFACE },
                                    color,
                                    active,
                                    channel.muted,
                                ),
                                t::stroke(if active { color } else { t::EDGE }),
                                StrokeKind::Inside,
                            );
                            p.rect_filled(
                                Rect::from_min_max(
                                    rect.left_top() + vec2(4.0, 4.0),
                                    pos2(rect.right() - 4.0, rect.top() + 7.0),
                                ),
                                1,
                                color,
                            );
                            p.text(
                                pos2(rect.left() + 7.0, rect.top() + 12.0),
                                Align2::LEFT_TOP,
                                (row + 1).to_string(),
                                FontId::monospace(t::META_SIZE),
                                t::DIM,
                            );
                            // D-187: the channel's rule and volume curve, as on its row.
                            let marks = super::channel_rack::state_marks(channel);
                            super::channel_rack::paint_state_marks(
                                &p,
                                &marks,
                                rect.right() - 4.0,
                                rect.top() + 18.0,
                                t::MUTED,
                            );
                            let mut job = LayoutJob::simple_singleline(
                                channel.name.clone(),
                                FontId::proportional(t::META_SIZE + 1.0),
                                t::TEXT,
                            );
                            job.wrap =
                                TextWrapping::truncate_at_width((rect.width() - 10.0).max(0.0));
                            let galley = p.layout_job(job);
                            p.galley(pos2(rect.left() + 6.0, rect.top() + 26.0), galley, t::TEXT);
                            if ready && response.clicked() {
                                emit(Intent::SelectChannel(channel.id));
                            }

                            let foot = rect.bottom() - 54.0;
                            let lane = Rect::from_min_max(
                                pos2(rect.left() + 6.0, rect.top() + 44.0),
                                pos2(rect.right() - 6.0, foot),
                            );
                            let (fader, shown, commit) = widgets::fader(
                                ui,
                                lane,
                                Id::new(("mixer-fader", channel.id)),
                                channel.volume.clamp(0.0, 1.0),
                                1.0,
                                color,
                                ready,
                            );
                            fader.widget_info(|| {
                                WidgetInfo::labeled(
                                    WidgetType::Slider,
                                    ready,
                                    i18n::tf(
                                        "mixer-fader-of",
                                        &[("channel", channel.name.as_str().into())],
                                    ),
                                )
                            });
                            if fader.contains_pointer() || fader.dragged() {
                                widgets::hint(
                                    ui.ctx(),
                                    Hint::new(i18n::tf(
                                        "mixer-channel-volume",
                                        &[
                                            ("channel", channel.name.as_str().into()),
                                            ("volume", (shown * 100.0).round().into()),
                                        ],
                                    ))
                                    .key(i18n::t("key-drag"), i18n::t("rail-do-change"))
                                    .key(shortcuts::t("key-shift-drag"), i18n::t("rail-do-fine"))
                                    .key(
                                        shortcuts::t("help-sheet-wheel-shift-wheel"),
                                        i18n::t("rail-do-change"),
                                    )
                                    .key(i18n::t("key-double-click"), i18n::t("rail-do-reset"))
                                    .key(i18n::t("key-click-percent"), i18n::t("mixer-do-type")),
                                );
                            }
                            // D-205: the readout takes a typed value, as the listening
                            // levels' do (D-87), for exact 1 % volumes.
                            let typed = if ready {
                                let (readout, typed) = widgets::percent_entry(
                                    ui,
                                    Rect::from_center_size(
                                        pos2(rect.center().x, foot + 9.0),
                                        vec2((rect.width() - 12.0).min(44.0), 16.0),
                                    ),
                                    Id::new(("mixer-value", channel.id)),
                                    shown,
                                    t::MUTED,
                                );
                                readout.widget_info(|| {
                                    WidgetInfo::labeled(
                                        WidgetType::TextEdit,
                                        ready,
                                        i18n::tf(
                                            "mixer-channel-value",
                                            &[("channel", channel.name.as_str().into())],
                                        ),
                                    )
                                });
                                if readout.contains_pointer() {
                                    widgets::hint(
                                        ui.ctx(),
                                        Hint::new(i18n::tf(
                                            "mixer-channel-volume",
                                            &[
                                                ("channel", channel.name.as_str().into()),
                                                ("volume", (shown * 100.0).round().into()),
                                            ],
                                        ))
                                        .key(i18n::t("key-click"), i18n::t("mixer-do-type")),
                                    );
                                }
                                typed.filter(|v| (v - channel.volume).abs() > 0.0005)
                            } else {
                                p.text(
                                    pos2(rect.center().x, foot + 3.0),
                                    Align2::CENTER_TOP,
                                    format!("{:.0}%", shown * 100.0),
                                    FontId::monospace(t::META_SIZE),
                                    t::MUTED,
                                );
                                None
                            };
                            if ready && let Some(volume) = commit.or(typed) {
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
                            // The tag, not the drawn letter, keys the id (D-151).
                            for (i, (tag, label, on, colour, hint)) in [
                                (
                                    "mute",
                                    "mixer-mute-letter",
                                    channel.muted,
                                    t::ERROR,
                                    "mixer-mute-hint",
                                ),
                                (
                                    "solo",
                                    "rail-solo-letter",
                                    channel.solo,
                                    t::WARNING,
                                    "rail-solo-hint",
                                ),
                            ]
                            .into_iter()
                            .enumerate()
                            {
                                let cell = Rect::from_min_size(
                                    pos2(rect.left() + 7.0 + i as f32 * 28.0, foot + 18.0),
                                    vec2(26.0, 16.0),
                                );
                                let button = toggle(
                                    ui,
                                    &p,
                                    cell,
                                    Id::new(("mixer-toggle", channel.id, tag)),
                                    &i18n::t(label),
                                    on,
                                    colour,
                                );
                                if ready && widgets::describe(button, &i18n::t(hint), "").clicked()
                                {
                                    edit(
                                        emit,
                                        Edit::SetMonitor {
                                            id: channel.id,
                                            muted: channel.muted != (i == 0),
                                            solo: channel.solo != (i == 1),
                                        },
                                    );
                                }
                            }
                            p.text(
                                pos2(rect.center().x, rect.bottom() - 6.0),
                                Align2::CENTER_BOTTOM,
                                format!(
                                    "{} {}",
                                    set_name(channel.sample_set).chars().next().unwrap_or('?'),
                                    sound_name(channel.hitsound)
                                ),
                                FontId::proportional(t::META_SIZE),
                                t::DIM,
                            );
                        }
                        if last < total {
                            let rem = total - last;
                            ui.allocate_exact_size(
                                vec2((rem as f32 * pitch - t::SMALL).max(0.0), height),
                                Sense::hover(),
                            );
                        }
                    }
                }
            });
        });
}

/// Finishes any listening-level wheel turn whose fader wasn't drawn in this pass (the
/// Mixer closed, Export opened or the project closed mid-turn): commits it while ready,
/// else puts the audio engine back at the saved level so what you hear never drifts
/// from `levels` (D-77, D-200).
pub fn flush_listening(ctx: &eframe::egui::Context, levels: &Levels, ready: bool, emit: Emit<'_>) {
    let mut next = *levels;
    let mut any = false;
    let mut dirty = false;
    for i in 0..3 {
        let Some(v) = widgets::take_stale_fader_wheel(ctx, Id::new(("listening-fader", i))) else {
            continue;
        };
        any = true;
        let saved = match i {
            0 => levels.master,
            1 => levels.music,
            _ => levels.effects,
        };
        if (v - saved).abs() > 0.0005 {
            match i {
                0 => next.master = v,
                1 => next.music = v,
                _ => next.effects = v,
            }
            dirty = true;
        }
    }
    if !any {
        return;
    }
    if dirty && ready {
        emit(Intent::Job(Job::Levels(next)));
    } else {
        emit(Intent::PreviewLevels(*levels));
    }
}

/// A small M or S switch drawn on a strip.
fn toggle(
    ui: &Ui,
    p: &Painter,
    cell: Rect,
    id: Id,
    label: &str,
    on: bool,
    colour: Color32,
) -> Response {
    let button = ui.interact(cell, id, Sense::click());
    let (fill, text) = if on {
        (colour.gamma_multiply(0.24), colour)
    } else if button.hovered() {
        (t::HOVER, t::TEXT)
    } else {
        (t::INSET, t::DIM)
    };
    p.rect_filled(cell, 3, fill);
    p.text(
        cell.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::monospace(t::META_SIZE),
        text,
    );
    button
}

/// Listening levels (D-77): what you hear in the app, never what is exported.
fn listening(ui: &mut Ui, levels: &Levels, height: f32, ready: bool, emit: Emit<'_>) {
    let width = LEVEL_COLUMN * 3.0 + 8.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let p = ui.painter().with_clip_rect(rect);
    p.rect(
        rect,
        t::CONTROL_RADIUS,
        t::STAGE,
        t::stroke(t::EDGE),
        StrokeKind::Inside,
    );
    p.text(
        pos2(rect.left() + 7.0, rect.top() + 12.0),
        Align2::LEFT_TOP,
        i18n::t("mixer-listening"),
        FontId::proportional(t::META_SIZE + 1.0),
        t::TEXT,
    );
    let all_muted = levels.hits_muted;
    p.text(
        pos2(rect.left() + 7.0, rect.top() + 27.0),
        Align2::LEFT_TOP,
        i18n::t(if all_muted {
            "mixer-all-muted"
        } else {
            "mixer-not-exported"
        }),
        FontId::proportional(t::META_SIZE),
        if all_muted { t::ERROR } else { t::DIM },
    );
    widgets::describe(response, &i18n::t("mixer-listening-hint"), "");

    let defaults = Levels::default();
    let foot = rect.bottom() - 54.0;
    let columns = [
        ("mixer-master", levels.master, defaults.master, None),
        (
            "mixer-music",
            levels.music,
            defaults.music,
            Some(levels.music_muted),
        ),
        (
            "mixer-effects",
            levels.effects,
            defaults.effects,
            Some(levels.hits_muted),
        ),
    ];
    for (i, (name, value, reset, muted)) in columns.into_iter().enumerate() {
        let name = i18n::t(name);
        let left = rect.left() + 4.0 + i as f32 * LEVEL_COLUMN;
        let centre = left + LEVEL_COLUMN / 2.0;
        let set = |levels: &mut Levels, v: f32| match i {
            0 => levels.master = v,
            1 => levels.music = v,
            _ => levels.effects = v,
        };
        p.text(
            pos2(centre, rect.top() + 46.0),
            Align2::CENTER_TOP,
            &name,
            FontId::proportional(t::META_SIZE),
            t::MUTED,
        );
        let lane = Rect::from_min_max(
            pos2(left + 4.0, rect.top() + 60.0),
            pos2(left + LEVEL_COLUMN - 4.0, foot),
        );
        let silent = muted == Some(true);
        let fader_id = Id::new(("listening-fader", i));
        let (fader, shown, commit) = widgets::fader(
            ui,
            lane,
            fader_id,
            value.clamp(0.0, 1.0),
            reset,
            if silent { t::DIM } else { t::MUTED },
            ready,
        );
        fader.widget_info(|| {
            WidgetInfo::labeled(
                WidgetType::Slider,
                ready,
                i18n::tf("mixer-level-volume", &[("level", name.as_str().into())]),
            )
        });
        if fader.contains_pointer() || fader.dragged() {
            let what = match i {
                0 => "mixer-master-hint",
                1 => "mixer-music-hint",
                _ => "mixer-effects-hint",
            };
            widgets::hint(
                ui.ctx(),
                Hint::new(i18n::tf(
                    what,
                    &[("volume", (shown * 100.0).round().into())],
                ))
                .key(i18n::t("key-drag"), i18n::t("rail-do-change"))
                .key(shortcuts::t("key-shift-drag"), i18n::t("rail-do-fine"))
                .key(
                    shortcuts::t("help-sheet-wheel-shift-wheel"),
                    i18n::t("rail-do-change"),
                )
                .key(i18n::t("key-double-click"), i18n::t("rail-do-reset")),
            );
        }
        // D-87: the readout takes a typed value as well as the fader.
        let (readout, typed) = widgets::percent_entry(
            ui,
            Rect::from_center_size(pos2(centre, foot + 9.0), vec2(LEVEL_COLUMN - 6.0, 16.0)),
            Id::new(("listening-value", i)),
            shown,
            if silent { t::DIM } else { t::MUTED },
        );
        readout.widget_info(|| {
            WidgetInfo::labeled(
                WidgetType::TextEdit,
                ready,
                i18n::tf("mixer-level-value", &[("level", name.as_str().into())]),
            )
        });
        if readout.contains_pointer() {
            widgets::hint(
                ui.ctx(),
                Hint::new(i18n::tf(
                    "mixer-level-at",
                    &[
                        ("level", name.as_str().into()),
                        ("volume", (shown * 100.0).round().into()),
                    ],
                ))
                .key(i18n::t("key-click"), i18n::t("mixer-do-type")),
            );
        }
        if ready {
            let mut next = *levels;
            if let Some(v) = commit.or(typed.filter(|v| (v - value).abs() > 0.0005)) {
                set(&mut next, v);
                emit(Intent::Job(Job::Levels(next)));
            } else if fader.dragged() || widgets::fader_wheeling(ui, fader_id) {
                // Heard even back at the saved level: a turn or drag that ends where it
                // began commits nothing, so the engine must not keep a level from its
                // middle (D-77).
                set(&mut next, shown);
                emit(Intent::PreviewLevels(next));
            }
        }
        let Some(on) = muted else { continue };
        let cell = Rect::from_center_size(pos2(centre, foot + 26.0), vec2(26.0, 16.0));
        let button = toggle(
            ui,
            &p,
            cell,
            Id::new(("listening-mute", i)),
            &i18n::t("mixer-mute-letter"),
            on,
            t::ERROR,
        );
        let (label, hint) = if i == 1 {
            (
                i18n::t("mixer-mute-music"),
                i18n::t("mixer-mute-music-hint"),
            )
        } else {
            (i18n::t("mixer-mute-all"), i18n::t("mixer-mute-all-hint"))
        };
        button.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, ready, on, &label));
        if ready && widgets::describe(button, &hint, "").clicked() {
            let mut next = *levels;
            if i == 1 {
                next.music_muted = !on;
            } else {
                next.hits_muted = !on;
            }
            emit(Intent::Job(Job::Levels(next)));
        }
    }
}

/// The hit volume at the playhead: read-only, because it is drawn on the timeline.
fn master(ui: &mut Ui, view: &ProjectView, clock: &Clock, height: f32) {
    let (rect, response) = ui.allocate_exact_size(vec2(t::STRIP_WIDTH, height), Sense::hover());
    let value = envelope(view).at(clock.position_ms).clamp(0.0, 100.0);
    let colour = if view.layer.file.is_some() {
        t::DIFFICULTY
    } else {
        t::ACCENT
    };
    let p = ui.painter().with_clip_rect(rect);
    p.rect(
        rect,
        t::CONTROL_RADIUS,
        t::STAGE,
        t::stroke(t::EDGE),
        StrokeKind::Inside,
    );
    p.text(
        pos2(rect.left() + 7.0, rect.top() + 12.0),
        Align2::LEFT_TOP,
        i18n::t("rail-hit-volume"),
        FontId::proportional(t::META_SIZE + 1.0),
        t::TEXT,
    );
    p.text(
        pos2(rect.left() + 7.0, rect.top() + 27.0),
        Align2::LEFT_TOP,
        i18n::t("mixer-at-playhead"),
        FontId::proportional(t::META_SIZE),
        t::DIM,
    );
    let meter = Rect::from_min_max(
        pos2(rect.center().x - 5.0, rect.top() + 52.0),
        pos2(rect.center().x + 5.0, rect.bottom() - 36.0),
    );
    p.rect_filled(meter, 2, t::INSET);
    let top = meter.bottom() - meter.height() * (value as f32 / 100.0);
    p.rect_filled(
        Rect::from_min_max(pos2(meter.left(), top), meter.max),
        2,
        colour.gamma_multiply(0.8),
    );
    p.text(
        pos2(rect.center().x, rect.bottom() - 28.0),
        Align2::CENTER_TOP,
        format!("{value:.0}%"),
        FontId::monospace(t::META_SIZE),
        colour,
    );
    widgets::describe(response, &i18n::t("mixer-hit-volume-hint"), "");
}
