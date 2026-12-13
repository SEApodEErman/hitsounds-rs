//! Monophonic pitch and tonality detection (YIN) for recognising keysounds during
//! hitsound import.
//!
//! Pure DSP on [`AudioBuffer`]: distinguishes pitched melodic samples (piano, harp,
//! strings, bells, synths) from percussive hits (kicks, snares, claps, hi-hats, crashes)
//! by measuring waveform periodicity and pitch stability across the sustain body.

use crate::AudioBuffer;

/// Detected musical pitch of a monophonic keysound sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pitch {
    /// Nearest MIDI key (`21..=108`, A0 to C8).
    pub key: u8,
    /// Estimated fundamental frequency in Hz.
    pub hz: f32,
    /// Deviation from 12-TET (A4 = 440 Hz) in cents (`-50.0..=50.0`).
    pub cents: f32,
    /// Periodicity confidence in `0.0..=1.0` (`1.0 - cmndf_min`; higher is purer).
    pub confidence: f32,
    /// Active sound duration (`end - onset`) in milliseconds.
    pub duration_ms: u32,
}

/// Piano key bounds: A0 (27.5 Hz) to C8 (4186.0 Hz).
const MIN_MIDI: i32 = 21;
const MAX_MIDI: i32 = 108;
const MIN_HZ: f64 = 26.5;
const MAX_HZ: f64 = 4300.0;

/// Minimum active sound length (ms) to consider a sample a keysound rather than a click.
const MIN_DURATION_MS: u32 = 60;

/// YIN cumulative mean normalised difference thresholds.
const YIN_FIRST_DIP: f64 = 0.15;
const YIN_MAX_CMNDF: f64 = 0.22;
const YIN_STABLE_CMNDF: f64 = 0.30;

/// Maximum pitch drift (cents) between early and late body windows; rejects downward
/// pitch-sweeping kicks and toms while allowing gentle vibrato.
const MAX_DRIFT_CENTS: f64 = 80.0;
const LOW_NOTE_HZ: f64 = 135.0;
const LOW_DRIFT_CENTS: f64 = 60.0;

/// Extracts a mono analysis signal from `buf`, falling back to the louder single channel
/// if `L + R` cancels out (out-of-phase stereo), and decimates 2× when `sample_rate >=
/// 40 kHz` so YIN runs in sub-millisecond time across the full A0–C8 range.
fn to_analysis_mono(buf: &AudioBuffer) -> (Vec<f32>, f64) {
    let frames = buf.frames();
    let ch = buf.channels.max(1) as usize;
    let mut mono = Vec::with_capacity(frames);
    if ch == 1 {
        mono.extend_from_slice(&buf.samples);
    } else {
        let mut sum_e = 0.0f64;
        let mut l_e = 0.0f64;
        let mut r_e = 0.0f64;
        for f in 0..frames {
            let l = buf.samples[f * ch];
            let r = buf.samples[f * ch + 1];
            let m = 0.5 * (l + r);
            sum_e += f64::from(m) * f64::from(m);
            l_e += f64::from(l) * f64::from(l);
            r_e += f64::from(r) * f64::from(r);
            mono.push(m);
        }
        if sum_e < 0.1 * l_e.max(r_e) {
            let pick = usize::from(r_e > l_e);
            for (f, out) in mono.iter_mut().enumerate() {
                *out = buf.samples[f * ch + pick];
            }
        }
    }
    let mut sr = f64::from(buf.sample_rate.max(1));
    // Box-filter 2× decimation when sample rate >= 40 kHz (e.g. 44.1 / 48 kHz -> ~22 / 24 kHz)
    // halves the YIN lag search while still keeping Nyquist >= 10 kHz (> 2× C8).
    if sr >= 40_000.0 && mono.len() >= 16 {
        let half = mono.len() / 2;
        let mut dec = Vec::with_capacity(half);
        for i in 0..half {
            dec.push(0.5 * (mono[i * 2] + mono[i * 2 + 1]));
        }
        mono = dec;
        sr *= 0.5;
    }
    (mono, sr)
}

