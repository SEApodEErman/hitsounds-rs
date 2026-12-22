//! The library scanner (D-195, D-196): the one owner of every library folder's
//! listing. The app polls it each frame, as it does the Songs list. Each folder's walk
//! or check runs on a thread of its own, so a slow network share holds up only itself,
//! and the job worker is never used.
//!
//! On start a folder's saved index is shown at once, then checked against the disk;
//! with no index it is scanned. Scans and checks that change something save the
//! index again.

use eframe::egui::Context;
use hs_session::library_folders::{self, Control, Libraries, LibraryFolder, index};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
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

struct Task {
    /// A full walk is running, rather than a check: set by the thread itself when a
    /// saved index turns out to be missing or damaged, so the row shows the count and
    /// Stop (D-195).
    scanning: Arc<AtomicBool>,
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
    /// Folders files were copied into while a task ran (D-124), all refreshed after it.
    queued: Vec<PathBuf>,
}

pub struct Scanner {
    /// Where indexes are saved; `None` keeps them in memory only.
    dir: Option<PathBuf>,
    slots: Vec<Slot>,
    published: Arc<Libraries>,
    swept: bool,
    /// Held for every index write and delete, so a removed folder's index can't be
    /// written back by a walk that was finishing as it was removed (D-196).
    disk: Arc<Mutex<()>>,
    /// The library folders in the settings now. A delete checks it under `disk`, so a
    /// folder removed and added back at once keeps the index its new walk saves.
    live: Arc<Mutex<HashSet<PathBuf>>>,
    /// The sweep and index deletes, running off the UI thread.
    chores: Vec<std::thread::JoinHandle<()>>,
}

