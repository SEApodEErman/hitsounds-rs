//! Whether two names in a folder are one file on disk (D-166).
//!
//! Ownership of a mapset file depends on the disk, not the OS: default macOS APFS and
//! Linux mounts of NTFS, exFAT or SMB ignore case, and ext4 does not. Rather than guess,
//! the export asks the disk whether two names that osu! would read as one are the same
//! file. It only reads metadata: nothing is opened for reading or writing, links are not
//! followed, and no file is created to probe the folder.

use std::path::Path;

/// Whether `a` and `b` in `dir` name the same file: the identical name, or two names
/// that both exist and resolve to one file (same device and file number). A name that
/// does not exist, or that can't be read, is not the same file as anything else, so the
/// safe answer on any error is "another file" (reported, never deleted).
pub(crate) fn same_file(dir: &Path, a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    match (identity(&dir.join(a)), identity(&dir.join(b))) {
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

/// The device and file number of `path`, without following a link.
#[cfg(unix)]
fn identity(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::symlink_metadata(path).ok()?;
    Some((meta.dev(), meta.ino()))
}

/// The volume serial number and file index of `path`, without following a link. The
/// handle asks for no access rights, so it neither reads nor locks the file.
#[cfg(windows)]
fn identity(path: &Path) -> Option<(u64, u64)> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, GetFileInformationByHandle,
    };
    let file = std::fs::OpenOptions::new()
        .access_mode(0)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .ok()?;
    // SAFETY: the handle is open for the whole call and `info` is a plain struct the call
    // fills in.
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    let ok = unsafe { GetFileInformationByHandle(file.as_raw_handle() as _, &mut info) };
    if ok == 0 {
        return None;
    }
    let index = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    Some((u64::from(info.dwVolumeSerialNumber), index))
}

#[cfg(not(any(unix, windows)))]
fn identity(_path: &Path) -> Option<(u64, u64)> {
    None
}

/// Whether `dir` treats two spellings that differ only in case as one file. Tests use it
/// to assert the outcome that applies to the disk they run on; it writes one file.
#[cfg(test)]
pub(crate) fn ignores_case(dir: &Path) -> bool {
    let probe = tempfile::Builder::new()
        .prefix("case-probe-")
        .tempfile_in(dir)
        .unwrap();
    let name = probe.path().file_name().unwrap().to_str().unwrap();
    std::fs::symlink_metadata(dir.join(name.to_uppercase())).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_spellings_are_one_file_only_where_the_disk_ignores_case() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("soft-hitclap.wav"), b"a").unwrap();
        assert!(same_file(
            dir.path(),
            "soft-hitclap.wav",
            "soft-hitclap.wav"
        ));
        assert_eq!(
            same_file(dir.path(), "soft-hitclap.wav", "SOFT-HITCLAP.WAV"),
            ignores_case(dir.path())
        );
        // A name that isn't there is no file's twin.
        assert!(!same_file(dir.path(), "soft-hitclap.wav", "other.wav"));
        assert!(!same_file(dir.path(), "missing.wav", "MISSING.WAV"));
        std::fs::write(dir.path().join("other.wav"), b"b").unwrap();
        assert!(!same_file(dir.path(), "soft-hitclap.wav", "other.wav"));
        if !ignores_case(dir.path()) {
            // Two files that differ only in case are two files.
            std::fs::write(dir.path().join("SOFT-HITCLAP.WAV"), b"c").unwrap();
            assert!(!same_file(
                dir.path(),
                "soft-hitclap.wav",
                "SOFT-HITCLAP.WAV"
            ));
        }
    }
}
