use super::{
    Act,
    canvas::{Geometry, Timeline, Tool},
    grid::BeatGrid,
    model::{Layer, Objects, Wave},
    piano_roll::{self, PianoRoll, RollLayout},
    rail::DragItem,
};
use crate::{
    app::Intent,
    theme,
    worker::{Job, ProjectView, Snapshot},
};
use eframe::egui::{
    self, Context, Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, Rect, pos2, vec2,
};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use hs_core::{
    Channel, Curve, DiffProfile, DiffTimeline, Edge, EdgeKind, Edit, History, Project, Target,
    TickPolicy, projection::Tick,
};
use hs_session::{Clock, Transport, Waveform};
use osu_format::{Hitsound, SampleSet};
use std::{path::PathBuf, sync::Arc};

struct Fixture {
    timeline: Timeline,
    view: ProjectView,
    clock: Clock,
    imported: Vec<(Option<u32>, PathBuf)>,
    /// Kit folders dropped on the rack, with the channel they went to.
    kits: Vec<(Option<u32>, PathBuf)>,
    transport: Vec<Transport>,
    /// Every edit the timeline sent, in order: one entry is one undo step.
    edits: Vec<Edit>,
    body: Rect,
    /// While playing, a seek shows in the clock this many ms early, as the engine's
    /// clock does until the seek is heard (D-92).
    lag: f64,
    /// Reduced motion, as the app passes it. On by default so views settle at once.
    reduced: bool,
    /// A piano roll drawn under the timeline, as the editor does (D-106 (8)).
    piano: Option<PianoRoll>,
    piano_rect: Rect,
    /// Keys played: (channel, key, length).
    auditions: Vec<(u32, u8, hs_core::Ms)>,
    /// Channels whose sample was played on its own, as a pattern step turning on does.
    channel_auditions: Vec<u32>,
    /// The most jobs one pass sent. The app runs one job at a time, so it starts the
    /// first and drops the rest.
    most_jobs_at_once: usize,
    notices: Vec<String>,
    acts: Vec<Act>,
    /// Files dropped on Add channel to become a channel each (D-124).
    new_channels: Vec<Vec<PathBuf>>,
    /// Slider body samples assigned via drop popover or inspector (D-144, D-147).
    slider_body_samples: Vec<(
        String,
        Vec<hs_core::Ms>,
        hs_core::packing::SliderSound,
        Option<PathBuf>,
    )>,
    /// Starter drum kits asked for, from the empty timeline or Add channel (D-155).
    starter_kits: usize,
    /// Drum separations asked for from the rack's Stem menu (D-158).
    separations: usize,
    /// Drum stem imports asked for from the rack's Stem menu (D-158).
    stem_imports: usize,
    /// Running separations cancelled from the rack's Stem menu (D-158).
    separation_cancels: usize,
}

impl Fixture {
    fn new(channels: usize) -> Self {
        let mut project = Project::new("Synthetic", "mapset");
        for i in 0..channels {
            let mut channel = Channel::new(
                0,
                format!("Track {}", i + 1),
                SampleSet::Soft,
                Hitsound::Normal,
            );
            channel.events = vec![500, 1000 + i as i32 * 125];
            project.add_channel(channel);
        }
        let layer = Layer::new(&project, None, BeatGrid::default(), None, None);
        let peaks: Vec<_> = (0..45_000)
            .flat_map(|i| [-(i % 120) as i8, (i % 100) as i8])
            .collect();
        let view = ProjectView {
            file: "project.json".into(),
            project,
            available_diffs: Vec::new(),
            length_ms: 180_000.0,
            stem_ready: false,
            stem_outdated: false,
            active_audio_differs: false,
            active_audio_name: None,
            reference_audio_name: None,
            can_undo: false,
            can_redo: false,
            dirty: false,
            warnings: Vec::new(),
            waveform: Arc::new(Wave::new(Waveform {
                bucket_ms: 4.0,
                peaks: &peaks,
            })),
            layer,
            mapset_changed: Arc::default(),
            guides: Default::default(),
            missing_keys: Default::default(),
            import: None,
            hs_import: None,
            midi_changed: Arc::default(),
            links: Vec::new(),
            backups: Arc::default(),
            bookmarks: Arc::default(),
            kiai_ranges: Arc::default(),
            guide_cues: Arc::default(),
            guide_objects: Arc::default(),
            level_costs: Default::default(),
            stacked_costs: Default::default(),
            audio_choices: Vec::new(),
            reference_diff: None,
            samples: Default::default(),
        };
        Self {
            timeline: Timeline::default(),
            view,
            clock: Clock {
                length_ms: 180_000.0,
                rate: 1.0,
                ..Default::default()
            },
            imported: Vec::new(),
            kits: Vec::new(),
            transport: Vec::new(),
            edits: Vec::new(),
            body: Rect::NOTHING,
            lag: 0.0,
            reduced: true,
            piano: None,
            piano_rect: Rect::NOTHING,
            auditions: Vec::new(),
            channel_auditions: Vec::new(),
            most_jobs_at_once: 0,
            notices: Vec::new(),
            new_channels: Vec::new(),
            slider_body_samples: Vec::new(),
            acts: Vec::new(),
            starter_kits: 0,
            separations: 0,
            stem_imports: 0,
            separation_cancels: 0,
        }
    }

    fn diff(mut self) -> Self {
        let mut profile = DiffProfile::new("hard.osu", "Hard");
        profile.tick_policy = TickPolicy::Render;
        self.view.project.channels[0].events.push(750);
        self.view.project.channels[0].events.sort_unstable();
        self.view.project.diffs.push(profile);
        self.view.available_diffs.push("hard.osu".into());
        let timeline = DiffTimeline {
            edges: [500, 1000, 1500]
                .into_iter()
                .enumerate()
                .map(|(i, time)| Edge {
                    time,
                    kind: EdgeKind::Circle,
                    object: i,
                    edge: 0,
                    slides: 0,
                    object_duration_ms: 0.0,
                    point_set: SampleSet::Auto,
                    combo_number: (i + 1) as u32,
                })
                .collect(),
            ticks: vec![Tick {
                time: 750,
                object: 0,
            }],
            redlines: Vec::new(),
            sample_sets: Vec::new(),
        };
        let profile = &self.view.project.diffs[0];
        let projection = hs_core::projection::project(&self.view.project, profile, &timeline);
        let events = profile.apply_overrides(self.view.project.base_events());
        self.view.layer = Layer::new(
            &self.view.project,
            Some("hard.osu"),
            BeatGrid::default(),
            Some(&events),
            Some((&timeline, &projection)),
        );
        self
    }

    fn draw(&mut self, ui: &mut egui::Ui) {
        self.body = Rect::from_min_size(ui.cursor().min, ui.available_size());
        let mut intents = Vec::new();
        let emit = &mut |intent| intents.push(intent);
        let focus = ui.memory(|memory| memory.focused());
        if !focus.is_some_and(|id| egui::TextEdit::load_state(ui.ctx(), id).is_some()) {
            if let Some(piano) = &mut self.piano {
                piano.keys(ui.ctx(), &self.view, &self.clock, &self.timeline, emit);
            }
            self.timeline.keys(ui.ctx(), &self.view, &self.clock, emit);
        }
        if let Some(piano) = &mut self.piano {
            // The editor's order: move the view, draw the piano roll, then the timeline.
            let full = self.body;
            let split = full.top() + 230.0;
            self.body = Rect::from_min_max(full.min, pos2(full.right(), split));
            self.piano_rect = Rect::from_min_max(pos2(full.left(), split), full.max);
            self.timeline
                .advance(ui.ctx(), &self.view, &self.clock, self.reduced);
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(self.piano_rect));
            piano.show(
                &mut child,
                &mut self.timeline,
                &self.view,
                &self.clock,
                true,
                self.reduced,
                emit,
            );
            let mut top = ui.new_child(egui::UiBuilder::new().max_rect(self.body));
            self.timeline
                .show(&mut top, &self.view, &self.clock, true, self.reduced, emit);
        } else {
            self.timeline
                .show(ui, &self.view, &self.clock, true, self.reduced, emit);
        }
        let jobs = intents
            .iter()
            .filter(|i| matches!(i, Intent::Job(_)))
            .count();
        self.most_jobs_at_once = self.most_jobs_at_once.max(jobs);
        // As the app does: the piano roll's key goes once a pass sent no other job.
        if jobs == 0
            && let Some(Job::AuditionNote {
                channel,
                key,
                length,
            }) = self.piano.as_mut().and_then(PianoRoll::take_audition)
        {
            self.auditions.push((channel, key, length));
        }
        for intent in intents {
            match intent {
                Intent::Job(Job::Edit(edit)) => {
                    self.apply(&edit);
                    self.edits.push(edit);
                }
                Intent::Job(Job::UseSample {
                    channel,
                    path: Some(path),
                }) => self.imported.push((channel, path)),
                Intent::Job(Job::UseKit {
                    channel,
                    path: Some(path),
                }) => self.kits.push((channel, path)),
                Intent::Job(Job::AuditionNote {
                    channel,
                    key,
                    length,
                }) => self.auditions.push((channel, key, length)),
                Intent::Job(Job::AuditionChannel(channel)) => self.channel_auditions.push(channel),
                Intent::Notice(text) => self.notices.push(text),
                Intent::Job(Job::NewChannels(files)) => self.new_channels.push(files),
                Intent::Job(Job::UseSliderBodySample {
                    file,
                    slider_times,
                    sound,
                    path,
                }) => self
                    .slider_body_samples
                    .push((file, slider_times, sound, path)),
                Intent::Editor(act) => self.acts.push(act),
                Intent::Job(Job::AddStarterKit) => self.starter_kits += 1,
                Intent::Job(Job::Separate) => self.separations += 1,
                Intent::Job(Job::ImportStem) => self.stem_imports += 1,
                Intent::CancelSeparation => self.separation_cancels += 1,
                Intent::Transport(action) => {
                    match action {
                        Transport::Seek { ms } => {
                            let lag = if self.clock.playing { self.lag } else { 0.0 };
                            self.clock.position_ms = ms - lag;
                        }
                        Transport::Play => self.clock.playing = true,
                        Transport::Pause => self.clock.playing = false,
                        Transport::Rate { .. } => {}
                    }
                    self.transport.push(action);
                }
                _ => {}
            }
        }
    }

    /// Applies an edit as the session would and rebuilds the layer from it.
    fn apply(&mut self, edit: &Edit) {
        self.view.project.apply(edit).unwrap();
        let file = self.view.layer.file.as_deref();
        let diff = file.and_then(|f| self.view.project.diff(f));
        let events = diff.map(|d| d.apply_overrides(self.view.project.base_events()));
        let objects = self.view.layer.objects.as_ref().map(|o| &o.timeline);
        let projection = objects
            .zip(diff)
            .map(|(objects, diff)| hs_core::projection::project(&self.view.project, diff, objects));
        self.view.layer = Layer::new(
            &self.view.project,
            file,
            self.view.layer.grid.clone(),
            events.as_deref(),
            objects.zip(projection.as_ref()),
        );
        self.timeline.adopt(&self.view);
        if let Some(piano) = &mut self.piano {
            piano.adopt(&self.view);
        }
    }

    /// The timeline's geometry as the last frame laid it out. Its rows are leaked so
    /// a test can hold the geometry across frames; a test leaks a few small layouts.
    fn geometry(&self) -> Geometry<'static> {
        let layout = Box::leak(Box::new(super::rows::Rows::new(&self.view.project, None)));
        self.timeline.geometry(self.body, &self.view, layout)
    }
    fn x(&self, time: f64) -> f32 {
        self.timeline.viewport.x(self.geometry().plot, time)
    }
    fn lane(&self, row: usize, time: f64) -> Pos2 {
        pos2(
            self.x(time),
            self.geometry().row(row, self.timeline.scroll).center().y,
        )
    }
    fn volume(&self, time: f64, percent: f64) -> Pos2 {
        pos2(self.x(time), self.geometry().volume_y(percent))
    }
}

fn harness(fixture: Fixture) -> Harness<'static, Fixture> {
    let mut initialized = false;
    let mut harness = Harness::builder()
        .with_size(vec2(920.0, 560.0))
        .with_step_dt(1.0 / 120.0)
        .build_ui_state(
            move |ui, fixture: &mut Fixture| {
                if initialized {
                    fixture.draw(ui);
                } else {
                    theme::install(ui.ctx());
                    initialized = true;
                }
            },
            fixture,
        );
    harness.step();
    harness
}

#[test]
fn workspace_survives_tiny_frames_during_refresh_and_restore() {
    for reduced in [false, true] {
        let fixture = Fixture::new(2).diff();
        let channel = fixture.view.project.channels[0].id;
        let mut editor = super::Editor::new(None);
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
        assert!(editor.inspector.tab == super::Tab::Review);
        assert_eq!(editor.timeline.channel, Some(channel));
        assert!(editor.timeline.selection.contains(&(channel, 500)));
    }
}

fn pointer(
    h: &Harness<'_, Fixture>,
    pos: Pos2,
    button: PointerButton,
    pressed: bool,
    mods: Modifiers,
) {
    h.event_modifiers(
        Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: mods,
        },
        mods,
    );
}

fn click(h: &mut Harness<'_, Fixture>, pos: Pos2, button: PointerButton, mods: Modifiers) {
    h.hover_at(pos);
    pointer(h, pos, button, true, mods);
    pointer(h, pos, button, false, mods);
    h.step();
}

/// Waits out the double-click time, after which a click on a volume point is sent (D-93).
fn settle(h: &mut Harness<'_, Fixture>) {
    h.run_steps(48);
}

fn drag(h: &mut Harness<'_, Fixture>, from: Pos2, to: Pos2) {
    h.hover_at(from);
    pointer(h, from, PointerButton::Primary, true, Modifiers::NONE);
    h.hover_at(to);
    pointer(h, to, PointerButton::Primary, false, Modifiers::NONE);
    h.step();
}

fn wheel<S>(h: &mut Harness<'_, S>, pos: Pos2, delta: f32, mods: Modifiers) {
    h.hover_at(pos);
    h.event_modifiers(
        Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta: vec2(0.0, delta),
            modifiers: mods,
        },
        mods,
    );
    h.step();
}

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
    h.state_mut().timeline.follow = false;
    let anchor = h.state().timeline.viewport.time(plot, cursor.x);
    let scale = h.state().timeline.viewport.scale;
    wheel(&mut h, cursor, 1.0, Modifiers::ALT);
    assert!(h.state().timeline.viewport.scale > scale);
    assert!((h.state().timeline.viewport.time(plot, cursor.x) - anchor).abs() < 0.02);
    let rail = h.state().geometry().rail.center();
    wheel(&mut h, rail, -1.0, Modifiers::NONE);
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
        let want = pad.unwrap_or(super::paint::MARK_WIDTH);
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
    h.state_mut().timeline.plain_click_adds = true;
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
    let canvas = super::canvas::Canvas {
        view: &f.view,
        clock: &f.clock,
        geometry: f.geometry(),
        ready: true,
        reduced: true,
        all_muted: false,
    };
    f.timeline.lit_segment(&canvas, Some(at))
}

fn bubble(h: &Harness<'_, Fixture>, at: Pos2) -> Option<super::canvas::VolumeBubble> {
    let f = h.state();
    let canvas = super::canvas::Canvas {
        view: &f.view,
        clock: &f.clock,
        geometry: f.geometry(),
        ready: true,
        reduced: true,
        all_muted: false,
    };
    f.timeline.volume_bubble(&canvas, Some(at))
}

fn double_click(h: &mut Harness<'_, Fixture>, pos: Pos2) {
    click(h, pos, PointerButton::Primary, Modifiers::NONE);
    click(h, pos, PointerButton::Primary, Modifiers::NONE);
    h.run_steps(3);
}

