//! Finding a file in a folder by name the way osu! does: ignoring case, with composed
//! and decomposed Unicode the same, and an exact match first when two files differ only
//! in case (D-166). Windows and Wine find files this way, and on macOS the disk does,
//! but a case-sensitive Linux disk needs the work done here.

use hs_core::paths::{is_inside, is_plain_name, name_key, pick_name, stored_parts};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// One folder to look names up in. It lists the folder once, and only when a name is not
/// there exactly as asked, so a lookup that hits costs one `stat`.
pub struct Lookup {
    dir: PathBuf,
    listing: OnceLock<Vec<String>>,
}

impl Lookup {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            listing: OnceLock::new(),
        }
    }

    /// Whether the folder has been listed, which only a name that is not there exactly
    /// as asked makes necessary.
    #[cfg(test)]
    pub(crate) fn is_listed(&self) -> bool {
        self.listing.get().is_some()
    }

    /// Reads the folder again the next time a name is not there exactly as asked, for
    /// when files may have been added since.
    pub fn forget_listing(&mut self) {
        self.listing.take();
    }

    /// The entry (a file, a folder or anything else) osu! would open for `name`: the
    /// exact name if there is one, else the first that differs only in case or Unicode
    /// form. `name` is one plain name, never a path.
    pub fn find(&self, name: &str) -> Option<PathBuf> {
        self.find_where(name, Path::exists)
    }

    /// Like [`Self::find`], for a file. Only files are candidates, so a folder or a
    /// broken link that has a name of its own cannot hide the file that has another
    /// spelling of the name.
    pub fn find_file(&self, name: &str) -> Option<PathBuf> {
        self.find_where(name, Path::is_file)
    }

    /// Like [`Self::find_file`], for a folder.
    pub fn find_dir(&self, name: &str) -> Option<PathBuf> {
        self.find_where(name, Path::is_dir)
    }

    fn find_where(&self, name: &str, wanted: fn(&Path) -> bool) -> Option<PathBuf> {
        if !is_plain_name(name) {
            return None;
        }
        let exact = self.dir.join(name);
        if wanted(&exact) {
            return Some(exact);
        }
        let listing = self.listing.get_or_init(|| {
            std::fs::read_dir(&self.dir)
                .into_iter()
                .flatten()
                .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
                .collect()
        });
        // The entries that could be this name, and of the right kind, are the only ones
        // `pick_name` may choose from.
        let key = name_key(name);
        let candidates = listing
            .iter()
            .filter(|entry| name_key(entry) == key && wanted(&self.dir.join(entry)))
            .map(String::as_str);
        let found = pick_name(candidates, name)?;
        Some(self.dir.join(found))
    }
}

/// The file `relative` names inside `dir`, with every name along the way matched as osu!
/// does. `relative` is how a beatmap writes a path, with `\` or `/` between names (an
/// `AudioFilename` in a subfolder), read as `Path::components` reads one on Windows: a
/// doubled separator or a `.` between names changes nothing. Anything that is not a
/// relative path of plain names, such as `..`, a drive or a leading `\`, gives `None`,
/// so the result never leaves `dir`.
pub fn resolve_relative(dir: &Path, relative: &str) -> Option<PathBuf> {
    if !is_inside(Path::new(relative)) {
        return None;
    }
    let names = stored_parts(Path::new(relative));
    let (file, folders) = names.split_last()?;
    let mut found = dir.to_path_buf();
    for name in folders {
        found = Lookup::new(&found).find_dir(name)?;
    }
    Lookup::new(&found).find_file(file)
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
    fn doubled_separators_and_inner_dots_resolve_as_they_did_on_windows() {
        // `Path::components` skipped these on Windows, and `is_inside` accepts them.
        let dir = folder(&["Audio/song.mp3"]);
        for relative in [
            r"Audio\\song.mp3",
            "Audio//song.mp3",
            "Audio/./song.mp3",
            r"Audio\.\song.mp3",
            r"audio\.\\SONG.mp3",
            "Audio/song.mp3",
        ] {
            let found = resolve_relative(dir.path(), relative);
            assert_eq!(text(found).as_deref(), Some("Audio/song.mp3"), "{relative}");
        }
        for relative in [r".\Audio\song.mp3", "./Audio/song.mp3", r"\Audio\song.mp3"] {
            assert!(
                resolve_relative(dir.path(), relative).is_none(),
                "{relative}"
            );
        }
    }

    #[test]
    fn a_folder_with_another_spelling_does_not_hide_the_file() {
        // Only a case-sensitive disk can hold both, and this test runs there (Linux).
        let dir = folder(&["soft-hitnormal.wav"]);
        if !disk_ignores_case(dir.path()) {
            std::fs::create_dir(dir.path().join("SOFT-HITNORMAL.WAV")).unwrap();
            let lookup = Lookup::new(dir.path());
            let found = lookup.find_file("Soft-HitNormal.wav");
            assert_eq!(text(found).as_deref(), Some("soft-hitnormal.wav"));
            // The folder is found as a folder, by the same rule.
            let found = lookup.find_dir("Soft-HitNormal.wav").unwrap();
            assert!(found.ends_with("SOFT-HITNORMAL.WAV"));
            // A path resolves through a folder that a file of another spelling shadows.
            std::fs::create_dir_all(dir.path().join("Audio")).unwrap();
            std::fs::write(dir.path().join("AUDIO"), "not a folder").unwrap();
            std::fs::write(dir.path().join("Audio").join("Song.mp3"), "song").unwrap();
            let found = resolve_relative(dir.path(), "audio/song.MP3");
            assert_eq!(text(found).as_deref(), Some("song"));
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_broken_link_with_the_same_name_does_not_hide_the_file() {
        let dir = folder(&["Kick.wav"]);
        // Unix is not case-sensitive everywhere: the default macOS disk is not, and
        // cannot hold both names.
        if disk_ignores_case(dir.path()) {
            return;
        }
        std::os::unix::fs::symlink("gone.wav", dir.path().join("kick.wav")).unwrap();
        let found = Lookup::new(dir.path()).find_file("kick.wav");
        assert_eq!(text(found).as_deref(), Some("Kick.wav"));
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
