//! The piano roll (D-97): one instrument channel's notes by key and time, in its own
//! bottom panel under the timeline (D-106 (8)). Its time axis is the timeline's: the
//! same viewport, snap divisor, tool and snap, so the two scroll and zoom together, and
//! its keyboard column is as wide as the channel rack.

use super::{
    canvas::{self, Clip, Timeline, Tool, WheelArea, edit},
    grid::{self, Ticks},
    rail,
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
    self, Align, Align2, Color32, CursorIcon, FontId, Id, Key, Layout, Mesh, Modifiers,
    PointerButton, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2,
};
use egui_phosphor::regular as icons;
use hs_core::{Channel, ChannelId, Edit, InstrumentSource, Ms, Note, NoteKey, instrument::MiddleC};
use hs_session::Clock;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// The height of one key row.
pub const KEY_HEIGHT: f32 = 14.0;
/// The piano keys at the right of the keyboard column; the names sit left of them.
const KEYBOARD_WIDTH: f32 = 72.0;
/// The velocity lane under the notes (§12.5).
pub const VELOCITY_HEIGHT: f32 = 48.0;
pub(crate) const HEADER_HEIGHT: f32 = 32.0;
/// The fewest points a channel's name or sound is cut to in the header (§15.3).
const SHORTEST_NAME: f32 = 48.0;
/// The hollow-note swatch beside *Not heard* in the header (D-117).
const LEGEND_GLYPH: egui::Vec2 = vec2(14.0, 8.0);
/// How close to a note's right end a press resizes it.
const EDGE_GRAB: f32 = 5.0;
/// How long a key plays when it is clicked or a note is placed.
const AUDITION_MS: Ms = 600;
/// The default panel height.
pub const DEFAULT_HEIGHT: f32 = 300.0;

/// The panel's state. The selection is of notes of the shown channel, by identity.
pub struct PianoRoll {
    pub selection: BTreeSet<NoteKey>,
    /// The channel the selection and the view belong to.
    channel: Option<ChannelId>,
    /// Pitch scroll in points from the top row.
    pub(crate) scroll: f32,
    /// Per channel: show only the keys in use (§12.5). Off at first for an empty
    /// channel and on for one with notes; kept once chosen.
    pub(crate) fold: HashMap<ChannelId, bool>,
    /// Scroll the keys so the notes at this time show (a double-click on a lane).
    reveal: Option<Ms>,
    /// Move keyboard focus to the roll surface on its next draw (§12.5).
    focus: bool,
    gesture: Option<Gesture>,
    /// What a placed note starts with: the last used length and volume (§12.5).
    pub last_length: Ms,
    pub last_volume: f32,
    /// The key of the last placed or moved note, for Enter at the playhead.
    last_key: u8,
    /// The difficulty whose objects guide the base layer (§12.5). `None` picks the one
    /// with the most objects; `Some("")` shows none.
    objects_from: Option<String>,
    /// Copied notes, timed from the earliest (D-88).
    clipboard: Vec<Note>,
    /// The Edit menu and palette can copy between frames (D-88).
    clipboard_text: Option<String>,
    /// A velocity bar's value being typed after a double-click on it (D-93).
    entry: Option<VelocityEntry>,
    /// Where the pointer is, for the hint bar.
    pub hover: String,
    /// Where the parts were drawn last frame; `None` while no instrument is shown.
    pub(crate) layout: Option<RollLayout>,
    /// A right-click on empty space opened the selection menu.
    menu: bool,
    /// How much of the header's right-hand group is folded away (§15.3).
    header: HeaderFit,
    /// Latest key to play (channel, key, length), sent after edits and the previous
    /// preview so fast drags don't queue every intermediate pitch (§12.5).
    audition: Option<(ChannelId, u8, Ms)>,
}

/// How much of the piano roll header's right-hand group is folded away, fewest words
/// first: the hollow-note legend, then the *Check against* caption, then the Fold
/// button's word. Like the toolbar, it folds by the room the words need in the language
/// in use, so a long translation never runs into the panel beside it (design.md §15.3).
struct HeaderFit {
    /// What the widths in `seen` were measured for ([`HeaderKey`]).
    key: HeaderKey,
    /// 0 shows everything; [`HeaderFit::MOST`] folds every step.
    level: usize,
    /// The width the right-hand group took at each level, once drawn.
    seen: [Option<f32>; 4],
}

/// What the right-hand group's widths depend on: the language in use, whether the
/// Guide picker and its legend are shown (the Base layer with difficulties), and
/// whether an instrument, and with it the Fold button, is shown. A change to any of
/// them makes every width seen so far stale.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct HeaderKey {
    locale: crate::i18n::Locale,
    guided: bool,
    channel: bool,
}

impl HeaderFit {
    const MOST: usize = 3;
}

impl Default for HeaderFit {
    fn default() -> Self {
        Self {
            key: HeaderKey {
                locale: crate::i18n::current_locale(),
                guided: false,
                channel: false,
            },
            level: 0,
            seen: [None; 4],
        }
    }
}

impl Default for PianoRoll {
    fn default() -> Self {
        Self {
            selection: BTreeSet::new(),
            channel: None,
            scroll: f32::NAN,
            fold: HashMap::new(),
            reveal: None,
            focus: false,
            gesture: None,
            last_length: 0,
            last_volume: 1.0,
            last_key: 60,
            objects_from: None,
            clipboard: Vec::new(),
            clipboard_text: None,
            entry: None,
            hover: String::new(),
            layout: None,
            menu: false,
            header: HeaderFit::default(),
            audition: None,
        }
    }
}

struct VelocityEntry {
    note: NoteKey,
    /// The field has yet to be opened with the note's value.
    fresh: bool,
}

enum Gesture {
    /// Drag on empty space: box select. A click without a drag places a note (Draw).
    Box {
        /// D-204: the press's song time on the shared view, so the box's first corner
        /// stays on its beat while the view scrolls.
        start_time: f64,
        /// Where the press was on screen: the drag threshold and edge arming count from it.
        start_screen: Pos2,
        /// The first corner on screen this frame, placed from `start_time`.
        start: Pos2,
        end: Pos2,
        /// The pointer went [`t::DRAG_THRESHOLD`] from the press: a box, not a click.
        dragged: bool,
        additive: bool,
        place: Option<(Ms, u8)>,
    },
    Move {
        start: Pos2,
        /// The press's song time less the grabbed note's (D-204), so the notes glide
        /// with the pointer while the view scrolls under it.
        grab_offset_ms: f64,
        anchor: NoteKey,
        /// Snapshot of the key rows at drag start so folded-mode extra keys don't shift indices mid-drag.
        base_keys: Vec<u8>,
        delta: Ms,
        keys: i32,
    },
    Resize {
        anchor: NoteKey,
        delta: Ms,
        /// Where the press was on screen, for edge arming (D-204).
        press: Pos2,
    },
    Paint {
        key: u8,
        times: BTreeSet<Ms>,
        last: f64,
        press: Pos2,
    },
    Erase {
        notes: BTreeSet<NoteKey>,
        /// Where the last frame's scan ended: its song time and its height, so a
        /// scrolling view misses no note (D-204).
        last_time: f64,
        last_y: f32,
        press: Pos2,
    },
    Velocity {
        start: Pos2,
        last: Pos2,
        draft: BTreeMap<NoteKey, f32>,
        moved: bool,
    },
    /// The pitch scrollbar, grabbed this far below its handle's top.
    Scroll { grab: f32 },
}

/// Where the parts of the panel are this frame.
#[derive(Clone, Copy)]
pub(crate) struct RollLayout {
    pub body: Rect,
    pub keys: Rect,
    pub notes: Rect,
    pub label: Rect,
    pub velocity: Rect,
    pub vscroll: Rect,
}

impl RollLayout {
    pub fn new(body: Rect) -> Self {
        let left = body.left() + canvas::rail_width(body.width());
        let right = (body.right() - t::TIMELINE_SCROLLBAR).max(left);
        let split = (body.bottom() - VELOCITY_HEIGHT).max(body.top());
        Self {
            body,
            keys: Rect::from_min_max(body.min, pos2(left, split)),
            notes: Rect::from_min_max(pos2(left, body.top()), pos2(right, split)),
            label: Rect::from_min_max(pos2(body.left(), split), pos2(left, body.bottom())),
            velocity: Rect::from_min_max(pos2(left, split), pos2(right, body.bottom())),
            vscroll: Rect::from_min_max(pos2(right, body.top()), pos2(body.right(), split)),
        }
    }

    pub(crate) fn velocity_y(self, volume: f32) -> f32 {
        let lane = self.velocity.shrink2(vec2(0.0, 6.0));
        lane.bottom() - volume.clamp(0.0, 1.0) * lane.height()
    }

    fn velocity_at(self, y: f32) -> f32 {
        let lane = self.velocity.shrink2(vec2(0.0, 6.0));
        let value = (lane.bottom() - y) / lane.height().max(1.0);
        // Whole percents, as the bubble shows them.
        (value.clamp(0.01, 1.0) * 100.0).round() / 100.0
    }
}

/// The key rows shown, top to bottom.
pub(crate) struct Rows {
    pub keys: Vec<u8>,
}

impl Rows {
    fn new(channel: &Channel, folded: bool, extra: impl IntoIterator<Item = u8>) -> Self {
        if !folded {
            return Self {
                keys: (0..=127).rev().collect(),
            };
        }
        let mut used: BTreeSet<u8> = channel.notes.iter().map(|n| n.key).collect();
        used.extend(extra);
        if used.is_empty() {
            used.insert(60);
        }
        Self {
            keys: used.into_iter().rev().collect(),
        }
    }

    fn index(&self, key: u8) -> Option<usize> {
        self.keys.binary_search_by(|k| key.cmp(k)).ok()
    }

    fn height(&self) -> f32 {
        self.keys.len() as f32 * KEY_HEIGHT
    }
}

fn is_black(key: u8) -> bool {
    matches!(key % 12, 1 | 3 | 6 | 8 | 10)
}

/// The key names of the channel's source: a kit's middle-C convention, or C4 for a
/// SoundFont and for kits named by MIDI number.
fn middle_c(channel: &Channel) -> Option<MiddleC> {
    match &channel.instrument {
        Some(InstrumentSource::Kit(kit)) => kit.middle_c,
        _ => None,
    }
}

pub fn key_name(channel: &Channel, key: u8) -> String {
    hs_core::kit::note_name(key, middle_c(channel))
}

/// The header's word on the sound, without repeating the channel's name (D-117):
/// *Keysound kit*, *Rhodes kit* or *SoundFont Sine · 000:048*.
fn source_label(channel: &Channel) -> String {
    match &channel.instrument {
        None => i18n::t("piano-no-sound"),
        Some(InstrumentSource::Kit(kit)) if kit.name == channel.name => {
            i18n::t("piano-keysound-kit")
        }
        Some(InstrumentSource::Kit(kit)) => {
            i18n::tf("piano-named-kit", &[("kit", kit.name.as_str().into())])
        }
        Some(InstrumentSource::SoundFont(sf)) => i18n::tf(
            "piano-soundfont-preset",
            &[
                (
                    "soundfont",
                    sf.path
                        .file_stem()
                        .map_or_else(
                            || i18n::t("channel-soundfont"),
                            |stem| stem.to_string_lossy().into_owned(),
                        )
                        .into(),
                ),
                ("preset", format!("{:03}:{:03}", sf.bank, sf.preset).into()),
            ],
        ),
    }
}

/// The keys the channel's sound has a sample for, lowest first.
pub fn sounding_keys(channel: &Channel) -> Vec<u8> {
    let Some(source) = channel.instrument.as_ref() else {
        return Vec::new();
    };
    (0..=127).filter(|&k| source.has_key(k)).collect()
}

/// The key in `keys` nearest `target`; the lower one on a tie.
pub fn nearest(keys: &[u8], target: u8) -> Option<u8> {
    keys.iter()
        .copied()
        .min_by_key(|&k| (k.abs_diff(target), k))
}

pub fn surface_id() -> Id {
    Id::new("piano-roll-surface")
}

fn entry_id() -> Id {
    Id::new("piano-roll-velocity-entry")
}

