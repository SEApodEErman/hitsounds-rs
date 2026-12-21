//! Non-destructive per-sample shaping (D-203): gain past 100 %, clipping, trim, fades
//! and speed, kept on the channel and baked into the rendered sample file. Channel
//! volume stays 0–100 %; anything louder lives here.

use serde::{Deserialize, Serialize};

/// Bounds and steps of the shaping parameters (D-203).
pub const GAIN_RANGE: std::ops::RangeInclusive<f32> = 0.10..=4.00;
pub const SPEED_RANGE: std::ops::RangeInclusive<f32> = 0.25..=4.00;
/// The longest trim or fade, in ms. One-shot samples are far shorter; this only keeps
/// a hand-edited file from asking for absurd lengths.
pub const MAX_MS: u32 = 600_000;

/// How a sample channel's file is shaped before it is mixed (D-203). The default
/// changes nothing.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SampleFx {
    /// Linear gain, `0.10..=4.00` in 1 % steps.
    pub gain: f32,
    /// Soft clip above 0.75 instead of a hard clip at ±1.0.
    pub soft_clip: bool,
    /// Trim start in source ms.
    pub start_ms: u32,
    /// Trim end in source ms; `None` keeps the file's end.
    pub end_ms: Option<u32>,
    /// Fade-out length in ms at the end of the trimmed sample.
    pub fade_out_ms: u32,
    /// A 2 ms fade-in against clicks. A full fade-in is left out so the peak stays
    /// early (RC `LatePeak`).
    pub anti_click_in: bool,
    /// Playback speed, `0.25..=4.00` in 1 % steps.
    pub speed: f32,
    /// Keep the pitch when changing speed (attack-preserving stretch).
    pub keep_pitch: bool,
}

impl Default for SampleFx {
    fn default() -> Self {
        Self {
            gain: 1.0,
            soft_clip: false,
            start_ms: 0,
            end_ms: None,
            fade_out_ms: 0,
            anti_click_in: false,
            speed: 1.0,
            keep_pitch: false,
        }
    }
}

/// Snaps a ratio to 1 % steps inside `range`; a non-finite value becomes `1.0`.
fn snap_ratio(value: f32, range: &std::ops::RangeInclusive<f32>) -> f32 {
    if !value.is_finite() {
        return 1.0;
    }
    let clamped = value.clamp(*range.start(), *range.end());
    (clamped * 100.0).round() / 100.0
}

impl SampleFx {
    /// Whether it changes nothing (written out of the project file when so).
    pub fn is_default(&self) -> bool {
        self.normalized() == Self::default()
    }

    /// Clamped into range, snapped to the UI's steps, and with the trim end after its
    /// start (an end at or before the start is dropped).
    pub fn normalized(&self) -> Self {
        let start_ms = self.start_ms.min(MAX_MS);
        let end_ms = self.end_ms.map(|e| e.min(MAX_MS)).filter(|&e| e > start_ms);
        Self {
            gain: snap_ratio(self.gain, &GAIN_RANGE),
            soft_clip: self.soft_clip,
            start_ms,
            end_ms,
            fade_out_ms: self.fade_out_ms.min(MAX_MS),
            anti_click_in: self.anti_click_in,
            speed: snap_ratio(self.speed, &SPEED_RANGE),
            keep_pitch: self.keep_pitch,
        }
    }

    /// The exact identity of the shaping for packing and caching (D-203), `None` when
    /// it changes nothing so the plain file keeps its identity.
    pub fn to_key(&self) -> Option<SampleFxKey> {
        let mut fx = self.normalized();
        let speed_pct = (fx.speed * 100.0).round() as u16;
        // D-203: keep the user's preference, but at unity speed it has no sound.
        fx.keep_pitch &= speed_pct != 100;
        if fx == Self::default() {
            return None;
        }
        Some(SampleFxKey {
            gain_pct: (fx.gain * 100.0).round() as u16,
            soft_clip: fx.soft_clip,
            start_ms: fx.start_ms,
            end_ms: fx.end_ms,
            fade_out_ms: fx.fade_out_ms,
            anti_click_in: fx.anti_click_in,
            speed_pct,
            keep_pitch: fx.keep_pitch,
        })
    }
}

