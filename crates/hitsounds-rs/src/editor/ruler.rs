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
    fn colored_ticks(
        &self,
        from: f64,
        until: f64,
        scale: f64,
        divisor: u32,
        draw: impl FnMut(Tick),
    );
}

impl Ticks for BeatGrid {
    fn colored_ticks(
        &self,
        from: f64,
        until: f64,
        scale: f64,
        divisor: u32,
        mut draw: impl FnMut(Tick),
    ) {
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

/// Reads what a mapper types into the toolbar's jump box and returns the song time in ms
/// (D-159). It accepts, ignoring case and surrounding space:
///
/// - osu!'s editor timestamps, `mm:ss:mmm`, with anything after the first space (such as
///   the `(1,2) -` of a pasted selection) ignored;
/// - timecodes, `mm:ss`, `mm:ss.f` and `mm:ss.fff`;
/// - milliseconds, `11272`, `11272.5` or `11272ms`;
/// - a bar and beat, `b34:2`, `bar 34:2` or `b34` (beat 1), found on the grid's red lines.
///
/// Anything else, including a beat the bar doesn't have, is `None`.
pub fn parse_jump_target(input: &str, grid: &BeatGrid) -> Option<f64> {
    let text = input.trim().to_ascii_lowercase();
    if let Some(rest) = text.strip_prefix("bar").or_else(|| text.strip_prefix('b')) {
        let rest = rest.trim();
        let (bar, beat) = rest.split_once(':').unwrap_or((rest, "1"));
        return bar_beat_time(grid, whole(bar)?, whole(beat)?);
    }
    let token = text.split_whitespace().next()?;
    if !token.contains(':') {
        let digits = token.strip_suffix("ms").unwrap_or(token);
        return decimal(digits);
    }
    let parts: Vec<&str> = token.split(':').collect();
    let minutes = whole(parts[0])? as f64;
    let (seconds, millis) = match parts[..] {
        [_, seconds] => (decimal(seconds)?, 0.0),
        // osu!'s own format always writes three digits of milliseconds.
        [_, seconds, millis] if millis.len() == 3 => {
            (whole(seconds)? as f64, whole(millis)? as f64)
        }
        _ => return None,
    };
    (seconds < 60.0).then_some(minutes * 60_000.0 + seconds * 1000.0 + millis)
}

/// A non-empty run of ASCII digits, as a number.
fn whole(text: &str) -> Option<i64> {
    (!text.is_empty() && text.len() <= 9 && text.bytes().all(|b| b.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

/// Digits with at most one point, as a non-negative number: `23`, `23.5`, `.5`.
fn decimal(text: &str) -> Option<f64> {
    let valid = text.bytes().any(|b| b.is_ascii_digit())
        && text.len() <= 12
        && text.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && text.bytes().filter(|&b| b == b'.').count() <= 1;
    valid.then(|| text.parse().ok()).flatten()
}

/// The time of `beat` (from 1) in `bar` (from 1) on the grid's red lines, using the same
/// bar numbering as [`BeatGrid::bar_beat`].
fn bar_beat_time(grid: &BeatGrid, bar: i64, beat: i64) -> Option<f64> {
    if bar < 1 || beat < 1 {
        return None;
    }
    let lines = grid.redlines();
    let mut start = 1_i64;
    for (i, line) in lines.iter().enumerate() {
        let next = lines.get(i + 1).map(|next| {
            let measures = (((next.time - line.time) / line.beat_length / f64::from(line.meter))
                - 0.000001)
                .ceil() as i64;
            start.saturating_add(measures)
        });
        if next.is_none_or(|next| bar < next) {
            let meter = i64::from(line.meter);
            if beat > meter {
                return None;
            }
            let beats = (bar - start) * meter + (beat - 1);
            return Some(line.time + beats as f64 * line.beat_length);
        }
        start = next?;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use hs_core::projection::Redline;

    fn line(time: f64, beat_length: f64, meter: u32) -> Redline {
        Redline {
            time,
            beat_length,
            meter,
        }
    }

    fn parse(text: &str) -> Option<f64> {
        parse_jump_target(text, &BeatGrid::default())
    }

    #[test]
    fn reads_osu_editor_timestamps() {
        assert_eq!(parse("00:11:272"), Some(11_272.0));
        assert_eq!(parse("01:23:456"), Some(83_456.0));
        // A pasted selection keeps its timestamp and drops the rest.
        assert_eq!(parse("00:11:272 (1,2) -"), Some(11_272.0));
        assert_eq!(parse("  01:23:456 (1,2,3) - "), Some(83_456.0));
    }

    #[test]
    fn reads_timecodes() {
        assert_eq!(parse("01:23.456"), Some(83_456.0));
        assert_eq!(parse("1:23"), Some(83_000.0));
        assert_eq!(parse("01:23.5"), Some(83_500.0));
        assert_eq!(parse("0:00"), Some(0.0));
        assert_eq!(parse("12:05.250"), Some(725_250.0));
    }

    #[test]
    fn reads_milliseconds() {
        assert_eq!(parse("11272"), Some(11_272.0));
        assert_eq!(parse("11272ms"), Some(11_272.0));
        assert_eq!(parse("11272.5"), Some(11_272.5));
        assert_eq!(parse(" 0 "), Some(0.0));
        assert_eq!(parse("11272 MS"), Some(11_272.0));
    }

    #[test]
    fn reads_bar_and_beat_on_the_default_grid() {
        // 120 BPM in 4/4: a beat is 500 ms and a bar is 2 s.
        assert_eq!(parse("b1:1"), Some(0.0));
        assert_eq!(parse("b34:2"), Some(66_500.0));
        assert_eq!(parse("bar 34:2"), Some(66_500.0));
        assert_eq!(parse("BAR 34:2"), Some(66_500.0));
        assert_eq!(parse("B2"), Some(2_000.0));
        assert_eq!(parse("b3:4"), Some(5_500.0));
    }

    #[test]
    fn bar_beat_follows_red_lines_and_agrees_with_the_grid() {
        // 4/4 at 120 BPM for 2 bars, then 3/4 at 60 BPM, then 4/4 at 240 BPM.
        let grid = BeatGrid::new(vec![
            line(0.0, 500.0, 4),
            line(4_000.0, 1_000.0, 3),
            line(10_000.0, 250.0, 4),
        ]);
        for (bar, beat) in [(1, 1), (2, 4), (3, 1), (4, 3), (5, 3), (6, 1), (9, 4)] {
            let time = parse_jump_target(&format!("b{bar}:{beat}"), &grid)
                .unwrap_or_else(|| panic!("b{bar}:{beat}"));
            assert_eq!(
                grid.bar_beat(time),
                (bar, beat),
                "b{bar}:{beat} = {time} ms"
            );
        }
        assert_eq!(parse_jump_target("b3:1", &grid), Some(4_000.0));
        assert_eq!(parse_jump_target("b5:1", &grid), Some(10_000.0));
        assert_eq!(parse_jump_target("b7:1", &grid), Some(12_000.0));
        // A 3/4 bar has no fourth beat.
        assert_eq!(parse_jump_target("b4:4", &grid), None);
    }

    #[test]
    fn rejects_what_it_cannot_read() {
        for text in [
            "",
            "   ",
            "abc",
            ":",
            "::",
            "1:2:3",
            "1:75",
            "01:23:45",
            "01:23:4567",
            "1.2.3",
            "-5",
            "-00:05.000",
            "b0:1",
            "b1:0",
            "b",
            "bar",
            "b-1:1",
            "b1:2:3",
            "b1:5",
            "ms",
            "1e5",
            "inf",
            "nan",
            "01:23,456",
            "12345678901234ms",
            "b99999999999:1",
        ] {
            assert_eq!(parse(text), None, "{text:?}");
        }
    }
}
