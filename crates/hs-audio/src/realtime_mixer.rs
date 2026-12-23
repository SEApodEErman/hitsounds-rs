//! The real-time mixer: song (original or stem) plus scheduled hitsound voices.
//!
//! It is a plain struct with no device attached, so tests can render it offline.
//! [`crate::engine::Engine`] drives it from the cpal callback. Every buffer handed to
//! the mixer must already be stereo at the mixer's sample rate.

use crate::stretch::Stretcher;
use crate::{AudioBuffer, MonitorSource};
use std::sync::Arc;
use std::sync::mpsc::Sender;

/// Audio allocations retired from the mixer so the output control thread can drop
/// them off the real-time audio callback thread.
pub(crate) enum Retired {
    Buffer(Arc<AudioBuffer>),
    Schedule(Vec<Scheduled>),
}

impl Retired {
    pub(crate) fn discard(self) {
        match self {
            Self::Buffer(buf) => drop(buf),
            Self::Schedule(schedule) => drop(schedule),
        }
    }
}

/// A hitsound voice that starts when the song reaches `time_ms`.
#[derive(Debug, Clone)]
pub struct Scheduled {
    pub time_ms: f64,
    /// Loop until this song time for a sustained sample.
    pub end_ms: Option<f64>,
    pub buffer: Arc<AudioBuffer>,
    /// Linear gain.
    pub gain: f32,
    /// How many playbacks of `buffer` may ring at once; 0 means no limit. stable
    /// allows [`FILE_VOICES`] per file and [`SKIN_DEFAULT_VOICES`] for its built-in
    /// defaults, and one more takes over the playback that has run longest (findings
    /// §13, OQ-11). `buffer` identity stands for the file.
    pub max_voices: u8,
}

/// Simultaneous playbacks stable allows per beatmap or skin sample file.
pub const FILE_VOICES: u8 = 8;
/// Simultaneous playbacks stable allows per built-in default sample.
pub const SKIN_DEFAULT_VOICES: u8 = 5;

#[derive(Debug, Clone)]
pub enum MixerCommand {
    Play,
    Pause,
    Seek(f64),
    SetRate(f64),
    /// Keep the song's pitch when the rate is not 1 (D-90). Off = tape-style
    /// varispeed, lower and slower.
    SetKeepPitch(bool),
    SetMonitor(MonitorSource),
    SetMusic {
        original: Option<Arc<AudioBuffer>>,
        stem: Option<Arc<AudioBuffer>>,
    },
    /// Replaces all scheduled voices. Must be sorted by time.
    SetSchedule(Vec<Scheduled>),
    /// Monitoring levels (D-77), linear. `hitsounds` scales scheduled hits and
    /// `auditions` scales one-shots, so muting every channel still lets the sample
    /// browser audition. Applied to voices already sounding as well.
    SetVolumes {
        music: f32,
        hitsounds: f32,
        auditions: f32,
    },
    /// Shifts the song against the hitsound clock (positive = song later).
    SetMusicOffset(f64),
    /// Plays a buffer immediately, whether or not the transport runs (auditioning).
    OneShot {
        buffer: Arc<AudioBuffer>,
        gain: f32,
    },
    /// Wraps playback around a region, seamlessly (D-206); `None` plays on as usual.
    /// A playhead outside the region moves to its start.
    SetLoop(Option<LoopRegion>),
}

/// A stretch of the timeline playback repeats (D-206, the pattern loop preview).
/// Voices ringing at the wrap play on, so it never clicks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoopRegion {
    pub start_ms: f64,
    pub end_ms: f64,
    /// Whether the song plays under it.
    pub music: bool,
}

struct Voice {
    buffer: Arc<AudioBuffer>,
    /// Next frame of `buffer` to play.
    pos: usize,
    gain: f32,
    /// A scheduled hit (scaled by the hitsound level), not an audition one-shot.
    hit: bool,
    /// Output frame within the current block at which the voice starts.
    start: usize,
    /// Output frame within the current block at which the voice is cut off: a newer
    /// playback of the same file took it over, or a loop wrapped under a sustained one.
    stop: Option<usize>,
    /// Song frame a sustained voice loops until; `None` plays the buffer once.
    end_frame: Option<f64>,
    /// Song frame at output frame `start`. Only sustained voices use it.
    from: f64,
}

impl Voice {
    /// Frames played by output frame `at` of the current block.
    fn played_at(&self, at: usize) -> usize {
        self.pos + at.saturating_sub(self.start)
    }
}

/// How long playback continues past the last hitsound when no song is loaded.
const TAIL_MS: f64 = 2000.0;

pub struct Mixer {
    sample_rate: u32,
    original: Option<Arc<AudioBuffer>>,
    stem: Option<Arc<AudioBuffer>>,
    monitor: MonitorSource,
    playing: bool,
    rate: f64,
    keep_pitch: bool,
    stretcher: Stretcher,
    /// Song position in frames at the mixer rate.
    pos: f64,
    music_volume: f32,
    hitsound_volume: f32,
    audition_volume: f32,
    music_offset_frames: f64,
    schedule: Vec<Scheduled>,
    cursor: usize,
    voices: Vec<Voice>,
    scratch: Vec<f32>,
    retire: Option<Sender<Retired>>,
    looping: Option<LoopRegion>,
}

