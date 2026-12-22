//! The hitsound import tab of the right dock (D-139, hitsound-import.md §13.5). It exists
//! only while an import is pending. Every control sends one change to the session, which
//! plans again, so the ghosts on the timeline and the summary follow at once.

use super::{
    channel_rack::SETS, channel_rack::set_name, channel_rack::sound_name, ruler::timecode,
    timeline::seek,
};
use crate::{
    app::Intent,
    i18n, theme as t,
    views::Emit,
    widgets,
    worker::{HsImportView, HsRowView, Job, ProjectView},
};
use eframe::egui::{
    self, Align, Button, ComboBox, DragValue, Frame, Layout, Margin, RichText, ScrollArea, Ui,
};
use egui_phosphor::regular as icons;
use hs_core::import::plan::{Home, PartSound, RackEntry};
use hs_core::import::source::Mode;
use hs_session::hitsound_import::{HsChange, Target};

fn change(emit: Emit<'_>, change: HsChange) {
    emit(Intent::Job(Job::HsImport(change)));
}

/// A message whose only argument is a count, such as `hsimport-hits`.
fn count(key: &str, count: usize) -> String {
    i18n::tf(key, &[("count", count.into())])
}

/// Why a rebuilt hit differs from the difficulty (hitsound-import.md §13.3), in the
/// user's language. Sample set and hitsound names are osu! terms and stay as they are
/// (D-153).
fn reason_text(reason: &hs_core::import::plan::DiffReason) -> String {
    use hs_core::import::plan::DiffReason;
    match *reason {
        DiffReason::WrongSet {
            expected,
            got,
            sound,
        } => i18n::tf(
            "hsimport-reason-wrong-set",
            &[
                ("expected", set_name(expected).into()),
                (
                    "sound",
                    format!("hit{}", sound_name(sound).to_lowercase()).into(),
                ),
                ("got", set_name(got).into()),
            ],
        ),
        DiffReason::MissingPart => i18n::t("hsimport-reason-missing"),
        DiffReason::ExtraPart => i18n::t("hsimport-reason-extra"),
        DiffReason::UnmutedHitnormal => i18n::t("hsimport-reason-unmuted"),
    }
}

pub fn show(ui: &mut Ui, view: &ProjectView, import: &HsImportView, ready: bool, emit: Emit<'_>) {
    ui.add_enabled_ui(ready, |ui| {
        // D-118: the headline, Import and Cancel stay in view under the scrolling part.
        egui::TopBottomPanel::bottom("hs-import-actions")
            .frame(Frame::new().inner_margin(Margin {
                top: t::GAP as i8,
                ..Default::default()
            }))
            .show_separator_line(true)
            .show_inside(ui, |ui| {
                headline(ui, import);
                footer(ui, import, emit);
            });
        egui::CentralPanel::default()
            .frame(Frame::new())
            .show_inside(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("hs-import-scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        source(ui, import, emit);
                        sounds(ui, view, import, emit);
                        if !import.mixes.is_empty() {
                            egui::CollapsingHeader::new(t::display(
                                count("hsimport-mixes-title", import.mixes.len()),
                                t::TITLE_SIZE,
                            ))
                            .id_salt("hs-mixes")
                            .default_open(false)
                            .show(ui, |ui| mixes(ui, import, emit));
                        }
                        options(ui, import, emit);
                        summary(ui, import, emit);
                    });
            });
    });
}

/// How the rebuild compares with the difficulty, as one line.
fn check_line(import: &HsImportView) -> Option<(String, egui::Color32)> {
    let check = import.check.as_ref()?;
    let colour = if check.different.is_empty() {
        t::MUTED
    } else {
        t::WARNING
    };
    Some((
        i18n::tf(
            "hsimport-rebuild-exactly",
            &[
                ("matched", check.matched.into()),
                ("total", check.total.into()),
            ],
        ),
        colour,
    ))
}

fn headline(ui: &mut Ui, import: &HsImportView) {
    let reused = import
        .rows
        .iter()
        .filter(|r| !r.row.skipped && matches!(r.target, Target::Existing(_)))
        .count();
    let inst_count = import.instruments.iter().filter(|i| !i.skipped).count();
    let sample_channels = import.new_ids.len().saturating_sub(inst_count);
    let mut parts = Vec::new();
    if inst_count > 0 {
        parts.push(count("hsimport-instruments-count", inst_count));
    }
    if sample_channels > 0 || inst_count == 0 {
        parts.push(count("hsimport-new-channels", sample_channels));
    }
    if reused > 0 {
        parts.push(count("hsimport-reused", reused));
    }
    parts.push(count("hsimport-hits", import.hits));
    let overrides: usize = import
        .override_summary
        .iter()
        .map(|(_, _, add, rem, _, sliders)| {
            add + rem
                + if import.import_slider_bodies {
                    *sliders
                } else {
                    0
                }
        })
        .sum();
    if overrides > 0 {
        parts.push(count("hsimport-overrides", overrides));
    }
    if import.import_slider_bodies && import.slider_body_count > 0 {
        parts.push(count("hsimport-slider-bodies", import.slider_body_count));
    }
    ui.label(RichText::new(parts.join(" · ")).color(t::TEXT));
    if let Some((line, colour)) = check_line(import) {
        ui.label(t::meta(line, colour));
    }
}

