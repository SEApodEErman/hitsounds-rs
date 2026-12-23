//! Keysound kits and SoundFont renders on disk (D-99, D-100): spotting kits in the
//! library, scanning one into a [`Kit`], copying the keys notes use into the project,
//! and rendering SoundFont notes into a cache.
//!
//! The library is never written to. A copy or render is made the first time a note
//! needs it and kept: its file name is its identity (D-106), so a file that exists is
//! never made again.

use crate::library_folders::{LibraryFolder, is_audio, natural_key};
pub use hs_audio::soundfont::{Font, PresetInfo};
use hs_core::instrument::{
    InstrumentSource, Kit, KitVariant, MiddleC, NoteKey, SoundFontPreset, VariantRule,
    length_bucket,
};
use hs_core::kit::{self, Duplicate, KeyName};
use hs_core::paths::{NetworkTrust, plain_name, untrusted_message};
use hs_core::{ChannelId, Project};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// A kit folder in the library, for the Browser (D-99).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct KitFolder {
    /// Relative to the library root, `/`-separated; empty for the root itself.
    pub path: String,
    /// Its folder's index in the listing (D-197).
    pub folder: u32,
    pub keys: usize,
    /// Length variants (subfolders); 1 for a kit without them.
    pub variants: usize,
    /// *88 keys · A1–C9*, in the files' own naming, plus *· 2 lengths* with variants.
    /// English, for logs and tests; the interface words it from the fields (D-153).
    pub summary: String,
    /// The lowest and highest key as the files name them, such as `A1` and `C9`, when
    /// the kit has more than one key.
    pub range: Option<(String, String)>,
    /// The one subfolder a kit keeps its files in (`Piano/Half`). The Browser lists it
    /// as one row, *Piano › Half*, instead of two identical kits (D-114).
    pub inner: Option<String>,
}

fn stem(file: &str) -> &str {
    let name = file.rsplit('/').next().unwrap_or(file);
    name.rsplit_once('.').map_or(name, |(s, _)| s)
}

/// The stem of a library file as a scan stores it ([`stored_names`]), so the Browser
/// and [`scan_kit`] read the same key from a name.
fn stored_stem(file: &str) -> Cow<'_, str> {
    match plain_name(file) {
        Cow::Borrowed(name) => Cow::Borrowed(stem(name)),
        Cow::Owned(name) => Cow::Owned(stem(&name).to_owned()),
    }
}

fn parent(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(p, _)| p)
}

/// The name a key had in its file: `C#5` for pitch `12 × 5 + 1`.
fn written_name(name: KeyName) -> String {
    match name {
        KeyName::Midi(k) => k.to_string(),
        KeyName::Note(p) => {
            const NAMES: [&str; 12] = [
                "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
            ];
            format!("{}{}", NAMES[p.rem_euclid(12) as usize], p.div_euclid(12))
        }
    }
}

fn key_range(keys: &BTreeSet<KeyName>) -> Option<(String, String)> {
    match (keys.first(), keys.last()) {
        (Some(&low), Some(&high)) if keys.len() > 1 => {
            Some((written_name(low), written_name(high)))
        }
        _ => None,
    }
}

fn summary(keys: &BTreeSet<KeyName>) -> String {
    match (keys.first(), keys.last()) {
        (Some(&low), Some(&high)) if keys.len() > 1 => {
            format!(
                "{} keys · {}–{}",
                keys.len(),
                written_name(low),
                written_name(high)
            )
        }
        _ => format!("{} keys", keys.len()),
    }
}

/// The kits in a library listing: folders whose files are named by note, and folders
/// with no audio of their own whose kit subfolders are variants of one kit. Those
/// subfolders are listed as well, so two different instruments that happen to share
/// their keys and a parent folder can still be used one at a time (D-106).
pub fn kit_folders(listing: &LibraryFolder) -> Vec<KitFolder> {
    // D-197: each folder's own names come straight from the table. Folders with no
    // audio of their own aren't keys here, so one with none under it is ignored (D-114).
    let relative: Vec<String> = (0..listing.folders.len() as u32)
        .map(|f| {
            if listing.folders[f as usize].total == 0 {
                String::new()
            } else {
                listing.folder_relative(f)
            }
        })
        .collect();
    let index: HashMap<&str, u32> = relative
        .iter()
        .enumerate()
        .filter(|(f, _)| listing.folders[*f].total > 0 || *f == 0)
        .map(|(f, path)| (path.as_str(), f as u32))
        .collect();
    let mut by_dir: BTreeMap<&str, Vec<Cow<'_, str>>> = BTreeMap::new();
    for (f, folder) in listing.folders.iter().enumerate() {
        if folder.file_count == 0 {
            continue;
        }
        let stems = by_dir.entry(relative[f].as_str()).or_default();
        for file in listing.own_files(f as u32) {
            stems.push(stored_stem(listing.file_name(file)));
        }
    }
    let keys_of = |stems: &[Cow<'_, str>]| -> BTreeSet<KeyName> {
        stems
            .iter()
            .filter_map(|s| kit::parse_key_name(s))
            .collect()
    };
    let kits: BTreeMap<&str, BTreeSet<KeyName>> = by_dir
        .iter()
        .filter(|(_, stems)| kit::is_kit(stems.iter().map(AsRef::as_ref)))
        .map(|(dir, stems)| (*dir, keys_of(stems)))
        .collect();
    let mut parents: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for dir in kits.keys().filter(|d| !d.is_empty()) {
        parents.entry(parent(dir)).or_default().push(dir);
    }
    // Every folder that holds audio somewhere below it, by its parent.
    let mut subdirs: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for dir in by_dir.keys() {
        let mut d: &str = dir;
        while !d.is_empty() {
            subdirs.entry(parent(d)).or_default().insert(d);
            d = parent(d);
        }
    }
    let mut out = Vec::new();
    // Kits listed through their parent instead (D-114).
    let mut inner: BTreeSet<&str> = BTreeSet::new();
    for (dir, children) in &parents {
        let sets: Vec<BTreeSet<KeyName>> = children.iter().map(|c| kits[c].clone()).collect();
        // Only kits below it: a folder with other folders too is a category, not a kit.
        let only_kits = subdirs.get(dir).is_some_and(|s| s.len() == children.len());
        if !by_dir.contains_key(dir) && only_kits && kit::are_variants(&sets) {
            let all: BTreeSet<KeyName> = sets.into_iter().flatten().collect();
            let mut text = summary(&all);
            if children.len() > 1 {
                text.push_str(&format!(" · {} lengths", children.len()));
            }
            let only = match children.as_slice() {
                [child] => {
                    inner.insert(child);
                    Some(child.rsplit('/').next().unwrap_or(child).to_owned())
                }
                _ => None,
            };
            out.push(KitFolder {
                path: (*dir).to_owned(),
                folder: index.get(dir).copied().unwrap_or(0),
                keys: all.len(),
                variants: children.len(),
                summary: text,
                range: key_range(&all),
                inner: only,
            });
        }
    }
    for (dir, keys) in kits.iter().filter(|(dir, _)| !inner.contains(*dir)) {
        out.push(KitFolder {
            path: (*dir).to_owned(),
            folder: index.get(dir).copied().unwrap_or(0),
            keys: keys.len(),
            variants: 1,
            summary: summary(keys),
            range: key_range(keys),
            inner: None,
        });
    }
    out.sort_by_cached_key(|k| natural_key(&k.path));
    out
}

