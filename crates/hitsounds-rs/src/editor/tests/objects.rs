//! The Objects lane, slider bodies (D-147), and what Base borrows from a guide difficulty
//! (D-154, D-159).

use super::{Fixture, click, drag, harness};
use crate::editor::{
    render_data::{Layer, Objects},
    ruler::BeatGrid,
    timeline::Timeline,
};
use crate::{app::Intent, theme, worker::Job};
use eframe::egui::{Modifiers, PointerButton, pos2, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use hs_core::{DiffProfile, DiffTimeline, Edge, EdgeKind, Project};
use hs_session::Transport;
use osu_format::SampleSet;
use std::{path::PathBuf, sync::Arc};

fn slider_diff_fixture() -> Fixture {
    let mut f = Fixture::new(1);
    let profile = DiffProfile::new("hard.osu", "Hard");
    f.view.project.diffs.push(profile);
    f.view.available_diffs.push("hard.osu".into());
    // Two sliders: 500..1500 (object 0, combo 1) and 2000..3000 (object 1, combo 2).
    let timeline = DiffTimeline {
        edges: vec![
            Edge {
                time: 500,
                kind: EdgeKind::SliderHead,
                object: 0,
                edge: 0,
                slides: 1,
                object_duration_ms: 1000.0,
                point_set: SampleSet::Soft,
                combo_number: 1,
            },
            Edge {
                time: 1500,
                kind: EdgeKind::SliderTail,
                object: 0,
                edge: 1,
                slides: 1,
                object_duration_ms: 1000.0,
                point_set: SampleSet::Soft,
                combo_number: 0,
            },
            Edge {
                time: 2000,
                kind: EdgeKind::SliderHead,
                object: 1,
                edge: 0,
                slides: 1,
                object_duration_ms: 1000.0,
                point_set: SampleSet::Soft,
                combo_number: 2,
            },
            Edge {
                time: 3000,
                kind: EdgeKind::SliderTail,
                object: 1,
                edge: 1,
                slides: 1,
                object_duration_ms: 1000.0,
                point_set: SampleSet::Soft,
                combo_number: 0,
            },
        ],
        ticks: Vec::new(),
        redlines: Vec::new(),
        sample_sets: Vec::new(),
    };
    let profile = &f.view.project.diffs[0];
    let projection = hs_core::projection::project(&f.view.project, profile, &timeline);
    let events = profile.apply_overrides(f.view.project.base_events());
    f.view.layer = Layer::new(
        &f.view.project,
        Some("hard.osu"),
        BeatGrid::default(),
        Some(&events),
        Some((&timeline, &projection)),
    );
    f
}

#[test]
fn clicking_and_multi_selecting_slider_bodies_and_dropping_sample_opens_choice_popover() {
    let mut h = harness(slider_diff_fixture());
    let g = h.state().geometry();
    let y = g.objects.center().y;
    let body1 = pos2(h.state().x(1000.0), y);
    let body2 = pos2(h.state().x(2500.0), y);

    // 1. Clicking slider body 1 selects it.
    click(&mut h, body1, PointerButton::Primary, Modifiers::NONE);
    assert_eq!(h.state().timeline.slider_bodies, [500].into());

    // 2. Ctrl+clicking slider body 2 adds it to the multi-selection.
    click(&mut h, body2, PointerButton::Primary, Modifiers::CTRL);
    assert_eq!(h.state().timeline.slider_bodies, [500, 2000].into());

    // 3. Dropping an audio file onto either selected body opens the 2-button Slide / Whistle popover.
    let sample = std::path::PathBuf::from("samples/whistle10.wav");
    h.state_mut().timeline.rack.drop = Some(crate::editor::OsDrop {
        pos: body1,
        files: vec![sample.clone()],
    });
    h.run_steps(2);
    assert!(
        h.state().timeline.rack.drop.is_none(),
        "drop onto slider body is consumed"
    );

    // 4. Clicking "Whistle" in the 2-button popover emits UseSliderBodySample for both selected sliders.
    let btn_rect = h.get_by_label("Whistle").rect();
    click(
        &mut h,
        btn_rect.center(),
        PointerButton::Primary,
        Modifiers::NONE,
    );
    h.run_steps(2);
    assert_eq!(
        h.state().slider_body_samples,
        vec![(
            "hard.osu".to_owned(),
            vec![500, 2000],
            hs_core::packing::SliderSound::Whistle,
            Some(sample),
        )]
    );
}

#[test]
fn selected_slider_bodies_inspector_edits_single_and_batch_as_one_undo_step() {
    use crate::editor::inspector::{Inspector, Tab};
    struct State {
        fixture: Fixture,
        inspector: Inspector,
        intents: Vec<Intent>,
    }
    let mut fixture = slider_diff_fixture();
    fixture.timeline.slider_bodies = [500, 2000].into();
    let inspector = Inspector {
        tab: Tab::Review,
        ..Default::default()
    };
    let state = State {
        fixture,
        inspector,
        intents: Vec::new(),
    };
    let mut initialized = false;
    let mut h = Harness::builder()
        .with_size(vec2(360.0, 620.0))
        .build_ui_state(
            move |ui, s: &mut State| {
                if !initialized {
                    theme::install(ui.ctx());
                    initialized = true;
                    return;
                }
                let mut emitted = Vec::new();
                s.inspector.show(
                    ui,
                    &s.fixture.view,
                    &Default::default(),
                    &mut s.fixture.timeline,
                    &s.fixture.clock,
                    true,
                    &mut |i| emitted.push(i),
                );
                for intent in emitted {
                    if let Intent::Job(Job::Edit(ref edit)) = intent {
                        s.fixture.apply(edit);
                    }
                    s.intents.push(intent);
                }
            },
            state,
        );
    h.run_steps(3);
    // Toggle "Play sliderwhistle" for both selected sliders in one Batch edit.
    h.get_by_label("Play sliderwhistle").click();
    h.run_steps(3);
    let diff = h.state().fixture.view.project.diff("hard.osu").unwrap();
    let whistle_times: Vec<hs_core::Ms> = diff
        .overrides
        .iter()
        .filter_map(|o| match o {
            hs_core::Override::SliderBody {
                slider_time,
                whistle: true,
                ..
            } => Some(*slider_time),
            _ => None,
        })
        .collect();
    assert_eq!(whistle_times, vec![500, 2000]);

    // Clear override removes both in one Batch edit.
    h.get_by_label("Clear override").click();
    h.run_steps(3);
    let diff = h.state().fixture.view.project.diff("hard.osu").unwrap();
    assert!(diff.overrides.is_empty(), "{:?}", diff.overrides);
}

#[test]
fn box_dragging_objects_lane_multi_selects_slider_bodies() {
    let mut h = harness(slider_diff_fixture());
    let g = h.state().geometry();
    let y = g.objects.center().y;
    // Start in empty space before slider 1 (time 100 ms) and drag past slider 2 (time 3300 ms).
    let start = pos2(h.state().x(100.0), y);
    let end = pos2(h.state().x(3300.0), y);
    drag(&mut h, start, end);
    assert_eq!(h.state().timeline.slider_bodies, [500, 2000].into());
}

#[test]
fn selected_slider_body_shows_live_playing_sample_even_without_override() {
    let mut fixture = slider_diff_fixture();
    fixture.timeline.slider_bodies = [500].into();
    fixture
        .view
        .layer
        .objects
        .as_mut()
        .unwrap()
        .slider_plays
        .insert(
            500,
            hs_export::SliderBodyPlay {
                slider_time: 500,
                set: osu_format::SampleSet::Normal,
                whistle: true,
                slide: hs_export::ResolvedSliderSample::Silent {
                    from: hs_export::SliderSampleOrigin::Mapset,
                },
                whistle_sample: Some(hs_export::ResolvedSliderSample::File {
                    path: std::path::PathBuf::from("normal-sliderwhistle16.ogg"),
                    volume_pct: 100,
                    from: hs_export::SliderSampleOrigin::Mapset,
                }),
            },
        );
    struct State {
        inspector: crate::editor::inspector::Inspector,
        fixture: Fixture,
    }
    let mut inspector = crate::editor::inspector::Inspector::default();
    inspector.tab = crate::editor::inspector::Tab::Review;
    let state = State { inspector, fixture };
    let mut initialized = false;
    let mut h = Harness::builder()
        .with_size(vec2(340.0, 560.0))
        .build_ui_state(
            move |ui, s| {
                if !initialized {
                    crate::theme::install(ui.ctx());
                    initialized = true;
                    return;
                }
                s.inspector.show(
                    ui,
                    &s.fixture.view,
                    &Default::default(),
                    &mut s.fixture.timeline,
                    &s.fixture.clock,
                    true,
                    &mut |_| {},
                );
            },
            state,
        );
    h.run_steps(3);
    assert!(
        h.query_by_label("Normal · Silent (mapset)").is_some(),
        "expected live slide readout"
    );
    assert!(
        h.query_by_label("Whistle · normal-sliderwhistle16.ogg (mapset)")
            .is_some(),
        "expected live whistle readout"
    );
    assert!(
        h.query_by_label("Play sliderwhistle (on in .osu)")
            .is_some(),
        "expected .osu whistle note when no override is set"
    );
}

#[test]
fn objects_precomputes_slider_lookups_and_visuals() {
    let mut project = Project::new("Sliders", "mapset");
    let mut diff = DiffProfile::new("hard.osu", "Hard");
    diff.overrides.push(hs_core::Override::SliderBody {
        slider_time: 1000,
        sample_set: SampleSet::Soft,
        whistle: true,
        slide: Some(hs_core::SliderSample::File {
            path: PathBuf::from("samples/custom_slide.wav"),
            volume: 1.0,
        }),
        whistle_sample: None,
    });
    project.diffs.push(diff);

    let tl = DiffTimeline {
        redlines: vec![hs_core::projection::Redline {
            time: 0.0,
            beat_length: 500.0,
            meter: 4,
        }],
        sample_sets: vec![(0.0, SampleSet::Soft)],
        edges: vec![
            Edge {
                time: 1000,
                kind: EdgeKind::SliderHead,
                object: 0,
                edge: 0,
                slides: 1,
                object_duration_ms: 400.0,
                point_set: SampleSet::Soft,
                combo_number: 1,
            },
            Edge {
                time: 1400,
                kind: EdgeKind::SliderTail,
                object: 0,
                edge: 1,
                slides: 1,
                object_duration_ms: 400.0,
                point_set: SampleSet::Soft,
                combo_number: 0,
            },
            Edge {
                time: 3000,
                kind: EdgeKind::SliderHead,
                object: 1,
                edge: 0,
                slides: 1,
                object_duration_ms: 2000.0,
                point_set: SampleSet::Normal,
                combo_number: 2,
            },
            Edge {
                time: 5000,
                kind: EdgeKind::SliderTail,
                object: 1,
                edge: 1,
                slides: 1,
                object_duration_ms: 2000.0,
                point_set: SampleSet::Normal,
                combo_number: 0,
            },
        ],
        ticks: Vec::new(),
    };
    let proj = hs_core::projection::project(&project, &project.diffs[0], &tl);
    let mut layer = Layer::new(
        &project,
        Some("hard.osu"),
        BeatGrid::new(tl.redlines.clone()),
        Some(&[]),
        Some((&tl, &proj)),
    );
    let objects = layer
        .objects
        .as_mut()
        .expect("difficulty layer has objects");
    assert_eq!(objects.max_slider_len, 2000);
    assert_eq!(objects.slider_by_time(1000).map(|s| s.end), Some(1400));
    assert_eq!(objects.slider_by_time(3000).map(|s| s.end), Some(5000));
    assert_eq!(objects.slider_by_time(2000), None);
    assert_eq!(objects.slider_for_object(1).map(|s| s.start), Some(3000));
    assert_eq!(objects.slider_at_edge(3).map(|s| s.start), Some(3000));

    // Slider 0 uses its override; slider 1 picks up live slider_plays after rebuild.
    assert!(objects.slider_visuals[0].has_override);
    assert!(objects.slider_visuals[0].has_custom);
    assert!(objects.slider_visuals[0].has_whistle);
    assert_eq!(
        objects.slider_visuals[0].label.as_deref(),
        Some("custom_slide")
    );
    assert!(!objects.slider_visuals[1].has_custom);

    objects.slider_plays.insert(
        3000,
        hs_export::SliderBodyPlay {
            slider_time: 3000,
            set: SampleSet::Normal,
            whistle: true,
            slide: hs_export::ResolvedSliderSample::Silent {
                from: hs_export::SliderSampleOrigin::Mapset,
            },
            whistle_sample: Some(hs_export::ResolvedSliderSample::File {
                path: PathBuf::from("normal-sliderwhistle2.ogg"),
                volume_pct: 100,
                from: hs_export::SliderSampleOrigin::Mapset,
            }),
        },
    );
    objects.rebuild_slider_visuals(project.diff("hard.osu"));
    assert!(!objects.slider_visuals[1].has_override);
    assert!(objects.slider_visuals[1].has_custom);
    assert!(objects.slider_visuals[1].has_whistle);
    assert!(!objects.slider_visuals[1].is_silent);
    assert_eq!(
        objects.slider_visuals[1].label.as_deref(),
        Some("normal-sliderwhistle2")
    );
}

/// The Base layer's mapset has two reference difficulties: Hard with a circle at 500 and
/// a slider from 1000 to 1500, Easy with circles at 500 and 1000.
fn with_guides(fixture: &mut Fixture) {
    for (file, label) in [("hard.osu", "Hard"), ("easy.osu", "Easy")] {
        fixture
            .view
            .project
            .diffs
            .push(DiffProfile::new(file, label));
    }
    let edge = |time, kind, object, combo_number| Edge {
        time,
        kind,
        object,
        edge: usize::from(kind == EdgeKind::SliderTail),
        slides: u32::from(kind != EdgeKind::Circle),
        object_duration_ms: if kind == EdgeKind::Circle { 0.0 } else { 500.0 },
        point_set: SampleSet::Auto,
        combo_number,
    };
    let timeline = |edges: Vec<Edge>| DiffTimeline {
        edges,
        ticks: Vec::new(),
        redlines: Vec::new(),
        sample_sets: Vec::new(),
    };
    let hard = timeline(vec![
        edge(500, EdgeKind::Circle, 0, 1),
        edge(1000, EdgeKind::SliderHead, 1, 2),
        edge(1500, EdgeKind::SliderTail, 1, 0),
    ]);
    let easy = timeline(vec![
        edge(500, EdgeKind::Circle, 0, 1),
        edge(1000, EdgeKind::Circle, 1, 2),
    ]);
    fixture.view.guides = Arc::new(std::collections::BTreeMap::from([
        ("hard.osu".to_owned(), vec![500, 1000, 1500]),
        ("easy.osu".to_owned(), vec![500, 1000]),
    ]));
    fixture.view.guide_objects = Arc::new(std::collections::BTreeMap::from([
        ("hard.osu".to_owned(), Objects::reference(hard)),
        ("easy.osu".to_owned(), Objects::reference(easy)),
    ]));
}

/// D-159: `]` and `[` step through the bookmarks, skip the one the playhead is on and
/// wrap round the song's ends.
#[test]
fn bookmark_steps_go_forward_back_and_wrap() {
    let mut fixture = Fixture::new(1);
    fixture.view.bookmarks = Arc::new(vec![1_000, 5_000, 9_000]);
    let mut step = |position: f64, backwards: bool| {
        let mut sent = Vec::new();
        fixture
            .timeline
            .step_bookmark(&fixture.view, position, backwards, &mut |i| sent.push(i));
        sent.into_iter().find_map(|intent| match intent {
            Intent::Transport(Transport::Seek { ms }) => Some(ms),
            _ => None,
        })
    };
    assert_eq!(step(0.0, false), Some(1_000.0));
    assert_eq!(
        step(1_000.0, false),
        Some(5_000.0),
        "strictly after the playhead"
    );
    assert_eq!(
        step(4_999.0, false),
        Some(9_000.0),
        "1 ms counts as being on it"
    );
    assert_eq!(step(9_000.0, false), Some(1_000.0), "wraps to the first");
    assert_eq!(step(20_000.0, false), Some(1_000.0));
    assert_eq!(step(20_000.0, true), Some(9_000.0));
    assert_eq!(
        step(9_000.0, true),
        Some(5_000.0),
        "strictly before the playhead"
    );
    assert_eq!(
        step(5_001.0, true),
        Some(1_000.0),
        "1 ms counts as being on it"
    );
    assert_eq!(step(1_000.0, true), Some(9_000.0), "wraps to the last");
    assert_eq!(step(0.0, true), Some(9_000.0));
}

#[test]
fn bookmark_steps_do_nothing_without_bookmarks() {
    let mut fixture = Fixture::new(1);
    let mut sent = Vec::new();
    fixture
        .timeline
        .step_bookmark(&fixture.view, 500.0, false, &mut |i| sent.push(i));
    assert!(
        sent.iter()
            .all(|i| !matches!(i, Intent::Transport(Transport::Seek { .. })))
    );
}

/// D-154: Base guides by the difficulty with the most objects until one is picked, and
/// `Off` hides it; a difficulty layer has its own objects instead.
#[test]
fn base_guide_defaults_to_the_busiest_difficulty_and_can_be_turned_off() {
    let mut fixture = Fixture::new(2);
    with_guides(&mut fixture);
    let mut timeline = Timeline::default();
    let guide = |timeline: &Timeline| {
        timeline
            .resolved_guide(&fixture.view)
            .map(|(file, objects)| {
                let times = objects.timeline.edges.iter().map(|edge| edge.time);
                (file.to_owned(), times.collect::<Vec<_>>())
            })
    };
    assert_eq!(
        guide(&timeline),
        Some(("hard.osu".to_owned(), vec![500, 1000, 1500]))
    );
    timeline.options.guide_diff = Some("easy.osu".into());
    assert_eq!(
        guide(&timeline),
        Some(("easy.osu".to_owned(), vec![500, 1000]))
    );
    timeline.options.guide_diff = Some(String::new());
    assert_eq!(guide(&timeline), None);
    // A difficulty that is gone falls back to the busiest.
    timeline.options.guide_diff = Some("gone.osu".into());
    assert_eq!(
        guide(&timeline).map(|(file, _)| file),
        Some("hard.osu".into())
    );
    // A difficulty layer shows its own objects, not a guide.
    let mut fixture = Fixture::new(2).diff();
    with_guides(&mut fixture);
    assert!(Timeline::default().resolved_guide(&fixture.view).is_none());
}

/// D-154: Base shows the Guide strip only while the mapset has reference objects; it
/// draws them osu!-style (slider bodies paired head to tail), hovering one names the
/// object and its difficulty, and a click seeks to it without editing anything.
#[test]
fn base_guide_strip_shows_reference_objects_and_seeks() {
    let mut h = harness(Fixture::new(2));
    assert_eq!(h.state().geometry().objects.height(), 0.0);
    with_guides(h.state_mut());
    h.run_steps(2);
    let g = h.state().geometry();
    assert_eq!(g.objects.height(), theme::OBJECTS_HEIGHT);
    let (_, hard) = h.state().timeline.resolved_guide(&h.state().view).unwrap();
    assert_eq!(
        hard.sliders
            .iter()
            .map(|span| (span.start, span.end))
            .collect::<Vec<_>>(),
        vec![(1000, 1500)],
        "the slider's head and tail pair into one body"
    );

    let tick = pos2(h.state().x(1_500.0), g.objects.center().y);
    h.hover_at(tick);
    h.run_steps(2);
    let hover = h.state().timeline.hover.clone();
    assert!(
        hover.contains("Slider end from Hard") && hover.contains("00:01.500"),
        "{hover}"
    );
    click(&mut h, tick, PointerButton::Primary, Modifiers::NONE);
    assert!(
        matches!(h.state().transport.last(), Some(Transport::Seek { ms }) if *ms == 1_500.0),
        "a click on a guide tick seeks to it"
    );
    assert!(h.state().edits.is_empty(), "the guide is read-only");
    // A drag across the guide's slider body neither selects nor edits it.
    let body = pos2(h.state().x(1_250.0), g.objects.center().y);
    let end = pos2(h.state().x(1_400.0), g.objects.center().y);
    drag(&mut h, body, end);
    h.run_steps(2);
    assert!(h.state().edits.is_empty());
    assert!(h.state().timeline.slider_bodies.is_empty());

    // Off keeps the lane, so the picker can turn it back on, but it has no ticks.
    h.state_mut().timeline.options.guide_diff = Some(String::new());
    h.run_steps(2);
    let seeks = h.state().transport.len();
    click(&mut h, tick, PointerButton::Primary, Modifiers::NONE);
    assert_eq!(h.state().transport.len(), seeks);
}

/// D-159: a bookmark's ruler tick names itself and seeks to its exact time.
#[test]
fn clicking_a_bookmark_tick_seeks_to_it_exactly() {
    let mut fixture = Fixture::new(1);
    fixture.view.bookmarks = Arc::new(vec![2_345]);
    let mut h = harness(fixture);
    h.step();
    let g = h.state().geometry();
    let near = pos2(h.state().x(2_345.0) + 3.0, g.ruler.top() + 4.0);
    h.hover_at(near);
    h.run_steps(2);
    let hover = h.state().timeline.hover.clone();
    assert!(hover.contains("Bookmark at 00:02.345"), "{hover}");
    click(&mut h, near, PointerButton::Primary, Modifiers::NONE);
    assert!(matches!(h.state().transport.last(), Some(Transport::Seek { ms }) if *ms == 2_345.0),);
}

/// D-154, D-159: on Base the ruler's bookmarks and Kiai, and the `[` / `]` steps, are the
/// Guide difficulty's, falling back to the reference difficulty's with the Guide off.
#[test]
fn base_cues_follow_the_guide_difficulty() {
    let mut fixture = Fixture::new(1);
    with_guides(&mut fixture);
    fixture.view.bookmarks = Arc::new(vec![100]);
    fixture.view.kiai_ranges = Arc::new(vec![(0, 50)]);
    fixture.view.guide_cues = Arc::new(std::collections::BTreeMap::from([
        (
            "hard.osu".to_owned(),
            (Arc::new(vec![5_000]), Arc::new(vec![(6_000, 7_000)])),
        ),
        (
            "easy.osu".to_owned(),
            (Arc::new(vec![8_000]), Arc::default()),
        ),
    ]));
    let seek = |fixture: &mut Fixture| {
        let mut sent = Vec::new();
        fixture
            .timeline
            .step_bookmark(&fixture.view, 0.0, false, &mut |i| sent.push(i));
        sent.into_iter().find_map(|intent| match intent {
            Intent::Transport(Transport::Seek { ms }) => Some(ms),
            _ => None,
        })
    };
    // Hard has the most objects, so it guides until another is picked.
    let (marks, kiai) = fixture.timeline.cues(&fixture.view);
    assert_eq!((marks, kiai), (&[5_000][..], &[(6_000, 7_000)][..]));
    assert_eq!(seek(&mut fixture), Some(5_000.0));
    fixture.timeline.options.guide_diff = Some("easy.osu".into());
    let (marks, kiai) = fixture.timeline.cues(&fixture.view);
    assert_eq!((marks, kiai), (&[8_000][..], &[][..]));
    assert_eq!(seek(&mut fixture), Some(8_000.0));
    fixture.timeline.options.guide_diff = Some(String::new());
    let (marks, kiai) = fixture.timeline.cues(&fixture.view);
    assert_eq!((marks, kiai), (&[100][..], &[(0, 50)][..]));
    assert_eq!(seek(&mut fixture), Some(100.0));
}
