//! The project file (`project.json`), stored outside the mapset folder (D-27).

use crate::slider::{SliderDefaults, SliderSample};
use crate::{Channel, ChannelId, DiffProfile, Override};
use osu_format::SampleSet;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Format 3 (D-146) adds custom slider defaults (`export.slider_samples`) and custom
/// sample fields on `Override::SliderBody`. Format 4 (D-181) adds linked pattern clips
/// (`patterns`, `clips`), and with them the channel fields of the same release: row
/// heights, groups, *when stacked* rules and level curves (D-176 to D-179), which a
/// format-3 app would drop on save. Format 1 to 3 files load and upgrade.
pub const FORMAT_VERSION: u32 = 4;

#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error("i/o: {0}")]
    Io(#[from] std::io::Error),
    #[error("project json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("project format version {found} is newer than supported ({FORMAT_VERSION})")]
    TooNew { found: u32 },
    /// A name that would put a file outside the project folder (D-126).
    #[error("the project file is damaged or unsafe: channel \"{channel}\" has {problem}")]
    Unsafe { channel: String, problem: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Monitor {
    #[default]
    Original,
    Stems,
}

/// Monitoring audio. The mapset's `AudioFilename` is never modified (D-24).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct AudioSettings {
    /// What plays under the hitsounds: the mapset's song, or the stem.
    #[serde(default)]
    pub monitor: Monitor,
    /// One stem file (e.g. the drum stem), same length and offset as the song (D-21, D-22).
    #[serde(default)]
    pub stem: Option<PathBuf>,
    /// Set only for a stem hitsounds-rs separated itself (D-73); an imported stem has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stem_origin: Option<StemOrigin>,
    /// Reference difficulty `.osu` filename whose `AudioFilename` and redlines the
    /// project uses when a mapset has multiple song audio files (e.g. rate-changed
    /// practice diffs). `None` picks the mapset's majority audio file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_diff: Option<String>,
}

/// Where the project's stem came from (D-73), so a later run for the same song and
/// model reuses it and a changed song is noticed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StemOrigin {
    /// Separated in the app with the user's model file (D-71).
    Separated {
        /// SHA-256 of the ONNX model file, lowercase hex.
        model_sha256: String,
        /// SHA-256 of the song file it was separated from, lowercase hex.
        song_sha256: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WriteMode {
    /// Write hitsounds straight into each difficulty, with backups (D-19).
    #[default]
    Direct,
    /// Emit a hitsound-only `.osu` per difficulty instead.
    HitsoundOnly,
}

/// What the always-playing hitnormal does at an addition-only moment (D-31, D-78, D-91).
/// It applies to preview and export alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdditionOnlyNormal {
    /// The skin hitnormal of the sample set the difficulty's greenlines give the object
    /// (`[General] SampleSet` when the greenline says 0), as an untouched object would
    /// play (D-91). `skin_default` was the old default and is read as this.
    #[default]
    #[serde(alias = "skin_default")]
    Difficulty,
    /// Skin default hitnormal of the top addition's sample set (Mapping Tools behaviour,
    /// D-31).
    AdditionsSet,
    /// The skin's `normal-hitnormal`, whatever set the additions use (D-78).
    SkinNormal,
    /// The skin's `soft-hitnormal` (D-78).
    SkinSoft,
    /// The skin's `drum-hitnormal` (D-78).
    SkinDrum,
    /// A 44-byte silent file.
    Silent,
}

impl AdditionOnlyNormal {
    pub const ALL: [Self; 6] = [
        Self::Difficulty,
        Self::AdditionsSet,
        Self::SkinSoft,
        Self::SkinNormal,
        Self::SkinDrum,
        Self::Silent,
    ];

    /// The hitnormal's own sample set when it doesn't follow the additions (D-78, D-91).
    /// `point_set` is the set the difficulty gives the object; `Auto` when there is no
    /// difficulty (the base layer), which falls back to the additions' set.
    pub fn hitnormal_set(self, point_set: SampleSet) -> Option<SampleSet> {
        match self {
            Self::Difficulty => (point_set != SampleSet::Auto).then_some(point_set),
            Self::SkinNormal => Some(SampleSet::Normal),
            Self::SkinSoft => Some(SampleSet::Soft),
            Self::SkinDrum => Some(SampleSet::Drum),
            Self::AdditionsSet | Self::Silent => None,
        }
    }
}

/// The file type of exported hitsound samples (D-69), as in Mapping Tools' Hitsound
/// Studio. A 44-byte blank is always WAV, which the ranking criteria require.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SampleFormat {
    /// Copy an unchanged single WAV or OGG source file as it is. A source that must be
    /// re-encoded keeps its kind: OGG stays OGG, anything else becomes 16-bit WAV.
    /// Mixed samples treat this as 16-bit WAV.
    Source,
    /// 16-bit PCM WAV.
    #[default]
    Wav16,
    /// 32-bit float WAV. osu! loads samples as 16-bit, so this only costs space.
    WavFloat,
    /// Ogg Vorbis.
    Ogg,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExportSettings {
    #[serde(default)]
    pub write_mode: WriteMode,
    /// First custom index handed out (Mapping Tools default: 1).
    #[serde(default = "one")]
    pub first_custom_index: u32,
    /// First index for generated slidertick/sliderslide samples (Hitsound Copier default: 100).
    #[serde(default = "hundred")]
    pub body_sample_first_index: u32,
    /// Events closer than this are one moment (Mapping Tools `ZipLayersLeniency`: 15).
    #[serde(default = "fifteen")]
    pub grouping_leniency_ms: f64,
    #[serde(default)]
    pub addition_only_normal: AdditionOnlyNormal,
    /// Let a re-export add new custom indices to the saved schema (Mapping Tools
    /// "allow growth"). When off, the saved schema must already fit every hit.
    #[serde(default = "yes")]
    pub allow_growth: bool,
    /// Apply the ranking-criteria auto-fixes to rendered samples (D-12): trim leading
    /// silence, pad to 25 ms.
    #[serde(default = "yes")]
    pub auto_fix: bool,
    /// Replace hitsound sample files in the mapset that hitsounds-rs did not write. They
    /// are moved into the project's backup folder first. Off: their index numbers are
    /// avoided instead (D-38).
    #[serde(default)]
    pub take_over_samples: bool,
    /// Format-1/2 legacy toggle migrated into `slider_samples` on load (D-146).
    #[serde(rename = "mute_slider_slides", default, skip_serializing)]
    pub legacy_mute_slider_slides: bool,
    /// Format-1/2 legacy toggle migrated into `slider_samples` on load (D-146).
    #[serde(rename = "mute_slider_ticks", default, skip_serializing)]
    pub legacy_mute_slider_ticks: bool,
    /// Default sounds for `sliderslide`, `sliderwhistle` and `slidertick` at custom
    /// indices, globally or per sample set (D-142, D-143).
    #[serde(default)]
    pub slider_samples: SliderDefaults,
    /// File type of a sample with one source (D-69).
    #[serde(default)]
    pub single_format: SampleFormat,
    /// File type of a sample that mixes several sources (D-69).
    #[serde(default)]
    pub mixed_format: SampleFormat,
    /// Remove greenlines that change nothing from written difficulties, including the
    /// mapper's own (D-80).
    #[serde(default = "yes")]
    pub remove_redundant_greenlines: bool,
    /// Also write the base layer as one hitsound difficulty, a circle per moment, for
    /// copying to the difficulties with Hitsound Copier (D-95).
    #[serde(default)]
    pub base_hitsound_diff: bool,
}

fn one() -> u32 {
    1
}
/// An id counter that was never used is left out of the file (D-177, D-181).
fn is_one(value: &u32) -> bool {
    *value == 1
}
fn hundred() -> u32 {
    100
}
fn fifteen() -> f64 {
    15.0
}
fn yes() -> bool {
    true
}
impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            write_mode: WriteMode::Direct,
            first_custom_index: 1,
            body_sample_first_index: 100,
            grouping_leniency_ms: 15.0,
            addition_only_normal: AdditionOnlyNormal::Difficulty,
            allow_growth: true,
            auto_fix: true,
            take_over_samples: false,
            legacy_mute_slider_slides: false,
            legacy_mute_slider_ticks: false,
            slider_samples: SliderDefaults::default(),
            single_format: SampleFormat::Wav16,
            mixed_format: SampleFormat::Wav16,
            remove_redundant_greenlines: true,
            base_hitsound_diff: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub format_version: u32,
    pub name: String,
    /// The osu!stable mapset folder (`.../osu!/Songs/<set>`).
    pub mapset_dir: PathBuf,
    /// Format-1 projects stored the skin folder here. It is now an app-wide setting
    /// (D-40), so this is read once for migration and never written back.
    #[serde(rename = "skin_dir", default, skip_serializing)]
    pub legacy_skin_dir: Option<PathBuf>,
    #[serde(default)]
    pub audio: AudioSettings,
    /// Order = mixing priority: index 0 is the top channel and wins clashes (D-09).
    #[serde(default)]
    pub channels: Vec<Channel>,
    /// Channel used for objects no event lands on (e.g. a soft-hitnormal channel).
    #[serde(default)]
    pub fallback: Option<ChannelId>,
    /// Master volume envelope shared by every difficulty (D-44).
    #[serde(default)]
    pub volume: crate::VolumeEnvelope,
    #[serde(default)]
    pub diffs: Vec<DiffProfile>,
    #[serde(default)]
    pub export: ExportSettings,
    #[serde(default)]
    pub next_channel_id: ChannelId,
    /// The custom-index schema of the last export. Re-exports keep these numbers so
    /// sample files don't churn (findings 5, `SampleSchema`).
    #[serde(default)]
    pub schema: Vec<crate::packing::CustomIndex>,
    /// MIDI files that stay linked for reload (D-104), in import order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub midi_links: Vec<crate::midi::MidiLink>,
    /// Channel groups, top to bottom (D-177). Their members say which group they are in.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<crate::ChannelGroup>,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub next_group_id: crate::GroupId,
    /// Step patterns (D-181), laid over the song by `clips`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub patterns: Vec<crate::Pattern>,
    /// Where patterns are laid, sorted by start. Their hits are ordinary base events.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clips: Vec<crate::Clip>,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub next_pattern_id: crate::PatternId,
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub next_clip_id: crate::ClipId,
}

