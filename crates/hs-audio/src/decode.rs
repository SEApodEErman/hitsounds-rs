//! Decoding audio files (mp3, ogg vorbis, wav, flac) into [`AudioBuffer`]s.

use crate::AudioBuffer;
use std::fs::File;
use std::path::Path;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::codecs::audio::well_known::{CODEC_ID_MP3, CODEC_ID_VORBIS};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

#[derive(Debug, thiserror::Error)]
pub enum DecodeError {
    #[error("cannot open {path}: {source}")]
    Open {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("cannot decode {path}: {message}")]
    Decode { path: String, message: String },
}

/// Leading and trailing frames described by an MP3's gapless metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mp3Trim {
    pub start: usize,
    pub end: usize,
}

/// Decodes a whole file to interleaved f32, with codec delay and padding trimmed
/// when signalled in the file (D-26, findings §11).
pub fn decode_file(path: &Path) -> Result<AudioBuffer, DecodeError> {
    decode_file_with_mp3_trim(path).map(|(audio, _)| audio)
}

/// Also returns the MP3 trim so playback can recognise a stem generated from the
/// older, untrimmed MP3 decode (D-73).
pub fn decode_file_with_mp3_trim(
    path: &Path,
) -> Result<(AudioBuffer, Option<Mp3Trim>), DecodeError> {
    let shown = path.display().to_string();
    let file = File::open(path).map_err(|source| DecodeError::Open {
        path: shown.clone(),
        source,
    })?;
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    decode(
        MediaSourceStream::new(Box::new(file), Default::default()),
        ext,
        shown,
    )
}

/// The length of an audio file in whole ms, from its header when it gives the frame
/// count (WAV, FLAC), decoding it otherwise. Scanning a kit of hundreds of files needs
/// only this (D-99).
pub fn duration_ms(path: &Path) -> Result<u32, DecodeError> {
    let shown = path.display().to_string();
    // D-130: the probe reads the header with third-party code too.
    crate::catch_panic::catch(&shown, || duration_ms_unguarded(path)).map_err(|message| {
        DecodeError::Decode {
            path: shown,
            message,
        }
    })?
}

fn duration_ms_unguarded(path: &Path) -> Result<u32, DecodeError> {
    let shown = path.display().to_string();
    let file = File::open(path).map_err(|source| DecodeError::Open {
        path: shown.clone(),
        source,
    })?;
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|e| DecodeError::Decode {
            path: shown.clone(),
            message: e.to_string(),
        })?;
    let from_header = format.default_track(TrackType::Audio).and_then(|track| {
        let rate = track.codec_params.as_ref()?.audio()?.sample_rate?;
        let frames = track.num_frames?;
        Some(frames.saturating_mul(1000) / u64::from(rate.max(1)))
    });
    let ms = match from_header {
        Some(ms) => ms,
        None => {
            let audio = decode_file(path)?;
            (audio.frames() as u64).saturating_mul(1000) / u64::from(audio.sample_rate.max(1))
        }
    };
    Ok(u32::try_from(ms).unwrap_or(u32::MAX))
}

/// Decodes an in-memory file, e.g. an encoded sample before it is written, so export
/// can check what osu! will actually hear. `ext` (`"ogg"`, `"wav"`) is a format hint.
pub fn decode_bytes(bytes: Vec<u8>, ext: &str) -> Result<AudioBuffer, DecodeError> {
    let source = std::io::Cursor::new(bytes);
    decode(
        MediaSourceStream::new(Box::new(source), Default::default()),
        Some(ext.to_ascii_lowercase()),
        format!("<{ext} data>"),
    )
    .map(|(audio, _)| audio)
}

/// The most interleaved samples one file may decode to: an hour of 48 kHz stereo,
/// 1.4 GB as f32 (D-130). A few kilobytes of FLAC or Ogg can claim hours of silence
/// at any rate, and running out of memory can't be caught, so decoding stops here.
pub const MAX_SAMPLES: usize = 60 * 60 * 48_000 * 2;
/// More channels than any song or sample has.
const MAX_CHANNELS: usize = 8;

