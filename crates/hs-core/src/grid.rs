//! The beat grid over a difficulty's red lines: snapping, wheel steps, bar numbers and
//! ruler ticks (D-25, D-32, D-42). It lives here, not in the UI, so MIDI import snaps
//! exactly as the editor does (D-102). Colours stay in the UI crate.

use crate::Ms;
use crate::projection::Redline;

/// The snap divisors the editor offers, coarse to fine.
pub const DIVISORS: [u32; 8] = [1, 2, 3, 4, 6, 8, 12, 16];

/// How far before its tick a whole-ms time can sit: stable truncates a snapped time, so
/// the tick is less than 1 ms after it (D-171).
const TRUNCATED_SLACK_MS: f64 = 1.0 - 1e-6;

const DEFAULT_LINE: Redline = Redline {
    time: 0.0,
    beat_length: 500.0,
    meter: 4,
};

#[derive(Debug, Clone)]
pub struct BeatGrid {
    lines: Vec<Redline>,
    /// The bar number each red line starts on.
    bars: Vec<i64>,
}

impl Default for BeatGrid {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

/// One ruler tick, from [`BeatGrid::ticks`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridTick {
    pub time: f64,
    /// The tick's number since its red line, in snap steps. With the divisor it gives
    /// the tick's snap colour.
    pub index: i64,
    pub divisor: u32,
    pub beat: bool,
    /// True when every snap step is being drawn, not only beats or bars.
    pub every: bool,
    /// Odd beats, for the alternating shade of the step pads (D-61).
    pub alternate: bool,
    pub bar: Option<i64>,
}

impl BeatGrid {
    /// A grid over `lines` (sorted by time); 120 BPM in 4/4 from 0 ms when empty.
    pub fn new(mut lines: Vec<Redline>) -> Self {
        lines.retain(|l| l.time.is_finite() && l.beat_length.is_finite() && l.beat_length > 0.0);
        for l in &mut lines {
            l.meter = l.meter.max(1);
        }
        lines.sort_by(|a, b| a.time.total_cmp(&b.time));
        if lines.is_empty() {
            lines.push(DEFAULT_LINE);
        }
        let mut bars = vec![1_i64];
        for pair in lines.windows(2) {
            let a = pair[0];
            let beats = (pair[1].time - a.time) / a.beat_length;
            let measures = ((beats / f64::from(a.meter)) - 0.000001).ceil() as i64;
            bars.push(bars.last().copied().unwrap_or(1).saturating_add(measures));
        }
        Self { lines, bars }
    }

    /// The red lines, never empty.
    pub fn redlines(&self) -> &[Redline] {
        &self.lines
    }

    fn active(&self, time: f64) -> usize {
        self.lines
            .partition_point(|line| line.time <= time)
            .saturating_sub(1)
    }

    /// The length of one snap step at `time`, in ms.
    pub fn step_ms(&self, time: f64, divisor: u32) -> f64 {
        self.lines[self.active(time)].beat_length / f64::from(divisor.max(1))
    }

    /// The bar and beat (from 1) at `time`. A whole-ms time counts as the beat it was
    /// truncated from, which lies up to 1 ms later (D-171): 4406 is beat 16 of a grid
    /// whose beat 16 falls at 4406.64.
    pub fn bar_beat(&self, time: f64) -> (i64, u32) {
        let i = self.active(time);
        let line = self.lines[i];
        let beat = ((time - line.time + TRUNCATED_SLACK_MS) / line.beat_length).floor() as i64;
        let meter = i64::from(line.meter);
        (
            self.bars[i].saturating_add(beat.div_euclid(meter)),
            (beat.rem_euclid(meter) + 1) as u32,
        )
    }

    /// The nearest tick of `divisor` to `time`, unrounded. A red line is a tick in its
    /// own right, so a tick past the next red line gives way to it.
    pub fn nearest_tick(&self, time: f64, divisor: u32) -> f64 {
        let index = self.active(time);
        let line = self.lines[index];
        let step = line.beat_length / f64::from(divisor.max(1));
        let rounded = line.time + ((time - line.time) / step + 0.5).floor() * step;
        self.lines
            .get(index + 1)
            .filter(|next| (next.time - time).abs() < (rounded - time).abs())
            .map_or(rounded, |next| next.time)
    }

