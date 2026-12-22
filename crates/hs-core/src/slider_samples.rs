//! Custom slider sound configuration (`sliderslide`, `sliderwhistle`, `slidertick`, D-142).
//!
//! Pure data and resolution rules: no I/O, no audio.

use crate::packing::{SliderSound, Source, SourceMix};
use osu_format::SampleSet;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

fn one_f32() -> f32 {
    1.0
}

/// What a slider sound slot (`sliderslide`, `sliderwhistle`, `slidertick`) plays (D-142).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SliderSample {
    /// Leave to the skin (no file written).
    #[default]
    SkinDefault,
    /// Write the 44-byte blank WAV (silence, D-39).
    Silent,
    /// Custom sample file (project-relative under `samples/` or absolute), with
    /// relative gain `0.0..=1.0` baked into the rendered file so greenline hit volumes
    /// stay untouched.
    File {
        path: PathBuf,
        #[serde(default = "one_f32")]
        volume: f32,
    },
}

impl SliderSample {
    pub fn is_skin_default(&self) -> bool {
        matches!(self, Self::SkinDefault)
    }

    pub fn file_path(&self) -> Option<&Path> {
        match self {
            Self::File { path, .. } => Some(path.as_path()),
            Self::SkinDefault | Self::Silent => None,
        }
    }

    /// Clamps `volume` to `0.05..=1.0` (non-finite becomes `1.0`).
    pub fn normalized(&self) -> Self {
        match self {
            Self::File { path, volume } => Self::File {
                path: path.clone(),
                volume: if volume.is_finite() {
                    volume.clamp(0.05, 1.0)
                } else {
                    1.0
                },
            },
            other => other.clone(),
        }
    }

    /// Baked relative gain in percent (`5..=100`). At `100`, single-source export copies
    /// matching WAV/OGG files unchanged (D-69).
    pub fn gain_pct(&self) -> u8 {
        match self {
            Self::File { volume, .. } => {
                let v = if volume.is_finite() {
                    volume.clamp(0.05, 1.0)
                } else {
                    1.0
                };
                ((v * 100.0).round() as u8).clamp(5, 100)
            }
            Self::SkinDefault | Self::Silent => 100,
        }
    }

    /// Converts to a [`SourceMix`] for packing or preview rendering.
    pub fn to_source_mix(&self, set: SampleSet, sound: SliderSound) -> SourceMix {
        match self {
            Self::SkinDefault => SourceMix {
                source: Source::SkinSlider { set, sound },
                gain_pct: 100,
            },
            Self::Silent => SourceMix {
                source: Source::Silent,
                gain_pct: 100,
            },
            Self::File { path, .. } => SourceMix {
                source: Source::File {
                    path: path.clone(),
                    fx: None,
                },
                gain_pct: self.gain_pct(),
            },
        }
    }
}

/// One default for all sample sets, with optional per-set overrides (D-142).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PerSet<T> {
    #[serde(default)]
    pub all: T,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normal: Option<Box<T>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soft: Option<Box<T>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drum: Option<Box<T>>,
}

impl<T> PerSet<T> {
    /// Concrete sample-set override first, then `all`.
    pub fn resolve(&self, set: SampleSet) -> &T {
        match set {
            SampleSet::Normal => self.normal.as_deref().unwrap_or(&self.all),
            SampleSet::Soft => self.soft.as_deref().unwrap_or(&self.all),
            SampleSet::Drum => self.drum.as_deref().unwrap_or(&self.all),
            SampleSet::Auto => &self.all,
        }
    }

    pub fn get(&self, set: SampleSet) -> Option<&T> {
        match set {
            SampleSet::Normal => self.normal.as_deref(),
            SampleSet::Soft => self.soft.as_deref(),
            SampleSet::Drum => self.drum.as_deref(),
            SampleSet::Auto => None,
        }
    }

    pub fn set(&mut self, set: SampleSet, value: Option<T>) {
        let boxed = value.map(Box::new);
        match set {
            SampleSet::Normal => self.normal = boxed,
            SampleSet::Soft => self.soft = boxed,
            SampleSet::Drum => self.drum = boxed,
            SampleSet::Auto => {}
        }
    }

    pub fn has_overrides(&self) -> bool {
        self.normal.is_some() || self.soft.is_some() || self.drum.is_some()
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        std::iter::once(&self.all)
            .chain(self.normal.as_deref())
            .chain(self.soft.as_deref())
            .chain(self.drum.as_deref())
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        std::iter::once(&mut self.all)
            .chain(self.normal.as_deref_mut())
            .chain(self.soft.as_deref_mut())
            .chain(self.drum.as_deref_mut())
    }
}

