//! The Browser's Templates list (D-216, templates.md §28.5): the rows, what each template
//! holds, and the action bar for the selected one.

use super::{
    Browser, BrowserTab,
    rows::{ROW, row_button},
};
use crate::editor::channel_rack::{sample_name, set_name, slot_code, sound_name};
use crate::editor::template_menu::{self, builtin_name, can_save, channel_count, shown_name};
use crate::{
    app::Intent,
    i18n, shortcuts, theme as t,
    views::Emit,
    widgets::{self, Hint, InlineRename},
    worker::{Job, ProjectView, TemplateSource},
};
use eframe::egui::{
    self, Align2, AtomExt as _, Button, Color32, EventFilter, FontId, Id, Key, Modifiers, Rect,
    RichText, ScrollArea, Sense, Ui, WidgetInfo, WidgetType, pos2, vec2,
};
use egui_phosphor::regular as icons;
use hs_core::{BuiltinTemplate, ChannelProps, SampleSource, Template, template::TemplateFallback};
use hs_session::template_folder::Listing;
use std::{
    borrow::Cow,
    collections::{BTreeSet, HashSet},
    path::{Path, PathBuf},
};

/// How wide the caret in front of a template is, in points.
const CARET: f32 = 18.0;

/// A destructive template action waiting for confirmation in the action bar.
#[derive(Clone, PartialEq, Eq)]
enum Confirm {
    Delete(PathBuf),
    Update(PathBuf),
}

impl Confirm {
    fn dir(&self) -> &PathBuf {
        match self {
            Self::Delete(dir) | Self::Update(dir) => dir,
        }
    }

    fn dir_mut(&mut self) -> &mut PathBuf {
        match self {
            Self::Delete(dir) | Self::Update(dir) => dir,
        }
    }
}

/// The list's state between frames.
#[derive(Default)]
pub(super) struct TemplateList {
    selected: Option<TemplateSource>,
    /// The templates whose channels show.
    open: HashSet<TemplateSource>,
    renaming: Option<InlineRename<PathBuf>>,
    /// The delete or update waiting for confirmation in the action bar.
    confirm: Option<Confirm>,
    /// Bring the selected row into view: it was just saved, renamed, or stepped to.
    reveal: bool,
    /// Template row widget ids drawn last frame, to tell when the list has keyboard focus.
    row_ids: HashSet<Id>,
    /// Move keyboard focus onto the selected template row after arrow navigation.
    focus_selected: bool,
}

/// A template as the list shows it.
struct Shown<'a> {
    source: TemplateSource,
    name: String,
    template: Cow<'a, Template>,
}

impl Shown<'_> {
    /// The folder of a template the user saved.
    fn dir(&self) -> Option<&Path> {
        match &self.source {
            TemplateSource::Saved(dir) => Some(dir),
            TemplateSource::Builtin(_) => None,
        }
    }

    /// *8 channels · 6 samples*.
    fn summary(&self) -> String {
        let samples: BTreeSet<&Path> = self.template.files().collect();
        let mut parts = vec![channel_count(&self.template)];
        if !samples.is_empty() {
            parts.push(i18n::tf(
                "template-samples",
                &[("count", samples.len().into())],
            ));
        }
        parts.join(" · ")
    }
}

impl Browser {
    /// Opens Templates on one that was just saved, ready to be named (D-191).
    pub(in crate::editor) fn show_template(&mut self, dir: PathBuf, name: &str) {
        self.tab = BrowserTab::Templates;
        self.templates.selected = Some(TemplateSource::Saved(dir.clone()));
        self.templates.renaming = Some(InlineRename::new(dir, name));
        self.templates.confirm = None;
        self.templates.reveal = true;
    }

    /// Follows a renamed template to its new folder (D-216): it stays selected and open,
    /// and in view if the list sorted it away.
    pub(in crate::editor) fn template_renamed(&mut self, old: &Path, new: PathBuf) {
        let list = &mut self.templates;
        let was = TemplateSource::Saved(old.to_path_buf());
        let now = TemplateSource::Saved(new.clone());
        if list.open.remove(&was) {
            list.open.insert(now.clone());
        }
        // Another template may have been picked since: a click on it ends the rename.
        if list.selected.as_ref() == Some(&was) {
            list.selected = Some(now);
            list.reveal = true;
        }
        let waiting = list.confirm.as_mut().map(Confirm::dir_mut);
        let typing = list.renaming.as_mut().map(|typing| &mut typing.id);
        for dir in waiting.into_iter().chain(typing) {
            if dir.as_path() == old {
                dir.clone_from(&new);
            }
        }
    }

