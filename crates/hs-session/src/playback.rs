//! Binds project audio and the export simulator to the real-time mixer.

use crate::Notice;
use hs_audio::{
    AudioBuffer, Command, Engine, FILE_VOICES, MonitorSource, Mp3Trim, SKIN_DEFAULT_VOICES,
    Scheduled, conform, decode_file_with_mp3_trim, peaks::peaks,
};
use hs_core::packing::{Source, SourceMix};
use hs_core::project::Monitor;
use hs_export::{SampleLibrary, auto_fix_with};
use serde::Serialize;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

const BUCKET_MS: f64 = 4.0;

#[derive(Clone, Copy, PartialEq, Eq)]
struct SongTrim {
    trim: Mp3Trim,
    sample_rate: u32,
    frames: usize,
}

impl SongTrim {
    /// D-73: Older generated stems include the MP3 delay and padding. The caller
    /// verifies the source hash. Only a stem with the exact old layout is trimmed.
    fn trim_legacy_stem(self, stem: &mut AudioBuffer) {
        if self.frames > 0
            && stem.sample_rate == self.sample_rate
            && stem.frames() == self.frames + self.trim.start + self.trim.end
        {
            stem.samples
                .truncate((self.trim.start + self.frames) * usize::from(stem.channels));
            stem.trim_start(self.trim.start);
        }
    }
}

#[derive(Default)]
struct Track {
    path: Option<PathBuf>,
    /// Size and modified time, so a file replaced under the same name reloads (D-73).
    stamp: Option<(u64, Option<SystemTime>)>,
    mp3_trim: Option<SongTrim>,
    song_trim: Option<SongTrim>,
    /// Sample rate and frame count as decoded (after any legacy stem trim), before
    /// conversion to the device rate: a separated stem must match the song's (D-111).
    decoded: Option<(u32, usize)>,
    audio: Option<Arc<AudioBuffer>>,
    peaks: Vec<i8>,
    warning: Option<Notice>,
}

impl Track {
    fn load(
        &mut self,
        path: Option<&Path>,
        rate: Option<u32>,
        stem: bool,
        song_trim: Option<SongTrim>,
    ) -> bool {
        let stamp = path
            .and_then(|p| std::fs::metadata(p).ok())
            .map(|m| (m.len(), m.modified().ok()));
        if self.path.as_deref() == path && self.stamp == stamp && self.song_trim == song_trim {
            return false;
        }
        *self = Self {
            path: path.map(Path::to_path_buf),
            stamp,
            song_trim,
            ..Self::default()
        };
        if let Some(path) = path {
            match decode_file_with_mp3_trim(path)
                .map_err(|e| e.to_string())
                .and_then(|(mut audio, mp3_trim)| {
                    if audio.frames() == 0 {
                        return Err("the audio file is empty".into());
                    }
                    self.mp3_trim = mp3_trim.map(|trim| SongTrim {
                        trim,
                        sample_rate: audio.sample_rate,
                        frames: audio.frames(),
                    });
                    if let Some(song) = song_trim {
                        song.trim_legacy_stem(&mut audio);
                    }
                    self.decoded = Some((audio.sample_rate, audio.frames()));
                    match rate {
                        Some(rate) => conform(&audio, rate, 2).map_err(|e| e.to_string()),
                        None => Ok(audio),
                    }
                }) {
                Ok(audio) => {
                    self.peaks = peaks(&audio, BUCKET_MS);
                    self.audio = Some(Arc::new(audio));
                }
                Err(e) => {
                    // Don't cache failed loads so transient errors (e.g. locked file) retry.
                    self.stamp = None;
                    self.warning = Some(Notice::TrackFailed {
                        stem,
                        detail: e.to_string(),
                    });
                }
            }
        }
        true
    }

    fn length_ms(&self) -> f64 {
        self.audio.as_ref().map_or(0.0, |a| {
            a.frames() as f64 * 1000.0 / f64::from(a.sample_rate)
        })
    }
}

#[derive(Serialize)]
pub struct Waveform<'a> {
    pub bucket_ms: f64,
    /// Interleaved minimum and maximum for each bucket.
    pub peaks: &'a [i8],
}

