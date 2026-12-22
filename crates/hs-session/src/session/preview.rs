//! What the preview plays: the hitsound schedule, the song and stem tracks, and transport.

use super::Session;
use crate::playback::Waveform;
use hs_audio::MixerCommand;
use hs_core::Ms;
use hs_core::project::Monitor;
use hs_export::PreviewDiff;
use std::path::Path;

impl Session {
    pub fn waveform(&self) -> Waveform<'_> {
        self.playback.waveform(self.project.audio.monitor)
    }

    pub(super) fn sync_playback(&mut self) {
        self.sync_import();
        self.watch_links();
        // Runs on the worker thread, so a render shows as the app's busy state
        // (workspace.md §6).
        self.keysounds.forget_failures();
        let shown = self.shown.as_ref().unwrap_or(&self.project);
        // While a hitsound import is open, its preview instrument kits are seeded
        // directly in memory (D-141), so `keysounds.prepare` only touches the committed
        // project's instruments until the user clicks Import.
        let instruments_project = if self.hs_import.is_some() {
            &self.project
        } else {
            shown
        };
        self.instruments = self.keysounds.prepare(
            self.file.parent().expect("project file has a parent"),
            instruments_project,
        );
        self.library.forget_failures();
        self.playback.forget_failures();
        if self.library.skin_dir() != self.skin_dir.as_deref() {
            self.library.set_skin_dir(self.skin_dir.clone());
            self.playback.clear_samples();
        }
        self.hash_song();
        self.sync_tracks();
        self.sync_preview();
    }

    /// Loads the active layer's song audio track (and drum stem when the active layer
    /// shares the project's reference song). Switching between difficulties that share
    /// the same audio file is a no-op because `Track::load` caches by path and stamp.
    pub(super) fn sync_tracks(&mut self) {
        let original = self.active_audio().map(Path::to_path_buf);
        let same_song = original.as_deref() == self.song();
        let stem_matches_song = same_song
            && self
                .stem_song_hashes(original.as_deref())
                .is_some_and(|(stem_hash, song_hash)| stem_hash == song_hash);
        let stem = same_song
            .then(|| {
                self.project
                    .audio
                    .stem
                    .as_ref()
                    .map(|p| hs_core::paths::join_stored(self.root(), p))
                    .filter(|p| self.trust.allows(p))
            })
            .flatten();
        self.playback.sync_project_tracks(
            original.as_deref(),
            stem.as_deref(),
            self.project.audio.monitor,
            stem_matches_song,
        );
    }

    /// The song the stem is separated from and monitored against on `Base`.
    pub(super) fn song(&self) -> Option<&Path> {
        self.reference().and_then(|d| d.audio.as_deref())
    }

    /// The audio track for the active layer: the active difficulty's own `AudioFilename`
    /// when viewing a difficulty, else the project's reference song on `Base`.
    pub(super) fn active_audio(&self) -> Option<&Path> {
        self.active
            .as_deref()
            .and_then(|file| self.mapset.diffs.get(file))
            .and_then(|d| d.audio.as_deref())
            .or_else(|| self.song())
    }

    pub(super) fn sync_preview(&mut self) {
        let shown = self.shown.as_ref().unwrap_or(&self.project);
        let profile = self.active.as_deref().and_then(|file| shown.diff(file));
        let difficulty = self
            .active
            .as_deref()
            .and_then(|file| self.mapset.diffs.get(file));
        let diff = profile.zip(difficulty).map(|(profile, d)| PreviewDiff {
            profile,
            timeline: &d.timeline,
            objects: &d.objects,
            points: &d.points,
            general_set: d.general_set,
        });
        // Refresh once per edit or layer change, keeping clock reads cheap (D-209).
        if self.playback.device_error().is_some() {
            let timing = difficulty.or_else(|| self.reference());
            let (_, length_ms) = self.layer_events_and_length(profile, timing);
            self.playback.set_silent_length(length_ms);
        }
        // The base layer borrows the greenline sets of the reference difficulty (honoring
        // `audio.reference_diff` / majority audio, D-193), falling back to the first
        // enabled difficulty so lone additions sound as they will in export (D-91).
        let base_sets = self
            .reference()
            .or_else(|| {
                shown
                    .diffs
                    .iter()
                    .filter(|d| d.enabled)
                    .chain(&shown.diffs)
                    .find_map(|d| self.mapset.diffs.get(&d.file))
            })
            .map(|d| &d.timeline);
        let (mut preview, slider_plays) = match hs_export::preview_in_project_with_sliders(
            shown,
            diff.as_ref(),
            base_sets,
            self.root(),
        ) {
            Ok((hits, plays)) => (Ok(hits), plays),
            Err(e) => (Err(e), std::collections::BTreeMap::new()),
        };
        if self.active.is_some() && diff.is_none() {
            preview = Ok(Vec::new());
            self.slider_plays.clear();
        } else {
            self.slider_plays = slider_plays;
        }
        self.playback
            .set_schedule(preview, &mut self.library, shown.export.auto_fix);
        self.refresh_pattern_loop();
    }

    pub fn set_monitor(&mut self, monitor: Monitor) -> Result<(), String> {
        if monitor == Monitor::Stems && self.active_audio_differs() {
            return Err("This difficulty uses a different audio file than the drum stem.".into());
        }
        if monitor == Monitor::Stems && !self.playback.stem_ready() {
            return Err("Separate or import a drum stem in Project settings first.".into());
        }
        self.project.audio.monitor = monitor;
        self.playback.monitor(monitor);
        Ok(())
    }

    /// Where the preview of the active layer cuts a sample short because 8 playbacks of
    /// its file already ring (OQ-11, keysounds.md §12.8).
    pub fn cut_short(&self) -> &[Ms] {
        self.playback.cut_short()
    }

    /// Applies the listening levels to playback (D-77). Monitoring only.
    pub fn set_levels(&self, levels: &crate::settings::Levels) -> Result<(), String> {
        let (music, hitsounds, auditions) = levels.gains();
        self.playback.command(MixerCommand::SetVolumes {
            music,
            hitsounds,
            auditions,
        })
    }

    /// D-90: whether the song keeps its pitch below 1x. Monitoring only.
    pub fn set_keep_pitch(&self, on: bool) -> Result<(), String> {
        self.playback.command(MixerCommand::SetKeepPitch(on))
    }

    pub fn transport(&self, action: Transport) -> Result<(), String> {
        // D-206: the song taking over ends a pattern loop. Play goes on from where the
        // song was and pause leaves it there; a seek goes where it asks.
        match action {
            Transport::Play | Transport::Pause => {
                self.playback.stop_loop(true);
            }
            Transport::Seek { .. } => {
                self.playback.stop_loop(false);
            }
            Transport::Rate { .. } => {}
        }
        self.playback.command(match action {
            Transport::Play => MixerCommand::Play,
            Transport::Pause => MixerCommand::Pause,
            Transport::Seek { ms } => {
                MixerCommand::Seek(if ms.is_finite() { ms.max(0.0) } else { 0.0 })
            }
            Transport::Rate { rate } => MixerCommand::SetRate(if rate.is_finite() {
                rate.clamp(0.25, 1.0)
            } else {
                1.0
            }),
        })
    }
}

#[derive(serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Transport {
    Play,
    Pause,
    Seek { ms: f64 },
    Rate { rate: f64 },
}
