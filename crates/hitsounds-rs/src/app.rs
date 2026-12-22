//! The app shell's presentation state. Project behavior lives in hs-session (D-48).

use crate::{
    crash,
    editor::{Act, Editor, Panel, Tool},
    export_view::{ExportPage, Included},
    i18n,
    keys::{self, Action},
    mapsets::{self, Picker, Purpose, Songs},
    palette::{Offer, Palette},
    platform, theme as t, update, views,
    widgets::{self, Hint},
    worker::{Busy, Job, Outcome, Snapshot, Worker},
};
use eframe::egui::{
    self, Align, ColorImage, Context, Event, Frame, IconData, Key, Layout, Modifiers,
    TextureFilter, TextureHandle, TextureOptions, ViewportCommand, vec2,
};
use hs_core::{ChannelId, project::Monitor};
use hs_session::{
    Clock, Transport,
    separation::{SeparatedStem, Separation, Stage},
};
use std::{
    sync::{Arc, atomic::Ordering, mpsc::TryRecvError},
    time::Duration,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dialog {
    Settings,
    Project,
    Help,
    About,
    Encore,
    Warnings,
    Confirm,
    Palette,
    /// The mapset picker (D-82), drawn by [`Picker::show`].
    Mapsets,
    /// Choose which song audio file to use when creating a project on a mapset with
    /// multiple `AudioFilename`s (e.g. rate-changed practice difficulties).
    ChooseAudio,
    /// Asks before a whole drive or the home folder joins the library (D-195), drawn by
    /// [`views::confirm_library_dialog`].
    ConfirmLibrary,
}

pub enum Decision {
    Save,
    Discard,
}

pub enum Intent {
    Job(Job),
    /// A choice in the mapset picker: close it and run the job, without asking again
    /// about unsaved changes (D-82).
    Pick(Job),
    Show(Dialog),
    /// App settings, opened on a given tab (D-161).
    ShowSettings(crate::views::SettingsTab),
    Confirm(Decision),
    DismissDialog,
    DismissToast,
    TogglePlayback,
    Transport(Transport),
    /// Hear listening levels while a fader is dragged, without saving them (D-77).
    PreviewLevels(hs_session::Levels),
    SelectChannel(ChannelId),
    ShowDifficulty,
    StepIssue {
        backwards: bool,
    },
    /// A view or selection action of the workspace (tools, zoom, panels).
    Editor(Act),
    /// A short message in a toast, such as what Group selection did (§12.5).
    Notice(String),
    /// Open the wiki in the default browser (D-161).
    OpenWiki,
    /// Show a folder in File Explorer (D-160).
    OpenFolder(std::path::PathBuf),
    /// Show a file or folder selected in File Explorer, Finder or the file manager.
    Reveal(std::path::PathBuf),
    /// Read a library folder, or every one, again from the start (D-195).
    RescanLibrary(Option<std::path::PathBuf>),
    /// Stop a library folder's scan; what it found stays listed (D-195).
    StopLibraryScan(std::path::PathBuf),
    OpenExport,
    CloseExport,
    HideExportDiff,
    /// Stop the running drum separation after its current segment (D-72).
    CancelSeparation,
    /// Check GitHub Releases for a newer version now (D-84).
    CheckUpdates,
    /// Close (after the save prompt), install the downloaded update and start again.
    RestartToUpdate,
    /// Open the downloaded update's release page.
    UpdateNotes,
    /// Restore the offered recovery copy, or discard it (D-131).
    Recover {
        restore: bool,
    },
    Exit,
}

/// A button a toast can carry.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastAction {
    /// Offer drum separation for a project that was just created (D-70).
    Separate,
    /// A downloaded update is ready to install (D-84).
    Update,
    /// A newer release is out, on macOS and Linux, where the app only tells (D-170).
    Available,
    /// Linked MIDI files changed (D-104): Reload them all, or Review this link.
    MidiChanged(usize),
    /// A project wasn't saved when the app last ended (D-131): Restore or Discard.
    Recover,
}

pub struct Toast {
    pub message: String,
    pub error: bool,
    pub since: f64,
    pub action: Option<ToastAction>,
}

/// A drum separation on its own thread (D-72) and what its progress card shows.
struct Running {
    job: Separation,
    /// When segments started, for the time estimate.
    segments_from: Option<f64>,
}

/// What the separation progress card shows.
pub struct SeparationCard {
    pub fraction: f32,
    pub detail: String,
    pub cancelling: bool,
}

enum Departure {
    Job(Box<Job>),
    Exit,
}

pub struct Studio {
    worker: Worker,
    state: Option<Snapshot>,
    busy: Option<Busy>,
    /// A note preview can precede the one ordinary job on the FIFO worker (§12.5).
    /// It leaves the roll interactive through mouse-up, even on a slow sample load.
    preview_in_flight: bool,
    /// A transport action that arrived while a note preview held the session lock.
    pending_transport: Option<Transport>,
    offline: bool,
    logo: TextureHandle,
    /// The Fluent key of this run's startup line (D-56), worded when drawn so a
    /// language switch rewords it (D-151).
    startup_line: &'static str,
    custom_frame: bool,
    dialog: Option<Dialog>,
    palette: Palette,
    toast: Option<Toast>,
    pending_departure: Option<Departure>,
    after_save: Option<Departure>,
    exit_when_ready: bool,
    exit_approved: bool,
    /// The recovery copy the Recover toast offers (D-131).
    recovery: Option<hs_session::recovery::Recovery>,
    clock: Clock,
    last_frame: f64,
    editor: Editor,
    export: Option<ExportPage>,
    settle_until: f64,
    refresh_at: Option<f64>,
    /// When to look at the linked MIDI files after one changed (D-104).
    midi_check_at: Option<f64>,
    /// When to look again for the model the script makes (D-121), once the script was
    /// written this session.
    made_model_at: Option<f64>,
    entered_at: f64,
    reduced: bool,
    /// Pixels per point the minimum window size was last set for (D-68).
    min_size_ppp: f32,
    separation: Option<Running>,
    /// A finished separation waiting for the worker to be free.
    separated: Option<Box<SeparatedStem>>,
    /// The Songs folder list, kept between pickers (D-82).
    songs: Songs,
    picker: Option<Picker>,
    /// Multi-audio mapset waiting for the user's song choice during project creation,
    /// along with the currently selected index in `choices`.
    audio_choice: Option<(crate::worker::PendingAudioChoice, usize)>,
    /// The startup update check has been started, or skipped by the setting (D-84).
    update_started: bool,
    /// The "update ready" toast has been shown.
    update_announced: bool,
    /// Every library folder's listing, scanned and checked off the UI thread (D-195).
    library: crate::scanner::Scanner,
    /// A whole drive or the home folder waiting to be confirmed as a library folder,
    /// whether it is the home folder, and the dialog it was asked from, which comes
    /// back when it closes (D-195).
    library_confirm: Option<(std::path::PathBuf, bool, Option<Dialog>)>,
    /// A crash that ended the last run and that the user has not been told about, off
    /// Windows, where nobody sees stderr (§17.9). Shown once as a toast.
    crash_notice: Option<crash::Pending>,
}

/// Where a drop lands when the OS tells nothing about the pointer: off Windows,
/// outside every target, so the editor says where to drop instead of losing the
/// files without a word (D-124, §17.3). Windows keeps its old behaviour.
const DROP_ANYWHERE: Option<egui::Pos2> = if cfg!(windows) {
    None
} else {
    Some(egui::pos2(-1.0, -1.0))
};

