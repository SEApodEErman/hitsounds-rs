//! Placing, selecting, moving, copying and deleting hits, and drags that scroll at an edge.

use super::{Fixture, click, drag, harness};
use crate::editor::{
    render_data::Layer,
    ruler::BeatGrid,
    timeline::{Timeline, Tool},
};
use crate::{
    app::Intent,
    theme,
    worker::{Job, Snapshot},
};
use eframe::egui::{self, Context, Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use hs_core::{Edit, History, Target};
use std::sync::Arc;

#[test]
fn workspace_survives_tiny_frames_during_refresh_and_restore() {
    for reduced in [false, true] {
        let fixture = Fixture::new(2).diff();
        let channel = fixture.view.project.channels[0].id;
        let mut editor = crate::editor::Editor::new(None);
        editor.mixer_open = true;
        editor.layer_changed(true);
        editor.select_channel(channel);
        editor.timeline.selection.insert((channel, 500));
        let state = Snapshot {
            settings: Default::default(),
            skin_ready: false,
            model_ready: false,
            made_model: None,
            runtime_ready: false,
            recent_exists: Vec::new(),
            songs_dir: None,
            songs_detected: false,
            projects_ready: false,
            warning: None,
            active: Some(Arc::new(fixture.view)),
            library: None,
            library_status: Vec::new(),
            soundfonts: Arc::default(),
            templates: Arc::default(),
        };
        let view = state.active.as_ref().unwrap();
        let project_before = view.project.clone();
        let ctx = Context::default();
        theme::install(&ctx);
        let mut intents = Vec::new();
        for (i, size) in [
            vec2(theme::INITIAL_WIDTH, theme::INITIAL_HEIGHT),
            // The reported panic had a 43.640625 px upper bound (30% of this width).
            vec2(145.46875, 32.0),
            vec2(0.0, 0.0),
            vec2(1.0, 1.0),
            vec2(733.0, theme::MIN_HEIGHT),
            vec2(theme::MIN_WIDTH, theme::MIN_HEIGHT),
            vec2(theme::INITIAL_WIDTH, theme::INITIAL_HEIGHT),
        ]
        .into_iter()
        .enumerate()
        {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                time: Some(i as f64 / 60.0),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                editor.show(
                    ctx,
                    &state,
                    view,
                    &fixture.clock,
                    !(1..=3).contains(&i), // The session worker is refreshing while tiny.
                    reduced,
                    false,
                    &mut |intent| intents.push(intent),
                );
            });
        }
        assert!(intents.is_empty(), "resizing must not edit the project");
        assert_eq!(view.project, project_before);
        assert!(editor.browser_open && editor.inspector_open && editor.mixer_open);
        assert!(editor.inspector.tab == crate::editor::Tab::Review);
        assert_eq!(editor.timeline.channel, Some(channel));
        assert!(editor.timeline.selection.contains(&(channel, 500)));
    }
}

/// D-178: a dropped hit is dimmed over its whole pad, at any zoom, and a mixed hit's
/// cap runs along the pad's top in the colour of the channel it rides in.
#[test]
fn shared_hit_marks_cover_the_pad_as_drawn() {
    let mut fixture = Fixture::new(2);
    let ids: Vec<_> = fixture.view.project.channels.iter().map(|c| c.id).collect();
    fixture.view.project.channels[0].color = "#3060c0".into();
    fixture
        .view
        .layer
        .stacked
        .insert((ids[1], 500), (hs_core::Stacked::Drop, ids[0]));
    fixture
        .view
        .layer
        .stacked
        .insert((ids[1], 1125), (hs_core::Stacked::Mix, ids[0]));
    let mut h = harness(fixture);
    h.step();
    let rects = |h: &Harness<'_, Fixture>, color: egui::Color32| -> Vec<Rect> {
        h.output()
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Rect(r) if r.fill == color => Some(r.rect),
                _ => None,
            })
            .collect()
    };
    let veil = theme::BASE.gamma_multiply(0.6);
    let cap = theme::channel_color("#3060c0");
    for scale in [0.5, 0.08] {
        h.state_mut().timeline.viewport.scale = scale;
        h.step();
        h.step();
        let pad = h.state().timeline.pad_width(&h.state().view, 500.0);
        let veils = rects(&h, veil);
        let x = h.state().x(500.0);
        let dropped = veils
            .iter()
            .find(|r| (r.center().x - x).abs() < 0.5)
            .expect("the dropped hit is veiled");
        let want = pad.unwrap_or(crate::editor::timeline::paint_timeline::MARK_WIDTH);
        assert!(
            (dropped.width() - want).abs() < 0.5,
            "the veil is the pad's width at scale {scale}: {} vs {want}",
            dropped.width()
        );
        let mixed = rects(&h, cap);
        let x = h.state().x(1125.0);
        let row = h.state().geometry().row(1, 0.0);
        assert!(
            mixed
                .iter()
                .any(|r| (r.center().x - x).abs() < 0.5 && r.top() < row.center().y),
            "the mixed hit has a cap on its top half at scale {scale}"
        );
    }
}