fn footer(ui: &mut Ui, import: &HsImportView, emit: Emit<'_>) {
    ui.add_space(t::SMALL);
    ui.horizontal(|ui| {
        let ok = import.has_changes;
        let button = ui
            .add_enabled_ui(ok, |ui| {
                t::primary(
                    ui,
                    (t::icon(icons::DOWNLOAD_SIMPLE), i18n::t("midi-import")),
                )
            })
            .inner;
        if button.clicked() {
            emit(Intent::Job(Job::CommitHs));
        }
        if ui.add(Button::new(i18n::t("canvas-cancel"))).clicked() {
            emit(Intent::Job(Job::CancelHs));
        }
    });
}

fn source(ui: &mut Ui, import: &HsImportView, emit: Emit<'_>) {
    widgets::section(ui, &i18n::t("hsimport-source"), |ui| {
        widgets::field(ui, &i18n::t("inspector-tab-difficulty"), |ui| {
            ComboBox::from_id_salt("hs-source")
                .selected_text(&import.label)
                .width(ui.available_width() - 8.0)
                .show_ui(ui, |ui| {
                    for (label, path) in &import.sources {
                        let on = *path == import.path;
                        if ui.selectable_label(on, label).clicked() && !on {
                            emit(Intent::Job(Job::HitsoundImport(Some(path.clone()))));
                        }
                    }
                    ui.separator();
                    if ui
                        .button((t::icon(icons::FOLDER_OPEN), i18n::t("hsimport-choose-osu")))
                        .clicked()
                    {
                        emit(Intent::Job(Job::HitsoundImport(None)));
                    }
                });
        });
        let mode = match import.mode {
            Mode::Standard => "osu!standard",
            Mode::Catch => "osu!catch",
            Mode::Mania => "osu!mania",
        };
        // Game mode names are osu! terms (D-153); mania imports its layers.
        let mode = if import.mode == Mode::Mania {
            i18n::tf("hsimport-mania-layers", &[("mode", mode.into())])
        } else {
            mode.to_owned()
        };
        ui.add(egui::Label::new(t::muted(format!("{} · {mode}", import.file_name))).truncate());
        widgets::help(ui, &i18n::t("hsimport-source-help"));
        if import.mode != Mode::Mania && !import.override_candidates.is_empty() {
            ui.add_space(t::SMALL);
            let title = if import.override_diffs.is_empty() {
                i18n::t("hsimport-override-diffs")
            } else {
                count("hsimport-override-diffs-count", import.override_diffs.len())
            };
            egui::CollapsingHeader::new(t::muted(title))
                .id_salt("hs-override-diffs")
                .default_open(!import.override_diffs.is_empty())
                .show(ui, |ui| {
                    widgets::help(ui, &i18n::t("hsimport-override-diffs-help"));
                    for (file, label) in &import.override_candidates {
                        let mut on = import.override_diffs.contains(file);
                        if ui.checkbox(&mut on, label).changed() {
                            change(
                                emit,
                                HsChange::OverrideDiff {
                                    file: file.clone(),
                                    include: on,
                                },
                            );
                        }
                        if let Some((_, _, add, rem, vol, sliders)) =
                            import.override_summary.iter().find(|(f, ..)| f == file)
                        {
                            let mut parts = Vec::new();
                            if *add > 0 {
                                parts.push(count("hsimport-added", *add));
                            }
                            if *rem > 0 {
                                parts.push(count("hsimport-removed", *rem));
                            }
                            if *vol {
                                parts.push(i18n::t("hsimport-custom-volume"));
                            }
                            if import.import_slider_bodies && *sliders > 0 {
                                parts.push(count("hsimport-slider-bodies", *sliders));
                            }
                            let detail = if parts.is_empty() {
                                i18n::t("hsimport-matches-base")
                            } else {
                                parts.join(" · ")
                            };
                            ui.label(t::meta(format!("    {detail}"), t::DIM));
                        }
                    }
                    if import.extra_channels > 0 {
                        ui.label(t::meta(
                            count("hsimport-diff-only-channels", import.extra_channels),
                            t::DIM,
                        ));
                    }
                    if import.group_keysounds && !import.instruments.is_empty() {
                        widgets::help(ui, &i18n::t("hsimport-override-keysounds-note"));
                    }
                });
        }
    });
}

