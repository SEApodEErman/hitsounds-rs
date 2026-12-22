//! Sample shaping in Channel settings (D-203).

use super::{Fixture, Workspace, click, harness, languages::check_workspace, workspace_at};
use crate::{app::Intent, theme, worker::Job};
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Rect, pos2, vec2};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use hs_core::{Channel, Edit};
use osu_format::{Hitsound, SampleSet};
use std::sync::Arc;

/// The right dock on one sample channel, with what the worker would read of its file
/// (D-203). Edits are applied, as the worker would.
struct ShapeDock {
    inspector: crate::editor::inspector::Inspector,
    fixture: Fixture,
    intents: Vec<Intent>,
}

/// A 100 ms file: quiet for 8 ms, then a 0.5 hit that dies away, so the impact is
/// late (> 5 ms) until the start is trimmed.
fn shape_wave() -> hs_session::SampleWave {
    let peaks = (0..hs_session::wave::WAVE_BUCKETS)
        .map(|i| {
            let ms = i as f32 * 100.0 / hs_session::wave::WAVE_BUCKETS as f32;
            let amp = if ms < 8.0 {
                0.02
            } else {
                0.5 * (1.0 - (ms - 8.0) / 92.0)
            };
            (-amp, amp)
        })
        .collect();
    hs_session::SampleWave {
        peaks,
        raw_peak: 0.5,
        raw_stats: Default::default(),
        duration_ms: 100.0,
        sample_rate: 44_100,
    }
}

fn shape_dock(sample: hs_core::SampleSource, fx: hs_core::SampleFx) -> Harness<'static, ShapeDock> {
    let mut fixture = Fixture::new(0);
    let mut kick = Channel::new(0, "Kick", SampleSet::Drum, Hitsound::Normal);
    kick.sample = sample;
    kick.sample_fx = fx;
    fixture.view.project.add_channel(kick);
    let id = fixture.view.project.channels[0].id;
    fixture.timeline.channel = Some(id);
    fixture.view.samples.insert(
        id,
        crate::worker::SampleShape {
            wave: Arc::new(shape_wave()),
            stats: Some(hs_session::ProcessStats {
                pre_clip_peak: 0.5 * fx.gain,
                clipped: 0.5 * fx.gain > 1.0,
                peak_ms: 8.0,
                duration_ms: 100.0,
            }),
            fx_file_cost: (!fx.is_default()).then_some((3, 2)),
        },
    );
    let dock = ShapeDock {
        inspector: Default::default(),
        fixture,
        intents: Vec::new(),
    };
    let mut initialized = false;
    let mut h = Harness::builder()
        .with_size(vec2(360.0, 1100.0))
        .build_ui_state(
            move |ui, d: &mut ShapeDock| {
                if !initialized {
                    theme::install(ui.ctx());
                    initialized = true;
                    return;
                }
                let mut intents = Vec::new();
                d.inspector.show(
                    ui,
                    &d.fixture.view,
                    &Arc::default(),
                    &mut d.fixture.timeline,
                    &d.fixture.clock,
                    true,
                    &mut |i| intents.push(i),
                );
                for intent in &intents {
                    if let Intent::Job(Job::Edit(edit)) = intent {
                        d.fixture.apply(edit);
                    }
                }
                d.intents.extend(intents);
            },
            dock,
        );
    h.run_steps(3);
    h
}

/// The shaping each `SetChannel` sent, in order: one entry is one undo step.
fn shapings(h: &Harness<'_, ShapeDock>) -> Vec<hs_core::SampleFx> {
    h.state()
        .intents
        .iter()
        .filter_map(|i| match i {
            Intent::Job(Job::Edit(Edit::SetChannel { props, .. })) => Some(props.sample_fx),
            _ => None,
        })
        .collect()
}

#[test]
fn typing_gain_is_one_undo_step_on_enter() {
    let mut h = shape_dock(
        hs_core::SampleSource::File {
            path: "samples/kick.wav".into(),
        },
        hs_core::SampleFx {
            gain: 1.5,
            ..Default::default()
        },
    );
    h.get_all_by_role(egui::accesskit::Role::SpinButton)
        .find(|node| node.accesskit_node().value().as_deref() == Some("150%"))
        .expect("gain value")
        .click();
    h.run_steps(2);
    for digit in ["2", "3", "5"] {
        h.event(Event::Text(digit.into()));
        h.step();
        assert!(shapings(&h).is_empty());
    }
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(shapings(&h).len(), 1);
    assert_eq!(shapings(&h)[0].gain, 2.35);
}

