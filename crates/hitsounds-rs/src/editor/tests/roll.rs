//! The piano roll (D-97), and instrument channels' lanes on the timeline.

use super::{
    Fixture, act, click, double_click, drag, drag_with, harness,
    overview::overview_point,
    timeline::{frame_budget, press, release},
    type_value, wheel, workspace_at,
};
use crate::editor::{
    EditorAction,
    piano_roll::{self, PianoRoll},
    render_data::Layer,
    ruler::BeatGrid,
    timeline::Tool,
};
use crate::{app::Intent, worker::Job};
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, pos2, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use hs_core::{Channel, DiffProfile, Edit, History};
use std::{path::PathBuf, sync::Arc};

/// One sample channel above an instrument channel with a chord at 500 and a note at
/// 1000, on the base layer.
pub(super) fn with_piano() -> Fixture {
    let mut fixture = Fixture::new(1);
    let mut piano = Channel::instrument(0, "Piano", None);
    let note = |time, key, volume| hs_core::Note {
        time,
        key,
        length: 250,
        volume,
    };
    piano.add_notes([note(500, 60, 1.0), note(500, 64, 0.5), note(1000, 67, 1.0)]);
    fixture.view.project.add_channel(piano);
    fixture.view.layer = Layer::new(&fixture.view.project, None, BeatGrid::default(), None, None);
    fixture
}

#[test]
fn instrument_lanes_show_moments_and_draw_and_paint_place_nothing() {
    let mut h = harness(with_piano());
    assert_eq!(h.state().view.layer.lanes[1].hits, [500, 1000]);
    assert_eq!(h.state().view.layer.lanes[1].keys, Some((60, 67)));
    // A moment is grabbed anywhere along its notes, not only at its start.
    let along = h.state().lane(1, 700.0);
    click(&mut h, along, PointerButton::Primary, Modifiers::NONE);
    assert_eq!(h.state().timeline.selection, [(2, 500)].into());
    // D-117: a single Draw click on an empty instrument lane opens the piano roll there
    // (on a fresh harness so egui cannot treat it as a double-click after the click above).
    let mut single = harness(with_piano());
    single.state_mut().timeline.tool = Tool::Draw;
    let empty = single.state().lane(1, 2000.0);
    click(&mut single, empty, PointerButton::Primary, Modifiers::NONE);
    assert!(
        single.state().edits.is_empty(),
        "{:?}",
        single.state().edits
    );
    assert_eq!(
        single.state().acts,
        [EditorAction::OpenPiano(2, 2000)],
        "a single Draw click must emit OpenPiano without needing a double-click"
    );
    // Dragging with Draw or Paint places nothing on an instrument lane.
    h.state_mut().acts.clear();
    for tool in [Tool::Draw, Tool::Paint] {
        h.state_mut().timeline.tool = tool;
        let from = h.state().lane(1, 2250.0);
        let to = h.state().lane(1, 2500.0);
        drag(&mut h, from, to);
    }
    assert!(h.state().edits.is_empty(), "{:?}", h.state().edits);
    assert!(h.state().acts.is_empty(), "{:?}", h.state().acts);
    // Draw still selects a moment and drags it in time, notes and all.
    h.state_mut().timeline.tool = Tool::Draw;
    let chord = h.state().lane(1, 500.0);
    let later = h.state().lane(1, 750.0);
    drag(&mut h, chord, later);
    let piano = &h.state().view.project.channels[1];
    assert_eq!(piano.events, [750, 1000]);
    assert_eq!(
        piano
            .notes_at(750)
            .iter()
            .map(|n| n.key)
            .collect::<Vec<_>>(),
        [60, 64]
    );
    // A moment dragged up onto the sample channel stays on its own row.
    let chord = h.state().lane(1, 750.0);
    let above = h.state().lane(0, 750.0);
    drag(&mut h, chord, above);
    assert_eq!(h.state().view.project.channels[1].events, [750, 1000]);
    assert_eq!(h.state().view.project.channels[0].events, [500, 1000]);
}

#[test]
fn copying_an_instrument_moment_pastes_its_notes() {
    let mut h = harness(with_piano());
    h.state_mut().timeline.selection = [(2, 500), (1, 500)].into();
    {
        let state = h.state_mut();
        state.timeline.copy_selection(&state.view);
        state.clock.position_ms = 2000.0;
        let mut intents = Vec::new();
        state
            .timeline
            .paste(&state.view, &state.clock, &mut |intent| {
                intents.push(intent)
            });
        for intent in intents {
            if let Intent::Job(Job::Edit(edit)) = intent {
                state.apply(&edit);
                state.edits.push(edit);
            }
        }
    }
    assert_eq!(h.state().edits.len(), 1, "one paste is one undo step");
    let project = &h.state().view.project;
    assert_eq!(project.channels[0].events, [500, 1000, 2000]);
    let pasted: Vec<_> = project.channels[1]
        .notes_at(2000)
        .iter()
        .map(|n| (n.key, n.length, n.volume))
        .collect();
    assert_eq!(pasted, [(60, 250, 1.0), (64, 250, 0.5)]);
    assert_eq!(h.state().timeline.selection, [(1, 2000), (2, 2000)].into());
}

