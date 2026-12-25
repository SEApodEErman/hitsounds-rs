//! Timeline gestures and view state. A gesture emits one core Edit on release (D-47).

use super::{
    channel_rack,
    render_data::{Hit, Issue},
    timeline_rows::Rows,
};
use crate::{
    app::Intent,
    i18n,
    shortcuts::{self, Shortcut},
    theme as t,
    views::Emit,
    worker::{Job, ProjectView},
};
use eframe::egui::{self, Id, Key, Modifiers, Rect, Sense, Ui, WidgetInfo, WidgetType, pos2};
use hs_core::{Channel, ChannelId, Edit, Ms, Note, Target};
use hs_session::{Clock, Transport};
use std::collections::BTreeSet;

mod edge_scroll;
mod empty;
mod geometry;
mod guide;
mod navigate;
mod overview;
pub(super) mod paint_timeline;
mod selection;
mod slider_drop;
mod template_drop;
mod timeline_gestures;
mod timeline_input;
mod timeline_readout;
mod volume_lane;
pub(crate) use geometry::{Geometry, Viewport, rack_width};
pub(crate) use guide::guide_file;
pub(crate) use navigate::WheelArea;
use navigate::Zoom;
pub(super) use selection::{Clip, take_clipboard};
use slider_drop::SliderDrop;
pub(crate) use timeline_gestures::Gesture;
use timeline_gestures::PendingToggle;
use timeline_input::ContextTarget;
use volume_lane::VolumeEntry;
pub(crate) use volume_lane::{VolumeBubble, bubble_place};
pub use volume_lane::{curve, envelope};

const DEFAULT_SCALE: f64 = 0.17;
const MAX_SCALE: f64 = 1.8;
const END_PAD_MS: f64 = 500.0;
/// Blank lead-in before 0 ms, in points, so a hit at the very start is not cut in half.
const LEAD: f64 = 18.0;
/// Where a followed playhead sits, as a fraction of the plot's width: a seek with
/// Follow on puts it here, and playback keeps it here (D-122).
const PLAYHEAD_ANCHOR: f64 = 0.35;
/// A second click on the same volume point this soon after the first is a double-click
/// (D-93). It matches egui's own double-click time.
const DOUBLE_CLICK_SECONDS: f64 = 0.3;

/// The pointer tools of the timeline, as in FL Studio's playlist (D-62), in the order
/// and on the number keys testers asked for (D-86). Right-click deletes a hit with every
/// tool (D-51).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    /// Never places: drag selects, drag a hit moves it.
    Select,
    /// Click places, drag on empty space selects, drag a hit moves it (D-47).
    #[default]
    Draw,
    /// Drag to place a hit on every snap step of one channel.
    Paint,
    /// Click or drag across hits to delete them.
    Delete,
}

impl Tool {
    pub const ALL: [Self; 4] = [Self::Select, Self::Draw, Self::Paint, Self::Delete];

    /// The Fluent key of the tool's name (D-151).
    pub(super) fn label_key(self) -> &'static str {
        match self {
            Self::Select => "tool-select",
            Self::Draw => "tool-draw",
            Self::Paint => "tool-paint",
            Self::Delete => "tool-delete",
        }
    }

    /// The tool's name in the active language (D-151).
    pub fn label(self) -> String {
        crate::i18n::t(self.label_key())
    }

    /// The tool's name in English, so an English palette search finds it (D-153).
    pub fn label_en(self) -> String {
        crate::i18n::t_en(self.label_key())
    }

    /// The shortcut that picks the tool (D-86 defaults, rebindable by D-92).
    pub fn action(self) -> Shortcut {
        match self {
            Self::Select => Shortcut::ToolSelect,
            Self::Draw => Shortcut::ToolDraw,
            Self::Paint => Shortcut::ToolPaint,
            Self::Delete => Shortcut::ToolDelete,
        }
    }

    pub fn shortcut(self) -> &'static str {
        shortcuts::label(self.action())
    }

    pub fn summary(self) -> String {
        crate::i18n::t(match self {
            Self::Select => "tool-summary-select",
            Self::Draw => "tool-summary-draw",
            Self::Paint => "tool-summary-paint",
            Self::Delete => "tool-summary-delete",
        })
    }
}