#[test]
fn rack_skin_sample_resets_file_specific_shaping() {
    let mut fixture = Fixture::new(1);
    let channel = &mut fixture.view.project.channels[0];
    channel.sample = hs_core::SampleSource::File {
        path: "samples/kick.wav".into(),
    };
    channel.sample_fx = hs_core::SampleFx {
        gain: 1.5,
        speed: 0.8,
        start_ms: 5,
        end_ms: Some(50),
        fade_out_ms: 10,
        anti_click_in: true,
        ..Default::default()
    };
    let mut h = harness(fixture);
    let name = h.get_by_label("Track 1").rect().center();
    click(&mut h, name, PointerButton::Secondary, Modifiers::NONE);
    h.run_steps(2);
    h.get_by_label("Use the skin's sample").click();
    h.run_steps(2);
    let channel = &h.state().view.project.channels[0];
    assert_eq!(channel.sample, hs_core::SampleSource::SkinDefault);
    assert_eq!(
        channel.sample_fx,
        hs_core::SampleFx {
            gain: 1.5,
            speed: 0.8,
            ..Default::default()
        }
    );
}

/// D-203: Channel settings shows a file's waveform with its RC badges; Normalize fits
/// the peak to 0 dB, Soft clip and Reset each send one edit, and a click plays the
/// shaped channel.
#[test]
fn sample_shaping_controls_send_one_edit_each() {
    let file = hs_core::SampleSource::File {
        path: "samples/kick.wav".into(),
    };
    let mut h = shape_dock(file, hs_core::SampleFx::default());
    let _ = h.get_by_label("Late peak (> 5 ms)");
    assert!(h.query_by_label("< 25 ms").is_none());
    assert!(
        h.query_by_label_contains("Reset").is_none(),
        "nothing to reset"
    );
    assert!(
        h.query_by_label("2 ms fade-in").is_none(),
        "Trim & speed starts closed"
    );

    h.get_by_label("Shaped sample").click();
    h.run_steps(2);
    assert!(
        h.state()
            .intents
            .iter()
            .any(|i| matches!(i, Intent::Job(Job::AuditionChannel(_))))
    );

    h.get_by_label_contains("Normalize").click();
    h.run_steps(3);
    assert_eq!(shapings(&h).last().map(|fx| fx.gain), Some(2.0));
    h.get_by_label("Soft clip").click();
    h.run_steps(3);
    let fx = *shapings(&h).last().unwrap();
    assert!(fx.soft_clip && fx.gain == 2.0, "{fx:?}");
    assert_eq!(shapings(&h).len(), 2);

    // Now shaped: Reset puts it back in one step.
    h.run_steps(40);
    h.get_by_label_contains("Reset").click();
    h.run_steps(3);
    assert_eq!(shapings(&h).len(), 3);
    assert!(shapings(&h).last().unwrap().is_default());
}

/// D-203, D-47: dragging the waveform's end curtain sends one edit on release, and
/// opens *Trim & speed*.
#[test]
fn dragging_the_end_curtain_is_one_undo_step() {
    let file = hs_core::SampleSource::File {
        path: "samples/kick.wav".into(),
    };
    let mut h = shape_dock(file, hs_core::SampleFx::default());
    let wave = h.get_by_label("Shaped sample").rect();
    let from = h.get_by_label("Trim end").rect().center();
    let to = pos2(wave.left() + wave.width() * 0.5, from.y);
    let press = |h: &mut Harness<'_, ShapeDock>, pos, pressed| {
        h.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        });
    };
    h.hover_at(from);
    press(&mut h, from, true);
    h.step();
    for k in 1..=4 {
        h.hover_at(from.lerp(to, k as f32 / 4.0));
        h.step();
    }
    assert!(shapings(&h).is_empty(), "nothing is sent while dragging");
    press(&mut h, to, false);
    h.run_steps(3);
    let sent = shapings(&h);
    assert_eq!(sent.len(), 1, "{sent:?}");
    let end = sent[0].end_ms.expect("the end moved");
    assert!((48..=52).contains(&end), "{end}");
    let _ = h.get_by_label("2 ms fade-in");
}