/// `with_piano()` with the piano roll open under the timeline on the piano channel
/// (id 2), all 128 keys shown.
pub(super) fn piano_harness(fixture: Fixture) -> Harness<'static, Fixture> {
    let mut fixture = fixture;
    fixture.timeline.channel = Some(2);
    let mut roll = PianoRoll::default();
    roll.fold.insert(2, false);
    fixture.piano = Some(roll);
    let mut h = harness(fixture);
    h.run_steps(2);
    h
}

#[test]
fn the_piano_roll_shares_the_timelines_time_axis() {
    let mut h = piano_harness(with_piano());
    let layout = h.state().roll_layout();
    let plot = h.state().geometry().plot;
    assert_eq!(
        layout.notes.left(),
        plot.left(),
        "the keyboard is as wide as the rack"
    );
    assert_eq!(layout.notes.right(), plot.right());
    assert_eq!(layout.velocity.x_range(), plot.x_range());
    // A note starts where its moment is on the lane above.
    let note = h.state().key_at(500.0, 60);
    assert_eq!(note.x, h.state().lane(1, 500.0).x);
    // Alt+Wheel over the notes zooms both; the wheel over the keys scrolls pitch only.
    let scale = h.state().timeline.viewport.scale;
    wheel(&mut h, note, 3.0, Modifiers::ALT);
    h.run_steps(3);
    assert!(h.state().timeline.viewport.scale > scale);
    let scroll = h.state().roll().scroll;
    let keys = pos2(layout.keys.center().x, layout.keys.center().y);
    wheel(&mut h, keys, -2.0, Modifiers::NONE);
    assert!(h.state().roll().scroll > scroll, "the keys scrolled down");
    assert!(h.state().transport.is_empty(), "scrolling keys never seeks");
    // Clicking a key plays it.
    let key = h.state().key_at(500.0, 62);
    click(
        &mut h,
        pos2(layout.keys.center().x, key.y),
        PointerButton::Primary,
        Modifiers::NONE,
    );
    assert_eq!(h.state().auditions.last().map(|a| a.1), Some(62));
    // With a sample channel selected the panel offers the instrument channels.
    h.state_mut().timeline.channel = Some(1);
    h.run_steps(2);
    assert!(h.state().roll().layout.is_none());
    let panel = h.state().piano_rect;
    h.query_all(
        egui_kittest::kittest::By::new()
            .role(egui::accesskit::Role::Button)
            .label_contains("Piano"),
    )
    .find(|node| panel.contains(node.rect().center()))
    .expect("the panel offers the piano channel")
    .click();
    h.run_steps(2);
    assert_eq!(h.state().timeline.channel, Some(2));
}

#[test]
fn draw_places_a_note_plays_it_and_the_next_note_takes_the_last_length() {
    let mut h = piano_harness(with_piano());
    let at = h.state().key_at(2000.0, 62);
    click(&mut h, at, PointerButton::Primary, Modifiers::NONE);
    assert_eq!(h.state().edits.len(), 1);
    assert!(
        h.state().notes().contains(&(2000, 62, 500, 1.0)),
        "one beat at 100 %: {:?}",
        h.state().notes()
    );
    assert_eq!(h.state().auditions.last(), Some(&(2, 62, 500)));
    // The app runs one job at a time and drops the rest of a frame's jobs: the note's
    // edit goes alone and the key plays on a later frame, or the key would never sound.
    assert_eq!(h.state().most_jobs_at_once, 1);
    assert_eq!(h.state().roll().selection, [(2000, 62)].into());
    // Draw resizes from the right edge, and the next note takes that length.
    let edge = h.state().key_at(1250.0, 67) - vec2(2.0, 0.0);
    let longer = h.state().key_at(1500.0, 67);
    drag_with(&mut h, edge, longer);
    assert!(
        h.state().notes().contains(&(1000, 67, 500, 1.0)),
        "{:?}",
        h.state().notes()
    );
    let at = h.state().key_at(2750.0, 65);
    click(&mut h, at, PointerButton::Primary, Modifiers::NONE);
    assert!(
        h.state().notes().contains(&(2750, 65, 500, 1.0)),
        "{:?}",
        h.state().notes()
    );
}

