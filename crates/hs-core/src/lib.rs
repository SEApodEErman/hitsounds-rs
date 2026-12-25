//! hitsounds-rs core: everything that is pure data + algorithms (no I/O, no audio).
//!
//! Pipeline (see `docs/architecture.md`):
//!
//! ```text
//! Project (channels + base events) ──┐
//! DiffProfile (overrides, fallback) ─┼─► projection ─► packages ─► packing ─► IndexPlan
//! DiffTimeline (objects of a .osu) ──┘     (per diff)                (mapset-wide)
//! ```

pub mod channel;
pub mod diff_profile;
pub mod edit;
pub mod grid;
pub mod group;
pub mod import;
pub mod instrument;
pub mod kit;
pub mod midi;
pub mod packing;
pub mod paths;
pub mod pattern;
pub mod project;
pub mod projection;
pub mod resolve;
pub mod sample_fx;
pub mod slider_end_mute;
pub mod slider_samples;
pub mod template;
pub mod volume;

pub use channel::{Channel, ChannelId, SampleSource, Stacked};
pub use diff_profile::{DiffProfile, Override, TickPolicy, TimeRange};
pub use edit::{ChannelProps, DiffProps, Edit, EditError, History};
pub use group::{ChannelGroup, GroupId};
pub use instrument::{ChannelKind, InstrumentSource, Note, NoteKey};
pub use pattern::{Clip, ClipId, Pattern, PatternId, Step};
pub use project::{
    DefaultHitnormal, DefaultHitnormalSource, FallbackTarget, Project, ProjectError, StemOrigin,
};
pub use projection::{
    DiffTimeline, Edge, EdgeKind, HitKind, ProjectedHit, Projection, Target, Warning,
};
pub use sample_fx::{SampleFx, SampleFxKey};
pub use slider_end_mute::SliderEndMute;
pub use slider_samples::{PerSet, SliderDefaults, SliderSample};
pub use template::{BuiltinTemplate, Template};
pub use volume::{Curve, VolumeEnvelope, VolumePoint};

/// Milliseconds, matching osu!'s integer object times.
pub type Ms = i32;
