//! D-45: a virtualized tree/search view. The worker scans folders and auditions files.
//! Keysound kits (D-99) show as folders with a keys icon and drag onto the rack.

use super::{OsDrop, rail::DragItem};
use crate::{
    app::Intent,
    i18n, keys, theme as t,
    views::Emit,
    widgets,
    worker::{Job, Snapshot},
};
use eframe::egui::{
    self, Align, Button, Id, Key, Layout, Modifiers, Pos2, Rect, ScrollArea, Sense, TextEdit, Ui,
};
use egui_phosphor::regular as icons;
use hs_core::Channel;
use hs_session::{keysounds::KitFolder, library::LibraryFolder};
use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    sync::Arc,
};

const MAX_RESULTS: usize = 500;
const ROW: f32 = 22.0;

#[derive(Default)]
pub struct Library {
    listing: Option<Arc<Vec<LibraryFolder>>>,
    expanded: HashSet<PathBuf>,
    /// Kit folders by absolute path, worded as *88 keys · A1–C9* when shown (D-151).
    kits: HashMap<PathBuf, KitFolder>,
    /// The one subfolder a kit keeps its files in, by the kit's path (D-114).
    inner: HashMap<PathBuf, String>,
    rows: Vec<Row>,
    query: String,
    selected: Option<PathBuf>,
    focus: bool,
    reveal: Option<usize>,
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
}

enum Row {
    Folder {
        path: PathBuf,
        depth: usize,
        count: Option<usize>,
        /// The kit, when the folder is a keysound kit.
        kit: Option<KitFolder>,
    },
    Sample {
        path: PathBuf,
        depth: usize,
    },
    Note(Note),
}

/// A line of the listing that isn't a file, put into words when drawn so a language
/// switch rewords it at once (D-151).
enum Note {
    /// The search found more than [`MAX_RESULTS`].
    Limit,
    /// A folder listing stopped at this many files.
    Truncated(usize),
    /// A folder could not be read: the operating system's words.
    Error(String),
}

impl Note {
    fn text(&self) -> String {
        match self {
            Self::Limit => i18n::t("browser-limit"),
            Self::Truncated(count) => i18n::tf("browser-truncated", &[("count", (*count).into())]),
            Self::Error(error) => error.clone(),
        }
    }
}

impl Library {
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
        if !same_listing(self.listing.as_ref(), state.library.as_ref()) {
            let first = self.listing.is_none();
            self.listing = state.library.clone();
            if first && let Some(list) = &self.listing {
                self.expanded
                    .extend(list.iter().map(|folder| folder.root.clone()));
            }
            self.rebuild();
        }
        let search = ui.add(
            TextEdit::singleline(&mut self.query)
                .id(search_id())
                .hint_text(i18n::t("browser-search"))
                .desired_width(ui.available_width()),
        );
        if search.changed() {
            self.rebuild();
        }
        // The action bar stays at the bottom of the dock, whatever the list scrolls to.
        egui::TopBottomPanel::bottom("browser-actions")
            .frame(egui::Frame::new().inner_margin(egui::Margin {
                top: t::GAP as i8,
                ..Default::default()
            }))
            .show_separator_line(true)
            .show_inside(ui, |ui| {
                let Some(path) = self.selected.clone() else {
                    widgets::help(ui, &keys::t("browser-help"));
                    return;
                };
                if let Some(kit) = self.kits.get(&path) {
                    let summary = super::rail::kit_summary(kit);
                    kit_actions(
                        ui,
                        &path,
                        &self.kit_name(&path),
                        &summary,
                        channel,
                        ready,
                        emit,
                    );
                    return;
                }
                let name = path.file_name().map_or_else(
                    || i18n::t("rail-sample"),
                    |name| name.to_string_lossy().into_owned(),
                );
                ui.add(egui::Label::new(t::meta(name, t::TEXT)).truncate());
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(ready, |ui| {
                        if t::icon_button(ui, icons::PLAY, &i18n::t("browser-preview-selected"))
                            .clicked()
                        {
                            emit(Intent::Job(Job::AuditionFile(path.clone())));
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
                                use_sample(emit, &path, Some(channel));
                            }
                        }
                        let create = ui.button(i18n::t("browser-new-channel"));
                        if widgets::describe(create, &i18n::t("browser-new-channel-hint"), "")
                            .clicked()
                        {
                            use_sample(emit, &path, None);
                        }
                    });
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().inner_margin(egui::Margin {
                top: t::SMALL as i8,
                ..Default::default()
            }))
            .show_inside(ui, |ui| self.rows(ui, channel, ready, emit));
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