/// Why a row's home slot is what it is (hitsound-import.md §13.5).
fn home_text(row: &HsRowView) -> (String, egui::Color32) {
    // Sample set and hitsound names are osu! terms (D-153).
    let slot = |set| {
        format!(
            "{} {}",
            set_name(set),
            sound_name(row.row.key.part.hitsound).to_lowercase()
        )
    };
    match &row.row.home {
        Home::Alone { count, moved } => {
            let mut parts = vec![i18n::tf(
                "hsimport-home-alone",
                &[
                    ("count", (*count).into()),
                    ("slot", slot(row.row.set).into()),
                ],
            )];
            for (set, n) in moved {
                parts.push(i18n::tf(
                    "hsimport-home-moved",
                    &[("set", set_name(*set).into()), ("count", (*n).into())],
                ));
            }
            (parts.join("; "), t::DIM)
        }
        Home::Guessed { count } => (
            i18n::tf(
                "hsimport-home-guessed",
                &[
                    ("count", (*count).into()),
                    ("set", set_name(row.row.set).into()),
                ],
            ),
            t::WARNING,
        ),
        Home::Skin => (i18n::t("hsimport-home-skin"), t::DIM),
        Home::Chosen => (i18n::t("hsimport-home-chosen"), t::DIM),
    }
}

fn sounds(ui: &mut Ui, view: &ProjectView, import: &HsImportView, emit: Emit<'_>) {
    widgets::section(ui, &i18n::t("hsimport-sounds"), |ui| {
        widgets::help(ui, &i18n::t("hsimport-sounds-help"));
        if import.detected_keysounds > 0 {
            let mut group = import.group_keysounds;
            if ui
                .checkbox(
                    &mut group,
                    i18n::tf(
                        "hsimport-group-keysounds",
                        &[("count", import.detected_keysounds.into())],
                    ),
                )
                .changed()
            {
                change(emit, HsChange::GroupKeysounds(group));
            }
            widgets::help(ui, &i18n::t("hsimport-group-keysounds-help"));
            if import.group_keysounds
                && !import.instruments.is_empty()
                && import.overflow_keysounds > 0
            {
                ui.label(t::meta(
                    count("hsimport-overflow-keysounds", import.overflow_keysounds),
                    t::DIM,
                ));
            }
            ui.add_space(t::SMALL);
        }
        let total = import.rack_entries.len();
        for (unified_idx, &entry) in import.rack_entries.iter().enumerate() {
            match entry {
                RackEntry::Instrument(id) => {
                    if let Some(inst) = import.instruments.iter().find(|i| i.id == id) {
                        ui.push_id(("hs-inst", inst.id), |ui| {
                            instrument_row(ui, unified_idx, total, inst, emit);
                        });
                    }
                }
                RackEntry::Row(key) => {
                    if let Some(row) = import.rows.iter().find(|r| r.row.key == key) {
                        ui.push_id(row.row.key, |ui| {
                            sound_row(ui, view, import, unified_idx, total, row, emit);
                        });
                    }
                }
            }
        }
        for (part, from_name, into_name) in &import.merged {
            ui.horizontal(|ui| {
                ui.label(t::meta(
                    i18n::tf(
                        "hsimport-merged-into",
                        &[
                            ("from", from_name.as_str().into()),
                            ("into", into_name.as_str().into()),
                        ],
                    ),
                    t::DIM,
                ));
                if ui.small_button(i18n::t("editor-undo")).clicked() {
                    change(
                        emit,
                        HsChange::Merge {
                            part: *part,
                            into: None,
                        },
                    );
                }
            });
        }
    });
}

