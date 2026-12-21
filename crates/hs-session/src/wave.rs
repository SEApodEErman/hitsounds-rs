//! A sample's waveform for the editor (D-203): float peaks that show clipping past
//! ±1.0, worked out once per file so the UI thread never decodes audio (D-48).

use hs_audio::AudioBuffer;

/// How many min/max pairs a sample's waveform holds: enough for a wide inspector.
pub const WAVE_BUCKETS: usize = 512;

/// A sample file's waveform and the facts the Sample section shows beside it.
#[derive(Debug, Clone, PartialEq)]
pub struct SampleWave {
    /// Min/max per bucket across channels, unclamped.
    pub peaks: Vec<(f32, f32)>,
    /// The loudest sample of the file as it is (1.0 = 0 dBFS).
    pub raw_peak: f32,
    /// D-203: the unshaped badges share the waveform's file lifetime.
    pub raw_stats: crate::ProcessStats,
    pub duration_ms: f64,
    pub sample_rate: u32,
}

impl SampleWave {
    pub fn of(buf: &AudioBuffer) -> Self {
        let (_, raw_stats) = hs_audio::fx::process(buf, &hs_audio::fx::FxParams::default());
        Self {
            peaks: hs_audio::peaks::float_peaks(buf, WAVE_BUCKETS),
            raw_peak: raw_stats.pre_clip_peak,
            raw_stats,
            duration_ms: buf.duration_ms(),
            sample_rate: buf.sample_rate,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wave_holds_peaks_and_facts() {
        let buf = AudioBuffer {
            sample_rate: 1000,
            channels: 1,
            samples: vec![0.5, -0.25, 0.75, 0.0],
        };
        let wave = SampleWave::of(&buf);
        assert_eq!(wave.peaks.len(), WAVE_BUCKETS);
        assert_eq!(wave.raw_peak, 0.75);
        assert_eq!(wave.duration_ms, 4.0);
        assert_eq!(wave.sample_rate, 1000);
    }
}