/// A note drawn only a few points wide can still be lengthened: past its end grabs it,
/// and so does its right half. Before, a note under 8 points had no end to grab and a
/// drag on it moved it instead.
#[test]
fn a_short_note_lengthens_from_just_past_its_end() {
    let mut fixture = with_piano();
    let note = |time| hs_core::Note {
        time,
        key: 70,
        length: 10,
        volume: 1.0,
    };
    fixture.apply(&Edit::AddNotes {
        channel: 2,
        notes: vec![note(3000), note(2500)],
    });
    let mut h = piano_harness(fixture);
    h.state_mut().timeline.tool = Tool::Select;
    h.run_steps(2);
    // D-204: keep the resize target clear of the scrolling edge.
    h.state_mut().timeline.viewport.left = 180.0;
    h.step();
    // Past the end, on no note.
    let past = h.state().key_at(3010.0, 70) + vec2(3.0, 0.0);
    let to = h.state().key_at(3500.0, 70);
    drag_with(&mut h, past, to);
    assert!(
        h.state().notes().contains(&(3000, 70, 500, 1.0)),
        "{:?}",
        h.state().notes()
    );
    // The right half of the note itself.
    let start = h.state().key_at(2500.0, 70);
    let end = h.state().key_at(2510.0, 70);
    let right = pos2(end.x.max(start.x + 3.0) - 0.5, end.y);
    let to = h.state().key_at(2750.0, 70);
    drag_with(&mut h, right, to);
    assert!(
        h.state().notes().contains(&(2500, 70, 250, 1.0)),
        "{:?}",
        h.state().notes()
    );
}

#[test]
fn select_moves_notes_in_time_and_pitch_and_a_box_selects() {
    let mut h = piano_harness(with_piano());
    h.state_mut().timeline.tool = Tool::Select;
    let grab = h.state().key_at(600.0, 60);
    let to = h.state().key_at(850.0, 62);
    drag_with(&mut h, grab, to);
    let notes = h.state().notes();
    assert!(notes.contains(&(750, 62, 250, 1.0)), "{notes:?}");
    assert!(
        notes.contains(&(500, 64, 250, 0.5)),
        "the other chord note stays"
    );
    assert_eq!(
        h.state().auditions.last().map(|a| a.1),
        Some(62),
        "moving a note plays it"
    );
    assert_eq!(h.state().roll().selection, [(750, 62)].into());
    // Select never places; a box selects what it touches.
    let from = h.state().key_at(300.0, 70);
    let until = h.state().key_at(1300.0, 58);
    drag_with(&mut h, from, until);
    assert_eq!(h.state().roll().selection.len(), 3);
    let empty = h.state().key_at(2500.0, 60);
    click(&mut h, empty, PointerButton::Primary, Modifiers::NONE);
    assert!(h.state().roll().selection.is_empty());
    assert_eq!(h.state().edits.len(), 1, "only the move was an edit");
}

#[test]
fn paint_fills_every_snap_step_on_the_key_it_began_on() {
    let mut h = piano_harness(with_piano());
    h.state_mut().timeline.tool = Tool::Paint;
    let from = h.state().key_at(2000.0, 65);
    let to = h.state().key_at(2500.0, 67);
    drag_with(&mut h, from, to);
    assert_eq!(h.state().edits.len(), 1, "one stroke is one undo step");
    let painted: Vec<_> = h
        .state()
        .notes()
        .into_iter()
        .filter(|n| n.0 >= 2000)
        .collect();
    assert_eq!(
        painted,
        [2000, 2125, 2250, 2375, 2500].map(|t| (t, 65, 125, 1.0)),
        "each note fills its 1/4 step, on the key the stroke began on"
    );
}

#[test]
fn delete_erases_what_it_crosses_and_right_click_deletes_with_any_tool() {
    let mut h = piano_harness(with_piano());
    h.state_mut().timeline.tool = Tool::Delete;
    let top = h.state().key_at(600.0, 64);
    let bottom = h.state().key_at(600.0, 60);
    drag_with(&mut h, top, bottom);
    assert_eq!(h.state().notes(), [(1000, 67, 250, 1.0)]);
    h.state_mut().timeline.tool = Tool::Draw;
    let last = h.state().key_at(1100.0, 67);
    click(&mut h, last, PointerButton::Secondary, Modifiers::NONE);
    assert!(h.state().notes().is_empty());
    assert!(
        h.state().view.project.channel(2).unwrap().events.is_empty(),
        "moments went with them"
    );
}

#[test]
fn the_velocity_lane_sets_draws_a_line_and_types_a_value() {
    let mut h = piano_harness(with_piano());
    // A click alone changes nothing.
    let bar = h.state().velocity_bar(1000.0, 1.0);
    click(&mut h, bar, PointerButton::Primary, Modifiers::NONE);
    h.run_steps(40);
    assert!(h.state().edits.is_empty());
    let low = h.state().velocity_bar(1000.0, 0.4);
    drag_with(&mut h, bar, low);
    let volume = |h: &Harness<'_, Fixture>, time, key| {
        h.state()
            .notes()
            .into_iter()
            .find(|n| (n.0, n.1) == (time, key))
            .unwrap()
            .3
    };
    assert!(
        (volume(&h, 1000, 67) - 0.4).abs() < 0.02,
        "{:?}",
        h.state().notes()
    );
    // Dragging across bars draws a line through them: the chord gets the low end.
    let from = h.state().velocity_bar(450.0, 0.2);
    let to = h.state().velocity_bar(1050.0, 0.8);
    drag_with(&mut h, from, to);
    let chord = volume(&h, 500, 60);
    assert_eq!(chord, volume(&h, 500, 64), "a chord's bars move together");
    assert!(chord < volume(&h, 1000, 67), "{:?}", h.state().notes());
    assert_eq!(h.state().edits.len(), 2);
    // D-93: a double-click types a value.
    let bar = h.state().velocity_bar(1000.0, volume(&h, 1000, 67));
    double_click(&mut h, bar);
    assert!(h.state().roll().typing());
    type_value(&mut h, "55", Key::Enter);
    assert!(!h.state().roll().typing());
    assert!((volume(&h, 1000, 67) - 0.55).abs() < 0.001);
}

