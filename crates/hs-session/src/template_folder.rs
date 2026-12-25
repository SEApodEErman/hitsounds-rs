//! The user's hitsound templates on disk (D-216, templates.md §28.3). Each is a folder of
//! its own in the app's `templates` folder, so it can be zipped and shared:
//!
//! ```text
//! templates/<name>/template.json
//! templates/<name>/samples/kick.wav
//! ```
//!
//! A template is known by its folder, never by its name alone. Someone else may have made
//! it, so its paths are checked and links in it are refused (D-126, D-196).

use crate::copy_unique::{Content, copy_unique};
use crate::library_folders::{is_audio, natural_order};
use hs_core::Template;
use hs_core::paths::{is_plain_name, join_stored, name_key, plain_name, stored_parts};
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::io::Write;
use std::path::{Path, PathBuf};

const FILE: &str = "template.json";
const SAMPLES: &str = "samples";

/// The largest `template.json` that is read. A rack of a thousand channels is far smaller.
const MAX_JSON: u64 = 4 * 1024 * 1024;

/// The longest folder name made from a template's name, so the paths in it stay short.
const MAX_FOLDER_NAME: usize = 60;

/// A template and the folder it is in.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedTemplate {
    pub dir: PathBuf,
    pub template: Template,
}

impl SavedTemplate {
    /// Where a sample the template names is.
    pub fn sample_path(&self, path: &Path) -> PathBuf {
        join_stored(&self.dir, path)
    }
}

/// Every template that can be read, by name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Listing {
    pub templates: Vec<SavedTemplate>,
    /// Folder names left out because their template is damaged, unsafe or from a newer
    /// version (D-130).
    pub skipped: Vec<String>,
}

/// Lists the templates in `root`. A folder without a `template.json` isn't one.
pub fn list(root: &Path) -> Listing {
    let mut listing = Listing::default();
    let Ok(entries) = std::fs::read_dir(root) else {
        return listing;
    };
    for entry in entries.flatten() {
        let dir = root.join(entry.file_name());
        // `file_type` doesn't follow links, so a linked folder is not a folder here.
        if !entry.file_type().is_ok_and(|kind| kind.is_dir())
            || std::fs::symlink_metadata(dir.join(FILE)).is_err()
        {
            continue;
        }
        match load(root, &dir) {
            Ok(saved) => listing.templates.push(saved),
            Err(_) => listing
                .skipped
                .push(entry.file_name().to_string_lossy().into_owned()),
        }
    }
    listing.templates.sort_by(|a, b| {
        natural_order(&a.template.name, &b.template.name).then_with(|| a.dir.cmp(&b.dir))
    });
    listing.skipped.sort_by(|a, b| natural_order(a, b));
    listing
}

/// Reads the template in `dir`, a folder of `root`.
pub fn load(root: &Path, dir: &Path) -> Result<SavedTemplate, String> {
    check_folder(root, dir)?;
    let file = dir.join(FILE);
    let size = std::fs::symlink_metadata(&file).map_err(at(&file))?;
    if !size.is_file() || size.len() > MAX_JSON {
        return Err(format!("{}: not a template", file.display()));
    }
    let text = std::fs::read_to_string(&file).map_err(at(&file))?;
    let shown = |e: hs_core::template::TemplateError| format!("{}: {e}", file.display());
    let value = serde_json::from_str(&text).map_err(|e| shown(e.into()))?;
    let template = Template::from_value(value).map_err(shown)?;
    check_links(dir, &template)?;
    Ok(SavedTemplate {
        dir: dir.to_path_buf(),
        template,
    })
}

/// Saves `template` in a folder of its own, with a copy of every sample it names. The
/// samples may be anywhere. If one can't be copied, nothing is left behind (D-212). A name
/// already used gets a number.
pub fn save(root: &Path, mut template: Template) -> Result<SavedTemplate, String> {
    std::fs::create_dir_all(root).map_err(at(root))?;
    template.name = free_name(root, &template.name);
    let dir = new_folder(root, &template.name)?;
    match write(&dir, template) {
        Ok(template) => Ok(SavedTemplate { dir, template }),
        Err(e) => {
            // This folder was made just now, so everything in it is this copy's.
            let _ = std::fs::remove_dir_all(&dir);
            Err(e)
        }
    }
}