/// What the frame works with.
struct Frame<'a> {
    view: &'a ProjectView,
    clock: &'a Clock,
    channel: &'a Channel,
    layout: RollLayout,
    rows: Rows,
    /// The base layer: notes are edited there only (§12.13).
    editable: bool,
    /// The longest note, so drawing and picking reach back far enough.
    longest: Ms,
}

impl Frame<'_> {
    fn row_top(&self, index: usize, scroll: f32) -> f32 {
        self.layout.notes.top() + index as f32 * KEY_HEIGHT - scroll
    }

    fn key_at(&self, y: f32, scroll: f32) -> Option<u8> {
        if y < self.layout.notes.top() {
            return None;
        }
        let index = ((y - self.layout.notes.top() + scroll) / KEY_HEIGHT).floor() as usize;
        self.rows.keys.get(index).copied()
    }

    fn max_scroll(&self) -> f32 {
        (self.rows.height() - self.layout.notes.height()).max(0.0)
    }

    /// The live moments of the channel in this layer, and the removed ones (§12.13).
    fn lane(&self) -> (&[Ms], &[Ms]) {
        self.view
            .layer
            .rows
            .get(&self.channel.id)
            .and_then(|&row| self.view.layer.lanes.get(row))
            .map_or((&[][..], &[][..]), |lane| {
                (lane.hits.as_slice(), lane.removed.as_slice())
            })
    }

    fn live(&self, time: Ms) -> bool {
        self.editable || self.lane().0.binary_search(&time).is_ok()
    }
}

impl PianoRoll {
    /// Keeps the selection to notes that still exist, once a new view arrives.
    pub fn adopt(&mut self, view: &ProjectView) {
        let channel = self.channel.and_then(|id| view.project.channel(id));
        match channel {
            Some(channel) => self.selection.retain(|&id| channel.note(id).is_some()),
            None => self.selection.clear(),
        }
        self.gesture = None;
        self.entry = None;
    }

    pub fn reset(&mut self) {
        self.selection.clear();
        self.gesture = None;
        self.entry = None;
    }

    /// Keys run before drawing. Switch first so an immediate paste reaches the
    /// new instrument and a cut can never use the previous instrument's selection.
    pub(super) fn switch_channel(&mut self, id: ChannelId) {
        if self.channel != Some(id) {
            self.reset();
            self.channel = Some(id);
            self.scroll = f32::NAN;
        }
    }

    pub(super) fn request_focus(&mut self) {
        self.focus = true;
    }

    pub(super) fn clipboard_len(&self) -> usize {
        self.clipboard.len()
    }

    /// Opens on `channel` at `time`: the timeline is already there, so only the keys
    /// scroll to the notes of that moment.
    pub fn reveal(&mut self, channel: ChannelId, time: Ms) {
        self.switch_channel(channel);
        self.reveal = Some(time);
        self.focus = true;
    }