fn type_value(h: &mut Harness<'_, Fixture>, text: &str, key: Key) {
    h.event(Event::Text(text.into()));
    h.step();
    h.key_press(key);
    h.run_steps(3);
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
            super::mixer::show(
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
            super::mixer::show(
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
            super::mixer::show(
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
                    super::mixer::show(
                        ui,
                        &fixture.view,
                        &levels,
                        None,
                        &fixture.clock,
                        on.get(),
                        &mut record,
                    );
                }
                super::flush_listening(ui.ctx(), &levels, on.get(), &mut record);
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
    h.state_mut().timeline.keep_playhead = false;
    h.state_mut().clock.position_ms = 60_000.0;
    h.step();
    let before = anchor(&h);
    h.state_mut().clock.position_ms = 61_000.0;
    h.step();
    assert!(anchor(&h) > before + 10.0);

    // Reduced motion turns the page even when the playhead is kept.
    h.state_mut().timeline.keep_playhead = true;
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
    let second = pos2(g.rail.center().x, g.row(1, 0.0).center().y);
    drag(&mut h, first, second);
    assert_eq!(h.state().view.project.channels[1].id, 1);
    let path = PathBuf::from("synthetic.wav");
    egui::DragAndDrop::set_payload(&h.ctx, DragItem::Sample(path.clone()));
    h.hover_at(second);
    pointer(&h, second, PointerButton::Primary, false, Modifiers::NONE);
    h.step();
    assert_eq!(h.state().imported, [(Some(1), path)]);
}

/// D-184: the resize edge reaches past the seam into the next row's top, a tall row
/// keeps its controls at the default height, and its menu resets the height.
#[test]
fn a_tall_row_keeps_its_controls_and_its_menu_resets_it() {
    let mut fixture = Fixture::new(2);
    let id = fixture.view.project.channels[0].id;
    fixture.apply(&Edit::SetRowHeight {
        id,
        height: Some(90),
    });
    let mut h = harness(fixture);
    h.step();
    let name = h.get_by_label("Track 1").rect();
    let slot = h.get_by_label("Hitsound slot of Track 1").rect();
    let row = h.state().geometry().row(0, 0.0);
    assert!(name.height() < theme::ROW_HEIGHT, "{name:?}");
    assert!(slot.height() < theme::ROW_HEIGHT, "{slot:?}");
    assert!(name.bottom() <= row.top() + theme::ROW_HEIGHT);
    // A drag from just below the seam still resizes the upper row.
    let x = h.state().geometry().rail.center().x;
    let edge = row.bottom() + 2.0;
    drag_with(&mut h, pos2(x, edge), pos2(x, edge + 10.0));
    assert_eq!(h.state().view.project.channels[0].row_height, Some(100));
    h.step();
    click(
        &mut h,
        name.center(),
        PointerButton::Secondary,
        Modifiers::NONE,
    );
    h.run_steps(2);
    h.get_by_label("Reset row height").click();
    h.run_steps(2);
    assert_eq!(h.state().view.project.channels[0].row_height, None);
}

#[test]
fn a_rows_bottom_edge_drags_its_height_and_a_double_click_resets_it() {
    // D-176: the rack row's bottom edge resizes the row; rows below follow, and the
    // lane's hits sit in the taller row's middle.
    let mut h = harness(Fixture::new(2));
    let g = h.state().geometry();
    let x = g.rail.center().x;
    let edge = g.row(0, 0.0).bottom() - 1.5;
    let below = g.row(1, 0.0);
    drag_with(&mut h, pos2(x, edge), pos2(x, edge + 30.0));
    let id = h.state().view.project.channels[0].id;
    assert_eq!(
        h.state().edits.last(),
        Some(&Edit::SetRowHeight {
            id,
            height: Some(60)
        })
    );
    assert_eq!(h.state().view.project.channels[0].row_height, Some(60));
    h.step();
    let g = h.state().geometry();
    assert_eq!(g.row(0, 0.0).height(), 60.0);
    assert_eq!(g.row(1, 0.0).top(), below.top() + 30.0);
    // Past the range, the row stops at four default rows.
    let edge = g.row(0, 0.0).bottom() - 1.5;
    drag_with(&mut h, pos2(x, edge), pos2(x, edge + 400.0));
    assert_eq!(h.state().view.project.channels[0].row_height, Some(120));
    h.step();
    let edge = h.state().geometry().row(0, 0.0).bottom() - 1.5;
    double_click(&mut h, pos2(x, edge));
    assert_eq!(h.state().view.project.channels[0].row_height, None);
    assert_eq!(
        h.state().edits.last(),
        Some(&Edit::SetRowHeight { id, height: None })
    );
}

/// The screen rect of the first group header the timeline lays out (D-177).
fn group_header(h: &Harness<'_, Fixture>) -> Rect {
    let g = h.state().geometry();
    let row = g
        .layout
        .all()
        .iter()
        .find(|row| matches!(row.slot, super::rows::Slot::Group(_)))
        .copied()
        .expect("a group header");
    let lane = g.place(row, h.state().timeline.scroll);
    Rect::from_min_max(
        pos2(g.rail.left(), lane.top()),
        pos2(g.rail.right(), lane.bottom()),
    )
}

#[test]
fn a_channel_menu_makes_a_group_and_its_header_folds_it() {
    // D-177: New group from a channel, then a click on the header folds the members away.
    let mut h = harness(Fixture::new(3));
    let second = h.state().lane(1, 0.0);
    let name = pos2(h.state().geometry().rail.center().x + 40.0, second.y);
    click(&mut h, name, PointerButton::Secondary, Modifiers::NONE);
    h.get_by_label("Put in new group").click();
    h.step();
    let id = h.state().view.project.channels[1].id;
    assert_eq!(
        h.state().edits.last(),
        Some(&Edit::AddGroup {
            name: "Group 1".into(),
            channels: vec![id]
        })
    );
    assert_eq!(h.state().view.project.channels[1].group, Some(1));
    // D-191: the new group's name opens for typing; Escape keeps "Group 1".
    h.run_steps(2);
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert_eq!(h.state().view.project.groups[0].name, "Group 1");
    let header = group_header(&h);
    let below = h.state().geometry().row(2, 0.0).top();
    click(
        &mut h,
        header.center(),
        PointerButton::Primary,
        Modifiers::NONE,
    );
    assert_eq!(
        h.state().edits.last(),
        Some(&Edit::FoldGroup {
            id: 1,
            folded: true
        })
    );
    h.step();
    let g = h.state().geometry();
    assert_eq!(g.row(1, 0.0), Rect::NOTHING, "a folded member has no row");
    assert_eq!(g.row(2, 0.0).top(), below - 30.0);
    assert_eq!(g.rows(0.0), vec![0, 2]);
    // The folded group's lane is no place to put a hit.
    let at = pos2(h.state().x(2_000.0), header.center().y);
    click(&mut h, at, PointerButton::Primary, Modifiers::NONE);
    assert!(
        !h.state()
            .edits
            .iter()
            .any(|e| matches!(e, Edit::AddEvents { .. }))
    );
}

/// A fixture of three channels whose second sits alone in a folded group (D-177).
fn with_folded_group() -> Fixture {
    let mut fixture = Fixture::new(3);
    let second = fixture.view.project.channels[1].id;
    for edit in [
        Edit::AddGroup {
            name: "Drums".into(),
            channels: vec![second],
        },
        Edit::FoldGroup {
            id: 1,
            folded: true,
        },
    ] {
        fixture.apply(&edit);
    }
    fixture.edits.clear();
    fixture
}

#[test]
fn select_all_leaves_out_the_hits_of_a_folded_group() {
    let mut h = harness(with_folded_group());
    let at = h.state().lane(0, 3_000.0);
    click(&mut h, at, PointerButton::Primary, Modifiers::NONE);
    h.key_press_modifiers(Modifiers::CTRL, Key::A);
    h.step();
    let second = h.state().view.project.channels[1].id;
    let selection = &h.state().timeline.selection;
    assert!(!selection.is_empty());
    assert!(
        selection.iter().all(|&(channel, _)| channel != second),
        "{selection:?}"
    );
}

#[test]
fn picking_a_folded_channel_opens_its_group() {
    let fixture = with_folded_group();
    let second = fixture.view.project.channels[1].id;
    let mut editor = super::Editor::new(None);
    let mut intents = Vec::new();
    editor.pick_channel(&fixture.view, second, &mut |i| intents.push(i));
    assert_eq!(editor.timeline.channel, Some(second));
    assert!(intents.iter().any(|i| matches!(
        i,
        Intent::Job(Job::Edit(Edit::FoldGroup {
            id: 1,
            folded: false
        }))
    )));
    // A channel already in view needs nothing.
    let mut intents = Vec::new();
    let first = fixture.view.project.channels[0].id;
    editor.pick_channel(&fixture.view, first, &mut |i| intents.push(i));
    assert!(intents.is_empty());
}

/// D-179: the Volume lane leaves a channel's curve when another channel is picked, and
/// on Escape.
#[test]
fn the_volume_curve_closes_on_another_channel_and_on_escape() {
    let fixture = Fixture::new(2);
    let ids: Vec<_> = fixture.view.project.channels.iter().map(|c| c.id).collect();
    let mut editor = super::Editor::new(None);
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

#[test]
fn dropping_a_channel_on_a_group_header_moves_it_into_the_group() {
    let mut fixture = Fixture::new(3);
    let first = fixture.view.project.channels[0].id;
    fixture
        .view
        .project
        .apply(&Edit::AddGroup {
            name: "Drums".into(),
            channels: vec![first],
        })
        .unwrap();
    fixture.view.layer = Layer::new(&fixture.view.project, None, BeatGrid::default(), None, None);
    let mut h = harness(fixture);
    let last = h.state().view.project.channels[2].id;
    let header = group_header(&h).center();
    egui::DragAndDrop::set_payload(&h.ctx, DragItem::Channel(last));
    h.hover_at(header);
    pointer(&h, header, PointerButton::Primary, false, Modifiers::NONE);
    h.step();
    assert_eq!(
        h.state().edits.last(),
        Some(&Edit::SetChannelGroup {
            channel: last,
            group: Some(1)
        })
    );
    let names: Vec<&str> = h
        .state()
        .view
        .project
        .channels
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(names, ["Track 1", "Track 3", "Track 2"]);
}

#[test]
fn files_dropped_from_explorer_load_into_a_row_or_become_channels() {
    let dir = tempfile::tempdir().unwrap();
    let file = |name: &str| {
        let path = dir.path().join(name);
        std::fs::write(&path, b"synthetic").unwrap();
        path
    };
    let (kick, snare, notes) = (file("kick.wav"), file("snare.ogg"), file("notes.txt"));
    let mut h = harness(Fixture::new(2));
    let g = h.state().geometry();
    let at = |row: usize| pos2(g.rail.center().x, g.row(row, 0.0).center().y);
    let drop = |h: &mut Harness<'_, Fixture>, pos: Pos2, files: Vec<PathBuf>| {
        h.state_mut().timeline.rail.drop = Some(super::OsDrop { pos, files });
        h.step();
        assert!(
            h.state().timeline.rail.drop.is_none(),
            "the row takes the drop"
        );
    };
    // D-124: one sample loads into the row it lands on.
    drop(&mut h, at(1), vec![kick.clone()]);
    assert_eq!(h.state().imported, [(Some(2), kick.clone())]);
    // Several on a row: the first loads, and the user hears why the rest didn't.
    drop(
        &mut h,
        at(0),
        vec![notes.clone(), snare.clone(), kick.clone()],
    );
    assert_eq!(h.state().imported[1], (Some(1), snare.clone()));
    assert!(h.state().notices.last().unwrap().contains("Add channel"));
    // Several on Add channel: a channel each, in one job.
    drop(
        &mut h,
        at(2),
        vec![kick.clone(), notes.clone(), snare.clone()],
    );
    assert_eq!(h.state().new_channels, [vec![kick.clone(), snare]]);
    // Nothing that is audio: nothing loads.
    let before = h.state().imported.len();
    drop(&mut h, at(0), vec![notes]);
    assert_eq!(h.state().imported.len(), before);
    assert!(
        h.state()
            .notices
            .last()
            .unwrap()
            .contains("Only audio files")
    );
}

#[test]
fn kits_drop_on_instrument_rows_and_add_channel_and_samples_skip_them() {
    let mut fixture = Fixture::new(1);
    let piano = Channel::instrument(0, "Piano", None);
    fixture.view.project.add_channel(piano);
    fixture.view.layer = Layer::new(&fixture.view.project, None, BeatGrid::default(), None, None);
    let mut h = harness(fixture);
    // The instrument row is there with its name; a kit or sample only drops where it fits.
    let _ = h.get_by_label("Piano");
    let g = h.state().geometry();
    let at = |row: usize| pos2(g.rail.center().x, g.row(row, 0.0).center().y);
    let kit = PathBuf::from("Synthetic Piano");
    let sample = PathBuf::from("synthetic.wav");
    for (item, row) in [
        (DragItem::Kit(kit.clone()), 1),
        (DragItem::Kit(kit.clone()), 0),
        (DragItem::Sample(sample.clone()), 1),
        (DragItem::Kit(kit.clone()), 2),
    ] {
        egui::DragAndDrop::set_payload(&h.ctx, item);
        h.hover_at(at(row));
        pointer(&h, at(row), PointerButton::Primary, false, Modifiers::NONE);
        h.step();
    }
    assert_eq!(h.state().kits, [(Some(2), kit.clone()), (None, kit)]);
    assert!(h.state().imported.is_empty());
}

#[test]
fn channel_settings_show_an_instruments_kit_and_soundfont_preset() {
    use hs_core::{
        InstrumentSource,
        instrument::{Kit, KitVariant, MiddleC, SoundFontPreset, VariantRule},
    };
    use hs_session::keysounds::PresetInfo;
    struct Dock {
        inspector: super::inspector::Inspector,
        fixture: Fixture,
        soundfonts: crate::worker::SoundFonts,
        intents: Vec<Intent>,
    }
    let variant = |name: &str, length_ms| KitVariant {
        name: name.into(),
        length_ms,
        keys: (60..72).map(|k| (k, format!("Piano_{k}.wav"))).collect(),
    };
    let kit = Kit {
        library_path: PathBuf::from("Library").join("Grand"),
        name: "Grand".into(),
        middle_c: Some(MiddleC::C5),
        variants: vec![variant("short", 300), variant("long", 2400)],
        variant_rule: VariantRule::ByLength,
        cut_at_note_end: true,
    };
    let font = PathBuf::from("Synthetic.sf2");
    let mut fixture = Fixture::new(0);
    let mut piano = Channel::instrument(0, "Piano", Some(InstrumentSource::Kit(kit)));
    piano.id = 0;
    fixture.view.project.add_channel(piano);
    let sf = SoundFontPreset {
        path: font.clone(),
        sha256: "00".into(),
        bank: 0,
        preset: 0,
        render_velocity: 127,
    };
    fixture.view.project.add_channel(Channel::instrument(
        0,
        "Strings",
        Some(InstrumentSource::SoundFont(sf)),
    ));
    fixture
        .view
        .missing_keys
        .insert(1, vec![(500, 30), (750, 31)]);
    fixture.timeline.channel = Some(1);
    let presets = vec![
        PresetInfo {
            bank: 0,
            preset: 0,
            name: "Sine".into(),
        },
        PresetInfo {
            bank: 0,
            preset: 48,
            name: "Strings".into(),
        },
    ];
    let dock = Dock {
        inspector: Default::default(),
        fixture,
        soundfonts: Arc::new(vec![(font.clone(), Ok(presets))]),
        intents: Vec::new(),
    };
    let mut initialized = false;
    let mut h = Harness::builder()
        .with_size(vec2(360.0, 900.0))
        .build_ui_state(
            move |ui, d: &mut Dock| {
                if !initialized {
                    theme::install(ui.ctx());
                    initialized = true;
                    return;
                }
                let mut intents = Vec::new();
                d.inspector.show(
                    ui,
                    &d.fixture.view,
                    &d.soundfonts,
                    &mut d.fixture.timeline,
                    &d.fixture.clock,
                    true,
                    &mut |i| intents.push(i),
                );
                d.intents.extend(intents);
            },
            dock,
        );
    h.run_steps(3);
    let _ = h.get_by_label_contains("2 notes are on keys this sound has no sample for");
    let _ = h.get_by_label("12 keys · 2 lengths");
    h.get_by_label("C4").click();
    h.run_steps(3);
    h.get_by_label("Play middle C (MIDI 60) with this kit")
        .click();
    h.run_steps(3);
    let jobs: Vec<String> = h
        .state()
        .intents
        .iter()
        .filter_map(|i| match i {
            Intent::Job(Job::KitMiddleC { channel, middle_c }) => {
                Some(format!("middle C {channel} {middle_c:?}"))
            }
            Intent::Job(Job::AuditionNote { channel, key, .. }) => {
                Some(format!("play {channel} {key}"))
            }
            _ => None,
        })
        .collect();
    assert_eq!(jobs, ["middle C 1 C4", "play 1 60"]);
    // Cutting at the note's end can be turned off for a kit (D-107).
    h.get_by_label("Cut at note end").click();
    h.run_steps(3);
    assert!(h.state().intents.iter().any(|i| matches!(
        i,
        Intent::Job(Job::Edit(Edit::SetChannel { id: 1, props }))
            if matches!(&props.instrument, Some(InstrumentSource::Kit(k)) if !k.cut_at_note_end)
    )));

    // The SoundFont channel's preset opens the picker on its SoundFont (D-116).
    h.state_mut().fixture.timeline.channel = Some(2);
    h.state_mut().intents.clear();
    h.run_steps(3);
    h.get_by_label_contains("000:000  Sine").click();
    h.run_steps(3);
    assert!(h.state().intents.iter().any(|i| matches!(
        i,
        Intent::Editor(super::Act::PickPreset(
            0,
            super::presets::PresetFor::Channel(Some(2))
        ))
    )));
}

#[test]
fn the_preset_picker_searches_and_uses_a_preset() {
    use super::presets::{PresetFor, PresetPicker};
    use hs_session::keysounds::PresetInfo;
    struct Picker {
        picker: PresetPicker,
        soundfonts: crate::worker::SoundFonts,
        intents: Vec<Intent>,
        closed: bool,
    }
    let font = PathBuf::from("Synthetic.sf2");
    let preset = |preset, name: &str| PresetInfo {
        bank: 0,
        preset,
        name: name.into(),
    };
    let presets = vec![
        preset(0, "Piano"),
        preset(48, "Strings"),
        preset(49, "Slow Strings"),
    ];
    let state = Picker {
        picker: PresetPicker::new(font.clone(), PresetFor::Channel(None)),
        soundfonts: Arc::new(vec![(font.clone(), Ok(presets))]),
        intents: Vec::new(),
        closed: false,
    };
    let mut initialized = false;
    let mut h = Harness::builder()
        .with_size(vec2(800.0, 700.0))
        .build_state(
            move |ctx, p: &mut Picker| {
                if !initialized {
                    theme::install(ctx);
                    initialized = true;
                    return;
                }
                let mut intents = Vec::new();
                if !p.closed {
                    p.closed = p.picker.show(
                        ctx,
                        &p.soundfonts,
                        "for a new instrument channel",
                        None,
                        None,
                        &mut |i| intents.push(i),
                    );
                }
                p.intents.extend(intents);
            },
            state,
        );
    h.run_steps(3);
    let _ = h.get_by_label("000:000  Piano");
    h.get_by_role(egui::accesskit::Role::TextInput)
        .type_text("slow");
    h.run_steps(3);
    assert!(
        h.query_by_label("000:000  Piano").is_none(),
        "the search filters"
    );
    h.get_by_label("000:049  Slow Strings").click();
    h.run_steps(3);
    assert!(h.state().closed);
    assert!(h.state().intents.iter().any(|i| matches!(
        i,
        Intent::Job(Job::UseSoundFont { channel: None, path, bank: 0, preset: 49 }) if *path == font
    )));
}

#[test]
fn the_browser_marks_kits_and_uses_them_on_instrument_channels() {
    use hs_session::library::LibraryFolder;
    struct Browser {
        library: super::library::Library,
        state: Snapshot,
        channel: Channel,
        kits: Vec<(Option<u32>, PathBuf)>,
    }
    let root = PathBuf::from("Library");
    let files = (0..12).map(|k| {
        format!(
            "Keys/Grand/Piano_{}5.wav",
            [
                "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"
            ][k]
        )
    });
    // A loop beside the kit, so Keys stays a folder rather than *Keys › Grand* (D-114).
    let files = files.chain(["Keys/Loops/loop 1.wav".to_owned()]);
    let listing = LibraryFolder::from_paths(&root, files);
    assert_eq!(listing.kits.len(), 1, "Keys/Grand is a kit");
    assert_eq!(listing.kits[0].path, "Keys/Grand");
    let mut settings = hs_session::settings::AppSettings::default();
    settings.library.push(root.clone());
    let mut channel = Channel::instrument(0, "Piano", None);
    channel.id = 4;
    let browser = Browser {
        library: Default::default(),
        state: Snapshot {
            settings,
            skin_ready: false,
            model_ready: false,
            made_model: None,
            runtime_ready: false,
            recent_exists: Vec::new(),
            songs_dir: None,
            songs_detected: false,
            projects_ready: false,
            warning: None,
            active: None,
            library: Some(Arc::new(vec![Arc::new(listing)])),
            library_status: Vec::new(),
            soundfonts: Arc::default(),
        },
        channel,
        kits: Vec::new(),
    };
    let mut initialized = false;
    let mut h = Harness::builder()
        .with_size(vec2(320.0, 480.0))
        .build_ui_state(
            move |ui, b: &mut Browser| {
                if !initialized {
                    theme::install(ui.ctx());
                    initialized = true;
                    return;
                }
                let mut intents = Vec::new();
                b.library
                    .show(ui, &b.state, Some(&b.channel), true, &mut |i| {
                        intents.push(i)
                    });
                for intent in intents {
                    if let Intent::Job(Job::UseKit {
                        channel,
                        path: Some(path),
                    }) = intent
                    {
                        b.kits.push((channel, path));
                    }
                }
            },
            browser,
        );
    h.run_steps(3);
    h.get_by_label_contains(" Keys").click();
    h.run_steps(3);
    h.get_by_label_contains("12 keys · C5–B5").click();
    h.run_steps(3);
    h.get_by_label("Use on Piano").click();
    h.run_steps(3);
    h.get_by_label("New instrument channel").click();
    h.run_steps(3);
    let kit = root.join("Keys").join("Grand");
    assert_eq!(h.state().kits, [(Some(4), kit.clone()), (None, kit)]);
    // Opening the kit lists its files like any folder.
    let _ = h.get_by_label_contains("Piano_C5.wav");
}

#[test]
fn the_browser_arrows_open_folders_while_it_has_the_keyboard() {
    // D-198: Left and Right close and open the selected folder while a Browser row has
    // the focus; the app then leaves the playhead alone (D-174).
    use hs_session::library::LibraryFolder;
    struct Browser {
        library: super::library::Library,
        state: Snapshot,
        fixture: Fixture,
    }
    let root = PathBuf::from("Library");
    let listing = LibraryFolder::from_paths(
        &root,
        ["Pack/kick.wav".to_owned(), "Pack/snare.wav".to_owned()],
    );
    let mut settings = hs_session::settings::AppSettings::default();
    settings.library.push(root.clone());
    let browser = Browser {
        library: Default::default(),
        fixture: with_clip(),
        state: Snapshot {
            settings,
            skin_ready: false,
            model_ready: false,
            made_model: None,
            runtime_ready: false,
            recent_exists: Vec::new(),
            songs_dir: None,
            songs_detected: false,
            projects_ready: false,
            warning: None,
            active: None,
            library: Some(Arc::new(vec![Arc::new(listing)])),
            library_status: Vec::new(),
            soundfonts: Arc::default(),
        },
    };
    let mut initialized = false;
    let mut h = Harness::builder()
        .with_size(vec2(320.0, 480.0))
        .build_ui_state(
            move |ui, b: &mut Browser| {
                if !initialized {
                    theme::install(ui.ctx());
                    initialized = true;
                    return;
                }
                if b.library.tabs(ui) == super::library::BrowserTab::Patterns {
                    b.library.patterns(
                        ui,
                        &b.fixture.view,
                        &mut b.fixture.timeline.clips,
                        0.0,
                        true,
                        &mut |_| {},
                    );
                } else {
                    b.library.show(ui, &b.state, None, true, &mut |_| {});
                }
            },
            browser,
        );
    h.run_steps(3);
    assert!(h.query_by_label_contains("kick.wav").is_none());
    h.get_by_label_contains(" Pack").click();
    h.run_steps(3);
    assert!(h.query_by_label_contains("kick.wav").is_some());
    // The click alone gives the row the keyboard; the arrows take it from there.
    h.run_steps(2);
    assert!(h.state().library.has_focus());
    h.key_press(Key::ArrowLeft);
    h.run_steps(3);
    assert!(h.query_by_label_contains("kick.wav").is_none());
    h.key_press(Key::ArrowRight);
    h.run_steps(3);
    assert!(h.query_by_label_contains("kick.wav").is_some());
    assert!(h.state().library.has_focus());
    h.get_by_label("Patterns").click();
    h.run_steps(2);
    assert!(h.query_by_label("Groove").is_some());
    assert!(
        !h.state().library.has_focus(),
        "arrows seek again on Patterns"
    );
}

#[test]
fn a_kit_in_recent_loads_on_double_click_and_opens_nothing() {
    // D-198: a kit in Recent is a shortcut. A click selects it without an arrow to
    // open, a double-click uses it, and its menu can take it off Recent.
    use hs_session::library::LibraryFolder;
    struct Browser {
        library: super::library::Library,
        state: Snapshot,
        intents: Vec<Intent>,
    }
    let root = PathBuf::from("Library");
    let notes = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let files = notes
        .iter()
        .map(|n| format!("Keys/Grand/Piano_{n}5.wav"))
        .chain(["Keys/Loops/loop.wav".to_owned()]);
    let listing = LibraryFolder::from_paths(&root, files);
    let kit = root.join("Keys").join("Grand");
    let mut settings = hs_session::settings::AppSettings::default();
    settings.library.push(root.clone());
    settings.library_recent.push(kit.clone());
    let browser = Browser {
        library: Default::default(),
        state: Snapshot {
            settings,
            skin_ready: false,
            model_ready: false,
            made_model: None,
            runtime_ready: false,
            recent_exists: Vec::new(),
            songs_dir: None,
            songs_detected: false,
            projects_ready: false,
            warning: None,
            active: None,
            library: Some(Arc::new(vec![Arc::new(listing)])),
            library_status: Vec::new(),
            soundfonts: Arc::default(),
        },
        intents: Vec::new(),
    };
    let mut initialized = false;
    let mut h = Harness::builder()
        .with_size(vec2(320.0, 480.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            move |ui, b: &mut Browser| {
                if !initialized {
                    theme::install(ui.ctx());
                    initialized = true;
                    return;
                }
                let mut intents = Vec::new();
                b.library
                    .show(ui, &b.state, None, true, &mut |i| intents.push(i));
                b.intents.extend(intents);
            },
            browser,
        );
    h.run_steps(3);
    // Recent's row comes first (the tree's is inside the closed Keys folder).
    h.get_by_label_contains("Grand 12 keys").click();
    h.run_steps(3);
    assert!(
        h.query_by_label_contains("Piano_C5.wav").is_none(),
        "nothing opens under a kit in Recent"
    );
    // Two clicks a frame apart: a double-click.
    let at = h.get_by_label_contains("Grand 12 keys").rect().center();
    for _ in 0..2 {
        h.hover_at(at);
        for pressed in [true, false] {
            h.event(Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        h.step();
    }
    h.run_steps(3);
    let used = h
        .state()
        .intents
        .iter()
        .any(|i| matches!(i, Intent::Job(Job::UseKit { path: Some(p), .. }) if *p == kit));
    assert!(used, "a double-click uses the kit");
}

/// A Browser drawn alone in a dock `width` points wide, with what it asks for kept.
struct Browser {
    library: super::library::Library,
    state: Snapshot,
    intents: Vec<Intent>,
}

fn browser(
    listings: Vec<hs_session::library::LibraryFolder>,
    width: f32,
) -> Harness<'static, Browser> {
    let settings = hs_session::settings::AppSettings {
        library: listings.iter().map(|l| l.root.clone()).collect(),
        ..Default::default()
    };
    let browser = Browser {
        library: Default::default(),
        state: Snapshot {
            settings,
            skin_ready: false,
            model_ready: false,
            made_model: None,
            runtime_ready: false,
            recent_exists: Vec::new(),
            songs_dir: None,
            songs_detected: false,
            projects_ready: false,
            warning: None,
            active: None,
            library: Some(Arc::new(listings.into_iter().map(Arc::new).collect())),
            library_status: Vec::new(),
            soundfonts: Arc::default(),
        },
        intents: Vec::new(),
    };
    let mut initialized = false;
    let mut h = Harness::builder()
        .with_size(vec2(width, 480.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            move |ui, b: &mut Browser| {
                if !initialized {
                    theme::install(ui.ctx());
                    initialized = true;
                    return;
                }
                let mut intents = Vec::new();
                b.library
                    .show(ui, &b.state, None, true, &mut |i| intents.push(i));
                b.intents.extend(intents);
            },
            browser,
        );
    h.run_steps(3);
    h
}

fn piano_kit(root: &std::path::Path) -> hs_session::library::LibraryFolder {
    let notes = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let files = notes
        .iter()
        .map(|n| format!("Keys/Grand/Piano_{n}5.wav"))
        // A loop beside the kit, so Keys stays a folder (D-114).
        .chain(["Keys/Loops/loop.wav".to_owned()]);
    hs_session::library::LibraryFolder::from_paths(root, files)
}

#[test]
fn enter_in_the_browser_search_loads_the_row_the_arrows_reached() {
    // D-198: Ctrl+F, a word, Down, Enter. The box keeps the keyboard while Down
    // reaches a match, so Enter there loads it.
    let root = PathBuf::from("Library");
    let listing = hs_session::library::LibraryFolder::from_paths(
        &root,
        ["Pack/kick.wav".to_owned(), "Pack/snare.wav".to_owned()],
    );
    let mut h = browser(vec![listing], 320.0);
    h.key_press_modifiers(Modifiers::COMMAND, Key::F);
    h.run_steps(2);
    h.event(Event::Text("kick".into()));
    h.run_steps(2);
    h.key_press(Key::ArrowDown);
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(2);
    let kick = root.join("Pack").join("kick.wav");
    let loaded = h
        .state()
        .intents
        .iter()
        .any(|i| matches!(i, Intent::Job(Job::UseSample { path: Some(p), .. }) if *p == kick));
    assert!(loaded, "Enter in the box loads the match");
}

#[test]
fn a_double_click_on_a_kit_in_the_tree_uses_it_and_leaves_it_open() {
    // The first click opens the kit; the second, being a double-click, only uses it.
    let root = PathBuf::from("Library");
    let mut h = browser(vec![piano_kit(&root)], 320.0);
    h.get_by_label_contains(" Keys").click();
    h.run_steps(3);
    let at = h.get_by_label_contains("Grand").rect().center();
    for _ in 0..2 {
        h.hover_at(at);
        for pressed in [true, false] {
            h.event(Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        h.step();
    }
    h.run_steps(3);
    let kit = root.join("Keys").join("Grand");
    let used = h
        .state()
        .intents
        .iter()
        .any(|i| matches!(i, Intent::Job(Job::UseKit { path: Some(p), .. }) if *p == kit));
    assert!(used, "a double-click uses the kit");
    assert!(
        h.query_by_label_contains("Piano_C5.wav").is_some(),
        "the double-click's second click doesn't close the kit again"
    );
}

#[test]
fn a_long_scope_chip_leaves_room_to_type() {
    // D-198: the chip is cut to half the row, so a narrow dock keeps its search box.
    let root = PathBuf::from("Library");
    let pack = "A Very Long Sample Pack Folder Name, Volume Three (Deluxe Edition)";
    let listing =
        hs_session::library::LibraryFolder::from_paths(&root, [format!("{pack}/kick.wav")]);
    let mut h = browser(vec![listing], 240.0);
    h.get_by_label_contains("Volume Three").click();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::F);
    h.run_steps(3);
    let chip = h.get_by_label_contains("in A Very").rect();
    let search = h.get_by_role(egui::accesskit::Role::TextInput).rect();
    assert!(chip.right() <= search.left() + 0.5, "{chip:?} {search:?}");
    assert!(search.right() <= 240.0 + 0.5, "{search:?}");
    assert!(search.width() >= 80.0, "{search:?}");
}

#[test]
fn ctrl_f_in_the_search_box_keeps_a_cleared_scope_cleared() {
    let root = PathBuf::from("Library");
    let listing = hs_session::library::LibraryFolder::from_paths(
        &root,
        ["Pack/kick.wav".to_owned(), "Other/snare.wav".to_owned()],
    );
    let mut h = browser(vec![listing], 320.0);
    h.get_by_label_contains(" Pack").click();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::F);
    h.run_steps(3);
    assert!(h.query_by_label_contains("in Pack").is_some());
    // Backspace in the empty box drops the chip; Ctrl+F again in the box leaves it off.
    h.key_press(Key::Backspace);
    h.run_steps(2);
    assert!(h.query_by_label_contains("in Pack").is_none());
    h.key_press_modifiers(Modifiers::COMMAND, Key::F);
    h.run_steps(3);
    assert!(h.query_by_label_contains("in Pack").is_none());
}

#[test]
fn rail_name_mute_and_solo_edit_the_selected_channel() {
    let mut h = harness(Fixture::new(2));
    let name = h.get_by_label("Track 1").rect().center();
    click(&mut h, name, PointerButton::Primary, Modifiers::NONE);
    click(&mut h, name, PointerButton::Primary, Modifiers::NONE);
    h.step();
    h.key_press_modifiers(Modifiers::CTRL | Modifiers::COMMAND, Key::A);
    h.event(Event::Text("Kick".into()));
    h.key_press(Key::Enter);
    h.step();
    assert_eq!(h.state().view.project.channels[0].name, "Kick");
    let mute = h.get_by_label("Mute Kick").rect().center();
    click(&mut h, mute, PointerButton::Primary, Modifiers::NONE);
    let solo = h.get_by_label("Solo Kick").rect().center();
    click(&mut h, solo, PointerButton::Primary, Modifiers::NONE);
    assert!(h.state().view.project.channels[0].muted);
    assert!(h.state().view.project.channels[0].solo);
    // FL's shortcut: a right-click on the mute light toggles solo.
    click(&mut h, mute, PointerButton::Secondary, Modifiers::NONE);
    assert!(!h.state().view.project.channels[0].solo);
    assert!(h.state().view.project.channels[0].muted);
}

#[test]
fn rack_knob_sets_the_channel_volume_as_one_edit() {
    let mut h = harness(Fixture::new(2));
    let knob = h.get_by_label("Volume of Track 2").rect().center();
    drag(&mut h, knob, knob + vec2(0.0, 50.0));
    let volume = h.state().view.project.channels[1].volume;
    assert!(
        (volume - 0.7).abs() < 0.011,
        "50 points down is 30 %, got {volume}"
    );
    assert_eq!(h.state().view.project.channels[0].volume, 1.0);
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

/// One sample channel above an instrument channel with a chord at 500 and a note at
/// 1000, on the base layer.
fn with_piano() -> Fixture {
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
        [Act::OpenPiano(2, 2000)],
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

/// The song time at `fraction` across the song overview, and one pixel's worth of song.
fn overview_point(h: &Harness<'_, Fixture>, fraction: f32) -> (Pos2, f64, f64) {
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
    h.state_mut().timeline.follow = false;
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
    h.state_mut().timeline.lock_playhead = true;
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
    h.state_mut().timeline.lock_playhead = true;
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
    h.state_mut().timeline.lock_playhead = true;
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

fn seeks(h: &Harness<'_, Fixture>) -> usize {
    h.state()
        .transport
        .iter()
        .filter(|action| matches!(action, Transport::Seek { .. }))
        .count()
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

fn frame_budget(fixture: &mut Fixture, fit: bool) {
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
    h.state_mut().timeline.show_wave = false;
    h.step();
    let hidden = h.state().geometry();
    assert_eq!(hidden.wave.height(), theme::WAVE_HIDDEN_HEIGHT);
    assert_eq!(hidden.volume.height(), shown.volume.height());
    let gained = theme::WAVE_HEIGHT - theme::WAVE_HIDDEN_HEIGHT;
    assert_eq!(hidden.lanes.top(), shown.lanes.top() - gained);
}

// Piano roll (design.md §12.5): one test per gesture, the keys, and the difficulty limits.

/// `with_piano()` with the piano roll open under the timeline on the piano channel
/// (id 2), all 128 keys shown.
fn piano_harness(fixture: Fixture) -> Harness<'static, Fixture> {
    let mut fixture = fixture;
    fixture.timeline.channel = Some(2);
    let mut roll = PianoRoll::default();
    roll.fold.insert(2, false);
    fixture.piano = Some(roll);
    let mut h = harness(fixture);
    h.run_steps(2);
    h
}

impl Fixture {
    fn roll(&self) -> &PianoRoll {
        self.piano.as_ref().unwrap()
    }

    fn roll_mut(&mut self) -> &mut PianoRoll {
        self.piano.as_mut().unwrap()
    }

    fn roll_layout(&self) -> RollLayout {
        self.roll()
            .layout
            .expect("the piano roll shows an instrument")
    }

    /// The middle of `key`'s row at `time`, with every key shown.
    fn key_at(&self, time: f64, key: u8) -> Pos2 {
        let layout = self.roll_layout();
        let row = 127 - usize::from(key);
        let y = layout.notes.top() + row as f32 * piano_roll::KEY_HEIGHT - self.roll().scroll
            + piano_roll::KEY_HEIGHT / 2.0;
        pos2(self.timeline.viewport.x(layout.notes, time), y)
    }

    fn velocity_bar(&self, time: f64, volume: f32) -> Pos2 {
        let layout = self.roll_layout();
        pos2(
            self.timeline.viewport.x(layout.velocity, time),
            layout.velocity_y(volume),
        )
    }

    fn notes(&self) -> Vec<(hs_core::Ms, u8, hs_core::Ms, f32)> {
        self.view
            .project
            .channel(2)
            .unwrap()
            .notes
            .iter()
            .map(|n| (n.time, n.key, n.length, n.volume))
            .collect()
    }
}

fn drag_with(h: &mut Harness<'_, Fixture>, from: Pos2, to: Pos2) {
    h.hover_at(from);
    pointer(h, from, PointerButton::Primary, true, Modifiers::NONE);
    h.step();
    h.hover_at(to);
    h.step();
    pointer(h, to, PointerButton::Primary, false, Modifiers::NONE);
    h.step();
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
    let mut editor = super::Editor::new(None);
    act(&mut fixture, &mut editor, Act::OpenPiano(2, 500));
    act(&mut fixture, &mut editor, Act::SelectAll);
    act(&mut fixture, &mut editor, Act::Copy);
    let status = editor.status(&fixture.view);
    assert_eq!(
        (status.selected(), status.copied, status.selected_hits),
        (3, 3, 0)
    );
    fixture.clock.position_ms = 4000.0;
    act(&mut fixture, &mut editor, Act::Paste);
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
        h.state().acts.contains(&Act::OpenPiano(2, 500)),
        "{:?}",
        h.state().acts
    );
    let sample = h.state().lane(0, 600.0);
    double_click(&mut h, sample);
    assert_eq!(
        h.state()
            .acts
            .iter()
            .filter(|a| matches!(a, Act::OpenPiano(..)))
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

/// A fixture whose Track 1 and Track 2 hits at 1000–1500 ms make one pattern of a beat,
/// laid by one clip from 1000 to 2000 ms (D-181).
fn with_clip() -> Fixture {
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
    assert_eq!(h.state().acts, [Act::MakePattern]);
    let mut editor = super::Editor::new(None);
    editor.timeline = std::mem::take(&mut h.state_mut().timeline);
    editor.timeline.show_clips = false;
    let intents = act(h.state_mut(), &mut editor, Act::MakePattern);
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
    let Some(Edit::Batch { edits }) = super::clips::from_selection(&fixture.view, &hits) else {
        panic!("a pattern is made");
    };
    let Edit::RemoveEvents { events, .. } = &edits[0] else {
        panic!("the selection's hits move into the pattern");
    };
    assert_eq!(events.len(), 64);
    assert!(events.iter().all(|&(_, time)| time < 32_000));
}

/// §21: the pattern editor opens at 1/4 or finer, even on an empty pattern.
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
    assert_eq!(first.height(), super::clips::CELL);
    assert_eq!(second.top() - first.top(), super::clips::CELL + 2.0);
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
    let edit = super::clips::relaid(&fixture.view, pattern.clone());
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

/// D-125: a merge of sample sets is listed on the merged channel, with words for why.
#[test]
fn the_issue_list_says_where_sample_sets_merge() {
    use super::model::IssueKind;
    let mut fixture = Fixture::new(2).diff();
    fixture.view.project.channels[1].sample_set = SampleSet::Normal;
    let ids: Vec<_> = fixture.view.project.channels.iter().map(|c| c.id).collect();
    let clash = hs_core::packing::SetClash {
        time: 500,
        target: Target::Edge(0),
        additions: false,
        winner: ids[0],
        merged: vec![ids[1]],
        events: vec![(ids[1], 500)],
    };
    let project = fixture.view.project.clone();
    fixture.view.layer.add_set_clashes(&project, &[clash]);
    let issue = *fixture
        .view
        .layer
        .issues
        .iter()
        .find(|i| i.kind == IssueKind::SetsMerged)
        .expect("listed");
    assert_eq!((issue.time, issue.channel), (500, Some(ids[1])));
    assert_eq!(fixture.view.layer.issue_groups[6].len(), 1);
    assert_eq!(
        fixture.view.layer.merges[&(500, Some(ids[1]))].describe(),
        "Track 2 (normal-hitnormal) is mixed into the soft set, because Track 1 is the highest channel playing hitnormals here. Players who ignore beatmap hitsounds hear the soft skin sound."
    );
    // The base layer has no review, so it lists nothing.
    let mut base = Fixture::new(2);
    let project = base.view.project.clone();
    base.view.layer.add_set_clashes(&project, &[]);
    assert!(base.view.layer.issues.is_empty());
}

/// D-134: Track 2's hits at 500 and 1125 are merged under Track 1's normal set.
fn merged_fixture() -> Fixture {
    let mut fixture = Fixture::new(2).diff();
    fixture.view.project.channels[0].sample_set = SampleSet::Normal;
    let ids: Vec<_> = fixture.view.project.channels.iter().map(|c| c.id).collect();
    let clash = |time, target| hs_core::packing::SetClash {
        time,
        target: Target::Edge(target),
        additions: false,
        winner: ids[0],
        merged: vec![ids[1]],
        // 1126 is not on the lane, so it gets no mark.
        events: vec![(ids[1], time), (ids[1], 1126)],
    };
    let project = fixture.view.project.clone();
    fixture
        .view
        .layer
        .add_set_clashes(&project, &[clash(500, 0), clash(1125, 1)]);
    fixture
}

/// D-134: merged hits are marked on their lane and counted on their rack row, whose
/// mark steps through them.
#[test]
fn the_rack_marks_a_channel_whose_sample_set_merges() {
    let fixture = merged_fixture();
    let ids: Vec<_> = fixture.view.project.channels.iter().map(|c| c.id).collect();
    let layer = &fixture.view.layer;
    assert_eq!(
        layer.merged.keys().copied().collect::<Vec<_>>(),
        [(ids[1], 500), (ids[1], 1125)]
    );
    assert_eq!(
        layer.merged[&(ids[1], 500)].note(),
        "Plays in the normal set here, under Track 1"
    );
    assert_eq!(layer.merge_counts.get(&ids[1]), Some(&2));
    assert_eq!(
        layer.merge_counts.get(&ids[0]),
        None,
        "the winner is not marked"
    );

    let mut h = harness(fixture);
    assert!(h.query_by_label_contains("of Track 1 merged").is_none());
    h.get_by_label("2 hits of Track 2 merged into another sample set")
        .click();
    h.run_steps(2);
    assert!(matches!(h.state().acts[..], [Act::NextMerge(id)] if id == ids[1]));

    // The act steps through Track 2's merged hits after the playhead, wrapping round.
    let state = h.state_mut();
    let mut seeks = Vec::new();
    for position in [0.0, 500.0, 1125.0] {
        let mut intents = Vec::new();
        state
            .timeline
            .next_merge(&state.view, position, ids[1], &mut |i| intents.push(i));
        seeks.extend(intents.into_iter().filter_map(|i| match i {
            Intent::Transport(Transport::Seek { ms }) => Some(ms),
            _ => None,
        }));
    }
    assert_eq!(seeks, [500.0, 1125.0, 500.0]);
    assert_eq!(state.timeline.selection, [(ids[1], 500)].into());
    assert_eq!(state.timeline.channel, Some(ids[1]));
    assert_eq!(state.timeline.object, Some(Target::Edge(0)));
    assert_eq!(
        state.timeline.issue.map(|i| (i.time, i.kind)),
        Some((500, super::model::IssueKind::SetsMerged))
    );
}

/// design.md §12.6, §12.8: a difficulty's review lists notes on keys the kit lacks, at
/// moments heard there, and the moments where a sample gets cut short.
#[test]
fn the_issue_list_shows_missing_keys_and_samples_cut_short() {
    use super::model::IssueKind;
    let mut fixture = with_piano().diff();
    let missing = std::collections::BTreeMap::from([(2, vec![(500, 60), (500, 64), (9000, 61)])]);
    fixture.view.layer.add_sound_issues(&missing, &[1500]);
    let kinds: Vec<_> = fixture
        .view
        .layer
        .issues
        .iter()
        .filter(|i| matches!(i.kind, IssueKind::MissingKey | IssueKind::CutShort))
        .map(|i| (i.kind, i.time, i.channel))
        .collect();
    assert_eq!(
        kinds,
        [
            (IssueKind::MissingKey, 500, Some(2)),
            (IssueKind::CutShort, 1500, None),
        ],
        "one entry per moment, and none for notes the difficulty doesn't hear"
    );
    assert_eq!(fixture.view.layer.issue_groups[4].len(), 1);
    // Jumping to it selects the moment.
    let issue = fixture
        .view
        .layer
        .issues
        .iter()
        .copied()
        .find(|i| i.kind == IssueKind::MissingKey)
        .unwrap();
    let mut intents = Vec::new();
    fixture
        .timeline
        .select_issue(&fixture.view, issue, &mut |i| intents.push(i));
    assert_eq!(fixture.timeline.selection, [(2, 500)].into());
    // The base layer has no issue list.
    let mut base = with_piano();
    base.view.layer.add_sound_issues(&missing, &[1500]);
    assert!(base.view.layer.issues.is_empty());
}

/// §12.9: the import tab sends each change to the session, and pending hits draw as
/// ghosts on their lanes.
#[test]
fn the_import_tab_nudges_maps_imports_and_its_ghosts_draw() {
    use hs_core::SampleSource;
    use hs_core::midi::{Division, ImportSettings, SourceInfo, SourceKey, Summary, Timing};
    use hs_session::midi_import::{Choice, ImportChange, Row};
    let kick = SourceKey::Drum {
        track: 1,
        channel: 10,
        key: 36,
    };
    let piano = SourceKey::Instrument {
        track: 2,
        channel: 1,
        bank: 0,
        program: 0,
    };
    let import = crate::worker::ImportView {
        file_name: "song.mid".into(),
        format: 1,
        division: Division::Ticks(480),
        tracks: vec![(1, "Drums".into(), 4), (2, "Piano".into(), 2)],
        notes: 6,
        tempo_changes: 0,
        signatures: 1,
        length_ms: 4000.0,
        settings: ImportSettings::new(15.0),
        rows: vec![
            Row {
                info: SourceInfo {
                    key: kick,
                    name: "Bass Drum".into(),
                    notes: 4,
                    velocity: (100, 100),
                    keys: (36, 36),
                },
                choice: Choice::NewSample {
                    name: "Bass Drum".into(),
                    sample_set: SampleSet::Normal,
                    hitsound: Hitsound::Normal,
                    sample: SampleSource::SkinDefault,
                },
            },
            Row {
                info: SourceInfo {
                    key: piano,
                    name: "Piano · Acoustic Grand Piano".into(),
                    notes: 2,
                    velocity: (80, 100),
                    keys: (60, 64),
                },
                choice: Choice::NewInstrument {
                    name: "Piano".into(),
                    source: None,
                },
            },
        ],
        summary: Ok(Summary {
            hits: 4,
            notes: 2,
            mapped: 6,
            ..Summary::default()
        }),
        status: Default::default(),
        keep_linked: true,
        layer: None,
        map: Some("Band".into()),
        link: None,
        new_ids: [1].into(),
        ghosts: [(1, 500), (2, 500)].into(),
        grouped: [(2, 500)].into(),
    };
    let mut fixture = with_piano();
    fixture.view.import = Some(Arc::new(import));
    // The timeline draws the ghosts and the dimmed new row without trouble.
    let mut h = harness(fixture);
    h.run_steps(2);
    let fixture = std::mem::replace(h.state_mut(), with_piano());

    struct Dock {
        inspector: super::inspector::Inspector,
        fixture: Fixture,
        intents: Vec<Intent>,
    }
    let mut inspector = super::inspector::Inspector::default();
    inspector.tab = super::inspector::Tab::Midi;
    inspector.midi_maps = vec!["Band".into()];
    let dock = Dock {
        inspector,
        fixture,
        intents: Vec::new(),
    };
    let mut initialized = false;
    let mut h = Harness::builder()
        .with_size(vec2(360.0, 1400.0))
        .build_ui_state(
            move |ui, d: &mut Dock| {
                if !initialized {
                    theme::install(ui.ctx());
                    initialized = true;
                    return;
                }
                let mut intents = Vec::new();
                d.inspector.show(
                    ui,
                    &d.fixture.view,
                    &Arc::new(Vec::new()),
                    &mut d.fixture.timeline,
                    &d.fixture.clock,
                    true,
                    &mut |i| intents.push(i),
                );
                d.intents.extend(intents);
            },
            dock,
        );
    h.run_steps(3);
    let changes = |h: &Harness<'_, Dock>| -> Vec<ImportChange> {
        h.state()
            .intents
            .iter()
            .filter_map(|i| match i {
                Intent::Job(Job::MidiImport(change)) => Some(change.clone()),
                _ => None,
            })
            .collect()
    };
    h.get_by_label("+1").click();
    h.run_steps(2);
    assert_eq!(
        changes(&h),
        [ImportChange::Timing(Timing {
            offset_ms: 1.0,
            ..Timing::default()
        })]
    );
    // The piano row's target: skip it.
    h.get(egui_kittest::kittest::By::new().value("New instrument channel"))
        .click();
    h.run_steps(2);
    h.get_by_label("Skip").click();
    h.run_steps(2);
    assert_eq!(
        changes(&h).last(),
        Some(&ImportChange::Row {
            source: piano,
            choice: Choice::Skip
        })
    );
    // D-118: an instrument row picks a kit from a menu, not only by a drop, and Import
    // stays pinned in view below the scrolling choices.
    let _ = h.get_by_label("Kit");
    assert!(h.get_by_label_contains("Import").rect().bottom() <= 1400.0);
    // §12.9: the rows save as a named mapping, and a saved one can be dropped again.
    h.get_by_label_contains("Save as").click();
    h.run_steps(2);
    h.get(
        egui_kittest::kittest::By::new()
            .role(egui::accesskit::Role::ComboBox)
            .value("Band"),
    )
    .click();
    h.run_steps(2);
    h.get_by_label("None").click();
    h.run_steps(2);
    let maps: Vec<_> = h
        .state()
        .intents
        .iter()
        .filter_map(|i| match i {
            Intent::Job(Job::SaveMidiMap(name)) => Some(format!("save {name}")),
            Intent::Job(Job::UseMidiMap(name)) => Some(format!("use {name:?}")),
            _ => None,
        })
        .collect();
    assert_eq!(maps, ["save Band", "use None"]);
    let import_button = h
        .get_all_by_role(egui::accesskit::Role::Button)
        .find(|node| {
            node.accesskit_node()
                .label()
                .is_some_and(|l| l.ends_with("Import"))
        })
        .expect("the Import button");
    import_button.click();
    h.run_steps(2);
    h.get_by_label("Cancel").click();
    h.run_steps(2);
    let jobs: Vec<_> = h
        .state()
        .intents
        .iter()
        .filter(|i| matches!(i, Intent::Job(Job::CommitMidi | Job::CancelMidi)))
        .map(|i| matches!(i, Intent::Job(Job::CommitMidi)))
        .collect();
    assert_eq!(jobs, [true, false]);
}

/// §13.5: the hitsound import tab sends each change to the session, lists why each
/// sound has its slot, and keeps Import in view; its hits draw as ghosts.
#[test]
fn the_hitsound_import_tab_changes_rows_and_imports() {
    use hs_core::import::plan::{Check, DiffReason, Home, PartKey, PartSound, Row, RowKey};
    use hs_core::import::source::{Mode, SliderBodies};
    use hs_session::hs_import::{HsChange, Target};
    let key = |part: usize, hitsound| RowKey {
        part: PartKey {
            sound: PartSound::Audio(part),
            hitsound,
        },
        layer_volume: None,
    };
    let (tom, hat) = (key(0, Hitsound::Clap), key(1, Hitsound::Whistle));
    let row = |key: RowKey, name: &str, set, home| crate::worker::HsRowView {
        row: Row {
            key,
            set,
            home,
            sample: Some(format!("{name}.wav")),
            name: name.into(),
            volume: 1.0,
            events: vec![500, 1000],
            mixes: 1,
            unresolved: false,
            off_volume: 0,
            skipped: false,
        },
        target: Target::New,
    };
    let import = crate::worker::HsImportView {
        file_name: "map [Hitsounds].osu".into(),
        path: "map [Hitsounds].osu".into(),
        label: "Hitsounds".into(),
        mode: Mode::Standard,
        rows: vec![
            row(
                tom,
                "drum-hitclap2",
                SampleSet::Drum,
                Home::Alone {
                    count: 3,
                    moved: vec![],
                },
            ),
            row(
                hat,
                "soft-hitwhistle",
                SampleSet::Soft,
                Home::Alone {
                    count: 113,
                    moved: vec![(SampleSet::Drum, 8)],
                },
            ),
        ],
        instruments: Vec::new(),
        rack_entries: vec![
            hs_core::import::plan::RackEntry::Row(tom),
            hs_core::import::plan::RackEntry::Row(hat),
        ],
        group_keysounds: true,
        detected_keysounds: 0,
        overflow_keysounds: 0,
        broken: Vec::new(),
        check: Some(Check {
            total: 4,
            matched: 3,
            close: Vec::new(),
            different: vec![(
                1000,
                DiffReason::WrongSet {
                    expected: SampleSet::Drum,
                    got: SampleSet::Soft,
                    sound: Hitsound::Clap,
                },
            )],
            silent_normals: 0,
        }),
        mixes: vec![(
            "drum-hitwhistle3.wav".into(),
            vec![
                ("drum-hitclap2".into(), 1.0),
                ("soft-hitwhistle".into(), 0.8),
            ],
            0.03,
        )],
        replace_volume: true,
        volume_points: 2,
        project_has_volume: false,
        reorder_existing: false,
        existing_order_conflict: true,
        override_candidates: vec![("map [Gimmick].osu".into(), "Gimmick".into())],
        override_diffs: Default::default(),
        override_summary: Vec::new(),
        extra_channels: 0,
        bodies: SliderBodies::default(),
        import_slider_bodies: true,
        slider_body_count: 0,
        slider_file_count: 0,
        unreadable: Vec::new(),
        copy_failed: Vec::new(),
        settings: Default::default(),
        merged: Vec::new(),
        sources: Vec::new(),
        new_ids: [3, 4].into(),
        ghosts: [(1, 500)].into(),
        hits: 4,
        has_changes: true,
    };
    let mut fixture = with_piano();
    fixture.view.hs_import = Some(Arc::new(import));
    let mut h = harness(fixture);
    h.run_steps(2);
    let fixture = std::mem::replace(h.state_mut(), with_piano());
    assert_eq!(fixture.view.ghost(&(1, 500)), Some(false));
    assert!(fixture.view.pending_channel(3));

    struct Dock {
        inspector: super::inspector::Inspector,
        fixture: Fixture,
        intents: Vec<Intent>,
    }
    let mut inspector = super::inspector::Inspector::default();
    inspector.tab = super::inspector::Tab::Hitsounds;
    let dock = Dock {
        inspector,
        fixture,
        intents: Vec::new(),
    };
    let mut initialized = false;
    let mut h = Harness::builder()
        .with_size(vec2(360.0, 1400.0))
        .build_ui_state(
            move |ui, d: &mut Dock| {
                if !initialized {
                    theme::install(ui.ctx());
                    initialized = true;
                    return;
                }
                let mut intents = Vec::new();
                d.inspector.show(
                    ui,
                    &d.fixture.view,
                    &Arc::new(Vec::new()),
                    &mut d.fixture.timeline,
                    &d.fixture.clock,
                    true,
                    &mut |i| intents.push(i),
                );
                d.intents.extend(intents);
            },
            dock,
        );
    h.run_steps(3);
    let changes = |h: &Harness<'_, Dock>| -> Vec<HsChange> {
        h.state()
            .intents
            .iter()
            .filter_map(|i| match i {
                Intent::Job(Job::HsImport(change)) => Some(change.clone()),
                _ => None,
            })
            .collect()
    };
    // Why the hat is on Soft whistle, and the check's headline.
    let _ = h.get_by_label_contains("alone 113× on Soft whistle; moved to Drum 8×");
    // In the pinned headline and in the summary.
    assert_eq!(
        h.get_all_by_label_contains("3 of 4 hits rebuild exactly")
            .count(),
        2
    );
    // Raise the hat above the tom.
    h.get_all_by_label("Higher priority")
        .nth(1)
        .expect("the hat's arrow")
        .click();
    h.run_steps(2);
    assert_eq!(
        changes(&h),
        [HsChange::MoveRackEntry {
            entry: hs_core::import::plan::RackEntry::Row(hat),
            delta: -1,
        }]
    );
    // Put the tom on Soft clap.
    h.get(egui_kittest::kittest::By::new().value("Drum Clap"))
        .click();
    h.run_steps(2);
    h.get_by_label("Soft Clap").click();
    h.run_steps(2);
    assert_eq!(
        changes(&h).last(),
        Some(&HsChange::Home {
            part: tom.part,
            set: SampleSet::Soft
        })
    );
    // Skip the hat.
    h.get_all(egui_kittest::kittest::By::new().value("New channel"))
        .nth(1)
        .expect("the hat's target")
        .click();
    h.run_steps(2);
    h.get_by_label("Skip").click();
    h.run_steps(2);
    assert_eq!(
        changes(&h).last(),
        Some(&HsChange::Skip {
            row: hat,
            skip: true
        })
    );
    // Reorder existing channels checkbox sends ReorderExisting(true).
    h.get_by_label("Reorder existing channels to match imported priority")
        .click();
    h.run_steps(2);
    assert_eq!(changes(&h).last(), Some(&HsChange::ReorderExisting(true)));
    // Import stays pinned in view below the scrolling rows. The tab is called Import
    // too; the button comes after it.
    let import_button = h
        .get_all_by_role(egui::accesskit::Role::Button)
        .rfind(|node| {
            node.accesskit_node()
                .label()
                .is_some_and(|l| l.ends_with("Import"))
        })
        .expect("the Import button");
    assert!(import_button.rect().bottom() <= 1400.0);
    import_button.click();
    h.run_steps(2);
    h.get_by_label("Cancel").click();
    h.run_steps(2);
    let jobs: Vec<_> = h
        .state()
        .intents
        .iter()
        .filter(|i| matches!(i, Intent::Job(Job::CommitHs | Job::CancelHs)))
        .map(|i| matches!(i, Intent::Job(Job::CommitHs)))
        .collect();
    assert_eq!(jobs, [true, false]);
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

#[test]
fn os_drop_reaches_rack_when_browser_is_closed() {
    let dir = tempfile::tempdir().unwrap();
    let kick = dir.path().join("kick.wav");
    std::fs::write(&kick, b"wav").unwrap();
    let fixture = Fixture::new(1);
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
    };
    let mut editor = super::Editor::new(None);
    editor.browser_open = false;
    editor.inspector_open = false;
    struct HarnessState {
        editor: super::Editor,
        snapshot: Snapshot,
        clock: Clock,
        intents: Vec<Intent>,
    }
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1000.0, 600.0))
        .build_state(
            |ctx, s: &mut HarnessState| {
                // Install fonts on the first empty pass, then draw Editor on subsequent frames.
                if ctx.cumulative_pass_nr() == 0 {
                    theme::install(ctx);
                    return;
                }
                let view = s.snapshot.active.as_deref().unwrap();
                s.editor.show(
                    ctx,
                    &s.snapshot,
                    view,
                    &s.clock,
                    true,
                    true,
                    false,
                    &mut |intent| {
                        s.intents.push(intent);
                    },
                );
            },
            HarnessState {
                editor,
                snapshot: state,
                clock: fixture.clock,
                intents: Vec::new(),
            },
        );
    h.run_steps(2);
    let target = h.get_by_label("Track 1").rect().center();
    h.state_mut().editor.os_drop = Some(super::OsDrop {
        pos: target,
        files: vec![kick.clone()],
    });
    h.step();
    assert!(
        h.state().intents.iter().any(|intent| matches!(
            intent,
            Intent::Job(Job::UseSample { channel: Some(1), path: Some(p) }) if *p == kick
        )),
        "expected UseSample on row 1 with Browser closed"
    );
}

#[test]
fn pending_import_rows_in_rack_are_non_interactive() {
    let mut fixture = Fixture::new(1);
    let pending_id = fixture.view.project.next_channel_id;
    let ch = Channel::new(pending_id, "New Kick", SampleSet::Drum, Hitsound::Normal);
    fixture.view.project.add_channel(ch);
    fixture.view.layer = Layer::new(&fixture.view.project, None, BeatGrid::default(), None, None);
    fixture.view.import = Some(Arc::new(crate::worker::ImportView {
        file_name: "drums.mid".into(),
        format: 1,
        division: hs_core::midi::Division::Ticks(480),
        tracks: Vec::new(),
        notes: 0,
        tempo_changes: 0,
        signatures: 0,
        length_ms: 0.0,
        settings: hs_core::midi::ImportSettings::new(15.0),
        rows: Vec::new(),
        summary: Ok(hs_core::midi::Summary::default()),
        status: hs_session::ImportStatus::default(),
        keep_linked: false,
        layer: None,
        map: None,
        link: None,
        new_ids: [pending_id].into(),
        ghosts: Default::default(),
        grouped: Default::default(),
    }));
    let mut h = harness(fixture);
    let row1 = h.state().geometry().row(1, 0.0);
    let row_center = pos2(h.state().geometry().rail.center().x, row1.center().y);
    click(&mut h, row_center, PointerButton::Primary, Modifiers::NONE);
    assert_ne!(
        h.state().timeline.channel,
        Some(pending_id),
        "clicking a pending 'new' import row must not select it"
    );
    assert!(h.state().edits.is_empty());
}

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
    h.state_mut().timeline.rail.drop = Some(super::OsDrop {
        pos: body1,
        files: vec![sample.clone()],
    });
    h.run_steps(2);
    assert!(
        h.state().timeline.rail.drop.is_none(),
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
    use super::inspector::{Inspector, Tab};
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
        inspector: super::inspector::Inspector,
        fixture: Fixture,
    }
    let mut inspector = super::inspector::Inspector::default();
    inspector.tab = super::inspector::Tab::Review;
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

// UX & onboarding, Phase 2 (D-154 to D-159).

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
    timeline.guide_diff = Some("easy.osu".into());
    assert_eq!(
        guide(&timeline),
        Some(("easy.osu".to_owned(), vec![500, 1000]))
    );
    timeline.guide_diff = Some(String::new());
    assert_eq!(guide(&timeline), None);
    // A difficulty that is gone falls back to the busiest.
    timeline.guide_diff = Some("gone.osu".into());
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
    h.state_mut().timeline.guide_diff = Some(String::new());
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
    fixture.timeline.guide_diff = Some("easy.osu".into());
    let (marks, kiai) = fixture.timeline.cues(&fixture.view);
    assert_eq!((marks, kiai), (&[8_000][..], &[][..]));
    assert_eq!(seek(&mut fixture), Some(8_000.0));
    fixture.timeline.guide_diff = Some(String::new());
    let (marks, kiai) = fixture.timeline.cues(&fixture.view);
    assert_eq!((marks, kiai), (&[100][..], &[(0, 50)][..]));
    assert_eq!(seek(&mut fixture), Some(100.0));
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
    let labels = super::paint::tempo_labels(&fixture.view, 15_000.0, 40_000.0);
    let text: Vec<_> = labels.iter().map(|l| (l.time, l.text.as_str())).collect();
    assert_eq!(text, [(20_000.0, "180 BPM"), (30_000.0, "120 BPM")]);
    assert_eq!(labels[0].bar_ms, 4.0 * 1000.0 / 3.0);
    // From the start every red line is compared with the one before, the first shows.
    let labels = super::paint::tempo_labels(&fixture.view, 0.0, 40_000.0);
    assert_eq!(labels.len(), 3);
    assert_eq!(labels[0].text, "120 BPM");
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

/// D-158: Stem stays clickable without a stem and then offers to make one.
#[test]
fn stem_button_offers_to_separate_or_import_when_there_is_no_stem() {
    let mut fixture = Fixture::new(1);
    fixture.timeline.model_ready = true;
    fixture.timeline.runtime_ready = true;
    let mut h = harness(fixture);
    h.step();
    h.get_by_label("Stem").click();
    h.run_steps(3);
    assert!(h.query_by_label("Set up drums model…").is_none());
    h.get_by_label("Separate drums from song").click();
    h.run_steps(2);
    assert_eq!((h.state().separations, h.state().stem_imports), (1, 0));

    // Without the model the menu points to App settings, and importing still works.
    let mut fixture = Fixture::new(1);
    fixture.timeline.runtime_ready = true;
    let mut h = harness(fixture);
    h.step();
    h.get_by_label("Stem").click();
    h.run_steps(3);
    assert!(h.query_by_label("Separate drums from song").is_none());
    let _ = h.get_by_label("Set up drums model…");
    h.get_by_label("Import drum stem…").click();
    h.run_steps(2);
    assert_eq!((h.state().separations, h.state().stem_imports), (0, 1));
}

/// D-158: while drums are being separated the Stem menu shows that and offers to cancel,
/// and neither starts another separation nor imports a stem over the result.
#[test]
fn stem_menu_shows_a_running_separation_and_cancels_it() {
    let mut fixture = Fixture::new(1);
    fixture.timeline.model_ready = true;
    fixture.timeline.runtime_ready = true;
    fixture.timeline.separating = true;
    let mut h = harness(fixture);
    h.step();
    h.get_by_label("Stem").click();
    h.run_steps(3);
    let _ = h.get_by_label("Separating drums…");
    assert!(h.query_by_label("Separate drums from song").is_none());
    assert!(
        h.get_by_label("Import drum stem…")
            .accesskit_node()
            .is_disabled(),
        "importing a stem would be overwritten by the separation"
    );
    h.get_by_label_contains("Cancel").click();
    h.run_steps(2);
    let state = h.state();
    assert_eq!(
        (
            state.separations,
            state.stem_imports,
            state.separation_cancels
        ),
        (0, 0, 1)
    );
}

/// D-158: without ONNX Runtime the Stem menu says why it can't separate, as Project
/// settings does, and importing a stem still works.
#[test]
fn stem_menu_explains_a_missing_runtime() {
    let mut fixture = Fixture::new(1);
    fixture.timeline.model_ready = true;
    let mut h = harness(fixture);
    h.step();
    h.get_by_label("Stem").click();
    h.run_steps(3);
    let expected = if cfg!(windows) {
        "ONNX Runtime (onnxruntime.dll) is missing next to hitsounds-rs."
    } else if cfg!(target_os = "macos") {
        "ONNX Runtime (libonnxruntime.dylib) is missing from hitsounds-rs."
    } else {
        "ONNX Runtime (libonnxruntime.so) is missing next to hitsounds-rs."
    };
    let _ = h.get_by_label(expected);
    assert!(
        h.get_by_label("Separate drums from song")
            .accesskit_node()
            .is_disabled()
    );
    assert!(h.query_by_label("Set up drums model…").is_none());
    h.get_by_label("Import drum stem…").click();
    h.run_steps(2);
    assert_eq!((h.state().separations, h.state().stem_imports), (0, 1));
}

/// D-157: the slot matrix names the other channels on a slot in rack order, and a
/// narrow rack's pill spells the slot in two letters.
#[test]
fn slot_sharers_are_the_other_channels_in_rack_order() {
    let channel = |id, name: &str, set, sound| Channel::new(id, name.to_owned(), set, sound);
    let channels = [
        channel(1, "Kick", SampleSet::Drum, Hitsound::Normal),
        channel(2, "Snare", SampleSet::Drum, Hitsound::Normal),
        channel(3, "Hat", SampleSet::Soft, Hitsound::Whistle),
    ];
    let names = |on: &Channel, set, sound| -> Vec<String> {
        super::rail::slot_sharers(&channels, on, set, sound)
            .iter()
            .map(|c| c.name.clone())
            .collect()
    };
    assert_eq!(
        names(&channels[2], SampleSet::Drum, Hitsound::Normal),
        ["Kick", "Snare"]
    );
    assert_eq!(
        names(&channels[0], SampleSet::Drum, Hitsound::Normal),
        ["Snare"]
    );
    assert!(names(&channels[2], SampleSet::Soft, Hitsound::Whistle).is_empty());
    for (set, sound, code) in [
        (SampleSet::Drum, Hitsound::Normal, "D·N"),
        (SampleSet::Normal, Hitsound::Clap, "N·C"),
        (SampleSet::Soft, Hitsound::Whistle, "S·W"),
        (SampleSet::Soft, Hitsound::Finish, "S·F"),
    ] {
        assert_eq!(super::rail::slot_code(set, sound), code);
    }
}

/// The whole workspace in a harness, with the intents it sent.
struct Workspace {
    editor: super::Editor,
    state: Snapshot,
    clock: Clock,
    intents: Vec<Intent>,
    /// The app mark, once the title bar has been drawn.
    logo: Option<egui::TextureHandle>,
}

fn workspace(fixture: Fixture, editor: super::Editor) -> Harness<'static, Workspace> {
    workspace_at(fixture, editor, vec2(1280.0, 720.0), false)
}

/// [`workspace`] in a window of `size`, under the app's title bar and over its status
/// bar when `shell` is set.
fn workspace_at(
    fixture: Fixture,
    editor: super::Editor,
    size: egui::Vec2,
    shell: bool,
) -> Harness<'static, Workspace> {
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
    };
    let mut installed = false;
    let mut h = Harness::builder()
        .with_size(size)
        .with_step_dt(1.0 / 120.0)
        .build_state(
            move |ctx, app: &mut Workspace| {
                if !installed {
                    theme::install(ctx);
                    installed = true;
                    return;
                }
                let view = app.state.active.clone().expect("a project");
                let mut sent = Vec::new();
                if shell {
                    use crate::{views, widgets::Hint};
                    let logo = app.logo.get_or_insert_with(|| {
                        ctx.load_texture(
                            "logo",
                            egui::ColorImage::example(),
                            egui::TextureOptions::LINEAR,
                        )
                    });
                    let status = app.editor.status(&view);
                    let hint = Hint::new(status.tool.summary());
                    views::title_bar(
                        ctx,
                        logo,
                        &views::Shell {
                            state: Some(&app.state),
                            available: true,
                            custom_frame: true,
                            editor: Some(status),
                            exporting: false,
                            separating: false,
                            hint: &hint,
                        },
                        &mut |i| sent.push(i),
                    );
                    views::status(
                        ctx,
                        Some(&app.state),
                        None,
                        true,
                        Some(("", status)),
                        &mut |i| sent.push(i),
                    );
                }
                // As the app does, unless a text field has the keyboard.
                let focus = ctx.memory(|memory| memory.focused());
                if !focus.is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some()) {
                    app.editor
                        .keys(ctx, &view, &app.clock, &mut |i| sent.push(i));
                }
                app.editor.show(
                    ctx,
                    &app.state,
                    &view,
                    &app.clock,
                    true,
                    true,
                    false,
                    &mut |i| sent.push(i),
                );
                app.intents.extend(sent);
            },
            Workspace {
                editor,
                state,
                clock: fixture.clock,
                intents: Vec::new(),
                logo: None,
            },
        );
    h.run_steps(3);
    h
}

/// D-158: a count in *How the base layer lands here* filters the issues below it, and
/// a second click clears the filter.
#[test]
fn review_counts_toggle_the_issue_filter() {
    use super::model::IssueKind;
    let fixture = Fixture::new(2).diff();
    let mut editor = super::Editor::new(None);
    editor.layer_changed(true);
    let mut h = workspace(fixture, editor);
    assert!(h.state().editor.inspector.filter.is_none());
    h.get_by_label("Filter issues to Empty").click();
    h.run_steps(2);
    assert!(h.state().editor.inspector.filter == Some(IssueKind::Empty));
    h.get_by_label("Filter issues to Custom ticks").click();
    h.run_steps(2);
    assert!(h.state().editor.inspector.filter == Some(IssueKind::Tick));
    h.get_by_label("Filter issues to Custom ticks").click();
    h.run_steps(2);
    assert!(h.state().editor.inspector.filter.is_none());
}

/// D-159: a click on the toolbar timecode opens a jump box; Enter seeks to what was typed
/// and Escape cancels.
#[test]
fn the_timecode_jumps_to_a_typed_time() {
    let fixture = Fixture::new(1);
    let mut h = workspace(fixture, super::Editor::new(None));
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

/// Checks one workspace for design.md §15.3: everything on screen, no control over
/// another, and every docked panel's controls inside that panel.
fn check_workspace(problems: &mut crate::layout_check::Problems, h: &Harness<'_, Workspace>) {
    use crate::layout_check::placed;
    use egui::containers::panel::PanelState;
    let widgets = placed(h);
    let window = h.ctx.content_rect();
    problems.on_screen(&widgets, window.size());
    problems.apart(&widgets, window);
    use egui::Id;
    for (id, what) in [
        (Id::new("header"), "title bar"),
        (Id::new("toolbar"), "toolbar"),
        (Id::new("layer-bar"), "layer strip"),
        (Id::new("library-pane"), "Browser"),
        (Id::new("inspector-pane"), "inspector"),
        (Id::new("piano-roll"), "piano roll"),
        (Id::new("status"), "status bar"),
    ] {
        if let Some(panel) = PanelState::load(&h.ctx, id) {
            problems.inside(&widgets, panel.rect, what);
        }
    }
}

/// design.md §15.3, §15.6: a difficulty layer with Difficulty review open, under the
/// title bar, fits in every language at the default window and the D-63 minimum: the
/// toolbar folds its words by the room they need, the rail's Song / Stem switch and
/// Use shared button keep to the rail, and nothing runs past its panel.
#[test]
fn difficulty_workspace_fits_in_every_language() {
    use super::{Panel, Words};
    use crate::{i18n::Locale, layout_check};
    layout_check::every_locale(|locale, size| {
        let mut problems = layout_check::Problems::new("Difficulty review", locale, size);
        let mut fixture = Fixture::new(2).diff();
        // Its own hit volume, so the rail shows Use shared.
        fixture.view.project.diffs[0].volume = Some(Default::default());
        let mut editor = super::Editor::new(None);
        editor.layer_changed(true);
        editor.set_panel(Panel::Review, true);
        let mut h = workspace_at(fixture, editor, size, true);
        // The toolbar settles on its words within a few frames.
        h.run_steps(6);
        check_workspace(&mut problems, &h);
        let words = h.state().editor.words.words;
        // English spells out every word, panel names included, at the default size.
        if locale == Locale::En && size.x >= theme::INITIAL_WIDTH && words < Words::Panels {
            problems.fail(format_args!("the toolbar dropped words: {words:?}"));
        }
        for key in ["rail-song", "rail-stem", "rail-use-shared"] {
            let text = crate::i18n::t(key);
            if h.query_by_label(&text).is_none() {
                problems.fail(format_args!("{key} ({text:?}) is not drawn"));
            }
        }
        problems.into_report()
    });
}

/// design.md §15.3: the piano roll header's fit forgets the widths it saw on the Base
/// layer when a difficulty layer, which has no Guide picker, takes its place. In a
/// 900 px window the Base header folds every step, the Fold button's word included,
/// while a difficulty layer's has room for that word, so it must get it back.
#[test]
fn piano_header_unfolds_after_switching_from_base_to_a_difficulty() {
    use super::Panel;
    let size = vec2(900.0, 560.0);
    let open = |editor: &mut super::Editor| {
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
    let mut editor = super::Editor::new(None);
    open(&mut editor);
    let mut h = workspace_at(base, editor, size, true);
    h.run_steps(6);
    assert_eq!(
        h.state().editor.piano.header_level(),
        3,
        "the Base layer's header folds every step at {size:?}"
    );
    // A fresh workspace on the difficulty layer, for the fit to match.
    let mut editor = super::Editor::new(None);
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

/// design.md §15.3, §15.6: the Base layer with Channel settings and the piano roll
/// open on an instrument fits in every language at both window sizes.
#[test]
fn piano_roll_workspace_fits_in_every_language() {
    use super::Panel;
    use crate::layout_check;
    layout_check::every_locale(|locale, size| {
        let mut problems = layout_check::Problems::new("Piano roll", locale, size);
        let mut editor = super::Editor::new(None);
        editor.timeline.channel = Some(2);
        editor.piano.fold.insert(2, false);
        editor.set_panel(Panel::Piano, true);
        editor.set_panel(Panel::Channel, true);
        // A difficulty to pick as the Base layer's Guide.
        let mut fixture = with_piano();
        fixture
            .view
            .project
            .diffs
            .push(DiffProfile::new("hard.osu", "Hard"));
        fixture.view.available_diffs.push("hard.osu".into());
        let mut h = workspace_at(fixture, editor, size, true);
        h.run_steps(6);
        if h.state().editor.piano.layout.is_none() {
            problems.fail(format_args!("the piano roll shows no instrument"));
        }
        // The header folds only when short of room: English keeps every word at the
        // default size.
        let caption = crate::i18n::t("piano-check-against");
        if locale == crate::i18n::Locale::En
            && size.x >= theme::INITIAL_WIDTH
            && h.query_by_label(&caption).is_none()
        {
            problems.fail(format_args!("the header folded away {caption:?}"));
        }
        check_workspace(&mut problems, &h);
        problems.into_report()
    });
}

/// design.md §15.3: a rack with a group header, and Channel settings on a channel whose
/// *when stacked* rule is Mix in, fit in every language (D-177, D-178).
#[test]
fn groups_and_the_stacked_rule_fit_in_every_language() {
    use super::Panel;
    use crate::layout_check;
    layout_check::every_locale(|locale, size| {
        let mut problems = layout_check::Problems::new("Groups and When stacked", locale, size);
        let mut fixture = Fixture::new(3);
        let members = vec![
            fixture.view.project.channels[1].id,
            fixture.view.project.channels[2].id,
        ];
        fixture
            .view
            .project
            .apply(&Edit::AddGroup {
                name: "Drums".into(),
                channels: members,
            })
            .unwrap();
        fixture.view.project.channels[0].stacked = hs_core::Stacked::Mix;
        fixture.view.layer =
            Layer::new(&fixture.view.project, None, BeatGrid::default(), None, None);
        let mut editor = super::Editor::new(None);
        editor.timeline.channel = Some(fixture.view.project.channels[0].id);
        editor.set_panel(Panel::Channel, true);
        let mut h = workspace_at(fixture, editor, size, true);
        h.run_steps(6);
        check_workspace(&mut problems, &h);
        for key in [
            "channel-when-stacked",
            "channel-stacked-keep",
            "channel-stacked-drop",
            "channel-stacked-mix",
        ] {
            let text = crate::i18n::t(key);
            if h.query_by_label(&text).is_none() {
                problems.fail(format_args!("{key} ({text:?}) is not drawn"));
            }
        }
        let fold = crate::i18n::tf("rail-group-fold", &[("group", "Drums".into())]);
        if h.query_by_label(&fold).is_none() {
            problems.fail(format_args!("the group header ({fold:?}) is not drawn"));
        }
        problems.into_report()
    });
}

/// design.md §15.3: the Clips strip and the pattern editor fit in every language at
/// both window sizes (D-181).
#[test]
fn clips_and_the_pattern_editor_fit_in_every_language() {
    use crate::layout_check;
    layout_check::every_locale(|locale, size| {
        let mut problems = layout_check::Problems::new("Pattern editor", locale, size);
        let fixture = with_clip();
        let pattern = fixture.view.project.patterns[0].clone();
        let mut editor = super::Editor::new(None);
        editor.timeline.clips.open(&pattern);
        let mut h = workspace_at(fixture, editor, size, true);
        h.run_steps(6);
        let widgets = crate::layout_check::placed(&h);
        problems.on_screen(&widgets, h.ctx.content_rect().size());
        for key in ["pattern-name", "pattern-length", "pattern-snap"] {
            let text = crate::i18n::t(key);
            if h.query_all_by_label(&text).next().is_none() {
                problems.fail(format_args!("{key} ({text:?}) is not drawn"));
            }
        }
        let cell = crate::i18n::tf(
            "pattern-cell",
            &[
                ("channel", "Track 1".into()),
                ("beat", 1.into()),
                ("step", 1.into()),
            ],
        );
        if h.query_by_label(&cell).is_none() {
            problems.fail(format_args!("the first step cell ({cell:?}) is not drawn"));
        }
        if h.query_by_label(&crate::i18n::t("clips-strip")).is_none() {
            problems.fail(format_args!("the Clips strip is not drawn"));
        }
        problems.into_report()
    });
}

/// D-179: Channel settings opens a channel's level curve on the Volume lane.
#[test]
fn volume_over_time_opens_the_channels_level_curve() {
    use super::Panel;
    let fixture = Fixture::new(2);
    let id = fixture.view.project.channels[1].id;
    let mut editor = super::Editor::new(None);
    editor.timeline.channel = Some(id);
    editor.set_panel(Panel::Channel, true);
    let mut h = workspace(fixture, editor);
    h.run_steps(3);
    h.get_by_label_contains("Volume curve").click();
    h.run_steps(3);
    let opened = h
        .state()
        .intents
        .iter()
        .any(|intent| matches!(intent, Intent::Editor(Act::EditLevel(Some(c))) if *c == id));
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
            .any(|act| matches!(act, Act::EditLevel(None))),
        "Done goes back to the hit volume"
    );
}

/// The Channel settings' *When stacked* switch sets the channel's rule (D-178).
#[test]
fn the_when_stacked_switch_sets_the_rule() {
    use super::Panel;
    let fixture = Fixture::new(2);
    let id = fixture.view.project.channels[1].id;
    let mut editor = super::Editor::new(None);
    editor.timeline.channel = Some(id);
    editor.set_panel(Panel::Channel, true);
    let mut h = workspace(fixture, editor);
    h.run_steps(3);
    h.get_by_label("Mix in").click();
    h.run_steps(3);
    let set = h.state().intents.iter().any(|intent| {
        matches!(intent, Intent::Job(Job::Edit(Edit::SetChannel { id: c, props }))
            if *c == id && props.stacked == hs_core::Stacked::Mix)
    });
    assert!(set, "a SetChannel with the Mix rule was sent");
}

/// design.md §15.3, §15.6: Project settings fits inside MODAL_WIDTH in every language
/// at both window sizes.
#[test]
fn project_settings_fit_in_every_language() {
    use crate::{app::Dialog, layout_check, views};
    layout_check::every_locale(|locale, size| {
        let mut problems = layout_check::Problems::new("Project settings", locale, size);
        let mut h = workspace_at(
            Fixture::new(2).diff(),
            super::Editor::new(None),
            size,
            false,
        );
        // Draw the modal alone over the same project.
        let state = &h.state().state;
        let state = Snapshot {
            settings: state.settings.clone(),
            skin_ready: true,
            model_ready: false,
            made_model: None,
            runtime_ready: true,
            recent_exists: Vec::new(),
            songs_dir: None,
            songs_detected: false,
            projects_ready: true,
            warning: None,
            active: state.active.clone(),
            library: None,
            library_status: Vec::new(),
            soundfonts: Arc::default(),
        };
        let mut logo = None;
        let mut modal = Harness::builder().with_size(size).build_ui(move |ui| {
            let ctx = ui.ctx().clone();
            let Some(logo) = &logo else {
                theme::install(&ctx);
                logo = Some(ctx.load_texture(
                    "logo",
                    egui::ColorImage::example(),
                    egui::TextureOptions::LINEAR,
                ));
                return;
            };
            views::dialog(
                &ctx,
                Dialog::Project,
                Some(&state),
                true,
                false,
                true,
                logo,
                &crate::update::Status::default(),
                &mut |_| {},
            );
        });
        modal.run_steps(4);
        h.run_steps(1);
        let area = modal
            .ctx
            .memory(|m| m.area_rect(egui::Id::new(("dialog", Dialog::Project))))
            .expect("the modal was drawn");
        let margin = theme::overlay().total_margin();
        let content = Rect::from_min_max(
            area.min + vec2(margin.left, margin.top),
            area.max - vec2(margin.right, margin.bottom),
        );
        if content.width() > theme::MODAL_WIDTH + 0.5 {
            problems.fail(format_args!("the modal grew to {:.1} px", content.width()));
        }
        let widgets = layout_check::placed(&modal);
        problems.on_screen(&widgets, size);
        problems.inside(&widgets, content, "modal");
        problems.apart(&widgets, content);
        problems.into_report()
    });
}

/// Runs one editor act on `fixture`'s view, applying the edits it sends.
fn act(fixture: &mut Fixture, editor: &mut super::Editor, act: Act) -> Vec<Intent> {
    let mut intents = Vec::new();
    editor.act(act, &fixture.view, &fixture.clock, 0.0, true, &mut |i| {
        intents.push(i)
    });
    for intent in &intents {
        if let Intent::Job(Job::Edit(edit)) = intent {
            fixture.apply(edit);
            editor.timeline.adopt(&fixture.view);
        }
    }
    intents
}

/// D-183: New pattern lays an empty four-beat pattern from the playhead's beat and opens
/// the pattern editor once the project has it.
#[test]
fn a_new_pattern_starts_at_the_playhead_and_opens_its_editor() {
    let mut fixture = Fixture::new(2);
    fixture.clock.position_ms = 1_100.0;
    let mut editor = super::Editor::new(None);
    act(&mut fixture, &mut editor, Act::NewPattern);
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
    let intents = act(&mut diff, &mut super::Editor::new(None), Act::NewPattern);
    assert!(diff.view.project.patterns.is_empty());
    assert!(matches!(intents.as_slice(), [Intent::Notice(_)]));
}

#[test]
fn make_pattern_from_the_menu_takes_the_selection() {
    let mut fixture = Fixture::new(2);
    let mut editor = super::Editor::new(None);
    editor.timeline.selection = [(1, 500), (2, 1125)].into();
    act(&mut fixture, &mut editor, Act::MakePattern);
    assert_eq!(fixture.view.project.patterns.len(), 1);
    assert!(editor.timeline.selection.is_empty());
    // Nothing selected: a notice says what to do.
    let intents = act(&mut fixture, &mut editor, Act::MakePattern);
    assert!(matches!(intents.as_slice(), [Intent::Notice(_)]));
}

/// D-185: every group collapses or expands at once, and every row height resets, each
/// in one edit that never reaches undo.
#[test]
fn groups_collapse_and_rows_reset_all_at_once() {
    let mut fixture = Fixture::new(3);
    let ids: Vec<_> = fixture.view.project.channels.iter().map(|c| c.id).collect();
    for edit in [
        Edit::AddGroup {
            name: "A".into(),
            channels: vec![ids[0]],
        },
        Edit::AddGroup {
            name: "B".into(),
            channels: vec![ids[2]],
        },
        Edit::SetRowHeight {
            id: ids[1],
            height: Some(80),
        },
    ] {
        fixture.apply(&edit);
    }
    let mut editor = super::Editor::new(None);
    let intents = act(&mut fixture, &mut editor, Act::FoldGroups(true));
    assert_eq!(intents.len(), 1, "one edit");
    assert!(fixture.view.project.groups.iter().all(|g| g.folded));
    act(&mut fixture, &mut editor, Act::FoldGroups(false));
    assert!(fixture.view.project.groups.iter().all(|g| !g.folded));
    act(&mut fixture, &mut editor, Act::ResetRowHeights);
    assert!(
        fixture
            .view
            .project
            .channels
            .iter()
            .all(|c| c.row_height.is_none())
    );
    // Nothing left to change sends nothing.
    assert!(act(&mut fixture, &mut editor, Act::ResetRowHeights).is_empty());
}

/// D-183, D-185: the palette offers the new actions where they make sense.
#[test]
fn the_palette_offers_patterns_groups_rows_and_the_volume_curve() {
    let mut fixture = Fixture::new(2);
    let first = fixture.view.project.channels[0].id;
    fixture.apply(&Edit::AddGroup {
        name: "Drums".into(),
        channels: vec![first],
    });
    fixture.apply(&Edit::SetRowHeight {
        id: first,
        height: Some(60),
    });
    let mut editor = super::Editor::new(None);
    editor.select_channel(first);
    editor.timeline.selection.insert((first, 500));
    let offer = |view, editor: &super::Editor| crate::palette::Offer {
        project: Some(view),
        ready: true,
        exporting: false,
        playing: false,
        separating: false,
        larger: None,
        smaller: None,
        levels: Default::default(),
        editor: Some(editor.status(view)),
    };
    let acts: Vec<Act> = crate::palette::editor_acts(&offer(&fixture.view, &editor))
        .into_iter()
        .map(|(_, act)| act)
        .collect();
    for wanted in [
        Act::MakePattern,
        Act::NewPattern,
        Act::FoldGroups(true),
        Act::ResetRowHeights,
        Act::EditLevel(Some(first)),
    ] {
        assert!(acts.contains(&wanted), "{wanted:?} in {acts:?}");
    }
    assert!(
        !acts.contains(&Act::FoldGroups(false)),
        "nothing is collapsed"
    );
    // On a difficulty layer there are no patterns.
    let diff = Fixture::new(2).diff();
    let acts: Vec<Act> = crate::palette::editor_acts(&offer(&diff.view, &editor))
        .into_iter()
        .map(|(_, act)| act)
        .collect();
    assert!(!acts.contains(&Act::NewPattern));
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
        super::clips::overlaps(&clips),
        vec![(500, 1000), (1200, 1500)]
    );
    assert!(super::clips::overlaps(&clips[3..]).is_empty());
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

/// D-187: a channel on Drop or Mix in, or with a volume curve, shows it on its row; a
/// collapsed group shows a soloed member; a muted member's ticks fade in its lane.
#[test]
fn rows_show_rules_curves_and_a_collapsed_groups_solo() {
    use egui_phosphor::regular as icons;
    let mut fixture = Fixture::new(3);
    fixture.view.project.channels[0].stacked = hs_core::Stacked::Mix;
    fixture.view.project.channels[1].level =
        hs_core::VolumeEnvelope::new(vec![hs_core::VolumePoint {
            time: 0,
            volume: 50,
            curve: Curve::Linear,
        }]);
    let third = fixture.view.project.channels[2].id;
    let marks = super::rail::state_marks(&fixture.view.project.channels[0]);
    assert_eq!(marks.len(), 1);
    assert_eq!(marks[0].1, "On shared hits: Mix in");
    let mut h = harness(fixture);
    h.step();
    let texts = |h: &Harness<'_, Fixture>| -> Vec<String> {
        h.output()
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect()
    };
    let shown = texts(&h);
    assert!(shown.iter().any(|t| t == icons::ARROWS_MERGE));
    assert!(shown.iter().any(|t| t == icons::CHART_LINE));
    // A collapsed group with a soloed member says so on its header.
    for edit in [
        Edit::AddGroup {
            name: "Hats".into(),
            channels: vec![third],
        },
        Edit::SetMonitor {
            id: third,
            muted: false,
            solo: true,
        },
        Edit::FoldGroup {
            id: 1,
            folded: true,
        },
    ] {
        h.state_mut().apply(&edit);
    }
    h.run_steps(2);
    let header = group_header(&h);
    let solo = h.output().shapes.iter().any(|s| {
        matches!(&s.shape, egui::Shape::Text(text)
            if text.galley.text() == "S" && header.contains(text.pos))
    });
    assert!(solo, "the header marks the soloed member");
}

#[test]
fn index_costs_read_as_a_short_change() {
    assert_eq!(
        super::inspector::index_cost(4, 7),
        "+3 custom indices (4 → 7)"
    );
    assert_eq!(
        super::inspector::index_cost(4, 5),
        "+1 custom index (4 → 5)"
    );
    assert_eq!(
        super::inspector::index_cost(5, 3),
        "−2 custom indices (5 → 3)"
    );
    assert_eq!(
        super::inspector::index_cost(4, 4),
        "No extra custom indices (4)"
    );
}

/// D-188: Mix in shows what it costs, and the top channel's rule can't be changed.
#[test]
fn mix_in_shows_its_cost_and_the_top_channel_has_no_rule() {
    use super::Panel;
    let mut fixture = Fixture::new(2);
    let ids: Vec<_> = fixture.view.project.channels.iter().map(|c| c.id).collect();
    fixture.view.project.channels[1].stacked = hs_core::Stacked::Mix;
    fixture.view.stacked_costs.insert(ids[1], (6, 4));
    let mut editor = super::Editor::new(None);
    editor.timeline.channel = Some(ids[1]);
    editor.set_panel(Panel::Channel, true);
    let mut h = workspace(fixture, editor);
    h.run_steps(3);
    let _ = h.get_by_label_contains("+2 custom indices (4 → 6)");
    // The top channel.
    h.state_mut().editor.timeline.channel = Some(ids[0]);
    h.run_steps(3);
    let _ = h.get_by_label_contains("Nothing sits above the top channel");
    h.get_by_label("Mix in").click();
    h.run_steps(3);
    assert!(
        !h.state()
            .intents
            .iter()
            .any(|i| matches!(i, Intent::Job(Job::Edit(Edit::SetChannel { .. })))),
        "the top channel's rule doesn't change"
    );
}

/// D-190: a difficulty whose .osu is gone can leave the project from its own panel.
#[test]
fn a_missing_difficultys_panel_removes_it() {
    use super::Panel;
    let mut fixture = Fixture::new(2).diff();
    fixture.view.available_diffs.clear();
    let mut editor = super::Editor::new(None);
    editor.layer_changed(true);
    editor.set_panel(Panel::Review, true);
    let mut h = workspace(fixture, editor);
    h.run_steps(3);
    h.get_by_label_contains("Remove from project").click();
    h.run_steps(3);
    assert!(h.state().intents.iter().any(|i| matches!(
        i,
        Intent::Job(Job::Edit(Edit::RemoveDiff { file })) if file == "hard.osu"
    )));
}

/// D-191: a group made from the channel menu opens its name for typing, with the name
/// selected so typing replaces it.
#[test]
fn a_new_group_opens_its_name_for_typing() {
    let mut h = harness(Fixture::new(3));
    let second = h.state().lane(1, 0.0);
    let name = pos2(h.state().geometry().rail.center().x + 40.0, second.y);
    click(&mut h, name, PointerButton::Secondary, Modifiers::NONE);
    h.get_by_label("Put in new group").click();
    h.run_steps(3);
    h.event(Event::Text("Drums".into()));
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert_eq!(h.state().view.project.groups[0].name, "Drums");
}

/// D-191: a double-click on a collapsed group's lane band expands it.
#[test]
fn double_clicking_a_collapsed_groups_lane_expands_it() {
    let mut h = harness(with_folded_group());
    h.step();
    let header = group_header(&h);
    let band = pos2(h.state().x(3_000.0), header.center().y);
    double_click(&mut h, band);
    assert!(
        h.state().edits.contains(&Edit::FoldGroup {
            id: 1,
            folded: false
        }),
        "{:?}",
        h.state().edits
    );
}

/// D-191: dragging a channel over a group's member says it will join the group.
#[test]
fn dragging_a_channel_into_a_group_says_it_joins() {
    let mut fixture = Fixture::new(4);
    let ids: Vec<_> = fixture.view.project.channels.iter().map(|c| c.id).collect();
    fixture.apply(&Edit::AddGroup {
        name: "Hats".into(),
        channels: vec![ids[1], ids[2], ids[3]],
    });
    let mut h = harness(fixture);
    h.step();
    let grip = h.get_by_label("Reorder Track 1").rect().center();
    // The middle member: Track 1 lands between Track 3 and Track 4, inside the group.
    let target = h.get_by_label("Track 3").rect().center();
    pointer(&h, grip, PointerButton::Primary, true, Modifiers::NONE);
    h.run_steps(2);
    for i in 1..=6 {
        let t = i as f32 / 6.0;
        h.event(Event::PointerMoved(grip + (target - grip) * t));
        h.run_steps(1);
    }
    // The harness never clears the hint bar's offer: start from nothing over the target.
    h.ctx
        .data_mut(|d| d.remove::<crate::widgets::Hint>(egui::Id::new("hint-next")));
    h.event(Event::PointerMoved(target + vec2(1.0, 0.0)));
    h.run_steps(2);
    let hint = h.ctx.data(|d| {
        d.get_temp::<crate::widgets::Hint>(egui::Id::new("hint-next"))
            .map(|hint| hint.text)
    });
    pointer(&h, target, PointerButton::Primary, false, Modifiers::NONE);
    h.run_steps(2);
    assert_eq!(hint.as_deref(), Some("Drop to join Hats"));
    assert_eq!(h.state().view.project.channels[2].group, Some(1));
}

/// D-191: View can hide the Clips strip, and making a pattern shows it again.
#[test]
fn the_clips_strip_hides_and_a_new_pattern_brings_it_back() {
    let mut fixture = with_clip();
    let mut editor = super::Editor::new(None);
    act(&mut fixture, &mut editor, Act::ClipsStrip);
    assert!(!editor.status(&fixture.view).clips);
    fixture.timeline.show_clips = editor.timeline.show_clips;
    let h = harness(fixture);
    assert_eq!(h.state().geometry().clips.height(), 0.0, "hidden");
    let mut fixture = with_clip();
    act(&mut fixture, &mut editor, Act::NewPattern);
    assert!(editor.status(&fixture.view).clips, "a new pattern is seen");
}

// --- v1.5.0 Default hitnormal & Sample shaping ---

/// The right dock on one sample channel, with what the worker would read of its file
/// (D-203). Edits are applied, as the worker would.
struct ShapeDock {
    inspector: super::inspector::Inspector,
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

/// Project settings on `project`, with every intent it sends.
struct SettingsModal {
    state: Snapshot,
    intents: Vec<Intent>,
}

fn project_settings_modal(project: Project) -> Harness<'static, SettingsModal> {
    project_settings_modal_at(project, vec2(1280.0, 2000.0))
}

fn project_settings_modal_at(
    project: Project,
    size: egui::Vec2,
) -> Harness<'static, SettingsModal> {
    let mut fixture = Fixture::new(0);
    fixture.view.project = project;
    let state = Snapshot {
        settings: Default::default(),
        skin_ready: true,
        model_ready: false,
        made_model: None,
        runtime_ready: true,
        recent_exists: Vec::new(),
        songs_dir: None,
        songs_detected: false,
        projects_ready: true,
        warning: None,
        active: Some(Arc::new(fixture.view)),
        library: None,
        library_status: Vec::new(),
        soundfonts: Arc::default(),
    };
    let mut logo = None;
    let mut h = Harness::builder().with_size(size).build_ui_state(
        move |ui, m: &mut SettingsModal| {
            let ctx = ui.ctx().clone();
            let Some(logo) = &logo else {
                theme::install(&ctx);
                logo = Some(ctx.load_texture(
                    "logo",
                    egui::ColorImage::example(),
                    egui::TextureOptions::LINEAR,
                ));
                return;
            };
            let mut intents = Vec::new();
            crate::views::dialog(
                &ctx,
                crate::app::Dialog::Project,
                Some(&m.state),
                true,
                false,
                true,
                logo,
                &crate::update::Status::default(),
                &mut |i| intents.push(i),
            );
            m.intents.extend(intents);
        },
        SettingsModal {
            state,
            intents: Vec::new(),
        },
    );
    h.run_steps(4);
    h
}

/// The combo box showing `value`.
fn combo<'h>(h: &'h Harness<'_, SettingsModal>, value: &'h str) -> egui_kittest::Node<'h> {
    h.get(
        egui_kittest::kittest::By::new()
            .role(egui::accesskit::Role::ComboBox)
            .value(value),
    )
}