    /// The Templates list: the user's, then the app's, with an action bar under them.
    pub(crate) fn template_list(
        &mut self,
        ui: &mut Ui,
        templates: &Listing,
        view: &ProjectView,
        ready: bool,
        emit: Emit<'_>,
    ) {
        self.leave_library();
        let saved: Vec<Shown<'_>> = templates
            .templates
            .iter()
            .map(|saved| Shown {
                source: TemplateSource::Saved(saved.dir.clone()),
                name: shown_name(&saved.template.name, &saved.dir),
                template: Cow::Borrowed(&saved.template),
            })
            .collect();
        let builtin = BuiltinTemplate::ALL.map(|builtin| Shown {
            source: TemplateSource::Builtin(builtin),
            name: builtin_name(builtin),
            template: Cow::Owned(builtin.template()),
        });
        let list = &mut self.templates;
        list.forget_gone(&saved);
        let focused = ui.memory(|memory| memory.focused());
        let has_focus = focused.is_some_and(|id| list.row_ids.contains(&id));
        self.has_focus = has_focus;
        if ready && has_focus && !list.is_renaming() && !list.has_confirm() {
            list.keyboard(ui, &saved, &builtin, emit);
        }
        // The action bar stays at the bottom of the dock, whatever the list scrolls to.
        egui::TopBottomPanel::bottom("template-actions")
            .frame(egui::Frame::new().inner_margin(egui::Margin {
                top: t::GAP as i8,
                ..Default::default()
            }))
            .show_separator_line(true)
            .show_inside(ui, |ui| {
                let picked = saved
                    .iter()
                    .chain(&builtin)
                    .find(|shown| list.selected.as_ref() == Some(&shown.source));
                list.actions(ui, picked, view, ready, emit);
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new())
            .show_inside(ui, |ui| {
                // Keep the scrollbar beside the rows rather than over counts and slot codes.
                ui.style_mut().spacing.scroll.floating = false;
                ScrollArea::vertical()
                    .id_salt("template-rows")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.spacing_mut().interact_size.y = ROW;
                        list.row_ids.clear();
                        if saved.is_empty() {
                            nothing_saved(ui, view, ready, emit);
                        }
                        for shown in &saved {
                            list.template(ui, shown, view, ready, emit);
                        }
                        ui.add_space(t::GAP);
                        ui.label(t::meta(i18n::t("template-built-in"), t::DIM));
                        for shown in &builtin {
                            list.template(ui, shown, view, ready, emit);
                        }
                    });
            });
    }
}

/// What the list says before anything was saved.
fn nothing_saved(ui: &mut Ui, view: &ProjectView, ready: bool, emit: Emit<'_>) {
    widgets::help(ui, &i18n::t("template-none"));
    ui.add_space(t::SMALL);
    let save = Button::new((t::icon(icons::FLOPPY_DISK), i18n::t("template-save-setup")));
    if ui
        .add_enabled(ready && can_save(view, None), save)
        .clicked()
    {
        emit(Intent::Job(Job::SaveTemplate { group: None }));
    }
    ui.add_space(t::SMALL);
}

impl TemplateList {
    pub(super) fn is_renaming(&self) -> bool {
        self.renaming.is_some()
    }

    pub(super) fn has_confirm(&self) -> bool {
        self.confirm.is_some()
    }

    pub(super) fn cancel_confirm(&mut self) {
        self.confirm = None;
        self.focus_selected = true;
    }