#[test]
fn an_empty_kit_channel_opens_on_the_keys_it_has() {
    use hs_core::{
        InstrumentSource,
        instrument::{Kit, KitVariant, MiddleC, VariantRule},
    };
    // D-112: an empty kit channel opens on its own keys, not on greyed-out ones.
    let shown = |keys: std::ops::Range<u8>| {
        let kit = Kit {
            library_path: PathBuf::from("Library").join("Kit"),
            name: "Kit".into(),
            middle_c: Some(MiddleC::C4),
            variants: vec![KitVariant {
                name: String::new(),
                length_ms: 300,
                keys: keys.map(|k| (k, format!("{k}.wav"))).collect(),
            }],
            variant_rule: VariantRule::ByLength,
            cut_at_note_end: true,
        };
        let mut fixture = Fixture::new(1);
        fixture.view.project.add_channel(Channel::instrument(
            0,
            "Kit",
            Some(InstrumentSource::Kit(kit)),
        ));
        fixture.view.layer =
            Layer::new(&fixture.view.project, None, BeatGrid::default(), None, None);
        let h = piano_harness(fixture);
        let layout = h.state().roll().layout.expect("the roll is drawn");
        let scroll = h.state().roll().scroll;
        // Rows run from key 127 down; the keys whose rows lie wholly in view.
        let top = (scroll / piano_roll::KEY_HEIGHT).ceil() as i32;
        let bottom = ((scroll + layout.notes.height()) / piano_roll::KEY_HEIGHT).floor() as i32 - 1;
        (127 - bottom)..=(127 - top)
    };
    // A few high keys fit: all of them show.
    let view = shown(84..90);
    assert!(view.contains(&84) && view.contains(&89), "{view:?}");
    // Many keys from middle C up don't fit: the view starts at the kit's lowest key
    // rather than centring on it with greyed-out keys below.
    let view = shown(60..96);
    assert!(view.contains(&60), "{view:?}");
    assert!(
        *view.start() >= 59,
        "at most a part row below the kit: {view:?}"
    );
}

#[test]
fn a_velocity_bar_outside_the_selection_still_answers() {
    let mut h = piano_harness(with_piano());
    // D-113: with one note selected, as after drawing it, the other bars still work.
    h.state_mut().roll_mut().selection = [(1000, 67)].into();
    let chord = h.state().velocity_bar(500.0, 1.0);
    let low = h.state().velocity_bar(500.0, 0.3);
    drag_with(&mut h, chord, low);
    let notes = h.state().notes();
    let volume = |time, key| notes.iter().find(|n| (n.0, n.1) == (time, key)).unwrap().3;
    assert!((volume(500, 60) - 0.3).abs() < 0.02, "{notes:?}");
    assert_eq!(volume(500, 60), volume(500, 64), "the chord moves together");
    assert_eq!(volume(1000, 67), 1.0, "the old selection is left alone");
    assert_eq!(
        h.state().roll().selection,
        [(500, 60), (500, 64)].into(),
        "the grabbed chord becomes the selection"
    );
}

#[test]
fn piano_keys_select_transpose_delete_and_clear_while_it_has_focus() {
    let mut h = piano_harness(with_piano());
    h.state_mut().timeline.tool = Tool::Select;
    let empty = h.state().key_at(2500.0, 60);
    click(&mut h, empty, PointerButton::Primary, Modifiers::NONE);
    h.key_press_modifiers(Modifiers::CTRL, Key::A);
    h.step();
    assert_eq!(h.state().roll().selection.len(), 3);
    h.key_press(Key::ArrowUp);
    h.step();
    h.key_press_modifiers(Modifiers::SHIFT, Key::ArrowUp);
    h.step();
    h.key_press(Key::ArrowDown);
    h.step();
    let keys: Vec<u8> = h.state().notes().iter().map(|n| n.1).collect();
    assert_eq!(
        keys,
        [72, 76, 79],
        "up a semitone, up an octave, down a semitone"
    );
    assert_eq!(
        h.state().roll().selection.len(),
        3,
        "the selection follows the notes"
    );
    assert_eq!(
        h.state().timeline.selection.len(),
        0,
        "Ctrl+A in the piano roll leaves the timeline alone"
    );
    h.key_press(Key::Escape);
    h.step();
    assert!(h.state().roll().selection.is_empty());
    // Esc also drops keyboard focus, as everywhere in egui: click to take it back.
    click(&mut h, empty, PointerButton::Primary, Modifiers::NONE);
    h.key_press_modifiers(Modifiers::CTRL, Key::A);
    h.step();
    h.key_press(Key::Delete);
    h.step();
    assert!(h.state().notes().is_empty());
    assert_eq!(h.state().edits.len(), 4);
}

