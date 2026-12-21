//! Ranking-criteria checks for exported hitsound files (D-12: warn + auto-fix).

use hs_audio::AudioBuffer;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SampleIssue {
    /// RC: every hitsound file must be at least 25 ms long.
    TooShort { ms: f64 },
    /// RC: a clicked hitsound must have no perceivable delay (5 ms or less). `ms` is
    /// how long the sample takes to first reach half of its peak level.
    LatePeak { ms: f64 },
    /// RC: completely silent files must be the standard 44-byte file.
    SilentNotBlank,
    /// osu!stable loads a sample file under 1024 bytes as silence (findings 2).
    TooSmall { bytes: usize },
}

/// What [`auto_fix`] changed.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SampleFix {
    TrimmedLeadingSilence { ms: f64 },
    PaddedTo { ms: f64 },
}

pub const MIN_LENGTH_MS: f64 = 25.0;
/// Smaller sample files play as silence in osu!stable (findings §2).
pub const MIN_AUDIBLE_BYTES: usize = 1024;
pub const MAX_PEAK_DELAY_MS: f64 = 5.0;
// Below this share of the peak (-60 dB) the start of a sample counts as silence, as a
// loaded sample does at both ends (D-180).
use hs_audio::buffer::SILENCE_SHARE;

fn frames_to_ms(buf: &AudioBuffer, frames: usize) -> f64 {
    frames as f64 * 1000.0 / f64::from(buf.sample_rate.max(1))
}

/// Time until the signal first reaches half of its peak level
/// ([`hs_audio::buffer::IMPACT_SHARE`], shared with the editor's badge, D-203).
pub fn impact_delay_ms(buf: &AudioBuffer) -> f64 {
    frames_to_ms(buf, buf.impact_frame())
}

/// Continuous looping slider body sounds (`sliderslide`, `sliderwhistle`) skip onset
/// delay checks and leading-silence trimming (D-145). `slidertick` is percussive and
/// keeps all checks.
pub fn is_sustained_stem(stem: &str) -> bool {
    let lower = stem.to_ascii_lowercase();
    lower.contains("-sliderslide") || lower.contains("-sliderwhistle")
}

/// Checks one rendered sample. `is_silent_slot` = intentionally silent (write the blank file).
pub fn check_sample(buf: &AudioBuffer, is_silent_slot: bool) -> Vec<SampleIssue> {
    check_sample_with(buf, is_silent_slot, false)
}

/// Checks one rendered sample, optionally skipping the onset delay check for sustained
/// looping slider sounds (`sliderslide` / `sliderwhistle`, D-145).
pub fn check_sample_with(
    buf: &AudioBuffer,
    is_silent_slot: bool,
    sustained: bool,
) -> Vec<SampleIssue> {
    let mut issues = Vec::new();
    if buf.peak() == 0.0 {
        if !is_silent_slot {
            issues.push(SampleIssue::SilentNotBlank);
        }
        return issues;
    }
    let ms = buf.duration_ms();
    if ms < MIN_LENGTH_MS {
        issues.push(SampleIssue::TooShort { ms });
    }
    if !sustained {
        let delay = impact_delay_ms(buf);
        if delay > MAX_PEAK_DELAY_MS {
            issues.push(SampleIssue::LatePeak { ms: delay });
        }
    }
    issues
}

/// Applies the fixes that cannot change how a sample sounds: cut silence in front of
/// a late impact, and pad a short file with silence up to 25 ms.
pub fn auto_fix(buf: &mut AudioBuffer) -> Vec<SampleFix> {
    auto_fix_with(buf, false)
}

