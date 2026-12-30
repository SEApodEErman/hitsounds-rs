//! Seeking and following: the wheel, the arrows, the ruler, jumps and the timecode.

use super::{
    Fixture, Workspace, act, click, drag, harness, overview::seeks, pointer, wheel, workspace,
    workspace_at,
};
use crate::app::Intent;
use crate::editor::{EditorAction, channel_rack::DragItem, ruler::BeatGrid};
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, pos2};
use egui_kittest::{Harness, kittest::Queryable};
use hs_session::Transport;
use std::path::PathBuf;

#[test]
fn stable_wheel_seek_shift_playing_zoom_divisor_and_channel_scroll() {
    let mut h = harness(Fixture::new(30));
    let plot = h.state().geometry().plot;
    let cursor = plot.center();
    wheel(&mut h, cursor, -1.0, Modifiers::NONE);
    assert_eq!(h.state().clock.position_ms, 125.0);
    wheel(&mut h, cursor, -1.0, Modifiers::SHIFT);
    assert_eq!(h.state().clock.position_ms, 625.0);
    h.state_mut().clock.playing = true;
    wheel(&mut h, cursor, -1.0, Modifiers::NONE);
    assert_eq!(h.state().clock.position_ms, 1000.0);
    wheel(&mut h, cursor, 1.0, Modifiers::CTRL);
    assert_eq!(h.state().timeline.divisor, 8);
    h.state_mut().timeline.options.follow = false;
    let anchor = h.state().timeline.viewport.time(plot, cursor.x);
    let scale = h.state().timeline.viewport.scale;
    wheel(&mut h, cursor, 1.0, Modifiers::ALT);
    assert!(h.state().timeline.viewport.scale > scale);
    assert!((h.state().timeline.viewport.time(plot, cursor.x) - anchor).abs() < 0.02);
    let rack = h.state().geometry().rack.center();
    wheel(&mut h, rack, -1.0, Modifiers::NONE);
    assert!(h.state().timeline.scroll > 0.0);
    assert_eq!(h.state().clock.position_ms, 1000.0);
}

/// D-92: while playing, each notch moves a beat even though the clock shows a seek
/// only once it is heard, and even after playback has moved past the beat it went to.
#[test]
fn wheel_steps_while_playing_continue_from_the_last_step() {
    let mut fixture = Fixture::new(4);
    fixture.lag = 30.0;
    fixture.clock.position_ms = 1000.0;
    fixture.clock.playing = true;
    let mut h = harness(fixture);
    let cursor = h.state().geometry().plot.center();
    let sought = |h: &Harness<'_, Fixture>| match h.state().transport.last() {
        Some(Transport::Seek { ms }) => *ms,
        _ => panic!("expected a seek"),
    };
    wheel(&mut h, cursor, -1.0, Modifiers::NONE);
    assert_eq!(sought(&h), 1500.0);
    assert_eq!(
        h.state().clock.position_ms,
        1470.0,
        "the clock lags the seek"
    );
    wheel(&mut h, cursor, -1.0, Modifiers::NONE);
    assert_eq!(
        sought(&h),
        2000.0,
        "a second notch must not land on 1500 again"
    );
    // Playback moves on past the beat the wheel went to; back still means a beat back.
    h.state_mut().clock.position_ms = 2040.0;
    wheel(&mut h, cursor, 1.0, Modifiers::NONE);
    assert_eq!(sought(&h), 1500.0);
    h.state_mut().clock.position_ms = 1540.0;
    wheel(&mut h, cursor, 1.0, Modifiers::NONE);
    assert_eq!(sought(&h), 1000.0);
    // Something else moved the playhead: the next notch starts from the clock.
    h.state_mut().clock.position_ms = 5200.0;
    wheel(&mut h, cursor, -1.0, Modifiers::NONE);
    assert_eq!(sought(&h), 5500.0);
}