impl Scanner {
    pub fn new(dir: Option<PathBuf>) -> Self {
        Self {
            dir,
            slots: Vec::new(),
            published: Arc::default(),
            swept: false,
            disk: Arc::default(),
            live: Arc::default(),
            chores: Vec::new(),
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
                // Only indexes older than this: one saved for a folder added meanwhile
                // stays.
                let started = std::time::SystemTime::now();
                let disk = Arc::clone(&self.disk);
                let chore = std::thread::Builder::new()
                    .name("hitsounds-rs-library-sweep".into())
                    .spawn(move || {
                        let _held = disk.lock();
                        index::sweep(&dir, &roots, started);
                    });
                self.chores.extend(chore);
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
        *self.live.lock().unwrap_or_else(PoisonError::into_inner) = roots.iter().cloned().collect();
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
                    slot.start(false, Vec::new(), self.dir.clone(), &self.disk, ctx);
                    self.slots.push(slot);
                }
            }
        }
        for mut gone in old {
            // Cancelled first: a walk that hasn't saved yet then never will.
            gone.cancel();
            if let Some(dir) = self.dir.clone() {
                let disk = Arc::clone(&self.disk);
                let live = Arc::clone(&self.live);
                let chore = std::thread::Builder::new()
                    .name("hitsounds-rs-library-forget".into())
                    .spawn(move || {
                        let _held = disk.lock();
                        // Added back meanwhile: its index is the new walk's to keep.
                        let back = live
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .contains(&gone.root);
                        if !back {
                            index::forget(&dir, &gone.root);
                        }
                    });
                self.chores.extend(chore);
            }
        }
        self.publish();
    }

    /// Takes finished loads, scans and checks. Call every frame.
    pub fn poll(&mut self, ctx: &Context) {
        self.chores.retain(|chore| !chore.is_finished());
        let mut changed = false;
        let mut scanning = false;
        for slot in &mut self.slots {
            let Some(task) = &slot.task else { continue };
            scanning |= task.scanning.load(Ordering::Relaxed);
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
            if slot.task.is_none() && !slot.queued.is_empty() {
                let force = std::mem::take(&mut slot.queued);
                slot.start(false, force, self.dir.clone(), &self.disk, ctx);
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
                slot.start(true, Vec::new(), self.dir.clone(), &self.disk, ctx);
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
                if !slot.queued.contains(&folder) {
                    slot.queued.push(folder.clone());
                }
            } else {
                let force = vec![folder.clone()];
                slot.start(false, force, self.dir.clone(), &self.disk, ctx);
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
                for chore in self.chores.drain(..) {
                    let _ = chore.join();
                }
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
            Some(task) if task.scanning.load(Ordering::Relaxed) => {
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

    /// Starts a walk of this folder on a thread of its own: a full one with `rescan`,
    /// else a check of its listing with `force` read again. A folder never read yet
    /// first looks for its saved index, and is walked in full when there is none.
    fn start(
        &mut self,
        rescan: bool,
        force: Vec<PathBuf>,
        dir: Option<PathBuf>,
        disk: &Arc<Mutex<()>>,
        ctx: &Context,
    ) {
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(AtomicUsize::new(0));
        let scanning = Arc::new(AtomicBool::new(rescan));
        let (tx, rx) = mpsc::channel();
        let root = self.root.clone();
        let current = (self.written_at != 0).then(|| (Arc::clone(&self.listing), self.written_at));
        let repaint = ctx.clone();
        let (c, p, s) = (
            Arc::clone(&cancel),
            Arc::clone(&progress),
            Arc::clone(&scanning),
        );
        let disk = Arc::clone(disk);
        let spawned = std::thread::Builder::new()
            .name("hitsounds-rs-library".into())
            .spawn(move || {
                let control = Control {
                    cancel: &c,
                    progress: &p,
                };
                let saver = Saver {
                    dir: dir.as_deref(),
                    disk: &disk,
                    control: &control,
                };
                let (listing, written_at) = match current {
                    _ if rescan => scan(&root, &saver),
                    Some((listing, written_at)) => check(&listing, written_at, &force, &saver),
                    None => match saver.dir.and_then(|dir| index::load(dir, &root)) {
                        Some((listing, written_at)) => {
                            let _ = tx.send(Done::Loaded(listing.clone()));
                            repaint.request_repaint();
                            check(&listing, written_at, &force, &saver)
                        }
                        // No index, or a damaged one: a full walk, shown as one.
                        None => {
                            s.store(true, Ordering::Relaxed);
                            repaint.request_repaint();
                            scan(&root, &saver)
                        }
                    },
                };
                let _ = tx.send(Done::Finished {
                    listing,
                    written_at,
                });
                repaint.request_repaint();
            });
        if spawned.is_ok() {
            self.task = Some(Task {
                scanning,
                cancel,
                progress,
                done: rx,
            });
        }
    }
}

/// Where and how a walk saves its index.
struct Saver<'a> {
    dir: Option<&'a Path>,
    disk: &'a Mutex<()>,
    control: &'a Control<'a>,
}

impl Saver<'_> {
    /// Saves `listing`, unless the walk was cancelled: by a rescan, which saves its
    /// own, or by removing the folder, whose index must stay deleted (D-196).
    fn save(&self, listing: &LibraryFolder, written_at: u64) {
        let Some(dir) = self.dir else { return };
        let _held = self.disk.lock();
        if !self.control.cancel.load(Ordering::Relaxed) {
            let _ = index::save(dir, listing, written_at);
        }
    }
}

fn now_ns() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(u64::MAX))
}

/// A full walk, saved unless it was stopped (D-195, D-196).
fn scan(root: &Path, saver: &Saver<'_>) -> (LibraryFolder, u64) {
    // The walk's start: a folder changed while it ran falls in the race window.
    let started = now_ns();
    let listing = library_folders::scan_with(root, saver.control);
    saver.save(&listing, started);
    (listing, started)
}

