//! Finding the mapset a hitsound difficulty is for (D-66, D-139).
//!
//! A hitsound difficulty often sits in a copy of the mapset made for hitsounding.
//! [`find_mapset`] picks the mapset its hitsounds are for; the import itself is
//! `hs_import`.

use crate::mapset::Mapset;
use std::path::{Path, PathBuf};

fn has_targets(dir: &Path) -> bool {
    Mapset::read(dir).is_ok_and(|m| m.reference().is_some())
}

/// The leading beatmap set number of a Songs folder name (`2629496 Artist - Title`).
fn set_number(dir: &Path) -> Option<&str> {
    let name = dir.file_name()?.to_str()?;
    let digits = name.split(' ').next()?;
    (!digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())).then_some(digits)
}

/// The mapset a hitsound diff is for: its own folder when that has standard or catch
/// difficulties, otherwise the one sibling folder with the same set number that does
/// (a copy made for hitsounding, such as `123 Artist - Title - hs`). `None` means the
/// user has to choose.
pub fn find_mapset(dir: &Path) -> Option<PathBuf> {
    if has_targets(dir) {
        return Some(dir.to_path_buf());
    }
    let number = set_number(dir)?;
    let mut found = std::fs::read_dir(dir.parent()?)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path != dir && path.is_dir() && set_number(path) == Some(number) && has_targets(path)
        });
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STANDARD: &str = "osu file format v14\n\n[General]\nAudioFilename: audio.mp3\nMode: 0\n\n[Metadata]\nTitle:Song\nArtist:Artist\nVersion:Hard\n\n[TimingPoints]\n0,500,4,2,0,100,1,0\n\n[HitObjects]\n256,192,1000,1,0,0:0:0:0:\n";
    const LAYERS: &str = "osu file format v14\n\n[General]\nSampleSet: Soft\nMode: 3\n\n[Metadata]\nVersion:hs layers\n\n[TimingPoints]\n0,500,4,2,0,100,1,0\n1500,-100,4,2,0,60,0,0\n\n[HitObjects]\n256,192,1000,5,0,1:1:0:100:kick\n295,192,1500,1,8,2:2:0:100:snare\n256,192,2000,1,0,1:1:0:100:kick\n497,192,2000,1,2,0:0:0:0:\n";

    fn write(path: &Path, text: &[u8]) {
        std::fs::write(path, text).unwrap();
    }

    /// Songs/1 Artist - Song (real mapset) and Songs/1 Artist - Song - hs (layer copy).
    fn songs() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let root = tempfile::tempdir().unwrap();
        let real = root.path().join("Songs").join("1 Artist - Song");
        let copy = root.path().join("Songs").join("1 Artist - Song - hs");
        std::fs::create_dir_all(&real).unwrap();
        std::fs::create_dir_all(&copy).unwrap();
        write(
            &real.join("Artist - Song (me) [Hard].osu"),
            STANDARD.as_bytes(),
        );
        write(
            &copy.join("Artist - Song (me) [hs layers].osu"),
            LAYERS.as_bytes(),
        );
        let tone = hs_export::wav::encode_pcm16(&hs_audio::AudioBuffer {
            sample_rate: 44_100,
            channels: 1,
            samples: vec![0.25; 2205],
        });
        write(&copy.join("kick.wav"), &tone);
        write(&copy.join("Snare.wav"), &hs_export::wav::blank_wav());
        (
            root,
            real.canonicalize().unwrap(),
            copy.canonicalize().unwrap(),
        )
    }

    #[test]
    fn a_layer_copy_finds_its_sibling_mapset() {
        let (_root, real, copy) = songs();
        assert_eq!(find_mapset(&copy), Some(real.clone()));
        assert_eq!(find_mapset(&real), Some(real));
    }

    #[test]
    fn two_candidate_mapsets_leave_the_choice_to_the_user() {
        let (root, _real, copy) = songs();
        let other = root.path().join("Songs").join("1 Artist - Song (old)");
        std::fs::create_dir_all(&other).unwrap();
        write(
            &other.join("Artist - Song (me) [Easy].osu"),
            STANDARD.as_bytes(),
        );
        assert_eq!(find_mapset(&copy), None);
    }
}