fn instrument_row(
    ui: &mut Ui,
    index: usize,
    total: usize,
    inst: &hs_core::import::plan::InstrumentRow,
    emit: Emit<'_>,
) {
    let skipped = inst.skipped;
    let entry = RackEntry::Instrument(inst.id);
    Frame::new()
        .fill(if skipped { t::CHROME } else { t::INSET })
        .stroke(t::stroke(if skipped { t::GRID } else { t::EDGE }))
        .corner_radius(t::CONTROL_RADIUS)
        .inner_margin(Margin::same(6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if t::icon_button(ui, icons::PLAY, &i18n::t("hsimport-play-instrument")).clicked() {
                    emit(Intent::Job(Job::HsAuditionInstrument(inst.id)));
                }
                ui.label(t::icon(icons::PIANO_KEYS).size(13.0).color(if skipped {
                    t::DIM
                } else {
                    t::ACCENT
                }));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let last = index + 1 >= total;
                    if ui
                        .add_enabled_ui(!last, |ui| {
                            t::icon_button(ui, icons::ARROW_DOWN, &i18n::t("hsimport-lower"))
                        })
                        .inner
                        .clicked()
                    {
                        change(emit, HsChange::MoveRackEntry { entry, delta: 1 });
                    }
                    if ui
                        .add_enabled_ui(index > 0, |ui| {
                            t::icon_button(ui, icons::ARROW_UP, &i18n::t("hsimport-higher"))
                        })
                        .inner
                        .clicked()
                    {
                        change(emit, HsChange::MoveRackEntry { entry, delta: -1 });
                    }
                    let mut include = !skipped;
                    if ui
                        .checkbox(&mut include, "")
                        .on_hover_text(i18n::t("hsimport-include-channel"))
                        .changed()
                    {
                        change(
                            emit,
                            HsChange::SkipInstrument {
                                id: inst.id,
                                skip: !include,
                            },
                        );
                    }
                    if !skipped {
                        let vol_id = ui.make_persistent_id(("hs-inst-vol", inst.id));
                        let current = (inst.volume * 100.0).round() as u32;
                        let mut vol_pct = ui
                            .ctx()
                            .data_mut(|d| d.get_temp::<u32>(vol_id))
                            .unwrap_or(current);
                        let r = ui
                            .add(
                                DragValue::new(&mut vol_pct)
                                    .range(5..=100)
                                    .speed(1.0)
                                    .suffix("%"),
                            )
                            .on_hover_text(i18n::t("hsimport-channel-volume"));
                        if r.dragged() || r.has_focus() {
                            ui.ctx().data_mut(|d| d.insert_temp(vol_id, vol_pct));
                        } else {
                            ui.ctx().data_mut(|d| d.remove::<u32>(vol_id));
                            if (r.drag_stopped() || r.lost_focus() || r.changed())
                                && (vol_pct as f32 / 100.0 - inst.volume).abs() > 0.005
                            {
                                change(
                                    emit,
                                    HsChange::InstrumentVolume {
                                        id: inst.id,
                                        volume: vol_pct as f32 / 100.0,
                                    },
                                );
                            }
                        }
                    }
                    let colour = if skipped { t::DIM } else { t::TEXT };
                    if !skipped {
                        let name_id = ui.make_persistent_id(("hs-inst-name", inst.id));
                        let mut draft = ui
                            .ctx()
                            .data_mut(|d| d.get_temp::<String>(name_id))
                            .unwrap_or_else(|| inst.name.clone());
                        let response = ui.add(
                            egui::TextEdit::singleline(&mut draft)
                                .id(name_id)
                                .desired_width(ui.available_width().max(60.0))
                                .frame(false)
                                .text_color(colour),
                        );
                        let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
                        if response.has_focus() && !escape {
                            ui.ctx().data_mut(|d| d.insert_temp(name_id, draft.clone()));
                        } else {
                            let trimmed = draft.trim();
                            if response.lost_focus()
                                && !escape
                                && !trimmed.is_empty()
                                && trimmed != inst.name
                            {
                                change(
                                    emit,
                                    HsChange::RenameInstrument {
                                        id: inst.id,
                                        name: trimmed.to_owned(),
                                    },
                                );
                            }
                            ui.ctx().data_mut(|d| d.remove::<String>(name_id));
                        }
                    } else {
                        ui.add(
                            egui::Label::new(RichText::new(&inst.name).color(colour)).truncate(),
                        );
                    }
                });
            });
            let low = inst
                .keys
                .keys()
                .next()
                .map(|&k| hs_core::kit::note_name(k, Some(hs_core::instrument::MiddleC::C4)));
            let high = inst
                .keys
                .keys()
                .next_back()
                .map(|&k| hs_core::kit::note_name(k, Some(hs_core::instrument::MiddleC::C4)));
            let range = match (low, high) {
                (Some(a), Some(b)) if a != b => format!("{a}–{b}"),
                (Some(a), _) => a,
                _ => String::new(),
            };
            let meta = i18n::tf(
                "hsimport-instrument-meta",
                &[
                    ("keys", inst.keys.len().into()),
                    ("range", range.into()),
                    ("notes", inst.notes.len().into()),
                ],
            );
            ui.add(egui::Label::new(t::meta(&meta, t::DIM)).truncate())
                .on_hover_text(meta);
            ui.horizontal(|ui| {
                ui.add_enabled_ui(!skipped, |ui| {
                    ComboBox::from_id_salt(("hs-inst-set", inst.id))
                        .selected_text(set_name(inst.set))
                        .width(68.0)
                        .show_ui(ui, |ui| {
                            for set in SETS {
                                if ui
                                    .selectable_label(inst.set == set, set_name(set))
                                    .clicked()
                                    && inst.set != set
                                {
                                    change(emit, HsChange::InstrumentSet { id: inst.id, set });
                                }
                            }
                        });
                });
                ui.label(t::meta(sound_name(inst.hitsound).to_lowercase(), t::MUTED));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .small_button(i18n::t("hsimport-unfold-instrument"))
                        .on_hover_text(i18n::t("hsimport-unfold-instrument-hint"))
                        .clicked()
                    {
                        change(emit, HsChange::UnfoldInstrument(inst.id));
                    }
                });
            });
        });
    ui.add_space(t::SMALL);
}

