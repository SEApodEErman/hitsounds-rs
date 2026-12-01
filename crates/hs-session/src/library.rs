//! Sample library browser (D-45): lists the audio files under the user's library
//! folders. A sample is copied into the project only when it is used. The library is
//! written only when the user drops or pastes files into one of its folders (D-124),
//! and then nothing there is ever replaced.

use serde::Serialize;
use std::path::{Path, PathBuf};

/// Stop listing a folder after this many files, so pointing the library at a whole
/// drive can't stall the app.
const MAX_FILES: usize = 20_000;
const AUDIO: [&str; 4] = ["wav", "ogg", "mp3", "flac"];

#[derive(Debug, Serialize)]
pub struct LibraryFolder {
    pub root: PathBuf,
    /// Paths relative to `root`, `/`-separated, sorted case-insensitively.
    pub files: Vec<String>,
    pub truncated: bool,
    pub error: Option<String>,
    /// The keysound kits among its folders, for the Browser (D-99).
    pub kits: Vec<crate::keysounds::KitFolder>,
}

pub fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| AUDIO.iter().any(|a| a.eq_ignore_ascii_case(e)))
}

/// What [`add_files`] did with each file it was given.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Added {
    /// Where each copied file landed, in the order given.
    pub copied: Vec<PathBuf>,
    /// Files already in the folder under the same name with the same bytes.
    pub present: Vec<PathBuf>,
    /// Files that aren't audio, or that are folders.
    pub skipped: usize,
}

/// Copies audio `files` into `folder` (D-124). A taken name gets ` (2)` and so on
/// before its extension; nothing is ever replaced. A file whose twin is already there
/// under its name or a numbered one is not copied again.
pub fn add_files(folder: &Path, files: &[PathBuf]) -> Result<Added, String> {
    let mut added = Added::default();
    for file in files {
        if !file.is_file() || !is_audio(file) {
            added.skipped += 1;
            continue;
        }
        let name = file.file_name().ok_or_else(|| format!("{}: no file name", file.display()))?;
        let stem = Path::new(name).file_stem().unwrap_or(name).to_string_lossy().into_owned();
        let extension = Path::new(name).extension().map(|e| e.to_string_lossy().into_owned());
        let mut source = std::fs::File::open(file).map_err(io(file))?;
        let mut tmp: Option<tempfile::NamedTempFile> = None;
        for number in 1.. {
            let candidate = if number == 1 {
                folder.join(name)
            } else {
                let base = format!("{stem} ({number})");
                folder.join(match &extension {
                    Some(extension) => format!("{base}.{extension}"),
                    None => base,
                })
            };
            if candidate.is_file() {
                if same_bytes(file, &candidate).map_err(io(&candidate))? {
                    added.present.push(candidate);
                    break;
                }
                continue;
            }
            let staged = match tmp.take() {
                Some(t) => t,
                None => {
                    let mut t = tempfile::NamedTempFile::new_in(folder).map_err(io(folder))?;
                    std::io::copy(&mut source, &mut t).map_err(io(&candidate))?;
                    t.as_file().sync_all().map_err(io(&candidate))?;
                    t
                }
            };
            match staged.persist_noclobber(&candidate) {
                Ok(_) => {
                    added.copied.push(candidate);
                    break;
                }
                Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => {
                    tmp = Some(e.file);
                    if candidate.is_file() && same_bytes(file, &candidate).map_err(io(&candidate))? {
                        added.present.push(candidate);
                        break;
                    }
                }
                Err(e) => return Err(io(&candidate)(e.error)),
            }
        }
    }
    Ok(added)
}

fn io(path: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("{}: {e}", path.display())
}

pub(crate) fn same_bytes(a: &Path, b: &Path) -> std::io::Result<bool> {
    if std::fs::metadata(a)?.len() != std::fs::metadata(b)?.len() {
        return Ok(false);
    }
    let mut fa = std::fs::File::open(a)?;
    let mut fb = std::fs::File::open(b)?;
    let mut ba = [0u8; 64 * 1024];
    let mut bb = [0u8; 64 * 1024];
    loop {
        let na = read_chunk(&mut fa, &mut ba)?;
        let nb = read_chunk(&mut fb, &mut bb)?;
        if na != nb || ba[..na] != bb[..nb] {
            return Ok(false);
        }
        if na == 0 {
            return Ok(true);
        }
    }
}

fn read_chunk(file: &mut std::fs::File, buf: &mut [u8]) -> std::io::Result<usize> {
    use std::io::Read;
    let mut total = 0;
    while total < buf.len() {
        match file.read(&mut buf[total..]) {
            Ok(0) => break,
            Ok(n) => total += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
    }
    Ok(total)
}

pub fn scan(root: &Path) -> LibraryFolder {
    let mut files = Vec::new();
    let mut truncated = false;
    let error = walk(root, root, &mut files, &mut truncated).err().map(|e| format!("{}: {e}", root.display()));
    files.sort_by_cached_key(|f| natural_key(f));
    let mut folder = LibraryFolder { root: root.to_path_buf(), files, truncated, error, kits: Vec::new() };
    folder.kits = crate::keysounds::kit_folders(&folder);
    folder
}

/// One run of a name: digits compare by value, text case-insensitively.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Chunk {
    // Numbers sort before text, as in Explorer ("1.wav" before "a.wav").
    /// Value (leading zeros stripped, compared by length then digits), then the
    /// zero-padded length so "01" and "1" stay distinct but adjacent.
    Number(usize, String, usize),
    Text(String),
}

