//! The hitsound import tab of the right dock (D-139, design.md §13.5). It exists only
//! while an import is pending. Every control sends one change to the session, which
//! plans again, so the ghosts on the timeline and the summary follow at once.

use super::{canvas::seek, grid::timecode, rail::SETS, rail::set_name, rail::sound_name};
use crate::{
    app::Intent,
    theme as t,
    views::Emit,
    widgets,
    worker::{HsImportView, HsRowView, Job, ProjectView},
};
use eframe::egui::{
    self, Align, Button, ComboBox, DragValue, Frame, Layout, Margin, RichText, ScrollArea, Ui,
};
use egui_phosphor::regular as icons;
use hs_core::import::plan::{Home, PartSound};
use hs_core::import::source::Mode;
use hs_session::hs_import::{HsChange, Target};

fn change(emit: Emit<'_>, change: HsChange) {
    emit(Intent::Job(Job::HsImport(change)));
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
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
                                format!("Mixes ({})", import.mixes.len()),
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
        format!("{} of {} hits rebuild exactly", check.matched, check.total),
        colour,
    ))
}

fn headline(ui: &mut Ui, import: &HsImportView) {
    let reused = import
        .rows
        .iter()
        .filter(|r| !r.row.skipped && matches!(r.target, Target::Existing(_)))
        .count();
    let mut text = plural(import.new_ids.len(), "new channel", "new channels");
    if reused > 0 {
        text.push_str(&format!(" · {reused} reused"));
    }
    text.push_str(&format!(" · {}", plural(import.hits, "hit", "hits")));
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
        text.push_str(&format!(
            " · {}",
            plural(overrides, "override", "overrides")
        ));
    }
    if import.import_slider_bodies && import.slider_body_count > 0 {
        text.push_str(&format!(
            " · {}",
            plural(import.slider_body_count, "slider body", "slider bodies")
        ));
    }
    ui.label(RichText::new(text).color(t::TEXT));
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
                t::primary(ui, (t::icon(icons::DOWNLOAD_SIMPLE), "Import"))
            })
            .inner;
        if button.clicked() {
            emit(Intent::Job(Job::CommitHs));
        }
        if ui.add(Button::new("Cancel")).clicked() {
            emit(Intent::Job(Job::CancelHs));
        }
    });
}

fn source(ui: &mut Ui, import: &HsImportView, emit: Emit<'_>) {
    widgets::section(ui, "Source", |ui| {
        widgets::field(ui, "Difficulty", |ui| {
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
                        .button((t::icon(icons::FOLDER_OPEN), "Choose .osu…"))
                        .clicked()
                    {
                        emit(Intent::Job(Job::HitsoundImport(None)));
                    }
                });
        });
        let mode = match import.mode {
            Mode::Standard => "osu!standard",
            Mode::Catch => "osu!catch",
            Mode::Mania => "osu!mania layers",
        };
        ui.add(egui::Label::new(t::muted(format!("{} · {mode}", import.file_name))).truncate());
        widgets::help(
            ui,
            "Merged samples are taken apart: each sound that was ever mixed in becomes one channel on its own slot, and export merges them again, with any keysounds you add.",
        );
        if import.mode != Mode::Mania && !import.override_candidates.is_empty() {
            ui.add_space(t::SMALL);
            let title = if import.override_diffs.is_empty() {
                "Overrides from other difficulties".to_owned()
            } else {
                format!(
                    "Overrides from other difficulties ({})",
                    import.override_diffs.len()
                )
            };
            egui::CollapsingHeader::new(t::muted(title))
                .id_salt("hs-override-diffs")
                .default_open(!import.override_diffs.is_empty())
                .show(ui, |ui| {
                    widgets::help(
                        ui,
                        "Check already-hitsounded difficulties whose differences from the base difficulty should import as per-diff overrides. Leave unhitsounded difficulties unchecked.",
                    );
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
                                parts.push(format!("+{add} added"));
                            }
                            if *rem > 0 {
                                parts.push(format!("−{rem} removed"));
                            }
                            if *vol {
                                parts.push("custom volume".to_owned());
                            }
                            if import.import_slider_bodies && *sliders > 0 {
                                parts.push(plural(*sliders, "slider body", "slider bodies"));
                            }
                            let detail = if parts.is_empty() {
                                "matches base".to_owned()
                            } else {
                                parts.join(" · ")
                            };
                            ui.label(t::meta(format!("    {detail}"), t::DIM));
                        }
                    }
                    if import.extra_channels > 0 {
                        ui.label(t::meta(
                            format!(
                                "{} added with no base hits (override-only)",
                                plural(
                                    import.extra_channels,
                                    "diff-only channel",
                                    "diff-only channels"
                                )
                            ),
                            t::DIM,
                        ));
                    }
                });
        }
    });
}

