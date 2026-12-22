//! The output device: a cpal stream that drives a [`Mixer`].
//!
//! The stream lives on its own thread (cpal streams are not `Send` on every
//! platform). Commands cross over a channel that the audio callback drains without
//! blocking, and the callback publishes a clock snapshot the UI reads. The mixer
//! survives stream replacement when the OS invalidates the output device or it goes
//! away (cross-platform.md §17.6), on every OS.

use crate::realtime_mixer::{Mixer, MixerCommand, Retired};
use crate::{MonitorSource, TransportState};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{
    ErrorKind, FromSample, I24, OutputCallbackInfo, SampleFormat, SizedSample, StreamConfig,
    SupportedStreamConfig, SupportedStreamConfigRange, U24,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("no audio output device is available")]
    NoDevice,
    #[error("audio device error: {0}")]
    Device(String),
    #[error("unsupported output sample format {0}")]
    Format(String),
    /// The driver never came back from opening the device (D-209).
    #[error("the audio device did not answer")]
    Timeout,
}

/// What the listener hears at instant `at`.
#[derive(Debug, Clone, Copy)]
struct Clock {
    position_ms: f64,
    at: Instant,
    playing: bool,
    rate: f64,
    monitor: MonitorSource,
    length_ms: f64,
    /// Output latency of the last callback: a seek is heard this long after it is sent.
    latency: Duration,
    /// Seeks sent to the render thread. While the render thread has handled fewer, its
    /// position is from before the latest seek and must not replace it (D-92).
    seeks: u64,
}

/// Latency reports above this are treated as bogus and clamped.
const MAX_LATENCY: Duration = Duration::from_millis(250);
const RETRY_INTERVAL: Duration = Duration::from_millis(200);
/// A stream that failed sooner than this after it opened counts against its device
/// (see [`Backoff`]); one that played this long was a good one that ended.
const STABLE: Duration = Duration::from_secs(2);
/// The longest wait before a device that keeps failing is opened again.
const BACKOFF_MAX: Duration = Duration::from_secs(5);
/// How long the first device may take to open before the app goes on without sound
/// (D-209). Waking a Bluetooth headset can take a few seconds.
const OPEN_WAIT: Duration = Duration::from_secs(5);
/// How long closing the engine waits for a driver that is stuck (D-209).
const CLOSE_WAIT: Duration = Duration::from_secs(2);

struct RenderState {
    rx: Receiver<MixerCommand>,
    mixer: Mixer,
    block: Vec<f32>,
    /// Seeks the mixer has handled, compared with [`Clock::seeks`].
    seeks: u64,
}

#[derive(Clone)]
struct Output {
    render: Arc<Mutex<RenderState>>,
    clock: Arc<Mutex<Clock>>,
    worker: std::thread::Thread,
}

/// How long to wait before opening the next stream after one failed (cross-platform.md
/// cross-platform.md §17.6).
///
/// A stream that played for a while and then failed, such as headphones pulled out,
/// is replaced at once. A device that fails right after it opens would otherwise be
/// opened and dropped again as fast as the thread can go, so each such failure in a
/// row doubles the wait: 0.2 s, 0.4 s, and so on up to [`BACKOFF_MAX`]. A stream that
/// plays for [`STABLE`] starts the count again.
#[derive(Default)]
struct Backoff {
    /// When the stream that is open now was opened.
    opened: Option<Instant>,
    /// Streams in a row that failed sooner than [`STABLE`] after they opened.
    quick: u32,
    /// The earliest time the next stream may open.
    not_before: Option<Instant>,
}

impl Backoff {
    fn opened(&mut self, now: Instant) {
        self.opened = Some(now);
    }

    fn failed(&mut self, now: Instant) {
        let quick = self
            .opened
            .take()
            .is_some_and(|at| now.saturating_duration_since(at) < STABLE);
        self.quick = if quick {
            self.quick.saturating_add(1)
        } else {
            0
        };
        let wait = match self.quick {
            0 => Duration::ZERO,
            n => RETRY_INTERVAL
                .saturating_mul(1 << (n - 1).min(5))
                .min(BACKOFF_MAX),
        };
        self.not_before = Some(now + wait);
    }

    fn ready(&self, now: Instant) -> bool {
        self.not_before.is_none_or(|at| now >= at)
    }
}

/// An open stream and the flag only its own error callback raises. The callback of a
/// stream that was already dropped can still arrive late, from the audio host's own
/// thread. It raises that old stream's flag, which nothing reads any more, so it can't
/// make the worker drop and reopen the stream that replaced it.
struct Live<S> {
    /// Held to keep it playing: dropping the stream stops it. Only the tests read it.
    #[allow(dead_code)]
    stream: S,
    failed: Arc<AtomicBool>,
}

/// The one open stream and when to replace it (cross-platform.md §17.6). Generic over the
/// stream so the replacing can be tested without a device.
struct Keeper<S> {
    live: Option<Live<S>>,
    backoff: Backoff,
}

impl<S> Keeper<S> {
    fn new(first: Live<S>, now: Instant) -> Self {
        let mut backoff = Backoff::default();
        backoff.opened(now);
        Self {
            live: Some(first),
            backoff,
        }
    }

    fn is_open(&self) -> bool {
        self.live.is_some()
    }