#[test]
fn place_select_move_and_delete_through_timeline() {
    let mut h = harness(Fixture::new(2));
    let at = h.state().lane(0, 138.0);
    click(&mut h, at, PointerButton::Primary, Modifiers::NONE);
    assert!(h.state().view.layer.contains(&(1, 125)));
    let other = h.state().lane(1, 500.0);
    click(&mut h, other, PointerButton::Primary, Modifiers::CTRL);
    assert_eq!(h.state().timeline.selection.len(), 2);
    click(&mut h, other, PointerButton::Primary, Modifiers::CTRL);
    assert_eq!(h.state().timeline.selection.len(), 1);
    let existing = h.state().lane(0, 500.0);
    let destination = h.state().lane(1, 750.0);
    drag(&mut h, existing, destination);
    assert!(!h.state().view.layer.contains(&(1, 500)));
    assert!(h.state().view.layer.contains(&(2, 750)));
    let start = h.state().lane(0, 40.0);
    let end = h.state().lane(1, 1185.0);
    drag(&mut h, start, end);
    assert_eq!(h.state().timeline.selection.len(), 5);
    h.key_press(Key::Escape);
    h.step();
    assert!(h.state().timeline.selection.is_empty());
    click(
        &mut h,
        destination,
        PointerButton::Secondary,
        Modifiers::NONE,
    );
    assert!(!h.state().view.layer.contains(&(2, 750)));
    h.state_mut().clock.position_ms = 1500.0;
    h.key_press(Key::Enter);
    h.step();
    let channel = h.state().timeline.channel.expect("an active channel");
    assert!(h.state().view.layer.contains(&(channel, 1500)));
    h.key_press_modifiers(Modifiers::CTRL, Key::A);
    h.step();
    assert_eq!(h.state().timeline.selection.len(), 5);
    h.key_press(Key::Delete);
    h.step();
    assert!(h.state().view.project.base_events().next().is_none());
}

#[test]
fn paste_replaces_the_span_at_the_playhead_as_one_undo_step() {
    let mut h = harness(Fixture::new(2));
    // Track 1 has 500 and 1000, Track 2 has 500 and 1125.
    h.state_mut().apply(&Edit::AddEvents {
        diff: None,
        events: vec![(1, 4250), (1, 4700), (2, 4250)],
    });
    h.state_mut().timeline.selection = [(1, 500), (1, 1000)].into();
    h.event(Event::Copy);
    h.step();
    assert_eq!(h.state().timeline.clipboard_len(), 2);
    // Copying edits nothing.
    assert!(h.state().edits.is_empty());

    let before = h.state().view.project.clone();
    // Off the grid: the paste lands on the snapped playhead, as Enter does.
    h.state_mut().clock.position_ms = 4003.0;
    h.state_mut().timeline.selection.clear();
    h.event(Event::Paste("anything".into()));
    h.step();
    let lanes = &h.state().view.layer.lanes;
    // 4250 sat inside the pasted span on a pasted channel, so it is replaced; 4700 is
    // past the span's end and stays.
    assert_eq!(lanes[0].hits, [500, 1000, 4000, 4500, 4700]);
    // Track 2 holds nothing in the clipboard, so its hits stay.
    assert_eq!(lanes[1].hits, [500, 1125, 4250]);
    assert_eq!(h.state().timeline.selection, [(1, 4000), (1, 4500)].into());
    assert_eq!(h.state().edits.len(), 1, "a paste is one undo step");

    // Applying the emitted edit and undoing restores exactly what was there.
    let mut history = History::default();
    let mut project = before.clone();
    history.record(project.clone());
    project.apply(&h.state().edits[0]).unwrap();
    assert_eq!(project, h.state().view.project);
    assert!(history.undo(&mut project));
    assert_eq!(project, before);

    // The pasted hits are selected, so a drag moves the whole paste.
    let from = h.state().lane(0, 4000.0);
    let to = h.state().lane(0, 4250.0);
    drag(&mut h, from, to);
    assert_eq!(
        h.state().view.layer.lanes[0].hits,
        [500, 1000, 4250, 4700, 4750]
    );
}

