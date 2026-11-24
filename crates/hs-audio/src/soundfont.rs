//! SoundFont presets rendered note by note with `rustysynth` (D-100).
//!
//! A note renders at a fixed velocity: note-on, note-off after the note's length, then
//! the release until it falls below −60 dB, at most 4 s past note-off. Reverb and
//! chorus are off, so a sample holds only the note. The output is stereo at
//! [`RENDER_RATE`]; hit volume is applied later as gain (D-98).

use crate::AudioBuffer;
use rustysynth::{SoundFont, Synthesizer, SynthesizerSettings};
use std::sync::Arc;

/// The sample rate of renders.
pub const RENDER_RATE: u32 = 44_100;
/// The longest release tail kept after note-off.
pub const MAX_TAIL_MS: u32 = 4000;
/// A block quieter than this (−60 dBFS) ends the tail.
const SILENCE: f32 = 0.001;
const BLOCK: usize = 441;

#[derive(Debug, thiserror::Error)]
pub enum SoundFontError {
    #[error("not a SoundFont this app can read: {0}")]
    Read(String),
    #[error("the synthesizer refused its settings: {0}")]
    Synth(String),
}

/// One preset of a SoundFont.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetInfo {
    pub bank: u16,
    pub preset: u8,
    pub name: String,
}

/// A loaded SoundFont, cheap to clone.
#[derive(Clone)]
pub struct Font(Arc<SoundFont>);

impl std::fmt::Debug for Font {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Font")
            .field("presets", &self.0.get_presets().len())
            .finish()
    }
}

impl Font {
    pub fn read(bytes: &[u8]) -> Result<Self, SoundFontError> {
        let font = SoundFont::new(&mut std::io::Cursor::new(bytes))
            .map_err(|e| SoundFontError::Read(e.to_string()))?;
        Ok(Self(Arc::new(font)))
    }

    /// The presets, sorted by bank and number.
    pub fn presets(&self) -> Vec<PresetInfo> {
        let mut presets: Vec<PresetInfo> = self
            .0
            .get_presets()
            .iter()
            .filter_map(|p| {
                Some(PresetInfo {
                    bank: u16::try_from(p.get_bank_number()).ok()?,
                    preset: u8::try_from(p.get_patch_number()).ok()?,
                    name: p.get_name().trim().to_owned(),
                })
            })
            .collect();
        presets.sort_by_key(|p| (p.bank, p.preset));
        presets
    }

    pub fn has_preset(&self, bank: u16, preset: u8) -> bool {
        self.0.get_presets().iter().any(|p| {
            p.get_bank_number() == i32::from(bank) && p.get_patch_number() == i32::from(preset)
        })
    }

    /// Renders one note of `preset` in `bank` (128 and up is percussion). The buffer is
    /// stereo at [`RENDER_RATE`], `length_ms` long plus the release tail.
    pub fn render(
        &self,
        bank: u16,
        preset: u8,
        key: u8,
        velocity: u8,
        length_ms: u32,
    ) -> Result<AudioBuffer, SoundFontError> {
        let mut settings = SynthesizerSettings::new(RENDER_RATE as i32);
        settings.enable_reverb_and_chorus = false;
        let mut synth = Synthesizer::new(&self.0, &settings)
            .map_err(|e| SoundFontError::Synth(e.to_string()))?;
        synth.set_master_volume(1.0);
        // rustysynth adds 128 to the bank of its percussion channel.
        let (channel, bank) = if bank >= 128 {
            (9, i32::from(bank) - 128)
        } else {
            (0, i32::from(bank))
        };
        synth.process_midi_message(channel, 0xB0, 0x00, bank);
        synth.process_midi_message(channel, 0xC0, i32::from(preset), 0);
        synth.note_on(
            channel,
            i32::from(key.min(127)),
            i32::from(velocity.clamp(1, 127)),
        );

        let held = (u64::from(length_ms.max(1)) * u64::from(RENDER_RATE) / 1000) as usize;
        let tail_max = (MAX_TAIL_MS as usize) * (RENDER_RATE as usize) / 1000;
        let mut samples = Vec::with_capacity((held + tail_max / 4) * 2);
        let (mut left, mut right) = (vec![0.0; BLOCK], vec![0.0; BLOCK]);
        let mut push = |synth: &mut Synthesizer, frames: usize, samples: &mut Vec<f32>| -> f32 {
            synth.render(&mut left[..frames], &mut right[..frames]);
            let mut peak = 0.0f32;
            for (l, r) in left[..frames].iter().zip(&right[..frames]) {
                samples.push(*l);
                samples.push(*r);
                peak = peak.max(l.abs()).max(r.abs());
            }
            peak
        };
        let mut done = 0;
        while done < held {
            let frames = BLOCK.min(held - done);
            push(&mut synth, frames, &mut samples);
            done += frames;
        }
        synth.note_off(channel, i32::from(key.min(127)));
        let mut tail = 0;
        while tail < tail_max {
            let frames = BLOCK.min(tail_max - tail);
            let peak = push(&mut synth, frames, &mut samples);
            tail += frames;
            if peak < SILENCE {
                break;
            }
        }
        Ok(AudioBuffer {
            sample_rate: RENDER_RATE,
            channels: 2,
            samples,
        })
    }
}