    /// Drops the stream if its own error callback raised its flag. `true` when it did.
    fn reap(&mut self, now: Instant) -> bool {
        let failed = self
            .live
            .as_ref()
            .is_some_and(|live| live.failed.load(Ordering::Acquire));
        if failed {
            self.live = None;
            self.backoff.failed(now);
        }
        failed
    }

    /// Opens the next stream with `open` if none is open and the wait is over. `open`
    /// returns `None` when the device can't be opened, which is tried again at the next
    /// call.
    fn reopen(&mut self, now: Instant, open: impl FnOnce() -> Option<Live<S>>) {
        if self.live.is_none() && self.backoff.ready(now) {
            self.live = open();
            if self.live.is_some() {
                self.backoff.opened(now);
            }
        }
    }
}

/// Whether an error from the stream means it must be opened again (cross-platform.md
/// cross-platform.md §17.6), such as headphones unplugged or PipeWire restarting.
fn is_device_loss(kind: ErrorKind) -> bool {
    matches!(
        kind,
        ErrorKind::StreamInvalidated | ErrorKind::DeviceNotAvailable
    )
}

/// What a stream's error callback does: raises `failed`, the flag of that stream only,
/// and wakes `worker` to look.
fn report(failed: &AtomicBool, worker: &std::thread::Thread, kind: ErrorKind) {
    if is_device_loss(kind) {
        failed.store(true, Ordering::Release);
        worker.unpark();
    }
}

pub struct Engine {
    tx: Sender<MixerCommand>,
    clock: Arc<Mutex<Clock>>,
    sample_rate: u32,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Engine {
    /// Opens the default output device and starts the stream. Gives up after
    /// [`OPEN_WAIT`], so a stuck driver can't hold up the caller (D-209).
    pub fn start() -> Result<Self, EngineError> {
        Self::start_with(OPEN_WAIT, run_output)
    }

    /// [`Engine::start`] with `run` as the audio thread's work, so a test can stand in
    /// for a device.
    fn start_with(
        open_wait: Duration,
        run: impl FnOnce(
            Receiver<MixerCommand>,
            Arc<Mutex<Clock>>,
            Arc<AtomicBool>,
            Sender<Result<u32, EngineError>>,
        ) + Send
        + 'static,
    ) -> Result<Self, EngineError> {
        let (tx, rx) = mpsc::channel::<MixerCommand>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<u32, EngineError>>();
        let clock = Arc::new(Mutex::new(Clock {
            position_ms: 0.0,
            at: Instant::now(),
            playing: false,
            rate: 1.0,
            monitor: MonitorSource::Original,
            length_ms: 0.0,
            latency: Duration::ZERO,
            seeks: 0,
        }));
        let stop = Arc::new(AtomicBool::new(false));

        let thread = {
            let clock = clock.clone();
            let stop = stop.clone();
            std::thread::Builder::new()
                .name("hs-audio".into())
                .spawn(move || run(rx, clock, stop, ready_tx))
                .map_err(|e| EngineError::Device(e.to_string()))?
        };
        let sample_rate = match ready_rx.recv_timeout(open_wait) {
            Ok(opened) => opened?,
            Err(RecvTimeoutError::Disconnected) => {
                return Err(EngineError::Device("audio thread exited".into()));
            }
            Err(RecvTimeoutError::Timeout) => {
                // The thread is stuck in the driver and can't be interrupted. If the
                // driver does come back, the thread sees this and closes the stream.
                stop.store(true, Ordering::Release);
                return Err(EngineError::Timeout);
            }
        };
        Ok(Self {
            tx,
            clock,
            sample_rate,
            stop,
            thread: Some(thread),
        })
    }

    /// The mixer rate. Buffers sent to the engine must be stereo at this rate.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn send(&self, command: MixerCommand) {
        if let MixerCommand::Seek(ms) = command {
            let ms = if ms.is_finite() { ms.max(0.0) } else { 0.0 };
            // Show the new position at once instead of after the next callback. It is
            // heard one output latency from now, which is also what the callback will
            // report, so a seek during playback doesn't jump back a moment later.
            let mut c = self.clock.lock().unwrap_or_else(|e| e.into_inner());
            c.position_ms = ms;
            c.at = Instant::now() + c.latency;
            // Counted before sending, so the render thread never sees more seeks
            // than the clock has.
            c.seeks += 1;
        }
        let _ = self.tx.send(command);
    }

