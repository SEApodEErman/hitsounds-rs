//! The song overview strip (D-172, D-194).

use super::{Fixture, click, harness, pointer};
use crate::theme;
use eframe::egui::{Modifiers, PointerButton, Pos2, pos2};
use egui_kittest::Harness;
use hs_session::Transport;
use std::sync::Arc;

/// The song time at `fraction` across the song overview, and one pixel's worth of song.
pub(super) fn overview_point(h: &Harness<'_, Fixture>, fraction: f32) -> (Pos2, f64, f64) {
    let bar = h.state().geometry().overview_track();
    let length = h.state().view.length_ms;
    (
        pos2(bar.left() + bar.width() * fraction, bar.center().y),
        length * f64::from(fraction),
        length / f64::from(bar.width()),
    )
}

/// The playhead's x, which must sit inside the plot once the view has followed it.
fn playhead_in_view(h: &Harness<'_, Fixture>) -> bool {
    let plot = h.state().geometry().plot;
    let x = h.state().x(h.state().clock.position_ms);
    (plot.left()..=plot.right()).contains(&x)
}

/// D-172: the bar under the lanes is 20 pt and sits right under them.
#[test]
fn overview_is_its_own_height_under_the_lanes() {
    let h = harness(Fixture::new(1));
    let g = h.state().geometry();
    assert_eq!(g.hscroll.height(), theme::OVERVIEW_HEIGHT);
    assert_eq!(g.lanes.bottom(), g.hscroll.top());
    assert_eq!(g.hscroll.bottom(), g.plot.bottom());
}

/// D-172: a press on the song overview seeks there, a drag keeps seeking, and the view
/// comes along, so nothing jumps back afterwards (issue #3).
#[test]
fn overview_click_and_drag_seek_and_bring_the_view() {
    let mut h = harness(Fixture::new(1));
    let (from, first, pixel) = overview_point(&h, 0.25);
    let (to, second, _) = overview_point(&h, 0.5);
    h.hover_at(from);
    pointer(&h, from, PointerButton::Primary, true, Modifiers::NONE);
    h.step();
    assert!((h.state().clock.position_ms - first).abs() <= pixel);
    assert!(playhead_in_view(&h));
    h.hover_at(to);
    h.step();
    assert!((h.state().clock.position_ms - second).abs() <= pixel);
    assert!(playhead_in_view(&h));
    pointer(&h, to, PointerButton::Primary, false, Modifiers::NONE);
    h.step();
    // Paused: no pause or play was sent, and the view and playhead stay put.
    assert!(
        h.state()
            .transport
            .iter()
            .all(|action| matches!(action, Transport::Seek { .. }))
    );
    let (left, position) = (
        h.state().timeline.viewport.left,
        h.state().clock.position_ms,
    );
    h.run_steps(3);
    assert_eq!(h.state().timeline.viewport.left, left);
    assert_eq!(h.state().clock.position_ms, position);
    assert!(playhead_in_view(&h));
}

/// D-172: with Follow off the overview still brings the view to the playhead.
#[test]
fn overview_moves_the_view_with_follow_off() {
    let mut h = harness(Fixture::new(1));
    h.state_mut().timeline.options.follow = false;
    let (at, time, pixel) = overview_point(&h, 0.75);
    click(&mut h, at, PointerButton::Primary, Modifiers::NONE);
    assert!((h.state().clock.position_ms - time).abs() <= pixel);
    assert!(playhead_in_view(&h));
}

/// D-172: playing, holding the overview pauses and the release plays on from there.
#[test]
fn overview_drag_while_playing_pauses_and_resumes() {
    let mut h = harness(Fixture::new(1));
    h.state_mut().clock.playing = true;
    let (from, _, _) = overview_point(&h, 0.4);
    let (to, time, pixel) = overview_point(&h, 0.6);
    h.hover_at(from);
    pointer(&h, from, PointerButton::Primary, true, Modifiers::NONE);
    h.step();
    assert!(matches!(
        h.state().transport[..],
        [Transport::Pause, Transport::Seek { .. }]
    ));
    assert!(!h.state().clock.playing);
    h.hover_at(to);
    pointer(&h, to, PointerButton::Primary, false, Modifiers::NONE);
    h.step();
    assert!(matches!(h.state().transport.last(), Some(Transport::Play)));
    assert!(h.state().clock.playing);
    assert!((h.state().clock.position_ms - time).abs() <= pixel);
}

