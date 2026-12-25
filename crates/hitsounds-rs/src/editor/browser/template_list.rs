//! The Browser's Templates list (D-216, templates.md §28.5): the search box, the rows, and
//! the action bar for the selected one.

use super::{
    Browser, BrowserTab,
    rows::{ROW, row_button},
};
use crate::editor::channel_rack::DragItem;
use crate::editor::template_menu::{self, builtin_name, can_save, channel_count, shown_name};
use crate::{
    app::Intent,
    i18n, shortcuts, theme as t,
    views::Emit,
    widgets::{self, Hint, InlineRename},
    worker::{Job, ProjectView, TemplateSource},
};
use eframe::egui::{
    self, AtomExt as _, Button, EventFilter, Id, Key, Modifiers, Response, RichText, ScrollArea,
    Sense, TextEdit, Ui, WidgetInfo, WidgetType, vec2,
};
use egui_phosphor::regular as icons;
use hs_core::{BuiltinTemplate, Template};
use hs_session::template_folder::Listing;
use std::{
    borrow::Cow,
    collections::{BTreeSet, HashSet},
    path::{Path, PathBuf},
};

mod contents;

/// How wide the caret in front of a template is, in points.
const CARET: f32 = 18.0;

/// A destructive template action waiting for confirmation in the action bar.
#[derive(Clone, PartialEq, Eq)]
enum Confirm {
    Delete(PathBuf),
    Update(PathBuf),
}

