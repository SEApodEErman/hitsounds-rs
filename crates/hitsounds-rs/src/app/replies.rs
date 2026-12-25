//! What the worker sends back when a job is done, and what the app does with it.

use super::{Departure, Dialog, Intent, Studio, Toast, ToastAction, restore_notice};
use crate::{
    i18n,
    mapset_picker::Purpose,
    platform,
    worker::{Busy, Outcome, Snapshot},
};
use eframe::egui::Context;
use hs_session::Clock;
use std::sync::{Arc, mpsc::TryRecvError};

impl Studio {
    /// Takes the worker's reply, if one has come: the new picture of the project, then
    /// what the job was for.
    pub(super) fn poll(&mut self, ctx: &Context, now: f64) {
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
        self.adopt(&reply.snapshot, now);
        self.state = Some(reply.snapshot);
        let job = self.busy.take();
        let next = self.after_save.take();
        match reply.result {
            Ok(outcome) => {
                if let Some(outcome) = outcome {
                    self.finish(outcome, ctx, now);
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

    /// Fits the interface to a new picture of the project, or to another project.
    fn adopt(&mut self, snapshot: &Snapshot, now: f64) {
        let same_project = match (self.active(), snapshot.active.as_deref()) {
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
        } else if let (Some(old), Some(new)) = (self.active(), snapshot.active.as_deref())
            && old.layer.file != new.layer.file
        {
            self.editor.layer_changed(new.layer.file.is_some());
        }
        if let Some(view) = &snapshot.active {
            let old = self.state.as_ref().and_then(|state| state.active.as_ref());
            let unchanged = old.is_some_and(|old| Arc::ptr_eq(old, view));
            if !unchanged {
                self.editor.adopt(view);
            }
            // The MIDI import tab exists only while an import is pending (keysounds.md
            // keysounds.md §12.9).
            let was = old.is_some_and(|old| old.import.is_some());
            match (was, view.import.is_some()) {
                (false, true) => self.editor.show_import(),
                (true, false) => self.editor.import_closed(),
                _ => {}
            }
            // So does the hitsound import tab (hitsound-import.md §13.5).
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
    }

    fn finish(&mut self, outcome: Outcome, ctx: &Context, now: f64) {
        match outcome {
            Outcome::Notice(message) => self.announce(message, false, now),
            Outcome::Warning(message) => self.announce_warning(message, now),
            Outcome::Recoverable(copy) => {
                self.toast = Some(Toast {
                    message: i18n::tf(
                        "app-recovery-offer",
                        &[("project", copy.name.as_str().into())],
                    ),
                    error: false,
                    warning: false,
                    since: now,
                    action: Some(ToastAction::Recover),
                });
                self.recovery = Some(copy);
            }
            Outcome::SelectChannel(id) => self.editor.select_channel(id),
            Outcome::SelectHits { hits, notice } => {
                self.editor.select_hits(hits);
                if let Some(message) = notice {
                    self.announce(message, false, now);
                }
            }
            Outcome::PickPreset { path, target } => {
                self.editor.pick_preset(path, target);
            }
            // keysounds.md §12.12: never automatic; the toast offers Reload and Review.
            Outcome::LinksChanged(reports) => {
                let text: Vec<String> = reports
                    .iter()
                    .map(|r| crate::worker::reload_summary(r, true))
                    .collect();
                self.toast = Some(Toast {
                    message: text.join("\n"),
                    error: false,
                    warning: false,
                    since: now,
                    action: Some(ToastAction::MidiChanged(reports[0].index)),
                });
            }
            Outcome::Selected { id, notice } => {
                self.editor.select_channel(id);
                if let Some(message) = notice {
                    self.announce(message, false, now);
                }
            }
            Outcome::TemplateAdded { first, notice } => {
                // Its rows are below all the others, so the first is brought into view.
                self.dispatch(Intent::SelectChannel(first), ctx, now);
                if let Some(message) = notice {
                    self.announce(message, false, now);
                }
            }
            Outcome::TemplateSaved { dir, name, notice } => {
                self.editor.show_template(dir, &name);
                if let Some(message) = notice {
                    self.announce(message, false, now);
                }
            }
            Outcome::TemplateRenamed { old_dir, new_dir } => {
                self.editor.template_renamed(&old_dir, new_dir);
            }
            Outcome::ExportPreview(review) => {
                if let Some(export) = self.export.as_mut() {
                    export.review(review);
                }
            }
            Outcome::ExportDiff(diff) => {
                if let Some(export) = self.export.as_mut() {
                    export.compare(diff);
                }
            }
            Outcome::Exported(result) => {
                self.announce(i18n::t("app-export-written"), false, now);
                if let Some(export) = self.export.as_mut() {
                    export.finish(result);
                }
            }
            Outcome::BackupRestored(report) => {
                self.announce(restore_notice(&report), false, now);
                if let Some(export) = self.export.as_mut() {
                    export.restored();
                }
            }
            Outcome::Separate(request) => self.start_separation(*request, ctx, now),
            Outcome::MapsetMoved { file, moved } => {
                self.open_picker(Purpose::Relocate { file, moved }, ctx);
            }
            Outcome::ChooseAudio(prompt) => {
                let selected = prompt.default_index;
                self.audio_choice = Some((prompt, selected));
                self.dialog = Some(Dialog::ChooseAudio);
            }
            Outcome::LibraryAdded {
                notice,
                show,
                folder,
            } => {
                self.announce(notice, false, now);
                // D-195: only the folder the files went into is read again.
                self.library.refresh(&folder, ctx);
                if let Some(path) = show {
                    self.editor.show_library_file(path);
                }
            }
            Outcome::ConfirmLibrary { path, home } => {
                // A dialog of its own, so nothing acts behind it.
                self.library_confirm = Some((path, home, self.dialog));
                self.dialog = Some(Dialog::ConfirmLibrary);
            }
            Outcome::Created(message) => {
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
        }
    }
}
