//! The Volume lane and typed values on it (D-93, D-179, D-205).

use super::{
    Fixture, click, double_click, drag, harness, settle,
    timeline::{press, release},
    type_value, workspace,
};
use crate::app::Intent;
use crate::editor::EditorAction;
use eframe::egui::{Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use hs_core::{Curve, Edit};

#[test]
fn volume_points_need_ctrl_to_add_and_a_click_switches_ramp_and_step() {
    let mut h = harness(Fixture::new(2));
    let a = h.state().volume(500.0, 80.0);
    let b = h.state().volume(1250.0, 60.0);
    // D-89: a plain click on the lane adds nothing.
    click(&mut h, a, PointerButton::Primary, Modifiers::NONE);
    assert!(h.state().view.project.volume.points.is_empty());
    assert!(h.state().edits.is_empty());
    click(&mut h, a, PointerButton::Primary, Modifiers::CTRL);
    click(&mut h, b, PointerButton::Primary, Modifiers::CTRL);
    assert_eq!(h.state().view.project.volume.points.len(), 2);
    let empty = h.state().volume(2000.0, 50.0);
    click(&mut h, empty, PointerButton::Primary, Modifiers::NONE);
    assert_eq!(h.state().view.project.volume.points.len(), 2);
    let destination = h.state().volume(1000.0, 40.0);
    drag(&mut h, b, destination);
    assert_eq!(
        (
            h.state().view.project.volume.points[1].time,
            h.state().view.project.volume.points[1].volume
        ),
        (1000, 40)
    );
    // D-123: a first point holds its value; dragging a point never switches its curve.
    assert_eq!(h.state().view.project.volume.points[0].curve, Curve::Step);
    click(&mut h, a, PointerButton::Primary, Modifiers::NONE);
    // D-93: the switch shows at once but is sent after the double-click time.
    assert_eq!(
        h.state().timeline.draft().unwrap().points[0].curve,
        Curve::Linear
    );
    assert_eq!(h.state().view.project.volume.points[0].curve, Curve::Step);
    settle(&mut h);
    assert_eq!(h.state().view.project.volume.points[0].curve, Curve::Linear);
    assert_eq!(h.state().view.project.volume.points.len(), 2);
    let between = h.state().volume(750.0, 60.0);
    h.hover_at(between);
    h.step();
    assert!(h.state().timeline.hover.contains("Volume 60%"));
    click(&mut h, a, PointerButton::Primary, Modifiers::NONE);
    settle(&mut h);
    assert_eq!(h.state().view.project.volume.points[0].curve, Curve::Step);
    // The last point's curve leads nowhere, so a click on it changes nothing.
    let edits = h.state().edits.len();
    click(&mut h, destination, PointerButton::Primary, Modifiers::NONE);
    settle(&mut h);
    assert_eq!(h.state().edits.len(), edits);
    click(
        &mut h,
        destination,
        PointerButton::Secondary,
        Modifiers::NONE,
    );
    assert_eq!(h.state().view.project.volume.points.len(), 1);
}

#[test]
fn a_right_click_on_a_segment_switches_it_and_a_plain_click_can_add_points() {
    let mut h = harness(Fixture::new(2));
    let a = h.state().volume(500.0, 80.0);
    let b = h.state().volume(1000.0, 40.0);
    let c = h.state().volume(1500.0, 70.0);
    for point in [a, b, c] {
        click(&mut h, point, PointerButton::Primary, Modifiers::CTRL);
    }
    let curves = |h: &Harness<'_, Fixture>| {
        h.state()
            .view
            .project
            .volume
            .points
            .iter()
            .map(|p| p.curve)
            .collect::<Vec<_>>()
    };
    // D-123: points added after a step keep stepping.
    assert_eq!(curves(&h), [Curve::Step; 3]);
    // The segment between the second and third points is lit and switches at once.
    let second = h.state().volume(1250.0, 20.0);
    assert_eq!(lit(&h, second), Some(1));
    let edits = h.state().edits.len();
    click(&mut h, second, PointerButton::Secondary, Modifiers::NONE);
    assert_eq!(curves(&h), [Curve::Step, Curve::Linear, Curve::Step]);
    assert_eq!(h.state().edits.len(), edits + 1);
    click(&mut h, second, PointerButton::Secondary, Modifiers::NONE);
    assert_eq!(curves(&h), [Curve::Step; 3]);
    // Before the first point and after the last there is no segment to switch.
    for outside in [
        h.state().volume(200.0, 50.0),
        h.state().volume(1800.0, 50.0),
    ] {
        assert_eq!(lit(&h, outside), None);
        click(&mut h, outside, PointerButton::Secondary, Modifiers::NONE);
    }
    assert_eq!(h.state().view.project.volume.points.len(), 3);
    assert_eq!(h.state().edits.len(), edits + 2);
    // On a point, a right-click still deletes it.
    assert_eq!(lit(&h, c), None);

    // With the setting on, a plain click on empty lane adds a point, and a plain click
    // on a point still switches it rather than adding another.
    h.state_mut().timeline.options.plain_click_adds = true;
    let d = h.state().volume(1800.0, 50.0);
    click(&mut h, d, PointerButton::Primary, Modifiers::NONE);
    assert_eq!(h.state().view.project.volume.points.len(), 4);
    click(&mut h, a, PointerButton::Primary, Modifiers::NONE);
    settle(&mut h);
    assert_eq!(h.state().view.project.volume.points.len(), 4);
    assert_eq!(h.state().view.project.volume.points[0].curve, Curve::Linear);
}