impl Project {
    pub fn new(name: impl Into<String>, mapset_dir: impl Into<PathBuf>) -> Self {
        Self {
            format_version: FORMAT_VERSION,
            name: name.into(),
            mapset_dir: mapset_dir.into(),
            legacy_skin_dir: None,
            audio: AudioSettings::default(),
            channels: Vec::new(),
            fallback: None,
            volume: crate::VolumeEnvelope::default(),
            diffs: Vec::new(),
            export: ExportSettings::default(),
            next_channel_id: 1,
            schema: Vec::new(),
            midi_links: Vec::new(),
            groups: Vec::new(),
            next_group_id: 1,
            patterns: Vec::new(),
            clips: Vec::new(),
            next_pattern_id: 1,
            next_clip_id: 1,
        }
    }

    pub fn add_channel(&mut self, mut channel: Channel) -> ChannelId {
        channel.id = self.next_channel_id;
        self.next_channel_id += 1;
        let id = channel.id;
        self.channels.push(channel);
        id
    }

    pub fn channel(&self, id: ChannelId) -> Option<&Channel> {
        self.channels.iter().find(|c| c.id == id)
    }

    pub fn channel_mut(&mut self, id: ChannelId) -> Option<&mut Channel> {
        self.channels.iter_mut().find(|c| c.id == id)
    }

