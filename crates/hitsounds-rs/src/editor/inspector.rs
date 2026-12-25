//! The right dock: Channel settings and the per-difficulty review (D-61).
//!
//! Every field applies on change as one undo step (D-43). Rows are a label on the left
//! and a control on the right, grouped under plain section titles.

use super::{Panel, render_data::IssueKind, timeline::Timeline};
use crate::{
    app::Intent,
    i18n, theme as t,
    views::Emit,
    widgets::{self, Segment},
    worker::{Job, ProjectView, SoundFonts},
};
use eframe::egui::{self, Align, Button, Key, Layout, Response, ScrollArea, TextEdit, Ui};
use egui_phosphor::regular as icons;

mod shaping;
pub(super) use shaping::close_expanded;

mod channel_settings;
mod difficulty_rules;
mod instrument_settings;
mod review;
mod slider_bodies;
use channel_settings::channel_settings;
pub(super) use channel_settings::index_cost;
use review::pick_difficulty;

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Tab {
    #[default]
    Channel,
    Review,
    /// The MIDI import, only while one is pending (keysounds.md §12.9).
    Midi,
    /// The hitsound import, only while one is pending (hitsound-import.md §13.5).
    Hitsounds,
}

#[derive(Default)]
pub struct Inspector {
    pub tab: Tab,
    /// The names of the saved MIDI mappings in App settings (keysounds.md §12.9).
    pub midi_maps: Vec<String>,
    pub(super) filter: Option<IssueKind>,
}

impl Inspector {
    /// Draws the dock. Returns true when its close button was pressed.
    #[allow(clippy::too_many_arguments)] // Frame inputs are passed flat, as in the other views.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        view: &ProjectView,
        soundfonts: &SoundFonts,
        timeline: &mut Timeline,
        clock: &hs_session::Clock,
        ready: bool,
        emit: Emit<'_>,
    ) -> bool {
        let mut close = false;
        if (self.tab == Tab::Midi && view.import.is_none())
            || (self.tab == Tab::Hitsounds && view.hs_import.is_none())
        {
            self.tab = Tab::Channel;
        }
        ui.horizontal(|ui| {
            let words = [
                (
                    i18n::t("inspector-tab-channel"),
                    i18n::t("panel-summary-channel"),
                ),
                (
                    i18n::t("inspector-tab-difficulty"),
                    i18n::t("panel-summary-review"),
                ),
                (
                    i18n::t("inspector-tab-midi"),
                    i18n::t("inspector-tab-midi-hint"),
                ),
                (
                    i18n::t("inspector-tab-import"),
                    i18n::t("inspector-tab-import-hint"),
                ),
            ];
            let mut tabs = vec![
                Segment {
                    value: Tab::Channel,
                    icon: icons::SLIDERS_HORIZONTAL,
                    label: &words[0].0,
                    hint: &words[0].1,
                    shortcut: Panel::Channel.shortcut(),
                    enabled: true,
                },
                Segment {
                    value: Tab::Review,
                    icon: icons::LIST_CHECKS,
                    label: &words[1].0,
                    hint: &words[1].1,
                    shortcut: Panel::Review.shortcut(),
                    enabled: true,
                },
            ];
            if view.import.is_some() {
                tabs.push(Segment {
                    value: Tab::Midi,
                    icon: icons::FILE_AUDIO,
                    label: &words[2].0,
                    hint: &words[2].1,
                    shortcut: "",
                    enabled: true,
                });
            }
            if view.hs_import.is_some() {
                tabs.push(Segment {
                    value: Tab::Hitsounds,
                    icon: icons::FILE_ARROW_DOWN,
                    label: &words[3].0,
                    hint: &words[3].1,
                    shortcut: "",
                    enabled: true,
                });
            }
            // The close button keeps its place at the end, however narrow the dock is.
            let close_button = t::CONTROL_HEIGHT + ui.spacing().item_spacing.x;
            let fit = widgets::segment_fit(ui, &tabs, ui.available_width() - close_button);
            let picked = widgets::segmented(ui, self.tab, &tabs, fit);
            if let Some(tab) = picked {
                self.tab = tab;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                close = t::icon_button(ui, icons::X, &i18n::t("editor-hide-panel")).clicked();
            });
        });
        ui.add_space(t::SMALL);
        // D-118: the import tab keeps its actions pinned under its own scroll area.
        if self.tab == Tab::Midi {
            if let Some(import) = &view.import {
                super::midi_import_tab::show(
                    ui,
                    view,
                    import,
                    soundfonts,
                    timeline.rack.library.as_deref(),
                    &self.midi_maps,
                    clock,
                    ready,
                    emit,
                );
            }
            return close;
        }
        if self.tab == Tab::Hitsounds {
            if let Some(import) = &view.hs_import {
                super::hitsound_import_tab::show(ui, view, import, ready, emit);
            }
            return close;
        }
        // egui's floating bar takes no width, so once the panel scrolls it would cover
        // the right-aligned counts and values; keep its full width clear instead.
        let scroll = &mut ui.spacing_mut().scroll;
        scroll.floating_allocated_width = scroll.bar_width;
        // D-118: each tab keeps its own scroll position, so a tab never opens part-way
        // down because another was scrolled.
        ScrollArea::vertical()
            .id_salt(("inspector-scroll", self.tab))
            .auto_shrink([false, false])
            .show(ui, |ui| match self.tab {
                Tab::Channel => {
                    if let Some(channel) = timeline.channel.and_then(|id| view.project.channel(id))
                    {
                        let library = timeline.rack.library.as_deref();
                        let level_open = timeline.level == Some(channel.id);
                        ui.add_enabled_ui(ready, |ui| {
                            channel_settings(
                                ui, view, soundfonts, library, channel, level_open, emit,
                            )
                        });
                    } else {
                        empty(
                            ui,
                            &i18n::t("inspector-no-channel"),
                            &i18n::t("inspector-no-channel-detail"),
                        );
                        if ui
                            .add_enabled(
                                ready,
                                Button::new((
                                    t::icon(icons::PLUS),
                                    i18n::t("inspector-add-channel"),
                                )),
                            )
                            .clicked()
                        {
                            emit(Intent::Job(Job::AddChannel));
                        }
                    }
                }
                Tab::Review => {
                    if let Some(diff) = view
                        .layer
                        .file
                        .as_deref()
                        .and_then(|f| view.project.diff(f))
                    {
                        self.review(ui, view, diff, timeline, ready, emit);
                    } else {
                        pick_difficulty(ui, view, ready, emit);
                    }
                }
                Tab::Midi | Tab::Hitsounds => {}
            });
        close
    }
}

