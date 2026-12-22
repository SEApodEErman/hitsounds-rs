//! The mixer's faders: typing, the wheel (D-200) and listening levels (D-77).

use super::{Fixture, fixture_channel, wheel};
use crate::{app::Intent, worker::Job};
use eframe::egui::{Event, Key, Modifiers, MouseWheelUnit, PointerButton, pos2, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use hs_core::Edit;

#[test]
fn listening_levels_take_a_typed_value() {
    let fixture = Fixture::new(1);
    let levels = hs_session::Levels {
        master: 1.0,
        ..Default::default()
    };
    let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let log = sent.clone();
    let mut h = Harness::builder()
        .with_size(vec2(900.0, 260.0))
        .build_ui(move |ui| {
            crate::editor::mixer::show(
                ui,
                &fixture.view,
                &levels,
                None,
                &fixture.clock,
                true,
                &mut |intent| {
                    if let Intent::Job(Job::Levels(levels)) = intent {
                        log.borrow_mut().push(levels);
                    }
                },
            );
        });
    h.step();
    let value = h.get_by_label("Master volume value").rect().center();
    h.hover_at(value);
    h.event(Event::PointerButton {
        pos: value,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: Modifiers::NONE,
    });
    h.event(Event::PointerButton {
        pos: value,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(3);
    // The old value is selected, so typing replaces it.
    h.event(Event::Text("45%".into()));
    h.step();
    h.key_press(Key::Enter);
    h.run_steps(3);
    let sent = sent.borrow();
    assert_eq!(sent.len(), 1, "one level change: {sent:?}");
    assert!((sent[0].master - 0.45).abs() < 1e-6, "{:?}", sent[0]);
    assert_eq!(sent[0].music, levels.music);
}

/// D-200: the wheel over a fader moves it 1 % a notch (5 % with Shift), and a run of
/// notches commits once, as one undo step, after the wheel rests.
#[test]
fn mixer_faders_turn_with_the_wheel() {
    // Enough strips that the dock can scroll sideways.
    let fixture = Fixture::new(40);
    let levels = hs_session::Levels {
        master: 0.6,
        ..Default::default()
    };
    let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let log = sent.clone();
    let mut h = Harness::builder()
        .with_size(vec2(900.0, 260.0))
        // Notches come a frame or two apart, well inside the wheel's rest.
        .with_step_dt(1.0 / 60.0)
        .build_ui(move |ui| {
            crate::editor::mixer::show(
                ui,
                &fixture.view,
                &levels,
                None,
                &fixture.clock,
                true,
                &mut |intent| match intent {
                    Intent::Job(Job::Levels(levels)) => log.borrow_mut().push(Ok(levels)),
                    Intent::Job(Job::Edit(Edit::SetChannel { props, .. })) => {
                        log.borrow_mut().push(Err(props.volume));
                    }
                    _ => {}
                },
            );
        });
    h.step();

    let master = h.get_by_label("Master volume").rect().center();
    for _ in 0..3 {
        wheel(&mut h, master, -1.0, Modifiers::NONE);
    }
    // Shift+wheel down would scroll the dock sideways if the fader let it.
    wheel(&mut h, master, -1.0, Modifiers::SHIFT);
    assert!(
        sent.borrow().is_empty(),
        "nothing commits while the wheel turns"
    );
    h.run_steps(40);
    let still = h.get_by_label("Master volume").rect().center();
    assert_eq!(still, master, "the dock doesn't scroll under the fader");
    {
        let sent = sent.borrow();
        assert_eq!(sent.len(), 1, "one level change: {sent:?}");
        let Ok(levels) = sent[0] else {
            panic!("a level change: {sent:?}")
        };
        assert!((levels.master - 0.52).abs() < 1e-6, "{levels:?}");
    }
    sent.borrow_mut().clear();

    let strip = h.get_by_label("Fader of Track 1").rect().center();
    wheel(&mut h, strip, -1.0, Modifiers::NONE);
    wheel(&mut h, strip, -1.0, Modifiers::NONE);
    h.run_steps(40);
    let sent = sent.borrow();
    assert_eq!(sent.len(), 1, "one channel edit: {sent:?}");
    let Err(volume) = sent[0] else {
        panic!("a channel edit: {sent:?}")
    };
    assert!((volume - 0.98).abs() < 1e-6, "{volume}");
}

/// What the Mixer sent about the listening levels, in order.
#[derive(Debug)]
enum Sent {
    /// A committed change.
    Levels,
    Preview(hs_session::Levels),
}

/// The Mixer alone, at Master 60 %, drawn while `shown` and ready while `ready`.
struct MixerRig {
    h: Harness<'static>,
    sent: std::rc::Rc<std::cell::RefCell<Vec<Sent>>>,
    shown: std::rc::Rc<std::cell::Cell<bool>>,
    ready: std::rc::Rc<std::cell::Cell<bool>>,
}

fn mixer_rig() -> MixerRig {
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };
    let fixture = Fixture::new(40);
    let levels = hs_session::Levels {
        master: 0.6,
        ..Default::default()
    };
    let sent = Rc::new(RefCell::new(Vec::new()));
    let shown = Rc::new(Cell::new(true));
    let ready = Rc::new(Cell::new(true));
    let (log, drawn, on) = (sent.clone(), shown.clone(), ready.clone());
    let mut h = Harness::builder()
        .with_size(vec2(900.0, 260.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui(move |ui| {
            if !drawn.get() {
                return;
            }
            crate::editor::mixer::show(
                ui,
                &fixture.view,
                &levels,
                None,
                &fixture.clock,
                on.get(),
                &mut |intent| match intent {
                    Intent::Job(Job::Levels(_)) => log.borrow_mut().push(Sent::Levels),
                    Intent::PreviewLevels(levels) => log.borrow_mut().push(Sent::Preview(levels)),
                    _ => {}
                },
            );
        });
    h.step();
    MixerRig {
        h,
        sent,
        shown,
        ready,
    }
}

#[test]
fn a_level_turned_away_and_back_is_heard_where_it_ends() {
    // D-200, D-77: 60 % down a notch and up again commits nothing, so the last level
    // heard must be 60 %, not the 59 % from the middle of the turn.
    let MixerRig { mut h, sent, .. } = mixer_rig();
    let master = h.get_by_label("Master volume").rect().center();
    wheel(&mut h, master, -1.0, Modifiers::NONE);
    wheel(&mut h, master, 1.0, Modifiers::NONE);
    h.run_steps(40);
    let sent = sent.borrow();
    assert!(
        !sent.iter().any(|s| matches!(s, Sent::Levels)),
        "nothing to commit: {sent:?}"
    );
    let Some(Sent::Preview(last)) = sent.last() else {
        panic!("a preview: {sent:?}")
    };
    assert!((last.master - 0.6).abs() < 1e-6, "{last:?}");
}

#[test]
fn a_turn_whose_fader_goes_away_is_dropped_not_committed_later() {
    // D-200: the Mixer closed mid-turn. Drawn again a second later, it must not send
    // the old turn as a surprise edit.
    let MixerRig {
        mut h, sent, shown, ..
    } = mixer_rig();
    let master = h.get_by_label("Master volume").rect().center();
    wheel(&mut h, master, -1.0, Modifiers::NONE);
    shown.set(false);
    h.run_steps(60);
    shown.set(true);
    h.run_steps(40);
    let sent = sent.borrow();
    assert!(
        !sent.iter().any(|s| matches!(s, Sent::Levels)),
        "no stale commit: {sent:?}"
    );
}

#[test]
fn a_sideways_pan_over_a_fader_still_scrolls_the_mixer() {
    // D-200: the fader takes only up and down (and Shift+wheel); a touchpad's sideways
    // pan still moves the strips.
    let MixerRig { mut h, .. } = mixer_rig();
    let master = h.get_by_label("Master volume").rect().center();
    h.hover_at(master);
    h.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(-40.0, 0.0),
        modifiers: Modifiers::NONE,
    });
    h.run_steps(30);
    let moved = h.get_by_label("Master volume").rect().center();
    assert!(moved.x < master.x - 1.0, "{master:?} → {moved:?}");
}

#[test]
fn a_fader_leaves_the_wheel_alone_while_the_app_is_busy() {
    // Nothing would commit, so the fader neither moves nor holds the dock still.
    let MixerRig {
        mut h, sent, ready, ..
    } = mixer_rig();
    ready.set(false);
    let master = h.get_by_label("Master volume").rect().center();
    wheel(&mut h, master, -1.0, Modifiers::SHIFT);
    h.run_steps(30);
    assert_ne!(
        h.get_by_label("Master volume").rect().center(),
        master,
        "Shift+wheel scrolls the dock"
    );
    assert!(sent.borrow().is_empty());
}

#[test]
fn a_listening_turn_flushes_when_the_mixer_closes_mid_turn() {
    // D-77, D-200: closing the Mixer (or opening Export) within 0.4 s of wheeling a
    // listening fader commits the previewed level when ready, or restores the saved
    // preview level when busy, so audio never drifts from settings.
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
    };
    let run = |busy_on_close: bool| -> Vec<(bool, f32)> {
        let fixture = Fixture::new(40);
        let levels = hs_session::Levels {
            master: 0.6,
            ..Default::default()
        };
        let sent = Rc::new(RefCell::new(Vec::new()));
        let shown = Rc::new(Cell::new(true));
        let ready = Rc::new(Cell::new(true));
        let (log, drawn, on) = (sent.clone(), shown.clone(), ready.clone());
        let mut h = Harness::builder()
            .with_size(vec2(900.0, 260.0))
            .with_step_dt(1.0 / 60.0)
            .build_ui(move |ui| {
                let mut record = |intent| match intent {
                    Intent::Job(Job::Levels(l)) => log.borrow_mut().push((true, l.master)),
                    Intent::PreviewLevels(l) => log.borrow_mut().push((false, l.master)),
                    _ => {}
                };
                if drawn.get() {
                    crate::editor::mixer::show(
                        ui,
                        &fixture.view,
                        &levels,
                        None,
                        &fixture.clock,
                        on.get(),
                        &mut record,
                    );
                }
                crate::editor::flush_listening(ui.ctx(), &levels, on.get(), &mut record);
            });
        h.step();
        let master = h.get_by_label("Master volume").rect().center();
        wheel(&mut h, master, -1.0, Modifiers::NONE);
        if busy_on_close {
            ready.set(false);
        }
        shown.set(false);
        h.run_steps(5);
        // Reopening later must not commit anything stale.
        shown.set(true);
        ready.set(true);
        h.run_steps(40);
        sent.borrow().clone()
    };

    let committed = run(false);
    let commits: Vec<f32> = committed
        .iter()
        .filter_map(|&(is_commit, v)| is_commit.then_some(v))
        .collect();
    assert_eq!(commits.len(), 1, "one commit on close: {committed:?}");
    assert!((commits[0] - 0.59).abs() < 1e-6, "{commits:?}");

    let busy = run(true);
    assert!(
        !busy.iter().any(|&(is_commit, _)| is_commit),
        "nothing commits while busy: {busy:?}"
    );
    let last_preview = busy
        .iter()
        .rev()
        .find_map(|&(is_commit, v)| (!is_commit).then_some(v))
        .expect("a preview");
    assert!((last_preview - 0.6).abs() < 1e-6, "{busy:?}");
}

/// D-205: a channel strip's readout takes a typed value as one channel edit.
#[test]
fn a_mixer_strip_takes_a_typed_volume() {
    let fixture = Fixture::new(2);
    let levels = hs_session::Levels::default();
    let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let log = sent.clone();
    let mut h = Harness::builder()
        .with_size(vec2(900.0, 260.0))
        .build_ui(move |ui| {
            crate::editor::mixer::show(
                ui,
                &fixture.view,
                &levels,
                None,
                &fixture.clock,
                true,
                &mut |intent| {
                    if let Intent::Job(Job::Edit(edit)) = intent {
                        log.borrow_mut().push(edit);
                    }
                },
            );
        });
    h.step();
    let value = h.get_by_label("Track 1 volume value").rect().center();
    h.hover_at(value);
    for pressed in [true, false] {
        h.event(Event::PointerButton {
            pos: value,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    }
    h.run_steps(3);
    h.event(Event::Text("42".into()));
    h.step();
    h.key_press(Key::Enter);
    h.run_steps(3);
    let sent = sent.borrow();
    assert_eq!(sent.len(), 1, "one undo step: {sent:?}");
    let Edit::SetChannel { id, props } = &sent[0] else {
        panic!("a channel edit: {sent:?}")
    };
    assert_eq!(*id, fixture_channel(0));
    assert!((props.volume - 0.42).abs() < 1e-6, "{}", props.volume);
}

/// D-205: Shift+drag turns a mixer fader finely from where it stands, and letting go of
/// Shift before the button doesn't make it jump to the pointer.
#[test]
fn shift_drag_moves_a_mixer_fader_finely() {
    let fixture = Fixture::new(1);
    let levels = hs_session::Levels {
        master: 0.6,
        ..Default::default()
    };
    let sent = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let log = sent.clone();
    let mut h = Harness::builder()
        .with_size(vec2(900.0, 260.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui(move |ui| {
            crate::editor::mixer::show(
                ui,
                &fixture.view,
                &levels,
                None,
                &fixture.clock,
                true,
                &mut |intent| {
                    if let Intent::Job(Job::Levels(levels)) = intent {
                        log.borrow_mut().push(levels.master);
                    }
                },
            );
        });
    h.step();
    let rect = h.get_by_label("Master volume").rect();
    let from = pos2(rect.center().x, rect.top() + rect.height() * 0.8);
    let button = |h: &Harness<'_, ()>, pos, pressed, modifiers| {
        h.event_modifiers(
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers,
            },
            modifiers,
        );
    };
    h.hover_at(from);
    h.step();
    button(&h, from, true, Modifiers::SHIFT);
    h.step();
    let to = from - vec2(0.0, 20.0);
    for y in [10.0, 20.0] {
        h.event_modifiers(Event::PointerMoved(from - vec2(0.0, y)), Modifiers::SHIFT);
        h.step();
    }
    // Shift goes first, then the button.
    h.event(Event::PointerMoved(to));
    h.run_steps(2);
    button(&h, to, false, Modifiers::NONE);
    h.run_steps(2);
    let fine = 0.6 + 20.0 * 0.25 / (rect.height() - 16.0);
    let sent = sent.borrow();
    assert_eq!(sent.len(), 1, "one level change: {sent:?}");
    assert!(
        (sent[0] - fine).abs() < 0.0101,
        "{} is not near {fine}",
        sent[0]
    );
}
