//! Sample library browser (D-45): lists the audio files under the user's library
//! folders. A sample is copied into the project only when it is used. The library is
//! written only when the user drops or pastes files into one of its folders (D-124),
//! and then nothing there is ever replaced.
//!
//! A listing holds every file, with no limit (D-195), as a table of folders and files
//! whose names are packed into one string (D-197). [`index`] saves it compactly so the
//! next start shows it at once and only re-reads folders that changed (D-196).

use std::cmp::Ordering;
use std::collections::HashMap;
use std::ops::Range;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering as Atomic};
use unicode_normalization::UnicodeNormalization;

pub mod index;

const AUDIO: [&str; 4] = ["wav", "ogg", "mp3", "flac"];

/// No folder: the root's parent, a folder with no children, the last of its siblings.
pub const NONE: u32 = u32::MAX;

/// While one folder is read, cancellation is looked at this often (D-195), so a huge
/// flat folder stops promptly too.
const CHECK_EVERY: usize = 256;

/// A folder whose stored time is this close to when its index was written is read
/// again anyway: a file added in the same clock tick as the scan read the folder leaves
/// the folder's time unchanged (D-196).
pub const RACE_WINDOW_NS: u64 = 2_000_000_000;

/// Every library folder's listing, in the order of the settings.
pub type Libraries = Vec<Arc<LibraryFolder>>;

/// One folder of a listing. Folders are stored depth first, the root first, so a
/// folder's descendants are `folders[index + 1 .. subtree_end]` and the files under it
/// are one run of `files` (D-197).
#[derive(Debug, Clone, Copy)]
pub struct Folder {
    /// [`NONE`] for the root.
    pub parent: u32,
    pub first_child: u32,
    pub next_sibling: u32,
    pub subtree_end: u32,
    /// Its own files are `files[first_file .. first_file + file_count]`, and every file
    /// under it is `files[first_file .. first_file + total]`.
    pub first_file: u32,
    pub file_count: u32,
    /// Audio files under it, subfolders included.
    pub total: u32,
    /// Modified time in ns since 1970, read before its entries; 0 when unknown.
    pub modified: u64,
    name: u32,
    lower: u32,
    name_len: u16,
    lower_len: u16,
}

/// One audio file of a listing: its folder and its name (D-197).
#[derive(Debug, Clone, Copy)]
pub struct File {
    pub folder: u32,
    name: u32,
    lower: u32,
    name_len: u16,
    lower_len: u16,
}

/// What a path names in a listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Entry {
    Folder(u32),
    File(u32),
}

/// The audio files under one library folder (D-45, D-197).
#[derive(Debug, Clone)]
pub struct LibraryFolder {
    pub root: PathBuf,
    /// The library folder itself couldn't be read: the operating system's words.
    pub error: Option<String>,
    /// The walk was stopped before the end, so only part of the folder is listed
    /// (D-195).
    pub stopped: bool,
    pub folders: Vec<Folder>,
    pub files: Vec<File>,
    names: String,
    lower: String,
    /// The keysound kits among its folders, for the Browser (D-99).
    pub kits: Vec<crate::keysounds::KitFolder>,
}

pub fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| AUDIO.iter().any(|a| a.eq_ignore_ascii_case(e)))
}

/// A name as search compares it: lowercased, then NFC, so a macOS name stored
/// decomposed matches what is typed (D-197, as D-166 compares names).
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    fold_into(text, &mut out);
    out
}

fn fold_into(text: &str, out: &mut String) {
    if text.is_ascii() {
        out.extend(text.bytes().map(|b| char::from(b.to_ascii_lowercase())));
    } else {
        out.extend(text.to_lowercase().nfc());
    }
}

impl LibraryFolder {
    /// A listing with only its root, for a library folder not read yet.
    pub fn empty(root: &Path) -> Self {
        let mut tables = Tables::default();
        tables.push_folder(NONE, "");
        tables.finish(root, None, false)
    }

