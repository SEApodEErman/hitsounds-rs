//! The piano roll (D-97): one instrument channel's notes by key and time, in its own
//! bottom panel under the timeline (D-106 (8)). Its time axis is the timeline's: the
//! same viewport, snap divisor, tool and snap, so the two scroll and zoom together, and
//! its keyboard column is as wide as the channel rack.

use super::timeline::Timeline;
use crate::{
    views::Emit,
    worker::{Job, ProjectView},
};
use eframe::egui::{self, Id, Sense, Ui, vec2};
use hs_core::{ChannelId, Ms, Note, NoteKey};
use hs_session::Clock;
use std::collections::{BTreeSet, HashMap};

mod note_commands;
mod note_input;
mod note_readout;
mod paint_notes;
mod roll_header;
mod roll_layout;
use note_input::Gesture;
use note_readout::VelocityEntry;
use paint_notes::paint;
use roll_header::{HeaderFit, choose_channel};
use roll_layout::Frame;
pub(crate) use roll_layout::{RollLayout, Rows};
pub use roll_layout::{key_name, nearest, sounding_keys};

/// The height of one key row.
pub const KEY_HEIGHT: f32 = 14.0;
/// The velocity lane under the notes (keysounds.md §12.5).
pub const VELOCITY_HEIGHT: f32 = 48.0;
/// The hollow-note swatch beside *Not heard* in the header (D-117).
const LEGEND_GLYPH: egui::Vec2 = vec2(14.0, 8.0);
/// The default panel height.
pub const DEFAULT_HEIGHT: f32 = 300.0;

/// The panel's state. The selection is of notes of the shown channel, by identity.
pub struct PianoRoll {
    pub selection: BTreeSet<NoteKey>,
    /// The channel the selection and the view belong to.
    channel: Option<ChannelId>,
    /// Pitch scroll in points from the top row.
    pub(crate) scroll: f32,
    /// Per channel: show only the keys in use (keysounds.md §12.5). Off at first for an
    /// empty channel and on for one with notes; kept once chosen.
    pub(crate) fold: HashMap<ChannelId, bool>,
    /// Scroll the keys so the notes at this time show (a double-click on a lane).
    reveal: Option<Ms>,
    /// Move keyboard focus to the roll surface on its next draw (keysounds.md §12.5).
    focus: bool,
    gesture: Option<Gesture>,
    /// What a placed note starts with: the last used length and volume (keysounds.md
    /// keysounds.md §12.5).
    pub last_length: Ms,
    pub last_volume: f32,
    /// The key of the last placed or moved note, for Enter at the playhead.
    last_key: u8,
    /// The difficulty whose objects guide the base layer (keysounds.md §12.5). `None`
    /// picks the one with the most objects; `Some("")` shows none.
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
    /// How much of the header's right-hand group is folded away (localization.md §15.3).
    header: HeaderFit,
    /// Latest key to play (channel, key, length), sent after edits and the previous
    /// preview so fast drags don't queue every intermediate pitch (keysounds.md §12.5).
    audition: Option<(ChannelId, u8, Ms)>,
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

pub fn surface_id() -> Id {
    Id::new("piano-roll-surface")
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
    /// its notes (or middle C), after a reveal on that moment's notes, and always in
    /// range.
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

    /// The difficulty whose objects guide the base layer: the chosen one, or the one
    /// with the most objects (keysounds.md §12.5).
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
