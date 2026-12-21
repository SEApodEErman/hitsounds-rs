//! D-45: a virtualized tree/search view of the sample library. The app's scanner lists
//! the folders (D-195) and the worker auditions files. Keysound kits (D-99) show as
//! folders with a keys icon and drag onto the rack.
//!
//! Rows are indexes into the listing, never paths (D-197): a path is built only for a
//! row being drawn and for the selection, so every file and every search result can be
//! listed. Recent and Favourites sit above the tree (D-198).

use super::{Act, OsDrop, canvas::edit, clips::Clips, rail::DragItem};
use crate::{
    app::Intent,
    i18n, keys,
    scanner::RootState,
    theme as t,
    views::Emit,
    widgets,
    worker::{Job, ProjectView, Snapshot},
};
use eframe::egui::{
    self, Align, Align2, AtomExt as _, Button, FontId, Id, Key, Layout, Modifiers, Pos2, Rect,
    RichText, ScrollArea, Sense, StrokeKind, TextEdit, Ui, UiBuilder, WidgetInfo, WidgetType, pos2,
    vec2,
};
use egui_phosphor::regular as icons;
use hs_core::{Channel, Edit, Pattern, PatternId};
use hs_session::{
    keysounds::KitFolder,
    library::{Entry, Libraries, LibraryFolder, fold, natural_order},
    settings::MAX_LIBRARY_RECENT,
};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
};

const ROW: f32 = 22.0;
/// Recent shows this many until *Show all* (D-198).
const RECENT_SHOWN: usize = 8;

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

/// A search's results, kept so a longer query only filters them (D-197).
struct Found {
    terms: Vec<String>,
    scope: Option<PathBuf>,
    listing: Arc<Libraries>,
    kits: Vec<(u16, u32)>,
    files: Vec<(u16, u32)>,
}

/// What a click on a row asks for, done once the rows are drawn.
enum Do {
    Toggle {
        section: Section,
        root: u16,
        folder: u32,
        subtree: bool,
    },
    Head(Head),
    ShowAllRecent,
    Scope(PathBuf),
    ShowInFolder(PathBuf),
}

#[derive(Default)]
pub struct Library {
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
    /// The dock's area, for drops and pastes.
    panel: Option<Rect>,
    /// Samples or Patterns (D-206).
    pub(crate) tab: BrowserTab,
    /// A pattern being renamed in the Patterns list, with the name typed so far.
    renaming: Option<(PatternId, String)>,
}

/// The Browser's two lists (D-206): the sample library, or the project's patterns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BrowserTab {
    #[default]
    Samples,
    Patterns,
}

/// One row of the Patterns list, in points.
const PATTERN_ROW: f32 = 34.0;

impl Library {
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

    /// Closes every folder but the library folders themselves, favourites' included
    /// (D-198).
    /// The `Samples | Patterns` switch at the top of the Browser (D-206), and the list
    /// it shows.
    pub(crate) fn tabs(&mut self, ui: &mut Ui) -> BrowserTab {
        let (samples, patterns) = (
            i18n::t("browser-tab-samples"),
            i18n::t("browser-tab-patterns"),
        );
        let (samples_hint, patterns_hint) = (
            i18n::t("browser-tab-samples-hint"),
            i18n::t("browser-tab-patterns-hint"),
        );
        let segments = [
            widgets::Segment {
                value: BrowserTab::Samples,
                icon: icons::WAVEFORM,
                label: &samples,
                hint: &samples_hint,
                shortcut: "",
                enabled: true,
            },
            widgets::Segment {
                value: BrowserTab::Patterns,
                icon: icons::REPEAT,
                label: &patterns,
                hint: &patterns_hint,
                shortcut: "",
                enabled: true,
            },
        ];
        let labels = widgets::segmented_width(ui, &segments, true) <= ui.available_width();
        if let Some(tab) = widgets::segmented(ui, self.tab, &segments, labels) {
            self.tab = tab;
        }
        ui.add_space(t::SMALL);
        self.tab
    }