#[test]
fn cut_and_paste_through_the_menu_acts_and_into_a_difficulty() {
    let mut h = harness(Fixture::new(1).diff());
    let base = h.state().view.project.base_events().collect::<Vec<_>>();
    h.state_mut().timeline.selection = [(1, 750)].into();
    {
        let state = h.state_mut();
        let mut intents = Vec::new();
        state
            .timeline
            .cut_selection(&state.view, &mut |intent| intents.push(intent));
        for intent in intents {
            if let Intent::Job(Job::Edit(edit)) = intent {
                state.apply(&edit);
            }
        }
    }
    assert!(!h.state().view.layer.contains(&(1, 750)));
    assert_eq!(h.state().timeline.clipboard_len(), 1);
    h.state_mut().clock.position_ms = 2000.0;
    h.event(Event::Paste(String::new()));
    h.step();
    assert!(h.state().view.layer.contains(&(1, 2000)));
    // In a difficulty a paste is overrides; the base layer is untouched (D-17).
    assert_eq!(
        h.state().view.project.base_events().collect::<Vec<_>>(),
        base
    );
}

#[test]
fn objects_ticks_and_difficulty_removal_stay_separate_from_base() {
    let mut h = harness(Fixture::new(1).diff());
    let p = pos2(h.state().x(750.0), h.state().geometry().objects.center().y);
    click(&mut h, p, PointerButton::Primary, Modifiers::NONE);
    assert_eq!(h.state().timeline.object, Some(Target::Tick(0)));
    assert_eq!(h.state().clock.position_ms, 750.0);
    let edge = pos2(h.state().x(1500.0), h.state().geometry().objects.center().y);
    click(&mut h, edge, PointerButton::Primary, Modifiers::NONE);
    assert_eq!(h.state().timeline.object, Some(Target::Edge(2)));
    assert_eq!(h.state().view.layer.issues.len(), 2);
    let hit = h.state().lane(0, 500.0);
    click(&mut h, hit, PointerButton::Secondary, Modifiers::NONE);
    assert_eq!(h.state().view.layer.lanes[0].removed, [500]);
    assert!(h.state().view.project.channels[0].events.contains(&500));
}

#[test]
fn paint_tool_fills_every_snap_step_of_one_channel() {
    let mut h = harness(Fixture::new(2));
    h.state_mut().timeline.tool = Tool::Paint;
    let from = h.state().lane(1, 2000.0);
    // The stroke wanders onto the other row; a paint stroke stays on the row it began on.
    let to = h.state().lane(0, 2500.0);
    drag(&mut h, from, to);
    let hits = &h.state().view.layer.lanes[1].hits;
    for time in [2000, 2125, 2250, 2375, 2500] {
        assert!(hits.contains(&time), "missing {time} in {hits:?}");
    }
    assert_eq!(h.state().view.layer.lanes[0].hits, [500, 1000]);
    // Painting over existing hits adds nothing twice.
    let again = h.state().lane(1, 2250.0);
    drag(&mut h, from, again);
    assert_eq!(h.state().view.layer.lanes[1].hits.len(), 7);
}