#[test]
fn group_selection_pulls_a_rolled_chord_onto_one_moment_as_one_step() {
    let mut fixture = with_piano();
    let n = |time, key| hs_core::Note {
        time,
        key,
        length: 100,
        volume: 0.8,
    };
    fixture.apply(&Edit::AddNotes {
        channel: 2,
        notes: vec![
            n(3000, 60),
            n(3006, 64),
            n(3012, 67),
            n(3010, 70),
            n(4000, 60),
            n(4020, 62),
        ],
    });
    let mut h = piano_harness(fixture);
    let before = h.state().view.project.clone();
    h.state_mut().roll_mut().selection =
        [(3000, 60), (3006, 64), (3012, 67), (4000, 60), (4020, 62)].into();
    let empty = h.state().key_at(2500.0, 40);
    h.state_mut().timeline.tool = Tool::Select;
    h.hover_at(empty);
    h.key_press_modifiers(Modifiers::CTRL, Key::G);
    h.step();
    let notes = h.state().notes();
    for key in [60, 64, 67] {
        let note = notes
            .iter()
            .find(|n| n.1 == key && (3000..3100).contains(&n.0))
            .unwrap();
        assert_eq!(note.0, 3000, "the 12 ms roll lands on its first note");
    }
    assert!(
        notes.contains(&(3012 - 12, 67, 112, 0.8)),
        "each note keeps its end: {notes:?}"
    );
    assert!(
        notes.contains(&(3010, 70, 100, 0.8)),
        "an unselected note never moves"
    );
    assert!(
        notes.contains(&(4020, 62, 100, 0.8)),
        "20 ms apart stays apart at 15 ms"
    );
    assert_eq!(h.state().edits.len(), 1, "grouping is one undo step");
    assert_eq!(
        h.state().notices.last().map(String::as_str),
        Some("Grouped 5 notes into 3 moments")
    );
    assert_eq!(h.state().roll().selection.len(), 5);
    // Grouping again finds nothing to do.
    h.key_press_modifiers(Modifiers::CTRL, Key::G);
    h.step();
    assert_eq!(
        h.state().notices.last().map(String::as_str),
        Some("Nothing to group")
    );
    // Applying the emitted edit and undoing puts every time and length back.
    let mut history = History::default();
    let mut project = before.clone();
    history.record(project.clone());
    project.apply(&h.state().edits[0]).unwrap();
    assert_eq!(project, h.state().view.project);
    assert!(history.undo(&mut project));
    assert_eq!(project, before);
}

#[test]
fn seeking_keeps_the_note_clipboard_until_a_lane_is_edited() {
    let mut h = piano_harness(with_piano());
    h.state_mut().timeline.tool = Tool::Select;
    // Keep a real hit selected too, so a misrouted copy would fill the hit clipboard.
    h.state_mut().timeline.selection.insert((1, 500));
    let note = h.state().key_at(600.0, 60);
    click(&mut h, note, PointerButton::Primary, Modifiers::NONE);
    let (overview, _, _) = overview_point(&h, 0.45);
    click(&mut h, overview, PointerButton::Primary, Modifiers::NONE);
    h.run_steps(3);
    assert!(h.state().key_at(750.0, 60).x < h.state().roll_layout().notes.left());
    assert_eq!(h.state().roll().selection, [(500, 60)].into());
    h.event(Event::Copy);
    h.step();
    assert_eq!(h.state().roll().clipboard_len(), 1);
    assert_eq!(h.state().timeline.clipboard_len(), 0);

    let ruler = h.state().geometry().ruler.center();
    click(&mut h, ruler, PointerButton::Primary, Modifiers::NONE);
    let state = h.state();
    let at = state.timeline.snap(&state.view, state.clock.position_ms);
    h.event(Event::Paste("notes".into()));
    h.step();
    assert!(h.state().notes().contains(&(at, 60, 250, 1.0)));
    assert_eq!(h.state().edits.len(), 1);

    // Clicking a moment in the instrument lane edits hits, even with the roll open.
    let moment = h.state().lane(1, f64::from(at));
    click(&mut h, moment, PointerButton::Primary, Modifiers::NONE);
    h.event(Event::Copy);
    h.step();
    assert_eq!(h.state().timeline.clipboard_len(), 1);
    assert_eq!(h.state().roll().clipboard_len(), 1);
}

