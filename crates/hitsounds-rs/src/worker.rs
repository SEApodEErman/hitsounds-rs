//! Disk, decoding, and audio schedule rebuilds run here (D-48, D-55).

#[cfg(not(windows))]
use crate::file_dialog;
use crate::{
    export_view::{ExportReview, LineDiff},
    i18n,
    platform::Owner,
};
use eframe::egui::Context;
use hs_core::ChannelId;
use hs_session::{Clock, Levels, Session, Transport, recovery, separation::Request};
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, Sender},
    },
    thread,
};

mod autosave;
mod drums_model;
mod folders;
mod import_view;
mod job;
mod run;
mod snapshot;
mod state;
use autosave::AUTOSAVE_IDLE;
pub use drums_model::made_model;
#[cfg(test)]
pub use drums_model::runtime_lib_name;
use folders::recovery_folder;
pub use folders::{config_folder, local_folder, settings_file, songs_cache, templates_folder};
pub use import_view::{HsImportView, HsRowView, ImportView};
pub use job::{Busy, Job, TemplateSource};
pub use snapshot::{
    ProjectView, SampleShape, Snapshot, SoundFonts, reload_summary, replaced_sample_fx,
};
use state::State;

pub struct Reply {
    pub snapshot: Snapshot,
    pub result: Result<Option<Outcome>, String>,
}

/// A multi-audio mapset waiting for the user to choose which song audio file to use
/// during project creation.
#[derive(Debug, Clone)]
pub struct PendingAudioChoice {
    pub mapset: PathBuf,
    pub import_osu: Option<PathBuf>,
    pub choices: Vec<hs_session::AudioChoice>,
    pub default_index: usize,
    /// Index of the choice that actually matched `import_osu`, if any.
    pub imported_index: Option<usize>,
}

pub enum Outcome {
    Notice(String),
    SelectChannel(ChannelId),
    /// Select a channel and say something about it.
    Selected {
        id: ChannelId,
        notice: Option<String>,
    },
    ExportPreview(Box<ExportReview>),
    ExportDiff(LineDiff),
    Exported(hs_session::CompletedExport),
    BackupRestored(hs_export::RestoreReport),
    /// Start this separation on its own thread.
    Separate(Box<Request>),
    /// A project was just created; the shell may offer to separate its drums.
    Created(String),
    /// A template was added (D-216): select its first channel.
    TemplateAdded {
        first: ChannelId,
        notice: Option<String>,
    },
    /// The setup was saved as a template (D-216): show it in the Browser, ready to be
    /// named.
    TemplateSaved {
        dir: PathBuf,
        name: String,
        notice: Option<String>,
    },
    /// A template was renamed, and its folder with it (D-216): the Browser goes on
    /// showing it, in view if it sorted away. The folder can also stay where it was.
    TemplateRenamed {
        old_dir: PathBuf,
        new_dir: PathBuf,
    },
    /// A non-fatal warning toast (amber, auto-dismissed).
    Warning(String),
    /// Files went into the library (D-124): say so and show this one in the Browser.
    LibraryAdded {
        notice: String,
        show: Option<PathBuf>,
        /// The folder the files went into, for the scanner to re-read (D-195).
        folder: PathBuf,
    },
    /// The picked library folder is a whole drive or the home folder: ask before adding
    /// it (D-195).
    ConfirmLibrary {
        path: PathBuf,
        home: bool,
    },
    /// Select what an import added (D-101), optionally announcing a concise summary.
    SelectHits {
        hits: Vec<(ChannelId, hs_core::Ms)>,
        notice: Option<String>,
    },
    /// Linked MIDI files changed on disk (D-104): offer to reload them.
    LinksChanged(Vec<hs_session::LinkReport>),
    /// A SoundFont was added for this target: open the preset picker on it (D-116).
    PickPreset {
        path: PathBuf,
        target: crate::editor::preset_picker::PresetFor,
    },
    /// This project's mapset folder is gone and the cached Songs list has no match;
    /// the shell asks where it is now (D-82).
    MapsetMoved {
        file: PathBuf,
        moved: hs_session::MovedMapset,
    },
    /// The mapset uses multiple song audio files; ask the user which one to use before
    /// creating the project.
    ChooseAudio(PendingAudioChoice),
    /// A recovery copy of an unsaved project was found at start (D-131).
    Recoverable(recovery::Recovery),
}

pub struct Worker {
    session: Arc<Mutex<Option<Session>>>,
    pub jobs: Sender<Job>,
    pub replies: Receiver<Reply>,
    /// Whether the user approved closing the app (D-131).
    exit_approved: bool,
    /// Joined on drop, so the last job (D-131's shutdown) finishes before the app ends.
    thread: Option<thread::JoinHandle<()>>,
    /// The file dialogs the worker asks the UI thread for (cross-platform.md §17.9).
    /// Dropped before the join, which cancels a dialog still open.
    #[cfg(not(windows))]
    dialogs: Option<file_dialog::Host>,
}

impl Worker {
    pub fn start(ctx: Context, owner: Owner) -> std::io::Result<Self> {
        Self::start_in(
            ctx,
            owner,
            settings_file(),
            recovery_folder(),
            templates_folder(),
        )
    }

    #[cfg(test)]
    pub(crate) fn start_for_test(ctx: Context, recovery_dir: PathBuf) -> std::io::Result<Self> {
        let templates = recovery_dir.with_file_name("templates");
        Self::start_in(
            ctx,
            Owner::for_test(),
            None,
            Some(recovery_dir),
            Some(templates),
        )
    }