    fn drop_here(&self) -> bool {
        self.drop
            .as_ref()
            .is_some_and(|drop| self.panel.is_some_and(|panel| panel.contains(drop.pos)))
    }

    /// Where Ctrl+V puts files copied in Explorer (D-124): the folder of the row clicked
    /// last, else the only library folder.
    pub fn paste_target(&self, roots: &[PathBuf]) -> Option<PathBuf> {
        self.folder
            .clone()
            .filter(|folder| roots.iter().any(|root| folder.starts_with(root)))
            .or_else(|| match roots {
                [root] => Some(root.clone()),
                _ => None,
            })
    }

    /// Whether `at` is over the Browser dock.
    pub fn contains(&self, at: Pos2) -> bool {
        self.panel.is_some_and(|panel| panel.contains(at))
    }

    /// Selects `path` and scrolls to it once the listing has it, opening its folders
    /// (D-124: a file just copied into the library).
    pub fn show_file(&mut self, path: PathBuf) {
        let roots = self
            .listing
            .iter()
            .flat_map(|list| list.iter().map(|folder| folder.root.clone()))
            .collect::<Vec<_>>();
        for folder in path.ancestors().skip(1) {
            self.expanded.insert(folder.to_path_buf());
            if roots.iter().any(|root| root == folder) {
                break;
            }
        }
        self.folder = path.parent().map(Path::to_path_buf);
        self.selected = Some(path.clone());
        self.pending = Some(path);
        self.rebuild();
    }