#[test]
fn cut_and_paste_follow_the_roll_across_instruments_without_an_extra_click() {
    let mut fixture = with_piano();
    fixture
        .view
        .project
        .add_channel(Channel::instrument(0, "Bass", None));
    fixture.view.layer = Layer::new(&fixture.view.project, None, BeatGrid::default(), None, None);
    let mut h = piano_harness(fixture);
    let note = h.state().key_at(600.0, 60);
    click(&mut h, note, PointerButton::Primary, Modifiers::NONE);
    h.ctx
        .memory_mut(|m| m.surrender_focus(piano_roll::surface_id()));
    h.event(Event::Cut);
    h.step();
    assert!(!h.state().notes().contains(&(500, 60, 250, 1.0)));
    // The channel pick arrives between drawing one frame and handling the next key.
    h.state_mut().timeline.channel = Some(3);
    h.state_mut().clock.position_ms = 4000.0;
    h.event(Event::Paste("notes".into()));
    h.step();
    let bass = h.state().view.project.channel(3).unwrap();
    assert_eq!(bass.note((4000, 60)).unwrap().length, 250);
    assert_eq!(h.state().roll().selection, [(4000, 60)].into());
    assert_eq!(h.state().edits.len(), 2);
    assert_eq!(h.state().timeline.clipboard_len(), 0);

    // Pasting restored roll focus, so an immediate transpose works without clicking.
    h.key_press(Key::ArrowUp);
    h.step();
    let bass = h.state().view.project.channel(3).unwrap();
    assert!(bass.note((4000, 60)).is_none());
    assert!(bass.note((4000, 61)).is_some());
}

#[test]
fn picking_an_instrument_in_the_roll_focuses_it_for_editing() {
    let mut h = piano_harness(with_piano());
    // Start on the sample channel so the roll shows its instrument picker.
    h.state_mut().timeline.channel = Some(1);
    h.run_steps(2);
    assert!(!h.state().timeline.editing_notes);

    h.get_by_label(&format!("{} Piano", egui_phosphor::regular::PIANO_KEYS))
        .click();
    h.run_steps(2);
    assert!(h.state().timeline.editing_notes);
    assert!(
        h.ctx.memory(|m| m.has_focus(piano_roll::surface_id())),
        "picking an instrument inside the roll should focus it"
    );
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.step();
    assert_eq!(h.state().roll().selection.len(), 3);
}

#[test]
fn edit_menu_uses_the_open_rolls_selection_and_clipboard() {
    let mut fixture = with_piano();
    let mut editor = crate::editor::Editor::new(None);
    act(&mut fixture, &mut editor, EditorAction::OpenPiano(2, 500));
    act(&mut fixture, &mut editor, EditorAction::SelectAll);
    act(&mut fixture, &mut editor, EditorAction::Copy);
    let status = editor.status(&fixture.view);
    assert_eq!(
        (status.selected(), status.copied, status.selected_hits),
        (3, 3, 0)
    );
    fixture.clock.position_ms = 4000.0;
    act(&mut fixture, &mut editor, EditorAction::Paste);
    assert!(
        fixture
            .view
            .project
            .channel(2)
            .unwrap()
            .note((4500, 67))
            .is_some()
    );
    editor.piano_open = false;
    let status = editor.status(&fixture.view);
    assert_eq!((status.selected(), status.copied), (0, 0));
}

#[test]
fn copied_notes_paste_at_the_playhead_and_replace_the_span() {
    let mut fixture = with_piano();
    let n = |time, key| hs_core::Note {
        time,
        key,
        length: 100,
        volume: 1.0,
    };
    fixture.apply(&Edit::AddNotes {
        channel: 2,
        notes: vec![n(4100, 50), n(4600, 50)],
    });
    let mut h = piano_harness(fixture);
    h.state_mut().timeline.tool = Tool::Select;
    let empty = h.state().key_at(2500.0, 62);
    click(&mut h, empty, PointerButton::Primary, Modifiers::NONE);
    h.state_mut().roll_mut().selection = [(500, 60), (500, 64), (1000, 67)].into();
    h.event(Event::Copy);
    h.step();
    let edits = h.state().edits.len();
    h.state_mut().clock.position_ms = 4003.0;
    h.event(Event::Paste("anything".into()));
    h.step();
    assert_eq!(h.state().edits.len(), edits + 1, "a paste is one undo step");
    let pasted: Vec<_> = h
        .state()
        .notes()
        .into_iter()
        .filter(|n| n.0 >= 4000)
        .map(|n| (n.0, n.1))
        .collect();
    assert_eq!(
        pasted,
        [(4000, 60), (4000, 64), (4500, 67), (4600, 50)],
        "4100 was inside the span"
    );
    assert_eq!(
        h.state().roll().selection,
        [(4000, 60), (4000, 64), (4500, 67)].into()
    );
    assert_eq!(
        h.state().timeline.clipboard_len(),
        0,
        "the timeline clipboard is untouched"
    );
}

#[test]
fn in_a_difficulty_the_piano_roll_only_removes_moments() {
    let mut h = piano_harness(with_piano().diff());
    let empty = h.state().key_at(2000.0, 62);
    click(&mut h, empty, PointerButton::Primary, Modifiers::NONE);
    let note = h.state().key_at(1100.0, 67);
    let later = h.state().key_at(1400.0, 69);
    drag_with(&mut h, note, later);
    let bar = h.state().velocity_bar(1000.0, 1.0);
    let low = h.state().velocity_bar(1000.0, 0.3);
    drag_with(&mut h, bar, low);
    assert!(h.state().edits.is_empty(), "{:?}", h.state().edits);
    h.state_mut().timeline.tool = Tool::Delete;
    let chord = h.state().key_at(600.0, 64);
    click(&mut h, chord, PointerButton::Primary, Modifiers::NONE);
    assert_eq!(
        h.state().edits,
        [Edit::RemoveEvents {
            diff: Some("hard.osu".into()),
            events: vec![(2, 500)]
        }],
        "the whole moment goes, for Hard only"
    );
    assert_eq!(
        h.state().view.project.channel(2).unwrap().notes.len(),
        3,
        "base notes stay"
    );
    assert_eq!(h.state().view.layer.lanes[1].removed, [500]);
}