    /// The Patterns list (D-206): *New pattern*, then every pattern with its colour,
    /// length, clip count and loop button. A click makes it the brush the Clips strip
    /// stamps, a double-click opens it, and a right-click offers the rest.
    pub(crate) fn patterns(
        &mut self,
        ui: &mut Ui,
        view: &ProjectView,
        clips: &mut Clips,
        playhead: f64,
        ready: bool,
        emit: Emit<'_>,
    ) {
        self.has_focus = false;
        self.row_ids.clear();
        self.nav_ids.clear();
        let base = view.layer.file.is_none();
        if ui
            .add_enabled(
                ready && base,
                Button::new((t::icon(icons::PLUS), i18n::t("browser-new-pattern"))),
            )
            .clicked()
        {
            emit(Intent::Editor(Act::NewPattern));
        }
        if !base {
            self.renaming = None;
            widgets::help(ui, &i18n::t("browser-patterns-base-only"));
        }
        ui.add_space(t::SMALL);
        if view.project.patterns.is_empty() {
            widgets::help(ui, &i18n::t("browser-no-patterns"));
            return;
        }
        ScrollArea::vertical()
            .id_salt("pattern-list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                for pattern in &view.project.patterns {
                    self.pattern_row(ui, view, clips, pattern, (playhead, ready), emit);
                }
            });
    }

    /// One pattern of the Patterns list (D-206).
    fn pattern_row(
        &mut self,
        ui: &mut Ui,
        view: &ProjectView,
        clips: &mut Clips,
        pattern: &Pattern,
        (playhead, ready): (f64, bool),
        emit: Emit<'_>,
    ) {
        let base = view.layer.file.is_none();
        let uses = view
            .project
            .clips
            .iter()
            .filter(|c| c.pattern == pattern.id)
            .count();
        let active = clips.active == Some(pattern.id);
        let looping = clips.looping.is_some_and(|(id, _)| id == pattern.id);
        let width = ui.available_width();
        let (rect, response) = ui.allocate_exact_size(vec2(width, PATTERN_ROW), Sense::click());
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::SelectableLabel, ready, active, &pattern.name)
        });
        let colour = super::clips::pattern_color(pattern.id);
        let p = ui.painter();
        p.rect(
            rect,
            t::SMALL,
            if active {
                t::ACCENT_SURFACE
            } else if response.hovered() {
                t::HOVER
            } else {
                t::SURFACE
            },
            t::stroke(if active { t::ACCENT } else { t::EDGE }),
            StrokeKind::Inside,
        );
        p.rect_filled(
            Rect::from_min_size(rect.min + vec2(4.0, 6.0), vec2(4.0, rect.height() - 12.0)),
            1,
            colour,
        );
        // The loop preview at the row's end (D-206).
        let button =
            Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), vec2(24.0, 24.0));
        let text_width = button.left() - rect.left() - 20.0;
        let renaming = self.renaming.as_mut().filter(|(id, _)| *id == pattern.id);
        if let Some((_, name)) = renaming {
            let field = Rect::from_min_size(rect.min + vec2(14.0, 6.0), vec2(text_width, 22.0));
            let edited = ui.put(field, TextEdit::singleline(name).desired_width(text_width));
            if !edited.has_focus() && !edited.lost_focus() {
                edited.request_focus();
            }
            let enter = ui.input(|i| i.key_pressed(Key::Enter));
            let escape = ui.input(|i| i.key_pressed(Key::Escape));
            if escape {
                self.renaming = None;
            } else if edited.lost_focus() || enter {
                let name = name.trim().to_owned();
                self.renaming = None;
                if !name.is_empty() && name != pattern.name {
                    edit(
                        emit,
                        Edit::PutPattern {
                            pattern: Pattern {
                                name,
                                ..pattern.clone()
                            },
                            clips: Vec::new(),
                        },
                    );
                }
            }
        } else {
            let p = ui.painter();
            widgets::fitted_text(
                p,
                pos2(rect.left() + 14.0, rect.top() + 11.0),
                Align2::LEFT_CENTER,
                &pattern.name,
                FontId::proportional(t::BODY_SIZE),
                if active { t::TEXT } else { t::MUTED },
                text_width,
            );
            let beats = (pattern.length / hs_core::pattern::TICKS_PER_BEAT).max(1);
            let meta = format!(
                "{} · ×{uses}",
                i18n::tf("pattern-beats", &[("count", beats.into())])
            );
            widgets::fitted_text(
                p,
                pos2(rect.left() + 14.0, rect.bottom() - 9.0),
                Align2::LEFT_CENTER,
                meta,
                FontId::proportional(t::META_SIZE),
                t::DIM,
                text_width,
            );
        }
        let loop_label = if looping {
            i18n::tf(
                "browser-stop-loop",
                &[("pattern", pattern.name.as_str().into())],
            )
        } else {
            i18n::tf("browser-loop", &[("pattern", pattern.name.as_str().into())])
        };
        let looped = ui.interact(
            button,
            ui.id().with(("pattern-loop", pattern.id)),
            Sense::click(),
        );
        looped.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ready, &loop_label));
        ui.painter().circle_filled(
            button.center(),
            10.0,
            if looping {
                t::ACCENT_SURFACE
            } else if looped.hovered() {
                t::HOVER
            } else {
                t::RAISED
            },
        );
        ui.painter().text(
            button.center(),
            Align2::CENTER_CENTER,
            if looping { icons::STOP } else { icons::PLAY },
            FontId::new(12.0, t::icon_family()),
            if looping { t::ACCENT } else { t::MUTED },
        );
        if ready && widgets::describe(looped, &loop_label, "").clicked() {
            emit(Intent::Job(if looping {
                Job::StopPatternLoop
            } else {
                Job::StartPatternLoop(pattern.id, playhead)
            }));
        }
        let hint = i18n::tf("pattern-used-by", &[("count", uses.into())]);
        let response = widgets::describe(response, &hint, "");
        if response.clicked() {
            clips.active = Some(pattern.id);
        }
        if !base || !ready {
            return;
        }
        if response.double_clicked() {
            clips.open(pattern);
        }
        response.context_menu(|ui| {
            ui.set_min_width(t::MENU_WIDTH - 40.0);
            if ui.button(i18n::t("clips-edit-pattern")).clicked() {
                clips.open(pattern);
                ui.close();
            }
            if base && uses > 0 && ui.button(i18n::t("clips-edit-in-place")).clicked() {
                if let Some(clip) = clips.in_place_clip(view, pattern.id) {
                    clips.edit_in_place(view, clip);
                }
                ui.close();
            }
            if ui.button(i18n::t("browser-rename-pattern")).clicked() {
                self.renaming = Some((pattern.id, pattern.name.clone()));
                ui.close();
            }
            if ui.button(i18n::t("browser-duplicate-pattern")).clicked() {
                let (change, id) = super::clips::duplicate_pattern(view, pattern);
                edit(emit, change);
                clips.active = Some(id);
                ui.close();
            }
            ui.separator();
            if ui
                .button(RichText::new(i18n::t("pattern-delete")).color(t::ERROR))
                .clicked()
            {
                edit(emit, Edit::RemovePattern { id: pattern.id });
                ui.close();
            }
        });
    }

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

    /// Where Ctrl+V puts files copied in Explorer (D-124): the folder of the row picked
    /// last, by click or arrow, else the only library folder.
    pub fn paste_target(&self, roots: &[PathBuf]) -> Option<PathBuf> {
        self.folder
            .clone()
            // D-165: the host's rules, so case or slashes never lose the target.
            .filter(|folder| {
                roots
                    .iter()
                    .any(|root| hs_core::paths::is_under(folder, root))
            })
            .or_else(|| match roots {
                [root] => Some(root.clone()),
                _ => None,
            })
    }

    /// Whether `at` is over the Browser dock.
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

    fn listing(&self, root: u16) -> Option<&LibraryFolder> {
        self.listing.as_ref()?.get(usize::from(root)).map(|l| &**l)
    }

    fn replace_listing(&mut self, next: Option<Arc<Libraries>>) {
        // Expanded folders carry over by path, since indexes change with the listing.
        let open: Vec<(Section, PathBuf, PathBuf)> = self
            .expanded
            .iter()
            .filter_map(|&(section, root, folder)| {
                let listing = self.listing(root)?;
                Some((section, listing.root.clone(), listing.folder_path(folder)))
            })
            .collect();
        self.listing = next;
        self.expanded.clear();
        self.folder_paths.clear();
        self.found = None;
        self.kits.clear();
        let Some(listing) = self.listing.clone() else {
            return;
        };
        for (r, folder) in listing.iter().enumerate() {
            for (k, kit) in folder.kits.iter().enumerate() {
                self.kits.insert((r as u16, kit.folder), k);
            }
            // A library folder seen for the first time starts open.
            if self.seen.insert(folder.root.clone()) {
                self.expanded.insert((Section::Tree, r as u16, 0));
            }
        }
        // Into the same library folder first, so nested ones keep their own state.
        for (section, root_path, path) in open {
            if let Some((root, Entry::Folder(folder))) = self.find_from(Some(&root_path), &path) {
                self.expanded.insert((section, root, folder));
            }
        }
    }

    /// [`Self::find`], looking in the library folder `root` first, so a row inside
    /// nested library folders stays in its own.
    fn find_from(&self, root: Option<&Path>, path: &Path) -> Option<(u16, Entry)> {
        let own = root.and_then(|root| {
            let listing = self.listing.as_ref()?;
            let r = listing.iter().position(|l| l.root == root)?;
            Some((r as u16, listing[r].find(path)?))
        });
        own.or_else(|| self.find(path))
    }

    /// What a row selects: its path, section and library folder.
    fn selection(&self, row: Row) -> Option<Selected> {
        let (root, _) = self.row_entry(row)?;
        Some(Selected {
            path: self.row_path(row)?,
            section: row_section(row)?,
            root: Some(self.listing(root)?.root.clone()),
        })
    }

    /// Selects a row as a click would, so Ctrl+V pastes into it (a folder) or beside it
    /// (a sample) (D-124). Returns its path.
    fn select_row(&mut self, index: usize) -> Option<PathBuf> {
        let row = *self.rows.get(index)?;
        let selected = self.selection(row)?;
        let path = selected.path.clone();
        self.folder = paste_folder(row, &path);
        self.selected = Some(selected);
        self.selected_row = Some(index);
        Some(path)
    }

    /// The library folder and entry `path` names, the first library folder holding it
    /// winning when they nest.
    fn find(&self, path: &Path) -> Option<(u16, Entry)> {
        self.listing
            .as_ref()?
            .iter()
            .enumerate()
            .find_map(|(r, listing)| Some((r as u16, listing.find(path)?)))
    }

    fn kit(&self, root: u16, folder: u32) -> Option<&KitFolder> {
        let k = *self.kits.get(&(root, folder))?;
        self.listing(root)?.kits.get(k)
    }

    fn selected_folder(&self) -> Option<PathBuf> {
        let selected = self.selected.as_ref()?;
        matches!(
            self.find_from(selected.root.as_deref(), &selected.path),
            Some((_, Entry::Folder(_)))
        )
        .then(|| selected.path.clone())
    }

    fn rebuild(&mut self) {
        if let Some(pending) = self.pending.clone()
            && let Some((root, entry)) = self.find(&pending)
        {
            // *Show in folder* and a fresh copy show the file in the tree.
            self.query.clear();
            self.scope = None;
            let listing = self.listing(root).expect("found in it");
            let mut folder = match entry {
                Entry::Folder(f) => listing.folders[f as usize].parent,
                Entry::File(f) => listing.files[f as usize].folder,
            };
            let mut open = Vec::new();
            while folder != hs_session::library::NONE {
                open.push(folder);
                folder = listing.folders[folder as usize].parent;
            }
            let root_path = listing.root.clone();
            for folder in open {
                self.expanded.insert((Section::Tree, root, folder));
            }
            if let Entry::Folder(_) = entry {
                self.folder = Some(pending.clone());
            }
            if let Some(selected) = &mut self.selected {
                selected.root = Some(root_path);
            }
            self.pending = None;
            self.fill_rows();
            self.selected_row = self.rows.iter().position(|&row| {
                row_section(row) == Some(Section::Tree)
                    && self.row_entry(row) == Some((root, entry))
            });
            self.reveal = self.selected_row.map(Reveal::Centre);
            return;
        }
        self.fill_rows();
        self.selected_row = self.selected.clone().and_then(|selected| {
            let (root, entry) = self.find_from(selected.root.as_deref(), &selected.path)?;
            let matches = |row: &Row| self.row_entry(*row) == Some((root, entry));
            self.rows
                .iter()
                .position(|row| matches(row) && row_section(*row) == Some(selected.section))
                .or_else(|| self.rows.iter().position(matches))
        });
    }

    fn row_entry(&self, row: Row) -> Option<(u16, Entry)> {
        match row {
            Row::Folder { root, folder, .. } => Some((root, Entry::Folder(folder))),
            Row::Sample { root, file, .. } => Some((root, Entry::File(file))),
            _ => None,
        }
    }

    fn row_path(&self, row: Row) -> Option<PathBuf> {
        let (root, entry) = self.row_entry(row)?;
        Some(self.listing(root)?.entry_path(entry))
    }

    fn fill_rows(&mut self) {
        self.rows.clear();
        self.notes.clear();
        let Some(listing) = self.listing.clone() else {
            return;
        };
        let terms: Vec<String> = fold(&self.query)
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        if !terms.is_empty() || self.scope.is_some() {
            self.search(&listing, terms);
            return;
        }
        self.found = None;
        // Recent (D-198): what was loaded last, checked against the listing, never the disk.
        let recent: Vec<(u16, Entry)> = self
            .recent
            .iter()
            .filter_map(|path| self.find(path))
            .filter(|&(root, entry)| match entry {
                Entry::Folder(folder) => self.kit(root, folder).is_some(),
                Entry::File(_) => true,
            })
            .take(MAX_LIBRARY_RECENT)
            .collect();
        if !recent.is_empty() {
            self.rows.push(Row::Header(Head::Recent));
            if !self.recent_closed {
                let shown = if self.recent_all {
                    recent.len()
                } else {
                    RECENT_SHOWN
                };
                for &(root, entry) in recent.iter().take(shown) {
                    self.rows
                        .push(entry_row(root, entry, 1, Section::Recent, false));
                }
                if recent.len() > shown {
                    self.rows.push(Row::More(recent.len() as u16));
                }
            }
        }
        let favourites: Vec<(u16, u16, Entry)> = self
            .favourites
            .iter()
            .filter_map(|path| {
                let token = *self.favourite_tokens.get(&hs_core::paths::host_key(path))?;
                let (root, entry) = self.find(path)?;
                Some((token, root, entry))
            })
            .collect();
        if !favourites.is_empty() {
            self.rows.push(Row::Header(Head::Favourites));
            if !self.favourites_closed {
                for &(token, root, entry) in &favourites {
                    let section = Section::Favourite(token);
                    self.rows.push(entry_row(root, entry, 1, section, false));
                    if let Entry::Folder(folder) = entry
                        && self.expanded.contains(&(section, root, folder))
                    {
                        self.push_children(&listing[usize::from(root)], root, folder, 2, section);
                    }
                }
            }
        }
        for (r, folder) in listing.iter().enumerate() {
            let root = r as u16;
            self.rows.push(Row::Folder {
                root,
                folder: 0,
                depth: 0,
                section: Section::Tree,
                found: false,
            });
            if !self.expanded.contains(&(Section::Tree, root, 0)) {
                continue;
            }
            if let Some(error) = &folder.error {
                self.notes.push(Note::Error(error.clone()));
                self.rows.push(Row::Note(self.notes.len() as u32 - 1));
            }
            self.push_children(folder, root, 0, 1, Section::Tree);
        }
    }

    /// A folder's subfolders and files, merged in natural order (D-197), and the open
    /// subfolders' rows below each. Folders with no audio under them are left out.
    fn push_children(
        &mut self,
        listing: &LibraryFolder,
        root: u16,
        folder: u32,
        depth: u16,
        section: Section,
    ) {
        let mut stack = vec![(folder, depth)];
        // Depth first without recursion: each frame is a folder whose rows come next.
        let mut pending: Vec<Vec<(bool, u32)>> = Vec::new();
        let merged = |f: u32| -> Vec<(bool, u32)> {
            let mut dirs = listing
                .children(f)
                .filter(|&c| listing.folders[c as usize].total > 0)
                .peekable();
            let mut files = listing.own_files(f).peekable();
            let mut out = Vec::new();
            loop {
                let next = match (dirs.peek(), files.peek()) {
                    (Some(&d), Some(&file)) => {
                        let order = natural_order(listing.folder_name(d), listing.file_name(file));
                        order.is_le()
                    }
                    (Some(_), None) => true,
                    (None, Some(_)) => false,
                    (None, None) => break,
                };
                if next {
                    out.push((true, dirs.next().expect("peeked")));
                } else {
                    out.push((false, files.next().expect("peeked")));
                }
            }
            out.reverse();
            out
        };
        pending.push(merged(folder));
        while let Some(items) = pending.last_mut() {
            let Some((is_dir, index)) = items.pop() else {
                pending.pop();
                stack.pop();
                continue;
            };
            let depth = stack.last().expect("one per pending").1;
            if is_dir {
                self.rows.push(Row::Folder {
                    root,
                    folder: index,
                    depth,
                    section,
                    found: false,
                });
                if self.expanded.contains(&(section, root, index)) {
                    stack.push((index, depth + 1));
                    pending.push(merged(index));
                }
            } else {
                self.rows.push(Row::Sample {
                    root,
                    file: index,
                    depth,
                    section,
                    found: false,
                });
            }
        }
    }

    /// Every match, kits first (D-197, D-198): each word must be in the folder path or
    /// the name, ignoring case; a word with `/` may span both.
    fn search(&mut self, listing: &Arc<Libraries>, terms: Vec<String>) {
        if self.folder_paths.len() != listing.len() {
            self.folder_paths = listing
                .iter()
                .map(|l| {
                    (0..l.folders.len() as u32)
                        .map(|f| l.folder_lower_relative(f))
                        .collect()
                })
                .collect();
        }
        let scope = self.scope.clone();
        let within = scope.as_ref().and_then(|path| match self.find(path) {
            Some((root, Entry::Folder(folder))) => Some((root, folder)),
            _ => None,
        });
        if scope.is_some() && within.is_none() {
            // The folder is gone: search everything.
            self.scope = None;
        }
        // D-197: a query that only grows filters the last matches.
        let narrows = self.found.as_ref().is_some_and(|found| {
            Arc::ptr_eq(&found.listing, listing)
                && found.scope == self.scope
                && found
                    .terms
                    .iter()
                    .all(|old| terms.iter().any(|new| new.contains(old.as_str())))
        });
        let paths = &self.folder_paths;
        let matches = |root: u16, folder: u32, name: &str| -> bool {
            let path = &paths[usize::from(root)][folder as usize];
            terms.iter().all(|term| {
                path.contains(term.as_str())
                    || name.contains(term.as_str())
                    || (term.contains('/') && spans(path, name, term))
            })
        };
        let in_range = |root: u16, folder: u32| -> bool {
            within.is_none_or(|(r, f)| {
                let l = &listing[usize::from(r)];
                r == root && folder >= f && folder < l.folders[f as usize].subtree_end
            })
        };
        let (kits, files) = match self.found.take().filter(|_| narrows) {
            Some(found) => (
                found
                    .kits
                    .into_iter()
                    .filter(|&(root, folder)| self.kit_matches(root, folder, &matches))
                    .collect(),
                found
                    .files
                    .into_iter()
                    .filter(|&(root, file)| {
                        let l = &listing[usize::from(root)];
                        matches(root, l.files[file as usize].folder, l.file_lower(file))
                    })
                    .collect(),
            ),
            None => {
                let mut kits = Vec::new();
                let mut files = Vec::new();
                for (r, l) in listing.iter().enumerate() {
                    let root = r as u16;
                    let folders = match within {
                        Some((wr, _)) if wr != root => continue,
                        Some((_, f)) => f..l.folders[f as usize].subtree_end,
                        None => 0..l.folders.len() as u32,
                    };
                    for kit in &l.kits {
                        if in_range(root, kit.folder)
                            && self.kit_matches(root, kit.folder, &matches)
                        {
                            kits.push((root, kit.folder));
                        }
                    }
                    for folder in folders {
                        for file in l.own_files(folder) {
                            if matches(root, folder, l.file_lower(file)) {
                                files.push((root, file));
                            }
                        }
                    }
                }
                (kits, files)
            }
        };
        let total = kits.len() + files.len();
        if total > 0 {
            self.notes.push(Note::Matches(total));
            self.rows.push(Row::Note(0));
        }
        for &(root, folder) in &kits {
            self.rows.push(Row::Folder {
                root,
                folder,
                depth: 0,
                section: Section::Tree,
                found: true,
            });
        }
        for &(root, file) in &files {
            self.rows.push(Row::Sample {
                root,
                file,
                depth: 0,
                section: Section::Tree,
                found: true,
            });
        }
        self.found = Some(Found {
            terms,
            scope: self.scope.clone(),
            listing: Arc::clone(listing),
            kits,
            files,
        });
    }

    /// A kit matches on its path and the subfolder it keeps its files in (D-114). A
    /// library folder that is itself a kit has no path inside the library, so its own
    /// name, which its row shows, stands in for one.
    fn kit_matches(
        &self,
        root: u16,
        folder: u32,
        matches: &impl Fn(u16, u32, &str) -> bool,
    ) -> bool {
        let inner = self
            .kit(root, folder)
            .and_then(|kit| kit.inner.as_deref())
            .map(fold)
            .unwrap_or_default();
        let name = match self.listing(root) {
            Some(listing) if folder == 0 => {
                let own = fold(&display_name(&listing.root));
                if inner.is_empty() {
                    own
                } else {
                    format!("{own}/{inner}")
                }
            }
            _ => inner,
        };
        matches(root, folder, &name)
    }

    fn actions(&mut self, ui: &mut Ui, channel: Option<&Channel>, ready: bool, emit: Emit<'_>) {
        let Some(selected) = self.selected.clone() else {
            widgets::help(ui, &keys::t("browser-help"));
            return;
        };
        let path = selected.path;
        let entry = self
            .selected_row
            .and_then(|i| self.rows.get(i))
            .and_then(|&row| self.row_entry(row))
            .or_else(|| self.find_from(selected.root.as_deref(), &path));
        match entry {
            Some((root, Entry::Folder(folder))) => {
                if let Some(kit) = self.kit(root, folder) {
                    let summary = super::rail::kit_summary(kit);
                    let name = self.kit_name(root, folder);
                    kit_actions(ui, &path, &name, &summary, channel, ready, emit);
                    return;
                }
                let listing = self.listing(root).expect("found in it");
                let name = display_name(&path);
                let total = listing.folders[folder as usize].total;
                ui.horizontal(|ui| {
                    ui.label(t::icon(icons::FOLDER).size(t::META_SIZE));
                    ui.add(egui::Label::new(t::meta(name, t::TEXT)).truncate());
                });
                ui.label(t::meta(
                    i18n::tf(
                        "browser-folder-files",
                        &[("count", (total as usize).into())],
                    ),
                    t::MUTED,
                ));
                if ui.button(i18n::t("browser-search-in")).clicked() {
                    self.scope = Some(path);
                    ui.memory_mut(|memory| memory.request_focus(search_id()));
                    self.rebuild();
                }
            }
            Some((_, Entry::File(_))) => sample_actions(ui, &path, channel, ready, emit),
            None => widgets::help(ui, &keys::t("browser-help")),
        }
    }

    fn rows(
        &mut self,
        ui: &mut Ui,
        state: &Snapshot,
        channel: Option<&Channel>,
        ready: bool,
        emit: Emit<'_>,
    ) {
        let search_focused = ui.memory(|memory| memory.has_focus(search_id()));
        let focused = ui.memory(|memory| memory.focused());
        let focused_row = focused.is_some_and(|id| self.row_ids.contains(&id));
        let focused_nav = focused.is_some_and(|id| self.nav_ids.contains(&id));
        self.has_focus = search_focused || focused_row || focused_nav;
        if self.listing.is_none() {
            ui.label(t::muted(i18n::t("browser-reading")));
            return;
        }
        if self.rows.is_empty() {
            ui.label(t::muted(i18n::t("browser-no-match")));
            return;
        }
        if ready && self.has_focus {
            self.keyboard(ui, focused_row, search_focused, channel, emit);
        }
        let mut scroll = ScrollArea::vertical()
            .id_salt("library-rows")
            .auto_shrink([false, false]);
        let height = ui.available_height();
        let offset = match self.reveal.take() {
            Some(Reveal::Centre(index)) => Some((index as f32 * ROW - height / 2.0).max(0.0)),
            Some(Reveal::Near(index)) => near_offset(index, self.scrolled, height),
            None => None,
        };
        if let Some(offset) = offset {
            scroll = scroll.vertical_scroll_offset(offset);
        }
        let mut todo: Option<Do> = None;
        // D-124: files dragged in from another app light the folder they would go to.
        let drag = self.drag;
        let drop = self.drop.as_ref().map(|drop| drop.pos);
        let mut dropped_on = None;
        let mut target = |ui: &Ui, rect: Rect, folder: Option<&Path>| {
            let Some(folder) = folder else {
                return;
            };
            if drag.is_some_and(|at| rect.contains(at)) {
                ui.painter()
                    .rect_filled(rect, t::SMALL, t::ACCENT.gamma_multiply(0.18));
                let name = display_name(folder);
                widgets::hint(
                    ui.ctx(),
                    widgets::Hint::new(i18n::tf(
                        "browser-drop-into",
                        &[("folder", name.as_str().into())],
                    )),
                );
            }
            if drop.is_some_and(|at| rect.contains(at)) {
                dropped_on = Some(folder.to_path_buf());
            }
        };
        let mut ids = HashSet::new();
        let mut nav = HashSet::new();
        // The row clicked, and whether to hear it.
        let mut picked: Option<(usize, bool)> = None;
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.spacing_mut().interact_size.y = ROW;
        let rows = std::mem::take(&mut self.rows);
        let shown = scroll.show_rows(ui, ROW, rows.len(), |ui, range| {
            for (index, &row) in rows.iter().enumerate().skip(range.start).take(range.len()) {
                let selected_here = self.selected_row == Some(index);
                match row {
                    Row::Header(head) => {
                        let (closed, label) = match head {
                            Head::Recent => (self.recent_closed, i18n::t("browser-recent")),
                            Head::Favourites => {
                                (self.favourites_closed, i18n::t("browser-favourites"))
                            }
                        };
                        let caret = if closed {
                            icons::CARET_RIGHT
                        } else {
                            icons::CARET_DOWN
                        };
                        let glyph = match head {
                            Head::Recent => icons::CLOCK_COUNTER_CLOCKWISE,
                            Head::Favourites => icons::STAR,
                        };
                        let response = row_button(
                            ui,
                            0,
                            (
                                t::icon(caret).size(t::META_SIZE),
                                t::icon(glyph).size(t::META_SIZE).color(t::MUTED),
                                label,
                            ),
                            None,
                            false,
                            false,
                            Id::new(("browser-head", head)),
                            Sense::click(),
                        );
                        nav.insert(response.id);
                        if response.clicked() {
                            todo = Some(Do::Head(head));
                        }
                        if head == Head::Recent {
                            response.context_menu(|ui| {
                                if ui.button(i18n::t("browser-clear-recent")).clicked() {
                                    emit(Intent::Job(Job::ForgetLibraryRecent(None)));
                                    ui.close();
                                }
                            });
                        }
                    }
                    Row::More(count) => {
                        let response = row_button(
                            ui,
                            1,
                            t::muted(i18n::tf("browser-show-all", &[("count", count.into())])),
                            None,
                            false,
                            false,
                            Id::new("browser-recent-more"),
                            Sense::click(),
                        );
                        nav.insert(response.id);
                        if response.clicked() {
                            todo = Some(Do::ShowAllRecent);
                        }
                    }
                    Row::Note(note) => {
                        let note = self
                            .notes
                            .get(note as usize)
                            .map_or_else(String::new, Note::text);
                        // Left-aligned with the rows, not centred in the dock.
                        ui.allocate_ui_with_layout(
                            egui::vec2(ui.available_width(), ROW),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                ui.add_space(t::SMALL);
                                ui.add(egui::Label::new(t::muted(&note)).truncate())
                                    .on_hover_text(note);
                            },
                        );
                    }
                    Row::Folder {
                        root,
                        folder,
                        depth,
                        section,
                        found,
                    } => {
                        let Some(listing) = self.listing(root) else {
                            continue;
                        };
                        let path = listing.folder_path(folder);
                        // A kit in Recent or the results is a shortcut to it, with nothing
                        // to open under it there.
                        let expandable = !found && section != Section::Recent;
                        let open = self.expanded.contains(&(section, root, folder));
                        let caret = t::icon(if open {
                            icons::CARET_DOWN
                        } else {
                            icons::CARET_RIGHT
                        })
                        .size(t::META_SIZE);
                        let caret = if expandable {
                            caret
                        } else {
                            caret.color(egui::Color32::TRANSPARENT)
                        };
                        let favourite = self.is_favourite(&path);
                        let id = Id::new(("browser-folder", section, root, folder));
                        let status = (folder == 0 && section == Section::Tree)
                            .then(|| state.library_status.get(usize::from(root)).copied())
                            .flatten();
                        let total = listing.folders[folder as usize].total as usize;
                        // A library folder that is itself a kit still shows its scan.
                        let busy = matches!(
                            status,
                            Some(
                                RootState::Scanning(_)
                                    | RootState::Checking
                                    | RootState::Stopped(_)
                            )
                        );
                        let kit = if busy { None } else { self.kit(root, folder) };
                        // A double-click that used a kit isn't also a second click to
                        // open or close it.
                        let mut used = false;
                        let response = if let Some(kit) = kit {
                            let summary = super::rail::kit_summary(kit);
                            let name = self.kit_name(root, folder);
                            let mut atoms = egui::Atoms::new((
                                caret,
                                t::icon(icons::PIANO_KEYS)
                                    .size(t::META_SIZE)
                                    .color(t::ACCENT),
                                name.atom_shrink(true),
                            ));
                            // A result's folder path is dimmed, as a sample's is (D-198).
                            let hint = if found {
                                folder_hint(listing, listing.folders[folder as usize].parent)
                            } else {
                                String::new()
                            };
                            if !hint.is_empty() {
                                atoms.push_right(t::meta(hint, t::MUTED));
                            }
                            atoms.push_right(t::meta(&summary, t::MUTED));
                            let response = row_button(
                                ui,
                                usize::from(depth),
                                atoms,
                                None,
                                favourite,
                                selected_here,
                                id,
                                Sense::click_and_drag(),
                            )
                            .on_hover_text(path.display().to_string());
                            if response.contains_pointer() {
                                widgets::hint(
                                    ui.ctx(),
                                    widgets::Hint::new(i18n::tf(
                                        "browser-kit-hint",
                                        &[("summary", summary.as_str().into())],
                                    ))
                                    .key(
                                        i18n::t("key-click"),
                                        i18n::t(if expandable {
                                            "browser-do-select-open"
                                        } else {
                                            "browser-do-select"
                                        }),
                                    )
                                    .key(i18n::t("key-double-click"), i18n::t("browser-do-use-kit"))
                                    .key(i18n::t("key-drag"), i18n::t("browser-do-drop-kit"))
                                    .key(i18n::t("key-right-click"), i18n::t("browser-do-menu")),
                                );
                            }
                            target(ui, response.rect, Some(&path));
                            if ready {
                                response.dnd_set_drag_payload(DragItem::Kit(path.clone()));
                                // Double-click loads a kit, as it loads a sample (D-99).
                                if response.double_clicked() {
                                    use_kit(emit, &path, channel.filter(|c| c.is_instrument()));
                                    used = true;
                                }
                            }
                            response
                        } else {
                            let name = display_name(&path);
                            let right = match status {
                                Some(RootState::Scanning(n)) => {
                                    i18n::tf("browser-scanning", &[("count", n.into())])
                                }
                                Some(RootState::Checking) => i18n::t("browser-checking"),
                                Some(RootState::Stopped(n)) => {
                                    i18n::tf("browser-stopped", &[("count", n.into())])
                                }
                                _ => total.to_string(),
                            };
                            let right = t::meta(right, t::MUTED);
                            let stop = match status {
                                Some(RootState::Scanning(_)) => {
                                    Some((icons::STOP, "browser-stop", true))
                                }
                                Some(RootState::Stopped(_)) => {
                                    Some((icons::ARROW_CLOCKWISE, "browser-resume", false))
                                }
                                _ => None,
                            };
                            let row = |ui: &mut Ui| {
                                row_button(
                                    ui,
                                    usize::from(depth),
                                    (caret, name.clone().atom_shrink(true)),
                                    Some(right.clone()),
                                    favourite,
                                    selected_here,
                                    id,
                                    Sense::click(),
                                )
                                .on_hover_text(path.display().to_string())
                            };
                            let response = match stop {
                                None => row(ui),
                                Some((glyph, tip, scanning)) => {
                                    // The row and, at its end, Stop or Resume (D-195).
                                    let (rect, _) = ui.allocate_exact_size(
                                        egui::vec2(ui.available_width(), ROW),
                                        Sense::hover(),
                                    );
                                    let button = Rect::from_min_max(
                                        egui::pos2(rect.right() - ROW, rect.top()),
                                        rect.max,
                                    );
                                    let main = Rect::from_min_max(
                                        rect.min,
                                        egui::pos2(button.left() - t::SMALL, rect.bottom()),
                                    );
                                    let response = ui
                                        .scope_builder(UiBuilder::new().max_rect(main), row)
                                        .inner;
                                    ui.scope_builder(UiBuilder::new().max_rect(button), |ui| {
                                        if t::icon_button(ui, glyph, &i18n::t(tip)).clicked() {
                                            let root = listing.root.clone();
                                            emit(if scanning {
                                                Intent::StopLibraryScan(root)
                                            } else {
                                                Intent::RescanLibrary(Some(root))
                                            });
                                        }
                                    });
                                    response
                                }
                            };
                            target(ui, response.rect, Some(&path));
                            if response.contains_pointer() {
                                widgets::hint(
                                    ui.ctx(),
                                    widgets::Hint::new(i18n::t("browser-folder"))
                                        .key(i18n::t("key-click"), i18n::t("browser-do-open"))
                                        .key(
                                            keys::t("key-alt-click"),
                                            i18n::t("browser-do-subtree"),
                                        )
                                        .key(keys::t("key-paste"), i18n::t("browser-do-paste"))
                                        .key(
                                            i18n::t("key-right-click"),
                                            i18n::t("browser-do-menu"),
                                        ),
                                );
                            }
                            response
                        };
                        ids.insert(response.id);
                        if selected_here && self.focus {
                            response.request_focus();
                            self.focus = false;
                        }
                        if response.clicked() && !used {
                            // A click gives the row the keyboard, for the arrows (D-198).
                            response.request_focus();
                            if expandable {
                                let subtree = ui.input(|i| i.modifiers.alt);
                                todo = Some(Do::Toggle {
                                    section,
                                    root,
                                    folder,
                                    subtree,
                                });
                            }
                            picked = Some((index, false));
                        }
                        response.context_menu(|ui| {
                            self.folder_menu(
                                ui, &path, root, folder, section, found, favourite, emit, &mut todo,
                            );
                        });
                    }
                    Row::Sample {
                        root,
                        file,
                        depth,
                        section,
                        found,
                    } => {
                        let Some(listing) = self.listing(root) else {
                            continue;
                        };
                        let path = listing.file_path(file);
                        let favourite = self.is_favourite(&path);
                        let name = listing.file_name(file).to_owned();
                        let hint = if found {
                            folder_hint(listing, listing.files[file as usize].folder)
                        } else {
                            String::new()
                        };
                        let response = row_button(
                            ui,
                            usize::from(depth),
                            (
                                t::icon(icons::FILE_AUDIO).size(t::META_SIZE),
                                name.atom_shrink(true),
                                t::meta(hint, t::MUTED),
                            ),
                            None,
                            favourite,
                            selected_here,
                            Id::new(("browser-file", section, root, file)),
                            Sense::click_and_drag(),
                        )
                        .on_hover_text(path.display().to_string());
                        ids.insert(response.id);
                        target(ui, response.rect, path.parent());
                        if response.contains_pointer() {
                            widgets::hint(
                                ui.ctx(),
                                widgets::Hint::new(i18n::t("rail-sample"))
                                    .key(i18n::t("key-click"), i18n::t("browser-do-preview"))
                                    .key(i18n::t("key-double-click"), i18n::t("browser-do-load"))
                                    .key(i18n::t("key-drag"), i18n::t("browser-do-drop-sample"))
                                    .key(i18n::t("key-right-click"), i18n::t("browser-do-menu")),
                            );
                        }
                        if selected_here && self.focus {
                            response.request_focus();
                            self.focus = false;
                        }
                        if ready {
                            response.dnd_set_drag_payload(DragItem::Sample(path.clone()));
                            if response.double_clicked() {
                                use_sample(emit, &path, channel);
                            } else if response.clicked() {
                                // A click gives the row the keyboard, for the arrows.
                                response.request_focus();
                                picked = Some((index, true));
                            }
                        }
                        response.context_menu(|ui| {
                            favourite_item(ui, &path, favourite, emit);
                            if (found || section != Section::Tree)
                                && ui.button(i18n::t("browser-show-in-folder")).clicked()
                            {
                                todo = Some(Do::ShowInFolder(path.clone()));
                                ui.close();
                            }
                            if ui.button(keys::t("browser-reveal")).clicked() {
                                emit(Intent::Reveal(path.clone()));
                                ui.close();
                            }
                            if section == Section::Recent
                                && ui.button(i18n::t("browser-remove-recent")).clicked()
                            {
                                emit(Intent::Job(Job::ForgetLibraryRecent(Some(path.clone()))));
                                ui.close();
                            }
                        });
                    }
                }
            }
        });
        self.scrolled = shown.state.offset.y;
        self.rows = rows;
        self.row_ids = ids;
        self.nav_ids = nav;
        if let Some((index, audition)) = picked
            && let Some(path) = self.select_row(index)
            && audition
        {
            emit(Intent::Job(Job::AuditionFile(path)));
        }
        match todo {
            Some(Do::Toggle {
                section,
                root,
                folder,
                subtree,
            }) => self.toggle(section, root, folder, subtree),
            Some(Do::Head(Head::Recent)) => {
                self.recent_closed = !self.recent_closed;
                self.rebuild();
            }
            Some(Do::Head(Head::Favourites)) => {
                self.favourites_closed = !self.favourites_closed;
                self.rebuild();
            }
            Some(Do::ShowAllRecent) => {
                self.recent_all = true;
                self.rebuild();
            }
            Some(Do::Scope(path)) => {
                self.scope = Some(path);
                ui.memory_mut(|memory| memory.request_focus(search_id()));
                self.rebuild();
            }
            Some(Do::ShowInFolder(path)) => {
                self.show_file(path);
                // Asked for in the Browser, so the arrows go on from the row it shows.
                self.focus = true;
            }
            None => {}
        }
        if let Some(folder) = dropped_on
            && let Some(drop) = self.drop.take()
        {
            add_files(emit, &folder, drop.files);
        }
    }

    #[allow(clippy::too_many_arguments)] // The row's parts, passed flat.
    fn folder_menu(
        &self,
        ui: &mut Ui,
        path: &Path,
        root: u16,
        folder: u32,
        section: Section,
        found: bool,
        favourite: bool,
        emit: Emit<'_>,
        todo: &mut Option<Do>,
    ) {
        favourite_item(ui, path, favourite, emit);
        if ui.button(i18n::t("browser-search-in")).clicked() {
            *todo = Some(Do::Scope(path.to_path_buf()));
            ui.close();
        }
        if section == Section::Recent && ui.button(i18n::t("browser-remove-recent")).clicked() {
            emit(Intent::Job(Job::ForgetLibraryRecent(Some(
                path.to_path_buf(),
            ))));
            ui.close();
        }
        if (found || section != Section::Tree)
            && ui.button(i18n::t("browser-show-in-folder")).clicked()
        {
            *todo = Some(Do::ShowInFolder(path.to_path_buf()));
            ui.close();
        }
        if ui.button(keys::t("browser-reveal")).clicked() {
            emit(Intent::Reveal(path.to_path_buf()));
            ui.close();
        }
        if folder == 0 && section == Section::Tree {
            ui.separator();
            let root_path = self.listing(root).map(|l| l.root.clone());
            if ui.button(i18n::t("browser-rescan-folder")).clicked() {
                emit(Intent::RescanLibrary(root_path.clone()));
                ui.close();
            }
            if ui.button(i18n::t("browser-remove-folder")).clicked() {
                if let Some(root) = root_path {
                    emit(Intent::Job(Job::RemoveLibrary(root)));
                }
                ui.close();
            }
        }
    }

    /// Opens or closes a folder, or with Alt everything inside it too (D-198).
    fn toggle(&mut self, section: Section, root: u16, folder: u32, subtree: bool) {
        let key = (section, root, folder);
        let open = !self.expanded.contains(&key);
        if subtree && let Some(listing) = self.listing.clone() {
            let l = &listing[usize::from(root)];
            for f in folder..l.folders[folder as usize].subtree_end {
                if open {
                    if l.folders[f as usize].total > 0 {
                        self.expanded.insert((section, root, f));
                    }
                } else {
                    self.expanded.remove(&(section, root, f));
                }
            }
        } else if open {
            self.expanded.insert(key);
        } else {
            self.expanded.remove(&key);
        }
        self.rebuild();
    }

    /// The Browser's keys while it has the focus (D-198): Up and Down through every
    /// row, Left and Right to close and open, Enter to load or open.
    fn keyboard(
        &mut self,
        ui: &Ui,
        focused_row: bool,
        search_focused: bool,
        channel: Option<&Channel>,
        emit: Emit<'_>,
    ) {
        let (down, up, left, right, enter) = ui.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::ArrowDown),
                i.consume_key(Modifiers::NONE, Key::ArrowUp),
                focused_row && i.consume_key(Modifiers::NONE, Key::ArrowLeft),
                focused_row && i.consume_key(Modifiers::NONE, Key::ArrowRight),
                focused_row && i.consume_key(Modifiers::NONE, Key::Enter),
            )
        });
        if down || up {
            self.step(if down { 1 } else { -1 }, !search_focused, emit);
            return;
        }
        let Some(index) = self.selected_row else {
            return;
        };
        let Some(&row) = self.rows.get(index) else {
            return;
        };
        if enter {
            self.activate(index, true, channel, emit);
            return;
        }
        match row {
            Row::Folder {
                root,
                folder,
                section,
                ..
            } => {
                let open = self.expanded.contains(&(section, root, folder));
                if expandable(row) && ((left && open) || (right && !open)) {
                    self.toggle(section, root, folder, false);
                    self.focus = true;
                } else if left {
                    self.select_parent(index);
                }
            }
            Row::Sample { .. } if left => self.select_parent(index),
            _ => {}
        }
    }

    /// Enter on a row (D-198): loads a sample or kit, or opens or closes a folder,
    /// which then takes the keyboard when `focus`.
    fn activate(&mut self, index: usize, focus: bool, channel: Option<&Channel>, emit: Emit<'_>) {
        let Some(&row) = self.rows.get(index) else {
            return;
        };
        match row {
            Row::Folder {
                root,
                folder,
                section,
                ..
            } => {
                if self.kit(root, folder).is_some() {
                    if let Some(path) = self.row_path(row) {
                        use_kit(emit, &path, channel.filter(|c| c.is_instrument()));
                    }
                } else if expandable(row) {
                    self.toggle(section, root, folder, false);
                    self.focus |= focus;
                }
            }
            Row::Sample { .. } => {
                if let Some(path) = self.row_path(row) {
                    use_sample(emit, &path, channel);
                }
            }
            _ => {}
        }
    }

    /// Selects the folder row a row sits in, for Left on a sample or a closed folder.
    fn select_parent(&mut self, index: usize) {
        let depth = row_depth(self.rows[index]);
        if depth == 0 {
            return;
        }
        if let Some(parent) = (0..index).rev().find(|&i| {
            matches!(self.rows[i], Row::Folder { .. }) && row_depth(self.rows[i]) < depth
        }) && self.select_row(parent).is_some()
        {
            self.reveal = Some(Reveal::Near(parent));
            self.focus = true;
        }
    }

    fn step(&mut self, direction: i32, focus: bool, emit: Emit<'_>) {
        let selectable = |row: &Row| matches!(row, Row::Folder { .. } | Row::Sample { .. });
        let index = if direction > 0 {
            (self.selected_row.map_or(0, |i| i + 1)..self.rows.len())
                .find(|&i| selectable(&self.rows[i]))
        } else {
            (0..self.selected_row.unwrap_or(self.rows.len()))
                .rev()
                .find(|&i| selectable(&self.rows[i]))
        };
        let Some(i) = index else {
            return;
        };
        let row = self.rows[i];
        let Some(path) = self.select_row(i) else {
            return;
        };
        self.reveal = Some(Reveal::Near(i));
        self.focus = focus;
        // A sample is heard as it is reached; a folder is only selected.
        if matches!(row, Row::Sample { .. }) {
            emit(Intent::Job(Job::AuditionFile(path)));
        }
    }

    /// A kit's name in the Browser: its folder, then *› Half* when it keeps its files in
    /// one subfolder (D-114).
    fn kit_name(&self, root: u16, folder: u32) -> String {
        let Some(listing) = self.listing(root) else {
            return String::new();
        };
        let name = if folder == 0 {
            display_name(&listing.root)
        } else {
            listing.folder_name(folder).to_owned()
        };
        match self.kit(root, folder).and_then(|kit| kit.inner.as_deref()) {
            Some(inner) => format!("{name} › {inner}"),
            None => name,
        }
    }
}