#[derive(Debug, Default, Serialize)]
pub struct Clock {
    pub playing: bool,
    pub position_ms: f64,
    pub rate: f64,
    pub length_ms: f64,
}

type RenderKey = (BTreeSet<SourceMix>, bool, bool);
type Renders = HashMap<RenderKey, (u64, Result<Arc<AudioBuffer>, String>)>;

/// Bound the in-memory preview render cache so long editing sessions with many
/// volume/layer edits don't grow unboundedly.
const MAX_RENDERS: usize = 1024;

pub struct Playback {
    engine: Result<Engine, String>,
    original: Track,
    stem: Track,
    renders: Renders,
    render_gen: u64,
    preview_warnings: BTreeSet<String>,
    /// Song times where a playback of the preview takes over a ringing one of the same
    /// file, as stable does past 8 at once (OQ-11, design.md §12.8).
    cut_short: Vec<hs_core::Ms>,
    pub waveform_version: u32,
}

impl Playback {
    #[expect(
        clippy::new_without_default,
        reason = "new() opens the audio device; Default would hide that"
    )]
    pub fn new() -> Self {
        Self {
            engine: Engine::start().map_err(|e| e.to_string()),
            original: Track::default(),
            stem: Track::default(),
            renders: HashMap::new(),
            render_gen: 0,
            preview_warnings: BTreeSet::new(),
            cut_short: Vec::new(),
            waveform_version: 0,
        }
    }

    /// Where the preview cuts a sample short (OQ-11), in song ms.
    pub fn cut_short(&self) -> &[hs_core::Ms] {
        &self.cut_short
    }

    pub(crate) fn sync_project_tracks(
        &mut self,
        original: Option<&Path>,
        stem: Option<&Path>,
        monitor: Monitor,
        stem_matches_song: bool,
    ) {
        let rate = self.engine.as_ref().ok().map(Engine::sample_rate);
        let song_changed = self.original.load(original, rate, false, None);
        let song_trim = self.original.mp3_trim.filter(|_| stem_matches_song);
        let stem_changed = self.stem.load(stem, rate, true, song_trim);
        if song_changed || stem_changed {
            self.waveform_version += 1;
            if let Ok(engine) = &self.engine {
                engine.send(Command::SetMusic {
                    original: self.original.audio.clone(),
                    stem: self.stem.audio.clone(),
                });
            }
        }
        self.monitor(monitor);
    }

    pub fn monitor(&self, monitor: Monitor) {
        if let Ok(engine) = &self.engine {
            let source = match monitor {
                Monitor::Stems if self.stem.audio.is_some() => MonitorSource::Stems,
                _ => MonitorSource::Original,
            };
            engine.send(Command::SetMonitor(source));
        }
    }

    /// Why no audio device opened, if none did; tests on CI runners have none.
    #[cfg(test)]
    pub(crate) fn device_error(&self) -> Option<&str> {
        self.engine.as_ref().err().map(String::as_str)
    }

    pub fn stem_ready(&self) -> bool {
        self.stem.audio.is_some()
    }

    /// The loaded stem and song decode to different lengths. A stem separated from
    /// the song always has the song's (D-73), so one that doesn't was made from an
    /// older, faulty decode and runs ahead of or behind the song (D-111).
    pub(crate) fn stem_length_differs(&self) -> bool {
        match (self.original.decoded, self.stem.decoded) {
            (Some(song), Some(stem)) => song != stem,
            _ => false,
        }
    }

    pub fn length_ms(&self) -> f64 {
        self.original.length_ms().max(self.stem.length_ms())
    }

    pub fn waveform(&self, monitor: Monitor) -> Waveform<'_> {
        let track = if monitor == Monitor::Stems && self.stem_ready() {
            &self.stem
        } else {
            &self.original
        };
        Waveform {
            bucket_ms: BUCKET_MS,
            peaks: &track.peaks,
        }
    }

    pub fn warnings(&self) -> Vec<Notice> {
        let mut warnings = Vec::new();
        if let Err(e) = &self.engine {
            warnings.push(Notice::AudioOutput {
                detail: e.to_string(),
            });
        }
        if self.original.path.is_none() {
            warnings.push(Notice::NoAudioFilename);
        }
        warnings.extend(
            self.original
                .warning
                .iter()
                .chain(self.stem.warning.iter())
                .cloned(),
        );
        let original = self.original.length_ms();
        let stem = self.stem.length_ms();
        if original > 0.0 && stem > 0.0 && (original - stem).abs() > 100.0 {
            warnings.push(Notice::LengthDiffers {
                ms: (original - stem).abs().round() as u32,
            });
        }
        warnings.extend(self.preview_warnings.iter().cloned().map(Notice::Other));
        warnings
    }

    pub fn clear_samples(&mut self) {
        self.renders.clear();
    }

    /// Drops renders that failed, so they're tried again once their files exist.
    pub fn forget_failures(&mut self) {
        self.renders.retain(|_, (_, render)| render.is_ok());
    }

    pub fn set_schedule(
        &mut self,
        preview: Result<Vec<hs_export::PreviewHit>, hs_core::packing::PackingError>,
        library: &mut SampleLibrary,
        fix: bool,
    ) {
        self.preview_warnings.clear();
        self.cut_short.clear();
        let hits = match preview {
            Ok(hits) => hits,
            Err(e) => {
                self.preview_warnings.insert(e.to_string());
                if let Ok(engine) = &self.engine {
                    engine.send(Command::SetSchedule(Vec::new()));
                }
                return;
            }
        };
        let Ok(engine) = &self.engine else { return };
        self.render_gen = self.render_gen.wrapping_add(1);
        let epoch = self.render_gen;
        let mut schedule = Vec::with_capacity(hits.len());
        let rate = engine.sample_rate();
        for hit in hits {
            for sound in hit.sounds {
                let sustained = sound.end_ms.is_some();
                let do_fix = fix && sound.generated;
                let max_voices = voice_limit(&sound.content);
                let key = (sound.content, do_fix, sustained);
                let result =
                    if let Some((last_gen, cached)) = self.renders.get_mut(&key) {
                        *last_gen = epoch;
                        cached
                    } else {
                        let rendered = library.render(&key.0).map_err(|e| e.to_string()).and_then(
                            |mut audio| {
                                if do_fix && audio.frames() > 0 {
                                    auto_fix_with(&mut audio, sustained);
                                }
                                conform(&audio, rate, 2)
                                    .map(Arc::new)
                                    .map_err(|e| e.to_string())
                            },
                        );
                        &self.renders.entry(key).or_insert((epoch, rendered)).1
                    };
                match result {
                    Ok(buf) if buf.frames() > 0 => schedule.push(Scheduled {
                        time_ms: f64::from(hit.time),
                        end_ms: sound.end_ms.map(f64::from),
                        buffer: buf.clone(),
                        gain: sound.gain,
                        max_voices,
                    }),
                    Ok(_) => {}
                    Err(e) => {
                        self.preview_warnings.insert(e.clone());
                    }
                }
            }
        }
        if self.renders.len() > MAX_RENDERS {
            self.renders.retain(|_, (last_gen, _)| *last_gen == epoch);
        }
        schedule.sort_by(|a, b| a.time_ms.total_cmp(&b.time_ms));
        self.cut_short = hs_audio::cut_short(&schedule)
            .into_iter()
            .map(|time| time.round() as hs_core::Ms)
            .collect();
        self.cut_short.dedup();
        engine.send(Command::SetSchedule(schedule));
    }

    pub fn audition(&self, audio: &AudioBuffer, gain: f32) -> Result<(), String> {
        let engine = self.engine.as_ref().map_err(Clone::clone)?;
        let buffer = conform(audio, engine.sample_rate(), 2).map_err(|e| e.to_string())?;
        engine.send(Command::OneShot {
            buffer: Arc::new(buffer),
            gain,
        });
        Ok(())
    }

    pub fn command(&self, command: Command) -> Result<(), String> {
        self.engine.as_ref().map_err(Clone::clone)?.send(command);
        Ok(())
    }

    pub fn clock(&self) -> Clock {
        self.engine.as_ref().map_or_else(
            |_| Clock {
                rate: 1.0,
                length_ms: self.length_ms(),
                ..Clock::default()
            },
            |engine| {
                let state = engine.state();
                Clock {
                    playing: state.playing,
                    position_ms: state.position_ms,
                    rate: state.rate,
                    length_ms: state.length_ms,
                }
            },
        )
    }
}

