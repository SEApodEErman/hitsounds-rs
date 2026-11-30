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
    ui.label(RichText::new(text).color(t::TEXT));
    if let Some((line, colour)) = check_line(import) {
        ui.label(t::meta(line, colour));
    }
}

fn footer(ui: &mut Ui, import: &HsImportView, emit: Emit<'_>) {
    ui.add_space(t::SMALL);
    ui.horizontal(|ui| {
        let ok = import.hits > 0;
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
            sound_row(ui, view, import, index, row, emit);
        }
        for (part, into) in &import.merged {
            ui.horizontal(|ui| {
                ui.label(t::meta(format!("A sound is merged into {into}"), t::DIM));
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
                let colour = if skipped { t::DIM } else { t::TEXT };
                ui.add(egui::Label::new(RichText::new(&row.row.name).color(colour)).truncate());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let last = index + 1 == import.rows.len();
                    let down = ui.add_enabled_ui(!last, |ui| {
                        t::icon_button(ui, icons::ARROW_DOWN, "Lower priority")
                    });
                    if down.inner.clicked() {
                        change(
                            emit,
                            HsChange::Move {
                                row: key,
                                to: index + 1,
                            },
                        );
                    }
                    let up = ui.add_enabled_ui(index > 0, |ui| {
                        t::icon_button(ui, icons::ARROW_UP, "Higher priority")
                    });
                    if up.inner.clicked() {
                        change(
                            emit,
                            HsChange::Move {
                                row: key,
                                to: index - 1,
                            },
                        );
                    }
                    ui.label(t::meta(plural(row.row.events.len(), "hit", "hits"), t::DIM));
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
                slot_combo(ui, row, emit);
                target_combo(ui, view, import, row, emit);
            });
            merge_menu(ui, import, row, emit);
        });
    ui.add_space(t::SMALL);
}

/// The home set; the sound type is fixed, since a merge never changes it.
fn slot_combo(ui: &mut Ui, row: &HsRowView, emit: Emit<'_>) {
    let part = row.row.key.part;
    let sound = sound_name(part.hitsound);
    let enabled = matches!(part.sound, PartSound::Audio(_));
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
    .on_disabled_hover_text("A skin sound belongs to its own set");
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
    egui::CollapsingHeader::new(t::display("Split thresholds", t::TITLE_SIZE))
        .id_salt("hs-thresholds")
        .default_open(false)
        .show(ui, |ui| {
            let s = import.settings;
            let mut next = s;
            let field = |ui: &mut Ui, label: &str, value: &mut f64, range: std::ops::RangeInclusive<f64>| {
                widgets::field(ui, label, |ui| {
                    let r = ui.add(DragValue::new(value).range(range).speed(0.005).max_decimals(3));
                    r.drag_stopped() || r.lost_focus()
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
        }
        if import.bodies.mute_slides {
            line(
                ui,
                "Slider slides are blanks in this mapset, so export mutes them".into(),
                t::MUTED,
            );
        }
        if import.bodies.mute_ticks {
            line(
                ui,
                "Slider ticks are blanks in this mapset, so export mutes them".into(),
                t::MUTED,
            );
        }
        if import.bodies.not_imported > 0 {
            line(
                ui,
                format!(
                    "{} not imported",
                    plural(
                        import.bodies.not_imported,
                        "slider body or tick sound",
                        "slider body and tick sounds"
                    )
                ),
                t::MUTED,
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
                if !check.close.is_empty() {
                    line(
                        ui,
                        format!(
                            "{} with a sound at another volume",
                            plural(check.close.len(), "hit", "hits")
                        ),
                        t::MUTED,
                    );
                }
                if !check.different.is_empty() {
                    widgets::help(ui, "These hits rebuild differently. Click one to go there:");
                    ui.horizontal_wrapped(|ui| {
                        for &time in check.different.iter().take(40) {
                            if ui.small_button(timecode(f64::from(time))).clicked() {
                                seek(emit, f64::from(time));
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
