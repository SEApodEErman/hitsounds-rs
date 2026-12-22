//! The pending MIDI import (D-101): starting, changing and committing it.

use super::Session;
use crate::midi_import::{Choice, ColourFor, ImportChange, PendingImport};
use crate::separation;
use crate::settings::{MidiMap, program_key};
use hs_core::midi::SourceKey;
use hs_core::projection::project;
use hs_core::{Ms, Project, SampleSource};
use std::path::Path;

/// The parts of the import summary (keysounds.md §12.9) that need the project and mapset.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ImportStatus {
    /// Notes on keys their channel's kit has no sample for.
    pub out_of_range: usize,
    /// Imported moments no object plays in the difficulty that misses the most, and its
    /// name.
    pub on_no_object: Option<(String, usize)>,
    /// Custom indices the enabled difficulties need now, and with the import.
    pub indices: (usize, usize),
}

impl Session {
    /// The object times of every difficulty, for the piano roll's guide lines (D-97).
    /// Reads a MIDI file into the import tab (D-101). It lands on the open layer; in a
    /// difficulty only drums import, as that difficulty's hits (keysounds.md §12.13).
    pub fn begin_import(&mut self, path: &Path, colour: ColourFor) -> Result<(), String> {
        if self.hs_import.is_some() {
            return Err("Finish or cancel the hitsound import first.".into());
        }
        let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let sha256 = separation::sha256_bytes(&bytes);
        let mut pending =
            PendingImport::new(path, &bytes, sha256, &self.project, self.active.clone())?;
        pending.stored_path = self.link_store_path(path);
        self.import = Some(pending);
        self.import_colour = colour;
        self.sync_playback();
        Ok(())
    }

    /// Applies a change made in the import tab and runs the import again.
    pub fn change_import(&mut self, change: ImportChange) -> Result<(), String> {
        let lines = self.base_redlines();
        let pending = self.import.as_mut().ok_or("There's no MIDI import open.")?;
        pending.change(change, &self.project, &lines);
        self.sync_playback();
        Ok(())
    }

    /// Applies a saved mapping to the rows whose drum key or program it names
    /// (keysounds.md §12.9). A channel of the right kind with the mapping's name is used
    /// as it is; otherwise a new one gets the mapping's slot and sound. Returns what
    /// couldn't be used, such as a library file that's gone; those rows keep a sound-less
    /// channel.
    pub fn apply_midi_map(
        &mut self,
        map: &MidiMap,
        middle_c: &dyn Fn(&Path) -> Option<hs_core::instrument::MiddleC>,
    ) -> Result<Vec<String>, String> {
        let rows: Vec<SourceKey> = self
            .import
            .as_ref()
            .ok_or("There's no MIDI import open.")?
            .rows
            .iter()
            .map(|r| r.info.key)
            .collect();
        let in_difficulty = self.import.as_ref().is_some_and(|p| p.layer.is_some());
        let mut problems = Vec::new();
        let mut chosen = Vec::new();
        let mut library = Vec::new();
        for source in rows {
            let named = |instrument: bool, name: &str| {
                self.project
                    .channels
                    .iter()
                    .find(|c| c.is_instrument() == instrument && c.name.eq_ignore_ascii_case(name))
                    .map(|c| Choice::Existing(c.id))
            };
            match source {
                SourceKey::Drum { key, .. } => {
                    let Some(drum) = map.drums.get(&key) else {
                        continue;
                    };
                    let choice = match named(false, &drum.channel) {
                        Some(existing) => existing,
                        None => {
                            let sample = match &drum.sample {
                                None => SampleSource::SkinDefault,
                                Some(file) => match self.import_audio(file, false) {
                                    Ok(path) => {
                                        library.push((source, file.clone()));
                                        SampleSource::File { path }
                                    }
                                    Err(e) => {
                                        problems.push(e);
                                        SampleSource::SkinDefault
                                    }
                                },
                            };
                            Choice::NewSample {
                                name: drum.channel.clone(),
                                sample_set: drum.sample_set,
                                hitsound: drum.hitsound,
                                sample,
                            }
                        }
                    };
                    chosen.push((source, choice));
                }
                SourceKey::Instrument { bank, program, .. } => {
                    if in_difficulty {
                        continue;
                    }
                    let Some(sound) = map.programs.get(&program_key(bank, program)) else {
                        continue;
                    };
                    let choice = match named(true, &sound.channel) {
                        Some(existing) => existing,
                        None => {
                            let mut source = None;
                            if let Some(dir) = &sound.kit {
                                match crate::keysounds::scan_kit(dir, middle_c(dir)) {
                                    Ok(mut scan) => {
                                        scan.kit.name = crate::keysounds::unique_kit_name(
                                            &self.project,
                                            &scan.kit.name,
                                            dir,
                                        );
                                        source = Some(hs_core::InstrumentSource::Kit(scan.kit));
                                    }
                                    Err(e) => problems.push(e),
                                }
                            } else if let Some((path, bank, preset)) = &sound.soundfont {
                                match crate::keysounds::soundfont_source(path, *bank, *preset) {
                                    Ok((preset, _)) => {
                                        source = Some(hs_core::InstrumentSource::SoundFont(preset))
                                    }
                                    Err(e) => problems.push(e),
                                }
                            }
                            Choice::NewInstrument {
                                name: sound.channel.clone(),
                                source,
                            }
                        }
                    };
                    chosen.push((source, choice));
                }
            }
        }
        let pending = self.import.as_mut().ok_or("There's no MIDI import open.")?;
        pending.reset_rows(&self.project);
        for (source, choice) in chosen {
            if let Some(row) = pending.rows.iter_mut().find(|r| r.info.key == source) {
                row.choice = choice;
            }
        }
        pending.library.extend(library);
        pending.map = Some(map.name.clone());
        self.sync_playback();
        Ok(problems)
    }

