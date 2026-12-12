//! Loaded samples lose their leading and trailing silence (D-180): a sample file put on
//! a channel, or a kit key copied into the project for a note. The library file is
//! never changed; the project's copy is the trimmed one, so the editor, the preview and
//! the export all hear the same sound.

use hs_audio::AudioBuffer;
use std::path::Path;

/// What a loaded file is copied as.
pub(crate) enum Loaded {
    /// The file as it is: nothing to trim.
    Unchanged,
    /// The trimmed sound, encoded, with the extension the copy takes.
    Trimmed {
        bytes: Vec<u8>,
        extension: &'static str,
    },
}

/// Trims `audio`, decoded from `path`. A WAV stays a WAV in its own width (16-bit PCM,
/// or float for a float or 24/32-bit source) and an OGG stays an Ogg Vorbis file. An
/// MP3 or FLAC becomes a 16-bit WAV when `rename` allows a new extension; otherwise (a
/// kit key, whose copy keeps its file name) it is left as it is.
pub(crate) fn trim(path: &Path, audio: &AudioBuffer, rename: bool) -> Result<Loaded, String> {
    let Some(trimmed) = audio.without_silence() else {
        return Ok(Loaded::Unchanged);
    };
    let kind = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    // OQ-12: a 16-bit source stays 16-bit PCM, so *Same as source* still exports
    // what people expect; only a float or 24/32-bit WAV keeps a float copy.
    let wide_wav = || {
        std::fs::read(path)
            .ok()
            .and_then(|bytes| hs_export::wav::wav_encoding(&bytes))
            .is_some_and(|(tag, bits)| tag == 3 || bits > 16)
    };
    let (bytes, extension) = match kind.as_str() {
        "wav" if wide_wav() => (hs_export::wav::encode_float32(&trimmed), "wav"),
        "wav" => (hs_export::wav::encode_pcm16(&trimmed), "wav"),
        "ogg" => (
            hs_export::encode::encode_vorbis(&trimmed)
                .map_err(|e| format!("{}: {e}", path.display()))?,
            "ogg",
        ),
        _ if rename => (hs_export::wav::encode_pcm16(&trimmed), "wav"),
        _ => return Ok(Loaded::Unchanged),
    };
    Ok(Loaded::Trimmed { bytes, extension })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn padded() -> AudioBuffer {
        let mut samples = vec![0.0; 100];
        samples.extend((0..200).map(|i| 0.8 * (1.0 - i as f32 / 200.0)));
        samples.extend(vec![0.0; 300]);
        AudioBuffer {
            sample_rate: 1000,
            channels: 1,
            samples,
        }
    }

    #[test]
    fn a_wav_keeps_its_width_and_an_mp3_is_trimmed_only_where_it_may_be_renamed() {
        let audio = padded();
        let dir = tempfile::tempdir().unwrap();
        let wide = dir.path().join("wide.wav");
        std::fs::write(&wide, hs_export::wav::encode_float32(&audio)).unwrap();
        let narrow = dir.path().join("narrow.wav");
        std::fs::write(&narrow, hs_export::wav::encode_pcm16(&audio)).unwrap();
        let trimmed = |path: &Path| match trim(path, &audio, false).unwrap() {
            Loaded::Trimmed { bytes, extension } => {
                assert_eq!(extension, "wav");
                bytes
            }
            Loaded::Unchanged => panic!("a padded sound is trimmed"),
        };
        let bytes = trimmed(&wide);
        assert_eq!(
            hs_export::wav::wav_encoding(&bytes),
            Some((3, 32)),
            "float stays float"
        );
        let back = hs_audio::decode::decode_bytes(bytes, "wav").unwrap();
        assert_eq!(back.samples, audio.without_silence().unwrap().samples);
        // OQ-12: a 16-bit source stays 16-bit, so *Same as source* exports it at 16-bit.
        let bytes = trimmed(&narrow);
        assert_eq!(hs_export::wav::wav_encoding(&bytes), Some((1, 16)));
        let back = hs_audio::decode::decode_bytes(bytes, "wav").unwrap();
        assert_eq!(back.frames(), audio.without_silence().unwrap().frames());
        assert!(matches!(
            trim(Path::new("key.mp3"), &audio, false).unwrap(),
            Loaded::Unchanged
        ));
        assert!(matches!(
            trim(Path::new("hat.FLAC"), &audio, true).unwrap(),
            Loaded::Trimmed {
                extension: "wav",
                ..
            }
        ));
        let tight = audio.without_silence().unwrap();
        assert!(matches!(
            trim(Path::new("kick.wav"), &tight, true).unwrap(),
            Loaded::Unchanged
        ));
    }
}