    /// `time` snapped to `divisor` and cut to whole ms, never before 0 (D-32). The tick
    /// is truncated, not rounded, because stable stores a snapped object that way: a
    /// tick at 4406.64 ms is an object at 4406, and a hit or volume point rounded to
    /// 4407 would land after it (D-171, findings §15).
    pub fn snap(&self, time: f64, divisor: u32) -> Ms {
        self.nearest_tick(time, divisor).max(0.0).floor() as Ms
    }

    /// The nearest tick over every divisor in `divisors` that lies within `tolerance`
    /// ms of `time`, with its divisor. A tie goes to the coarser divisor (the one
    /// earlier in [`DIVISORS`] order), so a tick shared by 1/1 and 1/4 counts as 1/1
    /// (D-102).
    pub fn snap_within(&self, time: f64, divisors: &[u32], tolerance: f64) -> Option<(f64, u32)> {
        let mut best: Option<(f64, u32, f64)> = None;
        for &d in divisors {
            let tick = self.nearest_tick(time, d);
            let distance = (tick - time).abs();
            if distance <= tolerance + 1e-9 && best.is_none_or(|(_, _, b)| distance < b - 1e-9) {
                best = Some((tick, d, distance));
            }
        }
        best.map(|(tick, d, _)| (tick, d))
    }

    /// The time `ticks` steps of a `per_beat`-th of a beat after `start`, which lies on
    /// such a step. A red line is a step in its own right, as for [`BeatGrid::step`]: a
    /// step that would pass one, or land within 1 ms before it, lands on it (D-181).
    pub fn advance(&self, start: f64, per_beat: u32, ticks: u64) -> f64 {
        let per_beat = f64::from(per_beat.max(1));
        let mut time = start;
        let mut left = ticks as f64;
        while left > 0.0 {
            let i = self.active(time);
            let line = self.lines[i];
            let size = line.beat_length / per_beat;
            let Some(next) = self.lines.get(i + 1) else {
                return time + left * size;
            };
            // The steps it takes to reach the red line.
            let reach = ((next.time - 1.0 - time) / size).floor().max(0.0) + 1.0;
            if left < reach {
                return time + left * size;
            }
            left -= reach;
            time = next.time;
        }
        time
    }

    /// How many steps of a `per_beat`-th of a beat lie from `from` (on a step) to `to`,
    /// rounded to the nearest, counted as [`BeatGrid::advance`] counts them (D-181).
    pub fn ticks_between(&self, from: f64, to: f64, per_beat: u32) -> i64 {
        if to < from {
            return -self.ticks_between(to, from, per_beat);
        }
        let per_beat = f64::from(per_beat.max(1));
        let mut time = from;
        let mut count = 0_i64;
        loop {
            let i = self.active(time);
            let line = self.lines[i];
            let size = line.beat_length / per_beat;
            match self.lines.get(i + 1) {
                Some(next) if to > next.time - 1.0 => {
                    count += ((next.time - 1.0 - time) / size).floor().max(0.0) as i64 + 1;
                    time = next.time;
                }
                _ => return count + ((to - time) / size).round() as i64,
            }
        }
    }

    /// Steps `steps` snap ticks from `time` (negative = back). A red line is a tick in
    /// its own right. The 1 ms tolerance prevents rounded integer hit times from
    /// stalling the wheel at the same tick (D-42).
    pub fn step(&self, mut time: f64, divisor: u32, steps: i32) -> f64 {
        let divisor = divisor.max(1);
        for _ in 0..steps.unsigned_abs() {
            let forward = steps > 0;
            let i = self.active(if forward { time } else { time - 1.0 });
            let line = self.lines[i];
            let size = line.beat_length / f64::from(divisor);
            time = if forward {
                let tick = line.time + (((time - line.time + 1.0) / size).floor() + 1.0) * size;
                self.lines.get(i + 1).map_or(tick, |next| {
                    if tick > next.time - 1.0 {
                        next.time
                    } else {
                        tick
                    }
                })
            } else {
                line.time + (((time - line.time - 1.0) / size).ceil() - 1.0) * size
            };
        }
        time.max(0.0)
    }