    /// Puts every row back to its default, with no saved mapping.
    pub fn clear_midi_map(&mut self) -> Result<(), String> {
        let pending = self.import.as_mut().ok_or("There's no MIDI import open.")?;
        pending.reset_rows(&self.project);
        self.sync_playback();
        Ok(())
    }

    /// Imports as one undo step (D-101) and returns the moments it added, to select.
    pub fn commit_import(&mut self) -> Result<Vec<(hs_core::ChannelId, Ms)>, String> {
        let pending = self.import.as_ref().ok_or("There's no MIDI import open.")?;
        if let Err(e) = &pending.outcome {
            return Err(e.clone());
        }
        let moments = pending.moments(&self.project);
        let Some(edit) = pending.edit(&self.project, self.import_colour) else {
            return Err(
                "Nothing to import: every sound is skipped, or no note lands in the song.".into(),
            );
        };
        let held = self.import.take();
        self.shown = None;
        if let Err(e) = self.edit(&edit) {
            self.import = held;
            self.sync_playback();
            return Err(e);
        }
        Ok(moments.into_iter().collect())
    }

    pub fn cancel_import(&mut self) {
        if self.import.take().is_some() {
            self.shown = None;
            self.sync_playback();
        }
    }

    /// The base layer's red lines: from the project's reference difficulty (D-95).
    pub(super) fn base_redlines(&self) -> Vec<hs_core::projection::Redline> {
        self.reference()
            .map(|d| d.timeline.redlines.clone())
            .unwrap_or_default()
    }

    /// Runs the pending import against the project as it is now, and builds the
    /// project as shown with it and the summary's extra counts.
    pub(super) fn sync_import(&mut self) {
        if self.hs_import.is_some() {
            self.sync_hitsound_import();
            return;
        }
        let lines = self.base_redlines();
        let length = self.playback.length_ms();
        let song = if length > 0.0 { length } else { f64::MAX };
        let Some(pending) = self.import.as_mut() else {
            self.shown = None;
            self.import_status = ImportStatus::default();
            return;
        };
        pending.run(&self.project, &lines, song);
        let mut shown = self.project.clone();
        if let Some(edit) = pending.edit(&self.project, self.import_colour)
            && shown.apply(&edit).is_err()
        {
            shown = self.project.clone();
        }
        let placed = pending.placed(&self.project);
        let moments = pending.moments(&self.project);
        let out_of_range = placed
            .iter()
            .filter(|(id, _, note, _)| {
                note.is_some_and(|n| {
                    shown
                        .channel(*id)
                        .and_then(|c| c.instrument.as_ref())
                        .is_some_and(|s| s.note_file(&n).is_none())
                })
            })
            .count();
        let on_no_object = shown
            .diffs
            .iter()
            .filter(|d| d.enabled)
            .filter_map(|d| {
                let timeline = &self.mapset.diffs.get(&d.file)?.timeline;
                let projection = project(&shown, d, timeline);
                let missed = projection
                    .warnings
                    .iter()
                    .filter_map(|w| match w {
                        hs_core::Warning::Orphaned { time, channels } => Some((time, channels)),
                        _ => None,
                    })
                    .flat_map(|(time, channels)| channels.iter().map(move |c| (*c, *time)))
                    .filter(|moment| moments.contains(moment))
                    .count();
                Some((d.label.clone(), missed))
            })
            .max_by_key(|(_, missed)| *missed);
        let timelines = |p: &Project| -> usize {
            hs_export::custom_index_count(
                p,
                p.diffs
                    .iter()
                    .filter_map(|d| Some((d, &self.mapset.diffs.get(&d.file)?.timeline))),
            )
        };
        self.import_status = ImportStatus {
            out_of_range,
            on_no_object,
            indices: (timelines(&self.project), timelines(&shown)),
        };
        self.shown = Some(shown);
    }
}
