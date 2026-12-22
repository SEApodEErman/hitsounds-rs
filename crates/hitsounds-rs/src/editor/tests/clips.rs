//! Pattern clips (D-181, D-206): the Clips strip, the pattern editor and editing in place.

use super::{
    Fixture, act, click, drag, drag_with, harness, pointer,
    roll::piano_harness,
    timeline::{press, release},
};
use crate::editor::{EditorAction, render_data::Layer, ruler::BeatGrid, timeline::Tool};
use crate::{
    app::Intent,
    theme,
    worker::{Job, ProjectView},
};
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, pos2, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use hs_core::{Channel, Edit};

#[test]
fn clicking_a_clip_switches_clipboard_back_to_hits() {
    let mut fixture = with_clip();
    let mut piano = Channel::instrument(0, "Piano", None);
    piano.add_notes([hs_core::Note {
        time: 500,
        key: 60,
        length: 250,
        volume: 1.0,
    }]);
    fixture.view.project.add_channel(piano);
    fixture.view.layer = Layer::new(&fixture.view.project, None, BeatGrid::default(), None, None);
    let mut h = piano_harness(fixture);
    let piano_id = h.state().view.project.channels.last().unwrap().id;
    h.state_mut().timeline.channel = Some(piano_id);
    h.state_mut().roll_mut().fold.insert(piano_id, false);
    h.run_steps(2);
    let note = h.state().key_at(600.0, 60);
    click(&mut h, note, PointerButton::Primary, Modifiers::NONE);
    assert!(h.state().timeline.editing_notes);
    h.state_mut().timeline.selection.insert((1, 1000));

    let y = h.state().geometry().clips.center().y;
    let clip = pos2(h.state().x(1_300.0), y);
    click(&mut h, clip, PointerButton::Primary, Modifiers::NONE);
    assert!(!h.state().timeline.editing_notes);
    h.event(Event::Copy);
    h.step();
    // D-206: the clicked clip owns the selection, so the copy takes the clip.
    assert_eq!(h.state().timeline.clips.clipboard_len(), 1);
    assert_eq!(h.state().roll().clipboard_len(), 0);
}

/// A fixture whose Track 1 and Track 2 hits at 1000–1500 ms make one pattern of a beat,
/// laid by one clip from 1000 to 2000 ms (D-181).
pub(super) fn with_clip() -> Fixture {
    let mut fixture = Fixture::new(2);
    for channel in &mut fixture.view.project.channels {
        channel.events.clear();
    }
    let grid = fixture.view.layer.grid.clone();
    let pattern = hs_core::Pattern {
        id: 0,
        name: "Groove".into(),
        length: hs_core::pattern::TICKS_PER_BEAT,
        steps: vec![
            hs_core::Step { channel: 1, at: 0 },
            hs_core::Step { channel: 2, at: 24 },
        ],
    };
    let hits = pattern.lay(&fixture.view.project, 1000, 2000, &grid);
    fixture.apply(&Edit::PutPattern {
        pattern,
        clips: vec![hs_core::Clip {
            id: 0,
            pattern: 0,
            start: 1000,
            end: 2000,
            offset_ticks: 0,
            hits,
        }],
    });
    fixture.edits.clear();
    fixture
}

#[test]
fn selected_hits_become_a_pattern_with_a_clip() {
    // D-181: right-click empty lane space with hits selected.
    let mut fixture = Fixture::new(2);
    fixture.view.project.channels[0].events = vec![1000, 1500];
    fixture.view.project.channels[1].events = vec![1250, 1750];
    fixture.view.layer = Layer::new(&fixture.view.project, None, BeatGrid::default(), None, None);
    let mut h = harness(fixture);
    h.state_mut().timeline.selection = [(1, 1000), (1, 1500), (2, 1250), (2, 1750)].into();
    let empty = h.state().lane(0, 3_000.0);
    click(&mut h, empty, PointerButton::Secondary, Modifiers::NONE);
    h.run_steps(2);
    h.get_by_label("Make pattern from selection").click();
    h.run_steps(2);
    assert_eq!(h.state().acts, [EditorAction::MakePattern]);
    let mut editor = crate::editor::Editor::new(None);
    editor.timeline = std::mem::take(&mut h.state_mut().timeline);
    editor.timeline.show_clips = false;
    let intents = act(h.state_mut(), &mut editor, EditorAction::MakePattern);
    assert!(
        matches!(intents.as_slice(), [Intent::Job(Job::Edit(_))]),
        "one undo step"
    );
    assert!(editor.timeline.show_clips);
    assert_eq!(
        editor.timeline.clips.active,
        Some(h.state().view.project.patterns[0].id)
    );
    h.state_mut().timeline = editor.timeline;
    let project = &h.state().view.project;
    assert_eq!(project.patterns.len(), 1);
    let pattern = &project.patterns[0];
    assert_eq!(pattern.name, "Pattern 1");
    assert_eq!(
        pattern.length,
        2 * hs_core::pattern::TICKS_PER_BEAT,
        "two beats cover the hits"
    );
    assert_eq!(project.clips.len(), 1);
    assert_eq!((project.clips[0].start, project.clips[0].end), (1000, 2000));
    assert_eq!(
        project.channels[0].events,
        vec![1000, 1500],
        "the hits stay where they were"
    );
    assert_eq!(project.clips[0].hits.len(), 4);
    assert!(
        h.state().geometry().clips.height() > 0.0,
        "the Clips strip appears"
    );
}

#[test]
fn dragging_a_clip_moves_its_hits_and_its_end_stretches_it() {
    let mut h = harness(with_clip());
    h.step();
    let y = h.state().geometry().clips.center().y;
    let x = |h: &Harness<'_, Fixture>, t: f64| h.state().x(t);
    // Move by one beat (500 ms at 120 BPM).
    let from = pos2(x(&h, 1_200.0), y);
    let to = pos2(x(&h, 1_700.0), y);
    drag_with(&mut h, from, to);
    let project = &h.state().view.project;
    assert_eq!((project.clips[0].start, project.clips[0].end), (1500, 2500));
    assert_eq!(project.channels[0].events, vec![1500, 2000]);
    assert_eq!(project.channels[1].events, vec![1750, 2250]);
    // Stretch the end by a beat: one more repeat.
    let end = pos2(x(&h, 2_500.0) - 2.0, y);
    let later = pos2(x(&h, 3_000.0) - 2.0, y);
    drag_with(&mut h, end, later);
    let project = &h.state().view.project;
    assert_eq!(project.clips[0].end, 3000);
    assert_eq!(project.channels[0].events, vec![1500, 2000, 2500]);
}