/// A kit read from disk, ready to become a channel's source.
#[derive(Debug, Clone)]
pub struct KitScan {
    pub kit: Kit,
    /// Keys two files claimed; the first in natural order won (D-99).
    pub duplicates: Vec<Duplicate>,
    /// The convention came from neither a full piano nor the user, so it was chosen to
    /// centre the kit on middle C (D-112) and may be worth checking.
    pub needs_middle_c: bool,
}

/// The names a kit keeps for what is in a folder, each with its name on disk (D-211).
///
/// A project's names follow Windows rules on every OS (D-126, D-165), and one that holds
/// any other name is refused when it opens. macOS and Linux allow names such as
/// `C4?.wav` or `aux`, so those are kept under a plain name; [`LibraryFile::find`]
/// goes back from it to the file. Where two would share a name, the one that is plain
/// already has it.
fn stored_names(mut on_disk: Vec<String>) -> Vec<(String, String)> {
    // Sort first so collisions between two non-plain names are deterministic and pick
    // the same lexicographically first entry that `on_disk` resolves back to (D-211).
    on_disk.sort();
    // Track taken names ignoring ASCII case so renamed entries can't collide with a
    // sibling on case-insensitive disks (Windows, default macOS APFS, D-165).
    let mut taken: HashSet<String> = on_disk
        .iter()
        .filter(|name| matches!(plain_name(name), Cow::Borrowed(_)))
        .map(|name| name.to_ascii_lowercase())
        .collect();
    let mut names: Vec<(String, String)> = on_disk
        .into_iter()
        .filter_map(|disk| {
            let stored = match plain_name(&disk) {
                Cow::Borrowed(_) => disk.clone(),
                Cow::Owned(plain) => taken.insert(plain.to_ascii_lowercase()).then_some(plain)?,
            };
            Some((stored, disk))
        })
        .collect();
    names.sort_by_cached_key(|(stored, _)| natural_key(stored));
    names
}

/// Audio files directly in `dir`, as `(stored name, duration ms)` in natural order.
fn audio_files(dir: &Path) -> Result<Vec<(String, u32)>, String> {
    let names: Vec<String> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()) && is_audio(&e.path()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    Ok(stored_names(names)
        .into_iter()
        .map(|(stored, disk)| {
            let ms = hs_audio::duration_ms(&dir.join(disk)).unwrap_or(0);
            (stored, ms)
        })
        .collect())
}

/// Folders directly in `dir`, as `(stored name, name on disk)` in natural order.
fn subfolders(dir: &Path) -> Vec<(String, String)> {
    let dirs: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    stored_names(dirs)
}

fn has_audio_recursive(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.filter_map(Result::ok) {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_file() && is_audio(&path) {
            return true;
        }
        if kind.is_dir() && has_audio_recursive(&path) {
            return true;
        }
    }
    false
}

/// Reads a kit folder (D-99): its own files are one kit, or its subfolders are the
/// length variants of one. `remembered` is the user's earlier middle-C answer for it.
pub fn scan_kit(dir: &Path, remembered: Option<MiddleC>) -> Result<KitScan, String> {
    let stems = |files: &[(String, u32)]| -> Vec<String> {
        files.iter().map(|(f, _)| stem(f).to_owned()).collect()
    };
    let own = audio_files(dir)?;
    let mut parts: Vec<(String, Vec<(String, u32)>)> = Vec::new();
    if kit::is_kit(stems(&own).iter().map(String::as_str)) {
        parts.push((String::new(), own));
    } else {
        let subs = subfolders(dir);
        let mut audio_subs = 0usize;
        let mut candidates = Vec::new();
        for (sub, disk) in subs {
            let sub_path = dir.join(disk);
            let files = audio_files(&sub_path).unwrap_or_default();
            if !files.is_empty() || has_audio_recursive(&sub_path) {
                audio_subs += 1;
            }
            if kit::is_kit(stems(&files).iter().map(String::as_str)) {
                candidates.push((sub, files));
            }
        }
        let sets: Vec<BTreeSet<KeyName>> = candidates
            .iter()
            .map(|(_, files)| {
                stems(files)
                    .iter()
                    .filter_map(|s| kit::parse_key_name(s))
                    .collect()
            })
            .collect();
        // As in the Browser (D-106): only kits below it (ignoring non-audio folders), and none of its own audio.
        if !own.is_empty()
            || candidates.is_empty()
            || candidates.len() != audio_subs
            || !kit::are_variants(&sets)
        {
            return Err(format!(
                "{} isn't a keysound kit: name at least 8 of its files by note (C#4, Piano_C4 or 60).",
                dir.display()
            ));
        }
        parts = candidates;
    }
    let names: Vec<KeyName> = parts
        .iter()
        .flat_map(|(_, files)| {
            files
                .iter()
                .filter_map(|(f, _)| kit::parse_key_name(stem(f)))
        })
        .collect();
    let numbered = kit::midi_numbered(&names);
    let guessed = kit::guess_middle_c(&names);
    let middle_c = if numbered {
        None
    } else {
        // D-112: a kit with no full piano to go by centres on middle C.
        Some(
            remembered
                .or(guessed)
                .or_else(|| kit::centre_middle_c(&names))
                .unwrap_or(MiddleC::C4),
        )
    };
    let mut duplicates = Vec::new();
    let variants: Vec<KitVariant> = parts
        .iter()
        .map(|(name, files)| {
            let (variant, dups) = kit::build_variant(name, files, middle_c);
            duplicates.extend(dups);
            variant
        })
        .collect();
    let name = dir.file_name().map_or_else(
        || "Kit".to_owned(),
        |n| plain_name(&n.to_string_lossy()).into_owned(),
    );
    Ok(KitScan {
        kit: Kit {
            library_path: dir.to_path_buf(),
            name,
            middle_c,
            variants,
            variant_rule: VariantRule::ByLength,
            cut_at_note_end: true,
        },
        duplicates,
        needs_middle_c: !numbered && remembered.is_none() && guessed.is_none(),
    })
}