    /// A listing built from `/`-separated file paths under `root`, without touching the
    /// disk, with folders and files in natural order as a walk lists them. For tests
    /// and tools.
    pub fn from_paths(root: &Path, paths: impl IntoIterator<Item = String>) -> Self {
        #[derive(Default)]
        struct Node {
            dirs: std::collections::BTreeMap<String, Node>,
            files: Vec<String>,
        }
        let mut top = Node::default();
        for path in paths {
            let mut parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
            let Some(file) = parts.pop() else { continue };
            let mut node = &mut top;
            for part in parts {
                node = node.dirs.entry(part.to_owned()).or_default();
            }
            node.files.push(file.to_owned());
        }
        fn add(tables: &mut Tables, node: &mut Node, index: u32) {
            node.files.sort_by(|a, b| natural_order(a, b));
            for name in &node.files {
                tables.push_file(index, name);
            }
            let mut names: Vec<String> = node.dirs.keys().cloned().collect();
            names.sort_by(|a, b| natural_order(a, b));
            for name in names {
                if let Some(child) = tables.push_folder(index, &name) {
                    add(tables, node.dirs.get_mut(&name).expect("listed"), child);
                }
            }
        }
        let mut tables = Tables::default();
        if let Some(top_index) = tables.push_folder(NONE, "") {
            add(&mut tables, &mut top, top_index);
        }
        tables.finish(root, None, false)
    }

    fn failed(root: &Path, error: String) -> Self {
        let mut tables = Tables::default();
        tables.push_folder(NONE, "");
        tables.finish(root, Some(error), false)
    }

    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    /// A folder's own name; empty for the root.
    pub fn folder_name(&self, folder: u32) -> &str {
        let f = &self.folders[folder as usize];
        &self.names[f.name as usize..f.name as usize + usize::from(f.name_len)]
    }

    /// A folder's name lowercased for search ([`fold`]).
    pub fn folder_lower(&self, folder: u32) -> &str {
        let f = &self.folders[folder as usize];
        &self.lower[f.lower as usize..f.lower as usize + usize::from(f.lower_len)]
    }

    pub fn file_name(&self, file: u32) -> &str {
        let f = &self.files[file as usize];
        &self.names[f.name as usize..f.name as usize + usize::from(f.name_len)]
    }

    /// A file's name lowercased for search ([`fold`]).
    pub fn file_lower(&self, file: u32) -> &str {
        let f = &self.files[file as usize];
        &self.lower[f.lower as usize..f.lower as usize + usize::from(f.lower_len)]
    }

    /// A folder's direct subfolders, in natural order.
    pub fn children(&self, folder: u32) -> impl Iterator<Item = u32> + '_ {
        let first = self.folders[folder as usize].first_child;
        std::iter::successors((first != NONE).then_some(first), move |&c| {
            let next = self.folders[c as usize].next_sibling;
            (next != NONE).then_some(next)
        })
    }

    /// A folder's own files, in natural order.
    pub fn own_files(&self, folder: u32) -> Range<u32> {
        let f = &self.folders[folder as usize];
        f.first_file..f.first_file + f.file_count
    }

    /// Every file under a folder, its subfolders' included.
    pub fn files_beneath(&self, folder: u32) -> Range<u32> {
        let f = &self.folders[folder as usize];
        f.first_file..f.first_file + f.total
    }

    /// A folder's path from the root, `/`-separated; empty for the root.
    pub fn folder_relative(&self, folder: u32) -> String {
        let mut parts = Vec::new();
        let mut at = folder;
        while at != 0 && at != NONE {
            parts.push(self.folder_name(at));
            at = self.folders[at as usize].parent;
        }
        parts.reverse();
        parts.join("/")
    }

    /// A folder's lowercased path from the root, for search.
    pub fn folder_lower_relative(&self, folder: u32) -> String {
        let mut parts = Vec::new();
        let mut at = folder;
        while at != 0 && at != NONE {
            parts.push(self.folder_lower(at));
            at = self.folders[at as usize].parent;
        }
        parts.reverse();
        parts.join("/")
    }

    pub fn folder_path(&self, folder: u32) -> PathBuf {
        let mut parts = Vec::new();
        let mut at = folder;
        while at != 0 && at != NONE {
            parts.push(self.folder_name(at));
            at = self.folders[at as usize].parent;
        }
        let mut path = self.root.clone();
        for part in parts.iter().rev() {
            path.push(part);
        }
        path
    }

    pub fn file_path(&self, file: u32) -> PathBuf {
        let mut path = self.folder_path(self.files[file as usize].folder);
        path.push(self.file_name(file));
        path
    }

    pub fn entry_path(&self, entry: Entry) -> PathBuf {
        match entry {
            Entry::Folder(folder) => self.folder_path(folder),
            Entry::File(file) => self.file_path(file),
        }
    }

    /// What `path` names in this listing, if it is under the root and listed. Names
    /// match exactly, or ignoring case on Windows, where the file system does (D-165).
    pub fn find(&self, path: &Path) -> Option<Entry> {
        let parts = relative_parts(&self.root, path)?;
        let mut folder = 0u32;
        for (i, part) in parts.iter().enumerate() {
            let last = i + 1 == parts.len();
            if let Some(child) = self
                .children(folder)
                .find(|&c| same_name(self.folder_name(c), part))
            {
                if last {
                    return Some(Entry::Folder(child));
                }
                folder = child;
                continue;
            }
            if last {
                return self
                    .own_files(folder)
                    .find(|&f| same_name(self.file_name(f), part))
                    .map(Entry::File);
            }
            return None;
        }
        Some(Entry::Folder(0))
    }

    /// Whether `other` lists the same folders, times and files.
    fn same_as(&self, other: &Self) -> bool {
        self.folders.len() == other.folders.len()
            && self.files.len() == other.files.len()
            && (0..self.folders.len() as u32).all(|i| {
                let (a, b) = (&self.folders[i as usize], &other.folders[i as usize]);
                a.parent == b.parent
                    && a.modified == b.modified
                    && a.file_count == b.file_count
                    && self.folder_name(i) == other.folder_name(i)
            })
            && (0..self.files.len() as u32).all(|i| self.file_name(i) == other.file_name(i))
    }
}

