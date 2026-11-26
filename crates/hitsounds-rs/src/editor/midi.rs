//! The MIDI import tab of the right dock (D-101, design.md §12.9). It exists only while
//! an import is pending; every control sends one change to the session, which runs the
//! import again, so the ghosts on the timeline and the summary follow at once.

use super::{grid::timecode, rail::DragItem, rail::SETS, rail::set_name, rail::sound_name};
use crate::{
    app::Intent,
    theme as t,
    views::Emit,
    widgets::{self, Hint, Segment},
    worker::{ImportView, Job, ProjectView, SoundFonts},
};
use eframe::egui::{
    self, Align, Button, ComboBox, DragValue, Frame, Id, Key, Layout, Margin, RichText, Sense, Ui,
};
use egui_phosphor::regular as icons;
use hs_core::midi::{Anchor, Division, Snap, SourceKey, Timing, TimingMode, gm};
use hs_core::{InstrumentSource, SampleSource};
use hs_session::Clock;
use hs_session::midi_import::{Choice, ImportChange, Row};
use osu_format::Hitsound;

fn change(emit: Emit<'_>, change: ImportChange) {
    emit(Intent::Job(Job::MidiImport(change)));
}

#[allow(clippy::too_many_arguments)] // Frame inputs are passed flat, as in the other views.
pub fn show(
    ui: &mut Ui,
    view: &ProjectView,
    import: &ImportView,
    soundfonts: &SoundFonts,
    maps: &[String],
    clock: &Clock,
    ready: bool,
    emit: Emit<'_>,
) {
    ui.add_enabled_ui(ready, |ui| {
        file(ui, import);
        timing(ui, import, clock, emit);
        widgets::section(ui, "Snap", |ui| {
            let snap = import.settings.snap;
            let mut on = snap.enabled;
            if ui
                .checkbox(&mut on, "Snap to the beat grid")
                .on_hover_text("Each note or chord moves to the nearest 1/1 to 1/16 tick within the tolerance")
                .changed()
            {
                change(emit, ImportChange::Snap(Snap { enabled: on, ..snap }));
            }
            if on
                && let Some(ms) = widgets::field(ui, "Tolerance", |ui| {
                    ms_field(ui, Id::new("midi-snap"), snap.tolerance_ms, 0.0..=20.0)
                })
            {
                change(emit, ImportChange::Snap(Snap { tolerance_ms: ms, ..snap }));
            }
        });
        widgets::section(ui, "Grouping", |ui| {
            if let Some(ms) = widgets::field(ui, "Leniency", |ui| {
                ms_field(ui, Id::new("midi-group"), import.settings.grouping_leniency_ms, 0.0..=50.0)
            }) {
                change(emit, ImportChange::Grouping(ms));
            }
            widgets::help(
                ui,
                "Notes this close together become one moment, at the time of the note on the highest channel, as export does. A chord played a few ms apart then lands on one object in every difficulty. 0 turns it off.",
            );
        });
        widgets::section(ui, "Velocity", |ui| {
            let mut scale = import.settings.scale_velocity;
            if ui
                .checkbox(&mut scale, "Scale so the loudest note is 100 %")
                .changed()
            {
                change(emit, ImportChange::ScaleVelocity(scale));
            }
            widgets::help(
                ui,
                "A note's velocity sets its hit volume. Drum hits keep their channel's volume.",
            );
        });
        mapping(ui, view, import, soundfonts, maps, emit);
        summary(ui, import);
        footer(ui, import, emit);
    });
}

fn file(ui: &mut Ui, import: &ImportView) {
    widgets::section(ui, "File", |ui| {
        ui.add(egui::Label::new(RichText::new(&import.file_name).color(t::TEXT)).truncate());
        if import.link.is_some() {
            widgets::help(
                ui,
                "Editing this linked file's settings. Apply reloads it with them: only what changes is applied, and anything you edited in the app stays.",
            );
        }
        let division = match import.division {
            Division::Ticks(ppq) => format!("{ppq} ticks per beat"),
            Division::Smpte { fps, per_frame } => format!("SMPTE {fps} fps × {per_frame}"),
        };
        let tracks = import.tracks.len();
        ui.label(t::muted(format!(
            "Format {} · {tracks} track{} · {} notes · {} long",
            import.format,
            if tracks == 1 { "" } else { "s" },
            import.notes,
            timecode(import.length_ms),
        )));
        ui.label(t::muted(format!(
            "{} tempo change{} · {} time signature{} · {division}",
            import.tempo_changes,
            if import.tempo_changes == 1 { "" } else { "s" },
            import.signatures,
            if import.signatures == 1 { "" } else { "s" },
        )));
    });
}

