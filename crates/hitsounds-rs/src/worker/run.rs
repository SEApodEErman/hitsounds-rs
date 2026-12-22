//! Runs one [`Job`] against the open session. Every arm of `State::run` is one thing the
//! interface can ask for.

use super::{
    Outcome,
    autosave::Autosave,
    drums_model::{model_script_folder, runtime_path, write_model_scripts},
    folders::{detect_skins_dir, detect_songs_dir},
    job::Job,
    snapshot::{map_notice, reload_summary, replaced_sample_fx},
    state::State,
};
use crate::{
    export_view::{ExportReview, LineDiff},
    i18n, theme,
};
use hs_core::{ChannelKind, ChannelProps, DiffProps, Edit, InstrumentSource, SampleSource};
use hs_session::keysounds::{Font, PresetInfo};
use hs_session::midi_import::ImportChange;
use hs_session::{Session, import, library_folders, recovery, separation};
use osu_format::{Hitsound, SampleSet};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

impl State {
    pub(super) fn run(
        &mut self,
        job: Job,
        slot: &mut Option<Session>,
    ) -> Result<Option<Outcome>, String> {
        let message = match job {
            Job::Create => {
                let mut dialog = self.dialog(&i18n::t("worker-dialog-mapset"));
                if let Some(songs) = self.songs_dir().0 {
                    dialog = dialog.set_directory(songs);
                }
                let Some(mapset) = dialog.pick_folder() else {
                    return Ok(None);
                };
                return self.create(slot, &mapset, None);
            }
            Job::CreateFrom(mapset) => return self.create(slot, &mapset, None),
            Job::CreateWithAudio {
                mapset,
                reference_diff,
                import_osu,
            } => {
                return match import_osu {
                    Some(osu) => {
                        self.create_and_import_hitsounds(slot, &mapset, &osu, Some(reference_diff))
                    }
                    None => self.create(slot, &mapset, Some(reference_diff)),
                };
            }
            Job::ImportHitsounds(path) => {
                let osu = match path {
                    Some(path) => path,
                    None => {
                        let mut dialog = self
                            .dialog(&i18n::t("worker-dialog-hitsounded-diff"))
                            .add_filter(i18n::t("worker-filter-osu"), &["osu"]);
                        if let Some(songs) = self.songs_dir().0 {
                            dialog = dialog.set_directory(songs);
                        }
                        let Some(osu) = dialog.pick_file() else {
                            return Ok(None);
                        };
                        osu
                    }
                };
                // Read it before making a project, so a file that can't be imported
                // leaves nothing behind.
                let (_source, dir) = hs_session::hitsound_import::read_source(&osu)?;
                // D-66: the .osu's own folder, or its one sibling copy of the same set.
                let mapset = match import::find_mapset(&dir) {
                    Some(dir) => dir,
                    None => {
                        let mut dialog =
                            self.dialog(&i18n::t("worker-dialog-mapset-for-hitsounds"));
                        if let Some(songs) = dir.parent() {
                            dialog = dialog.set_directory(songs);
                        }
                        let Some(dir) = dialog.pick_folder() else {
                            return Ok(None);
                        };
                        dir
                    }
                };
                if let Some(prompt) = self.multi_audio_prompt(&mapset, Some(&osu))? {
                    return Ok(Some(Outcome::ChooseAudio(prompt)));
                }
                return self.create_and_import_hitsounds(slot, &mapset, &osu, None);
            }
            Job::ChangeMapset => {
                let session = active(slot)?;
                let mut dialog = self.dialog(&i18n::t("worker-dialog-change-mapset"));
                if let Some(parent) = session.project.mapset_dir.parent() {
                    dialog = dialog.set_directory(parent);
                }
                let Some(dir) = dialog.pick_folder() else {
                    return Ok(None);
                };
                session.set_mapset(&dir)?;
                self.settings.touch_recent(
                    session.file(),
                    &session.project.name,
                    &session.project.mapset_dir,
                );
                "worker-mapset-changed"
            }
            Job::SetMapset(dir) => {
                let session = active(slot)?;
                session.set_mapset(&dir)?;
                self.settings.touch_recent(
                    session.file(),
                    &session.project.name,
                    &session.project.mapset_dir,
                );
                "worker-mapset-changed"
            }
            Job::Open => {
                let Some(file) = self
                    .dialog(&i18n::t("worker-dialog-open-project"))
                    .add_filter(i18n::t("worker-filter-project-file"), &["json"])
                    .pick_file()
                else {
                    return Ok(None);
                };
                return Ok(self
                    .open(slot, &file)?
                    .or_else(|| Some(Outcome::Notice(i18n::t("worker-project-opened")))));
            }
            Job::OpenRecent(file) => {
                return Ok(self
                    .open(slot, &file)?
                    .or_else(|| Some(Outcome::Notice(i18n::t("worker-project-opened")))));
            }
            Job::OpenRelocated { file, mapset } => {
                let mapset = match mapset {
                    Some(dir) => dir,
                    None => {
                        let mut dialog = self.dialog(&i18n::t("worker-dialog-relocate"));
                        if let Some(songs) = self.songs_dir().0 {
                            dialog = dialog.set_directory(songs);
                        }
                        let Some(dir) = dialog.pick_folder() else {
                            return Ok(None);
                        };
                        dir
                    }
                };
                self.open_relocated(slot, &file, &mapset)?;
                "worker-opened-relocated"
            }
            Job::Close => {
                *slot = None;
                self.waveform = None;
                self.guides = None;
                self.guide_cues = None;
                self.guide_objects = None;
                self.backups = None;
                self.diff_badges = None;
                self.midi_changed = Arc::default();
                "worker-project-closed"
            }
            Job::Recover(copy) => {
                let (file, project) = recovery::load(&copy)?;
                if let Some(outcome @ Outcome::MapsetMoved { .. }) = self.open(slot, &file)? {
                    // The copy stays, and is offered again once the project opens.
                    return Ok(Some(outcome));
                }
                active(slot)?.restore(project);
                // Its changes are in the project now, and this run's copy replaces it
                // when the job ends.
                if copy.parent() == self.recovery_dir.as_deref() {
                    let _ = std::fs::remove_file(&copy);
                }
                // The restored changes are this run's now: kept current, and removed
                // once saved or discarded.
                self.autosave = Autosave {
                    tracked: Some(file),
                    ours: true,
                    ..Autosave::default()
                };
                "worker-recovery-restored"
            }
            Job::DiscardRecovery(copy) => {
                if copy.parent() == self.recovery_dir.as_deref() {
                    let _ = std::fs::remove_file(&copy);
                }
                "worker-recovery-discarded"
            }
            Job::Shutdown { .. } => return Ok(None),
            Job::Save => {
                active(slot)?.save()?;
                "worker-project-saved"
            }
            Job::Refresh { automatic } => {
                active(slot)?.refresh()?;
                if automatic {
                    return Ok(None);
                }
                "worker-mapset-refreshed"
            }
            Job::ChooseSkin => {
                // D-161: start in <osu!>/Skins when an install is detected.
                let mut dialog = self.dialog(&i18n::t("worker-dialog-skin"));
                if let Some(dir) = detect_skins_dir() {
                    dialog = dialog.set_directory(dir);
                }
                let Some(path) = dialog.pick_folder() else {
                    return Ok(None);
                };
                self.skin(slot, Some(readable_dir(path)?))?;
                "worker-skin-set"
            }
            Job::ClearSkin => {
                self.skin(slot, None)?;
                "worker-skin-cleared"
            }
            Job::ChooseSongs => {
                let mut dialog = self.dialog(&i18n::t("worker-dialog-songs"));
                if let Some(dir) = self.songs_dir().0 {
                    dialog = dialog.set_directory(dir);
                }
                let Some(path) = dialog.pick_folder() else {
                    return Ok(None);
                };
                let path = readable_dir(path)?;
                self.change_settings(|settings| settings.set_songs_dir(Some(path)))?;
                "worker-songs-set"
            }
            Job::ClearSongs => {
                self.detected_songs = detect_songs_dir();
                self.change_settings(|settings| settings.set_songs_dir(None))?;
                if self.detected_songs.is_some() {
                    "worker-songs-detected"
                } else {
                    "worker-songs-cleared"
                }
            }
            Job::ChooseProjectsDir => {
                let mut dialog = self.dialog(&i18n::t("worker-dialog-projects"));
                if let Some(dir) = self
                    .settings
                    .value
                    .projects_dir
                    .clone()
                    .or_else(dirs::document_dir)
                {
                    dialog = dialog.set_directory(dir);
                }
                let Some(path) = dialog.pick_folder() else {
                    return Ok(None);
                };
                let path = readable_dir(path)?;
                if self
                    .songs_dir()
                    .0
                    .is_some_and(|songs| is_under(&path, &songs))
                {
                    return Err(i18n::t("worker-projects-in-songs"));
                }
                self.change_settings(|settings| settings.set_projects_dir(Some(path)))?;
                "worker-projects-set"
            }
            Job::ClearProjectsDir => {
                self.change_settings(|settings| settings.set_projects_dir(None))?;
                "worker-projects-cleared"
            }
            Job::AddLibrary => {
                let Some(path) = self.dialog(&i18n::t("worker-dialog-library")).pick_folder()
                else {
                    return Ok(None);
                };
                let path = readable_dir(path)?;
                // D-195: a whole drive or the home folder is asked about first. The
                // picked folder is canonical, so the home folder is too (a symlinked
                // `/home` would otherwise slip past).
                let home = dirs::home_dir().is_some_and(|home| {
                    let home = home.canonicalize().unwrap_or(home);
                    hs_core::paths::host_key(&home) == hs_core::paths::host_key(&path)
                });
                if home || crate::platform::is_drive_root(&path) {
                    // Shown as the user knows it, without the `\\?\` `canonicalize` adds.
                    let path =
                        PathBuf::from(hs_core::paths::strip_verbatim(&path.to_string_lossy()));
                    return Ok(Some(Outcome::ConfirmLibrary { path, home }));
                }
                self.change_settings(|settings| settings.add_library(&path))?;
                "worker-library-added"
            }
            Job::AddLibraryFolder(path) => {
                let path = readable_dir(path)?;
                self.change_settings(|settings| settings.add_library(&path))?;
                "worker-library-added"
            }
            Job::RemoveLibrary(path) => {
                self.change_settings(|settings| settings.remove_library(&path))?;
                "worker-library-removed"
            }
            Job::ForgetLibraryRecent(path) => {
                self.change_settings(|settings| settings.forget_library_recent(path.as_deref()))?;
                return Ok(None);
            }
            Job::ToggleFavourite(path) => {
                self.change_settings(|settings| settings.toggle_library_favourite(&path))?;
                return Ok(None);
            }
            Job::ForgetRecent(path) => {
                self.change_settings(|settings| settings.forget_recent(&path))?;
                "worker-recent-removed"
            }
            Job::ReduceMotion(value) => {
                self.change_settings(|settings| settings.set_reduce_motion(value))?;
                return Ok(None);
            }
            Job::UpdateChecks(on) => {
                self.change_settings(|settings| settings.set_update_checks(on))?;
                return Ok(None);
            }
            Job::KeepPitch(on) => {
                // Apply first: a failed save still changes what you hear.
                if let Some(session) = slot {
                    session.set_keep_pitch(on)?;
                }
                self.change_settings(|settings| settings.set_keep_pitch(on))?;
                return Ok(None);
            }
            Job::PlainClickVolume(on) => {
                self.change_settings(|settings| settings.set_plain_click_volume(on))?;
                return Ok(None);
            }
            Job::OverviewLockPlayhead(on) => {
                self.change_settings(|settings| settings.set_overview_lock_playhead(on))?;
                return Ok(None);
            }
            Job::SetClashWarnings(on) => {
                // Not in `changes_project_view`'s list, so the layer is rebuilt.
                self.change_settings(|settings| settings.set_set_clash_warnings(on))?;
                return Ok(None);
            }
            Job::Keybinds(keybinds) => {
                self.change_settings(|settings| settings.set_keybinds(keybinds))?;
                return Ok(None);
            }
            Job::UiScale(value) => {
                self.change_settings(|settings| settings.set_ui_scale(value))?;
                return Ok(None);
            }
            Job::Language(tag) => {
                self.change_settings(|settings| settings.set_language(tag))?;
                return Ok(None);
            }
            Job::Levels(levels) => {
                // Apply first: a failed save still changes what you hear.
                if let Some(session) = slot {
                    session.set_levels(&levels)?;
                }
                self.change_settings(|settings| settings.set_levels(levels))?;
                return Ok(None);
            }
            Job::ImportStem => {
                let Some(path) = self
                    .dialog(&i18n::t("worker-dialog-stem"))
                    .add_filter(
                        i18n::t("worker-filter-audio"),
                        &["wav", "ogg", "mp3", "flac"],
                    )
                    .pick_file()
                else {
                    return Ok(None);
                };
                active(slot)?.import_audio(&path, true)?;
                "worker-stem-imported"
            }
            Job::RemoveStem => {
                active(slot)?.edit(&Edit::SetStem {
                    path: None,
                    origin: None,
                })?;
                "worker-stem-cleared"
            }
            Job::ChooseModel(path) => {
                let path = match path {
                    Some(path) => path,
                    None => {
                        let mut dialog = self
                            .dialog(&i18n::t("worker-dialog-model"))
                            .add_filter(i18n::t("worker-filter-onnx"), &["onnx"]);
                        if let Some(dir) = self
                            .settings
                            .value
                            .separation_model
                            .as_deref()
                            .and_then(Path::parent)
                        {
                            dialog = dialog.set_directory(dir);
                        }
                        let Some(path) = dialog.pick_file() else {
                            return Ok(None);
                        };
                        path
                    }
                };
                separation::check_model(&path, &runtime_path())?;
                self.change_settings(|settings| settings.set_separation_model(Some(path)))?;
                "worker-model-ready"
            }
            Job::MakeModelScript => {
                let folder = model_script_folder().ok_or_else(|| i18n::t("worker-no-app-data"))?;
                let script = write_model_scripts(&folder).map_err(|detail| {
                    i18n::tf("worker-model-script-failed", &[("detail", detail.into())])
                })?;
                crate::platform::reveal(&script);
                return Ok(Some(Outcome::Notice(crate::shortcuts::t(
                    "worker-model-script",
                ))));
            }
            Job::ClearModel => {
                self.change_settings(|settings| settings.set_separation_model(None))?;
                "worker-model-cleared"
            }
            Job::Separate => {
                let model = self
                    .settings
                    .value
                    .separation_model
                    .clone()
                    .ok_or_else(|| i18n::t("worker-model-missing"))?;
                let request = active(slot)?.separation_request(&model, &runtime_path())?;
                return Ok(Some(Outcome::Separate(Box::new(request))));
            }
            Job::ApplySeparation(stem) => {
                active(slot)?.apply_separation(&stem)?;
                let key = match (stem.reused, stem.scaled_db.is_some()) {
                    (true, false) => "worker-stem-reused",
                    (true, true) => "worker-stem-reused-quieter",
                    (false, false) => "worker-stem-separated",
                    (false, true) => "worker-stem-separated-quieter",
                };
                // One decimal, as a string: Fluent would drop a trailing ".0".
                let db = format!("{:.1}", -stem.scaled_db.unwrap_or_default());
                let text = i18n::tf(key, &[("db", db.into())]);
                return Ok(Some(Outcome::Notice(text)));
            }
            Job::Fallback(channel) => {
                active(slot)?.edit(&Edit::SetFallback { channel })?;
                return Ok(None);
            }
            Job::History { redo } => {
                active(slot)?.step_history(redo);
                return Ok(None);
            }
            Job::Monitor(monitor) => {
                active(slot)?.set_monitor(monitor)?;
                return Ok(None);
            }
            Job::SelectLayer(file) => {
                active(slot)?.select_diff(file)?;
                return Ok(None);
            }
            Job::Edit(edit) => {
                active(slot)?.edit(&edit)?;
                return Ok(None);
            }
            Job::AddChannel => {
                let session = active(slot)?;
                let id = session.project.next_channel_id;
                add_channel(
                    session,
                    i18n::tf("worker-channel-name", &[("id", id.into())]),
                    SampleSource::SkinDefault,
                )?;
                return Ok(Some(Outcome::SelectChannel(id)));
            }
            Job::AddStarterKit => {
                let session = active(slot)?;
                let first = session.project.next_channel_id;
                // D-155: colours the project doesn't use yet come first, so the kit stays distinct.
                let taken: Vec<String> = session
                    .project
                    .channels
                    .iter()
                    .map(|c| c.color.to_ascii_lowercase())
                    .collect();
                let (free, used): (Vec<&str>, Vec<&str>) = theme::CHANNEL_COLORS
                    .iter()
                    .copied()
                    .partition(|c| !taken.contains(&c.to_ascii_lowercase()));
                let colors = free.into_iter().chain(used);
                let edits = hs_core::channel::starter_drum_kit()
                    .into_iter()
                    .zip(colors)
                    .enumerate()
                    .map(|(offset, (starter, color))| {
                        let mut edit = new_channel(
                            first + offset as u32,
                            starter.name.to_owned(),
                            SampleSource::SkinDefault,
                            (starter.sample_set, starter.hitsound),
                        );
                        if let Edit::AddChannel { props, .. } = &mut edit {
                            props.color = color.into();
                        }
                        edit
                    })
                    .collect();
                session.edit(&Edit::Batch { edits })?;
                return Ok(Some(Outcome::SelectChannel(first)));
            }
            Job::UseSample { channel, path } => {
                let file = match path {
                    Some(path) => path,
                    None => {
                        let Some(path) = self
                            .dialog(&i18n::t("worker-dialog-channel-sample"))
                            .add_filter(
                                i18n::t("worker-filter-audio"),
                                &["wav", "ogg", "mp3", "flac"],
                            )
                            .pick_file()
                        else {
                            return Ok(None);
                        };
                        path
                    }
                };
                let session = active(slot)?;
                let target = channel
                    .map(|id| {
                        session
                            .project
                            .channel(id)
                            .map(|c| (id, ChannelProps::from(c)))
                            .ok_or_else(|| i18n::t("worker-channel-gone"))
                    })
                    .transpose()?;
                // D-45: only copy a library file when it is assigned to a channel.
                let path = session.import_audio(&file, false)?;
                self.settings.touch_library_recent(&file);
                let trimmed = session.take_trimmed();
                let sample = SampleSource::File { path };
                let id = if let Some((id, mut props)) = target {
                    props.sample = sample;
                    props.sample_fx = replaced_sample_fx(props.sample_fx); // D-203
                    session.edit(&Edit::SetChannel { id, props })?;
                    id
                } else {
                    let id = session.project.next_channel_id;
                    let name = file.file_stem().map_or_else(
                        || i18n::tf("worker-channel-name", &[("id", id.into())]),
                        |name| name.to_string_lossy().into_owned(),
                    );
                    // D-156: a new channel starts in the slot its file name suggests.
                    let slot = hs_core::channel::infer_slot(&file);
                    session.edit(&new_channel(id, name, sample, slot))?;
                    id
                };
                // D-189: a trim is said, so a sound that lost a wanted tail can be
                // chosen again whole.
                return Ok(Some(match trimmed {
                    Some(trimmed) => Outcome::Selected {
                        id,
                        notice: Some(trimmed_notice(&trimmed)),
                    },
                    None => Outcome::SelectChannel(id),
                }));
            }
            Job::UseSampleWhole(id) => {
                let Some(file) = self
                    .dialog(&i18n::t("worker-dialog-channel-sample-whole"))
                    .add_filter(
                        i18n::t("worker-filter-audio"),
                        &["wav", "ogg", "mp3", "flac"],
                    )
                    .pick_file()
                else {
                    return Ok(None);
                };
                let session = active(slot)?;
                let mut props = session
                    .project
                    .channel(id)
                    .map(ChannelProps::from)
                    .ok_or_else(|| i18n::t("worker-channel-gone"))?;
                let path = session.import_audio_whole(&file)?;
                self.settings.touch_library_recent(&file);
                props.sample = SampleSource::File { path };
                props.sample_fx = replaced_sample_fx(props.sample_fx); // D-203
                session.edit(&Edit::SetChannel { id, props })?;
                return Ok(Some(Outcome::SelectChannel(id)));
            }
            Job::AuditionFile(path) => {
                active(slot)?.audition_file(&path)?;
                return Ok(None);
            }
            Job::AuditionKit(path) => {
                let middle_c = self.settings.kit_middle_c(&path);
                active(slot)?.audition_kit(&path, middle_c)?;
                return Ok(None);
            }
            Job::AuditionChannel(id) => {
                active(slot)?.audition(id)?;
                return Ok(None);
            }
            Job::ImportDefaultHitnormal(path) => {
                let file = match path {
                    Some(path) => path,
                    None => {
                        let Some(path) = self
                            .dialog(&i18n::t("worker-dialog-default-hitnormal"))
                            .add_filter(
                                i18n::t("worker-filter-audio"),
                                &["wav", "ogg", "mp3", "flac"],
                            )
                            .pick_file()
                        else {
                            return Ok(None);
                        };
                        self.trust([&path], slot);
                        path
                    }
                };
                // D-202: copied and trimmed, and with no fallback set, empty objects
                // play it too, as one undo step.
                let session = active(slot)?;
                session.import_default_hitnormal(&file)?;
                let trimmed = session.take_trimmed();
                self.settings.touch_library_recent(&file);
                return Ok(trimmed.map(|t| Outcome::Notice(trimmed_notice(&t))));
            }
            Job::AuditionDefaultHitnormal => {
                active(slot)?.audition_default_hitnormal()?;
                return Ok(None);
            }
            // D-206: through the export's packing, as the song's preview is (D-26).
            Job::StartPatternLoop(pattern, at) => {
                active(slot)?.start_pattern_loop(pattern, at)?;
                return Ok(None);
            }
            Job::StopPatternLoop => {
                active(slot)?.stop_pattern_loop();
                return Ok(None);
            }
            Job::AuditionNote {
                channel,
                key,
                length,
            } => {
                active(slot)?.audition_note(channel, key, length)?;
                return Ok(None);
            }
            Job::UseKit { channel, path } => {
                let Some(path) =
                    path.or_else(|| self.dialog(&i18n::t("worker-dialog-kit")).pick_folder())
                else {
                    return Ok(None);
                };
                let middle_c = self.settings.kit_middle_c(&path);
                let session = active(slot)?;
                let color = theme::channel_default(session.project.next_channel_id);
                let (id, scan) = session.use_kit(channel, &path, middle_c, color)?;
                self.settings.touch_library_recent(&path);
                // Keys, not files: a key in two length variants is still one key.
                let keys = scan
                    .kit
                    .variants
                    .iter()
                    .flat_map(|v| v.keys.keys())
                    .collect::<std::collections::BTreeSet<_>>()
                    .len();
                let mut text = i18n::tf(
                    if scan.kit.variants.len() > 1 {
                        "worker-kit-loaded-variants"
                    } else {
                        "worker-kit-loaded"
                    },
                    &[
                        ("count", keys.into()),
                        ("kit", scan.kit.name.as_str().into()),
                        ("variants", scan.kit.variants.len().into()),
                    ],
                );
                if !scan.duplicates.is_empty() {
                    text = i18n::tf(
                        "worker-kit-duplicates",
                        &[
                            ("loaded", text.into()),
                            ("count", scan.duplicates.len().into()),
                        ],
                    );
                }
                // D-189: an MP3 or FLAC key keeps its name, so it can't become a
                // trimmed WAV and is copied with any silence it has (D-180).
                let whole = scan
                    .kit
                    .variants
                    .iter()
                    .flat_map(|v| v.keys.values())
                    .filter(|name| {
                        let name = name.to_ascii_lowercase();
                        name.ends_with(".mp3") || name.ends_with(".flac")
                    })
                    .count();
                if whole > 0 {
                    text = i18n::tf(
                        "worker-kit-untrimmed",
                        &[("loaded", text.into()), ("count", whole.into())],
                    );
                }
                return Ok(Some(Outcome::Selected {
                    id,
                    notice: Some(text),
                }));
            }
            Job::ImportMidi(path) => {
                let Some(path) = path.or_else(|| {
                    self.dialog(&i18n::t("worker-dialog-midi"))
                        .add_filter("MIDI", &["mid", "midi"])
                        .pick_file()
                }) else {
                    return Ok(None);
                };
                let picked = self.picked.take();
                self.trust(picked, slot);
                let session = active(slot)?;
                session.begin_import(&path, theme::channel_default)?;
                // §12.9: the last mapping used applies where its keys match.
                if let Some(map) = self.settings.last_midi_map().cloned() {
                    let settings = &self.settings;
                    let problems =
                        session.apply_midi_map(&map, &|dir| settings.kit_middle_c(dir))?;
                    return Ok(map_notice(&map.name, &problems));
                }
                return Ok(None);
            }
            Job::SaveMidiMap(name) => {
                let name = name.trim().to_owned();
                if name.is_empty() {
                    return Err(i18n::t("worker-map-needs-name"));
                }
                let session = active(slot)?;
                let pending = session
                    .import
                    .as_mut()
                    .ok_or_else(|| i18n::t("worker-no-midi-import"))?;
                let map = pending.to_map(&name, &session.project);
                pending.map = Some(name.clone());
                self.settings.save_midi_map(map)?;
                return Ok(Some(Outcome::Notice(i18n::tf(
                    "worker-map-saved",
                    &[("name", name.as_str().into())],
                ))));
            }
            Job::UseMidiMap(name) => {
                let session = active(slot)?;
                self.settings.use_midi_map(name.as_deref())?;
                let Some(map) = name
                    .as_deref()
                    .and_then(|n| self.settings.value.midi_maps.iter().find(|m| m.name == n))
                    .cloned()
                else {
                    session.clear_midi_map()?;
                    return Ok(None);
                };
                let settings = &self.settings;
                let problems = session.apply_midi_map(&map, &|dir| settings.kit_middle_c(dir))?;
                return Ok(map_notice(&map.name, &problems));
            }
            Job::MidiImport(change) => {
                active(slot)?.change_import(change)?;
                return Ok(None);
            }
            Job::MidiSample { source, path } => {
                // D-45: a library file is copied once it is used.
                active(slot)?.import_sample(source, &path)?;
                self.settings.touch_library_recent(&path);
                return Ok(None);
            }
            Job::MidiKit { source, path } => {
                let middle_c = self.settings.kit_middle_c(&path);
                let session = active(slot)?;
                let mut scan = hs_session::keysounds::scan_kit(&path, middle_c)?;
                scan.kit.name =
                    hs_session::keysounds::unique_kit_name(&session.project, &scan.kit.name, &path);
                let choice = session
                    .import
                    .as_ref()
                    .and_then(|p| p.with_instrument(source, InstrumentSource::Kit(scan.kit)))
                    .ok_or_else(|| i18n::t("midi-drop-kit-instrument"))?;
                session.change_import(ImportChange::Row { source, choice })?;
                // Only a kit that was taken goes into Recent (D-198).
                self.settings.touch_library_recent(&path);
                return Ok(None);
            }
            Job::MidiSoundFont {
                source,
                path,
                bank,
                preset,
            } => {
                let session = active(slot)?;
                let (preset, _) = hs_session::keysounds::soundfont_source(&path, bank, preset)?;
                let choice = session
                    .import
                    .as_ref()
                    .and_then(|p| p.with_instrument(source, InstrumentSource::SoundFont(preset)))
                    .ok_or_else(|| i18n::t("worker-pick-preset-row"))?;
                session.change_import(ImportChange::Row { source, choice })?;
                return Ok(None);
            }
            Job::CheckMidiLinks => {
                let changed = active(slot)?.check_links();
                return Ok((!changed.is_empty()).then_some(Outcome::LinksChanged(changed)));
            }
            Job::ReloadMidi(index) => {
                let session = active(slot)?;
                let reports = match index {
                    Some(index) => vec![session.reload_link(index)?],
                    None => {
                        let changed: Vec<usize> =
                            session.check_links().iter().map(|r| r.index).collect();
                        if changed.is_empty() {
                            return Ok(Some(Outcome::Notice(i18n::t("worker-no-link-changed"))));
                        }
                        let mut done = Vec::new();
                        for index in changed {
                            done.push(session.reload_link(index)?);
                        }
                        done
                    }
                };
                let text: Vec<String> = reports.iter().map(|r| reload_summary(r, false)).collect();
                return Ok(Some(Outcome::Notice(text.join("\n"))));
            }
            Job::EditMidiLink(index) => {
                active(slot)?.edit_link(index, theme::channel_default)?;
                return Ok(None);
            }
            Job::UnlinkMidi(index) => {
                let session = active(slot)?;
                let name = session
                    .project
                    .midi_links
                    .get(index)
                    .and_then(|l| l.path.file_name())
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                session.unlink(index)?;
                return Ok(Some(Outcome::Notice(i18n::tf(
                    "worker-unlinked",
                    &[("name", name.into())],
                ))));
            }
            Job::CommitMidi => {
                let added = active(slot)?.commit_import()?;
                return Ok(Some(Outcome::SelectHits {
                    hits: added,
                    notice: None,
                }));
            }
            Job::CancelMidi => {
                active(slot)?.cancel_import();
                return Ok(None);
            }
            Job::HitsoundImport(path) => {
                let start_dir = active(slot)?.project.mapset_dir.clone();
                let Some(path) = path.or_else(|| {
                    self.dialog(&i18n::t("worker-dialog-hitsound-import"))
                        .add_filter(i18n::t("worker-filter-osu"), &["osu"])
                        .set_directory(&start_dir)
                        .pick_file()
                }) else {
                    return Ok(None);
                };
                let picked = self.picked.take();
                self.trust(picked, slot);
                // Validate and replace in one step so a bad .osu keeps any open import.
                active(slot)?.begin_hitsound_import(&path, theme::channel_default)?;
                return Ok(None);
            }
            Job::HsImport(change) => {
                active(slot)?.change_hitsound_import(change)?;
                return Ok(None);
            }
            Job::HsAudition(row) => {
                active(slot)?.audition_import_row(row)?;
                return Ok(None);
            }
            Job::HsAuditionInstrument(id) => {
                active(slot)?.audition_import_instrument(id)?;
                return Ok(None);
            }
            Job::HsAuditionMix { file, rebuilt } => {
                active(slot)?.audition_import_mix(&file, rebuilt)?;
                return Ok(None);
            }
            Job::CommitHs => {
                let session = active(slot)?;
                let (inst_count, chan_count) = session.hs_import.as_ref().map_or((0, 0), |p| {
                    let insts = p.plan.instruments.iter().filter(|i| !i.skipped).count();
                    let new_total = p.new_ids(&session.project).len();
                    (insts, new_total.saturating_sub(insts))
                });
                let added = session.commit_hitsound_import()?;
                let notice = if inst_count > 0 && chan_count > 0 {
                    Some(i18n::tf(
                        "worker-hs-imported-both",
                        &[
                            ("instruments", inst_count.into()),
                            ("channels", chan_count.into()),
                        ],
                    ))
                } else if inst_count > 0 {
                    Some(i18n::tf(
                        "worker-hs-imported-instruments",
                        &[("instruments", inst_count.into())],
                    ))
                } else {
                    None
                };
                return Ok(Some(Outcome::SelectHits {
                    hits: added,
                    notice,
                }));
            }
            Job::CancelHs => {
                active(slot)?.cancel_hitsound_import();
                return Ok(None);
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
                return Ok(Some(Outcome::SelectChannel(id)));
            }
            Job::KitMiddleC { channel, middle_c } => {
                let library = active(slot)?.set_kit_middle_c(channel, middle_c)?;
                self.settings.set_kit_middle_c(&library, middle_c)?;
                return Ok(None);
            }
            Job::AddSoundFont(target) => {
                let Some(path) = self
                    .dialog(&i18n::t("worker-dialog-soundfont"))
                    .add_filter("SoundFont", &["sf2"])
                    .pick_file()
                else {
                    return Ok(None);
                };
                self.settings.add_soundfont(&path)?;
                if let Some(target) = target {
                    return Ok(Some(Outcome::PickPreset { path, target }));
                }
                "worker-soundfont-added"
            }
            Job::RemoveSoundFont(path) => {
                self.settings.remove_soundfont(&path)?;
                "worker-soundfont-removed"
            }
            Job::AddToLibrary { folder, files } => {
                // D-124: only into a library folder, never anywhere else on disk.
                let folder = folder
                    .canonicalize()
                    .map_err(|e| format!("{}: {e}", folder.display()))?;
                if !self
                    .settings
                    .value
                    .library
                    .iter()
                    .any(|root| is_under(&folder, root))
                {
                    return Err(i18n::t("worker-not-in-library"));
                }
                let added = library_folders::add_files(&folder, &files)?;
                // D-195: the app's scanner re-reads just this folder, so the paths go
                // back as the library has them, not as `canonicalize` gave them.
                let roots = &self.settings.value.library;
                let plain = |path: &Path| as_library_has_it(path, roots);
                return Ok(Some(Outcome::LibraryAdded {
                    notice: added_notice(&added, &plain(&folder)),
                    show: added
                        .copied
                        .first()
                        .or(added.present.first())
                        .map(|p| plain(p)),
                    folder: plain(&folder),
                }));
            }
            Job::NewChannels(files) => {
                let audio_files: Vec<PathBuf> = files
                    .into_iter()
                    .filter(|f| f.is_file() && library_folders::is_audio(f))
                    .collect();
                if audio_files.is_empty() {
                    return Err(i18n::t("worker-choose-audio"));
                }
                let session = active(slot)?;
                let first = session.project.next_channel_id;
                let mut edits = Vec::new();
                let mut trimmed = Vec::new();
                for (offset, file) in audio_files.iter().enumerate() {
                    // D-45: a sample is copied into the project when a channel uses it.
                    let path = session.import_audio(file, false)?;
                    self.settings.touch_library_recent(file);
                    trimmed.extend(session.take_trimmed());
                    let id = first + offset as u32;
                    let name = file.file_stem().map_or_else(
                        || i18n::tf("worker-channel-name", &[("id", id.into())]),
                        |name| name.to_string_lossy().into_owned(),
                    );
                    let slot = hs_core::channel::infer_slot(file);
                    edits.push(new_channel(id, name, SampleSource::File { path }, slot));
                }
                session.edit(&Edit::Batch { edits })?;
                // D-189: what the loads trimmed, named when it was one file.
                let notice = match trimmed.as_slice() {
                    [] => None,
                    [one] => Some(trimmed_notice(one)),
                    many => Some(i18n::tf(
                        "worker-samples-trimmed",
                        &[("count", many.len().into())],
                    )),
                };
                return Ok(Some(match notice {
                    Some(notice) => Outcome::Selected {
                        id: first,
                        notice: Some(notice),
                    },
                    None => Outcome::SelectChannel(first),
                }));
            }
            Job::UseSliderDefaultSample { sound, set, path } => {
                let file = match path {
                    Some(path) => path,
                    None => {
                        let Some(path) = self
                            .dialog(&i18n::t("worker-dialog-slider-sample"))
                            .add_filter(
                                i18n::t("worker-filter-audio"),
                                &["wav", "ogg", "mp3", "flac"],
                            )
                            .pick_file()
                        else {
                            return Ok(None);
                        };
                        self.trust([&path], slot);
                        path
                    }
                };
                let session = active(slot)?;
                let rel = session.import_slider_sample(&file)?;
                let mut export = session.project.export.clone();
                let group = export.slider_samples.for_sound_mut(sound);
                let prev_vol = match set {
                    None => match &group.all {
                        hs_core::SliderSample::File { volume, .. } => *volume,
                        _ => 1.0,
                    },
                    Some(s) => match group.get(s) {
                        Some(hs_core::SliderSample::File { volume, .. }) => *volume,
                        _ => 1.0,
                    },
                };
                let next = hs_core::SliderSample::File {
                    path: rel,
                    volume: prev_vol,
                };
                match set {
                    None => group.all = next,
                    Some(s) => group.set(s, Some(next)),
                }
                session.edit(&Edit::SetExport { export })?;
                return Ok(None);
            }
            Job::UseSliderBodySample {
                file: diff_file,
                slider_times,
                sound,
                path,
            } => {
                if slider_times.is_empty() {
                    return Ok(None);
                }
                let picked = match path {
                    Some(path) => path,
                    None => {
                        let Some(path) = self
                            .dialog(&i18n::t("worker-dialog-slider-body-sample"))
                            .add_filter(
                                i18n::t("worker-filter-audio"),
                                &["wav", "ogg", "mp3", "flac"],
                            )
                            .pick_file()
                        else {
                            return Ok(None);
                        };
                        self.trust([&path], slot);
                        path
                    }
                };
                let session = active(slot)?;
                let rel = session.import_slider_sample(&picked)?;
                let diff = session
                    .project
                    .diff(&diff_file)
                    .ok_or_else(|| i18n::t("worker-diff-gone"))?;
                let times: std::collections::BTreeSet<hs_core::Ms> =
                    slider_times.into_iter().collect();
                let mut removals: Vec<usize> = Vec::new();
                let mut additions: Vec<hs_core::Override> = Vec::new();
                for &slider_time in &times {
                    let prev = diff
                        .overrides
                        .iter()
                        .enumerate()
                        .rev()
                        .find_map(|(i, o)| match o {
                            hs_core::Override::SliderBody {
                                slider_time: t,
                                sample_set,
                                whistle,
                                slide,
                                whistle_sample,
                            } if *t == slider_time => Some((
                                i,
                                *sample_set,
                                *whistle,
                                slide.clone(),
                                whistle_sample.clone(),
                            )),
                            _ => None,
                        });
                    let (sample_set, mut whistle, mut slide, mut whistle_sample) =
                        if let Some((idx, set, w, s, ws)) = prev {
                            removals.push(idx);
                            (set, w, s, ws)
                        } else {
                            (SampleSet::Auto, false, None, None)
                        };
                    match sound {
                        hs_core::packing::SliderSound::Whistle => {
                            let vol = match &whistle_sample {
                                Some(hs_core::SliderSample::File { volume, .. }) => *volume,
                                _ => 1.0,
                            };
                            whistle = true;
                            whistle_sample = Some(hs_core::SliderSample::File {
                                path: rel.clone(),
                                volume: vol,
                            });
                        }
                        _ => {
                            let vol = match &slide {
                                Some(hs_core::SliderSample::File { volume, .. }) => *volume,
                                _ => 1.0,
                            };
                            slide = Some(hs_core::SliderSample::File {
                                path: rel.clone(),
                                volume: vol,
                            });
                        }
                    }
                    additions.push(hs_core::Override::SliderBody {
                        slider_time,
                        sample_set,
                        whistle,
                        slide,
                        whistle_sample,
                    });
                }
                removals.sort_unstable_by(|a, b| b.cmp(a));
                let mut edits: Vec<Edit> = removals
                    .into_iter()
                    .map(|index| Edit::RemoveOverride {
                        file: diff_file.clone(),
                        index,
                    })
                    .collect();
                edits.extend(additions.into_iter().map(|value| Edit::AddOverride {
                    file: diff_file.clone(),
                    value,
                }));
                session.edit(&Edit::Batch { edits })?;
                return Ok(None);
            }
            Job::AuditionSliderSample { sample, set, sound } => {
                active(slot)?.audition_slider_sample(&sample, set, sound)?;
                return Ok(None);
            }
            Job::BuildExport(request) => {
                let session = active(slot)?;
                let mut export = request.settings;
                // Project settings owns these (D-78, D-142); the export page only shows them.
                export.default_hitnormal = session.project.export.default_hitnormal.clone();
                export.slider_samples = session.project.export.slider_samples.clone();
                let mut edits = vec![Edit::SetExport { export }];
                // D-94: the export view's include switches are the difficulties' own.
                for (file, enabled) in request.included {
                    if let Some(profile) = session.project.diff(&file)
                        && profile.enabled != enabled
                    {
                        let mut props = DiffProps::from(profile);
                        props.enabled = enabled;
                        edits.push(Edit::SetDiff { file, props });
                    }
                }
                session.edit(&Edit::Batch { edits })?;
                return Ok(Some(Outcome::ExportPreview(Box::new(ExportReview::new(
                    session.plan_export(),
                )))));
            }
            Job::ReadDiff(file) => {
                let diff = active(slot)?
                    .pending_export()?
                    .diffs
                    .iter()
                    .find(|diff| diff.file == file)
                    .ok_or_else(|| i18n::t("worker-diff-not-in-preview"))?;
                return Ok(Some(Outcome::ExportDiff(LineDiff::new(diff))));
            }
            Job::WriteExport => {
                let result = active(slot)?.export()?;
                return Ok(Some(Outcome::Exported(result)));
            }
            Job::RestoreBackup(id) => {
                let report = active(slot)?.restore_backup(&id)?;
                return Ok(Some(Outcome::BackupRestored(report)));
            }
        };
        // The arms above name a Fluent message (D-151).
        Ok(Some(Outcome::Notice(i18n::t(message))))
    }
}