#[test]
fn double_clicking_an_instrument_lane_opens_the_piano_roll_there() {
    let mut h = harness(with_piano());
    let along = h.state().lane(1, 600.0);
    double_click(&mut h, along);
    assert!(
        h.state().acts.contains(&EditorAction::OpenPiano(2, 500)),
        "{:?}",
        h.state().acts
    );
    let sample = h.state().lane(0, 600.0);
    double_click(&mut h, sample);
    assert_eq!(
        h.state()
            .acts
            .iter()
            .filter(|a| matches!(a, EditorAction::OpenPiano(..)))
            .count(),
        1
    );
}

#[test]
#[ignore = "run in release mode to measure the 144 Hz frame budget"]
fn piano_roll_frame_budget() {
    let mut fixture = Fixture::new(30);
    for (row, channel) in fixture.view.project.channels.iter_mut().enumerate() {
        channel.events = (0..1440).map(|i| i * 125 + row as i32 * 3).collect();
    }
    // A dense part: 5,000 notes over 60 keys, in the stretch the playhead crosses.
    let mut piano = Channel::instrument(0, "Piano", None);
    piano.add_notes((0..5000).map(|i| hs_core::Note {
        time: 60_000 + i * 6,
        key: 36 + (i % 60) as u8,
        length: 120,
        volume: 0.5 + (i % 5) as f32 / 10.0,
    }));
    let id = fixture.view.project.add_channel(piano);
    fixture.view.layer = Layer::new(&fixture.view.project, None, BeatGrid::default(), None, None);
    fixture.clock.playing = true;
    for fit in [true, false] {
        let mut roll = PianoRoll::default();
        roll.fold.insert(id, false);
        fixture.piano = Some(roll);
        fixture.timeline.channel = Some(id);
        frame_budget(&mut fixture, fit);
    }
}

#[test]
fn right_click_on_empty_space_offers_group_selection() {
    let mut fixture = with_piano();
    let n = |time, key| hs_core::Note {
        time,
        key,
        length: 100,
        volume: 1.0,
    };
    fixture.apply(&Edit::AddNotes {
        channel: 2,
        notes: vec![n(3000, 60), n(3008, 64)],
    });
    let mut h = piano_harness(fixture);
    h.state_mut().roll_mut().selection = [(3000, 60), (3008, 64)].into();
    let empty = h.state().key_at(2500.0, 62);
    click(&mut h, empty, PointerButton::Secondary, Modifiers::NONE);
    h.run_steps(2);
    h.get_by_label_contains("Group selected notes").click();
    h.run_steps(2);
    let keys: Vec<_> = h
        .state()
        .notes()
        .into_iter()
        .filter(|n| n.0 >= 3000)
        .map(|n| (n.0, n.1))
        .collect();
    assert_eq!(keys, [(3000, 60), (3000, 64)]);
    assert!(h.state().edits.len() == 1, "{:?}", h.state().edits);
}