fn timing(ui: &mut Ui, import: &ImportView, clock: &Clock, emit: Emit<'_>) {
    let timing = import.settings.timing;
    let smpte = matches!(import.division, Division::Smpte { .. });
    widgets::section(ui, "Timing", |ui| {
        let picked = widgets::segmented(
            ui,
            timing.mode,
            &[
                Segment {
                    value: TimingMode::Absolute,
                    icon: icons::CLOCK,
                    label: "Absolute",
                    hint: "Absolute: times from the MIDI's own tempo map, for a DAW project lined up with the song",
                    shortcut: "",
                    enabled: true,
                },
                Segment {
                    value: TimingMode::Map,
                    icon: icons::METRONOME,
                    label: "Map timing",
                    hint: if smpte {
                        "Map timing needs beats, and this file is timed in SMPTE frames"
                    } else {
                        "Map timing: the MIDI's beats laid onto the map's red lines from an anchor"
                    },
                    shortcut: "",
                    enabled: !smpte,
                },
            ],
            true,
        );
        if let Some(mode) = picked {
            let mut next = Timing { mode, ..timing };
            if mode == TimingMode::Map && timing.mode != TimingMode::Map {
                next.anchor = Anchor::default();
            }
            change(emit, ImportChange::Timing(next));
        }
        let offset = widgets::field(ui, "Offset", |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            let mut set = None;
            for step in [-10.0, -1.0] {
                if ui.small_button(format!("{step:+}")).clicked() {
                    set = Some(timing.offset_ms + step);
                }
            }
            let field = Id::new("midi-offset");
            if let Some(ms) = ms_field(ui, field, timing.offset_ms, -600_000.0..=600_000.0) {
                set = Some(ms);
            }
            for step in [1.0, 10.0] {
                if ui.small_button(format!("{step:+}")).clicked() {
                    set = Some(timing.offset_ms + step);
                }
            }
            set
        });
        if let Some(offset_ms) = offset {
            change(
                emit,
                ImportChange::Timing(Timing {
                    offset_ms,
                    ..timing
                }),
            );
        }
        widgets::help(
            ui,
            "Play the song and nudge until the notes line up. The arrow keys nudge by 1 ms while the field has focus, with Shift by 10.",
        );
        if ui
            .button((
                t::icon(icons::ARROW_LINE_RIGHT),
                "Align first note to playhead",
            ))
            .clicked()
        {
            change(emit, ImportChange::AlignFirstNote(clock.position_ms));
        }
        if timing.mode == TimingMode::Map {
            let anchor = timing.anchor;
            let moved = widgets::field(ui, "Anchor", |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let (mut bar, mut beat) = (anchor.bar, anchor.beat);
                ui.label(t::muted("Bar"));
                let a = ui.add(DragValue::new(&mut bar).range(1..=9999));
                ui.label(t::muted("beat"));
                let b = ui.add(DragValue::new(&mut beat).range(1..=32));
                ((a.drag_stopped() || a.lost_focus() || (a.changed() && !a.dragged()))
                    || (b.drag_stopped() || b.lost_focus() || (b.changed() && !b.dragged())))
                .then_some((bar, beat))
            });
            if let Some((bar, beat)) = moved {
                let anchor = Anchor {
                    bar,
                    beat,
                    ..anchor
                };
                change(emit, ImportChange::Timing(Timing { anchor, ..timing }));
            }
            let at = widgets::field(ui, "On map time", |ui| {
                let mut set = ms_field(ui, Id::new("midi-anchor"), anchor.ms, 0.0..=3_600_000.0);
                if ui.small_button("Set to playhead").clicked() {
                    set = Some(clock.position_ms.round());
                }
                set
            });
            if let Some(ms) = at {
                let anchor = Anchor { ms, ..anchor };
                change(emit, ImportChange::Timing(Timing { anchor, ..timing }));
            }
            widgets::help(
                ui,
                "That bar and beat of the MIDI lands on this map time, and every quarter note after it is one beat of the map's red lines.",
            );
        }
    });
}