    /// Drops what is about a template that isn't there any more.
    fn forget_gone(&mut self, saved: &[Shown<'_>]) {
        let here = |dir: &PathBuf| saved.iter().any(|shown| shown.dir() == Some(dir));
        if let Some(TemplateSource::Saved(dir)) = &self.selected
            && !here(dir)
        {
            self.selected = None;
        }
        self.confirm = self.confirm.take().filter(|confirm| here(confirm.dir()));
        self.renaming = self.renaming.take().filter(|typing| here(&typing.id));
        self.open.retain(|source| match source {
            TemplateSource::Saved(dir) => here(dir),
            TemplateSource::Builtin(_) => true,
        });
    }

    fn select(&mut self, source: &TemplateSource) {
        if self.selected.as_ref() != Some(source) {
            self.confirm = None;
        }
        self.selected = Some(source.clone());
    }

    /// Keyboard navigation and actions while a template row has focus: arrows step and
    /// open/close, Enter adds, F2 renames and Delete asks to delete.
    fn keyboard(
        &mut self,
        ui: &mut Ui,
        saved: &[Shown<'_>],
        builtin: &[Shown<'_>],
        emit: Emit<'_>,
    ) {
        let (down, up, right, left, enter, f2, delete) = ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                i.consume_key(Modifiers::NONE, Key::ArrowRight),
                i.consume_key(Modifiers::NONE, Key::ArrowLeft),
                i.consume_key(Modifiers::NONE, Key::Enter),
                i.consume_key(Modifiers::NONE, Key::F2),
                i.consume_key(Modifiers::NONE, Key::Delete),
            )
        });
        let all: Vec<&Shown<'_>> = saved.iter().chain(builtin).collect();
        if all.is_empty() {
            return;
        }
        let current = self
            .selected
            .as_ref()
            .and_then(|source| all.iter().position(|s| s.source == *source));
        if down || up {
            let next = match current {
                Some(idx) if down => (idx + 1).min(all.len() - 1),
                Some(idx) => idx.saturating_sub(1),
                None => 0,
            };
            self.select(&all[next].source);
            self.reveal = true;
            self.focus_selected = true;
            return;
        }
        let Some(shown) = current.map(|idx| all[idx]) else {
            return;
        };
        if right {
            self.open.insert(shown.source.clone());
            self.focus_selected = true;
        } else if left {
            self.open.remove(&shown.source);
            self.focus_selected = true;
        } else if enter {
            emit(template_menu::add(shown.source.clone()));
            self.focus_selected = true;
        } else if f2 && let Some(dir) = shown.dir() {
            self.renaming = Some(InlineRename::new(dir.to_path_buf(), &shown.name));
        } else if delete && let Some(dir) = shown.dir() {
            self.confirm = Some(Confirm::Delete(dir.to_path_buf()));
        }
    }