fn sent_default_hitnormal(h: &Harness<'_, SettingsModal>) -> Option<hs_core::DefaultHitnormal> {
    h.state().intents.iter().rev().find_map(|i| match i {
        Intent::Job(Job::Edit(Edit::SetExport { export })) => {
            Some(export.default_hitnormal.clone())
        }
        _ => None,
    })
}

/// D-202: Project settings offers a custom default hitnormal with its preview, set,
/// volume and layering, and the Default hitnormal fallback.
#[test]
fn project_settings_edit_the_default_hitnormal() {
    use hs_core::{DefaultHitnormal, FallbackTarget, project::DefaultHitnormalSource};
    let mut project = Project::new("Synthetic", "mapset");
    project.add_channel(Channel::new(
        0,
        "Soft hn",
        SampleSet::Soft,
        Hitsound::Normal,
    ));
    project.export.default_hitnormal = DefaultHitnormal {
        source: DefaultHitnormalSource::File {
            path: "samples/soft-hn.wav".into(),
        },
        sample_set: SampleSet::Normal,
        volume: None,
        merge_with_hitnormals: false,
    };
    let mut h = project_settings_modal(project);

    h.get_by_label("Play the default hitnormal").click();
    h.run_steps(2);
    assert!(
        h.state()
            .intents
            .iter()
            .any(|i| matches!(i, Intent::Job(Job::AuditionDefaultHitnormal)))
    );
    h.get_by_label("Choose…").click();
    h.run_steps(2);
    assert!(
        h.state()
            .intents
            .iter()
            .any(|i| matches!(i, Intent::Job(Job::ImportDefaultHitnormal(None))))
    );

    h.get_by_label("Auto").click();
    h.run_steps(2);
    assert_eq!(
        sent_default_hitnormal(&h).map(|d| d.sample_set),
        Some(SampleSet::Auto)
    );
    h.get_by_label("Fixed").click();
    h.run_steps(2);
    assert_eq!(
        sent_default_hitnormal(&h).map(|d| d.volume),
        Some(Some(1.0))
    );
    h.get_by_label("Also layer under other hitnormals").click();
    h.run_steps(2);
    assert_eq!(
        sent_default_hitnormal(&h).map(|d| d.merge_with_hitnormals),
        Some(true)
    );

    // The fallback picker offers the default hitnormal next to None and the channels.
    combo(&h, "None").click();
    h.run_steps(2);
    h.query_all(
        egui_kittest::kittest::By::new()
            .role(egui::accesskit::Role::Button)
            .label("Default hitnormal"),
    )
    .next()
    .expect("Default hitnormal is offered")
    .click();
    h.run_steps(2);
    assert!(h.state().intents.iter().any(|i| matches!(
        i,
        Intent::Job(Job::Fallback(FallbackTarget::DefaultHitnormal))
    )));
}