fn lit(h: &Harness<'_, Fixture>, at: Pos2) -> Option<usize> {
    let f = h.state();
    let canvas = crate::editor::timeline::Canvas {
        view: &f.view,
        clock: &f.clock,
        geometry: f.geometry(),
        ready: true,
        reduced: true,
        all_muted: false,
    };
    f.timeline.lit_segment(&canvas, Some(at))
}

fn bubble(h: &Harness<'_, Fixture>, at: Pos2) -> Option<crate::editor::timeline::VolumeBubble> {
    let f = h.state();
    let canvas = crate::editor::timeline::Canvas {
        view: &f.view,
        clock: &f.clock,
        geometry: f.geometry(),
        ready: true,
        reduced: true,
        all_muted: false,
    };
    f.timeline.volume_bubble(&canvas, Some(at))
}

#[test]
fn volume_lane_shows_the_value_under_the_pointer_and_a_double_click_types_it() {
    let mut h = harness(Fixture::new(2));
    let a = h.state().volume(500.0, 80.0);
    let b = h.state().volume(1500.0, 40.0);
    click(&mut h, a, PointerButton::Primary, Modifiers::CTRL);
    click(&mut h, b, PointerButton::Primary, Modifiers::CTRL);
    // New points step (D-123); a right-click on the segment makes it a ramp.
    let segment = h.state().volume(1000.0, 20.0);
    click(&mut h, segment, PointerButton::Secondary, Modifiers::NONE);
    assert_eq!(h.state().view.project.volume.points[0].curve, Curve::Linear);
    let edits = h.state().edits.len();

    // D-93: on a point the bubble gives the point's value, between points the curve's.
    h.hover_at(a);
    h.step();
    let on_point = bubble(&h, a).expect("a bubble over a point");
    assert!(on_point.point);
    assert_eq!((on_point.volume, on_point.time), (80.0, 500.0));
    let between = h.state().volume(1000.0, 20.0);
    let curve = bubble(&h, between).expect("a bubble over the curve");
    assert!(!curve.point);
    assert!((curve.volume - 60.0).abs() < 0.5, "{curve:?}");
    assert!(bubble(&h, h.state().lane(0, 1000.0)).is_none());

    // A double-click types the value: one edit, and the clicks switch nothing.
    double_click(&mut h, a);
    assert!(h.state().timeline.typing_volume());
    assert!(bubble(&h, a).is_none(), "the field replaces the bubble");
    type_value(&mut h, "42%", Key::Enter);
    settle(&mut h);
    assert!(!h.state().timeline.typing_volume());
    let first = h.state().view.project.volume.points[0];
    assert_eq!((first.volume, first.curve), (42, Curve::Linear));
    assert_eq!(h.state().edits.len(), edits + 1);

    // Esc keeps the old value.
    let a = h.state().volume(500.0, 42.0);
    double_click(&mut h, a);
    type_value(&mut h, "90", Key::Escape);
    settle(&mut h);
    assert_eq!(h.state().view.project.volume.points[0].volume, 42);
    assert_eq!(h.state().edits.len(), edits + 1);

    // Out of osu!'s range, it is clamped to 5..=100.
    double_click(&mut h, b);
    type_value(&mut h, "2", Key::Enter);
    assert_eq!(h.state().view.project.volume.points[1].volume, 5);
    assert_eq!(h.state().edits.len(), edits + 2);
}

