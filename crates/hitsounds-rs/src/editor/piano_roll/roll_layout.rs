//! Where things are in the piano roll: its areas, and keys to y.

use super::{KEY_HEIGHT, PianoRoll, VELOCITY_HEIGHT};
use crate::editor::{
    ruler,
    timeline::{self, Timeline},
};
use crate::{i18n, theme as t, worker::ProjectView};
use eframe::egui::{Rect, pos2, vec2};
use hs_core::{Channel, InstrumentSource, Ms, Note, instrument::MiddleC};
use hs_session::Clock;
use std::collections::BTreeSet;

/// The piano keys at the right of the keyboard column; the names sit left of them.
pub(super) const KEYBOARD_WIDTH: f32 = 72.0;

pub(crate) const HEADER_HEIGHT: f32 = 32.0;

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
        let left = body.left() + timeline::rack_width(body.width());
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

    pub(super) fn velocity_at(self, y: f32) -> f32 {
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
    pub(super) fn new(
        channel: &Channel,
        folded: bool,
        extra: impl IntoIterator<Item = u8>,
    ) -> Self {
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

    pub(super) fn index(&self, key: u8) -> Option<usize> {
        self.keys.binary_search_by(|k| key.cmp(k)).ok()
    }

    pub(super) fn height(&self) -> f32 {
        self.keys.len() as f32 * KEY_HEIGHT
    }
}

pub(super) fn is_black(key: u8) -> bool {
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
pub(super) fn source_label(channel: &Channel) -> String {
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

/// What the frame works with.
pub(super) struct Frame<'a> {
    pub(super) view: &'a ProjectView,
    pub(super) clock: &'a Clock,
    pub(super) channel: &'a Channel,
    pub(super) layout: RollLayout,
    pub(super) rows: Rows,
    /// The base layer: notes are edited there only (keysounds.md §12.13).
    pub(super) editable: bool,
    /// The longest note, so drawing and picking reach back far enough.
    pub(super) longest: Ms,
}

impl Frame<'_> {
    pub(super) fn row_top(&self, index: usize, scroll: f32) -> f32 {
        self.layout.notes.top() + index as f32 * KEY_HEIGHT - scroll
    }

    pub(super) fn key_at(&self, y: f32, scroll: f32) -> Option<u8> {
        if y < self.layout.notes.top() {
            return None;
        }
        let index = ((y - self.layout.notes.top() + scroll) / KEY_HEIGHT).floor() as usize;
        self.rows.keys.get(index).copied()
    }

    pub(super) fn max_scroll(&self) -> f32 {
        (self.rows.height() - self.layout.notes.height()).max(0.0)
    }

    /// The live moments of the channel in this layer, and the removed ones (keysounds.md
    /// keysounds.md §12.13).
    pub(super) fn lane(&self) -> (&[Ms], &[Ms]) {
        self.view
            .layer
            .rows
            .get(&self.channel.id)
            .and_then(|&row| self.view.layer.lanes.get(row))
            .map_or((&[][..], &[][..]), |lane| {
                (lane.hits.as_slice(), lane.removed.as_slice())
            })
    }

    pub(super) fn live(&self, time: Ms) -> bool {
        self.editable || self.lane().0.binary_search(&time).is_ok()
    }
}

impl PianoRoll {
    pub(super) fn note_rect(
        &self,
        timeline: &Timeline,
        frame: &Frame<'_>,
        note: &Note,
    ) -> Option<Rect> {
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
    pub(super) fn visible<'a>(frame: &Frame<'a>, from: f64, until: f64) -> &'a [Note] {
        let notes = &frame.channel.notes;
        let range = ruler::visible(notes, from - f64::from(frame.longest), until, |n| n.time);
        &notes[range]
    }
}