    fn rows(&mut self, ui: &mut Ui, channel: Option<&Channel>, ready: bool, emit: Emit<'_>) {
        let search_focused = ui.memory(|memory| memory.has_focus(search_id()));
        if self.listing.is_none() {
            ui.label(t::muted(i18n::t("browser-reading")));
            return;
        }
        if self.rows.is_empty() {
            ui.label(t::muted(i18n::t("browser-no-match")));
            return;
        }
        let focused = search_focused
            || self
                .selected
                .as_ref()
                .and_then(|path| ui.data(|data| data.get_temp::<Id>(sample_id(path))))
                .is_some_and(|id| ui.memory(|memory| memory.has_focus(id)));
        if ready && focused {
            let move_by = ui.input_mut(|i| {
                if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                    1
                } else if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                    -1
                } else {
                    0
                }
            });
            if move_by != 0 {
                self.step(move_by, !search_focused, emit);
            }
        }
        let mut scroll = ScrollArea::vertical()
            .id_salt("library-rows")
            .auto_shrink([false, false]);
        if let Some(index) = self.reveal.take() {
            let height = ui.available_height();
            scroll = scroll.vertical_scroll_offset((index as f32 * ROW - height / 2.0).max(0.0));
        }
        let mut toggle = None;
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
                let name = folder.file_name().map_or_else(
                    || folder.display().to_string(),
                    |n| n.to_string_lossy().into(),
                );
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
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.spacing_mut().interact_size.y = ROW;
        scroll.show_rows(ui, ROW, self.rows.len(), |ui, range| {
            for row in &self.rows[range] {
                match row {
                    Row::Folder {
                        path,
                        depth,
                        count,
                        kit,
                    } => {
                        let name = path.file_name().map_or_else(
                            || path.display().to_string(),
                            |name| name.to_string_lossy().into_owned(),
                        );
                        let glyph = if self.expanded.contains(path) {
                            icons::CARET_DOWN
                        } else {
                            icons::CARET_RIGHT
                        };
                        let caret = t::icon(glyph).size(t::META_SIZE);
                        if let Some(kit) = kit {
                            let summary = super::rail::kit_summary(kit);
                            let name = self.kit_name(path);
                            let selected = self.selected.as_ref() == Some(path);
                            let response = row_button(
                                ui,
                                *depth,
                                (
                                    caret,
                                    t::icon(icons::PIANO_KEYS)
                                        .size(t::META_SIZE)
                                        .color(t::ACCENT),
                                    name,
                                    t::meta(&summary, t::MUTED),
                                ),
                                selected,
                                None,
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
                                    .key(i18n::t("key-click"), i18n::t("browser-do-select-open"))
                                    .key(i18n::t("key-drag"), i18n::t("browser-do-drop-kit")),
                                );
                            }
                            if ready {
                                response.dnd_set_drag_payload(DragItem::Kit(path.clone()));
                            }
                            if response.clicked() {
                                self.selected = Some(path.clone());
                                toggle = Some(path.clone());
                            }
                        } else {
                            let label = count
                                .map_or_else(|| name.clone(), |count| format!("{name}  {count}"));
                            let response =
                                row_button(ui, *depth, (caret, label), false, None, Sense::click());
                            target(ui, response.rect, Some(path));
                            if response.clicked() {
                                toggle = Some(path.clone());
                                self.folder = Some(path.clone());
                            }
                        }
                    }
                    Row::Sample { path, depth } => {
                        let name = path.file_name().map_or_else(
                            || i18n::t("rail-sample").into(),
                            |name| name.to_string_lossy(),
                        );
                        let selected = self.selected.as_ref() == Some(path);
                        let response = row_button(
                            ui,
                            *depth,
                            (
                                t::icon(icons::FILE_AUDIO).size(t::META_SIZE),
                                name.into_owned(),
                            ),
                            selected,
                            Some(sample_id(path)),
                            Sense::click_and_drag(),
                        )
                        .on_hover_text(path.display().to_string());
                        target(ui, response.rect, path.parent());
                        if response.contains_pointer() {
                            widgets::hint(
                                ui.ctx(),
                                widgets::Hint::new(i18n::t("rail-sample"))
                                    .key(i18n::t("key-click"), i18n::t("browser-do-preview"))
                                    .key(i18n::t("key-double-click"), i18n::t("browser-do-load"))
                                    .key(i18n::t("key-drag"), i18n::t("browser-do-drop-sample")),
                            );
                        }
                        if selected && self.focus {
                            response.request_focus();
                            self.focus = false;
                        }
                        if ready {
                            response.dnd_set_drag_payload(DragItem::Sample(path.clone()));
                            if response.double_clicked() {
                                use_sample(emit, path, channel);
                            } else if response.clicked() {
                                self.selected = Some(path.clone());
                                self.folder = path.parent().map(Path::to_path_buf);
                                emit(Intent::Job(Job::AuditionFile(path.clone())));
                            }
                        }
                    }
                    Row::Note(note) => {
                        let note = note.text();
                        ui.add_sized(
                            [ui.available_width(), ROW],
                            egui::Label::new(t::muted(&note)).truncate(),
                        )
                        .on_hover_text(note);
                    }
                }
            }
        });
        if let Some(path) = toggle {
            if !self.expanded.remove(&path) {
                self.expanded.insert(path);
            }
            self.rebuild();
        }
        if let Some(folder) = dropped_on
            && let Some(drop) = self.drop.take()
        {
            add_files(emit, &folder, drop.files);
        }
    }

    fn step(&mut self, direction: i32, focus: bool, emit: Emit<'_>) {
        let current = self.rows.iter().position(
            |row| matches!(row, Row::Sample { path, .. } if Some(path) == self.selected.as_ref()),
        );
        let index = if direction > 0 {
            (current.map_or(0, |i| i + 1)..self.rows.len())
                .find(|&i| matches!(self.rows[i], Row::Sample { .. }))
        } else {
            (0..current.unwrap_or(self.rows.len()))
                .rev()
                .find(|&i| matches!(self.rows[i], Row::Sample { .. }))
        };
        if let Some(i) = index
            && let Row::Sample { path, .. } = &self.rows[i]
        {
            self.selected = Some(path.clone());
            self.reveal = Some(i);
            self.focus = focus;
            emit(Intent::Job(Job::AuditionFile(path.clone())));
        }
    }

    /// A kit's name in the Browser: its folder, then *› Half* when it keeps its files in
    /// one subfolder (D-114).
    fn kit_name(&self, path: &Path) -> String {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        match self.inner.get(path) {
            Some(inner) => format!("{name} › {inner}"),
            None => name,
        }
    }

    fn rebuild(&mut self) {
        self.fill_rows();
        if let Some(pending) = &self.pending
            && let Some(index) = self
                .rows
                .iter()
                .position(|row| matches!(row, Row::Sample { path, .. } if path == pending))
        {
            self.reveal = Some(index);
            self.pending = None;
        }
    }

    fn fill_rows(&mut self) {
        self.rows.clear();
        let Some(listing) = &self.listing else {
            self.kits.clear();
            self.inner.clear();
            return;
        };
        self.inner = listing
            .iter()
            .flat_map(|folder| {
                folder
                    .kits
                    .iter()
                    .filter_map(|kit| Some((kit_path(&folder.root, &kit.path), kit.inner.clone()?)))
            })
            .collect();
        self.kits = listing
            .iter()
            .flat_map(|folder| {
                folder
                    .kits
                    .iter()
                    .map(|kit| (kit_path(&folder.root, &kit.path), kit.clone()))
            })
            .collect();
        let terms: Vec<_> = self
            .query
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        if !terms.is_empty() {
            for folder in &**listing {
                for kit in &folder.kits {
                    let path = kit_path(&folder.root, &kit.path);
                    let lower = format!(
                        "{} {}",
                        kit.path.to_lowercase(),
                        kit.inner.as_deref().unwrap_or_default().to_lowercase()
                    );
                    if terms.iter().all(|term| lower.contains(term)) {
                        if self.rows.len() >= MAX_RESULTS {
                            self.rows.push(Row::Note(Note::Limit));
                            return;
                        }
                        self.rows.push(Row::Folder {
                            path,
                            depth: 0,
                            count: None,
                            kit: Some(kit.clone()),
                        });
                    }
                }
            }
            for folder in &**listing {
                for file in &folder.files {
                    let lower = file.to_lowercase();
                    if terms.iter().all(|term| lower.contains(term)) {
                        if self.rows.len() >= MAX_RESULTS {
                            self.rows.push(Row::Note(Note::Limit));
                            return;
                        }
                        self.rows.push(Row::Sample {
                            path: folder.root.join(file),
                            depth: 0,
                        });
                    }
                }
            }
        } else {
            for folder in &**listing {
                self.rows.push(Row::Folder {
                    path: folder.root.clone(),
                    depth: 0,
                    count: Some(folder.files.len()),
                    kit: self.kits.get(&folder.root).cloned(),
                });
                if !self.expanded.contains(&folder.root) {
                    continue;
                }
                if let Some(error) = &folder.error {
                    self.rows.push(Row::Note(Note::Error(error.clone())));
                } else if folder.truncated {
                    self.rows
                        .push(Row::Note(Note::Truncated(folder.files.len())));
                }
                let mut ancestors: Vec<(&str, PathBuf, bool)> = Vec::new();
                for file in &folder.files {
                    let dirs = file.rsplit_once('/').map_or("", |(dirs, _)| dirs);
                    let parts: Vec<_> = dirs.split('/').filter(|part| !part.is_empty()).collect();
                    let common = ancestors
                        .iter()
                        .zip(&parts)
                        .take_while(|(a, part)| a.0 == **part)
                        .count();
                    ancestors.truncate(common);
                    for (index, part) in parts.iter().enumerate().skip(common) {
                        let path = ancestors.last().map_or(&folder.root, |a| &a.1).join(part);
                        let visible = ancestors.last().is_none_or(|a| a.2);
                        let open = visible && self.expanded.contains(&path);
                        if visible {
                            self.rows.push(Row::Folder {
                                kit: self.kits.get(&path).cloned(),
                                path: path.clone(),
                                depth: index + 1,
                                count: None,
                            });
                        }
                        ancestors.push((part, path, open));
                    }
                    if ancestors.last().is_none_or(|a| a.2) {
                        self.rows.push(Row::Sample {
                            path: folder.root.join(file),
                            depth: ancestors.len() + 1,
                        });
                    }
                }
            }
        }
    }
}

