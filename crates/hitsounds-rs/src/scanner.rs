//! The library scanner (D-195, D-196): the one owner of every library folder's
//! listing. The app polls it each frame, as it does the Songs list. Each folder's walk
//! or check runs on a thread of its own, so a slow network share holds up only itself,
//! and the job worker is never used.
//!
//! On start a folder's saved index is shown at once, then checked against the disk;
//! with no index it is scanned. Scans and checks that change something save the
//! index again.

use eframe::egui::Context;
use hs_session::library::{self, Control, Libraries, LibraryFolder, index};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, mpsc};
use std::time::Duration;

/// What a library folder's row says about it (D-195).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootState {
    Ready,
    /// A first scan or a rescan, with the files found so far.
    Scanning(usize),
    /// A saved listing being checked against the disk.
    Checking,
    /// Stopped by the user with this many files listed.
    Stopped(usize),
}

enum Done {
    /// A saved listing, shown while it is checked.
    Loaded(LibraryFolder),
    /// The listing brought up to date.
    Finished {
        listing: LibraryFolder,
        written_at: u64,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Scan,
    Check,
}

struct Task {
    kind: Kind,
    cancel: Arc<AtomicBool>,
    progress: Arc<AtomicUsize>,
    done: Receiver<Done>,
}

struct Slot {
    root: PathBuf,
    listing: Arc<LibraryFolder>,
    /// When the listing's walk started (ns since 1970); 0 before the first one.
    written_at: u64,
    task: Option<Task>,
    /// Folders files were copied into while a task ran (D-124), refreshed after it.
    queued: Vec<PathBuf>,
}

pub struct Scanner {
    /// Where indexes are saved; `None` keeps them in memory only.
    dir: Option<PathBuf>,
    slots: Vec<Slot>,
    published: Arc<Libraries>,
    swept: bool,
}

impl Scanner {
    pub fn new(dir: Option<PathBuf>) -> Self {
        Self {
            dir,
            slots: Vec::new(),
            published: Arc::default(),
            swept: false,
        }
    }

    /// Every library folder's listing, in the settings' order.
    pub fn listings(&self) -> Arc<Libraries> {
        Arc::clone(&self.published)
    }

    /// What each library folder's row says, in the settings' order.
    pub fn status(&self) -> Vec<RootState> {
        self.slots.iter().map(Slot::state).collect()
    }

    /// Keeps one listing per library folder, in the settings' order: a new folder
    /// loads its saved index and checks it, or is scanned; a removed one is forgotten
    /// and its index deleted (D-196). Call once the settings are loaded.
    pub fn sync(&mut self, roots: &[PathBuf], ctx: &Context) {
        if !self.swept {
            self.swept = true;
            if let Some(dir) = self.dir.clone() {
                let roots = roots.to_vec();
                let _ = std::thread::Builder::new()
                    .name("hitsounds-rs-library-sweep".into())
                    .spawn(move || index::sweep(&dir, &roots));
            }
        }
        if self.slots.len() == roots.len()
            && self
                .slots
                .iter()
                .zip(roots)
                .all(|(slot, root)| slot.root == *root)
        {
            return;
        }
        let mut old = std::mem::take(&mut self.slots);
        for root in roots {
            match old.iter().position(|slot| slot.root == *root) {
                Some(at) => self.slots.push(old.swap_remove(at)),
                None => {
                    let mut slot = Slot {
                        root: root.clone(),
                        listing: Arc::new(LibraryFolder::empty(root)),
                        written_at: 0,
                        task: None,
                        queued: Vec::new(),
                    };
                    slot.start(Kind::Check, None, self.dir.clone(), ctx);
                    self.slots.push(slot);
                }
            }
        }
        for gone in old {
            if let Some(task) = &gone.task {
                task.cancel.store(true, Ordering::Relaxed);
            }
            if let Some(dir) = &self.dir {
                index::forget(dir, &gone.root);
            }
        }
        self.publish();
    }