/// The presets of a SoundFont, for Channel settings (D-100).
pub(super) fn read_presets(path: &Path) -> Result<Vec<PresetInfo>, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    Ok(Font::read(&bytes).map_err(|e| e.to_string())?.presets())
}

fn add_channel(session: &mut Session, name: String, sample: SampleSource) -> Result<(), String> {
    let id = session.project.next_channel_id;
    session.edit(&new_channel(
        id,
        name,
        sample,
        (SampleSet::Soft, Hitsound::Normal),
    ))
}

/// What D-124's copy did, in words.
pub(super) fn added_notice(added: &library_folders::Added, folder: &Path) -> String {
    let folder = folder.file_name().map_or_else(
        || folder.display().to_string(),
        |n| n.to_string_lossy().into(),
    );
    let name = |path: &PathBuf| {
        path.file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    };
    let mut parts = Vec::new();
    match added.copied.as_slice() {
        [] => {}
        [one] => parts.push(i18n::tf(
            "worker-copied-one",
            &[
                ("file", name(one).into()),
                ("folder", folder.as_str().into()),
            ],
        )),
        many => parts.push(i18n::tf(
            "worker-copied-many",
            &[
                ("count", many.len().into()),
                ("folder", folder.as_str().into()),
            ],
        )),
    }
    match added.present.as_slice() {
        [] => {}
        [one] => parts.push(i18n::tf(
            "worker-present-one",
            &[("file", name(one).into())],
        )),
        many => parts.push(i18n::tf(
            "worker-present-many",
            &[("count", many.len().into())],
        )),
    }
    if added.skipped > 0 {
        parts.push(i18n::tf(
            "worker-skipped-not-audio",
            &[("count", added.skipped.into())],
        ));
    }
    if parts.is_empty() {
        return i18n::t("worker-nothing-to-copy");
    }
    parts.join(" · ")
}

