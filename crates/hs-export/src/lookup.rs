//! Finding a file in a folder by name the way osu! does: ignoring case, with composed
//! and decomposed Unicode the same, and an exact match first when two files differ only
//! in case (D-166). Windows and Wine find files this way, and on macOS the disk does,
//! but a case-sensitive Linux disk needs the work done here.

use hs_core::paths::{is_plain_name, pick_name};
use std::cell::OnceCell;
use std::path::{Path, PathBuf};

/// One folder to look names up in. It lists the folder once, and only when a name is not
/// there exactly as asked, so a lookup that hits costs one `stat`.
pub struct Lookup<'a> {
    dir: &'a Path,
    listing: OnceCell<Vec<String>>,
}

impl<'a> Lookup<'a> {
    pub fn new(dir: &'a Path) -> Self {
        Self {
            dir,
            listing: OnceCell::new(),
        }
    }

    /// The entry (a file or a folder) osu! would open for `name`: the exact name if
    /// there is one, else the first that differs only in case or Unicode form. `name`
    /// is one plain name, never a path.
    pub fn find(&self, name: &str) -> Option<PathBuf> {
        if !is_plain_name(name) {
            return None;
        }
        let exact = self.dir.join(name);
        if exact.exists() {
            return Some(exact);
        }
        let listing = self.listing.get_or_init(|| {
            std::fs::read_dir(self.dir)
                .into_iter()
                .flatten()
                .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
                .collect()
        });
        let found = pick_name(listing.iter().map(String::as_str), name)?;
        Some(self.dir.join(found))
    }

    /// Like [`Self::find`], for a file: a folder of that name does not count.
    pub fn find_file(&self, name: &str) -> Option<PathBuf> {
        self.find(name).filter(|path| path.is_file())
    }
}

/// The file `relative` names inside `dir`, with every name along the way matched as osu!
/// does. `relative` is how a beatmap writes a path, with `\` or `/` between names (an
/// `AudioFilename` in a subfolder). Any name that isn't one plain name, such as `..` or
/// a drive, gives `None`, so the result never leaves `dir`.
pub fn resolve_relative(dir: &Path, relative: &str) -> Option<PathBuf> {
    let mut found = dir.to_path_buf();
    for name in relative.split(['\\', '/']) {
        found = Lookup::new(&found).find(name)?;
    }
    Some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(files: &[&str]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for file in files {
            let path = dir.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, file).unwrap();
        }
        dir
    }

    fn text(path: Option<PathBuf>) -> Option<String> {
        path.map(|p| std::fs::read_to_string(p).unwrap())
    }

    /// Whether this disk treats `A` and `a` as one name, as Windows and macOS do.
    fn disk_ignores_case(dir: &Path) -> bool {
        std::fs::write(dir.join("probe.TMP"), "").unwrap();
        dir.join("probe.tmp").exists()
    }

    #[test]
    fn a_name_is_found_in_any_case_and_an_exact_one_wins() {
        let dir = folder(&["Soft-HitNormal.WAV", "audio.mp3"]);
        let lookup = Lookup::new(dir.path());
        for asked in [
            "soft-hitnormal.wav",
            "SOFT-HITNORMAL.wav",
            "Soft-HitNormal.WAV",
        ] {
            assert_eq!(
                text(lookup.find_file(asked)).as_deref(),
                Some("Soft-HitNormal.WAV")
            );
        }
        assert!(lookup.find_file("missing.wav").is_none());
        // Not a plain name, so never a way out of the folder.
        for asked in ["", "..", "a/b", r"a\b", "C:", "AUDIO.mp3/"] {
            assert!(lookup.find(asked).is_none(), "{asked:?}");
        }

        let both = folder(&["audio.mp3"]);
        if !disk_ignores_case(both.path()) {
            std::fs::write(both.path().join("Audio.MP3"), "other").unwrap();
            let lookup = Lookup::new(both.path());
            assert_eq!(
                text(lookup.find_file("audio.mp3")).as_deref(),
                Some("audio.mp3")
            );
            assert_eq!(
                text(lookup.find_file("Audio.MP3")).as_deref(),
                Some("other")
            );
            // Neither is exact: the first in sorted order is taken, every time.
            assert_eq!(
                text(lookup.find_file("AUDIO.mp3")).as_deref(),
                Some("other")
            );
        }
    }

    #[test]
    fn a_decomposed_name_is_found_by_its_composed_spelling() {
        // `が` is one character, or `か` and a combining mark, which macOS writes.
        let decomposed = "\u{304B}\u{3099}.osu";
        let composed = "\u{304C}.osu";
        let dir = folder(&[decomposed]);
        let lookup = Lookup::new(dir.path());
        assert_eq!(
            text(lookup.find_file(composed)).as_deref(),
            Some(decomposed)
        );
        assert_eq!(
            text(lookup.find_file(decomposed)).as_deref(),
            Some(decomposed)
        );
    }

    #[test]
    fn a_relative_path_is_matched_name_by_name_with_either_separator() {
        let dir = folder(&["Audio/Song.MP3", "top.ogg"]);
        let at = |relative: &str| text(resolve_relative(dir.path(), relative));
        for relative in [r"Audio\Song.MP3", "audio/song.mp3", r"AUDIO\SONG.mp3"] {
            assert_eq!(
                at(relative).as_deref(),
                Some("Audio/Song.MP3"),
                "{relative}"
            );
        }
        assert_eq!(at("TOP.OGG").as_deref(), Some("top.ogg"));
        for relative in [
            "",
            "..",
            r"..\top.ogg",
            "Audio/../top.ogg",
            "/top.ogg",
            "C:/top.ogg",
            "Audio/",
            "gone/x",
        ] {
            assert!(at(relative).is_none(), "{relative:?}");
        }
    }
}