    /// One template's row and, while it is open, what it holds.
    fn template(
        &mut self,
        ui: &mut Ui,
        shown: &Shown<'_>,
        view: &ProjectView,
        ready: bool,
        emit: Emit<'_>,
    ) {
        let selected = self.selected.as_ref() == Some(&shown.source);
        let row = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                self.caret(ui, shown);
                self.name_row(ui, shown, selected, view, ready, emit);
            })
            .response;
        if selected && std::mem::take(&mut self.reveal) {
            row.scroll_to_me(None);
        }
        if self.open.contains(&shown.source) {
            let mut select_parent = false;
            ui.push_id(&shown.source, |ui| {
                select_parent = contents(ui, shown, ready, emit);
            });
            if select_parent {
                self.select(&shown.source);
            }
        }
    }

    /// The caret that shows or hides a template's channels. Only it does, so a
    /// double-click that adds a template leaves the list as it is (D-198).
    fn caret(&mut self, ui: &mut Ui, shown: &Shown<'_>) {
        let open = self.open.contains(&shown.source);
        let (glyph, key) = if open {
            (icons::CARET_DOWN, "template-collapse")
        } else {
            (icons::CARET_RIGHT, "template-expand")
        };
        let label = i18n::tf(key, &[("template", shown.name.as_str().into())]);
        let caret = ui
            .scope(|ui| {
                ui.spacing_mut().button_padding = vec2(2.0, 0.0);
                ui.add(
                    Button::new(t::icon(glyph).size(t::META_SIZE))
                        .frame_when_inactive(false)
                        .min_size(vec2(CARET, ROW)),
                )
            })
            .inner;
        caret.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, &label));
        if widgets::describe(caret, &label, "").clicked() {
            self.select(&shown.source);
            if open {
                self.open.remove(&shown.source);
            } else {
                self.open.insert(shown.source.clone());
            }
        }
    }

    fn name_row(
        &mut self,
        ui: &mut Ui,
        shown: &Shown<'_>,
        selected: bool,
        view: &ProjectView,
        ready: bool,
        emit: Emit<'_>,
    ) {
        if let Some(dir) = shown.dir()
            && self
                .renaming
                .as_ref()
                .is_some_and(|typing| typing.id == *dir)
        {
            let size = vec2(ui.available_width(), ROW);
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let dir = dir.to_path_buf();
            let rename = |name| {
                let dir = dir.clone();
                emit(Intent::Job(Job::RenameTemplate { dir, name }));
            };
            widgets::rename_box(
                ui,
                &mut self.renaming,
                &dir,
                rect,
                &shown.name,
                ready,
                rename,
            );
            return;
        }
        let response = row_button(
            ui,
            0,
            (
                t::icon(icons::ROWS).size(t::META_SIZE).color(t::MUTED),
                shown.name.clone().atom_shrink(true),
            ),
            Some(t::meta(shown.template.channels.len().to_string(), t::MUTED)),
            false,
            selected,
            Id::new(("browser-template", &shown.source)),
            Sense::click(),
        );
        self.row_ids.insert(response.id);
        if selected && std::mem::take(&mut self.focus_selected) {
            response.request_focus();
        }
        if response.has_focus() {
            // Keep egui's directional focus navigation from stealing arrows onto other
            // panels while the Templates list handles arrow keys itself.
            ui.memory_mut(|memory| {
                memory.set_focus_lock_filter(
                    response.id,
                    EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        ..Default::default()
                    },
                );
            });
        }
        let was_selected = selected;
        if response.clicked() || response.secondary_clicked() {
            response.request_focus();
            self.select(&shown.source);
        }
        // Only treat a double-click as adding when click #1 was already on this row, so
        // clicking another row's caret and immediately clicking here never adds it.
        if ready && was_selected && response.double_clicked() {
            emit(template_menu::add(shown.source.clone()));
        }
        if response.contains_pointer() {
            widgets::hint(
                ui.ctx(),
                Hint::new(format!("{} · {}", shown.name, shown.summary()))
                    .key(i18n::t("key-click"), i18n::t("browser-do-select"))
                    .key(i18n::t("key-double-click"), i18n::t("template-add"))
                    .key(i18n::t("key-right-click"), i18n::t("browser-do-menu")),
            );
        }
        response.context_menu(|ui| self.menu(ui, shown, view, ready, emit));
    }

    fn menu(
        &mut self,
        ui: &mut Ui,
        shown: &Shown<'_>,
        view: &ProjectView,
        ready: bool,
        emit: Emit<'_>,
    ) {
        ui.set_min_width(t::MENU_WIDTH - 40.0);
        if menu_item(ui, "template-add", ready) {
            emit(template_menu::add(shown.source.clone()));
        }
        let Some(dir) = shown.dir() else {
            return;
        };
        if shown.template.files().next().is_some() && menu_item(ui, "template-add-layout", ready) {
            emit(Intent::Job(Job::ApplyTemplate {
                template: shown.source.clone(),
                with_samples: false,
            }));
        }
        ui.separator();
        let update = ready && can_save(view, None);
        if menu_item(ui, "template-update", update) {
            self.confirm = Some(Confirm::Update(dir.to_path_buf()));
        }
        if menu_item(ui, "rail-rename", true) {
            self.renaming = Some(InlineRename::new(dir.to_path_buf(), &shown.name));
        }
        if ui.button(shortcuts::t("browser-reveal")).clicked() {
            emit(Intent::Reveal(dir.to_path_buf()));
            ui.close();
        }
        ui.separator();
        if ui
            .button(RichText::new(i18n::t("template-delete")).color(t::ERROR))
            .clicked()
        {
            self.confirm = Some(Confirm::Delete(dir.to_path_buf()));
            ui.close();
        }
    }

    /// The action bar: add the selected template, or confirm deleting or updating it.
    fn actions(
        &mut self,
        ui: &mut Ui,
        picked: Option<&Shown<'_>>,
        view: &ProjectView,
        ready: bool,
        emit: Emit<'_>,
    ) {
        let Some(shown) = picked else {
            widgets::help(ui, &i18n::t("template-help"));
            return;
        };
        if self.confirm.is_some() && widgets::escape_pressed(ui.ctx()) {
            self.cancel_confirm();
        }
        if let Some(confirm) = self.confirm.clone() {
            match confirm {
                Confirm::Delete(dir) => {
                    let ask = i18n::tf(
                        "template-delete-ask",
                        &[("template", shown.name.as_str().into())],
                    );
                    ui.add(egui::Label::new(ask).wrap());
                    ui.horizontal_wrapped(|ui| {
                        let delete = RichText::new(i18n::t("template-delete-yes")).color(t::ERROR);
                        if ui.add_enabled(ready, Button::new(delete)).clicked() {
                            self.confirm = None;
                            emit(Intent::Job(Job::DeleteTemplate(dir)));
                        }
                        if ui.button(i18n::t("rail-cancel")).clicked() {
                            self.confirm = None;
                        }
                    });
                }
                Confirm::Update(dir) => {
                    let current = view
                        .project
                        .channels
                        .iter()
                        .filter(|c| !c.is_instrument())
                        .count();
                    let ask = i18n::tf(
                        "template-update-ask",
                        &[
                            ("template", shown.name.as_str().into()),
                            ("old", shown.template.channels.len().into()),
                            ("new", current.into()),
                        ],
                    );
                    ui.add(egui::Label::new(ask).wrap());
                    ui.horizontal_wrapped(|ui| {
                        let replace =
                            RichText::new(i18n::t("template-update-yes")).color(t::WARNING);
                        if ui
                            .add_enabled(ready && can_save(view, None), Button::new(replace))
                            .clicked()
                        {
                            self.confirm = None;
                            emit(Intent::Job(Job::UpdateTemplate(dir)));
                        }
                        if ui.button(i18n::t("rail-cancel")).clicked() {
                            self.confirm = None;
                        }
                    });
                }
            }
            return;
        }
        ui.add(egui::Label::new(t::meta(&shown.name, t::TEXT)).truncate());
        ui.add(egui::Label::new(t::meta(shown.summary(), t::MUTED)).truncate());
        ui.add_enabled_ui(ready, |ui| {
            ui.horizontal_wrapped(|ui| {
                let add = t::primary(ui, i18n::t("template-add"));
                let hint = i18n::t("template-add-hint");
                if widgets::describe(add, &hint, &i18n::t("key-double-click")).clicked() {
                    emit(template_menu::add(shown.source.clone()));
                }
                if shown.dir().is_some() && shown.template.files().next().is_some() {
                    let layout = ui.button(i18n::t("template-without-samples"));
                    if widgets::describe(layout, &i18n::t("template-add-layout-hint"), "").clicked()
                    {
                        emit(Intent::Job(Job::ApplyTemplate {
                            template: shown.source.clone(),
                            with_samples: false,
                        }));
                    }
                }
            });
        });
    }
}