/// D-202: picking *Custom sample…* asks for the file; a silent default hides the
/// layering switch.
#[test]
fn a_custom_default_hitnormal_is_chosen_from_a_file() {
    use hs_core::{DefaultHitnormal, project::DefaultHitnormalSource};
    let mut project = Project::new("Synthetic", "mapset");
    project.export.default_hitnormal = DefaultHitnormal::new(DefaultHitnormalSource::Silent);
    let mut h = project_settings_modal(project);
    assert!(
        h.query_by_label("Also layer under other hitnormals")
            .is_none()
    );
    combo(&h, "Silent").click();
    h.run_steps(2);
    h.query_all(
        egui_kittest::kittest::By::new()
            .role(egui::accesskit::Role::Button)
            .label("Custom sample…"),
    )
    .next()
    .expect("Custom sample is offered")
    .click();
    h.run_steps(2);
    assert!(
        h.state()
            .intents
            .iter()
            .any(|i| matches!(i, Intent::Job(Job::ImportDefaultHitnormal(None))))
    );
}

/// D-202: the export page sums the default hitnormal up in one line.
#[test]
fn the_export_page_sums_up_the_default_hitnormal() {
    use hs_core::{DefaultHitnormal, project::DefaultHitnormalSource};
    let summary = crate::export_view::default_hitnormal_summary;
    assert_eq!(
        summary(&DefaultHitnormal::default()),
        "Skin hitnormal of the difficulty's set"
    );
    let custom = DefaultHitnormal {
        source: DefaultHitnormalSource::File {
            path: "samples/soft-hn.wav".into(),
        },
        sample_set: SampleSet::Soft,
        volume: Some(0.6),
        merge_with_hitnormals: true,
    };
    assert_eq!(
        summary(&custom),
        "soft-hn.wav · Soft · 60% · also under hitnormals"
    );
    let matched = DefaultHitnormal {
        volume: None,
        sample_set: SampleSet::Auto,
        merge_with_hitnormals: false,
        ..custom
    };
    assert_eq!(summary(&matched), "soft-hn.wav · matches the hit");
}