fn same_listing(a: Option<&Arc<Vec<LibraryFolder>>>, b: Option<&Arc<Vec<LibraryFolder>>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

fn search_id() -> Id {
    Id::new("browser-search")
}

fn sample_id(path: &Path) -> Id {
    Id::new(("sample-file", path))
}

fn row_button<'a>(
    ui: &mut Ui,
    depth: usize,
    atoms: impl egui::IntoAtoms<'a>,
    selected: bool,
    id: Option<Id>,
    sense: Sense,
) -> egui::Response {
    // A fixed row height: a centred layout would otherwise float a short list mid-panel.
    let size = egui::vec2(ui.available_width(), ROW);
    let result = ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        ui.add_space(depth.min(10) as f32 * t::GAP);
        ui.spacing_mut().button_padding = egui::vec2(t::SMALL, 0.0);
        let add = |ui: &mut Ui| {
            ui.add(
                Button::new(atoms)
                    .selected(selected)
                    .frame_when_inactive(selected)
                    .min_size(egui::vec2(0.0, ROW))
                    .sense(sense)
                    .truncate(),
            )
        };
        let response = if let Some(id) = id {
            ui.push_id(id, add).inner
        } else {
            add(ui)
        };
        if let Some(id) = id {
            // Mirror the real widget id for keyboard navigation between virtual rows.
            ui.data_mut(|data| data.insert_temp(id, response.id));
        }
        response
    });
    result.inner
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
