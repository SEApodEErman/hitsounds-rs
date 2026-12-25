//! The mapset picker (D-82): the osu! Songs folder as one searchable list, in the
//! manner of osu!'s song select. It chooses the mapset for a new project, for Change
//! mapset (D-67), and for a project whose mapset folder moved.
//!
//! The list comes from `hs_session::songs`, cached between runs and refreshed on its
//! own thread each time the picker opens, so it shows at once and catches up.

use crate::{
    app::Intent,
    i18n, theme as t,
    views::{Emit, path_label},
    widgets::{self, Segment},
    worker::Job,
};
use eframe::egui::{
    self, Align, Button, Color32, Context, Id, Key, Label, Layout, Modifiers, ScrollArea, Sense,
    TextEdit, Ui, UiBuilder, vec2,
};
use egui_phosphor::regular as icons;
use hs_session::{
    MovedMapset,
    songs::{MapsetEntry, Scan, SongIndex, now_ms, search_terms},
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

const ROW_HEIGHT: f32 = 46.0;
const WIDTH: f32 = 760.0;

/// What the chosen mapset is for.
pub enum Purpose {
    Create,
    Change,
    Relocate { file: PathBuf, moved: MovedMapset },
}

impl Purpose {
    fn title(&self) -> String {
        i18n::t(match self {
            Self::Create => "mapsets-title-create",
            Self::Change => "mapsets-title-change",
            Self::Relocate { .. } => "mapsets-title-relocate",
        })
    }

    fn action(&self) -> String {
        i18n::t(match self {
            Self::Create => "mapsets-action-create",
            Self::Change => "mapsets-action-change",
            Self::Relocate { .. } => "mapsets-action-relocate",
        })
    }

    fn job(&self, mapset: Option<PathBuf>) -> Job {
        match (self, mapset) {
            (Self::Create, Some(dir)) => Job::CreateFrom(dir),
            (Self::Create, None) => Job::Create,
            (Self::Change, Some(dir)) => Job::SetMapset(dir),
            (Self::Change, None) => Job::ChangeMapset,
            (Self::Relocate { file, .. }, mapset) => Job::OpenRelocated {
                file: file.clone(),
                mapset,
            },
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Changed,
    Artist,
    Title,
}

/// The Songs list and its refresh, kept while the app runs so the picker opens at once.
#[derive(Default)]
pub struct Songs {
    index: Option<Arc<SongIndex>>,
    /// Monotonic generation bumped whenever `index` changes (avoids raw-pointer ABA).
    generation: u64,
    cache_load: Option<(
        PathBuf,
        Option<PathBuf>,
        std::sync::mpsc::Receiver<Option<SongIndex>>,
    )>,
    scan: Option<Scan>,
    error: Option<String>,
    /// The folder `index` was loaded or scanned for.
    root: Option<PathBuf>,
}

impl Songs {
    /// Shows the list for `root`: loads the cache off the UI thread when the folder
    /// changed, and starts a refresh when `refresh` is set or the folder changed.
    pub fn ensure(&mut self, root: &Path, cache: Option<PathBuf>, refresh: bool, ctx: &Context) {
        let changed = self.root.as_deref() != Some(root);
        if changed {
            self.root = Some(root.to_path_buf());
            self.index = None;
            self.generation = self.generation.wrapping_add(1);
            self.scan = None;
            self.error = None;
            self.cache_load = None;
            if let Some(cache_path) = cache.clone() {
                let (tx, rx) = std::sync::mpsc::channel();
                let wanted = root.to_path_buf();
                let repaint = ctx.clone();
                if std::thread::Builder::new()
                    .name("hitsounds-rs-songs-cache".into())
                    .spawn(move || {
                        let loaded =
                            SongIndex::load(&cache_path).filter(|index| index.root == wanted);
                        let _ = tx.send(loaded);
                        repaint.request_repaint();
                    })
                    .is_ok()
                {
                    self.cache_load = Some((root.to_path_buf(), cache, rx));
                    return;
                }
            }
        }
        if (changed || refresh) && self.scan.is_none() && self.cache_load.is_none() {
            let ctx = ctx.clone();
            self.scan = Some(Scan::start(
                root.to_path_buf(),
                cache,
                self.index.clone(),
                move || ctx.request_repaint(),
            ));
        }
    }

    /// Takes a finished cache load or refresh. Call every frame.
    pub fn poll(&mut self, ctx: &Context) {
        if let Some((root, cache, rx)) = &self.cache_load {
            match rx.try_recv() {
                Ok(loaded) => {
                    let root = root.clone();
                    let cache = cache.clone();
                    self.cache_load = None;
                    if self.root.as_deref() == Some(root.as_path()) {
                        if let Some(index) = loaded {
                            self.index = Some(Arc::new(index));
                            self.generation = self.generation.wrapping_add(1);
                        }
                        let repaint = ctx.clone();
                        self.scan = Some(Scan::start(root, cache, self.index.clone(), move || {
                            repaint.request_repaint()
                        }));
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(50));
                    return;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    let root = root.clone();
                    let cache = cache.clone();
                    self.cache_load = None;
                    if self.root.as_deref() == Some(root.as_path()) {
                        let repaint = ctx.clone();
                        self.scan = Some(Scan::start(root, cache, self.index.clone(), move || {
                            repaint.request_repaint()
                        }));
                    }
                }
            }
        }
        let Some(scan) = &self.scan else {
            return;
        };
        match scan.take() {
            Some(Ok(index)) => {
                if self.root.as_deref() == Some(scan.root()) {
                    self.index = Some(Arc::new(index));
                    self.generation = self.generation.wrapping_add(1);
                    self.error = None;
                }
                self.scan = None;
            }
            Some(Err(error)) => {
                self.error = Some(error);
                self.scan = None;
            }
            None => ctx.request_repaint_after(Duration::from_millis(120)),
        }
    }
}

pub struct Picker {
    pub purpose: Purpose,
    query: String,
    sort: Sort,
    /// The chosen row, by folder, so it survives a refresh.
    selected: Option<String>,
    /// Rows for the current query and sort, as indices into the index's mapsets.
    rows: Vec<usize>,
    rows_for: Option<(String, Sort, u64)>,
    /// A relocation looked for its mapset in this list generation already.
    looked: Option<u64>,
    /// Refresh was pressed; the shell starts it.
    refresh: bool,
}

/// What the picker needs from the shell.
pub struct Env<'a> {
    pub songs: &'a Songs,
    pub songs_dir: Option<&'a Path>,
    pub projects_dir: Option<&'a Path>,
    pub available: bool,
}

impl Picker {
    pub fn new(purpose: Purpose) -> Self {
        Self {
            purpose,
            query: String::new(),
            sort: Sort::Changed,
            selected: None,
            rows: Vec::new(),
            rows_for: None,
            looked: None,
            refresh: false,
        }
    }

    /// Whether Refresh was pressed since the last call.
    pub fn take_refresh(&mut self) -> bool {
        std::mem::take(&mut self.refresh)
    }

    fn update_rows(&mut self, index: &SongIndex, generation: u64) {
        let key = (self.query.clone(), self.sort, generation);
        if self.rows_for.as_ref() == Some(&key) {
            return;
        }
        let terms = search_terms(&self.query);
        let mut rows: Vec<usize> = (0..index.mapsets.len())
            .filter(|&i| index.mapsets[i].matches(&terms))
            .collect();
        let lower = |s: &str| s.to_lowercase();
        let m = |i: &usize| &index.mapsets[*i];
        match self.sort {
            Sort::Changed => rows.sort_by_key(|i| std::cmp::Reverse(m(i).modified)),
            Sort::Artist => rows.sort_by_cached_key(|i| (lower(&m(i).artist), lower(&m(i).title))),
            Sort::Title => rows.sort_by_cached_key(|i| (lower(&m(i).title), lower(&m(i).artist))),
        }
        let query_changed = self
            .rows_for
            .as_ref()
            .is_none_or(|(q, ..)| *q != self.query);
        self.rows = rows;
        self.rows_for = Some(key);
        let still_listed = self.selected.as_ref().is_some_and(|folder| {
            self.rows
                .iter()
                .any(|&i| index.mapsets[i].folder == *folder)
        });
        if query_changed || !still_listed {
            self.selected = self
                .rows
                .iter()
                .map(|&i| &index.mapsets[i])
                .find(|m| m.editable())
                .map(|m| m.folder.clone());
        }
    }

    pub fn show(&mut self, ctx: &Context, cx: &Env<'_>, emit: Emit<'_>) {
        let index = cx.songs.index.clone();
        let generation = cx.songs.generation;
        if let Some(index) = &index {
            self.update_rows(index, generation);
            // A moved mapset: once a fresh list arrives, select where it went.
            if let Purpose::Relocate { moved, .. } = &self.purpose
                && self.looked != Some(generation)
            {
                self.looked = Some(generation);
                if let Some(found) = index.relocate(&moved.mapset_dir, &moved.diff_files) {
                    self.selected = index
                        .mapsets
                        .iter()
                        .find(|m| index.path_of(m) == found)
                        .map(|m| m.folder.clone());
                }
            }
        }
        let position = |picker: &Self, index: &SongIndex| {
            picker
                .rows
                .iter()
                .position(|&i| Some(&index.mapsets[i].folder) == picker.selected.as_ref())
        };

        // Arrows move the selection; take them before the search field moves its caret.
        let mut moved = false;
        let mut choose = false;
        if let Some(index) = &index
            && !self.rows.is_empty()
        {
            ctx.input_mut(|i| {
                let step = if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                    1
                } else if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                    -1
                } else {
                    0
                };
                if step != 0 {
                    let last = self.rows.len() as isize - 1;
                    let next =
                        position(self, index).map_or(0, |p| (p as isize + step).clamp(0, last));
                    self.selected = Some(index.mapsets[self.rows[next as usize]].folder.clone());
                    moved = true;
                }
                choose = i.consume_key(Modifiers::NONE, Key::Enter);
            });
        }

        let id = Id::new("mapset-picker");
        let content = ctx.content_rect();
        let width = (content.width() - t::PAGE_MARGIN * 2.0).min(WIDTH);
        let list_height = (content.height() * 0.72 - 190.0).max(ROW_HEIGHT * 3.0);
        let mut chosen: Option<Option<PathBuf>> = None;
        let modal = egui::Modal::new(id)
            .area(egui::Modal::default_area(id).default_size(vec2(width, 0.0)))
            .frame(t::overlay())
            .backdrop_color(t::SCRIM)
            .show(ctx, |ui| {
                ui.set_width(width);
                ui.horizontal(|ui| {
                    ui.label(t::display(self.purpose.title(), t::HEADING_SIZE));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if t::icon_button(ui, icons::X, &i18n::t("dialog-close-esc")).clicked() {
                            emit(Intent::DismissDialog);
                        }
                    });
                });
                widgets::help(ui, &self.subtitle(cx.projects_dir));
                ui.add_space(t::GAP);

                let Some(songs_dir) = cx.songs_dir else {
                    no_songs_folder(ui, cx.available, emit);
                    ui.add_space(t::SPACE);
                    if self.footer(ui, cx, None, emit) {
                        chosen = Some(None);
                    }
                    return;
                };

                ui.horizontal(|ui| {
                    let texts = [
                        (
                            Sort::Changed,
                            "mapsets-sort-newest",
                            "mapsets-sort-newest-hint",
                        ),
                        (
                            Sort::Artist,
                            "mapsets-sort-artist",
                            "mapsets-sort-artist-hint",
                        ),
                        (Sort::Title, "mapsets-sort-title", "mapsets-sort-title-hint"),
                    ]
                    .map(|(value, label, hint)| (value, i18n::t(label), i18n::t(hint)));
                    let segments: Vec<_> = texts
                        .iter()
                        .map(|(value, label, hint)| segment(*value, label, hint))
                        .collect();
                    let sort = widgets::segmented(
                        ui,
                        self.sort,
                        &segments,
                        widgets::SegmentFit::IconAndLabel,
                    );
                    if let Some(sort) = sort {
                        self.sort = sort;
                    }
                    let field = ui.add(
                        TextEdit::singleline(&mut self.query)
                            .hint_text(i18n::t("mapsets-search-hint"))
                            .desired_width(f32::INFINITY),
                    );
                    if !field.has_focus() && !ctx.memory(|m| m.focused().is_some()) {
                        field.request_focus();
                    }
                });
                ui.add_space(t::SMALL);
                self.refresh |= self.status_line(ui, cx, songs_dir, index.as_deref());
                ui.add_space(t::SMALL);

                let selected_row = index.as_deref().and_then(|index| position(self, index));
                egui::Frame::new()
                    .fill(t::INSET)
                    .stroke(t::stroke(t::EDGE))
                    .corner_radius(t::CONTROL_RADIUS)
                    .inner_margin(t::SMALL)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.set_height(list_height);
                        match &index {
                            None => empty(ui, list_height, &scan_text(cx.songs)),
                            Some(_) if self.rows.is_empty() => {
                                let text = if self.query.trim().is_empty() {
                                    i18n::t("mapsets-empty-folder")
                                } else {
                                    let query = self.query.trim();
                                    i18n::tf("mapsets-no-match", &[("query", query.into())])
                                };
                                empty(ui, list_height, &text);
                            }
                            Some(index) => {
                                if let Some(pick) = self.list(ui, index, selected_row, moved) {
                                    chosen = Some(Some(pick));
                                }
                            }
                        }
                    });
                ui.add_space(t::SPACE);
                let selection = index
                    .as_deref()
                    .zip(selected_row)
                    .map(|(index, row)| &index.mapsets[self.rows[row]])
                    .filter(|m| m.editable())
                    .map(|m| {
                        index
                            .as_deref()
                            .expect("selected from the index")
                            .path_of(m)
                    });
                if (self.footer(ui, cx, selection.clone(), emit) || choose) && selection.is_some() {
                    chosen = Some(selection);
                }
            });
        if let Some(mapset) = chosen {
            emit(Intent::Pick(self.purpose.job(mapset)));
        } else if modal.should_close() {
            emit(Intent::DismissDialog);
        }
    }

    fn subtitle(&self, projects_dir: Option<&Path>) -> String {
        match &self.purpose {
            Purpose::Create => match projects_dir {
                Some(dir) => i18n::tf("mapsets-subtitle-create", &[("folder", plain(dir).into())]),
                None => i18n::t("mapsets-subtitle-create-ask"),
            },
            Purpose::Change => i18n::t("mapsets-subtitle-change"),
            Purpose::Relocate { moved, .. } => i18n::tf(
                "mapsets-subtitle-relocate",
                &[
                    ("project", moved.name.as_str().into()),
                    ("folder", plain(&moved.mapset_dir).into()),
                ],
            ),
        }
    }

    /// The count, refresh state and folder. True when Refresh was clicked.
    fn status_line(
        &self,
        ui: &mut Ui,
        cx: &Env<'_>,
        root: &Path,
        index: Option<&SongIndex>,
    ) -> bool {
        let mut refresh = false;
        ui.horizontal(|ui| {
            let count = index.map_or(0, |i| i.mapsets.len());
            let text = if index.is_none() {
                String::new()
            } else if self.query.trim().is_empty() {
                i18n::tf(
                    "mapsets-count",
                    &[("count", count.into()), ("shown", thousands(count).into())],
                )
            } else {
                i18n::tf(
                    "mapsets-count-filtered",
                    &[
                        ("count", count.into()),
                        ("shown", thousands(count).into()),
                        ("matching", thousands(self.rows.len()).into()),
                        ("matching_count", self.rows.len().into()),
                    ],
                )
            };
            ui.label(t::meta(text, t::MUTED));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                refresh = ui
                    .add_enabled(
                        cx.songs.scan.is_none(),
                        Button::new((t::icon(icons::ARROW_CLOCKWISE), i18n::t("mapsets-refresh"))),
                    )
                    .on_hover_text(i18n::t("mapsets-refresh-hint"))
                    .on_disabled_hover_text(i18n::t("mapsets-refresh-busy"))
                    .clicked();
                if cx.songs.scan.is_some() && index.is_some() {
                    ui.label(t::meta(scan_text(cx.songs), t::DIM));
                } else if let Some(error) = &cx.songs.error {
                    ui.label(t::meta(error, t::WARNING));
                } else if let Some(n) = index.map(|i| i.unreadable).filter(|&n| n > 0) {
                    let text = i18n::tf("mapsets-unreadable", &[("count", n.into())]);
                    ui.label(t::meta(text, t::DIM));
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.label(t::meta(i18n::t("mapsets-folder-label"), t::DIM));
                    path_label(ui, root);
                });
            });
        });
        refresh
    }

    /// The rows; returns a double-clicked mapset.
    fn list(
        &mut self,
        ui: &mut Ui,
        index: &SongIndex,
        selected: Option<usize>,
        moved: bool,
    ) -> Option<PathBuf> {
        let mut picked = None;
        let now = now_ms();
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show_rows(ui, ROW_HEIGHT, self.rows.len(), |ui, range| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for row in range {
                    let mapset = &index.mapsets[self.rows[row]];
                    let response = mapset_row(ui, mapset, selected == Some(row), now);
                    if moved && selected == Some(row) {
                        response.scroll_to_me(None);
                    }
                    if response.clicked() {
                        self.selected = Some(mapset.folder.clone());
                    }
                    if response.double_clicked() && mapset.editable() {
                        picked = Some(index.path_of(mapset));
                    }
                }
            });
        if selected.is_none() && moved {
            ui.scroll_to_cursor(None);
        }
        picked
    }

    /// Browse, Cancel and the action. True when the action was clicked.
    fn footer(
        &self,
        ui: &mut Ui,
        cx: &Env<'_>,
        selection: Option<PathBuf>,
        emit: Emit<'_>,
    ) -> bool {
        let mut act = false;
        ui.horizontal(|ui| {
            ui.add_enabled_ui(cx.available, |ui| {
                if ui
                    .button((t::icon(icons::FOLDER_OPEN), i18n::t("mapsets-browse")))
                    .on_hover_text(i18n::t("mapsets-browse-hint"))
                    .clicked()
                {
                    emit(Intent::Pick(self.purpose.job(None)));
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled_ui(cx.available && selection.is_some(), |ui| {
                    let response = t::primary(ui, self.purpose.action());
                    let response = if cx.songs_dir.is_some() {
                        response.on_disabled_hover_text(i18n::t("mapsets-action-disabled"))
                    } else {
                        response
                    };
                    act = response.clicked();
                });
                if ui.button(i18n::t("dialog-cancel")).clicked() {
                    emit(Intent::DismissDialog);
                }
                if let Some(dir) = &selection {
                    ui.add(Label::new(t::meta(plain(dir), t::DIM)).truncate());
                }
            });
        });
        act
    }
}

