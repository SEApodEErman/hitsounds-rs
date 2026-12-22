//! Timeline gestures and view state. A gesture emits one core Edit on release (D-47).

use super::{
    grid,
    model::{Hit, Issue, IssueKind},
    rail,
    rows::{Row, Rows, Slot},
};
use crate::{
    app::Intent,
    i18n,
    keys::{self, Action},
    theme as t,
    views::Emit,
    widgets::{self, Hint},
    worker::{Job, ProjectView},
};
use eframe::egui::{
    self, Align, CursorIcon, Frame, Id, Key, Layout, Margin, Modifiers, MouseWheelUnit,
    PointerButton, Pos2, Rect, Response, Sense, Ui, UiBuilder, WidgetInfo, WidgetType, pos2, vec2,
};
use egui_phosphor::regular as icons;
use hs_core::{
    Channel, ChannelId, Curve, Edge, Edit, Ms, Note, Override, SliderSample, Target, TimeRange,
    VolumeEnvelope, VolumePoint,
};
use hs_session::{Clock, Transport};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

const DEFAULT_SCALE: f64 = 0.17;
const MAX_SCALE: f64 = 1.8;
const END_PAD_MS: f64 = 500.0;
/// Blank lead-in before 0 ms, in points, so a hit at the very start is not cut in half.
const LEAD: f64 = 18.0;
/// Where a followed playhead sits, as a fraction of the plot's width: a seek with
/// Follow on puts it here, and playback keeps it here (D-122).
const PLAYHEAD_ANCHOR: f64 = 0.35;
/// How far the song overview's track sits in from each end of the bar, in points (D-172).
const OVERVIEW_INSET: f32 = 3.0;
/// While a drag is held, the view scrolls once the pointer is this close to an edge
/// (D-204).
const EDGE_ZONE: f32 = 32.0;
/// Edge scroll speed in points per second for each point the pointer is into the zone.
const EDGE_SPEED: f32 = 40.0;
/// The fastest edge scroll, in points per second.
const EDGE_MAX_SPEED: f32 = 6000.0;
/// A wheel step this soon after the last one continues from where that one went, since
/// the clock shows a seek only once it is heard (D-92). Longer than the output latency.
const WHEEL_CHAIN_SECONDS: f64 = 0.35;
/// How far the clock may be from where the last wheel step went for the next step to
/// still continue from it; further means something else moved the playhead.
const WHEEL_CHAIN_MS: f64 = 350.0;
/// A second click on the same volume point this soon after the first is a double-click
/// (D-93). It matches egui's own double-click time.
const DOUBLE_CLICK_SECONDS: f64 = 0.3;
/// How much of the pointer's height a Shift+drag on a volume point turns into volume
/// (D-205): 1 % in about 2 pt on the Hit volume lane.
const FINE_DRAG: f64 = 0.25;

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
    pub fn action(self) -> Action {
        match self {
            Self::Select => Action::ToolSelect,
            Self::Draw => Action::ToolDraw,
            Self::Paint => Action::ToolPaint,
            Self::Delete => Action::ToolDelete,
        }
    }

    pub fn shortcut(self) -> &'static str {
        keys::label(self.action())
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
    /// Last editing surface (§12.5). Seeking and picking a channel are navigation,
    /// so they leave the clipboard target alone even if egui moves keyboard focus.
    pub(super) editing_notes: bool,
    pub tool: Tool,
    pub selection: BTreeSet<Hit>,
    pub object: Option<Target>,
    /// Selected slider bodies on the Objects lane (keyed by slider head time, D-147).
    pub slider_bodies: BTreeSet<Ms>,
    /// Slider body currently highlighted by a dragged audio file (D-147).
    pub(crate) drop_slider: Option<Ms>,
    /// Pending 2-button Slide / Whistle choice after dropping a file onto a slider body (D-147).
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
    /// The song waveform is drawn; hidden, its strip shrinks to the monitor switch (D-92).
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
    pub rail: rail::Rail,
    pub(crate) scroll: f32,
    pub(crate) viewport: Viewport,
    tween: Option<Zoom>,
    wheel_carry: f32,
    /// The last wheel seek: where it went (ms) and when (UI seconds), D-92.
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
    /// Copied hits as (channel, ms after the earliest copied hit), D-88. It outlives
    /// layer switches, so hits copy between the base layer and difficulties.
    clipboard: Vec<Hit>,
    /// The notes of copied instrument moments, timed like `clipboard`, so a paste
    /// brings their pitches back (D-96).
    clip_notes: Vec<(ChannelId, Note)>,
    /// Text for the system clipboard, written on the next frame. Without text there,
    /// egui-winit sends no paste event for Ctrl+V at all.
    clipboard_text: Option<String>,
    /// A click on a volume point, shown at once but sent only once the double-click
    /// time has passed, so a double-click types a value instead of switching twice (D-93).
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

/// A ramp/step switch waiting out the double-click time (D-93).
struct PendingToggle {
    /// The curve as it was when clicked. If it changes meanwhile, the switch is dropped.
    base: VolumeEnvelope,
    draft: VolumeEnvelope,
    index: usize,
    at: f64,
}

/// A volume point's value being typed (D-93). The point is found again by its time.
struct VolumeEntry {
    base: VolumeEnvelope,
    time: Ms,
    /// The field has yet to be opened with the point's value.
    fresh: bool,
}

/// Pending 2-button Slide / Whistle choice popped when dropping an audio file onto a
/// slider body (D-147).
struct SliderDrop {
    pos: Pos2,
    slider_times: Vec<Ms>,
    path: PathBuf,
    opened_frame: u64,
}

/// What the value bubble over the Hit volume lane shows (D-93): the curve's value where
/// it is anchored, and whether that is a point.
#[derive(Clone, Copy, Debug)]
pub(crate) struct VolumeBubble {
    pub at: Pos2,
    pub volume: f64,
    pub time: f64,
    pub point: bool,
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
            rail: rail::Rail::default(),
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

#[derive(Clone, Copy)]
pub(crate) struct Viewport {
    pub scale: f64,
    pub left: f64,
}

impl Viewport {
    pub fn time(self, plot: Rect, x: f32) -> f64 {
        (f64::from(x - plot.left()) - LEAD + self.left) / self.scale
    }

    pub fn x(self, plot: Rect, time: f64) -> f32 {
        plot.left() + (time * self.scale - self.left + LEAD) as f32
    }

    fn bounded(self, length: f64, width: f32) -> Self {
        let max = ((length + END_PAD_MS) * self.scale + LEAD - f64::from(width)).max(0.0);
        Self {
            left: self.left.clamp(0.0, max),
            ..self
        }
    }
}

struct Zoom {
    start: Viewport,
    end: Viewport,
    at: f64,
}

pub(crate) enum Gesture {
    Box {
        /// D-204: the press's song time and its y in the lanes' content, so the box's
        /// first corner stays on its beat and channel while the view scrolls.
        start_time: f64,
        start_content_y: f32,
        /// Where the press was on screen: the drag threshold and edge arming count from it.
        start_screen: Pos2,
        /// The first corner on screen this frame, placed from the anchors above.
        start: Pos2,
        end: Pos2,
        /// The pointer went [`t::DRAG_THRESHOLD`] from the press: a box, not a click.
        dragged: bool,
        channel: ChannelId,
        time: Ms,
        additive: bool,
        /// A click without a drag places a hit (Draw) or only clears the selection (Select).
        place: bool,
    },
    Paint {
        channel: ChannelId,
        row: usize,
        times: BTreeSet<Ms>,
        last: f64,
        /// Where the press was on screen, for edge arming (D-204).
        press: Pos2,
    },
    Erase {
        hits: BTreeSet<Hit>,
        /// The song time the last frame scanned to, so a scrolling view misses no hit
        /// and scans none twice (D-204).
        last_time: f64,
        press: Pos2,
    },
    Move {
        start_screen: Pos2,
        /// The press's song time less the grabbed hit's (D-204): the hits glide with
        /// the pointer while the view scrolls under it.
        grab_offset_ms: f64,
        anchor: Hit,
        delta: Ms,
        rows: i32,
    },
    Volume {
        start: Pos2,
        draft: VolumeEnvelope,
        index: usize,
        changed: bool,
        /// A plain click on an existing point: released without a drag, it switches
        /// the point's segment between ramp and step (D-89).
        toggle: bool,
        /// The pointer went [`t::DRAG_THRESHOLD`] from the press.
        dragged: bool,
        /// While Shift is held (D-205): the pointer's y and the point's volume when it
        /// was pressed, which the fine drag counts from.
        fine: Option<(f32, u32)>,
    },
    /// Box selection across the Objects lane to multi-select slider bodies (D-147).
    ObjectBox {
        /// As on [`Gesture::Box`] (D-204); the Objects lane doesn't scroll up and down.
        start_time: f64,
        start_y: f32,
        start_screen: Pos2,
        start: Pos2,
        end: Pos2,
        dragged: bool,
        additive: bool,
    },
    /// Scrubbing the playhead. Playback pauses while the button is held, so the audio
    /// does not loop a frame-long slice under a stationary pointer, and resumes on release.
    Seek {
        resume: bool,
        /// The last time sent, so a held pointer seeks only when it moves. On the
        /// overview, the pointer's time, which a bookmark seek differs from (D-172).
        last: f64,
        /// Pressed on the song overview (D-172): the pointer maps onto the whole song
        /// and the view follows each seek, instead of scrubbing the plot.
        overview: bool,
        /// Pressed on an overview bookmark tick: the press's x, until the pointer moves
        /// [`t::DRAG_THRESHOLD`] from it, so a click that jitters keeps the bookmark's
        /// exact time (D-172).
        hold: Option<f32>,
    },
    /// Looking around the song on the overview with the playhead locked (D-194): the
    /// view centres on the pointer's time and nothing is sent to the transport.
    Browse {
        /// The last time the view was centred on, so a held pointer does nothing.
        last: f64,
        /// As on [`Gesture::Seek`]: a press on a bookmark tick keeps its exact time
        /// until the pointer moves [`t::DRAG_THRESHOLD`] from it.
        hold: Option<f32>,
    },
}

#[derive(Clone, Copy)]
pub(super) enum Clip {
    Copy,
    Cut,
    Paste,
}

/// egui-winit turns Ctrl+C/X/V into clipboard events. The app already leaves
/// these to a focused text field. Consume them once for the active surface.
pub(super) fn take_clipboard(ctx: &egui::Context) -> Option<Clip> {
    ctx.input_mut(|input| {
        let mut found = None;
        input.events.retain(|event| {
            found = Some(match event {
                egui::Event::Copy => Clip::Copy,
                egui::Event::Cut => Clip::Cut,
                egui::Event::Paste(_) => Clip::Paste,
                _ => return true,
            });
            false
        });
        found
    })
}

#[derive(Clone, Copy)]
enum ContextTarget {
    Empty(Hit),
    Object(Target),
    SliderBody(Ms),
}

#[derive(Clone, Copy)]
pub(crate) struct Geometry<'a> {
    pub body: Rect,
    pub rail: Rect,
    pub plot: Rect,
    pub ruler: Rect,
    pub wave: Rect,
    pub volume: Rect,
    pub objects: Rect,
    /// Pattern clips on Base (D-181); no height without a pattern.
    pub clips: Rect,
    pub lanes: Rect,
    pub hscroll: Rect,
    /// The rows under the strips, at their own heights (D-176).
    pub layout: &'a Rows,
}

impl<'a> Geometry<'a> {
    /// `objects_strip`: the Objects lane is shown, in a difficulty layer or as the Base
    /// layer's Guide (see [`objects_strip`]).
    pub fn new(
        body: Rect,
        objects_strip: bool,
        clips_height: f32,
        wave: bool,
        layout: &'a Rows,
    ) -> Self {
        let rail_width = rail_width(body.width());
        let rail = Rect::from_min_max(body.min, pos2(body.left() + rail_width, body.bottom()));
        let plot = Rect::from_min_max(
            pos2(rail.right(), body.top()),
            pos2(body.right() - t::TIMELINE_SCROLLBAR, body.bottom()),
        );
        let strip = |top: f32, height: f32| {
            Rect::from_min_max(
                pos2(plot.left(), top.min(plot.bottom())),
                pos2(plot.right(), (top + height).min(plot.bottom())),
            )
        };
        let ruler = strip(plot.top(), t::RULER_HEIGHT);
        let wave = strip(
            ruler.bottom(),
            if wave {
                t::WAVE_HEIGHT
            } else {
                t::WAVE_HIDDEN_HEIGHT
            },
        );
        let volume = strip(wave.bottom(), t::VOLUME_HEIGHT);
        let objects = strip(
            volume.bottom(),
            if objects_strip {
                t::OBJECTS_HEIGHT
            } else {
                0.0
            },
        );
        let clips = strip(objects.bottom(), clips_height);
        let foot = (plot.bottom() - t::OVERVIEW_HEIGHT).max(clips.bottom());
        let lanes = Rect::from_min_max(pos2(plot.left(), clips.bottom()), pos2(plot.right(), foot));
        let hscroll = Rect::from_min_max(pos2(plot.left(), foot), plot.max);
        Self {
            body,
            rail,
            plot,
            ruler,
            wave,
            volume,
            objects,
            clips,
            lanes,
            hscroll,
            layout,
        }
    }

    /// The song overview's track: the bar inset at both ends, so the playhead and a
    /// bookmark at 0 ms or at the song's end draw whole (D-172).
    pub fn overview_track(self) -> Rect {
        let inset = OVERVIEW_INSET.min(self.hscroll.width() / 4.0);
        self.hscroll.shrink2(vec2(inset, 0.0))
    }

    /// Where `row` of the layout sits on screen, across the plot.
    pub fn place(self, row: Row, scroll: f32) -> Rect {
        let top = self.lanes.top() + row.top - scroll;
        Rect::from_min_max(
            pos2(self.plot.left(), top),
            pos2(self.plot.right(), top + row.height),
        )
    }

    /// The lane of the channel at `row` of the priority order, or the *Add channel* row
    /// for the index after the last channel; nothing for a channel the layout doesn't
    /// show.
    pub fn row(self, row: usize, scroll: f32) -> Rect {
        let found = if row == self.layout.channels() {
            self.layout.add()
        } else {
            self.layout.channel(row)
        };
        found.map_or(Rect::NOTHING, |row| self.place(row, scroll))
    }

    /// The rows that reach into the lanes, *Add channel* included.
    pub fn slots(self, scroll: f32) -> &'a [Row] {
        self.layout.within(scroll, scroll + self.lanes.height())
    }

    /// The channels whose lanes reach into view, in priority order.
    pub fn rows(self, scroll: f32) -> Vec<usize> {
        self.slots(scroll)
            .iter()
            .filter_map(|row| match row.slot {
                Slot::Channel(index) => Some(index),
                Slot::Group(_) | Slot::Add => None,
            })
            .collect()
    }

    /// The first and last channels the layout shows: a folded group's members aren't
    /// (D-177).
    pub fn shown_ends(self) -> Option<(usize, usize)> {
        self.layout.shown_ends()
    }

    /// The row under `y`, if the pointer is over the lanes.
    pub fn slot_at(self, y: f32, scroll: f32) -> Option<Row> {
        if !self.lanes.y_range().contains(y) {
            return None;
        }
        self.layout.at(y - self.lanes.top() + scroll)
    }

    /// The channel whose lane is under `y`.
    fn row_at(self, y: f32, scroll: f32) -> Option<usize> {
        match self.slot_at(y, scroll)?.slot {
            Slot::Channel(index) => Some(index),
            Slot::Group(_) | Slot::Add => None,
        }
    }

    fn max_scroll(self) -> f32 {
        (self.layout.total() - self.lanes.height()).max(0.0)
    }

    pub fn volume_y(self, volume: f64) -> f32 {
        let plot = self.volume.shrink(6.0);
        plot.top() + (1.0 - volume as f32 / 100.0) * plot.height()
    }

    fn volume_at(self, y: f32) -> u32 {
        let plot = self.volume.shrink(6.0);
        let percent = (1.0 - (y - plot.top()) / plot.height().max(1.0)) * 100.0;
        ((percent.clamp(5.0, 100.0) / 5.0).round() * 5.0) as u32
    }

    /// The volume a Shift+drag that began at `from_y` on `volume` has reached at `y`
    /// (D-205): [`FINE_DRAG`] of the lane's sensitivity, in whole percent from 5 to 100.
    fn fine_volume(self, from_y: f32, volume: u32, y: f32) -> u32 {
        let plot = self.volume.shrink(6.0);
        let by = f64::from((from_y - y) / plot.height().max(1.0)) * 100.0 * FINE_DRAG;
        (f64::from(volume) + by).round().clamp(5.0, 100.0) as u32
    }
}