/// D-172: dragged past its ends, the overview seeks to 0 and to the song's end.
#[test]
fn overview_drag_past_the_ends_stops_at_the_song_ends() {
    let mut h = harness(Fixture::new(1));
    let bar = h.state().geometry().hscroll;
    let (from, _, _) = overview_point(&h, 0.5);
    h.hover_at(from);
    pointer(&h, from, PointerButton::Primary, true, Modifiers::NONE);
    h.step();
    h.hover_at(pos2(bar.right() + 6.0, from.y));
    h.step();
    assert_eq!(h.state().clock.position_ms, h.state().view.length_ms);
    assert!(playhead_in_view(&h));
    let before = pos2(bar.left() - 40.0, from.y);
    h.hover_at(before);
    pointer(&h, before, PointerButton::Primary, false, Modifiers::NONE);
    h.step();
    assert_eq!(h.state().clock.position_ms, 0.0);
    assert!(playhead_in_view(&h));
}

/// D-172: a click on a bookmark tick that jitters by under the drag threshold keeps the
/// bookmark's exact time; a real drag from it seeks under the pointer.
#[test]
fn overview_bookmark_click_survives_a_jitter() {
    let mut fixture = Fixture::new(1);
    fixture.view.bookmarks = Arc::new(vec![61_234]);
    let mut h = harness(fixture);
    h.step();
    let bar = h.state().geometry().overview_track();
    let x = bar.left() + (61_234.0 / h.state().view.length_ms) as f32 * bar.width();
    let (press, jitter) = (pos2(x + 1.0, bar.center().y), pos2(x + 3.0, bar.center().y));
    h.hover_at(press);
    pointer(&h, press, PointerButton::Primary, true, Modifiers::NONE);
    h.step();
    h.hover_at(jitter);
    h.step();
    assert_eq!(h.state().clock.position_ms, 61_234.0);
    let (away, time, pixel) = overview_point(&h, 0.8);
    h.hover_at(away);
    pointer(&h, away, PointerButton::Primary, false, Modifiers::NONE);
    h.step();
    assert!((h.state().clock.position_ms - time).abs() <= pixel);
}

/// D-172: holding a still pointer on the overview while playing seeks once, like the
/// ruler, even as the clock runs on for a frame or two.
#[test]
fn overview_hold_while_playing_seeks_once() {
    let mut h = harness(Fixture::new(1));
    h.state_mut().clock.playing = true;
    let (at, _, _) = overview_point(&h, 0.3);
    h.hover_at(at);
    pointer(&h, at, PointerButton::Primary, true, Modifiers::NONE);
    h.step();
    for _ in 0..5 {
        h.state_mut().clock.position_ms += 8.0;
        h.step();
    }
    assert_eq!(seeks(&h), 1);
    pointer(&h, at, PointerButton::Primary, false, Modifiers::NONE);
    h.step();
    assert!(matches!(h.state().transport.last(), Some(Transport::Play)));
}

/// The song time at the middle of the plot, where a locked overview centres the view.
fn view_centre(h: &Harness<'_, Fixture>) -> f64 {
    let plot = h.state().geometry().plot;
    h.state().timeline.viewport.time(plot, plot.center().x)
}

/// D-194 (issue #4): with the playhead locked, a press and drag on the overview centre
/// the view on the pointer's time and leave the playhead and the transport alone.
#[test]
fn locked_overview_moves_only_the_view() {
    let mut h = harness(Fixture::new(1));
    h.state_mut().timeline.options.lock_playhead = true;
    let (from, first, pixel) = overview_point(&h, 0.5);
    let (to, second, _) = overview_point(&h, 0.6);
    let position = h.state().clock.position_ms;
    h.hover_at(from);
    pointer(&h, from, PointerButton::Primary, true, Modifiers::NONE);
    h.step();
    assert!((view_centre(&h) - first).abs() <= pixel * 2.0);
    h.hover_at(to);
    h.step();
    assert!((view_centre(&h) - second).abs() <= pixel * 2.0);
    pointer(&h, to, PointerButton::Primary, false, Modifiers::NONE);
    h.step();
    assert_eq!(h.state().clock.position_ms, position);
    assert!(h.state().transport.is_empty());
    // Paused, nothing pulls the view back to the playhead afterwards.
    let left = h.state().timeline.viewport.left;
    h.run_steps(3);
    assert_eq!(h.state().timeline.viewport.left, left);
}