/// D-181: a selection longer than a pattern can be keeps the hits past its end.
#[test]
fn a_pattern_from_a_long_selection_leaves_the_hits_past_its_end() {
    let fixture = Fixture::new(2);
    // 81 beats at 120 BPM; a pattern holds 64.
    let hits: Vec<(hs_core::ChannelId, hs_core::Ms)> =
        (0..=80).map(|beat| (1, beat * 500)).collect();
    let Some(Edit::Batch { edits }) = crate::editor::clips::from_selection(&fixture.view, &hits)
    else {
        panic!("a pattern is made");
    };
    let Edit::RemoveEvents { events, .. } = &edits[0] else {
        panic!("the selection's hits move into the pattern");
    };
    assert_eq!(events.len(), 64);
    assert!(events.iter().all(|&(_, time)| time < 32_000));
}

/// channel-level.md §21: the pattern editor opens at 1/4 or finer, even on an empty
/// pattern.
#[test]
fn an_empty_pattern_opens_at_a_quarter_snap() {
    let mut fixture = Fixture::new(2);
    let pattern = hs_core::Pattern {
        id: 1,
        name: "Empty".into(),
        length: hs_core::pattern::TICKS_PER_BEAT,
        steps: Vec::new(),
    };
    fixture.timeline.clips.open(&pattern);
    assert_eq!(fixture.timeline.clips.editing, Some((1, 4)));
}

#[test]
fn a_step_in_the_pattern_editor_changes_every_clip() {
    let mut fixture = with_clip();
    // A second clip of the same pattern further on.
    let grid = fixture.view.layer.grid.clone();
    let pattern = fixture.view.project.patterns[0].clone();
    let hits = pattern.lay(&fixture.view.project, 4000, 4500, &grid);
    fixture.apply(&Edit::PutPattern {
        pattern: pattern.clone(),
        clips: vec![hs_core::Clip {
            id: 0,
            pattern: pattern.id,
            start: 4000,
            end: 4500,
            offset_ticks: 0,
            hits,
        }],
    });
    fixture.timeline.clips.open(&pattern);
    let mut h = harness(fixture);
    h.run_steps(2);
    // At 1/4 snap, Track 2's second step is the 1/4 after the beat.
    h.get_by_label("Track 2, beat 1, step 2").click();
    h.run_steps(2);
    let project = &h.state().view.project;
    assert_eq!(project.patterns[0].steps.len(), 3);
    assert_eq!(
        project.channels[1].events,
        vec![1125, 1250, 1625, 1750, 4125, 4250]
    );
    assert!(
        matches!(h.state().edits.last(), Some(Edit::PutPattern { clips, .. }) if clips.len() == 2)
    );
}

/// The app runs one job at a time and drops a job sent while another runs, so a step
/// cell's click sends its edit first and the preview on a later frame. With the preview
/// first, the step was heard but never set.
#[test]
fn a_step_click_sends_its_edit_before_the_preview() {
    let mut fixture = with_clip();
    let pattern = fixture.view.project.patterns[0].clone();
    fixture.timeline.clips.open(&pattern);
    let mut h = harness(fixture);
    h.run_steps(2);
    let before = h.state().view.project.patterns[0].steps.len();
    let pos = h.get_by_label("Track 2, beat 1, step 2").rect().center();
    h.hover_at(pos);
    pointer(&h, pos, PointerButton::Primary, true, Modifiers::NONE);
    h.step();
    pointer(&h, pos, PointerButton::Primary, false, Modifiers::NONE);
    h.run_steps(3);
    assert_eq!(h.state().edits.len(), 1, "the click sent its edit");
    assert_eq!(h.state().view.project.patterns[0].steps.len(), before + 1);
    let track = h.state().view.project.channels[1].id;
    assert_eq!(h.state().channel_auditions, [track], "heard once");
    assert_eq!(
        h.state().most_jobs_at_once,
        1,
        "the edit and the preview went in different frames"
    );
}

/// D-183: each row of step cells is exactly as tall as its channel name, so row n of
/// cells stays beside name n however many channels there are.
#[test]
fn step_rows_keep_the_pitch_of_their_names() {
    let mut fixture = with_clip();
    let pattern = fixture.view.project.patterns[0].clone();
    fixture.timeline.clips.open(&pattern);
    let mut h = harness(fixture);
    h.run_steps(2);
    let first = h.get_by_label("Track 1, beat 1, step 1").rect();
    let second = h.get_by_label("Track 2, beat 1, step 1").rect();
    assert_eq!(first.height(), crate::editor::clips::CELL);
    assert_eq!(second.top() - first.top(), crate::editor::clips::CELL + 2.0);
}

/// Typing a longer length must not pass through a shorter one on the way: `16` over a
/// 4-beat pattern goes through `1`, which would drop beats 2 to 4 in every clip.
#[test]
fn typing_a_pattern_length_keeps_its_steps_until_enter() {
    let mut fixture = with_clip();
    let mut pattern = fixture.view.project.patterns[0].clone();
    let beat = hs_core::pattern::TICKS_PER_BEAT;
    pattern.length = 4 * beat;
    pattern.steps.push(hs_core::Step {
        channel: 1,
        at: 3 * beat,
    });
    let edit = crate::editor::clips::relaid(&fixture.view, pattern.clone());
    fixture.apply(&edit);
    fixture.edits.clear();
    fixture.timeline.clips.open(&pattern);
    let mut h = harness(fixture);
    h.run_steps(2);
    h.get_by_label("Length").click();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::CTRL | Modifiers::COMMAND, Key::A);
    h.event(Event::Text("1".into()));
    h.run_steps(2);
    assert!(h.state().edits.is_empty(), "nothing applies while typing");
    h.event(Event::Text("6".into()));
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(2);
    let project = &h.state().view.project;
    assert_eq!(project.patterns[0].length, 16 * beat);
    assert_eq!(project.patterns[0].steps.len(), 3, "no step was lost");
    assert_eq!(h.state().edits.len(), 1, "one undo step");
}

/// D-183: New pattern lays an empty four-beat pattern from the playhead's beat and opens
/// the pattern editor once the project has it.
#[test]
fn a_new_pattern_starts_at_the_playhead_and_opens_its_editor() {
    let mut fixture = Fixture::new(2);
    fixture.clock.position_ms = 1_100.0;
    let mut editor = crate::editor::Editor::new(None);
    act(&mut fixture, &mut editor, EditorAction::NewPattern);
    let project = &fixture.view.project;
    assert_eq!(project.patterns.len(), 1);
    let pattern = &project.patterns[0];
    assert_eq!(pattern.length, 4 * hs_core::pattern::TICKS_PER_BEAT);
    assert!(pattern.steps.is_empty());
    assert_eq!(pattern.name, "Pattern 1");
    // 120 BPM: the beat at or before 1100 ms is 1000 ms, and four beats end at 3000.
    assert_eq!((project.clips[0].start, project.clips[0].end), (1000, 3000));
    assert_eq!(editor.timeline.clips.editing.map(|e| e.0), Some(pattern.id));
    // A difficulty layer has no patterns: nothing is made.
    let mut diff = Fixture::new(2).diff();
    let intents = act(
        &mut diff,
        &mut crate::editor::Editor::new(None),
        EditorAction::NewPattern,
    );
    assert!(diff.view.project.patterns.is_empty());
    assert!(matches!(intents.as_slice(), [Intent::Notice(_)]));
}