/// A ms value that is sent once the drag or typing ends, not on every frame. Up and
/// Down nudge it by 1 ms while it has focus, with Shift by 10 (§12.9).
fn ms_field(ui: &mut Ui, id: Id, value: f64, range: std::ops::RangeInclusive<f64>) -> Option<f64> {
    let mut draft = ui.data(|d| d.get_temp::<f64>(id)).unwrap_or(value);
    let response = ui.add(
        DragValue::new(&mut draft)
            .range(range.clone())
            .speed(1.0)
            .max_decimals(1)
            .suffix(" ms")
            .update_while_editing(false),
    );
    if response.has_focus() {
        let nudge = ui.input_mut(|i| {
            let step = if i.modifiers.shift { 10.0 } else { 1.0 };
            let mut by = 0.0;
            for (key, sign) in [(Key::ArrowUp, 1.0), (Key::ArrowDown, -1.0)] {
                if i.consume_key(i.modifiers, key) {
                    by += sign * step;
                }
            }
            by
        });
        if nudge != 0.0 {
            ui.data_mut(|d| d.remove::<f64>(id));
            return Some((value + nudge).clamp(*range.start(), *range.end()));
        }
    }
    let busy = response.dragged() || response.has_focus();
    if busy {
        ui.data_mut(|d| d.insert_temp(id, draft));
        return None;
    }
    ui.data_mut(|d| d.remove::<f64>(id));
    (draft != value && (response.drag_stopped() || response.lost_focus() || response.changed()))
        .then_some(draft)
}

fn mapping(
    ui: &mut Ui,
    view: &ProjectView,
    import: &ImportView,
    soundfonts: &SoundFonts,
    maps: &[String],
    emit: Emit<'_>,
) {
    widgets::section(ui, "Mapping", |ui| {
        saved_maps(ui, import, maps, emit);
        widgets::help(
            ui,
            "One row per drum sound and per instrument. Drop a Browser sample on a drum row, or a kit on an instrument row, to make its new channel play it.",
        );
        for row in &import.rows {
            mapping_row(ui, view, import, row, soundfonts, emit);
        }
    });
}

/// Saved mappings (§12.9): start the rows from one, or save these rows as one, so a
/// DAW kit layout carries over to the next song.
fn saved_maps(ui: &mut Ui, import: &ImportView, maps: &[String], emit: Emit<'_>) {
    widgets::field(ui, "Saved mapping", |ui| {
        let mut picked = None;
        ComboBox::from_id_salt("midi-saved-map")
            .selected_text(import.map.as_deref().unwrap_or("None"))
            .width(ui.available_width() - 8.0)
            .show_ui(ui, |ui| {
                if ui.selectable_label(import.map.is_none(), "None").clicked() {
                    picked = Some(None);
                }
                for name in maps {
                    let on = import.map.as_deref() == Some(name.as_str());
                    if ui.selectable_label(on, name).clicked() {
                        picked = Some(Some(name.clone()));
                    }
                }
            });
        if let Some(name) = picked
            && name != import.map
        {
            emit(Intent::Job(Job::UseMidiMap(name)));
        }
    });
    let id = Id::new("midi-map-name");
    let mut draft = ui
        .data(|d| d.get_temp::<String>(id))
        .unwrap_or_else(|| import.map.clone().unwrap_or_default());
    ui.horizontal(|ui| {
        let field = ui.add(
            egui::TextEdit::singleline(&mut draft)
                .hint_text("Mapping name")
                .desired_width(ui.available_width() - 150.0),
        );
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let save = ui.add_enabled(
            !draft.trim().is_empty(),
            Button::new((t::icon(icons::FLOPPY_DISK), "Save mapping as")),
        );
        if (save.clicked() || enter) && !draft.trim().is_empty() {
            emit(Intent::Job(Job::SaveMidiMap(draft.trim().to_owned())));
        }
    });
    ui.data_mut(|d| d.insert_temp(id, draft));
}

fn choice_label(view: &ProjectView, choice: &Choice, drum: bool) -> String {
    match choice {
        Choice::Skip => "Skip".to_owned(),
        Choice::Existing(id) => view
            .project
            .channel(*id)
            .map_or_else(|| "A deleted channel".to_owned(), |c| c.name.clone()),
        Choice::NewSample { .. } | Choice::NewInstrument { .. } if drum => {
            "New sample channel".to_owned()
        }
        _ => "New instrument channel".to_owned(),
    }
}

