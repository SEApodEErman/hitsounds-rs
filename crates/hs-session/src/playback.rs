//! Binds project audio and the export simulator to the real-time mixer.

use crate::Notice;
use hs_audio::{
    AudioBuffer, Engine, FILE_VOICES, LoopRegion, MixerCommand, MonitorSource, Mp3Trim,
    SKIN_DEFAULT_VOICES, Scheduled, conform, decode_file_with_mp3_trim, peaks::peaks,
};
use hs_core::packing::{Source, SourceMix};
use hs_core::project::{ExportSettings, Monitor};
use hs_export::{SampleLibrary, SlotHandling, auto_fix_with, slot_handling};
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

#[derive(Clone, PartialEq, Eq, Hash)]
struct RenderKey {
    content: BTreeSet<SourceMix>,
    auto_fix: bool,
    handling: SlotHandling,
    sustained: bool,
}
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
    /// file, as stable does past 8 at once (OQ-11, keysounds.md §12.8).
    cut_short: Vec<hs_core::Ms>,
    pub waveform_version: u32,
    /// The song's schedule as last sent, to put back when a pattern loop stops.
    song_schedule: Vec<Scheduled>,
    /// A pattern loop playing instead of the song (D-206). Behind a lock so a transport
    /// command, which only reads the session, can end it.
    looping: std::sync::Mutex<Option<Looping>>,
    /// The playhead and speed while there is no audio device (D-209). Behind a lock for
    /// the same reason as `looping`.
    silent: std::sync::Mutex<Clock>,
}

/// What a pattern loop replaced (D-206).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Looping {
    /// Where the song's playhead was, to return to.
    resume_ms: f64,
    length_ms: f64,
}

