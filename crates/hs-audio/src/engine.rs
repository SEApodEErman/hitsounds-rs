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

mod output_delay;
use output_delay::DelayCheck;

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

/// Current monotonic instant: the virtual film clock when `film-capture` is active,
/// otherwise wall-clock [`Instant::now`].
fn clock_now() -> Instant {
    #[cfg(feature = "film-capture")]
    {
        film::now()
    }
    #[cfg(not(feature = "film-capture"))]
    {
        Instant::now()
    }
}

/// Virtual-clock audio pump for deterministic capture builds (`--features film-capture`).
/// Time stands still until the capture driver renders the next stereo block.
#[cfg(feature = "film-capture")]
pub mod film {
    use super::*;
    use std::sync::OnceLock;
    use std::sync::atomic::AtomicU64;

    static BASE: OnceLock<Instant> = OnceLock::new();
    static NANOS: AtomicU64 = AtomicU64::new(0);
    static OUT: Mutex<Option<Output>> = Mutex::new(None);
    const RATE: u32 = 48_000;

    pub fn enable() {
        BASE.get_or_init(Instant::now);
    }

    pub fn on() -> bool {
        BASE.get().is_some()
    }

    pub fn now() -> Instant {
        match BASE.get() {
            Some(base) => *base + Duration::from_nanos(NANOS.load(Ordering::Acquire)),
            None => Instant::now(),
        }
    }

    pub(super) fn run(
        rx: Receiver<MixerCommand>,
        clock: Arc<Mutex<Clock>>,
        stop: Arc<AtomicBool>,
        ready: Sender<Result<u32, EngineError>>,
    ) {
        let (retire_tx, retire_rx) = mpsc::channel::<Retired>();
        let output = Output {
            render: Arc::new(Mutex::new(RenderState {
                rx,
                mixer: Mixer::with_retire(RATE, retire_tx),
                block: Vec::new(),
                seeks: 0,
            })),
            clock,
            worker: std::thread::current(),
            stop: stop.clone(),
        };
        *OUT.lock().unwrap_or_else(|e| e.into_inner()) = Some(output);
        let _ = ready.send(Ok(RATE));
        while !stop.load(Ordering::Acquire) {
            while let Ok(item) = retire_rx.try_recv() {
                item.discard();
            }
            std::thread::park_timeout(Duration::from_millis(5));
        }
        *OUT.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// Renders the next `frames` stereo frames at 48 kHz and advances the virtual clock.
    pub fn pump(frames: usize) -> Vec<f32> {
        let mut block = vec![0.0f32; frames * 2];
        let step = frames as u64 * 1_000_000_000 / u64::from(RATE);
        let out = OUT.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let after = now() + Duration::from_nanos(step);
        if let Some(out) = out
            && !out.stop.load(Ordering::Acquire)
        {
            let mut state = out.render.lock().unwrap_or_else(|e| e.into_inner());
            let RenderState {
                rx, mixer, seeks, ..
            } = &mut *state;
            while let Ok(command) = rx.try_recv() {
                if matches!(command, MixerCommand::Seek(_)) {
                    *seeks += 1;
                }
                mixer.handle(command);
            }
            mixer.render(&mut block, 2);
            let mut c = out.clock.lock().unwrap_or_else(|e| e.into_inner());
            let current = c.seeks == *seeks;
            *c = Clock {
                position_ms: if current {
                    mixer.position_ms()
                } else {
                    c.position_ms
                },
                at: after,
                playing: mixer.playing(),
                rate: mixer.rate(),
                monitor: mixer.monitor(),
                length_ms: mixer.length_ms(),
                latency: Duration::ZERO,
                seeks: c.seeks,
            };
        }
        NANOS.fetch_add(step, Ordering::AcqRel);
        block
    }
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
    stop: Arc<AtomicBool>,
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
    /// Held to keep it playing: dropping the stream stops it.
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
    thread: std::thread::JoinHandle<()>,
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
            at: clock_now(),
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
            thread,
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
            c.at = clock_now() + c.latency;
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
            let now = clock_now();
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
        self.thread.thread().unpark();
        finish(&self.thread, CLOSE_WAIT);
    }
}

/// Waits for the stream to be dropped, up to the close deadline (D-209). Even after
/// the worker returns, joining could block on the driver's thread-local destructors.
/// Let the handle detach instead.
fn finish(thread: &std::thread::JoinHandle<()>, wait: Duration) -> bool {
    let give_up = Instant::now() + wait;
    while !thread.is_finished() {
        if Instant::now() >= give_up {
            return false;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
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
    #[cfg(feature = "film-capture")]
    if film::on() {
        film::run(rx, clock, stop, ready);
        return;
    }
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
            stop: stop.clone(),
        };
        let stream = open_stream(&device, supported, rate, &output)?;
        Ok((output, stream, rate))
    });
    let (output, stream, rate) = match initial {
        Ok((output, Some(stream), rate)) => (output, stream, rate),
        Ok((_, None, _)) => return,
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
        if !keeper.is_open() && !stop.load(Ordering::Acquire) {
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
                    .flatten()
            });
            if stop.load(Ordering::Acquire) {
                break;
            }
        }
        std::thread::park_timeout(RETRY_INTERVAL);
    }
    drop(keeper.live.take());
    while let Ok(item) = retire_rx.try_recv() {
        item.discard();
    }
}

/// Opens `supported` on `device` for a mixer running at `rate`. Both device selection
/// and stream creation can outlive the project. In either case skip playback (D-209).
fn open_stream(
    device: &cpal::Device,
    supported: SupportedStreamConfig,
    rate: u32,
    output: &Output,
) -> Result<Option<Live<cpal::Stream>>, EngineError> {
    if output.stop.load(Ordering::Acquire) {
        return Ok(None);
    }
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
    start_if_open(&output.stop, Live { stream, failed }, |stream| {
        stream
            .play()
            .map_err(|e| EngineError::Device(e.to_string()))
    })
}

/// Check again after the driver returns from building the stream (D-209).
fn start_if_open<S>(
    stop: &AtomicBool,
    live: Live<S>,
    play: impl FnOnce(&S) -> Result<(), EngineError>,
) -> Result<Option<Live<S>>, EngineError> {
    if stop.load(Ordering::Acquire) {
        return Ok(None);
    }
    play(&live.stream)?;
    Ok(Some(live))
}

/// A device can call back during or after shutdown, including from inside `play`.
/// Discard even a block that was already being mixed when the project closed (D-209).
fn silence_if_stopped<T: SizedSample>(stop: &AtomicBool, data: &mut [T]) -> bool {
    if stop.load(Ordering::Acquire) {
        data.fill(T::EQUILIBRIUM);
        return true;
    }
    false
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
    // Only WASAPI's delay comes from counts that can slip (D-218). The other systems
    // report a measured delay, which may really change while the stream is open.
    let mut delay_check = cfg!(windows).then(DelayCheck::new);
    let Output {
        render,
        clock,
        worker,
        stop,
    } = output.clone();
    device
        .build_output_stream(
            config,
            move |data: &mut [T], info: &OutputCallbackInfo| {
                if silence_if_stopped(&stop, data) {
                    return;
                }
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
                let mut latency = stamp.playback.duration_since(stamp.callback);
                if let Some(check) = &mut delay_check {
                    let frames = data.len() / channels.max(1);
                    let block = frames as f64 / f64::from(config.sample_rate.max(1));
                    latency = check.check(latency, Duration::from_secs_f64(block));
                }
                let latency = latency.min(MAX_LATENCY);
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
                if silence_if_stopped(&stop, data) {
                    return;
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
mod tests;
