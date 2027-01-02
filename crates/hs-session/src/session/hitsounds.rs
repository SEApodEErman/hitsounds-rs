//! The pending hitsound import (D-139): starting, hearing, changing and committing it.

use super::{Session, err, midi::ImportStatus};
use crate::midi_import::ColourFor;
use hs_core::Ms;
use hs_core::packing::Source;
use std::path::{Path, PathBuf};
use std::sync::Arc;

impl Session {
    /// Reads a hitsounded difficulty into the hitsound import tab (D-139). It lands on
    /// the base layer, which the difficulties project from.
    pub fn begin_hitsound_import(&mut self, path: &Path, colour: ColourFor) -> Result<(), String> {
        if self.import.is_some() {
            return Err("Finish or cancel the MIDI import first.".into());
        }
        if self.active.is_some() {
            return Err("Hitsounds import into the base layer. Switch to Base first.".into());
        }
        let root = self.root().to_path_buf();
        let trust = self.trust.clone();
        let pending =
            crate::hitsound_import::PendingHitsounds::new(path, &self.project, &root, &|p| {
                trust.allows(p)
            })?;
        if self.hs_import.is_some() {
            self.clear_library();
        }
        self.hs_import = Some(pending);
        self.import_colour = colour;
        self.sync_playback();
        Ok(())
    }

    /// Applies a change made in the hitsound import tab and plans again.
    pub fn change_hitsound_import(
        &mut self,
        change: crate::hitsound_import::HsChange,
    ) -> Result<(), String> {
        let root = self.root().to_path_buf();
        let trust = self.trust.clone();
        let project = &self.project;
        let pending = self
            .hs_import
            .as_mut()
            .ok_or("There's no hitsound import open.")?;
        let result = pending.change(change, project, &root, &|p| trust.allows(p));
        self.sync_playback();
        result
    }

