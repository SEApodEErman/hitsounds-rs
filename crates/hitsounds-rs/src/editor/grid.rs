//! Beat ruler colours and timeline helpers (D-25, D-32, D-42). The grid's time logic
//! lives in `hs_core::grid`, so MIDI import snaps as the editor does (D-102).

use eframe::egui::Color32;
use hs_core::Ms;
pub use hs_core::grid::{BeatGrid, DIVISORS, step_divisor};

/// A ruler tick with its snap colour.
pub struct Tick {
    pub time: f64,
    pub beat: bool,
    /// True when every snap step is being drawn, not only beats or bars.
    pub every: bool,
    /// Odd beats, for the alternating shade of the step pads (D-61).
    pub alternate: bool,
    pub bar: Option<i64>,
    pub color: Color32,
}

/// The ruler ticks of a [`BeatGrid`], coloured for drawing.
pub trait Ticks {
    fn colored_ticks(&self, from: f64, until: f64, scale: f64, divisor: u32, draw: impl FnMut(Tick));
}

impl Ticks for BeatGrid {
    fn colored_ticks(&self, from: f64, until: f64, scale: f64, divisor: u32, mut draw: impl FnMut(Tick)) {
        BeatGrid::ticks(self, from, until, scale, divisor, |tick| {
            draw(Tick {
                time: tick.time,
                beat: tick.beat,
                every: tick.every,
                alternate: tick.alternate,
                bar: tick.bar,
                color: snap_color(tick.index, tick.divisor),
            });
        });
    }
}

/// Stable editor snap colours, verified in findings §9 (D-42).
fn snap_color(index: i64, divisor: u32) -> Color32 {
    let divisor = i64::from(divisor);
    let tick = index.rem_euclid(divisor);
    if tick == 0 {
        return Color32::WHITE;
    }
    [
        (2, [255, 0, 0]),
        (3, [200, 0, 200]),
        (4, [50, 128, 255]),
        (6, [144, 64, 144]),
        (8, [255, 255, 0]),
    ]
    .into_iter()
    .find(|(factor, _)| (tick * factor) % divisor == 0)
    .map_or(Color32::from_gray(160), |(_, [r, g, b])| {
        Color32::from_rgb(r, g, b)
    })
}

pub fn nearest<T>(items: &[T], time: f64, at: impl Fn(&T) -> Ms, limit: f64) -> Option<usize> {
    let index = items.partition_point(|value| f64::from(at(value)) < time);
    [index.checked_sub(1), (index < items.len()).then_some(index)]
        .into_iter()
        .flatten()
        .map(|i| (i, (time - f64::from(at(&items[i]))).abs()))
        .filter(|(_, distance)| *distance <= limit)
        .min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
        .map(|(index, _)| index)
}

pub fn visible<T>(
    items: &[T],
    from: f64,
    to: f64,
    time: impl Fn(&T) -> Ms,
) -> std::ops::Range<usize> {
    let start = items.partition_point(|item| f64::from(time(item)) < from);
    let end = items.partition_point(|item| f64::from(time(item)) <= to);
    start..end.max(start)
}

pub fn timecode(time: f64) -> String {
    let ms = time.max(0.0).floor() as u64;
    format!("{:02}:{:02}.{:03}", ms / 60_000, ms / 1000 % 60, ms % 1000)
}