/// A check, saved when something changed. A stopped listing stays stopped and is
/// never saved, so a partial listing can't pass for a whole one (D-195).
fn check(
    old: &LibraryFolder,
    written_at: u64,
    force: &[PathBuf],
    saver: &Saver<'_>,
) -> (LibraryFolder, u64) {
    let started = now_ns();
    let checked = library_folders::check(old, written_at, started, force, saver.control);
    let mut listing = checked.listing;
    listing.stopped |= old.stopped;
    if checked.changed {
        saver.save(&listing, started);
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
        // It looks for an index first; finding none, it walks and says so.
        assert!(matches!(
            scanner.status()[0],
            RootState::Checking | RootState::Scanning(_)
        ));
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
        // As if dropped in the same tick as the scan read the folder, so only a forced
        // re-read finds it.
        write(library.path(), &["Pack/Kicks/k2.wav"]);
        let kicks = inner.join("Kicks");
        same_tick(&mut scanner, &kicks);
        // The worker hands back the folder as the library spells it
        // (`worker::as_library_has_it`), never canonical: on macOS the temp folder's
        // canonical form is under `/private`, which no root here is.
        scanner.refresh(&kicks, &ctx);
        scanner.settle(&ctx);
        let listings = scanner.listings();
        assert_eq!(listings[0].file_count(), 2);
        assert_eq!(listings[1].file_count(), 2);
    }

    /// Makes every listing trust `folder`'s current time as the one it was read at, and
    /// every index look long settled, so a check re-reads it only when forced.
    fn same_tick(scanner: &mut Scanner, folder: &Path) {
        let time = std::fs::metadata(folder)
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos() as u64;
        for slot in &mut scanner.slots {
            let listing = Arc::make_mut(&mut slot.listing);
            if let Some(hs_session::library_folders::Entry::Folder(f)) = listing.find(folder) {
                listing.folders[f as usize].modified = time;
            }
            let newest = listing.folders.iter().map(|f| f.modified).max().unwrap();
            slot.written_at = newest + 10 * hs_session::library_folders::RACE_WINDOW_NS;
        }
    }

    #[test]
    fn refreshes_asked_for_during_a_walk_all_happen_after_it() {
        let ctx = Context::default();
        let library = tempfile::tempdir().unwrap();
        write(library.path(), &["A/a1.wav", "B/b1.wav"]);
        let root = library.path().to_path_buf();
        let mut scanner = Scanner::new(None);
        scanner.sync(std::slice::from_ref(&root), &ctx);
        scanner.settle(&ctx);
        write(library.path(), &["A/a2.wav", "B/b2.wav"]);
        same_tick(&mut scanner, &root.join("A"));
        same_tick(&mut scanner, &root.join("B"));
        // A walk is running: both drops wait for it, and neither is lost.
        scanner.rescan(None, &ctx);
        scanner.slots[0]
            .task
            .as_ref()
            .unwrap()
            .cancel
            .store(true, Ordering::Relaxed);
        scanner.refresh(&root.join("A"), &ctx);
        scanner.refresh(&root.join("B"), &ctx);
        scanner.refresh(&root.join("B"), &ctx);
        assert_eq!(scanner.slots[0].queued.len(), 2);
        scanner.settle(&ctx);
        assert_eq!(scanner.listings()[0].file_count(), 4);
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
        scanner.settle(&ctx);
        assert!(scanner.listings().is_empty());
        assert!(!index::path_for(cache.path(), library.path()).is_file());
    }

    #[test]
    fn a_folder_removed_and_added_back_at_once_keeps_its_index() {
        let ctx = Context::default();
        let library = tempfile::tempdir().unwrap();
        let cache = tempfile::tempdir().unwrap();
        write(library.path(), &["a.wav"]);
        let roots = vec![library.path().to_path_buf()];
        let mut scanner = Scanner::new(Some(cache.path().to_path_buf()));
        scanner.sync(&roots, &ctx);
        scanner.settle(&ctx);
        // An index long settled, so the check after adding it back writes nothing.
        let listing = Arc::clone(&scanner.listings()[0]);
        let newest = listing.folders.iter().map(|f| f.modified).max().unwrap();
        let settled = newest + 10 * hs_session::library_folders::RACE_WINDOW_NS;
        index::save(cache.path(), &listing, settled).unwrap();
        // The delete is held up until the folder is back and checked, as a slow disk
        // would hold it.
        let disk = Arc::clone(&scanner.disk);
        let held = disk.lock();
        scanner.sync(&[], &ctx);
        scanner.sync(&roots, &ctx);
        for _ in 0..2000 {
            scanner.poll(&ctx);
            if scanner.slots[0].task.is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        drop(held);
        scanner.settle(&ctx);
        assert_eq!(scanner.listings()[0].file_count(), 1);
        assert!(index::path_for(cache.path(), library.path()).is_file());
    }
}