fn empty(ui: &mut Ui, title: &str, body: &str) {
    ui.add_space(t::GAP);
    ui.label(t::display(title, t::TITLE_SIZE));
    widgets::help(ui, body);
    ui.add_space(t::GAP);
}

/// Runs a value control and reports the value once the user lets go, so one drag is
/// one edit. The value is then held until the worker's edit comes back.
pub fn committed<T: Copy + PartialEq + Send + Sync + 'static>(
    ui: &mut Ui,
    salt: &str,
    original: T,
    control: impl FnOnce(&mut Ui, &mut T) -> Response,
) -> Option<T> {
    let id = ui.id().with(("draft", salt));
    let now = ui.input(|input| input.time);
    let mut held = ui.data(|data| data.get_temp::<(T, f64)>(id));
    if let Some((value, until)) = held
        && until.is_finite()
        && (value == original || now > until)
    {
        held = None;
    }
    let mut value = held.map_or(original, |held| held.0);
    let before = value;
    let response = control(ui, &mut value);
    let mut commit = None;
    if response.dragged() {
        held = Some((value, f64::INFINITY));
    } else if response.drag_stopped() || value != before {
        if value != original {
            commit = Some(value);
            held = Some((value, now + 0.5));
        } else {
            held = None;
        }
    }
    if held.is_some_and(|held| held.1.is_finite()) {
        ui.ctx().request_repaint();
    }
    ui.data_mut(|data| match held {
        Some(held) => data.insert_temp(id, held),
        None => data.remove::<(T, f64)>(id),
    });
    commit
}

/// A labelled one-line text field that applies on Enter or when it loses focus.
/// A text box that applies on Enter or leaving it. `salt` names its draft, so the
/// localized `label` can change without losing it (D-151).
pub fn text_field(ui: &mut Ui, salt: &str, label: &str, original: &str) -> Option<String> {
    let id = ui.id().with(salt);
    let mut draft = ui
        .data(|data| data.get_temp::<String>(id))
        .unwrap_or_else(|| original.into());
    let response = widgets::field(ui, label, |ui| {
        ui.add(
            TextEdit::singleline(&mut draft)
                .id(id.with("input"))
                .desired_width(ui.available_width() - 8.0),
        )
    });
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, ui.is_enabled(), label)
    });
    if ui.input(|input| input.key_pressed(Key::Escape)) {
        ui.data_mut(|data| data.remove::<String>(id));
        None
    } else if response.lost_focus()
        || response.has_focus() && ui.input(|input| input.key_pressed(Key::Enter))
    {
        ui.data_mut(|data| data.remove::<String>(id));
        (draft != original).then_some(draft)
    } else {
        if response.changed() {
            ui.data_mut(|data| data.insert_temp(id, draft));
        }
        None
    }
}
