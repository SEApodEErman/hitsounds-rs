//! Which app-wide shortcut was pressed this frame, and the [`Intent`] it stands for.

use super::{Dialog, Intent, Studio, text_has_focus};
use crate::{
    editor::{EditorAction, Panel, Tool},
    shortcuts::{self, Shortcut},
    theme as t,
    worker::Job,
};
use eframe::egui::{self, Context, Event, Key, Modifiers};
use hs_core::project::Monitor;

impl Studio {
    pub(super) fn shortcut(&self, ctx: &Context, alt_space: bool) -> Option<Intent> {
        if self.dialog.is_some()
            || self.editor.has_modal()
            || self.editor.is_renaming()
            || egui::Popup::is_any_open(ctx)
            || text_has_focus(ctx)
        {
            return None;
        }
        // Read before `input_mut`: the context lock is not re-entrant.
        let scale = self.ui_scale();
        let larger = t::step_scale(ctx, scale, true);
        let smaller = t::step_scale(ctx, scale, false);
        let map = shortcuts::current();
        // D-198: while the Browser has the keyboard, its arrows open and close folders.
        let browser = self.editor.browser_has_focus();
        let pressed = |i: &mut egui::InputState, action| map.pressed(i, action);
        ctx.input_mut(|i| {
            // `?` stays a fixed second key for the gesture sheet unless a binding uses
            // it.
            let question = !map.uses(Key::Questionmark)
                && i.events
                    .iter()
                    .any(|event| matches!(event, Event::Text(text) if text == "?"));
            if pressed(i, Shortcut::Help) || question {
                return Some(Intent::Show(Dialog::Help));
            }
            if shortcuts::encore_binding().pressed(i) {
                // D-56: the encore is a visual detail in About and never edits the
                // project.
                return Some(Intent::Show(Dialog::Encore));
            }
            if pressed(i, Shortcut::Palette) {
                return Some(Intent::Show(Dialog::Palette));
            }
            if pressed(i, Shortcut::Settings) {
                return Some(Intent::Show(Dialog::Settings));
            }
            // D-68: browser-style interface scale keys, saved as an app setting.
            if pressed(i, Shortcut::ScaleUp) {
                return larger.map(|s| Intent::Job(Job::UiScale(Some(s))));
            }
            if pressed(i, Shortcut::ScaleDown) {
                return smaller.map(|s| Intent::Job(Job::UiScale(Some(s))));
            }
            if pressed(i, Shortcut::ScaleReset) && scale != 1.0 {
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
            if pressed(i, Shortcut::NewProject) {
                return Some(Intent::Job(Job::Create));
            }
            if pressed(i, Shortcut::OpenProject) {
                return Some(Intent::Job(Job::Open));
            }
            let project = self.active()?;
            if pressed(i, Shortcut::Export) {
                return Some(Intent::OpenExport);
            }
            for panel in Panel::ALL {
                if pressed(i, panel.action()) {
                    return Some(Intent::Editor(EditorAction::Toggle(panel)));
                }
            }
            for tool in Tool::ALL {
                if pressed(i, tool.action()) {
                    return Some(Intent::Editor(EditorAction::Tool(tool)));
                }
            }
            if pressed(i, Shortcut::ToggleWaveform) {
                return Some(Intent::Editor(EditorAction::Waveform));
            }
            if pressed(i, Shortcut::PreviousBookmark) {
                return Some(Intent::Editor(EditorAction::PreviousBookmark));
            }
            if pressed(i, Shortcut::NextBookmark) {
                return Some(Intent::Editor(EditorAction::NextBookmark));
            }
            if !browser && pressed(i, Shortcut::SeekBack) {
                return Some(Intent::Editor(EditorAction::StepSnap(-1)));
            }
            if !browser && pressed(i, Shortcut::SeekForward) {
                return Some(Intent::Editor(EditorAction::StepSnap(1)));
            }
            // D-191: four snaps at once, as Shift+wheel steps.
            if pressed(i, Shortcut::SeekBackFar) {
                return Some(Intent::Editor(EditorAction::StepSnap(-4)));
            }
            if pressed(i, Shortcut::SeekForwardFar) {
                return Some(Intent::Editor(EditorAction::StepSnap(4)));
            }
            if project.layer.file.is_some() {
                if pressed(i, Shortcut::NextIssue) {
                    return Some(Intent::StepIssue { backwards: false });
                }
                if pressed(i, Shortcut::PreviousIssue) {
                    return Some(Intent::StepIssue { backwards: true });
                }
            }
            if pressed(i, Shortcut::Save) {
                return Some(Intent::Job(Job::Save));
            }
            if pressed(i, Shortcut::CloseProject) {
                return Some(Intent::Job(Job::Close));
            }
            if project.can_redo && pressed(i, Shortcut::Redo) {
                return Some(Intent::Job(Job::History { redo: true }));
            }
            if project.can_undo && pressed(i, Shortcut::Undo) {
                return Some(Intent::Job(Job::History { redo: false }));
            }
            if pressed(i, Shortcut::GoToStart) {
                return Some(Intent::Editor(EditorAction::GoToStart));
            }
            if project.stem_ready && pressed(i, Shortcut::ToggleMonitor) {
                let source = match project.project.audio.monitor {
                    Monitor::Original => Monitor::Stems,
                    Monitor::Stems => Monitor::Original,
                };
                return Some(Intent::Job(Job::Monitor(source)));
            }
            // D-46: Alt+Space plays and pauses while Space does.
            let alt_space = alt_space && map.has_plain(Shortcut::PlayPause, Key::Space);
            if pressed(i, Shortcut::PlayPause) || alt_space {
                return Some(Intent::TogglePlayback);
            }
            None
        })
    }
}