fn entry_row(root: u16, entry: Entry, depth: u16, section: Section, found: bool) -> Row {
    match entry {
        Entry::Folder(folder) => Row::Folder {
            root,
            folder,
            depth,
            section,
            found,
        },
        Entry::File(file) => Row::Sample {
            root,
            file,
            depth,
            section,
            found,
        },
    }
}

/// Whether a folder row opens in place: kits in Recent and the results are shortcuts,
/// with nothing to open there.
fn expandable(row: Row) -> bool {
    matches!(row, Row::Folder { found: false, section, .. } if section != Section::Recent)
}

/// Where Ctrl+V pastes once a row is picked (D-124): into a folder, beside a sample.
fn paste_folder(row: Row, path: &Path) -> Option<PathBuf> {
    match row {
        Row::Folder { .. } => Some(path.to_path_buf()),
        _ => path.parent().map(Path::to_path_buf),
    }
}

/// The scroll offset that brings row `index` just into a view `height` tall, scrolled
/// to `offset`, or `None` when it is in view already.
fn near_offset(index: usize, offset: f32, height: f32) -> Option<f32> {
    let top = index as f32 * ROW;
    if top < offset {
        Some(top)
    } else if top + ROW > offset + height {
        Some((top + ROW - height).max(0.0))
    } else {
        None
    }
}

