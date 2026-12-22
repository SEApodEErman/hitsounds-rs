//! The MIDI import tab and the MIDI files that stay linked.

use super::{Outcome, Reply, active};
use crate::{
    i18n, theme,
    worker::{
        snapshot::{map_notice, reload_summary},
        state::State,
    },
};
use hs_core::{InstrumentSource, midi::SourceKey};
use hs_session::{Session, midi_import::ImportChange};
use std::path::PathBuf;

impl State {
    /// Opens the MIDI import tab on a file, asking for it if need be (D-101).
    pub(super) fn import_midi(
        &mut self,
        slot: &mut Option<Session>,
        path: Option<PathBuf>,
    ) -> Reply {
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
        // keysounds.md §12.9: the last mapping used applies where its keys match.
        if let Some(map) = self.settings.last_midi_map().cloned() {
            let settings = &self.settings;
            let problems = session.apply_midi_map(&map, &|dir| settings.kit_middle_c(dir))?;
            return Ok(map_notice(&map.name, &problems));
        }
        Ok(None)
    }

    /// Saves the import's mapping under a name.
    pub(super) fn save_midi_map(&mut self, slot: &mut Option<Session>, name: String) -> Reply {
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
        Ok(Some(Outcome::Notice(i18n::tf(
            "worker-map-saved",
            &[("name", name.as_str().into())],
        ))))
    }

    /// Starts the rows from a saved mapping, or from the defaults with `None`.
    pub(super) fn use_midi_map(
        &mut self,
        slot: &mut Option<Session>,
        name: Option<String>,
    ) -> Reply {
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
        Ok(map_notice(&map.name, &problems))
    }

    /// Uses a kit folder for an instrument of the pending import.
    pub(super) fn use_import_kit(
        &mut self,
        slot: &mut Option<Session>,
        source: SourceKey,
        path: PathBuf,
    ) -> Reply {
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
        Ok(None)
    }
}

/// Uses a SoundFont preset for an instrument of the pending import.
pub(super) fn use_import_soundfont(
    slot: &mut Option<Session>,
    source: SourceKey,
    path: PathBuf,
    bank: u16,
    preset: u8,
) -> Reply {
    let session = active(slot)?;
    let (preset, _) = hs_session::keysounds::soundfont_source(&path, bank, preset)?;
    let choice = session
        .import
        .as_ref()
        .and_then(|p| p.with_instrument(source, InstrumentSource::SoundFont(preset)))
        .ok_or_else(|| i18n::t("worker-pick-preset-row"))?;
    session.change_import(ImportChange::Row { source, choice })?;
    Ok(None)
}

/// Reloads one linked MIDI file, or every changed one with `None`.
pub(super) fn reload_midi(slot: &mut Option<Session>, index: Option<usize>) -> Reply {
    let session = active(slot)?;
    let reports = match index {
        Some(index) => vec![session.reload_link(index)?],
        None => {
            let changed: Vec<usize> = session.check_links().iter().map(|r| r.index).collect();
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
    Ok(Some(Outcome::Notice(text.join("\n"))))
}

/// Drops a link and keeps what it imported.
pub(super) fn unlink_midi(slot: &mut Option<Session>, index: usize) -> Reply {
    let session = active(slot)?;
    let name = session
        .project
        .midi_links
        .get(index)
        .and_then(|l| l.path.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    session.unlink(index)?;
    Ok(Some(Outcome::Notice(i18n::tf(
        "worker-unlinked",
        &[("name", name.into())],
    ))))
}