fn menu_item(ui: &mut Ui, key: &str, enabled: bool) -> bool {
    let clicked = ui.add_enabled(enabled, Button::new(i18n::t(key))).clicked();
    if clicked {
        ui.close();
    }
    clicked
}

/// The rows under an open template: its channels in their groups, then the project-wide
/// sounds it brings. Returns whether any child row was clicked (to select its template).
fn contents(ui: &mut Ui, shown: &Shown<'_>, ready: bool, emit: Emit<'_>) -> bool {
    let template = &*shown.template;
    let mut clicked = false;
    let mut drawn = BTreeSet::new();
    for (index, channel) in template.channels.iter().enumerate() {
        let Some(group) = channel.group else {
            clicked |= channel_row(ui, shown, index, 1, ready, emit);
            continue;
        };
        // A group's channels are together, as they are once added (D-177).
        if !drawn.insert(group) {
            continue;
        }
        let name = template.groups.get(group).map_or("", String::as_str);
        clicked |= line(ui, 1, (icons::FOLDER_SIMPLE, t::DIM), name, "", None);
        for (index, member) in template.channels.iter().enumerate() {
            if member.group == Some(group) {
                clicked |= channel_row(ui, shown, index, 2, ready, emit);
            }
        }
    }
    let gear = (icons::SLIDERS_HORIZONTAL, t::DIM);
    if let Some(hitnormal) = &template.default_hitnormal {
        let sound = crate::export_view::addition_only_label(&hitnormal.source);
        let label = i18n::t("project-default-hitnormal");
        let tip = i18n::t("template-default-hitnormal-hint");
        clicked |= line(ui, 1, gear, &label, &sound, Some(&tip));
    }
    let fallback = match template.fallback {
        TemplateFallback::None => None,
        TemplateFallback::DefaultHitnormal => Some(i18n::t("project-default-hitnormal")),
        TemplateFallback::Channel(index) => {
            template.channels.get(index).map(|c| c.props.name.clone())
        }
    };
    if let Some(sound) = fallback {
        let tip = i18n::t("template-fallback-hint");
        clicked |= line(
            ui,
            1,
            gear,
            &i18n::t("project-fallback"),
            &sound,
            Some(&tip),
        );
    }
    if template.slider_samples.is_some() {
        let tip = i18n::t("template-slider-sounds-hint");
        clicked |= line(
            ui,
            1,
            gear,
            &i18n::t("project-slider-sounds"),
            "",
            Some(&tip),
        );
    }
    ui.add_space(t::SMALL);
    clicked
}