#[test]
fn delete_tool_deletes_the_hits_it_is_dragged_across() {
    let mut h = harness(Fixture::new(2));
    h.state_mut().timeline.tool = Tool::Delete;
    let from = h.state().lane(0, 400.0);
    let to = h.state().lane(0, 1100.0);
    drag(&mut h, from, to);
    assert!(h.state().view.layer.lanes[0].hits.is_empty());
    assert_eq!(h.state().view.layer.lanes[1].hits, [500, 1125]);
    // A click on empty space with the Delete tool places nothing.
    let empty = h.state().lane(1, 3000.0);
    click(&mut h, empty, PointerButton::Primary, Modifiers::NONE);
    assert_eq!(h.state().view.layer.lanes[1].hits, [500, 1125]);
}

#[test]
fn select_tool_never_places_and_a_click_clears_the_selection() {
    let mut h = harness(Fixture::new(2));
    h.state_mut().timeline.tool = Tool::Select;
    let start = h.state().lane(0, 300.0);
    let end = h.state().lane(1, 1300.0);
    drag(&mut h, start, end);
    assert_eq!(h.state().timeline.selection.len(), 4);
    let empty = h.state().lane(0, 3000.0);
    click(&mut h, empty, PointerButton::Primary, Modifiers::NONE);
    assert!(h.state().timeline.selection.is_empty());
    assert_eq!(h.state().view.layer.lanes[0].hits, [500, 1000]);
}

#[test]
fn step_pads_appear_only_when_a_step_is_wide_enough() {
    let mut h = harness(Fixture::new(1));
    let view = &h.state().view;
    // 120 BPM at 1/4 is 125 ms a step: 21 points at the default zoom.
    assert!(h.state().timeline.pad_width(view, 0.0).is_some());
    {
        let state = h.state_mut();
        state.timeline.fit(&state.view, 0.0, true);
    }
    h.step();
    assert!(h.state().timeline.pad_width(&h.state().view, 0.0).is_none());
}

#[test]
#[ignore = "run in release mode to measure the 144 Hz frame budget"]
fn fit_to_song_frame_budget() {
    let mut fixture = Fixture::new(30);
    for (row, channel) in fixture.view.project.channels.iter_mut().enumerate() {
        channel.events = (0..1440).map(|i| i * 125 + row as i32 * 3).collect();
    }
    fixture.view.layer = Layer::new(&fixture.view.project, None, BeatGrid::default(), None, None);
    fixture.clock.playing = true;
    // Fit to song draws every hit as a thin marker; the default zoom draws step pads (D-61).
    for fit in [true, false] {
        frame_budget(&mut fixture, fit);
    }
}

pub(super) fn frame_budget(fixture: &mut Fixture, fit: bool) {
    let channel = fixture.timeline.channel;
    fixture.timeline = Timeline::default();
    fixture.timeline.channel = channel;
    let ctx = Context::default();
    theme::install(&ctx);
    let mut samples = Vec::new();
    let size = vec2(1280.0, 720.0);
    for i in 0..300 {
        let start = std::time::Instant::now();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            time: Some(f64::from(i) / 144.0),
            ..Default::default()
        };
        fixture.clock.position_ms = 70_000.0 + f64::from(i) * 1000.0 / 144.0;
        let output = ctx.run(input, |ctx| {
            egui::CentralPanel::default()
                .show(ctx, |ui| {
                    if i == 1 && fit {
                        fixture.timeline.fit(&fixture.view, 0.0, true);
                    }
                    fixture.draw(ui);
                })
                .inner
        });
        let _ = std::hint::black_box(ctx.tessellate(output.shapes, output.pixels_per_point));
        if i >= 30 {
            samples.push(start.elapsed().as_secs_f64() * 1000.0);
        }
    }
    samples.sort_by(f64::total_cmp);
    let p95 = samples[samples.len() * 95 / 100];
    eprintln!(
        "180 s, 30 channels, 43,200 hits, 1280×720, {} and playing. CPU p50 {:.2} ms, p95 {p95:.2} ms",
        if fit { "fit" } else { "step pads" },
        samples[samples.len() / 2]
    );
    assert!(p95 < 1000.0 / 144.0, "CPU p95 exceeded the 144 Hz budget");
}