/// Replaces what the template in `dir` holds and keeps its name. New samples are written
/// first and `template.json` in one step after them, so a failure leaves the old template
/// whole. Samples nothing names any more go last.
pub fn update(root: &Path, dir: &Path, mut template: Template) -> Result<SavedTemplate, String> {
    let old = load(root, dir)?;
    template.name.clone_from(&old.template.name);
    match write(dir, template) {
        Ok(template) => {
            remove_unused(dir, &template);
            Ok(SavedTemplate {
                dir: dir.to_path_buf(),
                template,
            })
        }
        Err(e) => {
            remove_unused(dir, &old.template);
            Err(e)
        }
    }
}

/// Gives the template in `dir` another name, and its folder too, so *Open templates
/// folder* shows the names the app does. Returns where the template is now. Refuses a name
/// another saved template already uses, while allowing case-only renames of itself.
pub fn rename(root: &Path, dir: &Path, name: &str) -> Result<PathBuf, String> {
    let mut template = load(root, dir)?.template;
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("A template needs a name.".into());
    }
    let key = name_key(trimmed);
    let duplicate = list(root)
        .templates
        .iter()
        .any(|other| other.dir != dir && name_key(&other.template.name) == key);
    if duplicate {
        return Err(format!("A template named \"{trimmed}\" already exists."));
    }
    template.name = trimmed.to_owned();
    write_json(dir, &template)?;
    Ok(rename_folder(root, dir, trimmed))
}

/// Renames the folder `dir` after `name`, and returns where it is now. The template has
/// its new name already, so a folder the system won't rename, such as one open in another
/// program, keeps its old name.
fn rename_folder(root: &Path, dir: &Path, name: &str) -> PathBuf {
    let key = |path: &Path| path.file_name().map(|n| name_key(&n.to_string_lossy()));
    let is_free = |path: &Path| std::fs::symlink_metadata(path).is_err();
    let target = folder_choices(root, name)
        .find(|choice| key(choice) == key(dir) || is_free(choice))
        .expect("a free number is always found");
    if target == dir {
        return target;
    }
    if key(&target) != key(dir) {
        return match std::fs::rename(dir, &target) {
            Ok(()) => target,
            Err(_) => dir.to_path_buf(),
        };
    }
    // Only the case differs, which Windows and macOS take for the same folder. It goes by
    // a free name in between, one that still lists the template if the app stops there.
    let between = folder_choices(root, name)
        .find(|choice| key(choice) != key(dir) && is_free(choice))
        .expect("a free number is always found");
    if std::fs::rename(dir, &between).is_err() {
        return dir.to_path_buf();
    }
    // On Linux another folder can have the new case already.
    for place in [target.as_path(), dir] {
        if is_free(place) && std::fs::rename(&between, place).is_ok() {
            return place.to_path_buf();
        }
    }
    between
}

/// Deletes the template folder `dir`, which must be a folder of `root` itself. A link is
/// never followed.
pub fn delete(root: &Path, dir: &Path) -> Result<(), String> {
    check_folder(root, dir)?;
    std::fs::remove_dir_all(dir).map_err(at(dir))
}

/// Copies the samples, then writes `template.json`.
fn write(dir: &Path, mut template: Template) -> Result<Template, String> {
    let samples = dir.join(SAMPLES);
    let mut copied: HashMap<PathBuf, PathBuf> = HashMap::new();
    template.map_files(|source| {
        if let Some(copy) = copied.get(source) {
            return Ok(copy.clone());
        }
        let name = source
            .file_name()
            .filter(|_| is_audio(source))
            .ok_or_else(|| format!("{}: not a sample", source.display()))?
            .to_string_lossy();
        std::fs::create_dir_all(&samples).map_err(at(&samples))?;
        // A name macOS or Linux allowed may be one Windows can't have (D-211).
        let plain = plain_name(&name);
        let copy = copy_unique(&samples, OsStr::new(&*plain), Content::File(source))?.into_path();
        let name = copy.file_name().unwrap_or_default().to_string_lossy();
        // `/` reads the same on every OS (D-165).
        let stored = PathBuf::from(format!("{SAMPLES}/{name}"));
        copied.insert(source.to_path_buf(), stored.clone());
        Ok::<_, String>(stored)
    })?;
    template.check_names().map_err(|e| e.to_string())?;
    write_json(dir, &template)?;
    Ok(template)
}