/// Why a row's home slot is what it is (§13.5).
fn home_text(row: &HsRowView) -> (String, egui::Color32) {
    let slot = |set| {
        format!(
            "{} {}",
            set_name(set),
            sound_name(row.row.key.part.hitsound).to_lowercase()
        )
    };
    match &row.row.home {
        Home::Alone { count, moved } => {
            let mut text = format!("alone {count}× on {}", slot(row.row.set));
            for (set, n) in moved {
                text.push_str(&format!("; moved to {} {n}×", set_name(*set)));
            }
            (text, t::DIM)
        }
        Home::Guessed { count } => (
            format!(
                "guessed: never alone, {count}× in {} mixes",
                set_name(row.row.set)
            ),
            t::WARNING,
        ),
        Home::Skin => ("the skin's sound".to_owned(), t::DIM),
        Home::Chosen => ("set by hand".to_owned(), t::DIM),
    }
}

fn sounds(ui: &mut Ui, view: &ProjectView, import: &HsImportView, emit: Emit<'_>) {
    widgets::section(ui, "Sounds", |ui| {
        widgets::help(
            ui,
            "One row per sound, in rack order: the top one wins where sample sets merge. Change a home slot, the order, or merge two rows that are one sound.",
        );
        for (index, row) in import.rows.iter().enumerate() {
            ui.push_id(row.row.key, |ui| {
                sound_row(ui, view, import, index, row, emit);
            });
        }
        for (part, from_name, into_name) in &import.merged {
            ui.horizontal(|ui| {
                ui.label(t::meta(
                    format!("{from_name} is merged into {into_name}"),
                    t::DIM,
                ));
                if ui.small_button("Undo").clicked() {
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

fn sound_row(
    ui: &mut Ui,
    view: &ProjectView,
    import: &HsImportView,
    index: usize,
    row: &HsRowView,
    emit: Emit<'_>,
) {
    let key = row.row.key;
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
                if t::icon_button(ui, icons::PLAY, "Play this sound").clicked() {
                    emit(Intent::Job(Job::HsAudition(key)));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let last = index + 1 == import.rows.len();
                    let down = ui
                        .add_enabled_ui(!last && can_reorder, |ui| {
                            t::icon_button(ui, icons::ARROW_DOWN, "Lower priority")
                        })
                        .inner;
                    if down.clicked() {
                        change(
                            emit,
                            HsChange::Move {
                                row: key,
                                to: index + 1,
                            },
                        );
                    } else if is_existing && !import.reorder_existing {
                        down.on_disabled_hover_text(
                            "Existing channels keep their place unless Reorder existing channels is on",
                        );
                    }
                    let up = ui
                        .add_enabled_ui(index > 0 && can_reorder, |ui| {
                            t::icon_button(ui, icons::ARROW_UP, "Higher priority")
                        })
                        .inner;
                    if up.clicked() {
                        change(
                            emit,
                            HsChange::Move {
                                row: key,
                                to: index - 1,
                            },
                        );
                    } else if is_existing && !import.reorder_existing {
                        up.on_disabled_hover_text(
                            "Existing channels keep their place unless Reorder existing channels is on",
                        );
                    }
                    ui.label(t::meta(plural(row.row.events.len(), "hit", "hits"), t::DIM));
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
                            .on_hover_text("Channel volume");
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
                    // Channel name: editable inline for new channels, label for existing/skipped.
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
                meta.push_str(&format!(" · in {}", plural(row.row.mixes, "mix", "mixes")));
            }
            ui.label(t::meta(meta, colour));
            if row.row.unresolved {
                ui.label(t::meta(
                    "Unresolved: this file holds a sound never heard alone, so it stays whole",
                    t::WARNING,
                ));
            }
            if row.row.off_volume > 0 {
                ui.label(t::meta(
                    format!(
                        "{} at another volume in a mix come back at {:.0} %",
                        plural(row.row.off_volume, "hit", "hits"),
                        row.row.volume * 100.0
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
    .on_disabled_hover_text(if skin {
        "A skin sound belongs to its own set"
    } else {
        "Reused channels keep their own slot"
    });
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
        "Skip".to_owned()
    } else {
        match row.target {
            Target::New => "New channel".to_owned(),
            Target::Existing(id) => view.project.channel(id).map_or_else(
                || "A deleted channel".to_owned(),
                |c| format!("Add to {}", c.name),
            ),
        }
    };
    ComboBox::from_id_salt(("hs-target", key))
        .selected_text(label)
        .width(ui.available_width() - 8.0)
        .show_ui(ui, |ui| {
            let new = !row.row.skipped && row.target == Target::New;
            if ui.selectable_label(new, "New channel").clicked() && !new {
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
            if ui.selectable_label(row.row.skipped, "Skip").clicked() && !row.row.skipped {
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
                let text = format!(
                    "Add to {} ({} {})",
                    channel.name,
                    set_name(channel.sample_set),
                    sound_name(channel.hitsound).to_lowercase()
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
    ui.menu_button(t::meta("Merge into…", t::DIM), |ui| {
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
    widgets::help(
        ui,
        "Each mixed file and the sounds it was split into. Play it next to its rebuild to hear the split.",
    );
    for (file, parts, left) in &import.mixes {
        ui.horizontal(|ui| {
            ui.add(egui::Label::new(RichText::new(file).color(t::TEXT)).truncate());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .small_button("Rebuilt")
                    .on_hover_text("Play the parts mixed again")
                    .clicked()
                {
                    emit(Intent::Job(Job::HsAuditionMix {
                        file: file.clone(),
                        rebuilt: true,
                    }));
                }
                if ui
                    .small_button("Original")
                    .on_hover_text("Play the file as it is")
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
            .map(|(name, g)| format!("{name} ×{g:.2}"))
            .collect();
        ui.label(t::meta(
            format!("= {} · {:.0} % left over", parts.join(" + "), left * 100.0),
            t::DIM,
        ));
        ui.add_space(t::SMALL);
    }
}

fn options(ui: &mut Ui, import: &HsImportView, emit: Emit<'_>) {
    if import.existing_order_conflict || import.reorder_existing {
        widgets::section(ui, "Channel order", |ui| {
            let mut reorder = import.reorder_existing;
            if ui
                .checkbox(
                    &mut reorder,
                    "Reorder existing channels to match imported priority",
                )
                .changed()
            {
                change(emit, HsChange::ReorderExisting(reorder));
            }
            widgets::help(
                ui,
                "A reused channel currently sits out of order for the imported merges. Turn this on to move reused and new channels into the planned priority order while leaving other channels in place.",
            );
        });
    }
    widgets::section(ui, "Volume", |ui| {
        let mut replace = import.replace_volume;
        if ui
            .checkbox(
                &mut replace,
                "Replace the hit volume curve with the difficulty's greenlines",
            )
            .changed()
        {
            change(emit, HsChange::ReplaceVolume(replace));
        }
        let text = match (import.volume_points, import.project_has_volume) {
            (0, false) => "Every hit is at 100 %, so there's no curve to take.".to_owned(),
            (0, true) => "Every hit is at 100 %: replacing clears the project's curve.".to_owned(),
            (n, has) => format!(
                "The greenlines make {}.{}",
                plural(n, "volume point", "volume points"),
                if has {
                    " The project already has a curve."
                } else {
                    ""
                }
            ),
        };
        widgets::help(ui, &text);
    });
    if import.slider_body_count > 0 || import.bodies.tick_file.is_some() {
        widgets::section(ui, "Slider bodies", |ui| {
            let mut on = import.import_slider_bodies;
            if ui
                .checkbox(&mut on, "Import custom slider body and tick sounds")
                .changed()
            {
                change(emit, HsChange::ImportSliderBodies(on));
            }
            let detail = if import.slider_body_count > 0 {
                format!(
                    "{} ({}) import as per-difficulty slider body overrides.",
                    plural(import.slider_body_count, "slider body", "slider bodies"),
                    plural(import.slider_file_count, "custom file", "custom files"),
                )
            } else {
                "Uniform custom slider tick file imports into Project settings › Slider sounds."
                    .to_owned()
            };
            widgets::help(ui, &detail);
        });
    }
    egui::CollapsingHeader::new(t::display("Split thresholds", t::TITLE_SIZE))
        .id_salt("hs-thresholds")
        .default_open(false)
        .show(ui, |ui| {
            let s = import.settings;
            let mut next = s;
            let field = |ui: &mut Ui, label: &str, value: &mut f64, range: std::ops::RangeInclusive<f64>| {
                widgets::field(ui, label, |ui| {
                    let id = ui.make_persistent_id(("hs-threshold", label));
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
            let a = field(ui, "Same sound", &mut next.same_sound, 0.8..=0.999);
            let b = field(ui, "Most left over", &mut next.max_residual, 0.02..=0.5);
            let c = field(ui, "Faintest part", &mut next.min_gain, 0.01..=0.5);
            if (a || b || c) && next != s {
                change(emit, HsChange::Settings(next));
            }
            widgets::help(
                ui,
                "Two files are one sound at this correlation or more. A mix is split only if its parts leave at most this much of its energy over. Changing these analyses the files again and resets the choices above.",
            );
        });
}

fn summary(ui: &mut Ui, import: &HsImportView, emit: Emit<'_>) {
    widgets::section(ui, "Summary", |ui| {
        let line = |ui: &mut Ui, text: String, colour| {
            ui.label(RichText::new(text).color(colour));
        };
        let live = || import.rows.iter().filter(|r| !r.row.skipped);
        let guessed = live()
            .filter(|r| matches!(r.row.home, Home::Guessed { .. }))
            .count();
        if guessed > 0 {
            line(
                ui,
                format!(
                    "{} never heard alone; their set is guessed",
                    plural(guessed, "sound", "sounds")
                ),
                t::WARNING,
            );
        }
        let unresolved = live().filter(|r| r.row.unresolved).count();
        if unresolved > 0 {
            line(
                ui,
                format!(
                    "{} kept whole: they hold a sound never heard alone",
                    plural(unresolved, "mix", "mixes")
                ),
                t::WARNING,
            );
        }
        let off: usize = live().map(|r| r.row.off_volume).sum();
        if off > 0 {
            line(
                ui,
                format!(
                    "{} at another volume in a mix come back at their channel's volume",
                    plural(off, "hit", "hits")
                ),
                t::MUTED,
            );
        }
        for (above, below, times) in &import.broken {
            line(
                ui,
                format!(
                    "{above} can't rank above {below} everywhere: {}",
                    plural(times.len(), "moment", "moments")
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
                    ui.label(t::muted(format!("and {} more", times.len() - 20)));
                }
            });
        }
        if import.bodies.mute_slides {
            line(
                ui,
                "Slider slides are blanks on every slider index, so export mutes them".into(),
                t::MUTED,
            );
        }
        if import.bodies.mute_ticks {
            line(
                ui,
                "Slider ticks are blanks on every slider index, so export mutes them".into(),
                t::MUTED,
            );
        }
        if import.import_slider_bodies && import.slider_body_count > 0 {
            line(
                ui,
                format!(
                    "{} ({}) will import as per-difficulty overrides",
                    plural(import.slider_body_count, "slider body", "slider bodies"),
                    plural(import.slider_file_count, "custom file", "custom files"),
                ),
                t::MUTED,
            );
        }
        if import.bodies.not_imported > 0 {
            line(
                ui,
                format!(
                    "{} not imported (non-uniform per-tick samples)",
                    plural(
                        import.bodies.not_imported,
                        "slider tick sound",
                        "slider tick sounds"
                    )
                ),
                t::WARNING,
            );
        }
        if !import.unreadable.is_empty() {
            line(
                ui,
                format!(
                    "Couldn't read {}; they play nothing",
                    import.unreadable.join(", ")
                ),
                t::WARNING,
            );
        }
        if !import.copy_failed.is_empty() {
            line(
                ui,
                format!(
                    "Couldn't copy {}; those channels play the skin's sound",
                    import.copy_failed.join(", ")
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
                        format!(
                            "{} used a blank hitnormal file and rebuild with a skin hitnormal",
                            plural(check.silent_normals, "hit", "hits")
                        ),
                        t::WARNING,
                    );
                }
                if !check.close.is_empty() {
                    egui::CollapsingHeader::new(t::muted(format!(
                        "{} with a sound at another volume",
                        plural(check.close.len(), "hit", "hits")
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
                                ui.label(t::muted(format!("and {} more", check.close.len() - 40)));
                            }
                        });
                    });
                }
                if !check.different.is_empty() {
                    widgets::help(
                        ui,
                        "These hits rebuild differently. Hover for why; click one to go there:",
                    );
                    ui.horizontal_wrapped(|ui| {
                        for (time, reason) in check.different.iter().take(40) {
                            if ui
                                .small_button(timecode(f64::from(*time)))
                                .on_hover_text(reason.describe())
                                .clicked()
                            {
                                seek(emit, f64::from(*time));
                            }
                        }
                        if check.different.len() > 40 {
                            ui.label(t::muted(format!("and {} more", check.different.len() - 40)));
                        }
                    });
                }
            }
            _ => widgets::help(
                ui,
                "Mania notes aren't objects a difficulty plays, so there's nothing to check them against.",
            ),
        }
    });
}
