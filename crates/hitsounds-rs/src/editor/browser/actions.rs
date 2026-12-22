//! The action bar for a selected sample or kit, and putting files into a library folder
//! (D-99, D-124).

use super::{Browser, Row, rows::display_name, search_id};
use crate::{app::Intent, i18n, shortcuts, theme as t, views::Emit, widgets, worker::Job};
use eframe::egui::{self, Ui};
use egui_phosphor::regular as icons;
use hs_core::Channel;
use hs_session::library_folders::Entry;
use std::path::{Path, PathBuf};

impl Browser {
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

    pub(super) fn selected_folder(&self) -> Option<PathBuf> {
        let selected = self.selected.as_ref()?;
        matches!(
            self.find_from(selected.root.as_deref(), &selected.path),
            Some((_, Entry::Folder(_)))
        )
        .then(|| selected.path.clone())
    }

    pub(super) fn actions(
        &mut self,
        ui: &mut Ui,
        channel: Option<&Channel>,
        ready: bool,
        emit: Emit<'_>,
    ) {
        let Some(selected) = self.selected.clone() else {
            widgets::help(ui, &shortcuts::t("browser-help"));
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
                    let summary = crate::editor::channel_rack::kit_summary(kit);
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
            None => widgets::help(ui, &shortcuts::t("browser-help")),
        }
    }
}

/// Where Ctrl+V pastes once a row is picked (D-124): into a folder, beside a sample.
pub(super) fn paste_folder(row: Row, path: &Path) -> Option<PathBuf> {
    match row {
        Row::Folder { .. } => Some(path.to_path_buf()),
        _ => path.parent().map(Path::to_path_buf),
    }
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
pub(super) fn add_files(emit: Emit<'_>, folder: &Path, files: Vec<PathBuf>) {
    emit(Intent::Job(Job::AddToLibrary {
        folder: folder.to_path_buf(),
        files,
    }));
}

pub(super) fn use_sample(emit: Emit<'_>, path: &Path, channel: Option<&Channel>) {
    emit(Intent::Job(Job::UseSample {
        channel: channel.map(|c| c.id),
        path: Some(path.to_owned()),
    }));
}

/// The absolute folder of a kit listed relative to its library root.
pub(in crate::editor) fn kit_path(root: &Path, relative: &str) -> PathBuf {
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

pub(super) fn use_kit(emit: Emit<'_>, path: &Path, channel: Option<&Channel>) {
    emit(Intent::Job(Job::UseKit {
        channel: channel.map(|c| c.id),
        path: Some(path.to_owned()),
    }));
}