#[test]
fn make_pattern_from_the_menu_takes_the_selection() {
    let mut fixture = Fixture::new(2);
    let mut editor = crate::editor::Editor::new(None);
    editor.timeline.selection = [(1, 500), (2, 1125)].into();
    act(&mut fixture, &mut editor, EditorAction::MakePattern);
    assert_eq!(fixture.view.project.patterns.len(), 1);
    assert!(editor.timeline.selection.is_empty());
    // Nothing selected: a notice says what to do.
    let intents = act(&mut fixture, &mut editor, EditorAction::MakePattern);
    assert!(matches!(intents.as_slice(), [Intent::Notice(_)]));
}

/// D-183: a drag across the pattern editor's cells paints them as the first one became,
/// a right-click clears a cell, and a step turning on is heard.
#[test]
fn pattern_cells_paint_by_drag_and_erase_by_right_click() {
    let mut fixture = with_clip();
    let pattern = fixture.view.project.patterns[0].clone();
    fixture.timeline.clips.open(&pattern);
    let mut h = harness(fixture);
    h.run_steps(2);
    let cell = |h: &Harness<'_, Fixture>, step: u32| {
        h.get_by_label(&format!("Track 1, beat 1, step {step}"))
            .rect()
            .center()
    };
    // Track 1 has its step 1 lit: a drag from step 2 to step 4 paints 2, 3 and 4.
    let from = cell(&h, 2);
    let to = cell(&h, 4);
    pointer(&h, from, PointerButton::Primary, true, Modifiers::NONE);
    h.run_steps(2);
    for x in [from.x + 8.0, cell(&h, 3).x, to.x] {
        h.event(Event::PointerMoved(pos2(x, from.y)));
        h.run_steps(2);
    }
    pointer(&h, to, PointerButton::Primary, false, Modifiers::NONE);
    h.run_steps(2);
    let steps = |h: &Harness<'_, Fixture>| -> Vec<u32> {
        h.state().view.project.patterns[0]
            .steps
            .iter()
            .filter(|s| s.channel == 1)
            .map(|s| s.at)
            .collect()
    };
    assert_eq!(steps(&h), vec![0, 12, 24, 36]);
    assert!(
        h.state().channel_auditions.contains(&1),
        "a new step is heard"
    );
    // A right-click clears one.
    let third = cell(&h, 3);
    click(&mut h, third, PointerButton::Secondary, Modifiers::NONE);
    h.run_steps(2);
    assert_eq!(steps(&h), vec![0, 12, 36]);
}

/// D-183: steps on a finer snap than the one shown are named, and a pattern no clip
/// uses says so.
#[test]
fn the_pattern_editor_names_hidden_steps_and_unused_patterns() {
    let mut fixture = Fixture::new(2);
    for channel in &mut fixture.view.project.channels {
        channel.events.clear();
    }
    fixture.apply(&Edit::PutPattern {
        pattern: hs_core::Pattern {
            id: 0,
            name: "Fine".into(),
            length: hs_core::pattern::TICKS_PER_BEAT,
            steps: vec![hs_core::Step { channel: 1, at: 6 }],
        },
        clips: Vec::new(),
    });
    let id = fixture.view.project.patterns[0].id;
    fixture.timeline.clips.editing = Some((id, 4));
    let mut h = harness(fixture);
    h.run_steps(2);
    let _ = h.get_by_label_contains("finer snap than 1/4");
    let _ = h.get_by_label_contains("No clip uses it yet");
}

/// D-183: an unused pattern can be opened or deleted from the empty Clips strip, and a
/// pattern with one clip offers no *Make unique*.
#[test]
fn the_empty_strip_offers_unused_patterns_and_one_clip_is_already_unique() {
    let mut fixture = with_clip();
    fixture.apply(&Edit::PutPattern {
        pattern: hs_core::Pattern {
            id: 0,
            name: "Spare".into(),
            length: hs_core::pattern::TICKS_PER_BEAT,
            steps: Vec::new(),
        },
        clips: Vec::new(),
    });
    let mut h = harness(fixture);
    h.step();
    let y = h.state().geometry().clips.center().y;
    let empty = pos2(h.state().x(3_000.0), y);
    click(&mut h, empty, PointerButton::Secondary, Modifiers::NONE);
    h.run_steps(2);
    h.get_by_label("Delete Spare").click();
    h.run_steps(2);
    let clip = pos2(h.state().x(1_500.0), y);
    click(&mut h, clip, PointerButton::Secondary, Modifiers::NONE);
    h.run_steps(2);
    let _ = h.get_by_label("Edit pattern…");
    assert!(h.query_by_label("Make unique").is_none());
    let names: Vec<&str> = h
        .state()
        .view
        .project
        .patterns
        .iter()
        .map(|p| p.name.as_str())
        .collect();
    assert_eq!(names, ["Groove"]);
}

#[test]
fn overlapping_clips_are_found_as_spans() {
    let clip = |start, end| hs_core::Clip {
        id: 0,
        pattern: 1,
        start,
        end,
        offset_ticks: 0,
        hits: Vec::new(),
    };
    let clips = [
        clip(0, 1000),
        clip(500, 1500),
        clip(1200, 2000),
        clip(3000, 4000),
    ];
    assert_eq!(
        crate::editor::clips::overlaps(&clips),
        vec![(500, 1000), (1200, 1500)]
    );
    assert!(crate::editor::clips::overlaps(&clips[3..]).is_empty());
}

/// D-183: Delete removes a clicked clip; Escape closes the pattern editor, then lets go
/// of the clip.
#[test]
fn delete_removes_the_selected_clip_and_escape_steps_back() {
    let mut h = harness(with_clip());
    h.step();
    let y = h.state().geometry().clips.center().y;
    let clip = pos2(h.state().x(1_300.0), y);
    click(&mut h, clip, PointerButton::Primary, Modifiers::NONE);
    h.run_steps(2);
    let id = h.state().view.project.clips[0].id;
    assert_eq!(h.state().timeline.clips.selected, Some(id));
    let pattern = h.state().view.project.patterns[0].clone();
    h.state_mut().timeline.clips.open(&pattern);
    h.run_steps(2);
    h.key_press(Key::Escape);
    h.step();
    assert!(
        h.state().timeline.clips.editing.is_none(),
        "the editor closes first"
    );
    assert_eq!(h.state().timeline.clips.selected, Some(id));
    h.key_press(Key::Escape);
    h.step();
    assert_eq!(h.state().timeline.clips.selected, None);
    click(&mut h, clip, PointerButton::Primary, Modifiers::NONE);
    h.run_steps(2);
    h.key_press(Key::Delete);
    h.step();
    assert!(h.state().view.project.clips.is_empty());
    assert!(matches!(
        h.state().edits.last(),
        Some(Edit::RemoveClip {
            keep_hits: false,
            ..
        })
    ));
}

