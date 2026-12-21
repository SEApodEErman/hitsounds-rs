//! Non-destructive shaping of one sample (D-203): trim, anti-click and fade-out,
//! speed, then gain with a hard or soft clip. Pure: buffer in, buffer out, no I/O and
//! no osu! knowledge.

use crate::AudioBuffer;
use crate::resample::{MAX_SAMPLE_RATE, MIN_SAMPLE_RATE, resample};

/// The anti-click fade-in length.
pub const ANTI_CLICK_MS: f64 = 2.0;
/// Where the soft clip starts bending: below it a sample passes untouched.
pub const SOFT_CLIP_KNEE: f32 = 0.75;

/// The shaping to apply, in the exact integer units the project stores (D-203).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FxParams {
    /// Gain in percent (100 = unchanged).
    pub gain_pct: u16,
    pub soft_clip: bool,
    /// Trim start in source ms.
    pub start_ms: u32,
    /// Trim end in source ms; `None` keeps the end.
    pub end_ms: Option<u32>,
    pub fade_out_ms: u32,
    pub anti_click_in: bool,
    /// Speed in percent (100 = unchanged).
    pub speed_pct: u16,
    pub keep_pitch: bool,
}

impl Default for FxParams {
    fn default() -> Self {
        Self {
            gain_pct: 100,
            soft_clip: false,
            start_ms: 0,
            end_ms: None,
            fade_out_ms: 0,
            anti_click_in: false,
            speed_pct: 100,
            keep_pitch: false,
        }
    }
}

/// What processing found, for the editor's clip and ranking-criteria badges.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ProcessStats {
    /// The loudest sample after gain and before clipping (1.0 = 0 dBFS).
    pub pre_clip_peak: f32,
    /// Whether the gain pushed a sample past ±1.0.
    pub clipped: bool,
    /// When the result's impact plays, in ms from its start: the first frame reaching
    /// half of its peak ([`crate::buffer::IMPACT_SHARE`]). The export's late-peak check
    /// uses the same rule, so the editor's badge and the export never disagree (D-12).
    pub peak_ms: f64,
    pub duration_ms: f64,
}

fn frames_of(ms: f64, sample_rate: u32) -> usize {
    if !ms.is_finite() || ms <= 0.0 {
        return 0;
    }
    (ms * f64::from(sample_rate) / 1000.0).round() as usize
}

/// Applies `fx` to `buf` (D-203): trim in source time, anti-click and fade-out,
/// speed, then gain and clip. Never panics, on an empty buffer or a reversed trim
/// included: those give an empty result.
pub fn process(buf: &AudioBuffer, fx: &FxParams) -> (AudioBuffer, ProcessStats) {
    let channels = buf.channels.max(1) as usize;
    let rate = buf.sample_rate.max(1);
    let frames = buf.frames();

    // 1. Trim, in source coordinates so speed never moves the handles.
    let start = frames_of(f64::from(fx.start_ms), rate).min(frames);
    let end = fx
        .end_ms
        .map_or(frames, |e| frames_of(f64::from(e), rate))
        .clamp(start, frames);
    let mut out = AudioBuffer {
        sample_rate: buf.sample_rate,
        channels: buf.channels,
        samples: buf.samples[start * channels..end * channels].to_vec(),
    };

    // 2. Anti-click and fade-out.
    let len = out.frames();
    if fx.anti_click_in {
        let ramp = frames_of(ANTI_CLICK_MS, rate).min(len);
        for i in 0..ramp {
            let w = i as f32 / ramp as f32;
            for s in &mut out.samples[i * channels..(i + 1) * channels] {
                *s *= w;
            }
        }
    }
    let fade = frames_of(f64::from(fx.fade_out_ms), rate).min(len);
    for k in 0..fade {
        // A raised cosine reaching silence on the last frame.
        let w = 0.5 * (1.0 + (std::f32::consts::PI * (k + 1) as f32 / fade as f32).cos());
        let i = len - fade + k;
        for s in &mut out.samples[i * channels..(i + 1) * channels] {
            *s *= w;
        }
    }

    // 3. Speed.
    if fx.speed_pct != 100 && fx.speed_pct > 0 && out.frames() > 0 {
        let speed = f64::from(fx.speed_pct) / 100.0;
        out = if fx.keep_pitch {
            crate::stretch::stretch_one_shot(&out, speed)
        } else {
            varispeed(&out, speed)
        };
    }

    // 4. Gain and clip.
    let gain = f32::from(fx.gain_pct) / 100.0;
    let mut pre_clip_peak = 0.0f32;
    for s in &mut out.samples {
        let v = if s.is_finite() { *s * gain } else { 0.0 };
        pre_clip_peak = pre_clip_peak.max(v.abs());
        *s = if fx.soft_clip {
            soft_clip(v)
        } else {
            v.clamp(-1.0, 1.0)
        };
    }

    // 5. Where the impact lands, and the length.
    let peak_ms = out.impact_frame() as f64 * 1000.0 / f64::from(rate);
    let stats = ProcessStats {
        pre_clip_peak,
        clipped: pre_clip_peak > 1.0,
        peak_ms,
        duration_ms: out.duration_ms(),
    };
    (out, stats)
}

