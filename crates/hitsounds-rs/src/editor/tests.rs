use super::{
    EditorAction,
    piano_roll::{self, PianoRoll, RollLayout},
    render_data::{Layer, Wave},
    ruler::BeatGrid,
    timeline::{Geometry, Timeline},
};
use crate::{
    app::Intent,
    theme,
    worker::{Job, ProjectView, Snapshot, TemplateSource},
};
use eframe::egui::{
    self, Event, Key, Modifiers, MouseWheelUnit, PointerButton, Pos2, Rect, pos2, vec2,
};
use egui_kittest::Harness;
use hs_core::{
    Channel, DiffProfile, DiffTimeline, Edge, EdgeKind, Edit, Project, TickPolicy, projection::Tick,
};
use hs_session::{Clock, Transport, Waveform};
use osu_format::{Hitsound, SampleSet};
use std::{path::PathBuf, sync::Arc};

mod browser;
mod channel_settings;
mod clips;
mod imports;
mod languages;
mod mixer;
mod objects;
mod overview;
mod playhead;
mod project_settings;
mod rack;
mod roll;
mod shaping;
mod templates;
mod timeline;
mod volume;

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
    acts: Vec<EditorAction>,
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
    /// The saved templates asked for there, by folder (D-216).
    templates: Vec<PathBuf>,
    /// Single channels of templates asked for there, by place, and whether with samples.
    template_channels: Vec<(TemplateSource, usize, bool)>,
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
            templates: Vec::new(),
            template_channels: Vec::new(),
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
                Intent::Job(Job::ApplyTemplate {
                    template: TemplateSource::Builtin(_),
                    ..
                }) => self.starter_kits += 1,
                Intent::Job(Job::ApplyTemplate {
                    template: TemplateSource::Saved(dir),
                    ..
                }) => self.templates.push(dir),
                Intent::Job(Job::ApplyTemplateChannel {
                    template,
                    channel,
                    with_samples,
                }) => self
                    .template_channels
                    .push((template, channel, with_samples)),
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
        let layout = Box::leak(Box::new(super::timeline_rows::Rows::new(
            &self.view.project,
            None,
        )));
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

/// The hint the last frames offered the hint bar, which no harness shows or clears.
fn take_hint(ctx: &egui::Context) -> String {
    ctx.data_mut(|d| d.remove_temp::<crate::widgets::Hint>(egui::Id::new("hint-next")))
        .map_or_else(String::new, |hint| hint.text)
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

// Piano roll (keysounds.md §12.5): one test per gesture, the keys, and the difficulty
// limits.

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

// UX & onboarding, Phase 2 (D-154 to D-159).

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
        templates: Arc::default(),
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

/// Runs one editor act on `fixture`'s view, applying the edits it sends.
fn act(fixture: &mut Fixture, editor: &mut super::Editor, act: EditorAction) -> Vec<Intent> {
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

// --- v1.5.0 Default hitnormal & Sample shaping ---

// --- v1.5.0 Edge auto-scroll & Precise volume ---

/// The id [`Fixture::new`] gives its `index`th channel.
fn fixture_channel(index: usize) -> hs_core::ChannelId {
    Fixture::new(index + 1).view.project.channels[index].id
}

// --- v1.5.0 FL-style patterns ---

// --- v1.5.0 blind test fixes ---