impl Playback {
    #[expect(
        clippy::new_without_default,
        reason = "new() opens the audio device; Default would hide that"
    )]
    pub fn new() -> Self {
        Self::with_engine(Engine::start().map_err(|e| e.to_string()))
    }

    fn with_engine(engine: Result<Engine, String>) -> Self {
        Self {
            engine,
            original: Track::default(),
            stem: Track::default(),
            renders: HashMap::new(),
            render_gen: 0,
            preview_warnings: BTreeSet::new(),
            cut_short: Vec::new(),
            waveform_version: 0,
            song_schedule: Vec::new(),
            looping: std::sync::Mutex::new(None),
            silent: std::sync::Mutex::new(Clock {
                rate: 1.0,
                ..Clock::default()
            }),
        }
    }

    fn loop_state(&self) -> Option<Looping> {
        *self.looping.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The length of the pattern loop playing, if one is (D-206).
    pub fn loop_length_ms(&self) -> Option<f64> {
        self.loop_state().map(|l| l.length_ms)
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
                engine.send(MixerCommand::SetMusic {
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
            engine.send(MixerCommand::SetMonitor(source));
        }
    }

    /// Why no audio device opened, if none did.
    pub(crate) fn device_error(&self) -> Option<&str> {
        self.engine.as_ref().err().map(String::as_str)
    }

    pub(crate) fn set_silent_length(&mut self, length_ms: f64) {
        let silent = self.silent.get_mut().unwrap_or_else(|e| e.into_inner());
        silent.length_ms = length_ms;
        silent.position_ms = silent.position_ms.min(length_ms);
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
        export: &ExportSettings,
    ) {
        self.preview_warnings.clear();
        self.cut_short.clear();
        let hits = match preview {
            Ok(hits) => hits,
            Err(e) => {
                self.preview_warnings.insert(e.to_string());
                self.song_schedule.clear();
                if self.loop_state().is_none()
                    && let Ok(engine) = &self.engine
                {
                    engine.send(MixerCommand::SetSchedule(Vec::new()));
                }
                return;
            }
        };
        if self.engine.is_err() {
            return;
        }
        let schedule = self.render_schedule(hits, library, export);
        self.cut_short = hs_audio::cut_short(&schedule)
            .into_iter()
            .map(|time| time.round() as hs_core::Ms)
            .collect();
        self.cut_short.dedup();
        self.song_schedule = schedule.clone();
        // D-206: a pattern loop keeps playing; the song's schedule waits for its end.
        if self.loop_state().is_none()
            && let Ok(engine) = &self.engine
        {
            engine.send(MixerCommand::SetSchedule(schedule));
        }
    }

    /// Renders previewed hits into the mixer's schedule, sorted by time, reusing renders
    /// of the same content.
    fn render_schedule(
        &mut self,
        hits: Vec<hs_export::PreviewHit>,
        library: &mut SampleLibrary,
        export: &ExportSettings,
    ) -> Vec<Scheduled> {
        let Ok(engine) = &self.engine else {
            return Vec::new();
        };
        self.render_gen = self.render_gen.wrapping_add(1);
        let epoch = self.render_gen;
        let mut schedule = Vec::with_capacity(hits.len());
        let rate = engine.sample_rate();
        let mut handlings: HashMap<BTreeSet<SourceMix>, SlotHandling> = HashMap::new();
        for hit in hits {
            for sound in hit.sounds {
                let sustained = sound.end_ms.is_some();
                let do_fix = export.auto_fix && sound.generated;
                // Unmodified skin or mapset samples play straight through BASS without
                // soft-limiting; generated files follow export's exact SlotHandling (D-219).
                let handling = if sound.generated {
                    *handlings
                        .entry(sound.content.clone())
                        .or_insert_with(|| slot_handling(&sound.content, export, library))
                } else {
                    SlotHandling::Float
                };
                let max_voices = voice_limit(&sound.content);
                let key = RenderKey {
                    content: sound.content,
                    auto_fix: do_fix,
                    handling,
                    sustained,
                };
                let result = if let Some((last_gen, cached)) = self.renders.get_mut(&key) {
                    *last_gen = epoch;
                    cached
                } else {
                    let rendered = library
                        .render(&key.content)
                        .map_err(|e| e.to_string())
                        .and_then(|mut audio| {
                            prepare_preview_audio(&mut audio, do_fix, handling, sustained);
                            conform(&audio, rate, 2)
                                .map(Arc::new)
                                .map_err(|e| e.to_string())
                        });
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
        schedule
    }

    /// Plays `hits`, laid from 0 over `length_ms`, as a seamless loop without the song
    /// (D-206), from the top: what still rings from a previous loop stops. Switching
    /// from another loop keeps that loop's `resume_ms`, where the song's playhead
    /// returns to; else it is `resume_ms`.
    pub fn start_loop(
        &mut self,
        hits: Vec<hs_export::PreviewHit>,
        library: &mut SampleLibrary,
        export: &ExportSettings,
        length_ms: f64,
        resume_ms: f64,
    ) -> Result<(), String> {
        self.lay_loop(hits, library, export, length_ms, Some(resume_ms))
    }

    /// Replaces the sound of the loop playing after an edit of its own pattern
    /// (D-206), keeping its place. An error when no loop plays.
    pub fn refresh_loop(
        &mut self,
        hits: Vec<hs_export::PreviewHit>,
        library: &mut SampleLibrary,
        export: &ExportSettings,
        length_ms: f64,
    ) -> Result<(), String> {
        self.lay_loop(hits, library, export, length_ms, None)
    }

    /// [`Self::start_loop`] with `Some(resume_ms)`, [`Self::refresh_loop`] with `None`.
    fn lay_loop(
        &mut self,
        hits: Vec<hs_export::PreviewHit>,
        library: &mut SampleLibrary,
        export: &ExportSettings,
        length_ms: f64,
        restart: Option<f64>,
    ) -> Result<(), String> {
        if !length_ms.is_finite() || length_ms <= 1.0 {
            return Err("The pattern is too short to loop.".into());
        }
        self.engine.as_ref().map_err(Clone::clone)?;
        if restart.is_none() && self.loop_state().is_none() {
            return Err("No pattern loop is playing.".into());
        }
        let schedule = self.render_schedule(hits, library, export);
        let engine = self.engine.as_ref().map_err(Clone::clone)?;
        let mut looping = self.looping.lock().unwrap_or_else(|e| e.into_inner());
        let commands = loop_commands(&mut looping, schedule, length_ms, restart)
            .ok_or("No pattern loop is playing.")?;
        for command in commands {
            engine.send(command);
        }
        Ok(())
    }

    /// Ends a pattern loop (D-206): the song's schedule comes back and, when `resume`,
    /// the playhead goes back where it was, paused. Whether a loop was playing.
    pub fn stop_loop(&self, resume: bool) -> bool {
        let mut looping = self.looping.lock().unwrap_or_else(|e| e.into_inner());
        let Some(commands) = unloop_commands(&mut looping, &self.song_schedule, resume) else {
            return false;
        };
        if let Ok(engine) = &self.engine {
            for command in commands {
                engine.send(command);
            }
        }
        true
    }

    /// Marks a loop as playing without an output device, for session tests.
    #[cfg(test)]
    pub(crate) fn fake_loop(&self, resume_ms: f64, length_ms: f64) {
        *self.looping.lock().unwrap_or_else(|e| e.into_inner()) = Some(Looping {
            resume_ms,
            length_ms,
        });
    }

    pub fn audition(&self, audio: &AudioBuffer, gain: f32) -> Result<(), String> {
        let engine = self.engine.as_ref().map_err(Clone::clone)?;
        let buffer = conform(audio, engine.sample_rate(), 2).map_err(|e| e.to_string())?;
        engine.send(MixerCommand::OneShot {
            buffer: Arc::new(buffer),
            gain,
        });
        Ok(())
    }

    /// Without an audio device only [`MixerCommand::Play`] fails: the playhead, the speed and
    /// the levels must still work for editing in silence (D-209).
    pub fn command(&self, command: MixerCommand) -> Result<(), String> {
        let error = match &self.engine {
            Ok(engine) => {
                engine.send(command);
                return Ok(());
            }
            Err(error) => error,
        };
        let mut silent = self.silent.lock().unwrap_or_else(|e| e.into_inner());
        match command {
            MixerCommand::Play => return Err(error.clone()),
            MixerCommand::Seek(ms) => {
                silent.position_ms = ms.max(0.0).min(silent.length_ms.max(self.length_ms()));
            }
            MixerCommand::SetRate(rate) => silent.rate = rate,
            _ => {}
        }
        Ok(())
    }

    pub fn clock(&self) -> Clock {
        self.engine.as_ref().map_or_else(
            |_| {
                let silent = self.silent.lock().unwrap_or_else(|e| e.into_inner());
                let length_ms = silent.length_ms.max(self.length_ms());
                Clock {
                    position_ms: silent.position_ms.min(length_ms),
                    rate: silent.rate,
                    length_ms,
                    playing: false,
                }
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

/// Applies the same soft-limit / auto-fix / BASS-load clamping sequence to preview audio
/// that export and osu!stable apply (D-26, D-219).
fn prepare_preview_audio(
    audio: &mut AudioBuffer,
    do_fix: bool,
    handling: SlotHandling,
    sustained: bool,
) {
    if handling == SlotHandling::SoftLimit {
        hs_audio::offline_mix::soft_limit(audio);
    }
    let fixes = if do_fix && audio.frames() > 0 {
        auto_fix_with(audio, sustained)
    } else {
        Vec::new()
    };
    if handling == SlotHandling::CopyOrSoftLimit && !fixes.is_empty() {
        hs_audio::offline_mix::soft_limit(audio);
    } else if handling != SlotHandling::SoftLimit {
        // BASS converts 32-bit float WAVs (and any copied sample overshoot) to 16-bit
        // on load (findings §10), clamping peaks before channel gain.
        for s in &mut audio.samples {
            *s = if s.is_finite() {
                s.clamp(-1.0, 1.0)
            } else {
                0.0
            };
        }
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

/// What laying a pattern loop sends (D-206), updating `looping`. `restart` holds the
/// song position to return to: the loop starts from the top, a seek clearing what
/// still rings, and an earlier loop's position wins. `None` refreshes the loop
/// playing in place, and gives `None` when there is none.
fn loop_commands(
    looping: &mut Option<Looping>,
    schedule: Vec<Scheduled>,
    length_ms: f64,
    restart: Option<f64>,
) -> Option<Vec<MixerCommand>> {
    let resume_ms = match (*looping, restart) {
        (Some(l), _) => l.resume_ms,
        (None, Some(resume_ms)) => resume_ms,
        (None, None) => return None,
    };
    *looping = Some(Looping {
        resume_ms,
        length_ms,
    });
    let mut out = vec![
        MixerCommand::SetSchedule(schedule),
        MixerCommand::SetLoop(Some(LoopRegion {
            start_ms: 0.0,
            end_ms: length_ms,
            music: false,
        })),
    ];
    if restart.is_some() {
        out.extend([MixerCommand::Seek(0.0), MixerCommand::Play]);
    }
    Some(out)
}

/// What ending a pattern loop sends (D-206), or `None` when none plays.
fn unloop_commands(
    looping: &mut Option<Looping>,
    song_schedule: &[Scheduled],
    resume: bool,
) -> Option<Vec<MixerCommand>> {
    let state = looping.take()?;
    let mut out = vec![
        MixerCommand::SetLoop(None),
        MixerCommand::Pause,
        MixerCommand::SetSchedule(song_schedule.to_vec()),
    ];
    if resume {
        out.push(MixerCommand::Seek(state.resume_ms));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(commands: &[MixerCommand]) -> Vec<String> {
        commands
            .iter()
            .map(|c| match c {
                MixerCommand::Seek(ms) => format!("Seek({ms})"),
                MixerCommand::SetLoop(Some(r)) => format!("Loop({})", r.end_ms),
                MixerCommand::SetLoop(None) => "Unloop".into(),
                other => format!("{other:?}")
                    .split(['(', ' ', '{'])
                    .next()
                    .unwrap_or_default()
                    .to_owned(),
            })
            .collect()
    }

    #[test]
    fn switching_patterns_restarts_from_the_top_and_keeps_the_songs_place() {
        // D-206: pattern A from song 5000 ms, then B. B starts from its top with A's
        // ringing voices cleared, and stopping goes back to 5000 ms, not B's place.
        let mut looping = None;
        let a = loop_commands(&mut looping, Vec::new(), 1000.0, Some(5000.0)).unwrap();
        assert_eq!(names(&a), ["SetSchedule", "Loop(1000)", "Seek(0)", "Play"]);
        let b = loop_commands(&mut looping, Vec::new(), 2000.0, Some(750.0)).unwrap();
        assert_eq!(names(&b), ["SetSchedule", "Loop(2000)", "Seek(0)", "Play"]);
        assert_eq!(
            looping,
            Some(Looping {
                resume_ms: 5000.0,
                length_ms: 2000.0
            })
        );
        // An edit of B while it loops keeps its place.
        let edit = loop_commands(&mut looping, Vec::new(), 1500.0, None).unwrap();
        assert_eq!(names(&edit), ["SetSchedule", "Loop(1500)"]);
        let stop = unloop_commands(&mut looping, &[], true).unwrap();
        assert_eq!(
            names(&stop),
            ["Unloop", "Pause", "SetSchedule", "Seek(5000)"]
        );
        assert_eq!(looping, None);
        // Nothing to refresh or stop once it ended.
        assert!(loop_commands(&mut looping, Vec::new(), 1500.0, None).is_none());
        assert!(unloop_commands(&mut looping, &[], true).is_none());
        assert_eq!(looping, None);
    }

    #[test]
    fn without_a_device_only_playing_fails() {
        // D-209: a 2 s song and no audio device.
        let root = tempfile::tempdir().unwrap();
        let song = root.path().join("song.wav");
        let silence = AudioBuffer::silent(44_100, 2, 88_200);
        std::fs::write(&song, hs_export::wav::encode_pcm16(&silence)).unwrap();
        let mut playback = Playback::with_engine(Err("no device".into()));
        playback.sync_project_tracks(Some(&song), None, Monitor::Original, true);

        assert!(
            playback
                .warnings()
                .iter()
                .any(|w| matches!(w, Notice::AudioOutput { detail } if detail == "no device"))
        );
        playback.command(MixerCommand::Seek(1500.0)).unwrap();
        playback.command(MixerCommand::SetRate(0.5)).unwrap();
        playback.command(MixerCommand::Pause).unwrap();
        playback.command(MixerCommand::SetKeepPitch(true)).unwrap();
        assert_eq!(
            playback.command(MixerCommand::Play),
            Err("no device".into())
        );
        let clock = playback.clock();
        assert_eq!((clock.position_ms, clock.rate), (1500.0, 0.5));
        assert!(!clock.playing);
        // Past the end stops at the end, as with a device.
        playback.command(MixerCommand::Seek(9000.0)).unwrap();
        let clock = playback.clock();
        assert_eq!(clock.position_ms, clock.length_ms);
    }

    #[test]
    fn silent_seeks_follow_the_active_timeline_without_a_song() {
        use crate::{Session, Transport};
        use hs_core::{Channel, ChannelProps, Edit};
        use osu_format::{Hitsound, SampleSet};

        let root = tempfile::tempdir().unwrap();
        let mapset = root.path().join("mapset");
        std::fs::create_dir(&mapset).unwrap();
        std::fs::write(
            mapset.join("Hard.osu"),
            "osu file format v14\n[General]\nMode: 0\n[Metadata]\nVersion:Hard\n[TimingPoints]\n0,500,4,2,0,100,1,0\n[HitObjects]\n256,192,3000,1,0,0:0:0:0:\n",
        )
        .unwrap();
        let mut session =
            Session::create(Arc::new(|_| {}), &mapset, &root.path().join("p"), None).unwrap();
        session.playback = Playback::with_engine(Err("no device".into()));
        session.select_diff(None).unwrap();
        assert_eq!(session.playback.clock().length_ms, 4000.0);
        session.transport(Transport::Seek { ms: 3000.0 }).unwrap();
        assert_eq!(session.playback.clock().position_ms, 3000.0);

        // A difficulty-only hit extends the range. Returning to Base must clamp
        // the playhead without resurrecting the old position on the next switch.
        let hard = Some("Hard.osu".to_owned());
        session.select_diff(hard.clone()).unwrap();
        session
            .edit(&Edit::AddChannel {
                props: ChannelProps::from(&Channel::new(
                    0,
                    "Kick",
                    SampleSet::Soft,
                    Hitsound::Normal,
                )),
                index: None,
                events: vec![],
                notes: vec![],
            })
            .unwrap();
        session
            .edit(&Edit::AddEvents {
                diff: hard.clone(),
                events: vec![(1, 6000)],
            })
            .unwrap();
        assert_eq!(
            session.playback.clock().length_ms,
            session.workspace().length_ms
        );
        session.transport(Transport::Seek { ms: 9000.0 }).unwrap();
        assert_eq!(session.playback.clock().position_ms, 7000.0);
        session.select_diff(None).unwrap();
        assert_eq!(session.playback.clock().position_ms, 4000.0);
        session.select_diff(hard).unwrap();
        assert_eq!(session.playback.clock().position_ms, 4000.0);
        assert!(session.transport(Transport::Play).is_err());
    }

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
            fx: None,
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

        let mut playback = Playback::with_engine(Err("no output device for this test".into()));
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