/// How far `at` is into the edge zone at either end of `lo..hi` (D-204): below 0 at
/// `lo`'s end, above 0 at `hi`'s, more the further in or past it, and 0 between them.
fn edge_depth(lo: f32, hi: f32, at: f32) -> f32 {
    let zone = EDGE_ZONE.min((hi - lo).max(0.0) / 4.0);
    if at < lo + zone {
        at - (lo + zone)
    } else if at > hi - zone {
        at - (hi - zone)
    } else {
        0.0
    }
}

/// Whether a drag pressed at `press` and now at `at` may scroll toward the edge of
/// `lo..hi` it is near (D-204): only once it has gone [`t::DRAG_THRESHOLD`] that way, so
/// a box begun in an edge zone, or one dragged away from the edge, never jumps the view.
pub(super) fn edge_armed(lo: f32, hi: f32, press: f32, at: f32) -> bool {
    let depth = edge_depth(lo, hi, at);
    let toward = if depth > 0.0 {
        at - press
    } else if depth < 0.0 {
        press - at
    } else {
        return false;
    };
    toward >= t::DRAG_THRESHOLD
}

/// How wide the channel rack is in a timeline `width` wide. The piano roll's keyboard
/// column takes the same width, so both time axes line up (D-106 (8)).
pub(crate) fn rail_width(width: f32) -> f32 {
    let rail = if width < 500.0 {
        t::COMPACT_RAIL_WIDTH
    } else {
        t::RAIL_WIDTH
    };
    rail.min(width * 0.56)
}

/// Whether the Objects strip is shown: always in a difficulty layer, and on Base while
/// the mapset has reference objects to guide by (D-154).
pub(crate) fn objects_strip(view: &ProjectView) -> bool {
    view.layer.file.is_some() || !view.guides.is_empty()
}

/// The difficulty whose objects guide the Base layer, from the `setting` (D-154): `None`
/// picks the one with the most objects among difficulties sharing the reference song audio
/// (D-193, falling back to any diff if none have objects); `Some("")` is off; `Some(file)`
/// pins that difficulty while it still has objects.
pub(crate) fn guide_file<'a>(setting: Option<&str>, view: &'a ProjectView) -> Option<&'a str> {
    let has_objects = |file: &str| view.guides.get(file).is_some_and(|times| !times.is_empty());
    match setting {
        Some("") => None,
        Some(file) if has_objects(file) => view
            .guides
            .get_key_value(file)
            .map(|(file, _)| file.as_str()),
        _ => {
            let ref_files: Option<&[String]> = view.reference_diff.as_deref().and_then(|r| {
                view.audio_choices
                    .iter()
                    .find(|c| c.diff_files.iter().any(|f| f.eq_ignore_ascii_case(r)))
                    .map(|c| c.diff_files.as_slice())
            });
            let best_in = |only_ref: bool| {
                view.project
                    .diffs
                    .iter()
                    .filter(|diff| {
                        !only_ref
                            || ref_files.is_none_or(|files| {
                                files.iter().any(|f| f.eq_ignore_ascii_case(&diff.file))
                            })
                    })
                    .filter_map(|diff| {
                        Some((view.guides.get(&diff.file)?.len(), diff.file.as_str()))
                    })
                    .filter(|(count, _)| *count > 0)
                    .max_by_key(|(count, _)| *count)
                    .map(|(_, file)| file)
            };
            best_in(true).or_else(|| best_in(false))
        }
    }
}