/// D-174: the arrow keys step the playhead a snap, as a wheel notch does.
#[test]
fn arrow_steps_move_the_playhead_one_snap() {
    let mut f = Fixture::new(4);
    f.clock.position_ms = 1000.0;
    let mut seeks = Vec::new();
    let mut emit = |intent| {
        if let Intent::Transport(Transport::Seek { ms }) = intent {
            seeks.push(ms);
        }
    };
    f.timeline.step_snap(&f.view, &f.clock, 0.0, 1, &mut emit);
    // The wheel's chain: a quick second press steps on from the first one.
    f.timeline.step_snap(&f.view, &f.clock, 0.1, 1, &mut emit);
    f.timeline.step_snap(&f.view, &f.clock, 10.0, -1, &mut emit);
    assert_eq!(seeks, [1125.0, 1250.0, 875.0]);
}

#[test]
fn ruler_draws_stable_subdivisions_and_bar_labels() {
    let h = harness(Fixture::new(2));
    let shapes = &h.output().shapes;
    let blue = egui::Color32::from_rgb(50, 128, 255).gamma_multiply(0.78);
    assert!(shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::LineSegment { stroke, .. } if stroke.color == blue)));
    assert!(
        shapes.iter().any(
            |shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.text() == "1")
        )
    );
}

#[test]
fn a_kept_playhead_stays_in_place_while_playing_and_the_page_turns_otherwise() {
    let mut fixture = Fixture::new(3);
    fixture.reduced = false;
    let mut h = harness(fixture);
    let anchor = |h: &Harness<'_, Fixture>| {
        let plot = h.state().geometry().plot;
        h.state().x(h.state().clock.position_ms) - plot.left()
    };
    h.state_mut().clock.playing = true;
    h.state_mut().clock.position_ms = 60_000.0;
    h.step();
    let first = anchor(&h);
    for ms in [60_016.0, 60_033.0, 61_000.0, 75_000.0] {
        h.state_mut().clock.position_ms = ms;
        h.step();
        assert!(
            (anchor(&h) - first).abs() < 0.5,
            "D-122: the playhead stays put at {ms} ms ({} vs {first})",
            anchor(&h)
        );
    }
    // Near the start the view can't scroll before 0, so the playhead moves instead.
    h.state_mut().clock.position_ms = 100.0;
    h.step();
    assert!(anchor(&h) < first);

    // Turning it off brings back the page turn: the playhead walks across the view.
    h.state_mut().timeline.options.keep_playhead = false;
    h.state_mut().clock.position_ms = 60_000.0;
    h.step();
    let before = anchor(&h);
    h.state_mut().clock.position_ms = 61_000.0;
    h.step();
    assert!(anchor(&h) > before + 10.0);

    // Reduced motion turns the page even when the playhead is kept.
    h.state_mut().timeline.options.keep_playhead = true;
    h.state_mut().reduced = true;
    let before = anchor(&h);
    h.state_mut().clock.position_ms = 61_200.0;
    h.step();
    assert!(anchor(&h) > before + 20.0);
}

#[test]
fn follow_fit_priority_and_sample_drop() {
    let mut h = harness(Fixture::new(3));
    h.state_mut().clock.position_ms = 90_000.0;
    h.state_mut().clock.playing = true;
    h.step();
    assert!(
        h.state()
            .geometry()
            .plot
            .x_range()
            .contains(h.state().x(90_000.0))
    );
    {
        let state = h.state_mut();
        state.timeline.fit(&state.view, 0.0, true);
        state.clock.position_ms = 0.0;
    }
    h.step();
    assert!(
        h.state()
            .geometry()
            .plot
            .x_range()
            .contains(h.state().x(180_000.0))
    );
    let g = h.state().geometry();
    let first = h.get_by_label("Reorder Track 1").rect().center();
    let second = pos2(g.rack.center().x, g.row(1, 0.0).center().y);
    drag(&mut h, first, second);
    assert_eq!(h.state().view.project.channels[1].id, 1);
    let path = PathBuf::from("synthetic.wav");
    egui::DragAndDrop::set_payload(&h.ctx, DragItem::Sample(path.clone()));
    h.hover_at(second);
    pointer(&h, second, PointerButton::Primary, false, Modifiers::NONE);
    h.step();
    assert_eq!(h.state().imported, [(Some(1), path)]);
}