/// The library files a kit's Browser preview plays, in order: a rising C major
/// arpeggio from the kit's C nearest middle C (D-114), from its shortest variant. Keys
/// the kit lacks are left out; a kit with none of them plays its key nearest 60.
pub fn preview_files(kit: &Kit) -> Vec<PathBuf> {
    let Some(variant) = kit.variants.iter().min_by_key(|v| v.length_ms) else {
        return Vec::new();
    };
    let keys: Vec<u8> = variant.keys.keys().copied().collect();
    let nearest = |only_c: bool| {
        keys.iter()
            .copied()
            .filter(|k| !only_c || k % 12 == 0)
            .min_by_key(|&k| (k.abs_diff(60), k))
    };
    let root = nearest(true).or_else(|| nearest(false));
    let Some(root) = root else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = [0, 4, 7, 12]
        .into_iter()
        .filter_map(|step| variant.keys.get(&root.checked_add(step)?))
        .filter_map(|name| LibraryFile::of(kit, variant, name).find())
        .collect();
    if files.is_empty() {
        files.extend(LibraryFile::of(kit, variant, &variant.keys[&root]).find());
    }
    files
}

/// A name for a kit's copies that no other kit in the project uses (D-106), and that the
/// project can be opened again with (D-211).
pub fn unique_kit_name(project: &Project, base: &str, library_path: &Path) -> String {
    let base = base.trim_end_matches(['.', ' ']).trim();
    let base = if base.is_empty() {
        "Kit".to_owned()
    } else {
        plain_name(base).into_owned()
    };
    // D-165: Windows ignores case here, other OSes don't.
    let path_key = hs_core::paths::host_key;
    let target_key = path_key(library_path);
    let taken = |name: &str| {
        project.channels.iter().any(|c| match &c.instrument {
            Some(InstrumentSource::Kit(k)) => {
                k.name.eq_ignore_ascii_case(name) && path_key(&k.library_path) != target_key
            }
            _ => false,
        })
    };
    (1..)
        .map(|n| {
            if n == 1 {
                base.clone()
            } else {
                format!("{base} ({n})")
            }
        })
        .find(|n| !taken(n))
        .expect("an unused name")
}

/// A SoundFont preset as a channel source: hashes the file and checks the preset.
pub fn soundfont_source(
    path: &Path,
    bank: u16,
    preset: u8,
) -> Result<(SoundFontPreset, Vec<PresetInfo>), String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let font = Font::read(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    let presets = font.presets();
    if !font.has_preset(bank, preset) {
        return Err(format!("{} has no preset {bank}:{preset}.", path.display()));
    }
    let sha256 = crate::separation::sha256_bytes(&bytes);
    Ok((
        SoundFontPreset {
            path: path.to_path_buf(),
            sha256,
            bank,
            preset,
            render_velocity: 127,
        },
        presets,
    ))
}

/// What the project's instrument channels still lack on disk.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InstrumentStatus {
    /// Notes on keys their source has no sample for (D-99): they make no sound.
    pub missing_keys: BTreeMap<ChannelId, Vec<NoteKey>>,
    /// Notes whose kit key isn't copied yet and whose kit folder can't be read.
    pub unavailable: BTreeMap<ChannelId, Vec<NoteKey>>,
    /// Files that failed to copy or render, with the reason.
    pub errors: Vec<String>,
}

impl InstrumentStatus {
    pub fn warnings(&self, project: &Project) -> Vec<crate::Notice> {
        let name = |id: &ChannelId| {
            project
                .channel(*id)
                .map_or_else(|| format!("Channel {id}"), |c| c.name.clone())
        };
        let mut out = Vec::new();
        for (id, notes) in &self.unavailable {
            out.push(crate::Notice::UnavailableKeys {
                channel: name(id),
                count: notes.len(),
            });
        }
        out.extend(self.errors.iter().cloned().map(crate::Notice::Other));
        out
    }
}

/// Copies and renders what instrument notes need, remembering what it already saw.
#[derive(Default)]
pub struct Keysounds {
    /// Project-relative files known to exist.
    present: HashSet<PathBuf>,
    /// Loaded SoundFonts by path, with the hash they had.
    fonts: HashMap<PathBuf, Result<(String, Font), String>>,
    /// The servers kit folders and SoundFonts may be on (D-127).
    trust: NetworkTrust,
}

impl Keysounds {
    /// Forgets what it saw on disk, so the next [`Keysounds::prepare`] checks again.
    pub fn forget(&mut self) {
        self.present.clear();
        self.fonts.clear();
    }

    /// Drops failed SoundFont loads so transient errors retry on the next prepare.
    pub fn forget_failures(&mut self) {
        self.fonts.retain(|_, loaded| loaded.is_ok());
    }

    /// The servers kit folders and SoundFonts may be on (D-127). A change forgets
    /// failed SoundFont loads, so a newly trusted one loads on the next prepare.
    pub fn set_trust(&mut self, trust: NetworkTrust) {
        if self.trust != trust {
            self.trust = trust;
            self.forget_failures();
        }
    }