/// Linear below [`SOFT_CLIP_KNEE`], then a `tanh` curve that approaches ±1.0
/// (D-203).
pub fn soft_clip(s: f32) -> f32 {
    let a = s.abs();
    if a <= SOFT_CLIP_KNEE {
        return s;
    }
    let room = 1.0 - SOFT_CLIP_KNEE;
    s.signum() * (SOFT_CLIP_KNEE + room * ((a - SOFT_CLIP_KNEE) / room).tanh())
}

/// Plays `buf` `speed` times as fast, pitch and all: a resample from a rate `speed`
/// times the real one, stamped back with the real rate. Rates the FFT resampler
/// refuses fall back to cubic interpolation.
pub fn varispeed(buf: &AudioBuffer, speed: f64) -> AudioBuffer {
    if !speed.is_finite() || speed <= 0.0 || (speed - 1.0).abs() < 1e-9 || buf.frames() == 0 {
        return buf.clone();
    }
    let from = (f64::from(buf.sample_rate) * speed).round();
    if from >= f64::from(MIN_SAMPLE_RATE)
        && from <= f64::from(MAX_SAMPLE_RATE)
        && let Ok(out) = resample(
            &AudioBuffer {
                sample_rate: from as u32,
                ..buf.clone()
            },
            buf.sample_rate,
        )
    {
        return out;
    }
    cubic_speed(buf, speed)
}

