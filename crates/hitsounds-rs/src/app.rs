//! The app shell's presentation state. Project behavior lives in hs-session (D-48).

use crate::{
    crash,
    editor::{Editor, EditorAction},
    export_view::{ExportPage, Included},
    i18n,
    mapset_picker::{Picker, Purpose, Songs},
    palette::Palette,
    platform, shortcuts, theme as t, views,
    widgets::{self, Hint},
    worker::{Busy, Job, Snapshot, Worker},
};
use eframe::egui::{
    self, ColorImage, Context, IconData, TextureFilter, TextureHandle, TextureOptions,
    ViewportCommand,
};
use hs_core::ChannelId;
use hs_session::{Clock, Transport, separation::SeparatedStem};
use std::time::Duration;

mod dispatch;
mod drum_separation;
mod frame;
mod pressed_shortcut;
#[cfg(debug_assertions)]
mod qa_hooks;
mod quit;
mod replies;
mod watch;

use drum_separation::Running;
pub use drum_separation::SeparationCard;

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
    Editor(EditorAction),
    /// A short message in a toast, such as what Group selection did (keysounds.md §12.5).
    Notice(String),
    /// Open the wiki in the default browser (D-161).
    OpenWiki,
    /// Show a folder in File Explorer (D-160).
    OpenFolder(std::path::PathBuf),
    /// Show the folder the hitsound templates are in, to share one or put one there
    /// (D-216).
    OpenTemplates,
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
    pub warning: bool,
    pub since: f64,
    pub action: Option<ToastAction>,
}

enum Departure {
    Job(Box<Job>),
    Exit,
}

pub struct Studio {
    worker: Worker,
    state: Option<Snapshot>,
    busy: Option<Busy>,
    /// A note preview can precede the one ordinary job on the FIFO worker (keysounds.md
    /// keysounds.md §12.5). It leaves the roll interactive through mouse-up, even on a
    /// slow sample load.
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
    library: crate::library_scanner::Scanner,
    /// A whole drive or the home folder waiting to be confirmed as a library folder,
    /// whether it is the home folder, and the dialog it was asked from, which comes
    /// back when it closes (D-195).
    library_confirm: Option<(std::path::PathBuf, bool, Option<Dialog>)>,
    /// A crash that ended the last run and that the user has not been told about, off
    /// Windows, where nobody sees stderr (cross-platform.md §17.9). Shown once as a
    /// toast.
    crash_notice: Option<crash::Pending>,
    #[cfg(feature = "film-capture")]
    film: Option<crate::film_mode::Film>,
}

/// Where a drop lands when the OS tells nothing about the pointer: off Windows,
/// outside every target, so the editor says where to drop instead of losing the
/// files without a word (D-124, cross-platform.md §17.3). Windows keeps its old
/// behaviour.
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
        // Windows already showed a dialog when it crashed; elsewhere the user is told
        // now.
        studio.crash_notice = if cfg!(windows) {
            None
        } else {
            crash::pending()
        };
        #[cfg(feature = "film-capture")]
        {
            studio.film = crate::film_mode::Film::start(ctx);
        }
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
            library: crate::library_scanner::Scanner::new(library),
            library_confirm: None,
            crash_notice: None,
            #[cfg(feature = "film-capture")]
            film: None,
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
            warning: false,
            since: now,
            action: None,
        });
    }

    fn announce_warning(&mut self, message: impl Into<String>, now: f64) {
        self.toast = Some(Toast {
            message: message.into(),
            error: false,
            warning: true,
            since: now,
            action: None,
        });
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
        // QA and film-capture runs drop through the input hook, whose pointer is not the
        // system cursor.
        #[cfg(any(debug_assertions, feature = "film-capture"))]
        let at = {
            let synthetic_input = {
                #[cfg(debug_assertions)]
                let qa = std::env::var_os("HITSOUNDS_RS_QA_INPUT").is_some();
                #[cfg(not(debug_assertions))]
                let qa = false;
                #[cfg(feature = "film-capture")]
                let film = crate::film_mode::on();
                #[cfg(not(feature = "film-capture"))]
                let film = false;
                qa || film
            };
            if synthetic_input {
                ctx.input(|i| i.pointer.latest_pos())
            } else {
                at
            }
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

    /// Applies the interface scale and keeps the window from getting smaller than its
    /// smallest size, in scaled points (D-63).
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
}

fn text_has_focus(ctx: &Context) -> bool {
    let focused = ctx.memory(|memory| memory.focused());
    focused.is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some())
}

impl eframe::App for Studio {
    #[cfg(any(debug_assertions, feature = "film-capture"))]
    fn raw_input_hook(&mut self, ctx: &Context, input: &mut egui::RawInput) {
        #[cfg(feature = "film-capture")]
        if let Some(mut film) = self.film.take() {
            let status = crate::film_mode::Status {
                busy: !self.ready() || self.pending_transport.is_some(),
                playing: self.clock.playing,
                position_ms: self.clock.position_ms,
            };
            film.before(ctx, input, &status);
            self.film = Some(film);
            return;
        }
        #[cfg(not(debug_assertions))]
        {
            let _ = (ctx, input);
        }
        #[cfg(debug_assertions)]
        {
            qa_hooks::input(ctx, input);
        }
    }

    fn update(&mut self, ctx: &Context, frame: &mut eframe::Frame) {
        #[cfg(debug_assertions)]
        qa_hooks::capture(ctx);
        let now = ctx.input(|i| i.time);
        let hovered = widgets::begin_hints(ctx);
        // cross-platform.md §17.9: off Windows the worker's file dialogs run on this
        // thread.
        self.worker.poll_dialogs(frame);
        self.poll(ctx, now);
        self.poll_separation(now);
        self.poll_made_model(ctx, now);
        self.songs.poll(ctx);
        if let Some(state) = &self.state {
            shortcuts::install(&state.settings.keybinds);
        }
        self.poll_library(ctx);
        self.watch_crash_notice(now);
        self.watch_updates(ctx, now);
        self.handle_exit_requests(ctx, now);
        self.apply_language(ctx);
        self.apply_scale(ctx);
        self.take_drops(ctx, now);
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
        let reduced = self.apply_motion(ctx);
        self.follow_clock(ctx, now);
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
            self.show_home(ctx, entrance, reduced, emit);
        }
        self.show_dialog(ctx, status, reduced, emit);
        self.show_cards(ctx, now, reduced, emit);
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
        // maximized, but restore to the size it had before (see
        // `platform::restore_rect`).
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

#[cfg(test)]
mod tests;