pub struct Timeline {
    pub channel: Option<ChannelId>,
    /// Last editing surface (keysounds.md §12.5). Seeking and picking a channel are
    /// navigation, so they leave the clipboard target alone even if egui moves keyboard
    /// focus.
    pub(super) editing_notes: bool,
    pub tool: Tool,
    pub selection: BTreeSet<Hit>,
    pub object: Option<Target>,
    /// Selected slider bodies on the Objects lane (keyed by slider head time, D-147).
    pub slider_bodies: BTreeSet<Ms>,
    /// Slider body currently highlighted by a dragged audio file (D-147).
    pub(crate) drop_slider: Option<Ms>,
    /// Pending 2-button Slide / Whistle choice after dropping a file onto a slider body
    /// (D-147).
    slider_drop: Option<SliderDrop>,
    pub issue: Option<Issue>,
    pub divisor: u32,
    pub follow: bool,
    /// While playing, keep the playhead in place and scroll the lanes under it, as the
    /// osu! editor does, instead of turning the page (D-122).
    pub keep_playhead: bool,
    /// A plain click on empty Hit volume lane adds a point, without Ctrl (D-123). The
    /// app copies it from App settings every frame.
    pub plain_click_adds: bool,
    /// The song overview moves only the view and leaves the playhead alone (D-194,
    /// issue #4). The app copies it from App settings every frame.
    pub lock_playhead: bool,
    /// The song waveform is drawn; hidden, its strip shrinks to the monitor switch
    /// (D-92).
    pub show_wave: bool,
    /// The Clips strip shows on Base once there is a pattern (D-181); View can hide it
    /// to give the lanes its height (D-191).
    pub show_clips: bool,
    /// Which difficulty's objects the Base layer's read-only Guide strip shows (D-154):
    /// `None` picks the one with the most objects, `Some("")` hides the guide, and
    /// `Some(file)` pins that difficulty. It lasts for the session.
    pub guide_diff: Option<String>,
    /// The drums model is set up, so the rack's Stem menu can separate (D-158). The
    /// editor copies it from the app snapshot every frame.
    pub model_ready: bool,
    /// ONNX Runtime is present next to the app (D-158), copied like `model_ready`.
    pub runtime_ready: bool,
    /// A drum separation is running, so the Stem menu shows its progress and cancel
    /// instead of starting another (D-158). Copied like `model_ready`.
    pub separating: bool,
    pub hover: String,
    pub rack: channel_rack::ChannelRack,
    pub(crate) scroll: f32,
    pub(crate) viewport: Viewport,
    tween: Option<Zoom>,
    wheel_carry: f32,
    /// The last wheel seek: where it went (ms) and when (UI seconds). The next turn soon
    /// after goes on from there, not from the playhead (D-92).
    wheel_seek: Option<(f64, f64)>,
    width: f32,
    /// The height of the lanes last frame, to tell whether a channel's row is in view.
    lanes_height: f32,
    gesture: Option<Gesture>,
    context: Option<ContextTarget>,
    /// The playhead position of the previous frame, to tell a seek from a scroll.
    last_position: f64,
    /// Every channel is muted from the mixer (D-77), so no mute light is lit.
    pub all_muted: bool,
    /// Copied hits as (channel, ms after the earliest copied hit) (D-88). It outlives
    /// layer switches, so hits copy between the base layer and difficulties.
    clipboard: Vec<Hit>,
    /// The notes of copied instrument moments, timed like `clipboard`, so a paste
    /// brings their pitches back (D-96).
    clip_notes: Vec<(ChannelId, Note)>,
    /// Text for the system clipboard, written on the next frame. Without text there,
    /// egui-winit sends no paste event for Ctrl+V at all.
    clipboard_text: Option<String>,
    /// A click on a volume point, shown at once but sent only once the double-click
    /// time has passed, so a double-click types a value instead of switching twice
    /// (D-93).
    pending_toggle: Option<PendingToggle>,
    /// The volume point whose value is being typed after a double-click on it (D-93).
    volume_entry: Option<VolumeEntry>,
    /// The channel whose level curve the Volume lane shows and edits instead of the hit
    /// volume (D-179), opened from Channel settings.
    pub level: Option<ChannelId>,
    /// The Clips strip and the pattern editor (D-181).
    pub(crate) clips: super::clips::Clips,
    /// The pass a piano roll drag was last held in: Follow waits while one is (D-204).
    roll_held: Option<u64>,
}