/// A new sample channel with the default look.
/// What a sample load trimmed, in words (D-189): `Loaded kick.wav (trimmed 14 ms start,
/// 120 ms tail)`.
fn trimmed_notice(trimmed: &hs_session::Trimmed) -> String {
    let ms = |ms: f64| ms.round() as u64;
    i18n::tf(
        "worker-sample-trimmed",
        &[
            ("file", trimmed.name.as_str().into()),
            ("start", ms(trimmed.cut.start_ms).into()),
            ("end", ms(trimmed.cut.end_ms).into()),
        ],
    )
}

fn new_channel(id: u32, name: String, sample: SampleSource, slot: (SampleSet, Hitsound)) -> Edit {
    Edit::AddChannel {
        props: ChannelProps {
            name,
            color: theme::channel_default(id).into(),
            sample_set: slot.0,
            hitsound: slot.1,
            sample,
            volume: 1.0,
            sample_fx: hs_core::SampleFx::default(),
            stacked: Default::default(),
            kind: ChannelKind::Sample,
            instrument: None,
        },
        index: None,
        events: Vec::new(),
        notes: Vec::new(),
    }
}

pub(super) fn active(slot: &mut Option<Session>) -> Result<&mut Session, String> {
    slot.as_mut().ok_or_else(|| i18n::t("worker-no-project"))
}

