//! The saved library index (D-196): one small binary file per library folder, so the
//! Browser shows the listing at once and the background check only re-reads folders
//! whose time changed.
//!
//! It holds only what is needed to show the listing and to tell when it is out of date:
//! folder names and times, and file names, front-coded so a run of
//! `PK012 Kick Hard 001.wav`, `…002.wav` stores only what differs. Nothing that can be
//! worked out from the rest (kits, counts, lowercased names, sibling links) is stored.
//!
//! ```text
//! header   "HSLX", version (1 byte), root path (len, bytes), written at (ns)
//! folders  count, then depth first, root first:
//!            parent + 1 (0 for the root), name front-coded against the parent's
//!            previous child (shared, suffix len, suffix), modified (ns), file count
//! files    each folder's files in natural order, front-coded against the previous
//!          name in that folder (shared, suffix len, suffix)
//! trailer  CRC-32 of everything before it (4 bytes, little endian)
//! ```
//!
//! Integers are LEB128 varints. A file that fails any check is thrown away and the
//! library folder is scanned again, with no error shown (D-126, D-130).

use super::{LibraryFolder, NONE, Tables};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 4] = b"HSLX";
const VERSION: u8 = 1;
const EXTENSION: &str = "idx";

/// Where `root`'s index goes in `dir`: the first 8 bytes of the SHA-256 of its host
/// key, as recovery copies are named, with any trailing separator dropped so
/// `C:\Samples\` and `C:\Samples` share one index (D-196).
pub fn path_for(dir: &Path, root: &Path) -> PathBuf {
    let hash: String = Sha256::digest(root_key(root).as_bytes())
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect();
    dir.join(format!("{hash}.{EXTENSION}"))
}

/// A library folder as the index names and checks it: its host key (D-165) without a
/// trailing separator, except where that would name something else (`/`, `C:\\`).
fn root_key(root: &Path) -> String {
    let full = hs_core::paths::host_key(root);
    let key = full.trim_end_matches(['/', '\\']);
    if key.is_empty() || key.ends_with(':') {
        full
    } else {
        key.to_owned()
    }
}

/// How many bytes of names an index may decode to per byte of its own: front coding
/// lets a few bytes repeat a long name, so a crafted file could otherwise ask for
/// gigabytes (D-130). Real indexes stay far below it.
const NAME_BYTES_PER_BYTE: usize = 64;

/// Writes `listing`'s index, atomically, through a temporary file in `dir`. A stopped
/// listing is never saved (D-195).
pub fn save(dir: &Path, listing: &LibraryFolder, written_at: u64) -> std::io::Result<()> {
    if listing.stopped || listing.error.is_some() {
        return Ok(());
    }
    std::fs::create_dir_all(dir)?;
    let bytes = encode(listing, written_at);
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(&bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path_for(dir, &listing.root))
        .map(|_| ())
        .map_err(|e| e.error)
}

/// `root`'s saved listing and when it was written (ns since 1970), if there is a
/// sound one.
pub fn load(dir: &Path, root: &Path) -> Option<(LibraryFolder, u64)> {
    let bytes = std::fs::read(path_for(dir, root)).ok()?;
    decode(&bytes, root)
}

/// Deletes `root`'s index: it was removed from the library (D-196).
pub fn forget(dir: &Path, root: &Path) {
    let _ = std::fs::remove_file(path_for(dir, root));
}

/// Deletes every index in `dir` that belongs to none of `roots` and was written before
/// `before`, so one saved for a folder added since is kept. Only `.idx` files are
/// touched, never a temporary file another copy of the app may be writing (D-196).
pub fn sweep(dir: &Path, roots: &[PathBuf], before: std::time::SystemTime) {
    let keep: Vec<PathBuf> = roots.iter().map(|root| path_for(dir, root)).collect();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| t < before);
        if old && path.extension().is_some_and(|e| e == EXTENSION) && !keep.contains(&path) {
            let _ = std::fs::remove_file(path);
        }
    }
}