/// Where a wheel turn lands, for [`Timeline::wheel_over`].
pub(crate) struct WheelArea<'a> {
    pub view: &'a ProjectView,
    pub clock: &'a Clock,
    pub reduced: bool,
    /// The time axis's plot, whose left edge anchors Alt+Wheel zoom.
    pub plot: Rect,
    /// How far one page of wheel scrolls, in points.
    pub page: f32,
    /// A column whose plain wheel scrolls rows instead of seeking.
    pub rail: Option<Rect>,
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
        // Drop any in-flight gesture or context menu that may hold stale channel rows/indices.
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

    pub fn range(&self) -> Option<TimeRange> {
        let mut times = self.selection.iter().map(|&(_, time)| time);
        let first = times.next()?;
        let (start, end) = times.fold((first, first), |(lo, hi), t| (lo.min(t), hi.max(t)));
        Some(TimeRange { start, end })
    }

    pub fn jump(&mut self, view: &ProjectView, time: Ms) {
        self.tween = None;
        self.pin(view, f64::from(time));
    }

    /// The reference difficulty and its objects behind the Base layer's Guide strip
    /// (D-154). `None` in a difficulty layer, with the guide off, or with nothing to show.
    pub(crate) fn resolved_guide<'a>(
        &self,
        view: &'a ProjectView,
    ) -> Option<(&'a str, &'a super::model::Objects)> {
        if view.layer.file.is_some() {
            return None;
        }
        let file = guide_file(self.guide_diff.as_deref(), view)?;
        Some((file, view.guide_objects.get(file)?))
    }

    /// The editor bookmarks and Kiai ranges the ruler shows (D-159): the shown difficulty's,
    /// or on Base the Guide difficulty's, so they match the Guide strip (D-154). Base
    /// with the guide off falls back to the reference difficulty's.
    pub(crate) fn cues<'a>(&self, view: &'a ProjectView) -> (&'a [Ms], &'a [(Ms, Ms)]) {
        self.resolved_guide(view)
            .and_then(|(file, _)| view.guide_cues.get(file))
            .map_or(
                (view.bookmarks.as_slice(), view.kiai_ranges.as_slice()),
                |(marks, kiai)| (marks.as_slice(), kiai.as_slice()),
            )
    }

    /// Seeks to the next editor bookmark after `position`, or the previous one before it
    /// when `backwards`, wrapping round the song's ends (D-159). A bookmark within 1 ms
    /// of the playhead counts as the one it is already on.
    pub fn step_bookmark(
        &mut self,
        view: &ProjectView,
        position: f64,
        backwards: bool,
        emit: Emit<'_>,
    ) {
        let (marks, _) = self.cues(view);
        let target = if backwards {
            marks
                .iter()
                .rev()
                .find(|&&mark| f64::from(mark) < position - 1.0)
                .or_else(|| marks.last())
        } else {
            marks
                .iter()
                .find(|&&mark| f64::from(mark) > position + 1.0)
                .or_else(|| marks.first())
        };
        let Some(&mark) = target else {
            emit(Intent::Notice(i18n::t("canvas-no-bookmarks")));
            return;
        };
        self.jump(view, mark);
        seek(emit, f64::from(mark));
    }

    /// The reference object under `point` on the Base layer's Guide strip, with its
    /// difficulty's file (D-154).
    pub(super) fn guide_tick_at<'a>(
        &self,
        canvas: &Canvas<'a>,
        point: Pos2,
    ) -> Option<(&'a str, Edge)> {
        let g = canvas.geometry;
        if !g.objects.contains(point) {
            return None;
        }
        let (file, objects) = self.resolved_guide(canvas.view)?;
        let edges = &objects.timeline.edges;
        let time = self.viewport.time(g.plot, point.x);
        let limit = f64::from(t::HIT_RADIUS) / self.viewport.scale;
        let index = grid::nearest(edges, time, |edge| edge.time, limit)?;
        Some((file, edges[index]))
    }

    /// The editor bookmark whose ruler tick is within 6 pt of `point` (D-159).
    fn bookmark_at(&self, canvas: &Canvas<'_>, point: Pos2) -> Option<Ms> {
        let g = canvas.geometry;
        let (marks, _) = self.cues(canvas.view);
        // Only the tick's own height, so scrubbing the rest of the ruler stays free.
        if marks.is_empty() || !g.ruler.contains(point) || point.y > g.ruler.top() + 10.0 {
            return None;
        }
        let time = self.viewport.time(g.plot, point.x);
        let limit = 6.0 / self.viewport.scale;
        grid::nearest(marks, time, |mark| *mark, limit).map(|index| marks[index])
    }

    /// The interactive card over an empty timeline (D-155).
    fn empty_card(&self, ui: &mut Ui, canvas: &Canvas<'_>, emit: Emit<'_>) {
        let g = canvas.geometry;
        if !canvas.view.project.channels.is_empty() || g.lanes.height() < 24.0 {
            return;
        }
        // Centred in the lanes once its height is known (design.md §16.3), and never
        // higher than 16 pt below their top when they are short.
        let height_id = ui.id().with("empty-timeline-height");
        let height: Option<f32> = ui.data(|d| d.get_temp(height_id));
        let top = height.map_or(0.0, |height| {
            g.lanes.center().y - height / 2.0 - g.lanes.top()
        });
        let area = Rect::from_min_max(
            pos2(g.lanes.left() + t::SPACE, g.lanes.top() + top.max(16.0)),
            pos2(g.lanes.right() - t::SPACE, g.lanes.bottom()),
        );
        ui.scope_builder(
            UiBuilder::new()
                .id_salt("empty-timeline")
                .max_rect(area)
                .layout(Layout::top_down(Align::Center)),
            |ui| {
                ui.set_clip_rect(g.lanes.intersect(ui.clip_rect()));
                // The card takes the clicks and drags that miss its buttons, so they
                // don't seek or box-select the timeline behind it. Its sense sits below
                // the buttons' (egui's `UiBuilder::sense`).
                let card =
                    ui.scope_builder(UiBuilder::new().sense(Sense::click_and_drag()), |ui| {
                        ui.add_enabled_ui(canvas.ready, |ui| {
                            Frame::new()
                                .fill(t::SURFACE)
                                .stroke(t::stroke(t::EDGE))
                                .corner_radius(t::CARD_RADIUS)
                                .inner_margin(Margin::same(t::SPACE as i8))
                                .show(ui, |ui| {
                                    ui.set_width(
                                        (area.width() - 2.0 * t::SPACE).clamp(120.0, 440.0),
                                    );
                                    // The card sits centred, but reads from the left like the
                                    // Home cards: wrapped button rows can't be centred.
                                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                                        empty_card_body(ui, emit);
                                    });
                                })
                                .response
                                .rect
                                .height()
                        })
                        .inner
                    });
                let measured = card.inner;
                if height != Some(measured) {
                    ui.data_mut(|d| d.insert_temp(height_id, measured));
                    // Place the card again now that its height is known.
                    ui.ctx().request_repaint();
                }
            },
        );
    }

    /// Seeks to `time` and brings the view along, the playhead at [`PLAYHEAD_ANCHOR`],
    /// with Follow on or off: the song overview's seek (D-172).
    fn seek_into_view(&mut self, view: &ProjectView, time: f64, emit: Emit<'_>) {
        self.tween = None;
        self.pin(view, time);
        seek(emit, time);
    }

    /// Scrolls so `time` sits at [`PLAYHEAD_ANCHOR`] of the plot's width, or as near as
    /// the song's ends allow.
    fn pin(&mut self, view: &ProjectView, time: f64) {
        self.anchor_view(view, time, PLAYHEAD_ANCHOR);
    }

    /// Scrolls so `time` sits at `anchor` (0 to 1) across the plot, or as near as the
    /// song's ends allow.
    fn anchor_view(&mut self, view: &ProjectView, time: f64, anchor: f64) {
        self.viewport.left =
            (time * self.viewport.scale + LEAD - f64::from(self.width) * anchor).max(0.0);
        self.viewport = self.viewport.bounded(view.length_ms, self.width);
    }

    /// Shows the song's start, for *Go to the start* (D-207). A seek alone moves the view
    /// only when the playhead moves and Follow is on.
    pub(crate) fn show_start(&mut self) {
        self.tween = None;
        self.viewport.left = 0.0;
    }

    /// Centres the view on `time` without touching the playhead: the song overview's
    /// move with the playhead locked (D-194), so the outline lands where it was clicked.
    fn browse_to(&mut self, view: &ProjectView, time: f64) {
        self.tween = None;
        self.anchor_view(view, time, 0.5);
    }

    pub fn next_issue(
        &mut self,
        view: &ProjectView,
        position: f64,
        backwards: bool,
        emit: Emit<'_>,
    ) {
        let issues = &view.layer.issues;
        if issues.is_empty() {
            return;
        }
        let index = self
            .issue
            .and_then(|current| issues.iter().position(|issue| *issue == current));
        let next = if backwards {
            index
                .unwrap_or_else(|| issues.partition_point(|issue| f64::from(issue.time) < position))
                .checked_sub(1)
                .unwrap_or(issues.len() - 1)
        } else {
            index.map_or_else(
                || issues.partition_point(|issue| f64::from(issue.time) <= position),
                |i| i + 1,
            ) % issues.len()
        };
        self.select_issue(view, issues[next], emit);
    }

    /// Selects `channel`'s first merged hit after `position`, wrapping round, and seeks
    /// to it (D-134). The row stays where it is, since its rack mark was just clicked.
    pub fn next_merge(
        &mut self,
        view: &ProjectView,
        position: f64,
        channel: ChannelId,
        emit: Emit<'_>,
    ) {
        let hits = || {
            view.layer
                .merged
                .range((channel, Ms::MIN)..=(channel, Ms::MAX))
        };
        let Some((&hit, merge)) = hits()
            .find(|((_, time), _)| f64::from(*time) > position + 0.5)
            .or_else(|| hits().next())
        else {
            return;
        };
        self.channel = Some(channel);
        self.editing_notes = false;
        self.selection = BTreeSet::from([hit]);
        self.object = Some(merge.target);
        // The review's list follows along when this moment is one of its issues.
        self.issue = view
            .layer
            .issues
            .iter()
            .find(|i| i.kind == IssueKind::SetsMerged && i.target == Some(merge.target))
            .copied();
        self.jump(view, hit.1);
        seek(emit, f64::from(hit.1));
    }

    pub fn select_issue(&mut self, view: &ProjectView, issue: Issue, emit: Emit<'_>) {
        self.editing_notes = false;
        self.issue = Some(issue);
        self.object = issue.target;
        if let Some(channel) = issue.channel {
            self.channel = Some(channel);
            self.reveal(view, channel, true, emit);
        }
        if issue.kind == IssueKind::MissingKey {
            self.selection = issue.channel.map(|c| (c, issue.time)).into_iter().collect();
        } else if issue.target.is_none() {
            self.selection = view
                .project
                .channels
                .iter()
                .map(|c| (c.id, issue.time))
                .filter(|hit| view.layer.orphans.contains(hit))
                .collect();
        }
        self.jump(view, issue.time);
        seek(emit, f64::from(issue.time));
    }

    /// Brings a channel's row into view: a folded group opens to show it (D-177), and
    /// the lanes scroll to it: to its top when `to_top` (an issue jump), otherwise only
    /// as far as it takes, so picking a row that shows never moves the lanes.
    pub fn reveal(&mut self, view: &ProjectView, channel: ChannelId, to_top: bool, emit: Emit<'_>) {
        let Some(&index) = view.layer.rows.get(&channel) else {
            return;
        };
        let row = match Rows::new(&view.project, None).channel(index) {
            Some(row) => row,
            None => {
                let Some(group) = view.project.channels[index].group else {
                    return;
                };
                let open = Edit::FoldGroup {
                    id: group,
                    folded: false,
                };
                // Scroll to where the channel will be once it is open.
                let mut unfolded = view.project.clone();
                let row = unfolded
                    .apply(&open)
                    .ok()
                    .and_then(|_| Rows::new(&unfolded, None).channel(index));
                edit(emit, open);
                if let Some(row) = row {
                    self.scroll = row.top;
                }
                return;
            }
        };
        // Out of view below: scroll just far enough to show the whole row.
        let below = row.bottom() - self.lanes_height;
        if to_top || row.top < self.scroll || below > row.top {
            self.scroll = row.top;
        } else if below > self.scroll {
            self.scroll = below;
        }
    }

    pub fn zoom(&mut self, view: &ProjectView, factor: f64, anchor: f32, now: f64, reduced: bool) {
        let width = self.width;
        let anchor = f64::from(anchor.clamp(0.0, width)) - LEAD;
        let from = self.tween.as_ref().map_or(self.viewport, |tween| tween.end);
        let min = Self::fit_scale(view, width);
        let scale = (from.scale * factor).clamp(min, MAX_SCALE);
        let anchor_time = (from.left + anchor) / from.scale;
        let end = Viewport {
            scale,
            left: anchor_time * scale - anchor,
        }
        .bounded(view.length_ms, width);
        self.set_view(end, now, reduced);
    }

    pub fn zoom_center(&mut self, view: &ProjectView, factor: f64, now: f64, reduced: bool) {
        self.zoom(view, factor, self.width / 2.0, now, reduced);
    }

    pub fn fit(&mut self, view: &ProjectView, now: f64, reduced: bool) {
        let scale = Self::fit_scale(view, self.width);
        self.set_view(Viewport { scale, left: 0.0 }, now, reduced);
    }

    fn fit_scale(view: &ProjectView, width: f32) -> f64 {
        ((f64::from(width) - LEAD).max(1.0) / (view.length_ms + END_PAD_MS)).min(MAX_SCALE)
    }

    fn set_view(&mut self, end: Viewport, now: f64, reduced: bool) {
        if reduced {
            self.viewport = end;
            self.tween = None;
        } else {
            self.tween = Some(Zoom {
                start: self.viewport,
                end,
                at: now,
            });
        }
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
                && !keys::with(|map| map.uses(Key::Backspace))
                && input.consume_key(Modifiers::NONE, Key::Backspace)
            {
                return Some(Some(Action::DeleteSelection));
            }
            [
                Action::SelectAll,
                Action::DeleteSelection,
                Action::PlaceHit,
                Action::DuplicateClip,
            ]
            .into_iter()
            .find(|&action| keys::pressed(input, action))
            .map(Some)
        });
        match pressed {
            // D-206: Escape leaves Edit in place first.
            Some(None) if self.clips.in_place.is_some() => self.clips.in_place = None,
            // The wider waveform window floats over everything else (D-203).
            Some(None) if super::inspector::close_expanded(ctx) => {}
            // D-183: Escape closes the pattern editor first, then lets go of the clip.
            Some(None) if self.clips.editing.is_some() => self.clips.editing = None,
            Some(None) if self.clips.has_selection() => self.clips.deselect(),
            Some(Some(Action::DuplicateClip)) => self.clips.duplicate(view, emit),
            Some(None) => {
                self.reset_layer();
                // Escape also leaves a channel's volume curve for the hit volume (D-179).
                self.show_level(None);
            }
            Some(Some(Action::SelectAll)) => self.select_all(view),
            // D-183: a selected clip goes before any selected hits; a press on the lanes
            // lets go of it, so it is selected only when the strip was clicked last.
            Some(Some(Action::DeleteSelection)) if self.clips.has_selection() => {
                self.clips.delete_selected(emit);
            }
            Some(Some(Action::DeleteSelection)) => self.delete_selection(view, emit),
            Some(Some(Action::PlaceHit)) => self.place_at_playhead(view, clock, emit),
            _ => {}
        }
    }

    /// Selects every hit that shows: a folded group's hits stay out, as in a box
    /// select, so Delete or a drag never changes hits that can't be seen (D-177).
    pub fn select_all(&mut self, view: &ProjectView) {
        self.clips.release();
        self.editing_notes = false;
        let project = &view.project;
        self.selection = project
            .channels
            .iter()
            .zip(&view.layer.lanes)
            .filter(|(channel, _)| {
                !channel
                    .group
                    .and_then(|id| project.group(id))
                    .is_some_and(|group| group.folded)
            })
            .flat_map(|(channel, lane)| lane.hits.iter().map(move |&time| (channel.id, time)))
            .collect();
    }

    pub fn delete_selection(&mut self, view: &ProjectView, emit: Emit<'_>) {
        if self.selection.is_empty() {
            return;
        }
        edit(
            emit,
            Edit::RemoveEvents {
                diff: view.layer.file.clone(),
                events: self.selection.iter().copied().collect(),
            },
        );
        self.selection.clear();
    }

    /// Copies the selection, keeping each hit's channel and its distance from the
    /// earliest one (D-88).
    pub fn copy_selection(&mut self, view: &ProjectView) {
        let Some(range) = self.range() else {
            return;
        };
        self.clipboard = self
            .selection
            .iter()
            .map(|&(id, time)| (id, time - range.start))
            .collect();
        self.clip_notes = self
            .selection
            .iter()
            .filter_map(|&(id, time)| Some((id, view.project.channel(id)?.notes_at(time))))
            .flat_map(|(id, notes)| {
                notes.iter().map(move |note| {
                    (
                        id,
                        Note {
                            time: note.time - range.start,
                            ..*note
                        },
                    )
                })
            })
            .collect();
        let count = self.clipboard.len();
        self.clipboard_text = Some(i18n::tf("canvas-hits-copied", &[("count", count.into())]));
    }

    pub fn cut_selection(&mut self, view: &ProjectView, emit: Emit<'_>) {
        self.copy_selection(view);
        self.delete_selection(view, emit);
    }

    /// Copies the selected clips while the Clips strip owns the selection, else the
    /// selected hits (D-206).
    pub fn copy_any(&mut self, view: &ProjectView) {
        if self.clips.owns_copy(view) {
            if let Some(text) = self.clips.copy(view) {
                self.clipboard_text = Some(text);
            }
        } else {
            self.copy_selection(view);
        }
    }

    /// [`Timeline::copy_any`], then deletes what it copied.
    pub fn cut_any(&mut self, view: &ProjectView, emit: Emit<'_>) {
        if self.clips.owns_copy(view) {
            self.copy_any(view);
            self.clips.delete_selected(emit);
        } else {
            self.cut_selection(view, emit);
        }
    }

    /// Pastes clips at the snapped playhead when they were copied on the strip used
    /// last, else hits (D-206).
    pub fn paste_any(&mut self, view: &ProjectView, clock: &Clock, emit: Emit<'_>) {
        if self.clips.owns_paste() {
            let at = self.snap(view, clock.position_ms);
            self.clips.paste(view, at, emit);
        } else {
            self.paste(view, clock, emit);
        }
    }

    /// How many hits a paste would place.
    pub fn clipboard_len(&self) -> usize {
        self.clipboard.len()
    }

    /// Pastes the copied hits with the earliest at the snapped playhead (D-88). On each
    /// channel the clipboard holds, the pasted span replaces what was there: hits
    /// between the first and last pasted time that are not part of the paste go. It is
    /// one edit, so one undo puts every replaced hit back. The pasted hits become the
    /// selection, ready to be dragged into place.
    pub fn paste(&mut self, view: &ProjectView, clock: &Clock, emit: Emit<'_>) {
        let at = self.snap(view, clock.position_ms);
        let diff = view.layer.file.clone();
        let instrument =
            |id: ChannelId| view.project.channel(id).is_some_and(Channel::is_instrument);
        let pasted: BTreeSet<Hit> = self
            .clipboard
            .iter()
            // A channel deleted since the copy is skipped; ids are never reused.
            .filter(|(id, _)| view.layer.rows.contains_key(id))
            // Notes are written on the base layer only (§12.13).
            .filter(|(id, _)| diff.is_none() || !instrument(*id))
            .filter_map(|&(id, offset)| Some((id, at.checked_add(offset)?)))
            .collect();
        let Some(end) = pasted.iter().map(|&(_, time)| time).max() else {
            return;
        };
        let channels: BTreeSet<ChannelId> = pasted.iter().map(|&(id, _)| id).collect();
        let replaced: Vec<Hit> = channels
            .into_iter()
            .filter_map(|id| Some((id, &view.layer.lanes.get(*view.layer.rows.get(&id)?)?.hits)))
            .flat_map(|(id, hits)| {
                hits[grid::visible(hits, f64::from(at), f64::from(end), |time| *time)]
                    .iter()
                    .map(move |&time| (id, time))
            })
            // A pasted moment replaces the notes already at its time.
            .filter(|hit| instrument(hit.0) || !pasted.contains(hit))
            .collect();
        let added: Vec<Hit> = pasted
            .iter()
            .copied()
            .filter(|hit| !instrument(hit.0) && !view.layer.contains(hit))
            .collect();
        let mut notes: BTreeMap<ChannelId, Vec<Note>> = BTreeMap::new();
        for &(id, note) in &self.clip_notes {
            if let Some(time) = at.checked_add(note.time)
                && pasted.contains(&(id, time))
            {
                notes.entry(id).or_default().push(Note { time, ..note });
            }
        }
        let mut edits = Vec::new();
        if !replaced.is_empty() {
            edits.push(Edit::RemoveEvents {
                diff: diff.clone(),
                events: replaced,
            });
        }
        if !added.is_empty() {
            edits.push(Edit::AddEvents {
                diff,
                events: added,
            });
        }
        edits.extend(
            notes
                .into_iter()
                .map(|(channel, notes)| Edit::AddNotes { channel, notes }),
        );
        if edits.is_empty()
            || super::clips::guard_edit(view, self.clips.in_place, Edit::Batch { edits }, emit)
        {
            self.selection = pasted;
        }
    }

    pub fn place_at_playhead(&mut self, view: &ProjectView, clock: &Clock, emit: Emit<'_>) {
        if let Some(channel) = self.channel {
            let time = self.snap(view, clock.position_ms);
            self.place(view, (channel, time), emit);
        }
    }

    /// The width of a step pad at `time`, or `None` when the view is too far out to
    /// draw pads and hits fall back to thin markers (D-61).
    pub(crate) fn pad_width(&self, view: &ProjectView, time: f64) -> Option<f32> {
        let step = (view.layer.grid.step_ms(time, self.divisor) * self.viewport.scale) as f32;
        (step >= t::PAD_MIN_STEP).then(|| (step - 2.0).min(t::PAD_MAX_WIDTH))
    }

    /// How far from its own time, in ms, a hit can still be grabbed.
    fn reach(&self, view: &ProjectView, time: f64) -> f64 {
        let half = self
            .pad_width(view, time)
            .map_or(t::HIT_RADIUS, |width| width / 2.0 + 1.0);
        f64::from(half) / self.viewport.scale
    }

    /// D-206: keep the banner above the ruler, clear of all editable surfaces.
    pub(super) fn geometry<'a>(
        &self,
        mut body: Rect,
        view: &ProjectView,
        layout: &'a Rows,
    ) -> Geometry<'a> {
        if self.clips.in_place.is_some() {
            body.min.y = (body.top() + 34.0).min(body.bottom());
        }
        let clips_height = if super::clips::strip_shown(view) && self.show_clips {
            super::clips::strip_height(view)
        } else {
            0.0
        };
        Geometry::new(
            body,
            objects_strip(view),
            clips_height,
            self.show_wave,
            layout,
        )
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
        let layout = Rows::new(&view.project, self.rail.resizing());
        let geometry = self.geometry(rect, view, &layout);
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
        let hover = self.input(ui, &response, &canvas, now, emit);
        if self.hover != previous_hover {
            ui.ctx().request_repaint();
        }
        self.settle_toggle(ui.ctx(), view, now, emit);
        super::paint::timeline(ui, self, &canvas, hover);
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
        let rack = rail::RailState {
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
        if let Some(pick) = self.rail.show(ui, &canvas, &rack, emit) {
            self.guide_diff = pick;
        }
        // D-206: the active-pattern pill sits on the rack's Clips row.
        self.clips.rail_pill(ui, &canvas);
        if max_scroll > 0.0 {
            self.scrollbar(ui, geometry, max_scroll);
        }
        self.overview(ui, &canvas);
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

    /// The song time under `x` on the song overview, which spans the whole song, 0 at
    /// its track's left end and the song's length at its right (D-172).
    fn overview_time(canvas: &Canvas<'_>, x: f32) -> f64 {
        let track = canvas.geometry.overview_track();
        let at = ((x - track.left()) / track.width().max(1.0)).clamp(0.0, 1.0);
        f64::from(at) * canvas.view.length_ms.max(0.0)
    }

    /// Where `time` sits on the song overview (D-172).
    fn overview_x(canvas: &Canvas<'_>, time: f64) -> f32 {
        let track = canvas.geometry.overview_track();
        let at = (time / canvas.view.length_ms.max(1.0)).clamp(0.0, 1.0);
        track.left() + at as f32 * track.width()
    }

    /// The bookmark whose overview tick is within 4 pt of `x`, a seek target like its
    /// ruler tick (D-172, D-159).
    fn overview_bookmark(&self, canvas: &Canvas<'_>, x: f32) -> Option<Ms> {
        let (marks, _) = self.cues(canvas.view);
        // The nearest bookmark in time, then measured in points where it is drawn, so
        // a very short song or a bookmark past its end still needs the pointer on it.
        let time = Self::overview_time(canvas, x);
        let index = grid::nearest(marks, time, |mark| *mark, f64::INFINITY)?;
        let mark = marks[index];
        ((Self::overview_x(canvas, f64::from(mark)) - x).abs() <= 4.0).then_some(mark)
    }

    /// The song overview under the lanes (D-172): the whole song with its Kiai and
    /// bookmarks (the ruler's cues, D-159), an outline of the part on screen, and the
    /// playhead. A click or drag on it seeks.
    fn overview(&self, ui: &Ui, canvas: &Canvas<'_>) {
        let rect = canvas.geometry.hscroll;
        if rect.height() <= 0.0 || rect.width() <= 0.0 {
            return;
        }
        let view = canvas.view;
        let x = |time: f64| Self::overview_x(canvas, time);
        let p = ui.painter().with_clip_rect(rect);
        p.rect_filled(rect, 0, t::CHROME);
        p.hline(rect.x_range(), rect.top(), t::stroke(t::EDGE));
        let band = (rect.top() + 1.0)..=rect.bottom();
        let (marks, kiai_ranges) = self.cues(view);
        for &(start, end) in kiai_ranges {
            let (left, right) = (x(f64::from(start)), x(super::paint::kiai_end(view, end)));
            if right > left {
                // The ruler's Kiai look: a warm tint with a firmer foot.
                p.rect_filled(
                    Rect::from_x_y_ranges(left..=right, band.clone()),
                    0,
                    t::WARNING.gamma_multiply(0.16),
                );
                p.rect_filled(
                    Rect::from_x_y_ranges(left..=right, (rect.bottom() - 3.0)..=rect.bottom()),
                    0,
                    t::WARNING.gamma_multiply(0.6),
                );
            }
        }
        // The part of the song on screen, for orientation only: it can't be grabbed.
        // At least 3 pt wide, and inside the track even when the view shows the song's
        // end and the padding past it.
        let plot = canvas.geometry.plot;
        let end = canvas.geometry.overview_track().right();
        let left = x(self.viewport.time(plot, plot.left()).max(0.0)).min(end - 3.0);
        let right = x(self.viewport.time(plot, plot.right())).max(left + 3.0);
        let window =
            Rect::from_x_y_ranges(left..=right, (rect.top() + 3.0)..=(rect.bottom() - 2.0));
        p.rect_filled(window, t::SMALL, t::EDGE.gamma_multiply(0.35));
        p.rect_stroke(
            window,
            t::SMALL,
            t::stroke(t::EDGE_STRONG),
            egui::StrokeKind::Inside,
        );
        for &mark in marks {
            p.vline(
                x(f64::from(mark)),
                band.clone(),
                egui::Stroke::new(2.0_f32, t::BOOKMARK),
            );
        }
        // Only where a click would seek: ready, and no other gesture under way.
        if canvas.ready
            && self.gesture.is_none()
            && ui.rect_contains_pointer(rect)
            && let Some(pointer) = ui.ctx().pointer_hover_pos()
        {
            p.vline(pointer.x, band.clone(), t::stroke(t::DIM));
        }
        p.vline(
            x(canvas.clock.position_ms),
            rect.y_range(),
            egui::Stroke::new(2.0_f32, t::ACCENT),
        );
    }

    fn scrollbar(&mut self, ui: &mut Ui, geo: Geometry<'_>, max_scroll: f32) {
        let rect = Rect::from_min_max(pos2(geo.plot.right(), geo.lanes.top()), geo.body.max);
        if rect.height() <= 0.0 {
            return;
        }
        let response = ui.interact(
            rect,
            Id::new("timeline-channel-scroll"),
            Sense::click_and_drag(),
        );
        let fraction = (rect.height() / (rect.height() + max_scroll)).clamp(0.08, 1.0);
        let height = fraction * rect.height();
        let span = (rect.height() - height).max(1.0);
        if (response.clicked() || response.dragged())
            && let Some(point) = response.interact_pointer_pos()
        {
            self.scroll =
                ((point.y - rect.top() - height / 2.0) / span).clamp(0.0, 1.0) * max_scroll;
        }
        let top = rect.top() + self.scroll / max_scroll * span;
        let handle = Rect::from_min_size(
            pos2(rect.left() + 2.0, top),
            vec2(rect.width() - 4.0, height),
        );
        ui.painter().rect_filled(rect, 0, t::STAGE);
        ui.painter().rect_filled(
            handle,
            t::SMALL,
            if response.hovered() { t::DIM } else { t::EDGE },
        );
    }

    fn input(
        &mut self,
        ui: &mut Ui,
        response: &Response,
        canvas: &Canvas<'_>,
        now: f64,
        emit: Emit<'_>,
    ) -> Option<Pos2> {
        let Canvas {
            view, geometry: g, ..
        } = *canvas;
        let hovered = response.hovered().then(|| response.hover_pos()).flatten();
        self.hover.clear();
        if !canvas.ready {
            if matches!(
                self.gesture.take(),
                Some(Gesture::Seek { resume: true, .. })
            ) {
                emit(Intent::Transport(Transport::Play));
            }
            return None;
        }
        if !egui::Popup::is_any_open(ui.ctx())
            && self.gesture.is_none()
            && ui.rect_contains_pointer(g.body)
        {
            self.wheel(ui, canvas, now, emit);
        }
        let pointer = ui.input(|input| {
            let mouse = &input.pointer;
            (
                mouse.button_pressed(PointerButton::Primary),
                mouse.button_released(PointerButton::Primary),
                mouse.press_origin(),
                mouse.interact_pos(),
                input.modifiers,
            )
        });
        if self.slider_drop.is_none()
            && pointer.0
            && (response.is_pointer_button_down_on() || response.clicked())
            && let Some(origin) = pointer.2.or(pointer.3)
        {
            // D-172: seeking on the overview, ruler or waveform doesn't start
            // editing hits. Keep the roll as the target through a seek.
            let seeking = g.hscroll.contains(origin)
                || g.ruler.contains(origin)
                || g.wave.contains(origin)
                || (g.objects.contains(origin) && view.layer.file.is_none());
            // D-183, D-206: seeking keeps the clip clipboard as the paste target.
            if !seeking {
                self.clips.release();
            }
            if seeking && self.editing_notes {
                ui.memory_mut(|m| m.request_focus(super::piano_roll::surface_id()));
            } else {
                self.editing_notes = false;
                response.request_focus();
            }
            self.begin(canvas, origin, pointer.4, now, emit);
        }
        if let Some(position) = pointer.3 {
            // D-204: the view moves first, so the drag below reads this frame's view and
            // the box or the hits keep up with the pointer.
            let dt = ui.input(|input| input.stable_dt).min(0.1);
            if self.edge_scroll(canvas, position, dt) {
                ui.ctx().request_repaint();
            }
            self.drag(canvas, position, pointer.4.shift, emit);
        }
        let mut opened_piano = false;
        if pointer.1 {
            opened_piano = self.finish(canvas, now, emit);
        }
        // D-191: a double-click on a collapsed group's lane band expands it.
        if response.double_clicked()
            && let Some(point) = pointer.3
            && g.lanes.contains(point)
            && let Some(Slot::Group(id)) = g.slot_at(point.y, self.scroll).map(|row| row.slot)
            && view.project.group(id).is_some_and(|group| group.folded)
        {
            edit(emit, Edit::FoldGroup { id, folded: false });
        }
        // design.md §12.4: a double-click on an instrument lane opens the piano roll there.
        if !opened_piano
            && response.double_clicked()
            && let Some(point) = pointer.3
            && g.lanes.contains(point)
            && !g.hscroll.contains(point)
            && let Some(row) = g.row_at(point.y, self.scroll)
            && let Some(channel) = view.project.channels.get(row).filter(|c| c.is_instrument())
        {
            let time = self.hit_at(canvas, point).map_or_else(
                || self.snap(view, self.viewport.time(g.plot, point.x)),
                |hit| hit.1,
            );
            emit(Intent::Editor(super::Act::OpenPiano(channel.id, time)));
        }
        if response.secondary_clicked()
            && let Some(point) = pointer.3
        {
            self.editing_notes = false;
            response.request_focus();
            self.context = self.right_click(canvas, point, emit);
        }
        if let Some(target) = self.context {
            response.context_menu(|ui| match target {
                ContextTarget::Empty(hit) => {
                    if ui.button(i18n::t("canvas-place-hit-here")).clicked() {
                        self.place(view, hit, emit);
                        ui.close();
                    }
                    // D-181: the selected hits become a pattern with a clip where they are.
                    let selected: Vec<Hit> = self.selection.iter().copied().collect();
                    if super::clips::from_selection(view, &selected).is_some()
                        && widgets::describe(
                            ui.button(i18n::t("canvas-make-pattern")),
                            &i18n::t("canvas-make-pattern-hint"),
                            "",
                        )
                        .clicked()
                    {
                        emit(Intent::Editor(super::Act::MakePattern));
                        ui.close();
                    }
                }
                ContextTarget::Object(target) => {
                    rail::object_menu(ui, view, target, self.channel, emit)
                }
                ContextTarget::SliderBody(slider_time) => {
                    let times = if self.slider_bodies.contains(&slider_time) {
                        self.slider_bodies.iter().copied().collect()
                    } else {
                        vec![slider_time]
                    };
                    rail::slider_body_menu(ui, view, &times, emit);
                }
            });
        }
        if let Some(point) = hovered {
            self.hover = self.readout(canvas, point);
            let lane_hit = g
                .lanes
                .contains(point)
                .then(|| self.hit_at(canvas, point))
                .flatten();
            let on_hit = lane_hit.is_some();
            // D-206: prefer the owner of a hit, then the band under empty lane space.
            if self.show_clips
                && view.layer.file.is_none()
                && g.lanes.contains(point)
                && let Some(pattern) =
                    lane_hit
                        .and_then(|hit| super::clips::owner(view, hit))
                        .or_else(|| {
                            let time = self.viewport.time(g.plot, point.x);
                            let clip =
                                view.project.clips.iter().rev().find(|c| {
                                    (f64::from(c.start)..f64::from(c.end)).contains(&time)
                                })?;
                            Some(view.project.pattern(clip.pattern)?.name.as_str())
                        })
            {
                let from = i18n::tf("canvas-from-pattern", &[("pattern", pattern.into())]);
                self.hover = format!("{} · {from}", self.hover);
            }
            let cursor = match (&self.gesture, self.tool) {
                (Some(Gesture::Move { .. }), _) => CursorIcon::Grabbing,
                (Some(Gesture::Seek { .. } | Gesture::Browse { .. }), _) => {
                    CursorIcon::ResizeHorizontal
                }
                _ if g.hscroll.contains(point) => CursorIcon::ResizeHorizontal,
                _ if !g.lanes.contains(point) => CursorIcon::PointingHand,
                (_, Tool::Paint) => CursorIcon::Crosshair,
                (_, Tool::Delete) => CursorIcon::NotAllowed,
                _ if on_hit => CursorIcon::Grab,
                (_, Tool::Draw) => CursorIcon::Crosshair,
                (_, Tool::Select) => CursorIcon::Default,
            };
            ui.ctx().set_cursor_icon(cursor);
            widgets::hint(ui.ctx(), self.hint(canvas, point, on_hit));
        }
        hovered
    }

    fn wheel(&mut self, ui: &Ui, canvas: &Canvas<'_>, now: f64, emit: Emit<'_>) {
        let g = canvas.geometry;
        let rail = self.wheel_over(
            ui,
            WheelArea {
                view: canvas.view,
                clock: canvas.clock,
                reduced: canvas.reduced,
                plot: g.plot,
                page: g.lanes.height(),
                rail: Some(g.rail),
            },
            now,
            emit,
        );
        if rail != 0.0 {
            self.scroll = (self.scroll - rail).clamp(0.0, g.max_scroll());
        }
    }

    /// The wheel over a time axis (D-42): seek by snap, Alt zooms, Ctrl changes the snap
    /// divisor. The timeline and the piano roll share it (D-106 (8)). Turns over
    /// `area.rail` without Ctrl are returned in points for the caller to scroll with.
    pub(crate) fn wheel_over(
        &mut self,
        ui: &Ui,
        area: WheelArea<'_>,
        now: f64,
        emit: Emit<'_>,
    ) -> f32 {
        let WheelArea {
            view,
            clock,
            reduced,
            plot,
            page,
            rail,
        } = area;
        let mut rail_points = 0.0;
        let (hover, wheels) = ui.input(|input| {
            let events: Vec<_> = input
                .events
                .iter()
                .filter_map(|event| match *event {
                    egui::Event::MouseWheel {
                        unit,
                        delta,
                        modifiers,
                    } => Some((unit, delta, modifiers)),
                    _ => None,
                })
                .collect();
            (input.pointer.hover_pos(), events)
        });
        let Some(hover) = hover else {
            return 0.0;
        };
        let mut seek_to = None;
        for (unit, delta, mods) in wheels {
            let shift_only = mods.shift && !mods.alt && !mods.ctrl && !mods.command;
            let y = if delta.y == 0.0 && shift_only {
                delta.x
            } else {
                delta.y
            };
            let points = y * match unit {
                MouseWheelUnit::Point => 1.0,
                MouseWheelUnit::Line => 40.0,
                MouseWheelUnit::Page => page,
            };
            if points == 0.0 {
                continue;
            }
            if mods.alt {
                self.zoom(
                    view,
                    f64::from(points.clamp(-200.0, 200.0) * 0.0015).exp(),
                    hover.x - plot.left(),
                    now,
                    reduced,
                );
            } else if rail.is_some_and(|rail| rail.contains(hover)) && !mods.ctrl && !mods.command {
                rail_points += points;
            } else {
                // Turning the other way drops what was gathered the old way, so a
                // touchpad reverses at once instead of first undoing the carry.
                if self.wheel_carry != 0.0 && self.wheel_carry.signum() != points.signum() {
                    self.wheel_carry = 0.0;
                }
                self.wheel_carry += points;
                if self.wheel_carry.abs() < 40.0 {
                    continue;
                }
                let direction = self.wheel_carry.signum();
                self.wheel_carry = 0.0;
                if mods.ctrl || mods.command {
                    self.divisor = grid::step_divisor(self.divisor, direction > 0.0);
                } else {
                    let steps = -(direction as i32) * if mods.shift { 4 } else { 1 };
                    seek_to = Some(self.snap_target(view, clock, now, seek_to, steps));
                }
            }
        }
        if let Some(time) = seek_to {
            self.seek_snapped(view, time, emit);
        }
        rail_points
    }

    /// Steps the playhead `steps` snaps as one wheel notch does (D-42): the arrow keys,
    /// as in osu!'s editor (D-174).
    pub(crate) fn step_snap(
        &mut self,
        view: &ProjectView,
        clock: &Clock,
        now: f64,
        steps: i32,
        emit: Emit<'_>,
    ) {
        let time = self.snap_target(view, clock, now, None, steps);
        self.seek_snapped(view, time, emit);
    }

    /// Where `steps` snaps from `from` (or from [`Self::wheel_from`]) land. While the song
    /// plays a step is a whole beat.
    fn snap_target(
        &mut self,
        view: &ProjectView,
        clock: &Clock,
        now: f64,
        from: Option<f64>,
        steps: i32,
    ) -> f64 {
        let divisor = if clock.playing { 1 } else { self.divisor };
        let from = from.unwrap_or_else(|| self.wheel_from(clock, now, steps > 0));
        let time = view
            .layer
            .grid
            .step(from, divisor, steps)
            .min(view.length_ms);
        self.wheel_seek = Some((time, now));
        time
    }

    fn seek_snapped(&mut self, view: &ProjectView, time: f64, emit: Emit<'_>) {
        seek(emit, time);
        if self.follow {
            self.jump(view, time as Ms);
        }
    }

    /// Where the next wheel step starts (D-92). A seek reaches the clock only once it is
    /// heard, one output latency later, so the clock alone would send a quick second
    /// step to the same beat. Steps soon after a wheel seek continue from it instead:
    /// forward from where playback has got to since, back from the beat it went to, so
    /// every notch moves a beat even while the song plays.
    fn wheel_from(&self, clock: &Clock, now: f64, forward: bool) -> f64 {
        let Some((target, at)) = self.wheel_seek else {
            return clock.position_ms;
        };
        let elapsed = now - at;
        let heard = if clock.playing {
            target + elapsed.max(0.0) * 1000.0 * clock.rate
        } else {
            target
        };
        if elapsed >= WHEEL_CHAIN_SECONDS || (clock.position_ms - heard).abs() > WHEEL_CHAIN_MS {
            clock.position_ms
        } else if forward {
            heard
        } else {
            target
        }
    }

    pub(crate) fn snap(&self, view: &ProjectView, time: f64) -> Ms {
        // D-206: preview a pattern step on the 1/48-beat grid, ignoring object magnets.
        if self.clips.in_place.is_some() && view.layer.file.is_none() {
            let grid = &view.layer.grid;
            return grid.snap(
                grid.nearest_tick(time, self.divisor),
                hs_core::pattern::TICKS_PER_BEAT,
            );
        }
        self.target_at(
            view,
            time,
            (f64::from(t::HIT_RADIUS) / self.viewport.scale).min(32.0),
        )
        .and_then(|target| view.layer.objects.as_ref()?.time(target))
        .unwrap_or_else(|| view.layer.grid.snap(time, self.divisor))
        .max(0)
    }

    fn target_at(&self, view: &ProjectView, time: f64, limit: f64) -> Option<Target> {
        let objects = view.layer.objects.as_ref()?;
        let edges = &objects.timeline.edges;
        let ticks = &objects.timeline.ticks;
        [
            grid::nearest(edges, time, |edge| edge.time, limit).map(Target::Edge),
            grid::nearest(ticks, time, |tick| tick.time, limit).map(Target::Tick),
        ]
        .into_iter()
        .flatten()
        .min_by(|a, b| {
            let distance =
                |target| (f64::from(objects.time(target).unwrap_or_default()) - time).abs();
            distance(*a).total_cmp(&distance(*b))
        })
    }

    fn hit_at(&self, canvas: &Canvas<'_>, point: Pos2) -> Option<Hit> {
        let g = canvas.geometry;
        let row = g.row_at(point.y, self.scroll)?;
        let channel = canvas.view.project.channels.get(row)?;
        let hits = &canvas.view.layer.lanes[row].hits;
        let time = self.viewport.time(g.plot, point.x);
        let index =
            grid::nearest(hits, time, |t| *t, self.reach(canvas.view, time)).or_else(|| {
                // On an instrument lane a moment also reaches along its notes' dashes,
                // to the end of its longest note (design.md §12.4).
                if !channel.is_instrument() {
                    return None;
                }
                let before = hits.partition_point(|&t| f64::from(t) <= time);
                (0..before).rev().take(64).find(|&i| {
                    let longest = channel.notes_at(hits[i]).iter().map(|n| n.length).max();
                    f64::from(hits[i].saturating_add(longest.unwrap_or(0))) >= time
                })
            })?;
        Some((channel.id, hits[index]))
    }

    fn object_at(&self, canvas: &Canvas<'_>, point: Pos2) -> Option<Target> {
        self.target_at(
            canvas.view,
            self.viewport.time(canvas.geometry.plot, point.x),
            f64::from(t::HIT_RADIUS) / self.viewport.scale,
        )
    }

    /// Slider body capsule under `point` on the Objects lane, returning its head time (D-147).
    fn slider_body_at(&self, canvas: &Canvas<'_>, point: Pos2) -> Option<Ms> {
        let g = canvas.geometry;
        if !g.objects.contains(point) {
            return None;
        }
        let objects = canvas.view.layer.objects.as_ref()?;
        let time = self.viewport.time(g.plot, point.x);
        let pad_px = 6.0_f32;
        let pad_ms = f64::from(pad_px) / self.viewport.scale.max(1e-6);
        let first = objects.sliders.partition_point(|s| {
            f64::from(s.start) < time - f64::from(objects.max_slider_len) - pad_ms
        });
        for span in &objects.sliders[first..] {
            let x0 = self.viewport.x(g.plot, f64::from(span.start)) - pad_px;
            let x1 = self.viewport.x(g.plot, f64::from(span.end)) + pad_px;
            if x0 > point.x + pad_px {
                break;
            }
            if point.x >= x0 && point.x <= x1 {
                return Some(span.start);
            }
        }
        None
    }

    /// Active Objects-lane box-selection rectangle (D-147).
    pub(crate) fn object_box(&self) -> Option<Rect> {
        match self.gesture {
            Some(Gesture::ObjectBox {
                start,
                end,
                dragged: true,
                ..
            }) => Some(Rect::from_two_pos(start, end)),
            _ => None,
        }
    }

    /// Detects Browser or Explorer audio drops onto slider body capsules in the Objects
    /// lane and opens the 2-button Slide / Whistle popover (D-147).
    fn handle_slider_drop(&mut self, ui: &Ui, canvas: &Canvas<'_>, emit: Emit<'_>) {
        self.drop_slider = None;
        if !canvas.ready
            || canvas.view.layer.file.is_none()
            || canvas.geometry.objects.height() <= 0.0
        {
            return;
        }
        let g = canvas.geometry;
        // 1. Browser sample drag (egui DragAndDrop payload).
        let browser_drag = egui::DragAndDrop::payload::<rail::DragItem>(ui.ctx());
        if let Some(item) = browser_drag
            && let rail::DragItem::Sample(path) = item.as_ref()
            && let Some(pos) = ui.input(|i| i.pointer.latest_pos())
            && g.objects.contains(pos)
            && let Some(slider_time) = self.slider_body_at(canvas, pos)
        {
            self.drop_slider = Some(slider_time);
            widgets::hint(
                ui.ctx(),
                Hint::new(i18n::tf(
                    "canvas-drop-on-body",
                    &[
                        (
                            "file",
                            path.file_name()
                                .map_or_else(
                                    || i18n::t("canvas-sample"),
                                    |n| n.to_string_lossy().into_owned(),
                                )
                                .into(),
                        ),
                        ("time", grid::timecode(f64::from(slider_time)).into()),
                    ],
                ))
                .key(
                    i18n::t("key-release"),
                    i18n::t("canvas-do-choose-slide-or-whistle"),
                ),
            );
            if ui.input(|i| i.pointer.any_released()) {
                let path = path.clone();
                egui::DragAndDrop::clear_payload(ui.ctx());
                let slider_times = if self.slider_bodies.contains(&slider_time) {
                    self.slider_bodies.iter().copied().collect()
                } else {
                    self.slider_bodies = BTreeSet::from([slider_time]);
                    vec![slider_time]
                };
                self.slider_drop = Some(SliderDrop {
                    pos,
                    slider_times,
                    path,
                    opened_frame: ui.ctx().cumulative_frame_nr(),
                });
                emit(Intent::ShowDifficulty);
            }
            return;
        }

        // 2. Explorer hover / drop (D-124 + D-147).
        if let Some(pos) = self.rail.drag
            && g.objects.contains(pos)
            && let Some(slider_time) = self.slider_body_at(canvas, pos)
        {
            self.drop_slider = Some(slider_time);
            widgets::hint(
                ui.ctx(),
                Hint::new(i18n::tf(
                    "canvas-drop-audio-on-body",
                    &[("time", grid::timecode(f64::from(slider_time)).into())],
                ))
                .key(
                    i18n::t("key-release"),
                    i18n::t("canvas-do-choose-slide-or-whistle"),
                ),
            );
        }
        if let Some(drop) = &self.rail.drop
            && g.objects.contains(drop.pos)
            && let Some(slider_time) = self.slider_body_at(canvas, drop.pos)
        {
            let drop = self.rail.drop.take().expect("checked Some");
            if let Some(path) = drop
                .files
                .into_iter()
                .find(|f| hs_session::library::is_audio(f))
            {
                let slider_times = if self.slider_bodies.contains(&slider_time) {
                    self.slider_bodies.iter().copied().collect()
                } else {
                    self.slider_bodies = BTreeSet::from([slider_time]);
                    vec![slider_time]
                };
                self.slider_drop = Some(SliderDrop {
                    pos: drop.pos,
                    slider_times,
                    path,
                    opened_frame: ui.ctx().cumulative_frame_nr(),
                });
                emit(Intent::ShowDifficulty);
            } else {
                emit(Intent::Notice(i18n::t("canvas-drop-audio-kinds")));
            }
        }
    }

    /// Tiny 2-button Slide / Whistle popover shown at the drop point (D-147).
    fn show_slider_drop(&mut self, ctx: &egui::Context, canvas: &Canvas<'_>, emit: Emit<'_>) {
        let Some(drop) = &self.slider_drop else {
            return;
        };
        let Some(diff_file) = canvas.view.layer.file.clone() else {
            self.slider_drop = None;
            return;
        };
        let pos = drop.pos;
        let count = drop.slider_times.len();
        let name = drop.path.file_name().map_or_else(
            || i18n::t("canvas-sample"),
            |n| n.to_string_lossy().into_owned(),
        );
        let opened_frame = drop.opened_frame;
        let mut chosen: Option<hs_core::packing::SliderSound> = None;
        let mut cancel = false;
        let area = egui::Area::new(Id::new("slider-body-drop-choice"))
            .order(egui::Order::Foreground)
            .movable(false)
            .fixed_pos(pos + vec2(0.0, 12.0))
            .constrain(true)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .fill(t::SURFACE)
                    .stroke(t::stroke(t::DIFFICULTY))
                    .corner_radius(t::CARD_RADIUS)
                    .inner_margin(egui::Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.label(t::meta(
                                i18n::tf(
                                    "canvas-set-file-as",
                                    &[("file", name.as_str().into()), ("count", count.into())],
                                ),
                                t::MUTED,
                            ));
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                if ui.button(i18n::t("canvas-slide")).clicked() {
                                    chosen = Some(hs_core::packing::SliderSound::Slide);
                                }
                                if ui.button(i18n::t("canvas-whistle")).clicked() {
                                    chosen = Some(hs_core::packing::SliderSound::Whistle);
                                }
                                if ui.button(i18n::t("canvas-cancel")).clicked() {
                                    cancel = true;
                                }
                            });
                        });
                    });
            });
        // Dismiss on click outside (on release, after the drop release frame).
        if chosen.is_none()
            && ctx.cumulative_frame_nr() > opened_frame
            && area.response.clicked_elsewhere()
        {
            cancel = true;
        }
        if let Some(sound) = chosen {
            let drop = self.slider_drop.take().expect("checked Some");
            emit(Intent::Job(Job::UseSliderBodySample {
                file: diff_file,
                slider_times: drop.slider_times,
                sound,
                path: Some(drop.path),
            }));
        } else if cancel {
            self.slider_drop = None;
        }
    }

    fn begin(
        &mut self,
        canvas: &Canvas<'_>,
        point: Pos2,
        mods: Modifiers,
        now: f64,
        emit: Emit<'_>,
    ) {
        let view = canvas.view;
        let g = canvas.geometry;
        let time = self.viewport.time(g.plot, point.x);
        let ctrl = mods.ctrl || mods.command;
        if let Some(pending) = self.pending_toggle.take() {
            let again = !ctrl
                && !mods.shift
                && g.volume.contains(point)
                && now - pending.at < DOUBLE_CLICK_SECONDS
                && pending.base == *curve(view, self.level)
                && self.volume_point(g, &pending.draft, point) == Some(pending.index);
            if again {
                // D-93: a double-click types the point's value. The first click's
                // ramp/step switch was never sent, so it is simply dropped.
                self.volume_entry = Some(VolumeEntry {
                    time: pending.base.points[pending.index].time,
                    base: pending.base,
                    fresh: true,
                });
                return;
            }
            Self::send_toggle(pending, view, self.level, emit);
        }
        if g.hscroll.contains(point) && self.lock_playhead {
            // D-194 (issue #4): with the playhead locked the overview only moves the
            // view. Playback, the playhead and the selection are left alone.
            let under = Self::overview_time(canvas, point.x);
            let mark = self.overview_bookmark(canvas, point.x);
            self.gesture = Some(Gesture::Browse {
                last: under,
                hold: mark.map(|_| point.x),
            });
            self.browse_to(view, mark.map_or(under, f64::from));
        } else if g.hscroll.contains(point) {
            // D-172: the song overview seeks, like the ruler, and brings the view along.
            self.object = None;
            self.issue = None;
            let resume = canvas.clock.playing;
            if resume {
                emit(Intent::Transport(Transport::Pause));
            }
            let under = Self::overview_time(canvas, point.x);
            let mark = self.overview_bookmark(canvas, point.x);
            self.gesture = Some(Gesture::Seek {
                resume,
                last: under,
                overview: true,
                hold: mark.map(|_| point.x),
            });
            self.seek_into_view(view, mark.map_or(under, f64::from), emit);
        } else if g.volume.contains(point) {
            self.begin_volume(view, g, point, time, ctrl);
        } else if g.lanes.contains(point) {
            let row = g.row_at(point.y, self.scroll).unwrap_or(usize::MAX);
            let Some(channel) = view.project.channels.get(row).map(|c| c.id) else {
                if !mods.shift && !ctrl {
                    self.selection.clear();
                }
                return;
            };
            self.channel = Some(channel);
            emit(Intent::SelectChannel(channel));
            let hit = self.hit_at(canvas, point);
            // Draw and Paint place nothing on an instrument lane; they select there.
            let instrument = view.project.channels[row].is_instrument();
            match self.tool {
                Tool::Paint if !ctrl && !mods.shift && !instrument => {
                    self.selection.clear();
                    let first = hit.map_or_else(|| self.snap(view, time), |hit| hit.1);
                    self.gesture = Some(Gesture::Paint {
                        channel,
                        row,
                        times: BTreeSet::from([first]),
                        last: time,
                        press: point,
                    });
                    return;
                }
                Tool::Delete if !ctrl && !mods.shift => {
                    self.selection.clear();
                    self.gesture = Some(Gesture::Erase {
                        hits: hit.into_iter().collect(),
                        last_time: time,
                        press: point,
                    });
                    return;
                }
                _ => {}
            }
            if let Some(hit) = hit
                && ctrl
            {
                if !self.selection.remove(&hit) {
                    self.selection.insert(hit);
                }
            } else if let Some(hit) = hit
                && !mods.shift
            {
                if !self.selection.contains(&hit) {
                    self.selection = BTreeSet::from([hit]);
                }
                self.gesture = Some(Gesture::Move {
                    start_screen: point,
                    grab_offset_ms: time - f64::from(hit.1),
                    anchor: hit,
                    delta: 0,
                    rows: 0,
                });
            } else {
                self.gesture = Some(Gesture::Box {
                    start_time: time,
                    start_content_y: point.y - g.lanes.top() + self.scroll,
                    start_screen: point,
                    start: point,
                    end: point,
                    dragged: false,
                    channel,
                    time: self.snap(view, time),
                    additive: mods.shift || ctrl,
                    place: self.tool == Tool::Draw,
                });
            }
        } else if g.objects.contains(point) && view.layer.file.is_none() {
            // D-154: the Base layer's Guide is read-only. A click on a tick seeks to it.
            if let Some((_, edge)) = self.guide_tick_at(canvas, point) {
                seek(emit, f64::from(edge.time));
            }
        } else if g.objects.contains(point) {
            self.issue = None;
            let edge_target = self.object_at(canvas, point);
            let slider_hit = self.slider_body_at(canvas, point);
            if (ctrl || mods.shift)
                && let Some(slider_time) = slider_hit.or_else(|| {
                    if let Some(Target::Edge(idx)) = edge_target {
                        view.layer
                            .objects
                            .as_ref()?
                            .slider_at_edge(idx)
                            .map(|s| s.start)
                    } else {
                        None
                    }
                })
            {
                if !self.slider_bodies.remove(&slider_time) {
                    self.slider_bodies.insert(slider_time);
                }
                self.object = None;
                emit(Intent::ShowDifficulty);
            } else if let Some(target) = edge_target {
                self.object = Some(target);
                self.slider_bodies.clear();
                if let Target::Edge(idx) = target
                    && let Some(span) = view
                        .layer
                        .objects
                        .as_ref()
                        .and_then(|o| o.slider_at_edge(idx))
                {
                    // Short sliders: clicking the head/repeat/tail also opens Selected slider body (D-147).
                    self.slider_bodies.insert(span.start);
                }
                emit(Intent::ShowDifficulty);
                seek(
                    emit,
                    f64::from(
                        view.layer
                            .objects
                            .as_ref()
                            .and_then(|o| o.time(target))
                            .unwrap_or_default(),
                    ),
                );
            } else if let Some(slider_time) = slider_hit {
                self.object = None;
                self.slider_bodies = BTreeSet::from([slider_time]);
                emit(Intent::ShowDifficulty);
                seek(emit, f64::from(slider_time));
            } else {
                // Drag across empty Objects lane space to multi-select slider bodies (D-147).
                self.gesture = Some(Gesture::ObjectBox {
                    start_time: time,
                    start_y: point.y,
                    start_screen: point,
                    start: point,
                    end: point,
                    dragged: false,
                    additive: mods.shift || ctrl,
                });
            }
        } else if let Some(mark) = self.bookmark_at(canvas, point) {
            // D-159: a click on a bookmark's ruler tick seeks to its exact time.
            seek(emit, f64::from(mark));
        } else {
            self.object = None;
            self.issue = None;
            let resume = canvas.clock.playing;
            if resume {
                emit(Intent::Transport(Transport::Pause));
            }
            let time = time.clamp(0.0, view.length_ms);
            self.gesture = Some(Gesture::Seek {
                resume,
                last: time,
                overview: false,
                hold: None,
            });
            seek(emit, time);
        }
    }

    fn begin_volume(
        &mut self,
        view: &ProjectView,
        g: Geometry,
        point: Pos2,
        time: f64,
        ctrl: bool,
    ) {
        let mut draft = curve(view, self.level).clone();
        let at = self.volume_point(g, &draft, point);
        // D-89: a plain click on a point grabs it, to drag it or to switch ramp and step
        // on release. Adding a point takes Ctrl+click, so a stray click can't change the
        // curve, unless App settings lets a plain click add one (D-123).
        if !ctrl && let Some(index) = at {
            self.gesture = Some(Gesture::Volume {
                start: point,
                draft,
                index,
                changed: false,
                toggle: true,
                dragged: false,
                fine: None,
            });
            return;
        }
        if !ctrl && !self.plain_click_adds {
            return;
        }
        let mut changed = false;
        let index = at.unwrap_or_else(|| {
            let time = view.layer.grid.snap(time, self.divisor);
            match draft.points.binary_search_by_key(&time, |p| p.time) {
                Ok(i) => i,
                Err(i) => {
                    // D-123: a new point keeps the shape of the segment it splits; the
                    // first one holds its value (a step) until a ramp is asked for.
                    let curve = i
                        .checked_sub(1)
                        .map_or(Curve::Step, |prev| draft.points[prev].curve);
                    draft.points.insert(
                        i,
                        VolumePoint {
                            time,
                            volume: g.volume_at(point.y),
                            curve,
                        },
                    );
                    changed = true;
                    i
                }
            }
        });
        self.gesture = Some(Gesture::Volume {
            start: point,
            draft,
            index,
            changed,
            toggle: false,
            dragged: false,
            fine: None,
        });
    }

    fn volume_point(&self, g: Geometry, envelope: &VolumeEnvelope, point: Pos2) -> Option<usize> {
        let time = self.viewport.time(g.plot, point.x);
        let i = grid::nearest(
            &envelope.points,
            time,
            |p| p.time,
            f64::from(t::HIT_RADIUS) / self.viewport.scale,
        )?;
        ((g.volume_y(f64::from(envelope.points[i].volume)) - point.y).abs() <= t::GAP).then_some(i)
    }

    /// The segment of the curve under `point`, named by the point it starts at, when the
    /// pointer is in the lane between two points and not on one (D-123).
    fn volume_segment(&self, g: Geometry, envelope: &VolumeEnvelope, point: Pos2) -> Option<usize> {
        if !g.volume.contains(point) || self.volume_point(g, envelope, point).is_some() {
            return None;
        }
        let time = self.viewport.time(g.plot, point.x);
        let after = envelope
            .points
            .partition_point(|p| f64::from(p.time) <= time);
        (after > 0 && after < envelope.points.len()).then(|| after - 1)
    }

    /// The segment to light under the pointer (D-123), unless a gesture or a typed value
    /// is under way.
    pub(super) fn lit_segment(&self, canvas: &Canvas<'_>, hover: Option<Pos2>) -> Option<usize> {
        if self.gesture.is_some() || self.volume_entry.is_some() {
            return None;
        }
        let envelope = self
            .draft()
            .unwrap_or_else(|| curve(canvas.view, self.level));
        self.volume_segment(canvas.geometry, envelope, hover?)
    }

    fn drag(&mut self, canvas: &Canvas<'_>, point: Pos2, shift: bool, emit: Emit<'_>) {
        let Some(mut gesture) = self.gesture.take() else {
            return;
        };
        let g = canvas.geometry;
        let view = canvas.view;
        // A box, a paint stroke and the playhead stop at an edge while the view scrolls
        // past it (D-204).
        let x = point.x.clamp(g.plot.left(), g.plot.right());
        match &mut gesture {
            Gesture::Box {
                start_time,
                start_content_y,
                start_screen,
                start,
                end,
                dragged,
                ..
            } => {
                // D-204: the first corner is placed from its song time and channel row
                // every frame, so it stays put in the song while the view scrolls.
                *start = pos2(
                    self.viewport.x(g.plot, *start_time),
                    g.lanes.top() + *start_content_y - self.scroll,
                );
                *end = pos2(
                    x,
                    point
                        .y
                        .clamp(g.lanes.top(), g.lanes.bottom().max(g.lanes.top())),
                );
                *dragged |= point.distance(*start_screen) >= t::DRAG_THRESHOLD;
            }
            Gesture::ObjectBox {
                start_time,
                start_y,
                start_screen,
                start,
                end,
                dragged,
                ..
            } => {
                *start = pos2(self.viewport.x(g.plot, *start_time), *start_y);
                *end = pos2(x, point.y);
                *dragged |= point.distance(*start_screen) >= t::DRAG_THRESHOLD;
            }
            Gesture::Paint { times, last, .. } => {
                let time = self.viewport.time(g.plot, x).clamp(0.0, view.length_ms);
                // Fill every snap step the pointer crossed, so a fast drag leaves no gaps.
                let until = last.max(time);
                let mut tick = f64::from(view.layer.grid.snap(last.min(time), self.divisor));
                for _ in 0..4096 {
                    if tick > until {
                        break;
                    }
                    // Whole ms as a click there gives, truncated like stable (D-171).
                    times.insert(view.layer.grid.snap(tick, self.divisor));
                    tick = view.layer.grid.step(tick, self.divisor, 1);
                }
                times.insert(self.snap(view, time));
                *last = time;
            }
            Gesture::Erase {
                hits, last_time, ..
            } => {
                // Song times, not screen x: a view that scrolled since the last frame
                // still has every hit between the two scanned once (D-204).
                let time = self.viewport.time(g.plot, point.x);
                if let Some(row) = g.row_at(point.y, self.scroll)
                    && let Some(channel) = view.project.channels.get(row)
                {
                    let from = last_time.min(time);
                    let until = last_time.max(time);
                    let reach = self.reach(view, from);
                    let lane = &view.layer.lanes[row].hits;
                    hits.extend(
                        lane[grid::visible(lane, from - reach, until + reach, |time| *time)]
                            .iter()
                            .map(|&time| (channel.id, time)),
                    );
                }
                *last_time = time;
            }
            Gesture::Move {
                grab_offset_ms,
                anchor,
                delta,
                rows,
                ..
            } => {
                // The rows are of their own heights (D-176): the move is to the channel
                // under the pointer, counted from the one the drag began on.
                let from = view.layer.rows.get(&anchor.0).copied().unwrap_or(0) as i32;
                // Past the lanes, the move is to the first or last channel shown, never
                // into a folded group (D-177). While the rack can still scroll that way,
                // it is to the row at the lanes' edge, which the rack brings in (D-204).
                let (top, bottom) = g.shown_ends().unwrap_or((0, 0));
                let y = if point.y < g.lanes.top() && self.scroll > 0.0 {
                    g.lanes.top()
                } else if point.y >= g.lanes.bottom() && self.scroll < g.max_scroll() {
                    g.lanes.bottom() - 0.5
                } else {
                    point.y
                };
                let moved = match g.slot_at(y, self.scroll).map(|row| row.slot) {
                    Some(Slot::Channel(index)) => index as i32 - from,
                    // A group's header keeps the last channel the pointer was over.
                    Some(Slot::Group(_)) => *rows,
                    Some(Slot::Add) => bottom as i32 - from,
                    None if y < g.lanes.top() => top as i32 - from,
                    None => bottom as i32 - from,
                };
                let mut earliest = Ms::MAX;
                let mut row_min = i32::MAX;
                let mut row_max = 0;
                for &(id, time) in &self.selection {
                    earliest = earliest.min(time);
                    if let Some(&row) = view.layer.rows.get(&id) {
                        row_min = row_min.min(row as i32);
                        row_max = row_max.max(row as i32);
                    }
                }
                *rows = moved.clamp(-row_min, view.project.channels.len() as i32 - 1 - row_max);
                // Moments and hits stay on their kind of channel (D-96): the core
                // refuses the move, so the drag doesn't offer it.
                let crosses = |&(id, _): &Hit| {
                    let from = view.layer.rows.get(&id).copied().unwrap_or(0);
                    let to = (from as i32 + *rows) as usize;
                    view.project.channels.get(to).map(Channel::is_instrument)
                        != view.project.channels.get(from).map(Channel::is_instrument)
                };
                if *rows != 0 && self.selection.iter().any(crosses) {
                    *rows = 0;
                }
                // D-204: where the grabbed hit is under the pointer in the song, so a
                // view scrolling under a still pointer moves the hits on.
                let time = self.viewport.time(g.plot, point.x) - *grab_offset_ms;
                let by = (time - f64::from(anchor.1)) * self.viewport.scale;
                *delta = if by.abs() >= f64::from(t::DRAG_THRESHOLD) {
                    self.snap(view, time)
                        .saturating_sub(anchor.1)
                        .max(earliest.saturating_neg())
                } else {
                    0
                };
            }
            Gesture::Volume {
                start,
                draft,
                index,
                changed,
                toggle,
                dragged,
                fine,
            } => {
                // D-205: Shift turns the drag fine from wherever it is held, at the
                // press if the point hasn't moved yet, and letting go goes back to the
                // pointer's own height.
                if !shift {
                    *fine = None;
                } else if fine.is_none() {
                    let y = if *dragged { point.y } else { start.y };
                    *fine = Some((y, draft.points[*index].volume));
                }
                *dragged |= point.distance(*start) >= t::DRAG_THRESHOLD;
                if *dragged {
                    *toggle = false;
                    let time = self.viewport.time(g.plot, point.x);
                    let before = index
                        .checked_sub(1)
                        .map_or(0, |i| draft.points[i].time.saturating_add(1));
                    let after = draft
                        .points
                        .get(*index + 1)
                        .map_or(Ms::MAX, |p| p.time.saturating_sub(1));
                    let value = &mut draft.points[*index];
                    value.time = view
                        .layer
                        .grid
                        .snap(time, self.divisor)
                        .clamp(before.min(after), after);
                    value.volume = match *fine {
                        Some((y, volume)) => g.fine_volume(y, volume, point.y),
                        None => g.volume_at(point.y),
                    };
                    *changed = true;
                }
            }
            Gesture::Seek {
                last,
                overview: true,
                hold,
                ..
            } => {
                // A click on a bookmark tick keeps its exact time until the pointer
                // really moves.
                if !hold.is_some_and(|x| (point.x - x).abs() < t::DRAG_THRESHOLD) {
                    *hold = None;
                    // D-172: the whole song under the bar, past its ends 0 or its end.
                    let time = Self::overview_time(canvas, point.x);
                    if (time - *last).abs() >= 1.0 {
                        *last = time;
                        self.seek_into_view(view, time, emit);
                    }
                }
            }
            Gesture::Browse { last, hold } => {
                // D-194: the overview's seek drag, moving only the view.
                if !hold.is_some_and(|x| (point.x - x).abs() < t::DRAG_THRESHOLD) {
                    *hold = None;
                    let time = Self::overview_time(canvas, point.x);
                    if (time - *last).abs() >= 1.0 {
                        *last = time;
                        self.browse_to(view, time);
                    }
                }
            }
            Gesture::Seek { last, .. } => {
                // Past an edge the playhead stays pinned to it while the view scrolls.
                let time = self.viewport.time(g.plot, x).clamp(0.0, view.length_ms);
                if (time - *last).abs() >= 1.0 {
                    *last = time;
                    seek(emit, time);
                }
            }
        }
        self.gesture = Some(gesture);
    }

    /// Scrolls the view while a drag is held into an edge (D-204): sideways for every
    /// drag on the plot, and up and down the rack for a box or a move. Returns whether
    /// anything scrolled, so the caller keeps repainting.
    fn edge_scroll(&mut self, canvas: &Canvas<'_>, point: Pos2, dt: f32) -> bool {
        let g = canvas.geometry;
        let (press, vertical) = match &self.gesture {
            // Scrubbing the playhead scrolls at once: the press itself seeks.
            Some(Gesture::Seek {
                overview: false, ..
            }) => return self.edge_scroll_at(canvas.view, g.plot, point.x, dt),
            Some(Gesture::Box { start_screen, .. } | Gesture::Move { start_screen, .. }) => {
                (*start_screen, true)
            }
            Some(
                Gesture::ObjectBox { start_screen, .. }
                | Gesture::Paint {
                    press: start_screen,
                    ..
                }
                | Gesture::Erase {
                    press: start_screen,
                    ..
                }
                | Gesture::Volume {
                    start: start_screen,
                    ..
                },
            ) => (*start_screen, false),
            _ => return false,
        };
        let sideways = self.edge_scroll_armed(canvas.view, g.plot, press.x, point.x, dt);
        let down = vertical
            && edge_armed(g.lanes.top(), g.lanes.bottom(), press.y, point.y)
            && self.edge_scroll_rack(g, point.y, dt);
        sideways || down
    }

    /// Scrolls the view while `x` is in an edge zone of `plot`, faster the further in
    /// it goes (D-204). The piano roll and the Clips strip share it, on this view.
    /// Returns whether the view moved.
    pub(super) fn edge_scroll_at(
        &mut self,
        view: &ProjectView,
        plot: Rect,
        x: f32,
        dt: f32,
    ) -> bool {
        let depth = edge_depth(plot.left(), plot.right(), x);
        if depth == 0.0 {
            return false;
        }
        let speed = (depth * EDGE_SPEED).clamp(-EDGE_MAX_SPEED, EDGE_MAX_SPEED);
        let before = self.viewport.left;
        self.tween = None;
        self.viewport.left += f64::from(speed * dt);
        self.viewport = self.viewport.bounded(view.length_ms, self.width);
        self.viewport.left != before
    }

    /// [`Self::edge_scroll_at`] for an edit drag pressed at `press`: only once it has
    /// gone [`t::DRAG_THRESHOLD`] toward the edge, so a drag begun in an edge zone doesn't
    /// jump the view (D-204).
    pub(super) fn edge_scroll_armed(
        &mut self,
        view: &ProjectView,
        plot: Rect,
        press: f32,
        x: f32,
        dt: f32,
    ) -> bool {
        edge_armed(plot.left(), plot.right(), press, x) && self.edge_scroll_at(view, plot, x, dt)
    }

    /// Scrolls the rack while `y` is in the top or bottom edge zone of the lanes
    /// (D-204), when it has rows out of view.
    fn edge_scroll_rack(&mut self, g: Geometry<'_>, y: f32, dt: f32) -> bool {
        let max = g.max_scroll();
        let depth = edge_depth(g.lanes.top(), g.lanes.bottom(), y);
        if max <= 0.0 || depth == 0.0 {
            return false;
        }
        let speed = (depth * EDGE_SPEED).clamp(-EDGE_MAX_SPEED, EDGE_MAX_SPEED);
        let before = self.scroll;
        self.scroll = (self.scroll + speed * dt).clamp(0.0, max);
        self.scroll != before
    }

    /// The piano roll holds a drag this pass: Follow waits until it lets go (D-204).
    pub(super) fn hold_for_roll(&mut self, ctx: &egui::Context) {
        self.roll_held = Some(ctx.cumulative_pass_nr());
    }

    fn finish(&mut self, canvas: &Canvas<'_>, now: f64, emit: Emit<'_>) -> bool {
        let Some(gesture) = self.gesture.take() else {
            return false;
        };
        let g = canvas.geometry;
        let view = canvas.view;
        match gesture {
            Gesture::Box {
                start_time,
                start_content_y,
                end,
                dragged,
                channel,
                time,
                additive,
                place,
                ..
            } => {
                if !dragged {
                    let instrument = view
                        .project
                        .channel(channel)
                        .is_some_and(Channel::is_instrument);
                    if place && !additive && instrument {
                        // D-117: a Draw click on an instrument lane opens the piano roll
                        // there, since a moment has no pitch to place.
                        self.selection.clear();
                        emit(Intent::Editor(super::Act::OpenPiano(channel, time)));
                        return true;
                    } else if place && !additive {
                        self.place(view, (channel, time), emit);
                    } else if !additive {
                        self.selection.clear();
                    }
                    return false;
                }
                if !additive {
                    self.selection.clear();
                }
                // D-204: the box spans song time and the rack's content, so the parts
                // of it scrolled out of view select too.
                let end_time = self.viewport.time(g.plot, end.x);
                let (from, until) = (start_time.min(end_time), start_time.max(end_time));
                let end_y = end.y - g.lanes.top() + self.scroll;
                let (high, low) = (start_content_y.min(end_y), start_content_y.max(end_y));
                for row in 0..g.layout.channels().min(view.layer.lanes.len()) {
                    // A folded group's channels aren't shown, so they aren't boxed.
                    let Some(place) = g.layout.channel(row) else {
                        continue;
                    };
                    if place.top > low || place.bottom() < high {
                        continue;
                    }
                    let hits = &view.layer.lanes[row].hits;
                    let id = view.project.channels[row].id;
                    self.selection.extend(
                        hits[grid::visible(hits, from, until, |time| *time)]
                            .iter()
                            .map(|&time| (id, time)),
                    );
                }
            }
            Gesture::Move { delta, rows, .. } if delta != 0 || rows != 0 => {
                let events: Vec<_> = self.selection.iter().copied().collect();
                if super::clips::guard_edit(
                    view,
                    self.clips.in_place,
                    Edit::MoveEvents {
                        diff: view.layer.file.clone(),
                        events,
                        delta,
                        rows,
                    },
                    emit,
                ) {
                    self.selection = self.moved(view, delta, rows).collect();
                }
            }
            Gesture::Volume {
                draft,
                changed: true,
                ..
            } => set_curve(emit, view, self.level, draft.points),
            Gesture::Volume {
                draft,
                index,
                toggle: true,
                ..
            } => {
                // The switch shows at once but is sent only once the double-click time
                // has passed (D-93). The last point's curve leads nowhere, so switching
                // it would change nothing, but its click still counts toward a double-click.
                let base = draft.clone();
                let mut draft = draft;
                if index + 1 < draft.points.len() {
                    let curve = &mut draft.points[index].curve;
                    *curve = if *curve == Curve::Linear {
                        Curve::Step
                    } else {
                        Curve::Linear
                    };
                }
                self.pending_toggle = Some(PendingToggle {
                    base,
                    draft,
                    index,
                    at: now,
                });
            }
            Gesture::Paint { channel, times, .. } => {
                let events: Vec<Hit> = times
                    .into_iter()
                    .map(|time| (channel, time))
                    .filter(|hit| !view.layer.contains(hit))
                    .collect();
                if !events.is_empty() {
                    edit(
                        emit,
                        Edit::AddEvents {
                            diff: view.layer.file.clone(),
                            events,
                        },
                    );
                }
            }
            Gesture::Erase { hits, .. } if !hits.is_empty() => {
                self.selection.retain(|hit| !hits.contains(hit));
                edit(
                    emit,
                    Edit::RemoveEvents {
                        diff: view.layer.file.clone(),
                        events: hits.into_iter().collect(),
                    },
                );
            }
            Gesture::ObjectBox {
                start_time,
                end,
                dragged,
                additive,
                ..
            } => {
                if !dragged {
                    if !additive {
                        self.object = None;
                        self.slider_bodies.clear();
                    }
                    seek(emit, start_time.clamp(0.0, view.length_ms));
                } else {
                    // D-204: from the press's song time, wherever the view has scrolled.
                    let end_time = self.viewport.time(g.plot, end.x);
                    let (from, until) = (start_time.min(end_time), start_time.max(end_time));
                    if !additive {
                        self.slider_bodies.clear();
                    }
                    self.object = None;
                    if let Some(objects) = &view.layer.objects {
                        for span in &objects.sliders {
                            if f64::from(span.end) >= from && f64::from(span.start) <= until {
                                self.slider_bodies.insert(span.start);
                            }
                        }
                    }
                    if !self.slider_bodies.is_empty() {
                        emit(Intent::ShowDifficulty);
                    }
                }
            }
            Gesture::Seek { resume: true, .. } => emit(Intent::Transport(Transport::Play)),
            _ => {}
        }
        false
    }

    /// The hits a paint stroke will add: its row and their times.
    pub(crate) fn painting(&self) -> Option<(usize, &BTreeSet<Ms>)> {
        match &self.gesture {
            Some(Gesture::Paint { row, times, .. }) => Some((*row, times)),
            _ => None,
        }
    }

    /// The hits an erase stroke will remove.
    pub(crate) fn erasing(&self) -> Option<&BTreeSet<Hit>> {
        match &self.gesture {
            Some(Gesture::Erase { hits, .. }) => Some(hits),
            _ => None,
        }
    }

    /// The hit under the pointer, for the tools that act on existing hits.
    pub(super) fn hovered_hit(&self, canvas: &Canvas<'_>, point: Pos2) -> Option<Hit> {
        (self.gesture.is_none() && canvas.geometry.lanes.contains(point))
            .then(|| self.hit_at(canvas, point))
            .flatten()
    }

    pub(crate) fn moved<'a>(
        &'a self,
        view: &'a ProjectView,
        delta: Ms,
        rows: i32,
    ) -> impl Iterator<Item = Hit> + 'a {
        self.selection.iter().filter_map(move |&(id, time)| {
            let row = *view.layer.rows.get(&id)? as i32 + rows;
            Some((
                view.project.channels.get(row as usize)?.id,
                time.checked_add(delta)?,
            ))
        })
    }

    fn right_click(
        &mut self,
        canvas: &Canvas<'_>,
        point: Pos2,
        emit: Emit<'_>,
    ) -> Option<ContextTarget> {
        let g = canvas.geometry;
        let view = canvas.view;
        // The overview's top edge is also the lanes' foot: it belongs to the overview,
        // which has no menu, as it does for a click, the cursor and the hint (D-172).
        if g.hscroll.contains(point) {
            return None;
        }
        if g.volume.contains(point) {
            let envelope = curve(view, self.level);
            if let Some(i) = self.volume_point(g, envelope, point) {
                let mut points = envelope.points.clone();
                points.remove(i);
                set_curve(emit, view, self.level, points);
            } else if let Some(i) = self.volume_segment(g, envelope, point) {
                // D-123: the segment itself switches between ramp and step, so the point
                // it starts at needn't be in view.
                let mut points = envelope.points.clone();
                points[i].curve = match points[i].curve {
                    Curve::Linear => Curve::Step,
                    Curve::Step => Curve::Linear,
                };
                set_curve(emit, view, self.level, points);
            }
            return None;
        }
        if g.objects.contains(point) {
            if let Some(target) = self.object_at(canvas, point) {
                return Some(ContextTarget::Object(target));
            }
            if let Some(slider_time) = self.slider_body_at(canvas, point) {
                if !self.slider_bodies.contains(&slider_time) {
                    self.slider_bodies = BTreeSet::from([slider_time]);
                }
                return Some(ContextTarget::SliderBody(slider_time));
            }
            return None;
        }
        if let Some(hit) = self.hit_at(canvas, point) {
            // D-51: a hit's secondary click deletes it; context menus are for the lane and objects.
            edit(
                emit,
                Edit::RemoveEvents {
                    diff: view.layer.file.clone(),
                    events: vec![hit],
                },
            );
            self.selection.remove(&hit);
            return None;
        }
        let row = g.row_at(point.y, self.scroll)?;
        let channel = view.project.channels.get(row)?;
        if channel.is_instrument() {
            return None;
        }
        Some(ContextTarget::Empty((
            channel.id,
            self.snap(view, self.viewport.time(g.plot, point.x)),
        )))
    }

    fn place(&mut self, view: &ProjectView, hit: Hit, emit: Emit<'_>) {
        // A moment has no pitch: notes are placed in the piano roll (design.md §12.4).
        if view
            .project
            .channel(hit.0)
            .is_some_and(Channel::is_instrument)
        {
            return;
        }
        edit(
            emit,
            Edit::AddEvents {
                diff: view.layer.file.clone(),
                events: vec![hit],
            },
        );
        self.selection = BTreeSet::from([hit]);
    }

    /// What the mouse does where it is now, for the hint bar (D-61).
    fn hint(&self, canvas: &Canvas<'_>, point: Pos2, on_hit: bool) -> Hint {
        let g = canvas.geometry;
        let line = Hint::new(self.hover.clone());
        if g.hscroll.contains(point) {
            // D-194: with the playhead locked the bar moves only the view.
            let does = if self.lock_playhead {
                "canvas-do-move-view"
            } else {
                "canvas-do-seek"
            };
            Hint::new(i18n::t("canvas-song-overview"))
                .key(i18n::t("key-click-or-drag"), i18n::t(does))
                .key(keys::t("key-alt-wheel"), i18n::t("canvas-do-zoom"))
        } else if g.volume.contains(point) {
            let on_point = self
                .volume_point(g, curve(canvas.view, self.level), point)
                .is_some();
            if on_point {
                line.key(i18n::t("key-click"), i18n::t("canvas-do-ramp-or-step"))
                    .key(i18n::t("key-double-click"), i18n::t("canvas-do-type-value"))
                    .key(i18n::t("key-drag"), i18n::t("canvas-do-move-point"))
                    // D-205: 1 % steps, apart from Shift+wheel's bigger ones (D-200).
                    .key(keys::t("key-shift-drag"), i18n::t("rail-do-fine"))
                    .key(
                        i18n::t("key-right-click"),
                        i18n::t("canvas-do-delete-point"),
                    )
            } else {
                let add = if self.plain_click_adds {
                    i18n::t("key-click")
                } else {
                    keys::t("key-ctrl-click")
                };
                let line = line.key(add, i18n::t("canvas-do-add-point"));
                if self
                    .volume_segment(g, curve(canvas.view, self.level), point)
                    .is_some()
                {
                    line.key(
                        i18n::t("key-right-click"),
                        i18n::t("canvas-do-ramp-or-step"),
                    )
                } else {
                    line
                }
            }
        } else if g.objects.contains(point) && canvas.view.layer.file.is_none() {
            // D-154: read-only, so the only action is a seek.
            if self.guide_tick_at(canvas, point).is_some() {
                // The readout already says "Click to seek".
                line
            } else {
                Hint::new(i18n::t("canvas-guide-hint"))
                    .key(i18n::t("key-wheel"), i18n::t("canvas-do-seek"))
                    .key(keys::t("key-alt-wheel"), i18n::t("canvas-do-zoom"))
            }
        } else if g.objects.contains(point) {
            if self.object_at(canvas, point).is_some() {
                line.key(i18n::t("key-click"), i18n::t("canvas-do-select-and-seek"))
                    .key(i18n::t("key-right-click"), i18n::t("canvas-do-add-sound"))
            } else if self.slider_body_at(canvas, point).is_some() {
                line.key(i18n::t("key-click"), i18n::t("canvas-do-select-body"))
                    .key(keys::t("key-ctrl-click"), i18n::t("canvas-do-multi-select"))
                    .key(
                        i18n::t("key-drop-sample"),
                        i18n::t("canvas-do-slide-or-whistle"),
                    )
                    .key(i18n::t("key-right-click"), i18n::t("canvas-do-body-sound"))
            } else {
                line.key(i18n::t("key-drag"), i18n::t("canvas-do-select-bodies"))
                    .key(i18n::t("key-click"), i18n::t("canvas-do-seek"))
            }
        } else if self.bookmark_at(canvas, point).is_some() {
            line
        } else if !g.lanes.contains(point) {
            line.key(i18n::t("key-click"), i18n::t("canvas-do-seek"))
                .key(i18n::t("key-wheel"), i18n::t("canvas-do-step-by-snap"))
                .key(keys::t("key-alt-wheel"), i18n::t("canvas-do-zoom"))
                .key(keys::t("key-ctrl-wheel"), i18n::t("canvas-do-change-snap"))
        } else if matches!(
            g.slot_at(point.y, self.scroll).map(|row| row.slot),
            Some(Slot::Group(_))
        ) {
            // A group header's lane is a summary, not a channel (D-177); a collapsed
            // one expands on a double-click (D-191).
            let folded = match g.slot_at(point.y, self.scroll).map(|row| row.slot) {
                Some(Slot::Group(id)) => canvas.view.project.group(id).is_some_and(|g| g.folded),
                _ => false,
            };
            let hint = Hint::new(i18n::t("rail-group-hint"));
            let hint = if folded {
                hint.key(
                    i18n::t("key-double-click"),
                    i18n::t("canvas-do-expand-group"),
                )
            } else {
                hint
            };
            hint.key(i18n::t("key-wheel"), i18n::t("canvas-do-seek"))
                .key(keys::t("key-alt-wheel"), i18n::t("canvas-do-zoom"))
        } else if g.row_at(point.y, self.scroll).is_none() {
            Hint::new(i18n::t("canvas-below-last-channel"))
                .key(i18n::t("key-wheel"), i18n::t("canvas-do-seek"))
                .key(keys::t("key-alt-wheel"), i18n::t("canvas-do-zoom"))
        } else if g
            .row_at(point.y, self.scroll)
            .and_then(|row| canvas.view.project.channels.get(row))
            .is_some_and(Channel::is_instrument)
        {
            // An instrument lane's tools act on moments (design.md §12.4).
            match (self.tool, on_hit) {
                (Tool::Delete, _) => line.key(
                    i18n::t("key-click-or-drag"),
                    i18n::t("canvas-do-delete-moments"),
                ),
                (_, true) => line
                    .key(i18n::t("key-drag"), i18n::t("canvas-do-move"))
                    .key(i18n::t("key-double-click"), i18n::t("canvas-do-open-piano"))
                    .key(i18n::t("key-right-click"), i18n::t("canvas-do-delete")),
                // D-117: a Draw click opens the piano roll here.
                (Tool::Draw, false) => Hint::new(i18n::tf(
                    "canvas-notes-in-piano-roll",
                    &[("hover", self.hover.as_str().into())],
                ))
                .key(i18n::t("key-click"), i18n::t("canvas-do-open-piano"))
                .key(i18n::t("key-drag"), i18n::t("canvas-do-select-moments")),
                (_, false) => Hint::new(i18n::tf(
                    "canvas-notes-in-piano-roll",
                    &[("hover", self.hover.as_str().into())],
                ))
                .key(i18n::t("key-double-click"), i18n::t("canvas-do-open-piano"))
                .key(i18n::t("key-drag"), i18n::t("canvas-do-select-moments")),
            }
        } else {
            match (self.tool, on_hit) {
                (Tool::Paint, _) => line
                    .key(i18n::t("key-drag"), i18n::t("canvas-do-paint"))
                    .key(i18n::t("key-right-click"), i18n::t("canvas-do-delete")),
                (Tool::Delete, _) => line.key(
                    i18n::t("key-click-or-drag"),
                    i18n::t("canvas-do-delete-hits"),
                ),
                (_, true) => line
                    .key(i18n::t("key-drag"), i18n::t("canvas-do-move"))
                    .key(i18n::t("key-right-click"), i18n::t("canvas-do-delete"))
                    .key(
                        keys::t("key-ctrl-click"),
                        i18n::t("canvas-do-add-to-selection"),
                    ),
                (Tool::Draw, false) => line
                    .key(i18n::t("key-click"), i18n::t("canvas-do-place-hit"))
                    .key(i18n::t("key-drag"), i18n::t("canvas-do-select"))
                    .key(i18n::t("key-wheel"), i18n::t("canvas-do-seek")),
                (Tool::Select, false) => line
                    .key(i18n::t("key-drag"), i18n::t("canvas-do-select-hits"))
                    .key(i18n::t("key-wheel"), i18n::t("canvas-do-seek")),
            }
        }
    }

    fn readout(&self, canvas: &Canvas<'_>, point: Pos2) -> String {
        let view = canvas.view;
        let g = canvas.geometry;
        let time = self.viewport.time(g.plot, point.x);
        if let Some(Gesture::Volume { draft, index, .. }) = &self.gesture {
            let node = draft.points[*index];
            return i18n::tf(
                "canvas-volume-at",
                &[
                    ("volume", node.volume.into()),
                    ("time", grid::timecode(f64::from(node.time)).into()),
                ],
            );
        }
        if g.hscroll.contains(point) {
            // D-172: where a click on the song overview would seek, or with the playhead
            // locked, the time the view would centre on (D-194).
            return match self.overview_bookmark(canvas, point.x) {
                Some(mark) => i18n::tf(
                    "canvas-bookmark-at",
                    &[("time", grid::timecode(f64::from(mark)).into())],
                ),
                None => grid::timecode(Self::overview_time(canvas, point.x)),
            };
        }
        if g.volume.contains(point) {
            return i18n::tf(
                "canvas-volume-at",
                &[
                    ("volume", curve(view, self.level).at(time).round().into()),
                    ("time", grid::timecode(time).into()),
                ],
            );
        }
        if let Some(mark) = self.bookmark_at(canvas, point) {
            return i18n::tf(
                "canvas-bookmark-at",
                &[("time", grid::timecode(f64::from(mark)).into())],
            );
        }
        if let Some((file, edge)) = self.guide_tick_at(canvas, point) {
            let label = view
                .project
                .diff(file)
                .map_or(file, |diff| diff.label.as_str());
            return i18n::tf(
                "canvas-guide-object",
                &[
                    ("time", grid::timecode(f64::from(edge.time)).into()),
                    ("object", super::edge_name(edge.kind).into()),
                    ("difficulty", label.into()),
                ],
            );
        }
        if g.objects.contains(point)
            && let Some(objects) = &view.layer.objects
        {
            if let Some(target) = self.object_at(canvas, point) {
                let label = match target {
                    Target::Edge(i) => super::edge_name(objects.timeline.edges[i].kind),
                    Target::Tick(_) => i18n::t("edge-slider-tick"),
                };
                return i18n::tf(
                    "canvas-object-at",
                    &[
                        ("object", label.into()),
                        (
                            "time",
                            grid::timecode(f64::from(objects.time(target).unwrap_or_default()))
                                .into(),
                        ),
                    ],
                );
            }
            if let Some(slider_time) = self.slider_body_at(canvas, point)
                && let Some(span) = objects.slider_by_time(slider_time)
            {
                let dur = span.end.saturating_sub(span.start);
                let detail = objects
                    .slider_plays
                    .get(&slider_time)
                    .map(|play| {
                        let label = |s: &hs_export::ResolvedSliderSample| match s {
                            hs_export::ResolvedSliderSample::Skin => i18n::t("canvas-body-skin"),
                            hs_export::ResolvedSliderSample::Silent { .. } => {
                                i18n::t("canvas-body-silent")
                            }
                            hs_export::ResolvedSliderSample::File {
                                path, volume_pct, ..
                            } => {
                                let name = path.file_name().map_or_else(
                                    || i18n::t("canvas-body-file"),
                                    |n| n.to_string_lossy().into_owned(),
                                );
                                if *volume_pct < 100 {
                                    file_gain(name, u32::from(*volume_pct))
                                } else {
                                    name
                                }
                            }
                        };
                        body_sounds(
                            rail::set_name(play.set),
                            label(&play.slide),
                            play.whistle_sample.as_ref().map(label),
                        )
                    })
                    .or_else(|| {
                        view.layer
                            .file
                            .as_deref()
                            .and_then(|f| view.project.diff(f))
                            .and_then(|d| {
                                d.overrides.iter().rev().find_map(|o| match o {
                                    Override::SliderBody {
                                        slider_time: t,
                                        sample_set,
                                        whistle,
                                        slide,
                                        whistle_sample,
                                    } if *t == slider_time => {
                                        let name = |s: &Option<SliderSample>| match s {
                                            Some(SliderSample::File { path, volume }) => file_gain(
                                                path.file_name().map_or_else(
                                                    || i18n::t("canvas-body-file"),
                                                    |n| n.to_string_lossy().into_owned(),
                                                ),
                                                (volume * 100.0).round() as u32,
                                            ),
                                            Some(SliderSample::Silent) => {
                                                i18n::t("canvas-body-silent")
                                            }
                                            Some(SliderSample::SkinDefault) => {
                                                i18n::t("canvas-body-skin")
                                            }
                                            None => i18n::t("canvas-body-default"),
                                        };
                                        Some(body_sounds(
                                            rail::set_name(*sample_set),
                                            name(slide),
                                            whistle.then(|| name(whistle_sample)),
                                        ))
                                    }
                                    _ => None,
                                })
                            })
                    });
                let at = grid::timecode(f64::from(slider_time));
                return match detail {
                    Some(desc) => i18n::tf(
                        "canvas-slider-body-sounds",
                        &[
                            ("time", at.into()),
                            ("duration", dur.into()),
                            ("sounds", desc.into()),
                        ],
                    ),
                    None => i18n::tf(
                        "canvas-slider-body",
                        &[("time", at.into()), ("duration", dur.into())],
                    ),
                };
            }
        }
        if let Some(row) = g.row_at(point.y, self.scroll)
            && let Some(channel) = view.project.channels.get(row)
        {
            let hit = self.hit_at(canvas, point);
            let at = hit.map_or_else(|| self.snap(view, time), |hit| hit.1);
            let at = grid::timecode(f64::from(at));
            // D-178: a dropped or mixed hit says under whom.
            if let Some(&(rule, under)) = hit.and_then(|hit| view.layer.stacked.get(&hit)) {
                let under = view.project.channel(under).map_or("", |c| c.name.as_str());
                let key = match rule {
                    hs_core::Stacked::Drop => "canvas-stacked-drop",
                    _ => "canvas-stacked-mix",
                };
                return i18n::tf(
                    "canvas-hit-at-merged",
                    &[
                        ("channel", channel.name.as_str().into()),
                        ("time", at.into()),
                        ("merge", i18n::tf(key, &[("channel", under.into())]).into()),
                    ],
                );
            }
            // D-134: a merged hit says which set it plays in, and under whom.
            return match hit.and_then(|hit| view.layer.merged.get(&hit)) {
                Some(merge) => i18n::tf(
                    "canvas-hit-at-merged",
                    &[
                        ("channel", channel.name.as_str().into()),
                        ("time", at.into()),
                        ("merge", merge.note().into()),
                    ],
                ),
                None => i18n::tf(
                    "canvas-hit-at",
                    &[
                        ("channel", channel.name.as_str().into()),
                        ("time", at.into()),
                    ],
                ),
            };
        }
        grid::timecode(time)
    }

    pub(crate) fn draft(&self) -> Option<&VolumeEnvelope> {
        match &self.gesture {
            Some(Gesture::Volume { draft, .. }) => Some(draft),
            _ => self.pending_toggle.as_ref().map(|pending| &pending.draft),
        }
    }

    /// Sends a waiting ramp/step switch once the double-click time has passed (D-93).
    fn settle_toggle(&mut self, ctx: &egui::Context, view: &ProjectView, now: f64, emit: Emit<'_>) {
        let Some(pending) = &self.pending_toggle else {
            return;
        };
        let left = DOUBLE_CLICK_SECONDS - (now - pending.at);
        if left > 0.0 {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
        } else if let Some(pending) = self.pending_toggle.take() {
            Self::send_toggle(pending, view, self.level, emit);
        }
    }

    fn send_toggle(
        pending: PendingToggle,
        view: &ProjectView,
        level: Option<ChannelId>,
        emit: Emit<'_>,
    ) {
        // Dropped if something else changed the curve meanwhile, such as an undo.
        if pending.draft != pending.base && pending.base == *curve(view, level) {
            set_curve(emit, view, level, pending.draft.points);
        }
    }

    /// The value bubble over the Hit volume lane (D-93): the point being dragged, the
    /// point under the pointer, or the curve's value where the pointer is.
    pub(super) fn volume_bubble(
        &self,
        canvas: &Canvas<'_>,
        hover: Option<Pos2>,
    ) -> Option<VolumeBubble> {
        let g = canvas.geometry;
        let bubble = |envelope: &VolumeEnvelope, index: usize| {
            let node = envelope.points[index];
            VolumeBubble {
                at: pos2(
                    self.viewport.x(g.plot, f64::from(node.time)),
                    g.volume_y(f64::from(node.volume)),
                ),
                volume: f64::from(node.volume),
                time: f64::from(node.time),
                point: true,
            }
        };
        if let Some(Gesture::Volume { draft, index, .. }) = &self.gesture {
            return Some(bubble(draft, *index));
        }
        if self.gesture.is_some() || self.volume_entry.is_some() {
            return None;
        }
        let point = hover.filter(|point| g.volume.contains(*point))?;
        let envelope = self
            .draft()
            .unwrap_or_else(|| curve(canvas.view, self.level));
        if let Some(index) = self.volume_point(g, envelope, point) {
            return Some(bubble(envelope, index));
        }
        let time = self.viewport.time(g.plot, point.x).max(0.0);
        let volume = envelope.at(time);
        Some(VolumeBubble {
            at: pos2(point.x, g.volume_y(volume)),
            volume,
            time,
            point: false,
        })
    }

    /// D-205: a tab on a hovered point's value bubble (D-93) saying a double-click types
    /// the value, flush with the bubble on its side away from the point.
    fn type_caption(&self, ctx: &egui::Context, canvas: &Canvas<'_>, hover: Option<Pos2>) {
        let Some(bubble) = self
            .volume_bubble(canvas, hover)
            .filter(|bubble| bubble.point && self.gesture.is_none())
        else {
            return;
        };
        let g = canvas.geometry;
        let p = ctx
            .layer_painter(egui::LayerId::new(
                egui::Order::Tooltip,
                Id::new("timeline-volume-bubble"),
            ))
            .with_clip_rect(g.plot);
        // The value bubble as the timeline's painter lays it out.
        let value = p.layout_no_wrap(
            format!("{:.0}%", bubble.volume),
            egui::FontId::monospace(t::META_SIZE + 1.0),
            t::TEXT,
        );
        let time = p.layout_no_wrap(
            grid::timecode(bubble.time),
            egui::FontId::monospace(t::META_SIZE - 1.0),
            t::DIM,
        );
        let pad = vec2(6.0, 3.0);
        let above = vec2(
            value.size().x + 6.0 + time.size().x,
            value.size().y.max(time.size().y),
        ) + pad * 2.0;
        let caption = p.layout_no_wrap(
            i18n::t("canvas-bubble-type"),
            egui::FontId::proportional(t::META_SIZE - 1.0),
            t::DIM,
        );
        let size = vec2(
            (caption.size().x + pad.x * 2.0).max(above.x),
            caption.size().y + pad.y * 2.0,
        );
        let (pivot, anchor) = bubble_place(g, bubble.at, above.y);
        let top = if pivot == egui::Align2::CENTER_BOTTOM {
            let top = anchor.y - above.y - size.y + 1.0;
            if top >= g.plot.top() {
                top
            } else {
                // No room over the bubble: under the point instead.
                bubble.at.y + t::BUBBLE_OFFSET
            }
        } else {
            anchor.y + above.y - 1.0
        };
        let mut rect = Rect::from_min_size(pos2(bubble.at.x - size.x / 2.0, top), size);
        // Kept whole at the plot's edges, as the bubble is.
        let shift = (g.plot.left() + 2.0 - rect.left()).max(0.0)
            + (g.plot.right() - 2.0 - rect.right()).min(0.0);
        rect = rect.translate(vec2(shift, 0.0));
        p.rect(
            rect,
            t::SMALL,
            t::SURFACE,
            t::stroke(t::EDGE),
            egui::StrokeKind::Inside,
        );
        p.galley(
            pos2(
                rect.center().x - caption.size().x / 2.0,
                rect.center().y - caption.size().y / 2.0,
            ),
            caption,
            t::DIM,
        );
    }

    /// Whether a volume point's value is being typed (D-93).
    #[cfg(test)]
    pub(super) fn typing_volume(&self) -> bool {
        self.volume_entry.is_some()
    }

    /// The field a double-click on a volume point opens over it (D-93). Enter or
    /// clicking away sets the typed value and Esc keeps the old one, as in D-87.
    fn volume_entry(&mut self, ctx: &egui::Context, canvas: &Canvas<'_>, emit: Emit<'_>) {
        let Some(entry) = &mut self.volume_entry else {
            return;
        };
        let view = canvas.view;
        let g = canvas.geometry;
        let current = curve(view, self.level);
        let index = (*current == entry.base)
            .then(|| {
                current
                    .points
                    .binary_search_by_key(&entry.time, |p| p.time)
                    .ok()
            })
            .flatten();
        let Some(index) = index else {
            // The curve changed under the field, by an undo say: there is nothing to set.
            self.volume_entry = None;
            return;
        };
        let node = current.points[index];
        let id = volume_entry_id();
        if entry.fresh {
            // Opened while the double-click's button is still down, the field would take
            // its release for a click elsewhere and close at once.
            if ctx.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
                ctx.request_repaint();
                return;
            }
            entry.fresh = false;
            widgets::open_percent_entry(ctx, id, node.volume as f32 / 100.0);
        }
        let at = pos2(
            self.viewport
                .x(g.plot, f64::from(node.time))
                .clamp(g.plot.left(), g.plot.right()),
            g.volume_y(f64::from(node.volume)),
        );
        let (pivot, anchor) = bubble_place(g, at, t::ENTRY_HEIGHT);
        let mut typed = None;
        egui::Area::new(id.with("area"))
            .order(egui::Order::Foreground)
            .pivot(pivot)
            .fixed_pos(anchor)
            .show(ctx, |ui| {
                t::bubble().show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(vec2(34.0, 18.0), Sense::hover());
                        typed = widgets::percent_entry(
                            ui,
                            rect,
                            id,
                            node.volume as f32 / 100.0,
                            t::TEXT,
                        )
                        .1;
                        ui.label(
                            egui::RichText::new("%")
                                .monospace()
                                .size(t::META_SIZE)
                                .color(t::DIM),
                        );
                    });
                });
            });
        if widgets::percent_entry_open(ctx, id) {
            return;
        }
        self.volume_entry = None;
        // osu! takes 5 % to 100 % (hs_core::VolumePoint).
        let Some(volume) = typed.map(|v| ((v * 100.0).round() as u32).clamp(5, 100)) else {
            return;
        };
        if volume != node.volume {
            let mut points = current.points.clone();
            points[index].volume = volume;
            set_curve(emit, view, self.level, points);
        }
    }

    pub(crate) fn marquee(&self) -> Option<Rect> {
        match self.gesture {
            Some(Gesture::Box {
                start,
                end,
                dragged: true,
                ..
            }) => Some(Rect::from_two_pos(start, end)),
            _ => None,
        }
    }

    pub(crate) fn move_delta(&self) -> Option<(Ms, i32)> {
        match self.gesture {
            Some(Gesture::Move { delta, rows, .. }) if delta != 0 || rows != 0 => {
                Some((delta, rows))
            }
            _ => None,
        }
    }

    pub(crate) fn ghost(
        &self,
        view: &ProjectView,
        geo: Geometry,
        point: Pos2,
    ) -> Option<(usize, Ms)> {
        if self.gesture.is_some() || !geo.lanes.contains(point) {
            return None;
        }
        let row = geo.row_at(point.y, self.scroll)?;
        let lane = view.layer.lanes.get(row)?;
        if matches!(self.tool, Tool::Delete | Tool::Select)
            || view.project.channels.get(row)?.is_instrument()
        {
            return None;
        }
        let time = self.viewport.time(geo.plot, point.x);
        let snapped = self.snap(view, time);
        if let Some(clip) = self.clips.in_place.and_then(|id| view.project.clip(id)) {
            let (first, end) = super::clips::in_place_span(view, clip)?;
            if !(first.floor()..end.floor()).contains(&f64::from(snapped)) {
                return None;
            }
        }
        grid::nearest(&lane.hits, time, |t| *t, self.reach(view, time))
            .is_none()
            .then_some((row, snapped))
    }
}

