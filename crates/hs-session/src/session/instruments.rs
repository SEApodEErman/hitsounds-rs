//! Instrument channels: giving one a kit (D-99) or a SoundFont preset (D-100).

use super::Session;
use hs_core::Edit;
use std::path::{Path, PathBuf};

impl Session {
    /// Makes a kit folder the sound of `channel`, keeping its notes (D-99), or of a new
    /// instrument channel on Soft hitwhistle (OQ-13) when `channel` is `None`. The kit's
    /// convention is `middle_c` when the user chose one for it before.
    pub fn use_kit(
        &mut self,
        channel: Option<hs_core::ChannelId>,
        dir: &Path,
        middle_c: Option<hs_core::instrument::MiddleC>,
        color: &str,
    ) -> Result<(hs_core::ChannelId, crate::keysounds::KitScan), String> {
        let mut scan = crate::keysounds::scan_kit(dir, middle_c)?;
        scan.kit.name = crate::keysounds::unique_kit_name(&self.project, &scan.kit.name, dir);
        let name = dir
            .file_name()
            .map_or_else(|| "Instrument".into(), |n| n.to_string_lossy().into_owned());
        let source = hs_core::InstrumentSource::Kit(scan.kit.clone());
        let id = self.use_instrument(channel, source, name, color)?;
        Ok((id, scan))
    }

    /// Makes a SoundFont preset the sound of `channel`, or of a new instrument channel
    /// (D-100).
    pub fn use_soundfont(
        &mut self,
        channel: Option<hs_core::ChannelId>,
        path: &Path,
        bank: u16,
        preset: u8,
        color: &str,
    ) -> Result<hs_core::ChannelId, String> {
        let (source, presets) = crate::keysounds::soundfont_source(path, bank, preset)?;
        let name = presets
            .iter()
            .find(|p| p.bank == bank && p.preset == preset)
            .map_or_else(|| format!("Preset {bank}:{preset}"), |p| p.name.clone());
        self.use_instrument(
            channel,
            hs_core::InstrumentSource::SoundFont(source),
            name,
            color,
        )
    }

    fn use_instrument(
        &mut self,
        channel: Option<hs_core::ChannelId>,
        source: hs_core::InstrumentSource,
        name: String,
        color: &str,
    ) -> Result<hs_core::ChannelId, String> {
        if let Some(id) = channel {
            let current = self
                .project
                .channel(id)
                .ok_or("This channel no longer exists.")?;
            if !current.is_instrument() {
                return Err(
                    "Drop a kit on an instrument channel, or on Add channel to make one.".into(),
                );
            }
            let mut props = hs_core::ChannelProps::from(current);
            props.instrument = Some(source);
            self.edit(&Edit::SetChannel { id, props })?;
            return Ok(id);
        }
        let id = self.project.next_channel_id;
        let mut new = hs_core::Channel::instrument(0, name, Some(source));
        new.color = color.to_owned();
        self.edit(&Edit::AddChannel {
            props: hs_core::ChannelProps::from(&new),
            index: None,
            events: Vec::new(),
            notes: Vec::new(),
        })?;
        Ok(id)
    }

    /// Reads a kit channel's files under another middle-C convention (D-99).
    pub fn set_kit_middle_c(
        &mut self,
        id: hs_core::ChannelId,
        middle_c: hs_core::instrument::MiddleC,
    ) -> Result<PathBuf, String> {
        let channel = self
            .project
            .channel(id)
            .ok_or("This channel no longer exists.")?;
        let Some(hs_core::InstrumentSource::Kit(kit)) = &channel.instrument else {
            return Err("Only a keysound kit has a middle-C convention.".into());
        };
        let library = kit.library_path.clone();
        let mut props = hs_core::ChannelProps::from(channel);
        props.instrument = Some(hs_core::InstrumentSource::Kit(kit.with_middle_c(middle_c)));
        self.edit(&Edit::SetChannel { id, props })?;
        Ok(library)
    }
}