/// Decodes with [`crate::guard`], so a decoder panic on a damaged file is an error.
fn decode(
    mss: MediaSourceStream,
    ext: Option<String>,
    shown: String,
) -> Result<(AudioBuffer, Option<Mp3Trim>), DecodeError> {
    let name = shown.clone();
    crate::catch_panic::catch(&shown, || decode_unguarded(mss, ext, name, MAX_SAMPLES)).map_err(
        |message| DecodeError::Decode {
            path: shown,
            message,
        },
    )?
}

fn decode_unguarded(
    mss: MediaSourceStream,
    ext: Option<String>,
    shown: String,
    max_samples: usize,
) -> Result<(AudioBuffer, Option<Mp3Trim>), DecodeError> {
    let fail = |message: String| DecodeError::Decode {
        path: shown.clone(),
        message,
    };
    let mut hint = Hint::new();
    if let Some(ext) = &ext {
        hint.with_extension(ext);
    }
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|e| fail(e.to_string()))?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or_else(|| fail("no audio track".into()))?;
    let track_id = track.id;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .ok_or_else(|| fail("no audio codec parameters".into()))?;
    let start = track.delay.unwrap_or(0) as usize;
    let end = track.padding.unwrap_or(0) as usize;
    let mp3_trim =
        (params.codec == CODEC_ID_MP3 && (start > 0 || end > 0)).then_some(Mp3Trim { start, end });
    // BASS with MP3_OLDGAPS still honours Xing/Info delay and padding metadata.
    // With no recognised tag, the MP3 demuxer supplies no trim (findings §11).
    //
    // Vorbis is decoded untrimmed and cut at the ends below (D-111). Symphonia's Ogg
    // demuxer trims any packet that runs past its page's granule position, on every
    // page, so a file with a low mid-stream granule loses real audio there and plays
    // ahead of the map from then on. BASS, like libvorbis, uses the granule only at
    // the start and end of the stream (findings §11).
    let vorbis = params.codec == CODEC_ID_VORBIS;
    let options = AudioDecoderOptions::default().gapless(!vorbis);
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &options)
        .map_err(|e| fail(e.to_string()))?;

    let mut out = AudioBuffer {
        sample_rate: 0,
        channels: 0,
        samples: Vec::new(),
    };
    let mut chunk: Vec<f32> = Vec::new();
    let mut decode_errors = 0usize;
    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            // Truncated files are common among hitsound samples; keep what decoded.
            Err(SymphoniaError::IoError(_)) => break,
            Err(e) => return Err(fail(e.to_string())),
        };
        if packet.track_id != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(buf) => {
                let rate = buf.spec().rate();
                let channels = buf.spec().channels().count();
                if out.sample_rate == 0 {
                    if channels == 0 || channels > MAX_CHANNELS {
                        return Err(fail(format!(
                            "{channels} channels is more than an audio file for osu! has"
                        )));
                    }
                    if !(crate::resample::MIN_SAMPLE_RATE..=crate::resample::MAX_SAMPLE_RATE)
                        .contains(&rate)
                    {
                        return Err(fail(format!(
                            "{rate} Hz is outside the supported sample-rate range"
                        )));
                    }
                    out.sample_rate = rate;
                    out.channels = channels as u16;
                } else if rate != out.sample_rate || channels != usize::from(out.channels) {
                    return Err(fail("audio format changed mid-stream".into()));
                }
                if out.samples.len().saturating_add(buf.samples_interleaved()) > max_samples {
                    return Err(fail("it is longer than an hour of stereo audio, which hitsounds-rs doesn't load".into()));
                }
                chunk.resize(buf.samples_interleaved(), 0.0);
                buf.copy_to_slice_interleaved(&mut chunk);
                for s in &mut chunk {
                    if !s.is_finite() {
                        *s = 0.0;
                    }
                }
                out.samples.extend_from_slice(&chunk);
            }
            Err(SymphoniaError::DecodeError(_)) => {
                decode_errors += 1;
                continue;
            }
            Err(SymphoniaError::IoError(_)) => break,
            Err(e) => return Err(fail(e.to_string())),
        }
    }
    if out.sample_rate == 0 || out.channels == 0 {
        if decode_errors > 0 {
            return Err(fail("every audio packet failed to decode".into()));
        }
        // A header with no audio data, e.g. the 44-byte blank WAV.
        return Ok((AudioBuffer::silent(44_100, 2, 0), None));
    }
    if vorbis {
        // The first packet's output (the delay) and the last page's padding.
        let keep = out.frames().saturating_sub(start + end);
        out.samples
            .truncate((start + keep) * usize::from(out.channels));
        out.trim_start(start);
    }
    Ok((out, mp3_trim))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal 16-bit PCM WAV, built by hand so the test needs no fixture file.
    fn wav_bytes(rate: u32, channels: u16, samples: &[i16]) -> Vec<u8> {
        let data_len = (samples.len() * 2) as u32;
        let mut out = Vec::new();
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data_len).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * u32::from(channels) * 2).to_le_bytes());
        out.extend_from_slice(&(channels * 2).to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data_len.to_le_bytes());
        for s in samples {
            out.extend_from_slice(&s.to_le_bytes());
        }
        out
    }

    fn temp_file(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("hs-audio-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn decodes_pcm_wav() {
        let path = temp_file(
            "stereo.wav",
            &wav_bytes(22_050, 2, &[0, 16_384, -16_384, 32_767]),
        );
        let buf = decode_file(&path).unwrap();
        assert_eq!(
            (buf.sample_rate, buf.channels, buf.frames()),
            (22_050, 2, 2)
        );
        assert!((buf.samples[1] - 0.5).abs() < 1e-3 && (buf.samples[2] + 0.5).abs() < 1e-3);
    }

    #[test]
    fn audio_past_the_sample_limit_is_an_error() {
        // A huge file is refused before it fills the memory (D-130). A small limit stands
        // in for MAX_SAMPLES.
        let samples = vec![1000_i16; 20_000];
        let stream = |bytes: Vec<u8>| {
            MediaSourceStream::new(Box::new(std::io::Cursor::new(bytes)), Default::default())
        };
        let wav = wav_bytes(44_100, 2, &samples);
        let fits = decode_unguarded(
            stream(wav.clone()),
            Some("wav".into()),
            "a.wav".into(),
            20_000,
        );
        assert_eq!(fits.unwrap().0.samples.len(), 20_000);
        let over = decode_unguarded(stream(wav), Some("wav".into()), "a.wav".into(), 19_999);
        assert!(over.is_err_and(|e| e.to_string().contains("longer than an hour")));
    }

    #[test]
    fn blank_wav_decodes_to_empty() {
        let path = temp_file("blank.wav", &wav_bytes(44_100, 1, &[]));
        assert_eq!(decode_file(&path).unwrap().frames(), 0);
    }

    #[test]
    fn mp3_trims_only_the_delay_and_padding_in_the_tag() {
        // Synthetic 40 ms, 440 Hz sine encoded with libmp3lame at 44.1 kHz.
        // The first 208 bytes are the Info frame carrying the gapless metadata.
        let tagged = include_bytes!("../tests/fixtures/gapless-sine.mp3");
        let path = temp_file("tagged.mp3", tagged);
        let (audio, trim) = decode_file_with_mp3_trim(&path).unwrap();
        assert_eq!(
            trim,
            Some(Mp3Trim {
                start: 1105,
                end: 587
            })
        );
        assert_eq!(
            (audio.sample_rate, audio.channels, audio.frames()),
            (44_100, 1, 1764)
        );

        let untagged = temp_file("untagged.mp3", &tagged[208..]);
        let (padded, trim) = decode_file_with_mp3_trim(&untagged).unwrap();
        assert_eq!(trim, None);
        assert_eq!(padded.frames(), 3456);
        assert_eq!(audio.samples, padded.samples[1105..1105 + 1764]);
    }

    /// Synthetic stereo noise encoded as Ogg Vorbis.
    fn vorbis_noise(frames: usize) -> Vec<u8> {
        let rate = std::num::NonZeroU32::new(44_100).unwrap();
        let channels = std::num::NonZeroU8::new(2).unwrap();
        let mut encoder =
            vorbis_rs::VorbisEncoderBuilder::new_with_serial(rate, channels, Vec::new(), 1)
                .build()
                .unwrap();
        let mut seed = 0x1234_5678u32;
        let mut noise = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1 << 24) as f32 * 0.6 - 0.3
        };
        let planes: [Vec<f32>; 2] = std::array::from_fn(|_| (0..frames).map(|_| noise()).collect());
        for block in 0..frames.div_ceil(4096) {
            let range = block * 4096..((block + 1) * 4096).min(frames);
            encoder
                .encode_audio_block([&planes[0][range.clone()], &planes[1][range]])
                .unwrap();
        }
        encoder.finish().unwrap()
    }

    /// Byte offsets of each Ogg page.
    fn ogg_pages(bytes: &[u8]) -> Vec<std::ops::Range<usize>> {
        let mut pages = Vec::new();
        let mut at = 0;
        while at + 27 <= bytes.len() {
            assert_eq!(&bytes[at..at + 4], b"OggS");
            let segments = usize::from(bytes[at + 26]);
            let body: usize = bytes[at + 27..at + 27 + segments]
                .iter()
                .map(|&s| usize::from(s))
                .sum();
            pages.push(at..at + 27 + segments + body);
            at += 27 + segments + body;
        }
        pages
    }

    /// The Ogg page checksum: CRC-32, polynomial 0x04C11DB7, unreflected, zero start.
    fn ogg_crc(page: &[u8]) -> u32 {
        page.iter().fold(0u32, |mut crc, &byte| {
            crc ^= u32::from(byte) << 24;
            for _ in 0..8 {
                crc = if crc & 0x8000_0000 != 0 {
                    (crc << 1) ^ 0x04C1_1DB7
                } else {
                    crc << 1
                };
            }
            crc
        })
    }

    #[test]
    fn vorbis_keeps_every_frame_when_a_mid_stream_granule_is_low() {
        // D-111: some encoders write a mid-stream granule position a few hundred frames
        // low. Only the first and last pages may trim, as in BASS.
        let frames = 44_100 * 4;
        let clean = vorbis_noise(frames);
        let pages = ogg_pages(&clean);
        assert!(pages.len() > 6, "only {} pages", pages.len());
        let page = pages[pages.len() / 2].clone();
        let mut broken = clean.clone();
        let granule =
            u64::from_le_bytes(broken[page.start + 6..page.start + 14].try_into().unwrap());
        broken[page.start + 6..page.start + 14].copy_from_slice(&(granule - 412).to_le_bytes());
        broken[page.start + 22..page.start + 26].fill(0);
        let crc = ogg_crc(&broken[page.clone()]);
        broken[page.start + 22..page.start + 26].copy_from_slice(&crc.to_le_bytes());

        let want = decode_bytes(clean, "ogg").unwrap();
        assert_eq!(
            (want.sample_rate, want.channels, want.frames()),
            (44_100, 2, frames)
        );
        let got = decode_bytes(broken, "ogg").unwrap();
        assert_eq!(got.frames(), frames);
        assert_eq!(got.samples, want.samples);
    }

    fn chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut out = id.to_vec();
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(body);
        if body.len() % 2 == 1 {
            out.push(0);
        }
        out
    }

    /// A WAV laid out like the kit files keysounders use (D-99): 32-bit samples, a
    /// `PEAK` chunk before `fmt `, and `smpl`, `acid`, `LIST` and `id3 ` around `data`.
    fn kit_wav(format: u16, rate: u32, channels: u16, data: &[u8], extensible: bool) -> Vec<u8> {
        let block = channels * 4;
        let mut fmt = Vec::new();
        fmt.extend_from_slice(&(if extensible { 0xFFFE } else { format }).to_le_bytes());
        fmt.extend_from_slice(&channels.to_le_bytes());
        fmt.extend_from_slice(&rate.to_le_bytes());
        fmt.extend_from_slice(&(rate * u32::from(block)).to_le_bytes());
        fmt.extend_from_slice(&block.to_le_bytes());
        fmt.extend_from_slice(&32u16.to_le_bytes());
        if extensible {
            fmt.extend_from_slice(&22u16.to_le_bytes());
            fmt.extend_from_slice(&32u16.to_le_bytes()); // valid bits
            fmt.extend_from_slice(&3u32.to_le_bytes()); // front left and right
            // The sub-format GUID: the format tag, then the fixed KSDATAFORMAT suffix.
            fmt.extend_from_slice(&u32::from(format).to_le_bytes());
            fmt.extend_from_slice(&[
                0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
            ]);
        } else if format == 3 {
            fmt.extend_from_slice(&0u16.to_le_bytes());
        }
        let mut body = b"WAVE".to_vec();
        body.extend(chunk(
            b"PEAK",
            &[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        ));
        body.extend(chunk(b"fmt ", &fmt));
        body.extend(chunk(b"acid", &[0; 24]));
        body.extend(chunk(b"smpl", &[0; 36]));
        body.extend(chunk(b"data", data));
        body.extend(chunk(b"LIST", b"INFOISFT\x05\x00\x00\x00test\x00"));
        body.extend(chunk(b"id3 ", b"ID3\x03\x00\x00\x00\x00\x00\x00"));
        let mut out = b"RIFF".to_vec();
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend(body);
        out
    }

    #[test]
    fn decodes_32_bit_float_and_integer_kit_wavs_with_extra_chunks() {
        let floats: Vec<u8> = [0.5f32, -0.5, 0.25, 1.0]
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        let ints: Vec<u8> = [i32::MAX / 2, i32::MIN / 2, i32::MAX / 4, i32::MAX]
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        let cases = [
            ("float.wav", kit_wav(3, 48_000, 2, &floats, false)),
            ("float-ext.wav", kit_wav(3, 48_000, 2, &floats, true)),
            ("int.wav", kit_wav(1, 48_000, 2, &ints, false)),
            ("int-ext.wav", kit_wav(1, 48_000, 2, &ints, true)),
        ];
        for (name, bytes) in cases {
            let path = temp_file(name, &bytes);
            let buf = decode_file(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(
                (buf.sample_rate, buf.channels, buf.frames()),
                (48_000, 2, 2),
                "{name}"
            );
            for (got, want) in buf.samples.iter().zip([0.5, -0.5, 0.25, 1.0]) {
                assert!((got - want).abs() < 1e-4, "{name}: {got} vs {want}");
            }
            assert_eq!(
                duration_ms(&path).unwrap(),
                0,
                "{name}: 2 frames round down"
            );
        }
    }

    #[test]
    fn duration_reads_the_header() {
        let samples = vec![0i16; 44_100 * 3 / 2]; // 1.5 s mono
        let path = temp_file("long.wav", &wav_bytes(44_100, 1, &samples));
        assert_eq!(duration_ms(&path).unwrap(), 1500);
    }

    #[test]
    fn missing_file_is_an_open_error() {
        let err = decode_file(Path::new("definitely/not/here.wav")).unwrap_err();
        assert!(matches!(err, DecodeError::Open { .. }));
    }
}
