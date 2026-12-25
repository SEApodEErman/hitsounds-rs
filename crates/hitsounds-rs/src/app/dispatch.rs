//! What each [`Intent`] does. Views only ask; everything they ask for ends up here.

use super::{Departure, Dialog, Included, Intent, Studio};
use crate::{
    app::Decision,
    export_view::ExportPage,
    i18n,
    mapset_picker::Purpose,
    palette::Palette,
    platform, update, views,
    worker::{Busy, Job},
};
use eframe::egui::Context;
use hs_session::Transport;
use std::time::Duration;

impl Studio {
    pub(super) fn dispatch(&mut self, intent: Intent, ctx: &Context, now: f64) {
        match intent {
            Intent::Exit => self.request_exit(ctx, now),
            Intent::OpenWiki => update::open_wiki(),
            Intent::OpenFolder(path) => {
                if !crate::platform::open_folder(&path) {
                    self.announce(i18n::t("app-folder-gone"), false, now);
                }
            }
            Intent::OpenTemplates => {
                // Made on the first save, so it may not be there yet.
                if let Some(path) = crate::worker::templates_folder()
                    && let Err(error) = std::fs::create_dir_all(&path)
                        .map_err(|e| format!("{}: {e}", path.display()))
                        .and_then(|()| {
                            crate::platform::open_folder(&path)
                                .then_some(())
                                .ok_or_else(|| i18n::t("app-folder-gone"))
                        })
                {
                    self.announce(error, true, now);
                }
            }
            Intent::Reveal(path) => {
                if path.exists() {
                    crate::platform::reveal(&path);
                } else {
                    // A sample whose folder is still there: it is the file that went.
                    let file = hs_session::library_folders::is_audio(&path)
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
            Intent::Confirm(decision) => self.confirm(decision, ctx, now),
            Intent::Job(job) if self.ready() => self.begin(job, ctx, now),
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

    /// The answer to *Save changes?* before the project closes or the app exits.
    fn confirm(&mut self, decision: Decision, ctx: &Context, now: f64) {
        if let Some(departure) = self.pending_departure.take() {
            match decision {
                Decision::Save if self.ready() => {
                    self.dialog = None;
                    self.after_save = Some(departure);
                    self.start(Job::Save, now);
                }
                Decision::Discard if self.ready() || matches!(departure, Departure::Exit) => {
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

    /// Starts a job. Some need something first: a question, or the Export page's notice.
    fn begin(&mut self, job: Job, ctx: &Context, now: f64) {
        match job {
            Job::Create | Job::ImportHitsounds(_) | Job::Open | Job::OpenRecent(_) | Job::Close => {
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
        }
    }
}