/// [`SampleFx`] in exact integer units, so two channels shaping one file the same way
/// share a sample and two shaping it differently never do (D-203).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SampleFxKey {
    pub gain_pct: u16,
    #[serde(default)]
    pub soft_clip: bool,
    #[serde(default)]
    pub start_ms: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_ms: Option<u32>,
    #[serde(default)]
    pub fade_out_ms: u32,
    #[serde(default)]
    pub anti_click_in: bool,
    pub speed_pct: u16,
    #[serde(default)]
    pub keep_pitch: bool,
}

impl SampleFxKey {
    pub fn gain(&self) -> f32 {
        f32::from(self.gain_pct) / 100.0
    }

    pub fn speed(&self) -> f32 {
        f32::from(self.speed_pct) / 100.0
    }
}

impl From<SampleFxKey> for SampleFx {
    fn from(key: SampleFxKey) -> Self {
        Self {
            gain: key.gain(),
            soft_clip: key.soft_clip,
            start_ms: key.start_ms,
            end_ms: key.end_ms,
            fade_out_ms: key.fade_out_ms,
            anti_click_in: key.anti_click_in,
            speed: key.speed(),
            keep_pitch: key.keep_pitch,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_has_no_key_and_is_default() {
        assert!(SampleFx::default().is_default());
        assert_eq!(SampleFx::default().to_key(), None);
        // A gain a hair off 1.0 snaps back to it.
        let near = SampleFx {
            gain: 1.0004,
            ..SampleFx::default()
        };
        assert_eq!(near.to_key(), None);
    }

    #[test]
    fn keep_pitch_at_unity_does_not_split_file_identity() {
        let mut fx = SampleFx {
            keep_pitch: true,
            ..Default::default()
        };
        assert_eq!(fx.to_key(), None);
        fx.gain = 1.2;
        assert_eq!(
            fx.to_key(),
            SampleFx {
                keep_pitch: false,
                ..fx
            }
            .to_key()
        );
        fx.speed = 1.01;
        assert!(fx.to_key().unwrap().keep_pitch);
    }

    #[test]
    fn normalized_clamps_snaps_and_repairs() {
        let fx = SampleFx {
            gain: f32::NAN,
            speed: 9.0,
            start_ms: 50,
            end_ms: Some(40),
            fade_out_ms: u32::MAX,
            ..SampleFx::default()
        }
        .normalized();
        assert_eq!(fx.gain, 1.0);
        assert_eq!(fx.speed, 4.0);
        assert_eq!(fx.end_ms, None, "an end before the start is dropped");
        assert_eq!(fx.fade_out_ms, MAX_MS);
        let fx = SampleFx {
            gain: 0.001,
            speed: f32::INFINITY,
            ..SampleFx::default()
        }
        .normalized();
        assert_eq!((fx.gain, fx.speed), (0.1, 1.0));
        let fx = SampleFx {
            gain: 1.234,
            speed: 0.756,
            ..SampleFx::default()
        }
        .normalized();
        assert_eq!((fx.gain, fx.speed), (1.23, 0.76));
    }

    #[test]
    fn keys_are_exact_and_round_trip() {
        let fx = SampleFx {
            gain: 2.0,
            soft_clip: true,
            start_ms: 10,
            end_ms: Some(120),
            fade_out_ms: 30,
            anti_click_in: true,
            speed: 1.25,
            keep_pitch: true,
        };
        let key = fx.to_key().unwrap();
        assert_eq!((key.gain_pct, key.speed_pct), (200, 125));
        assert_eq!(SampleFx::from(key), fx);
        let json = serde_json::to_string(&key).unwrap();
        assert_eq!(serde_json::from_str::<SampleFxKey>(&json).unwrap(), key);
    }
}