/// D-92: hiding the waveform shrinks its strip to the Song / Stem switch and gives the
/// room to the channel lanes; the Hit volume lane keeps its height.
#[test]
fn hiding_the_waveform_gives_its_room_to_the_lanes() {
    let mut h = harness(Fixture::new(4));
    let shown = h.state().geometry();
    h.state_mut().timeline.options.show_wave = false;
    h.step();
    let hidden = h.state().geometry();
    assert_eq!(hidden.wave.height(), theme::WAVE_HIDDEN_HEIGHT);
    assert_eq!(hidden.volume.height(), shown.volume.height());
    let gained = theme::WAVE_HEIGHT - theme::WAVE_HIDDEN_HEIGHT;
    assert_eq!(hidden.lanes.top(), shown.lanes.top() - gained);
}

/// D-155: a press on the empty-timeline card doesn't reach the timeline behind it, which
/// would clear the selection (Select tool) or start a marquee.
#[test]
fn empty_timeline_card_blocks_the_timeline_behind_it() {
    let mut h = harness(Fixture::new(0));
    h.step();
    h.run_steps(2);
    let button = h.get_by_label_contains("Add blank channel").rect();
    let title = h.get_by_label_contains("Start building hitsounds").rect();
    // Inside the card's bottom margin, under its buttons.
    let on_card = pos2(title.left() + 4.0, button.bottom() + 3.0);
    let lanes = h.state().geometry().lanes;
    let beside = pos2(lanes.left() + 30.0, lanes.bottom() - 30.0);
    h.state_mut().timeline.selection.insert((1, 500));
    click(&mut h, on_card, PointerButton::Primary, Modifiers::NONE);
    drag(&mut h, on_card, on_card + vec2(40.0, 0.0));
    assert_eq!(
        h.state().timeline.selection.len(),
        1,
        "the card took the press"
    );
    click(&mut h, beside, PointerButton::Primary, Modifiers::NONE);
    assert!(
        h.state().timeline.selection.is_empty(),
        "a press on bare lanes clears the selection, so the check above means something"
    );
}

/// D-155: an empty timeline offers its first steps as buttons.
#[test]
fn empty_timeline_offers_the_starter_kit() {
    let mut h = harness(Fixture::new(0));
    h.step();
    let _ = h.get_by_label_contains("Start building hitsounds");
    let _ = h.get_by_label_contains("Add blank channel");
    let _ = h.get_by_label_contains("Import hitsounds");
    let _ = h.get_by_label_contains("Import MIDI");
    h.get_by_label_contains("Add starter drum kit").click();
    h.run_steps(2);
    assert_eq!(h.state().starter_kits, 1);
}

/// A fixture whose first channel has a hit every half second, so a box or a move can
/// reach hits well outside the first view.
fn with_long_lane(channels: usize) -> Fixture {
    let mut fixture = Fixture::new(channels);
    fixture.view.project.channels[0].events = (1..200).map(|i| i * 500).collect();
    fixture.view.layer = Layer::new(&fixture.view.project, None, BeatGrid::default(), None, None);
    fixture.timeline.tool = Tool::Select;
    fixture
}

pub(super) fn press(h: &mut Harness<'_, Fixture>, at: Pos2) {
    h.hover_at(at);
    h.event(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: h.input().modifiers,
    });
    h.step();
}

pub(super) fn release(h: &mut Harness<'_, Fixture>, at: Pos2) {
    h.hover_at(at);
    h.event(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed: false,
        modifiers: h.input().modifiers,
    });
    h.step();
}