impl Confirm {
    fn dir(&self) -> &Path {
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
    /// What the search box holds. Every word of it has to be in a template that shows.
    query: String,
    selected: Option<TemplateSource>,
    /// The row clicked last: a template, or a channel of it by its place.
    clicked: Option<(TemplateSource, Option<usize>)>,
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

    /// Whether every word, in lower case, is in its name, a group's or a channel's.
    fn matches(&self, words: &[String]) -> bool {
        let channels = self.template.channels.iter().map(|c| &c.props.name);
        let names: Vec<String> = std::iter::once(&self.name)
            .chain(&self.template.groups)
            .chain(channels)
            .map(|name| name.to_lowercase())
            .collect();
        words
            .iter()
            .all(|word| names.iter().any(|name| name.contains(word)))
    }
}

fn search_id() -> Id {
    Id::new("template-search")
}

impl Browser {
    /// Opens Templates on one that was just saved, ready to be named (D-191).
    pub(in crate::editor) fn show_template(&mut self, dir: PathBuf, name: &str) {
        self.tab = BrowserTab::Templates;
        // A search would hide a template it doesn't match.
        self.templates.query.clear();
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

    /// The Templates list: a search box, the user's templates, then the app's, with an
    /// action bar under them.
    pub(crate) fn template_list(
        &mut self,
        ui: &mut Ui,
        templates: &Listing,
        view: &ProjectView,
        ready: bool,
        emit: Emit<'_>,
    ) {
        self.leave_library();
        let saved = templates.templates.iter().map(|saved| Shown {
            source: TemplateSource::Saved(saved.dir.clone()),
            name: shown_name(&saved.template.name, &saved.dir),
            template: Cow::Borrowed(&saved.template),
        });
        let builtin = BuiltinTemplate::ALL.map(|builtin| Shown {
            source: TemplateSource::Builtin(builtin),
            name: builtin_name(builtin),
            template: Cow::Owned(builtin.template()),
        });
        let all: Vec<Shown<'_>> = saved.chain(builtin).collect();
        let list = &mut self.templates;
        list.forget_gone(&all);
        // Ctrl+F (Cmd+F) searches, as it does for samples (D-198).
        let free = ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && !egui::Popup::is_any_open(ui.ctx());
        if free && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
            ui.memory_mut(|memory| memory.request_focus(search_id()));
        }
        let focused = ui.memory(|memory| memory.focused());
        let searching = focused == Some(search_id());
        self.has_focus = searching || focused.is_some_and(|id| list.row_ids.contains(&id));
        // Taken before the box sees the keys: Enter would only let go of the keyboard.
        if ready && self.has_focus && !list.is_renaming() && !list.has_confirm() {
            list.keyboard(ui, &list.found(&all), searching, emit);
        }
        list.search_box(ui, searching);
        let found = list.found(&all);
        let (saved, builtin) = found.split_at(found.partition_point(|s| s.dir().is_some()));
        // The action bar stays at the bottom of the dock, whatever the list scrolls to.
        egui::TopBottomPanel::bottom("template-actions")
            .frame(egui::Frame::new().inner_margin(egui::Margin {
                top: t::GAP as i8,
                ..Default::default()
            }))
            .show_separator_line(true)
            .show_inside(ui, |ui| {
                let picked = found
                    .iter()
                    .copied()
                    .find(|shown| list.selected.as_ref() == Some(&shown.source));
                list.actions(ui, picked, view, ready, emit);
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(egui::Margin {
                top: t::SMALL as i8,
                ..Default::default()
            }))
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
                        if found.is_empty() {
                            widgets::help(ui, &i18n::t("template-no-match"));
                            return;
                        }
                        if templates.templates.is_empty() && !list.is_searching() {
                            nothing_saved(ui, view, ready, emit);
                        }
                        for shown in saved {
                            list.template(ui, shown, view, ready, emit);
                        }
                        if !builtin.is_empty() {
                            ui.add_space(t::GAP);
                            ui.label(t::meta(i18n::t("template-built-in"), t::DIM));
                        }
                        for shown in builtin {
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

    fn is_searching(&self) -> bool {
        !self.query.trim().is_empty()
    }

    /// The templates the search leaves, in the list's order. The one being renamed stays,
    /// or its box would never close.
    fn found<'s, 'a>(&self, all: &'s [Shown<'a>]) -> Vec<&'s Shown<'a>> {
        let query = self.query.to_lowercase();
        let words: Vec<String> = query.split_whitespace().map(str::to_owned).collect();
        let renamed = self.renaming.as_ref().map(|typing| typing.id.as_path());
        all.iter()
            .filter(|shown| {
                words.is_empty()
                    || (renamed.is_some() && shown.dir() == renamed)
                    || shown.matches(&words)
            })
            .collect()
    }

    /// The search box. Esc clears it, and leaves it once it is empty.
    fn search_box(&mut self, ui: &mut Ui, focused: bool) {
        if focused
            && !self.has_confirm()
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            if self.query.is_empty() {
                ui.memory_mut(|memory| memory.surrender_focus(search_id()));
            } else {
                self.query.clear();
            }
        }
        let search = ui.add(
            TextEdit::singleline(&mut self.query)
                .id(search_id())
                .hint_text(i18n::t("template-search"))
                .desired_width(ui.available_width()),
        );
        if search.changed() {
            self.confirm = None;
        }
        // egui takes the keyboard from a text box on Esc before anything else runs, and
        // the editor would then use the key to clear its selection.
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                search.id,
                EventFilter {
                    horizontal_arrows: true,
                    vertical_arrows: true,
                    escape: true,
                    ..Default::default()
                },
            );
        });
    }

    /// Drops what is about a template that isn't there any more.
    fn forget_gone(&mut self, all: &[Shown<'_>]) {
        let here = |dir: &Path| all.iter().any(|shown| shown.dir() == Some(dir));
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

    /// Selects the template of a row that was clicked. Returns whether that was the second
    /// click of a double-click on the row: egui also counts two quick clicks on different
    /// rows as one, which must not add anything.
    fn click(
        &mut self,
        response: &Response,
        source: &TemplateSource,
        channel: Option<usize>,
    ) -> bool {
        if response.clicked() || response.secondary_clicked() {
            self.select(source);
        }
        if !response.clicked() {
            return false;
        }
        let row = Some((source.clone(), channel));
        let again = self.clicked == row;
        self.clicked = row;
        again && response.double_clicked()
    }

    fn select(&mut self, source: &TemplateSource) {
        if self.selected.as_ref() != Some(source) {
            self.confirm = None;
        }
        self.selected = Some(source.clone());
    }

    /// Keyboard navigation and actions while a template row has focus: arrows step and
    /// open/close, Enter adds, F2 renames and Delete asks to delete. While `searching`,
    /// only stepping and adding: the other keys, and the keyboard, stay the box's.
    fn keyboard(&mut self, ui: &mut Ui, all: &[&Shown<'_>], searching: bool, emit: Emit<'_>) {
        let (down, up, right, left, enter, f2, delete) = ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                !searching && i.consume_key(Modifiers::NONE, Key::ArrowRight),
                !searching && i.consume_key(Modifiers::NONE, Key::ArrowLeft),
                i.consume_key(Modifiers::NONE, Key::Enter),
                !searching && i.consume_key(Modifiers::NONE, Key::F2),
                !searching && i.consume_key(Modifiers::NONE, Key::Delete),
            )
        });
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
            self.focus_selected = !searching;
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
            self.focus_selected = !searching;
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
            self.contents(ui, shown, ready, emit);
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
            self.clicked = None;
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
            Sense::click_and_drag(),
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
        if response.clicked() || response.secondary_clicked() {
            response.request_focus();
        }
        if self.click(&response, &shown.source, None) && ready {
            emit(template_menu::add(shown.source.clone()));
        }
        if ready {
            response.dnd_set_drag_payload(DragItem::Template(shown.source.clone()));
        }
        if response.contains_pointer() {
            widgets::hint(
                ui.ctx(),
                Hint::new(format!("{} · {}", shown.name, shown.summary()))
                    .key(i18n::t("key-click"), i18n::t("browser-do-select"))
                    .key(i18n::t("key-double-click"), i18n::t("template-add"))
                    .key(i18n::t("key-drag"), i18n::t("template-do-drop"))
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