/// D-191: View can hide the Clips strip, and making a pattern shows it again.
#[test]
fn the_clips_strip_hides_and_a_new_pattern_brings_it_back() {
    let mut fixture = with_clip();
    let mut editor = crate::editor::Editor::new(None);
    act(&mut fixture, &mut editor, EditorAction::ClipsStrip);
    assert!(!editor.status(&fixture.view).clips);
    fixture.timeline.show_clips = editor.timeline.show_clips;
    let h = harness(fixture);
    assert_eq!(h.state().geometry().clips.height(), 0.0, "hidden");
    let mut fixture = with_clip();
    act(&mut fixture, &mut editor, EditorAction::NewPattern);
    assert!(editor.status(&fixture.view).clips, "a new pattern is seen");
}

/// [`with_clip`] plus clips of its pattern at `spans`, laid as the strip would.
fn with_clips(spans: &[(hs_core::Ms, hs_core::Ms)]) -> Fixture {
    let mut fixture = with_clip();
    let grid = fixture.view.layer.grid.clone();
    let pattern = fixture.view.project.patterns[0].clone();
    let clips = spans
        .iter()
        .map(|&(start, end)| hs_core::Clip {
            id: 0,
            pattern: pattern.id,
            start,
            end,
            offset_ticks: 0,
            hits: pattern.lay(&fixture.view.project, start, end, &grid),
        })
        .collect();
    fixture.apply(&Edit::PutPattern { pattern, clips });
    fixture.edits.clear();
    fixture
}

/// The middle of row `row` of `rows` on the Clips strip as last drawn.
fn strip_row(h: &Harness<'_, Fixture>, row: usize, rows: usize) -> f32 {
    let strip = h.state().timeline.clips.strip.expect("the strip was drawn");
    if rows <= 1 {
        return strip.center().y;
    }
    let pitch = (strip.height() - 6.0) / rows as f32;
    strip.top() + 2.0 + pitch * (row as f32 + 0.5)
}

const CTRL: Modifiers = Modifiers {
    alt: false,
    ctrl: true,
    shift: false,
    mac_cmd: false,
    command: true,
};

/// Overlapping clips stack in rows of the strip, which grows for them (D-206), and a bar
/// still marks where their hits mix (D-183).
#[test]
fn overlapping_clips_stack_in_rows_and_keep_the_overlap_bar() {
    let clip = |id, start, end| hs_core::Clip {
        id,
        pattern: 1,
        start,
        end,
        offset_ticks: 0,
        hits: Vec::new(),
    };
    let clips = [
        clip(1, 0, 1000),
        clip(2, 500, 1500),
        clip(3, 1000, 2000),
        clip(4, 1200, 1300),
    ];
    let (rows, count) = crate::editor::clips::pack_rows(&clips);
    assert_eq!(count, 3);
    assert_eq!(
        rows.into_iter().collect::<Vec<_>>(),
        [(1, 0), (2, 1), (3, 0), (4, 2)],
        "each clip takes the lowest row free by its start"
    );
    assert_eq!(crate::editor::clips::pack_rows(&clips[..1]).1, 1);

    let mut h = harness(with_clips(&[(1500, 2500)]));
    h.run_steps(2);
    let strip = h.state().timeline.clips.strip.unwrap();
    assert!(
        strip.height() > theme::CLIPS_HEIGHT,
        "two rows make the strip taller: {strip:?}"
    );
    let project = &h.state().view.project;
    assert_eq!(
        crate::editor::clips::overlaps(&project.clips),
        [(1500, 2000)]
    );
    // The bar along the strip's foot, in the warning colour.
    let bar = h.output().shapes.iter().any(|shape| {
        matches!(&shape.shape, egui::Shape::Rect(rect)
            if rect.fill == theme::WARNING && (rect.rect.bottom() - (strip.bottom() - 1.0)).abs() < 0.5)
    });
    assert!(bar, "the overlap bar is drawn");
    // The second clip is on the second row and is picked there.
    let second = project.clips[1].id;
    let y = strip_row(&h, 1, 2);
    let pos = pos2(h.state().x(2_200.0), y);
    click(&mut h, pos, PointerButton::Primary, Modifiers::NONE);
    h.run_steps(2);
    assert_eq!(h.state().timeline.clips.selected, Some(second));
}

/// D-206: dragging a clip's left edge trims its start, and the hits it keeps stay on
/// the pattern's beat phase.
#[test]
fn trimming_a_clips_start_keeps_the_step_phase() {
    let mut h = harness(with_clip());
    h.run_steps(2);
    let y = strip_row(&h, 0, 1);
    let from = pos2(h.state().x(1_000.0) + 2.0, y);
    let to = pos2(h.state().x(1_250.0) + 2.0, y);
    drag_with(&mut h, from, to);
    let project = &h.state().view.project;
    let clip = &project.clips[0];
    assert_eq!((clip.start, clip.end, clip.offset_ticks), (1250, 2000, 24));
    // Track 1 on the beat, Track 2 half a beat on, as before the trim.
    assert_eq!(project.channels[0].events, vec![1500]);
    assert_eq!(project.channels[1].events, vec![1250, 1750]);
    assert_eq!(h.state().edits.len(), 1, "one undo step");
}

/// D-206: Ctrl+B lays copies right after the selected clips and selects them, so a
/// second Ctrl+B goes on.
#[test]
fn ctrl_b_duplicates_the_selected_clips_right_after() {
    let mut h = harness(with_clip());
    h.run_steps(2);
    let y = strip_row(&h, 0, 1);
    let clip = pos2(h.state().x(1_300.0), y);
    click(&mut h, clip, PointerButton::Primary, Modifiers::NONE);
    h.run_steps(2);
    h.key_press_modifiers(CTRL, Key::B);
    h.run_steps(2);
    h.key_press_modifiers(CTRL, Key::B);
    h.run_steps(2);
    let spans: Vec<_> = h
        .state()
        .view
        .project
        .clips
        .iter()
        .map(|c| (c.start, c.end))
        .collect();
    assert_eq!(spans, [(1000, 2000), (2000, 3000), (3000, 4000)]);
    assert_eq!(h.state().edits.len(), 2, "one undo step each");
    assert_eq!(
        h.state().view.project.channels[0].events,
        vec![1000, 1500, 2000, 2500, 3000, 3500]
    );
    assert_eq!(h.state().timeline.clips.selection.len(), 1);
}