fn row_section(row: Row) -> Option<Section> {
    match row {
        Row::Folder { section, .. } | Row::Sample { section, .. } => Some(section),
        _ => None,
    }
}

fn row_depth(row: Row) -> u16 {
    match row {
        Row::Folder { depth, .. } | Row::Sample { depth, .. } => depth,
        _ => 0,
    }
}

/// Whether `term`, which has a `/` in it, appears in `path/name` across the slash
/// between them (D-197), without building the joined string.
fn spans(path: &str, name: &str, term: &str) -> bool {
    if path.is_empty() {
        return name.contains(term);
    }
    term.match_indices('/').any(|(at, _)| {
        let (head, tail) = (&term[..at], &term[at + 1..]);
        path.ends_with(head) && name.starts_with(tail)
    })
}

/// The folder path shown after a search result's name, its middle cut so the name
/// stays readable in a narrow dock (D-198); hovering shows the full path. Empty for a
/// file straight in a library folder.
fn folder_hint(listing: &LibraryFolder, folder: u32) -> String {
    if folder == 0 || folder == hs_session::library::NONE {
        return String::new();
    }
    /// Characters kept from each end of a long folder path.
    const ENDS: usize = 14;
    let path = listing.folder_relative(folder);
    let parts: Vec<&str> = path.split('/').collect();
    let path = match parts.as_slice() {
        [first, .., last] if parts.len() > 2 => format!("{first}/…/{last}"),
        _ => path.clone(),
    };
    let chars: Vec<char> = path.chars().collect();
    if chars.len() <= ENDS * 2 + 1 {
        return path;
    }
    let head: String = chars[..ENDS].iter().collect();
    let tail: String = chars[chars.len() - ENDS..].iter().collect();
    format!("{}…{}", head.trim_end(), tail.trim_start())
}

