//! D-45: a virtualized tree/search view of the sample library. The app's scanner lists
//! the folders (D-195) and the worker auditions files. Keysound kits (D-99) show as
//! folders with a keys icon and drag onto the rack.
//!
//! Rows are indexes into the listing, never paths (D-197): a path is built only for a
//! row being drawn and for the selection, so every file and every search result can be
//! listed. Recent and Favourites sit above the tree (D-198).

use super::OsDrop;
use crate::{
    app::Intent,
    i18n, theme as t,
    views::Emit,
    widgets,
    worker::{Job, Snapshot},
};
use eframe::egui::{self, Button, EventFilter, Id, Key, Modifiers, Pos2, Rect, TextEdit, Ui};
use egui_phosphor::regular as icons;
use hs_core::{Channel, PatternId};
use hs_session::library_folders::Libraries;
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
};

mod actions;
mod dock;
mod keyboard;
mod listing;
mod pattern_list;
mod rows;
mod template_list;
use actions::add_files;
pub(super) use actions::kit_path;
use listing::{Found, same_listing};
use rows::ROW;

/// Where a row is: the tree, Recent, or one favourite's subtree. Rows in different
/// sections never share an egui ID or an expanded state (D-198).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Section {
    Tree,
    Recent,
    Favourite(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Head {
    Recent,
    Favourites,
}

/// One line of the Browser: indexes into the listing, about 16 bytes (D-197).
#[derive(Clone, Copy, Debug)]
enum Row {
    Header(Head),
    Folder {
        root: u16,
        folder: u32,
        depth: u16,
        section: Section,
        /// A search result: its folder path is shown after its name.
        found: bool,
    },
    Sample {
        root: u16,
        file: u32,
        depth: u16,
        section: Section,
        found: bool,
    },
    /// *Show all* under Recent.
    More(u16),
    Note(u32),
}

/// A line of the listing that isn't a file, put into words when drawn so a language
/// switch rewords it at once (D-151).
enum Note {
    /// How many search results there are (D-198).
    Matches(usize),
    /// A folder could not be read: the operating system's words.
    Error(String),
}

impl Note {
    fn text(&self) -> String {
        match self {
            Self::Matches(count) => i18n::tf("browser-matches", &[("count", (*count).into())]),
            Self::Error(error) => error.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Selected {
    path: PathBuf,
    section: Section,
    /// The library folder the row was picked in, so a row inside nested library
    /// folders stays in the one it was picked in; `None` until a fresh copy is listed.
    root: Option<PathBuf>,
}

/// How a row is brought into view.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Reveal {
    /// Centred: *Show in folder* and a fresh copy, which jump.
    Centre(usize),
    /// Scrolled only as far as it takes: the arrows.
    Near(usize),
}

#[derive(Default)]
pub struct Browser {
    listing: Option<Arc<Libraries>>,
    /// Expanded folders by section, library folder and folder index (D-197).
    expanded: HashSet<(Section, u16, u32)>,
    /// Library folders seen before: a new one starts open.
    seen: HashSet<PathBuf>,
    /// Kits by library folder and folder index.
    kits: HashMap<(u16, u32), usize>,
    /// The lowercased path of every folder, per library folder, built for the first
    /// search after the listing changes.
    folder_paths: Vec<Vec<String>>,
    rows: Vec<Row>,
    notes: Vec<Note>,
    query: String,
    /// *Search in this folder* (D-198).
    scope: Option<PathBuf>,
    found: Option<Found>,
    recent: Vec<PathBuf>,
    favourites: Vec<PathBuf>,
    /// The favourites by host key, which ignores case and slashes on Windows as the
    /// settings do (D-165), so a star never disagrees with the menu.
    favourite_keys: HashSet<String>,
    /// A token per favourite, kept while it stays a favourite, so its subtree stays
    /// open when another favourite is added or removed.
    favourite_tokens: HashMap<String, u16>,
    recent_closed: bool,
    favourites_closed: bool,
    recent_all: bool,
    selected: Option<Selected>,
    selected_row: Option<usize>,
    focus: bool,
    /// A Browser row or its search box had the keyboard last frame, so Left and Right
    /// are the Browser's, not the playhead's (D-198, D-174).
    has_focus: bool,
    reveal: Option<Reveal>,
    /// The list's scroll offset last frame, so the arrows scroll only as they must.
    scrolled: f32,
    /// The folder and sample rows drawn last frame, to tell when one has the focus.
    row_ids: HashSet<Id>,
    /// The section headers and *Show all*: the keyboard on one of them is the
    /// Browser's for Up and Down, but Left, Right and Enter are the row's own.
    nav_ids: HashSet<Id>,
    /// Where files from another app are being dragged, in points (D-124).
    pub drag: Option<Pos2>,
    /// Files from another app dropped this frame, for a folder row to take (D-124).
    pub drop: Option<OsDrop>,
    /// The folder of the row clicked last: Ctrl+V pastes files there (D-124).
    folder: Option<PathBuf>,
    /// A file to select and scroll to once the listing has it (D-124).
    pending: Option<PathBuf>,
    /// The dock's area while it shows the library, for drops and pastes: the other tabs
    /// take no files.
    panel: Option<Rect>,
    pub(crate) tab: BrowserTab,
    /// A pattern being renamed in the Patterns list.
    renaming: Option<widgets::InlineRename<PatternId>>,
    templates: template_list::TemplateList,
}

/// The Browser's lists: the sample library, the project's patterns (D-206) and the
/// hitsound templates (D-216).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BrowserTab {
    #[default]
    Samples,
    Patterns,
    Templates,
}

impl Browser {
    /// A Browser with Recent and Favourites as they were left last time (D-198).
    pub fn with_sections_closed(recent: bool, favourites: bool) -> Self {
        Self {
            recent_closed: recent,
            favourites_closed: favourites,
            ..Self::default()
        }
    }

    /// Whether Recent and Favourites are collapsed, for the next start.
    pub fn sections_closed(&self) -> (bool, bool) {
        (self.recent_closed, self.favourites_closed)
    }

    fn is_favourite(&self, path: &Path) -> bool {
        self.favourite_keys
            .contains(&hs_core::paths::host_key(path))
    }

    /// Keeps each favourite's token while it stays one, and gives new ones the next.
    fn set_favourites(&mut self, favourites: Vec<PathBuf>) {
        let keys: Vec<String> = favourites
            .iter()
            .map(|p| hs_core::paths::host_key(p))
            .collect();
        self.favourite_tokens.retain(|key, _| keys.contains(key));
        for key in &keys {
            if !self.favourite_tokens.contains_key(key) {
                let next = (0..=u16::MAX)
                    .find(|t| !self.favourite_tokens.values().any(|v| v == t))
                    .unwrap_or(0);
                self.favourite_tokens.insert(key.clone(), next);
            }
        }
        let live: HashSet<u16> = self.favourite_tokens.values().copied().collect();
        self.expanded.retain(|(section, _, _)| match section {
            Section::Favourite(token) => live.contains(token),
            _ => true,
        });
        self.favourite_keys = keys.into_iter().collect();
        self.favourites = favourites;
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        state: &Snapshot,
        channel: Option<&Channel>,
        ready: bool,
        emit: Emit<'_>,
    ) {
        self.panel = Some(ui.max_rect());
        let roots = &state.settings.library;
        if self.drop_here() && roots.is_empty() {
            self.drop = None;
            emit(Intent::Notice(i18n::t("browser-add-folder-first")));
        }
        if state.settings.library.is_empty() {
            self.has_focus = false;
            self.row_ids.clear();
            self.nav_ids.clear();
            ui.add_space(t::GAP);
            ui.label(t::display(i18n::t("browser-no-folders"), t::TITLE_SIZE));
            widgets::help(ui, &i18n::t("browser-no-folders-help"));
            ui.add_space(t::SMALL);
            if ui
                .add_enabled(
                    ready,
                    Button::new((t::icon(icons::FOLDER_PLUS), i18n::t("browser-add-folder"))),
                )
                .clicked()
            {
                emit(Intent::Job(Job::AddLibrary));
            }
            return;
        }
        let mut dirty = false;
        if !same_listing(self.listing.as_ref(), state.library.as_ref()) {
            self.replace_listing(state.library.clone());
            dirty = true;
        }
        if self.recent != state.settings.library_recent
            || self.favourites != state.settings.library_favourites
        {
            self.recent = state.settings.library_recent.clone();
            self.set_favourites(state.settings.library_favourites.clone());
            dirty = true;
        }
        let search_focused = ui.memory(|memory| memory.has_focus(search_id()));
        // Ctrl+F (Cmd+F) searches, inside the selected folder when one is (D-198).
        let free = ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && !egui::Popup::is_any_open(ui.ctx());
        if free && ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
            // Pressed again in the box, it keeps the scope as it is, even cleared.
            if !search_focused && let Some(folder) = self.selected_folder() {
                self.scope = Some(folder);
                dirty = true;
            }
            ui.memory_mut(|memory| memory.request_focus(search_id()));
        }
        // D-198: Enter in the box loads the row the arrows reached. Taken before the box
        // sees it, which would only let go of the keyboard.
        let enter = ready
            && search_focused
            && self.selected_row.is_some()
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        // Esc clears the query, then any folder scope, then leaves the box without
        // reaching the timeline to drop its hit selection.
        if search_focused && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            if !self.query.is_empty() {
                self.query.clear();
                dirty = true;
            } else if self.scope.is_some() {
                self.scope = None;
                dirty = true;
            } else {
                ui.memory_mut(|memory| memory.surrender_focus(search_id()));
            }
        }
        // Backspace in an empty box drops the folder chip.
        if search_focused
            && self.query.is_empty()
            && self.scope.is_some()
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Backspace))
        {
            self.scope = None;
            dirty = true;
        }
        ui.horizontal(|ui| {
            if let Some(scope) = &self.scope {
                let name = scope.file_name().map_or_else(
                    || scope.display().to_string(),
                    |n| n.to_string_lossy().into_owned(),
                );
                // At most half the row, its name cut, so the box stays wide enough to
                // type in; the whole path shows on hover.
                let widest = (ui.available_width() / 2.0).max(4.0 * ROW);
                let chip = ui
                    .scope(|ui| {
                        ui.set_max_width(widest);
                        ui.add(
                            Button::new((
                                i18n::tf("browser-scope", &[("folder", name.as_str().into())]),
                                t::icon(icons::X).size(t::META_SIZE),
                            ))
                            .truncate(),
                        )
                    })
                    .inner
                    .on_hover_text(format!(
                        "{}\n{}",
                        scope.display(),
                        i18n::t("browser-clear-scope")
                    ));
                if chip.clicked() {
                    self.scope = None;
                    dirty = true;
                }
            }
            let search = ui.add(
                TextEdit::singleline(&mut self.query)
                    .id(search_id())
                    .hint_text(i18n::t("browser-search"))
                    .desired_width(ui.available_width()),
            );
            dirty |= search.changed();
            // egui drops a text box's focus on Esc before widgets run, which would let
            // the editor consume Esc to clear its selection instead.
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
        });
        if dirty {
            self.rebuild();
        }
        if enter && let Some(index) = self.selected_row {
            self.activate(index, false, channel, emit);
        }
        // The action bar stays at the bottom of the dock, whatever the list scrolls to.
        egui::TopBottomPanel::bottom("browser-actions")
            .frame(egui::Frame::new().inner_margin(egui::Margin {
                top: t::GAP as i8,
                ..Default::default()
            }))
            .show_separator_line(true)
            .show_inside(ui, |ui| self.actions(ui, channel, ready, emit));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(egui::Margin {
                top: t::SMALL as i8,
                ..Default::default()
            }))
            .show_inside(ui, |ui| self.rows(ui, state, channel, ready, emit));
        // D-124: a drop in the dock but on no folder goes to the only folder, if one.
        if self.drop_here() {
            let drop = self.drop.take().expect("checked above");
            match roots.as_slice() {
                [root] => add_files(emit, root, drop.files),
                _ => emit(Intent::Notice(i18n::t("browser-drop-on-folder"))),
            }
        }
        if self
            .drag
            .is_some_and(|at| self.panel.is_some_and(|p| p.contains(at)))
        {
            ui.ctx().request_repaint();
        }
    }

    /// Whether a Browser row or its search box had the keyboard last frame, so the
    /// arrow keys are the Browser's (D-198).
    pub fn has_focus(&self) -> bool {
        self.has_focus
    }

    /// Whether a pattern or template is currently being renamed inline.
    pub fn is_renaming(&self) -> bool {
        self.renaming.is_some() || self.templates.is_renaming()
    }

    /// Whether the Templates tab is asking to confirm a delete or update.
    pub fn has_template_confirm(&self) -> bool {
        self.tab == BrowserTab::Templates && self.templates.has_confirm()
    }

    /// Dismisses an active delete or update confirmation on the Templates tab.
    pub fn cancel_template_confirm(&mut self) {
        self.templates.cancel_confirm();
    }

    /// Closes every folder but the library folders themselves, favourites' included
    /// (D-198).
    pub fn collapse_all(&mut self) {
        self.expanded
            .retain(|(section, _, folder)| *section == Section::Tree && *folder == 0);
        self.rebuild();
    }

    fn drop_here(&self) -> bool {
        self.drop
            .as_ref()
            .is_some_and(|drop| self.panel.is_some_and(|panel| panel.contains(drop.pos)))
    }

    /// Whether `at` is over the library: over the dock, with Samples open.
    pub fn contains(&self, at: Pos2) -> bool {
        self.panel.is_some_and(|panel| panel.contains(at))
    }

    /// Selects `path` in the tree and scrolls to it once the listing has it, opening its
    /// folders: a file just copied into the library (D-124), or *Show in folder*
    /// (D-198), which also clears the search. Ctrl+V then pastes beside it, or into it
    /// once the listing says it is a folder.
    pub fn show_file(&mut self, path: PathBuf) {
        self.folder = path.parent().map(Path::to_path_buf);
        self.selected = Some(Selected {
            path: path.clone(),
            section: Section::Tree,
            root: None,
        });
        self.pending = Some(path);
        self.rebuild();
    }
}

fn search_id() -> Id {
    Id::new("browser-search")
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod speed_tests;
