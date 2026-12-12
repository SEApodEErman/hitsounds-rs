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

/// Trims `audio`, decoded from `path`. A WAV stays a (float, so lossless) WAV and an OGG
/// stays an Ogg Vorbis file. An MP3 or FLAC becomes a float WAV when `rename` allows a
/// new extension; otherwise (a kit key, whose copy keeps its file name) it is left as
/// it is.
pub(crate) fn trim(path: &Path, audio: &AudioBuffer, rename: bool) -> Result<Loaded, String> {
    let Some(trimmed) = audio.without_silence() else {
        return Ok(Loaded::Unchanged);
    };
    let kind = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let (bytes, extension) = match kind.as_str() {
        "wav" => (hs_export::wav::encode_float32(&trimmed), "wav"),
        "ogg" => (
            hs_export::encode::encode_vorbis(&trimmed)
                .map_err(|e| format!("{}: {e}", path.display()))?,
            "ogg",
        ),
        _ if rename => (hs_export::wav::encode_float32(&trimmed), "wav"),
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
    fn a_wav_is_trimmed_losslessly_and_an_mp3_only_where_it_may_be_renamed() {
        let audio = padded();
        match trim(Path::new("kick.wav"), &audio, false).unwrap() {
            Loaded::Trimmed { bytes, extension } => {
                assert_eq!(extension, "wav");
                assert_eq!(
                    hs_export::wav::wav_encoding(&bytes),
                    Some((3, 32)),
                    "float WAV"
                );
                let back = hs_audio::decode::decode_bytes(bytes, "wav").unwrap();
                assert_eq!(back.samples, audio.without_silence().unwrap().samples);
            }
            Loaded::Unchanged => panic!("a padded sound is trimmed"),
        }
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