impl Studio {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        icon: &IconData,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        let ctx = &cc.egui_ctx;
        t::install(ctx);
        let owner = platform::Owner::new(cc)?;
        let custom_frame = platform::install(owner, ctx.clone());
        let worker = Worker::start(ctx.clone(), owner)?;
        #[cfg(debug_assertions)]
        if std::env::var_os("HITSOUNDS_RS_QA_INPUT").is_some()
            || std::env::var_os("HITSOUNDS_RS_QA_CAPTURE").is_some()
        {
            // The QA hooks are polled once per frame, so keep frames coming while idle.
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_millis(33));
                    ctx.request_repaint();
                }
            });
        }
        // D-196: library indexes live with the app's other local data.
        let library = crate::worker::local_folder().map(|dir| dir.join("library"));
        let mut studio = Self::build(ctx, cc.storage, icon, custom_frame, worker, library);
        // Windows already showed a dialog when it crashed; elsewhere the user is told now.
        studio.crash_notice = if cfg!(windows) {
            None
        } else {
            crash::pending()
        };
        Ok(studio)
    }

    #[cfg(test)]
    fn new_for_test(ctx: &Context, recovery_dir: std::path::PathBuf) -> Self {
        let icon = IconData {
            rgba: vec![0; 4],
            width: 1,
            height: 1,
        };
        let worker = Worker::start_for_test(ctx.clone(), recovery_dir).expect("start test worker");
        Self::build(ctx, None, &icon, false, worker, None)
    }

    fn build(
        ctx: &Context,
        storage: Option<&dyn eframe::Storage>,
        icon: &IconData,
        custom_frame: bool,
        worker: Worker,
        library: Option<std::path::PathBuf>,
    ) -> Self {
        let logo = ctx.load_texture(
            "hitsounds-rs mark",
            ColorImage::from_rgba_unmultiplied(
                [icon.width as usize, icon.height as usize],
                &icon.rgba,
            ),
            // D-201: the 256 px mascot is drawn at 18 to 56 px (title bar, start
            // page, About); mipmaps keep its eyes and edges from aliasing.
            TextureOptions::LINEAR.with_mipmap_mode(Some(TextureFilter::Linear)),
        );
        // D-56: a startup line with the launch parody's tone.
        let startup_lines = [
            "app-startup-stage",
            "app-startup-front-row",
            "app-startup-audience",
        ];
        Self {
            worker,
            state: None,
            busy: Some(Busy::LoadingSettings),
            preview_in_flight: false,
            pending_transport: None,
            offline: false,
            logo,
            startup_line: startup_lines[std::process::id() as usize % startup_lines.len()],
            custom_frame,
            dialog: None,
            palette: Palette::default(),
            toast: None,
            pending_departure: None,
            after_save: None,
            exit_when_ready: false,
            exit_approved: false,
            recovery: None,
            clock: Clock::default(),
            last_frame: 0.0,
            editor: Editor::new(storage),
            export: None,
            settle_until: 0.0,
            refresh_at: None,
            midi_check_at: None,
            made_model_at: None,
            entered_at: 0.0,
            reduced: false,
            min_size_ppp: 0.0,
            separation: None,
            separated: None,
            songs: Songs::default(),
            picker: None,
            audio_choice: None,
            update_started: false,
            update_announced: false,
            library: crate::scanner::Scanner::new(library),
            library_confirm: None,
            crash_notice: None,
        }
    }

    /// Opens the mapset picker and refreshes the Songs list behind it (D-82).
    fn open_picker(&mut self, purpose: Purpose, ctx: &Context) {
        self.picker = Some(Picker::new(purpose));
        self.dialog = Some(Dialog::Mapsets);
        if let Some(root) = self.state.as_ref().and_then(|s| s.songs_dir.clone()) {
            self.songs
                .ensure(&root, crate::worker::songs_cache(), true, ctx);
        }
    }

    fn active(&self) -> Option<&crate::worker::ProjectView> {
        self.state.as_ref()?.active.as_deref()
    }

    fn ready(&self) -> bool {
        self.busy.is_none() && !self.offline
    }

    fn announce(&mut self, message: impl Into<String>, error: bool, now: f64) {
        self.toast = Some(Toast {
            message: message.into(),
            error,
            since: now,
            action: None,
        });
    }

    fn start_separation(
        &mut self,
        request: hs_session::separation::Request,
        ctx: &Context,
        now: f64,
    ) {
        let repaint = ctx.clone();
        match Separation::start(request, Arc::new(move || repaint.request_repaint())) {
            Ok(job) => {
                self.separation = Some(Running {
                    job,
                    segments_from: None,
                });
                self.toast = None;
            }
            Err(e) => self.announce(
                i18n::tf("app-separation-failed", &[("detail", e.to_string().into())]),
                true,
                now,
            ),
        }
    }

    /// D-124: files from Explorer, dragged over the window, dropped on it, or pasted
    /// with Ctrl+V, go to the editor, which knows its rows and folders.
    fn take_files(
        &mut self,
        ctx: &Context,
        hovering: bool,
        dropped: Vec<std::path::PathBuf>,
        now: f64,
    ) {
        let open = self.active().is_some() && self.export.is_none() && self.dialog.is_none();
        let at = (hovering || !dropped.is_empty())
            .then(|| crate::platform::cursor_point(ctx))
            .flatten();
        // QA runs drop through the input hook, whose pointer is not the system cursor.
        #[cfg(debug_assertions)]
        let at = if std::env::var_os("HITSOUNDS_RS_QA_INPUT").is_some() {
            ctx.input(|i| i.pointer.latest_pos())
        } else {
            at
        };
        self.editor.os_drag = at.filter(|_| hovering && open);
        if hovering {
            // Windows sends no mouse moves during the drag, so nothing else repaints.
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        if !dropped.is_empty() {
            if !open {
                if self.active().is_none() {
                    self.announce(i18n::t("app-drop-samples-no-project"), true, now);
                }
            } else if let Some(pos) = at.or(DROP_ANYWHERE) {
                self.editor.os_drop = Some(crate::editor::OsDrop {
                    pos,
                    files: dropped,
                });
            }
        }
        let pasted = crate::platform::take_pasted_files();
        if !pasted.is_empty() && open && !text_has_focus(ctx) {
            let pointer = ctx.input(|i| i.pointer.latest_pos());
            let roots = self
                .state
                .as_ref()
                .map(|s| s.settings.library.clone())
                .unwrap_or_default();
            let mut intents = Vec::new();
            self.editor
                .paste_files(pasted, pointer, &roots, &mut |intent| intents.push(intent));
            for intent in intents {
                self.dispatch(intent, ctx, now);
            }
        }
    }

    /// D-121: the model script runs outside the app, so once it was written look for
    /// its file every two seconds, until that file is the model in use.
    fn poll_made_model(&mut self, ctx: &Context, now: f64) {
        let (Some(state), Some(at)) = (self.state.as_mut(), self.made_model_at) else {
            return;
        };
        if state.made_model.is_some() && state.settings.separation_model == state.made_model {
            self.made_model_at = None;
            return;
        }
        if now >= at {
            self.made_model_at = Some(now + 2.0);
            let made = crate::worker::made_model();
            if made != state.made_model {
                state.made_model = made;
                ctx.request_repaint();
            }
        }
        ctx.request_repaint_after(Duration::from_secs(2));
    }

    /// Picks up a finished separation and hands it to the worker when it is free.
    fn poll_separation(&mut self, now: f64) {
        if let Some(running) = self.separation.as_mut() {
            if let Some(Stage::Separating(p)) = running.job.stage()
                && p.total > 0
            {
                running.segments_from.get_or_insert(now);
            }
            if let Some(result) = running.job.take_result() {
                let cancelled = running.job.cancelling();
                self.separation = None;
                match result {
                    Ok(stem) => self.separated = Some(Box::new(stem)),
                    Err(_) if cancelled => {
                        self.announce(i18n::t("app-separation-cancelled"), false, now)
                    }
                    Err(error) => self.announce(error, true, now),
                }
            }
        }
        if self.separated.is_some() && self.ready() {
            let stem = self.separated.take().expect("checked above");
            if let Some(export) = self.export.as_mut() {
                export.invalidate();
            }
            self.start(Job::ApplySeparation(stem), now);
        }
    }

    fn separation_card(&self, now: f64) -> Option<SeparationCard> {
        let running = self.separation.as_ref()?;
        let stage = running.job.stage()?;
        let detail = match stage {
            Stage::Preparing => i18n::t("app-separation-preparing"),
            Stage::Separating(p) if p.total > 0 => {
                let args = [
                    ("segment", (p.done + 1).min(p.total).into()),
                    ("total", p.total.into()),
                ];
                match running.segments_from.filter(|_| p.done > 0) {
                    Some(from) => {
                        let left = (now - from) / p.done as f64 * (p.total - p.done) as f64;
                        if left < 60.0 {
                            i18n::tf("app-separation-segment-soon", &args)
                        } else {
                            let [segment, total] = args;
                            i18n::tf(
                                "app-separation-segment-minutes",
                                &[segment, total, ("minutes", (left / 60.0).ceil().into())],
                            )
                        }
                    }
                    None => i18n::tf("app-separation-segment", &args),
                }
            }
            Stage::Separating(_) => i18n::t("app-separation-starting"),
            Stage::Writing => i18n::t("app-separation-writing"),
        };
        Some(SeparationCard {
            fraction: stage.fraction(),
            detail,
            cancelling: running.job.cancelling(),
        })
    }

    fn worker_lost(&mut self, now: f64) {
        self.offline = true;
        self.busy = None;
        self.preview_in_flight = false;
        self.pending_transport = None;
        // An exit that waited on a save can't finish it now: a quit the OS is waiting
        // on is off.
        if matches!(self.after_save.take(), Some(Departure::Exit)) {
            platform::refuse_quit();
        }
        self.announce(i18n::t("app-worker-lost"), true, now);
    }

    fn start(&mut self, job: Job, now: f64) {
        if matches!(job, Job::MakeModelScript) {
            self.made_model_at = Some(now);
        }
        if self.ready() {
            let preview = matches!(job, Job::AuditionNote { .. });
            if preview && self.preview_in_flight {
                return;
            }
            let busy = job.busy();
            if self.worker.jobs.send(job).is_err() {
                self.worker_lost(now);
            } else if preview {
                self.preview_in_flight = true;
            } else {
                self.busy = Some(busy);
            }
        }
    }

    fn request_departure(&mut self, departure: Departure, ctx: &Context, now: f64) {
        if self.active().is_some_and(|p| p.dirty) {
            self.pending_departure = Some(departure);
            self.dialog = Some(Dialog::Confirm);
        } else {
            self.depart(departure, ctx, now);
        }
    }

    fn depart(&mut self, departure: Departure, ctx: &Context, now: f64) {
        match departure {
            // D-82: a new project starts in the mapset picker.
            Departure::Job(job) if matches!(*job, Job::Create) => {
                self.open_picker(Purpose::Create, ctx)
            }
            Departure::Job(job) => self.start(*job, now),
            Departure::Exit => {
                self.approve_exit();
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }

    /// Records that the user approved closing the app so shutdown may remove the
    /// recovery copy (D-131).
    ///
    /// This runs inside an egui frame, so it must not reply to a macOS quit that is
    /// waiting (Quit, logout, restart): a yes makes AppKit terminate, and its
    /// `applicationWillTerminate:` would re-enter winit's event handler, which is
    /// borrowed by this frame, and abort. The close that follows (`depart`, or the
    /// window's own) ends the event loop normally, the worker shuts down with the exit
    /// approved, and the waiting quit goes on because the process is gone. Only a refusal
    /// is ever sent ([`platform::refuse_quit`]).
    fn approve_exit(&mut self) {
        self.exit_approved = true;
        self.worker.approve_exit();
    }

    /// Whether leaving has to wait for the app: unsaved changes to ask about, or a job
    /// to let finish (D-131). Closing the window and a macOS quit both go through the
    /// prompt then; otherwise they just proceed.
    fn quit_blocked(&self) -> bool {
        !self.exit_approved && (self.busy.is_some() || self.active().is_some_and(|p| p.dirty))
    }

    fn handle_exit_requests(&mut self, ctx: &Context, now: f64) {
        // So macOS can answer a logout without asking the UI thread: with nothing to
        // wait for, the logout goes on; otherwise the quit comes back as a request here.
        platform::set_quit_blocked(self.quit_blocked());
        if self.exit_when_ready && self.busy.is_none() {
            self.exit_when_ready = false;
            self.request_exit(ctx, now);
        }
        // D-131: Cmd+Q, the macOS app menu's Quit and a logout ask like closing the
        // window.
        if platform::take_quit_request() {
            self.request_exit(ctx, now);
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.exit_approved {
            if self.quit_blocked() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                self.request_exit(ctx, now);
            } else {
                self.approve_exit();
            }
        }
    }

    fn request_exit(&mut self, ctx: &Context, now: f64) {
        if self.busy.is_some() {
            self.exit_when_ready = true;
        } else {
            self.request_departure(Departure::Exit, ctx, now);
        }
    }

    /// Tells the user once, after a crash ended the last run, where `crash.log` is. It
    /// stays up until dismissed, like an error. It waits for a quiet moment, so the
    /// offer to restore the unsaved project that usually follows a crash is not pushed
    /// aside, and it is gone from disk only once it has been shown.
    fn watch_crash_notice(&mut self, now: f64) {
        if self.state.is_none() || self.toast.is_some() || self.dialog.is_some() {
            return;
        }
        let Some(pending) = self.crash_notice.take() else {
            return;
        };
        self.toast = Some(Toast {
            message: i18n::tf(
                "app-crash-notice",
                &[("path", pending.log.display().to_string().into())],
            ),
            error: true,
            since: now,
            action: None,
        });
        pending.told();
    }

    /// D-84: one check after startup, and a toast once an update is downloaded, or on
    /// macOS and Linux once a newer release is found (D-170). The toast waits for a
    /// quiet moment: no other toast, dialog or separation.
    fn watch_updates(&mut self, ctx: &Context, now: f64) {
        let Some(enabled) = self.state.as_ref().map(|s| s.settings.checks_for_updates()) else {
            return;
        };
        update::set_enabled(enabled);
        if !self.update_started {
            self.update_started = true;
            if enabled {
                update::check(ctx, Duration::from_secs(5));
            }
        }
        if enabled
            && !self.update_announced
            && self.toast.is_none()
            && self.dialog.is_none()
            && self.separation.is_none()
        {
            let (key, version, action) = match update::status() {
                update::Status::Ready(ready) => {
                    ("app-update-ready", ready.version, ToastAction::Update)
                }
                update::Status::Available { version, .. } => {
                    ("update-status-available", version, ToastAction::Available)
                }
                _ => return,
            };
            self.update_announced = true;
            self.toast = Some(Toast {
                message: i18n::tf(key, &[("version", version.into())]),
                error: false,
                since: now,
                action: Some(action),
            });
        }
    }

    /// Keeps the scanner in step with the library folders in the settings, and puts its
    /// listings where every view reads them (D-195). The worker's snapshot is replaced
    /// on each reply, so this runs every frame.
    fn poll_library(&mut self, ctx: &Context) {
        let Some(state) = self.state.as_mut() else {
            return;
        };
        self.library.sync(&state.settings.library, ctx);
        self.library.poll(ctx);
        let listings = self.library.listings();
        if !state
            .library
            .as_ref()
            .is_some_and(|l| Arc::ptr_eq(l, &listings))
        {
            state.library = Some(listings);
        }
        state.library_status = self.library.status();
    }

    fn poll(&mut self, ctx: &Context, now: f64) {
        if self.offline {
            return;
        }
        let reply = match self.worker.replies.try_recv() {
            Ok(reply) => reply,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.worker_lost(now);
                return;
            }
        };
        // AuditionNote never changes the project. Its reply always comes first and
        // must not complete a queued edit or take a save's pending departure.
        if std::mem::take(&mut self.preview_in_flight) {
            if let Err(error) = reply.result {
                self.announce(error, true, now);
            }
            if self.busy.is_some() {
                // Both replies may have arrived before this frame.
                ctx.request_repaint();
            } else if let Some(action) = self.pending_transport.take() {
                self.transport(action, ctx, now);
            }
            return;
        }
        let same_project = match (self.active(), reply.snapshot.active.as_deref()) {
            (None, None) => self.state.is_some(),
            (Some(old), Some(new)) => Arc::ptr_eq(&old.mapset_changed, &new.mapset_changed),
            _ => false,
        };
        if !same_project {
            self.entered_at = now;
            self.refresh_at = None;
            self.midi_check_at = None;
            self.clock = Clock::default();
            self.pending_transport = None;
            self.settle_until = now + 0.25;
            self.editor.new_project();
            self.export = None;
            // A separation belongs to the project it started in; dropping it cancels
            // its background thread so a new project can start its own immediately.
            if let Some(running) = self.separation.take() {
                running.job.cancel();
            }
            self.separated = None;
        } else if let (Some(old), Some(new)) = (self.active(), reply.snapshot.active.as_deref())
            && old.layer.file != new.layer.file
        {
            self.editor.layer_changed(new.layer.file.is_some());
        }
        if let Some(view) = &reply.snapshot.active {
            let old = self.state.as_ref().and_then(|state| state.active.as_ref());
            let unchanged = old.is_some_and(|old| Arc::ptr_eq(old, view));
            if !unchanged {
                self.editor.adopt(view);
            }
            // The MIDI import tab exists only while an import is pending (§12.9).
            let was = old.is_some_and(|old| old.import.is_some());
            match (was, view.import.is_some()) {
                (false, true) => self.editor.show_import(),
                (true, false) => self.editor.import_closed(),
                _ => {}
            }
            // So does the hitsound import tab (§13.5).
            let was = old.is_some_and(|old| old.hs_import.is_some());
            match (was, view.hs_import.is_some()) {
                (false, true) => self.editor.show_hs_import(),
                (true, false) => self.editor.hs_import_closed(),
                _ => {}
            }
            // D-158: Project settings can change what the open Export page shows.
            if let Some(export) = self.export.as_mut() {
                export.sync_project_options(&view.project.export);
            }
        }
        self.state = Some(reply.snapshot);
        let job = self.busy.take();
        let next = self.after_save.take();
        match reply.result {
            Ok(outcome) => {
                match outcome {
                    Some(Outcome::Notice(message)) => self.announce(message, false, now),
                    Some(Outcome::Recoverable(copy)) => {
                        self.toast = Some(Toast {
                            message: i18n::tf(
                                "app-recovery-offer",
                                &[("project", copy.name.as_str().into())],
                            ),
                            error: false,
                            since: now,
                            action: Some(ToastAction::Recover),
                        });
                        self.recovery = Some(copy);
                    }
                    Some(Outcome::SelectChannel(id)) => self.editor.select_channel(id),
                    Some(Outcome::SelectHits { hits, notice }) => {
                        self.editor.select_hits(hits);
                        if let Some(message) = notice {
                            self.announce(message, false, now);
                        }
                    }
                    Some(Outcome::PickPreset { path, target }) => {
                        self.editor.pick_preset(path, target);
                    }
                    // §12.12: never automatic; the toast offers Reload and Review.
                    Some(Outcome::LinksChanged(reports)) => {
                        let text: Vec<String> = reports
                            .iter()
                            .map(|r| crate::worker::reload_summary(r, true))
                            .collect();
                        self.toast = Some(Toast {
                            message: text.join("\n"),
                            error: false,
                            since: now,
                            action: Some(ToastAction::MidiChanged(reports[0].index)),
                        });
                    }
                    Some(Outcome::Selected { id, notice }) => {
                        self.editor.select_channel(id);
                        if let Some(message) = notice {
                            self.announce(message, false, now);
                        }
                    }
                    Some(Outcome::ExportPreview(review)) => {
                        if let Some(export) = self.export.as_mut() {
                            export.review(review);
                        }
                    }
                    Some(Outcome::ExportDiff(diff)) => {
                        if let Some(export) = self.export.as_mut() {
                            export.compare(diff);
                        }
                    }
                    Some(Outcome::Exported(result)) => {
                        self.announce(i18n::t("app-export-written"), false, now);
                        if let Some(export) = self.export.as_mut() {
                            export.finish(result);
                        }
                    }
                    Some(Outcome::BackupRestored(report)) => {
                        self.announce(restore_notice(&report), false, now);
                        if let Some(export) = self.export.as_mut() {
                            export.restored();
                        }
                    }
                    Some(Outcome::Separate(request)) => self.start_separation(*request, ctx, now),
                    Some(Outcome::MapsetMoved { file, moved }) => {
                        self.open_picker(Purpose::Relocate { file, moved }, ctx);
                    }
                    Some(Outcome::ChooseAudio(prompt)) => {
                        let selected = prompt.default_index;
                        self.audio_choice = Some((prompt, selected));
                        self.dialog = Some(Dialog::ChooseAudio);
                    }
                    Some(Outcome::LibraryAdded {
                        notice,
                        show,
                        folder,
                    }) => {
                        self.announce(notice, false, now);
                        // D-195: only the folder the files went into is read again.
                        self.library.refresh(&folder, ctx);
                        if let Some(path) = show {
                            self.editor.show_library_file(path);
                        }
                    }
                    Some(Outcome::ConfirmLibrary { path, home }) => {
                        // A dialog of its own, so nothing acts behind it.
                        self.library_confirm = Some((path, home, self.dialog));
                        self.dialog = Some(Dialog::ConfirmLibrary);
                    }
                    Some(Outcome::Created(message)) => {
                        self.announce(message, false, now);
                        // D-70: an optional step of new-project setup, offered once.
                        let offer = self.state.as_ref().is_some_and(|s| {
                            s.model_ready
                                && s.runtime_ready
                                && s.active
                                    .as_ref()
                                    .is_some_and(|p| p.project.audio.stem.is_none())
                        });
                        if offer && let Some(toast) = self.toast.as_mut() {
                            toast.action = Some(ToastAction::Separate);
                        }
                    }
                    None => {}
                }
                if let Some(next) = next {
                    self.depart(next, ctx, now);
                }
            }
            Err(error) => {
                if let Some(export) = self.export.as_mut()
                    && job.is_some_and(Busy::is_export)
                {
                    export.fail(error.clone());
                }
                self.announce(error, true, now);
                // The save an exit waited on failed, so the app stays open: tell a quit
                // the OS is waiting on that it is off.
                if matches!(next, Some(Departure::Exit)) {
                    platform::refuse_quit();
                }
            }
        }
        if self.ready()
            && !self.preview_in_flight
            && let Some(action) = self.pending_transport.take()
        {
            self.transport(action, ctx, now);
        }
    }

    fn watch(&mut self, ctx: &Context, now: f64) {
        // Coalesce the multiple filesystem notifications emitted by an editor save (D-20).
        const DEBOUNCE: f64 = 0.36;
        if self
            .active()
            .is_some_and(|project| project.mapset_changed.swap(false, Ordering::Relaxed))
        {
            self.refresh_at = Some(now + DEBOUNCE);
            if let Some(export) = self.export.as_mut() {
                export.invalidate();
            }
        }
        // D-104: a DAW writes a file in several steps, so wait 500 ms for it to settle.
        if self
            .active()
            .is_some_and(|project| project.midi_changed.swap(false, Ordering::Relaxed))
        {
            self.midi_check_at = Some(now + 0.5);
        }
        if let Some(due) = self.midi_check_at
            && self.active().is_some()
            && self.ready()
            && self.export.is_none()
        {
            if now >= due {
                self.midi_check_at = None;
                self.start(Job::CheckMidiLinks, now);
            } else {
                ctx.request_repaint_after(Duration::from_secs_f64(due - now));
            }
        }
        if let Some(due) = self.refresh_at
            && self.ready()
            && self.dialog != Some(Dialog::Confirm)
            && !self.exit_approved
        {
            if now >= due {
                self.refresh_at = None;
                self.start(Job::Refresh { automatic: true }, now);
            } else {
                ctx.request_repaint_after(Duration::from_secs_f64(due - now));
            }
        }
    }

    fn dispatch(&mut self, intent: Intent, ctx: &Context, now: f64) {
        match intent {
            Intent::Exit => self.request_exit(ctx, now),
            Intent::OpenWiki => update::open_wiki(),
            Intent::OpenFolder(path) => {
                if !crate::platform::open_folder(&path) {
                    self.announce(i18n::t("app-folder-gone"), false, now);
                }
            }
            Intent::Reveal(path) => {
                if path.exists() {
                    crate::platform::reveal(&path);
                } else {
                    // A sample whose folder is still there: it is the file that went.
                    let file = hs_session::library::is_audio(&path)
                        && path.parent().is_some_and(std::path::Path::is_dir);
                    let key = if file {
                        "app-file-gone"
                    } else {
                        "app-folder-gone"
                    };
                    self.announce(i18n::t(key), false, now);
                }
            }
            Intent::RescanLibrary(root) => self.library.rescan(root.as_deref(), ctx),
            Intent::StopLibraryScan(root) => self.library.stop(&root),
            Intent::Show(dialog) => {
                if dialog == Dialog::Palette {
                    self.palette = Palette::default();
                }
                // D-161: a modal opens on its first tab.
                views::reset_modal_tabs(ctx);
                self.dialog = Some(dialog);
            }
            Intent::ShowSettings(tab) => {
                views::reset_modal_tabs(ctx);
                views::show_settings_tab(ctx, tab);
                self.dialog = Some(Dialog::Settings);
            }
            Intent::DismissDialog if self.dialog == Some(Dialog::ConfirmLibrary) => {
                // Back to where it was asked from, such as App settings.
                self.dialog = self.library_confirm.take().and_then(|(_, _, from)| from);
            }
            Intent::DismissDialog => {
                views::reset_modal_tabs(ctx);
                self.dialog = None;
                self.picker = None;
                self.audio_choice = None;
                self.library_confirm = None;
                if matches!(self.pending_departure.take(), Some(Departure::Exit)) {
                    // Staying open also cancels "Restart to update", and a quit the OS
                    // is waiting on (macOS Quit, logout, restart).
                    update::set_relaunch(false);
                    platform::refuse_quit();
                }
            }
            Intent::CheckUpdates => update::check(ctx, Duration::ZERO),
            Intent::RestartToUpdate => {
                update::set_relaunch(true);
                self.request_exit(ctx, now);
            }
            Intent::Recover { restore } => {
                if !self.ready() {
                    return;
                }
                if let Some(copy) = self.recovery.take() {
                    if restore {
                        // It opens a project, so unsaved changes get the usual prompt.
                        let job = Job::Recover(copy.path);
                        self.request_departure(Departure::Job(Box::new(job)), ctx, now);
                    } else {
                        self.start(Job::DiscardRecovery(copy.path), now);
                    }
                }
            }
            Intent::UpdateNotes => {
                if let Some(notes) = update::status().notes() {
                    update::open_notes(notes);
                }
            }
            Intent::Pick(job) => {
                self.dialog = None;
                self.picker = None;
                self.audio_choice = None;
                if self.ready() {
                    if matches!(job, Job::SetMapset(_) | Job::ChangeMapset)
                        && let Some(export) = self.export.as_mut()
                    {
                        export.invalidate();
                    }
                    self.start(job, now);
                }
            }
            Intent::DismissToast => self.toast = None,
            Intent::Notice(message) => self.announce(message, false, now),
            Intent::CancelSeparation => {
                if let Some(running) = self.separation.as_ref() {
                    running.job.cancel();
                }
            }
            Intent::Job(Job::Separate) if self.separation.is_some() => {
                self.announce(i18n::t("app-separation-running"), false, now);
            }
            // The stem is about to be replaced by the separation's result.
            Intent::Job(Job::ImportStem) if self.separation.is_some() => {
                self.announce(i18n::t("app-separation-wait"), false, now);
            }
            Intent::SelectChannel(id) => match self.state.as_ref().and_then(|s| s.active.clone()) {
                // A channel picked in the mixer or the palette may sit in a folded group.
                Some(view) => {
                    let mut intents = Vec::new();
                    self.editor
                        .pick_channel(&view, id, &mut |intent| intents.push(intent));
                    for intent in intents {
                        self.dispatch(intent, ctx, now);
                    }
                }
                None => self.editor.select_channel(id),
            },
            Intent::ShowDifficulty => self.editor.show_difficulty(),
            Intent::Editor(act) => {
                if self.export.is_none()
                    && let Some(view) = self.state.as_ref().and_then(|s| s.active.clone())
                {
                    let mut intents = Vec::new();
                    self.editor
                        .act(act, &view, &self.clock, now, self.reduced, &mut |intent| {
                            intents.push(intent)
                        });
                    for intent in intents {
                        self.dispatch(intent, ctx, now);
                    }
                }
            }
            Intent::StepIssue { backwards } => {
                if let Some(view) = self.state.as_ref().and_then(|s| s.active.clone()) {
                    let mut intents = Vec::new();
                    self.editor.timeline.next_issue(
                        &view,
                        self.clock.position_ms,
                        backwards,
                        &mut |intent| intents.push(intent),
                    );
                    self.editor.show_difficulty();
                    for intent in intents {
                        self.dispatch(intent, ctx, now);
                    }
                }
            }
            Intent::OpenExport if self.ready() && self.export.is_none() => {
                if let Some((options, included)) = self
                    .active()
                    .map(|view| (view.project.export.clone(), Included::list(view)))
                {
                    if self.editor.pattern_looping() {
                        self.editor.set_pattern_loop(None);
                        self.start(Job::StopPatternLoop, now);
                    } else if self.clock.playing {
                        self.transport(Transport::Pause, ctx, now);
                    }
                    self.export = Some(ExportPage::new(options, included));
                }
            }
            Intent::CloseExport if !self.busy.is_some_and(Busy::locks_export) => self.export = None,
            Intent::HideExportDiff => {
                if let Some(export) = self.export.as_mut() {
                    export.hide_diff();
                }
            }
            Intent::Confirm(decision) => {
                if let Some(departure) = self.pending_departure.take() {
                    match decision {
                        Decision::Save if self.ready() => {
                            self.dialog = None;
                            self.after_save = Some(departure);
                            self.start(Job::Save, now);
                        }
                        Decision::Discard
                            if self.ready() || matches!(departure, Departure::Exit) =>
                        {
                            self.dialog = None;
                            self.depart(departure, ctx, now);
                        }
                        _ => {
                            // Keep the pending departure while busy so the user's choice isn't lost.
                            self.pending_departure = Some(departure);
                            self.announce(i18n::t("app-wait-busy"), true, now);
                        }
                    }
                } else {
                    self.dialog = None;
                }
            }
            Intent::Job(job) if self.ready() => match job {
                Job::Create
                | Job::ImportHitsounds(_)
                | Job::Open
                | Job::OpenRecent(_)
                | Job::Close => {
                    self.request_departure(Departure::Job(Box::new(job)), ctx, now);
                }
                Job::WriteExport => {
                    if self.refresh_at.is_none()
                        && self.export.as_ref().is_some_and(ExportPage::can_write)
                    {
                        self.start(job, now);
                    }
                }
                Job::RestoreBackup(_) => {
                    if self.refresh_at.is_none() {
                        self.start(job, now);
                    }
                }
                Job::ChangeMapset => self.open_picker(Purpose::Change, ctx),
                Job::Refresh { .. }
                | Job::History { .. }
                | Job::Fallback(_)
                | Job::ImportStem
                | Job::RemoveStem
                | Job::ChooseSkin
                | Job::ClearSkin
                | Job::Edit(hs_core::Edit::SetReferenceDiff { .. }) => {
                    if let Some(export) = self.export.as_mut() {
                        export.invalidate();
                    }
                    self.start(job, now);
                }
                _ => self.start(job, now),
            },
            // D-206: Space stops a pattern loop rather than playing the song over it.
            Intent::TogglePlayback if self.ready() && self.editor.pattern_looping() => {
                self.editor.set_pattern_loop(None);
                self.start(Job::StopPatternLoop, now);
            }
            Intent::TogglePlayback if self.ready() && self.clock.length_ms > 0.0 => {
                let action = if self.clock.playing {
                    Transport::Pause
                } else {
                    Transport::Play
                };
                self.transport(action, ctx, now);
            }
            Intent::Transport(action) if self.ready() && self.active().is_some() => {
                self.transport(action, ctx, now);
            }
            Intent::PreviewLevels(levels) => self.worker.preview_levels(&levels),
            _ => {}
        }
    }

    fn transport(&mut self, action: Transport, ctx: &Context, now: f64) {
        match self.worker.transport(action) {
            Ok(Ok(())) => {
                self.pending_transport = None;
                // Wake the UI while the audio callback consumes the command.
                self.settle_until = now + 0.25;
                ctx.request_repaint();
            }
            Ok(Err(error)) => self.announce(error, true, now),
            Err(action) if self.preview_in_flight => {
                self.pending_transport = Some(action);
            }
            Err(_) => self.announce(i18n::t("worker-playback-busy"), true, now),
        }
    }

    fn ui_scale(&self) -> f32 {
        self.state
            .as_ref()
            .and_then(|s| s.settings.ui_scale)
            .unwrap_or(1.0)
    }

    /// D-150: follows the stored language, or Windows when none is stored, switching
    /// strings and the CJK font face live without closing anything that is open.
    fn apply_language(&mut self, ctx: &Context) {
        let Some(state) = self.state.as_ref() else {
            // Until settings load, keep the language `main` chose before the window.
            return;
        };
        let wanted = i18n::resolve_locale(state.settings.language.as_deref());
        if wanted != i18n::current_locale() {
            i18n::set_locale(wanted);
            t::set_locale_fonts(ctx, wanted);
            ctx.request_repaint();
        }
    }

    /// Applies the interface scale and keeps the D-63 minimum window in scaled points.
    fn apply_scale(&mut self, ctx: &Context) {
        let raw = self.ui_scale();
        let scale = if raw.is_finite() {
            raw.clamp(0.5, 3.0)
        } else {
            1.0
        };
        if ctx.zoom_factor() != scale {
            ctx.set_zoom_factor(scale);
        }
        let ppp = ctx.pixels_per_point();
        if self.min_size_ppp != ppp {
            self.min_size_ppp = ppp;
            let min = t::min_window(ctx);
            if !platform::set_min_size(min, ppp) {
                ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(min));
            }
        }
    }

    fn shortcut(&self, ctx: &Context, alt_space: bool) -> Option<Intent> {
        if self.dialog.is_some()
            || self.editor.has_modal()
            || egui::Popup::is_any_open(ctx)
            || text_has_focus(ctx)
        {
            return None;
        }
        // Read before `input_mut`: the context lock is not re-entrant.
        let scale = self.ui_scale();
        let larger = t::step_scale(ctx, scale, true);
        let smaller = t::step_scale(ctx, scale, false);
        let map = keys::current();
        // D-198: while the Browser has the keyboard, its arrows open and close folders.
        let browser = self.editor.browser_has_focus();
        let pressed = |i: &mut egui::InputState, action| map.pressed(i, action);
        ctx.input_mut(|i| {
            // `?` stays a fixed second key for the gesture sheet unless a binding uses it.
            let question = !map.uses(Key::Questionmark)
                && i.events
                    .iter()
                    .any(|event| matches!(event, Event::Text(text) if text == "?"));
            if pressed(i, Action::Help) || question {
                return Some(Intent::Show(Dialog::Help));
            }
            if keys::encore_binding().pressed(i) {
                // D-56: the encore is a visual detail in About and never edits the project.
                return Some(Intent::Show(Dialog::Encore));
            }
            if pressed(i, Action::Palette) {
                return Some(Intent::Show(Dialog::Palette));
            }
            if pressed(i, Action::Settings) {
                return Some(Intent::Show(Dialog::Settings));
            }
            // D-68: browser-style interface scale keys, saved as an app setting.
            if pressed(i, Action::ScaleUp) {
                return larger.map(|s| Intent::Job(Job::UiScale(Some(s))));
            }
            if pressed(i, Action::ScaleDown) {
                return smaller.map(|s| Intent::Job(Job::UiScale(Some(s))));
            }
            if pressed(i, Action::ScaleReset) && scale != 1.0 {
                return Some(Intent::Job(Job::UiScale(None)));
            }
            if self.export.is_some() {
                return i
                    .consume_key(Modifiers::NONE, Key::Escape)
                    .then_some(Intent::CloseExport);
            }
            if !self.ready() {
                return None;
            }
            if pressed(i, Action::NewProject) {
                return Some(Intent::Job(Job::Create));
            }
            if pressed(i, Action::OpenProject) {
                return Some(Intent::Job(Job::Open));
            }
            let project = self.active()?;
            if pressed(i, Action::Export) {
                return Some(Intent::OpenExport);
            }
            for panel in Panel::ALL {
                if pressed(i, panel.action()) {
                    return Some(Intent::Editor(Act::Toggle(panel)));
                }
            }
            for tool in Tool::ALL {
                if pressed(i, tool.action()) {
                    return Some(Intent::Editor(Act::Tool(tool)));
                }
            }
            if pressed(i, Action::ToggleWaveform) {
                return Some(Intent::Editor(Act::Waveform));
            }
            if pressed(i, Action::PreviousBookmark) {
                return Some(Intent::Editor(Act::PreviousBookmark));
            }
            if pressed(i, Action::NextBookmark) {
                return Some(Intent::Editor(Act::NextBookmark));
            }
            if !browser && pressed(i, Action::SeekBack) {
                return Some(Intent::Editor(Act::StepSnap(-1)));
            }
            if !browser && pressed(i, Action::SeekForward) {
                return Some(Intent::Editor(Act::StepSnap(1)));
            }
            // D-191: four snaps at once, as Shift+wheel steps.
            if pressed(i, Action::SeekBackFar) {
                return Some(Intent::Editor(Act::StepSnap(-4)));
            }
            if pressed(i, Action::SeekForwardFar) {
                return Some(Intent::Editor(Act::StepSnap(4)));
            }
            if project.layer.file.is_some() {
                if pressed(i, Action::NextIssue) {
                    return Some(Intent::StepIssue { backwards: false });
                }
                if pressed(i, Action::PreviousIssue) {
                    return Some(Intent::StepIssue { backwards: true });
                }
            }
            if pressed(i, Action::Save) {
                return Some(Intent::Job(Job::Save));
            }
            if pressed(i, Action::CloseProject) {
                return Some(Intent::Job(Job::Close));
            }
            if project.can_redo && pressed(i, Action::Redo) {
                return Some(Intent::Job(Job::History { redo: true }));
            }
            if project.can_undo && pressed(i, Action::Undo) {
                return Some(Intent::Job(Job::History { redo: false }));
            }
            if pressed(i, Action::GoToStart) {
                return Some(Intent::Transport(Transport::Seek { ms: 0.0 }));
            }
            if project.stem_ready && pressed(i, Action::ToggleMonitor) {
                let source = match project.project.audio.monitor {
                    Monitor::Original => Monitor::Stems,
                    Monitor::Stems => Monitor::Original,
                };
                return Some(Intent::Job(Job::Monitor(source)));
            }
            // D-46: Alt+Space plays and pauses while Space does.
            let alt_space = alt_space && map.has_plain(Action::PlayPause, Key::Space);
            if pressed(i, Action::PlayPause) || alt_space {
                return Some(Intent::TogglePlayback);
            }
            None
        })
    }
}