impl Default for Timeline {
    fn default() -> Self {
        Self {
            channel: None,
            editing_notes: false,
            tool: Tool::default(),
            selection: BTreeSet::new(),
            object: None,
            slider_bodies: BTreeSet::new(),
            drop_slider: None,
            slider_drop: None,
            issue: None,
            divisor: 4,
            follow: true,
            keep_playhead: true,
            plain_click_adds: false,
            lock_playhead: false,
            show_wave: true,
            show_clips: true,
            guide_diff: None,
            model_ready: false,
            runtime_ready: false,
            separating: false,
            all_muted: false,
            hover: String::new(),
            rack: channel_rack::ChannelRack::default(),
            scroll: 0.0,
            viewport: Viewport {
                scale: DEFAULT_SCALE,
                left: 0.0,
            },
            tween: None,
            wheel_carry: 0.0,
            wheel_seek: None,
            width: 400.0,
            lanes_height: 0.0,
            gesture: None,
            context: None,
            last_position: 0.0,
            clipboard: Vec::new(),
            clip_notes: Vec::new(),
            clipboard_text: None,
            pending_toggle: None,
            volume_entry: None,
            level: None,
            clips: Default::default(),
            roll_held: None,
        }
    }
}

pub(super) struct Canvas<'a> {
    pub view: &'a ProjectView,
    pub clock: &'a Clock,
    pub geometry: Geometry<'a>,
    pub ready: bool,
    pub reduced: bool,
    pub all_muted: bool,
}

impl Timeline {
    /// Shows a channel's level curve on the Volume lane (D-179), or the hit volume
    /// again. Any half-done edit of the old curve is dropped.
    pub fn show_level(&mut self, channel: Option<ChannelId>) {
        if self.level != channel {
            self.level = channel;
            self.pending_toggle = None;
            self.volume_entry = None;
            if matches!(self.gesture, Some(Gesture::Volume { .. })) {
                self.gesture = None;
            }
        }
    }