    /// Draws the panel. Returns whether its close button was pressed.
    #[allow(clippy::too_many_arguments)] // Frame inputs are passed flat, as in the other views.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        timeline: &mut Timeline,
        view: &ProjectView,
        clock: &Clock,
        ready: bool,
        reduced: bool,
        emit: Emit<'_>,
    ) -> bool {
        self.hover.clear();
        if let Some(text) = self.clipboard_text.take() {
            ui.ctx().copy_text(text);
        }
        let channel = timeline.instrument(view);
        if let Some(channel) = channel {
            self.switch_channel(channel.id);
        } else {
            timeline.editing_notes = false;
            self.focus = false;
        }
        let close = self.header(ui, view, channel);
        let body = ui.available_rect_before_wrap();
        ui.allocate_rect(body, Sense::hover());
        let Some(channel) = channel else {
            self.layout = None;
            if choose_channel(ui, body, view, timeline, emit) {
                self.focus = true;
            }
            return close;
        };
        let folded = *self
            .fold
            .entry(channel.id)
            .or_insert(!channel.notes.is_empty());
        let extra: Vec<u8> = match &self.gesture {
            Some(Gesture::Move { keys, .. }) => self
                .selection
                .iter()
                .filter_map(|&(_, key)| u8::try_from(i32::from(key) + keys).ok())
                .collect(),
            Some(Gesture::Paint { key, .. }) => vec![*key],
            _ => Vec::new(),
        };
        let frame = Frame {
            view,
            clock,
            channel,
            layout: RollLayout::new(body),
            rows: Rows::new(channel, folded, extra),
            editable: view.layer.file.is_none(),
            longest: channel.notes.iter().map(|n| n.length).max().unwrap_or(0),
        };
        self.layout = Some(frame.layout);
        if std::mem::take(&mut self.focus) {
            ui.memory_mut(|m| m.request_focus(surface_id()));
        }
        self.place_scroll(&frame);
        let now = ui.input(|i| i.time);
        let hovered = self.input(ui, &frame, timeline, ready, reduced, now, emit);
        paint(ui, self, timeline, &frame, hovered, reduced);
        self.velocity_entry(ui.ctx(), timeline, &frame, emit);
        if self.hover.is_empty() && hovered.is_some() {
            self.hover = channel.name.clone();
        }
        close
    }

    /// Puts the pitch scroll where it should be: on the first frame of a channel around
    /// its notes (or middle C), after a reveal on that moment's notes, and always in range.
    fn place_scroll(&mut self, frame: &Frame<'_>) {
        let center = |keys: &[u8]| -> Option<f32> {
            let (low, high) = (keys.iter().min()?, keys.iter().max()?);
            let top = frame.rows.index(*high)? as f32 * KEY_HEIGHT;
            let bottom = (frame.rows.index(*low)? + 1) as f32 * KEY_HEIGHT;
            Some((top + bottom - frame.layout.notes.height()) / 2.0)
        };
        if let Some(time) = self.reveal.take() {
            let keys: Vec<u8> = frame.channel.notes_at(time).iter().map(|n| n.key).collect();
            if let Some(scroll) = center(&keys) {
                self.scroll = scroll;
            }
        }
        if self.scroll.is_nan() {
            let keys: Vec<u8> = frame.channel.notes.iter().map(|n| n.key).collect();
            self.scroll = center(&keys)
                .or_else(|| {
                    // An empty channel opens on the keys its sound has (D-112): the whole
                    // range when it fits, else around the key nearest middle C.
                    let has = sounding_keys(frame.channel);
                    let (&low, &high) = (has.first()?, has.last()?);
                    // Rows run from the highest key down.
                    let (top, bottom) = (frame.rows.index(high)?, frame.rows.index(low)?);
                    let page = frame.layout.notes.height();
                    if (bottom - top + 1) as f32 * KEY_HEIGHT <= page {
                        center(&[low, high])
                    } else {
                        // Around middle C, but never past the kit's ends.
                        let around = center(&[nearest(&has, 60)?])?;
                        let first = top as f32 * KEY_HEIGHT;
                        let last = (bottom + 1) as f32 * KEY_HEIGHT - page;
                        Some(around.clamp(first, last))
                    }
                })
                .or_else(|| center(&[60]))
                .unwrap_or(0.0);
        }
        self.scroll = self.scroll.clamp(0.0, frame.max_scroll());
    }

    fn header(&mut self, ui: &mut Ui, view: &ProjectView, channel: Option<&Channel>) -> bool {
        let mut close = false;
        let (rect, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), HEADER_HEIGHT), Sense::hover());
        ui.painter().rect_filled(rect, 0, t::CHROME);
        ui.painter().hline(
            rect.x_range(),
            rect.bottom() - t::HAIRLINE,
            t::stroke(t::EDGE),
        );
        // A grip on the top edge, which the panel is resized by.
        ui.painter().rect_filled(
            Rect::from_center_size(pos2(rect.center().x, rect.top() + 4.0), vec2(32.0, 3.0)),
            2,
            t::EDGE_STRONG,
        );
        let mut header = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(vec2(t::SPACE, 0.0)))
                .layout(Layout::left_to_right(Align::Center)),
        );
        let ui = &mut header;
        ui.spacing_mut().item_spacing.x = t::GAP;
        let full = ui.max_rect();
        let gap = t::GAP;
        let body = |ui: &Ui, text: &str| {
            widgets::text_width(ui, text, egui::FontId::proportional(t::BODY_SIZE))
        };
        // The fewest points the left-hand group can take: the title, and the channel's
        // icon, name and sound cut short.
        let title = i18n::t("panel-piano");
        let source = channel.map(source_label);
        let title_width = widgets::text_width(
            ui,
            &title,
            egui::FontId::new(t::TITLE_SIZE, t::display_family()),
        );
        let left_min = title_width
            + channel.map_or(0.0, |channel| {
                let name = body(ui, &channel.name).min(SHORTEST_NAME);
                let source = body(ui, source.as_deref().unwrap_or_default()).min(SHORTEST_NAME);
                // A gap after the title, the icon and the name.
                3.0 * gap + t::ICON_SIZE + name + source
            });
        let guided =
            channel.is_some() && view.layer.file.is_none() && !view.project.diffs.is_empty();
        // A language switch, or a layer or instrument that shows other controls,
        // changes every width the fit has seen. It starts over with every word shown and
        // folds from what it measures, as a new header does: a width measured folded is
        // no guide to unfolding, since the difficulty tag widens into any room it is
        // given and so looks as if the words it gave up could not fit.
        let key = HeaderKey {
            locale: i18n::current_locale(),
            guided,
            channel: channel.is_some(),
        };
        if self.header.key != key {
            self.header = HeaderFit {
                key,
                level: 0,
                seen: [None; 4],
            };
        }
        let level = self.header.level;
        // The right-hand group goes first, in the room the left-hand group can spare,
        // so a long caption folds or ends in "…" instead of running under the title.
        let right_room = Rect::from_min_max(
            pos2((full.left() + left_min + gap).min(full.right()), full.top()),
            full.max,
        );
        let right = ui
            .scope_builder(
                egui::UiBuilder::new()
                    .max_rect(right_room)
                    .layout(Layout::right_to_left(Align::Center)),
                |ui| {
                    self.header_right(ui, view, channel, level, &mut close);
                    ui.min_rect().left()
                },
            )
            .inner;
        // Then the left-hand group, up to the right-hand one.
        let left_room = Rect::from_min_max(
            full.min,
            pos2((right - gap).max(full.left()), full.bottom()),
        );
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(left_room)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.label(t::display(title, t::TITLE_SIZE));
                if let (Some(channel), Some(source)) = (channel, source) {
                    ui.label(t::icon(icons::PIANO_KEYS).color(t::channel_color(&channel.color)));
                    // The name keeps what it needs unless the sound would then be cut
                    // below its shortest; both end in "…" when short of room.
                    let room = ui.available_width() - gap;
                    let wants = body(ui, &source).min(SHORTEST_NAME);
                    // Never more than the room left, so the sound stays inside it too.
                    let name = body(ui, &channel.name)
                        .min((room - wants).max(SHORTEST_NAME))
                        .min(room.max(0.0));
                    ui.allocate_ui_with_layout(
                        vec2(name.max(0.0), t::CONTROL_HEIGHT),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.add(
                                egui::Label::new(egui::RichText::new(&channel.name).color(t::TEXT))
                                    .truncate(),
                            );
                        },
                    );
                    ui.add(egui::Label::new(t::muted(source)).truncate());
                }
            },
        );
        // Fold or unfold to the most words that fit, measured as drawn.
        let used = full.right() - right;
        self.header.seen[level] = Some(used);
        // What each level saves over the one before it.
        let saves = [
            0.0,
            if guided {
                body(ui, &i18n::t("piano-not-heard")) + 2.0 * gap + LEGEND_GLYPH.x
            } else {
                0.0
            },
            if guided {
                body(ui, &i18n::t("piano-check-against")) + gap
            } else {
                0.0
            },
            if channel.is_some() {
                body(ui, &i18n::t("piano-fold")) + ui.spacing().icon_spacing
            } else {
                0.0
            },
        ];
        let needs = |at: usize| {
            self.header.seen[at].unwrap_or_else(|| {
                let shift: f32 = if at < level {
                    saves[at + 1..=level].iter().sum()
                } else {
                    -saves[level + 1..=at].iter().sum::<f32>()
                };
                used + shift
            })
        };
        let best = (0..=HeaderFit::MOST)
            .find(|&at| left_min + gap + needs(at) <= full.width())
            .unwrap_or(HeaderFit::MOST);
        if best != level {
            self.header.level = best;
            ui.ctx().request_discard("piano roll header fold changed");
        }
        close
    }

    /// The right-hand group of the header, drawn right to left: Close, Fold, then the
    /// difficulty tag or the Guide picker, with `level` of them folded away
    /// ([`HeaderFit`]).
    fn header_right(
        &mut self,
        ui: &mut Ui,
        view: &ProjectView,
        channel: Option<&Channel>,
        level: usize,
        close: &mut bool,
    ) {
        {
            *close = t::icon_button(ui, icons::X, &i18n::t("editor-hide-panel")).clicked();
            let Some(channel) = channel else {
                return;
            };
            let folded = self
                .fold
                .get(&channel.id)
                .copied()
                .unwrap_or(!channel.notes.is_empty());
            let word = i18n::t("piano-fold");
            let icon = t::icon(icons::ARROWS_IN_LINE_VERTICAL);
            let fold = if level >= 3 {
                ui.add(egui::Button::selectable(folded, icon))
            } else {
                ui.add(egui::Button::selectable(folded, (icon, word.as_str())))
            };
            fold.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::Button, true, folded, &word)
            });
            if widgets::describe(fold, &i18n::t("piano-fold-hint"), "").clicked() {
                self.fold.insert(channel.id, !folded);
                self.scroll = f32::NAN;
            }
            if let Some(file) = view.layer.file.as_deref() {
                // D-117: a short tag here; the notes area says the rest in a strip.
                let label = view.project.diff(file).map_or(file, |d| d.label.as_str());
                ui.add(
                    egui::Label::new(t::meta(
                        i18n::tf("piano-remove-only", &[("difficulty", label.into())]),
                        t::DIFFICULTY,
                    ))
                    .truncate(),
                );
            } else if !view.project.diffs.is_empty() {
                // D-117: what a hollow note means, beside the choice it depends on. It
                // folds away first; the notes keep their hover hint.
                if level < 1 {
                    let legend = ui.label(t::muted(i18n::t("piano-not-heard")));
                    let (glyph, _) = ui.allocate_exact_size(LEGEND_GLYPH, Sense::hover());
                    ui.painter()
                        .rect_stroke(glyph, 2, t::stroke(t::MUTED), StrokeKind::Inside);
                    widgets::describe(legend, &i18n::t("piano-hollow-hint"), "");
                }
                let current = self.guide_file(view);
                let shown = current
                    .as_deref()
                    .and_then(|file| view.project.diff(file))
                    .map_or_else(|| i18n::t("piano-objects-none"), |d| d.label.clone());
                let picker = egui::ComboBox::from_id_salt("piano-objects-from")
                    .selected_text(shown)
                    .width(110.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(current.is_none(), i18n::t("piano-objects-none"))
                            .clicked()
                        {
                            self.objects_from = Some(String::new());
                        }
                        for diff in &view.project.diffs {
                            let on = current.as_deref() == Some(diff.file.as_str());
                            if ui.selectable_label(on, &diff.label).clicked() {
                                self.objects_from = Some(diff.file.clone());
                            }
                        }
                    })
                    .response;
                let hint = i18n::t("piano-check-against-hint");
                if level < 2 {
                    let label = ui.label(t::muted(i18n::t("piano-check-against")));
                    widgets::describe(label, &hint, "");
                } else {
                    // The caption folded away; the picker says what it is on hover.
                    widgets::describe(picker, &hint, "");
                }
            }
        }
    }

    /// The difficulty whose objects guide the base layer: the chosen one, or the one
    /// with the most objects (§12.5).
    fn guide_file(&self, view: &ProjectView) -> Option<String> {
        match self.objects_from.as_deref() {
            Some("") => None,
            Some(file) if view.guides.contains_key(file) => Some(file.to_owned()),
            _ => view
                .project
                .diffs
                .iter()
                .filter_map(|d| Some((view.guides.get(&d.file)?.len(), &d.file)))
                .max_by_key(|(count, _)| *count)
                .map(|(_, file)| file.clone()),
        }
    }

    /// The object times notes are checked against, and the match leniency.
    fn guides<'a>(&self, view: &'a ProjectView) -> Option<(std::borrow::Cow<'a, [Ms]>, f64)> {
        if view.layer.file.is_some() {
            let objects = view.layer.objects.as_ref()?;
            let times: Vec<Ms> = objects.timeline.edges.iter().map(|e| e.time).collect();
            return Some((std::borrow::Cow::Owned(times), 0.0));
        }
        let file = self.guide_file(view)?;
        let leniency = view
            .project
            .diff(&file)
            .map_or(5.0, |d| d.match_leniency_ms);
        Some((
            std::borrow::Cow::Borrowed(view.guides.get(&file)?.as_slice()),
            leniency,
        ))
    }

    fn note_rect(&self, timeline: &Timeline, frame: &Frame<'_>, note: &Note) -> Option<Rect> {
        let index = frame.rows.index(note.key)?;
        let top = frame.row_top(index, self.scroll);
        let x0 = timeline
            .viewport
            .x(frame.layout.notes, f64::from(note.time));
        let x1 = timeline
            .viewport
            .x(frame.layout.notes, f64::from(note.end()))
            .max(x0 + 3.0);
        Some(Rect::from_min_max(
            pos2(x0, top + 1.0),
            pos2(x1, top + KEY_HEIGHT - 1.0),
        ))
    }

    /// The notes that may show between `from` and `until` ms.
    fn visible<'a>(frame: &Frame<'a>, from: f64, until: f64) -> &'a [Note] {
        let notes = &frame.channel.notes;
        let range = grid::visible(notes, from - f64::from(frame.longest), until, |n| n.time);
        &notes[range]
    }

    fn note_at(&self, timeline: &Timeline, frame: &Frame<'_>, point: Pos2) -> Option<Note> {
        if !frame.layout.notes.contains(point) {
            return None;
        }
        let time = timeline.viewport.time(frame.layout.notes, point.x);
        let reach = f64::from(EDGE_GRAB) / timeline.viewport.scale;
        Self::visible(frame, time - reach, time + reach)
            .iter()
            .rev()
            .find(|note| {
                self.note_rect(timeline, frame, note)
                    .is_some_and(|rect| rect.expand2(vec2(1.0, 0.0)).contains(point))
            })
            .copied()
    }

    /// The notes whose velocity bar is under `x` in the velocity lane: the nearest
    /// within reach, preferring a selected one. Every bar answers (D-113): an
    /// unselected bar near no selected one gives its whole chord.
    fn bar_at(&self, timeline: &Timeline, frame: &Frame<'_>, x: f32) -> Vec<NoteKey> {
        let time = timeline.viewport.time(frame.layout.velocity, x);
        let reach = f64::from(t::HIT_RADIUS) / timeline.viewport.scale;
        let notes = &frame.channel.notes;
        let near = &notes[grid::visible(notes, time - reach, time + reach, |n| n.time)];
        let closest = |selected_only: bool| {
            near.iter()
                .filter(|n| !selected_only || self.selection.contains(&n.id()))
                .min_by(|a, b| {
                    (f64::from(a.time) - time)
                        .abs()
                        .total_cmp(&(f64::from(b.time) - time).abs())
                })
        };
        if let Some(best) = closest(true) {
            // A chord's bars share an x: its selected ones move together.
            return frame
                .channel
                .notes_at(best.time)
                .iter()
                .filter(|n| self.selection.contains(&n.id()))
                .map(Note::id)
                .collect();
        }
        let Some(best) = closest(false) else {
            return Vec::new();
        };
        frame
            .channel
            .notes_at(best.time)
            .iter()
            .map(Note::id)
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn input(
        &mut self,
        ui: &mut Ui,
        frame: &Frame<'_>,
        timeline: &mut Timeline,
        ready: bool,
        reduced: bool,
        now: f64,
        emit: Emit<'_>,
    ) -> Option<Pos2> {
        let layout = frame.layout;
        let area = layout.notes.union(layout.velocity);
        let response = ui.interact(area, surface_id(), Sense::click_and_drag());
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Other, ready, i18n::t("panel-piano"))
        });
        let keys = ui.interact(layout.keys, Id::new("piano-roll-keys"), Sense::click());
        let bar = ui.interact(
            layout.vscroll,
            Id::new("piano-roll-scroll"),
            Sense::click_and_drag(),
        );
        if !ready {
            self.gesture = None;
            return None;
        }
        if response.has_focus() {
            // The arrows transpose here; they must not move keyboard focus away.
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    surface_id(),
                    egui::EventFilter {
                        vertical_arrows: true,
                        horizontal_arrows: true,
                        ..Default::default()
                    },
                )
            });
        }
        let hover = ui.input(|i| i.pointer.hover_pos());
        let inside = hover.filter(|p| layout.body.contains(*p));
        if let Some(point) = inside
            && !egui::Popup::is_any_open(ui.ctx())
            && self.gesture.is_none()
        {
            let page = layout.notes.height();
            if layout.keys.contains(point) || layout.vscroll.contains(point) {
                let turned: f32 = ui.input(|i| {
                    i.events
                        .iter()
                        .filter_map(|e| match e {
                            egui::Event::MouseWheel {
                                unit,
                                delta,
                                modifiers,
                            } if !modifiers.alt => Some(
                                delta.y
                                    * match unit {
                                        egui::MouseWheelUnit::Point => 1.0,
                                        egui::MouseWheelUnit::Line => 40.0,
                                        egui::MouseWheelUnit::Page => page,
                                    },
                            ),
                            _ => None,
                        })
                        .sum()
                });
                self.scroll = (self.scroll - turned).clamp(0.0, frame.max_scroll());
            } else {
                timeline.wheel_over(
                    ui,
                    WheelArea {
                        view: frame.view,
                        clock: frame.clock,
                        reduced,
                        plot: layout.notes,
                        page,
                        rail: None,
                    },
                    now,
                    emit,
                );
            }
        }
        if keys.clicked()
            && let Some(point) = keys.interact_pointer_pos()
            && let Some(key) = frame.key_at(point.y, self.scroll)
        {
            timeline.editing_notes = true;
            response.request_focus();
            self.hear(frame.channel.id, key, AUDITION_MS);
        }
        if let Some(point) = keys.hover_pos()
            && let Some(key) = frame.key_at(point.y, self.scroll)
        {
            let name = key_name(frame.channel, key);
            self.hover = if frame
                .channel
                .instrument
                .as_ref()
                .is_some_and(|s| s.has_key(key))
            {
                i18n::tf("piano-key", &[("note", name.into()), ("key", key.into())])
            } else {
                i18n::tf(
                    "piano-key-no-sample",
                    &[("note", name.into()), ("key", key.into())],
                )
            };
            widgets::hint(
                ui.ctx(),
                Hint::new(self.hover.clone())
                    .key(i18n::t("key-click"), i18n::t("piano-do-play"))
                    .key(i18n::t("key-wheel"), i18n::t("piano-do-scroll-keys")),
            );
        }
        self.scrollbar(&bar, frame);

        let pointer = ui.input(|i| {
            (
                i.pointer.button_pressed(PointerButton::Primary),
                i.pointer.button_released(PointerButton::Primary),
                i.pointer.press_origin(),
                i.pointer.interact_pos(),
                i.modifiers,
                // A third quick click still types: egui counts it as a triple click.
                i.pointer.button_double_clicked(PointerButton::Primary)
                    || i.pointer.button_triple_clicked(PointerButton::Primary),
            )
        });
        if pointer.5
            && let Some(point) = pointer.3
            && layout.velocity.contains(point)
            && frame.editable
        {
            // D-93: a double-click on a bar types its value. Its first click only
            // grabbed the bar, so nothing changed.
            self.gesture = None;
            if let Some(&note) = self.bar_at(timeline, frame, point.x).first() {
                self.entry = Some(VelocityEntry { note, fresh: true });
            }
        } else if pointer.0
            && (response.is_pointer_button_down_on() || response.clicked())
            && let Some(origin) = pointer.2.or(pointer.3)
        {
            timeline.editing_notes = true;
            response.request_focus();
            self.begin(timeline, frame, origin, pointer.4);
        }
        if self.gesture.is_some() {
            timeline.hold_for_roll(ui.ctx());
        }
        if let Some(point) = pointer.3 {
            // D-204: the shared view scrolls first, on the timeline's rule, so this
            // frame's drag reads where the view went.
            if let Some(press) = self.edge_press() {
                let dt = ui.input(|i| i.stable_dt).min(0.1);
                if timeline.edge_scroll_armed(frame.view, layout.notes, press.x, point.x, dt) {
                    ui.ctx().request_repaint();
                }
            }
            self.drag(timeline, frame, point);
        }
        if pointer.1 {
            self.finish(timeline, frame, emit);
        }
        if response.secondary_clicked()
            && let Some(point) = pointer.3
        {
            timeline.editing_notes = true;
            response.request_focus();
            if let Some(note) = self.note_at(timeline, frame, point) {
                // D-51: right-click deletes with every tool.
                self.delete(frame, &[note.id()], emit);
                self.menu = false;
            } else {
                // On empty space it opens the menu for the selection (§12.5).
                self.menu = layout.notes.contains(point);
            }
        }
        if self.menu {
            let channel = frame.channel;
            let view = frame.view;
            response.context_menu(|ui| {
                ui.set_min_width(t::MENU_WIDTH - 40.0);
                let base = view.layer.file.is_none();
                let group = ui.add_enabled(
                    base && self.selection.len() >= 2,
                    egui::Button::new(i18n::t("piano-group"))
                        .shortcut_text(keys::label(Action::GroupNotes)),
                );
                if group.clicked() {
                    self.group(view, channel, emit);
                    ui.close();
                }
                let delete = ui.add_enabled(
                    !self.selection.is_empty(),
                    egui::Button::new(i18n::t(if base {
                        "piano-delete-selected"
                    } else {
                        "piano-remove-moments"
                    }))
                    .shortcut_text(keys::label(Action::DeleteSelection)),
                );
                if delete.clicked() {
                    self.delete_selection(view, channel, emit);
                    ui.close();
                }
                if ui.button(i18n::t("piano-select-all")).clicked() {
                    self.select_all(view, channel);
                    ui.close();
                }
            });
        }
        let hovered = response.hover_pos();
        if let Some(point) = hovered {
            let grab = self.grab_at(timeline, frame, point);
            let on = grab.map(|(note, _)| note);
            let edge = grab.is_some_and(|(_, edge)| edge);
            let cursor = match (&self.gesture, timeline.tool) {
                (Some(Gesture::Move { .. }), _) => CursorIcon::Grabbing,
                (Some(Gesture::Resize { .. }), _) => CursorIcon::ResizeHorizontal,
                _ if layout.velocity.contains(point) => CursorIcon::ResizeVertical,
                (_, Tool::Delete) => CursorIcon::NotAllowed,
                _ if !frame.editable => CursorIcon::Default,
                _ if edge => CursorIcon::ResizeHorizontal,
                _ if on.is_some() => CursorIcon::Grab,
                (_, Tool::Draw | Tool::Paint) => CursorIcon::Crosshair,
                (_, Tool::Select) => CursorIcon::Default,
            };
            ui.ctx().set_cursor_icon(cursor);
            self.hover = self.readout(timeline, frame, point, on);
            widgets::hint(ui.ctx(), self.hint(timeline, frame, point, on, edge));
        }
        hovered
    }

    /// Whether `point` grabs `note`'s end: from EDGE_GRAB inside it, or its right half
    /// when it is shorter than that, to EDGE_GRAB past it. However short a note is drawn,
    /// its end can be grabbed, and the left part of it still moves it.
    fn on_edge(&self, timeline: &Timeline, frame: &Frame<'_>, note: &Note, point: Pos2) -> bool {
        self.note_rect(timeline, frame, note).is_some_and(|rect| {
            let inside = EDGE_GRAB.min(rect.width() / 2.0);
            rect.y_range().contains(point.y)
                && (rect.right() - inside..=rect.right() + EDGE_GRAB).contains(&point.x)
        })
    }

    /// The note under `point`, and whether the point grabs its end. A point on no note
    /// but just past a note's end grabs that end, so a short note can be lengthened.
    fn grab_at(&self, timeline: &Timeline, frame: &Frame<'_>, point: Pos2) -> Option<(Note, bool)> {
        if let Some(note) = self.note_at(timeline, frame, point) {
            return Some((note, self.on_edge(timeline, frame, &note, point)));
        }
        if !frame.layout.notes.contains(point) {
            return None;
        }
        let time = timeline.viewport.time(frame.layout.notes, point.x);
        let reach = f64::from(EDGE_GRAB) / timeline.viewport.scale;
        Self::visible(frame, time - reach, time)
            .iter()
            .rev()
            .find(|note| self.on_edge(timeline, frame, note, point))
            .map(|&note| (note, true))
    }

    fn scrollbar(&mut self, bar: &egui::Response, frame: &Frame<'_>) {
        let max = frame.max_scroll();
        let rect = frame.layout.vscroll;
        if max <= 0.0 || rect.height() <= 0.0 {
            return;
        }
        let height = (rect.height() / (rect.height() + max)).clamp(0.08, 1.0) * rect.height();
        let span = (rect.height() - height).max(1.0);
        let top = rect.top() + self.scroll / max * span;
        if bar.drag_started()
            && let Some(point) = bar.interact_pointer_pos()
        {
            let grab = if (top..=top + height).contains(&point.y) {
                point.y - top
            } else {
                height / 2.0
            };
            self.gesture = Some(Gesture::Scroll { grab });
        }
        if (bar.clicked() || bar.dragged())
            && let Some(point) = bar.interact_pointer_pos()
        {
            let grab = match self.gesture {
                Some(Gesture::Scroll { grab }) => grab,
                _ => height / 2.0,
            };
            self.scroll = ((point.y - rect.top() - grab) / span).clamp(0.0, 1.0) * max;
        }
        if bar.drag_stopped() {
            self.gesture = None;
        }
    }

    fn begin(&mut self, timeline: &Timeline, frame: &Frame<'_>, point: Pos2, mods: Modifiers) {
        let layout = frame.layout;
        let ctrl = mods.ctrl || mods.command;
        let view = frame.view;
        if layout.velocity.contains(point) {
            if !frame.editable {
                return;
            }
            let bars = self.bar_at(timeline, frame, point.x);
            // D-113: grabbing a bar outside the selection selects its chord instead, so
            // the drag changes that chord only, as the selection rule then says.
            if !self.selection.is_empty() && bars.iter().any(|id| !self.selection.contains(id)) {
                self.selection = bars.iter().copied().collect();
            }
            let draft = bars
                .into_iter()
                .filter_map(|id| Some((id, frame.channel.note(id)?.volume)))
                .collect();
            self.gesture = Some(Gesture::Velocity {
                start: point,
                last: point,
                draft,
                moved: false,
            });
            return;
        }
        if !layout.notes.contains(point) {
            return;
        }
        let time = timeline.viewport.time(layout.notes, point.x);
        let note = self.note_at(timeline, frame, point);
        let key = frame.key_at(point.y, self.scroll);
        if !frame.editable {
            // In a difficulty only removing a moment works (§12.13); selecting shows them.
            if timeline.tool == Tool::Delete && !ctrl && !mods.shift {
                self.gesture = Some(Gesture::Erase {
                    notes: note.iter().map(Note::id).collect(),
                    last_time: time,
                    last_y: point.y,
                    press: point,
                });
                return;
            }
            if let Some(note) = note {
                if ctrl {
                    toggle(&mut self.selection, note.id());
                } else {
                    self.selection = BTreeSet::from([note.id()]);
                }
                return;
            }
            self.gesture = Some(Gesture::Box {
                start_time: time,
                start_screen: point,
                start: point,
                end: point,
                dragged: false,
                additive: mods.shift || ctrl,
                place: None,
            });
            return;
        }
        match timeline.tool {
            Tool::Paint if !ctrl && !mods.shift => {
                let Some(key) = note.map(|n| n.key).or(key) else {
                    return;
                };
                self.selection.clear();
                let first = timeline.snap(view, time);
                self.hear(frame.channel.id, key, self.length(view, first));
                self.gesture = Some(Gesture::Paint {
                    key,
                    times: BTreeSet::from([first]),
                    last: time,
                    press: point,
                });
                return;
            }
            Tool::Delete if !ctrl && !mods.shift => {
                self.selection.clear();
                self.gesture = Some(Gesture::Erase {
                    notes: note.iter().map(Note::id).collect(),
                    last_time: time,
                    last_y: point.y,
                    press: point,
                });
                return;
            }
            _ => {}
        }
        // Just past a note's end grabs that end too, so a short note can be lengthened.
        let grab = match note {
            Some(note) => Some((note, self.on_edge(timeline, frame, &note, point))),
            None if !ctrl => self.grab_at(timeline, frame, point),
            None => None,
        };
        if let Some((note, edge)) = grab {
            if ctrl {
                toggle(&mut self.selection, note.id());
                return;
            }
            if !self.selection.contains(&note.id()) {
                self.selection = BTreeSet::from([note.id()]);
            }
            self.gesture = Some(if edge {
                Gesture::Resize {
                    anchor: note.id(),
                    delta: 0,
                    press: point,
                }
            } else {
                Gesture::Move {
                    start: point,
                    grab_offset_ms: time - f64::from(note.time),
                    anchor: note.id(),
                    base_keys: frame.rows.keys.clone(),
                    delta: 0,
                    keys: 0,
                }
            });
            return;
        }
        let place = (timeline.tool == Tool::Draw && !ctrl && !mods.shift)
            .then_some(key)
            .flatten()
            .map(|key| (timeline.snap(view, time), key));
        self.gesture = Some(Gesture::Box {
            start_time: time,
            start_screen: point,
            start: point,
            end: point,
            dragged: false,
            additive: mods.shift || ctrl,
            place,
        });
    }

    /// Where the held drag was pressed, for one that scrolls the view at an edge
    /// (D-204): a box, a move, a resize, a paint or an erase stroke.
    fn edge_press(&self) -> Option<Pos2> {
        match &self.gesture {
            Some(
                Gesture::Box {
                    start_screen: press,
                    ..
                }
                | Gesture::Move { start: press, .. }
                | Gesture::Resize { press, .. }
                | Gesture::Paint { press, .. }
                | Gesture::Erase { press, .. },
            ) => Some(*press),
            _ => None,
        }
    }

    /// The length a placed note gets: the last used one, or one beat to start with (§12.5).
    fn length(&self, view: &ProjectView, at: Ms) -> Ms {
        if self.last_length > 0 {
            self.last_length
        } else {
            (view.layer.grid.step_ms(f64::from(at), 1).round() as Ms).max(1)
        }
    }

    fn drag(&mut self, timeline: &Timeline, frame: &Frame<'_>, point: Pos2) {
        let Some(mut gesture) = self.gesture.take() else {
            return;
        };
        let layout = frame.layout;
        let view = frame.view;
        // A box and a paint stroke stop at an edge while the view scrolls past it (D-204).
        let x = point.x.clamp(layout.notes.left(), layout.notes.right());
        match &mut gesture {
            Gesture::Box {
                start_time,
                start_screen,
                start,
                end,
                dragged,
                ..
            } => {
                // D-204: the first corner follows its song time as the view scrolls.
                *start = pos2(
                    timeline.viewport.x(layout.notes, *start_time),
                    start_screen.y,
                );
                *end = pos2(x, point.y);
                *dragged |= point.distance(*start_screen) >= t::DRAG_THRESHOLD;
            }
            Gesture::Scroll { .. } => {}
            Gesture::Paint { times, last, .. } => {
                let time = timeline
                    .viewport
                    .time(layout.notes, x)
                    .clamp(0.0, view.length_ms);
                let until = last.max(time);
                let mut tick = f64::from(view.layer.grid.snap(last.min(time), timeline.divisor));
                for _ in 0..4096 {
                    if tick > until {
                        break;
                    }
                    // Whole ms as a click there gives, truncated like stable (D-171).
                    times.insert(view.layer.grid.snap(tick, timeline.divisor));
                    tick = view.layer.grid.step(tick, timeline.divisor, 1);
                }
                times.insert(timeline.snap(view, time));
                *last = time;
            }
            Gesture::Erase {
                notes,
                last_time,
                last_y,
                ..
            } => {
                // Every note the pointer crossed since the last frame, so a fast stroke
                // leaves none behind. The last frame's end is placed again by its song
                // time, since the view may have scrolled since (D-204).
                // D-204: keep the stroke on the edge as new notes scroll under it.
                let point = pos2(
                    point.x.clamp(layout.notes.left(), layout.notes.right()),
                    point.y,
                );
                let last = pos2(timeline.viewport.x(layout.notes, *last_time), *last_y);
                let steps = (last.distance(point) / 2.0).ceil().clamp(1.0, 4096.0) as usize;
                for i in 0..=steps {
                    let at = last.lerp(point, i as f32 / steps as f32);
                    if let Some(note) = self.note_at(timeline, frame, at) {
                        notes.insert(note.id());
                    }
                }
                *last_time = timeline.viewport.time(layout.notes, point.x);
                *last_y = point.y;
            }
            Gesture::Move {
                start,
                grab_offset_ms,
                anchor,
                base_keys,
                delta,
                keys,
            } => {
                let by = point - *start;
                let earliest = self
                    .selection
                    .iter()
                    .map(|&(time, _)| time)
                    .min()
                    .unwrap_or(0);
                // D-204: where the grabbed note is under the pointer in the song, so a
                // view scrolling under a still pointer moves the notes on.
                let time = timeline.viewport.time(layout.notes, point.x) - *grab_offset_ms;
                let along = (time - f64::from(anchor.0)) * timeline.viewport.scale;
                *delta = if along.abs() >= f64::from(t::DRAG_THRESHOLD) {
                    timeline
                        .snap(view, time)
                        .saturating_sub(anchor.0)
                        .max(earliest.saturating_neg())
                } else {
                    0
                };
                // Resolve row movement against the drag-start key rows so folded mode's
                // dynamic extra keys never shift the anchor row index mid-drag.
                let from = base_keys.binary_search_by(|k| anchor.1.cmp(k)).unwrap_or(0) as i32;
                let rows = (by.y / KEY_HEIGHT).round() as i32;
                let to = (from + rows).clamp(0, base_keys.len().saturating_sub(1) as i32) as usize;
                let low = self
                    .selection
                    .iter()
                    .map(|&(_, k)| i32::from(k))
                    .min()
                    .unwrap_or(0);
                let high = self
                    .selection
                    .iter()
                    .map(|&(_, k)| i32::from(k))
                    .max()
                    .unwrap_or(0);
                let target_key = base_keys.get(to).copied().unwrap_or(anchor.1);
                let wanted = (i32::from(target_key) - i32::from(anchor.1)).clamp(-low, 127 - high);
                if wanted != *keys {
                    *keys = wanted;
                    // §12.5: moving a note to another key plays it once.
                    if let Some(note) = frame.channel.note(*anchor)
                        && let Ok(key) = u8::try_from(i32::from(anchor.1) + wanted)
                    {
                        self.hear(frame.channel.id, key, note.length);
                    }
                }
            }
            Gesture::Resize { anchor, delta, .. } => {
                if let Some(note) = frame.channel.note(*anchor) {
                    let time = timeline.viewport.time(layout.notes, point.x);
                    let end = timeline.snap(view, time);
                    let shortest = self
                        .selection
                        .iter()
                        .filter_map(|&id| frame.channel.note(id))
                        .map(|n| n.length)
                        .min()
                        .unwrap_or(note.length);
                    *delta = (end - note.end()).max(1 - shortest);
                }
            }
            Gesture::Velocity {
                start,
                last,
                draft,
                moved,
            } => {
                if !*moved && point.distance(*start) < t::DRAG_THRESHOLD {
                    self.gesture = Some(gesture);
                    return;
                }
                *moved = true;
                // Every bar between the last pointer x and this one gets the value on
                // the line between the two pointer positions (§12.5).
                let (a, b) = if last.x <= point.x {
                    (*last, point)
                } else {
                    (point, *last)
                };
                let from = timeline.viewport.time(layout.velocity, a.x - 1.0);
                let until = timeline.viewport.time(layout.velocity, b.x + 1.0);
                let notes = &frame.channel.notes;
                for note in &notes[grid::visible(notes, from, until, |n| n.time)] {
                    if !self.selection.is_empty() && !self.selection.contains(&note.id()) {
                        continue;
                    }
                    let x = timeline.viewport.x(layout.velocity, f64::from(note.time));
                    let along = if b.x > a.x {
                        ((x - a.x) / (b.x - a.x)).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    let y = a.y + (b.y - a.y) * along;
                    draft.insert(note.id(), layout.velocity_at(y));
                }
                // The grabbed bars follow the pointer even when it doesn't move sideways.
                let held: Vec<NoteKey> = draft.keys().copied().collect();
                for id in held {
                    if let Some(note) = frame.channel.note(id) {
                        let x = timeline.viewport.x(layout.velocity, f64::from(note.time));
                        if (x - point.x).abs() <= t::HIT_RADIUS {
                            draft.insert(id, layout.velocity_at(point.y));
                        }
                    }
                }
                *last = point;
            }
        }
        self.gesture = Some(gesture);
    }

    fn finish(&mut self, timeline: &Timeline, frame: &Frame<'_>, emit: Emit<'_>) {
        let Some(gesture) = self.gesture.take() else {
            return;
        };
        let channel = frame.channel.id;
        let view = frame.view;
        match gesture {
            Gesture::Box {
                start,
                end,
                dragged,
                additive,
                place,
                ..
            } => {
                let rect = Rect::from_two_pos(start, end);
                if !dragged {
                    if let Some((time, key)) = place
                        && !additive
                    {
                        let note = Note {
                            time,
                            key,
                            length: self.length(view, time),
                            volume: self.last_volume,
                        }
                        .normalized();
                        edit(
                            emit,
                            Edit::AddNotes {
                                channel,
                                notes: vec![note],
                            },
                        );
                        self.hear(channel, key, note.length);
                        self.last_key = key;
                        self.selection = BTreeSet::from([note.id()]);
                    } else if !additive {
                        self.selection.clear();
                    }
                    return;
                }
                if !additive {
                    self.selection.clear();
                }
                let from = timeline.viewport.time(frame.layout.notes, rect.left());
                let until = timeline.viewport.time(frame.layout.notes, rect.right());
                for note in Self::visible(frame, from, until) {
                    if self
                        .note_rect(timeline, frame, note)
                        .is_some_and(|r| r.intersects(rect))
                        && frame.live(note.time)
                    {
                        self.selection.insert(note.id());
                    }
                }
            }
            Gesture::Move { delta, keys, .. } if delta != 0 || keys != 0 => {
                let notes: Vec<NoteKey> = self.selection.iter().copied().collect();
                edit(
                    emit,
                    Edit::MoveNotes {
                        channel,
                        notes: notes.clone(),
                        delta,
                        keys,
                    },
                );
                self.selection = notes
                    .into_iter()
                    .filter_map(|(time, key)| {
                        Some((
                            time.checked_add(delta)?,
                            u8::try_from(i32::from(key) + keys).ok()?,
                        ))
                    })
                    .collect();
                if let Some(&(_, key)) = self.selection.iter().next() {
                    self.last_key = key;
                }
            }
            Gesture::Resize { anchor, delta, .. } if delta != 0 => {
                let notes: Vec<(NoteKey, Ms)> = self
                    .selection
                    .iter()
                    .filter_map(|&id| Some((id, (frame.channel.note(id)?.length + delta).max(1))))
                    .collect();
                if let Some(&(_, length)) = notes.iter().find(|(id, _)| *id == anchor) {
                    self.last_length = length;
                }
                edit(emit, Edit::ResizeNotes { channel, notes });
            }
            Gesture::Paint { key, times, .. } => {
                let notes: Vec<Note> = times
                    .into_iter()
                    .filter(|&time| frame.channel.note((time, key)).is_none())
                    .map(|time| {
                        // Each painted note fills its snap step.
                        let step = view.layer.grid.step_ms(f64::from(time), timeline.divisor);
                        Note {
                            time,
                            key,
                            length: (step.round() as Ms).max(1),
                            volume: self.last_volume,
                        }
                        .normalized()
                    })
                    .collect();
                if !notes.is_empty() {
                    self.last_key = key;
                    edit(emit, Edit::AddNotes { channel, notes });
                }
            }
            Gesture::Erase { notes, .. } if !notes.is_empty() => {
                let notes: Vec<NoteKey> = notes.into_iter().collect();
                self.delete(frame, &notes, emit);
            }
            Gesture::Velocity {
                draft, moved: true, ..
            } => {
                let changed: Vec<(NoteKey, f32)> = draft
                    .into_iter()
                    .filter(|&(id, volume)| {
                        frame.channel.note(id).is_some_and(|n| n.volume != volume)
                    })
                    .collect();
                if let Some(&(_, volume)) = changed.last() {
                    self.last_volume = volume;
                }
                if !changed.is_empty() {
                    edit(
                        emit,
                        Edit::SetNoteVolumes {
                            channel,
                            notes: changed,
                        },
                    );
                }
            }
            _ => {}
        }
    }

    /// Deletes notes. In a difficulty a note can't go on its own: its whole moment is
    /// removed there instead (§12.13).
    fn delete(&mut self, frame: &Frame<'_>, notes: &[NoteKey], emit: Emit<'_>) {
        for id in notes {
            self.selection.remove(id);
        }
        let channel = frame.channel.id;
        match frame.view.layer.file.clone() {
            None => edit(
                emit,
                Edit::RemoveNotes {
                    channel,
                    notes: notes.to_vec(),
                },
            ),
            Some(file) => {
                let moments: BTreeSet<Ms> = notes
                    .iter()
                    .map(|&(time, _)| time)
                    .filter(|&time| frame.live(time))
                    .collect();
                if !moments.is_empty() {
                    edit(
                        emit,
                        Edit::RemoveEvents {
                            diff: Some(file),
                            events: moments.into_iter().map(|time| (channel, time)).collect(),
                        },
                    );
                }
            }
        }
    }

    fn readout(
        &self,
        timeline: &Timeline,
        frame: &Frame<'_>,
        point: Pos2,
        on: Option<Note>,
    ) -> String {
        let channel = frame.channel;
        if let Some(Gesture::Velocity {
            last, moved: true, ..
        }) = &self.gesture
        {
            let volume = frame.layout.velocity_at(last.y);
            return i18n::tf(
                "piano-velocity-value",
                &[("velocity", (volume * 100.0).round().into())],
            );
        }
        if frame.layout.velocity.contains(point) {
            return match self
                .bar_at(timeline, frame, point.x)
                .first()
                .and_then(|&id| channel.note(id))
            {
                Some(note) => i18n::tf(
                    "piano-note-velocity",
                    &[
                        ("note", key_name(channel, note.key).into()),
                        ("time", grid::timecode(f64::from(note.time)).into()),
                        ("velocity", (note.volume * 100.0).round().into()),
                    ],
                ),
                None => i18n::t("piano-velocity"),
            };
        }
        if let Some(note) = on {
            return i18n::tf(
                "piano-note",
                &[
                    ("note", key_name(channel, note.key).into()),
                    ("time", grid::timecode(f64::from(note.time)).into()),
                    ("length", note.length.into()),
                    ("velocity", (note.volume * 100.0).round().into()),
                ],
            );
        }
        let time = timeline.viewport.time(frame.layout.notes, point.x);
        match frame.key_at(point.y, self.scroll) {
            Some(key) => i18n::tf(
                if channel.instrument.as_ref().is_some_and(|s| s.has_key(key)) {
                    "piano-key-at"
                } else {
                    "piano-key-at-no-sample"
                },
                &[
                    ("note", key_name(channel, key).into()),
                    (
                        "time",
                        grid::timecode(f64::from(timeline.snap(frame.view, time))).into(),
                    ),
                ],
            ),
            None => grid::timecode(time),
        }
    }

    fn hint(
        &self,
        timeline: &Timeline,
        frame: &Frame<'_>,
        point: Pos2,
        on: Option<Note>,
        edge: bool,
    ) -> Hint {
        let line = Hint::new(self.hover.clone());
        if !frame.editable {
            let label = frame
                .view
                .layer
                .file
                .as_deref()
                .and_then(|f| frame.view.project.diff(f))
                .map_or_else(|| i18n::t("piano-this-difficulty"), |d| d.label.clone());
            return Hint::new(i18n::tf(
                "piano-edited-on-base",
                &[("difficulty", label.into())],
            ))
            .key(
                i18n::t("key-delete-tool"),
                i18n::t("piano-do-remove-moment"),
            )
            .key(
                i18n::t("key-right-click"),
                i18n::t("piano-do-remove-moment"),
            );
        }
        if frame.layout.velocity.contains(point) {
            return line
                .key(i18n::t("key-drag"), i18n::t("piano-do-set-velocity"))
                .key(i18n::t("key-drag-across"), i18n::t("piano-do-draw-line"))
                .key(i18n::t("key-double-click"), i18n::t("canvas-do-type-value"));
        }
        match (timeline.tool, on) {
            (Tool::Delete, _) => line.key(
                i18n::t("key-click-or-drag"),
                i18n::t("piano-do-delete-notes"),
            ),
            (Tool::Paint, _) => line
                .key(i18n::t("key-drag"), i18n::t("piano-do-paint"))
                .key(i18n::t("key-right-click"), i18n::t("canvas-do-delete")),
            (_, Some(_)) if edge => line
                .key(i18n::t("key-drag"), i18n::t("piano-do-resize"))
                .key(i18n::t("key-right-click"), i18n::t("canvas-do-delete")),
            (_, Some(_)) => line
                .key(i18n::t("key-drag"), i18n::t("canvas-do-move"))
                .key(
                    keys::t("key-ctrl-click"),
                    i18n::t("canvas-do-add-to-selection"),
                )
                .key(i18n::t("key-right-click"), i18n::t("canvas-do-delete")),
            (Tool::Draw, None) => line
                .key(i18n::t("key-click"), i18n::t("piano-do-place-note"))
                .key(i18n::t("key-drag"), i18n::t("canvas-do-select"))
                .key(i18n::t("key-wheel"), i18n::t("canvas-do-seek")),
            (Tool::Select, None) => line
                .key(i18n::t("key-drag"), i18n::t("piano-do-select-notes"))
                .key(i18n::t("key-wheel"), i18n::t("canvas-do-seek")),
        }
    }

    /// The field a double-click on a velocity bar opens over it (D-93).
    fn velocity_entry(
        &mut self,
        ctx: &egui::Context,
        timeline: &Timeline,
        frame: &Frame<'_>,
        emit: Emit<'_>,
    ) {
        let Some(entry) = &mut self.entry else {
            return;
        };
        let Some(note) = frame.channel.note(entry.note).copied() else {
            self.entry = None;
            return;
        };
        let id = entry_id();
        if entry.fresh {
            if ctx.input(|i| i.pointer.any_down() || i.pointer.any_released()) {
                ctx.request_repaint();
                return;
            }
            entry.fresh = false;
            widgets::open_percent_entry(ctx, id, note.volume);
        }
        let layout = frame.layout;
        let at = pos2(
            timeline
                .viewport
                .x(layout.velocity, f64::from(note.time))
                .clamp(layout.velocity.left(), layout.velocity.right()),
            layout.velocity_y(note.volume) - t::BUBBLE_OFFSET,
        );
        let mut typed = None;
        egui::Area::new(id.with("area"))
            .order(egui::Order::Foreground)
            .pivot(Align2::CENTER_BOTTOM)
            .fixed_pos(at)
            .show(ctx, |ui| {
                t::bubble().show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    ui.horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(vec2(34.0, 18.0), Sense::hover());
                        typed = widgets::percent_entry(ui, rect, id, note.volume, t::TEXT).1;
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
        let key = entry.note;
        self.entry = None;
        if let Some(volume) = typed.map(|v| ((v * 100.0).round() / 100.0).clamp(0.0, 1.0))
            && volume != note.volume
        {
            self.last_volume = volume;
            edit(
                emit,
                Edit::SetNoteVolumes {
                    channel: frame.channel.id,
                    notes: vec![(key, volume)],
                },
            );
        }
    }

    /// Whether a velocity value is being typed (D-93).
    #[cfg(test)]
    pub(super) fn typing(&self) -> bool {
        self.entry.is_some()
    }

    /// How many steps of the header's right-hand group are folded away ([`HeaderFit`]).
    #[cfg(test)]
    pub(super) fn header_level(&self) -> usize {
        self.header.level
    }

    /// Clipboard commands follow the last editing surface through seeks and channel
    /// switches. Delete, Ctrl+A, Enter and the arrows require focus (D-108, §12.5).
    pub fn keys(
        &mut self,
        ctx: &egui::Context,
        view: &ProjectView,
        clock: &Clock,
        timeline: &Timeline,
        emit: Emit<'_>,
    ) {
        let Some(channel) = timeline.instrument(view) else {
            return;
        };
        self.switch_channel(channel.id);
        let group = ctx.input_mut(|i| keys::pressed(i, Action::GroupNotes));
        if group {
            self.group(view, channel, emit);
        }
        // Esc clears the notes as it clears the hits, wherever focus is: egui drops a
        // widget's focus on Esc before this runs. It's left for the timeline too.
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.selection.clear();
        }
        if timeline.editing_notes {
            let clip = canvas::take_clipboard(ctx);
            match clip {
                Some(Clip::Copy) => self.copy_selection(channel),
                Some(Clip::Cut) => self.cut_selection(view, channel, emit),
                Some(Clip::Paste) => self.paste(view, channel, clock, timeline, emit),
                None => {}
            }
            // Keep the roll focused after a clipboard action so an immediate transpose
            // or Delete acts on the pasted notes without an extra click (§12.5).
            if clip.is_some() {
                ctx.memory_mut(|m| m.request_focus(surface_id()));
            }
        }
        if !ctx.memory(|m| m.has_focus(surface_id())) {
            return;
        }
        let pressed = ctx.input_mut(|input| {
            [
                Action::SelectAll,
                Action::DeleteSelection,
                Action::PlaceHit,
                Action::NoteUp,
                Action::NoteDown,
                Action::OctaveUp,
                Action::OctaveDown,
            ]
            .into_iter()
            .find(|&action| keys::pressed(input, action))
        });
        match pressed {
            Some(Action::SelectAll) => self.select_all(view, channel),
            Some(Action::DeleteSelection) => self.delete_selection(view, channel, emit),
            Some(Action::PlaceHit) => self.place_at_playhead(view, channel, clock, timeline, emit),
            Some(
                action
                @ (Action::NoteUp | Action::NoteDown | Action::OctaveUp | Action::OctaveDown),
            ) => {
                let keys = match action {
                    Action::NoteUp => 1,
                    Action::NoteDown => -1,
                    Action::OctaveUp => 12,
                    _ => -12,
                };
                self.transpose(view, channel, keys, emit);
            }
            _ => {}
        }
    }

    pub fn delete_selection(&mut self, view: &ProjectView, channel: &Channel, emit: Emit<'_>) {
        if self.selection.is_empty() {
            return;
        }
        let notes: Vec<NoteKey> = self.selection.iter().copied().collect();
        self.selection.clear();
        match view.layer.file.clone() {
            None => edit(
                emit,
                Edit::RemoveNotes {
                    channel: channel.id,
                    notes,
                },
            ),
            Some(file) => {
                let moments: BTreeSet<Ms> = notes
                    .iter()
                    .map(|&(time, _)| time)
                    .filter(|&time| view.layer.contains(&(channel.id, time)))
                    .collect();
                if !moments.is_empty() {
                    edit(
                        emit,
                        Edit::RemoveEvents {
                            diff: Some(file),
                            events: moments.into_iter().map(|t| (channel.id, t)).collect(),
                        },
                    );
                }
            }
        }
    }

    /// Moves the selection by `keys` semitones (§12.5); refused past MIDI 0–127.
    pub fn transpose(&mut self, view: &ProjectView, channel: &Channel, keys: i32, emit: Emit<'_>) {
        if view.layer.file.is_some() || self.selection.is_empty() {
            return;
        }
        let low = self
            .selection
            .iter()
            .map(|&(_, k)| i32::from(k))
            .min()
            .unwrap_or(0);
        let high = self
            .selection
            .iter()
            .map(|&(_, k)| i32::from(k))
            .max()
            .unwrap_or(0);
        if low + keys < 0 || high + keys > 127 {
            return;
        }
        let notes: Vec<NoteKey> = self.selection.iter().copied().collect();
        edit(
            emit,
            Edit::MoveNotes {
                channel: channel.id,
                notes: notes.clone(),
                delta: 0,
                keys,
            },
        );
        self.selection = notes
            .into_iter()
            .map(|(time, key)| (time, (i32::from(key) + keys) as u8))
            .collect();
        if let Some(&(time, key)) = self.selection.iter().next() {
            self.last_key = key;
            let length = channel
                .note((time, (i32::from(key) - keys) as u8))
                .map_or(AUDITION_MS, |n| n.length);
            self.hear(channel.id, key, length);
        }
    }

    /// Copies the selected notes, timed from the earliest (D-88).
    pub fn copy_selection(&mut self, channel: &Channel) {
        let Some(start) = self.selection.iter().map(|&(time, _)| time).min() else {
            return;
        };
        self.clipboard = self
            .selection
            .iter()
            .filter_map(|&id| channel.note(id))
            .map(|n| Note {
                time: n.time - start,
                ..*n
            })
            .collect();
        if !self.clipboard.is_empty() {
            // Put marker text on the OS clipboard so Windows Ctrl+V triggers Event::Paste.
            self.clipboard_text = Some(i18n::tf(
                "piano-notes-copied",
                &[("count", self.clipboard.len().into())],
            ));
        }
    }

    pub fn select_all(&mut self, view: &ProjectView, channel: &Channel) {
        self.selection = channel
            .notes
            .iter()
            .filter(|n| view.layer.file.is_none() || view.layer.contains(&(channel.id, n.time)))
            .map(Note::id)
            .collect();
    }

    pub fn cut_selection(&mut self, view: &ProjectView, channel: &Channel, emit: Emit<'_>) {
        self.copy_selection(channel);
        self.delete_selection(view, channel, emit);
    }

    pub fn place_at_playhead(
        &mut self,
        view: &ProjectView,
        channel: &Channel,
        clock: &Clock,
        timeline: &Timeline,
        emit: Emit<'_>,
    ) {
        if view.layer.file.is_some() {
            return;
        }
        let time = timeline.snap(view, clock.position_ms);
        let note = Note {
            time,
            key: self.last_key,
            length: self.length(view, time),
            volume: self.last_volume,
        }
        .normalized();
        edit(
            emit,
            Edit::AddNotes {
                channel: channel.id,
                notes: vec![note],
            },
        );
        self.hear(channel.id, note.key, note.length);
        self.selection = BTreeSet::from([note.id()]);
    }

    /// Pastes with the earliest note at the snapped playhead (D-88). On this channel the
    /// pasted span replaces the notes that start inside it, as one undo step.
    pub fn paste(
        &mut self,
        view: &ProjectView,
        channel: &Channel,
        clock: &Clock,
        timeline: &Timeline,
        emit: Emit<'_>,
    ) {
        if view.layer.file.is_some() || self.clipboard.is_empty() {
            return;
        }
        let at = timeline.snap(view, clock.position_ms);
        let pasted: Vec<Note> = self
            .clipboard
            .iter()
            .filter_map(|n| {
                Some(Note {
                    time: at.checked_add(n.time)?,
                    ..*n
                })
            })
            .collect();
        if pasted.is_empty() {
            return;
        }
        let end = pasted.iter().map(|n| n.time).max().unwrap_or(at);
        let ids: BTreeSet<NoteKey> = pasted.iter().map(Note::id).collect();
        let replaced: Vec<NoteKey> = channel.notes
            [grid::visible(&channel.notes, f64::from(at), f64::from(end), |n| n.time)]
        .iter()
        .map(Note::id)
        .filter(|id| !ids.contains(id))
        .collect();
        let mut edits = Vec::new();
        if !replaced.is_empty() {
            edits.push(Edit::RemoveNotes {
                channel: channel.id,
                notes: replaced,
            });
        }
        edits.push(Edit::AddNotes {
            channel: channel.id,
            notes: pasted,
        });
        edit(emit, Edit::Batch { edits });
        self.selection = ids;
    }

    /// Group selection (§12.5, §12.11): the selected notes are grouped into moments as
    /// import and export group hits. One undo step; the selection follows the notes.
    pub fn group(&mut self, view: &ProjectView, channel: &Channel, emit: Emit<'_>) {
        if view.layer.file.is_some() || self.selection.len() < 2 {
            emit(Intent::Notice(i18n::t("piano-group-needs-two")));
            return;
        }
        let notes: Vec<Note> = self
            .selection
            .iter()
            .filter_map(|&id| channel.note(id).copied())
            .collect();
        let leniency = view.project.export.grouping_leniency_ms.round() as Ms;
        let (grouped, moments) = hs_core::instrument::group_notes(&notes, leniency);
        let mut before = notes.clone();
        before.sort_by_key(Note::id);
        if grouped == before {
            emit(Intent::Notice(i18n::t("piano-nothing-to-group")));
            return;
        }
        emit(Intent::Notice(i18n::tf(
            "piano-grouped",
            &[("notes", notes.len().into()), ("count", moments.into())],
        )));
        let ids: Vec<NoteKey> = notes.iter().map(Note::id).collect();
        self.selection = grouped.iter().map(Note::id).collect();
        edit(
            emit,
            Edit::Batch {
                edits: vec![
                    Edit::RemoveNotes {
                        channel: channel.id,
                        notes: ids,
                    },
                    Edit::AddNotes {
                        channel: channel.id,
                        notes: grouped,
                    },
                ],
            },
        );
    }

    /// The draft of a gesture, for drawing.
    fn move_draft(&self) -> Option<(Ms, i32)> {
        match self.gesture {
            Some(Gesture::Move { delta, keys, .. }) if delta != 0 || keys != 0 => {
                Some((delta, keys))
            }
            _ => None,
        }
    }

    fn resize_draft(&self) -> Option<Ms> {
        match self.gesture {
            Some(Gesture::Resize { delta, .. }) if delta != 0 => Some(delta),
            _ => None,
        }
    }
}

fn toggle(selection: &mut BTreeSet<NoteKey>, id: NoteKey) {
    if !selection.remove(&id) {
        selection.insert(id);
    }
}

impl PianoRoll {
    /// Plays `key` once the app is free (see [`PianoRoll::audition`]). A later key
    /// replaces one not yet sent.
    fn hear(&mut self, channel: ChannelId, key: u8, length: Ms) {
        self.audition = Some((channel, key, length.max(1)));
    }

    /// The waiting key as a job. The app takes it after a frame's own jobs have gone
    /// and only while it is still free, so the key never takes the place of an edit.
    pub fn take_audition(&mut self) -> Option<Job> {
        let (channel, key, length) = self.audition.take()?;
        Some(Job::AuditionNote {
            channel,
            key,
            length,
        })
    }
}

/// The body when the selected channel isn't an instrument: it says so and lists the
/// instrument channels to pick from (§12.5). Returns whether an instrument was picked.
fn choose_channel(
    ui: &mut Ui,
    body: Rect,
    view: &ProjectView,
    timeline: &mut Timeline,
    emit: Emit<'_>,
) -> bool {
    ui.painter().rect_filled(body, 0, t::BASE);
    let instruments: Vec<&Channel> = view
        .project
        .channels
        .iter()
        .filter(|c| c.is_instrument())
        .collect();
    let mut inner = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(body.shrink(t::SPACE))
            .layout(Layout::top_down(Align::Min)),
    );
    let ui = &mut inner;
    if instruments.is_empty() {
        // D-115: an empty state you can act on, not only read.
        ui.label(t::display(i18n::t("piano-no-instruments"), t::TITLE_SIZE));
        widgets::help(ui, &i18n::t("piano-no-instruments-help"));
        ui.add_space(t::SMALL);
        ui.horizontal_wrapped(|ui| {
            rail::kit_menu(
                ui,
                timeline.rail.library.as_deref(),
                None,
                &i18n::t("piano-new-from-kit"),
                emit,
            );
            rail::soundfont_menu(
                ui,
                &timeline.rail.soundfonts,
                super::presets::PresetFor::Channel(None),
                &i18n::t("piano-new-from-soundfont"),
                emit,
            );
            if ui
                .button((
                    t::icon(icons::FILE_ARROW_DOWN),
                    i18n::t("canvas-import-midi"),
                ))
                .clicked()
            {
                emit(Intent::Job(Job::ImportMidi(None)));
            }
        });
        ui.add_space(t::SMALL);
        widgets::help(ui, &i18n::t("piano-drag-kit-help"));
        return false;
    }
    ui.label(t::muted(i18n::t("piano-pick-instrument")));
    ui.add_space(t::SMALL);
    let mut picked = false;
    ui.horizontal_wrapped(|ui| {
        for channel in instruments {
            let button = ui.button((
                t::icon(icons::PIANO_KEYS).color(t::channel_color(&channel.color)),
                channel.name.as_str(),
            ));
            if button.clicked() {
                timeline.channel = Some(channel.id);
                timeline.editing_notes = true;
                picked = true;
                emit(Intent::SelectChannel(channel.id));
            }
        }
    });
    picked
}

