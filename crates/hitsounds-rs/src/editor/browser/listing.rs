//! Which rows the Browser has: the folder tree, Recent, Favourites, and a search's results
//! (D-197, D-198).

use super::{
    Browser, Head, Note, Reveal, Row, Section,
    keyboard::{entry_row, row_section},
    rows::display_name,
};
use hs_session::{
    keysounds::KitFolder,
    library_folders::{Entry, Libraries, LibraryFolder, fold, natural_order},
    settings::MAX_LIBRARY_RECENT,
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

/// Recent shows this many until *Show all* (D-198).
pub(super) const RECENT_SHOWN: usize = 8;

/// A search's results, kept so a longer query only filters them (D-197).
pub(super) struct Found {
    terms: Vec<String>,
    scope: Option<PathBuf>,
    listing: Arc<Libraries>,
    kits: Vec<(u16, u32)>,
    files: Vec<(u16, u32)>,
}

impl Browser {
    pub(super) fn listing(&self, root: u16) -> Option<&LibraryFolder> {
        self.listing.as_ref()?.get(usize::from(root)).map(|l| &**l)
    }

    pub(super) fn replace_listing(&mut self, next: Option<Arc<Libraries>>) {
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
    pub(super) fn find_from(&self, root: Option<&Path>, path: &Path) -> Option<(u16, Entry)> {
        let own = root.and_then(|root| {
            let listing = self.listing.as_ref()?;
            let r = listing.iter().position(|l| l.root == root)?;
            Some((r as u16, listing[r].find(path)?))
        });
        own.or_else(|| self.find(path))
    }

    /// The library folder and entry `path` names, the first library folder holding it
    /// winning when they nest.
    pub(super) fn find(&self, path: &Path) -> Option<(u16, Entry)> {
        self.listing
            .as_ref()?
            .iter()
            .enumerate()
            .find_map(|(r, listing)| Some((r as u16, listing.find(path)?)))
    }

    pub(super) fn kit(&self, root: u16, folder: u32) -> Option<&KitFolder> {
        let k = *self.kits.get(&(root, folder))?;
        self.listing(root)?.kits.get(k)
    }

    pub(super) fn rebuild(&mut self) {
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
            while folder != hs_session::library_folders::NONE {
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

    pub(super) fn row_entry(&self, row: Row) -> Option<(u16, Entry)> {
        match row {
            Row::Folder { root, folder, .. } => Some((root, Entry::Folder(folder))),
            Row::Sample { root, file, .. } => Some((root, Entry::File(file))),
            _ => None,
        }
    }

    pub(super) fn row_path(&self, row: Row) -> Option<PathBuf> {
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
}

/// Whether `term`, which has a `/` in it, appears in `path/name` across the slash
/// between them (D-197), without building the joined string.
pub(super) fn spans(path: &str, name: &str, term: &str) -> bool {
    if path.is_empty() {
        return name.contains(term);
    }
    term.match_indices('/').any(|(at, _)| {
        let (head, tail) = (&term[..at], &term[at + 1..]);
        path.ends_with(head) && name.starts_with(tail)
    })
}

pub(super) fn same_listing(a: Option<&Arc<Libraries>>, b: Option<&Arc<Libraries>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}