/// The names of `path` under `root`, or `None` when it isn't under it. The Windows
/// verbatim prefix is ignored on both, and case on Windows (D-165).
fn relative_parts(root: &Path, path: &Path) -> Option<Vec<String>> {
    let parts = |p: &Path| -> Vec<String> {
        let text = p.to_string_lossy();
        PathBuf::from(hs_core::paths::strip_verbatim(&text))
            .components()
            .filter(|c| !matches!(c, Component::CurDir))
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect()
    };
    let (root, path) = (parts(root), parts(path));
    if path.len() < root.len() || !root.iter().zip(&path).all(|(a, b)| same_name(a, b)) {
        return None;
    }
    Some(path[root.len()..].to_vec())
}

fn same_name(a: &str, b: &str) -> bool {
    a == b
        || (cfg!(windows)
            && if a.is_ascii() && b.is_ascii() {
                a.eq_ignore_ascii_case(b)
            } else {
                a.to_lowercase() == b.to_lowercase()
            })
}

/// The tables a listing is built in: folders depth first, each folder's files after it
/// and before its subfolders' (D-197).
#[derive(Default)]
pub(crate) struct Tables {
    folders: Vec<Folder>,
    files: Vec<File>,
    names: String,
    lower: String,
}

impl Tables {
    /// Packs a name into both strings; `None` when it doesn't fit a span.
    fn intern(&mut self, name: &str) -> Option<(u32, u16, u32, u16)> {
        let name_len = u16::try_from(name.len()).ok()?;
        let start = u32::try_from(self.names.len()).ok()?;
        let lower_start = u32::try_from(self.lower.len()).ok()?;
        fold_into(name, &mut self.lower);
        let Ok(lower_len) = u16::try_from(self.lower.len() - lower_start as usize) else {
            self.lower.truncate(lower_start as usize);
            return None;
        };
        if u32::try_from(self.names.len() + name.len()).is_err()
            || u32::try_from(self.lower.len()).is_err()
        {
            self.lower.truncate(lower_start as usize);
            return None;
        }
        self.names.push_str(name);
        Some((start, name_len, lower_start, lower_len))
    }

    /// A folder's name, for the index's front coding.
    pub(crate) fn folder_name(&self, folder: u32) -> &str {
        let f = &self.folders[folder as usize];
        &self.names[f.name as usize..f.name as usize + usize::from(f.name_len)]
    }