fn display_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

fn favourite_item(ui: &mut Ui, path: &Path, favourite: bool, emit: Emit<'_>) {
    let label = if favourite {
        "browser-remove-favourite"
    } else {
        "browser-add-favourite"
    };
    if ui.button(i18n::t(label)).clicked() {
        emit(Intent::Job(Job::ToggleFavourite(path.to_path_buf())));
        ui.close();
    }
}

fn same_listing(a: Option<&Arc<Libraries>>, b: Option<&Arc<Libraries>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

fn search_id() -> Id {
    Id::new("browser-search")
}

#[allow(clippy::too_many_arguments)] // A row's parts, passed flat.
fn row_button<'a>(
    ui: &mut Ui,
    depth: usize,
    atoms: impl egui::IntoAtoms<'a>,
    right: Option<RichText>,
    star: bool,
    selected: bool,
    id: Id,
    sense: Sense,
) -> egui::Response {
    let mut atoms = egui::Atoms::new(atoms);
    if star {
        // A favourite (D-198), in the icon font, after the name.
        atoms.push_right(t::icon(icons::STAR).size(t::META_SIZE).color(t::MUTED));
    }
    // A fixed row height: a centred layout would otherwise float a short list mid-panel.
    let size = egui::vec2(ui.available_width(), ROW);
    let result = ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        ui.add_space(depth.min(10) as f32 * t::GAP);
        ui.spacing_mut().button_padding = egui::vec2(t::SMALL, 0.0);
        // Salted by section, so a sample in Recent and in the tree are two widgets
        // (D-198).
        ui.push_id(id, |ui| {
            // The whole width, so counts and stars line up at the dock's edge (D-198).
            let mut button = Button::new(atoms)
                .selected(selected)
                .frame_when_inactive(selected)
                .min_size(egui::vec2(ui.available_width(), ROW))
                .sense(sense)
                .truncate();
            // Right text, even empty, keeps a full-width button's content on the left.
            button = button.right_text(right.unwrap_or_default());
            ui.add(button)
        })
        .inner
    });
    result.inner
}