/// D-206: Ctrl+click adds a clip to the selection or takes it out, and Shift+drag
/// clones the selection where the drag ends, leaving the clips where they were.
#[test]
fn ctrl_click_toggles_clips_and_shift_drag_clones_them() {
    let mut h = harness(with_clips(&[(3000, 4000)]));
    h.state_mut().timeline.viewport.scale = 0.13;
    h.run_steps(2);
    let ids: Vec<_> = h.state().view.project.clips.iter().map(|c| c.id).collect();
    let y = strip_row(&h, 0, 1);
    let first = pos2(h.state().x(1_300.0), y);
    let second = pos2(h.state().x(3_300.0), y);
    click(&mut h, first, PointerButton::Primary, CTRL);
    click(&mut h, second, PointerButton::Primary, CTRL);
    h.run_steps(2);
    assert_eq!(
        h.state().timeline.clips.selection,
        ids.iter().copied().collect()
    );
    click(&mut h, first, PointerButton::Primary, CTRL);
    h.run_steps(2);
    assert_eq!(h.state().timeline.clips.selection, [ids[1]].into());
    // Shift+drag the second clip a beat on.
    let to = pos2(h.state().x(3_800.0), y);
    h.hover_at(second);
    pointer(&h, second, PointerButton::Primary, true, Modifiers::SHIFT);
    h.step();
    h.event_modifiers(Event::PointerMoved(to), Modifiers::SHIFT);
    h.step();
    pointer(&h, to, PointerButton::Primary, false, Modifiers::SHIFT);
    h.run_steps(2);
    let spans: Vec<_> = h
        .state()
        .view
        .project
        .clips
        .iter()
        .map(|c| (c.start, c.end))
        .collect();
    assert_eq!(spans, [(1000, 2000), (3000, 4000), (3500, 4500)]);
    assert_eq!(h.state().edits.len(), 1, "one undo step");
}

/// D-206: Draw stamps the active pattern on empty strip, and Paint lays copies back to
/// back across a drag.
#[test]
fn draw_stamps_and_paint_paints_the_active_pattern() {
    let mut h = harness(with_clip());
    h.state_mut().timeline.viewport.scale = 0.08;
    h.run_steps(2);
    let y = strip_row(&h, 0, 1);
    let empty = pos2(h.state().x(3_000.0), y);
    click(&mut h, empty, PointerButton::Primary, Modifiers::NONE);
    h.run_steps(2);
    let spans = |h: &Harness<'_, Fixture>| -> Vec<_> {
        h.state()
            .view
            .project
            .clips
            .iter()
            .map(|c| (c.start, c.end))
            .collect()
    };
    assert_eq!(spans(&h), [(1000, 2000), (3000, 3500)]);
    h.state_mut().timeline.tool = Tool::Paint;
    let from = pos2(h.state().x(5_000.0), y);
    let to = pos2(h.state().x(6_400.0), y);
    drag_with(&mut h, from, to);
    assert_eq!(
        spans(&h),
        [
            (1000, 2000),
            (3000, 3500),
            (5000, 5500),
            (5500, 6000),
            (6000, 6500)
        ]
    );
    assert_eq!(h.state().edits.len(), 2, "one undo step each");
}

/// D-206: Ctrl+C and Ctrl+V copy and paste clips while the strip owns the selection,
/// at the playhead; a difficulty layer refuses the paste.
#[test]
fn clips_copy_and_paste_at_the_playhead_but_not_on_a_difficulty() {
    let mut h = harness(with_clip());
    h.state_mut().timeline.viewport.scale = 0.13;
    h.run_steps(2);
    let y = strip_row(&h, 0, 1);
    let clip = pos2(h.state().x(1_300.0), y);
    click(&mut h, clip, PointerButton::Primary, Modifiers::NONE);
    h.event(Event::Copy);
    h.step();
    assert_eq!(h.state().timeline.clips.clipboard_len(), 1);
    assert_eq!(h.state().timeline.clipboard_len(), 0, "no hits copied");
    let ruler = pos2(h.state().x(4_010.0), h.state().geometry().ruler.center().y);
    click(&mut h, ruler, PointerButton::Primary, Modifiers::NONE);
    assert!((h.state().clock.position_ms - 4_010.0).abs() < 1.0);
    assert!(h.state().timeline.clips.has_selection());
    h.event(Event::Paste(String::new()));
    h.run_steps(2);
    let spans: Vec<_> = h
        .state()
        .view
        .project
        .clips
        .iter()
        .map(|c| (c.start, c.end))
        .collect();
    assert_eq!(
        spans,
        [(1000, 2000), (4000, 5000)],
        "at the snapped playhead"
    );

    // On a difficulty, the clip paste is refused rather than pasting hits.
    let mut fixture = with_clip();
    let id = fixture.view.project.clips[0].id;
    fixture.timeline.clips.select_only(id);
    fixture.timeline.copy_any(&fixture.view);
    let mut fixture = fixture.diff();
    fixture.timeline.adopt(&fixture.view);
    let mut intents = Vec::new();
    let (view, clock) = (&fixture.view, &fixture.clock);
    fixture
        .timeline
        .paste_any(view, clock, &mut |i| intents.push(i));
    assert!(!intents.iter().any(|i| matches!(i, Intent::Job(_))));
    assert!(intents.iter().any(|i| matches!(i, Intent::Notice(text)
        if text == "Clips live on the Base layer. Switch to Base to paste them")));
}

/// D-206: the pattern editor's ×2 doubles the pattern and its steps up to 64 beats,
/// Clear empties it, and a row's mute dot mutes its channel.
#[test]
fn the_pattern_editor_doubles_clears_and_mutes() {
    let mut fixture = with_clip();
    let pattern = fixture.view.project.patterns[0].clone();
    fixture.timeline.clips.open(&pattern);
    let mut h = harness(fixture);
    h.run_steps(2);
    let beat = hs_core::pattern::TICKS_PER_BEAT;
    h.get_by_label("×2").click();
    h.run_steps(2);
    let doubled = &h.state().view.project.patterns[0];
    assert_eq!(doubled.length, 2 * beat);
    assert_eq!(doubled.steps.len(), 4, "the steps repeat in the new half");
    assert_eq!(h.state().edits.len(), 1, "one undo step");
    // At 64 beats ×2 changes nothing.
    let long = hs_core::Pattern {
        length: crate::editor::clips::MAX_BEATS * beat,
        ..pattern.clone()
    };
    assert_eq!(crate::editor::clips::doubled_pattern(&long), long);

    h.get_by_label("Clear").click();
    h.run_steps(2);
    assert!(h.state().view.project.patterns[0].steps.is_empty());
    assert!(
        h.state()
            .view
            .project
            .channels
            .iter()
            .all(|c| c.events.is_empty()),
        "the clip's hits go with its steps"
    );
    h.get(
        egui_kittest::kittest::By::new()
            .role(egui::accesskit::Role::CheckBox)
            .label("Mute Track 1"),
    )
    .click();
    h.run_steps(2);
    assert!(matches!(
        h.state().edits.last(),
        Some(Edit::SetMonitor {
            muted: true,
            solo: false,
            ..
        })
    ));
    assert!(h.state().view.project.channels[0].muted);
    h.get(
        egui_kittest::kittest::By::new()
            .role(egui::accesskit::Role::CheckBox)
            .label("Solo Track 2"),
    )
    .click();
    h.run_steps(2);
    assert!(h.state().view.project.channels[1].solo);
}

