//! Moving through the rows with the keyboard, and selecting and opening them (D-198).

use super::{
    Browser, Reveal, Row, Section, Selected,
    actions::{paste_folder, use_kit, use_sample},
    rows::ROW,
};
use crate::{app::Intent, views::Emit, worker::Job};
use eframe::egui::{Key, Modifiers, Ui};
use hs_core::Channel;
use hs_session::library_folders::Entry;
use std::path::PathBuf;

impl Browser {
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
    pub(super) fn select_row(&mut self, index: usize) -> Option<PathBuf> {
        let row = *self.rows.get(index)?;
        let selected = self.selection(row)?;
        let path = selected.path.clone();
        self.folder = paste_folder(row, &path);
        self.selected = Some(selected);
        self.selected_row = Some(index);
        Some(path)
    }

    /// Opens or closes a folder, or with Alt everything inside it too (D-198).
    pub(super) fn toggle(&mut self, section: Section, root: u16, folder: u32, subtree: bool) {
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
    pub(super) fn keyboard(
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
    pub(super) fn activate(
        &mut self,
        index: usize,
        focus: bool,
        channel: Option<&Channel>,
        emit: Emit<'_>,
    ) {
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

    pub(super) fn step(&mut self, direction: i32, focus: bool, emit: Emit<'_>) {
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
}

pub(super) fn entry_row(root: u16, entry: Entry, depth: u16, section: Section, found: bool) -> Row {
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
pub(super) fn expandable(row: Row) -> bool {
    matches!(row, Row::Folder { found: false, section, .. } if section != Section::Recent)
}

/// The scroll offset that brings row `index` just into a view `height` tall, scrolled
/// to `offset`, or `None` when it is in view already.
pub(super) fn near_offset(index: usize, offset: f32, height: f32) -> Option<f32> {
    let top = index as f32 * ROW;
    if top < offset {
        Some(top)
    } else if top + ROW > offset + height {
        Some((top + ROW - height).max(0.0))
    } else {
        None
    }
}

pub(super) fn row_section(row: Row) -> Option<Section> {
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
