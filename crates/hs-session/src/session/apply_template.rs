//! Saving the open project's rack as a hitsound template, and adding one to it (D-216,
//! templates.md §28.4).

use super::Session;
use crate::template_folder::{self, SavedTemplate};
use hs_core::paths::{join_stored, untrusted_message};
use hs_core::{ChannelId, GroupId, Template};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// A template just saved or updated from the project.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedSetup {
    pub saved: SavedTemplate,
    /// Instrument channels left out: a kit or SoundFont stays on the computer it is on.
    pub instruments: usize,
}

/// What adding a template did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppliedTemplate {
    /// Its first channel in the project.
    pub first: ChannelId,
    pub channels: usize,
    /// The default hitnormal came with it (D-202).
    pub default_hitnormal: bool,
    /// The project fallback came with it (D-18).
    pub fallback: bool,
    /// The slider sounds came with it (D-142).
    pub sliders: bool,
}

impl Session {
    /// Saves the project's sample channels as a new template in `root`, or those of one
    /// group. It is named after the song, or the group.
    pub fn save_template(&self, root: &Path, group: Option<GroupId>) -> Result<SavedSetup, String> {
        let name = match group {
            Some(id) => &self.project.group(id).ok_or("This group is gone.")?.name,
            None => &self.project.name,
        };
        let name = if name.trim().is_empty() {
            "Untitled"
        } else {
            name.trim()
        };
        let (template, instruments) = self.setup_as_template(name, group)?;
        let saved = template_folder::save(root, template)?;
        Ok(SavedSetup { saved, instruments })
    }

    /// Replaces what the template in `dir` holds with the project's sample channels.
    pub fn update_template(&self, root: &Path, dir: &Path) -> Result<SavedSetup, String> {
        let (template, instruments) = self.setup_as_template("", None)?;
        let saved = template_folder::update(root, dir, template)?;
        Ok(SavedSetup { saved, instruments })
    }

    /// The project's rack as a template whose samples are still where they are, and how
    /// many instruments were left out.
    fn setup_as_template(
        &self,
        name: &str,
        group: Option<GroupId>,
    ) -> Result<(Template, usize), String> {
        // The rack on screen has the import's channels in it, and the project doesn't.
        if self.import.is_some() || self.hs_import.is_some() {
            return Err("Finish or cancel the import first.".into());
        }
        let (mut template, instruments) = Template::from_project(&self.project, name, group);
        if template.channels.is_empty() {
            return Err(if instruments > 0 {
                "Templates hold sample channels, and there are only instruments here.".into()
            } else {
                "There are no channels to save.".into()
            });
        }
        template.map_files(|path| {
            let file = self.library.resolve_path(path);
            // A project can name a file on a server the user never chose (D-127).
            if self.library.allows(&file) {
                Ok(file)
            } else {
                Err(untrusted_message(&file))
            }
        })?;
        Ok((template, instruments))
    }

    /// Adds `template` below the project's channels as one undo step. Its samples are in
    /// `dir`; built-in templates have none. `palette` colours the channels that have no
    /// colour. Without samples only the layout is added. Either every sample is copied or
    /// nothing changes (D-212).
    pub fn apply_template(
        &mut self,
        template: &Template,
        dir: Option<&Path>,
        with_samples: bool,
        palette: &[&str],
    ) -> Result<AppliedTemplate, String> {
        template.check_names().map_err(|e| e.to_string())?;
        let mut fitted = template.fitted_to(&self.project, with_samples);
        let before = self.sample_names();
        let mut copies: Vec<PathBuf> = Vec::new();
        let template_name = if template.name.trim().is_empty() {
            dir.and_then(Path::file_name)
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        } else {
            template.name.clone()
        };
        let copied = fitted.map_files(|path| {
            let file = join_stored(dir.ok_or("This template has no samples.")?, path);
            let sample_name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
            if !file.is_file() {
                return Err(format!(
                    "Missing sample \"{sample_name}\" in template \"{template_name}\"."
                ));
            }
            // Whole: silence the user kept was wanted, and the rest is trimmed already
            // (D-189).
            let copy = self.import_audio_whole(&file).map_err(|e| {
                format!("Can't read sample \"{sample_name}\" in template \"{template_name}\": {e}")
            })?;
            copies.push(copy.clone());
            Ok::<_, String>(copy)
        });
        // A sample that was missing under one of these names loads now.
        self.library.forget_failures();
        self.playback.forget_failures();
        let edits = fitted.to_edits(&self.project, palette, with_samples);
        if let Err(e) = copied.and_then(|()| self.edit(&edits.edit)) {
            for copy in copies {
                let new = copy.file_name().is_some_and(|n| !before.contains(n));
                if new {
                    let _ = std::fs::remove_file(self.root().join(copy));
                }
            }
            return Err(e);
        }
        Ok(AppliedTemplate {
            first: edits.first,
            channels: fitted.channels.len(),
            default_hitnormal: edits.default_hitnormal,
            fallback: edits.fallback,
            sliders: edits.sliders,
        })
    }

    /// The names in the project's `samples/` folder.
    fn sample_names(&self) -> HashSet<std::ffi::OsString> {
        std::fs::read_dir(self.root().join("samples"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.file_name())
            .collect()
    }
}

#[cfg(test)]
mod tests;