/// The action bar for a selected sample: hear it, load it into the selected channel,
/// or make a channel for it.
fn sample_actions(
    ui: &mut Ui,
    path: &Path,
    channel: Option<&Channel>,
    ready: bool,
    emit: Emit<'_>,
) {
    let name = path.file_name().map_or_else(
        || i18n::t("rail-sample"),
        |name| name.to_string_lossy().into_owned(),
    );
    ui.add(egui::Label::new(t::meta(name, t::TEXT)).truncate());
    ui.horizontal(|ui| {
        ui.add_enabled_ui(ready, |ui| {
            if t::icon_button(ui, icons::PLAY, &i18n::t("browser-preview-selected")).clicked() {
                emit(Intent::Job(Job::AuditionFile(path.to_path_buf())));
            }
            if let Some(channel) = channel {
                let load = t::primary(
                    ui,
                    i18n::tf(
                        "browser-load-into",
                        &[("channel", channel.name.as_str().into())],
                    ),
                );
                if widgets::describe(
                    load,
                    &i18n::t("browser-load-into-hint"),
                    &i18n::t("key-double-click"),
                )
                .clicked()
                {
                    use_sample(emit, path, Some(channel));
                }
            }
            let create = ui.button(i18n::t("browser-new-channel"));
            if widgets::describe(create, &i18n::t("browser-new-channel-hint"), "").clicked() {
                use_sample(emit, path, None);
            }
        });
    });
}

/// Copies files into a library folder (D-124).
fn add_files(emit: Emit<'_>, folder: &Path, files: Vec<PathBuf>) {
    emit(Intent::Job(Job::AddToLibrary {
        folder: folder.to_path_buf(),
        files,
    }));
}

fn use_sample(emit: Emit<'_>, path: &Path, channel: Option<&Channel>) {
    emit(Intent::Job(Job::UseSample {
        channel: channel.map(|c| c.id),
        path: Some(path.to_owned()),
    }));
}

/// The absolute folder of a kit listed relative to its library root.
pub(super) fn kit_path(root: &Path, relative: &str) -> PathBuf {
    relative
        .split('/')
        .filter(|part| !part.is_empty())
        .fold(root.to_path_buf(), |path, part| path.join(part))
}