fn paint(
    ui: &Ui,
    roll: &PianoRoll,
    timeline: &Timeline,
    frame: &Frame<'_>,
    hover: Option<Pos2>,
    reduced: bool,
) {
    let layout = frame.layout;
    let channel = frame.channel;
    let painter = ui.painter();
    let viewport = timeline.viewport;
    let from = viewport.time(layout.notes, layout.notes.left());
    let until = viewport.time(layout.notes, layout.notes.right());

    // Key rows.
    let notes_p = painter.with_clip_rect(layout.notes);
    let keys_p = painter.with_clip_rect(layout.keys);
    notes_p.rect_filled(layout.notes, 0, t::BASE);
    keys_p.rect_filled(layout.keys, 0, t::CHROME);
    let first = (roll.scroll / KEY_HEIGHT).floor().max(0.0) as usize;
    let last = (((roll.scroll + layout.notes.height()) / KEY_HEIGHT).ceil() as usize)
        .min(frame.rows.keys.len());
    let has = |key: u8| channel.instrument.as_ref().is_some_and(|s| s.has_key(key));
    let hovered_key = hover
        .filter(|p| layout.keys.contains(*p))
        .and_then(|p| frame.key_at(p.y, roll.scroll));
    for index in first..last {
        let key = frame.rows.keys[index];
        let top = frame.row_top(index, roll.scroll);
        let row = Rect::from_min_max(
            pos2(layout.notes.left(), top),
            pos2(layout.notes.right(), top + KEY_HEIGHT),
        );
        if is_black(key) {
            notes_p.rect_filled(row, 0, t::STAGE);
        }
        let line = if key.is_multiple_of(12) {
            t::EDGE
        } else {
            t::GRID
        };
        notes_p.hline(row.x_range(), row.bottom() - t::HAIRLINE, t::stroke(line));
        // The keyboard column: a strip of white and black keys at its right edge, with
        // each key's name in the source's convention beside it, greyed where the source
        // has no sample (§12.5).
        let strip = Rect::from_min_max(
            pos2(
                (layout.keys.right() - KEYBOARD_WIDTH).max(layout.keys.left()),
                top,
            ),
            pos2(layout.keys.right() - t::HAIRLINE, top + KEY_HEIGHT),
        );
        let present = has(key);
        let hovered = hovered_key == Some(key);
        let fill = match (is_black(key), present) {
            (false, true) => Color32::from_gray(200),
            (true, true) => Color32::from_gray(34),
            (false, false) => Color32::from_gray(78),
            (true, false) => Color32::from_gray(24),
        };
        let fill = if hovered {
            fill.lerp_to_gamma(t::ACCENT, 0.4)
        } else {
            fill
        };
        if is_black(key) {
            // A black key sits over the white ones: their colour shows past its end.
            keys_p.rect_filled(strip, 0, Color32::from_gray(if present { 200 } else { 78 }));
            let width = strip.width() * 0.6;
            keys_p.rect_filled(
                Rect::from_min_size(strip.min, vec2(width, strip.height())),
                1,
                fill,
            );
        } else {
            keys_p.rect_filled(strip, 0, fill);
        }
        // One row per key, so every key gets its edge; folded rows skip keys anyway.
        keys_p.hline(
            strip.x_range(),
            strip.bottom() - t::HAIRLINE,
            t::stroke(Color32::from_gray(if key.is_multiple_of(12) {
                90
            } else {
                140
            })),
        );
        let name = if is_black(key) { t::DIM } else { t::MUTED };
        keys_p.text(
            pos2(strip.left() - t::GAP, strip.center().y),
            Align2::RIGHT_CENTER,
            key_name(channel, key),
            FontId::monospace(t::META_SIZE - 1.0),
            if !present {
                t::DIM.gamma_multiply(0.6)
            } else if key.is_multiple_of(12) || hovered {
                t::TEXT
            } else {
                name
            },
        );
    }
    keys_p.vline(
        layout.keys.right() - t::HAIRLINE,
        layout.keys.y_range(),
        t::stroke(t::EDGE),
    );

    // Beat lines, as on the timeline.
    let view = frame.view;
    view.layer
        .grid
        .colored_ticks(from, until, viewport.scale, timeline.divisor, |tick| {
            let x = viewport.x(layout.notes, tick.time);
            let color = if tick.bar.is_some() {
                t::EDGE_STRONG.gamma_multiply(0.75)
            } else if tick.beat {
                t::EDGE.gamma_multiply(0.7)
            } else {
                tick.color.gamma_multiply(0.07)
            };
            painter.vline(
                x,
                layout.notes.top()..=layout.velocity.bottom(),
                t::stroke(color),
            );
        });

    // Object guides (§12.5).
    let guides = roll.guides(view);
    if let Some((times, _)) = &guides {
        let tint = if view.layer.file.is_some() {
            t::DIFFICULTY
        } else {
            t::MATCHED
        };
        let mut last_x = f32::NEG_INFINITY;
        for &time in &times[grid::visible(times, from, until, |t| *t)] {
            let x = viewport.x(layout.notes, f64::from(time));
            if x - last_x >= 2.0 {
                notes_p.vline(
                    x,
                    layout.notes.y_range(),
                    Stroke::new(1.0_f32, tint.gamma_multiply(0.22)),
                );
                last_x = x;
            }
        }
    }
    let heard = |time: Ms| -> bool {
        if view.layer.file.is_some() {
            return !view.layer.orphans.contains(&(channel.id, time));
        }
        let Some((times, leniency)) = &guides else {
            return true;
        };
        grid::nearest(times, f64::from(time), |t| *t, leniency.max(0.5)).is_some()
    };

    // Notes.
    let color = t::channel_color(&channel.color);
    let missing: BTreeSet<NoteKey> = view
        .missing_keys
        .get(&channel.id)
        .map(|keys| keys.iter().copied().collect())
        .unwrap_or_default();
    let (_, removed) = frame.lane();
    let moving = roll.move_draft();
    let resizing = roll.resize_draft();
    let erasing: BTreeSet<NoteKey> = match &roll.gesture {
        Some(Gesture::Erase { notes, .. }) => notes.clone(),
        _ => BTreeSet::new(),
    };
    let hovered = hover.and_then(|p| roll.note_at(timeline, frame, p));
    let mut mesh = Mesh::default();
    let mut outlines = Vec::new();
    let mut missing_marks = Vec::new();
    for note in PianoRoll::visible(frame, from, until) {
        let Some(mut rect) = roll.note_rect(timeline, frame, note) else {
            continue;
        };
        if rect.bottom() < layout.notes.top() || rect.top() > layout.notes.bottom() {
            continue;
        }
        let selected = roll.selection.contains(&note.id());
        if selected && let Some(delta) = resizing {
            let end = viewport.x(
                layout.notes,
                f64::from(note.time + (note.length + delta).max(1)),
            );
            rect.max.x = end.max(rect.min.x + 3.0);
        }
        let ghost = removed.binary_search(&note.time).is_ok();
        let doomed = erasing.contains(&note.id())
            || timeline.tool == Tool::Delete && hovered.is_some_and(|h| h.id() == note.id());
        let level = 0.45 + 0.55 * note.volume.clamp(0.0, 1.0);
        let fill = if ghost {
            None
        } else if selected && moving.is_some() || doomed {
            Some(color.gamma_multiply(0.3))
        } else if !heard(note.time) {
            // Orphaned: no object under it, so it's never heard there (§5.3).
            None
        } else {
            Some(color.gamma_multiply(level))
        };
        match fill {
            Some(fill) => mesh.add_colored_rect(rect, fill),
            None => outlines.push((rect, color.gamma_multiply(if ghost { 0.3 } else { 0.8 }))),
        }
        if missing.contains(&note.id()) {
            outlines.push((rect, t::WARNING));
            missing_marks.push(pos2(rect.left() + 2.0, rect.center().y));
        }
        if doomed {
            outlines.push((rect.expand(1.0), t::ERROR));
        } else if selected {
            outlines.push((rect.expand(1.0), t::TEXT));
        }
        // A moment flashes as the playhead crosses it, as on the timeline.
        let age = frame.clock.position_ms - f64::from(note.time);
        let pulse_ms = t::HIT_PULSE_MS * frame.clock.rate.max(0.25);
        if !reduced && frame.clock.playing && (0.0..pulse_ms).contains(&age) {
            let pulse = (1.0 - age / pulse_ms) as f32;
            notes_p.rect_filled(
                rect.expand(pulse * 3.0),
                2,
                color.gamma_multiply(pulse * 0.3),
            );
        }
    }
    notes_p.add(Shape::mesh(mesh));
    for (rect, color) in outlines {
        notes_p.rect_stroke(rect, 2, t::stroke(color), StrokeKind::Inside);
    }
    for at in missing_marks {
        notes_p.text(
            at,
            Align2::LEFT_CENTER,
            "!",
            FontId::monospace(t::META_SIZE),
            t::WARNING,
        );
    }
    if let Some((delta, keys)) = moving {
        for &(time, key) in &roll.selection {
            let Some(note) = channel.note((time, key)) else {
                continue;
            };
            let moved = Note {
                time: time + delta,
                key: (i32::from(key) + keys).clamp(0, 127) as u8,
                ..*note
            };
            if let Some(rect) = roll.note_rect(timeline, frame, &moved) {
                notes_p.rect(
                    rect,
                    2,
                    t::ACCENT.gamma_multiply(0.5),
                    Stroke::new(1.5_f32, t::TEXT),
                    StrokeKind::Inside,
                );
            }
        }
    }
    if let Some(Gesture::Paint { key, times, .. }) = &roll.gesture {
        for &time in times {
            let step = view
                .layer
                .grid
                .step_ms(f64::from(time), timeline.divisor)
                .round() as Ms;
            let note = Note {
                time,
                key: *key,
                length: step.max(1),
                volume: 1.0,
            };
            if let Some(rect) = roll.note_rect(timeline, frame, &note) {
                notes_p.rect_filled(rect, 2, color.gamma_multiply(0.7));
            }
        }
    }
    if let Some(Gesture::Box {
        start,
        end,
        dragged: true,
        ..
    }) = roll.gesture
    {
        notes_p.rect(
            Rect::from_two_pos(start, end),
            2,
            t::ACCENT.gamma_multiply(0.13),
            t::stroke(t::ACCENT),
            StrokeKind::Inside,
        );
    }
    // A preview of where a click would place a note (Draw).
    if frame.editable
        && roll.gesture.is_none()
        && timeline.tool == Tool::Draw
        && let Some(point) = hover.filter(|p| layout.notes.contains(*p))
        && hovered.is_none()
        && let Some(key) = frame.key_at(point.y, roll.scroll)
    {
        let time = timeline.snap(view, viewport.time(layout.notes, point.x));
        let note = Note {
            time,
            key,
            length: roll.length(view, time),
            volume: 1.0,
        };
        if let Some(rect) = roll.note_rect(timeline, frame, &note) {
            // Amber where the sound has no sample, before the click makes a silent note.
            let outline = if has(key) {
                color.gamma_multiply(0.55)
            } else {
                t::WARNING
            };
            notes_p.rect_stroke(rect, 2, t::stroke(outline), StrokeKind::Inside);
        }
    }
    if channel.notes.is_empty() {
        let text = i18n::t(if frame.editable {
            "piano-no-notes"
        } else {
            "piano-no-notes-diff"
        });
        notes_p.text(
            pos2(
                layout.notes.left() + t::SPACE,
                layout.notes.top() + t::SPACE,
            ),
            Align2::LEFT_TOP,
            text,
            FontId::proportional(t::BODY_SIZE),
            t::MUTED,
        );
    }
    // D-117: in a difficulty, say what can be done here in a tinted strip over the
    // notes, where it has room, rather than cut short in the header.
    if let Some(file) = view.layer.file.as_deref() {
        let label = view.project.diff(file).map_or(file, |d| d.label.as_str());
        let strip = Rect::from_min_size(
            layout.notes.left_bottom() - vec2(0.0, 22.0),
            vec2(layout.notes.width(), 22.0),
        );
        notes_p.rect_filled(strip, 0, t::DIFFICULTY.gamma_multiply(0.14));
        let mut job = egui::text::LayoutJob::simple_singleline(
            i18n::tf("piano-diff-strip", &[("difficulty", label.into())]),
            FontId::proportional(t::META_SIZE),
            t::DIFFICULTY,
        );
        job.wrap =
            egui::text::TextWrapping::truncate_at_width((strip.width() - 2.0 * t::SPACE).max(0.0));
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        notes_p.galley(
            pos2(
                strip.left() + t::SPACE,
                strip.center().y - galley.size().y / 2.0,
            ),
            galley,
            t::DIFFICULTY,
        );
    }

    velocity(ui, roll, timeline, frame, hover, color);

    // Scrollbar and playhead.
    let max = frame.max_scroll();
    painter.rect_filled(layout.vscroll, 0, t::STAGE);
    if max > 0.0 {
        let rect = layout.vscroll;
        let height = (rect.height() / (rect.height() + max)).clamp(0.08, 1.0) * rect.height();
        let top = rect.top() + roll.scroll / max * (rect.height() - height).max(1.0);
        let grabbed = matches!(roll.gesture, Some(Gesture::Scroll { .. }));
        painter.rect_filled(
            Rect::from_min_size(
                pos2(rect.left() + 2.0, top),
                vec2(rect.width() - 4.0, height),
            ),
            t::SMALL,
            if grabbed { t::DIM } else { t::EDGE },
        );
    }
    let accent = if view.layer.file.is_some() {
        t::DIFFICULTY
    } else {
        t::ACCENT
    };
    let x = viewport.x(layout.notes, frame.clock.position_ms);
    if layout.notes.x_range().contains(x) {
        painter.vline(
            x,
            layout.notes.top()..=layout.velocity.bottom(),
            t::stroke(accent),
        );
    }
}