/// Natural sort key, per path segment, so "kick 2" comes before "kick 10" (D-45).
pub(crate) fn natural_key(path: &str) -> Vec<Vec<Chunk>> {
    path.split('/')
        .map(|segment| {
            let mut chunks = Vec::new();
            let mut rest = segment;
            while let Some(c) = rest.chars().next() {
                let digit = c.is_ascii_digit();
                let end = rest.find(|ch: char| ch.is_ascii_digit() != digit).unwrap_or(rest.len());
                let (run, tail) = rest.split_at(end);
                chunks.push(if digit {
                    let value = run.trim_start_matches('0');
                    Chunk::Number(value.len(), value.to_owned(), run.len())
                } else {
                    Chunk::Text(run.to_lowercase())
                });
                rest = tail;
            }
            chunks
        })
        .collect()
}

fn walk(root: &Path, dir: &Path, files: &mut Vec<String>, truncated: &mut bool) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.filter_map(Result::ok).collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        if files.len() >= MAX_FILES {
            *truncated = true;
            return Ok(());
        }
        // `file_type` doesn't follow symlinks, so linked folders can't loop the walk.
        let Ok(kind) = entry.file_type() else { continue };
        let path = entry.path();
        if kind.is_dir() {
            // An unreadable subfolder is skipped rather than failing the whole library.
            let _ = walk(root, &path, files, truncated);
        } else if kind.is_file()
            && is_audio(&path)
            && let Ok(relative) = path.strip_prefix(root)
        {
            let parts: Vec<_> = relative.components().map(|c| c.as_os_str().to_string_lossy()).collect();
            files.push(parts.join("/"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_audio_recursively_and_sorted() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("Kicks/Deep")).unwrap();
        for f in ["b.wav", "A.ogg", "notes.txt", "Kicks/k.WAV", "Kicks/Deep/sub.flac"] {
            std::fs::write(root.join(f), b"").unwrap();
        }
        let listed = scan(root);
        assert!(listed.error.is_none());
        assert!(!listed.truncated);
        assert_eq!(listed.files, vec!["A.ogg", "b.wav", "Kicks/Deep/sub.flac", "Kicks/k.WAV"]);
    }

    #[test]
    fn natural_order_puts_2_before_10() {
        let mut names = vec![
            "electro kick 10.wav", "electro kick 2.wav", "Electro kick 1.wav", "electro kick 20.wav",
            "electro hard kick + hihat 2.wav", "breakcore kick 1.wav", "kick 02.wav", "kick 2.wav",
            "Toms/Phat/t 10.wav", "Toms/Phat/t 9.wav", "Toms 2/a.wav",
        ];
        names.sort_by_cached_key(|f| natural_key(f));
        assert_eq!(names, vec![
            "breakcore kick 1.wav", "electro hard kick + hihat 2.wav", "Electro kick 1.wav",
            "electro kick 2.wav", "electro kick 10.wav", "electro kick 20.wav",
            "kick 2.wav", "kick 02.wav", "Toms/Phat/t 9.wav", "Toms/Phat/t 10.wav", "Toms 2/a.wav",
        ]);
    }

    #[test]
    fn missing_folder_reports_an_error() {
        let listed = scan(Path::new("this/folder/does/not/exist"));
        assert!(listed.error.is_some());
        assert!(listed.files.is_empty());
    }

    #[test]
    fn added_files_never_replace_and_twins_are_not_copied_again() {
        let from = tempfile::tempdir().unwrap();
        let library = tempfile::tempdir().unwrap();
        let kick = from.path().join("kick.wav");
        let other = from.path().join("other").join("kick.wav");
        let notes = from.path().join("notes.txt");
        std::fs::create_dir(other.parent().unwrap()).unwrap();
        std::fs::write(&kick, b"kick one").unwrap();
        std::fs::write(&other, b"kick two").unwrap();
        std::fs::write(&notes, b"not audio").unwrap();
        std::fs::write(library.path().join("kick.wav"), b"already here").unwrap();

        let files = [kick.clone(), other, notes, from.path().join("other")];
        let added = add_files(library.path(), &files).unwrap();
        let first = library.path().join("kick (2).wav");
        let second = library.path().join("kick (3).wav");
        assert_eq!(added.copied, [first.clone(), second.clone()]);
        assert_eq!(added.skipped, 2);
        assert_eq!(std::fs::read(library.path().join("kick.wav")).unwrap(), b"already here");
        assert_eq!(std::fs::read(&first).unwrap(), b"kick one");
        assert_eq!(std::fs::read(&second).unwrap(), b"kick two");

        // The same files again are found under their numbered names, not copied again.
        let again = add_files(library.path(), &[kick, first.clone()]).unwrap();
        assert_eq!(again, Added { present: vec![first.clone(), first], ..Added::default() });
    }
}