/// D-203, D-188: a shaped sample says what it costs and that it is rendered.
#[test]
fn a_shaped_sample_shows_its_cost() {
    let file = hs_core::SampleSource::File {
        path: "samples/kick.wav".into(),
    };
    let fx = hs_core::SampleFx {
        gain: 3.0,
        speed: 1.25,
        ..hs_core::SampleFx::default()
    };
    let mut h = shape_dock(file, fx);
    h.state_mut().fixture.view.project.export.single_format =
        hs_core::project::SampleFormat::Source;
    h.run_steps(3);
    let _ = h.get_by_label("+1 custom index (2 → 3)");
    let _ = h.get_by_label_contains("export renders this sample");
    // A changed speed opens Trim & speed, and varispeed shows the pitch it moves.
    let _ = h.get_by_label("2 ms fade-in");
    let _ = h.get_by_label_contains("+3.9 st");
    // The pill names how far it clips.
    let _ = h.get_by_label_contains("Shaped sample");
}

/// D-203: a skin-default channel has nothing to shape and says so.
#[test]
fn a_skin_sample_has_no_shaping() {
    let h = shape_dock(
        hs_core::SampleSource::SkinDefault,
        hs_core::SampleFx::default(),
    );
    let _ = h.get_by_label("Gain, trim and speed work on custom sample files.");
    assert!(h.query_by_label("Shaped sample").is_none());
    assert!(h.query_by_label_contains("Normalize").is_none());
}

/// D-203: the estimate the waveform shows while dragging is what the export measures
/// for the same trim: trimming the quiet start makes the impact early.
#[test]
fn trimming_the_start_clears_the_late_peak_badge() {
    let file = hs_core::SampleSource::File {
        path: "samples/kick.wav".into(),
    };
    let fx = hs_core::SampleFx {
        start_ms: 7,
        ..hs_core::SampleFx::default()
    };
    let mut h = shape_dock(file, fx);
    // The worker's stats are for the untrimmed file; make them match the trim.
    let id = h.state().fixture.view.project.channels[0].id;
    if let Some(shape) = h.state_mut().fixture.view.samples.get_mut(&id) {
        shape.stats = None;
    }
    h.run_steps(3);
    assert!(h.query_by_label("Late peak (> 5 ms)").is_none());
}

/// localization.md §15.3: the Sample section's shaping fits the Channel panel in every
/// language at both window sizes (D-203).
#[test]
fn sample_shaping_fits_in_every_language() {
    use crate::editor::Panel;
    use crate::layout_check;
    layout_check::every_locale(|locale, size| {
        let mut problems = layout_check::Problems::new("Sample shaping", locale, size);
        let mut fixture = Fixture::new(1);
        let fx = hs_core::SampleFx {
            gain: 3.0,
            speed: 1.25,
            fade_out_ms: 20,
            ..hs_core::SampleFx::default()
        };
        let channel = &mut fixture.view.project.channels[0];
        channel.sample = hs_core::SampleSource::File {
            path: "samples/kick.wav".into(),
        };
        channel.sample_fx = fx;
        let id = channel.id;
        fixture.view.samples.insert(
            id,
            crate::worker::SampleShape {
                wave: Arc::new(shape_wave()),
                stats: Some(hs_session::ProcessStats {
                    pre_clip_peak: 1.5,
                    clipped: true,
                    peak_ms: 8.0,
                    duration_ms: 20.0,
                }),
                fx_file_cost: Some((3, 2)),
            },
        );
        let mut editor = crate::editor::Editor::new(None);
        editor.timeline.channel = Some(id);
        editor.set_panel(Panel::Channel, true);
        let mut h = workspace_at(fixture, editor, size, true);
        h.run_steps(6);
        check_workspace(&mut problems, &h);
        for key in [
            "channel-fx-late-peak",
            "channel-fx-short",
            "channel-fx-trim-speed",
            "channel-fx-expand",
        ] {
            let text = crate::i18n::t(key);
            if h.query_by_label_contains(&text).is_none() {
                problems.fail(format_args!("{key} ({text:?}) is not drawn"));
            }
        }
        problems.into_report()
    });
}