/// D-179: the Volume lane leaves a channel's curve when another channel is picked, and
/// on Escape.
#[test]
fn the_volume_curve_closes_on_another_channel_and_on_escape() {
    let fixture = Fixture::new(2);
    let ids: Vec<_> = fixture.view.project.channels.iter().map(|c| c.id).collect();
    let mut editor = crate::editor::Editor::new(None);
    editor.timeline.show_level(Some(ids[0]));
    editor.select_channel(ids[0]);
    assert_eq!(
        editor.timeline.level,
        Some(ids[0]),
        "the same channel keeps it"
    );
    editor.select_channel(ids[1]);
    assert_eq!(editor.timeline.level, None);

    let mut fixture = Fixture::new(2);
    fixture.timeline.show_level(Some(ids[1]));
    let mut h = harness(fixture);
    h.key_press(Key::Escape);
    h.step();
    assert_eq!(h.state().timeline.level, None);
}

/// D-179: Channel settings opens a channel's level curve on the Volume lane.
#[test]
fn volume_over_time_opens_the_channels_level_curve() {
    use crate::editor::Panel;
    let fixture = Fixture::new(2);
    let id = fixture.view.project.channels[1].id;
    let mut editor = crate::editor::Editor::new(None);
    editor.timeline.channel = Some(id);
    editor.set_panel(Panel::Channel, true);
    let mut h = workspace(fixture, editor);
    h.run_steps(3);
    h.get_by_label_contains("Volume curve").click();
    h.run_steps(3);
    let opened = h.state().intents.iter().any(
        |intent| matches!(intent, Intent::Editor(EditorAction::EditLevel(Some(c))) if *c == id),
    );
    assert!(opened, "the button asks for the channel's level curve");
}

/// D-179: with a channel's level on the Volume lane, adding a point edits that
/// channel's curve, not the hit volume, and the rack's Done goes back.
#[test]
fn the_volume_lane_edits_an_open_level_curve() {
    let mut fixture = Fixture::new(2);
    let id = fixture.view.project.channels[1].id;
    fixture.timeline.show_level(Some(id));
    let mut h = harness(fixture);
    let at = h.state().volume(1_500.0, 50.0);
    click(&mut h, at, PointerButton::Primary, Modifiers::CTRL);
    match h.state().edits.last() {
        Some(Edit::SetLevel { channel, points }) => {
            assert_eq!(*channel, id);
            assert_eq!(points.len(), 1);
        }
        other => panic!("expected a SetLevel, got {other:?}"),
    }
    assert_eq!(h.state().view.project.channels[1].level.points.len(), 1);
    assert!(
        h.state().view.project.volume.is_empty(),
        "the hit volume is untouched"
    );
    let hover = h.state().timeline.hover.clone();
    assert!(!hover.is_empty());
    h.get_by_label("Done").click();
    h.step();
    assert!(
        h.state()
            .acts
            .iter()
            .any(|act| matches!(act, EditorAction::EditLevel(None))),
        "Done goes back to the hit volume"
    );
}

/// D-205: Shift+drag on a volume point moves it at a quarter of the speed, in 1 %
/// steps, from the press or from where Shift went down mid-drag.
#[test]
fn shift_drag_on_a_volume_point_turns_it_finely() {
    let mut h = harness(Fixture::new(2));
    let point = h.state().volume(1000.0, 60.0);
    click(&mut h, point, PointerButton::Primary, Modifiers::CTRL);
    assert_eq!(h.state().view.project.volume.points[0].volume, 60);
    let edits = h.state().edits.len();

    // 16 pt is 40 % of the lane, so a tenth with Shift held from the press.
    h.input_mut().modifiers = Modifiers::SHIFT;
    press(&mut h, point);
    h.hover_at(point + vec2(0.0, 16.0));
    h.step();
    release(&mut h, point + vec2(0.0, 16.0));
    h.input_mut().modifiers = Modifiers::NONE;
    h.step();
    let first = h.state().view.project.volume.points[0];
    assert_eq!((first.time, first.volume), (1000, 50));
    assert_eq!(h.state().edits.len(), edits + 1, "one undo step");

    // Plain, 8 pt up is 20 %; then Shift goes down and 8 pt more is 5 %.
    settle(&mut h);
    let point = h.state().volume(1000.0, 50.0);
    press(&mut h, point);
    h.hover_at(point - vec2(0.0, 8.0));
    h.step();
    assert_eq!(h.state().timeline.draft().unwrap().points[0].volume, 70);
    h.input_mut().modifiers = Modifiers::SHIFT;
    h.step();
    h.hover_at(point - vec2(0.0, 13.0));
    h.step();
    h.hover_at(point - vec2(0.0, 16.0));
    h.step();
    assert_eq!(h.state().timeline.draft().unwrap().points[0].volume, 75);
    release(&mut h, point - vec2(0.0, 16.0));
    h.input_mut().modifiers = Modifiers::NONE;
    h.step();
    assert_eq!(h.state().view.project.volume.points[0].volume, 75);
    assert_eq!(h.state().edits.len(), edits + 2);
}