    /// Makes sure every note of every instrument channel has its file in the project:
    /// copies kit keys from the library and renders SoundFont notes (D-99, D-100).
    pub fn prepare(&mut self, root: &Path, project: &Project) -> InstrumentStatus {
        let mut status = InstrumentStatus::default();
        // What each distinct file needs, so a dense part costs one check per file,
        // keeping every channel that relies on that file for unavailable reporting.
        let mut needed: BTreeMap<PathBuf, (Vec<ChannelId>, Need)> = BTreeMap::new();
        let mut untrusted_reported: BTreeSet<PathBuf> = BTreeSet::new();
        for channel in project.channels.iter().filter(|c| c.is_instrument()) {
            let Some(source) = &channel.instrument else {
                continue;
            };
            for note in &channel.notes {
                if !source.has_key(note.key) {
                    status
                        .missing_keys
                        .entry(channel.id)
                        .or_default()
                        .push(note.id());
                    continue;
                }
                let Some(file) = source.note_file(note) else {
                    status
                        .missing_keys
                        .entry(channel.id)
                        .or_default()
                        .push(note.id());
                    continue;
                };
                let need = match source {
                    InstrumentSource::Kit(kit) => {
                        let Some(variant) = kit.variant_for(note.length) else {
                            continue;
                        };
                        let Some(name) = variant.keys.get(&note.key) else {
                            status
                                .missing_keys
                                .entry(channel.id)
                                .or_default()
                                .push(note.id());
                            continue;
                        };
                        kit_need(kit, variant, name, note.length)
                    }
                    InstrumentSource::SoundFont(sf) => Need::Render {
                        font: sf.clone(),
                        key: note.key,
                        length: u32::try_from(length_bucket(note.length)).unwrap_or(4000),
                    },
                };
                if !self.present.contains(&file) && !root.join(&file).is_file() {
                    // D-127: only report an untrusted kit folder when a note actually
                    // needs a file from it that isn't already copied inside the project.
                    if let InstrumentSource::Kit(kit) = source
                        && !self.trust.allows(&kit.library_path)
                        && need.kit_file(root, &self.trust).is_none()
                        && untrusted_reported.insert(kit.library_path.clone())
                    {
                        status.errors.push(untrusted_message(&kit.library_path));
                    }
                    let entry = needed.entry(file).or_insert_with(|| (Vec::new(), need));
                    if !entry.0.contains(&channel.id) {
                        entry.0.push(channel.id);
                    }
                } else {
                    self.present.insert(file);
                }
            }
        }
        for (file, (channels, need)) in needed {
            // D-126: a project that loaded is already checked; this keeps any other
            // way in from writing outside the project folder.
            if !hs_core::paths::is_inside(&file) {
                status.errors.push(format!(
                    "{}: not a file inside the project folder",
                    file.display()
                ));
                continue;
            }
            let target = root.join(&file);
            let result = match need {
                Need::Copy(_) | Need::Cut { .. } => {
                    let Some(from) = need.kit_file(root, &self.trust) else {
                        for channel in channels {
                            let notes = project.channel(channel).map(|c| {
                                c.notes
                                    .iter()
                                    .filter(|n| {
                                        c.instrument.as_ref().and_then(|s| s.note_file(n)).as_ref()
                                            == Some(&file)
                                    })
                                    .map(|n| n.id())
                                    .collect::<Vec<_>>()
                            });
                            status
                                .unavailable
                                .entry(channel)
                                .or_default()
                                .extend(notes.unwrap_or_default());
                        }
                        continue;
                    };
                    make_kit_file(&need, &from, &target)
                }
                Need::Render { font, key, length } => self.render(&font, key, length, &target),
            };
            match result {
                Ok(()) => {
                    self.present.insert(file);
                }
                Err(e) => status.errors.push(e),
            }
        }
        status
    }

    /// The project-relative file one key plays at `length` ms, copied or rendered now if
    /// needed: for an audition from the piano roll's keyboard, which has no note yet.
    pub fn file_for(
        &mut self,
        root: &Path,
        source: &InstrumentSource,
        key: u8,
        length: hs_core::Ms,
    ) -> Result<PathBuf, String> {
        let note = hs_core::Note {
            time: 0,
            key,
            length,
            volume: 1.0,
        };
        let file = source
            .note_file(&note)
            .filter(|_| source.has_key(key))
            .ok_or("This key has no sample in the kit.")?;
        if !hs_core::paths::is_inside(&file) {
            return Err(format!(
                "{}: not a file inside the project folder",
                file.display()
            ));
        }
        let target = root.join(&file);
        if !self.present.contains(&file) && !target.is_file() {
            match source {
                InstrumentSource::Kit(kit) => {
                    let variant = kit.variant_for(length).ok_or("The kit has no variants.")?;
                    let name = variant
                        .keys
                        .get(&key)
                        .ok_or("This key has no sample in the kit.")?;
                    let need = kit_need(kit, variant, name, length);
                    let from = need
                        .kit_file(root, &self.trust)
                        .ok_or("The kit folder no longer has this key. Choose the kit again.")?;
                    make_kit_file(&need, &from, &target)?;
                }
                InstrumentSource::SoundFont(sf) => {
                    let bucket = u32::try_from(length_bucket(length)).unwrap_or(4000);
                    self.render(sf, key, bucket, &target)?;
                }
            }
        }
        self.present.insert(file.clone());
        Ok(file)
    }

    fn font(&mut self, preset: &SoundFontPreset) -> Result<Font, String> {
        if !self.trust.allows(&preset.path) {
            return Err(untrusted_message(&preset.path));
        }
        let entry = self.fonts.entry(preset.path.clone()).or_insert_with(|| {
            let bytes = std::fs::read(&preset.path)
                .map_err(|e| format!("{}: {e}", preset.path.display()))?;
            let font = Font::read(&bytes).map_err(|e| format!("{}: {e}", preset.path.display()))?;
            Ok((crate::separation::sha256_bytes(&bytes), font))
        });
        match entry {
            Ok((sha, font)) if *sha == preset.sha256 => Ok(font.clone()),
            Ok(_) => Err(format!(
                "{} changed since its preset was chosen. Choose the preset again to render new notes.",
                preset.path.display()
            )),
            Err(e) => Err(e.clone()),
        }
    }

    fn render(
        &mut self,
        preset: &SoundFontPreset,
        key: u8,
        length: u32,
        target: &Path,
    ) -> Result<(), String> {
        let font = self.font(preset)?;
        let audio = font
            .render(
                preset.bank,
                preset.preset,
                key,
                preset.render_velocity,
                length,
            )
            .map_err(|e| e.to_string())?;
        write_new(target, &hs_export::wav::encode_float32(&audio))
    }
}

/// A key file in a kit's library folder, by the names the project stores.
struct LibraryFile {
    kit: PathBuf,
    /// The variant's subfolder; empty for a kit without variants.
    variant: String,
    file: String,
}

impl LibraryFile {
    fn of(kit: &Kit, variant: &KitVariant, file: &str) -> Self {
        Self {
            kit: kit.library_path.clone(),
            variant: variant.name.clone(),
            file: file.to_owned(),
        }
    }

    /// The file, if the library still has it. Its name on disk is the stored one unless
    /// that had to be made plain ([`stored_names`]).
    fn find(&self) -> Option<PathBuf> {
        let dir = if self.variant.is_empty() {
            self.kit.clone()
        } else {
            on_disk(&self.kit, &self.variant, Path::is_dir)?
        };
        on_disk(&dir, &self.file, Path::is_file)
    }
}

/// What `stored` names in `dir`: the entry of that name, else the first one whose plain
/// name it is (D-211). `wanted` picks files or folders.
fn on_disk(dir: &Path, stored: &str, wanted: fn(&Path) -> bool) -> Option<PathBuf> {
    let exact = dir.join(stored);
    if wanted(&exact) {
        return Some(exact);
    }
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter(|e| plain_name(&e.file_name().to_string_lossy()) == stored)
        .map(|e| e.path())
        .filter(|p| wanted(p))
        .min()
}

enum Need {
    /// A kit key copied as it is, from the library.
    Copy(LibraryFile),
    /// A kit key cut at a note's end (D-107): from the library, or from the project's
    /// uncut copy (`copy`, project-relative) when the library is gone.
    Cut {
        from: LibraryFile,
        copy: PathBuf,
        length: u32,
    },
    Render {
        font: SoundFontPreset,
        key: u8,
        length: u32,
    },
}