fn text_has_focus(ctx: &Context) -> bool {
    let focused = ctx.memory(|memory| memory.focused());
    focused.is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some())
}

impl eframe::App for Studio {
    #[cfg(debug_assertions)]
    fn raw_input_hook(&mut self, ctx: &Context, input: &mut egui::RawInput) {
        let Some(path) = std::env::var_os("HITSOUNDS_RS_QA_INPUT") else {
            return;
        };
        input.focused = true;
        let mut held = QA_HELD.get();
        if let Ok(line) = std::fs::read_to_string(&path) {
            let _ = std::fs::remove_file(&path);
            let words: Vec<_> = line.split_whitespace().collect();
            match words.as_slice() {
                // Keys held from here on, for a Shift+drag or Ctrl+click: `hold shift`,
                // then `hold` alone to let go.
                ["hold", names @ ..] => {
                    held = qa_modifiers(names);
                    QA_HELD.set(held);
                }
                [action, x, y] if *action != "key" => {
                    if let (Ok(x), Ok(y)) = (x.parse(), y.parse()) {
                        let pos = egui::pos2(x, y);
                        input.events.push(Event::PointerMoved(pos));
                        if *action != "move" {
                            let button = if action.starts_with("right") {
                                egui::PointerButton::Secondary
                            } else {
                                egui::PointerButton::Primary
                            };
                            input.events.push(Event::PointerButton {
                                pos,
                                button,
                                pressed: action.ends_with("down"),
                                modifiers: held,
                            });
                        }
                    }
                }
                ["key", name, mods @ ..] => {
                    let modifiers = held | qa_modifiers(mods);
                    // egui-winit sends these three as clipboard events, not keys.
                    match (*name, modifiers.command) {
                        ("C", true) => input.events.push(Event::Copy),
                        ("X", true) => input.events.push(Event::Cut),
                        ("V", true) => ctx.send_viewport_cmd(ViewportCommand::RequestPaste),
                        _ => {
                            if let Some(key) = Key::from_name(name) {
                                held = modifiers;
                                for pressed in [true, false] {
                                    input.events.push(Event::Key {
                                        key,
                                        physical_key: Some(key),
                                        pressed,
                                        repeat: false,
                                        modifiers,
                                    });
                                }
                            }
                        }
                    }
                }
                // Text typed into the focused field, such as a search.
                ["type", ..] => {
                    let text = line.trim_start().trim_start_matches("type").trim();
                    input.events.push(Event::Text(text.to_owned()));
                }
                // A file dropped on the window, such as a .mid for the import (§12.9).
                ["drop", ..] => {
                    let path = line.trim_start().trim_start_matches("drop").trim();
                    input.dropped_files.push(egui::DroppedFile {
                        path: Some(path.into()),
                        ..Default::default()
                    });
                }
                // Ctrl+V's clipboard read (D-124), without a real key press.
                ["pastefiles"] => crate::platform::paste_clipboard_files(),
                ["wheel", x, y, lines, mods @ ..] => {
                    if let (Ok(x), Ok(y), Ok(lines)) = (x.parse(), y.parse(), lines.parse()) {
                        let modifiers = held | qa_modifiers(mods);
                        held = modifiers;
                        input.events.push(Event::PointerMoved(egui::pos2(x, y)));
                        input.events.push(Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Line,
                            delta: egui::vec2(0.0, lines),
                            modifiers,
                        });
                    }
                }
                _ => {}
            }
        }
        input.modifiers = held;
        ctx.request_repaint_after(Duration::from_millis(16));
    }

    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        #[cfg(debug_assertions)]
        qa_capture(ctx);
        let now = ctx.input(|i| i.time);
        let hovered = widgets::begin_hints(ctx);
        // §17.9: off Windows the worker's file dialogs run on this thread.
        self.worker.poll_dialogs(frame);
        self.poll(ctx, now);
        self.poll_separation(now);
        self.poll_made_model(ctx, now);
        self.songs.poll(ctx);
        if let Some(state) = &self.state {
            keys::install(&state.settings.keybinds);
        }
        self.poll_library(ctx);
        self.watch_crash_notice(now);
        self.watch_updates(ctx, now);
        self.handle_exit_requests(ctx, now);
        self.apply_language(ctx);
        self.apply_scale(ctx);
        // §12.9: a .mid dropped on the window opens the import tab.
        let (hovering, dropped) = ctx.input(|i| {
            (
                !i.raw.hovered_files.is_empty(),
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|file| file.path.clone())
                    .collect::<Vec<_>>(),
            )
        });
        let is_midi = |path: &std::path::Path| {
            path.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("mid") || e.eq_ignore_ascii_case("midi"))
        };
        let (midi, others): (Vec<_>, Vec<_>) = dropped.into_iter().partition(|p| is_midi(p));
        // §13.4: a dropped .osu imports its hitsounds into the open project, or starts
        // a new project from it when none is open.
        let is_osu = |path: &std::path::Path| {
            path.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("osu"))
        };
        let (osu, others): (Vec<_>, Vec<_>) = others.into_iter().partition(|p| is_osu(p));
        if let Some(path) = osu.into_iter().next()
            && self.ready()
            && self.dialog.is_none()
            && self.export.is_none()
        {
            let job = if self.active().is_some() {
                Job::HitsoundImport(Some(path))
            } else {
                Job::ImportHitsounds(Some(path))
            };
            self.start(job, now);
        }
        // Pasted files are used only when no text field has focus (`take_files`); in a
        // field the platform leaves the text paste alone.
        platform::watch_paste(ctx, text_has_focus(ctx));
        self.take_files(ctx, hovering, others, now);
        if let Some(path) = midi.into_iter().next() {
            if self.active().is_some()
                && self.ready()
                && self.dialog.is_none()
                && self.export.is_none()
            {
                self.start(Job::ImportMidi(Some(path)), now);
            } else if self.active().is_none() && self.dialog.is_none() {
                self.announce(i18n::t("app-drop-midi-no-project"), true, now);
            }
        }
        let alt_space = platform::take_alt_space();
        if let Some(intent) = self.shortcut(ctx, alt_space) {
            self.dispatch(intent, ctx, now);
        }
        self.watch(ctx, now);
        if self.ready()
            && self.dialog.is_none()
            && let Some(export) = self.export.as_mut()
            && self.refresh_at.is_none()
            && let Some(job) = export.build(ctx, now)
        {
            self.start(job, now);
        }
        let reduced = self
            .state
            .as_ref()
            .and_then(|s| s.settings.reduce_motion)
            .unwrap_or_else(platform::reduce_motion);
        if self.reduced != reduced {
            self.reduced = reduced;
            ctx.style_mut(|style| {
                style.animation_time = if reduced { 0.0 } else { t::FEEDBACK_SECONDS };
                style.scroll_animation = if reduced {
                    egui::style::ScrollAnimation::none()
                } else {
                    Default::default()
                };
            });
        }
        if self.active().is_some() {
            if let Some(clock) = self.worker.clock() {
                // D-206: a pattern loop's clock runs inside the loop, so the song's
                // playhead holds still meanwhile.
                match self.worker.pattern_loop() {
                    Ok(Some(looping)) => {
                        self.editor.set_pattern_loop(Some(looping));
                        self.clock.playing = false;
                        ctx.request_repaint();
                    }
                    Ok(None) => {
                        self.editor.set_pattern_loop(None);
                        self.clock = clock;
                    }
                    Err(()) => self.clock = clock,
                }
            } else {
                if self.clock.playing {
                    self.clock.position_ms = (self.clock.position_ms
                        + (now - self.last_frame).max(0.0) * 1000.0 * self.clock.rate)
                        .min(self.clock.length_ms);
                }
                if self.ready() {
                    ctx.request_repaint_after(Duration::from_millis(16));
                }
            }
            if self.clock.playing || now < self.settle_until {
                ctx.request_repaint();
            }
        }
        self.last_frame = now;
        let entrance = if reduced {
            1.0
        } else {
            t::ease_out(((now - self.entered_at) / t::ENTER_SECONDS) as f32)
        };
        if entrance < 1.0 && self.active().is_none() {
            ctx.request_repaint();
        }

        let mut intents = Vec::new();
        let emit = &mut |intent| intents.push(intent);
        let ready = self.ready();
        let active = self.state.as_ref().and_then(|s| s.active.clone());
        let editing = self.export.is_none() && active.is_some();
        if editing
            && ready
            && self.dialog.is_none()
            && !self.editor.has_modal()
            && !egui::Popup::is_any_open(ctx)
            && !text_has_focus(ctx)
            && let Some(view) = &active
        {
            self.editor.keys(ctx, view, &self.clock, emit);
        }
        let status = active
            .as_deref()
            .filter(|_| editing)
            .map(|view| self.editor.status(view));
        // With nothing under the pointer, the hint bar says what the current tool does.
        let hint = match status {
            Some(status) if hovered == Hint::default() => Hint::new(status.tool.summary()),
            _ => hovered,
        };
        views::title_bar(
            ctx,
            &self.logo,
            &views::Shell {
                state: self.state.as_ref(),
                available: ready,
                custom_frame: self.custom_frame,
                editor: status,
                exporting: self.export.is_some(),
                separating: self.separation.is_some(),
                hint: &hint,
            },
            emit,
        );
        views::status(
            ctx,
            self.state.as_ref(),
            self.busy,
            reduced,
            status.map(|status| (self.editor.timeline.hover.as_str(), status)),
            emit,
        );
        if let Some(export) = self.export.as_mut() {
            let backups = active.as_deref().map_or(&[][..], |v| v.backups.as_slice());
            export.show(ctx, now, self.busy, reduced, backups, emit);
        } else if let (Some(state), Some(view)) = (self.state.as_ref(), active.as_deref()) {
            let separating = self.separation.is_some();
            self.editor.show(
                ctx,
                state,
                view,
                &self.clock,
                ready,
                reduced,
                separating,
                emit,
            );
        } else {
            egui::CentralPanel::default()
                .frame(Frame::new().fill(t::BASE))
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("home-page")
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            let width =
                                (ui.available_width() - t::PAGE_MARGIN * 2.0).min(t::PAGE_WIDTH);
                            ui.vertical_centered(|ui| {
                                ui.add_space(t::PAGE_MARGIN);
                                ui.allocate_ui_with_layout(
                                    vec2(width, 0.0),
                                    Layout::top_down(Align::Min),
                                    |ui| {
                                        ui.set_width(width);
                                        match self.state.as_ref() {
                                            Some(state) => views::landing(
                                                ui, &self.logo, state, ready, entrance, emit,
                                            ),
                                            None => {
                                                ui.vertical_centered(|ui| {
                                                    ui.add_space(t::SECTION);
                                                    ui.image((
                                                        self.logo.id(),
                                                        vec2(t::HERO_SIZE, t::HERO_SIZE),
                                                    ));
                                                    ui.label(t::display(
                                                        "hitsounds-rs",
                                                        t::HEADING_SIZE,
                                                    ));
                                                    if self.offline {
                                                        ui.label(t::muted(i18n::t(
                                                            "app-settings-unavailable",
                                                        )));
                                                    } else {
                                                        // D-56: the startup line is separate from the loading status.
                                                        ui.label(t::muted(i18n::t(
                                                            self.startup_line,
                                                        )));
                                                        ui.add_space(t::GAP);
                                                        views::activity(ui, reduced);
                                                    }
                                                });
                                            }
                                        }
                                    },
                                );
                                ui.add_space(t::PAGE_MARGIN);
                            });
                        });
                });
        }
        if self.dialog == Some(Dialog::Palette) {
            let offer = Offer {
                project: self.state.as_ref().and_then(|s| s.active.as_deref()),
                ready: self.ready(),
                exporting: self.export.is_some(),
                playing: self.clock.playing,
                separating: self.separation.is_some(),
                larger: t::step_scale(ctx, self.ui_scale(), true),
                smaller: t::step_scale(ctx, self.ui_scale(), false),
                levels: self
                    .state
                    .as_ref()
                    .map(|s| s.settings.levels)
                    .unwrap_or_default(),
                editor: status,
            };
            self.palette.show(ctx, &offer, reduced, emit);
        } else if self.dialog == Some(Dialog::Mapsets)
            && let available = self.ready()
            && let Some(picker) = self.picker.as_mut()
        {
            let songs_dir = self.state.as_ref().and_then(|s| s.songs_dir.clone());
            if let Some(root) = &songs_dir {
                let refresh = picker.take_refresh();
                self.songs
                    .ensure(root, crate::worker::songs_cache(), refresh, ctx);
            }
            let projects_dir = self
                .state
                .as_ref()
                .filter(|s| s.projects_ready)
                .and_then(|s| s.settings.projects_dir.clone());
            let env = mapsets::Env {
                songs: &self.songs,
                songs_dir: songs_dir.as_deref(),
                projects_dir: projects_dir.as_deref(),
                available,
            };
            picker.show(ctx, &env, emit);
        } else if self.dialog == Some(Dialog::ChooseAudio)
            && let available = self.ready()
            && let Some((prompt, selected)) = self.audio_choice.as_mut()
        {
            views::choose_audio_dialog(ctx, prompt, selected, available, emit);
        } else if self.dialog == Some(Dialog::ConfirmLibrary)
            && let Some((path, home, _)) = &self.library_confirm
        {
            views::confirm_library_dialog(ctx, path, *home, self.ready(), emit);
        } else if let Some(dialog) = self.dialog {
            let updates = if dialog == Dialog::Settings {
                update::status()
            } else {
                update::Status::Idle
            };
            views::dialog(
                ctx,
                dialog,
                self.state.as_ref(),
                self.ready(),
                self.separation.is_some(),
                reduced,
                &self.logo,
                &updates,
                emit,
            );
        }
        let lift = self
            .separation_card(now)
            .map_or(0.0, |card| views::separation(ctx, &card, emit) + t::SPACE);
        if let Some(toast) = self.toast.as_ref() {
            let left = toast.since + t::TOAST_SECONDS - now;
            if toast.error || toast.action.is_some() || left > 0.0 {
                views::toast(ctx, toast, reduced, now, lift, emit);
                // A toast with an action outlives its timer, so `left` goes negative,
                // and `from_secs_f64` panics on a negative value (an abort in release).
                if !toast.error && left > 0.0 {
                    ctx.request_repaint_after(Duration::from_secs_f64(left));
                }
            } else {
                self.toast = None;
            }
        }
        if let Some(state) = self.state.as_ref() {
            crate::editor::flush_listening(ctx, &state.settings.levels, ready, emit);
        }
        widgets::end_hints(ctx);
        for intent in intents {
            self.dispatch(intent, ctx, now);
            ctx.request_repaint();
        }
        // Edits go first. While a preview plays, the roll keeps only the latest
        // requested key. Each worker reply wakes us to check again.
        if self.ready()
            && !self.preview_in_flight
            && let Some(job) = self.editor.take_audition()
        {
            self.dispatch(Intent::Job(job), ctx, now);
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        t::BASE.to_normalized_gamma_f32()
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        self.editor.save(storage);
        // eframe has just saved the maximized size as the size to restore to. Keep it
        // maximized, but restore to the size it had before (see `platform::restore_rect`).
        if let (Some(rect), Some(scale)) = (platform::restore_rect(), platform::scale_factor()) {
            eframe::set_value(
                storage,
                "window",
                &SavedWindow {
                    inner_position_pixels: Some(rect.min),
                    outer_position_pixels: Some(rect.min),
                    fullscreen: false,
                    maximized: true,
                    inner_size_points: Some(rect.size() / (scale * self.ui_scale())),
                },
            );
        }
    }
}

