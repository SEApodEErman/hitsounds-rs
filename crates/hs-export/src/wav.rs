//! 16-bit PCM WAV writing (hitsounds must be WAV or OGG; WAV first).

use hs_audio::AudioBuffer;

/// A valid 44-byte WAV with no audio data: what the ranking criteria require for
/// completely silent hitsound files.
pub fn blank_wav() -> Vec<u8> {
    encode_pcm16(&AudioBuffer::silent(44_100, 1, 0))
}

pub fn encode_pcm16(buf: &AudioBuffer) -> Vec<u8> {
    let channels = buf.channels.max(1);
    let data_len = u32::try_from(buf.samples.len().saturating_mul(2)).unwrap_or(u32::MAX - 36);
    let block_align = channels.saturating_mul(2);
    let byte_rate = buf.sample_rate.saturating_mul(u32::from(block_align));
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&data_len.saturating_add(36).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&buf.sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in &buf.samples {
        let v = (s.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16;
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

/// 32-bit IEEE float WAV (format tag 3). Values are written unclipped.
pub fn encode_float32(buf: &AudioBuffer) -> Vec<u8> {
    let channels = buf.channels.max(1);
    let data_len = u32::try_from(buf.samples.len().saturating_mul(4)).unwrap_or(u32::MAX - 50);
    let block_align = channels.saturating_mul(4);
    let byte_rate = buf.sample_rate.saturating_mul(u32::from(block_align));
    let mut out = Vec::with_capacity(58 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    // Non-PCM formats carry a cbSize field and a fact chunk (WAVEFORMATEX rules).
    out.extend_from_slice(&data_len.saturating_add(50).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&18u32.to_le_bytes());
    out.extend_from_slice(&3u16.to_le_bytes()); // IEEE float
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&buf.sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block_align.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // cbSize
    out.extend_from_slice(b"fact");
    out.extend_from_slice(&4u32.to_le_bytes());
    out.extend_from_slice(&(buf.frames() as u32).to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in &buf.samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// The trailing 14 bytes shared by standard `KSDATAFORMAT_SUBTYPE_*` GUIDs (`{0000xxxx-0000-0010-8000-00aa00389b71}`).
const KS_SUBTYPE_TAIL: [u8; 14] = [
    0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71,
];

/// Parses a `fmt ` chunk body (at least 16 bytes) into `(format_tag, bits_per_sample)`.
fn parse_fmt_body(body: &[u8]) -> Option<(u16, u16)> {
    if body.len() < 16 {
        return None;
    }
    let mut tag = u16::from_le_bytes([body[0], body[1]]);
    let bits = u16::from_le_bytes([body[14], body[15]]);
    if tag == 0xFFFE {
        if body.len() >= 40 && body[26..40] == KS_SUBTYPE_TAIL {
            tag = u16::from_le_bytes([body[24], body[25]]);
        } else {
            return None;
        }
    }
    Some((tag, bits))
}

/// The sample encoding of a WAV file's `fmt ` chunk: (format tag, bits per sample).
/// `WAVE_FORMAT_EXTENSIBLE` reports the tag of its sub-format only when the full GUID
/// matches Microsoft's standard `KSDATAFORMAT_SUBTYPE_*` layout.
pub fn wav_encoding(bytes: &[u8]) -> Option<(u16, u16)> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return None;
    }
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().ok()?) as usize;
        let body = bytes.get(at + 8..at.checked_add(8)?.checked_add(size)?)?;
        if id == b"fmt " {
            return parse_fmt_body(body);
        }
        at = at
            .checked_add(8)?
            .checked_add(size)?
            .checked_add(size & 1)?;
    }
    None
}

/// Like [`wav_encoding`], streaming only RIFF chunk headers and at most 40 bytes of the
/// `fmt ` chunk via `Read + Seek` (capped at 256 chunks, never reading audio data).
pub fn wav_encoding_reader<R: std::io::Read + std::io::Seek>(reader: &mut R) -> Option<(u16, u16)> {
    const MAX_CHUNKS: usize = 256;
    let mut riff = [0u8; 12];
    reader.read_exact(&mut riff).ok()?;
    if &riff[0..4] != b"RIFF" || &riff[8..12] != b"WAVE" {
        return None;
    }
    let mut header = [0u8; 8];
    for _ in 0..MAX_CHUNKS {
        if reader.read_exact(&mut header).is_err() {
            return None;
        }
        let size = u64::from(u32::from_le_bytes([
            header[4], header[5], header[6], header[7],
        ]));
        if &header[0..4] == b"fmt " {
            if size < 16 {
                return None;
            }
            let want = (size as usize).min(40);
            let mut body = [0u8; 40];
            reader.read_exact(&mut body[..want]).ok()?;
            return parse_fmt_body(&body[..want]);
        }
        let skip = i64::try_from(size.checked_add(size & 1)?).ok()?;
        reader.seek(std::io::SeekFrom::Current(skip)).ok()?;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_is_44_bytes() {
        assert_eq!(super::blank_wav().len(), 44);
    }

    #[test]
    fn float_wav_round_trips_through_the_decoder() {
        let buf = AudioBuffer {
            sample_rate: 48_000,
            channels: 2,
            samples: vec![0.25, -0.5, 0.75, 1.5],
        };
        let bytes = encode_float32(&buf);
        assert_eq!(wav_encoding(&bytes), Some((3, 32)));
        let back = hs_audio::decode_bytes(bytes, "wav").unwrap();
        assert_eq!((back.sample_rate, back.channels), (48_000, 2));
        assert_eq!(
            back.samples, buf.samples,
            "float keeps values above full scale"
        );
        assert_eq!(wav_encoding(&encode_pcm16(&buf)), Some((1, 16)));
    }

    #[test]
    fn wav_encoding_reader_handles_large_metadata_chunks_and_truncated_files() {
        let buf = AudioBuffer {
            sample_rate: 44_100,
            channels: 1,
            samples: vec![0.25, -0.25],
        };
        let float_wav = encode_float32(&buf);
        // Splice an 8 KiB odd-sized JUNK chunk before `fmt ` (well past 4 KiB).
        let junk_len: u32 = 8193;
        let mut with_junk = Vec::new();
        with_junk.extend_from_slice(b"RIFF");
        with_junk.extend_from_slice(&0u32.to_le_bytes());
        with_junk.extend_from_slice(b"WAVE");
        with_junk.extend_from_slice(b"JUNK");
        with_junk.extend_from_slice(&junk_len.to_le_bytes());
        with_junk.extend(std::iter::repeat_n(0u8, junk_len as usize + 1)); // +1 pad byte
        with_junk.extend_from_slice(&float_wav[12..]);
        let mut cursor = std::io::Cursor::new(&with_junk);
        assert_eq!(wav_encoding_reader(&mut cursor), Some((3, 32)));

        // Truncated header returns None without panicking.
        let mut short = std::io::Cursor::new(&float_wav[..20]);
        assert_eq!(wav_encoding_reader(&mut short), None);
    }
}
