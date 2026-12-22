//! Copying samples into the project, their waveforms, and what shaping one costs (D-203).

use super::{FileStamp, Session, err, run_export::same_contents};
use crate::midi_import::ImportChange;
use hs_audio::decode_file;
use hs_core::midi::SourceKey;
use hs_core::packing::Source;
use hs_core::paths::untrusted_message;
use hs_core::{Edit, SampleSource};
use std::path::{Path, PathBuf};
use std::sync::Arc;

impl Session {
    /// A sample file's waveform (D-203), read once and kept until the file changes.
    /// `path` is as a channel stores it. `None` when it can't be read.
    pub fn sample_wave(&mut self, path: &Path) -> Option<Arc<crate::SampleWave>> {
        let stamp = FileStamp::of(&self.library.resolve_path(path));
        if let Some((seen, wave)) = self.waves.get(path)
            && *seen == stamp
        {
            return Some(Arc::clone(wave));
        }
        // A file replaced on disk is decoded again, shaped copies and all.
        if self.waves.remove(path).is_some() {
            self.library.forget_file(path);
        }
        let raw = self
            .library
            .load(&Source::File {
                path: path.to_path_buf(),
                fx: None,
            })
            .ok()?;
        let wave = Arc::new(crate::SampleWave::of(&raw));
        self.waves
            .insert(path.to_path_buf(), (stamp, Arc::clone(&wave)));
        Some(wave)
    }

    /// What shaping `path` by `fx` gives (D-203): its pre-clip peak, whether it clips,
    /// when its peak plays and how long it lasts, for the Sample section's badges.
    pub fn sample_fx_stats(
        &mut self,
        path: &Path,
        fx: &hs_core::SampleFx,
    ) -> Option<crate::ProcessStats> {
        let wave = self.sample_wave(path)?;
        match fx.to_key() {
            Some(key) => self.library.load_shaped(path, &key).ok().map(|(_, s)| s),
            None => Some(wave.raw_stats),
        }
    }

    /// D-188, D-203: count the shown project once, then undo each shaped file in turn.
    pub fn fx_file_costs(&self) -> std::collections::BTreeMap<hs_core::ChannelId, (usize, usize)> {
        self.shaping_costs(None)
    }

    /// The cost of a single channel's shaping, if it changes the rendered file.
    pub fn fx_file_cost(&self, channel: hs_core::ChannelId) -> Option<(usize, usize)> {
        self.shaping_costs(Some(channel)).get(&channel).copied()
    }

    fn shaping_costs(
        &self,
        only: Option<hs_core::ChannelId>,
    ) -> std::collections::BTreeMap<hs_core::ChannelId, (usize, usize)> {
        self.costs(
            |c| {
                only.is_none_or(|id| id == c.id)
                    && !c.is_instrument()
                    && matches!(c.sample, SampleSource::File { .. })
                    && c.sample_fx.to_key().is_some()
            },
            |c| c.sample_fx = hs_core::SampleFx::default(),
        )
    }

    /// Makes a copy of `path` in `samples/`, silence trimmed (D-180), the project's
    /// default hitnormal (D-202). With no fallback set, empty objects play it too. One
    /// undo step.
    pub fn import_default_hitnormal(&mut self, path: &Path) -> Result<PathBuf, String> {
        let resolved = self.library.resolve_path(path);
        if !self.library.allows(&resolved) {
            return Err(untrusted_message(&resolved));
        }
        let rel = self.copy_audio(&resolved, false, true)?;
        let mut export = self.project.export.clone();
        export.default_hitnormal.source =
            hs_core::DefaultHitnormalSource::File { path: rel.clone() };
        let mut edits = vec![Edit::SetExport { export }];
        if self.project.fallback.is_none() {
            edits.push(Edit::SetFallback {
                channel: hs_core::FallbackTarget::DefaultHitnormal,
            });
        }
        self.library.forget_file(&rel);
        self.waves.remove(&rel);
        self.playback.forget_failures();
        self.edit(&Edit::Batch { edits })?;
        Ok(rel)
    }

    /// Plays a library sample on a drum row's new channel (keysounds.md §12.9). Like any
    /// channel sample it is copied into the project once used (D-45).
    pub fn import_sample(&mut self, source: SourceKey, library: &Path) -> Result<(), String> {
        // Validate before copying into `samples/` so invalid drops never leak orphan files.
        let pending = self.import.as_ref().ok_or("There's no MIDI import open.")?;
        if pending
            .with_sample(source, SampleSource::SkinDefault)
            .is_none()
        {
            return Err("Drop a sample on a drum row.".into());
        }
        let path = self.import_audio(library, false)?;
        let pending = self.import.as_mut().expect("checked above");
        let choice = pending
            .with_sample(source, SampleSource::File { path })
            .ok_or("Drop a sample on a drum row.")?;
        pending.library.insert(source, library.to_path_buf());
        self.change_import(ImportChange::Row { source, choice })
    }