/// [`auto_fix`], optionally preserving leading frames on sustained looping slider sounds
/// (`sliderslide` / `sliderwhistle`, D-145).
pub fn auto_fix_with(buf: &mut AudioBuffer, sustained: bool) -> Vec<SampleFix> {
    let mut fixes = Vec::new();
    let peak = buf.peak();
    if peak == 0.0 {
        return fixes;
    }
    if !sustained
        && impact_delay_ms(buf) > MAX_PEAK_DELAY_MS
        && let Some(lead) = buf.first_frame_above(peak * SILENCE_SHARE)
        && lead > 0
    {
        fixes.push(SampleFix::TrimmedLeadingSilence {
            ms: frames_to_ms(buf, lead),
        });
        buf.trim_start(lead);
    }
    if buf.duration_ms() < MIN_LENGTH_MS {
        let frames = (MIN_LENGTH_MS * f64::from(buf.sample_rate) / 1000.0).ceil() as usize;
        buf.pad_to(frames);
        fixes.push(SampleFix::PaddedTo {
            ms: buf.duration_ms(),
        });
    }
    fixes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shaping_badge_uses_the_late_peak_rule() {
        // D-203: a 60 % transient at 1 ms before the 100 % peak at 8 ms is heard at
        // 1 ms. The editor's badge and the export's LatePeak check must agree.
        let mut b = AudioBuffer::silent(44_100, 1, 44_100 * 30 / 1000);
        b.samples[44] = 0.6;
        b.samples[353] = 1.0;
        let (out, stats) = hs_audio::fx::process(&b, &hs_audio::fx::FxParams::default());
        assert_eq!(stats.peak_ms, impact_delay_ms(&out));
        assert!(stats.peak_ms < MAX_PEAK_DELAY_MS, "{stats:?}");
        assert!(
            !check_sample(&out, false)
                .iter()
                .any(|i| matches!(i, SampleIssue::LatePeak { .. }))
        );
    }

    #[test]
    fn flags_short_and_late_samples() {
        let mut b = AudioBuffer::silent(1000, 1, 20);
        b.samples[10] = 1.0;
        let issues = check_sample(&b, false);
        assert!(issues.contains(&SampleIssue::TooShort { ms: 20.0 }));
        assert!(issues.contains(&SampleIssue::LatePeak { ms: 10.0 }));
    }

    #[test]
    fn auto_fix_trims_leading_silence_and_pads() {
        let mut b = AudioBuffer::silent(1000, 1, 20);
        b.samples[10] = 1.0;
        let fixes = auto_fix(&mut b);
        assert_eq!(
            fixes,
            vec![
                SampleFix::TrimmedLeadingSilence { ms: 10.0 },
                SampleFix::PaddedTo { ms: 25.0 }
            ]
        );
        assert_eq!(b.samples[0], 1.0);
        assert!(check_sample(&b, false).is_empty());
    }

    #[test]
    fn slow_attack_without_silence_is_reported_but_not_cut() {
        // Ramps up over 20 ms: late, but there is no silence to remove.
        let mut b = AudioBuffer {
            sample_rate: 1000,
            channels: 1,
            samples: (1..=40).map(|i| (i as f32 / 20.0).min(1.0)).collect(),
        };
        let before = b.clone();
        assert!(auto_fix(&mut b).is_empty());
        assert_eq!(b, before);
        assert!(matches!(
            check_sample(&b, false).as_slice(),
            [SampleIssue::LatePeak { .. }]
        ));
    }

    #[test]
    fn silence_is_only_fine_for_a_silent_slot() {
        let b = AudioBuffer::silent(44_100, 1, 100);
        assert_eq!(check_sample(&b, false), vec![SampleIssue::SilentNotBlank]);
        assert!(check_sample(&b, true).is_empty());
    }

    #[test]
    fn sustained_slider_sounds_skip_late_peak_and_trim_but_still_pad() {
        assert!(is_sustained_stem("soft-sliderslide2"));
        assert!(is_sustained_stem("normal-sliderwhistle10"));
        assert!(!is_sustained_stem("soft-slidertick2"));
        assert!(!is_sustained_stem("soft-hitwhistle2"));

        // Slow swell (peak at 20 ms) and short (15 ms): sustained skips LatePeak and trim,
        // still flags TooShort and pads to 25 ms.
        let mut slide = AudioBuffer::silent(1000, 1, 15);
        slide.samples[10] = 1.0;
        assert_eq!(
            check_sample_with(&slide, false, true),
            vec![SampleIssue::TooShort { ms: 15.0 }]
        );
        let fixes = auto_fix_with(&mut slide, true);
        assert_eq!(fixes, vec![SampleFix::PaddedTo { ms: 25.0 }]);
        assert_eq!(
            slide.samples[0], 0.0,
            "leading frames preserved for loop alignment"
        );
        assert!(check_sample_with(&slide, false, true).is_empty());

        // Same buffer as a percussive slidertick still warns and trims.
        let mut tick = AudioBuffer::silent(1000, 1, 15);
        tick.samples[10] = 1.0;
        assert!(
            check_sample_with(&tick, false, false).contains(&SampleIssue::LatePeak { ms: 10.0 })
        );
        let tick_fixes = auto_fix_with(&mut tick, false);
        assert!(tick_fixes.contains(&SampleFix::TrimmedLeadingSilence { ms: 10.0 }));
    }
}
