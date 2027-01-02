// SPDX-License-Identifier: MIT
// Copyright (c) 2026 hitsounds-rs contributors
// Parts ported from Mapping Tools, copyright (c) 2019-2026 OliBomby and contributors
// https://github.com/SEApodEErman/hitsounds-rs

//! Offline mixing of samples into one file (merged hitsounds, slidertick renders).
//!
//! [`soft_limit`] is ported from Mapping Tools
//! (`Mapping_Tools.Core/Audio/Effects/SoftLimiterEffect.cs`); see THIRD_PARTY_NOTICES.md.

use crate::AudioBuffer;

#[derive(Debug, thiserror::Error)]
pub enum MixError {
    /// Inputs must be converted to a common rate and layout first (`resample::conform`).
    #[error("inputs have different sample rates or channel counts")]
    FormatMismatch,
}

/// Sums `inputs` (each with linear gain) starting at frame 0. Output length is the
/// longest input. The sum is kept unclipped in float, as in Mapping Tools'
/// `NaudioAudioClipMixer` (D-219): 32-bit float WAV writes it as is, while 16-bit WAV
/// and Ogg Vorbis run [`soft_limit`] first so a single hot transient never turns down
/// the rest of the sample.
pub fn mix(inputs: &[(&AudioBuffer, f32)]) -> Result<AudioBuffer, MixError> {
    let Some((first, _)) = inputs.first() else {
        return Ok(AudioBuffer::silent(44_100, 2, 0));
    };
    if inputs
        .iter()
        .any(|(b, _)| b.sample_rate != first.sample_rate || b.channels != first.channels)
    {
        return Err(MixError::FormatMismatch);
    }
    let len = inputs
        .iter()
        .map(|(b, _)| b.samples.len())
        .max()
        .unwrap_or(0);
    let mut out = AudioBuffer {
        sample_rate: first.sample_rate,
        channels: first.channels,
        samples: vec![0.0; len],
    };
    for (buf, gain) in inputs {
        if !gain.is_finite() {
            continue;
        }
        for (o, s) in out.samples.iter_mut().zip(&buf.samples) {
            if s.is_finite() {
                *o += s * gain;
            }
        }
    }
    for s in &mut out.samples {
        if !s.is_finite() {
            *s = 0.0;
        }
    }
    Ok(out)
}

/// Mapping Tools' `SoftLimiterEffect` transfer curve (0 dB boost, -0.1 dBFS ceiling,
/// threshold at -9.1 dBFS), applied in place only when `buf` exceeds full scale (D-219).
///
/// Samples below -9.1 dBFS (~0.35) pass untouched; samples above it bend along a
/// quadratic dB curve up to -0.1 dBFS (~0.9885). Returns `true` if the limiter ran.
pub fn soft_limit(buf: &mut AudioBuffer) -> bool {
    const AMP_DB: f64 = 8.6562;
    const BASELINE_THRESHOLD_DB: f64 = -9.0;
    const BRICKWALL_DB: f64 = -0.1;
    const A: f64 = 1.017;
    const B: f64 = -0.025;
    // The quadratic `A * over + B * over^2` peaks at `A / (-2 * B)` (~20.34 dB over
    // threshold, well past the -0.1 dBFS ceiling). Clamping `over` there matches
    // Mapping Tools up to ~+18.6 dBFS while keeping extreme sums on the ceiling.
    const VERTEX_OVER: f64 = A / (-2.0 * B);

    let peak = buf.peak();
    if !peak.is_finite() || peak <= 1.0 {
        return false;
    }
    let threshold = BASELINE_THRESHOLD_DB + BRICKWALL_DB;
    for s in &mut buf.samples {
        if !s.is_finite() {
            *s = 0.0;
            continue;
        }
        let abs = f64::from(s.abs());
        if abs == 0.0 {
            continue;
        }
        let mut db = AMP_DB * abs.ln();
        if db > threshold {
            let over = (db - threshold).min(VERTEX_OVER);
            let bent = A * over + B * over * over;
            db = (threshold + bent).min(BRICKWALL_DB);
        }
        *s = ((db / AMP_DB).exp() * f64::from(s.signum())) as f32;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixes_with_gain_and_extends_to_longest() {
        let a = AudioBuffer {
            sample_rate: 44_100,
            channels: 1,
            samples: vec![0.5, 0.5],
        };
        let b = AudioBuffer {
            sample_rate: 44_100,
            channels: 1,
            samples: vec![0.25, 0.25, 0.25],
        };
        let m = mix(&[(&a, 1.0), (&b, 0.5)]).unwrap();
        assert_eq!(m.samples, vec![0.625, 0.625, 0.125]);
    }

    #[test]
    fn mix_leaves_peaks_above_full_scale_unnormalized() {
        let a = AudioBuffer {
            sample_rate: 44_100,
            channels: 1,
            samples: vec![0.75, 0.25],
        };
        let m = mix(&[(&a, 1.0), (&a, 1.0)]).unwrap();
        assert_eq!(m.samples, vec![1.5, 0.5]);
    }

    #[test]
    fn soft_limit_skips_non_clipping_and_preserves_quiet_body() {
        let mut quiet = AudioBuffer {
            sample_rate: 44_100,
            channels: 1,
            samples: vec![0.9, -0.5, 0.2],
        };
        let before = quiet.clone();
        assert!(!soft_limit(&mut quiet));
        assert_eq!(quiet, before);

        // Two loud hits whose transient sums to 2.0, followed by a quiet body at 0.2
        // (below -9.1 dBFS) and a mid-level body at 0.5 (-6 dBFS).
        let mut hot = AudioBuffer {
            sample_rate: 44_100,
            channels: 1,
            samples: vec![2.0, -2.0, 0.5, 0.2, 20.0, 0.0],
        };
        assert!(soft_limit(&mut hot));
        let ceiling = (-0.1_f64 / 8.6562).exp() as f32;
        assert!(
            (hot.samples[0] - ceiling).abs() < 1e-5,
            "{}",
            hot.samples[0]
        );
        assert!(
            (hot.samples[1] + ceiling).abs() < 1e-5,
            "{}",
            hot.samples[1]
        );
        // Mid-level body loses only ~0.19 dB instead of -6 dB.
        assert!(
            hot.samples[2] > 0.48 && hot.samples[2] < 0.5,
            "{}",
            hot.samples[2]
        );
        // Quiet body below -9.1 dBFS (~0.35) is untouched.
        assert!((hot.samples[3] - 0.2).abs() < 1e-6, "{}", hot.samples[3]);
        // Extreme sum stays on the -0.1 dBFS ceiling rather than folding back down.
        assert!(
            (hot.samples[4] - ceiling).abs() < 1e-5,
            "{}",
            hot.samples[4]
        );
        assert_eq!(hot.samples[5], 0.0);
    }
}