    /// Takes finished loads, scans and checks. Call every frame.
    pub fn poll(&mut self, ctx: &Context) {
        let mut changed = false;
        let mut scanning = false;
        for slot in &mut self.slots {
            let Some(task) = &slot.task else { continue };
            scanning |= task.kind == Kind::Scan;
            loop {
                match task.done.try_recv() {
                    Ok(Done::Loaded(listing)) => {
                        slot.listing = Arc::new(listing);
                        changed = true;
                    }
                    Ok(Done::Finished {
                        listing,
                        written_at,
                    }) => {
                        slot.listing = Arc::new(listing);
                        slot.written_at = written_at;
                        slot.task = None;
                        changed = true;
                        break;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        slot.task = None;
                        changed = true;
                        break;
                    }
                }
            }
            if slot.task.is_none()
                && let Some(folder) = slot.queued.pop()
            {
                slot.queued.clear();
                slot.start(Kind::Check, Some(folder), self.dir.clone(), ctx);
            }
        }
        if changed {
            self.publish();
        }
        if scanning {
            // The live count on a scanning folder's row (D-195).
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    /// Reads `root`, or every library folder, again from the start (D-195).
    pub fn rescan(&mut self, root: Option<&Path>, ctx: &Context) {
        for slot in &mut self.slots {
            if root.is_none_or(|root| slot.root == root) {
                slot.cancel();
                slot.queued.clear();
                slot.start(Kind::Scan, None, self.dir.clone(), ctx);
            }
        }
    }

    /// Stops `root`'s scan; what it found stays listed (D-195).
    pub fn stop(&mut self, root: &Path) {
        // The task stays, so the stopped listing it sends back still comes in.
        if let Some(task) = self
            .slots
            .iter()
            .find(|slot| slot.root == root)
            .and_then(|slot| slot.task.as_ref())
        {
            task.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Re-reads `folder`, which files were just copied into (D-124), in every library
    /// folder it is under, since library folders can be nested.
    pub fn refresh(&mut self, folder: &Path, ctx: &Context) {
        let folder = plain(folder);
        for slot in &mut self.slots {
            if !hs_core::paths::is_under(&folder, &plain(&slot.root)) {
                continue;
            }
            if slot.task.is_some() {
                slot.queued.push(folder.clone());
            } else {
                slot.start(Kind::Check, Some(folder.clone()), self.dir.clone(), ctx);
            }
        }
    }

    fn publish(&mut self) {
        self.published = Arc::new(self.slots.iter().map(|s| Arc::clone(&s.listing)).collect());
    }

    /// Waits for every running task, for tests.
    #[cfg(test)]
    pub fn settle(&mut self, ctx: &Context) {
        for _ in 0..2000 {
            self.poll(ctx);
            if self
                .slots
                .iter()
                .all(|s| s.task.is_none() && s.queued.is_empty())
            {
                return;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        panic!("the library scanner didn't settle");
    }
}

impl Slot {
    fn state(&self) -> RootState {
        match &self.task {
            Some(task) if task.kind == Kind::Scan => {
                RootState::Scanning(task.progress.load(Ordering::Relaxed))
            }
            Some(_) => RootState::Checking,
            None if self.listing.stopped => RootState::Stopped(self.listing.file_count()),
            None => RootState::Ready,
        }
    }

    fn cancel(&mut self) {
        if let Some(task) = self.task.take() {
            task.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Starts a check of this folder's listing, or a scan when there is nothing to
    /// check, on a thread of its own. A check of a slot that has never been read
    /// first looks for its saved index.
    fn start(&mut self, kind: Kind, force: Option<PathBuf>, dir: Option<PathBuf>, ctx: &Context) {
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(AtomicUsize::new(0));
        let (tx, rx) = mpsc::channel();
        let root = self.root.clone();
        let fresh = self.written_at == 0;
        let current = (!fresh).then(|| (Arc::clone(&self.listing), self.written_at));
        // A check of a folder never read yet may find no index: it is a scan then.
        let shown = if kind == Kind::Check && current.is_none() && !has_index(dir.as_deref(), &root)
        {
            Kind::Scan
        } else {
            kind
        };
        let repaint = ctx.clone();
        let (c, p) = (Arc::clone(&cancel), Arc::clone(&progress));
        let spawned = std::thread::Builder::new()
            .name("hitsounds-rs-library".into())
            .spawn(move || {
                let control = Control {
                    cancel: &c,
                    progress: &p,
                };
                let saved = dir.as_deref();
                let (listing, written_at) = match (kind, current) {
                    (Kind::Check, Some((listing, written_at))) => {
                        check(&listing, written_at, force.as_deref(), saved, &control)
                    }
                    (Kind::Check, None) => match saved.and_then(|dir| index::load(dir, &root)) {
                        Some((listing, written_at)) => {
                            let shown = listing.clone();
                            let _ = tx.send(Done::Loaded(shown));
                            repaint.request_repaint();
                            check(&listing, written_at, force.as_deref(), saved, &control)
                        }
                        None => scan(&root, saved, &control),
                    },
                    (Kind::Scan, _) => scan(&root, saved, &control),
                };
                let _ = tx.send(Done::Finished {
                    listing,
                    written_at,
                });
                repaint.request_repaint();
            });
        if spawned.is_ok() {
            self.task = Some(Task {
                kind: shown,
                cancel,
                progress,
                done: rx,
            });
        }
    }
}

fn has_index(dir: Option<&Path>, root: &Path) -> bool {
    dir.is_some_and(|dir| index::path_for(dir, root).is_file())
}

fn now_ns() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX))
}

/// A full walk, saved unless it was stopped (D-195, D-196).
fn scan(root: &Path, dir: Option<&Path>, control: &Control<'_>) -> (LibraryFolder, u64) {
    // The walk's start: a folder changed while it ran falls in the race window.
    let started = now_ns();
    let listing = library::scan_with(root, control);
    if let Some(dir) = dir {
        let _ = index::save(dir, &listing, started);
    }
    (listing, started)
}

/// A check, saved when something changed. A stopped listing stays stopped and is
/// never saved, so a partial listing can't pass for a whole one (D-195).
fn check(
    old: &LibraryFolder,
    written_at: u64,
    force: Option<&Path>,
    dir: Option<&Path>,
    control: &Control<'_>,
) -> (LibraryFolder, u64) {
    let started = now_ns();
    let checked = library::check(old, written_at, force, control);
    let mut listing = checked.listing;
    listing.stopped |= old.stopped;
    if checked.changed
        && let Some(dir) = dir
    {
        let _ = index::save(dir, &listing, started);
        return (listing, started);
    }
    (listing, written_at)
}

/// A path without the Windows verbatim prefix the worker's `canonicalize` adds.
fn plain(path: &Path) -> PathBuf {
    PathBuf::from(hs_core::paths::strip_verbatim(&path.to_string_lossy()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, files: &[&str]) {
        for f in files {
            let path = root.join(f);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"").unwrap();
        }
    }

    #[test]
    fn a_folder_is_scanned_saved_and_loaded_on_the_next_start() {
        let ctx = Context::default();
        let library = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        write(library.path(), &["a/1.wav", "b/2.wav"]);
        let roots = vec![library.path().to_path_buf()];
        let mut scanner = Scanner::new(Some(cache.path().to_path_buf()));
        scanner.sync(&roots, &ctx);
        assert!(matches!(scanner.status()[0], RootState::Scanning(_)));
        scanner.settle(&ctx);
        assert_eq!(scanner.listings()[0].file_count(), 2);
        assert_eq!(scanner.status(), [RootState::Ready]);
        assert!(index::path_for(cache.path(), library.path()).is_file());
        // The next start checks the saved listing instead of scanning.
        let mut next = Scanner::new(Some(cache.path().to_path_buf()));
        next.sync(&roots, &ctx);
        assert_eq!(next.status(), [RootState::Checking]);
        next.settle(&ctx);
        assert_eq!(next.listings()[0].file_count(), 2);
    }

    #[test]
    fn a_refresh_updates_every_library_folder_it_is_under() {
        let ctx = Context::default();
        let library = tempfile::tempdir().unwrap();
        write(library.path(), &["Pack/Kicks/k1.wav"]);
        let outer = library.path().to_path_buf();
        let inner = outer.join("Pack");
        let mut scanner = Scanner::new(None);
        scanner.sync(&[outer.clone(), inner.clone()], &ctx);
        scanner.settle(&ctx);
        // As if dropped in the same tick as the scan, so only a refresh finds it.
        write(library.path(), &["Pack/Kicks/k2.wav"]);
        for slot in &mut scanner.slots {
            slot.written_at = u64::MAX / 2;
        }
        let kicks = inner.join("Kicks");
        // The worker hands back a canonical (on Windows, verbatim) path.
        let canonical = kicks.canonicalize().unwrap();
        scanner.refresh(&canonical, &ctx);
        scanner.settle(&ctx);
        let listings = scanner.listings();
        assert_eq!(listings[0].file_count(), 2);
        assert_eq!(listings[1].file_count(), 2);
    }

    #[test]
    fn a_stopped_scan_keeps_what_it_found_and_saves_nothing() {
        let ctx = Context::default();
        let library = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        write(library.path(), &["a/1.wav"]);
        let mut scanner = Scanner::new(Some(cache.path().to_path_buf()));
        scanner.sync(&[library.path().to_path_buf()], &ctx);
        let task = scanner.slots[0].task.as_ref().unwrap();
        task.cancel.store(true, Ordering::Relaxed);
        // Keep the task, as Stop would leave its result to come in.
        scanner.settle(&ctx);
        let listing = &scanner.listings()[0];
        if listing.stopped {
            assert_eq!(scanner.status(), [RootState::Stopped(listing.file_count())]);
            assert!(!index::path_for(cache.path(), library.path()).is_file());
        }
    }

    #[test]
    fn a_removed_library_folder_loses_its_index() {
        let ctx = Context::default();
        let library = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        write(library.path(), &["a.wav"]);
        let mut scanner = Scanner::new(Some(cache.path().to_path_buf()));
        scanner.sync(&[library.path().to_path_buf()], &ctx);
        scanner.settle(&ctx);
        assert!(index::path_for(cache.path(), library.path()).is_file());
        scanner.sync(&[], &ctx);
        assert!(scanner.listings().is_empty());
        assert!(!index::path_for(cache.path(), library.path()).is_file());
    }
}