pub fn surface_id() -> Id {
    Id::new("timeline-editing-surface")
}

fn volume_entry_id() -> Id {
    Id::new("timeline-volume-entry")
}

/// Where a bubble `height` tall goes for a point at `at` in the Hit volume lane (D-93):
/// above the point, or below it when the plot has no room above. Returns the bubble's
/// pivot and the position that pivot is placed at.
pub(crate) fn bubble_place(g: Geometry, at: Pos2, height: f32) -> (egui::Align2, Pos2) {
    if at.y - t::BUBBLE_OFFSET - height >= g.plot.top() {
        (
            egui::Align2::CENTER_BOTTOM,
            pos2(at.x, at.y - t::BUBBLE_OFFSET),
        )
    } else {
        (
            egui::Align2::CENTER_TOP,
            pos2(at.x, at.y + t::BUBBLE_OFFSET),
        )
    }
}

pub fn envelope(view: &ProjectView) -> &VolumeEnvelope {
    view.layer
        .file
        .as_deref()
        .and_then(|file| view.project.diff(file))
        .and_then(|diff| diff.volume.as_ref())
        .unwrap_or(&view.project.volume)
}

pub fn edit(emit: Emit<'_>, edit: Edit) {
    emit(Intent::Job(Job::Edit(edit)));
}

