//! Hitsound templates (D-216): a rack of sample channels, and the sounds that go with it,
//! kept apart from any song so another project can start from them.
//!
//! A template holds no hits, notes, patterns, difficulties or mapset paths. Instrument
//! channels are left out: their kits and SoundFonts are large and live on one machine.
//! This module says what a template is and which edits adding it makes; the files are
//! hs-session's.

use crate::channel::is_hex_colour;
use crate::project::DefaultHitnormalSource;
use crate::{
    ChannelId, ChannelKind, ChannelProps, DefaultHitnormal, Edit, FallbackTarget, GroupId, Project,
    SampleFx, SampleSource, SliderDefaults, SliderSample, Stacked,
};
use osu_format::{Hitsound, SampleSet};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The version of `template.json`. A project's own format is another number, and
/// templates never change it.
pub const FORMAT_VERSION: u32 = 1;

#[derive(Debug, thiserror::Error)]
pub enum TemplateError {
    #[error("template json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("template format version {found} is newer than supported ({FORMAT_VERSION})")]
    TooNew { found: u64 },
    /// Something the app never writes, such as a sample path that leaves the template's
    /// folder (D-126).
    #[error("the template is damaged or unsafe: {0}")]
    Unsafe(String),
}

/// A reusable rack: its groups and sample channels, and the project-wide sounds saved with
/// it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Template {
    pub format_version: u32,
    pub name: String,
    /// Group names, top to bottom.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<String>,
    /// In rack order, so the first has the highest priority (D-09).
    pub channels: Vec<TemplateChannel>,
    /// The project's default hitnormal (D-202), when it was changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_hitnormal: Option<DefaultHitnormal>,
    /// What objects without a hit play (D-18, D-202).
    #[serde(default, skip_serializing_if = "TemplateFallback::is_none")]
    pub fallback: TemplateFallback,
    /// The project's slider sounds (D-142), when any was changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slider_samples: Option<SliderDefaults>,
}

/// A channel of a template: exactly what [`Edit::AddChannel`] takes, so a new channel
/// setting is saved with templates without anyone remembering it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateChannel {
    /// An empty colour asks for one the project doesn't use yet (D-155).
    pub props: ChannelProps,
    /// The place of its group in [`Template::groups`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<usize>,
}

/// A project's fallback, with its channel as a place in [`Template::channels`]: ids
/// belong to one project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemplateFallback {
    #[default]
    None,
    DefaultHitnormal,
    Channel(usize),
}

impl TemplateFallback {
    pub fn is_none(&self) -> bool {
        *self == Self::None
    }
}

/// The templates that come with the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuiltinTemplate {
    StarterDrumKit,
}

impl BuiltinTemplate {
    pub const ALL: [Self; 1] = [Self::StarterDrumKit];

    pub fn template(self) -> Template {
        match self {
            Self::StarterDrumKit => Template::starter_drum_kit(),
        }
    }
}

/// What adding a template does to a project.
#[derive(Debug, Clone, PartialEq)]
pub struct TemplateEdits {
    /// One [`Edit::Batch`], so adding a template is one undo step.
    pub edit: Edit,
    /// The id its first channel gets.
    pub first: ChannelId,
    /// The project's default hitnormal comes with it.
    pub default_hitnormal: bool,
    /// The project's fallback comes with it.
    pub fallback: bool,
    /// The slider sounds come with it.
    pub sliders: bool,
}

impl Template {
    /// A template with these channels and nothing else.
    fn new(name: impl Into<String>, channels: Vec<TemplateChannel>) -> Self {
        Self {
            format_version: FORMAT_VERSION,
            name: name.into(),
            groups: Vec::new(),
            channels,
            default_hitnormal: None,
            fallback: TemplateFallback::None,
            slider_samples: None,
        }
    }