/// stable's limit on simultaneous playbacks of one file (OQ-11, findings §13): 5 for a
/// skin default, 8 for anything that plays from a file. A render shares one buffer per
/// distinct content, so the mixer counts per exported file. The preview plays skin
/// defaults from the skin folder, which stands in for the game's built-in samples.
fn voice_limit(content: &BTreeSet<SourceMix>) -> u8 {
    let skin = !content.is_empty()
        && content
            .iter()
            .all(|m| matches!(m.source, Source::Skin { .. } | Source::SkinSlider { .. }));
    if skin {
        SKIN_DEFAULT_VOICES
    } else {
        FILE_VOICES
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skin_defaults_keep_five_playbacks_and_files_eight() {
        use osu_format::{Hitsound, SampleSet};
        let mix = |source| SourceMix {
            source,
            gain_pct: 100,
        };
        let skin = mix(Source::Skin {
            set: SampleSet::Soft,
            sound: Hitsound::Clap,
        });
        let file = mix(Source::File {
            path: "a.wav".into(),
        });
        assert_eq!(
            voice_limit(&BTreeSet::from([skin.clone()])),
            SKIN_DEFAULT_VOICES
        );
        assert_eq!(voice_limit(&BTreeSet::from([file.clone()])), FILE_VOICES);
        // A mix of a skin default and a file is a generated file.
        assert_eq!(voice_limit(&BTreeSet::from([skin, file])), FILE_VOICES);
    }

    #[test]
    fn generated_mp3_stem_uses_the_same_trim_for_audio_and_peaks() {
        let dir = tempfile::tempdir().unwrap();
        let song_path = dir.path().join("song.mp3");
        std::fs::write(
            &song_path,
            include_bytes!("../../hs-audio/tests/fixtures/gapless-sine.mp3"),
        )
        .unwrap();
        let stem_path = dir.path().join("stem.ogg");
        let mut padded = AudioBuffer::silent(44_100, 2, 3456);
        let marker = 1105 + 220;
        padded.samples[2 * marker..2 * marker + 2].fill(0.8);
        std::fs::write(
            &stem_path,
            hs_export::encode::encode_vorbis(&padded).unwrap(),
        )
        .unwrap();

        let mut playback = Playback {
            engine: Err("no output device for this test".into()),
            original: Track::default(),
            stem: Track::default(),
            renders: HashMap::new(),
            render_gen: 0,
            preview_warnings: BTreeSet::new(),
            cut_short: Vec::new(),
            waveform_version: 0,
        };
        let original = Some(song_path.as_path());
        let stem = Some(stem_path.as_path());

        playback.sync_project_tracks(original, stem, Monitor::Stems, true);
        let audio = playback.stem.audio.as_deref().unwrap();
        assert_eq!(audio.frames(), 1764);
        assert_eq!(audio.peak_frame(), 220);
        assert_eq!(
            playback.waveform(Monitor::Stems).peaks,
            peaks(audio, BUCKET_MS)
        );
        let version = playback.waveform_version;

        // The same file imported manually or belonging to a different song hash.
        playback.sync_project_tracks(original, stem, Monitor::Stems, false);
        let audio = playback.stem.audio.as_deref().unwrap();
        assert_eq!(audio.frames(), 3456);
        assert_eq!(audio.peak_frame(), marker);
        assert!(playback.waveform_version > version);

        // A new separation already has the trimmed song's frame count.
        let trimmed = hs_audio::decode_file(&song_path).unwrap();
        let mut current = trimmed.with_channels(2);
        current.samples.fill(0.0);
        current.samples[440..442].fill(0.8);
        std::fs::write(
            &stem_path,
            hs_export::encode::encode_vorbis(&current).unwrap(),
        )
        .unwrap();
        playback.sync_project_tracks(original, stem, Monitor::Stems, true);
        let audio = playback.stem.audio.as_deref().unwrap();
        assert_eq!(audio.frames(), 1764);
        assert_eq!(audio.peak_frame(), 220);
    }
}