pub fn seek(emit: Emit<'_>, time: f64) {
    emit(Intent::Transport(Transport::Seek { ms: time.max(0.0) }));
}

/// A slider body sample file at a reduced volume, such as `slide.wav 60%`.
fn file_gain(name: String, volume: u32) -> String {
    i18n::tf(
        "canvas-body-file-gain",
        &[("file", name.into()), ("volume", volume.into())],
    )
}

/// A slider body's sounds for the readout: its set's slide, and its whistle if it has one.
fn body_sounds(set: &str, slide: String, whistle: Option<String>) -> String {
    match whistle {
        Some(whistle) => i18n::tf(
            "canvas-body-slide-whistle",
            &[
                ("set", set.into()),
                ("slide", slide.into()),
                ("whistle", whistle.into()),
            ],
        ),
        None => i18n::tf(
            "canvas-body-slide",
            &[("set", set.into()), ("slide", slide.into())],
        ),
    }
}

/// The curve the Volume lane shows and edits: a channel's level curve while one is open
/// there (D-179), else the hit volume (D-44).
pub fn curve(view: &ProjectView, level: Option<ChannelId>) -> &VolumeEnvelope {
    level
        .and_then(|id| view.project.channel(id))
        .map_or_else(|| envelope(view), |channel| &channel.level)
}