#[test]
fn folded_piano_roll_chord_drag_does_not_run_away() {
    // Folded mode shows only used keys: row 0 = 67, row 1 = 64, row 2 = 60.
    // Dragging the (60, 64) chord up by one row must shift +4 semitones once, not climb every frame.
    let mut h = piano_harness(with_piano());
    h.state_mut().roll_mut().fold.insert(2, true);
    h.state_mut().roll_mut().scroll = 0.0;
    h.step();
    h.state_mut().timeline.tool = Tool::Select;
    h.state_mut().roll_mut().selection = [(500, 60), (500, 64)].into();
    let layout = h.state().roll_layout();
    let x = h.state().timeline.viewport.x(layout.notes, 550.0);
    let row2_y = layout.notes.top() + 2.0 * piano_roll::KEY_HEIGHT + piano_roll::KEY_HEIGHT / 2.0;
    let from = pos2(x, row2_y);
    let to = pos2(x, row2_y - piano_roll::KEY_HEIGHT);
    h.event(Event::PointerMoved(from));
    h.event(Event::PointerButton {
        pos: from,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    h.step();
    // Hold the pointer at `to` for several frames so any feedback loop would compound.
    for _ in 0..5 {
        h.event(Event::PointerMoved(to));
        h.step();
    }
    h.event(Event::PointerButton {
        pos: to,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.step();
    let moved = h
        .state()
        .edits
        .iter()
        .find_map(|e| match e {
            Edit::MoveNotes { keys, .. } => Some(*keys),
            _ => None,
        })
        .expect("a MoveNotes edit");
    assert_eq!(
        moved, 4,
        "one row up from key 60 to 64 must shift by +4, not compound"
    );
}

/// localization.md §15.3: the piano roll header's fit forgets the widths it saw on the
/// Base layer when a difficulty layer, which has no Guide picker, takes its place. In a
/// 900 px window the Base header folds every step, the Fold button's word included,
/// while a difficulty layer's has room for that word, so it must get it back.
#[test]
fn piano_header_unfolds_after_switching_from_base_to_a_difficulty() {
    use crate::editor::Panel;
    let size = vec2(900.0, 560.0);
    let open = |editor: &mut crate::editor::Editor| {
        editor.timeline.channel = Some(2);
        editor.piano.fold.insert(2, false);
        editor.set_panel(Panel::Piano, true);
        editor.set_panel(Panel::Channel, true);
    };
    let mut base = with_piano();
    base.view
        .project
        .diffs
        .push(DiffProfile::new("hard.osu", "Hard"));
    base.view.available_diffs.push("hard.osu".into());
    let mut editor = crate::editor::Editor::new(None);
    open(&mut editor);
    let mut h = workspace_at(base, editor, size, true);
    h.run_steps(6);
    assert_eq!(
        h.state().editor.piano.header_level(),
        3,
        "the Base layer's header folds every step at {size:?}"
    );
    // A fresh workspace on the difficulty layer, for the fit to match.
    let mut editor = crate::editor::Editor::new(None);
    editor.layer_changed(true);
    open(&mut editor);
    let mut fresh = workspace_at(with_piano().diff(), editor, size, true);
    fresh.run_steps(6);
    let fits = fresh.state().editor.piano.header_level();
    assert!(
        fits < 3,
        "a difficulty layer's header keeps the Fold button's word"
    );
    // The Base layer's workspace switched to the difficulty layer.
    h.state_mut().state.active = Some(Arc::new(with_piano().diff().view));
    h.state_mut().editor.layer_changed(true);
    open(&mut h.state_mut().editor);
    h.run_steps(6);
    assert_eq!(
        h.state().editor.piano.header_level(),
        fits,
        "after the switch the header fits as a fresh one does"
    );
}

/// D-204: a note moved past the piano roll's right edge scrolls the shared view.
#[test]
fn a_note_held_at_the_piano_rolls_edge_scrolls_the_shared_view() {
    let mut h = piano_harness(with_piano());
    h.state_mut().timeline.tool = Tool::Select;
    h.step();
    let layout = h.state().roll_layout();
    let from = h.state().key_at(1050.0, 67);
    press(&mut h, from);
    let past = pos2(layout.notes.right() + 40.0, from.y);
    h.hover_at(past);
    h.run_steps(30);
    assert!(
        h.state().timeline.viewport.left > 500.0,
        "the view scrolled"
    );
    release(&mut h, past);
    let edge = h.state().timeline.viewport.time(layout.notes, past.x);
    let (delta, keys) = h
        .state()
        .edits
        .iter()
        .find_map(|e| match e {
            Edit::MoveNotes { delta, keys, .. } => Some((*delta, *keys)),
            _ => None,
        })
        .expect("a MoveNotes edit");
    assert_eq!(keys, 0);
    assert!(
        (f64::from(1050 + delta) - edge).abs() < 150.0,
        "the note is under the pointer at the edge: {delta} vs {edge}"
    );
}

#[test]
fn erasing_past_the_roll_edge_removes_notes_scrolled_into_view() {
    let mut h = piano_harness(with_piano());
    h.state_mut().timeline.tool = Tool::Delete;
    let notes = h.state().roll_layout().notes;
    let edge = h.state().timeline.viewport.time(notes, notes.right());
    let time = edge.ceil() as i32 + 500;
    h.state_mut().apply(&Edit::AddNotes {
        channel: 2,
        notes: vec![hs_core::Note {
            time,
            key: 67,
            length: 100,
            volume: 1.0,
        }],
    });
    h.step();
    let from = h.state().key_at(1050.0, 67);
    let past = pos2(notes.right() + 80.0, from.y);
    press(&mut h, from);
    h.hover_at(past);
    h.run_steps(30);
    assert!(h.state().timeline.viewport.time(notes, notes.right()) > f64::from(time));
    release(&mut h, past);
    assert!(
        matches!(h.state().edits.last(), Some(Edit::RemoveNotes { notes, .. })
        if notes.contains(&(1000, 67)) && notes.contains(&(time, 67)))
    );
}

#[test]
fn velocity_drag_holds_follow_during_playback() {
    let mut h = piano_harness(with_piano());
    let bar = h.state().velocity_bar(1000.0, 1.0);
    press(&mut h, bar);
    let low = h.state().velocity_bar(1000.0, 0.4);
    h.hover_at(low);
    h.run_steps(2);
    let left = h.state().timeline.viewport.left;
    h.state_mut().clock.playing = true;
    h.state_mut().clock.position_ms = 20_000.0;
    h.run_steps(5);
    assert_eq!(h.state().timeline.viewport.left, left);
    release(&mut h, low);
    h.run_steps(3);
    assert!(h.state().timeline.viewport.left > left);
}