#[test]
fn holding_the_playhead_while_playing_pauses_instead_of_looping() {
    let mut h = harness(Fixture::new(1));
    h.state_mut().clock.playing = true;
    let ruler = h.state().geometry().ruler;
    let at = pos2(ruler.center().x, ruler.center().y);
    h.hover_at(at);
    pointer(&h, at, PointerButton::Primary, true, Modifiers::NONE);
    h.step();
    assert!(matches!(
        h.state().transport[..],
        [Transport::Pause, Transport::Seek { .. }]
    ));
    assert!(!h.state().clock.playing);
    // The audio callback may still advance the clock for a frame or two: a still pointer
    // must not seek back to itself every frame (the buzz).
    for _ in 0..5 {
        h.state_mut().clock.position_ms += 8.0;
        h.step();
    }
    assert_eq!(seeks(&h), 1);
    pointer(&h, at, PointerButton::Primary, false, Modifiers::NONE);
    h.step();
    assert!(matches!(h.state().transport.last(), Some(Transport::Play)));
    assert!(h.state().clock.playing);
}

#[test]
fn clicking_the_ruler_while_paused_only_seeks() {
    let mut h = harness(Fixture::new(1));
    let ruler = h.state().geometry().ruler;
    click(
        &mut h,
        ruler.center(),
        PointerButton::Primary,
        Modifiers::NONE,
    );
    assert!(matches!(h.state().transport[..], [Transport::Seek { .. }]));
    assert!(!h.state().clock.playing);
}

#[test]
fn dragging_the_playhead_into_an_edge_scrolls_the_view() {
    let mut h = harness(Fixture::new(1));
    let ruler = h.state().geometry().ruler;
    let plot = h.state().geometry().plot;
    let y = ruler.center().y;
    h.hover_at(pos2(plot.center().x, y));
    pointer(
        &h,
        pos2(plot.center().x, y),
        PointerButton::Primary,
        true,
        Modifiers::NONE,
    );
    h.step();
    let right = pos2(plot.right() + 40.0, y);
    h.hover_at(right);
    for _ in 0..30 {
        h.step();
    }
    let scrolled = h.state().timeline.viewport.left;
    assert!(scrolled > 500.0, "the view scrolled right: {scrolled}");
    // The playhead stays pinned to the right edge while the view moves under it.
    let edge = h.state().timeline.viewport.time(plot, plot.right());
    assert!((h.state().clock.position_ms - edge).abs() < 50.0);
    let left = pos2(plot.left() - 40.0, y);
    h.hover_at(left);
    for _ in 0..10 {
        h.step();
    }
    assert!(h.state().timeline.viewport.left < scrolled);
    pointer(&h, left, PointerButton::Primary, false, Modifiers::NONE);
    h.step();
    // Released, the view no longer scrolls.
    let still = h.state().timeline.viewport.left;
    h.step();
    assert_eq!(h.state().timeline.viewport.left, still);
}