fn sound_row(
    ui: &mut Ui,
    view: &ProjectView,
    import: &HsImportView,
    index: usize,
    total: usize,
    row: &HsRowView,
    emit: Emit<'_>,
) {
    let key = row.row.key;
    let entry = RackEntry::Row(key);
    let skipped = row.row.skipped;
    let is_existing = matches!(row.target, Target::Existing(_));
    let can_reorder = !is_existing || import.reorder_existing;
    Frame::new()
        .fill(t::INSET)
        .stroke(t::stroke(t::EDGE))
        .corner_radius(t::CONTROL_RADIUS)
        .inner_margin(Margin::same(6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if t::icon_button(ui, icons::PLAY, &i18n::t("hsimport-play-sound")).clicked() {
                    emit(Intent::Job(Job::HsAudition(key)));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let last = index + 1 >= total;
                    let down = ui
                        .add_enabled_ui(!last && can_reorder, |ui| {
                            t::icon_button(ui, icons::ARROW_DOWN, &i18n::t("hsimport-lower"))
                        })
                        .inner;
                    if down.clicked() {
                        change(emit, HsChange::MoveRackEntry { entry, delta: 1 });
                    } else if is_existing && !import.reorder_existing {
                        down.on_disabled_hover_text(i18n::t("hsimport-keep-place"));
                    }
                    let up = ui
                        .add_enabled_ui(index > 0 && can_reorder, |ui| {
                            t::icon_button(ui, icons::ARROW_UP, &i18n::t("hsimport-higher"))
                        })
                        .inner;
                    if up.clicked() {
                        change(emit, HsChange::MoveRackEntry { entry, delta: -1 });
                    } else if is_existing && !import.reorder_existing {
                        up.on_disabled_hover_text(i18n::t("hsimport-keep-place"));
                    }
                    ui.label(t::meta(
                        count("hsimport-hits", row.row.events.len()),
                        t::DIM,
                    ));
                    if !is_existing && !skipped {
                        let vol_id = ui.make_persistent_id(("hs-vol", key));
                        let current = (row.row.volume * 100.0).round() as u32;
                        let mut vol_pct = ui
                            .ctx()
                            .data_mut(|d| d.get_temp::<u32>(vol_id))
                            .unwrap_or(current);
                        let r = ui
                            .add(
                                DragValue::new(&mut vol_pct)
                                    .range(5..=100)
                                    .speed(1.0)
                                    .suffix("%"),
                            )
                            .on_hover_text(i18n::t("hsimport-channel-volume"));
                        if r.dragged() || r.has_focus() {
                            ui.ctx().data_mut(|d| d.insert_temp(vol_id, vol_pct));
                        } else {
                            ui.ctx().data_mut(|d| d.remove::<u32>(vol_id));
                            if (r.drag_stopped() || r.lost_focus() || r.changed())
                                && (vol_pct as f32 / 100.0 - row.row.volume).abs() > 0.005
                            {
                                change(
                                    emit,
                                    HsChange::Volume {
                                        row: key,
                                        volume: vol_pct as f32 / 100.0,
                                    },
                                );
                            }
                        }
                    } else if let Target::Existing(id) = row.target
                        && let Some(ch) = view.project.channel(id)
                    {
                        ui.label(t::meta(format!("{:.0}%", ch.volume * 100.0), t::DIM));
                    }
                    // Channel name: editable inline for new channels, label for
                    // existing/skipped.
                    let colour = if skipped { t::DIM } else { t::TEXT };
                    if !is_existing && !skipped {
                        let edit_id = ui.make_persistent_id(("hs-name", key));
                        let mut buf: String = ui
                            .ctx()
                            .data_mut(|d| d.get_temp::<String>(edit_id))
                            .unwrap_or_else(|| row.row.name.clone());
                        let response = ui.add(
                            egui::TextEdit::singleline(&mut buf)
                                .id(edit_id)
                                .desired_width(ui.available_width().max(60.0))
                                .frame(false)
                                .text_color(colour),
                        );
                        let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
                        if response.has_focus() && !escape {
                            ui.ctx().data_mut(|d| d.insert_temp(edit_id, buf.clone()));
                        } else {
                            let trimmed = buf.trim();
                            if response.lost_focus()
                                && !escape
                                && !trimmed.is_empty()
                                && trimmed != row.row.name
                            {
                                change(
                                    emit,
                                    HsChange::Rename {
                                        row: key,
                                        name: trimmed.to_owned(),
                                    },
                                );
                            }
                            ui.ctx().data_mut(|d| d.remove::<String>(edit_id));
                        }
                    } else {
                        ui.add(
                            egui::Label::new(RichText::new(&row.row.name).color(colour)).truncate(),
                        );
                    }
                });
            });
            let (home, colour) = home_text(row);
            let mut meta = home;
            if row.row.mixes > 0 {
                meta = i18n::tf(
                    "hsimport-in-mixes",
                    &[("home", meta.into()), ("count", row.row.mixes.into())],
                );
            }
            ui.label(t::meta(meta, colour));
            if row.row.unresolved {
                ui.label(t::meta(i18n::t("hsimport-unresolved"), t::WARNING));
            }
            if row.row.off_volume > 0 {
                ui.label(t::meta(
                    i18n::tf(
                        "hsimport-off-volume",
                        &[
                            ("count", row.row.off_volume.into()),
                            ("volume", (row.row.volume * 100.0).round().into()),
                        ],
                    ),
                    t::DIM,
                ));
            }
            ui.horizontal(|ui| {
                slot_combo(ui, row, !is_existing, emit);
                target_combo(ui, view, import, row, emit);
            });
            merge_menu(ui, import, row, emit);
        });
    ui.add_space(t::SMALL);
}

