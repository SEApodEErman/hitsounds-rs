//! Turning MIDI ticks into song time (D-102, design.md §12.10).

use super::{Midi, MidiError};
use crate::projection::Redline;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimingMode {
    /// Ms from the MIDI's own tempo map (the default).
    #[default]
    Absolute,
    /// Quarter notes laid onto the map's red lines from an anchor.
    Map,
}

/// Where map timing pins the MIDI to the map: a bar and beat of the MIDI (1-based) on
/// a map time.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Anchor {
    pub bar: u32,
    pub beat: u32,
    pub ms: f64,
}

impl Default for Anchor {
    fn default() -> Self {
        Self {
            bar: 1,
            beat: 1,
            ms: 0.0,
        }
    }
}

/// The timing settings of an import or a link (§12.12).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Timing {
    pub mode: TimingMode,
    /// Added to every time, in both modes. 0 puts MIDI time 0 on song time 0.
    pub offset_ms: f64,
    /// Used in map mode only.
    #[serde(default)]
    pub anchor: Anchor,
}

/// How close to a whole beat a red line must sit to count as on one (§12.10).
const ON_BEAT: f64 = 0.1;

/// Map timing's beat count at each red line, measured from the anchor.
pub(super) struct BeatMap {
    /// (red line time, beats from the anchor at it, beat length), by time.
    knots: Vec<(f64, f64, f64)>,
    /// Red lines that don't fall on a beat, in ms.
    pub off_beat: Vec<f64>,
}

impl BeatMap {
    /// Counts beats continuously through `lines` from `anchor_ms`. At each red line the
    /// count snaps to the nearest whole beat when within 0.1 beat, since mappers add
    /// red lines on a beat to fix drift; otherwise the fraction stays and the line is
    /// reported (*Claude's call*, §12.10).
    pub fn new(lines: &[Redline], anchor_ms: f64) -> Self {
        let lines: Vec<Redline> = if lines.is_empty() {
            vec![Redline {
                time: 0.0,
                beat_length: 500.0,
                meter: 4,
            }]
        } else {
            lines.to_vec()
        };
        let mut off_beat = Vec::new();
        let settle = |beats: f64, time: f64, off_beat: &mut Vec<f64>| {
            let whole = beats.round();
            if (beats - whole).abs() <= ON_BEAT {
                whole
            } else {
                off_beat.push(time);
                beats
            }
        };
        let a = lines
            .partition_point(|l| l.time <= anchor_ms)
            .saturating_sub(1);
        let mut beats = vec![0.0; lines.len()];
        beats[a] = -(anchor_ms - lines[a].time) / lines[a].beat_length;
        for j in a + 1..lines.len() {
            let from = if j - 1 == a {
                anchor_ms
            } else {
                lines[j - 1].time
            };
            let base = if j - 1 == a { 0.0 } else { beats[j - 1] };
            let raw = base + (lines[j].time - from) / lines[j - 1].beat_length;
            beats[j] = settle(raw, lines[j].time, &mut off_beat);
        }
        for j in (0..a).rev() {
            let raw = beats[j + 1] - (lines[j + 1].time - lines[j].time) / lines[j].beat_length;
            beats[j] = settle(raw, lines[j].time, &mut off_beat);
        }
        off_beat.sort_by(f64::total_cmp);
        Self {
            knots: lines
                .iter()
                .zip(beats)
                .map(|(l, b)| (l.time, b, l.beat_length))
                .collect(),
            off_beat,
        }
    }

    /// The map time `beats` beats from the anchor. Before the first red line its
    /// beat length carries on backwards.
    pub fn time(&self, beats: f64) -> f64 {
        let i = self
            .knots
            .partition_point(|&(_, b, _)| b <= beats)
            .saturating_sub(1);
        let (time, at, length) = self.knots[i];
        time + (beats - at) * length
    }
}

impl Timing {
    /// The song times of `ticks` for this file, before snapping and rounding, and the
    /// red lines map timing found off the beat.
    pub(super) fn converter<'a>(
        &self,
        midi: &'a Midi,
        lines: &[Redline],
    ) -> Result<(impl Fn(u64) -> f64 + 'a, Vec<f64>), MidiError> {
        let offset = self.offset_ms;
        let map = match self.mode {
            TimingMode::Absolute => None,
            TimingMode::Map => {
                let anchor_tick = midi
                    .tick_of(self.anchor.bar.max(1), self.anchor.beat.max(1))
                    .ok_or(MidiError::SmpteMapTiming)?;
                let anchor = midi
                    .quarters(anchor_tick)
                    .ok_or(MidiError::SmpteMapTiming)?;
                Some((BeatMap::new(lines, self.anchor.ms), anchor))
            }
        };
        let off_beat = map
            .as_ref()
            .map(|(m, _)| m.off_beat.clone())
            .unwrap_or_default();
        Ok((
            move |tick: u64| match &map {
                None => midi.ms(tick) + offset,
                Some((beats, anchor)) => {
                    let q = midi.quarters(tick).unwrap_or(0.0);
                    beats.time(q - anchor) + offset
                }
            },
            off_beat,
        ))
    }
}