/// `<dir>/<name>.hsproj`, or `<name> (2).hsproj` and so on when that is taken. Characters
/// Windows forbids in file names become `_`.
pub(super) fn free_project_path(dir: &Path, name: &str) -> PathBuf {
    let clean: String = name
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let clean = clean.trim_end_matches(['.', ' ']);
    let clean = if clean.is_empty() {
        "New project"
    } else {
        clean
    };
    (1..)
        .map(|n| match n {
            1 => dir.join(format!("{clean}.hsproj")),
            n => dir.join(format!("{clean} ({n}).hsproj")),
        })
        .find(|path| !path.exists())
        .expect("some numbered name is free")
}

fn readable_dir(path: PathBuf) -> Result<PathBuf, String> {
    let result = path
        .canonicalize()
        .and_then(|dir| std::fs::read_dir(&dir).map(|_| dir));
    result.map_err(|e| {
        i18n::tf(
            "worker-folder-unreadable",
            &[
                ("folder", path.display().to_string().into()),
                ("detail", e.to_string().into()),
            ],
        )
    })
}

/// Whether `child` is `parent` or inside it, resolving symlinks and `..` first. The
/// comparison itself is `hs_core::paths::is_under` (D-165).
pub(super) fn is_under(child: &Path, parent: &Path) -> bool {
    let resolve = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    hs_core::paths::is_under(&resolve(child), &resolve(parent))
}

/// `path`, a canonical path inside a library folder, spelled under the library root it
/// is in as the settings hold that root (D-195). `canonicalize` resolves symlinks, such
/// as macOS's `/var` to `/private/var`, and on Windows adds `\\?\`, and the scanner
/// matches the folder against its roots as written.
pub(super) fn as_library_has_it(path: &Path, roots: &[PathBuf]) -> PathBuf {
    let plain = |p: &Path| PathBuf::from(hs_core::paths::strip_verbatim(&p.to_string_lossy()));
    for root in roots {
        let Ok(canonical) = root.canonicalize() else {
            continue;
        };
        if let Ok(rest) = path.strip_prefix(&canonical) {
            let spelled = if rest.as_os_str().is_empty() {
                root.clone()
            } else {
                root.join(rest)
            };
            return plain(&spelled);
        }
    }
    plain(path)
}