    /// The ruler ticks between `from` and `until` at `scale` pixels per ms. When steps
    /// get too dense to draw, only beats, then bars, then every few bars are given.
    pub fn ticks(
        &self,
        from: f64,
        until: f64,
        scale: f64,
        divisor: u32,
        mut draw: impl FnMut(GridTick),
    ) {
        if !scale.is_finite() || scale <= 0.0 || !from.is_finite() || !until.is_finite() {
            return;
        }
        let divisor = divisor.max(1);
        let first = self.active(from);
        for i in first..self.lines.len() {
            let line = self.lines[i];
            if line.time > until && i != first {
                break;
            }
            let start = if i == 0 { from } else { from.max(line.time) };
            let end = self
                .lines
                .get(i + 1)
                .map_or(until, |next| until.min(next.time - 0.000001));
            let step = line.beat_length / f64::from(divisor);
            let measure = i64::from(line.meter) * i64::from(divisor);
            let stride = if step * scale >= 7.0 {
                1
            } else if line.beat_length * scale >= 9.0 {
                i64::from(divisor)
            } else {
                let measure_ms = line.beat_length * f64::from(line.meter);
                measure.saturating_mul((14.0 / (measure_ms * scale)).ceil().max(1.0) as i64)
            };
            let mut index = (((start - line.time) / step - 0.000001) / stride as f64).ceil() as i64;
            let mut limit = ((end - start).max(0.0) * scale / 5.0).ceil() as usize + 3;
            while limit > 0 {
                let tick = index.saturating_mul(stride);
                let time = line.time + tick as f64 * step;
                if time > end {
                    break;
                }
                let bar = (tick.rem_euclid(measure) == 0)
                    .then(|| self.bars[i].saturating_add(tick.div_euclid(measure)));
                draw(GridTick {
                    time,
                    index: tick,
                    divisor,
                    beat: tick.rem_euclid(i64::from(divisor)) == 0,
                    every: stride == 1,
                    alternate: tick.div_euclid(i64::from(divisor)).rem_euclid(2) == 1,
                    bar,
                });
                let Some(next) = index.checked_add(1) else {
                    break;
                };
                index = next;
                limit -= 1;
            }
        }
    }
}

