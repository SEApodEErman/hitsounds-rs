//! The recovery copy of unsaved work (D-131).

use hs_core::Project;
use hs_session::{Session, recovery};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// How long the worker waits for a job before writing a recovery copy (D-131).
pub(super) const AUTOSAVE_IDLE: Duration = Duration::from_secs(3);
/// While jobs keep coming, the copy is written at most this often.
pub(super) const AUTOSAVE_BUSY: Duration = Duration::from_secs(10);

/// The recovery copy of the open project (D-131).
#[derive(Default)]
pub(super) struct Autosave {
    /// The project file the copy is for.
    pub(super) tracked: Option<PathBuf>,
    /// What the copy holds, so an unchanged project isn't written again.
    pub(super) written: Option<Project>,
    /// When the copy was last written, for the busy interval. Cleared once the project
    /// is clean, because no copy is left to protect then.
    pub(super) last: Option<Instant>,
    /// Whether this run wrote the copy. A copy left by an earlier run that the user
    /// didn't restore stays until they discard it or this run writes its own.
    pub(super) ours: bool,
    /// After shutdown, nothing is written.
    pub(super) closed: bool,
}

/// What the recovery copy needs to know of the open session.
pub(super) struct Open<'a> {
    pub(super) file: &'a Path,
    pub(super) dirty: bool,
    pub(super) project: &'a Project,
}

impl<'a> Open<'a> {
    pub(super) fn of(slot: &'a Option<Session>) -> Option<Self> {
        slot.as_ref().map(|session| Self {
            file: session.file(),
            dirty: session.dirty(),
            project: &session.project,
        })
    }
}

impl Autosave {
    /// Keeps the copy of the open project current (D-131): written while it has unsaved
    /// changes, removed once it has none or the user closed it. After a write, a busy
    /// worker (`idle` false) waits [`AUTOSAVE_BUSY`] before the next one; an idle wake
    /// writes at once. `now` is the time of the call.
    pub(super) fn sync(&mut self, dir: &Path, open: Option<Open<'_>>, idle: bool, now: Instant) {
        if self.closed {
            return;
        }
        let current = open.as_ref().map(|open| open.file.to_path_buf());
        if self.tracked != current {
            // Closed or replaced after the save prompt, so its copy is no longer needed.
            if let Some(old) = self.tracked.take().filter(|_| self.ours) {
                recovery::remove(dir, &old);
            }
            *self = Self {
                tracked: current,
                ..Self::default()
            };
        }
        let Some(open) = open else {
            return;
        };
        if !open.dirty {
            if self.written.take().is_some() {
                recovery::remove(dir, open.file);
            }
            // The copy is gone, so the next change gets one at once. Otherwise an edit
            // right after a save would wait out the busy interval of a copy that no
            // longer exists, and an exit in that window would leave none.
            self.last = None;
            return;
        }
        if self.written.as_ref() == Some(open.project)
            || (!idle
                && self
                    .last
                    .is_some_and(|t| now.saturating_duration_since(t) < AUTOSAVE_BUSY))
        {
            return;
        }
        // A failed write leaves the last copy; the next change tries again.
        if recovery::write(dir, open.file, open.project).is_ok() {
            self.written = Some(open.project.clone());
            self.ours = true;
        }
        self.last = Some(now);
    }

    /// Shutdown. The copy is removed only when the user approved the exit or nothing is
    /// unsaved. Otherwise the exit was not the user's decision and the copy stays for
    /// the next run to offer back, so it is first brought up to date: the busy
    /// interval may be holding back the newest edit, and a copy that lags behind loses
    /// it (D-131).
    pub(super) fn finish(
        &mut self,
        dir: &Path,
        open: Option<Open<'_>>,
        approved: bool,
        now: Instant,
    ) {
        let unsaved = open.as_ref().is_some_and(|open| open.dirty);
        if approved || !unsaved {
            if let Some(file) = self.tracked.as_ref().filter(|_| self.ours) {
                recovery::remove(dir, file);
            }
        } else {
            self.sync(dir, open, true, now);
        }
        self.closed = true;
    }
}