/// D-194: playing, a locked overview neither pauses nor seeks: the song plays on.
#[test]
fn locked_overview_leaves_playback_running() {
    let mut h = harness(Fixture::new(1));
    h.state_mut().timeline.options.lock_playhead = true;
    h.state_mut().clock.playing = true;
    let (at, _, _) = overview_point(&h, 0.7);
    click(&mut h, at, PointerButton::Primary, Modifiers::NONE);
    assert!(h.state().clock.playing);
    assert!(h.state().transport.is_empty());
}

/// D-194: a locked overview still lands a click on a bookmark tick on the bookmark,
/// centring the view on it.
#[test]
fn locked_overview_bookmark_click_centres_the_bookmark() {
    let mut fixture = Fixture::new(1);
    fixture.view.bookmarks = Arc::new(vec![61_234]);
    let mut h = harness(fixture);
    h.state_mut().timeline.options.lock_playhead = true;
    h.step();
    let bar = h.state().geometry().overview_track();
    let x = bar.left() + (61_234.0 / h.state().view.length_ms) as f32 * bar.width();
    click(
        &mut h,
        pos2(x + 2.0, bar.center().y),
        PointerButton::Primary,
        Modifiers::NONE,
    );
    let scale = h.state().timeline.viewport.scale;
    assert!((view_centre(&h) - 61_234.0).abs() <= 1.0 / scale + 1.0);
    assert!(h.state().transport.is_empty());
}

/// D-172: the overview's top edge is also the lanes' foot. A right-click there belongs
/// to the overview, so the hit in the lane behind it stays.
#[test]
fn right_click_on_the_overview_edge_leaves_the_lanes_alone() {
    let mut h = harness(Fixture::new(30));
    let g = h.state().geometry();
    let edge = pos2(h.state().x(500.0), g.hscroll.top());
    assert!(g.lanes.contains(edge) && g.hscroll.contains(edge));
    click(&mut h, edge, PointerButton::Secondary, Modifiers::NONE);
    assert!(h.state().edits.is_empty());
}

/// D-172, D-159: a bookmark's overview tick names itself and seeks to its exact time.
#[test]
fn overview_bookmark_tick_seeks_to_it_exactly() {
    let mut fixture = Fixture::new(1);
    fixture.view.bookmarks = Arc::new(vec![61_234]);
    let mut h = harness(fixture);
    h.step();
    let bar = h.state().geometry().overview_track();
    let x = bar.left() + (61_234.0 / h.state().view.length_ms) as f32 * bar.width();
    let near = pos2(x + 3.0, bar.center().y);
    h.hover_at(near);
    h.run_steps(2);
    let hover = h.state().timeline.hover.clone();
    assert!(hover.contains("Bookmark at 01:01.234"), "{hover}");
    click(&mut h, near, PointerButton::Primary, Modifiers::NONE);
    assert_eq!(h.state().clock.position_ms, 61_234.0);
    // Away from the tick, the pointer's own time.
    let (away, time, pixel) = overview_point(&h, 0.1);
    h.hover_at(away);
    h.run_steps(2);
    let hover = h.state().timeline.hover.clone();
    assert!(!hover.contains("Bookmark"), "{hover}");
    click(&mut h, away, PointerButton::Primary, Modifiers::NONE);
    assert!((h.state().clock.position_ms - time).abs() <= pixel);
}

pub(super) fn seeks(h: &Harness<'_, Fixture>) -> usize {
    h.state()
        .transport
        .iter()
        .filter(|action| matches!(action, Transport::Seek { .. }))
        .count()
}