    pub(crate) fn folder_count(&self) -> usize {
        self.folders.len()
    }

    pub(crate) fn file_count(&self) -> usize {
        self.files.len()
    }

    /// Adds a folder under `parent` ([`NONE`] for the root); `None` when its name
    /// doesn't fit.
    pub(crate) fn push_folder(&mut self, parent: u32, name: &str) -> Option<u32> {
        let index = u32::try_from(self.folders.len())
            .ok()
            .filter(|&i| i != NONE)?;
        let (name, name_len, lower, lower_len) = self.intern(name)?;
        self.folders.push(Folder {
            parent,
            first_child: NONE,
            next_sibling: NONE,
            subtree_end: index + 1,
            first_file: 0,
            file_count: 0,
            total: 0,
            modified: 0,
            name,
            lower,
            name_len,
            lower_len,
        });
        Some(index)
    }

    pub(crate) fn set_modified(&mut self, folder: u32, modified: u64) {
        self.folders[folder as usize].modified = modified;
    }

    /// Adds a file to `folder`, which must be the last folder with files so far.
    pub(crate) fn push_file(&mut self, folder: u32, name: &str) -> bool {
        if u32::try_from(self.files.len() + 1).is_err() {
            return false;
        }
        let Some((name, name_len, lower, lower_len)) = self.intern(name) else {
            return false;
        };
        self.files.push(File {
            folder,
            name,
            lower,
            name_len,
            lower_len,
        });
        true
    }

    /// Links siblings, counts files and closes subtrees. Folders must be depth first
    /// with each parent before its children, and files grouped by folder in that order.
    pub(crate) fn finish(
        mut self,
        root: &Path,
        error: Option<String>,
        stopped: bool,
    ) -> LibraryFolder {
        let count = self.folders.len();
        let mut own = vec![0u32; count];
        for file in &self.files {
            own[file.folder as usize] += 1;
        }
        let mut next_file = 0u32;
        let mut last_child = vec![NONE; count];
        for (i, &files) in own.iter().enumerate() {
            let folder = &mut self.folders[i];
            folder.first_file = next_file;
            folder.file_count = files;
            folder.total = files;
            folder.first_child = NONE;
            folder.next_sibling = NONE;
            folder.subtree_end = i as u32 + 1;
            next_file += files;
            let parent = folder.parent;
            if parent != NONE {
                let p = parent as usize;
                match last_child[p] {
                    NONE => self.folders[p].first_child = i as u32,
                    prev => self.folders[prev as usize].next_sibling = i as u32,
                }
                last_child[p] = i as u32;
            }
        }
        for i in (1..count).rev() {
            let (total, end) = (self.folders[i].total, self.folders[i].subtree_end);
            let p = self.folders[i].parent as usize;
            self.folders[p].total += total;
            self.folders[p].subtree_end = self.folders[p].subtree_end.max(end);
        }
        let mut listing = LibraryFolder {
            root: root.to_path_buf(),
            error,
            stopped,
            folders: self.folders,
            files: self.files,
            names: self.names,
            lower: self.lower,
            kits: Vec::new(),
        };
        listing.kits = crate::keysounds::kit_folders(&listing);
        listing
    }
}

/// Stop and progress for a walk that runs off the UI thread (D-195).
pub struct Control<'a> {
    pub cancel: &'a AtomicBool,
    /// Files listed so far, for *Scanning… N files*.
    pub progress: &'a AtomicUsize,
}

static NOT_CANCELLED: AtomicBool = AtomicBool::new(false);
static UNWATCHED: AtomicUsize = AtomicUsize::new(0);

impl Control<'static> {
    /// A walk nobody stops or watches.
    pub fn none() -> Self {
        Self {
            cancel: &NOT_CANCELLED,
            progress: &UNWATCHED,
        }
    }
}

impl Control<'_> {
    fn cancelled(&self) -> bool {
        self.cancel.load(Atomic::Relaxed)
    }
}

/// Reads every audio file under `root` (D-195).
pub fn scan(root: &Path) -> LibraryFolder {
    scan_with(root, &Control::none())
}