/// The home set; the sound type is fixed, since a merge never changes it.
fn slot_combo(ui: &mut Ui, row: &HsRowView, editable: bool, emit: Emit<'_>) {
    let part = row.row.key.part;
    let sound = sound_name(part.hitsound);
    let skin = !matches!(part.sound, PartSound::Audio(_));
    let enabled = !skin && editable;
    ui.add_enabled_ui(enabled, |ui| {
        ComboBox::from_id_salt(("hs-slot", row.row.key))
            .selected_text(format!("{} {sound}", set_name(row.row.set)))
            .width(120.0)
            .show_ui(ui, |ui| {
                for set in SETS {
                    let on = set == row.row.set;
                    if ui
                        .selectable_label(on, format!("{} {sound}", set_name(set)))
                        .clicked()
                        && !on
                    {
                        change(emit, HsChange::Home { part, set });
                    }
                }
            });
    })
    .response
    .on_disabled_hover_text(i18n::t(if skin {
        "hsimport-skin-own-set"
    } else {
        "hsimport-reused-own-slot"
    }));
}

fn target_combo(
    ui: &mut Ui,
    view: &ProjectView,
    import: &HsImportView,
    row: &HsRowView,
    emit: Emit<'_>,
) {
    let key = row.row.key;
    let label = if row.row.skipped {
        i18n::t("midi-skip")
    } else {
        match row.target {
            Target::New => i18n::t("browser-new-channel"),
            Target::Existing(id) => view.project.channel(id).map_or_else(
                || i18n::t("midi-deleted-channel"),
                |c| i18n::tf("hsimport-add-to", &[("channel", c.name.as_str().into())]),
            ),
        }
    };
    ComboBox::from_id_salt(("hs-target", key))
        .selected_text(label)
        .width(ui.available_width() - 8.0)
        .show_ui(ui, |ui| {
            let new = !row.row.skipped && row.target == Target::New;
            if ui
                .selectable_label(new, i18n::t("browser-new-channel"))
                .clicked()
                && !new
            {
                if row.row.skipped {
                    change(
                        emit,
                        HsChange::Skip {
                            row: key,
                            skip: false,
                        },
                    );
                }
                change(
                    emit,
                    HsChange::Target {
                        row: key,
                        target: Target::New,
                    },
                );
            }
            if ui
                .selectable_label(row.row.skipped, i18n::t("midi-skip"))
                .clicked()
                && !row.row.skipped
            {
                change(
                    emit,
                    HsChange::Skip {
                        row: key,
                        skip: true,
                    },
                );
            }
            let existing = view
                .project
                .channels
                .iter()
                .filter(|c| !c.is_instrument() && !import.new_ids.contains(&c.id));
            for channel in existing {
                let on = !row.row.skipped && row.target == Target::Existing(channel.id);
                let text = i18n::tf(
                    "hsimport-add-to-slot",
                    &[
                        ("channel", channel.name.as_str().into()),
                        (
                            "slot",
                            format!(
                                "{} {}",
                                set_name(channel.sample_set),
                                sound_name(channel.hitsound).to_lowercase()
                            )
                            .into(),
                        ),
                    ],
                );
                if ui.selectable_label(on, text).clicked() && !on {
                    if row.row.skipped {
                        change(
                            emit,
                            HsChange::Skip {
                                row: key,
                                skip: false,
                            },
                        );
                    }
                    change(
                        emit,
                        HsChange::Target {
                            row: key,
                            target: Target::Existing(channel.id),
                        },
                    );
                }
            }
        });
}

/// Merge this row's sound into another of the same type (two parts that are one sound).
fn merge_menu(ui: &mut Ui, import: &HsImportView, row: &HsRowView, emit: Emit<'_>) {
    let part = row.row.key.part;
    let others: Vec<&HsRowView> = import
        .rows
        .iter()
        .filter(|r| r.row.key.part != part && r.row.key.part.hitsound == part.hitsound)
        .collect();
    if others.is_empty() {
        return;
    }
    ui.menu_button(t::meta(i18n::t("hsimport-merge-into"), t::DIM), |ui| {
        for other in others {
            if ui.button(&other.row.name).clicked() {
                change(
                    emit,
                    HsChange::Merge {
                        part,
                        into: Some(other.row.key.part),
                    },
                );
                ui.close();
            }
        }
    });
}