/// A channel of an open template. One with a sample file is heard on a click, as it will
/// sound in the project; the skin's own sounds are not (D-157). Returns whether clicked.
fn channel_row(
    ui: &mut Ui,
    shown: &Shown<'_>,
    index: usize,
    depth: usize,
    ready: bool,
    emit: Emit<'_>,
) -> bool {
    let props: &ChannelProps = &shown.template.channels[index].props;
    let sample = sample_name(&props.sample);
    let slot = format!(
        "{} · {}",
        set_name(props.sample_set),
        sound_name(props.hitsound)
    );
    let label = format!("{} · {slot} · {sample}", props.name);
    let heard = shown
        .dir()
        .filter(|_| matches!(props.sample, SampleSource::File { .. }));
    let size = vec2(ui.available_width(), ROW);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        let kind = if heard.is_some() {
            WidgetType::Button
        } else {
            WidgetType::Label
        };
        WidgetInfo::labeled(kind, ready, &label)
    });
    if heard.is_some() && response.hovered() {
        ui.painter().rect_filled(rect, t::SMALL, t::HOVER);
    }
    let colour = if props.color.is_empty() {
        t::DIM
    } else {
        t::channel_color(&props.color)
    };
    let glyph = if heard.is_some() {
        icons::FILE_AUDIO
    } else {
        icons::CIRCLE
    };
    let code = slot_code(props.sample_set, props.hitsound);
    let detail = if heard.is_some() { sample.as_str() } else { "" };
    paint_line(
        ui,
        rect,
        depth,
        (glyph, colour),
        (&props.name, t::TEXT),
        detail,
        &code,
    );
    if response.contains_pointer() {
        let hint = Hint::new(label);
        widgets::hint(
            ui.ctx(),
            if heard.is_some() {
                hint.key(i18n::t("key-click"), i18n::t("browser-do-preview"))
            } else {
                hint
            },
        );
    }
    if ready
        && response.clicked()
        && let Some(dir) = heard
    {
        emit(Intent::Job(Job::AuditionTemplateChannel {
            dir: dir.to_path_buf(),
            channel: index,
        }));
    }
    response.clicked()
}

/// A row that only says something: a group, or a project-wide sound and its value.
/// Returns whether clicked so the parent template becomes selected.
fn line(
    ui: &mut Ui,
    depth: usize,
    icon: (&str, Color32),
    text: &str,
    value: &str,
    tip: Option<&str>,
) -> bool {
    let size = vec2(ui.available_width(), ROW);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let label = if value.is_empty() {
        text.to_owned()
    } else {
        format!("{text} · {value}")
    };
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, &label));
    paint_line(ui, rect, depth, icon, (text, t::MUTED), value, "");
    if response.contains_pointer() {
        let hint = match tip {
            Some(tip) => format!("{label} — {tip}"),
            None => label,
        };
        widgets::hint(ui.ctx(), Hint::new(hint));
    }
    response.clicked()
}

/// Paints an icon, a name, a dimmed detail and a code at the row's end. The name takes up
/// to 60 % of the room and the detail what is left, each cut short with an ellipsis.
fn paint_line(
    ui: &Ui,
    rect: Rect,
    depth: usize,
    (glyph, colour): (&str, Color32),
    (name, name_colour): (&str, Color32),
    detail: &str,
    code: &str,
) {
    let p = ui.painter();
    let y = rect.center().y;
    let left = rect.left() + CARET + (depth as f32 - 1.0) * t::GAP;
    let icon = FontId::new(t::META_SIZE + 1.0, t::icon_family());
    p.text(pos2(left, y), Align2::LEFT_CENTER, glyph, icon, colour);
    let left = left + t::META_SIZE + 6.0;
    let mut right = rect.right() - t::SMALL;
    if !code.is_empty() {
        let font = FontId::monospace(t::META_SIZE);
        let at = pos2(right, y);
        let code = p.text(at, Align2::RIGHT_CENTER, code, font, t::DIM);
        right = code.left() - 6.0;
    }
    let room = right - left;
    let most = if detail.is_empty() { room } else { room * 0.6 };
    let font = FontId::proportional(t::BODY_SIZE);
    let at = pos2(left, y);
    let (drawn, _) =
        widgets::fitted_text(p, at, Align2::LEFT_CENTER, name, font, name_colour, most);
    let from = drawn.right() + 6.0;
    if !detail.is_empty() && right - from > 12.0 {
        let font = FontId::proportional(t::META_SIZE);
        let at = pos2(from, y);
        widgets::fitted_text(
            p,
            at,
            Align2::LEFT_CENTER,
            detail,
            font,
            t::DIM,
            right - from,
        );
    }
}