/// The next divisor up (finer, at least double) or down (coarser, at most half).
pub fn step_divisor(divisor: u32, up: bool) -> u32 {
    if up {
        DIVISORS
            .into_iter()
            .find(|&d| d >= divisor * 2)
            .unwrap_or(divisor)
    } else {
        DIVISORS
            .into_iter()
            .rev()
            .find(|&d| d <= divisor / 2)
            .unwrap_or(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> BeatGrid {
        // 120 BPM from 0, then 150 BPM from 2100 ms (not on a beat of the first).
        BeatGrid::new(vec![
            Redline {
                time: 0.0,
                beat_length: 500.0,
                meter: 4,
            },
            Redline {
                time: 2100.0,
                beat_length: 400.0,
                meter: 3,
            },
        ])
    }

    #[test]
    fn snaps_to_the_nearest_tick_and_gives_way_to_a_red_line() {
        let g = grid();
        assert_eq!(g.snap(130.0, 4), 125);
        assert_eq!(g.snap(1999.0, 1), 2000);
        assert_eq!(g.snap(2080.0, 1), 2100, "the red line is nearer than 2000");
        assert_eq!(g.snap(2290.0, 2), 2300);
        assert_eq!(g.snap(-40.0, 4), 0);
    }

    #[test]
    fn snapped_times_truncate_like_stable() {
        // 220 BPM from 43 ms: beat 16 falls at 4406.64 ms, which stable stores as 4406.
        // Rounding put a volume point at 4407, after the object (D-171).
        let g = BeatGrid::new(vec![Redline {
            time: 43.0,
            beat_length: 272.727272727273,
            meter: 4,
        }]);
        assert_eq!(g.snap(4406.0, 1), 4406);
        assert_eq!(g.snap(4407.0, 1), 4406);
        assert_eq!(g.snap(3316.0, 4), 3315, "3315.73 truncates");
        assert_eq!(g.snap(3452.0, 2), 3452, "3452.09 truncates");
        // A tick a hair under a whole ms in f64 truncates too, as stable stores it.
        let g = BeatGrid::new(vec![Redline {
            time: 442.0,
            beat_length: 487.80487804878,
            meter: 4,
        }]);
        assert_eq!(g.snap(30442.0, 2), 30441);
    }

    #[test]
    fn a_truncated_time_keeps_its_beat() {
        // Beat 16 at 4406.64 is stored as 4406 and beat 18 at 4952.09 as 4952; both still
        // read as their own beat, while a time a whole ms before a beat does not.
        let g = BeatGrid::new(vec![Redline {
            time: 43.0,
            beat_length: 272.727272727273,
            meter: 4,
        }]);
        assert_eq!(g.bar_beat(4406.0), (5, 1));
        assert_eq!(g.bar_beat(4952.0), (5, 3));
        assert_eq!(grid().bar_beat(999.0), (1, 2));
        assert_eq!(grid().bar_beat(1000.0), (1, 3));
    }

    #[test]
    fn snap_within_prefers_the_coarser_divisor_on_a_tie() {
        let g = grid();
        // 1000 is a tick of every divisor: 1/1 wins.
        assert_eq!(g.snap_within(1003.0, &DIVISORS, 5.0), Some((1000.0, 1)));
        // 1125 is only a 1/4 (and finer) tick.
        assert_eq!(g.snap_within(1122.0, &DIVISORS, 5.0), Some((1125.0, 4)));
        // 1/3 at 1166.67 is nearer than 1/4's 1125 or 1/8's 1187.5.
        let (t, d) = g.snap_within(1168.0, &DIVISORS, 5.0).unwrap();
        assert_eq!(d, 3);
        assert!((t - 1166.666).abs() < 0.01);
        // Further than the tolerance from every tick: off-grid.
        assert_eq!(g.snap_within(1010.0, &[1, 2, 4], 5.0), None);
        assert_eq!(g.snap_within(1000.0, &DIVISORS, 0.0), Some((1000.0, 1)));
    }

    #[test]
    fn bars_count_across_red_lines() {
        let g = grid();
        assert_eq!(g.bar_beat(0.0), (1, 1));
        assert_eq!(g.bar_beat(1500.0), (1, 4));
        assert_eq!(g.bar_beat(2000.0), (2, 1));
        // 2100 starts a new bar: the second bar of the first line was cut short.
        assert_eq!(g.bar_beat(2100.0), (3, 1));
        assert_eq!(g.bar_beat(2100.0 + 1200.0), (4, 1));
    }

    #[test]
    fn wheel_steps_land_on_ticks_and_red_lines() {
        let g = grid();
        assert_eq!(g.step(0.0, 4, 1), 125.0);
        assert_eq!(g.step(125.0, 4, -1), 0.0);
        assert_eq!(g.step(2000.0, 1, 1), 2100.0, "the red line is a tick");
        assert_eq!(g.step(2100.0, 1, 1), 2500.0);
        assert_eq!(g.step(10.0, 4, -5), 0.0);
        assert_eq!(step_divisor(4, true), 8);
        assert_eq!(step_divisor(3, true), 6);
        assert_eq!(step_divisor(4, false), 2);
        assert_eq!(step_divisor(1, false), 1);
    }

    #[test]
    fn ticks_thin_out_when_zoomed_out() {
        let g = BeatGrid::default();
        let mut every = Vec::new();
        g.ticks(0.0, 1000.0, 1.0, 4, |t| every.push(t));
        assert_eq!(every.len(), 9);
        assert!(every.iter().all(|t| t.every));
        assert_eq!(every[0].bar, Some(1));
        assert_eq!(every[4].index, 4);
        assert!(every[4].beat && every[4].alternate);
        let mut sparse = Vec::new();
        g.ticks(0.0, 4000.0, 0.005, 4, |t| sparse.push(t));
        assert!(!sparse.is_empty());
        assert!(sparse.iter().all(|t| !t.every && t.bar.is_some()));
    }
}
