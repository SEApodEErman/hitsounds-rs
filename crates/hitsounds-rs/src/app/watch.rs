//! What the app looks at every frame without being asked: files that changed on disk, the
//! library scan, a downloaded update, and a crash that ended the last run.

use super::{Dialog, Studio, Toast, ToastAction};
use crate::{i18n, update, worker::Job};
use eframe::egui::Context;
use std::{
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

impl Studio {
    /// Tells the user once, after a crash ended the last run, where `crash.log` is. It
    /// stays up until dismissed, like an error. It waits for a quiet moment, so the
    /// offer to restore the unsaved project that usually follows a crash is not pushed
    /// aside, and it is gone from disk only once it has been shown.
    pub(super) fn watch_crash_notice(&mut self, now: f64) {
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
            warning: false,
            since: now,
            action: None,
        });
        pending.told();
    }

    /// D-84: one check after startup, and a toast once an update is downloaded, or on
    /// macOS and Linux once a newer release is found (D-170). The toast waits for a
    /// quiet moment: no other toast, dialog or separation.
    pub(super) fn watch_updates(&mut self, ctx: &Context, now: f64) {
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
                warning: false,
                since: now,
                action: Some(action),
            });
        }
    }

    /// Keeps the scanner in step with the library folders in the settings, and puts its
    /// listings where every view reads them (D-195). The worker's snapshot is replaced
    /// on each reply, so this runs every frame.
    pub(super) fn poll_library(&mut self, ctx: &Context) {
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

    pub(super) fn watch(&mut self, ctx: &Context, now: f64) {
        // Coalesce the multiple filesystem notifications emitted by an editor save
        // (D-20).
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
}