    /// The four starter channels of a new project (D-155), on the user's skin samples.
    /// Their names stay English in every language (localization.md §15.9).
    pub fn starter_drum_kit() -> Self {
        let channels = [
            ("Kick", SampleSet::Drum, Hitsound::Normal),
            ("Snare", SampleSet::Normal, Hitsound::Clap),
            ("Hat", SampleSet::Soft, Hitsound::Whistle),
            ("Finish", SampleSet::Soft, Hitsound::Finish),
        ]
        .map(|(name, sample_set, hitsound)| TemplateChannel {
            props: ChannelProps {
                name: name.into(),
                color: String::new(),
                sample_set,
                hitsound,
                sample: SampleSource::SkinDefault,
                volume: 1.0,
                sample_fx: SampleFx::default(),
                stacked: Stacked::Keep,
                kind: ChannelKind::Sample,
                instrument: None,
            },
            group: None,
        });
        Self::new("Starter drum kit", channels.into())
    }

    /// The project's rack as a template, or one group of it, and how many instrument
    /// channels were left out. One group brings no project-wide sounds. The samples are
    /// still the project's paths.
    pub fn from_project(
        project: &Project,
        name: impl Into<String>,
        group: Option<GroupId>,
    ) -> (Self, usize) {
        let (samples, instruments): (Vec<_>, Vec<_>) = project
            .channels
            .iter()
            .filter(|c| group.is_none() || c.group == group)
            .partition(|c| !c.is_instrument());
        // A group whose channels were all instruments has nothing left to hold.
        let groups: Vec<_> = project
            .groups
            .iter()
            .filter(|g| samples.iter().any(|c| c.group == Some(g.id)))
            .collect();
        let channels = samples
            .iter()
            .map(|c| TemplateChannel {
                props: ChannelProps::from(*c),
                group: c
                    .group
                    .and_then(|id| groups.iter().position(|g| g.id == id)),
            })
            .collect();
        let mut template = Self::new(name, channels);
        template.groups = groups.iter().map(|g| g.name.clone()).collect();
        if group.is_none() {
            let export = &project.export;
            template.default_hitnormal = (export.default_hitnormal != DefaultHitnormal::default())
                .then(|| export.default_hitnormal.clone());
            template.slider_samples =
                (!export.slider_samples.is_all_default()).then(|| export.slider_samples.clone());
            template.fallback = match project.fallback {
                FallbackTarget::None => TemplateFallback::None,
                FallbackTarget::DefaultHitnormal => TemplateFallback::DefaultHitnormal,
                FallbackTarget::Channel(id) => samples
                    .iter()
                    .position(|c| c.id == id)
                    .map_or(TemplateFallback::None, TemplateFallback::Channel),
            };
        }
        (template, instruments.len())
    }

    /// The channel at `index` as a template of its own, so one channel is added the way a
    /// whole template is (D-216). Like a group's, it brings no project-wide sounds, and it
    /// leaves its group behind.
    pub fn single_channel(&self, index: usize) -> Option<Self> {
        let props = self.channels.get(index)?.props.clone();
        let name = props.name.clone();
        Some(Self::new(
            name,
            vec![TemplateChannel { props, group: None }],
        ))
    }

    /// A template read from JSON. It can be hand-edited or come from someone else, so it
    /// is checked as a project file is (D-126).
    pub fn from_value(value: serde_json::Value) -> Result<Self, TemplateError> {
        // Looked at first: a newer version may not even read as this one.
        if let Some(found) = value
            .get("format_version")
            .and_then(serde_json::Value::as_u64)
            && found > u64::from(FORMAT_VERSION)
        {
            return Err(TemplateError::TooNew { found });
        }
        let mut template: Self = serde_json::from_value(value)?;
        template.check_names()?;
        template.tidy();
        Ok(template)
    }

    /// Refuses what the app never writes: a sample outside the template's folder, an
    /// instrument, a channel with no sample set, and a group or fallback that isn't there.
    pub fn check_names(&self) -> Result<(), TemplateError> {
        let refuse = |problem: String| Err(TemplateError::Unsafe(problem));
        if self.channels.is_empty() {
            return refuse("it has no channels".into());
        }
        for channel in &self.channels {
            let (props, name) = (&channel.props, &channel.props.name);
            if props.kind == ChannelKind::Instrument || props.instrument.is_some() {
                return refuse(format!("channel {name:?} is an instrument"));
            }
            if props.sample_set == SampleSet::Auto {
                return refuse(format!("channel {name:?} has no sample set"));
            }
            if channel.group.is_some_and(|g| g >= self.groups.len()) {
                return refuse(format!("channel {name:?} is in a group that isn't there"));
            }
        }
        if matches!(self.fallback, TemplateFallback::Channel(i) if i >= self.channels.len()) {
            return refuse("its fallback is a channel that isn't there".into());
        }
        if let Some(path) = self.files().find(|path| !crate::paths::is_inside(path)) {
            return refuse(format!(
                "the sample path {path:?} leaves the template's folder"
            ));
        }
        Ok(())
    }

