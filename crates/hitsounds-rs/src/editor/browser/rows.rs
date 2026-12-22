//! Drawing the rows, and what a click on one does.

use super::{
    Browser, Head, Note, Reveal, Row, Section,
    actions::{add_files, use_kit, use_sample},
    keyboard::near_offset,
    search_id,
};
use crate::editor::channel_rack::DragItem;
use crate::{
    app::Intent,
    i18n,
    library_scanner::RootState,
    shortcuts, theme as t,
    views::Emit,
    widgets,
    worker::{Job, Snapshot},
};
use eframe::egui::{
    self, Align, AtomExt as _, Button, Id, Layout, Rect, RichText, ScrollArea, Sense, Ui, UiBuilder,
};
use egui_phosphor::regular as icons;
use hs_core::Channel;
use hs_session::library_folders::LibraryFolder;
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

pub(super) const ROW: f32 = 22.0;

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

impl Browser {
    pub(super) fn rows(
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
                            let summary = crate::editor::channel_rack::kit_summary(kit);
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
                                            shortcuts::t("key-alt-click"),
                                            i18n::t("browser-do-subtree"),
                                        )
                                        .key(shortcuts::t("key-paste"), i18n::t("browser-do-paste"))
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
                            if ui.button(shortcuts::t("browser-reveal")).clicked() {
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
        if ui.button(shortcuts::t("browser-reveal")).clicked() {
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

    /// A kit's name in the Browser: its folder, then *› Half* when it keeps its files in
    /// one subfolder (D-114).
    pub(super) fn kit_name(&self, root: u16, folder: u32) -> String {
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

/// The folder path shown after a search result's name, its middle cut so the name
/// stays readable in a narrow dock (D-198); hovering shows the full path. Empty for a
/// file straight in a library folder.
pub(super) fn folder_hint(listing: &LibraryFolder, folder: u32) -> String {
    if folder == 0 || folder == hs_session::library_folders::NONE {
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

pub(super) fn display_name(path: &Path) -> String {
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
