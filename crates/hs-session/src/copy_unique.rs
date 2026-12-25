//! Copying a file into a folder without ever replacing one: samples used by a project
//! (D-45), files put into the library (D-124) and samples saved with a template (D-216).

use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// What to copy.
#[derive(Clone, Copy)]
pub(crate) enum Content<'a> {
    File(&'a Path),
    /// A file already in memory, such as a sample whose silence was trimmed (D-180).
    Bytes(&'a [u8]),
}

/// Where a copy is.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Placed {
    /// It was written here.
    Copied(PathBuf),
    /// The folder already had the same bytes under this name or a numbered one.
    Present(PathBuf),
}

impl Placed {
    pub(crate) fn into_path(self) -> PathBuf {
        match self {
            Self::Copied(path) | Self::Present(path) => path,
        }
    }
}

/// Copies `content` into `folder` as `name`. A taken name gets ` (2)` and so on before its
/// extension, and a twin already there under one of those names is used instead of a
/// second copy. The copy appears whole or not at all.
pub(crate) fn copy_unique(
    folder: &Path,
    name: &OsStr,
    content: Content<'_>,
) -> Result<Placed, String> {
    let mut staged: Option<tempfile::NamedTempFile> = None;
    for number in 1.. {
        let target = folder.join(numbered(name, number));
        if target.is_file() {
            if is_twin(content, &target) {
                return Ok(Placed::Present(target));
            }
            continue;
        }
        let copy = match staged.take() {
            Some(copy) => copy,
            None => stage(folder, content)?,
        };
        match copy.persist_noclobber(&target) {
            Ok(_) => return Ok(Placed::Copied(target)),
            // Something else took the name since it was looked at.
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => {
                staged = Some(e.file);
                if is_twin(content, &target) {
                    return Ok(Placed::Present(target));
                }
            }
            Err(e) => return Err(at(&target)(e.error)),
        }
    }
    unreachable!("a free number is always found")
}

/// `kick.wav`, then `kick (2).wav` and so on.
fn numbered(name: &OsStr, number: u32) -> OsString {
    if number == 1 {
        return name.to_owned();
    }
    let name = Path::new(name);
    let mut numbered = name.file_stem().unwrap_or_default().to_owned();
    numbered.push(format!(" ({number})"));
    if let Some(extension) = name.extension() {
        numbered.push(".");
        numbered.push(extension);
    }
    numbered
}

/// Writes the copy to a temporary file beside its target, so a failed copy leaves nothing.
fn stage(folder: &Path, content: Content<'_>) -> Result<tempfile::NamedTempFile, String> {
    let mut copy = tempfile::NamedTempFile::new_in(folder).map_err(at(folder))?;
    match content {
        Content::File(path) => {
            let mut source = std::fs::File::open(path).map_err(at(path))?;
            std::io::copy(&mut source, &mut copy).map_err(at(path))?;
        }
        Content::Bytes(bytes) => copy.write_all(bytes).map_err(at(folder))?,
    }
    copy.as_file().sync_all().map_err(at(folder))?;
    Ok(copy)
}

/// Whether `target` holds `content` already. One that can't be read counts as different,
/// so the copy goes beside it.
fn is_twin(content: Content<'_>, target: &Path) -> bool {
    match content {
        Content::File(path) => same_bytes(path, target).unwrap_or(false),
        Content::Bytes(bytes) => std::fs::read(target).is_ok_and(|b| b == bytes),
    }
}

/// An i/o error with the path it is about.
fn at(path: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("{}: {e}", path.display())
}

fn same_bytes(a: &Path, b: &Path) -> std::io::Result<bool> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_is_numbered_and_a_twin_is_reused() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("samples");
        std::fs::create_dir(&folder).unwrap();
        let source = root.path().join("source");
        let name = OsStr::new("kick.01.wav");
        std::fs::write(&source, b"one").unwrap();
        let copy = |content| copy_unique(&folder, name, content).unwrap();
        assert_eq!(
            copy(Content::File(&source)),
            Placed::Copied(folder.join("kick.01.wav"))
        );
        // The same bytes from memory are the same file.
        assert_eq!(
            copy(Content::Bytes(b"one")),
            Placed::Present(folder.join("kick.01.wav"))
        );
        assert_eq!(
            copy(Content::Bytes(b"two")),
            Placed::Copied(folder.join("kick.01 (2).wav"))
        );
        std::fs::write(&source, b"two").unwrap();
        assert_eq!(
            copy(Content::File(&source)).into_path(),
            folder.join("kick.01 (2).wav")
        );
        assert_eq!(std::fs::read(folder.join("kick.01.wav")).unwrap(), b"one");
    }

    #[test]
    fn a_failed_copy_leaves_nothing_behind() {
        let root = tempfile::tempdir().unwrap();
        let gone = root.path().join("gone.wav");
        let error =
            copy_unique(root.path(), OsStr::new("kick.wav"), Content::File(&gone)).unwrap_err();
        assert!(error.contains("gone.wav"), "{error}");
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 0);
    }
}