    /// Copies the needed samples into `samples/` (D-45), imports as one undo step and
    /// returns the base hits it added, to select. When a file can't be copied nothing is
    /// imported, and calling this again tries those files again (D-212).
    pub fn commit_hitsound_import(&mut self) -> Result<Vec<(hs_core::ChannelId, Ms)>, String> {
        let (files, kit_files, has_changes) = {
            let pending = self
                .hs_import
                .as_ref()
                .ok_or("There's no hitsound import open.")?;
            let files: Vec<(String, PathBuf)> = pending
                .samples_to_copy()
                .into_iter()
                .map(|f| {
                    let path = pending.sample_path(&f);
                    (f, path)
                })
                .collect();
            let kit_files = pending.kit_files_to_copy(&self.project);
            (files, kit_files, pending.has_changes(&self.project))
        };
        if !has_changes {
            return Err("Nothing to import: every sound is skipped or already there.".into());
        }
        let mut failed: Vec<(String, String)> = Vec::new();
        if let Some(pending) = &mut self.hs_import {
            pending.copy_failed.clear();
        }
        for (file, path) in files {
            let copied = self.import_audio(&path, false);
            let pending = self.hs_import.as_mut().expect("checked above");
            match copied {
                Ok(dest) => {
                    pending.copies.insert(file, dest);
                }
                Err(reason) => {
                    pending.copy_failed.push(file.clone());
                    failed.push((file, reason));
                }
            }
        }
        let root = self.root().to_path_buf();
        for (dest_rel, src_path) in kit_files {
            if !hs_core::paths::is_inside(&dest_rel) {
                failed.push((
                    dest_rel.display().to_string(),
                    "not a file inside the project folder".into(),
                ));
                continue;
            }
            let target = root.join(&dest_rel);
            let copy_res = (|| -> Result<(), String> {
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent).map_err(err)?;
                }
                let bytes = std::fs::read(&src_path).map_err(err)?;
                let mut tmp = tempfile::NamedTempFile::new_in(target.parent().ok_or("no folder")?)
                    .map_err(err)?;
                std::io::Write::write_all(&mut tmp, &bytes).map_err(err)?;
                tmp.as_file().sync_all().map_err(err)?;
                tmp.persist(&target).map_err(|e| err(e.error))?;
                Ok(())
            })();
            if let Err(reason) = copy_res {
                failed.push((dest_rel.display().to_string(), reason));
            }
        }
        if !failed.is_empty() {
            let names: Vec<&str> = failed.iter().map(|(f, _)| f.as_str()).collect();
            return Err(format!(
                "Couldn't copy {} into the project: {}",
                names.join(", "),
                failed[0].1
            ));
        }
        let pending = self.hs_import.as_ref().expect("checked above");
        let placed = pending.placed(&self.project);
        let edit = pending
            .edit(&self.project, self.import_colour)
            .ok_or("Nothing to import: every sound is skipped or already there.")?;
        let held = self.hs_import.take();
        self.shown = None;
        self.clear_library();
        if let Err(e) = self.edit(&edit) {
            self.hs_import = held;
            self.sync_playback();
            return Err(e);
        }
        Ok(placed)
    }

    pub fn cancel_hitsound_import(&mut self) {
        if self.hs_import.take().is_some() {
            self.shown = None;
            self.clear_library();
            self.sync_playback();
        }
    }

    /// Plays a row's sound as its channel will.
    pub fn audition_import_row(
        &mut self,
        row: hs_core::import::plan::RowKey,
    ) -> Result<(), String> {
        let pending = self
            .hs_import
            .as_ref()
            .ok_or("There's no hitsound import open.")?;
        let planned = pending
            .plan
            .rows
            .iter()
            .find(|r| r.key == row)
            .ok_or("That row is gone.")?;
        let (volume, set, sound) = (planned.volume, planned.set, planned.key.part.hitsound);
        let audio = match &planned.sample {
            Some(file) => pending
                .buffer(file)
                .cloned()
                .ok_or("That file couldn't be read.")?,
            None => self
                .library
                .load(&Source::Skin { set, sound })
                .map_err(err)?
                .as_ref()
                .clone(),
        };
        self.playback.audition(&audio, volume)
    }

    /// Plays a short rising preview of up to 4 keys from a folded keysound instrument.
    pub fn audition_import_instrument(&self, id: usize) -> Result<(), String> {
        const STEP_MS: usize = 160;
        const RATE: u32 = 44_100;
        let pending = self
            .hs_import
            .as_ref()
            .ok_or("There's no hitsound import open.")?;
        let inst = pending
            .plan
            .instruments
            .iter()
            .find(|i| i.id == id)
            .ok_or("That instrument row is gone.")?;
        let keys: Vec<u8> = inst.keys.keys().copied().collect();
        if keys.is_empty() {
            return Err("This instrument has no keys to play.".into());
        }
        // Pick up to 4 evenly spaced keys across the kit's range so the preview reads as a
        // clear rising arpeggio rather than an adjacent chromatic cluster.
        let pick: Vec<u8> = if keys.len() <= 4 {
            keys
        } else {
            let last = keys.len() - 1;
            let mut chosen: Vec<u8> = (0..4).map(|i| keys[i * last / 3]).collect();
            chosen.dedup();
            chosen
        };
        let mut parts = Vec::new();
        for (i, key) in pick.into_iter().enumerate() {
            let Some((file, _)) = inst.keys.get(&key) else {
                continue;
            };
            let Some(buf) = pending.buffer(file) else {
                continue;
            };
            let audio = hs_audio::conform(buf, RATE, 2).map_err(err)?;
            let lead = i * STEP_MS * RATE as usize / 1000;
            let mut part = hs_audio::AudioBuffer::silent(RATE, 2, lead);
            part.samples.extend_from_slice(&audio.samples);
            parts.push(part);
        }
        if parts.is_empty() {
            return Err("No readable keys to play.".into());
        }
        let inputs: Vec<(&hs_audio::AudioBuffer, f32)> = parts.iter().map(|p| (p, 1.0)).collect();
        let mut mixed = hs_audio::offline_mix::mix(&inputs).map_err(err)?;
        hs_audio::offline_mix::soft_limit(&mut mixed);
        self.playback.audition(&mixed, inst.volume)
    }

    /// Plays a mixed file of the import, or its rebuild from the parts.
    pub fn audition_import_mix(&self, file: &str, rebuilt: bool) -> Result<(), String> {
        let pending = self
            .hs_import
            .as_ref()
            .ok_or("There's no hitsound import open.")?;
        let audio = if rebuilt {
            pending
                .rebuilt(file)
                .ok_or("That mix couldn't be rebuilt.")?
        } else {
            pending
                .buffer(file)
                .cloned()
                .ok_or("That file couldn't be read.")?
        };
        self.playback.audition(&audio, 1.0)
    }

    /// Seeds preview playback directly from the decoded in-memory buffers (leaving
    /// `samples/` untouched on disk until Import) and builds the project as shown.
    pub(super) fn sync_hitsound_import(&mut self) {
        if self.hs_import.is_none() {
            return;
        }
        let mut reserved = crate::hitsound_import::existing_kit_names_on_disk(self.root());
        for state in std::iter::once(&self.saved).chain(self.history.states()) {
            for ch in &state.channels {
                if let Some(hs_core::InstrumentSource::Kit(k)) = &ch.instrument {
                    reserved.insert(k.name.to_ascii_lowercase());
                }
            }
        }
        let pending = self.hs_import.as_mut().expect("checked above");
        pending.reserved_kit_names = reserved;
        pending.run(&self.project);
        let preview = pending.preview_buffers(&self.project);
        for (path, buf) in preview {
            self.library
                .insert(Source::File { path, fx: None }, Arc::new(buf));
        }
        let pending = self.hs_import.as_ref().expect("checked above");
        let mut shown = self.project.clone();
        if let Some(edit) = pending.preview_edit(&self.project, self.import_colour)
            && shown.apply(&edit).is_err()
        {
            shown = self.project.clone();
        }
        self.import_status = ImportStatus::default();
        self.shown = Some(shown);
    }
}