/// Default sounds for `sliderslide`, `sliderwhistle` and `slidertick` at custom indices
/// (D-142, D-143).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SliderDefaults {
    #[serde(default)]
    pub slide: PerSet<SliderSample>,
    #[serde(default)]
    pub whistle: PerSet<SliderSample>,
    #[serde(default)]
    pub tick: PerSet<SliderSample>,
}

impl SliderDefaults {
    pub fn for_sound(&self, sound: SliderSound) -> &PerSet<SliderSample> {
        match sound {
            SliderSound::Slide => &self.slide,
            SliderSound::Whistle => &self.whistle,
            SliderSound::Tick => &self.tick,
        }
    }

    pub fn for_sound_mut(&mut self, sound: SliderSound) -> &mut PerSet<SliderSample> {
        match sound {
            SliderSound::Slide => &mut self.slide,
            SliderSound::Whistle => &mut self.whistle,
            SliderSound::Tick => &mut self.tick,
        }
    }

    /// Resolves the configured default for `(sound, set)` (per-set override over `all`).
    pub fn resolve(&self, sound: SliderSound, set: SampleSet) -> &SliderSample {
        self.for_sound(sound).resolve(set)
    }

    pub fn normalize(&mut self) {
        for group in [&mut self.slide, &mut self.whistle, &mut self.tick] {
            for sample in group.iter_mut() {
                *sample = sample.normalized();
            }
        }
    }

    pub fn is_all_default(&self) -> bool {
        [&self.slide, &self.whistle, &self.tick]
            .into_iter()
            .flat_map(PerSet::iter)
            .all(SliderSample::is_skin_default)
    }

    /// All custom file paths configured across `slide`, `whistle` and `tick`.
    pub fn custom_paths(&self) -> Vec<&Path> {
        [&self.slide, &self.whistle, &self.tick]
            .into_iter()
            .flat_map(PerSet::iter)
            .filter_map(SliderSample::file_path)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_prefers_per_set_over_all() {
        let defaults = SliderDefaults {
            slide: PerSet {
                all: SliderSample::Silent,
                normal: Some(Box::new(SliderSample::File {
                    path: "samples/slide.wav".into(),
                    volume: 0.75,
                })),
                soft: Some(Box::new(SliderSample::SkinDefault)),
                drum: None,
            },
            ..Default::default()
        };
        assert_eq!(
            defaults.resolve(SliderSound::Slide, SampleSet::Normal),
            &SliderSample::File {
                path: "samples/slide.wav".into(),
                volume: 0.75
            }
        );
        assert_eq!(
            defaults.resolve(SliderSound::Slide, SampleSet::Soft),
            &SliderSample::SkinDefault
        );
        assert_eq!(
            defaults.resolve(SliderSound::Slide, SampleSet::Drum),
            &SliderSample::Silent
        );
        assert_eq!(
            defaults.resolve(SliderSound::Slide, SampleSet::Auto),
            &SliderSample::Silent
        );
        assert_eq!(
            defaults.resolve(SliderSound::Tick, SampleSet::Normal),
            &SliderSample::SkinDefault
        );
    }

    #[test]
    fn slider_sample_json_round_trip_and_gain() {
        let file = SliderSample::File {
            path: "samples/loop.wav".into(),
            volume: 0.75,
        };
        let json = serde_json::to_value(&file).unwrap();
        assert_eq!(
            json,
            serde_json::json!({"kind": "file", "path": "samples/loop.wav", "volume": 0.75})
        );
        assert_eq!(serde_json::from_value::<SliderSample>(json).unwrap(), file);
        assert_eq!(file.gain_pct(), 75);

        let missing_vol: SliderSample =
            serde_json::from_str(r#"{"kind":"file","path":"a.wav"}"#).unwrap();
        assert_eq!(missing_vol.gain_pct(), 100);

        let clamped = SliderSample::File {
            path: "a.wav".into(),
            volume: f32::NAN,
        }
        .normalized();
        assert_eq!(clamped.gain_pct(), 100);
        let low = SliderSample::File {
            path: "a.wav".into(),
            volume: 0.01,
        }
        .normalized();
        assert_eq!(low.gain_pct(), 5);
    }
}