#[test]
fn edit_in_place_closes_the_grid_and_keeps_selection_on_locked_edits() {
    let mut fixture = with_clip();
    fixture
        .timeline
        .clips
        .open(&fixture.view.project.patterns[0]);
    let mut h = harness(fixture);
    h.run_steps(3);
    h.get_by_label("Edit in place").click();
    h.run_steps(3);
    assert!(h.state().timeline.clips.editing.is_none());
    assert!(h.state().timeline.clips.in_place.is_some());
    let from = h.state().lane(0, 1000.0);
    let to = h.state().lane(0, 2500.0);
    drag(&mut h, from, to);
    assert_eq!(h.state().timeline.selection, [(1, 1000)].into());
    h.event(Event::Copy);
    h.step();
    h.state_mut().clock.position_ms = 2500.0;
    h.event(Event::Paste(String::new()));
    h.run_steps(2);
    assert_eq!(h.state().timeline.selection, [(1, 1000)].into());
    assert_eq!(h.state().notices.len(), 2);
    assert!(h.state().edits.is_empty());
}

/// D-206: Edit in place takes a hit drawn inside the clip's first repeat into the
/// pattern, laying every clip again, and leaves hits outside it locked.
#[test]
fn edit_in_place_turns_lane_hits_into_steps_and_locks_the_rest() {
    let mut fixture = with_clips(&[(4000, 4500)]);
    let id = fixture.view.project.clips[0].id;
    fixture.timeline.clips.edit_in_place(&fixture.view, id);
    assert_eq!(fixture.timeline.clips.in_place, Some(id));
    let mut h = harness(fixture);
    h.run_steps(2);
    let before = h.state().view.project.channels[0].events.clone();
    let done = h.get_by_label("Done (Esc)").rect();
    assert!(done.bottom() <= h.state().geometry().ruler.top());
    assert_eq!(
        crate::editor::clips::in_place_edit(
            &h.state().view,
            id,
            &Edit::MoveEvents {
                events: vec![(1, 1000)],
                delta: 600,
                rows: 0,
                diff: None
            }
        ),
        crate::editor::clips::InPlace::Locked
    );
    // Outside the span: nothing changes.
    let outside = h.state().lane(0, 3_000.0);
    click(&mut h, outside, PointerButton::Primary, Modifiers::NONE);
    h.run_steps(2);
    assert_eq!(h.state().view.project.channels[0].events, before);
    assert!(h.state().edits.is_empty());
    assert!(
        h.state()
            .notices
            .iter()
            .any(|n| n.starts_with("Only the spotlighted span"))
    );
    // Inside: Track 2 a quarter beat in becomes a step of every clip.
    let inside = h.state().lane(1, 1_125.0);
    click(&mut h, inside, PointerButton::Primary, Modifiers::NONE);
    h.run_steps(2);
    let project = &h.state().view.project;
    assert!(
        project.patterns[0]
            .steps
            .contains(&hs_core::Step { channel: 2, at: 12 })
    );
    assert_eq!(
        project.channels[1].events,
        vec![1125, 1250, 1625, 1750, 4125, 4250]
    );
    assert!(matches!(
        h.state().edits.last(),
        Some(Edit::PutPattern { clips, .. }) if clips.len() == 2
    ));
    // Escape leaves it.
    h.key_press(Key::Escape);
    h.step();
    assert_eq!(h.state().timeline.clips.in_place, None);
}

/// D-206: the in-place span is the clip's first repeat; a clip shorter than its
/// pattern ghosts the steps it never lays.
#[test]
fn a_short_clip_in_place_ghosts_its_unreachable_steps() {
    let mut fixture = with_clip();
    let mut pattern = fixture.view.project.patterns[0].clone();
    pattern.length = 2 * hs_core::pattern::TICKS_PER_BEAT;
    pattern.steps.push(hs_core::Step { channel: 1, at: 72 });
    let edit = crate::editor::clips::relaid(&fixture.view, pattern);
    fixture.apply(&edit);
    let clip = fixture.view.project.clips[0].clone();
    // The clip is 1000–2000 ms: one two-beat repeat, nothing past it.
    assert_eq!(
        crate::editor::clips::in_place_span(&fixture.view, &clip),
        Some((1000.0, 2000.0))
    );
    assert!(crate::editor::clips::ghost_steps(&fixture.view, &clip).is_empty());
    let short = hs_core::Clip {
        end: 1500,
        ..clip.clone()
    };
    // Track 1's step 1.5 beats in lands past the shortened end.
    assert_eq!(
        crate::editor::clips::ghost_steps(&fixture.view, &short),
        vec![(1, 1750.0)]
    );
}