impl Mixer {
    pub fn new(sample_rate: u32) -> Self {
        let sample_rate = sample_rate.max(1);
        Self {
            sample_rate,
            original: None,
            stem: None,
            monitor: MonitorSource::Original,
            playing: false,
            rate: 1.0,
            keep_pitch: true,
            stretcher: Stretcher::new(sample_rate),
            pos: 0.0,
            music_volume: 0.6,
            hitsound_volume: 1.0,
            audition_volume: 1.0,
            music_offset_frames: 0.0,
            schedule: Vec::new(),
            cursor: 0,
            voices: Vec::with_capacity(256),
            scratch: Vec::with_capacity(8192),
            retire: None,
            looping: None,
        }
    }

    pub(crate) fn with_retire(sample_rate: u32, retire: Sender<Retired>) -> Self {
        let mut mixer = Self::new(sample_rate);
        mixer.retire = Some(retire);
        mixer
    }

    fn retire_buffer(&self, buffer: Option<Arc<AudioBuffer>>) {
        if let Some(buffer) = buffer {
            retire(self.retire.as_ref(), buffer);
        }
    }

    /// Drops the voices `keep` says no to, off the audio thread where it matters.
    fn keep_voices(&mut self, keep: impl Fn(&Voice) -> bool) {
        for voice in self.voices.extract_if(.., |v| !keep(v)) {
            retire(self.retire.as_ref(), voice.buffer);
        }
    }