/// The fields of eframe's `WindowSettings`, which are private, under the key eframe
/// stores them at. The window has no frame, so its outer and inner rectangles match.
#[derive(serde::Serialize)]
struct SavedWindow {
    inner_position_pixels: Option<egui::Pos2>,
    outer_position_pixels: Option<egui::Pos2>,
    fullscreen: bool,
    maximized: bool,
    inner_size_points: Option<egui::Vec2>,
}

/// What restoring a backup did (D-149), as one Fluent message with plural selectors.
fn restore_notice(report: &hs_export::RestoreReport) -> String {
    if !report.changed() {
        return i18n::t("app-restore-matches");
    }
    i18n::tf(
        "app-restored",
        &[
            ("diffs", report.diffs_restored.into()),
            ("samples", report.samples_restored.into()),
            ("removed", report.files_removed.into()),
        ],
    )
}

#[cfg(debug_assertions)]
thread_local! {
    /// The modifier keys the QA input hook holds down between events.
    static QA_HELD: std::cell::Cell<Modifiers> = const { std::cell::Cell::new(Modifiers::NONE) };
}

/// The modifiers a QA input line names, as egui-winit reports them: Ctrl is also the
/// command key, except on macOS.
#[cfg(debug_assertions)]
fn qa_modifiers(names: &[&str]) -> Modifiers {
    names.iter().fold(Modifiers::NONE, |held, name| {
        held | match *name {
            "ctrl" if cfg!(target_os = "macos") => Modifiers::CTRL,
            "ctrl" => Modifiers::CTRL | Modifiers::COMMAND,
            "shift" => Modifiers::SHIFT,
            "alt" => Modifiers::ALT,
            _ => Modifiers::NONE,
        }
    })
}