fn segment<'a>(value: Sort, label: &'a str, hint: &'a str) -> Segment<'a, Sort> {
    Segment {
        value,
        icon: "",
        label,
        hint,
        shortcut: "",
        enabled: true,
    }
}

fn mapset_row(ui: &mut Ui, mapset: &MapsetEntry, selected: bool, now: u64) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    let editable = mapset.editable();
    let fill = if selected {
        t::ACCENT_SURFACE
    } else if response.hovered() {
        t::HOVER
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, t::CONTROL_RADIUS, fill);
    let (name_colour, meta_colour) = match (editable, selected) {
        (false, _) => (t::DIM, t::DIM),
        (true, true) => (t::TEXT, t::MUTED),
        (true, false) => (t::TEXT, t::DIM),
    };
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(rect.shrink2(vec2(t::SPACE, 5.0)))
            .layout(Layout::top_down(Align::Min)),
    );
    child.horizontal(|ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if !editable {
                widgets::tag(ui, unusable_reason(mapset), t::DIM);
            } else if mapset
                .diffs
                .iter()
                .filter(|d| d.editable())
                .all(|d| d.mode == 2)
            {
                widgets::tag(ui, i18n::t("mapsets-tag-catch"), t::MUTED);
            }
            if let Some(id) = mapset.set_id {
                ui.label(t::meta(format!("#{id}"), t::DIM));
            }
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                ui.add(
                    Label::new(t::display(mapset.display_name(), t::TITLE_SIZE).color(name_colour))
                        .truncate()
                        .selectable(false),
                );
            });
        });
    });
    let mut details = Vec::new();
    if !mapset.creator.is_empty() {
        details.push(i18n::tf(
            "mapsets-mapped-by",
            &[("creator", mapset.creator.as_str().into())],
        ));
    }
    let names: Vec<&str> = mapset
        .diffs
        .iter()
        .filter(|d| d.editable() || !editable)
        .map(|d| d.version.as_str())
        .filter(|v| !v.is_empty())
        .collect();
    if !names.is_empty() {
        details.push(names.join(", "));
    }
    let others = mapset
        .diffs
        .iter()
        .filter(|d| editable && !d.editable())
        .count();
    if others > 0 {
        details.push(i18n::tf("mapsets-other-modes", &[("count", others.into())]));
    }
    if mapset.modified > 0 {
        details.push(ago(now.saturating_sub(mapset.modified)));
    }
    child.add(
        Label::new(
            t::muted(details.join("  ·  "))
                .size(12.0)
                .color(meta_colour),
        )
        .truncate()
        .selectable(false),
    );
    let response = if editable {
        response
    } else {
        response.on_hover_text(i18n::t("mapsets-unusable-hint"))
    };
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn unusable_reason(mapset: &MapsetEntry) -> String {
    let modes: Vec<u8> = mapset.diffs.iter().map(|d| d.mode).collect();
    i18n::t(if modes.iter().all(|&m| m == 3) {
        "mapsets-tag-mania"
    } else if modes.iter().all(|&m| m == 1) {
        "mapsets-tag-taiko"
    } else {
        "mapsets-tag-unusable"
    })
}