/// D-206: the Browser's Patterns tab lists every pattern; a click makes one the brush,
/// and its loop button asks the session to loop it.
#[test]
fn the_patterns_tab_lists_patterns_and_picks_the_active_one() {
    struct Dock {
        library: crate::editor::browser::Browser,
        clips: crate::editor::clips::Clips,
        view: ProjectView,
        intents: Vec<Intent>,
    }
    let mut fixture = with_clip();
    let fill = hs_core::Pattern {
        id: 0,
        name: "Fill".into(),
        length: 2 * hs_core::pattern::TICKS_PER_BEAT,
        steps: Vec::new(),
    };
    fixture.apply(&Edit::PutPattern {
        pattern: fill,
        clips: Vec::new(),
    });
    let ids: Vec<_> = fixture.view.project.patterns.iter().map(|p| p.id).collect();
    let mut clips = crate::editor::clips::Clips::default();
    clips.adopt(&fixture.view);
    assert_eq!(clips.active, Some(ids[0]), "the first pattern is the brush");
    let dock = Dock {
        library: crate::editor::browser::Browser::default(),
        clips,
        view: fixture.view,
        intents: Vec::new(),
    };
    let mut initialized = false;
    let mut h = Harness::builder()
        .with_size(vec2(260.0, 400.0))
        .build_ui_state(
            move |ui, dock: &mut Dock| {
                if !initialized {
                    theme::install(ui.ctx());
                    initialized = true;
                    return;
                }
                let Dock {
                    library,
                    clips,
                    view,
                    intents,
                } = dock;
                let emit = &mut |i| intents.push(i);
                if library.tabs(ui) == crate::editor::browser::BrowserTab::Patterns {
                    library.patterns(ui, view, clips, 0.0, true, emit);
                }
            },
            dock,
        );
    h.run_steps(2);
    assert!(h.query_by_label("Groove").is_none(), "Samples shows first");
    h.get_by_label("Patterns").click();
    h.run_steps(2);
    let _ = h.get_by_label("Groove");
    h.get_by_label("Fill").click();
    h.run_steps(2);
    assert_eq!(h.state().clips.active, Some(ids[1]));
    h.get_by_label("Loop Groove").click();
    h.run_steps(2);
    assert!(
        h.state()
            .intents
            .iter()
            .any(|i| matches!(i, Intent::Job(Job::StartPatternLoop(id, _)) if *id == ids[0]))
    );
    h.get_by_label_contains("New pattern").click();
    h.run_steps(2);
    assert!(
        h.state()
            .intents
            .iter()
            .any(|i| matches!(i, Intent::Editor(EditorAction::NewPattern)))
    );
}

/// D-206: the loop command starts the active pattern at the playhead, or stops the
/// loop playing; a new pattern becomes the brush.
#[test]
fn the_loop_command_starts_and_stops_the_active_pattern() {
    let mut fixture = with_clip();
    fixture.clock.position_ms = 2_000.0;
    let mut editor = crate::editor::Editor::new(None);
    editor.adopt(&fixture.view);
    let id = fixture.view.project.patterns[0].id;
    let intents = act(&mut fixture, &mut editor, EditorAction::LoopPattern);
    assert!(matches!(
        intents[..],
        [Intent::Job(Job::StartPatternLoop(p, at))] if p == id && at == 2_000.0
    ));
    editor.set_pattern_loop(Some((id, 0.5)));
    assert!(editor.pattern_looping());
    assert!(editor.status(&fixture.view).looping);
    let intents = act(&mut fixture, &mut editor, EditorAction::LoopPattern);
    assert!(matches!(intents[..], [Intent::Job(Job::StopPatternLoop)]));
    act(&mut fixture, &mut editor, EditorAction::NewPattern);
    let newest = fixture.view.project.patterns.last().unwrap().id;
    assert_eq!(editor.timeline.clips.active, Some(newest));
}

/// D-206: a hit a clip laid names its pattern in the hover line.
#[test]
fn a_clip_hit_names_its_pattern_on_hover() {
    let fixture = with_clip();
    assert_eq!(
        crate::editor::clips::owner(&fixture.view, (1, 1000)),
        Some("Groove")
    );
    assert_eq!(crate::editor::clips::owner(&fixture.view, (1, 1001)), None);
    let mut h = harness(fixture);
    h.run_steps(2);
    let gap = h.state().lane(0, 1_300.0);
    h.hover_at(gap);
    h.run_steps(2);
    assert!(h.state().timeline.hover.contains("Groove"));
    let hit = h.state().lane(0, 1_000.0);
    h.hover_at(hit);
    h.run_steps(2);
    assert!(
        h.state().timeline.hover.contains("From pattern “Groove”"),
        "{}",
        h.state().timeline.hover
    );
}

/// D-204, D-206: the drag uses the same song-time grip for its preview and commit.
/// Even while playing, Follow waits and each move, clone or stretch is one edit.
#[test]
fn clip_grips_scroll_during_playback() {
    for (time, clone) in [(1300.0, false), (1300.0, true), (1990.0, false)] {
        let mut h = harness(with_clip());
        h.run_steps(2);
        let plot = h.state().geometry().plot;
        let y = strip_row(&h, 0, 1);
        let from = pos2(h.state().x(time), y);
        let past = pos2(plot.right() + 40.0, y);
        let mods = if clone {
            Modifiers::SHIFT
        } else {
            Modifiers::NONE
        };
        h.hover_at(from);
        pointer(&h, from, PointerButton::Primary, true, mods);
        h.step();
        h.state_mut().clock.playing = true;
        h.state_mut().clock.position_ms = 60_000.0;
        h.event_modifiers(Event::PointerMoved(from + vec2(12.0, 0.0)), mods);
        h.run_steps(3);
        assert_eq!(h.state().timeline.viewport.left, 0.0, "Follow waits");
        h.event_modifiers(Event::PointerMoved(past), mods);
        h.run_steps(30);
        assert!(h.state().timeline.viewport.left > 500.0);
        let at = h.state().timeline.viewport.time(plot, past.x);
        // A single release event. event_modifiers adds a held frame before release.
        h.event(Event::PointerButton {
            pos: past,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: mods,
        });
        h.step();
        let f = h.state();
        let clip = f.view.project.clips.last().unwrap();
        let grip = if time == 1300.0 {
            clip.start + 300
        } else {
            clip.end - 10
        };
        assert!((f64::from(grip) - at).abs() < 65.0, "{grip} vs {at}");
        assert_eq!(f.view.project.clips.len(), if clone { 2 } else { 1 });
        assert_eq!(f.edits.len(), 1);
        h.run_steps(2);
        assert!(h.state().timeline.viewport.left > 5000.0, "Follow resumes");
    }
}

#[test]
fn clip_box_scrolls_and_keeps_its_first_corner() {
    let mut f = with_clips(&[(3000, 3500), (5000, 5500)]);
    f.timeline.tool = Tool::Select;
    let mut h = harness(f);
    h.run_steps(2);
    let y = strip_row(&h, 0, 1);
    let from = pos2(h.state().x(2200.0), y);
    let past = pos2(h.state().geometry().plot.right() + 40.0, y);
    press(&mut h, from);
    h.hover_at(past);
    h.run_steps(30);
    release(&mut h, past);
    let clips = &h.state().view.project.clips;
    assert_eq!(
        h.state().timeline.clips.selection,
        [clips[1].id, clips[2].id].into()
    );
    h.key_press_modifiers(CTRL, Key::B);
    h.run_steps(2);
    assert_eq!(h.state().view.project.clips.len(), 5);
    h.key_press(Key::Backspace);
    h.run_steps(2);
    assert_eq!(h.state().view.project.clips.len(), 3);
}