/// D-204: a box held past the right edge scrolls the view, keeps its first corner on
/// the beat it was pressed on, and selects the hits that scrolled out of view.
#[test]
fn a_box_held_at_the_right_edge_scrolls_and_keeps_its_song_time() {
    let mut h = harness(with_long_lane(2));
    let plot = h.state().geometry().plot;
    let first_right = h.state().timeline.viewport.time(plot, plot.right());
    let from = h.state().lane(0, 750.0);
    press(&mut h, from);
    let past = pos2(plot.right() + 40.0, from.y);
    h.hover_at(past);
    h.run_steps(30);
    let left = h.state().timeline.viewport.left;
    assert!(left > 500.0, "the view scrolled right: {left}");
    let marquee = h.state().timeline.marquee().expect("a box is drawn");
    assert!(
        (marquee.left() - h.state().x(750.0)).abs() < 0.5,
        "the box starts at 750 ms wherever the view is: {marquee:?}"
    );
    assert!(
        marquee.left() < plot.left(),
        "its start scrolled out of view"
    );
    let last_right = h.state().timeline.viewport.time(plot, plot.right());
    release(&mut h, past);
    let id = h.state().view.project.channels[0].id;
    let other = h.state().view.project.channels[1].id;
    let selection = &h.state().timeline.selection;
    assert!(!selection.contains(&(id, 500)), "before the press");
    assert!(selection.contains(&(id, 1000)), "scrolled out of view");
    let beyond = (last_right / 500.0).floor() as i32 * 500;
    assert!(f64::from(beyond) > first_right + 1000.0);
    assert!(selection.contains(&(id, beyond)), "past the first view");
    assert!(selection.iter().all(|&(channel, _)| channel != other));
}

/// D-204: dragged back past the left edge, the box keeps its corner and scrolls back.
#[test]
fn a_box_held_at_the_left_edge_scrolls_back() {
    let mut fixture = with_long_lane(2);
    fixture.timeline.viewport.left = 3000.0;
    let mut h = harness(fixture);
    let plot = h.state().geometry().plot;
    let start = h.state().timeline.viewport.time(plot, plot.center().x);
    let from = pos2(plot.center().x, h.state().lane(0, 0.0).y);
    press(&mut h, from);
    let past = pos2(plot.left() - 40.0, from.y);
    h.hover_at(past);
    h.run_steps(30);
    assert!(h.state().timeline.viewport.left < 3000.0, "scrolled left");
    let marquee = h.state().timeline.marquee().expect("a box is drawn");
    assert!((marquee.right() - h.state().x(start)).abs() < 0.5);
    let reached = h.state().timeline.viewport.time(plot, plot.left());
    release(&mut h, past);
    let id = h.state().view.project.channels[0].id;
    let selection = &h.state().timeline.selection;
    let earliest = selection.iter().map(|&(_, time)| time).min().unwrap();
    let latest = selection.iter().map(|&(_, time)| time).max().unwrap();
    assert!(f64::from(earliest) >= reached && f64::from(earliest) < reached + 500.0);
    assert!(f64::from(latest) <= start && f64::from(latest) > start - 500.0);
    assert!(selection.contains(&(id, earliest)));
}

/// D-204: a move held past the edge carries the hits along as the view scrolls.
#[test]
fn a_move_held_at_the_edge_carries_the_hits_across_the_scrolled_span() {
    let mut h = harness(with_long_lane(1));
    let plot = h.state().geometry().plot;
    let id = h.state().view.project.channels[0].id;
    let from = h.state().lane(0, 1000.0);
    press(&mut h, from);
    let past = pos2(plot.right() + 40.0, from.y);
    h.hover_at(past);
    h.run_steps(30);
    let (held, rows) = h.state().timeline.move_delta().expect("the hit moves");
    assert_eq!(rows, 0);
    release(&mut h, past);
    let edge = h.state().timeline.viewport.time(plot, past.x);
    let moved = h.state().edits.iter().find_map(|edit| match edit {
        Edit::MoveEvents { delta, events, .. } => Some((*delta, events.clone())),
        _ => None,
    });
    let (sent, events) = moved.expect("one move");
    assert_eq!(events, [(id, 1000)]);
    assert!(sent >= held && sent > 3000, "past the first view: {sent}");
    assert!(
        (f64::from(1000 + sent) - edge).abs() < 150.0,
        "the hit is under the pointer at the edge: {sent} vs {edge}"
    );
    assert_eq!(h.state().edits.len(), 1, "one undo step");
}