/// D-203: Expand opens a wider window with the same waveform and handles, whose
/// edits go to the channel like the inline ones.
#[test]
fn the_expanded_waveform_edits_the_same_channel() {
    let file = hs_core::SampleSource::File {
        path: "samples/kick.wav".into(),
    };
    let mut h = shape_dock(file, hs_core::SampleFx::default());
    h.get_by_label("Open a wider waveform").click();
    h.run_steps(4);
    let waves: Vec<Rect> = h
        .query_all_by_label("Shaped sample")
        .map(|n| n.rect())
        .collect();
    assert_eq!(waves.len(), 2, "the window shows the waveform too");
    let wide = waves
        .iter()
        .copied()
        .max_by(|a, b| a.height().total_cmp(&b.height()))
        .unwrap();
    assert!(wide.height() > 100.0, "{wide:?}");
    // The window's own Normalize is the second one.
    h.query_all_by_label_contains("Normalize")
        .last()
        .unwrap()
        .click();
    h.run_steps(3);
    assert_eq!(shapings(&h).last().map(|fx| fx.gain), Some(2.0));
}

fn window_width(h: &Harness<'_, ShapeDock>) -> f32 {
    h.query_all_by_label("Shaped sample")
        .map(|n| n.rect())
        .max_by(|a, b| a.height().total_cmp(&b.height()))
        .unwrap()
        .width()
}

/// D-203: the wider waveform window keeps its size however long it is open, and Escape
/// closes it before anything else.
#[test]
fn the_expanded_waveform_keeps_its_size() {
    let file = hs_core::SampleSource::File {
        path: "samples/kick.wav".into(),
    };
    let fx = hs_core::SampleFx {
        gain: 2.5,
        ..Default::default()
    };
    let mut h = shape_dock(file, fx);
    h.set_size(vec2(1400.0, 1100.0));
    h.run_steps(3);
    h.get_by_label("Open a wider waveform").click();
    h.run_steps(6);
    let before = window_width(&h);
    h.run_steps(120);
    assert!(
        (window_width(&h) - before).abs() < 1.0,
        "{before} grew to {}",
        window_width(&h)
    );
}

#[test]
fn escape_closes_the_expanded_waveform_first() {
    use crate::editor::Panel;
    let mut h = shaped_workspace(2.5);
    h.get_by_label("Open a wider waveform").click();
    h.run_steps(6);
    assert_eq!(h.query_all_by_label("Shaped sample").count(), 2);
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert_eq!(h.query_all_by_label("Shaped sample").count(), 1);
    assert!(h.state().editor.panel_open(Panel::Channel));
}

/// The workspace with the Channel panel open on a file at `gain`.
fn shaped_workspace(gain: f32) -> Harness<'static, Workspace> {
    use crate::editor::Panel;
    let mut fixture = Fixture::new(1);
    let channel = &mut fixture.view.project.channels[0];
    channel.sample = hs_core::SampleSource::File {
        path: "samples/kick.wav".into(),
    };
    channel.sample_fx.gain = gain;
    let id = channel.id;
    fixture.view.samples.insert(
        id,
        crate::worker::SampleShape {
            wave: Arc::new(shape_wave()),
            stats: None,
            fx_file_cost: None,
        },
    );
    let mut editor = crate::editor::Editor::new(None);
    editor.timeline.channel = Some(id);
    editor.set_panel(Panel::Channel, true);
    let mut h = workspace_at(fixture, editor, vec2(1500.0, 880.0), true);
    h.run_steps(6);
    h
}

/// D-203: a first shaping, which brings Reset, doesn't widen the Channel panel, so
/// Normalize stays under the pointer.
#[test]
fn shaping_a_sample_does_not_widen_the_channel_panel() {
    let mut h = shaped_workspace(1.0);
    let normalize = |h: &Harness<'_, Workspace>| h.get_by_label_contains("Normalize").rect();
    let before = normalize(&h);
    assert!(h.query_by_label_contains("Reset").is_none());
    for gain in [4.0, 2.35, 0.1] {
        let view = Arc::get_mut(h.state_mut().state.active.as_mut().unwrap()).unwrap();
        view.project.channels[0].sample_fx.gain = gain;
        h.run_steps(60);
        assert!(h.query_by_label_contains("Reset").is_some());
        assert_eq!(normalize(&h).left(), before.left(), "at gain {gain}");
    }
}