impl Need {
    /// Where a kit key can be read from now, if anywhere. A library file on an
    /// untrusted server is never looked at (D-127).
    fn kit_file(&self, root: &Path, trust: &NetworkTrust) -> Option<PathBuf> {
        let library = |from: &LibraryFile| trust.allows(&from.kit).then(|| from.find())?;
        match self {
            Self::Copy(from) => library(from),
            Self::Cut { from, copy, .. } => library(from)
                .or_else(|| Some(root.join(copy)).filter(|p| trust.allows(p) && p.is_file())),
            Self::Render { .. } => None,
        }
    }
}

/// What a kit note needs on disk: its key copied, or cut at the note's end (D-107).
fn kit_need(kit: &Kit, variant: &KitVariant, name: &str, length: hs_core::Ms) -> Need {
    let from = LibraryFile::of(kit, variant, name);
    match kit.cut_for(variant, length) {
        Some(cut) => Need::Cut {
            from,
            copy: kit.copy_path(variant, name),
            length: u32::try_from(cut).unwrap_or(4000),
        },
        None => Need::Copy(from),
    }
}

/// Copies a kit key, or writes its cut, from `from` to `to`. Either way the key loses
/// its leading and trailing silence first (D-180), so a cut keeps the sound's own length
/// from where it starts.
fn make_kit_file(need: &Need, from: &Path, to: &Path) -> Result<(), String> {
    match need {
        Need::Cut { length, .. } => {
            let audio = hs_audio::decode_file(from).map_err(|e| e.to_string())?;
            let audio = audio.without_silence().unwrap_or(audio);
            let fade = u32::try_from(hs_core::instrument::CUT_FADE_MS).unwrap_or(60);
            write_new(
                to,
                &hs_export::wav::encode_float32(&audio.cut(*length, fade)),
            )
        }
        _ => {
            // A key that can't be read is copied as it is, and reported where it plays.
            let Ok(audio) = hs_audio::decode_file(from) else {
                return copy(from, to);
            };
            match crate::trim::trim(from, &audio, false)? {
                crate::trim::Loaded::Trimmed { bytes, .. } => write_new(to, &bytes),
                crate::trim::Loaded::Unchanged => copy(from, to),
            }
        }
    }
}

fn copy(from: &Path, to: &Path) -> Result<(), String> {
    let bytes = std::fs::read(from).map_err(|e| format!("{}: {e}", from.display()))?;
    write_new(to, &bytes)
}