/// D-204: a box pressed in the edge zone doesn't scroll until it has gone the drag
/// threshold toward the edge.
#[test]
fn a_box_pressed_in_the_edge_zone_waits_until_it_moves_toward_the_edge() {
    let mut h = harness(with_long_lane(2));
    let plot = h.state().geometry().plot;
    let y = h.state().lane(0, 0.0).y;
    let from = pos2(plot.right() - 10.0, y);
    press(&mut h, from);
    h.run_steps(10);
    assert_eq!(h.state().timeline.viewport.left, 0.0, "a still press");
    // Away from the edge, still in its zone.
    h.hover_at(pos2(plot.right() - 20.0, y + 6.0));
    h.run_steps(10);
    assert_eq!(h.state().timeline.viewport.left, 0.0, "moving away");
    // Toward it, but less than the drag threshold from the press.
    h.hover_at(pos2(plot.right() - 8.0, y));
    h.run_steps(10);
    assert_eq!(h.state().timeline.viewport.left, 0.0, "under the threshold");
    h.hover_at(pos2(plot.right() - 2.0, y));
    h.run_steps(10);
    assert!(h.state().timeline.viewport.left > 0.0, "armed");
    release(&mut h, pos2(plot.right() - 2.0, y));
    let still = h.state().timeline.viewport.left;
    h.run_steps(5);
    assert_eq!(h.state().timeline.viewport.left, still, "released");
}

/// D-204: while a box is held on a rack with rows out of view, the bottom edge
/// scrolls the rack, and the rows it brings in are boxed.
#[test]
fn a_box_held_at_the_bottom_scrolls_the_rack() {
    let mut h = harness(Fixture::new(30));
    h.state_mut().timeline.tool = Tool::Select;
    h.step();
    let lanes = h.state().geometry().lanes;
    let from = h.state().lane(0, 300.0);
    press(&mut h, from);
    let below = pos2(h.state().x(1600.0), lanes.bottom() + 20.0);
    h.hover_at(below);
    h.run_steps(60);
    assert!(h.state().timeline.scroll > 0.0, "the rack scrolled");
    release(&mut h, below);
    let last = h.state().view.project.channels[29].id;
    let first = h.state().view.project.channels[0].id;
    let selection = &h.state().timeline.selection;
    assert!(selection.contains(&(first, 500)), "scrolled out at the top");
    assert!(selection.contains(&(last, 500)), "brought in at the bottom");
}

/// D-204: Follow waits while an edit drag is held during playback.
#[test]
fn follow_waits_while_a_drag_is_held() {
    let mut h = harness(with_long_lane(1));
    let plot = h.state().geometry().plot;
    let from = h.state().lane(0, 1000.0);
    press(&mut h, from);
    h.hover_at(from + vec2(0.0, 1.0));
    h.step();
    let left = h.state().timeline.viewport.left;
    h.state_mut().clock.playing = true;
    h.state_mut().clock.position_ms = h.state().timeline.viewport.time(plot, plot.right()) + 5000.0;
    h.run_steps(5);
    assert_eq!(h.state().timeline.viewport.left, left, "Follow waits");
    release(&mut h, from + vec2(0.0, 1.0));
    h.run_steps(2);
    assert!(h.state().timeline.viewport.left > left, "and follows again");
}

/// The view choices saved between runs outlast opening another project. The rest start
/// over: Follow is on again, and the guide no longer names the old project's difficulty.
#[test]
fn a_new_project_keeps_only_the_saved_view_choices() {
    let mut editor = crate::editor::Editor::new(None);
    editor.timeline.tool = Tool::Paint;
    let options = &mut editor.timeline.options;
    options.show_wave = false;
    options.show_clips = false;
    options.keep_playhead = false;
    options.follow = false;
    options.guide_diff = Some("easy.osu".into());
    editor.new_project();
    let options = &editor.timeline.options;
    assert_eq!(editor.timeline.tool, Tool::Paint);
    assert!(!options.show_wave && !options.show_clips && !options.keep_playhead);
    assert!(options.follow);
    assert_eq!(options.guide_diff, None);
}