#[cfg(debug_assertions)]
fn qa_capture(ctx: &Context) {
    use eframe::icon_data::IconDataExt as _;
    let Some(trigger) = std::env::var_os("HITSOUNDS_RS_QA_CAPTURE") else {
        return;
    };
    if let Ok(target) = std::fs::read_to_string(&trigger) {
        let _ = std::fs::remove_file(&trigger);
        let target = target.trim().to_owned();
        if !target.is_empty() {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::UserData::new(target)));
        }
    }
    ctx.input(|input| {
        for event in &input.events {
            if let Event::Screenshot {
                user_data, image, ..
            } = event
                && let Some(target) = user_data
                    .data
                    .as_ref()
                    .and_then(|data| data.downcast_ref::<String>())
            {
                let icon = IconData {
                    rgba: image
                        .pixels
                        .iter()
                        .flat_map(|p| p.to_srgba_unmultiplied())
                        .collect(),
                    width: image.size[0] as u32,
                    height: image.size[1] as u32,
                };
                // A QA hook: a bad capture path is reported, not a crash.
                let written = icon
                    .to_png_bytes()
                    .map_err(|e| e.to_string())
                    .and_then(|png| std::fs::write(target, png).map_err(|e| e.to_string()));
                if let Err(error) = written {
                    eprintln!("QA capture to {target:?} failed: {error}");
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn make_synthetic_project(root: &Path) -> PathBuf {
        let mapset = root.join("1 A - B");
        std::fs::create_dir_all(&mapset).unwrap();
        std::fs::write(
            mapset.join("A - B (me) [Hard].osu"),
            "osu file format v14\n\n[General]\nMode: 0\n\n[Metadata]\nVersion:Hard\n\n[TimingPoints]\n0,500,4,2,0,100,1,0\n\n[HitObjects]\n256,192,1000,1,0,0:0:0:0:\n",
        )
        .unwrap();
        let mapset = mapset.canonicalize().unwrap();
        let mut session =
            hs_session::Session::create(Arc::new(|_| {}), &mapset, &root.join("song.hsproj"), None)
                .unwrap();
        session.save().unwrap();
        session.file().to_path_buf()
    }

    fn poll_until(studio: &mut Studio, ctx: &Context, mut done: impl FnMut(&Studio) -> bool) {
        let started = std::time::Instant::now();
        while !done(studio) {
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "timed out waiting for Studio state"
            );
            studio.poll(ctx, 1.0);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn open_dirty_studio(root: &Path) -> (Studio, Context, PathBuf, PathBuf) {
        let recovery_dir = root.join("recovery");
        let file = make_synthetic_project(root);
        let ctx = Context::default();
        let mut studio = Studio::new_for_test(&ctx, recovery_dir.clone());
        poll_until(&mut studio, &ctx, |s| s.state.is_some() && s.ready());
        studio.start(Job::OpenRecent(file.clone()), 1.0);
        poll_until(&mut studio, &ctx, |s| s.active().is_some() && s.ready());
        studio.dispatch(Intent::Job(Job::AddChannel), &ctx, 1.0);
        poll_until(&mut studio, &ctx, |s| {
            s.active().is_some_and(|p| p.dirty) && s.ready()
        });
        let copy = hs_session::recovery::path_for(&recovery_dir, &file);
        assert!(copy.is_file(), "recovery copy should exist after edit");
        (studio, ctx, file, copy)
    }

    #[test]
    fn a_pitch_preview_leaves_the_roll_ready_and_cannot_swallow_the_move() {
        use hs_core::{Channel, Edit, Note};

        let root = tempfile::tempdir().unwrap();
        let (mut studio, ctx, _, _) = open_dirty_studio(root.path());
        let channel = studio.active().unwrap().project.next_channel_id;
        let add = Edit::AddChannel {
            props: (&Channel::instrument(0, "Piano", None)).into(),
            index: None,
            events: vec![],
            notes: vec![Note {
                time: 500,
                key: 60,
                length: 250,
                volume: 1.0,
            }],
        };
        studio.start(Job::Edit(add), 1.0);
        poll_until(&mut studio, &ctx, |s| s.ready());

        // Mouse-up comes before the app polls the pitch preview's reply. A kitless
        // channel deliberately makes the preview fail without needing audio hardware.
        studio.start(
            Job::AuditionNote {
                channel,
                key: 62,
                length: 250,
            },
            1.0,
        );
        assert!(studio.ready(), "the roll must keep tracking the pointer");
        let movement = Edit::MoveNotes {
            channel,
            notes: vec![(500, 60)],
            delta: 250,
            keys: 2,
        };
        studio.dispatch(Intent::Job(Job::Edit(movement)), &ctx, 1.0);
        poll_until(&mut studio, &ctx, |s| !s.preview_in_flight);
        assert!(studio.toast.as_ref().is_some_and(|t| t.error));
        assert_eq!(studio.busy, Some(Busy::UpdatingTimeline));
        poll_until(&mut studio, &ctx, |s| s.ready());
        let piano = studio.active().unwrap().project.channel(channel).unwrap();
        assert!(piano.note((500, 60)).is_none());
        assert!(piano.note((750, 62)).is_some());
    }

    #[test]
    fn transport_queued_during_a_preview_replays_when_it_finishes() {
        use hs_core::{Channel, Edit};

        let root = tempfile::tempdir().unwrap();
        let (mut studio, ctx, _, _) = open_dirty_studio(root.path());
        let channel = studio.active().unwrap().project.next_channel_id;
        let add = Edit::AddChannel {
            props: (&Channel::instrument(0, "Piano", None)).into(),
            index: None,
            events: vec![],
            notes: vec![],
        };
        studio.start(Job::Edit(add), 1.0);
        poll_until(&mut studio, &ctx, |s| s.ready());

        studio.start(
            Job::AuditionNote {
                channel,
                key: 60,
                length: 250,
            },
            1.0,
        );
        // Simulate a transport action arriving while the preview held the session lock,
        // followed by an ordinary edit so it must wait for both before replaying.
        studio.pending_transport = Some(Transport::Seek { ms: 1200.0 });
        studio.dispatch(Intent::Job(Job::AddChannel), &ctx, 1.0);
        poll_until(&mut studio, &ctx, |s| !s.preview_in_flight);
        assert!(
            studio.pending_transport.is_some(),
            "transport stays queued until the ordinary job finishes too"
        );
        studio.settle_until = 0.0;
        studio.toast = None;
        poll_until(&mut studio, &ctx, |s| s.ready());
        assert!(studio.pending_transport.is_none());
        let busy_msg = i18n::t("worker-playback-busy");
        assert!(
            studio.toast.as_ref().is_none_or(|t| t.message != busy_msg),
            "replayed transport should not report playback busy"
        );
        if studio.toast.is_none() {
            assert!(studio.settle_until > 0.0);
        }
    }

    #[test]
    fn unapproved_studio_drop_preserves_recovery_copy() {
        let root = tempfile::tempdir().unwrap();
        let (studio, _, _, copy) = open_dirty_studio(root.path());
        drop(studio);
        assert!(copy.is_file());
    }

    #[test]
    fn unapproved_studio_drop_with_confirm_dialog_open_preserves_recovery_copy() {
        let root = tempfile::tempdir().unwrap();
        let (mut studio, ctx, _, copy) = open_dirty_studio(root.path());
        let mut input = egui::RawInput::default();
        input
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .events
            .push(egui::ViewportEvent::Close);
        let output = ctx.run(input, |ctx| {
            studio.handle_exit_requests(ctx, 1.0);
        });
        assert!(
            output
                .viewport_output
                .get(&egui::ViewportId::ROOT)
                .is_some_and(|v| v.commands.contains(&ViewportCommand::CancelClose))
        );
        assert!(studio.dialog == Some(Dialog::Confirm));
        assert!(!studio.exit_approved);
        drop(studio);
        assert!(copy.is_file());
    }

    #[test]
    fn the_whole_drive_question_blocks_and_returns_to_its_dialog() {
        // D-195: asked from App settings, it is a dialog of its own (so no shortcut or
        // drop acts behind it), and closing it goes back to App settings.
        let ctx = Context::default();
        let recovery = tempfile::tempdir().unwrap();
        let mut studio = Studio::new_for_test(&ctx, recovery.path().to_path_buf());
        studio.dialog = Some(Dialog::Settings);
        studio.library_confirm = Some((std::path::PathBuf::from("C:\\"), false, studio.dialog));
        studio.dialog = Some(Dialog::ConfirmLibrary);
        assert!(studio.shortcut(&ctx, false).is_none());
        studio.dispatch(Intent::DismissDialog, &ctx, 1.0);
        assert!(studio.dialog == Some(Dialog::Settings));
        assert!(studio.library_confirm.is_none());
        // Dismissing App settings then closes it as before.
        studio.dispatch(Intent::DismissDialog, &ctx, 1.0);
        assert!(studio.dialog.is_none());
    }

    #[test]
    fn approved_discard_exit_removes_recovery_copy() {
        let root = tempfile::tempdir().unwrap();
        let (mut studio, ctx, _, copy) = open_dirty_studio(root.path());
        studio.dispatch(Intent::Exit, &ctx, 1.0);
        studio.dispatch(Intent::Confirm(Decision::Discard), &ctx, 1.0);
        assert!(studio.exit_approved);
        drop(studio);
        assert!(!copy.exists());
    }

    #[test]
    fn approved_save_exit_removes_recovery_copy() {
        let root = tempfile::tempdir().unwrap();
        let (mut studio, ctx, _, copy) = open_dirty_studio(root.path());
        studio.dispatch(Intent::Exit, &ctx, 1.0);
        studio.dispatch(Intent::Confirm(Decision::Save), &ctx, 1.0);
        poll_until(&mut studio, &ctx, |s| s.exit_approved);
        drop(studio);
        assert!(!copy.exists());
    }

    /// How often the app refused a quit the OS was waiting on (macOS Quit, logout,
    /// restart) since the last call. Each OS notes its `refuse_quit` calls in test
    /// builds. Letting a quit go on has no platform call at all: the app closes itself.
    fn quit_refusals() -> usize {
        crate::platform::quit_answers::take()
    }

    /// Runs `step` as one egui frame, as the real app's `update` runs inside winit's
    /// event handler, and says whether the frame asked the window to close.
    fn closes_in_frame(ctx: &Context, mut step: impl FnMut(&Context)) -> bool {
        let output = ctx.run(egui::RawInput::default(), |ctx| step(ctx));
        output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .is_some_and(|v| v.commands.contains(&ViewportCommand::Close))
    }

    /// Runs frames that poll the worker until one asks the window to close.
    fn polls_until_close(studio: &mut Studio, ctx: &Context) -> bool {
        let started = std::time::Instant::now();
        while started.elapsed() < Duration::from_secs(10) {
            if closes_in_frame(ctx, |ctx| studio.poll(ctx, 1.0)) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    }

    #[test]
    fn an_approved_quit_closes_the_window_and_never_replies_to_the_os_from_a_frame() {
        let root = tempfile::tempdir().unwrap();
        let (mut studio, ctx, _, _) = open_dirty_studio(root.path());
        quit_refusals();
        studio.dispatch(Intent::Exit, &ctx, 1.0);
        assert!(studio.dialog == Some(Dialog::Confirm));
        assert_eq!(
            quit_refusals(),
            0,
            "nothing is decided while the prompt is up"
        );
        // Discard: the app leaves by its normal close, which ends winit's loop. A reply
        // that made AppKit terminate from here would re-enter winit's handler and abort.
        let closed = closes_in_frame(&ctx, |ctx| {
            studio.dispatch(Intent::Confirm(Decision::Discard), ctx, 1.0)
        });
        assert!(studio.exit_approved);
        assert!(closed, "the app closes itself");
        assert_eq!(quit_refusals(), 0);
    }

    #[test]
    fn a_quit_the_os_waits_on_is_refused_when_the_user_cancels() {
        let root = tempfile::tempdir().unwrap();
        let (mut studio, ctx, _, copy) = open_dirty_studio(root.path());
        quit_refusals();
        studio.dispatch(Intent::Exit, &ctx, 1.0);
        let closed = closes_in_frame(&ctx, |ctx| studio.dispatch(Intent::DismissDialog, ctx, 1.0));
        assert!(!studio.exit_approved && !closed);
        assert_eq!(quit_refusals(), 1);
        assert!(copy.is_file(), "the unsaved work is still protected");
        // Dismissing some other dialog is not a refusal.
        studio.dispatch(Intent::DismissDialog, &ctx, 1.0);
        assert_eq!(quit_refusals(), 0);
    }

    #[test]
    fn a_saved_quit_closes_the_window_once_the_save_it_asked_for_is_done() {
        let root = tempfile::tempdir().unwrap();
        let (mut studio, ctx, _, _) = open_dirty_studio(root.path());
        quit_refusals();
        studio.dispatch(Intent::Exit, &ctx, 1.0);
        studio.dispatch(Intent::Confirm(Decision::Save), &ctx, 1.0);
        assert!(!studio.exit_approved, "the save is still running");
        assert!(
            polls_until_close(&mut studio, &ctx),
            "the app closes itself"
        );
        assert!(studio.exit_approved);
        assert_eq!(quit_refusals(), 0);
    }

    #[test]
    fn a_quit_the_os_waits_on_is_refused_when_the_save_it_asked_for_fails() {
        let root = tempfile::tempdir().unwrap();
        let (mut studio, ctx, file, copy) = open_dirty_studio(root.path());
        // A folder where the project file goes, so saving can't work.
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir(&file).unwrap();
        quit_refusals();
        studio.dispatch(Intent::Exit, &ctx, 1.0);
        studio.dispatch(Intent::Confirm(Decision::Save), &ctx, 1.0);
        poll_until(&mut studio, &ctx, |s| s.ready());
        assert!(!studio.exit_approved);
        assert_eq!(quit_refusals(), 1);
        assert!(studio.toast.as_ref().is_some_and(|toast| toast.error));
        assert!(copy.is_file(), "the unsaved work is still protected");
    }

    #[test]
    fn a_quit_waits_for_unsaved_changes_and_running_jobs_only() {
        let root = tempfile::tempdir().unwrap();
        let (mut studio, ctx, _, _) = open_dirty_studio(root.path());
        assert!(studio.quit_blocked(), "unsaved changes");
        studio.start(Job::Save, 1.0);
        assert!(studio.quit_blocked(), "a job is running");
        poll_until(&mut studio, &ctx, |s| s.ready());
        assert!(!studio.quit_blocked(), "saved and idle: a logout may go on");
        studio.dispatch(Intent::Job(Job::AddChannel), &ctx, 1.0);
        poll_until(&mut studio, &ctx, |s| s.ready());
        assert!(studio.quit_blocked());
        studio.dispatch(Intent::Exit, &ctx, 1.0);
        studio.dispatch(Intent::Confirm(Decision::Discard), &ctx, 1.0);
        assert!(!studio.quit_blocked(), "the exit is decided");
    }

    #[test]
    fn a_crash_on_the_last_run_is_announced_once_when_nothing_else_is_showing() {
        let root = tempfile::tempdir().unwrap();
        let ctx = Context::default();
        let mut studio = Studio::new_for_test(&ctx, root.path().join("recovery"));
        let log = root.path().join("config").join("crash.log");
        let marker = root.path().join(crash::NOTICE);
        std::fs::write(&marker, log.to_string_lossy().as_bytes()).unwrap();
        studio.crash_notice = crash::pending_in(root.path());
        assert!(studio.crash_notice.is_some());

        // Not before the app has loaded, and not over another toast or a dialog: the
        // offer to restore the unsaved project that follows a crash comes first.
        studio.watch_crash_notice(1.0);
        assert!(studio.toast.is_none() && studio.crash_notice.is_some());
        poll_until(&mut studio, &ctx, |s| s.state.is_some() && s.ready());
        studio.announce("restore?", false, 1.0);
        studio.watch_crash_notice(1.0);
        assert!(studio.crash_notice.is_some());
        studio.toast = None;
        studio.dialog = Some(Dialog::Settings);
        studio.watch_crash_notice(2.0);
        assert!(studio.crash_notice.is_some());
        assert!(marker.is_file(), "not used up before it is shown");

        studio.dialog = None;
        studio.watch_crash_notice(3.0);
        let toast = studio.toast.as_ref().expect("the crash notice");
        assert!(toast.error, "it stays until dismissed");
        assert!(
            toast.message.contains(&log.display().to_string()),
            "{}",
            toast.message
        );
        assert!(studio.crash_notice.is_none());
        assert!(!marker.exists(), "told once: the next start stays quiet");
        assert!(crash::pending_in(root.path()).is_none());

        studio.toast = None;
        studio.watch_crash_notice(4.0);
        assert!(studio.toast.is_none());
    }

    #[test]
    fn clean_close_request_approves_exit_without_cancelling() {
        let root = tempfile::tempdir().unwrap();
        let recovery_dir = root.path().join("recovery");
        let file = make_synthetic_project(root.path());
        let ctx = Context::default();
        let mut studio = Studio::new_for_test(&ctx, recovery_dir.clone());
        poll_until(&mut studio, &ctx, |s| s.state.is_some() && s.ready());
        studio.start(Job::OpenRecent(file.clone()), 1.0);
        poll_until(&mut studio, &ctx, |s| s.active().is_some() && s.ready());

        let mut input = egui::RawInput::default();
        input
            .viewports
            .entry(egui::ViewportId::ROOT)
            .or_default()
            .events
            .push(egui::ViewportEvent::Close);
        let output = ctx.run(input, |ctx| {
            studio.handle_exit_requests(ctx, 1.0);
        });
        assert!(
            !output
                .viewport_output
                .get(&egui::ViewportId::ROOT)
                .is_some_and(|v| v.commands.contains(&ViewportCommand::CancelClose))
        );
        assert!(studio.exit_approved);
        drop(studio);
        assert!(!hs_session::recovery::path_for(&recovery_dir, &file).exists());
    }

    #[test]
    fn encore_shortcut_accepts_ctrl_and_command() {
        let root = tempfile::tempdir().unwrap();
        for modifiers in [
            Modifiers::CTRL | Modifiers::SHIFT | Modifiers::ALT,
            Modifiers::COMMAND | Modifiers::SHIFT | Modifiers::ALT,
        ] {
            let ctx = Context::default();
            let studio = Studio::new_for_test(&ctx, root.path().join("recovery"));
            let _ = ctx.run(egui::RawInput::default(), |_| {});
            let input = egui::RawInput {
                modifiers,
                events: vec![Event::Key {
                    key: Key::H,
                    physical_key: Some(Key::H),
                    pressed: true,
                    repeat: false,
                    modifiers,
                }],
                ..Default::default()
            };
            let mut intent = None;
            let _ = ctx.run(input, |ctx| {
                if intent.is_none() {
                    intent = studio.shortcut(ctx, false);
                }
            });
            assert!(matches!(intent, Some(Intent::Show(Dialog::Encore))));
        }
    }
}
