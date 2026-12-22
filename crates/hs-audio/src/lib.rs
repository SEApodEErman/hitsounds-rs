//! hitsounds-rs audio. No osu! knowledge lives here (docs/architecture.md).
//!
//! * [`buffer`] / [`mix`]: deterministic offline mixing. Export renders merged sample
//!   files with it, and preview plays those same renders, so what you hear matches
//!   what is written.
//! * [`decode`] / [`resample`]: files to PCM at a chosen rate.
//! * [`mixer`]: the real-time mix of song and scheduled hitsound voices; [`engine`]
//!   runs it on the output device.
//! * [`stretch`]: keeps the song's pitch when playback is slowed (D-90).
//! * [`fx`]: non-destructive shaping of one sample: trim, fades, speed, gain and clip
//!   (D-203).
//! * [`peaks`]: waveform overview for the timeline.
//! * [`soundfont`]: SoundFont notes rendered to samples (D-100).
//! * [`guard`]: a decoder panic on a bad file becomes an error (D-130).
//! * [`unmix`]: finding the parts merged hitsound files were mixed from (D-136).
//! * [`pitch`]: monophonic pitch and tonality detection for keysound import.

pub mod buffer;
pub mod catch_panic;
pub mod decode;
pub mod engine;
pub mod fx;
pub mod offline_mix;
pub mod peaks;
pub mod pitch;
pub mod realtime_mixer;
pub mod resample;
pub mod soundfont;
pub mod stretch;
pub mod transport;
pub mod unmix;

pub use buffer::AudioBuffer;
pub use decode::{
    DecodeError, Mp3Trim, decode_bytes, decode_file, decode_file_with_mp3_trim, duration_ms,
};
pub use engine::{Engine, EngineError};
pub use realtime_mixer::{
    FILE_VOICES, LoopRegion, Mixer, MixerCommand, SKIN_DEFAULT_VOICES, Scheduled, cut_short,
};
pub use resample::{conform, resample};
pub use transport::{MonitorSource, TransportState};
