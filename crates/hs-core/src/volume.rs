// SPDX-License-Identifier: MIT
// Copyright (c) 2026 hitsounds-rs contributors
// https://github.com/SEApodEErman/hitsounds-rs

//! Master volume envelope (D-44). It scales the greenline volume of every hit, so a
//! volume change or ramp never creates extra sample files: the mix inside each custom
//! sample is untouched, only the greenline that plays it changes.

use crate::Ms;
use osu_format::timing::HITSOUND_LOOKAHEAD_MS;
use serde::{Deserialize, Serialize};

/// osu! clamps greenline volume to 5..=100 (the editor won't go below 5).
pub const MIN_VOLUME: u32 = 5;
pub const MAX_VOLUME: u32 = 100;

/// How the envelope gets from one point to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Curve {
    /// Interpolate linearly to the next point (a ramp).
    #[default]
    Linear,
    /// Hold this point's volume until the next point.
    Step,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VolumePoint {
    pub time: Ms,
    /// Percent, 5..=100.
    pub volume: u32,
    /// The segment from this point to the next one.
    #[serde(default)]
    pub curve: Curve,
}

/// Points in time order. Empty means 100 % everywhere (no effect).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct VolumeEnvelope {
    pub points: Vec<VolumePoint>,
}

impl VolumeEnvelope {
    /// Sorts by time, keeps the last point given for a time, and clamps volumes.
    pub fn new(mut points: Vec<VolumePoint>) -> Self {
        for p in &mut points {
            p.volume = p.volume.clamp(MIN_VOLUME, MAX_VOLUME);
        }
        // Stable sort keeps input order within a time; keep the last of each run.
        points.sort_by_key(|p| p.time);
        let mut out: Vec<VolumePoint> = Vec::with_capacity(points.len());
        for p in points {
            match out.last_mut() {
                Some(last) if last.time == p.time => *last = p,
                _ => out.push(p),
            }
        }
        Self { points: out }
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// Envelope value in percent at `time`. Before the first point the first value
    /// holds, after the last point the last value holds.
    pub fn at(&self, time: f64) -> f64 {
        let points = &self.points;
        let Some(first) = points.first() else {
            return f64::from(MAX_VOLUME);
        };
        let next = points.partition_point(|p| f64::from(p.time) <= time);
        if next == 0 {
            return f64::from(first.volume);
        }
        let a = points[next - 1];
        let Some(b) = points.get(next) else {
            return f64::from(a.volume);
        };
        match a.curve {
            Curve::Step => f64::from(a.volume),
            Curve::Linear => {
                let span = f64::from(b.time) - f64::from(a.time);
                if span <= 0.0 {
                    return f64::from(a.volume);
                }
                let k = (time - f64::from(a.time)) / span;
                f64::from(a.volume) + (f64::from(b.volume) - f64::from(a.volume)) * k
            }
        }
    }

    /// Scales a greenline volume by the envelope read at `at` ms, staying in 5..=100.
    pub fn scale(&self, volume: u32, at: f64) -> u32 {
        if self.is_empty() {
            return volume.clamp(MIN_VOLUME, MAX_VOLUME);
        }
        let scaled = f64::from(volume) * self.at(at) / 100.0;
        (scaled.round() as u32).clamp(MIN_VOLUME, MAX_VOLUME)
    }

    /// Scales the greenline volume of a hit at `time`. The envelope is read at
    /// `time + 5 ms`, where stable reads the hit's greenline (findings §1), so a point up
    /// to 5 ms after an object sets its volume, as a greenline there would (D-171).
    pub fn scale_hit(&self, volume: u32, time: Ms) -> u32 {
        self.scale(volume, f64::from(time) + HITSOUND_LOOKAHEAD_MS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pt(time: Ms, volume: u32, curve: Curve) -> VolumePoint {
        VolumePoint {
            time,
            volume,
            curve,
        }
    }

    #[test]
    fn empty_envelope_changes_nothing() {
        let e = VolumeEnvelope::default();
        assert_eq!(e.at(1234.0), 100.0);
        assert_eq!(e.scale(73, 1234.0), 73);
    }

    #[test]
    fn ramps_interpolate_and_steps_hold() {
        let e = VolumeEnvelope::new(vec![
            pt(1000, 100, Curve::Linear),
            pt(2000, 60, Curve::Step),
            pt(3000, 80, Curve::Linear),
        ]);
        assert_eq!(e.at(0.0), 100.0, "first value holds before the first point");
        assert_eq!(e.at(1500.0), 80.0, "halfway down the ramp");
        assert_eq!(e.at(2000.0), 60.0);
        assert_eq!(e.at(2999.0), 60.0, "step holds until the next point");
        assert_eq!(e.at(3000.0), 80.0);
        assert_eq!(e.at(9000.0), 80.0, "last value holds after the last point");
    }

    #[test]
    fn scale_multiplies_and_clamps() {
        let e = VolumeEnvelope::new(vec![pt(0, 50, Curve::Step)]);
        assert_eq!(e.scale(80, 100.0), 40);
        assert_eq!(e.scale(8, 100.0), MIN_VOLUME, "never below osu!'s 5 %");
    }

    #[test]
    fn a_hit_hears_a_point_up_to_5_ms_after_it() {
        // Read like a greenline, at hit + 5 ms (D-171).
        let e = VolumeEnvelope::new(vec![pt(0, 40, Curve::Step), pt(4407, 70, Curve::Step)]);
        assert_eq!(e.scale_hit(100, 4401), 40);
        assert_eq!(e.scale_hit(100, 4402), 70, "4402 + 5 reaches the point");
        assert_eq!(e.scale_hit(100, 4406), 70);
    }

    #[test]
    fn new_sorts_dedupes_and_clamps() {
        let e = VolumeEnvelope::new(vec![
            pt(2000, 300, Curve::Linear),
            pt(1000, 0, Curve::Linear),
            pt(2000, 70, Curve::Step),
        ]);
        assert_eq!(
            e.points,
            vec![
                pt(1000, MIN_VOLUME, Curve::Linear),
                pt(2000, 70, Curve::Step)
            ]
        );
    }

    #[test]
    fn serialises_as_a_plain_list() {
        let e = VolumeEnvelope::new(vec![pt(1000, 60, Curve::Step)]);
        let json = serde_json::to_string(&e).unwrap();
        assert_eq!(json, r#"[{"time":1000,"volume":60,"curve":"step"}]"#);
        assert_eq!(serde_json::from_str::<VolumeEnvelope>(&json).unwrap(), e);
    }
}