/// Runs YIN on `slice` (length `>= window + tau_max`), returning `(hz, cmndf_min)`.
fn yin_window(
    slice: &[f32],
    sr: f64,
    window: usize,
    tau_min: usize,
    tau_max: usize,
) -> Option<(f64, f64)> {
    if slice.len() < window + tau_max || tau_min >= tau_max || window < 16 {
        return None;
    }
    // Check that the window actually carries non-trivial energy.
    let energy: f64 = slice[..window]
        .iter()
        .map(|&s| f64::from(s) * f64::from(s))
        .sum();
    if !energy.is_finite() || energy < 1e-9 {
        return None;
    }

    let mut diff = vec![0.0f64; tau_max + 1];
    let base = &slice[..window];
    for tau in 1..=tau_max {
        let shifted = &slice[tau..tau + window];
        let mut sum = 0.0f64;
        let (ca, ra) = base.as_chunks::<32>();
        let (cb, rb) = shifted.as_chunks::<32>();
        for (a, b) in ca.iter().zip(cb.iter()) {
            let mut acc = 0.0f32;
            for k in 0..32 {
                let d = a[k] - b[k];
                acc += d * d;
            }
            sum += f64::from(acc);
        }
        let mut tail = 0.0f32;
        for (&a, &b) in ra.iter().zip(rb) {
            let d = a - b;
            tail += d * d;
        }
        diff[tau] = sum + f64::from(tail);
    }

    let mut cmndf = vec![1.0f64; tau_max + 1];
    let mut running = 0.0f64;
    for tau in 1..=tau_max {
        running += diff[tau];
        cmndf[tau] = if running > 1e-30 {
            diff[tau] * tau as f64 / running
        } else {
            1.0
        };
    }

    // Standard YIN rule: pick the first local minimum below `YIN_FIRST_DIP` so we don't
    // jump down an octave to `2 * tau`. Fall back to the global minimum in range.
    let mut best_tau = None;
    let mut tau = tau_min;
    while tau <= tau_max {
        if cmndf[tau] < YIN_FIRST_DIP {
            while tau < tau_max && cmndf[tau + 1] < cmndf[tau] {
                tau += 1;
            }
            best_tau = Some(tau);
            break;
        }
        tau += 1;
    }
    let best = best_tau.or_else(|| {
        (tau_min..=tau_max)
            .min_by(|&a, &b| cmndf[a].total_cmp(&cmndf[b]))
            .filter(|&t| cmndf[t] <= YIN_MAX_CMNDF)
    })?;
    let val = cmndf[best];
    if val > YIN_MAX_CMNDF {
        return None;
    }

    // Parabolic interpolation around `best` for sub-sample frequency accuracy.
    let refined = if best > tau_min && best < tau_max {
        let s0 = cmndf[best - 1];
        let s1 = cmndf[best];
        let s2 = cmndf[best + 1];
        let denom = 2.0 * (2.0 * s1 - s2 - s0);
        if denom.abs() > 1e-12 {
            best as f64 + (s2 - s0) / denom
        } else {
            best as f64
        }
    } else {
        best as f64
    };
    if refined <= 0.0 {
        return None;
    }
    Some((sr / refined, val))
}

fn rms(slice: &[f32]) -> f64 {
    if slice.is_empty() {
        return 0.0;
    }
    let e: f64 = slice.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    (e / slice.len() as f64).sqrt()
}