pub(crate) fn encode(listing: &LibraryFolder, written_at: u64) -> Vec<u8> {
    let mut out = Vec::with_capacity(64 + listing.files.len() * 10);
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    let root = listing.root.to_string_lossy();
    varint(&mut out, root.len() as u64);
    out.extend_from_slice(root.as_bytes());
    varint(&mut out, written_at);
    varint(&mut out, listing.folders.len() as u64);
    let mut last_child = vec![NONE; listing.folders.len()];
    for (i, folder) in listing.folders.iter().enumerate() {
        let i = i as u32;
        let (parent, previous) = if folder.parent == NONE {
            (0, "")
        } else {
            let p = folder.parent as usize;
            let previous = match last_child[p] {
                NONE => "",
                sibling => listing.folder_name(sibling),
            };
            last_child[p] = i;
            (u64::from(folder.parent) + 1, previous)
        };
        varint(&mut out, parent);
        front_coded(&mut out, previous, listing.folder_name(i));
        varint(&mut out, folder.modified);
        varint(&mut out, u64::from(folder.file_count));
    }
    for f in 0..listing.folders.len() as u32 {
        let mut previous = "";
        for file in listing.own_files(f) {
            let name = listing.file_name(file);
            front_coded(&mut out, previous, name);
            previous = name;
        }
    }
    let crc = crc32fast::hash(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    out
}

/// Reads an index for `root`. `None` for anything wrong: magic, version, CRC, another
/// root, counts the bytes can't hold, a parent after its child, or a name that is
/// empty, not UTF-8, or has a separator, NUL or `..` (D-126, D-130).
pub(crate) fn decode(bytes: &[u8], root: &Path) -> Option<(LibraryFolder, u64)> {
    // The CRC first, before any count is trusted.
    let body = bytes.len().checked_sub(4)?;
    let (body, crc) = bytes.split_at(body);
    if crc32fast::hash(body) != u32::from_le_bytes(crc.try_into().ok()?) {
        return None;
    }
    let mut r = Reader {
        bytes: body,
        at: 0,
        budget: bytes.len().saturating_mul(NAME_BYTES_PER_BYTE).max(1 << 20),
    };
    if r.take(4)? != MAGIC || r.take(1)?[0] != VERSION {
        return None;
    }
    let stored = r.text()?;
    if root_key(Path::new(&stored)) != root_key(root) {
        return None;
    }
    let written_at = r.varint()?;
    let count = usize::try_from(r.varint()?).ok()?;
    // A folder record takes at least 4 bytes.
    if count == 0 || count > r.left() / 4 {
        return None;
    }
    let mut tables = Tables::default();
    let mut last_child = vec![NONE; count];
    let mut file_counts = Vec::with_capacity(count);
    // The open folders, deepest last: a record's parent must be on it (depth first).
    let mut open: Vec<u32> = Vec::new();
    for i in 0..count as u32 {
        let parent = r.varint()?;
        let parent = if i == 0 {
            if parent != 0 {
                return None;
            }
            NONE
        } else {
            let p = u32::try_from(parent.checked_sub(1)?).ok()?;
            if p >= i {
                return None;
            }
            while open.last().is_some_and(|&top| top != p) {
                open.pop();
            }
            if open.is_empty() {
                return None;
            }
            p
        };
        let previous = match parent {
            NONE => "",
            p => match last_child[p as usize] {
                NONE => "",
                sibling => tables.folder_name(sibling),
            },
        };
        let name = r.front_coded(previous)?;
        if (i == 0) != name.is_empty() || (i > 0 && !clean(&name)) {
            return None;
        }
        let modified = r.varint()?;
        let files = usize::try_from(r.varint()?).ok()?;
        let folder = tables.push_folder(parent, &name)?;
        if folder != i {
            return None;
        }
        tables.set_modified(folder, modified);
        if parent != NONE {
            last_child[parent as usize] = i;
        }
        open.push(i);
        file_counts.push(files);
    }
    // A file record takes at least 2 bytes.
    let total: usize = file_counts
        .iter()
        .try_fold(0usize, |sum, &n| sum.checked_add(n))?;
    if total > r.left() / 2 {
        return None;
    }
    for (folder, &files) in file_counts.iter().enumerate() {
        let mut previous = String::new();
        for _ in 0..files {
            let name = r.front_coded(&previous)?;
            if !clean(&name) || !tables.push_file(folder as u32, &name) {
                return None;
            }
            previous = name;
        }
    }
    if r.left() != 0 || tables.folder_count() != count {
        return None;
    }
    Some((tables.finish(root, None, false), written_at))
}

/// A name that can only be one entry of one folder.
fn clean(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', '\0'])
}

fn varint(out: &mut Vec<u8>, mut value: u64) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

/// `name` as the bytes it shares with `previous`, then the rest.
fn front_coded(out: &mut Vec<u8>, previous: &str, name: &str) {
    let shared = previous
        .bytes()
        .zip(name.bytes())
        .take_while(|(a, b)| a == b)
        .count();
    varint(out, shared as u64);
    varint(out, (name.len() - shared) as u64);
    out.extend_from_slice(&name.as_bytes()[shared..]);
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    /// Name bytes still allowed ([`NAME_BYTES_PER_BYTE`]).
    budget: usize,
}

impl<'a> Reader<'a> {
    fn left(&self) -> usize {
        self.bytes.len() - self.at
    }

    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self
            .at
            .checked_add(n)
            .filter(|&end| end <= self.bytes.len())?;
        let out = &self.bytes[self.at..end];
        self.at = end;
        Some(out)
    }

    fn varint(&mut self) -> Option<u64> {
        let mut value = 0u64;
        for shift in (0..64).step_by(7) {
            let byte = *self.take(1)?.first()?;
            let bits = u64::from(byte & 0x7f);
            if shift == 63 && bits > 1 {
                return None;
            }
            value |= bits << shift;
            if byte & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    }

    fn text(&mut self) -> Option<String> {
        let len = usize::try_from(self.varint()?).ok()?;
        String::from_utf8(self.take(len)?.to_vec()).ok()
    }

    fn front_coded(&mut self, previous: &str) -> Option<String> {
        let shared = usize::try_from(self.varint()?).ok()?;
        let len = usize::try_from(self.varint()?).ok()?;
        if shared > previous.len() || shared.checked_add(len)? > usize::from(u16::MAX) {
            return None;
        }
        self.budget = self.budget.checked_sub(shared + len)?;
        let mut bytes = Vec::with_capacity(shared + len);
        bytes.extend_from_slice(&previous.as_bytes()[..shared]);
        bytes.extend_from_slice(self.take(len)?);
        String::from_utf8(bytes).ok()
    }
}

#[cfg(test)]
mod tests;