/// Sends a new curve for the Volume lane: the open channel's level (D-179), or the hit
/// volume.
fn set_curve(
    emit: Emit<'_>,
    view: &ProjectView,
    level: Option<ChannelId>,
    points: Vec<VolumePoint>,
) {
    match level.filter(|&id| view.project.channel(id).is_some()) {
        Some(channel) => edit(emit, Edit::SetLevel { channel, points }),
        None => set_volume(emit, view, points),
    }
}

fn set_volume(emit: Emit<'_>, view: &ProjectView, points: Vec<VolumePoint>) {
    edit(
        emit,
        Edit::SetVolume {
            diff: view.layer.file.clone(),
            points: Some(points),
        },
    );
}

/// What the empty-timeline card says and offers (D-155): the starter kit first, then
/// a blank channel and the two imports.
fn empty_card_body(ui: &mut Ui, emit: Emit<'_>) {
    ui.label(t::display(i18n::t("canvas-start-title"), t::TITLE_SIZE));
    ui.add(egui::Label::new(t::muted(i18n::t("canvas-start-detail"))).wrap());
    ui.add_space(t::SMALL);
    ui.horizontal_wrapped(|ui| {
        let kit = t::primary(
            ui,
            (t::icon(icons::PLUS), i18n::t("canvas-add-starter-kit")),
        );
        if widgets::describe(kit, &i18n::t("canvas-add-starter-kit-hint"), "").clicked() {
            emit(Intent::Job(Job::AddStarterKit));
        }
        for (label, hint, job) in [
            (
                "canvas-add-blank-channel",
                "canvas-add-blank-channel-hint",
                Job::AddChannel,
            ),
            (
                "canvas-import-hitsounds",
                "canvas-import-hitsounds-hint",
                Job::HitsoundImport(None),
            ),
            (
                "canvas-import-midi",
                "canvas-import-midi-hint",
                Job::ImportMidi(None),
            ),
        ] {
            if widgets::describe(ui.button(i18n::t(label)), &i18n::t(hint), "").clicked() {
                emit(Intent::Job(job));
            }
        }
    });
}