/// Writes through a temporary file, so a half-written key never looks present.
fn write_new(to: &Path, bytes: &[u8]) -> Result<(), String> {
    let dir = to.parent().ok_or("no folder")?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut tmp =
        tempfile::NamedTempFile::new_in(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    std::io::Write::write_all(&mut tmp, bytes).map_err(|e| format!("{}: {e}", to.display()))?;
    tmp.as_file()
        .sync_all()
        .map_err(|e| format!("{}: {e}", to.display()))?;
    tmp.persist(to)
        .map_err(|e| format!("{}: {}", to.display(), e.error))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use hs_core::{Channel, Edit, Note};

    /// A short 16-bit mono WAV of `ms` milliseconds.
    fn wav(ms: u32) -> Vec<u8> {
        let frames = (44_100 * ms / 1000) as usize;
        let buf = hs_audio::AudioBuffer {
            sample_rate: 44_100,
            channels: 1,
            samples: vec![0.25; frames],
        };
        hs_export::wav::encode_pcm16(&buf)
    }

    fn write(dir: &Path, names: &[&str], ms: u32) {
        std::fs::create_dir_all(dir).unwrap();
        for name in names {
            std::fs::write(dir.join(name), wav(ms)).unwrap();
        }
    }

    fn octave(prefix: &str, octave: i32) -> Vec<String> {
        [
            "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
        ]
        .iter()
        .map(|n| format!("{prefix}{n}{octave}.wav"))
        .collect()
    }

    #[test]
    fn the_browser_lists_kits_and_variant_folders() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let names = octave("Piano_", 5);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        write(&root.join("Keys/Rhodes"), &names, 50);
        write(&root.join("Keys/Grand/short"), &names, 50);
        write(&root.join("Keys/Grand/long"), &names[..11], 50);
        write(&root.join("Drums"), &["kick.wav", "snare.wav"], 50);
        write(&root.join("Keys/Upright/Half"), &names, 50);
        write(
            &root.join("Meme"),
            &(1..=20)
                .map(|n| format!("{n}.wav"))
                .collect::<Vec<_>>()
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            10,
        );
        let listing = crate::library_folders::scan(root);
        let kits = kit_folders(&listing);
        let folder = |path: &str| match listing.find(&root.join(path)) {
            Some(crate::library_folders::Entry::Folder(f)) => f,
            other => panic!("{path}: {other:?}"),
        };
        let kit = |path: &str, keys, variants| KitFolder {
            path: path.into(),
            folder: folder(path),
            keys,
            variants,
            summary: format!("{keys} keys · C5–B5"),
            range: Some(("C5".into(), "B5".into())),
            inner: None,
        };
        assert_eq!(
            kits,
            vec![
                KitFolder {
                    summary: "12 keys · C5–B5 · 2 lengths".into(),
                    ..kit("Keys/Grand", 12, 2)
                },
                KitFolder {
                    path: "Keys/Grand/long".into(),
                    folder: folder("Keys/Grand/long"),
                    keys: 11,
                    variants: 1,
                    summary: "11 keys · C5–A#5".into(),
                    range: Some(("C5".into(), "A#5".into())),
                    inner: None,
                },
                kit("Keys/Grand/short", 12, 1),
                kit("Keys/Rhodes", 12, 1),
                // D-114: a kit kept in one subfolder is one row, not two.
                KitFolder {
                    inner: Some("Half".into()),
                    ..kit("Keys/Upright", 12, 1)
                },
            ]
        );
        // A folder holding two different kits side by side isn't one kit: Keys has
        // Rhodes and Upright, plus Grand, which has no files of its own.
        assert!(!kits.iter().any(|k| k.path == "Keys"));
    }

    #[test]
    fn a_kit_preview_plays_an_arpeggio_from_its_shortest_variant() {
        let dir = tempfile::tempdir().unwrap();
        let kit_dir = dir.path().join("Grand");
        let names = octave("", 5);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        write(&kit_dir.join("short"), &names, 300);
        write(&kit_dir.join("long"), &names, 2000);
        let scan = scan_kit(&kit_dir, Some(MiddleC::C5)).unwrap();
        let files: Vec<PathBuf> = preview_files(&scan.kit)
            .iter()
            .map(|f| f.strip_prefix(&kit_dir).unwrap().to_path_buf())
            .collect();
        // C5 is middle C; the kit has no C6, so the arpeggio stops at G.
        let expected: Vec<PathBuf> = ["C5.wav", "E5.wav", "G5.wav"]
            .iter()
            .map(|f| Path::new("short").join(f))
            .collect();
        assert_eq!(files, expected);
    }

    #[test]
    fn scanning_reads_variants_lengths_and_the_remembered_convention() {
        let dir = tempfile::tempdir().unwrap();
        let kit_dir = dir.path().join("Grand");
        let names = octave("", 5);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        write(&kit_dir.join("short"), &names, 300);
        write(&kit_dir.join("long"), &names, 2000);
        let scan = scan_kit(&kit_dir, None).unwrap();
        assert!(
            scan.needs_middle_c,
            "12 keys don't give the convention away"
        );
        // D-112: C5–B5 centres on middle C under C5.
        assert_eq!(scan.kit.middle_c, Some(MiddleC::C5));
        assert_eq!(scan.kit.name, "Grand");
        let lengths: Vec<(&str, u32)> = scan
            .kit
            .variants
            .iter()
            .map(|v| (v.name.as_str(), v.length_ms))
            .collect();
        assert_eq!(lengths, vec![("long", 2000), ("short", 300)]);
        assert_eq!(
            scan.kit.variants[0].keys[&60], "C5.wav",
            "C5 is MIDI 60 under C5"
        );

        let remembered = scan_kit(&kit_dir, Some(MiddleC::C4)).unwrap();
        assert!(!remembered.needs_middle_c);
        assert_eq!(remembered.kit.variants[0].keys[&72], "C5.wav");
        assert!(scan_kit(&dir.path().join("missing"), None).is_err());
        write(&dir.path().join("Drums"), &["kick.wav"], 10);
        assert!(
            scan_kit(&dir.path().join("Drums"), None)
                .unwrap_err()
                .contains("isn't a keysound kit")
        );
    }

    #[test]
    fn a_full_piano_gives_its_middle_c_away() {
        let dir = tempfile::tempdir().unwrap();
        let kit_dir = dir.path().join("FL Piano");
        // A1–C9, the FL Studio naming.
        let mut names = vec!["A1.wav".to_string(), "A#1.wav".into(), "B1.wav".into()];
        for o in 2..=8 {
            names.extend(octave("", o));
        }
        names.push("C9.wav".into());
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        write(&kit_dir, &names, 20);
        let scan = scan_kit(&kit_dir, None).unwrap();
        assert_eq!(scan.kit.middle_c, Some(MiddleC::C5));
        assert!(!scan.needs_middle_c);
        assert_eq!(scan.kit.variants[0].keys.len(), 88);
        assert_eq!(scan.kit.variants[0].keys[&21], "A1.wav");
        assert_eq!(scan.kit.variants[0].keys[&108], "C9.wav");
    }

    fn project_with(source: InstrumentSource, notes: &[Note]) -> Project {
        let mut p = Project::new("t", ".");
        let mut c = Channel::instrument(0, "Piano", Some(source));
        c.add_notes(notes.iter().copied());
        p.add_channel(c);
        p
    }

    #[test]
    fn only_the_keys_notes_use_are_copied_and_the_library_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let lib = dir.path().join("lib/Piano");
        let names = octave("", 4);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        write(&lib, &names, 50);
        let scan = scan_kit(&lib, Some(MiddleC::C4)).unwrap();
        let root = dir.path().join("proj");
        std::fs::create_dir_all(&root).unwrap();
        let note = |time, key| Note {
            time,
            key,
            length: 100,
            volume: 1.0,
        };
        let mut project = project_with(
            InstrumentSource::Kit(scan.kit.clone()),
            &[note(0, 60), note(500, 64), note(900, 60), note(900, 30)],
        );
        let mut keys = Keysounds::default();
        let status = keys.prepare(&root, &project);
        assert_eq!(
            status.missing_keys[&1],
            vec![(900, 30)],
            "the kit has no key 30"
        );
        assert!(
            status.unavailable.is_empty() && status.errors.is_empty(),
            "{status:?}"
        );
        let copied: Vec<_> = std::fs::read_dir(root.join("samples/kits/Piano"))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(copied.len(), 2, "C4 and E4 only");
        assert_eq!(
            std::fs::read(root.join("samples/kits/Piano/C4.wav")).unwrap(),
            wav(50)
        );

        // The library goes away: copied keys still play, a new key is flagged.
        std::fs::remove_dir_all(&lib).unwrap();
        project
            .apply(&Edit::AddNotes {
                channel: 1,
                notes: vec![note(1200, 67)],
            })
            .unwrap();
        let status = keys.prepare(&root, &project);
        assert_eq!(status.unavailable[&1], vec![(1200, 67)]);
        assert!(status.warnings(&project)[0].contains("Choose the kit again"));
    }

    #[test]
    fn kit_notes_are_cut_at_their_end_from_the_library_or_the_projects_copy() {
        let dir = tempfile::tempdir().unwrap();
        let lib = dir.path().join("lib/Piano");
        let names = octave("", 4);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        write(&lib, &names, 1000);
        let scan = scan_kit(&lib, Some(MiddleC::C4)).unwrap();
        assert!(scan.kit.cut_at_note_end, "on for a new kit (D-107)");
        let root = dir.path().join("proj");
        std::fs::create_dir_all(&root).unwrap();
        let note = |time, length| Note {
            time,
            key: 60,
            length,
            volume: 1.0,
        };
        // A short note is cut; one held past the sample's length plays it whole.
        let mut project = project_with(
            InstrumentSource::Kit(scan.kit.clone()),
            &[note(0, 200), note(500, 3000)],
        );
        let mut keys = Keysounds::default();
        let status = keys.prepare(&root, &project);
        assert!(
            status.errors.is_empty() && status.unavailable.is_empty(),
            "{status:?}"
        );
        let length = |file: &str| {
            hs_audio::decode_file(&root.join(file))
                .unwrap()
                .duration_ms()
                .round()
        };
        assert_eq!(
            length("samples/rendered/kits/Piano/C4-250ms.wav"),
            310.0,
            "250 ms and the fade"
        );
        assert_eq!(length("samples/kits/Piano/C4.wav"), 1000.0);

        // Without the library, a new length is cut from the project's own copy.
        std::fs::remove_dir_all(&lib).unwrap();
        project
            .apply(&Edit::AddNotes {
                channel: 1,
                notes: vec![note(1500, 400)],
            })
            .unwrap();
        let status = keys.prepare(&root, &project);
        assert!(
            status.errors.is_empty() && status.unavailable.is_empty(),
            "{status:?}"
        );
        assert_eq!(length("samples/rendered/kits/Piano/C4-500ms.wav"), 560.0);
    }

    #[test]
    fn kit_keys_are_copied_without_their_silence() {
        // D-180: 100 ms of silence, 300 ms of sound, 600 ms of silence. The copy keeps
        // the sound only, and a cut at the note's end counts from where it starts.
        let dir = tempfile::tempdir().unwrap();
        let lib = dir.path().join("lib/Piano");
        std::fs::create_dir_all(&lib).unwrap();
        let frames = |ms: usize| 44_100 * ms / 1000;
        let mut samples = vec![0.0f32; frames(100)];
        samples.extend(vec![0.25; frames(300)]);
        samples.extend(vec![0.0; frames(600)]);
        let buf = hs_audio::AudioBuffer {
            sample_rate: 44_100,
            channels: 1,
            samples,
        };
        for name in octave("", 4) {
            std::fs::write(lib.join(name), hs_export::wav::encode_pcm16(&buf)).unwrap();
        }
        let mut scan = scan_kit(&lib, Some(MiddleC::C4)).unwrap();
        let root = dir.path().join("proj");
        std::fs::create_dir_all(&root).unwrap();
        let note = |time, key, length| Note {
            time,
            key,
            length,
            volume: 1.0,
        };
        let length = |file: &str| {
            hs_audio::decode_file(&root.join(file))
                .unwrap()
                .duration_ms()
                .round()
        };
        scan.kit.cut_at_note_end = false;
        let project = project_with(InstrumentSource::Kit(scan.kit.clone()), &[note(0, 60, 200)]);
        let status = Keysounds::default().prepare(&root, &project);
        assert!(status.errors.is_empty(), "{status:?}");
        assert_eq!(length("samples/kits/Piano/C4.wav"), 300.0);
        let copy = hs_audio::decode_file(&root.join("samples/kits/Piano/C4.wav")).unwrap();
        assert!(copy.samples[0] > 0.2, "the copy starts on the sound");
        // A cut at 125 ms keeps 125 ms of sound, not 25 ms after the silence.
        scan.kit.cut_at_note_end = true;
        let project = project_with(InstrumentSource::Kit(scan.kit), &[note(0, 62, 100)]);
        let status = Keysounds::default().prepare(&root, &project);
        assert!(status.errors.is_empty(), "{status:?}");
        let cut =
            hs_audio::decode_file(&root.join("samples/rendered/kits/Piano/D4-125ms.wav")).unwrap();
        assert!(cut.samples[0] > 0.2, "the cut starts on the sound");
        // The library is never written to.
        assert_eq!(
            hs_audio::decode_file(&lib.join("C4.wav")).unwrap().frames(),
            frames(1000)
        );
    }

    #[test]
    fn soundfont_notes_render_once_per_key_and_length_bucket() {
        let dir = tempfile::tempdir().unwrap();
        let sf2 = dir.path().join("sine.sf2");
        std::fs::write(&sf2, hs_audio::soundfont::test_sine_sf2()).unwrap();
        let (preset, presets) = soundfont_source(&sf2, 0, 0).unwrap();
        assert_eq!(presets[0].name, "Sine");
        assert!(soundfont_source(&sf2, 0, 5).is_err());
        let root = dir.path().join("proj");
        std::fs::create_dir_all(&root).unwrap();
        let note = |time, key, length| Note {
            time,
            key,
            length,
            volume: 1.0,
        };
        let project = project_with(
            InstrumentSource::SoundFont(preset.clone()),
            &[
                note(0, 69, 100),
                note(500, 69, 120),
                note(1000, 69, 400),
                note(1500, 72, 100),
            ],
        );
        let mut keys = Keysounds::default();
        let status = keys.prepare(&root, &project);
        assert_eq!(status, InstrumentStatus::default());
        let rendered: BTreeSet<String> =
            std::fs::read_dir(root.join("samples/rendered").join(&preset.sha256[..16]))
                .unwrap()
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect();
        assert_eq!(
            rendered,
            BTreeSet::from([
                "b0-p0-k69-v127-125ms.wav".to_string(),
                "b0-p0-k69-v127-500ms.wav".into(),
                "b0-p0-k72-v127-125ms.wav".into()
            ])
        );
        let file = root
            .join("samples/rendered")
            .join(&preset.sha256[..16])
            .join("b0-p0-k69-v127-125ms.wav");
        let audio = hs_audio::decode_file(&file).unwrap();
        assert_eq!((audio.sample_rate, audio.channels), (44_100, 2));
        assert_eq!(
            hs_export::wav::wav_encoding(&std::fs::read(&file).unwrap()),
            Some((3, 32))
        );

        // The cache: a fresh session renders nothing again, even with the font gone.
        std::fs::remove_file(&sf2).unwrap();
        let mut fresh = Keysounds::default();
        assert_eq!(fresh.prepare(&root, &project), InstrumentStatus::default());

        // A changed SoundFont is noticed before a new note renders from it.
        std::fs::write(
            &sf2,
            [hs_audio::soundfont::test_sine_sf2(), vec![0; 2]].concat(),
        )
        .unwrap();
        let mut changed = project.clone();
        changed
            .apply(&Edit::AddNotes {
                channel: 1,
                notes: vec![note(2000, 60, 100)],
            })
            .unwrap();
        let status = fresh.prepare(&root, &changed);
        assert!(status.errors[0].contains("changed since"), "{status:?}");
    }

    /// Saves a project that plays every key of `kit`, opens it again, and copies the
    /// keys in from the library: what a scan accepts must survive all three (D-211).
    fn saves_opens_and_plays(mut kit: Kit) {
        let dir = tempfile::tempdir().unwrap();
        let notes: Vec<Note> = kit
            .variants
            .iter()
            .flat_map(|v| v.keys.keys().map(|&key| (key, v.length_ms)))
            .zip(0..)
            .map(|((key, length), i)| Note {
                time: i * 100,
                key,
                length: length as hs_core::Ms,
                volume: 1.0,
            })
            .collect();
        kit.name = unique_kit_name(&Project::new("t", "m"), &kit.name, &kit.library_path);
        kit.cut_at_note_end = false;
        let project = project_with(InstrumentSource::Kit(kit), &notes);
        let file = dir.path().join("project.json");
        project.save(&file).unwrap();
        let opened = Project::load(&file).expect("a scanned kit never locks its project");
        let status = Keysounds::default().prepare(dir.path(), &opened);
        assert_eq!(status, InstrumentStatus::default());
    }

    #[test]
    fn a_kit_with_short_non_ascii_names_saves_opens_and_plays() {
        let dir = tempfile::tempdir().unwrap();
        let names = octave("", 4);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        for name in ["🎹", "да", "aあ", "1猫"] {
            write(&dir.path().join(name).join("éé"), &names, 300);
            write(&dir.path().join(name).join("🎵"), &names, 2000);
            let scan = scan_kit(&dir.path().join(name), Some(MiddleC::C4)).unwrap();
            assert_eq!(scan.kit.name, name);
            assert_eq!(scan.kit.variants.len(), 2);
            saves_opens_and_plays(scan.kit);
        }
    }

    #[test]
    fn names_windows_refuses_are_stored_as_plain_ones() {
        let on_disk = ["Piano: C4.wav", "C4?.wav", "D4.wav", "C4_.wav", "aux"];
        let names = stored_names(on_disk.map(str::to_owned).to_vec());
        let pair = |stored: &str, disk: &str| (stored.to_owned(), disk.to_owned());
        assert_eq!(
            names,
            [
                pair("_aux", "aux"),
                // `C4?.wav` would be `C4_.wav` too, which is a file of its own.
                pair("C4_.wav", "C4_.wav"),
                pair("D4.wav", "D4.wav"),
                pair("Piano_ C4.wav", "Piano: C4.wav"),
            ]
        );
        // Colliding non-plain names resolve deterministically regardless of `read_dir`
        // order, matching `on_disk`'s lexicographical pick, and never clash by case with
        // an existing plain name (D-165, D-211).
        for order in [["C4?.wav", "C4:.wav"], ["C4:.wav", "C4?.wav"]] {
            assert_eq!(
                stored_names(order.map(str::to_owned).to_vec()),
                [pair("C4_.wav", "C4:.wav")],
                "{order:?}"
            );
        }
        assert_eq!(
            stored_names(
                ["aux", "_AUX", "c4_.wav", "C4?.wav"]
                    .map(str::to_owned)
                    .to_vec()
            ),
            [pair("_AUX", "_AUX"), pair("c4_.wav", "c4_.wav")]
        );
        // The Browser reads the same key from a name as the scan does.
        assert_eq!(stored_stem("Piano:C4.wav"), "Piano_C4");
        assert_eq!(stored_stem("C#4.wav"), "C#4");

        let project = Project::new("t", "m");
        for (base, name) in [("aux", "_aux"), ("CON", "_CON"), (" com1 ", "_com1")] {
            assert_eq!(unique_kit_name(&project, base, Path::new("c")), name);
        }
        assert_eq!(unique_kit_name(&project, " . ", Path::new("c")), "Kit");
    }

    /// Windows can't hold these names, so only the other systems can test real files.
    #[cfg(unix)]
    #[test]
    fn a_kit_named_as_windows_forbids_saves_opens_and_plays() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let asked: Vec<String> = octave("", 4)
            .iter()
            .map(|n| n.replace(".wav", "?.wav"))
            .collect();
        let labelled = octave("Piano: ", 4);
        let asked: Vec<&str> = asked.iter().map(String::as_str).collect();
        let labelled: Vec<&str> = labelled.iter().map(String::as_str).collect();
        write(&root.join("aux"), &asked, 50);
        write(&root.join("CON").join("aux"), &labelled, 300);
        write(&root.join("CON").join("Long?"), &labelled, 2000);

        let listing = crate::library_folders::scan(root);
        let listed: Vec<(String, usize, usize)> = kit_folders(&listing)
            .into_iter()
            .map(|k| (k.path, k.keys, k.variants))
            .collect();
        assert!(listed.contains(&("aux".into(), 12, 1)), "{listed:?}");
        assert!(listed.contains(&("CON".into(), 12, 2)), "{listed:?}");

        for (folder, name, variants, first) in [
            ("aux", "_aux", vec![""], "C4_.wav"),
            ("CON", "_CON", vec!["_aux", "Long_"], "Piano_ C4.wav"),
        ] {
            let scan = scan_kit(&root.join(folder), Some(MiddleC::C4)).unwrap();
            assert_eq!(scan.kit.name, name);
            let found: Vec<&str> = scan.kit.variants.iter().map(|v| &*v.name).collect();
            assert_eq!(found, variants);
            assert_eq!(scan.kit.variants[0].keys[&60], first);
            assert_eq!(scan.kit.variants[0].keys.len(), 12);
            let preview = preview_files(&scan.kit);
            assert_eq!(preview.len(), 3, "{preview:?}");
            assert!(preview.iter().all(|p| p.is_file()), "{preview:?}");
            saves_opens_and_plays(scan.kit);
        }
    }

    /// `HITSOUNDS_RS_KIT_LIBRARY=<a sample library> cargo test -p hs-session -- --ignored
    /// real_library --nocapture` lists the kits found and scans each. The library is
    /// the user's; its location never goes in the repo (CLAUDE.md).
    #[test]
    #[ignore = "needs a real sample library in HITSOUNDS_RS_KIT_LIBRARY"]
    fn scans_every_kit_in_a_real_library() {
        let root = PathBuf::from(
            std::env::var("HITSOUNDS_RS_KIT_LIBRARY").expect("set HITSOUNDS_RS_KIT_LIBRARY"),
        );
        let started = std::time::Instant::now();
        let listing = crate::library_folders::scan(&root);
        let kits = kit_folders(&listing);
        eprintln!(
            "{} files listed, {} kits, in {:?}",
            listing.files.len(),
            kits.len(),
            started.elapsed()
        );
        for folder in &kits {
            let started = std::time::Instant::now();
            let scan = scan_kit(&root.join(&folder.path), None)
                .unwrap_or_else(|e| panic!("{}: {e}", folder.path));
            let keys: usize = scan.kit.variants.iter().map(|v| v.keys.len()).sum();
            let lengths: Vec<String> = scan
                .kit
                .variants
                .iter()
                .map(|v| format!("{:?} {} ms", v.name, v.length_ms))
                .collect();
            eprintln!(
                "{} | {} | middle C {:?}{} | {keys} files | {} | {} duplicates | {:?}",
                folder.path,
                folder.summary,
                scan.kit.middle_c,
                if scan.needs_middle_c { " (ask)" } else { "" },
                lengths.join(", "),
                scan.duplicates.len(),
                started.elapsed()
            );
            assert!(keys > 0);
        }
    }

    #[test]
    fn kit_names_stay_unique_per_library_folder() {
        let dir = tempfile::tempdir().unwrap();
        let names = octave("", 4);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        write(&dir.path().join("a/Piano"), &names, 10);
        let scan = scan_kit(&dir.path().join("a/Piano"), Some(MiddleC::C4)).unwrap();
        let project = project_with(InstrumentSource::Kit(scan.kit.clone()), &[]);
        assert_eq!(
            unique_kit_name(&project, "Piano", &scan.kit.library_path),
            "Piano",
            "the same kit"
        );
        assert_eq!(
            unique_kit_name(&project, "piano", Path::new("b/piano")),
            "piano (2)"
        );
        assert_eq!(unique_kit_name(&project, "a:b?", Path::new("c")), "a_b_");
        assert_eq!(
            unique_kit_name(&project, "Piano . ", Path::new("c")),
            "Piano (2)"
        );
        assert_eq!(
            unique_kit_name(&project, "My Kit .", Path::new("c")),
            "My Kit"
        );
    }
}