fn mapping_row(
    ui: &mut Ui,
    view: &ProjectView,
    import: &ImportView,
    row: &Row,
    soundfonts: &SoundFonts,
    emit: Emit<'_>,
) {
    let source = row.info.key;
    let drum = source.is_drum();
    let instrument_locked = !drum && import.layer.is_some();
    let frame = Frame::new()
        .fill(t::INSET)
        .stroke(t::stroke(t::EDGE))
        .corner_radius(t::CONTROL_RADIUS)
        .inner_margin(Margin::same(6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let glyph = if drum { icons::DISC } else { icons::PIANO_KEYS };
                ui.label(t::icon(glyph).color(t::MUTED));
                ui.add(egui::Label::new(RichText::new(&row.info.name).color(t::TEXT)).truncate());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(t::meta(format!("{} notes", row.info.notes), t::DIM));
                });
            });
            let (low, high) = row.info.keys;
            let keys = if low == high {
                format!("key {low}")
            } else {
                format!("keys {low}–{high}")
            };
            let (vlow, vhigh) = row.info.velocity;
            let channel = match source {
                SourceKey::Drum { channel, track, .. } | SourceKey::Instrument { channel, track, .. } => {
                    format!("track {track} · channel {channel}")
                }
            };
            ui.label(t::meta(format!("{channel} · {keys} · velocity {vlow}–{vhigh}"), t::DIM));
            if instrument_locked {
                widgets::help(
                    ui,
                    "Notes are imported on the base layer. In a difficulty only drums import, as that difficulty's hits.",
                );
                return;
            }
            target_combo(ui, view, row, emit);
            match &row.choice {
                Choice::NewSample {
                    name,
                    sample_set,
                    hitsound,
                    sample,
                } => {
                    ui.horizontal(|ui| {
                        let slot = format!("{} {}", set_name(*sample_set), sound_name(*hitsound));
                        ComboBox::from_id_salt(("midi-slot", source))
                            .selected_text(slot)
                            .width(130.0)
                            .show_ui(ui, |ui| {
                                for set in SETS {
                                    for sound in Hitsound::ALL {
                                        let label = format!("{} {}", set_name(set), sound_name(sound));
                                        let on = (set, sound) == (*sample_set, *hitsound);
                                        if ui.selectable_label(on, label).clicked() && !on {
                                            change(
                                                emit,
                                                ImportChange::Row {
                                                    source,
                                                    choice: Choice::NewSample {
                                                        name: name.clone(),
                                                        sample_set: set,
                                                        hitsound: sound,
                                                        sample: sample.clone(),
                                                    },
                                                },
                                            );
                                        }
                                    }
                                }
                            });
                        let plays = match sample {
                            SampleSource::SkinDefault => "Skin sample".to_owned(),
                            SampleSource::File { path } => path
                                .file_name()
                                .map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned()),
                        };
                        ui.add(egui::Label::new(t::meta(plays, t::MUTED)).truncate());
                    });
                }
                Choice::NewInstrument { source: sound, .. } => {
                    ui.horizontal(|ui| {
                        let plays = match sound {
                            None => "No sound yet: drop a kit here".to_owned(),
                            Some(InstrumentSource::Kit(kit)) => format!("Kit {}", kit.name),
                            Some(InstrumentSource::SoundFont(sf)) => format!(
                                "{} {}:{}",
                                sf.path.file_stem().map_or_else(|| "SoundFont".into(), |s| s.to_string_lossy()),
                                sf.bank,
                                sf.preset
                            ),
                        };
                        ui.add(
                            egui::Label::new(t::meta(
                                plays,
                                if sound.is_some() { t::MUTED } else { t::WARNING },
                            ))
                            .truncate(),
                        );
                        soundfont_picker(ui, source, soundfonts, emit);
                    });
                }
                _ => {}
            }
            let track = source.track();
            match source {
                SourceKey::Instrument { .. } => {
                    if ui
                        .add(Button::new((t::icon(icons::DISC), "Treat this track as drums")).small())
                        .on_hover_text("Split the track into one row per key, like channel 10")
                        .clicked()
                    {
                        change(emit, ImportChange::DrumTrack { track, drums: true });
                    }
                }
                SourceKey::Drum { channel, .. } if channel != gm::DRUM_CHANNEL => {
                    if ui
                        .add(
                            Button::new((t::icon(icons::PIANO_KEYS), "Treat this track as instruments"))
                                .small(),
                        )
                        .clicked()
                    {
                        change(emit, ImportChange::DrumTrack { track, drums: false });
                    }
                }
                SourceKey::Drum { .. } => {}
            }
        });
    // §12.9: drop a Browser sample on a drum row, or a kit on an instrument row.
    let response = frame.response.interact(Sense::hover());
    if let Some(item) = response.dnd_hover_payload::<DragItem>() {
        let fits = matches!(
            (&*item, drum),
            (DragItem::Sample(_), true) | (DragItem::Kit(_), false)
        );
        if fits && !instrument_locked {
            ui.painter().rect_stroke(
                response.rect,
                t::CONTROL_RADIUS,
                t::stroke(t::ACCENT),
                egui::StrokeKind::Inside,
            );
        } else {
            widgets::hint(
                ui.ctx(),
                Hint::new(if drum {
                    "Drop a sample on a drum row"
                } else {
                    "Drop a kit on an instrument row"
                }),
            );
        }
    }
    if let Some(item) = response.dnd_release_payload::<DragItem>()
        && !instrument_locked
    {
        match (&*item, drum) {
            (DragItem::Sample(path), true) => emit(Intent::Job(Job::MidiSample {
                source,
                path: path.clone(),
            })),
            (DragItem::Kit(path), false) => emit(Intent::Job(Job::MidiKit {
                source,
                path: path.clone(),
            })),
            _ => {}
        }
    }
    ui.add_space(t::SMALL);
}