    fn retire_schedule(&self, schedule: Vec<Scheduled>) {
        if let Some(tx) = &self.retire
            && !schedule.is_empty()
        {
            let _ = tx.send(Retired::Schedule(schedule));
        }
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn playing(&self) -> bool {
        self.playing
    }

    pub fn rate(&self) -> f64 {
        self.rate
    }

    pub fn monitor(&self) -> MonitorSource {
        self.monitor
    }

    /// The region playback wraps around in, if any (D-206).
    pub fn looping(&self) -> Option<LoopRegion> {
        self.looping
    }

    /// The loop region in frames, when it is a real one.
    fn loop_frames(&self) -> Option<(f64, f64)> {
        let l = self.looping?;
        let (start, end) = (self.frame_of(l.start_ms), self.frame_of(l.end_ms));
        (start.is_finite() && end.is_finite() && start >= 0.0 && end > start + 1.0)
            .then_some((start, end))
    }

    pub fn position_ms(&self) -> f64 {
        self.pos * 1000.0 / f64::from(self.sample_rate)
    }

    fn frame_of(&self, ms: f64) -> f64 {
        ms * f64::from(self.sample_rate) / 1000.0
    }

    /// Song length, or the end of the last hitsound's tail when no song is loaded.
    pub fn length_ms(&self) -> f64 {
        let music = [&self.original, &self.stem]
            .into_iter()
            .flatten()
            .map(|b| b.frames() as f64 * 1000.0 / f64::from(self.sample_rate))
            .fold(0.0, f64::max);
        if music > 0.0 {
            music
        } else {
            self.schedule.last().map_or(0.0, |s| s.time_ms + TAIL_MS)
        }
    }

    fn reset_cursor(&mut self) {
        let pos = self.pos;
        let rate = f64::from(self.sample_rate) / 1000.0;
        self.cursor = self.schedule.partition_point(|s| s.time_ms * rate < pos);
        self.keep_voices(|v| v.end_frame.is_none());
        self.resume_sustained(0);
    }

    /// Starts the sustained sounds that began before the playhead and still last, from
    /// output frame `start` of the current block.
    fn resume_sustained(&mut self, start: usize) {
        let pos = self.pos;
        let rate = f64::from(self.sample_rate) / 1000.0;
        for s in &self.schedule[..self.cursor] {
            if let Some(end) = s.end_ms.filter(|end| end * rate > pos) {
                let elapsed = ((pos - s.time_ms * rate) / self.rate).max(0.0) as usize;
                self.voices.push(Voice {
                    buffer: s.buffer.clone(),
                    pos: elapsed % s.buffer.frames().max(1),
                    gain: s.gain,
                    hit: true,
                    start,
                    stop: None,
                    end_frame: Some(end * rate),
                    from: pos,
                });
            }
        }
    }

    pub fn handle(&mut self, command: MixerCommand) {
        match command {
            MixerCommand::Play => {
                if self.looping.is_none() && self.pos >= self.frame_of(self.length_ms()) {
                    self.pos = 0.0;
                    self.stretcher.reset();
                    self.reset_cursor();
                }
                self.playing = true;
            }
            MixerCommand::Pause => self.playing = false,
            MixerCommand::Seek(ms) => {
                let ms = if ms.is_finite() {
                    ms.clamp(0.0, self.length_ms().max(0.0))
                } else {
                    0.0
                };
                self.pos = self.frame_of(ms);
                self.keep_voices(|_| false);
                self.stretcher.reset();
                self.reset_cursor();
            }
            MixerCommand::SetRate(rate) => {
                if rate.is_finite() {
                    self.rate = rate.clamp(0.1, 2.0);
                }
            }
            MixerCommand::SetKeepPitch(on) => self.keep_pitch = on,
            MixerCommand::SetMonitor(monitor) => self.monitor = monitor,
            MixerCommand::SetMusic { original, stem } => {
                // A song the mixer can't play is retired like the one it was to replace.
                let playable = |song: Option<Arc<AudioBuffer>>| match song {
                    Some(song) if !is_stereo(&song) => (None, Some(song)),
                    song => (song, None),
                };
                let (original, bad_orig) = playable(original);
                let (stem, bad_stem) = playable(stem);
                let old_orig = std::mem::replace(&mut self.original, original);
                let old_stem = std::mem::replace(&mut self.stem, stem);
                for gone in [old_orig, old_stem, bad_orig, bad_stem] {
                    self.retire_buffer(gone);
                }
                self.stretcher.reset();
            }
            MixerCommand::SetSchedule(schedule) => {
                let old = std::mem::replace(&mut self.schedule, schedule);
                self.retire_schedule(old);
                self.reset_cursor();
            }
            MixerCommand::SetVolumes {
                music,
                hitsounds,
                auditions,
            } => {
                if music.is_finite() {
                    self.music_volume = music.clamp(0.0, 2.0);
                }
                if hitsounds.is_finite() {
                    self.hitsound_volume = hitsounds.clamp(0.0, 2.0);
                }
                if auditions.is_finite() {
                    self.audition_volume = auditions.clamp(0.0, 2.0);
                }
            }
            MixerCommand::SetMusicOffset(ms) => {
                if ms.is_finite() {
                    self.music_offset_frames = self.frame_of(ms);
                    self.stretcher.reset();
                }
            }
            MixerCommand::SetLoop(region) => {
                self.looping = region;
                if let Some((start, end)) = self.loop_frames()
                    && !(start..end).contains(&self.pos)
                {
                    self.pos = start;
                    self.keep_voices(|v| !v.hit);
                    self.stretcher.reset();
                    self.reset_cursor();
                }
            }
            MixerCommand::OneShot { buffer, gain } => {
                if is_stereo(&buffer) && gain.is_finite() {
                    self.voices.push(Voice {
                        buffer,
                        pos: 0,
                        gain,
                        hit: false,
                        start: 0,
                        stop: None,
                        end_frame: None,
                        from: 0.0,
                    });
                } else {
                    self.retire_buffer(Some(buffer));
                }
            }
        }
    }

    /// The song buffer for the current monitor source. With no stem loaded, the
    /// stem position falls back to the original so the toggle never goes silent.
    fn music(&self) -> Option<Arc<AudioBuffer>> {
        match self.monitor {
            MonitorSource::Original => self.original.clone(),
            MonitorSource::Stems => self.stem.clone().or_else(|| self.original.clone()),
        }
    }

    /// Renders the next block into `out` (interleaved, `channels` per frame).
    pub fn render(&mut self, out: &mut [f32], channels: usize) {
        let channels = channels.max(1);
        let frames = out.len() / channels;
        self.scratch.clear();
        self.scratch.resize(frames * 2, 0.0);

        for v in &mut self.voices {
            v.from = self.pos;
        }
        let was_playing = self.playing;
        let mut played_frames = 0usize;
        if self.playing {
            let looped = self.loop_frames();
            let music = if self.looping.is_some_and(|l| !l.music) {
                None
            } else {
                self.music()
            };
            let per_ms = f64::from(self.sample_rate) / 1000.0;
            let end = self.frame_of(self.length_ms());
            for i in 0..frames {
                while self.cursor < self.schedule.len()
                    && self.schedule[self.cursor].time_ms * per_ms <= self.pos
                {
                    let s = &self.schedule[self.cursor];
                    if is_stereo(&s.buffer) && s.gain.is_finite() {
                        if s.max_voices > 0 && s.end_ms.is_none() {
                            take_over_oldest(&mut self.voices, &s.buffer, s.max_voices, i);
                        }
                        self.voices.push(Voice {
                            buffer: s.buffer.clone(),
                            pos: 0,
                            gain: s.gain,
                            hit: true,
                            start: i,
                            stop: None,
                            end_frame: s.end_ms.map(|t| t * per_ms),
                            from: self.pos,
                        });
                    }
                    self.cursor += 1;
                }
                if let Some(m) = &music {
                    let at = self.pos - self.music_offset_frames;
                    let lr = self.stretcher.frame(m, at, self.rate, self.keep_pitch);
                    for (c, v) in lr.into_iter().enumerate() {
                        self.scratch[i * 2 + c] += v * self.music_volume;
                    }
                }
                played_frames = i + 1;
                self.pos += self.rate;
                if let Some((start, stop)) = looped {
                    if self.pos >= stop {
                        // D-206: wrap to the start; hits from there on play again and
                        // ringing voices finish.
                        self.pos = start + (self.pos - stop).rem_euclid(stop - start);
                        self.cursor = self
                            .schedule
                            .partition_point(|s| s.time_ms * per_ms < start);
                        self.stretcher.reset();
                        // A sustained sound lasts until a song time, which the wrap just
                        // moved away from: left alone it would never end, and each pass
                        // would add another. Stop it here; the ones that belong at the
                        // new position start again.
                        for v in self.voices.iter_mut().filter(|v| v.end_frame.is_some()) {
                            v.stop.get_or_insert(i + 1);
                        }
                        self.resume_sustained(i + 1);
                    }
                } else if self.pos >= end {
                    self.playing = false;
                    break;
                }
            }
        }

        for v in &mut self.voices {
            if !is_stereo(&v.buffer) {
                v.pos = v.buffer.frames();
                v.start = 0;
                continue;
            }
            let total = v.buffer.frames();
            let gain = v.gain
                * if v.hit {
                    self.hitsound_volume
                } else {
                    self.audition_volume
                };
            if let Some(end) = v.end_frame {
                if was_playing && total != 0 {
                    let left = ((end - v.from) / self.rate).ceil().max(0.0) as usize;
                    let stop = v
                        .start
                        .saturating_add(left)
                        .min(v.stop.unwrap_or(played_frames))
                        .min(played_frames);
                    for i in v.start..stop {
                        self.scratch[i * 2] += v.buffer.samples[v.pos * 2] * gain;
                        self.scratch[i * 2 + 1] += v.buffer.samples[v.pos * 2 + 1] * gain;
                        v.pos += 1;
                        if v.pos == total {
                            v.pos = 0;
                        }
                    }
                }
                v.start = 0;
                continue;
            }
            let until = v.stop.unwrap_or(frames).min(frames);
            let n = until.saturating_sub(v.start).min(total - v.pos.min(total));
            let src = &v.buffer.samples[v.pos * 2..(v.pos + n) * 2];
            let dst = &mut self.scratch[v.start * 2..(v.start + n) * 2];
            for (d, s) in dst.iter_mut().zip(src) {
                *d += s * gain;
            }
            v.pos += n;
            v.start = 0;
        }
        let pos = self.pos;
        self.keep_voices(|v| {
            v.stop.is_none()
                && v.end_frame
                    .map_or(v.pos < v.buffer.frames(), |end| pos < end)
        });

        for (frame, lr) in out
            .chunks_exact_mut(channels)
            .zip(self.scratch.as_chunks::<2>().0)
        {
            let clean = |v: f32| {
                if v.is_finite() {
                    v.clamp(-1.0, 1.0)
                } else {
                    0.0
                }
            };
            let (l, r) = (clean(lr[0]), clean(lr[1]));
            match frame {
                [mono] => *mono = (l + r) * 0.5,
                [a, b, rest @ ..] => {
                    *a = l;
                    *b = r;
                    rest.fill(0.0);
                }
                [] => {}
            }
        }
    }
}

/// Lets go of `buffer` on the audio thread. Freeing it there could make the sound skip,
/// so the last owner sends it to the control thread to be freed. Sending can take memory
/// too, so a buffer something else still holds, as the schedule holds most hits', is
/// only let go of.
fn retire(tx: Option<&Sender<Retired>>, buffer: Arc<AudioBuffer>) {
    if let Some(tx) = tx
        && Arc::strong_count(&buffer) == 1
    {
        let _ = tx.send(Retired::Buffer(buffer));
    }
}

fn is_stereo(buf: &Arc<AudioBuffer>) -> bool {
    buf.channels == 2 && buf.samples.len() >= buf.frames().saturating_mul(2)
}

/// The song times at which a scheduled playback takes over a ringing one of the same
/// buffer, because `max_voices` of it already ring (OQ-11): the moments a listener
/// hears something cut short. The schedule must be sorted by time. It follows the
/// mixer's rule: looped slider bodies and unlimited sounds never count, and the voice
/// that has played longest is the one stopped. The Difficulty review lists these as
/// *cut short* (keysounds.md §12.8).
pub fn cut_short(schedule: &[Scheduled]) -> Vec<f64> {
    let mut ringing: std::collections::HashMap<*const AudioBuffer, Vec<f64>> =
        std::collections::HashMap::new();
    let mut cut = Vec::new();
    for s in schedule {
        if s.max_voices == 0 || s.end_ms.is_some() {
            continue;
        }
        let ends = ringing.entry(Arc::as_ptr(&s.buffer)).or_default();
        ends.retain(|&end| end > s.time_ms);
        if ends.len() >= usize::from(s.max_voices) {
            cut.push(s.time_ms);
            // Every playback of one buffer lasts as long, so the oldest ends first.
            if let Some(oldest) = ends
                .iter()
                .enumerate()
                .min_by(|a, b| a.1.total_cmp(b.1))
                .map(|(i, _)| i)
            {
                ends.swap_remove(oldest);
            }
        }
        ends.push(s.time_ms + s.buffer.duration_ms());
    }
    cut
}

/// Stops the longest-running playback of `buffer` at output frame `at` when `limit`
/// of them are still ringing, so a new one can start (OQ-11). Only scheduled one-shot
/// hits count: auditions, loops and the song don't.
fn take_over_oldest(voices: &mut [Voice], buffer: &Arc<AudioBuffer>, limit: u8, at: usize) {
    let mut count = 0;
    let mut oldest: Option<&mut Voice> = None;
    for v in voices.iter_mut().filter(|v| {
        v.hit
            && v.end_frame.is_none()
            && v.stop.is_none()
            && Arc::ptr_eq(&v.buffer, buffer)
            && v.played_at(at) < v.buffer.frames()
    }) {
        count += 1;
        if oldest
            .as_ref()
            .is_none_or(|o| v.played_at(at) > o.played_at(at))
        {
            oldest = Some(v);
        }
    }
    if count >= usize::from(limit)
        && let Some(v) = oldest
    {
        v.stop = Some(at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 1000; // 1 frame = 1 ms keeps the arithmetic readable

    fn click(frames: usize, value: f32) -> Arc<AudioBuffer> {
        Arc::new(AudioBuffer {
            sample_rate: RATE,
            channels: 2,
            samples: vec![value; frames * 2],
        })
    }

    fn render(mixer: &mut Mixer, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; frames * 2];
        mixer.render(&mut out, 2);
        out.chunks(2).map(|f| f[0]).collect()
    }

    #[test]
    fn scheduled_voice_starts_on_its_frame_across_blocks() {
        let mut m = Mixer::new(RATE);
        m.handle(MixerCommand::SetMusic {
            original: Some(click(1000, 0.0)),
            stem: None,
        });
        m.handle(MixerCommand::SetSchedule(vec![Scheduled {
            time_ms: 150.0,
            end_ms: None,
            buffer: click(3, 0.5),
            gain: 1.0,
            max_voices: 0,
        }]));
        m.handle(MixerCommand::Play);
        let mut out = render(&mut m, 100);
        out.extend(render(&mut m, 100));
        let first = out.iter().position(|s| *s != 0.0);
        assert_eq!(first, Some(150));
        assert_eq!(&out[150..154], &[0.5, 0.5, 0.5, 0.0]);
    }

    #[test]
    fn seek_skips_past_events_and_plays_the_one_under_the_playhead() {
        let mut m = Mixer::new(RATE);
        m.handle(MixerCommand::SetMusic {
            original: Some(click(1000, 0.0)),
            stem: None,
        });
        m.handle(MixerCommand::SetSchedule(vec![
            Scheduled {
                time_ms: 100.0,
                end_ms: None,
                buffer: click(1, 0.25),
                gain: 1.0,
                max_voices: 0,
            },
            Scheduled {
                time_ms: 200.0,
                end_ms: None,
                buffer: click(1, 0.5),
                gain: 1.0,
                max_voices: 0,
            },
        ]));
        m.handle(MixerCommand::Seek(200.0));
        m.handle(MixerCommand::Play);
        let out = render(&mut m, 10);
        assert_eq!(out[0], 0.5);
        assert!(out[1..].iter().all(|s| *s == 0.0));
    }

    #[test]
    fn a_short_loop_beyond_the_song_stays_in_range_at_double_speed() {
        let mut m = Mixer::new(RATE);
        m.handle(MixerCommand::SetLoop(Some(LoopRegion {
            start_ms: 10.0,
            end_ms: 11.25,
            music: false,
        })));
        m.handle(MixerCommand::SetRate(2.0));
        m.handle(MixerCommand::Play);
        assert_eq!(m.position_ms(), 10.0);
        for _ in 0..10 {
            render(&mut m, 1);
            assert!((10.0..11.25).contains(&m.position_ms()));
        }
    }

    #[test]
    fn a_loop_region_repeats_its_hits_and_lets_tails_ring_over_the_wrap() {
        // D-206: hits at 0 and 50 in a 100 ms loop, with a 30 ms tail on the second.
        let mut m = Mixer::new(RATE);
        m.handle(MixerCommand::SetMusic {
            original: Some(click(1000, 0.3)),
            stem: None,
        });
        m.handle(MixerCommand::SetVolumes {
            music: 1.0,
            hitsounds: 1.0,
            auditions: 1.0,
        });
        m.handle(MixerCommand::SetSchedule(vec![
            Scheduled {
                time_ms: 0.0,
                end_ms: None,
                buffer: click(1, 0.25),
                gain: 1.0,
                max_voices: 0,
            },
            Scheduled {
                time_ms: 50.0,
                end_ms: None,
                buffer: click(60, 0.125),
                gain: 1.0,
                max_voices: 0,
            },
            Scheduled {
                time_ms: 500.0,
                end_ms: None,
                buffer: click(1, 0.5),
                gain: 1.0,
                max_voices: 0,
            },
        ]));
        m.handle(MixerCommand::Seek(400.0));
        m.handle(MixerCommand::SetLoop(Some(LoopRegion {
            start_ms: 0.0,
            end_ms: 100.0,
            music: false,
        })));
        assert_eq!(m.position_ms(), 0.0, "moved into the region");
        m.handle(MixerCommand::Play);
        let mut out = render(&mut m, 120);
        out.extend(render(&mut m, 130));
        // No song under the loop, and the hit at 500 never plays.
        assert_eq!(out[1], 0.0);
        assert!(out.iter().all(|s| *s != 0.5 && *s != 0.3));
        // The first hit at 0, 100 and 200; the tail from 50 rings on past 100.
        for at in [0, 100, 200] {
            assert_eq!(out[at], 0.25 + if at == 0 { 0.0 } else { 0.125 }, "{at}");
        }
        assert_eq!(out[99], 0.125);
        assert_eq!(out[109], 0.125);
        assert_eq!(out[110], 0.0, "the tail ends 60 frames after 50");
        assert_eq!(out[150], 0.125);
        assert!(m.playing());
        assert!(m.position_ms() >= 50.0 && m.position_ms() < 51.0);
        // Cleared: plays on from where it is.
        m.handle(MixerCommand::SetLoop(None));
        let out = render(&mut m, 500);
        assert!(out.iter().any(|s| (*s - 0.8).abs() < 1e-6), "song and hit");
    }

    #[test]
    fn monitor_toggle_keeps_position() {
        let mut m = Mixer::new(RATE);
        m.handle(MixerCommand::SetMusic {
            original: Some(click(1000, 0.2)),
            stem: Some(click(1000, -0.2)),
        });
        m.handle(MixerCommand::SetVolumes {
            music: 1.0,
            hitsounds: 1.0,
            auditions: 1.0,
        });
        m.handle(MixerCommand::Play);
        assert_eq!(render(&mut m, 50)[10], 0.2);
        m.handle(MixerCommand::SetMonitor(MonitorSource::Stems));
        assert_eq!(render(&mut m, 50)[10], -0.2);
        assert_eq!(m.position_ms(), 100.0);
    }

    #[test]
    fn half_rate_plays_song_at_half_speed_but_hitsounds_at_full_speed() {
        let mut m = Mixer::new(RATE);
        m.handle(MixerCommand::SetMusic {
            original: Some(click(1000, 0.0)),
            stem: None,
        });
        m.handle(MixerCommand::SetSchedule(vec![Scheduled {
            time_ms: 50.0,
            end_ms: None,
            buffer: click(4, 0.5),
            gain: 1.0,
            max_voices: 0,
        }]));
        m.handle(MixerCommand::SetRate(0.5));
        m.handle(MixerCommand::Play);
        let out = render(&mut m, 200);
        // Song time 50 ms is reached after 100 output frames; the click still lasts 4 frames.
        assert_eq!(out.iter().position(|s| *s != 0.0), Some(100));
        assert_eq!(out.iter().filter(|s| **s != 0.0).count(), 4);
        assert_eq!(m.position_ms(), 100.0);
    }

    #[test]
    fn slowed_song_keeps_its_pitch_unless_turned_off() {
        // Slowing the song keeps its pitch (D-90). 441 Hz has 882 zero crossings a
        // second; slowing it like a tape to 0.5x would halve that.
        const HZ: u32 = 48_000;
        let samples = (0..HZ as usize * 2)
            .flat_map(|i| {
                let s = (i as f32 * 441.0 * std::f32::consts::TAU / HZ as f32).sin() * 0.5;
                [s, s]
            })
            .collect();
        let song = Arc::new(AudioBuffer {
            sample_rate: HZ,
            channels: 2,
            samples,
        });
        let crossings = |keep: bool| {
            let mut m = Mixer::new(HZ);
            m.handle(MixerCommand::SetMusic {
                original: Some(song.clone()),
                stem: None,
            });
            m.handle(MixerCommand::SetVolumes {
                music: 1.0,
                hitsounds: 1.0,
                auditions: 1.0,
            });
            m.handle(MixerCommand::SetRate(0.5));
            m.handle(MixerCommand::SetKeepPitch(keep));
            m.handle(MixerCommand::Play);
            let out = render(&mut m, HZ as usize);
            assert_eq!(m.position_ms(), 500.0);
            out.windows(2)
                .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
                .count() as i64
        };
        assert!((crossings(true) - 882).abs() <= 8);
        assert!((crossings(false) - 441).abs() <= 2);
    }

    #[test]
    fn stops_at_the_end_and_one_shots_play_while_paused() {
        let mut m = Mixer::new(RATE);
        m.handle(MixerCommand::SetMusic {
            original: Some(click(20, 0.0)),
            stem: None,
        });
        m.handle(MixerCommand::Play);
        render(&mut m, 50);
        assert!(!m.playing());
        m.handle(MixerCommand::OneShot {
            buffer: click(2, 0.3),
            gain: 1.0,
        });
        assert_eq!(&render(&mut m, 4), &[0.3, 0.3, 0.0, 0.0]);
    }

    #[test]
    fn mono_and_surround_outputs() {
        let mut m = Mixer::new(RATE);
        m.handle(MixerCommand::OneShot {
            buffer: click(1, 0.4),
            gain: 1.0,
        });
        let mut mono = vec![0.0; 2];
        m.render(&mut mono, 1);
        assert_eq!(mono, vec![0.4, 0.0]);
        m.handle(MixerCommand::OneShot {
            buffer: click(1, 0.4),
            gain: 1.0,
        });
        let mut six = vec![9.0; 6];
        m.render(&mut six, 6);
        assert_eq!(six, vec![0.4, 0.4, 0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn levels_scale_sounding_voices_and_muting_hits_keeps_auditions() {
        let mut m = Mixer::new(RATE);
        m.handle(MixerCommand::SetMusic {
            original: Some(click(1000, 0.0)),
            stem: None,
        });
        m.handle(MixerCommand::SetSchedule(vec![Scheduled {
            time_ms: 0.0,
            end_ms: None,
            buffer: click(10, 0.5),
            gain: 1.0,
            max_voices: 0,
        }]));
        m.handle(MixerCommand::Play);
        assert_eq!(render(&mut m, 2), vec![0.5, 0.5]);
        // D-77: a level change reaches a hit that is already ringing.
        m.handle(MixerCommand::SetVolumes {
            music: 1.0,
            hitsounds: 0.5,
            auditions: 1.0,
        });
        assert_eq!(render(&mut m, 2), vec![0.25, 0.25]);
        m.handle(MixerCommand::SetVolumes {
            music: 1.0,
            hitsounds: 0.0,
            auditions: 0.5,
        });
        m.handle(MixerCommand::OneShot {
            buffer: click(1, 0.4),
            gain: 1.0,
        });
        assert_eq!(render(&mut m, 2), vec![0.2, 0.0]);
    }

    #[test]
    fn music_level_scales_the_song() {
        let mut m = Mixer::new(RATE);
        m.handle(MixerCommand::SetMusic {
            original: Some(click(1000, 0.5)),
            stem: None,
        });
        m.handle(MixerCommand::SetVolumes {
            music: 0.5,
            hitsounds: 1.0,
            auditions: 1.0,
        });
        m.handle(MixerCommand::Play);
        assert_eq!(render(&mut m, 1), vec![0.25]);
        m.handle(MixerCommand::SetVolumes {
            music: 0.0,
            hitsounds: 1.0,
            auditions: 1.0,
        });
        assert_eq!(render(&mut m, 1), vec![0.0]);
    }

    #[test]
    fn looped_slider_sample_resumes_after_seek_and_stops_at_its_tail() {
        let mut mixer = Mixer::new(RATE);
        mixer.handle(MixerCommand::SetSchedule(vec![Scheduled {
            time_ms: 10.0,
            end_ms: Some(20.0),
            buffer: click(2, 0.5),
            gain: 1.0,
            max_voices: 0,
        }]));
        mixer.handle(MixerCommand::Seek(17.0));
        mixer.handle(MixerCommand::Play);
        assert_eq!(render(&mut mixer, 6), vec![0.5, 0.5, 0.5, 0.0, 0.0, 0.0]);
    }

    /// A mixer that retires into the returned channel, with an empty song of 1 s.
    fn retiring() -> (Mixer, std::sync::mpsc::Receiver<Retired>) {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut m = Mixer::with_retire(RATE, tx);
        m.handle(MixerCommand::SetMusic {
            original: Some(click(1000, 0.0)),
            stem: None,
        });
        (m, rx)
    }

    #[test]
    fn the_last_owner_of_a_buffer_never_frees_it_on_the_audio_thread() {
        let one_shot = |m: &mut Mixer| {
            m.handle(MixerCommand::OneShot {
                buffer: click(500, 0.1),
                gain: 1.0,
            });
        };
        let hit = |time_ms: f64| Scheduled {
            time_ms,
            end_ms: Some(900.0),
            buffer: click(4, 0.1),
            gain: 1.0,
            max_voices: 0,
        };
        type Step = fn(&mut Mixer);
        let steps: [(&str, Step); 4] = [
            ("seek", |m| m.handle(MixerCommand::Seek(100.0))),
            ("finished", |m| {
                render(m, 600);
            }),
            ("rejected song", |m| {
                m.handle(MixerCommand::SetMusic {
                    original: None,
                    stem: Some(Arc::new(AudioBuffer {
                        sample_rate: RATE,
                        channels: 1,
                        samples: vec![0.0; 4],
                    })),
                });
            }),
            ("new schedule", |m| {
                m.handle(MixerCommand::SetSchedule(Vec::new()));
            }),
        ];
        for (what, step) in steps {
            let (mut m, rx) = retiring();
            one_shot(&mut m);
            m.handle(MixerCommand::SetSchedule(vec![hit(0.0)]));
            m.handle(MixerCommand::Seek(0.0));
            let _ = rx.try_iter().count();
            one_shot(&mut m);
            m.handle(MixerCommand::Play);
            render(&mut m, 1);
            // Everything the mixer lets go of, watched from outside it.
            let held: Vec<std::sync::Weak<AudioBuffer>> = m
                .voices
                .iter()
                .map(|v| Arc::downgrade(&v.buffer))
                .chain(m.original.iter().map(Arc::downgrade))
                .collect();
            step(&mut m);
            assert!(
                held.iter().all(|b| b.strong_count() > 0),
                "{what}: a buffer was freed in the mixer"
            );
            assert!(rx.try_iter().count() > 0, "{what}: nothing was retired");
        }
    }

    #[test]
    fn a_buffer_the_schedule_still_holds_is_not_retired() {
        let (mut m, rx) = retiring();
        m.handle(MixerCommand::SetSchedule(every_200_ms(
            &click(10, 0.1),
            3,
            0,
        )));
        m.handle(MixerCommand::Play);
        render(&mut m, 900);
        assert!(m.voices.is_empty(), "every hit has ended");
        assert_eq!(rx.try_iter().count(), 0);
    }

    #[test]
    fn a_sustained_sound_under_a_loop_neither_piles_up_nor_rings_past_its_end() {
        for (time_ms, end_ms, sounding) in [
            // To the end of the loop, past it, just short of it, and well inside.
            (100.0, 1000.0, 900),
            (100.0, 1200.0, 900),
            (100.0, 995.0, 895),
            (100.0, 500.0, 400),
        ] {
            let mut m = Mixer::new(RATE);
            m.handle(MixerCommand::SetSchedule(vec![Scheduled {
                time_ms,
                end_ms: Some(end_ms),
                buffer: click(50, 0.1),
                gain: 1.0,
                max_voices: 0,
            }]));
            m.handle(MixerCommand::SetLoop(Some(LoopRegion {
                start_ms: 0.0,
                end_ms: 1000.0,
                music: false,
            })));
            m.handle(MixerCommand::Play);
            // Blocks of 30 ms, so the wrap falls inside one.
            let mut out = Vec::new();
            while out.len() < 5000 {
                out.extend(render(&mut m, 30));
                assert!(m.voices.len() <= 1, "until {end_ms}: voices pile up");
            }
            for (i, pass) in out.as_chunks::<1000>().0.iter().enumerate() {
                let from = pass.iter().position(|s| *s != 0.0);
                assert_eq!(from, Some(100), "until {end_ms}, pass {i}");
                let heard = pass.iter().filter(|s| **s == 0.1).count();
                assert_eq!(heard, sounding, "until {end_ms}, pass {i}");
            }
        }
    }

    #[test]
    fn a_sustained_sound_from_before_the_loop_comes_back_on_every_pass() {
        let mut m = Mixer::new(RATE);
        m.handle(MixerCommand::SetSchedule(vec![Scheduled {
            time_ms: 50.0,
            end_ms: Some(300.0),
            buffer: click(7, 0.1),
            gain: 1.0,
            max_voices: 0,
        }]));
        m.handle(MixerCommand::SetLoop(Some(LoopRegion {
            start_ms: 200.0,
            end_ms: 600.0,
            music: false,
        })));
        m.handle(MixerCommand::Play);
        let mut out = Vec::new();
        while out.len() < 1600 {
            out.extend(render(&mut m, 30));
        }
        for pass in out.as_chunks::<400>().0 {
            assert!(pass[..100].iter().all(|s| *s == 0.1));
            assert!(pass[100..].iter().all(|s| *s == 0.0));
        }
    }

    fn every_200_ms(buffer: &Arc<AudioBuffer>, count: usize, max_voices: u8) -> Vec<Scheduled> {
        (0..count)
            .map(|i| Scheduled {
                time_ms: i as f64 * 200.0,
                end_ms: None,
                buffer: buffer.clone(),
                gain: 1.0,
                max_voices,
            })
            .collect()
    }

    fn voices(out: &[f32], frame: usize, each: f32) -> usize {
        (out[frame] / each).round() as usize
    }

    #[test]
    fn cut_short_finds_the_playbacks_that_take_over_a_ringing_one() {
        let long = click(2000, 0.01);
        // A 2 s sample every 200 ms: the 9th (1600 ms) and 10th (1800 ms) take over.
        assert_eq!(
            cut_short(&every_200_ms(&long, 10, FILE_VOICES)),
            [1600.0, 1800.0]
        );
        // A skin default allows 5: the 6th onwards.
        assert_eq!(
            cut_short(&every_200_ms(&long, 7, SKIN_DEFAULT_VOICES)),
            [1000.0, 1200.0]
        );
        // Short samples end before the next starts, so nothing is cut.
        assert!(cut_short(&every_200_ms(&click(150, 0.01), 20, FILE_VOICES)).is_empty());
        // Two different files don't limit each other, and unlimited sounds never count.
        let mut both = every_200_ms(&long, 6, FILE_VOICES);
        both.extend(every_200_ms(&click(2000, 0.01), 6, FILE_VOICES));
        both.sort_by(|a, b| a.time_ms.total_cmp(&b.time_ms));
        assert!(cut_short(&both).is_empty());
        assert!(cut_short(&every_200_ms(&long, 12, 0)).is_empty());
    }

    #[test]
    fn a_ninth_playback_of_one_file_takes_over_the_oldest() {
        // OQ-11: a 2 s sample every 200 ms keeps 8 playbacks; the 9th, at 1600 ms,
        // stops the one from 0 ms.
        let mut m = Mixer::new(RATE);
        m.handle(MixerCommand::SetMusic {
            original: Some(click(4000, 0.0)),
            stem: None,
        });
        m.handle(MixerCommand::SetSchedule(every_200_ms(
            &click(2000, 0.01),
            10,
            FILE_VOICES,
        )));
        m.handle(MixerCommand::Play);
        let mut out = Vec::new();
        for _ in 0..30 {
            out.extend(render(&mut m, 100));
        }
        assert_eq!(voices(&out, 1500, 0.01), 8);
        assert_eq!(
            voices(&out, 1650, 0.01),
            8,
            "the oldest stopped when the 9th started"
        );
        assert_eq!(voices(&out, 1900, 0.01), 8);
        // The 200 ms playback was cut at 1800 ms; the rest end on their own.
        assert_eq!(voices(&out, 2100, 0.01), 8);
        assert_eq!(voices(&out, 2500, 0.01), 7);
    }

    #[test]
    fn built_in_defaults_keep_five_and_different_files_dont_limit_each_other() {
        let mut m = Mixer::new(RATE);
        m.handle(MixerCommand::SetMusic {
            original: Some(click(4000, 0.0)),
            stem: None,
        });
        let mut schedule = every_200_ms(&click(2000, 0.01), 10, SKIN_DEFAULT_VOICES);
        schedule.extend(every_200_ms(&click(2000, 0.1), 10, FILE_VOICES));
        schedule.sort_by(|a, b| a.time_ms.total_cmp(&b.time_ms));
        m.handle(MixerCommand::SetSchedule(schedule));
        m.handle(MixerCommand::Play);
        let out = render(&mut m, 1700);
        // 5 of the skin default and 8 of the file at 1650 ms, mixed together.
        assert!(
            (out[1650] - (5.0 * 0.01 + 8.0 * 0.1)).abs() < 1e-4,
            "{}",
            out[1650]
        );
        assert!((out[900] - 5.0 * (0.01 + 0.1)).abs() < 1e-4, "{}", out[900]);
    }

    #[test]
    fn unlimited_voices_and_auditions_are_never_taken_over() {
        let mut m = Mixer::new(RATE);
        m.handle(MixerCommand::SetMusic {
            original: Some(click(4000, 0.0)),
            stem: None,
        });
        let buffer = click(2000, 0.01);
        m.handle(MixerCommand::SetSchedule(every_200_ms(&buffer, 10, 0)));
        m.handle(MixerCommand::OneShot { buffer, gain: 1.0 });
        m.handle(MixerCommand::Play);
        let out = render(&mut m, 1900);
        assert_eq!(voices(&out, 1850, 0.01), 11);
    }
}