/// [`scan`] that can be stopped and watched.
pub fn scan_with(root: &Path, control: &Control<'_>) -> LibraryFolder {
    build(root, None, control).0
}

/// A listing brought up to date against the disk, and whether it differs from the
/// one it was checked from (so its index should be written again).
pub struct Checked {
    pub listing: LibraryFolder,
    pub changed: bool,
}

/// Checks `old`, loaded from an index written at `written_at` (ns since 1970), against
/// the disk (D-196), in a check that started at `started` (the time a rewritten index
/// would carry). Every folder's time is read; folders whose time changed, or that fall
/// in the race window, are read again, and so is every folder in `force` (folders
/// something was just copied into, D-124).
pub fn check(
    old: &LibraryFolder,
    written_at: u64,
    started: u64,
    force: &[PathBuf],
    control: &Control<'_>,
) -> Checked {
    let force = force
        .iter()
        .filter_map(|path| match old.find(path) {
            Some(Entry::Folder(folder)) => Some(folder),
            Some(Entry::File(file)) => Some(old.files[file as usize].folder),
            // A folder that isn't listed yet: its nearest listed parent finds it.
            None => path.ancestors().skip(1).find_map(|p| match old.find(p) {
                Some(Entry::Folder(folder)) => Some(folder),
                _ => None,
            }),
        })
        .collect();
    let (listing, changed) = build(
        &old.root,
        Some(Old {
            listing: old,
            written_at,
            started,
            force,
        }),
        control,
    );
    Checked { listing, changed }
}

struct Old<'a> {
    listing: &'a LibraryFolder,
    written_at: u64,
    /// When this check started: an index rewritten now carries this time.
    started: u64,
    force: std::collections::HashSet<u32>,
}

struct Walk<'a, 'c> {
    tables: Tables,
    control: &'a Control<'c>,
    old: Option<Old<'a>>,
    stopped: bool,
    /// A folder in the race window was read again, so the index should be rewritten
    /// with a newer time even if nothing changed.
    raced: bool,
    /// The library folder itself couldn't be listed during a check.
    root_error: Option<std::io::Error>,
}

fn build(root: &Path, old: Option<Old<'_>>, control: &Control<'_>) -> (LibraryFolder, bool) {
    // The root follows a link, so a library folder that is itself a link works; nothing
    // under it does (D-196).
    let meta = match std::fs::metadata(root) {
        Ok(meta) if meta.is_dir() => meta,
        Ok(_) => {
            let error = format!("{}: not a folder", root.display());
            return (LibraryFolder::failed(root, error), false);
        }
        // The index stays on disk, so a drive plugged back in opens at once (D-196).
        Err(e) => {
            return (
                LibraryFolder::failed(root, format!("{}: {e}", root.display())),
                false,
            );
        }
    };
    let mut walk = Walk {
        tables: Tables::default(),
        control,
        old,
        stopped: false,
        raced: false,
        root_error: None,
    };
    let Some(top) = walk.tables.push_folder(NONE, "") else {
        return (LibraryFolder::empty(root), false);
    };
    walk.tables.set_modified(top, modified(&meta));
    let error = if walk.old.is_some() {
        walk.check_folder(root, top, 0);
        walk.root_error
            .take()
            .map(|e| format!("{}: {e}", root.display()))
    } else {
        walk.read_folder(root, top)
            .err()
            .map(|e| format!("{}: {e}", root.display()))
    };
    let Walk {
        tables,
        old,
        stopped,
        raced,
        ..
    } = walk;
    // A library folder that can't be listed keeps its saved index: nothing changed
    // that a later check can't see (D-196).
    let failed = error.is_some();
    let listing = tables.finish(root, error, stopped);
    let changed = !failed && old.is_some_and(|old| raced || !listing.same_as(old.listing));
    (listing, changed)
}