/// The action bar for a selected kit: use it on the selected instrument channel, or
/// on a new one (D-99).
fn kit_actions(
    ui: &mut Ui,
    path: &Path,
    name: &str,
    summary: &str,
    channel: Option<&Channel>,
    ready: bool,
    emit: Emit<'_>,
) {
    ui.horizontal(|ui| {
        ui.label(
            t::icon(icons::PIANO_KEYS)
                .size(t::META_SIZE)
                .color(t::ACCENT),
        );
        ui.add(egui::Label::new(t::meta(name, t::TEXT)).truncate());
        ui.label(t::meta(summary, t::MUTED));
    });
    ui.horizontal(|ui| {
        ui.add_enabled_ui(ready, |ui| {
            // Hear a kit before using it, as a sample is heard before loading it.
            if t::icon_button(ui, icons::PLAY, &i18n::t("browser-preview-kit")).clicked() {
                emit(Intent::Job(Job::AuditionKit(path.to_owned())));
            }
            if let Some(channel) = channel.filter(|c| c.is_instrument()) {
                let load = t::primary(
                    ui,
                    i18n::tf(
                        "browser-use-on",
                        &[("channel", channel.name.as_str().into())],
                    ),
                );
                if widgets::describe(load, &i18n::t("browser-use-on-hint"), "").clicked() {
                    use_kit(emit, path, Some(channel));
                }
            }
            let create = ui.button(i18n::t("browser-new-instrument"));
            if widgets::describe(create, &i18n::t("browser-new-instrument-hint"), "").clicked() {
                use_kit(emit, path, None);
            }
        });
    });
}