fn mixes(ui: &mut Ui, import: &HsImportView, emit: Emit<'_>) {
    widgets::help(ui, &i18n::t("hsimport-mixes-help"));
    for (file, parts, left) in &import.mixes {
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(RichText::new(file).color(t::TEXT)).truncate());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .small_button(i18n::t("hsimport-rebuilt"))
                    .on_hover_text(i18n::t("hsimport-rebuilt-hint"))
                    .clicked()
                {
                    emit(Intent::Job(Job::HsAuditionMix {
                        file: file.clone(),
                        rebuilt: true,
                    }));
                }
                if ui
                    .small_button(i18n::t("hsimport-original"))
                    .on_hover_text(i18n::t("hsimport-original-hint"))
                    .clicked()
                {
                    emit(Intent::Job(Job::HsAuditionMix {
                        file: file.clone(),
                        rebuilt: false,
                    }));
                }
            });
        });
        let parts: Vec<String> = parts
            .iter()
            .map(|(name, g)| format!("{} ×{g:.2}", name.label()))
            .collect();
        ui.label(t::meta(
            i18n::tf(
                "hsimport-mix-parts",
                &[
                    ("parts", parts.join(" + ").into()),
                    ("left", (left * 100.0).round().into()),
                ],
            ),
            t::DIM,
        ));
        ui.add_space(t::SMALL);
    }
}

fn options(ui: &mut Ui, import: &HsImportView, emit: Emit<'_>) {
    if import.existing_order_conflict || import.reorder_existing {
        widgets::section(ui, &i18n::t("hsimport-channel-order"), |ui| {
            let mut reorder = import.reorder_existing;
            if ui
                .checkbox(&mut reorder, i18n::t("hsimport-reorder"))
                .changed()
            {
                change(emit, HsChange::ReorderExisting(reorder));
            }
            widgets::help(ui, &i18n::t("hsimport-reorder-help"));
        });
    }
    widgets::section(ui, &i18n::t("channel-volume"), |ui| {
        let mut replace = import.replace_volume;
        if ui
            .checkbox(&mut replace, i18n::t("hsimport-replace-volume"))
            .changed()
        {
            change(emit, HsChange::ReplaceVolume(replace));
        }
        let text = match (import.volume_points, import.project_has_volume) {
            (0, false) => i18n::t("hsimport-no-curve"),
            (0, true) => i18n::t("hsimport-no-curve-clears"),
            (n, false) => count("hsimport-volume-points", n),
            (n, true) => count("hsimport-volume-points-replace", n),
        };
        widgets::help(ui, &text);
    });
    if import.slider_body_count > 0 || import.bodies.tick_file.is_some() {
        widgets::section(ui, &i18n::t("hsimport-slider-bodies-title"), |ui| {
            let mut on = import.import_slider_bodies;
            if ui
                .checkbox(&mut on, i18n::t("hsimport-import-bodies"))
                .changed()
            {
                change(emit, HsChange::ImportSliderBodies(on));
            }
            let detail = if import.slider_body_count > 0 {
                i18n::tf(
                    "hsimport-bodies-detail",
                    &[
                        ("count", import.slider_body_count.into()),
                        ("files", import.slider_file_count.into()),
                    ],
                )
            } else {
                i18n::t("hsimport-tick-file-detail")
            };
            widgets::help(ui, &detail);
        });
    }
    egui::CollapsingHeader::new(t::display(i18n::t("hsimport-thresholds"), t::TITLE_SIZE))
        .id_salt("hs-thresholds")
        .default_open(false)
        .show(ui, |ui| {
            let s = import.settings;
            let mut next = s;
            // `tag` names the draft, not the localized label, so a language switch keeps
            // it (D-151).
            let field =
                |ui: &mut Ui, tag: &str, value: &mut f64, range: std::ops::RangeInclusive<f64>| {
                    widgets::field(ui, &i18n::t(tag), |ui| {
                        let id = ui.make_persistent_id(("hs-threshold", tag));
                        let mut draft = ui
                            .ctx()
                            .data_mut(|d| d.get_temp::<f64>(id))
                            .unwrap_or(*value);
                        let r = ui.add(
                            DragValue::new(&mut draft)
                                .range(range)
                                .speed(0.005)
                                .max_decimals(3),
                        );
                        if r.dragged() || r.has_focus() {
                            ui.ctx().data_mut(|d| d.insert_temp(id, draft));
                            false
                        } else {
                            ui.ctx().data_mut(|d| d.remove::<f64>(id));
                            if r.drag_stopped() || r.lost_focus() || r.changed() {
                                *value = draft;
                                true
                            } else {
                                false
                            }
                        }
                    })
                };
            let a = field(ui, "hsimport-same-sound", &mut next.same_sound, 0.8..=0.999);
            let b = field(
                ui,
                "hsimport-most-left-over",
                &mut next.max_residual,
                0.02..=0.5,
            );
            let c = field(ui, "hsimport-faintest-part", &mut next.min_gain, 0.01..=0.5);
            if (a || b || c) && next != s {
                change(emit, HsChange::Settings(next));
            }
            widgets::help(ui, &i18n::t("hsimport-thresholds-help"));
        });
}

