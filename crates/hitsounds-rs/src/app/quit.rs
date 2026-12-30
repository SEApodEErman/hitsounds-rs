//! Leaving the open project or the app: asking about unsaved changes first, and letting a
//! running job finish (D-131).

use super::{Departure, Dialog, Studio};
use crate::{mapset_picker::Purpose, platform, worker::Job};
use eframe::egui::{Context, ViewportCommand};

impl Studio {
    pub(super) fn request_departure(&mut self, departure: Departure, ctx: &Context, now: f64) {
        if self.active().is_some_and(|p| p.dirty) {
            self.pending_departure = Some(departure);
            self.dialog = Some(Dialog::Confirm);
        } else {
            self.depart(departure, ctx, now);
        }
    }

    pub(super) fn depart(&mut self, departure: Departure, ctx: &Context, now: f64) {
        match departure {
            // A new project starts by choosing its mapset in the picker (D-82).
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
    pub(super) fn approve_exit(&mut self) {
        self.exit_approved = true;
        self.worker.approve_exit();
    }

    /// Whether leaving has to wait for the app: unsaved changes to ask about, or a job
    /// to let finish (D-131). Closing the window and a macOS quit both go through the
    /// prompt then; otherwise they just proceed.
    pub(super) fn quit_blocked(&self) -> bool {
        !self.exit_approved && (self.busy.is_some() || self.active().is_some_and(|p| p.dirty))
    }

    pub(super) fn handle_exit_requests(&mut self, ctx: &Context, now: f64) {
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

    pub(super) fn request_exit(&mut self, ctx: &Context, now: f64) {
        if self.busy.is_some() {
            self.exit_when_ready = true;
        } else {
            self.request_departure(Departure::Exit, ctx, now);
        }
    }
}