/// D-159: a red line that repeats the tempo before it adds no label, and a label is
/// there for each change after the first red line in view.
#[test]
fn tempo_labels_skip_red_lines_that_keep_the_tempo() {
    use hs_core::projection::Redline;
    let line = |time, beat_length| Redline {
        time,
        beat_length,
        meter: 4,
    };
    let mut fixture = Fixture::new(1);
    fixture.view.layer.grid = BeatGrid::new(vec![
        line(0.0, 500.0),
        line(10_000.0, 500.0),
        line(20_000.0, 1000.0 / 3.0),
        line(30_000.0, 500.0),
        // Within 0.01 BPM of the line before.
        line(36_000.0, 500.04),
    ]);
    let labels =
        crate::editor::timeline::paint_timeline::tempo_labels(&fixture.view, 15_000.0, 40_000.0);
    let text: Vec<_> = labels.iter().map(|l| (l.time, l.text.as_str())).collect();
    assert_eq!(text, [(20_000.0, "180 BPM"), (30_000.0, "120 BPM")]);
    assert_eq!(labels[0].bar_ms, 4.0 * 1000.0 / 3.0);
    // From the start every red line is compared with the one before, the first shows.
    let labels =
        crate::editor::timeline::paint_timeline::tempo_labels(&fixture.view, 0.0, 40_000.0);
    assert_eq!(labels.len(), 3);
    assert_eq!(labels[0].text, "120 BPM");
}

/// D-159: a click on the toolbar timecode opens a jump box; Enter seeks to what was typed
/// and Escape cancels.
#[test]
fn the_timecode_jumps_to_a_typed_time() {
    let fixture = Fixture::new(1);
    let mut h = workspace(fixture, crate::editor::Editor::new(None));
    let seeks = |h: &Harness<'_, Workspace>| {
        h.state()
            .intents
            .iter()
            .filter_map(|intent| match intent {
                Intent::Transport(Transport::Seek { ms }) => Some(*ms),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    h.get_by_label("00:00.000").click();
    h.run_steps(3);
    assert!(h.state().editor.jump.is_some());
    h.event(Event::Text("b2:3".into()));
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(3);
    // The default grid is 120 BPM in 4/4: bar 2, beat 3 is 3 s in.
    assert_eq!(seeks(&h), [3_000.0]);
    assert!(h.state().editor.jump.is_none());

    h.get_by_label("00:00.000").click();
    h.run_steps(3);
    h.event(Event::Text("11272".into()));
    h.run_steps(2);
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert_eq!(seeks(&h), [3_000.0], "Escape cancels without seeking");
    assert!(h.state().editor.jump.is_none());
}

/// The jump box is as wide as the timecode it replaces, so opening it never folds the
/// toolbar's words for good (D-159).
#[test]
fn the_jump_box_keeps_the_toolbar_words() {
    // Every width near the point where the panel names stop fitting.
    for width in (1300..1440).step_by(2) {
        let size = egui::vec2(width as f32, crate::theme::INITIAL_HEIGHT);
        let mut h = workspace_at(
            Fixture::new(1),
            crate::editor::Editor::new(None),
            size,
            true,
        );
        h.run_steps(6);
        let before = h.state().editor.words.words;
        h.get_by_label("00:00.000").click();
        h.run_steps(3);
        assert!(h.state().editor.jump.is_some());
        assert_eq!(h.state().editor.words.words, before, "open at {width}");
        h.key_press(Key::Escape);
        h.run_steps(3);
        assert_eq!(h.state().editor.words.words, before, "closed at {width}");
    }
}

/// Go to the start shows the start, even when the playhead is there already and the
/// view was scrolled away.
#[test]
fn go_to_the_start_scrolls_back_with_the_playhead_already_there() {
    let mut fixture = Fixture::new(1);
    let mut editor = crate::editor::Editor::new(None);
    editor.timeline.options.follow = false;
    let intents = act(&mut fixture, &mut editor, EditorAction::GoToStart);
    assert!(matches!(
        intents.as_slice(),
        [Intent::Transport(Transport::Seek { ms: 0.0 })]
    ));
    let mut h = workspace(fixture, editor);
    h.state_mut().editor.timeline.viewport.left = 5_000.0;
    h.run_steps(3);
    assert!(h.state().editor.timeline.viewport.left > 4_000.0);
    let app = h.state_mut();
    let view = app.state.active.clone().unwrap();
    app.editor.act(
        EditorAction::GoToStart,
        &view,
        &app.clock,
        0.0,
        true,
        &mut |_| {},
    );
    h.run_steps(3);
    assert_eq!(h.state().editor.timeline.viewport.left, 0.0);
}