/// Estimates the musical pitch of `buf`, returning `None` if the sample is silent, too
/// short, noisy/aperiodic (snare, clap, hi-hat, crash), or pitch-sweeping (kick/tom).
pub fn detect(buf: &AudioBuffer) -> Option<Pitch> {
    if buf.frames() == 0 || buf.samples.iter().any(|s| !s.is_finite()) {
        return None;
    }
    let (mono, sr) = to_analysis_mono(buf);
    let peak = mono.iter().fold(0.0f32, |m, &s| m.max(s.abs()));
    if !peak.is_finite() || peak < 1e-4 {
        return None;
    }
    let onset = mono
        .iter()
        .position(|&s| s.abs() >= peak * 0.1)
        .unwrap_or(0);
    let end = mono
        .iter()
        .rposition(|&s| s.abs() >= peak * 1e-3)
        .unwrap_or(onset);
    if end <= onset {
        return None;
    }
    let duration_ms = ((end - onset) as f64 * 1000.0 / sr).round() as u32;
    if duration_ms < MIN_DURATION_MS {
        return None;
    }

    let tau_min = (sr / MAX_HZ).floor().max(2.0) as usize;
    let tau_max_ideal = (sr / MIN_HZ).ceil() as usize;
    let window_ideal = (sr * 0.046).round() as usize; // ~46 ms (~1024 samples at 22.05 kHz)

    // Skip the first ~25 ms of percussive hammer/pluck attack when the sound is long enough.
    let skip = (sr * 0.025).round() as usize;
    let body_len = end - onset;
    let start1 = if body_len > skip + window_ideal / 2 + 64 {
        onset + skip
    } else {
        onset
    };
    let avail1 = mono.len().saturating_sub(start1);
    let window = window_ideal.min(avail1 / 2);
    let tau_max = tau_max_ideal.min(avail1.saturating_sub(window));
    if window < 64 || tau_max <= tau_min {
        return None;
    }

    let (hz1, cmndf1) = yin_window(&mono[start1..], sr, window, tau_min, tau_max)?;
    if !(MIN_HZ..=MAX_HZ).contains(&hz1) {
        return None;
    }

    // Check pitch stability on a later sustain window (~45 ms further in) to reject
    // pitch-sweeping kicks/toms and transient-only noise hits.
    let step = (sr * 0.045).round() as usize;
    let start2 = start1 + step;
    let has_late_window = start2 + window + tau_max <= mono.len();
    let rms1 = rms(&mono[start1..start1 + window]);
    let mut final_hz = hz1;
    let mut final_cmndf = cmndf1;

    if has_late_window {
        let rms2 = rms(&mono[start2..start2 + window]);
        if rms2 >= rms1 * 0.12 {
            let (hz2, cmndf2) = yin_window(&mono[start2..], sr, window, tau_min, tau_max)?;
            if cmndf2 > YIN_STABLE_CMNDF {
                return None;
            }
            let drift = (1200.0 * (hz2 / hz1).log2()).abs();
            let max_drift = if hz1 < LOW_NOTE_HZ {
                LOW_DRIFT_CENTS
            } else {
                MAX_DRIFT_CENTS
            };
            if drift > max_drift {
                return None;
            }
            // Weight the cleaner window slightly more (sustain body is cleaner than attack).
            if cmndf2 < cmndf1 {
                final_hz = hz2;
                final_cmndf = cmndf2;
            }
        } else if hz1 < LOW_NOTE_HZ || cmndf1 > YIN_FIRST_DIP {
            // Short low-frequency thump with no sustain (kick drum) or weak periodicity.
            return None;
        }
    } else if hz1 < LOW_NOTE_HZ || cmndf1 > YIN_FIRST_DIP {
        return None;
    }

    let midi_f = 69.0 + 12.0 * (final_hz / 440.0).log2();
    let midi_round = midi_f.round() as i32;
    if !(MIN_MIDI..=MAX_MIDI).contains(&midi_round) {
        return None;
    }
    let cents = ((midi_f - f64::from(midi_round)) * 100.0) as f32;
    Some(Pitch {
        key: midi_round as u8,
        hz: final_hz as f32,
        cents,
        confidence: (1.0 - final_cmndf).clamp(0.0, 1.0) as f32,
        duration_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 44_100;

    fn piano_like(midi: u8, ms: usize) -> AudioBuffer {
        let hz = 440.0 * 2.0f32.powf((f32::from(midi) - 69.0) / 12.0);
        let frames = ms * RATE as usize / 1000;
        let mut samples = Vec::with_capacity(frames * 2);
        let mut seed = 12345u32;
        for i in 0..frames {
            let t = i as f32 / RATE as f32;
            // Short hammer click + decaying harmonic series.
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = ((seed >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0) * (-t * 120.0).exp();
            let env = (-t * 4.5).exp();
            let tone = (std::f32::consts::TAU * hz * t).sin()
                + 0.45 * (std::f32::consts::TAU * 2.0 * hz * t).sin()
                + 0.2 * (std::f32::consts::TAU * 3.0 * hz * t).sin();
            let v = 0.4 * (env * tone + 0.3 * noise);
            samples.extend([v, v]);
        }
        AudioBuffer {
            sample_rate: RATE,
            channels: 2,
            samples,
        }
    }

    fn white_noise_drum(ms: usize) -> AudioBuffer {
        let frames = ms * RATE as usize / 1000;
        let mut samples = Vec::with_capacity(frames * 2);
        let mut seed = 999u32;
        for i in 0..frames {
            let t = i as f32 / RATE as f32;
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let n = (seed >> 8) as f32 / (1 << 24) as f32 * 2.0 - 1.0;
            let v = 0.5 * n * (-t * 10.0).exp();
            samples.extend([v, v]);
        }
        AudioBuffer {
            sample_rate: RATE,
            channels: 2,
            samples,
        }
    }

    fn kick_drum() -> AudioBuffer {
        let frames = 250 * RATE as usize / 1000;
        let mut samples = Vec::with_capacity(frames * 2);
        let mut phase = 0.0f32;
        for i in 0..frames {
            let t = i as f32 / RATE as f32;
            // Classic kick pitch sweep: 150 Hz -> 45 Hz over ~80 ms.
            let hz = 45.0 + 105.0 * (-t * 28.0).exp();
            phase += std::f32::consts::TAU * hz / RATE as f32;
            let v = 0.8 * phase.sin() * (-t * 14.0).exp();
            samples.extend([v, v]);
        }
        AudioBuffer {
            sample_rate: RATE,
            channels: 2,
            samples,
        }
    }

    #[test]
    fn detects_piano_keys_across_octaves() {
        for key in [36u8, 48, 55, 60, 61, 64, 69, 72, 84, 96] {
            let p = detect(&piano_like(key, 450)).unwrap_or_else(|| panic!("missed MIDI {key}"));
            assert_eq!(p.key, key, "MIDI {key} detected as {} ({} Hz)", p.key, p.hz);
            assert!(p.cents.abs() < 15.0, "MIDI {key} cents {}", p.cents);
            assert!(p.confidence > 0.8, "MIDI {key} conf {}", p.confidence);
        }
    }

    #[test]
    fn rejects_noise_drums_and_pitch_sweeping_kicks() {
        assert_eq!(detect(&white_noise_drum(250)), None, "snare/hat noise");
        assert_eq!(detect(&kick_drum()), None, "pitch-sweeping kick");
        assert_eq!(detect(&AudioBuffer::silent(RATE, 2, 4410)), None, "silence");
    }

    #[test]
    #[ignore = "needs a mapset folder in HITSOUNDS_RS_UNMIX_MAPSET"]
    fn a_real_mapset_pitches() {
        let dir = std::path::PathBuf::from(
            std::env::var_os("HITSOUNDS_RS_UNMIX_MAPSET").expect("set the folder"),
        );
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|n| {
                let l = n.to_ascii_lowercase();
                (l.ends_with(".wav") || l.ends_with(".ogg")) && l.contains("-hit")
            })
            .collect();
        names.sort();
        let mut pitched = 0usize;
        let mut by_prefix: std::collections::BTreeMap<String, (usize, usize)> = Default::default();
        for name in &names {
            let prefix: String = name
                .chars()
                .take_while(|c| !c.is_ascii_digit() && *c != '.')
                .collect();
            let buf = crate::decode_file(&dir.join(name)).unwrap();
            let p = detect(&buf);
            let e = by_prefix.entry(prefix).or_default();
            e.1 += 1;
            if let Some(p) = p {
                e.0 += 1;
                pitched += 1;
                if pitched <= 40 {
                    eprintln!(
                        "{name:26} -> MIDI {:3} ({:6.1} Hz, {:+5.1}c, conf {:.2}, {}ms)",
                        p.key, p.hz, p.cents, p.confidence, p.duration_ms
                    );
                }
            }
        }
        eprintln!("Total pitched: {pitched} / {}", names.len());
        for (k, (p, t)) in by_prefix {
            eprintln!("  {k:20}: {p:3} / {t:3} pitched");
        }
    }
}
