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
        // D-130: rustysynth allocates every chunk at the size its header claims, and a
        // failed allocation can't be caught, so the sizes are checked against the file
        // first. A panic while it reads is an error, not a crash.
        chunks_fit(bytes).map_err(SoundFontError::Read)?;
        let font = crate::catch_panic::catch("The SoundFont", || {
            SoundFont::new(&mut std::io::Cursor::new(bytes))
        })
        .map_err(SoundFontError::Read)?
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
    /// stereo at [`RENDER_RATE`], `length_ms` long plus the release tail. A panic in
    /// the synthesizer is an error (D-130).
    pub fn render(
        &self,
        bank: u16,
        preset: u8,
        key: u8,
        velocity: u8,
        length_ms: u32,
    ) -> Result<AudioBuffer, SoundFontError> {
        crate::catch_panic::catch("The SoundFont", || {
            self.render_unguarded(bank, preset, key, velocity, length_ms)
        })
        .map_err(SoundFontError::Synth)?
    }

    fn render_unguarded(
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

        /// Cap rendered note length so a hostile MIDI or hand-edited project cannot
        /// request gigabytes of PCM (D-130).
        const MAX_NOTE_MS: u32 = 60_000;
        let held =
            (u64::from(length_ms.clamp(1, MAX_NOTE_MS)) * u64::from(RENDER_RATE) / 1000) as usize;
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

/// Checks that every RIFF chunk of a SoundFont fits in the file (D-130), so a header
/// can't make `rustysynth` allocate more than the file holds. Walks the `RIFF sfbk` form
/// and its `LIST` chunks matching `rustysynth`'s exact cursor rules: no odd-size pad
/// skip and fixed 4-byte `ifil`/`iver` version chunks, so the two parsers can't desync.
fn chunks_fit(bytes: &[u8]) -> Result<(), String> {
    fn walk(body: &[u8], depth: u32) -> Result<(), String> {
        let mut at = 0;
        while at < body.len() {
            let Some(header) = body.get(at..at + 8) else {
                // Inside a LIST the reader goes on until it has read the list's size, so
                // it would take the rest of this header from past the end, where no size
                // was checked. At the end of the file nothing reads these bytes.
                if depth > 0 {
                    return Err("a list ends in the middle of a chunk".into());
                }
                break;
            };
            let id = &header[..4];
            let size = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
            let start = at + 8;
            let end = start
                .checked_add(size)
                .filter(|&end| end <= body.len())
                .ok_or("a chunk claims more data than the file has")?;
            if (id == b"ifil" || id == b"iver") && size != 4 {
                return Err("a version chunk has an unexpected size".into());
            }
            if id == b"LIST" {
                if depth >= 4 || size < 4 {
                    return Err("its chunks are nested wrongly".into());
                }
                walk(&body[start + 4..end], depth + 1)?;
            }
            at = end;
        }
        Ok(())
    }
    let header = bytes.get(..12).ok_or("the file is too short")?;
    if &header[..4] != b"RIFF" || &header[8..12] != b"sfbk" {
        return Err("it isn't a SoundFont 2 file".into());
    }
    // The chunks are checked against the file itself, not the RIFF size, which some
    // tools write wrongly and the reader doesn't rely on.
    walk(&bytes[12..], 0)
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

    /// `RIFF sfbk` holding one LIST that claims `size` bytes, then `rest`.
    fn one_list(size: u32, rest: &[u8]) -> Vec<u8> {
        let mut out = b"RIFF".to_vec();
        out.extend_from_slice(&(12 + rest.len() as u32).to_le_bytes());
        out.extend_from_slice(b"sfbkLIST");
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(rest);
        out
    }

    #[test]
    fn a_list_that_ends_inside_a_chunk_header_is_refused() {
        // 32 bytes that made the reader allocate 4 GiB: the list ends one byte into the
        // ISFT header, so the size check never saw the size after it.
        let mut rest = b"INFOISFT".to_vec();
        rest.extend_from_slice(&u32::MAX.to_le_bytes());
        for left in 1..=7 {
            let bytes = one_list(4 + left, &rest);
            assert_eq!(bytes.len(), 32);
            let error = chunks_fit(&bytes).unwrap_err();
            assert!(error.contains("middle of a chunk"), "{left}: {error}");
            assert!(Font::read(&bytes).is_err());
        }
        // The whole header is in the list: its size is checked as before.
        assert!(chunks_fit(&one_list(12, &rest)).is_err());
        // Loose bytes after the last list claim nothing.
        let mut font = test_sine_sf2();
        font.extend_from_slice(b"ISFT\xff");
        assert!(Font::read(&font).is_ok());
    }

    #[test]
    fn a_chunk_claiming_more_than_the_file_is_refused_before_reading() {
        // D-130: a few bytes claiming a 4 GB sample chunk would otherwise be allocated.
        let good = test_sine_sf2();
        assert!(chunks_fit(&good).is_ok());
        assert!(Font::read(&good).is_ok());
        let mut bomb = b"RIFF\x00\x00\x00\x00sfbkLIST".to_vec();
        bomb.extend_from_slice(&u32::MAX.to_le_bytes());
        bomb.extend_from_slice(b"sdtasmpl");
        assert!(chunks_fit(&bomb).is_err());
        assert!(matches!(Font::read(&bomb), Err(SoundFontError::Read(_))));
        // A cut-off file and a file that isn't a SoundFont.
        assert!(Font::read(&good[..good.len() - 10]).is_err());
        assert!(Font::read(b"RIFF\x04\x00\x00\x00WAVE").is_err());
    }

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
        // A spoofed 12-byte `ifil` hiding a 4 GiB `INAM` header must be rejected before
        // `rustysynth` reads it (D-130 parser differential).
        let mut crafted =
            b"RIFF\x20\x00\x00\x00sfbkLIST\x18\x00\x00\x00INFOifil\x0c\x00\x00\x00".to_vec();
        crafted.extend_from_slice(&[2, 0, 1, 0]);
        crafted.extend_from_slice(b"INAM\xff\xff\xff\xff");
        assert!(matches!(Font::read(&crafted), Err(SoundFontError::Read(_))));
    }
}