/// Skip, a new channel, or an existing channel of the right kind.
fn target_combo(ui: &mut Ui, view: &ProjectView, row: &Row, emit: Emit<'_>) {
    let source = row.info.key;
    let drum = source.is_drum();
    let new_choice = || match source {
        SourceKey::Drum { key, .. } => {
            let (sample_set, hitsound) = gm::drum_slot(key);
            Choice::NewSample {
                name: row.info.name.clone(),
                sample_set,
                hitsound,
                sample: SampleSource::SkinDefault,
            }
        }
        SourceKey::Instrument { .. } => Choice::NewInstrument {
            name: row.info.name.clone(),
            source: None,
        },
    };
    let mut picked = None;
    ComboBox::from_id_salt(("midi-target", source))
        .selected_text(choice_label(view, &row.choice, drum))
        .width(ui.available_width() - 8.0)
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(row.choice.is_new(), choice_label(view, &new_choice(), drum))
                .clicked()
                && !row.choice.is_new()
            {
                picked = Some(new_choice());
            }
            if ui
                .selectable_label(row.choice == Choice::Skip, "Skip")
                .clicked()
            {
                picked = Some(Choice::Skip);
            }
            let existing = view
                .project
                .channels
                .iter()
                .filter(|c| c.is_instrument() != drum)
                .filter(|c| {
                    view.import
                        .as_ref()
                        .is_none_or(|i| !i.new_ids.contains(&c.id))
                });
            for channel in existing {
                let on = row.choice == Choice::Existing(channel.id);
                if ui.selectable_label(on, &channel.name).clicked() {
                    picked = Some(Choice::Existing(channel.id));
                }
            }
        });
    if let Some(choice) = picked
        && choice != row.choice
    {
        change(emit, ImportChange::Row { source, choice });
    }
}

/// SoundFont presets for an instrument row: the row's own program first in each font
/// (§12.9: a preset "defaulting to the track's program").
fn soundfont_picker(ui: &mut Ui, source: SourceKey, soundfonts: &SoundFonts, emit: Emit<'_>) {
    let SourceKey::Instrument { bank, program, .. } = source else {
        return;
    };
    ui.menu_button((t::icon(icons::MUSIC_NOTES), "SoundFont"), |ui| {
        ui.set_min_width(t::MENU_WIDTH - 40.0);
        if soundfonts.is_empty() {
            ui.label(t::muted("No SoundFonts yet. Add one in App settings."));
        }
        for (path, presets) in soundfonts.iter() {
            let name = path.file_stem().map_or_else(
                || path.display().to_string(),
                |s| s.to_string_lossy().into_owned(),
            );
            let Ok(presets) = presets else {
                ui.label(t::muted(format!("{name}: can't be read")));
                continue;
            };
            let pick = |bank: u16, preset: u8| {
                Intent::Job(Job::MidiSoundFont {
                    source,
                    path: path.clone(),
                    bank,
                    preset,
                })
            };
            ui.menu_button(name, |ui| {
                if let Some(own) = presets
                    .iter()
                    .find(|p| p.bank == bank && p.preset == program)
                {
                    if ui
                        .button(format!(
                            "{:03}:{:03}  {}  (the track's program)",
                            own.bank, own.preset, own.name
                        ))
                        .clicked()
                    {
                        emit(pick(own.bank, own.preset));
                        ui.close();
                    }
                    ui.separator();
                }
                egui::ScrollArea::vertical()
                    .max_height(360.0)
                    .show(ui, |ui| {
                        for preset in presets {
                            let label =
                                format!("{:03}:{:03}  {}", preset.bank, preset.preset, preset.name);
                            if ui.button(label).clicked() {
                                emit(pick(preset.bank, preset.preset));
                                ui.close();
                            }
                        }
                    });
            });
        }
    });
}