    pub fn state(&self) -> TransportState {
        let c = *self.clock.lock().unwrap_or_else(|e| e.into_inner());
        let mut position_ms = c.position_ms;
        if c.playing {
            let now = Instant::now();
            let delta = if now >= c.at {
                now.duration_since(c.at).as_secs_f64()
            } else {
                -c.at.duration_since(now).as_secs_f64()
            };
            position_ms += delta * 1000.0 * c.rate;
        }
        TransportState {
            playing: c.playing,
            position_ms: position_ms.clamp(0.0, c.length_ms.max(0.0)),
            rate: c.rate,
            monitor: c.monitor,
            length_ms: c.length_ms,
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(t) = self.thread.take() {
            t.thread().unpark();
            finish(t, CLOSE_WAIT);
        }
    }
}

/// Waits for `thread` to end, but no longer than `wait`: one stuck in the driver is left
/// behind rather than hanging the app (D-209). `true` when it ended.
fn finish(thread: std::thread::JoinHandle<()>, wait: Duration) -> bool {
    let give_up = Instant::now() + wait;
    while !thread.is_finished() {
        if Instant::now() >= give_up {
            return false;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let _ = thread.join();
    true
}

/// The default output device and the config to open it with. `rate` is the mixer's
/// rate once it has one; `None` on the first open, which takes the device's own.
fn default_output(rate: Option<u32>) -> Result<(cpal::Device, SupportedStreamConfig), EngineError> {
    let device = cpal::default_host()
        .default_output_device()
        .ok_or(EngineError::NoDevice)?;
    let default = device.default_output_config();
    if cfg!(windows)
        && let (Some(rate), Ok(default)) = (rate, &default)
    {
        // WASAPI shared mode converts to the endpoint's rate. Keep the mixer rate
        // so the already-conformed project buffers stay valid.
        let default = *default;
        let config = SupportedStreamConfig::new(
            default.channels(),
            rate,
            *default.buffer_size(),
            default.sample_format(),
        );
        if playable(config.sample_format()) {
            return Ok((device, config));
        }
    }
    let config = config_for(
        default.map_err(|e| e.to_string()),
        || {
            device
                .supported_output_configs()
                .map(Iterator::collect)
                .unwrap_or_default()
        },
        rate,
    )?;
    Ok((device, config))
}

/// The config to open a device with (cross-platform.md §17.6): its default when that
/// fits, else the pick of `choose_config` among the configs it lists. `ranges` lists
/// them, and is called only when the default doesn't fit, because asking a device for
/// every config it has is slow on some hosts and needless when the default plays at the
/// right rate. `default` is the device's default config, or why it has none.
fn config_for(
    default: Result<SupportedStreamConfig, String>,
    ranges: impl FnOnce() -> Vec<SupportedStreamConfigRange>,
    rate: Option<u32>,
) -> Result<SupportedStreamConfig, EngineError> {
    if let Ok(default) = &default
        && fits(default, rate)
    {
        return Ok(*default);
    }
    let ranges = ranges();
    let default = match default {
        Ok(default) => Some(default),
        Err(e) if ranges.is_empty() => return Err(EngineError::Device(e)),
        Err(_) => None,
    };
    choose_config(default, &ranges, rate)
}

/// Whether `config` can be opened as it is: the stream writes its format, and it runs
/// at the mixer's `rate` (any rate when the mixer has none yet).
fn fits(config: &SupportedStreamConfig, rate: Option<u32>) -> bool {
    playable(config.sample_format()) && rate.is_none_or(|rate| config.sample_rate() == rate)
}

/// The sample formats the stream can write, best first (cross-platform.md §17.6). DSD is
/// not PCM.
const PLAYABLE: [SampleFormat; 12] = [
    SampleFormat::F32,
    SampleFormat::I32,
    SampleFormat::I24,
    SampleFormat::F64,
    SampleFormat::I16,
    SampleFormat::U32,
    SampleFormat::U24,
    SampleFormat::U16,
    SampleFormat::I64,
    SampleFormat::U64,
    SampleFormat::I8,
    SampleFormat::U8,
];

fn playable(format: SampleFormat) -> bool {
    PLAYABLE.contains(&format)
}

/// Picks how to open a device (cross-platform.md §17.6). `rate` is the mixer's rate, or
/// `None` before it has one.
///
/// 1. The device's default config, if the stream can write its format and it runs
///    at `rate`.
/// 2. Another config the device lists at `rate`: the default's channel count first,
///    then the better format.
/// 3. The best config at a rate the device does support, which the stream then
///    converts to (see [`RateConverter`]): the default's own, else 48 or 44.1 kHz,
///    else the highest the device lists.
///
/// A device with no format the stream can write is refused with
/// [`EngineError::Format`], which names the formats it has, the default's included.
fn choose_config(
    default: Option<SupportedStreamConfig>,
    ranges: &[SupportedStreamConfigRange],
    rate: Option<u32>,
) -> Result<SupportedStreamConfig, EngineError> {
    let default_format = default.as_ref().map(SupportedStreamConfig::sample_format);
    let default = default.filter(|d| playable(d.sample_format()));
    if let Some(d) = &default
        && fits(d, rate)
    {
        return Ok(*d);
    }
    let channels = default.as_ref().map(SupportedStreamConfig::channels);
    let rank = |range: &SupportedStreamConfigRange| {
        let format = PLAYABLE
            .iter()
            .position(|f| *f == range.sample_format())
            .unwrap_or(usize::MAX);
        (
            Some(range.channels()) != channels,
            range.channels() < 2,
            format,
        )
    };
    let mut candidates: Vec<_> = ranges
        .iter()
        .filter(|r| playable(r.sample_format()))
        .collect();
    candidates.sort_by_key(|r| rank(r));
    if let Some(rate) = rate
        && let Some(config) = candidates.iter().find_map(|r| r.try_with_sample_rate(rate))
    {
        return Ok(config);
    }
    if let Some(d) = default {
        return Ok(d);
    }
    candidates
        .first()
        .map(|r| {
            r.try_with_standard_sample_rate()
                .unwrap_or_else(|| r.with_max_sample_rate())
        })
        .ok_or_else(|| {
            // The default's format first: a device such as a DSD-only one may list
            // nothing else, and "none listed" would say nothing about what it has.
            let mut listed: Vec<String> =
                default_format.map(|f| f.to_string()).into_iter().collect();
            for range in ranges {
                let format = range.sample_format().to_string();
                if !listed.contains(&format) {
                    listed.push(format);
                }
            }
            EngineError::Format(if listed.is_empty() {
                "none listed".into()
            } else {
                listed.join(", ")
            })
        })
}

/// Plays the mixer through a device running at another rate (cross-platform.md §17.6), by
/// linear interpolation between mixer frames. Used only when the device can't run at the
/// mixer's rate, such as a replacement device on CoreAudio or ALSA.
struct RateConverter {
    channels: usize,
    /// Mixer frames per device frame.
    step: f64,
    /// Read position in `source`, in frames.
    pos: f64,
    /// Mixer frames from `pos` on, interleaved.
    source: Vec<f32>,
}

impl RateConverter {
    fn new(mixer_rate: u32, device_rate: u32, channels: usize) -> Self {
        Self {
            channels: channels.max(1),
            step: f64::from(mixer_rate) / f64::from(device_rate.max(1)),
            pos: 0.0,
            source: Vec::with_capacity(16_384),
        }
    }

    /// Fills `out` with device frames, asking `render` for the mixer frames they need.
    fn render(&mut self, out: &mut [f32], mut render: impl FnMut(&mut [f32])) {
        let ch = self.channels;
        let frames = out.len() / ch;
        out[frames * ch..].fill(0.0);
        if frames == 0 {
            return;
        }
        let last = self.pos + (frames - 1) as f64 * self.step;
        // The last frame reads `floor(last)` and the one after it.
        let need = last.floor() as usize + 2;
        let have = self.source.len() / ch;
        if need > have {
            self.source.resize(need * ch, 0.0);
            render(&mut self.source[have * ch..]);
        }
        for (i, frame) in out.chunks_exact_mut(ch).enumerate() {
            let p = self.pos + i as f64 * self.step;
            let j = p.floor() as usize;
            let t = (p - j as f64) as f32;
            let (a, b) = self.source[j * ch..(j + 2) * ch].split_at(ch);
            for ((out, a), b) in frame.iter_mut().zip(a).zip(b) {
                *out = a + (b - a) * t;
            }
        }
        // Drop the frames the next block no longer reads. When the device runs
        // slower than the mixer, frames not rendered yet can be skipped too: the next
        // block renders and steps over them.
        let end = self.pos + frames as f64 * self.step;
        let drop = (end.floor() as usize).min(need);
        self.source.drain(..drop * ch);
        self.pos = end - drop as f64;
    }
}

fn run_output(
    rx: Receiver<MixerCommand>,
    clock: Arc<Mutex<Clock>>,
    stop: Arc<AtomicBool>,
    ready: Sender<Result<u32, EngineError>>,
) {
    let (retire_tx, retire_rx) = mpsc::channel::<Retired>();
    let initial = default_output(None).and_then(|(device, supported)| {
        let rate = supported.sample_rate();
        let output = Output {
            render: Arc::new(Mutex::new(RenderState {
                rx,
                mixer: Mixer::with_retire(rate, retire_tx),
                block: Vec::with_capacity(8192),
                seeks: 0,
            })),
            clock,
            worker: std::thread::current(),
        };
        let stream = open_stream(&device, supported, rate, &output)?;
        Ok((output, stream, rate))
    });
    let (output, stream, rate) = match initial {
        Ok(initial) => initial,
        Err(err) => {
            let _ = ready.send(Err(err));
            return;
        }
    };
    let _ = ready.send(Ok(rate));

    let mut keeper = Keeper::new(stream, Instant::now());
    while !stop.load(Ordering::Acquire) {
        // Free replaced song/schedule buffers off the real-time audio callback thread.
        while let Ok(item) = retire_rx.try_recv() {
            item.discard();
        }
        if keeper.reap(Instant::now()) {
            // The old endpoint can keep rendering after invalidation, but its
            // timestamps can no longer drive the playhead. Freeze it until the
            // replacement publishes its own clock. The mixer keeps its state.
            let render = output.render.lock().unwrap_or_else(|e| e.into_inner());
            let mut clock = output.clock.lock().unwrap_or_else(|e| e.into_inner());
            if clock.seeks == render.seeks {
                clock.position_ms = render.mixer.position_ms();
            }
            clock.playing = false;
        }
        if !keeper.is_open() {
            // Drain queued commands while disconnected so replaced audio buffers don't
            // pile up in the channel waiting for a device to return.
            {
                let mut state = output.render.lock().unwrap_or_else(|e| e.into_inner());
                let RenderState {
                    rx, mixer, seeks, ..
                } = &mut *state;
                while let Ok(command) = rx.try_recv() {
                    if matches!(command, MixerCommand::Seek(_)) {
                        *seeks += 1;
                    }
                    mixer.handle(command);
                }
            }
            while let Ok(item) = retire_rx.try_recv() {
                item.discard();
            }
            // The mixer keeps its rate so the already-conformed project buffers stay
            // valid; a device that can't run at it gets a converted stream. A device
            // that keeps failing right after it opens is tried less and less often.
            keeper.reopen(Instant::now(), || {
                default_output(Some(rate))
                    .and_then(|(device, config)| open_stream(&device, config, rate, &output))
                    .ok()
            });
        }
        std::thread::park_timeout(RETRY_INTERVAL);
    }
    drop(keeper.live.take());
    while let Ok(item) = retire_rx.try_recv() {
        item.discard();
    }
}

/// Opens `supported` on `device` for a mixer running at `rate`.
fn open_stream(
    device: &cpal::Device,
    supported: SupportedStreamConfig,
    rate: u32,
    output: &Output,
) -> Result<Live<cpal::Stream>, EngineError> {
    let format = supported.sample_format();
    let config: StreamConfig = supported.into();
    // This stream's own flag, raised only by its own error callback (see [`Live`]).
    let failed = Arc::new(AtomicBool::new(false));
    let flag = failed.clone();
    let stream = match format {
        SampleFormat::F32 => build::<f32>(device, config, rate, output, flag),
        SampleFormat::F64 => build::<f64>(device, config, rate, output, flag),
        SampleFormat::I8 => build::<i8>(device, config, rate, output, flag),
        SampleFormat::I16 => build::<i16>(device, config, rate, output, flag),
        SampleFormat::I24 => build::<I24>(device, config, rate, output, flag),
        SampleFormat::I32 => build::<i32>(device, config, rate, output, flag),
        SampleFormat::I64 => build::<i64>(device, config, rate, output, flag),
        SampleFormat::U8 => build::<u8>(device, config, rate, output, flag),
        SampleFormat::U16 => build::<u16>(device, config, rate, output, flag),
        SampleFormat::U24 => build::<U24>(device, config, rate, output, flag),
        SampleFormat::U32 => build::<u32>(device, config, rate, output, flag),
        SampleFormat::U64 => build::<u64>(device, config, rate, output, flag),
        // DSD, or a format a later cpal adds.
        other => return Err(EngineError::Format(other.to_string())),
    }?;
    stream
        .play()
        .map_err(|e| EngineError::Device(e.to_string()))?;
    Ok(Live { stream, failed })
}

fn build<T>(
    device: &cpal::Device,
    config: StreamConfig,
    mixer_rate: u32,
    output: &Output,
    failed: Arc<AtomicBool>,
) -> Result<cpal::Stream, EngineError>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    let mut convert = (config.sample_rate != mixer_rate)
        .then(|| RateConverter::new(mixer_rate, config.sample_rate, channels));
    let Output {
        render,
        clock,
        worker,
    } = output.clone();
    device
        .build_output_stream(
            config,
            move |data: &mut [T], info: &OutputCallbackInfo| {
                // Only the current stream renders. The worker drops that
                // stream before inspecting the mixer or opening a replacement.
                let Ok(mut state) = render.try_lock() else {
                    data.fill(T::EQUILIBRIUM);
                    return;
                };
                let RenderState {
                    rx,
                    mixer,
                    block,
                    seeks,
                } = &mut *state;
                while let Ok(command) = rx.try_recv() {
                    if matches!(command, MixerCommand::Seek(_)) {
                        *seeks += 1;
                    }
                    mixer.handle(command);
                }
                let stamp = info.timestamp();
                let latency = stamp
                    .playback
                    .duration_since(stamp.callback)
                    .min(MAX_LATENCY);
                let heard_at = Instant::now() + latency;
                let position_ms = mixer.position_ms();

                block.clear();
                block.resize(data.len(), 0.0);
                match &mut convert {
                    Some(convert) => convert.render(block, |frames| mixer.render(frames, channels)),
                    None => mixer.render(block, channels),
                }
                for (out, sample) in data.iter_mut().zip(block.iter()) {
                    *out = T::from_sample(*sample);
                }

                // Never block the audio thread on the UI: skip the update if contended.
                if let Ok(mut c) = clock.try_lock() {
                    // A seek sent while this block rendered is not in `position_ms`
                    // yet: keep the position `Engine::send` set for it (D-92).
                    let current = c.seeks == *seeks;
                    *c = Clock {
                        position_ms: if current { position_ms } else { c.position_ms },
                        at: if current { heard_at } else { c.at },
                        // A block that ran into the end reports the stopped state.
                        playing: mixer.playing(),
                        rate: mixer.rate(),
                        monitor: mixer.monitor(),
                        length_ms: mixer.length_ms(),
                        latency,
                        seeks: c.seeks,
                    };
                    if !mixer.playing() && current {
                        c.position_ms = mixer.position_ms();
                    }
                }
            },
            // cross-platform.md §17.6: on every OS, such as headphones unplugged or
            // PipeWire restarting.
            move |err| report(&failed, &worker, err.kind()),
            None,
        )
        .map_err(|e| EngineError::Device(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpal::SupportedBufferSize;

    fn config(channels: u16, rate: u32, format: SampleFormat) -> SupportedStreamConfig {
        SupportedStreamConfig::new(channels, rate, SupportedBufferSize::Unknown, format)
    }

    fn range(
        channels: u16,
        min: u32,
        max: u32,
        format: SampleFormat,
    ) -> SupportedStreamConfigRange {
        SupportedStreamConfigRange::new(channels, min, max, SupportedBufferSize::Unknown, format)
    }

    fn summary(c: &SupportedStreamConfig) -> (u16, u32, SampleFormat) {
        (c.channels(), c.sample_rate(), c.sample_format())
    }

    #[test]
    fn a_device_that_never_answers_is_an_error_and_stays_silent_when_it_does() {
        // D-209: the driver blocks until `answer`, long after `start_with` gave up.
        let (answer, driver) = mpsc::channel::<()>();
        let (told_tx, told) = mpsc::channel();
        let started = Engine::start_with(
            Duration::from_millis(20),
            move |_commands, _clock, stop, ready| {
                let _ = driver.recv();
                let heard = ready.send(Ok(48_000)).is_ok();
                let _ = told_tx.send((heard, stop.load(Ordering::Acquire)));
            },
        );
        assert!(matches!(started, Err(EngineError::Timeout)));
        answer.send(()).unwrap();
        // Nobody listens any more, and the thread is told to stop.
        assert_eq!(told.recv(), Ok((false, true)));
    }

    #[test]
    fn a_device_that_opens_or_fails_in_time_is_reported_as_it_is() {
        let opened = Engine::start_with(OPEN_WAIT, |_, _, _, ready| {
            let _ = ready.send(Ok(44_100));
        });
        assert_eq!(opened.unwrap().sample_rate(), 44_100);
        let failed = Engine::start_with(OPEN_WAIT, |_, _, _, ready| {
            let _ = ready.send(Err(EngineError::NoDevice));
        });
        assert!(matches!(failed, Err(EngineError::NoDevice)));
        let died = Engine::start_with(OPEN_WAIT, |_, _, _, _| {});
        assert!(matches!(died, Err(EngineError::Device(_))));
    }

    #[test]
    fn closing_does_not_wait_for_a_stuck_driver() {
        // A thread the driver holds is left behind, so the app can close (D-209).
        let (answer, driver) = mpsc::channel::<()>();
        let stuck = std::thread::spawn(move || {
            let _ = driver.recv();
        });
        assert!(!finish(stuck, Duration::from_millis(20)));
        drop(answer);
        assert!(finish(std::thread::spawn(|| {}), CLOSE_WAIT));
    }

    #[test]
    fn the_default_config_opens_when_it_fits() {
        let default = config(2, 48_000, SampleFormat::F32);
        let ranges = [range(2, 44_100, 96_000, SampleFormat::I16)];
        for rate in [None, Some(48_000)] {
            let chosen = choose_config(Some(default), &ranges, rate).unwrap();
            assert_eq!(summary(&chosen), (2, 48_000, SampleFormat::F32));
        }
    }

    #[test]
    fn a_replacement_device_opens_at_the_mixer_rate_when_it_lists_it() {
        // cross-platform.md §17.6: the mixer ran at 44.1 kHz; the new device defaults to
        // 48 kHz.
        let default = config(2, 48_000, SampleFormat::F32);
        let ranges = [
            range(6, 44_100, 48_000, SampleFormat::F32),
            range(2, 48_000, 48_000, SampleFormat::F32),
            range(2, 44_100, 48_000, SampleFormat::I16),
            range(2, 44_100, 48_000, SampleFormat::I32),
        ];
        let chosen = choose_config(Some(default), &ranges, Some(44_100)).unwrap();
        assert_eq!(summary(&chosen), (2, 44_100, SampleFormat::I32));
    }

    #[test]
    fn a_device_without_the_mixer_rate_opens_at_its_own() {
        let default = config(2, 48_000, SampleFormat::F32);
        let ranges = [range(2, 48_000, 48_000, SampleFormat::F32)];
        let chosen = choose_config(Some(default), &ranges, Some(44_100)).unwrap();
        assert_eq!(summary(&chosen), (2, 48_000, SampleFormat::F32));
    }

    #[test]
    fn a_24_bit_only_device_is_played() {
        // Some USB interfaces offer 24-bit only (cross-platform.md §17.6).
        let default = config(2, 96_000, SampleFormat::I24);
        let chosen = choose_config(Some(default), &[], None).unwrap();
        assert_eq!(summary(&chosen), (2, 96_000, SampleFormat::I24));
        assert!(PLAYABLE.contains(&SampleFormat::U24));
    }

    #[test]
    fn a_dsd_default_falls_back_to_pcm_and_dsd_only_is_refused() {
        let default = config(2, 2_822_400, SampleFormat::DsdU8);
        let ranges = [
            range(2, 2_822_400, 2_822_400, SampleFormat::DsdU8),
            range(2, 44_100, 192_000, SampleFormat::I32),
        ];
        let chosen = choose_config(Some(default), &ranges, None).unwrap();
        assert_eq!(summary(&chosen), (2, 48_000, SampleFormat::I32));
        let error = choose_config(Some(default), &ranges[..1], None).unwrap_err();
        assert!(
            matches!(error, EngineError::Format(ref f) if f.contains("dsd")),
            "{error}"
        );
        assert!(matches!(
            choose_config(None, &[], None),
            Err(EngineError::Format(_))
        ));
    }

    #[test]
    fn the_devices_configs_are_listed_only_when_the_default_does_not_fit() {
        let default = config(2, 48_000, SampleFormat::F32);
        // A default at the right rate plays as it is, with no listing.
        for rate in [None, Some(48_000)] {
            let chosen = config_for(
                Ok(default),
                || panic!("the device's configs were listed"),
                rate,
            )
            .unwrap();
            assert_eq!(summary(&chosen), (2, 48_000, SampleFormat::F32));
        }
        // At another rate, the device is asked once.
        let mut asked = 0;
        let chosen = config_for(
            Ok(default),
            || {
                asked += 1;
                vec![range(2, 44_100, 48_000, SampleFormat::I16)]
            },
            Some(44_100),
        )
        .unwrap();
        assert_eq!(asked, 1);
        assert_eq!(summary(&chosen), (2, 44_100, SampleFormat::I16));
        // A default the stream can't write needs the listing too.
        let mut asked = 0;
        let dsd = config(2, 2_822_400, SampleFormat::DsdU8);
        let chosen = config_for(
            Ok(dsd),
            || {
                asked += 1;
                vec![range(2, 44_100, 192_000, SampleFormat::I32)]
            },
            None,
        )
        .unwrap();
        assert_eq!(asked, 1);
        assert_eq!(summary(&chosen), (2, 48_000, SampleFormat::I32));
        // No default at all: the listing is all there is, and with none the error is
        // the device's own.
        let chosen = config_for(
            Err("no default".into()),
            || vec![range(2, 44_100, 48_000, SampleFormat::I16)],
            None,
        )
        .unwrap();
        assert_eq!(summary(&chosen), (2, 48_000, SampleFormat::I16));
        let error = config_for(Err("no default".into()), Vec::new, None).unwrap_err();
        assert!(
            matches!(error, EngineError::Device(ref why) if why == "no default"),
            "{error}"
        );
    }

    #[test]
    fn a_default_the_stream_cannot_write_is_named_when_nothing_else_is_listed() {
        let dsd = config(2, 2_822_400, SampleFormat::DsdU8);
        let check = |error: EngineError| match error {
            EngineError::Format(formats) => assert_eq!(formats, "dsdu8"),
            other => panic!("{other}"),
        };
        check(choose_config(Some(dsd), &[], None).unwrap_err());
        check(config_for(Ok(dsd), Vec::new, None).unwrap_err());
        // The default's format and the listed ones, each named once.
        let ranges = [
            range(2, 2_822_400, 2_822_400, SampleFormat::DsdU8),
            range(2, 5_644_800, 5_644_800, SampleFormat::DsdU16),
        ];
        match choose_config(Some(dsd), &ranges, None).unwrap_err() {
            EngineError::Format(formats) => assert_eq!(formats, "dsdu8, dsdu16"),
            other => panic!("{other}"),
        }
        // With no default and no listing there is nothing to name.
        match choose_config(None, &[], None).unwrap_err() {
            EngineError::Format(formats) => assert_eq!(formats, "none listed"),
            other => panic!("{other}"),
        }
    }

    #[test]
    fn a_device_with_no_default_opens_its_best_listed_config() {
        let ranges = [
            range(1, 8_000, 22_050, SampleFormat::I16),
            range(2, 8_000, 22_050, SampleFormat::U8),
        ];
        let chosen = choose_config(None, &ranges, None).unwrap();
        assert_eq!(summary(&chosen), (2, 22_050, SampleFormat::U8));
    }

    /// Renders `frames` device frames in blocks of `sizes`, from a mixer that counts
    /// up one per frame on both channels.
    fn convert(mixer_rate: u32, device_rate: u32, sizes: &[usize]) -> (Vec<f32>, usize) {
        let mut converter = RateConverter::new(mixer_rate, device_rate, 2);
        let mut next = 0.0_f32;
        let mut rendered = 0;
        let mut out = Vec::new();
        for &size in sizes {
            let mut block = vec![f32::NAN; size * 2];
            converter.render(&mut block, |frames| {
                for frame in frames.as_chunks_mut::<2>().0 {
                    frame.fill(next);
                    next += 1.0;
                    rendered += 1;
                }
            });
            out.extend(block.as_chunks::<2>().0.iter().map(|f| {
                assert_eq!(f[0], f[1]);
                f[0]
            }));
        }
        (out, rendered)
    }

    #[test]
    fn converting_steps_through_the_mixer_at_the_rate_ratio() {
        // 44.1 kHz into a 48 kHz device: each device frame advances 0.91875 mixer frames,
        // the same whatever the block sizes.
        let (one, rendered) = convert(44_100, 48_000, &[960]);
        let (split, _) = convert(44_100, 48_000, &[7, 512, 1, 440]);
        let step = 44_100.0 / 48_000.0;
        for (i, (a, b)) in one.iter().zip(&split).enumerate() {
            let expected = (i as f64 * step) as f32;
            assert!((a - expected).abs() < 1e-3, "frame {i}: {a} vs {expected}");
            assert!((a - b).abs() < 1e-3, "frame {i}: {a} vs {b}");
        }
        assert_eq!(rendered, (959.0 * step) as usize + 2);
    }

    #[test]
    fn converting_down_skips_mixer_frames_without_losing_time() {
        // 96 kHz into 44.1 kHz: more than two mixer frames per device frame.
        let (out, rendered) = convert(96_000, 44_100, &[100, 3, 250]);
        let step = 96_000.0 / 44_100.0;
        for (i, v) in out.iter().enumerate() {
            let expected = (i as f64 * step) as f32;
            assert!((v - expected).abs() < 1e-2, "frame {i}: {v} vs {expected}");
        }
        assert!(rendered >= (352.0 * step) as usize);
    }

    #[test]
    fn a_partial_frame_is_silent() {
        let mut converter = RateConverter::new(44_100, 48_000, 2);
        let mut block = [f32::NAN; 5];
        converter.render(&mut block, |frames| frames.fill(0.5));
        assert_eq!(block[4], 0.0);
        assert!(block[..4].iter().all(|v| (v - 0.5).abs() < 1e-6));
    }

    fn live(id: u32) -> Live<u32> {
        Live {
            stream: id,
            failed: Arc::new(AtomicBool::new(false)),
        }
    }

    /// What the stream's error callback does to its own flag.
    fn fail<S>(live: &Live<S>) {
        live.failed.store(true, Ordering::Release);
    }

    const MS: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn the_wait_doubles_with_each_quick_failure_and_a_stable_stream_resets_it() {
        let mut backoff = Backoff::default();
        let mut now = Instant::now();
        let mut waits = Vec::new();
        for _ in 0..8 {
            backoff.opened(now);
            now += MS(10);
            backoff.failed(now);
            let reopen_at = backoff.not_before.unwrap();
            waits.push(reopen_at - now);
            assert!(!backoff.ready(reopen_at - MS(1)));
            assert!(backoff.ready(reopen_at));
            now = reopen_at;
        }
        assert_eq!(waits, [200, 400, 800, 1600, 3200, 5000, 5000, 5000].map(MS));

        // A stream that played for a while and then failed is replaced at once.
        backoff.opened(now);
        now += STABLE;
        backoff.failed(now);
        assert!(backoff.ready(now));
        // And the next quick failure starts from the short wait again.
        backoff.opened(now);
        now += MS(10);
        backoff.failed(now);
        assert_eq!(backoff.not_before.unwrap() - now, RETRY_INTERVAL);
    }

    #[test]
    fn a_device_that_fails_right_after_it_opens_is_not_reopened_in_a_loop() {
        let t0 = Instant::now();
        let mut keeper = Keeper::new(live(0), t0);
        let mut opened = vec![t0];
        // Every stream fails the moment it opens, and the worker looks every
        // millisecond for a minute: without a back-off that is tens of thousands of
        // opens.
        for ms in 0..60_000 {
            let now = t0 + MS(ms);
            if let Some(stream) = &keeper.live {
                fail(stream);
            }
            keeper.reap(now);
            keeper.reopen(now, || {
                opened.push(now);
                Some(live(opened.len() as u32))
            });
        }
        let gaps: Vec<_> = opened.windows(2).map(|pair| pair[1] - pair[0]).collect();
        assert!(opened.len() < 20, "{} opens in a minute", opened.len());
        assert!(gaps[0] >= RETRY_INTERVAL, "{gaps:?}");
        assert!(gaps.windows(2).all(|pair| pair[0] <= pair[1]), "{gaps:?}");
        assert!(
            gaps.last().is_some_and(|gap| *gap >= BACKOFF_MAX),
            "{gaps:?}"
        );
    }

    #[test]
    fn a_late_error_from_a_replaced_stream_does_not_reopen_the_new_one() {
        let t0 = Instant::now();
        let first = live(1);
        let first_flag = first.failed.clone();
        let mut keeper = Keeper::new(first, t0);
        let later = t0 + Duration::from_secs(10);

        // The first stream plays, then fails, and is replaced.
        first_flag.store(true, Ordering::Release);
        assert!(keeper.reap(later));
        assert!(!keeper.is_open());
        keeper.reopen(later, || Some(live(2)));
        assert_eq!(keeper.live.as_ref().map(|l| l.stream), Some(2));

        // The audio host reports the old stream's failure again, late.
        first_flag.store(true, Ordering::Release);
        assert!(!keeper.reap(later + MS(1)), "the new stream was dropped");
        assert_eq!(keeper.live.as_ref().map(|l| l.stream), Some(2));
        // Its own failure still counts.
        fail(keeper.live.as_ref().unwrap());
        assert!(keeper.reap(later + MS(2)));
    }

    #[test]
    fn a_stream_that_could_not_be_opened_is_tried_again_at_the_next_look() {
        let t0 = Instant::now();
        let mut keeper = Keeper::new(live(1), t0);
        fail(keeper.live.as_ref().unwrap());
        assert!(keeper.reap(t0 + Duration::from_secs(10)));
        let now = t0 + Duration::from_secs(10);
        keeper.reopen(now, || None);
        assert!(!keeper.is_open());
        keeper.reopen(now + RETRY_INTERVAL, || Some(live(2)));
        assert!(keeper.is_open());
    }

    #[test]
    fn only_a_lost_device_raises_the_flag() {
        let worker = std::thread::current();
        let flag = AtomicBool::new(false);
        for kind in [
            ErrorKind::DeviceChanged,
            ErrorKind::DeviceBusy,
            ErrorKind::RealtimeDenied,
        ] {
            report(&flag, &worker, kind);
            assert!(!flag.load(Ordering::Acquire), "{kind:?}");
        }
        for kind in [ErrorKind::StreamInvalidated, ErrorKind::DeviceNotAvailable] {
            flag.store(false, Ordering::Release);
            report(&flag, &worker, kind);
            assert!(flag.load(Ordering::Acquire), "{kind:?}");
        }
    }
}
