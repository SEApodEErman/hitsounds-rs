//! Where things are on the timeline: song time to x, and lanes to y.

use super::{END_PAD_MS, LEAD, Timeline, overview::OVERVIEW_INSET, volume_lane::FINE_DRAG};
use crate::editor::timeline_rows::{Row, Rows, Slot};
use crate::{theme as t, worker::ProjectView};
use eframe::egui::{Rect, pos2, vec2};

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

    pub(super) fn bounded(self, length: f64, width: f32) -> Self {
        let max = ((length + END_PAD_MS) * self.scale + LEAD - f64::from(width)).max(0.0);
        Self {
            left: self.left.clamp(0.0, max),
            ..self
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Geometry<'a> {
    pub body: Rect,
    pub rack: Rect,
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
        let rack_width = rack_width(body.width());
        let rack = Rect::from_min_max(body.min, pos2(body.left() + rack_width, body.bottom()));
        let plot = Rect::from_min_max(
            pos2(rack.right(), body.top()),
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
            rack,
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
    pub(super) fn row_at(self, y: f32, scroll: f32) -> Option<usize> {
        match self.slot_at(y, scroll)?.slot {
            Slot::Channel(index) => Some(index),
            Slot::Group(_) | Slot::Add => None,
        }
    }

    pub(super) fn max_scroll(self) -> f32 {
        (self.layout.total() - self.lanes.height()).max(0.0)
    }

    pub fn volume_y(self, volume: f64) -> f32 {
        let plot = self.volume.shrink(6.0);
        plot.top() + (1.0 - volume as f32 / 100.0) * plot.height()
    }

    pub(super) fn volume_at(self, y: f32) -> u32 {
        let plot = self.volume.shrink(6.0);
        let percent = (1.0 - (y - plot.top()) / plot.height().max(1.0)) * 100.0;
        ((percent.clamp(5.0, 100.0) / 5.0).round() * 5.0) as u32
    }

    /// The volume a Shift+drag that began at `from_y` on `volume` has reached at `y`
    /// (D-205): [`FINE_DRAG`] of the lane's sensitivity, in whole percent from 5 to 100.
    pub(super) fn fine_volume(self, from_y: f32, volume: u32, y: f32) -> u32 {
        let plot = self.volume.shrink(6.0);
        let by = f64::from((from_y - y) / plot.height().max(1.0)) * 100.0 * FINE_DRAG;
        (f64::from(volume) + by).round().clamp(5.0, 100.0) as u32
    }
}

/// How wide the channel rack is in a timeline `width` wide. The piano roll's keyboard
/// column takes the same width, so both time axes line up (D-106 (8)).
pub(crate) fn rack_width(width: f32) -> f32 {
    let rack = if width < 500.0 {
        t::COMPACT_RAIL_WIDTH
    } else {
        t::RAIL_WIDTH
    };
    rack.min(width * 0.56)
}

/// Whether the Objects strip is shown: always in a difficulty layer, and on Base while
/// the mapset has reference objects to guide by (D-154).
pub(crate) fn objects_strip(view: &ProjectView) -> bool {
    view.layer.file.is_some() || !view.guides.is_empty()
}

impl Timeline {
    /// D-206: keep the banner above the ruler, clear of all editable surfaces.
    pub(in crate::editor) fn geometry<'a>(
        &self,
        mut body: Rect,
        view: &ProjectView,
        layout: &'a Rows,
    ) -> Geometry<'a> {
        if self.clips.in_place.is_some() {
            body.min.y = (body.top() + 34.0).min(body.bottom());
        }
        let clips_height = if crate::editor::clips::strip_shown(view) && self.options.show_clips {
            crate::editor::clips::strip_height(view)
        } else {
            0.0
        };
        Geometry::new(
            body,
            objects_strip(view),
            clips_height,
            self.options.show_wave,
            layout,
        )
    }
}