fn summary(ui: &mut Ui, import: &ImportView) {
    widgets::section(ui, "Summary", |ui| {
        let summary = match &import.summary {
            Ok(summary) => summary,
            Err(e) => {
                ui.label(RichText::new(e).color(t::ERROR));
                return;
            }
        };
        let plural =
            |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let line = |ui: &mut Ui, text: String, colour| {
            ui.label(RichText::new(text).color(colour));
        };
        line(
            ui,
            format!(
                "{} · {} · {}",
                plural(import.new_ids.len(), "new channel", "new channels"),
                plural(summary.hits, "hit", "hits"),
                plural(summary.notes, "note", "notes"),
            ),
            t::TEXT,
        );
        if summary.skipped > 0 {
            line(
                ui,
                format!(
                    "{} from skipped sounds left out",
                    plural(summary.skipped, "note", "notes")
                ),
                t::MUTED,
            );
        }
        if summary.chords_grouped > 0 {
            line(
                ui,
                format!(
                    "{} grouped, widest {:.0} ms",
                    plural(summary.chords_grouped, "chord", "chords"),
                    summary.widest_ms
                ),
                t::MUTED,
            );
        }
        if import.settings.snap.enabled && summary.off_grid > 0 {
            line(
                ui,
                format!(
                    "{} off the grid, left where they are",
                    plural(summary.off_grid, "note", "notes")
                ),
                t::WARNING,
            );
        }
        if summary.outside_song > 0 {
            line(
                ui,
                format!(
                    "{} outside the song, left out",
                    plural(summary.outside_song, "note", "notes")
                ),
                t::WARNING,
            );
        }
        if summary.merged > 0 {
            line(
                ui,
                format!(
                    "{} merged",
                    plural(summary.merged, "duplicate", "duplicates")
                ),
                t::MUTED,
            );
        }
        if import.status.out_of_range > 0 {
            line(
                ui,
                format!(
                    "{} on keys their kit has no sample for",
                    plural(import.status.out_of_range, "note", "notes")
                ),
                t::WARNING,
            );
        }
        if let Some((diff, missed)) = &import.status.on_no_object
            && *missed > 0
        {
            line(
                ui,
                format!(
                    "{} on no object in {diff}, never heard there",
                    plural(*missed, "moment", "moments")
                ),
                t::WARNING,
            );
        }
        let (before, after) = import.status.indices;
        line(
            ui,
            format!("Custom indices: {before} now, {after} with the import"),
            t::MUTED,
        );
        for &red in &summary.off_beat {
            line(
                ui,
                format!("Red line at {} isn't on a beat", timecode(red)),
                t::WARNING,
            );
        }
    });
}

fn footer(ui: &mut Ui, import: &ImportView, emit: Emit<'_>) {
    ui.add_space(t::SMALL);
    let editing_link = import.link.is_some();
    let mut linked = import.keep_linked;
    let checkbox = ui.add_enabled(
        import.layer.is_none() && !editing_link,
        egui::Checkbox::new(&mut linked, "Keep linked"),
    );
    if checkbox.changed() {
        change(emit, ImportChange::KeepLinked(linked));
    }
    widgets::help(
        ui,
        if import.layer.is_some() {
            "An import into a difficulty is one-off: only base layer imports stay linked."
        } else {
            "When the file changes, you're offered a reload that applies only what changed."
        },
    );
    ui.add_space(t::SMALL);
    ui.horizontal(|ui| {
        let ok = editing_link || import.summary.as_ref().is_ok_and(|s| s.hits + s.notes > 0);
        let label = if editing_link { "Apply" } else { "Import" };
        let import_button = ui
            .add_enabled_ui(ok, |ui| {
                t::primary(ui, (t::icon(icons::DOWNLOAD_SIMPLE), label))
            })
            .inner;
        if import_button.clicked() {
            emit(Intent::Job(Job::CommitMidi));
        }
        if ui.add(Button::new("Cancel")).clicked() {
            emit(Intent::Job(Job::CancelMidi));
        }
    });
}