    pub(super) fn instrument<'a>(&self, view: &'a ProjectView) -> Option<&'a Channel> {
        self.channel
            .and_then(|id| view.project.channel(id))
            .filter(|c| c.is_instrument())
    }

    pub fn reset_layer(&mut self) {
        self.selection.clear();
        self.object = None;
        self.slider_bodies.clear();
        self.drop_slider = None;
        self.slider_drop = None;
        self.issue = None;
        self.gesture = None;
        self.context = None;
        self.pending_toggle = None;
        self.volume_entry = None;
    }

    pub fn adopt(&mut self, view: &ProjectView) {
        self.selection.retain(|hit| view.layer.contains(hit));
        if self
            .level
            .is_some_and(|id| view.project.channel(id).is_none())
        {
            self.show_level(None);
        }
        self.clips.adopt(view);
        if let Some(objects) = &view.layer.objects {
            self.slider_bodies
                .retain(|&t| objects.slider_by_time(t).is_some());
        } else {
            self.slider_bodies.clear();
        }
        if self
            .channel
            .is_none_or(|id| !view.layer.rows.contains_key(&id))
        {
            self.channel = view.project.channels.first().map(|channel| channel.id);
        }
        if self
            .issue
            .is_some_and(|issue| !view.layer.issues.contains(&issue))
        {
            self.issue = None;
            self.object = None;
        }
        // Drop any in-flight gesture or context menu that may hold stale channel
        // rows/indices.
        let gesture_stale = match &self.gesture {
            Some(Gesture::Paint { channel, row, .. }) => {
                view.project.channels.get(*row).map(|c| c.id) != Some(*channel)
            }
            Some(Gesture::Move { anchor, .. }) => !view.layer.contains(anchor),
            Some(Gesture::Volume { index, .. }) => *index >= curve(view, self.level).points.len(),
            Some(Gesture::Erase { .. }) => view.layer.lanes.is_empty(),
            _ => false,
        };
        if gesture_stale {
            self.gesture = None;
        }
        self.context = None;
    }

    pub fn keys(&mut self, ctx: &egui::Context, view: &ProjectView, clock: &Clock, emit: Emit<'_>) {
        // D-206: while a clip is edited in place, lane edits become pattern steps.
        let in_place = self.clips.in_place;
        let guarded = &mut |intent| super::clips::guard(view, in_place, intent, emit);
        let emit: Emit<'_> = guarded;
        match take_clipboard(ctx) {
            Some(Clip::Copy) => self.copy_any(view),
            Some(Clip::Cut) => self.cut_any(view, emit),
            Some(Clip::Paste) => self.paste_any(view, clock, emit),
            None => {}
        }
        let focused = ctx.memory(|memory| memory.has_focus(surface_id()));
        let pressed = ctx.input_mut(|input| {
            if input.consume_key(Modifiers::NONE, Key::Escape) {
                return Some(None);
            }
            if !focused {
                return None;
            }
            // D-206: Backspace also deletes clips unless assigned to another action.
            if self.clips.has_selection()
                && !shortcuts::with(|map| map.uses(Key::Backspace))
                && input.consume_key(Modifiers::NONE, Key::Backspace)
            {
                return Some(Some(Shortcut::DeleteSelection));
            }
            [
                Shortcut::SelectAll,
                Shortcut::DeleteSelection,
                Shortcut::PlaceHit,
                Shortcut::DuplicateClip,
            ]
            .into_iter()
            .find(|&action| shortcuts::pressed(input, action))
            .map(Some)
        });
        match pressed {
            // Escape leaves Edit in place before it clears the selection (D-206).
            Some(None) if self.clips.in_place.is_some() => self.clips.in_place = None,
            // The wider waveform window floats over everything else (D-203).
            Some(None) if super::inspector::close_expanded(ctx) => {}
            // D-183: Escape closes the pattern editor first, then lets go of the clip.
            Some(None) if self.clips.editing.is_some() => self.clips.editing = None,
            Some(None) if self.clips.has_selection() => self.clips.deselect(),
            Some(Some(Shortcut::DuplicateClip)) => self.clips.duplicate(view, emit),
            Some(None) => {
                self.reset_layer();
                // Escape also leaves a channel's volume curve for the hit volume (D-179).
                self.show_level(None);
            }
            Some(Some(Shortcut::SelectAll)) => self.select_all(view),
            // D-183: a selected clip goes before any selected hits; a press on the lanes
            // lets go of it, so it is selected only when the strip was clicked last.
            Some(Some(Shortcut::DeleteSelection)) if self.clips.has_selection() => {
                self.clips.delete_selected(emit);
            }
            Some(Some(Shortcut::DeleteSelection)) => self.delete_selection(view, emit),
            Some(Some(Shortcut::PlaceHit)) => self.place_at_playhead(view, clock, emit),
            _ => {}
        }
    }

    /// The width of a step pad at `time`, or `None` when the view is too far out to
    /// draw pads and hits fall back to thin markers (D-61).
    pub(crate) fn pad_width(&self, view: &ProjectView, time: f64) -> Option<f32> {
        let step = (view.layer.grid.step_ms(time, self.divisor) * self.viewport.scale) as f32;
        (step >= t::PAD_MIN_STEP).then(|| (step - 2.0).min(t::PAD_MAX_WIDTH))
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        view: &ProjectView,
        clock: &Clock,
        ready: bool,
        reduced: bool,
        emit: Emit<'_>,
    ) {
        if let Some(text) = self.clipboard_text.take() {
            ui.ctx().copy_text(text);
        }
        // D-206: while a clip is edited in place, lane edits become pattern steps.
        let in_place = self.clips.in_place;
        let guarded = &mut |intent| super::clips::guard(view, in_place, intent, emit);
        let emit: Emit<'_> = guarded;
        if let Some(time) = self.clips.reveal.take() {
            self.tween = None;
            self.anchor_view(view, f64::from(time), 0.15);
        }
        let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let layout = Rows::new(&view.project, self.rack.resizing());
        let geometry = self.geometry(rect, view, &layout);
        #[cfg(feature = "film-capture")]
        if crate::film_mode::on() {
            use std::fmt::Write as _;
            let mut out = String::new();
            let mut rect_line = |name: &str, r: Rect| {
                let _ = writeln!(
                    out,
                    "{name}\t{:.2}\t{:.2}\t{:.2}\t{:.2}",
                    r.left(),
                    r.top(),
                    r.right(),
                    r.bottom()
                );
            };
            rect_line("plot", geometry.plot);
            rect_line("rack", geometry.rack);
            rect_line("ruler", geometry.ruler);
            rect_line("wave", geometry.wave);
            rect_line("volume", geometry.volume);
            rect_line("objects", geometry.objects);
            rect_line("clips", geometry.clips);
            rect_line("lanes", geometry.lanes);
            rect_line("overview", geometry.overview_track());
            for (i, c) in view.project.channels.iter().enumerate() {
                let r = geometry.row(i, self.scroll);
                rect_line(&format!("channel:{}", c.name), r);
            }
            let _ = writeln!(
                out,
                "view\t{:.9}\t{:.4}\t{LEAD}\t{}",
                self.viewport.scale, self.viewport.left, self.divisor
            );
            crate::film_mode::set_geometry(out);
        }
        if self.clips.in_place.is_some() {
            self.clips.banner(
                ui,
                view,
                Rect::from_min_max(rect.min, pos2(rect.right(), geometry.body.top())),
            );
        }
        let canvas = Canvas {
            view,
            clock,
            geometry,
            ready,
            reduced,
            all_muted: self.all_muted,
        };
        let response = ui.interact(geometry.plot, surface_id(), Sense::click_and_drag());
        response.widget_info(|| {
            WidgetInfo::labeled(WidgetType::Other, ready, i18n::t("canvas-editing-timeline"))
        });
        self.width = geometry.plot.width().max(1.0);
        self.lanes_height = geometry.lanes.height();
        let max_scroll = geometry.max_scroll();
        self.scroll = self.scroll.clamp(0.0, max_scroll);
        let now = ui.input(|input| input.time);
        let strip = self
            .clips
            .begin(ui, &canvas, self.viewport, (self.divisor, self.tool));
        self.advance(ui.ctx(), view, clock, reduced);
        // D-204, D-206: the strip owns its drag, but uses the timeline's edge rule.
        if self.clips.held
            && self.clips.scrolls_at_edge()
            && let Some((press, point, dt)) = ui.input(|i| {
                Some((
                    i.pointer.press_origin()?,
                    i.pointer.interact_pos()?,
                    i.stable_dt.min(0.1),
                ))
            })
            && self.edge_scroll_armed(view, geometry.plot, press.x, point.x, dt)
        {
            ui.ctx().request_repaint();
        }
        let previous_hover = std::mem::take(&mut self.hover);
        self.handle_slider_drop(ui, &canvas, emit);
        template_drop::take(ui, &canvas, emit);
        let hover = self.input(ui, &response, &canvas, now, emit);
        if self.hover != previous_hover {
            ui.ctx().request_repaint();
        }
        self.settle_toggle(ui.ctx(), view, now, emit);
        paint_timeline::timeline(ui, self, &canvas, hover);
        self.type_caption(ui.ctx(), &canvas, hover);
        // D-181: over the timeline's surface, so the strip takes the pointer there.
        if self.clips.show(
            ui,
            &canvas,
            strip,
            self.viewport,
            (self.divisor, self.tool),
            emit,
        ) {
            self.editing_notes = false;
        }
        self.volume_entry(ui.ctx(), &canvas, emit);
        self.show_slider_drop(ui.ctx(), &canvas, emit);
        self.empty_card(ui, &canvas, emit);
        let rack = channel_rack::RackState {
            scroll: self.scroll,
            selected: self.channel,
            level: self.level,
            range: self.range(),
            follow: self.follow,
            wave: self.show_wave,
            model_ready: self.model_ready,
            runtime_ready: self.runtime_ready,
            separating: self.separating,
            guide: self.guide_diff.clone(),
        };
        if let Some(pick) = self.rack.show(ui, &canvas, &rack, emit) {
            self.guide_diff = pick;
        }
        // D-206: the active-pattern pill sits on the rack's Clips row.
        self.clips.rack_pill(ui, &canvas);
        if max_scroll > 0.0 {
            self.scrollbar(ui, geometry, max_scroll);
        }
        self.overview(ui, &canvas);
        template_drop::show(ui, &canvas, self.scroll);
        self.clips.editor(ui.ctx(), view, ready, emit);
    }

    /// Moves the view for this frame: the zoom animation, following the playhead, and
    /// keeping it inside the song. The piano roll draws with the same view, so the
    /// editor runs this before either is drawn (D-106 (8)); running it twice in a frame
    /// changes nothing.
    pub(crate) fn advance(
        &mut self,
        ctx: &egui::Context,
        view: &ProjectView,
        clock: &Clock,
        reduced: bool,
    ) {
        let now = ctx.input(|input| input.time);
        if let Some(tween) = &self.tween {
            let progress = if reduced {
                1.0
            } else {
                t::ease_out(((now - tween.at) / t::ZOOM_SECONDS) as f32)
            };
            let interpolate = |from: f64, to: f64| from + (to - from) * f64::from(progress);
            self.viewport = Viewport {
                scale: interpolate(tween.start.scale, tween.end.scale),
                left: interpolate(tween.start.left, tween.end.left),
            };
            if progress >= 1.0 {
                self.tween = None;
            } else {
                ctx.request_repaint();
            }
        }
        let moved = clock.playing || (clock.position_ms - self.last_position).abs() > 0.5;
        self.last_position = clock.position_ms;
        // D-204: Follow waits while a drag is held here or in the piano roll, so
        // playback never pulls the view from under the pointer.
        let pass = ctx.cumulative_pass_nr();
        let roll_held = self.roll_held.is_some_and(|at| at + 1 >= pass);
        if self.follow
            && moved
            && self.tween.is_none()
            && self.gesture.is_none()
            && !self.clips.held
            && !self.clips.dragging()
            && !roll_held
        {
            // D-122: playing, the lanes scroll under a still playhead. Reduced motion
            // and a paused seek turn the page instead, so the view never slides.
            if self.keep_playhead && clock.playing && !reduced {
                self.pin(view, clock.position_ms);
            } else {
                // Measured from the plot's left edge, which `Viewport::x` adds back.
                let x = self.viewport.x(Rect::ZERO, clock.position_ms);
                if x < 0.0 || x > self.width * 0.88 {
                    self.jump(view, clock.position_ms as Ms);
                }
            }
        }
        self.viewport = self.viewport.bounded(view.length_ms, self.width);
    }
}

pub fn surface_id() -> Id {
    Id::new("timeline-editing-surface")
}

pub fn edit(emit: Emit<'_>, edit: Edit) {
    emit(Intent::Job(Job::Edit(edit)));
}

pub fn seek(emit: Emit<'_>, time: f64) {
    emit(Intent::Transport(Transport::Seek { ms: time.max(0.0) }));
}
