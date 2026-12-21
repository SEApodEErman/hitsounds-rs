/// Below this share of its own peak (-60 dB) a frame of a loaded sample counts as
/// silence, which loading trims from both ends (D-180). The export's auto-fix uses the
/// same share for leading silence (D-12).
pub const SILENCE_SHARE: f32 = 0.001;
/// A hit's impact is taken to arrive when its signal first reaches this share of its
/// peak: the export's late-peak check (D-12) and the editor's badge (D-203) share it.
/// Modelled on Mapset Verifier's delay check; the exact share is **unverified**.
pub const IMPACT_SHARE: f32 = 0.5;

/// Interleaved f32 PCM.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioBuffer {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples: Vec<f32>,
}

impl AudioBuffer {
    pub fn silent(sample_rate: u32, channels: u16, frames: usize) -> Self {
        Self {
            sample_rate,
            channels,
            samples: vec![0.0; frames * channels as usize],
        }
    }

    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels.max(1) as usize
    }

    pub fn duration_ms(&self) -> f64 {
        self.frames() as f64 * 1000.0 / f64::from(self.sample_rate.max(1))
    }

    pub fn peak(&self) -> f32 {
        self.samples.iter().fold(0.0, |m, s| m.max(s.abs()))
    }

    /// Frame index of the loudest sample.
    pub fn peak_frame(&self) -> usize {
        let ch = self.channels.max(1) as usize;
        self.samples
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
            .map_or(0, |(i, _)| i / ch)
    }

    /// The loudest channel of frame `i`, as an absolute value.
    pub fn frame_level(&self, i: usize) -> f32 {
        let ch = self.channels.max(1) as usize;
        self.samples[i * ch..(i + 1) * ch]
            .iter()
            .fold(0.0, |m, s| m.max(s.abs()))
    }

    /// The first frame reaching [`IMPACT_SHARE`] of the peak: when the hit is heard
    /// (0 for a silent or empty buffer).
    pub fn impact_frame(&self) -> usize {
        self.first_frame_above(self.peak() * IMPACT_SHARE)
            .unwrap_or(0)
    }

    /// First frame whose level reaches `threshold`, if any.
    pub fn first_frame_above(&self, threshold: f32) -> Option<usize> {
        (0..self.frames()).find(|&i| self.frame_level(i) >= threshold)
    }

    /// Converts between mono and stereo (other layouts keep their first two channels).
    pub fn with_channels(&self, channels: u16) -> AudioBuffer {
        let from = self.channels.max(1) as usize;
        let to = channels.max(1) as usize;
        if from == to {
            return AudioBuffer {
                channels: to as u16,
                ..self.clone()
            };
        }
        let mut samples = Vec::with_capacity(self.frames().saturating_mul(to));
        for frame in self.samples.chunks_exact(from) {
            match (from, to) {
                (1, _) => samples.extend(std::iter::repeat_n(frame[0], to)),
                (_, 1) => samples.push(frame.iter().sum::<f32>() / from as f32),
                _ => samples.extend((0..to).map(|c| frame.get(c).copied().unwrap_or(0.0))),
            }
        }
        AudioBuffer {
            sample_rate: self.sample_rate,
            channels: to as u16,
            samples,
        }
    }

    /// The sound without its leading and trailing silence (D-180), or `None` when there
    /// is none to cut. Silence is any frame quieter than [`SILENCE_SHARE`] of the sound's
    /// own peak (-60 dB under it), so only what can't be heard goes. A sound that is
    /// silent throughout is left as it is.
    pub fn without_silence(&self) -> Option<AudioBuffer> {
        let (first, tail) = self.silent_ends()?;
        let last = self.frames() - tail - 1;
        let ch = self.channels.max(1) as usize;
        Some(AudioBuffer {
            sample_rate: self.sample_rate,
            channels: self.channels,
            samples: self.samples[first * ch..(last + 1) * ch].to_vec(),
        })
    }

    /// How many frames of silence the sound starts and ends with (D-180), as
    /// [`AudioBuffer::without_silence`] would cut them; `None` when it would cut nothing.
    pub fn silent_ends(&self) -> Option<(usize, usize)> {
        let peak = self.peak();
        if peak == 0.0 {
            return None;
        }
        let threshold = peak * SILENCE_SHARE;
        let first = self.first_frame_above(threshold)?;
        let last = (0..self.frames())
            .rev()
            .find(|&i| self.frame_level(i) >= threshold)?;
        if first == 0 && last + 1 == self.frames() {
            return None;
        }
        Some((first, self.frames() - last - 1))
    }

    /// Drops the first `frames` frames.
    pub fn trim_start(&mut self, frames: usize) {
        let n = frames
            .saturating_mul(self.channels.max(1) as usize)
            .min(self.samples.len());
        self.samples.drain(..n);
    }

    /// The first `keep_ms` of the sound, then a linear fade to silence over `fade_ms`,
    /// as a key released at `keep_ms` (D-107). A sound already shorter than `keep_ms`
    /// is returned whole and unfaded: a cut never lengthens or changes it.
    pub fn cut(&self, keep_ms: u32, fade_ms: u32) -> AudioBuffer {
        let rate = f64::from(self.sample_rate.max(1));
        let keep = (f64::from(keep_ms) * rate / 1000.0).round() as usize;
        if keep >= self.frames() {
            return self.clone();
        }
        let fade =
            ((f64::from(fade_ms) * rate / 1000.0).round() as usize).min(self.frames() - keep);
        let ch = self.channels.max(1) as usize;
        let mut samples = self.samples[..(keep + fade) * ch].to_vec();
        for i in 0..fade {
            let gain = 1.0 - (i + 1) as f32 / fade as f32;
            for s in &mut samples[(keep + i) * ch..(keep + i + 1) * ch] {
                *s *= gain;
            }
        }
        AudioBuffer {
            sample_rate: self.sample_rate,
            channels: self.channels,
            samples,
        }
    }

    /// Appends silence until the buffer is at least `frames` long.
    pub fn pad_to(&mut self, frames: usize) {
        let want = frames * self.channels.max(1) as usize;
        if self.samples.len() < want {
            self.samples.resize(want, 0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_is_cut_from_both_ends_relative_to_the_peak() {
        // D-180: 2 frames of digital silence, a frame at -66 dB, the sound, a -54 dB
        // tail (kept: it is above -60 dB), then silence.
        let samples = vec![
            0.0, 0.0, 0.0, 0.0, 0.0005, -0.0005, 1.0, -1.0, 0.5, 0.4, 0.002, 0.002, 0.0, 0.0,
        ];
        let buf = AudioBuffer {
            sample_rate: 1000,
            channels: 2,
            samples,
        };
        let trimmed = buf.without_silence().unwrap();
        assert_eq!(trimmed.samples, vec![1.0, -1.0, 0.5, 0.4, 0.002, 0.002]);
        assert_eq!(
            trimmed.without_silence(),
            None,
            "trimming twice changes nothing"
        );
        // A quiet sound is judged against its own peak, not full scale.
        let quiet = AudioBuffer {
            sample_rate: 1000,
            channels: 1,
            samples: vec![0.0, 0.01, 0.005, 0.0],
        };
        assert_eq!(quiet.without_silence().unwrap().samples, vec![0.01, 0.005]);
        assert_eq!(AudioBuffer::silent(1000, 1, 10).without_silence(), None);
    }

    #[test]
    fn channel_conversion() {
        let mono = AudioBuffer {
            sample_rate: 8,
            channels: 1,
            samples: vec![0.5, -0.5],
        };
        let stereo = mono.with_channels(2);
        assert_eq!(stereo.samples, vec![0.5, 0.5, -0.5, -0.5]);
        assert_eq!(stereo.with_channels(1), mono);
    }

    #[test]
    fn a_cut_keeps_the_start_and_fades_out_but_never_lengthens() {
        // 1 kHz stereo, 1 s of full level.
        let b = AudioBuffer {
            sample_rate: 1000,
            channels: 2,
            samples: vec![1.0; 2000],
        };
        let cut = b.cut(250, 60);
        assert_eq!(cut.frames(), 310);
        assert!(
            cut.samples[..500].iter().all(|&s| s == 1.0),
            "kept part untouched"
        );
        let fade: Vec<f32> = cut.samples[500..].chunks(2).map(|f| f[0]).collect();
        assert!(fade.windows(2).all(|w| w[1] < w[0]), "the fade falls");
        assert_eq!(*fade.last().unwrap(), 0.0, "ends silent");
        assert_eq!(
            b.cut(1000, 60),
            b,
            "a sound no longer than the cut is unchanged"
        );
        assert_eq!(
            b.cut(980, 60).frames(),
            1000,
            "the fade stops at the sound's end"
        );
    }

    #[test]
    fn trim_and_pad() {
        let mut b = AudioBuffer {
            sample_rate: 8,
            channels: 2,
            samples: vec![0.0, 0.0, 0.1, 0.2, 0.3, 0.4],
        };
        assert_eq!(b.first_frame_above(0.05), Some(1));
        b.trim_start(1);
        assert_eq!(b.samples, vec![0.1, 0.2, 0.3, 0.4]);
        b.pad_to(4);
        assert_eq!(b.frames(), 4);
    }
}