    pub fn diff(&self, file: &str) -> Option<&DiffProfile> {
        self.diffs.iter().find(|d| d.file == file)
    }

    pub fn diff_mut(&mut self, file: &str) -> Option<&mut DiffProfile> {
        self.diffs.iter_mut().find(|d| d.file == file)
    }

    /// Whether a channel is heard while monitoring: not muted, and soloed if any
    /// channel is soloed. Monitoring never affects export (D-14a).
    pub fn audible(&self, id: ChannelId) -> bool {
        let any_solo = self.channels.iter().any(|c| c.solo);
        self.channel(id)
            .is_some_and(|c| !c.muted && (!any_solo || c.solo))
    }

    /// The volume envelope a difficulty plays with: its own override, or the base one (D-44).
    pub fn volume_for<'a>(&'a self, diff: Option<&'a DiffProfile>) -> &'a crate::VolumeEnvelope {
        diff.and_then(|d| d.volume.as_ref()).unwrap_or(&self.volume)
    }

    /// Mixing priority (0 = highest).
    pub fn priority(&self, id: ChannelId) -> Option<usize> {
        self.channels.iter().position(|c| c.id == id)
    }

    /// All base events as `(channel, time)`.
    pub fn base_events(&self) -> impl Iterator<Item = (ChannelId, crate::Ms)> + '_ {
        self.channels
            .iter()
            .flat_map(|c| c.events.iter().map(move |&t| (c.id, t)))
    }

    pub fn load(path: &Path) -> Result<Self, ProjectError> {
        let text = std::fs::read_to_string(path)?;
        Self::from_value(serde_json::from_str(&text)?)
    }

    /// A project read from JSON in any form, such as a recovery copy (D-131), with the
    /// same checks and upgrade as [`Project::load`].
    pub fn from_value(value: serde_json::Value) -> Result<Self, ProjectError> {
        let mut project: Self = serde_json::from_value(value)?;
        if project.format_version > FORMAT_VERSION {
            return Err(ProjectError::TooNew {
                found: project.format_version,
            });
        }
        project.check_names()?;
        project.upgrade();
        Ok(project)
    }

    /// Refuses names that would put a copied, rendered or exported file outside its folder
    /// (D-126). The app only ever writes plain names, so a file with anything else was
    /// edited by hand or made to do harm.
    pub fn check_names(&self) -> Result<(), ProjectError> {
        for channel in &self.channels {
            if let Some(problem) = channel
                .instrument
                .as_ref()
                .and_then(crate::InstrumentSource::unsafe_name)
            {
                return Err(ProjectError::Unsafe {
                    channel: channel.name.clone(),
                    problem,
                });
            }
        }
        for diff in &self.diffs {
            if !crate::paths::is_plain_name(&diff.file) {
                return Err(ProjectError::Unsafe {
                    channel: diff.label.clone(),
                    problem: format!(
                        "a difficulty file name that isn't a plain name ({:?})",
                        diff.file
                    ),
                });
            }
        }
        Ok(())
    }

    /// Brings a just-read project up to the current format: format 1 had only sample
    /// channels (the serde default), format 1/2 stored `mute_slider_slides` /
    /// `mute_slider_ticks` (migrated to `export.slider_samples`, D-146), and an
    /// instrument channel's moments are rebuilt from its notes so a hand-edited file
    /// can't break the events invariant (D-96).
    pub fn upgrade(&mut self) {
        self.format_version = FORMAT_VERSION;
        if self.export.legacy_mute_slider_slides {
            if self.export.slider_samples.slide.all.is_skin_default() {
                self.export.slider_samples.slide.all = SliderSample::Silent;
            }
            if self.export.slider_samples.whistle.all.is_skin_default() {
                self.export.slider_samples.whistle.all = SliderSample::Silent;
            }
            self.export.legacy_mute_slider_slides = false;
        }
        if self.export.legacy_mute_slider_ticks {
            if self.export.slider_samples.tick.all.is_skin_default() {
                self.export.slider_samples.tick.all = SliderSample::Silent;
            }
            self.export.legacy_mute_slider_ticks = false;
        }
        self.export.slider_samples.normalize();
        self.volume = crate::VolumeEnvelope::new(std::mem::take(&mut self.volume.points));
        for diff in &mut self.diffs {
            if !diff.match_leniency_ms.is_finite() {
                diff.match_leniency_ms = 5.0;
            } else {
                diff.match_leniency_ms = diff.match_leniency_ms.clamp(0.0, 50.0);
            }
            if let Some(vol) = diff.volume.take() {
                diff.volume = Some(crate::VolumeEnvelope::new(vol.points));
            }
            for ov in &mut diff.overrides {
                if let Override::SliderBody {
                    slide,
                    whistle_sample,
                    ..
                } = ov
                {
                    if let Some(s) = slide {
                        *s = s.normalized();
                    }
                    if let Some(w) = whistle_sample {
                        *w = w.normalized();
                    }
                }
            }
        }
        for channel in &mut self.channels {
            if !channel.volume.is_finite() {
                channel.volume = 1.0;
            } else {
                channel.volume = channel.volume.clamp(0.0, 1.0);
            }
            channel.level = crate::VolumeEnvelope::new(std::mem::take(&mut channel.level.points));
            let heights = crate::channel::ROW_HEIGHTS;
            channel.row_height = channel
                .row_height
                .map(|h| h.clamp(*heights.start(), *heights.end()));
            if channel.is_instrument() {
                channel.notes = channel.notes.iter().map(|n| n.normalized()).collect();
                channel.notes.sort_by_key(crate::Note::id);
                channel.notes.dedup_by(|b, a| {
                    let same = a.id() == b.id();
                    if same {
                        a.merge(b);
                    }
                    same
                });
                channel.sync_moments();
            } else {
                channel.notes.clear();
                channel.events.sort_unstable();
                channel.events.dedup();
            }
        }
        let last_id = self.channels.iter().map(|c| c.id).max().unwrap_or_default();
        self.next_channel_id = self.next_channel_id.max(last_id.saturating_add(1)).max(1);
        self.tidy_groups();
        self.tidy_clips();
    }

    /// Writes atomically (temp file + rename) so a crash never leaves a half project.
    pub fn save(&self, path: &Path) -> Result<(), ProjectError> {
        let json = serde_json::to_string_pretty(self)?;
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        tmp.write_all(json.as_bytes())?;
        tmp.as_file().sync_all()?;
        tmp.persist(path).map_err(|e| e.error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use osu_format::{Hitsound, SampleSet};

    #[test]
    fn json_round_trip() {
        let mut p = Project::new("test", "C:/osu!/Songs/123 Artist - Title");
        let mut c = Channel::new(0, "Kick", SampleSet::Drum, Hitsound::Normal);
        c.add_event(1000);
        c.add_event(500);
        let id = p.add_channel(c);
        p.fallback = Some(id);
        p.diffs
            .push(DiffProfile::new("Artist - Title (me) [Hard].osu", "Hard"));
        let json = serde_json::to_string(&p).unwrap();
        let back: Project = serde_json::from_str(&json).unwrap();
        assert_eq!(back, p);
        assert_eq!(back.channels[0].events, vec![500, 1000]);
    }

    #[test]
    fn format_1_loads_as_sample_channels_and_saves_as_format_2() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project.json");
        let v1 = r##"{"format_version":1,"name":"t","mapset_dir":"m","channels":[
            {"id":3,"name":"Kick","color":"#e5484d","sample_set":"drum","hitsound":"normal",
             "sample":{"kind":"skin_default"},"volume":1.0,"events":[500,1000]}],
            "next_channel_id":1}"##;
        std::fs::write(&path, v1).unwrap();
        let p = Project::load(&path).unwrap();
        assert_eq!(p.format_version, FORMAT_VERSION);
        assert_eq!(p.channels[0].kind, crate::ChannelKind::Sample);
        assert_eq!(p.channels[0].events, vec![500, 1000]);
        assert_eq!(p.next_channel_id, 4);
        p.save(&path).unwrap();
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(json["format_version"], FORMAT_VERSION);
        assert_eq!(json["channels"][0]["kind"], "sample");
        assert!(
            json["channels"][0].get("notes").is_none(),
            "sample channels write no notes"
        );
        assert_eq!(Project::load(&path).unwrap(), p);
    }

    #[test]
    fn format_1_and_2_legacy_slider_mutes_upgrade_to_format_3() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project.json");
        for ver in [1u32, 2u32] {
            let legacy = serde_json::json!({
                "format_version": ver,
                "name": "t",
                "mapset_dir": "m",
                "export": {
                    "mute_slider_slides": true,
                    "mute_slider_ticks": true
                }
            });
            std::fs::write(&path, legacy.to_string()).unwrap();
            let p = Project::load(&path).unwrap();
            assert_eq!(p.format_version, FORMAT_VERSION);
            assert_eq!(p.export.slider_samples.slide.all, SliderSample::Silent);
            assert_eq!(p.export.slider_samples.whistle.all, SliderSample::Silent);
            assert_eq!(p.export.slider_samples.tick.all, SliderSample::Silent);
            assert!(!p.export.legacy_mute_slider_slides);
            assert!(!p.export.legacy_mute_slider_ticks);
            p.save(&path).unwrap();
            let raw = std::fs::read_to_string(&path).unwrap();
            assert!(!raw.contains("mute_slider_slides"));
            assert!(!raw.contains("mute_slider_ticks"));
            assert_eq!(Project::load(&path).unwrap(), p);
        }
    }

    #[test]
    fn instrument_channels_round_trip_and_rebuild_their_moments() {
        use crate::instrument::{Kit, KitVariant, VariantRule};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project.json");
        let mut p = Project::new("t", "m");
        let kit = crate::InstrumentSource::Kit(Kit {
            library_path: "lib/Piano".into(),
            name: "Piano".into(),
            middle_c: Some(crate::instrument::MiddleC::C5),
            variants: vec![KitVariant {
                name: String::new(),
                length_ms: 900,
                keys: [(60, "C5.wav".to_string())].into(),
            }],
            variant_rule: VariantRule::ByLength,
            cut_at_note_end: false,
        });
        let mut c = Channel::instrument(0, "Piano", Some(kit));
        c.add_notes([
            crate::Note {
                time: 1000,
                key: 64,
                length: 480,
                volume: 0.8,
            },
            crate::Note {
                time: 1000,
                key: 60,
                length: 480,
                volume: 0.6,
            },
            crate::Note {
                time: 1500,
                key: 60,
                length: 240,
                volume: 1.0,
            },
        ]);
        p.add_channel(c);
        p.save(&path).unwrap();
        let back = Project::load(&path).unwrap();
        assert_eq!(back, p);
        assert_eq!(back.channels[0].events, vec![1000, 1500]);

        // A hand-edited file with stale moments and a duplicate note is repaired.
        let mut json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(json["channels"][0]["kind"], "instrument");
        assert_eq!(
            json["channels"][0]["hitsound"], "whistle",
            "OQ-13: Soft hitwhistle"
        );
        json["channels"][0]["events"] = serde_json::json!([1, 2, 3]);
        json["channels"][0]["notes"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"time": 1500, "key": 60, "length": 900, "volume": 0.2}));
        std::fs::write(&path, json.to_string()).unwrap();
        let repaired = Project::load(&path).unwrap();
        assert_eq!(repaired.channels[0].events, vec![1000, 1500]);
        assert_eq!(repaired.channels[0].notes.len(), 3);
        let merged = repaired.channels[0].note((1500, 60)).unwrap();
        assert_eq!((merged.length, merged.volume), (900, 1.0));
        assert!(repaired.channels.iter().all(Channel::moments_in_sync));
    }

    #[test]
    fn names_that_leave_the_project_folder_are_refused() {
        // D-126: kit, variant and key names become paths under `samples/`, and a
        // SoundFont's digest names its render folder.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project.json");
        let kit = |name: &str, variant: &str, file: &str| {
            serde_json::json!({"kind": "kit", "library_path": "lib/Piano", "name": name,
                "variants": [{"name": variant, "length_ms": 500, "keys": [[60, file]]}]})
        };
        let soundfont =
            |sha: &str| serde_json::json!({"kind": "soundfont", "path": "a.sf2", "sha256": sha});
        let project = |source: serde_json::Value| {
            serde_json::json!({"format_version": 2, "name": "t", "mapset_dir": "m", "channels": [
                {"id": 1, "name": "Piano", "kind": "instrument", "color": "#fff", "sample_set": "soft",
                 "hitsound": "whistle", "sample": {"kind": "skin_default"}, "volume": 1.0,
                 "instrument": source}]})
        };
        let sha = "0a".repeat(32);
        let good = [
            kit("Piano", "", "C4.wav"),
            kit("Piano (2)", "Short", "C4.wav"),
            soundfont(&sha),
        ];
        for source in good {
            std::fs::write(&path, project(source.clone()).to_string()).unwrap();
            assert!(Project::load(&path).is_ok(), "{source}");
        }
        let startup = r"C:\Users\x\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\Startup";
        let bad = [
            kit(r"..\..\..", "", "C4.wav"),
            kit(startup, "", "run.bat"),
            kit("Piano", "..", "C4.wav"),
            kit("Piano", "", r"..\..\x.bat"),
            kit("Piano", "", "C4.wav:stream"),
            kit("", "", "C4.wav"),
            soundfont(r"..\..\..\..\..\.."),
            soundfont("short"),
        ];
        for source in bad {
            std::fs::write(&path, project(source.clone()).to_string()).unwrap();
            assert!(
                matches!(Project::load(&path), Err(ProjectError::Unsafe { .. })),
                "{source}"
            );
        }
    }

    #[test]
    fn row_heights_round_trip_and_clamp_on_load() {
        // D-176: written only when set, read back within the rack's range.
        let mut p = Project::new("t", "m");
        let mut c = Channel::new(0, "Kick", SampleSet::Drum, Hitsound::Normal);
        c.row_height = Some(60);
        p.add_channel(c);
        p.add_channel(Channel::new(0, "Hat", SampleSet::Soft, Hitsound::Whistle));
        let mut json = serde_json::to_value(&p).unwrap();
        assert_eq!(json["channels"][0]["row_height"], 60);
        assert!(json["channels"][1].get("row_height").is_none());
        assert_eq!(Project::from_value(json.clone()).unwrap(), p);
        json["channels"][0]["row_height"] = 9000.into();
        json["channels"][1]["row_height"] = 2.into();
        let loaded = Project::from_value(json).unwrap();
        assert_eq!(loaded.channels[0].row_height, Some(120));
        assert_eq!(loaded.channels[1].row_height, Some(30));
    }

    #[test]
    fn format_3_upgrades_to_format_4_and_pattern_clips_round_trip() {
        // D-181: a format-3 file loads unchanged, saves as format 4 without empty
        // pattern lists, and patterns and clips survive the file.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project.json");
        let v3 = serde_json::json!({
            "format_version": 3, "name": "t", "mapset_dir": "m", "next_channel_id": 2,
            "channels": [{"id": 1, "name": "Kick", "color": "#e5484d", "sample_set": "drum",
                "hitsound": "normal", "sample": {"kind": "skin_default"}, "volume": 1.0,
                "events": [0, 500]}]
        });
        std::fs::write(&path, v3.to_string()).unwrap();
        let mut p = Project::load(&path).unwrap();
        assert_eq!(p.format_version, 4);
        assert!(p.patterns.is_empty() && p.clips.is_empty());
        assert_eq!(p.channels[0].events, vec![0, 500]);
        p.save(&path).unwrap();
        let raw = std::fs::read_to_string(&path).unwrap();
        assert!(
            !raw.contains("\"patterns\"") && !raw.contains("\"clips\""),
            "{raw}"
        );
        assert_eq!(Project::load(&path).unwrap(), p);

        let pattern = crate::Pattern {
            id: 1,
            name: "Beat".into(),
            length: crate::pattern::TICKS_PER_BEAT,
            steps: vec![crate::Step { channel: 1, at: 0 }],
        };
        let grid = crate::grid::BeatGrid::default();
        let hits = pattern.lay(&p, 1000, 2000, &grid);
        p.apply(&crate::Edit::PutPattern {
            pattern,
            clips: vec![crate::Clip {
                id: 1,
                pattern: 1,
                start: 1000,
                end: 2000,
                hits,
            }],
        })
        .unwrap();
        assert_eq!(p.channels[0].events, vec![0, 500, 1000, 1500]);
        p.save(&path).unwrap();
        let back = Project::load(&path).unwrap();
        assert_eq!(back, p);
        let mut json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(json["format_version"], 4);
        assert_eq!(
            json["clips"][0]["hits"],
            serde_json::json!([[1, 1000], [1, 1500]])
        );

        // A hand-edited file: a clip of a pattern that's gone is dropped, and a clip
        // only keeps hits that are on the base layer.
        json["clips"][0]["hits"] = serde_json::json!([[1, 1000], [1, 1250]]);
        json["clips"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!(
                {"id": 9, "pattern": 7, "start": 0, "end": 100, "hits": [[1, 0]]}
            ));
        let tidied = Project::from_value(json).unwrap();
        assert_eq!(tidied.clips.len(), 1);
        assert_eq!(tidied.clips[0].hits, vec![(1, 1000)]);
        assert_eq!(tidied.next_clip_id, 2);
    }

    #[test]
    fn a_newer_format_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project.json");
        std::fs::write(&path, r#"{"format_version":5,"name":"t","mapset_dir":"m"}"#).unwrap();
        assert!(matches!(
            Project::load(&path),
            Err(ProjectError::TooNew { found: 5 })
        ));
    }

    #[test]
    fn addition_only_normal_keeps_its_old_names() {
        // D-91: the old default becomes the new one, the difficulty's set.
        let old: ExportSettings =
            serde_json::from_str(r#"{"addition_only_normal":"skin_default"}"#).unwrap();
        assert_eq!(old.addition_only_normal, AdditionOnlyNormal::Difficulty);
        let missing: ExportSettings = serde_json::from_str("{}").unwrap();
        assert_eq!(missing.addition_only_normal, AdditionOnlyNormal::Difficulty);
        let json = serde_json::to_value(ExportSettings::default()).unwrap();
        assert_eq!(json["addition_only_normal"], "difficulty");
        let additions: ExportSettings =
            serde_json::from_str(r#"{"addition_only_normal":"additions_set"}"#).unwrap();
        assert_eq!(
            additions.addition_only_normal,
            AdditionOnlyNormal::AdditionsSet
        );
        let silent: ExportSettings =
            serde_json::from_str(r#"{"addition_only_normal":"silent"}"#).unwrap();
        assert_eq!(silent.addition_only_normal, AdditionOnlyNormal::Silent);
        let soft = ExportSettings {
            addition_only_normal: AdditionOnlyNormal::SkinSoft,
            ..ExportSettings::default()
        };
        let json = serde_json::to_value(&soft).unwrap();
        assert_eq!(json["addition_only_normal"], "skin_soft");
        assert_eq!(
            serde_json::from_value::<ExportSettings>(json).unwrap(),
            soft
        );
    }

    #[test]
    fn legacy_skin_dir_is_read_but_not_written() {
        let json =
            r#"{"format_version":1,"name":"t","mapset_dir":"m","skin_dir":"C:/skins/default"}"#;
        let p: Project = serde_json::from_str(json).unwrap();
        assert_eq!(
            p.legacy_skin_dir.as_deref(),
            Some(Path::new("C:/skins/default"))
        );
        let out = serde_json::to_string(&p).unwrap();
        assert!(!out.contains("skin_dir"), "{out}");
    }

    #[test]
    fn stem_origin_is_optional_and_tagged() {
        let old =
            r#"{"format_version":1,"name":"t","mapset_dir":"m","audio":{"stem":"stems/a.ogg"}}"#;
        let mut p: Project = serde_json::from_str(old).unwrap();
        assert_eq!(p.audio.stem_origin, None);
        assert!(!serde_json::to_string(&p).unwrap().contains("stem_origin"));
        p.audio.stem_origin = Some(StemOrigin::Separated {
            model_sha256: "aa".into(),
            song_sha256: "bb".into(),
        });
        let json = serde_json::to_value(&p).unwrap();
        assert_eq!(
            json["audio"]["stem_origin"],
            serde_json::json!({"kind": "separated", "model_sha256": "aa", "song_sha256": "bb"})
        );
        assert_eq!(serde_json::from_value::<Project>(json).unwrap(), p);
    }

    #[test]
    fn check_names_rejects_unsafe_diff_filenames_and_upgrade_normalizes_events_and_volume() {
        let mut bad = Project::new("t", "m");
        bad.diffs.push(DiffProfile::new(r"..\..\evil.osu", "Evil"));
        let val = serde_json::to_value(&bad).unwrap();
        assert!(matches!(
            Project::from_value(val),
            Err(ProjectError::Unsafe { .. })
        ));

        let mut p = Project::new("t", "m");
        let mut c = Channel::new(0, "Kick", SampleSet::Drum, Hitsound::Normal);
        c.events = vec![3000, 1000, 1000, 2000];
        p.add_channel(c);
        p.volume.points = vec![
            crate::VolumePoint {
                time: 2000,
                volume: 200,
                curve: crate::Curve::Linear,
            },
            crate::VolumePoint {
                time: 1000,
                volume: 0,
                curve: crate::Curve::Linear,
            },
            crate::VolumePoint {
                time: 1000,
                volume: 80,
                curve: crate::Curve::Linear,
            },
        ];
        let loaded = Project::from_value(serde_json::to_value(&p).unwrap()).unwrap();
        assert_eq!(loaded.channels[0].events, vec![1000, 2000, 3000]);
        assert_eq!(loaded.volume.points.len(), 2);
        assert_eq!(loaded.volume.at(1000.0), 80.0);
        assert_eq!(loaded.volume.at(2000.0), 100.0);
    }
}