    /// Copies a slider sample into the project's `samples/` folder, reusing an identical
    /// copy when present and respecting [`NetworkTrust`] (D-45, D-127, D-142).
    pub fn import_slider_sample(&mut self, path: &Path) -> Result<PathBuf, String> {
        let resolved = self.library.resolve_path(path);
        if !self.library.allows(&resolved) {
            return Err(hs_core::paths::untrusted_message(&resolved));
        }
        // D-180: slider bodies loop, so their ends set the loop (D-145): never trimmed.
        let rel = self.copy_audio(&resolved, false, false)?;
        self.library.forget_failures();
        self.playback.forget_failures();
        Ok(rel)
    }

    /// Copies a channel sample (trimmed, D-180) or a stem (as it is) into the project.
    /// [`Session::take_trimmed`] then says what a trim cut (D-189).
    pub fn import_audio(&mut self, path: &Path, stem: bool) -> Result<PathBuf, String> {
        self.copy_audio(path, stem, !stem)
    }

    /// Copies a channel sample into the project whole, its silence kept: for a sound
    /// whose quiet start or tail was wanted (D-189).
    pub fn import_audio_whole(&mut self, path: &Path) -> Result<PathBuf, String> {
        self.copy_audio(path, false, false)
    }

    /// What the last sample load trimmed, once (D-189).
    pub fn take_trimmed(&mut self) -> Option<crate::trim::Trimmed> {
        self.trimmed.take()
    }

    fn copy_audio(&mut self, path: &Path, stem: bool, trim: bool) -> Result<PathBuf, String> {
        self.trimmed = None;
        let extension = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !matches!(extension.as_str(), "wav" | "ogg" | "mp3" | "flac") {
            return Err("Choose a WAV, OGG, MP3 or FLAC file.".into());
        }
        // Validate before copying so a bad choice never replaces the current stem/sample.
        let audio = decode_file(path).map_err(err)?;
        if audio.frames() == 0 && stem {
            return Err("A stem must contain audio.".into());
        }
        // D-180: a sample loads without its leading and trailing silence; a stem keeps
        // every frame, since it lines up with the song, and isn't even scanned for it.
        let trimmed = if trim {
            crate::trim::trim(path, &audio, true)?
        } else {
            crate::trim::Loaded::Unchanged
        };
        let (content, extension) = match trimmed {
            crate::trim::Loaded::Trimmed {
                bytes,
                extension,
                cut,
            } => {
                self.trimmed = Some(crate::trim::Trimmed {
                    name: path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                    cut,
                });
                (Some(bytes), extension.to_owned())
            }
            crate::trim::Loaded::Unchanged => (None, extension),
        };
        drop(audio);
        let same = |target: &Path| match &content {
            Some(bytes) => std::fs::read(target).is_ok_and(|b| &b == bytes),
            None => same_contents(path, target),
        };
        let mut source = std::fs::File::open(path).map_err(err)?;
        let dir = if stem { "stems" } else { "samples" };
        let dest_dir = self.root().join(dir);
        std::fs::create_dir_all(&dest_dir).map_err(err)?;
        let name = path
            .file_stem()
            .and_then(|n| n.to_str())
            .ok_or("This file has no name.")?;
        let mut staged: Option<tempfile::NamedTempFile> = None;
        for number in 1.. {
            let filename = if number == 1 {
                format!("{name}.{extension}")
            } else {
                format!("{name} ({number}).{extension}")
            };
            let relative = Path::new(dir).join(filename);
            let target = self.root().join(&relative);
            if target.is_file() {
                if same(&target) {
                    if stem {
                        self.edit(&Edit::SetStem {
                            path: Some(relative.clone()),
                            origin: None,
                        })?;
                    }
                    return Ok(relative);
                }
                continue;
            }
            let tmp = match staged.take() {
                Some(t) => t,
                None => {
                    let mut t = tempfile::NamedTempFile::new_in(&dest_dir).map_err(err)?;
                    match &content {
                        Some(bytes) => std::io::Write::write_all(&mut t, bytes).map_err(err)?,
                        None => {
                            std::io::copy(&mut source, &mut t).map_err(err)?;
                        }
                    }
                    t.as_file().sync_all().map_err(err)?;
                    t
                }
            };
            match tmp.persist_noclobber(&target) {
                Ok(_) => {
                    if stem {
                        self.edit(&Edit::SetStem {
                            path: Some(relative.clone()),
                            origin: None,
                        })?;
                    }
                    return Ok(relative);
                }
                // The same file imported again (e.g. from the library) reuses the copy.
                Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => {
                    staged = Some(e.file);
                    if same(&target) {
                        if stem {
                            self.edit(&Edit::SetStem {
                                path: Some(relative.clone()),
                                origin: None,
                            })?;
                        }
                        return Ok(relative);
                    }
                }
                Err(e) => return Err(err(e.error)),
            }
        }
        unreachable!()
    }
}
