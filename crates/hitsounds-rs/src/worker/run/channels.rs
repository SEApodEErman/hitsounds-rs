//! Putting samples, kits and SoundFonts on channels.

use super::{Outcome, Reply, active, said};
use crate::{
    editor::preset_picker::PresetFor,
    i18n, theme,
    worker::{snapshot::replaced_sample_fx, state::State},
};
use hs_core::{ChannelId, ChannelKind, ChannelProps, Edit, SampleSource};
use hs_session::{Session, library_folders};
use osu_format::{Hitsound, SampleSet};
use std::path::PathBuf;

impl State {
    /// Puts a sample on a channel, or on a new one, asking for the file if need be.
    pub(super) fn use_sample(
        &mut self,
        slot: &mut Option<Session>,
        channel: Option<ChannelId>,
        path: Option<PathBuf>,
    ) -> Reply {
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
            // Trims don't fit a new file (D-203).
            props.sample_fx = replaced_sample_fx(props.sample_fx);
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
        Ok(Some(match trimmed {
            Some(trimmed) => Outcome::Selected {
                id,
                notice: Some(trimmed_notice(&trimmed)),
            },
            None => Outcome::SelectChannel(id),
        }))
    }

    /// Asks for a sample and loads it with its silence kept (D-189).
    pub(super) fn use_sample_whole(&mut self, slot: &mut Option<Session>, id: ChannelId) -> Reply {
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
        // Trims belonged to the old file (D-203).
        props.sample_fx = replaced_sample_fx(props.sample_fx);
        session.edit(&Edit::SetChannel { id, props })?;
        Ok(Some(Outcome::SelectChannel(id)))
    }

    /// Makes a sample the project's default hitnormal (D-202).
    pub(super) fn import_default_hitnormal(
        &mut self,
        slot: &mut Option<Session>,
        path: Option<PathBuf>,
    ) -> Reply {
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
        Ok(trimmed.map(|t| Outcome::Notice(trimmed_notice(&t))))
    }

    /// Puts a kit folder on an instrument channel, or on a new one (D-99).
    pub(super) fn use_kit(
        &mut self,
        slot: &mut Option<Session>,
        channel: Option<ChannelId>,
        path: Option<PathBuf>,
    ) -> Reply {
        let Some(path) = path.or_else(|| self.dialog(&i18n::t("worker-dialog-kit")).pick_folder())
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
        Ok(Some(Outcome::Selected {
            id,
            notice: Some(text),
        }))
    }

    /// Asks for a SoundFont, adds it to the list, and opens the preset picker if a channel wants it.
    pub(super) fn add_soundfont(&mut self, target: Option<PresetFor>) -> Reply {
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
        said("worker-soundfont-added")
    }

    /// Adds a sample channel for each file as one undo step (D-124).
    pub(super) fn new_channels(
        &mut self,
        slot: &mut Option<Session>,
        files: Vec<PathBuf>,
    ) -> Reply {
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
        Ok(Some(match notice {
            Some(notice) => Outcome::Selected {
                id: first,
                notice: Some(notice),
            },
            None => Outcome::SelectChannel(first),
        }))
    }
}

/// Adds an empty sample channel.
pub(super) fn add_empty_channel(slot: &mut Option<Session>) -> Reply {
    let session = active(slot)?;
    let id = session.project.next_channel_id;
    add_channel(
        session,
        i18n::tf("worker-channel-name", &[("id", id.into())]),
        SampleSource::SkinDefault,
    )?;
    Ok(Some(Outcome::SelectChannel(id)))
}

/// Adds the four starter drum channels as one undo step (D-155).
pub(super) fn add_starter_kit(slot: &mut Option<Session>) -> Reply {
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
    Ok(Some(Outcome::SelectChannel(first)))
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

/// A new sample channel with the default look.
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