fn no_songs_folder(ui: &mut Ui, available: bool, emit: Emit<'_>) {
    egui::Frame::new()
        .fill(t::STAGE)
        .corner_radius(t::CONTROL_RADIUS)
        .inner_margin(t::GUTTER)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(t::display(i18n::t("mapsets-no-songs-title"), t::TITLE_SIZE));
            widgets::help(ui, &crate::shortcuts::t("mapsets-no-songs-body"));
            ui.add_space(t::GAP);
            if ui
                .add_enabled(
                    available,
                    Button::new((t::icon(icons::FOLDER_OPEN), i18n::t("mapsets-choose-songs"))),
                )
                .clicked()
            {
                emit(Intent::Job(Job::ChooseSongs));
            }
        });
}

fn empty(ui: &mut Ui, height: f32, text: &str) {
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), height),
        Layout::centered_and_justified(egui::Direction::TopDown),
        |ui| {
            ui.label(t::muted(text));
        },
    );
}

fn scan_text(songs: &Songs) -> String {
    match &songs.scan {
        Some(scan) => {
            let (done, total) = scan.progress();
            let key = match (songs.index.is_some(), total == 0) {
                (true, true) => "mapsets-scan-checking",
                (true, false) => "mapsets-scan-checking-progress",
                (false, true) => "mapsets-scan-reading",
                (false, false) => "mapsets-scan-reading-progress",
            };
            i18n::tf(
                key,
                &[
                    ("done", thousands(done).into()),
                    ("total", thousands(total).into()),
                ],
            )
        }
        None => songs
            .error
            .clone()
            .unwrap_or_else(|| i18n::t("mapsets-scan-failed")),
    }
}

fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// "changed today", "changed 3 days ago" and so on, with Fluent plurals (D-151).
fn ago(ms: u64) -> String {
    const DAY: u64 = 24 * 60 * 60 * 1000;
    let days = ms / DAY;
    let (n, key) = match days {
        0 => return i18n::t("mapsets-changed-today"),
        1 => return i18n::t("mapsets-changed-yesterday"),
        2..=13 => (days, "mapsets-changed-days"),
        14..=59 => (days / 7, "mapsets-changed-weeks"),
        60..=729 => (days / 30, "mapsets-changed-months"),
        _ => (days / 365, "mapsets-changed-years"),
    };
    i18n::tf(key, &[("count", n.into())])
}

/// A path without the Windows verbatim prefix.
fn plain(path: &Path) -> String {
    let path = path.to_string_lossy();
    #[cfg(feature = "film-capture")]
    if crate::film_mode::on() {
        return crate::film_mode::shown(&path);
    }
    if let Some(rest) = path.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = path.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        path.into_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_ages_read_naturally() {
        assert_eq!(thousands(7), "7");
        assert_eq!(thousands(1234), "1,234");
        assert_eq!(thousands(1_234_567), "1,234,567");
        const DAY: u64 = 24 * 60 * 60 * 1000;
        assert_eq!(ago(DAY / 2), "changed today");
        assert_eq!(ago(DAY), "changed yesterday");
        assert_eq!(ago(5 * DAY), "changed 5 days ago");
        assert_eq!(ago(21 * DAY), "changed 3 weeks ago");
        assert_eq!(ago(400 * DAY), "changed 13 months ago");
        assert_eq!(ago(800 * DAY), "changed 2 years ago");
    }
}