fn velocity(
    ui: &Ui,
    roll: &PianoRoll,
    timeline: &Timeline,
    frame: &Frame<'_>,
    hover: Option<Pos2>,
    color: Color32,
) {
    let layout = frame.layout;
    let p = ui.painter().with_clip_rect(layout.velocity);
    let viewport = timeline.viewport;
    p.rect_filled(layout.velocity, 0, t::STAGE);
    p.hline(
        layout.velocity.x_range(),
        layout.velocity.top() + 0.5,
        t::stroke(t::EDGE),
    );
    // The scale, as the Hit volume lane shows it.
    for (value, text) in [(0.5, "50%"), (1.0, "100%")] {
        let y = layout.velocity_y(value);
        p.hline(layout.velocity.x_range(), y, t::stroke(t::GRID));
        p.text(
            pos2(layout.velocity.right() - t::GAP, y + 1.0),
            Align2::RIGHT_TOP,
            text,
            FontId::monospace(t::META_SIZE - 1.0),
            t::DIM,
        );
    }
    let label = ui.painter().with_clip_rect(layout.label);
    label.rect_filled(layout.label, 0, t::CHROME);
    label.hline(
        layout.label.x_range(),
        layout.label.top() + 0.5,
        t::stroke(t::EDGE),
    );
    label.text(
        pos2(layout.label.left() + t::SPACE, layout.label.center().y),
        Align2::LEFT_CENTER,
        i18n::t("piano-velocity"),
        FontId::proportional(t::META_SIZE),
        t::MUTED,
    );
    label.vline(
        layout.label.right() - t::HAIRLINE,
        layout.label.y_range(),
        t::stroke(t::EDGE),
    );
    let from = viewport.time(layout.velocity, layout.velocity.left() - 4.0);
    let until = viewport.time(layout.velocity, layout.velocity.right() + 4.0);
    let draft = match &roll.gesture {
        Some(Gesture::Velocity {
            draft, moved: true, ..
        }) => Some(draft),
        _ => None,
    };
    let notes = &frame.channel.notes;
    let mut last_x = f32::NEG_INFINITY;
    for note in &notes[grid::visible(notes, from, until, |n| n.time)] {
        let selected = roll.selection.contains(&note.id());
        let x = viewport.x(layout.velocity, f64::from(note.time));
        if x - last_x < 1.0 && !selected {
            continue;
        }
        last_x = x;
        let volume = draft
            .and_then(|d| d.get(&note.id()).copied())
            .unwrap_or(note.volume);
        let y = layout.velocity_y(volume);
        let tint = if selected {
            t::TEXT
        } else {
            color.gamma_multiply(if frame.live(note.time) { 0.9 } else { 0.3 })
        };
        p.vline(x, y..=layout.velocity.bottom(), Stroke::new(2.0_f32, tint));
        p.circle(pos2(x, y), 2.5, t::STAGE, Stroke::new(1.5_f32, tint));
    }
    // The value bubble (D-93): the value being drawn, or the bar under the pointer.
    let shown = match (&roll.gesture, hover) {
        (
            Some(Gesture::Velocity {
                moved: true, last, ..
            }),
            _,
        ) => {
            let v = layout.velocity_at(last.y);
            Some((pos2(last.x, layout.velocity_y(v)), v))
        }
        (None, Some(point)) if layout.velocity.contains(point) && roll.entry.is_none() => roll
            .bar_at(timeline, frame, point.x)
            .first()
            .and_then(|&id| frame.channel.note(id))
            .map(|n| {
                (
                    pos2(
                        viewport.x(layout.velocity, f64::from(n.time)),
                        layout.velocity_y(n.volume),
                    ),
                    n.volume,
                )
            }),
        _ => None,
    };
    if let Some((at, value)) = shown {
        let bubble = ui.ctx().layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            Id::new("piano-velocity-bubble"),
        ));
        let galley = bubble.layout_no_wrap(
            format!("{:.0}%", value * 100.0),
            FontId::monospace(t::META_SIZE + 1.0),
            t::TEXT,
        );
        let size = galley.size() + vec2(12.0, 6.0);
        let mut rect = Align2::CENTER_BOTTOM.anchor_size(pos2(at.x, at.y - t::BUBBLE_OFFSET), size);
        let shift = (layout.velocity.left() + 2.0 - rect.left()).max(0.0)
            + (layout.velocity.right() - 2.0 - rect.right()).min(0.0);
        rect = rect.translate(vec2(shift, 0.0));
        bubble.rect(
            rect,
            t::SMALL,
            t::RAISED,
            Stroke::new(1.0_f32, color.gamma_multiply(0.6)),
            StrokeKind::Inside,
        );
        bubble.galley(rect.min + vec2(6.0, 3.0), galley, t::TEXT);
    }
}