    fn start_in(
        ctx: Context,
        owner: Owner,
        settings_path: Option<PathBuf>,
        recovery_dir: Option<PathBuf>,
        templates_dir: Option<PathBuf>,
    ) -> std::io::Result<Self> {
        let (send_job, jobs) = mpsc::channel::<Job>();
        let (replies, receive_reply) = mpsc::channel();
        let session = Arc::new(Mutex::new(None));
        let slot = Arc::clone(&session);
        // What the worker opens its file dialogs with: the window that owns them on
        // Windows, the UI thread's dialog host elsewhere (cross-platform.md §17.9).
        #[cfg(windows)]
        let opener = owner;
        #[cfg(not(windows))]
        let (opener, dialogs) = {
            let _ = owner;
            file_dialog::channel(&ctx)
        };
        let thread = thread::Builder::new()
            .name("hitsounds-rs-worker".into())
            .spawn(move || {
                let mut state = State::new(ctx, opener, settings_path, recovery_dir, templates_dir);
                let offer = state.recovery_offer();
                if !state.reply(&replies, &mut None, Ok(offer)) {
                    return;
                }
                loop {
                    // D-131: waking when idle writes the recovery copy of a change that
                    // no later job follows.
                    let job = match jobs.recv_timeout(AUTOSAVE_IDLE) {
                        Ok(job) => Some(job),
                        Err(mpsc::RecvTimeoutError::Timeout) => None,
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    };
                    let mut session = slot.lock().expect("worker owns session mutations");
                    let Some(job) = job else {
                        state.autosave(&session, true);
                        continue;
                    };
                    if let Job::Shutdown { approved } = job {
                        state.shut_down(&session, approved);
                        continue;
                    }
                    if job.changes_project_view() {
                        state.project_view = None;
                    }
                    if job.invalidates_guides() {
                        state.guides = None;
                        state.guide_cues = None;
                        state.guide_objects = None;
                    }
                    if job.invalidates_backups() {
                        state.backups = None;
                    }
                    if job.invalidates_badges() {
                        state.diff_badges = None;
                    }
                    // D-127: paths the user chose in the UI are trusted before the
                    // job uses them, and what a dialog picked once it returns.
                    state.trust(job.chosen_paths(), &mut session);
                    let result = state.run(job, &mut session);
                    let picked = state.picked.take();
                    state.trust(picked, &mut session);
                    state.autosave(&session, false);
                    if !state.reply(&replies, &mut session, result) {
                        break;
                    }
                }
            })?;
        Ok(Self {
            session,
            jobs: send_job,
            replies: receive_reply,
            exit_approved: false,
            thread: Some(thread),
            #[cfg(not(windows))]
            dialogs: Some(dialogs),
        })
    }

    /// Marks this exit as approved by the user so shutdown may remove the recovery copy
    /// (D-131).
    pub fn approve_exit(&mut self) {
        self.exit_approved = true;
    }

    #[cfg(all(test, not(windows)))]
    pub(crate) fn poll_pending_dialog_for_test(&mut self) -> bool {
        let Some(host) = &mut self.dialogs else {
            return false;
        };
        host.poll(|_| Box::pin(std::future::pending()));
        host.is_open()
    }

    /// Opens and polls the file dialogs the worker asked for, on the UI thread
    /// (cross-platform.md §17.9). Windows opens them on the worker itself, so there is
    /// nothing to do there.
    #[cfg(not(windows))]
    pub fn poll_dialogs(&mut self, window: &eframe::Frame) {
        if let Some(host) = &mut self.dialogs {
            host.poll(|spec| file_dialog::start_rfd(spec, window));
        }
    }

    #[cfg(windows)]
    pub fn poll_dialogs(&mut self, _window: &eframe::Frame) {}

    pub fn clock(&self) -> Option<Clock> {
        Some(self.session.try_lock().ok()?.as_ref()?.playback.clock())
    }

    /// The pattern looping in preview and the beat it is on (D-206). `Err` while the
    /// worker holds the session.
    pub fn pattern_loop(&self) -> Result<Option<(hs_core::PatternId, f64)>, ()> {
        let session = self.session.try_lock().map_err(|_| ())?;
        Ok(session.as_ref().and_then(hs_session::Session::pattern_loop))
    }

    /// `Err(action)` when the worker thread currently holds the session lock.
    pub fn transport(&self, action: Transport) -> Result<Result<(), String>, Transport> {
        let Ok(session) = self.session.try_lock() else {
            return Err(action);
        };
        let Some(session) = session.as_ref() else {
            return Ok(Err(i18n::t("worker-playback-busy")));
        };
        Ok(session.transport(action))
    }

    /// Applies levels at once while a fader is dragged; `Job::Levels` saves them
    /// (D-77). A busy worker just skips this frame's update.
    pub fn preview_levels(&self, levels: &Levels) {
        if let Ok(session) = self.session.try_lock()
            && let Some(session) = session.as_ref()
        {
            let _ = session.set_levels(levels);
        }
    }
}

impl Drop for Worker {
    /// The app is closing: tell the worker (unless unwinding from a panic) so it removes
    /// the recovery copy only when the user approved the exit or nothing is unsaved, and
    /// keeps it otherwise (D-131).
    fn drop(&mut self) {
        if !thread::panicking() {
            let _ = self.jobs.send(Job::Shutdown {
                approved: self.exit_approved,
            });
        }
        // Closing the channel ends the worker's loop.
        self.jobs = mpsc::channel().0;
        // A dialog still open is cancelled, so a job waiting on it ends
        // (cross-platform.md §17.9).
        #[cfg(not(windows))]
        drop(self.dialogs.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests;