/// Varispeed by cubic (Catmull-Rom) interpolation.
fn cubic_speed(buf: &AudioBuffer, speed: f64) -> AudioBuffer {
    let channels = buf.channels.max(1) as usize;
    let frames = buf.frames();
    let out_frames = ((frames as f64 / speed).round() as usize).max(1);
    let at = |i: isize, c: usize| -> f32 {
        let i = i.clamp(0, frames as isize - 1) as usize;
        buf.samples[i * channels + c]
    };
    let mut samples = Vec::with_capacity(out_frames * channels);
    for o in 0..out_frames {
        let pos = o as f64 * speed;
        let i = pos.floor() as isize;
        let t = (pos - pos.floor()) as f32;
        for c in 0..channels {
            let (p0, p1, p2, p3) = (at(i - 1, c), at(i, c), at(i + 1, c), at(i + 2, c));
            let v = p1
                + 0.5
                    * t
                    * (p2 - p0
                        + t * (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3
                            + t * (3.0 * (p1 - p2) + p3 - p0)));
            samples.push(v);
        }
    }
    AudioBuffer {
        sample_rate: buf.sample_rate,
        channels: buf.channels,
        samples,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(freq: f32, ms: u32, amp: f32) -> AudioBuffer {
        let rate = 44_100;
        let frames = (ms as usize * rate as usize) / 1000;
        AudioBuffer {
            sample_rate: rate,
            channels: 1,
            samples: (0..frames)
                .map(|i| amp * (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin())
                .collect(),
        }
    }

    /// Zero crossings per second, rising only: a rough frequency.
    fn frequency(buf: &AudioBuffer) -> f64 {
        let rises = buf
            .samples
            .windows(2)
            .filter(|w| w[0] < 0.0 && w[1] >= 0.0)
            .count();
        rises as f64 * 1000.0 / buf.duration_ms()
    }

    #[test]
    fn the_default_changes_nothing() {
        let buf = sine(440.0, 100, 0.5);
        let (out, stats) = process(&buf, &FxParams::default());
        assert_eq!(out, buf);
        assert!(!stats.clipped);
        assert!((stats.pre_clip_peak - 0.5).abs() < 1e-3);
        assert!((stats.duration_ms - 100.0).abs() < 0.1);
    }

    #[test]
    fn trim_cuts_in_source_time_and_survives_bad_ranges() {
        let buf = sine(440.0, 100, 0.5);
        let fx = FxParams {
            start_ms: 20,
            end_ms: Some(70),
            ..FxParams::default()
        };
        let (out, stats) = process(&buf, &fx);
        assert!((stats.duration_ms - 50.0).abs() < 0.1);
        let skip = 20 * 441 / 10;
        assert_eq!(out.samples[..10], buf.samples[skip..skip + 10]);
        for fx in [
            FxParams {
                start_ms: 80,
                end_ms: Some(10),
                ..FxParams::default()
            },
            FxParams {
                start_ms: 5_000,
                ..FxParams::default()
            },
        ] {
            let (out, stats) = process(&buf, &fx);
            assert_eq!(out.frames(), 0);
            assert_eq!((stats.duration_ms, stats.peak_ms), (0.0, 0.0));
        }
        let empty = AudioBuffer::silent(44_100, 2, 0);
        let all = FxParams {
            gain_pct: 400,
            fade_out_ms: 50,
            anti_click_in: true,
            speed_pct: 250,
            keep_pitch: true,
            ..FxParams::default()
        };
        assert_eq!(process(&empty, &all).0.frames(), 0);
        let tiny = AudioBuffer {
            sample_rate: 44_100,
            channels: 2,
            samples: vec![0.5, -0.5],
        };
        let (out, _) = process(&tiny, &all);
        assert!(out.samples.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        let (out, _) = process(
            &tiny,
            &FxParams {
                keep_pitch: false,
                ..all
            },
        );
        assert!(out.samples.iter().all(|s| s.is_finite()));
    }

    #[test]
    fn anti_click_and_fade_out_ramp_the_ends() {
        let buf = AudioBuffer {
            sample_rate: 1000,
            channels: 1,
            samples: vec![1.0; 100],
        };
        let fx = FxParams {
            anti_click_in: true,
            fade_out_ms: 10,
            ..FxParams::default()
        };
        let (out, _) = process(&buf, &fx);
        assert_eq!(out.samples[0], 0.0, "starts from silence");
        assert_eq!(out.samples[1], 0.5);
        assert_eq!(out.samples[2], 1.0, "2 ms ramp only");
        assert_eq!(out.samples[89], 1.0);
        assert!(out.samples[90] < 1.0 && out.samples[90] > 0.9);
        assert!(out.samples[95] < 0.6);
        assert!(out.samples[99].abs() < 1e-6, "ends in silence");
        assert!(out.samples[90..].windows(2).all(|w| w[1] <= w[0]));
        // A fade longer than the sample fades all of it.
        let (out, _) = process(
            &buf,
            &FxParams {
                fade_out_ms: 10_000,
                ..FxParams::default()
            },
        );
        assert!(out.samples[0] < 1.0 && out.samples[99].abs() < 1e-6);
    }

    #[test]
    fn varispeed_changes_duration_and_pitch_together() {
        let buf = sine(441.0, 400, 0.5);
        for (pct, want) in [(200u16, 200.0), (50, 800.0), (125, 320.0), (101, 396.0)] {
            let (out, stats) = process(
                &buf,
                &FxParams {
                    speed_pct: pct,
                    ..FxParams::default()
                },
            );
            assert_eq!(out.sample_rate, 44_100, "the real rate is stamped back");
            assert!((stats.duration_ms - want).abs() < 2.0, "{pct}: {stats:?}");
            let f = frequency(&out);
            let expect = 441.0 * f64::from(pct) / 100.0;
            assert!((f - expect).abs() / expect < 0.03, "{pct}: {f} Hz");
        }
        // A rate the FFT resampler refuses falls back to interpolation.
        let odd = AudioBuffer {
            sample_rate: 200_000,
            ..sine(441.0, 200, 0.5)
        };
        assert!(
            resample(
                &AudioBuffer {
                    sample_rate: 500_000,
                    ..odd.clone()
                },
                200_000
            )
            .is_err()
        );
        let out = varispeed(&odd, 2.5);
        assert_eq!(out.sample_rate, 200_000);
        assert!((out.duration_ms() - odd.duration_ms() / 2.5).abs() < 1.0);
        let f = frequency(&out) / frequency(&odd);
        assert!((f - 2.5).abs() < 0.1, "{f}");
    }

    #[test]
    fn keep_pitch_changes_duration_and_keeps_the_attack() {
        let mut buf = sine(441.0, 300, 0.4);
        // A click-like attack in the first 5 ms.
        for (i, s) in buf.samples.iter_mut().take(220).enumerate() {
            *s = if i % 2 == 0 { 0.9 } else { -0.9 };
        }
        let (out, stats) = process(
            &buf,
            &FxParams {
                speed_pct: 200,
                keep_pitch: true,
                ..FxParams::default()
            },
        );
        let attack = (12.0 * 44.1) as usize;
        assert_eq!(
            out.samples[..attack],
            buf.samples[..attack],
            "attack untouched"
        );
        let tail_ms = 300.0 - 12.0;
        assert!(
            (stats.duration_ms - (12.0 + tail_ms / 2.0)).abs() < 2.0,
            "{stats:?}"
        );
        let tail = AudioBuffer {
            samples: out.samples[attack + 400..].to_vec(),
            ..out.clone()
        };
        let f = frequency(&tail);
        assert!((f - 441.0).abs() < 25.0, "pitch kept: {f} Hz");
        assert!(stats.peak_ms < 5.0, "the peak stays early");
    }

    #[test]
    fn the_peak_time_is_the_first_frame_at_half_the_peak() {
        // An early 60 % transient at 1 ms is the impact, not the 100 % peak at 8 ms
        // (the export's late-peak rule, D-12).
        let mut buf = AudioBuffer::silent(1000, 1, 30);
        buf.samples[1] = 0.6;
        buf.samples[8] = 1.0;
        let (_, stats) = process(&buf, &FxParams::default());
        assert_eq!(stats.peak_ms, 1.0);
    }

    #[test]
    fn hard_and_soft_clipping() {
        let buf = AudioBuffer {
            sample_rate: 1000,
            channels: 1,
            samples: vec![0.1, -0.3, 0.5, -0.7, 0.2],
        };
        let boost = FxParams {
            gain_pct: 200,
            ..FxParams::default()
        };
        let (hard, stats) = process(&buf, &boost);
        assert_eq!(hard.samples, vec![0.2, -0.6, 1.0, -1.0, 0.4]);
        assert!(stats.clipped);
        assert!((stats.pre_clip_peak - 1.4).abs() < 1e-6);
        assert_eq!(stats.peak_ms, 1.0, "the first frame at half the peak");
        let (soft, stats) = process(
            &buf,
            &FxParams {
                soft_clip: true,
                ..boost
            },
        );
        assert!(stats.clipped);
        // Bit for bit below the knee.
        assert_eq!(soft.samples[0], 0.2);
        assert_eq!(soft.samples[1], -0.6);
        assert_eq!(soft.samples[4], 0.4);
        // Above it, bent toward but below ±1.0, keeping order and sign.
        assert!(soft.samples[2] > 0.75 && soft.samples[2] < 1.0);
        assert!(soft.samples[3] < -0.75 && soft.samples[3] > -1.0);
        assert!(soft.samples[3].abs() > soft.samples[2].abs());
        // The curve is continuous at the knee and monotonic.
        assert!((soft_clip(0.7500001) - 0.75).abs() < 1e-5);
        let curve: Vec<f32> = (0..200).map(|i| soft_clip(i as f32 * 0.02)).collect();
        assert!(curve.windows(2).all(|w| w[1] >= w[0]));
        assert!(curve.iter().all(|&v| v <= 1.0));
        // No gain, no clip.
        let (_, stats) = process(&buf, &FxParams::default());
        assert!(!stats.clipped);
    }
}