/// design.md §15.3: the custom default hitnormal's rows fit the Project settings
/// modal in every language at both window sizes (D-202).
#[test]
fn a_custom_default_hitnormal_fits_in_every_language() {
    use crate::{app::Dialog, layout_check};
    use hs_core::{DefaultHitnormal, project::DefaultHitnormalSource};
    layout_check::every_locale(|locale, size| {
        let mut problems =
            layout_check::Problems::new("Project settings, custom hitnormal", locale, size);
        let mut project = Project::new("Synthetic", "mapset");
        project.add_channel(Channel::new(
            0,
            "Soft hn",
            SampleSet::Soft,
            Hitsound::Normal,
        ));
        project.fallback = hs_core::FallbackTarget::DefaultHitnormal;
        project.export.default_hitnormal = DefaultHitnormal {
            source: DefaultHitnormalSource::File {
                path: "samples/a-rather-long-soft-hitnormal-name.wav".into(),
            },
            sample_set: SampleSet::Soft,
            volume: Some(0.6),
            merge_with_hitnormals: true,
        };
        let modal = project_settings_modal_at(project, size);
        let area = modal
            .ctx
            .memory(|m| m.area_rect(egui::Id::new(("dialog", Dialog::Project))))
            .expect("the modal was drawn");
        let margin = theme::overlay().total_margin();
        let content = Rect::from_min_max(
            area.min + vec2(margin.left, margin.top),
            area.max - vec2(margin.right, margin.bottom),
        );
        if content.width() > theme::MODAL_WIDTH + 0.5 {
            problems.fail(format_args!("the modal grew to {:.1} px", content.width()));
        }
        let widgets = layout_check::placed(&modal);
        problems.on_screen(&widgets, size);
        problems.inside(&widgets, content, "modal");
        problems.apart(&widgets, content);
        problems.into_report()
    });
}

