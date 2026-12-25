//! The Browser dock: its heading, whose buttons follow the open tab, the tab switch, and
//! the list under it (D-206, D-216).

use super::{Browser, BrowserTab};
use crate::editor::{
    EditorAction, Panel, dock_heading, template_menu::save_disabled_reason, timeline::Timeline,
};
use crate::{
    app::Intent,
    i18n, theme as t,
    views::Emit,
    widgets,
    worker::{Job, ProjectView, Snapshot},
};
use eframe::egui::Ui;
use egui_phosphor::regular as icons;
use hs_session::Clock;

impl Browser {
    /// Draws the dock. Returns whether it was closed.
    #[expect(
        clippy::too_many_arguments,
        reason = "each list needs its own part of the editor"
    )]
    pub(in crate::editor) fn dock(
        &mut self,
        ui: &mut Ui,
        state: &Snapshot,
        view: &ProjectView,
        timeline: &mut Timeline,
        clock: &Clock,
        ready: bool,
        emit: Emit<'_>,
    ) -> bool {
        let close = dock_heading(ui, &Panel::Browser.label(), |ui| match self.tab {
            BrowserTab::Samples => self.sample_buttons(ui, ready, emit),
            BrowserTab::Patterns => pattern_buttons(ui, view, ready, emit),
            BrowserTab::Templates => template_buttons(ui, view, ready, emit),
        });
        match self.tabs(ui) {
            BrowserTab::Samples => {
                let target = timeline.channel.and_then(|id| view.project.channel(id));
                self.show(ui, state, target, ready, emit);
            }
            BrowserTab::Patterns => {
                self.patterns(
                    ui,
                    view,
                    &mut timeline.clips,
                    clock.position_ms,
                    ready,
                    emit,
                );
            }
            BrowserTab::Templates => {
                self.template_list(ui, &state.templates, view, ready, emit);
            }
        }
        close
    }

    /// The library isn't on screen: pasted files don't land in it, and the arrow keys are
    /// the playhead's again.
    pub(super) fn leave_library(&mut self) {
        self.panel = None;
        self.has_focus = false;
        self.row_ids.clear();
        self.nav_ids.clear();
    }

    /// The `Samples | Patterns | Templates` switch at the top of the Browser, and the list
    /// it shows (D-206, D-216).
    pub(crate) fn tabs(&mut self, ui: &mut Ui) -> BrowserTab {
        let words = [
            ("browser-tab-samples", "browser-tab-samples-hint"),
            ("browser-tab-patterns", "browser-tab-patterns-hint"),
            ("browser-tab-templates", "browser-tab-templates-hint"),
        ]
        .map(|(label, hint)| (i18n::t(label), i18n::t(hint)));
        let mut segments = Vec::new();
        for ((value, icon), (label, hint)) in [
            (BrowserTab::Samples, icons::WAVEFORM),
            (BrowserTab::Patterns, icons::REPEAT),
            (BrowserTab::Templates, icons::ROWS),
        ]
        .into_iter()
        .zip(&words)
        {
            segments.push(widgets::Segment {
                value,
                icon,
                label,
                hint,
                shortcut: "",
                enabled: true,
            });
        }
        let fit = widgets::segment_fit(ui, &segments, ui.available_width());
        if let Some(tab) = widgets::segmented(ui, self.tab, &segments, fit) {
            self.tab = tab;
        }
        ui.add_space(t::SMALL);
        self.tab
    }

    fn sample_buttons(&mut self, ui: &mut Ui, ready: bool, emit: Emit<'_>) {
        // D-195: a rescan runs off the job worker, so it is always there.
        if t::icon_button(ui, icons::ARROWS_CLOCKWISE, &i18n::t("editor-rescan")).clicked() {
            emit(Intent::RescanLibrary(None));
        }
        if t::icon_button(
            ui,
            icons::ARROWS_IN_LINE_VERTICAL,
            &i18n::t("browser-collapse-all"),
        )
        .clicked()
        {
            self.collapse_all();
        }
        ui.add_enabled_ui(ready, |ui| {
            if t::icon_button(ui, icons::FOLDER_PLUS, &i18n::t("editor-add-folder")).clicked() {
                emit(Intent::Job(Job::AddLibrary));
            }
        });
    }
}

fn pattern_buttons(ui: &mut Ui, view: &ProjectView, ready: bool, emit: Emit<'_>) {
    // Patterns are placed on Base only (D-183).
    ui.add_enabled_ui(ready && view.layer.file.is_none(), |ui| {
        if t::icon_button(ui, icons::PLUS, &i18n::t("browser-new-pattern")).clicked() {
            emit(Intent::Editor(EditorAction::NewPattern));
        }
    });
}

fn template_buttons(ui: &mut Ui, view: &ProjectView, ready: bool, emit: Emit<'_>) {
    ui.add_enabled_ui(ready, |ui| {
        if t::icon_button(ui, icons::ARROWS_CLOCKWISE, &i18n::t("template-rescan")).clicked() {
            emit(Intent::Job(Job::RescanTemplates));
        }
    });
    if t::icon_button(ui, icons::FOLDER_OPEN, &i18n::t("template-open-folder")).clicked() {
        emit(Intent::OpenTemplates);
    }
    let disabled_reason = save_disabled_reason(view, None);
    ui.add_enabled_ui(ready && disabled_reason.is_none(), |ui| {
        let mut response = t::icon_button(ui, icons::FLOPPY_DISK, &i18n::t("template-save-as"));
        if let Some(reason) = disabled_reason {
            response = response.on_disabled_hover_text(i18n::t(reason));
        }
        if response.clicked() {
            emit(Intent::Job(Job::SaveTemplate { group: None }));
        }
    });
}