    /// Brings a template read from disk to what the app writes: values in range, and only
    /// groups that hold a channel.
    fn tidy(&mut self) {
        self.format_version = FORMAT_VERSION;
        for TemplateChannel { props, .. } in &mut self.channels {
            props.volume = if props.volume.is_finite() {
                props.volume.clamp(0.0, 1.0)
            } else {
                1.0
            };
            props.sample_fx = props.sample_fx.normalized();
            if !is_hex_colour(&props.color) {
                props.color.clear();
            }
        }
        if let Some(hitnormal) = &mut self.default_hitnormal {
            *hitnormal = hitnormal.normalized();
        }
        if let Some(sliders) = &mut self.slider_samples {
            sliders.normalize();
        }
        let mut kept = BTreeMap::new();
        for (index, name) in std::mem::take(&mut self.groups).into_iter().enumerate() {
            if self.channels.iter().any(|c| c.group == Some(index)) {
                kept.insert(index, self.groups.len());
                self.groups.push(name);
            }
        }
        for channel in &mut self.channels {
            channel.group = channel.group.and_then(|index| kept.get(&index).copied());
        }
    }

    /// The template as it will be added to `project`. Without samples it is the layout
    /// alone: every channel plays the skin, with no shaping meant for another file
    /// (D-203). A fallback pointing to one of the template's own channels still carries
    /// over in layout-only mode while the project's empty-object sounds are at defaults
    /// (D-216), since it names a channel rather than an audio file. The default hitnormal
    /// and slider sounds come only with samples, and only while the project hasn't chosen
    /// its own. A fallback on the default hitnormal goes only with the default hitnormal,
    /// so it can't switch on the project's own one.
    pub fn fitted_to(&self, project: &Project, with_samples: bool) -> Self {
        let mut fitted = self.clone();
        if !with_samples {
            for TemplateChannel { props, .. } in &mut fitted.channels {
                props.sample = SampleSource::SkinDefault;
                props.sample_fx = SampleFx::default();
            }
        }
        let export = &project.export;
        let empty_sounds_free =
            export.default_hitnormal == DefaultHitnormal::default() && project.fallback.is_none();
        if !with_samples {
            fitted.default_hitnormal = None;
            if !(empty_sounds_free && matches!(fitted.fallback, TemplateFallback::Channel(_))) {
                fitted.fallback = TemplateFallback::None;
            }
        } else if !empty_sounds_free {
            fitted.default_hitnormal = None;
            fitted.fallback = TemplateFallback::None;
        }
        if !(with_samples && export.slider_samples.is_all_default()) {
            fitted.slider_samples = None;
        }
        fitted
    }