impl Walk<'_, '_> {
    /// Lists a folder from the disk and walks its subfolders the same way.
    fn read_folder(&mut self, path: &Path, folder: u32) -> std::io::Result<()> {
        let Some(entries) = read_entries(path, self.control)? else {
            self.stopped = true;
            return Ok(());
        };
        for name in &entries.files {
            self.tables.push_file(folder, name);
        }
        self.control
            .progress
            .store(self.tables.file_count(), Atomic::Relaxed);
        for name in &entries.dirs {
            if self.stopped || self.control.cancelled() {
                self.stopped = true;
                return Ok(());
            }
            let sub = path.join(name);
            // Read before its entries, so a file added meanwhile leaves a newer time.
            // Swapped for a link since it was listed: left out.
            let Ok(meta) = std::fs::symlink_metadata(&sub) else {
                continue;
            };
            if !meta.is_dir() {
                continue;
            }
            let Some(child) = self.tables.push_folder(folder, name) else {
                continue;
            };
            self.tables.set_modified(child, modified(&meta));
            // An unreadable subfolder is listed empty rather than failing the library.
            let _ = self.read_folder(&sub, child);
        }
        Ok(())
    }

    /// Brings one folder of the old listing up to date: kept as it was when its time
    /// hasn't changed, read again when it has (D-196). `folder` is its new index, with
    /// its current time already set.
    fn check_folder(&mut self, path: &Path, folder: u32, old_folder: u32) {
        let Some(old) = &self.old else { return };
        let (listing, written_at, started) = (old.listing, old.written_at, old.started);
        let forced = old.force.contains(&old_folder);
        if self.control.cancelled() {
            self.stopped = true;
            return;
        }
        let stored = listing.folders[old_folder as usize].modified;
        let now = self.tables.folders[folder as usize].modified;
        let raced = stored == 0 || stored.saturating_add(RACE_WINDOW_NS) >= written_at;
        if now == stored && !raced && !forced {
            for file in listing.own_files(old_folder) {
                self.tables.push_file(folder, listing.file_name(file));
            }
            self.control
                .progress
                .store(self.tables.file_count(), Atomic::Relaxed);
            for old_child in listing.children(old_folder) {
                // A stop ends the check here rather than visiting every sibling left.
                if self.stopped || self.control.cancelled() {
                    self.stopped = true;
                    return;
                }
                let name = listing.folder_name(old_child);
                let sub = path.join(name);
                // Gone, or now a link: it drops out.
                let Ok(meta) = std::fs::symlink_metadata(&sub) else {
                    continue;
                };
                if !meta.is_dir() {
                    continue;
                }
                let Some(child) = self.tables.push_folder(folder, name) else {
                    continue;
                };
                self.tables.set_modified(child, modified(&meta));
                self.check_folder(&sub, child, old_child);
            }
            return;
        }
        // A rewrite moves the folder out of the window only when its time is far enough
        // before this check. A time in the future (clock skew, a NAS, an archive's
        // dates) or none at all keeps it in the window whatever the index says, so it
        // is read again each check but never forces a rewrite on every start.
        self.raced |= raced && stored != 0 && stored.saturating_add(RACE_WINDOW_NS) < started;
        let entries = match read_entries(path, self.control) {
            Ok(Some(entries)) => entries,
            Ok(None) => {
                self.stopped = true;
                return;
            }
            Err(e) => {
                // The library folder itself: an error to show, not an empty listing to
                // save over the good one.
                if old_folder == 0 {
                    self.root_error = Some(e);
                }
                return;
            }
        };
        for name in &entries.files {
            self.tables.push_file(folder, name);
        }
        // Names compare exactly, so a case-only rename shows its new name.
        let known: HashMap<&str, u32> = listing
            .children(old_folder)
            .map(|c| (listing.folder_name(c), c))
            .collect();
        for name in &entries.dirs {
            if self.control.cancelled() {
                self.stopped = true;
                return;
            }
            let sub = path.join(name);
            let Ok(meta) = std::fs::symlink_metadata(&sub) else {
                continue;
            };
            if !meta.is_dir() {
                continue;
            }
            let Some(child) = self.tables.push_folder(folder, name) else {
                continue;
            };
            self.tables.set_modified(child, modified(&meta));
            match known.get(name.as_str()) {
                Some(&old_child) => self.check_folder(&sub, child, old_child),
                None => {
                    let _ = self.read_folder(&sub, child);
                }
            }
        }
    }
}

fn modified(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX))
}