fn write_json(dir: &Path, template: &Template) -> Result<(), String> {
    let json = serde_json::to_string_pretty(template).map_err(|e| e.to_string())?;
    let file = dir.join(FILE);
    let mut staged = tempfile::NamedTempFile::new_in(dir).map_err(at(dir))?;
    staged.write_all(json.as_bytes()).map_err(at(&file))?;
    staged.as_file().sync_all().map_err(at(&file))?;
    staged.persist(&file).map_err(|e| at(&file)(e.error))?;
    Ok(())
}

/// Deletes the samples in `dir` that `template` doesn't name. Other files someone put
/// there stay.
fn remove_unused(dir: &Path, template: &Template) {
    // Compared as osu! compares names: keeping one too many is better than deleting one
    // the template names in another case.
    let named: HashSet<String> = template
        .files()
        .filter_map(|path| stored_parts(path).pop())
        .map(|name| name_key(&name))
        .collect();
    let Ok(entries) = std::fs::read_dir(dir.join(SAMPLES)) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if entry.file_type().is_ok_and(|kind| kind.is_file())
            && is_audio(&path)
            && !named.contains(&name_key(&entry.file_name().to_string_lossy()))
        {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// The folders a template called `name` can go in, best first: its name, then numbered.
fn folder_choices(root: &Path, name: &str) -> impl Iterator<Item = PathBuf> {
    let short: String = name.chars().take(MAX_FOLDER_NAME).collect();
    // A folder starting with a dot is hidden on macOS and Linux.
    let base = plain_name(short.trim_start_matches(['.', ' '])).into_owned();
    (1..).map(move |number| {
        root.join(match number {
            1 => base.clone(),
            n => format!("{base} ({n})"),
        })
    })
}

/// Makes the folder a new template goes in, named after it.
fn new_folder(root: &Path, name: &str) -> Result<PathBuf, String> {
    for dir in folder_choices(root, name) {
        match std::fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(at(&dir)(e)),
        }
    }
    unreachable!("a free number is always found")
}

/// `name`, or `name (2)` and so on while a template has it already.
fn free_name(root: &Path, name: &str) -> String {
    let taken: HashSet<String> = list(root)
        .templates
        .iter()
        .map(|saved| name_key(&saved.template.name))
        .collect();
    (1..)
        .map(|number| match number {
            1 => name.to_owned(),
            n => format!("{name} ({n})"),
        })
        .find(|name| !taken.contains(&name_key(name)))
        .expect("a free number is always found")
}

/// Refuses anything but a real folder straight inside `root`.
fn check_folder(root: &Path, dir: &Path) -> Result<(), String> {
    let inside = dir.parent() == Some(root)
        && dir
            .file_name()
            .and_then(OsStr::to_str)
            .is_some_and(is_plain_name);
    if !inside {
        return Err(format!("{}: not a template folder", dir.display()));
    }
    // Not followed, so a link to a folder isn't a folder.
    let kind = std::fs::symlink_metadata(dir).map_err(at(dir))?;
    if !kind.is_dir() {
        return Err(format!("{}: not a template folder", dir.display()));
    }
    Ok(())
}

/// Refuses links in the template's folder and its samples, and on the way to any file it
/// names: they could lead anywhere on the computer (D-196).
fn check_links(dir: &Path, template: &Template) -> Result<(), String> {
    let refuse = |path: &Path| Err(format!("{}: links aren't followed", path.display()));
    for folder in [dir.to_path_buf(), dir.join(SAMPLES)] {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_symlink()) {
                return refuse(&entry.path());
            }
        }
    }
    for file in template.files() {
        let mut path = dir.to_path_buf();
        for part in stored_parts(file) {
            path.push(part);
            if std::fs::symlink_metadata(&path).is_ok_and(|kind| kind.is_symlink()) {
                return refuse(&path);
            }
        }
    }
    Ok(())
}

/// An i/o error with the path it is about.
fn at(path: &Path) -> impl Fn(std::io::Error) -> String + '_ {
    move |e| format!("{}: {e}", path.display())
}

#[cfg(test)]
mod tests;