fn use_kit(emit: Emit<'_>, path: &Path, channel: Option<&Channel>) {
    emit(Intent::Job(Job::UseKit {
        channel: channel.map(|c| c.id),
        path: Some(path.to_owned()),
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library(paths: &[&str]) -> Library {
        let listing =
            LibraryFolder::from_paths(Path::new("Lib"), paths.iter().map(|p| (*p).to_owned()));
        let mut library = Library::default();
        library.replace_listing(Some(Arc::new(vec![Arc::new(listing)])));
        library.rebuild();
        library
    }

    fn names(library: &Library) -> Vec<String> {
        library
            .rows
            .iter()
            .filter_map(|&row| {
                let (root, entry) = library.row_entry(row)?;
                let listing = library.listing(root)?;
                Some(match entry {
                    Entry::Folder(f) => format!("{}/", listing.folder_relative(f)),
                    Entry::File(f) => listing
                        .file_path(f)
                        .strip_prefix("Lib")
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/"),
                })
            })
            .collect()
    }

    fn search(library: &mut Library, query: &str) -> Vec<String> {
        library.query = query.to_owned();
        library.rebuild();
        names(library)
    }

    /// Sample packs, a loose file and a 12-key kit with a loop beside it (so Keys
    /// stays a folder, D-114).
    fn packs() -> Library {
        let notes = [
            "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
        ];
        let keys: Vec<String> = notes
            .iter()
            .map(|n| format!("Keys/Grand/Piano_{n}5.wav"))
            .collect();
        let mut paths = vec![
            "Pack A/Kicks/Hard 01.wav",
            "Pack A/Kicks/Soft 02.wav",
            "Pack A/Snares/Hard 01.wav",
            "Pack B/Kicks/Hard 03.wav",
            "Pack B/Deep/Er/Kicks/x.wav",
            "loose kick.wav",
            "Keys/Loops/loop.wav",
        ];
        paths.extend(keys.iter().map(String::as_str));
        library(&paths)
    }

    #[test]
    fn a_word_matches_the_folder_path_or_the_name() {
        let mut library = packs();
        assert_eq!(
            search(&mut library, "kicks hard"),
            ["Pack A/Kicks/Hard 01.wav", "Pack B/Kicks/Hard 03.wav"]
        );
        // A word with `/` spans the folder and the name, as the joined path did.
        assert_eq!(
            search(&mut library, "kicks/hard"),
            ["Pack A/Kicks/Hard 01.wav", "Pack B/Kicks/Hard 03.wav"]
        );
        assert_eq!(
            search(&mut library, "a/kicks/s"),
            ["Pack A/Kicks/Soft 02.wav"]
        );
        assert_eq!(search(&mut library, "LOOSE"), ["loose kick.wav"]);
        assert!(search(&mut library, "nothing here").is_empty());
        // Kits come first and are counted.
        let keys = search(&mut library, "grand");
        assert_eq!(keys[0], "Keys/Grand/");
        assert!(matches!(library.notes[0], Note::Matches(13)));
    }

    #[test]
    fn a_growing_query_narrows_to_the_same_rows_as_a_fresh_search() {
        let mut growing = packs();
        for query in [
            "k", "ki", "kick", "kicks h", "kicks ha", "kxcks", "kicks", "a kicks", "kicks",
        ] {
            let narrowed = search(&mut growing, query);
            let fresh = search(&mut packs(), query);
            assert_eq!(narrowed, fresh, "{query:?}");
        }
    }

    #[test]
    fn a_search_in_a_folder_stays_in_it() {
        let mut library = packs();
        library.scope = Some(Path::new("Lib").join("Pack A"));
        assert_eq!(
            search(&mut library, "hard"),
            ["Pack A/Kicks/Hard 01.wav", "Pack A/Snares/Hard 01.wav"]
        );
        // With no words, the chip lists everything in the folder.
        assert_eq!(search(&mut library, "").len(), 3);
        // Kits outside the folder are left out; inside it, they are found.
        assert!(search(&mut library, "grand").is_empty());
        library.scope = Some(Path::new("Lib").join("Keys"));
        assert_eq!(search(&mut library, "grand")[0], "Keys/Grand/");
    }

    #[test]
    fn recent_shows_eight_then_all_and_skips_what_is_gone() {
        let files: Vec<String> = (1..=12).map(|n| format!("Pack/{n}.wav")).collect();
        let paths: Vec<&str> = files.iter().map(String::as_str).collect();
        let mut library = library(&paths);
        library.recent = (1..=12)
            .rev()
            .map(|n| Path::new("Lib").join("Pack").join(format!("{n}.wav")))
            .chain([
                Path::new("Lib").join("gone.wav"),
                Path::new("Lib").join("Pack"),
            ])
            .collect();
        library.rebuild();
        let recent = |library: &Library| {
            library
                .rows
                .iter()
                .filter(|row| row_section(**row) == Some(Section::Recent))
                .count()
        };
        assert!(matches!(library.rows[0], Row::Header(Head::Recent)));
        assert_eq!(recent(&library), RECENT_SHOWN);
        assert!(library.rows.iter().any(|row| matches!(row, Row::More(12))));
        library.recent_all = true;
        library.rebuild();
        // The missing file and the plain folder (not a kit) aren't listed.
        assert_eq!(recent(&library), 12);
        assert!(!library.rows.iter().any(|row| matches!(row, Row::More(_))));
        assert_eq!(names(&library)[0], "Pack/12.wav");
    }

    #[test]
    fn a_favourite_folder_opens_apart_from_the_tree() {
        let mut library = packs();
        library.set_favourites(vec![Path::new("Lib").join("Pack A")]);
        library.rebuild();
        let Some(Row::Folder {
            root,
            folder,
            section,
            ..
        }) = library
            .rows
            .iter()
            .copied()
            .find(|row| row_section(*row) == Some(Section::Favourite(0)))
        else {
            panic!("no favourite row: {:?}", library.rows);
        };
        library.toggle(section, root, folder, false);
        let rows = names(&library);
        assert!(rows.contains(&"Pack A/Kicks/".to_owned()), "{rows:?}");
        // The tree's own Pack A stays closed.
        assert!(!library.expanded.contains(&(Section::Tree, root, folder)));
        // A sample in both places is two widgets with two ids.
        let ids: HashSet<Id> = library
            .rows
            .iter()
            .filter_map(|&row| match row {
                Row::Folder {
                    section,
                    root,
                    folder,
                    ..
                } => Some(Id::new(("browser-folder", section, root, folder))),
                _ => None,
            })
            .collect();
        assert_eq!(
            ids.len(),
            library
                .rows
                .iter()
                .filter(|r| matches!(r, Row::Folder { .. }))
                .count()
        );
    }

    #[test]
    fn a_favourite_keeps_its_open_folders_when_another_goes() {
        let mut library = packs();
        let a = Path::new("Lib").join("Pack A");
        let b = Path::new("Lib").join("Pack B");
        library.set_favourites(vec![a.clone(), b.clone()]);
        library.rebuild();
        let favourite = |library: &Library, name: &str| {
            library.rows.iter().copied().find(|&row| {
                matches!(row_section(row), Some(Section::Favourite(_)))
                    && library.row_path(row).is_some_and(|p| p.ends_with(name))
            })
        };
        let Some(Row::Folder {
            root,
            folder,
            section,
            ..
        }) = favourite(&library, "Pack B")
        else {
            panic!("Pack B is a favourite");
        };
        library.toggle(section, root, folder, false);
        assert!(names(&library).contains(&"Pack B/Kicks/".to_owned()));
        // Pack A stops being a favourite: Pack B keeps its token and stays open.
        library.set_favourites(vec![b]);
        library.rebuild();
        assert!(names(&library).contains(&"Pack B/Kicks/".to_owned()));
    }

    #[cfg(windows)]
    #[test]
    fn a_favourite_is_found_whatever_its_case_on_windows() {
        // D-165: the settings compare paths ignoring case on Windows; so does the star.
        let mut library = packs();
        library.set_favourites(vec![Path::new("lib").join("pack a")]);
        assert!(library.is_favourite(&Path::new("Lib").join("Pack A")));
    }

    #[test]
    fn alt_click_opens_a_whole_subtree_and_collapse_all_closes_it() {
        let mut library = packs();
        let Some((root, Entry::Folder(pack))) = library.find(&Path::new("Lib").join("Pack B"))
        else {
            panic!("Pack B");
        };
        library.toggle(Section::Tree, root, pack, true);
        let rows = names(&library);
        assert!(
            rows.contains(&"Pack B/Deep/Er/Kicks/x.wav".to_owned()),
            "{rows:?}"
        );
        library.collapse_all();
        assert_eq!(
            names(&library),
            ["/", "Keys/", "loose kick.wav", "Pack A/", "Pack B/"]
        );
    }

    #[test]
    fn the_arrows_reach_folders_and_samples_and_only_samples_are_heard() {
        let mut library = library(&["a/1.wav", "2.wav"]);
        let mut heard = Vec::new();
        let mut emit = |intent: Intent| {
            if let Intent::Job(Job::AuditionFile(path)) = intent {
                heard.push(path);
            }
        };
        // The library folder, `2.wav` (numbers sort first), then the closed `a`.
        library.step(1, false, &mut emit);
        assert_eq!(library.selected.as_ref().unwrap().path, Path::new("Lib"));
        library.step(1, false, &mut emit);
        library.step(1, false, &mut emit);
        assert_eq!(
            library.selected.as_ref().unwrap().path,
            Path::new("Lib").join("a")
        );
        assert_eq!(heard, [Path::new("Lib").join("2.wav")]);
    }

    #[test]
    fn a_library_folder_that_is_a_kit_is_found_by_its_own_name() {
        let notes = [
            "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
        ];
        let root = Path::new("Kits").join("Grand Piano");
        let listing =
            LibraryFolder::from_paths(&root, notes.iter().map(|n| format!("Piano_{n}5.wav")));
        assert_eq!(listing.kits.first().map(|kit| kit.folder), Some(0));
        let mut library = Library::default();
        library.replace_listing(Some(Arc::new(vec![Arc::new(listing)])));
        library.query = "grand".to_owned();
        library.rebuild();
        assert!(
            matches!(
                library.rows.get(1),
                Some(Row::Folder {
                    folder: 0,
                    found: true,
                    ..
                })
            ),
            "{:?}",
            library.rows
        );
    }

    #[test]
    fn collapse_all_closes_favourite_folders_too() {
        let mut library = packs();
        library.set_favourites(vec![Path::new("Lib").join("Pack A")]);
        library.rebuild();
        let Some(Row::Folder {
            root,
            folder,
            section,
            ..
        }) = library
            .rows
            .iter()
            .copied()
            .find(|row| row_section(*row) == Some(Section::Favourite(0)))
        else {
            panic!("no favourite row: {:?}", library.rows);
        };
        library.toggle(section, root, folder, false);
        assert!(names(&library).contains(&"Pack A/Kicks/".to_owned()));
        library.collapse_all();
        assert!(!names(&library).contains(&"Pack A/Kicks/".to_owned()));
    }

    #[test]
    fn the_arrows_scroll_only_as_far_as_they_must() {
        let view = 10.0 * ROW;
        // In view: left alone. Above: brought to the top. Below: to the bottom.
        assert_eq!(near_offset(5, 0.0, view), None);
        assert_eq!(near_offset(2, 4.0 * ROW, view), Some(2.0 * ROW));
        assert_eq!(near_offset(10, 0.0, view), Some(ROW));
        let mut library = library(&["a/1.wav", "2.wav"]);
        library.step(1, false, &mut |_| {});
        assert_eq!(library.reveal, Some(Reveal::Near(0)));
        // *Show in folder* jumps, so it centres.
        library.show_file(Path::new("Lib").join("a").join("1.wav"));
        assert!(matches!(library.reveal, Some(Reveal::Centre(_))));
    }

    #[test]
    fn the_arrows_and_show_in_folder_move_where_ctrl_v_pastes() {
        // D-124: into a folder row, beside a sample.
        let mut library = library(&["a/1.wav", "2.wav"]);
        let mut emit = |_| {};
        library.step(1, false, &mut emit);
        library.step(1, false, &mut emit);
        assert_eq!(library.folder.as_deref(), Some(Path::new("Lib")), "2.wav");
        library.step(1, false, &mut emit);
        assert_eq!(library.folder, Some(Path::new("Lib").join("a")));
        library.step(-1, false, &mut emit);
        // *Show in folder* on a folder pastes into it, as a click on it would.
        library.show_file(Path::new("Lib").join("a"));
        assert_eq!(library.folder, Some(Path::new("Lib").join("a")));
    }

    #[cfg(windows)]
    #[test]
    fn ctrl_v_finds_its_library_folder_whatever_the_case_on_windows() {
        // D-165: the host's rules, as everywhere else paths are compared.
        let library = Library {
            folder: Some(Path::new("lib").join("pack")),
            ..Library::default()
        };
        let roots = [PathBuf::from("Lib"), PathBuf::from("Other")];
        assert_eq!(
            library.paste_target(&roots),
            Some(Path::new("lib").join("pack"))
        );
    }

    #[test]
    fn a_row_in_a_nested_library_folder_stays_selected_in_it() {
        let outer = LibraryFolder::from_paths(Path::new("Lib"), ["Pack/Kicks/k.wav".to_owned()]);
        let inner =
            LibraryFolder::from_paths(&Path::new("Lib").join("Pack"), ["Kicks/k.wav".to_owned()]);
        let mut library = Library::default();
        library.replace_listing(Some(Arc::new(vec![Arc::new(outer), Arc::new(inner)])));
        library.rebuild();
        // The outer Pack is closed; the inner library folder's Kicks is listed.
        let kicks = library
            .rows
            .iter()
            .position(|&row| matches!(row, Row::Folder { root: 1, folder, .. } if folder != 0))
            .expect("the inner Kicks row");
        library.select_row(kicks);
        let Row::Folder {
            root,
            folder,
            section,
            ..
        } = library.rows[kicks]
        else {
            unreachable!()
        };
        library.toggle(section, root, folder, false);
        let at = library.selected_row.expect("still selected");
        assert!(
            matches!(library.rows[at], Row::Folder { root: 1, .. }),
            "{:?}",
            library.rows[at]
        );
    }

    #[test]
    fn rows_stay_small() {
        // D-197: a row is indexes, so 200,000 results stay cheap.
        assert!(
            std::mem::size_of::<Row>() <= 16,
            "{}",
            std::mem::size_of::<Row>()
        );
    }

    #[test]
    fn a_long_folder_path_is_cut_in_the_middle() {
        let listing = LibraryFolder::from_paths(Path::new("L"), ["a/b/c/d/x.wav".to_owned()]);
        let folder = listing.files[0].folder;
        assert_eq!(folder_hint(&listing, folder), "a/…/d");
        let short = LibraryFolder::from_paths(Path::new("L"), ["a/b/x.wav".to_owned()]);
        assert_eq!(folder_hint(&short, short.files[0].folder), "a/b");
        let long = LibraryFolder::from_paths(
            Path::new("L"),
            ["Producer Name Here Vol 000/Snares Hard/x.wav".to_owned()],
        );
        assert_eq!(
            folder_hint(&long, long.files[0].folder),
            "Producer Name…00/Snares Hard"
        );
        assert!(spans("pack/kicks", "hard.wav", "kicks/ha"));
        assert!(spans("pack/kicks", "hard.wav", "ks/hard"));
        assert!(!spans("pack/kicks", "hard.wav", "pack/hard"));
    }
}

#[cfg(test)]
mod timing {
    use super::*;
    use std::time::Instant;

    /// `cargo test -p hitsounds-rs --release -- --ignored a_keystroke_in_a_200k --nocapture`
    /// times design.md §24.3's UI-thread targets: a search keystroke and an Alt+click.
    #[test]
    #[ignore = "timing; run in release by hand"]
    fn a_keystroke_in_a_200k_library_is_quick() {
        let kinds = [
            "Kick", "Snare", "Hat", "Clap", "Perc", "Cymbal", "FX", "Tom",
        ];
        let paths: Vec<String> = (0..200_000)
            .map(|i| {
                let (pack, kind, part, n) = (i / 240, kinds[(i / 30) % 8], (i / 10) % 3, i % 10);
                format!(
                    "Producer {} Vol {pack:04}/{kind}s {part}/PK{pack:04} {kind} {part}-{n:02}.wav",
                    pack % 9
                )
            })
            .collect();
        let listing = LibraryFolder::from_paths(Path::new("Lib"), paths);
        let mut library = Library::default();
        library.replace_listing(Some(Arc::new(vec![Arc::new(listing)])));
        let time = |library: &mut Library, query: &str| {
            library.query = query.to_owned();
            let t = Instant::now();
            library.rebuild();
            (t.elapsed(), library.rows.len())
        };
        // The first search builds the folder paths once; then keystrokes.
        let first = time(&mut library, "k");
        let grow: Vec<_> = ["ki", "kic", "kick", "kick 1"]
            .iter()
            .map(|q| time(&mut library, q))
            .collect();
        let fresh = time(&mut library, "snare");
        let cleared = time(&mut library, "");
        // The library folder starts open: the first Alt+click closes it all, the
        // second opens every folder, listing every row.
        let mut alt = || {
            let t = Instant::now();
            library.toggle(Section::Tree, 0, 0, true);
            (t.elapsed(), library.rows.len())
        };
        let (close_all, open_all) = (alt(), alt());
        eprintln!(
            "first {first:?}, growing {grow:?}, fresh {fresh:?}, cleared {cleared:?}, \
             Alt+click closing {close_all:?}, opening {open_all:?}"
        );
    }
}