#[test]
fn clip_left_grip_scrolls_back_and_preserves_phase() {
    let mut f = with_clips(&[(6000, 7000)]);
    f.timeline.viewport.left = 800.0;
    f.timeline.follow = false;
    let mut h = harness(f);
    h.run_steps(2);
    let y = strip_row(&h, 0, 1);
    let plot = h.state().geometry().plot;
    let from = pos2(h.state().x(6010.0), y);
    let past = pos2(plot.left() - 15.0, y);
    press(&mut h, from);
    h.hover_at(past);
    h.run_steps(14);
    release(&mut h, past);
    let f = h.state();
    assert!(f.timeline.viewport.left < 650.0);
    let clip = &f.view.project.clips[1];
    let at = f.timeline.viewport.time(plot, past.x) - 10.0;
    assert!((f64::from(clip.start) - at).abs() < 65.0);
    assert_eq!(clip.end, 7000);
    assert_eq!(clip.offset_ticks, (clip.start % 500) as u32 * 48 / 500);
}

/// D-206: menu commands operate on the same clips as the keyboard.
#[test]
fn edit_menu_targets_clips_even_without_selected_hits() {
    let mut f = with_clip();
    let mut editor = crate::editor::Editor::new(None);
    editor.adopt(&f.view);
    editor
        .timeline
        .clips
        .select_only(f.view.project.clips[0].id);
    assert_eq!(editor.status(&f.view).selected(), 1);
    act(&mut f, &mut editor, EditorAction::Cut);
    assert!(f.view.project.clips.is_empty());
    assert_eq!(editor.status(&f.view).copied, 1);
    f.clock.position_ms = 3000.0;
    act(&mut f, &mut editor, EditorAction::Paste);
    assert_eq!(f.view.project.clips[0].start, 3000);
    act(&mut f, &mut editor, EditorAction::DeleteSelection);
    assert!(f.view.project.clips.is_empty());
}

#[test]
fn convert_to_hits_unlinks_the_selected_clips_together() {
    let mut h = harness(with_clips(&[(3000, 4000)]));
    h.state_mut().timeline.viewport.scale = 0.13;
    h.run_steps(2);
    let y = strip_row(&h, 0, 1);
    let first = pos2(h.state().x(1300.0), y);
    let second = pos2(h.state().x(3300.0), y);
    click(&mut h, first, PointerButton::Primary, CTRL);
    click(&mut h, second, PointerButton::Primary, CTRL);
    let before = h.state().view.project.channels[0].events.clone();
    click(&mut h, first, PointerButton::Secondary, Modifiers::NONE);
    h.run_steps(2);
    h.get_by_label("Convert to hits").click();
    h.run_steps(2);
    assert!(h.state().view.project.clips.is_empty());
    assert_eq!(h.state().view.project.channels[0].events, before);
    assert_eq!(h.state().edits.len(), 1);
}

#[test]
fn a_single_draw_stamp_does_not_scroll() {
    let mut h = harness(with_clip());
    h.state_mut().timeline.tool = Tool::Draw;
    h.run_steps(2);
    let y = strip_row(&h, 0, 1);
    let from = pos2(h.state().x(2500.0), y);
    let past = pos2(h.state().geometry().plot.right() + 20.0, y);
    let left = h.state().timeline.viewport.left;
    press(&mut h, from);
    h.hover_at(past);
    h.run_steps(24);
    release(&mut h, past);
    assert_eq!(h.state().timeline.viewport.left, left);
    assert_eq!(h.state().view.project.clips.len(), 2);
    assert_eq!(h.state().view.project.clips[1].start, 2500);
}

/// D-204, D-206: painting past the edge keeps filling from the original snap.
#[test]
fn clip_paint_scrolls_and_stays_contiguous() {
    let mut f = with_clip();
    f.timeline.tool = Tool::Paint;
    let mut h = harness(f);
    h.run_steps(2);
    let plot = h.state().geometry().plot;
    let y = strip_row(&h, 0, 1);
    let from = pos2(h.state().x(2500.0), y);
    let past = pos2(plot.right() + 20.0, y);
    press(&mut h, from);
    h.hover_at(past);
    h.run_steps(24);
    release(&mut h, past);
    let f = h.state();
    let painted = &f.view.project.clips[1..];
    assert!(f.timeline.viewport.left > 250.0);
    assert_eq!(painted[0].start, 2500);
    assert!(painted.windows(2).all(|c| c[0].end == c[1].start));
    assert!(f64::from(painted.last().unwrap().end) >= f.timeline.viewport.time(plot, past.x));
    assert_eq!(f.edits.len(), 1);
}

/// D-183: before the first beat there is no beat to start at, so a new pattern takes
/// the first one after it rather than 0 ms.
#[test]
fn a_new_pattern_before_the_first_beat_starts_on_it() {
    use hs_core::projection::Redline;
    let mut fixture = Fixture::new(1);
    fixture.view.layer.grid = BeatGrid::new(vec![Redline {
        time: 200.0,
        beat_length: 500.0,
        meter: 4,
    }]);
    let mut editor = crate::editor::Editor::new(None);
    act(&mut fixture, &mut editor, EditorAction::NewPattern);
    let clip = &fixture.view.project.clips[0];
    assert_eq!((clip.start, clip.end), (200, 2200));
}

/// D-183: a fast drag across the cells skips none of them, and the whole drag is one
/// undo step.
#[test]
fn a_fast_drag_over_pattern_cells_fills_them_in_one_step() {
    let mut fixture = with_clip();
    let mut pattern = fixture.view.project.patterns[0].clone();
    pattern.length *= 4;
    pattern.steps.clear();
    fixture.apply(&Edit::PutPattern {
        pattern: pattern.clone(),
        clips: Vec::new(),
    });
    fixture.edits.clear();
    fixture.timeline.clips.open(&pattern);
    let mut h = harness(fixture);
    h.run_steps(2);
    let cell = |h: &Harness<'_, Fixture>, beat: u32, step: u32| {
        h.get_by_label(&format!("Track 1, beat {beat}, step {step}"))
            .rect()
            .center()
    };
    let (from, to) = (cell(&h, 1, 1), cell(&h, 4, 4));
    pointer(&h, from, PointerButton::Primary, true, Modifiers::NONE);
    h.step();
    for part in [0.3, 0.7, 1.0] {
        h.event(Event::PointerMoved(from.lerp(to, part)));
        h.step();
    }
    assert!(h.state().edits.is_empty(), "nothing is sent mid-drag");
    pointer(&h, to, PointerButton::Primary, false, Modifiers::NONE);
    h.run_steps(4);
    let steps: Vec<u32> = h.state().view.project.patterns[0]
        .steps
        .iter()
        .map(|s| s.at)
        .collect();
    assert_eq!(steps, (0..16).map(|i| i * 12).collect::<Vec<_>>());
    assert_eq!(h.state().edits.len(), 1, "one undo step");
    assert_eq!(h.state().most_jobs_at_once, 1);
}
