//! Runs one [`Job`] against the open session. `State::run` has an arm for each thing the
//! interface can ask for; the long ones are functions in the files under `run/`.

use super::{Outcome, job::Job, state::State};
use crate::{i18n, theme};
use hs_core::Edit;
use hs_session::Session;
use hs_session::keysounds::{Font, PresetInfo};
use std::path::Path;

mod channel_jobs;
mod export_jobs;
mod folder_jobs;
mod hitsound_jobs;
mod midi_jobs;
mod project_jobs;
mod slider_jobs;
mod stem_jobs;
mod template_jobs;
pub(super) use folder_jobs::is_under;
use folder_jobs::readable_dir;
#[cfg(test)]
pub(super) use folder_jobs::{added_notice, as_library_has_it};
pub(super) use project_jobs::free_project_path;

/// What a finished job tells the interface, or the error to show.
type Reply = Result<Option<Outcome>, String>;

impl State {
    /// The short jobs are done here. Each long one has a function in a file under `run/`.
    pub(super) fn run(&mut self, job: Job, slot: &mut Option<Session>) -> Reply {
        match job {
            Job::Create => self.create_from_dialog(slot),
            Job::CreateFrom(mapset) => self.create(slot, &mapset, None),
            Job::CreateWithAudio {
                mapset,
                reference_diff,
                import_osu,
            } => match import_osu {
                Some(osu) => {
                    self.create_and_import_hitsounds(slot, &mapset, &osu, Some(reference_diff))
                }
                None => self.create(slot, &mapset, Some(reference_diff)),
            },
            Job::ImportHitsounds(path) => self.create_from_hitsounds(slot, path),
            Job::ChangeMapset => self.change_mapset(slot),
            Job::SetMapset(dir) => self.set_mapset(slot, dir),
            Job::Open => self.open_from_dialog(slot),
            Job::OpenRecent(file) => Ok(self
                .open(slot, &file)?
                .or_else(|| Some(Outcome::Notice(i18n::t("worker-project-opened"))))),
            Job::OpenRelocated { file, mapset } => self.open_moved(slot, file, mapset),
            Job::Close => self.close(slot),
            Job::Recover(copy) => self.recover(slot, copy),
            Job::DiscardRecovery(copy) => {
                if copy.parent() == self.recovery_dir.as_deref() {
                    let _ = std::fs::remove_file(&copy);
                }
                said("worker-recovery-discarded")
            }
            Job::Shutdown { .. } => Ok(None),
            Job::Save => {
                active(slot)?.save()?;
                said("worker-project-saved")
            }
            Job::Refresh { automatic } => {
                active(slot)?.refresh()?;
                if automatic {
                    return Ok(None);
                }
                said("worker-mapset-refreshed")
            }
            Job::ChooseSkin => self.choose_skin(slot),
            Job::ClearSkin => {
                self.skin(slot, None)?;
                said("worker-skin-cleared")
            }
            Job::ChooseSongs => self.choose_songs(),
            Job::ClearSongs => self.clear_songs(),
            Job::ChooseProjectsDir => self.choose_projects_dir(),
            Job::ClearProjectsDir => {
                self.change_settings(|settings| settings.set_projects_dir(None))?;
                said("worker-projects-cleared")
            }
            Job::AddLibrary => self.add_library(),
            Job::AddLibraryFolder(path) => {
                let path = readable_dir(path)?;
                self.change_settings(|settings| settings.add_library(&path))?;
                said("worker-library-added")
            }
            Job::RemoveLibrary(path) => {
                self.change_settings(|settings| settings.remove_library(&path))?;
                said("worker-library-removed")
            }
            Job::ForgetLibraryRecent(path) => {
                self.change_settings(|settings| settings.forget_library_recent(path.as_deref()))?;
                Ok(None)
            }
            Job::ToggleFavourite(path) => {
                self.change_settings(|settings| settings.toggle_library_favourite(&path))?;
                Ok(None)
            }
            Job::ForgetRecent(path) => {
                self.change_settings(|settings| settings.forget_recent(&path))?;
                said("worker-recent-removed")
            }
            Job::ReduceMotion(value) => {
                self.change_settings(|settings| settings.set_reduce_motion(value))?;
                Ok(None)
            }
            Job::UpdateChecks(on) => {
                self.change_settings(|settings| settings.set_update_checks(on))?;
                Ok(None)
            }
            Job::KeepPitch(on) => {
                // Apply first: a failed save still changes what you hear.
                if let Some(session) = slot {
                    session.set_keep_pitch(on)?;
                }
                self.change_settings(|settings| settings.set_keep_pitch(on))?;
                Ok(None)
            }
            Job::PlainClickVolume(on) => {
                self.change_settings(|settings| settings.set_plain_click_volume(on))?;
                Ok(None)
            }
            Job::OverviewLockPlayhead(on) => {
                self.change_settings(|settings| settings.set_overview_lock_playhead(on))?;
                Ok(None)
            }
            Job::SetClashWarnings(on) => {
                // Not in `changes_project_view`'s list, so the layer is rebuilt.
                self.change_settings(|settings| settings.set_set_clash_warnings(on))?;
                Ok(None)
            }
            Job::Keybinds(keybinds) => {
                self.change_settings(|settings| settings.set_keybinds(keybinds))?;
                Ok(None)
            }
            Job::UiScale(value) => {
                self.change_settings(|settings| settings.set_ui_scale(value))?;
                Ok(None)
            }
            Job::Language(tag) => {
                self.change_settings(|settings| settings.set_language(tag))?;
                Ok(None)
            }
            Job::Levels(levels) => {
                // Apply first: a failed save still changes what you hear.
                if let Some(session) = slot {
                    session.set_levels(&levels)?;
                }
                self.change_settings(|settings| settings.set_levels(levels))?;
                Ok(None)
            }
            Job::ImportStem => self.import_stem(slot),
            Job::RemoveStem => {
                active(slot)?.edit(&Edit::SetStem {
                    path: None,
                    origin: None,
                })?;
                said("worker-stem-cleared")
            }
            Job::ChooseModel(path) => self.choose_model(path),
            Job::MakeModelScript => stem_jobs::make_model_script(),
            Job::ClearModel => {
                self.change_settings(|settings| settings.set_separation_model(None))?;
                said("worker-model-cleared")
            }
            Job::Separate => self.prepare_separation(slot),
            Job::ApplySeparation(stem) => stem_jobs::apply_separation(slot, stem),
            Job::Fallback(channel) => {
                active(slot)?.edit(&Edit::SetFallback { channel })?;
                Ok(None)
            }
            Job::History { redo } => {
                active(slot)?.step_history(redo);
                Ok(None)
            }
            Job::Monitor(monitor) => {
                active(slot)?.set_monitor(monitor)?;
                Ok(None)
            }
            Job::SelectLayer(file) => {
                active(slot)?.select_diff(file)?;
                Ok(None)
            }
            Job::Edit(edit) => {
                active(slot)?.edit(&edit)?;
                Ok(None)
            }
            Job::AddChannel => channel_jobs::add_empty_channel(slot),
            Job::ApplyTemplate {
                template,
                with_samples,
            } => self.apply_template(slot, template, with_samples),
            Job::ApplyTemplateChannel {
                template,
                channel,
                with_samples,
            } => self.apply_template_channel(slot, template, channel, with_samples),
            Job::SaveTemplate { group } => self.save_template(slot, group),
            Job::UpdateTemplate(dir) => self.update_template(slot, &dir),
            Job::RenameTemplate { dir, name } => self.rename_template(&dir, &name),
            Job::DeleteTemplate(dir) => self.delete_template(&dir),
            Job::RescanTemplates => self.rescan_templates(),
            Job::AuditionTemplateChannel { dir, channel } => {
                self.audition_template(slot, &dir, channel)
            }
            Job::UseSample { channel, path } => self.use_sample(slot, channel, path),
            Job::UseSampleWhole(id) => self.use_sample_whole(slot, id),
            Job::AuditionFile(path) => {
                active(slot)?.audition_file(&path)?;
                Ok(None)
            }
            Job::AuditionKit(path) => {
                let middle_c = self.settings.kit_middle_c(&path);
                active(slot)?.audition_kit(&path, middle_c)?;
                Ok(None)
            }
            Job::AuditionChannel(id) => {
                active(slot)?.audition(id)?;
                Ok(None)
            }
            Job::ImportDefaultHitnormal(path) => self.import_default_hitnormal(slot, path),
            Job::AuditionDefaultHitnormal => {
                active(slot)?.audition_default_hitnormal()?;
                Ok(None)
            }
            // D-206: through the export's packing, as the song's preview is (D-26).
            Job::StartPatternLoop(pattern, at) => {
                active(slot)?.start_pattern_loop(pattern, at)?;
                Ok(None)
            }
            Job::StopPatternLoop => {
                active(slot)?.stop_pattern_loop();
                Ok(None)
            }
            Job::AuditionNote {
                channel,
                key,
                length,
            } => {
                active(slot)?.audition_note(channel, key, length)?;
                Ok(None)
            }
            Job::UseKit { channel, path } => self.use_kit(slot, channel, path),
            Job::ImportMidi(path) => self.import_midi(slot, path),
            Job::SaveMidiMap(name) => self.save_midi_map(slot, name),
            Job::UseMidiMap(name) => self.use_midi_map(slot, name),
            Job::MidiImport(change) => {
                active(slot)?.change_import(change)?;
                Ok(None)
            }
            Job::MidiSample { source, path } => {
                // D-45: a library file is copied once it is used.
                active(slot)?.import_sample(source, &path)?;
                self.settings.touch_library_recent(&path);
                Ok(None)
            }
            Job::MidiKit { source, path } => self.use_import_kit(slot, source, path),
            Job::MidiSoundFont {
                source,
                path,
                bank,
                preset,
            } => midi_jobs::use_import_soundfont(slot, source, path, bank, preset),
            Job::CheckMidiLinks => {
                let changed = active(slot)?.check_links();
                Ok((!changed.is_empty()).then_some(Outcome::LinksChanged(changed)))
            }
            Job::ReloadMidi(index) => midi_jobs::reload_midi(slot, index),
            Job::EditMidiLink(index) => {
                active(slot)?.edit_link(index, theme::channel_default)?;
                Ok(None)
            }
            Job::UnlinkMidi(index) => midi_jobs::unlink_midi(slot, index),
            Job::CommitMidi => {
                let added = active(slot)?.commit_import()?;
                Ok(Some(Outcome::SelectHits {
                    hits: added,
                    notice: None,
                }))
            }
            Job::CancelMidi => {
                active(slot)?.cancel_import();
                Ok(None)
            }
            Job::HitsoundImport(path) => self.start_hitsound_import(slot, path),
            Job::HsImport(change) => {
                active(slot)?.change_hitsound_import(change)?;
                Ok(None)
            }
            Job::HsAudition(row) => {
                active(slot)?.audition_import_row(row)?;
                Ok(None)
            }
            Job::HsAuditionInstrument(id) => {
                active(slot)?.audition_import_instrument(id)?;
                Ok(None)
            }
            Job::HsAuditionMix { file, rebuilt } => {
                active(slot)?.audition_import_mix(&file, rebuilt)?;
                Ok(None)
            }
            Job::CommitHs => hitsound_jobs::commit_hitsounds(slot),
            Job::CancelHs => {
                active(slot)?.cancel_hitsound_import();
                Ok(None)
            }
            Job::UseSoundFont {
                channel,
                path,
                bank,
                preset,
            } => {
                let session = active(slot)?;
                let color = theme::channel_default(session.project.next_channel_id);
                let id = session.use_soundfont(channel, &path, bank, preset, color)?;
                Ok(Some(Outcome::SelectChannel(id)))
            }
            Job::KitMiddleC { channel, middle_c } => {
                let library = active(slot)?.set_kit_middle_c(channel, middle_c)?;
                self.settings.set_kit_middle_c(&library, middle_c)?;
                Ok(None)
            }
            Job::AddSoundFont(target) => self.add_soundfont(target),
            Job::RemoveSoundFont(path) => {
                self.settings.remove_soundfont(&path)?;
                said("worker-soundfont-removed")
            }
            Job::AddToLibrary { folder, files } => self.add_to_library(folder, files),
            Job::NewChannels(files) => self.new_channels(slot, files),
            Job::UseSliderDefaultSample { sound, set, path } => {
                self.use_slider_default(slot, sound, set, path)
            }
            Job::UseSliderBodySample {
                file: diff_file,
                slider_times,
                sound,
                path,
            } => self.use_slider_body(slot, diff_file, slider_times, sound, path),
            Job::AuditionSliderSample { sample, set, sound } => {
                active(slot)?.audition_slider_sample(&sample, set, sound)?;
                Ok(None)
            }
            Job::BuildExport(request) => export_jobs::build_export(slot, request),
            Job::ReadDiff(file) => export_jobs::read_diff(slot, file),
            Job::WriteExport => {
                let result = active(slot)?.export()?;
                Ok(Some(Outcome::Exported(result)))
            }
            Job::RestoreBackup(id) => {
                let report = active(slot)?.restore_backup(&id)?;
                Ok(Some(Outcome::BackupRestored(report)))
            }
        }
    }
}

/// The presets of a SoundFont, for Channel settings (D-100).
pub(super) fn read_presets(path: &Path) -> Result<Vec<PresetInfo>, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    Ok(Font::read(&bytes).map_err(|e| e.to_string())?.presets())
}

pub(super) fn active(slot: &mut Option<Session>) -> Result<&mut Session, String> {
    slot.as_mut().ok_or_else(|| i18n::t("worker-no-project"))
}

/// Answers a job with a toast; `key` names its text (D-151).
fn said(key: &str) -> Reply {
    Ok(Some(Outcome::Notice(i18n::t(key))))
}