/// Builds a minimal SoundFont: one preset (bank 0, preset 0, "Sine") whose one
/// instrument loops a 440 Hz sine rooted at key 69, with a 0.1 s release. Tests in
/// this and other crates use it, since no real SoundFont may be committed (CLAUDE.md).
#[doc(hidden)]
pub fn test_sine_sf2() -> Vec<u8> {
    fn chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = id.to_vec();
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(body);
        if body.len() % 2 == 1 {
            out.push(0);
        }
        out
    }
    fn list(kind: &[u8; 4], chunks: &[Vec<u8>]) -> Vec<u8> {
        let mut body = kind.to_vec();
        for c in chunks {
            body.extend_from_slice(c);
        }
        chunk(b"LIST", &body)
    }
    fn name(s: &str) -> [u8; 20] {
        let mut out = [0u8; 20];
        out[..s.len()].copy_from_slice(s.as_bytes());
        out
    }
    fn generator(oper: u16, amount: i16) -> Vec<u8> {
        [oper.to_le_bytes(), amount.to_le_bytes()].concat()
    }

    const LEN: u32 = 4410; // 0.1 s, 44 whole periods of 440 Hz (to within 0.01)
    let mut smpl = Vec::new();
    for i in 0..LEN + 46 {
        let s = if i < LEN {
            ((i as f32 * 440.0 * std::f32::consts::TAU / 44_100.0).sin() * 16_000.0) as i16
        } else {
            0
        };
        smpl.extend_from_slice(&s.to_le_bytes());
    }

    let mut phdr = Vec::new();
    for (n, bag) in [("Sine", 0u16), ("EOP", 1)] {
        phdr.extend_from_slice(&name(n));
        phdr.extend_from_slice(&0u16.to_le_bytes()); // preset
        phdr.extend_from_slice(&0u16.to_le_bytes()); // bank
        phdr.extend_from_slice(&bag.to_le_bytes());
        phdr.extend_from_slice(&[0; 12]); // library, genre, morphology
    }
    let bags = |gens: [u16; 2]| -> Vec<u8> {
        gens.iter()
            .flat_map(|g| [g.to_le_bytes(), 0u16.to_le_bytes()].concat())
            .collect()
    };
    let pgen = [generator(41, 0), generator(0, 0)].concat(); // instrument 0, terminal
    let mut inst = Vec::new();
    for (n, bag) in [("Sine", 0u16), ("EOI", 1)] {
        inst.extend_from_slice(&name(n));
        inst.extend_from_slice(&bag.to_le_bytes());
    }
    // Release ~0.1 s (timecents), loop continuously, then the sample (always last).
    let igen = [
        generator(38, -3986),
        generator(54, 1),
        generator(53, 0),
        generator(0, 0),
    ]
    .concat();
    let mut shdr = Vec::new();
    for (n, end) in [("Sine", LEN), ("EOS", 0)] {
        shdr.extend_from_slice(&name(n));
        for v in [0, end, 0, end, if end > 0 { 44_100 } else { 0 }] {
            shdr.extend_from_slice(&u32::to_le_bytes(v));
        }
        shdr.push(if end > 0 { 69 } else { 0 }); // original pitch
        shdr.push(0); // pitch correction
        shdr.extend_from_slice(&0u16.to_le_bytes()); // link
        shdr.extend_from_slice(&u16::to_le_bytes(if end > 0 { 1 } else { 0 })); // mono
    }
    let info = list(
        b"INFO",
        &[
            chunk(b"ifil", &[2, 0, 1, 0]),
            chunk(b"isng", b"EMU8000\0"),
            chunk(b"INAM", b"Sine test\0"),
        ],
    );
    let sdta = list(b"sdta", &[chunk(b"smpl", &smpl)]);
    let pdta = list(
        b"pdta",
        &[
            chunk(b"phdr", &phdr),
            chunk(b"pbag", &bags([0, 1])),
            chunk(b"pmod", &[0; 10]),
            chunk(b"pgen", &pgen),
            chunk(b"inst", &inst),
            chunk(b"ibag", &bags([0, 3])),
            chunk(b"imod", &[0; 10]),
            chunk(b"igen", &igen),
            chunk(b"shdr", &shdr),
        ],
    );
    let mut body = b"sfbk".to_vec();
    for part in [info, sdta, pdta] {
        body.extend(part);
    }
    chunk(b"RIFF", &body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crossings(buf: &AudioBuffer, from: usize, frames: usize) -> usize {
        let left: Vec<f32> = buf
            .samples
            .chunks(2)
            .skip(from)
            .take(frames)
            .map(|f| f[0])
            .collect();
        left.windows(2)
            .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
            .count()
    }

    #[test]
    fn lists_presets_and_renders_a_note_with_its_release() {
        let font = Font::read(&test_sine_sf2()).unwrap();
        assert_eq!(
            font.presets(),
            vec![PresetInfo {
                bank: 0,
                preset: 0,
                name: "Sine".into()
            }]
        );
        assert!(font.has_preset(0, 0) && !font.has_preset(0, 1));

        let note = font.render(0, 0, 69, 127, 200).unwrap();
        assert_eq!((note.sample_rate, note.channels), (RENDER_RATE, 2));
        let ms = note.frames() as u32 * 1000 / RENDER_RATE;
        assert!(
            (210..1500).contains(&ms),
            "200 ms held plus a short release, got {ms} ms"
        );
        assert!(note.samples.iter().any(|s| s.abs() > 0.05), "it sounds");
        // 440 Hz: about 88 zero crossings in 0.1 s while held.
        let held = crossings(&note, 2205, 4410);
        assert!((84..=92).contains(&held), "{held}");
        // An octave up crosses twice as often.
        let high = font.render(0, 0, 81, 127, 200).unwrap();
        let up = crossings(&high, 2205, 4410);
        assert!((172..=180).contains(&up), "{up}");
        // The tail ends quiet.
        let last = note.samples[note.samples.len() - 2 * BLOCK..]
            .iter()
            .fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(last < 0.01, "{last}");
    }

    #[test]
    fn longer_notes_render_longer_and_velocity_sets_the_level() {
        let font = Font::read(&test_sine_sf2()).unwrap();
        let short = font.render(0, 0, 69, 127, 125).unwrap();
        let long = font.render(0, 0, 69, 127, 1000).unwrap();
        assert!(long.frames() > short.frames() + RENDER_RATE as usize * 8 / 10);
        let quiet = font.render(0, 0, 69, 40, 125).unwrap();
        let peak = |b: &AudioBuffer| b.samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak(&quiet) < peak(&short) * 0.8);
    }

    /// `HITSOUNDS_RS_SF2=<path to a .sf2> cargo test -p hs-audio -- --ignored real_soundfont`.
    /// No SoundFont is committed (CLAUDE.md); the user supplies one.
    #[test]
    #[ignore = "needs a real SoundFont in HITSOUNDS_RS_SF2"]
    fn renders_every_key_of_a_real_soundfonts_first_preset() {
        let path = std::env::var("HITSOUNDS_RS_SF2").expect("set HITSOUNDS_RS_SF2");
        let font = Font::read(&std::fs::read(path).unwrap()).unwrap();
        let first = font.presets().into_iter().next().expect("a preset");
        let started = std::time::Instant::now();
        for key in 21..=108 {
            let note = font
                .render(first.bank, first.preset, key, 127, 500)
                .unwrap();
            assert!(note.frames() >= RENDER_RATE as usize / 2, "key {key}");
        }
        eprintln!(
            "{} ({}:{}): 88 keys in {:?}",
            first.name,
            first.bank,
            first.preset,
            started.elapsed()
        );
    }

    #[test]
    fn garbage_is_refused() {
        assert!(matches!(
            Font::read(b"RIFF\0\0\0\0WAVE"),
            Err(SoundFontError::Read(_))
        ));
    }
}
