//! Hearing one sample, note, kit or slider sound on its own.

use super::{Session, err};
use hs_audio::decode_file;
use hs_core::packing::Source;
use hs_core::{Ms, SampleSource};
use hs_export::sample_library::fx_params;
use std::path::Path;

impl Session {
    /// Plays the project's default hitnormal once (D-202): its custom file at its
    /// volume, or the skin hitnormal it stands for. Silence plays nothing.
    pub fn audition_default_hitnormal(&mut self) -> Result<(), String> {
        let default = self.shown().export.default_hitnormal.clone();
        if default.is_silent() {
            return Ok(());
        }
        let point_set = self
            .reference()
            .map_or(osu_format::SampleSet::Auto, |d| d.timeline.point_set_at(0));
        let set = default
            .hitnormal_set(point_set)
            .unwrap_or(osu_format::SampleSet::Soft);
        let audio = self.library.load(&default.source_in(set)).map_err(err)?;
        self.playback
            .audition(&audio, default.fixed_volume().unwrap_or(1.0))
    }

    pub fn audition(&mut self, id: u32) -> Result<(), String> {
        let channel = self
            .shown()
            .channel(id)
            .ok_or("This channel no longer exists.")?;
        let source = match &channel.sample {
            SampleSource::SkinDefault => Source::Skin {
                set: channel.sample_set,
                sound: channel.hitsound,
            },
            // D-203: the channel's shaping is heard, as it is exported.
            SampleSource::File { path } => Source::File {
                path: path.clone(),
                fx: channel.sample_fx.to_key(),
            },
        };
        let volume = channel.volume;
        let audio = self.library.load(&source).map_err(err)?;
        self.playback.audition(&audio, volume)
    }

    /// Plays one key of an instrument channel once, as a note of `length` ms would.
    pub fn audition_note(
        &mut self,
        id: hs_core::ChannelId,
        key: u8,
        length: Ms,
    ) -> Result<(), String> {
        let channel = self
            .shown()
            .channel(id)
            .ok_or("This channel no longer exists.")?;
        let source = channel
            .instrument
            .clone()
            .ok_or("Choose a kit or SoundFont preset for this channel first.")?;
        let volume = channel.volume;
        // Pending hitsound-import kits are seeded directly in `self.library` before commit
        // copies them to `samples/kits/` (D-192). Serve them from memory so clicking keys
        // in the Piano Roll auditions cleanly during preview.
        if self.hs_import.is_some()
            && let hs_core::InstrumentSource::Kit(kit) = &source
            && let Some(variant) = kit.variant_for(length)
            && let Some(key_file) = variant.keys.get(&key)
        {
            let preview_source = Source::File {
                path: kit.copy_path(variant, key_file),
                fx: None,
            };
            if let Ok(audio) = self.library.load(&preview_source) {
                return self.playback.audition(&audio, volume);
            }
        }
        let root = self.root().to_path_buf();
        let file = self.keysounds.file_for(&root, &source, key, length)?;
        let audio = self
            .library
            .load(&Source::File {
                path: file,
                fx: None,
            })
            .map_err(err)?;
        self.playback.audition(&audio, volume)
    }

    /// Plays a kit from the Browser before it's used (D-114): a short rising arpeggio
    /// around middle C, under `middle_c` when the user chose one for the kit.
    pub fn audition_kit(
        &self,
        dir: &Path,
        middle_c: Option<hs_core::instrument::MiddleC>,
    ) -> Result<(), String> {
        const STEP_MS: usize = 160;
        const RATE: u32 = 44_100;
        let scan = crate::keysounds::scan_kit(dir, middle_c)?;
        let files = crate::keysounds::preview_files(&scan.kit);
        if files.is_empty() {
            return Err("This kit has no keys to play.".into());
        }
        let mut parts = Vec::new();
        for (i, file) in files.iter().enumerate() {
            let audio =
                hs_audio::conform(&decode_file(file).map_err(err)?, RATE, 2).map_err(err)?;
            let lead = i * STEP_MS * RATE as usize / 1000;
            let mut part = hs_audio::AudioBuffer::silent(RATE, 2, lead);
            part.samples.extend_from_slice(&audio.samples);
            parts.push(part);
        }
        let inputs: Vec<(&hs_audio::AudioBuffer, f32)> = parts.iter().map(|p| (p, 0.8)).collect();
        let mut mixed = hs_audio::offline_mix::mix(&inputs).map_err(err)?;
        hs_audio::offline_mix::soft_limit(&mut mixed);
        self.playback.audition(&mixed, 1.0)
    }

    pub fn audition_file(&self, path: &Path) -> Result<(), String> {
        self.audition_shaped_file(path, 1.0, &hs_core::SampleFx::default())
    }

    /// Plays a file that isn't the project's, shaped by `fx` (D-203) at `volume`, as a
    /// channel using it would sound. It is read from the disk each time: the project's
    /// sample cache knows a file by its path alone, and would go on playing the old sound
    /// of a template that was updated (D-216).
    pub fn audition_shaped_file(
        &self,
        path: &Path,
        volume: f32,
        fx: &hs_core::SampleFx,
    ) -> Result<(), String> {
        let audio = shaped_file(path, fx)?;
        self.playback.audition(&audio, volume.clamp(0.0, 1.0))
    }

    /// Auditions a configured [`hs_core::SliderSample`] for `(set, sound)` (D-142, D-144).
    pub fn audition_slider_sample(
        &mut self,
        sample: &hs_core::SliderSample,
        set: osu_format::SampleSet,
        sound: hs_core::packing::SliderSound,
    ) -> Result<(), String> {
        match sample {
            hs_core::SliderSample::Silent => Ok(()),
            hs_core::SliderSample::SkinDefault => {
                let set = if set == osu_format::SampleSet::Auto {
                    osu_format::SampleSet::Soft
                } else {
                    set
                };
                let audio = self
                    .library
                    .load(&hs_core::packing::Source::SkinSlider { set, sound })
                    .map_err(err)?;
                self.playback.audition(&audio, 1.0)
            }
            hs_core::SliderSample::File { path, volume } => {
                let audio = self
                    .library
                    .load(&hs_core::packing::Source::File {
                        path: path.clone(),
                        fx: None,
                    })
                    .map_err(err)?;
                let gain = if volume.is_finite() {
                    volume.clamp(0.05, 1.0)
                } else {
                    1.0
                };
                self.playback.audition(&audio, gain)
            }
        }
    }
}

/// Decodes a sample file and shapes it (D-203).
pub(super) fn shaped_file(
    path: &Path,
    fx: &hs_core::SampleFx,
) -> Result<hs_audio::AudioBuffer, String> {
    if !crate::library_folders::is_audio(path) {
        return Err("Choose a WAV, OGG, MP3 or FLAC file.".into());
    }
    let audio = decode_file(path).map_err(err)?;
    Ok(match fx.to_key() {
        Some(key) => hs_audio::fx::process(&audio, &fx_params(&key)).0,
        None => audio,
    })
}