    /// The edits that add the template to `project`, below its own channels (D-140), with
    /// `palette` for the channels that have no colour. Its sample paths go in as they are.
    pub fn to_edits(
        &self,
        project: &Project,
        palette: &[&str],
        with_samples: bool,
    ) -> TemplateEdits {
        let fitted = self.fitted_to(project, with_samples);
        let first = project.next_channel_id;
        let id = |index: usize| first + index as ChannelId;
        let mut edits = Vec::new();
        for (channel, color) in fitted.channels.iter().zip(fitted.colours(project, palette)) {
            edits.push(Edit::AddChannel {
                props: ChannelProps {
                    color,
                    ..channel.props.clone()
                },
                index: None,
                events: Vec::new(),
                notes: Vec::new(),
            });
        }
        for (index, name) in fitted.groups.iter().enumerate() {
            let members = fitted.channels.iter().enumerate();
            let channels: Vec<ChannelId> = members
                .filter(|(_, c)| c.group == Some(index))
                .map(|(place, _)| id(place))
                .collect();
            if !channels.is_empty() {
                edits.push(Edit::AddGroup {
                    name: name.clone(),
                    channels,
                });
            }
        }
        let fallback = match fitted.fallback {
            TemplateFallback::None => FallbackTarget::None,
            TemplateFallback::DefaultHitnormal => FallbackTarget::DefaultHitnormal,
            TemplateFallback::Channel(index) => FallbackTarget::Channel(id(index)),
        };
        if !fallback.is_none() {
            edits.push(Edit::SetFallback { channel: fallback });
        }
        let default_hitnormal = fitted.default_hitnormal.is_some();
        let fallback_set = !fallback.is_none();
        let sliders = fitted.slider_samples.is_some();
        if default_hitnormal || sliders {
            let mut export = project.export.clone();
            if let Some(default) = fitted.default_hitnormal {
                export.default_hitnormal = default;
            }
            if let Some(samples) = fitted.slider_samples {
                export.slider_samples = samples;
            }
            edits.push(Edit::SetExport { export });
        }
        TemplateEdits {
            edit: Edit::Batch { edits },
            first,
            default_hitnormal,
            fallback: fallback_set,
            sliders,
        }
    }

    /// A colour for each channel. One without its own takes the first of the palette that
    /// neither the project nor the template uses, so a kit stays distinct (D-155).
    fn colours(&self, project: &Project, palette: &[&str]) -> Vec<String> {
        let own = |c: &TemplateChannel| c.props.color.to_ascii_lowercase();
        let taken: Vec<String> = project
            .channels
            .iter()
            .map(|c| c.color.to_ascii_lowercase())
            .chain(self.channels.iter().map(own))
            .collect();
        let (free, used): (Vec<&str>, Vec<&str>) = palette
            .iter()
            .copied()
            .partition(|c| !taken.contains(&c.to_ascii_lowercase()));
        let order: Vec<&str> = free.into_iter().chain(used).collect();
        let mut next = order.iter().cycle();
        self.channels
            .iter()
            .map(|c| {
                if !c.props.color.is_empty() {
                    return c.props.color.clone();
                }
                next.next().copied().unwrap_or("#8899aa").to_owned()
            })
            .collect()
    }

    /// Every sample file it names: its channels', then the project-wide sounds'. One file
    /// used twice comes twice.
    pub fn files(&self) -> impl Iterator<Item = &Path> {
        let channels = self.channels.iter().filter_map(|c| match &c.props.sample {
            SampleSource::File { path } => Some(path.as_path()),
            SampleSource::SkinDefault => None,
        });
        let hitnormal = self.default_hitnormal.iter().filter_map(|d| d.file());
        let sliders = self.slider_samples.iter().flat_map(|sliders| {
            [&sliders.slide, &sliders.whistle, &sliders.tick]
                .into_iter()
                .flat_map(|sounds| sounds.iter())
                .filter_map(|sample| match sample {
                    SliderSample::File { path, .. } => Some(path.as_path()),
                    _ => None,
                })
        });
        channels.chain(hitnormal).chain(sliders)
    }

    /// Replaces the path of every file [`Template::files`] names, stopping at the first
    /// that fails.
    pub fn map_files<E>(
        &mut self,
        mut map: impl FnMut(&Path) -> Result<PathBuf, E>,
    ) -> Result<(), E> {
        for channel in &mut self.channels {
            if let SampleSource::File { path } = &mut channel.props.sample {
                *path = map(path)?;
            }
        }
        if let Some(DefaultHitnormal {
            source: DefaultHitnormalSource::File { path },
            ..
        }) = &mut self.default_hitnormal
        {
            *path = map(path)?;
        }
        if let Some(sliders) = &mut self.slider_samples {
            for sounds in [&mut sliders.slide, &mut sliders.whistle, &mut sliders.tick] {
                for sample in sounds.iter_mut() {
                    if let SliderSample::File { path, .. } = sample {
                        *path = map(path)?;
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