fn summary(ui: &mut Ui, import: &HsImportView, emit: Emit<'_>) {
    widgets::section(ui, &i18n::t("midi-summary"), |ui| {
        let line = |ui: &mut Ui, text: String, colour| {
            ui.label(RichText::new(text).color(colour));
        };
        let live = || import.rows.iter().filter(|r| !r.row.skipped);
        let guessed = live()
            .filter(|r| matches!(r.row.home, Home::Guessed { .. }))
            .count();
        if guessed > 0 {
            line(ui, count("hsimport-guessed", guessed), t::WARNING);
        }
        let unresolved = live().filter(|r| r.row.unresolved).count();
        if unresolved > 0 {
            line(ui, count("hsimport-kept-whole", unresolved), t::WARNING);
        }
        let off: usize = live().map(|r| r.row.off_volume).sum();
        if off > 0 {
            line(ui, count("hsimport-off-volume-summary", off), t::MUTED);
        }
        for (above, below, times) in &import.broken {
            line(
                ui,
                i18n::tf(
                    "hsimport-broken",
                    &[
                        ("above", above.as_str().into()),
                        ("below", below.as_str().into()),
                        ("count", times.len().into()),
                    ],
                ),
                t::WARNING,
            );
            ui.horizontal_wrapped(|ui| {
                for &time in times.iter().take(20) {
                    if ui.small_button(timecode(f64::from(time))).clicked() {
                        seek(emit, f64::from(time));
                    }
                }
                if times.len() > 20 {
                    ui.label(t::muted(count("hsimport-and-more", times.len() - 20)));
                }
            });
        }
        if import.bodies.mute_slides {
            line(ui, i18n::t("hsimport-mute-slides"), t::MUTED);
        }
        if import.bodies.mute_ticks {
            line(ui, i18n::t("hsimport-mute-ticks"), t::MUTED);
        }
        if import.import_slider_bodies && import.slider_body_count > 0 {
            line(
                ui,
                i18n::tf(
                    "hsimport-bodies-will-import",
                    &[
                        ("count", import.slider_body_count.into()),
                        ("files", import.slider_file_count.into()),
                    ],
                ),
                t::MUTED,
            );
        }
        if import.bodies.not_imported > 0 {
            line(
                ui,
                count("hsimport-ticks-not-imported", import.bodies.not_imported),
                t::WARNING,
            );
        }
        if !import.unreadable.is_empty() {
            line(
                ui,
                i18n::tf(
                    "hsimport-unreadable",
                    &[
                        ("files", crate::notice_text::list(&import.unreadable).into()),
                        ("count", import.unreadable.len().into()),
                    ],
                ),
                t::WARNING,
            );
        }
        if !import.copy_failed.is_empty() {
            line(
                ui,
                i18n::tf(
                    "hsimport-copy-failed",
                    &[
                        (
                            "files",
                            crate::notice_text::list(&import.copy_failed).into(),
                        ),
                        ("count", import.copy_failed.len().into()),
                    ],
                ),
                t::WARNING,
            );
        }
        match (&import.check, check_line(import)) {
            (Some(check), Some((text, colour))) => {
                line(ui, text, colour);
                if check.silent_normals > 0 {
                    line(
                        ui,
                        count("hsimport-silent-normals", check.silent_normals),
                        t::WARNING,
                    );
                }
                if !check.close.is_empty() {
                    egui::CollapsingHeader::new(t::muted(count(
                        "hsimport-close",
                        check.close.len(),
                    )))
                    .id_salt("hs-close")
                    .default_open(false)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for &time in check.close.iter().take(40) {
                                if ui.small_button(timecode(f64::from(time))).clicked() {
                                    seek(emit, f64::from(time));
                                }
                            }
                            if check.close.len() > 40 {
                                ui.label(t::muted(count(
                                    "hsimport-and-more",
                                    check.close.len() - 40,
                                )));
                            }
                        });
                    });
                }
                if !check.different.is_empty() {
                    widgets::help(ui, &i18n::t("hsimport-different"));
                    ui.horizontal_wrapped(|ui| {
                        for (time, reason) in check.different.iter().take(40) {
                            if ui
                                .small_button(timecode(f64::from(*time)))
                                .on_hover_text(reason_text(reason))
                                .clicked()
                            {
                                seek(emit, f64::from(*time));
                            }
                        }
                        if check.different.len() > 40 {
                            ui.label(t::muted(count(
                                "hsimport-and-more",
                                check.different.len() - 40,
                            )));
                        }
                    });
                }
            }
            _ => widgets::help(ui, &i18n::t("hsimport-mania-no-check")),
        }
    });
}