/// design.md §15.3: the Sample section's shaping fits the Channel panel in every
/// language at both window sizes (D-203).
#[test]
fn sample_shaping_fits_in_every_language() {
    use super::Panel;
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
        let mut editor = super::Editor::new(None);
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

// --- v1.5.0 Edge auto-scroll & Precise volume ---

/// A fixture whose first channel has a hit every half second, so a box or a move can
/// reach hits well outside the first view.
fn with_long_lane(channels: usize) -> Fixture {
    let mut fixture = Fixture::new(channels);
    fixture.view.project.channels[0].events = (1..200).map(|i| i * 500).collect();
    fixture.view.layer = Layer::new(&fixture.view.project, None, BeatGrid::default(), None, None);
    fixture.timeline.tool = Tool::Select;
    fixture
}

fn press(h: &mut Harness<'_, Fixture>, at: Pos2) {
    h.hover_at(at);
    h.event(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed: true,
        modifiers: h.input().modifiers,
    });
    h.step();
}

fn release(h: &mut Harness<'_, Fixture>, at: Pos2) {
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
            super::mixer::show(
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

/// The id [`Fixture::new`] gives its `index`th channel.
fn fixture_channel(index: usize) -> hs_core::ChannelId {
    Fixture::new(index + 1).view.project.channels[index].id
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

/// D-205: a right-click on a rack knob offers *Set volume…*, which types an exact value.
#[test]
fn a_rack_knob_takes_a_typed_volume_from_its_menu() {
    let mut h = harness(Fixture::new(2));
    let knob = h.get_by_label("Volume of Track 2").rect().center();
    click(&mut h, knob, PointerButton::Secondary, Modifiers::NONE);
    h.run_steps(2);
    let item = h.get_by_label("Set volume…").rect().center();
    click(&mut h, item, PointerButton::Primary, Modifiers::NONE);
    h.run_steps(3);
    type_value(&mut h, "62", Key::Enter);
    assert!((h.state().view.project.channels[1].volume - 0.62).abs() < 1e-6);
    assert_eq!(h.state().view.project.channels[0].volume, 1.0);
    assert_eq!(h.state().edits.len(), 1, "one undo step");
    // Esc keeps the old value.
    click(&mut h, knob, PointerButton::Secondary, Modifiers::NONE);
    h.run_steps(2);
    let item = h.get_by_label("Set volume…").rect().center();
    click(&mut h, item, PointerButton::Primary, Modifiers::NONE);
    h.run_steps(3);
    type_value(&mut h, "10", Key::Escape);
    assert!((h.state().view.project.channels[1].volume - 0.62).abs() < 1e-6);
    assert_eq!(h.state().edits.len(), 1);
}

// --- v1.5.0 FL-style patterns ---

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

/// D-206: overlapping clips stack in rows of the strip, which grows for them, and the
/// D-183 overlap bar still marks where their hits mix.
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
    let (rows, count) = super::clips::pack_rows(&clips);
    assert_eq!(count, 3);
    assert_eq!(
        rows.into_iter().collect::<Vec<_>>(),
        [(1, 0), (2, 1), (3, 0), (4, 2)],
        "each clip takes the lowest row free by its start"
    );
    assert_eq!(super::clips::pack_rows(&clips[..1]).1, 1);

    let mut h = harness(with_clips(&[(1500, 2500)]));
    h.run_steps(2);
    let strip = h.state().timeline.clips.strip.unwrap();
    assert!(
        strip.height() > theme::CLIPS_HEIGHT,
        "two rows make the strip taller: {strip:?}"
    );
    let project = &h.state().view.project;
    assert_eq!(super::clips::overlaps(&project.clips), [(1500, 2000)]);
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
        length: super::clips::MAX_BEATS * beat,
        ..pattern.clone()
    };
    assert_eq!(super::clips::doubled_pattern(&long), long);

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
        super::clips::in_place_edit(
            &h.state().view,
            id,
            &Edit::MoveEvents {
                events: vec![(1, 1000)],
                delta: 600,
                rows: 0,
                diff: None
            }
        ),
        super::clips::InPlace::Locked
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
    let edit = super::clips::relaid(&fixture.view, pattern);
    fixture.apply(&edit);
    let clip = fixture.view.project.clips[0].clone();
    // The clip is 1000–2000 ms: one two-beat repeat, nothing past it.
    assert_eq!(
        super::clips::in_place_span(&fixture.view, &clip),
        Some((1000.0, 2000.0))
    );
    assert!(super::clips::ghost_steps(&fixture.view, &clip).is_empty());
    let short = hs_core::Clip {
        end: 1500,
        ..clip.clone()
    };
    // Track 1's step 1.5 beats in lands past the shortened end.
    assert_eq!(
        super::clips::ghost_steps(&fixture.view, &short),
        vec![(1, 1750.0)]
    );
}

/// D-206: the Browser's Patterns tab lists every pattern; a click makes one the brush,
/// and its loop button asks the session to loop it.
#[test]
fn the_patterns_tab_lists_patterns_and_picks_the_active_one() {
    struct Dock {
        library: super::library::Library,
        clips: super::clips::Clips,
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
    let mut clips = super::clips::Clips::default();
    clips.adopt(&fixture.view);
    assert_eq!(clips.active, Some(ids[0]), "the first pattern is the brush");
    let dock = Dock {
        library: super::library::Library::default(),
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
                if library.tabs(ui) == super::library::BrowserTab::Patterns {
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
            .any(|i| matches!(i, Intent::Editor(Act::NewPattern)))
    );
}

/// D-206: the loop command starts the active pattern at the playhead, or stops the
/// loop playing; a new pattern becomes the brush.
#[test]
fn the_loop_command_starts_and_stops_the_active_pattern() {
    let mut fixture = with_clip();
    fixture.clock.position_ms = 2_000.0;
    let mut editor = super::Editor::new(None);
    editor.adopt(&fixture.view);
    let id = fixture.view.project.patterns[0].id;
    let intents = act(&mut fixture, &mut editor, Act::LoopPattern);
    assert!(matches!(
        intents[..],
        [Intent::Job(Job::StartPatternLoop(p, at))] if p == id && at == 2_000.0
    ));
    editor.set_pattern_loop(Some((id, 0.5)));
    assert!(editor.pattern_looping());
    assert!(editor.status(&fixture.view).looping);
    let intents = act(&mut fixture, &mut editor, Act::LoopPattern);
    assert!(matches!(intents[..], [Intent::Job(Job::StopPatternLoop)]));
    act(&mut fixture, &mut editor, Act::NewPattern);
    let newest = fixture.view.project.patterns.last().unwrap().id;
    assert_eq!(editor.timeline.clips.active, Some(newest));
}

/// D-206: a hit a clip laid names its pattern in the hover line.
#[test]
fn a_clip_hit_names_its_pattern_on_hover() {
    let fixture = with_clip();
    assert_eq!(
        super::clips::owner(&fixture.view, (1, 1000)),
        Some("Groove")
    );
    assert_eq!(super::clips::owner(&fixture.view, (1, 1001)), None);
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
    let mut editor = super::Editor::new(None);
    editor.adopt(&f.view);
    editor
        .timeline
        .clips
        .select_only(f.view.project.clips[0].id);
    assert_eq!(editor.status(&f.view).selected(), 1);
    act(&mut f, &mut editor, Act::Cut);
    assert!(f.view.project.clips.is_empty());
    assert_eq!(editor.status(&f.view).copied, 1);
    f.clock.position_ms = 3000.0;
    act(&mut f, &mut editor, Act::Paste);
    assert_eq!(f.view.project.clips[0].start, 3000);
    act(&mut f, &mut editor, Act::DeleteSelection);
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

// --- v1.5.0 blind test fixes ---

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
    use super::Panel;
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
    use super::Panel;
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
    let mut editor = super::Editor::new(None);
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
    let mut editor = super::Editor::new(None);
    act(&mut fixture, &mut editor, Act::NewPattern);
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
            super::mixer::show(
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

/// Go to the start shows the start, even when the playhead is there already and the
/// view was scrolled away.
#[test]
fn go_to_the_start_scrolls_back_with_the_playhead_already_there() {
    let mut fixture = Fixture::new(1);
    let mut editor = super::Editor::new(None);
    editor.timeline.follow = false;
    let intents = act(&mut fixture, &mut editor, Act::GoToStart);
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
    app.editor
        .act(Act::GoToStart, &view, &app.clock, 0.0, true, &mut |_| {});
    h.run_steps(3);
    assert_eq!(h.state().editor.timeline.viewport.left, 0.0);
}