/// One folder's audio files and subfolders, each in natural order.
struct Entries {
    files: Vec<String>,
    dirs: Vec<String>,
}

/// Reads one folder; `None` when the walk was cancelled meanwhile. Skipped (D-195):
/// names that aren't UTF-8, folders whose names start with `.`, on Windows folders that
/// are both Hidden and System, and links, which are never followed.
fn read_entries(dir: &Path, control: &Control<'_>) -> std::io::Result<Option<Entries>> {
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    for (n, entry) in std::fs::read_dir(dir)?.enumerate() {
        if n % CHECK_EVERY == 0 && control.cancelled() {
            return Ok(None);
        }
        let Ok(entry) = entry else { continue };
        // `file_type` doesn't follow links, so linked folders can't loop the walk.
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if kind.is_dir() {
            if !name.starts_with('.') && !hidden_system(&entry) {
                dirs.push(name);
            }
        } else if kind.is_file() && is_audio(Path::new(&name)) {
            files.push(name);
        }
    }
    files.sort_by(|a, b| natural_order(a, b));
    dirs.sort_by(|a, b| natural_order(a, b));
    Ok(Some(Entries { files, dirs }))
}

#[cfg(windows)]
fn hidden_system(entry: &std::fs::DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN_SYSTEM: u32 = 0x2 | 0x4;
    entry
        .metadata()
        .is_ok_and(|m| m.file_attributes() & HIDDEN_SYSTEM == HIDDEN_SYSTEM)
}

#[cfg(not(windows))]
fn hidden_system(_: &std::fs::DirEntry) -> bool {
    false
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
        let name = file
            .file_name()
            .ok_or_else(|| format!("{}: no file name", file.display()))?;
        let stem = Path::new(name)
            .file_stem()
            .unwrap_or(name)
            .to_string_lossy()
            .into_owned();
        let extension = Path::new(name)
            .extension()
            .map(|e| e.to_string_lossy().into_owned());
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
                    if candidate.is_file()
                        && same_bytes(file, &candidate).map_err(io(&candidate))?
                    {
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
                let end = rest
                    .find(|ch: char| ch.is_ascii_digit() != digit)
                    .unwrap_or(rest.len());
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

/// [`natural_key`]'s order for two names, without allocating (D-197), so the Browser
/// can merge a folder's subfolders and files as it builds rows. Letters are lowercased
/// one at a time, so a Greek capital sigma at the end of a word compares as `σ`, where
/// `natural_key` would make it `ς`; the walk and the Browser both use this order, so
/// they agree with each other.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (Runs(a), Runs(b));
    loop {
        match (x.next(), y.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(p), Some(q)) => {
                let order = match (p, q) {
                    (Run::Number(v, n), Run::Number(w, m)) => {
                        v.len().cmp(&w.len()).then(v.cmp(w)).then(n.cmp(&m))
                    }
                    (Run::Number(..), Run::Text(_)) => Ordering::Less,
                    (Run::Text(_), Run::Number(..)) => Ordering::Greater,
                    (Run::Text(s), Run::Text(t)) => s
                        .chars()
                        .flat_map(char::to_lowercase)
                        .cmp(t.chars().flat_map(char::to_lowercase)),
                };
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

/// [`natural_cmp`], then the bytes, so names equal but for case keep a fixed order.
pub fn natural_order(a: &str, b: &str) -> Ordering {
    natural_cmp(a, b).then_with(|| a.cmp(b))
}

enum Run<'a> {
    /// Digits without leading zeros, and the run's full length.
    Number(&'a str, usize),
    Text(&'a str),
}

struct Runs<'a>(&'a str);

impl<'a> Iterator for Runs<'a> {
    type Item = Run<'a>;

    fn next(&mut self) -> Option<Run<'a>> {
        let c = self.0.chars().next()?;
        let digit = c.is_ascii_digit();
        let end = self
            .0
            .find(|ch: char| ch.is_ascii_digit() != digit)
            .unwrap_or(self.0.len());
        let (run, tail) = self.0.split_at(end);
        self.0 = tail;
        Some(if digit {
            Run::Number(run.trim_start_matches('0'), run.len())
        } else {
            Run::Text(run)
        })
    }
}

#[cfg(test)]
mod tests;
