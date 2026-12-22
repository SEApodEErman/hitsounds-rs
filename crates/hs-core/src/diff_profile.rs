//! Per-difficulty profiles: which `.osu` they target and how they deviate from the base.

use crate::slider_end_mute::SliderEndMute;
use crate::slider_samples::SliderSample;
use crate::{ChannelId, Ms};
use osu_format::SampleSet;
use serde::{Deserialize, Serialize};

/// Inclusive time range in ms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeRange {
    pub start: Ms,
    pub end: Ms,
}

impl TimeRange {
    pub fn contains(&self, t: Ms) -> bool {
        (self.start..=self.end).contains(&t)
    }
}

fn in_range(range: &Option<TimeRange>, t: Ms) -> bool {
    range.as_ref().is_none_or(|r| r.contains(t))
}

/// One deviation from the base layer. Overrides are applied in list order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Override {
    /// Diff-only hitsound (e.g. a kick on an extra triple, or a hand-picked sound
    /// on a selected object in the diff's timeline).
    AddEvent { channel: ChannelId, time: Ms },
    /// Drop a base event in this diff only.
    RemoveEvent { channel: ChannelId, time: Ms },
    /// Silence a channel for this diff, optionally only in a range.
    MuteChannel {
        channel: ChannelId,
        #[serde(default)]
        range: Option<TimeRange>,
    },
    /// Play `to` wherever the base plays `from` (e.g. kicks become a soft-hitwhistle in Hard).
    ReplaceChannel {
        from: ChannelId,
        to: ChannelId,
        #[serde(default)]
        range: Option<TimeRange>,
    },
    /// Slider body sound for the slider starting at `slider_time`
    /// (`sliderslide` always, plus `sliderwhistle` when `whistle`, D-05, D-144).
    /// `sample_set: SampleSet::Auto` keeps the difficulty's greenline set while still
    /// allowing custom `slide` or `whistle_sample` overrides.
    SliderBody {
        slider_time: Ms,
        sample_set: SampleSet,
        whistle: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        slide: Option<SliderSample>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        whistle_sample: Option<SliderSample>,
    },
}

/// What to do with events that land on a slider tick instead of a clickable edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TickPolicy {
    /// Report as orphaned (default; matches Hitsound Copier's default).
    #[default]
    Ignore,
    /// Render the event mix into a custom `slidertick` sample (Hitsound Copier's
    /// "copy to slider ticks").
    Render,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiffProfile {
    /// The `.osu` filename inside the mapset folder.
    pub file: String,
    /// Display label; defaults to the diff's `Version`.
    pub label: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Max distance between a base event and a diff object to count as a match.
    #[serde(default = "default_match_leniency")]
    pub match_leniency_ms: f64,
    /// Overrides the project fallback for objects no event lands on (D-18, D-202).
    #[serde(default)]
    pub fallback: crate::FallbackTarget,
    #[serde(default)]
    pub tick_policy: TickPolicy,
    /// Mute empty slider/spinner ends by snap and length (`None` = off).
    #[serde(default)]
    pub slider_end_mute: Option<SliderEndMute>,
    #[serde(default)]
    pub overrides: Vec<Override>,
    /// Replaces the project's volume envelope for this diff (`None` = use the base, D-44).
    #[serde(default)]
    pub volume: Option<crate::VolumeEnvelope>,
}

fn yes() -> bool {
    true
}

fn default_match_leniency() -> f64 {
    5.0
}

impl DiffProfile {
    pub fn new(file: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            file: file.into(),
            label: label.into(),
            enabled: true,
            match_leniency_ms: default_match_leniency(),
            fallback: crate::FallbackTarget::None,
            tick_policy: TickPolicy::Ignore,
            slider_end_mute: None,
            overrides: Vec::new(),
            volume: None,
        }
    }

    /// Adds a diff-only event. If this diff had removed that base event after any later
    /// channel-wide mute/replace, the removal is cancelled instead; otherwise a new
    /// `AddEvent` is pushed if none is already active after the last channel-wide override.
    pub fn add_event(&mut self, channel: ChannelId, time: Ms) {
        let removal = Override::RemoveEvent { channel, time };
        let addition = Override::AddEvent { channel, time };
        let tail_start = self
            .overrides
            .iter()
            .rposition(|o| match o {
                Override::MuteChannel { channel: c, range } => {
                    *c == channel && in_range(range, time)
                }
                Override::ReplaceChannel { from, to, range } => {
                    (*from == channel || *to == channel) && in_range(range, time)
                }
                _ => false,
            })
            .map_or(0, |i| i + 1);
        if let Some(rel) = self.overrides[tail_start..]
            .iter()
            .position(|o| *o == removal)
        {
            self.overrides.remove(tail_start + rel);
        } else if !self.overrides[tail_start..].contains(&addition) {
            self.overrides.push(addition);
        }
    }

    /// Removes an event in this diff only: drops a trailing diff-only event if there is one,
    /// else pushes a removal so it hides the base or replaced event.
    pub fn remove_event(&mut self, channel: ChannelId, time: Ms) {
        let removal = Override::RemoveEvent { channel, time };
        let addition = Override::AddEvent { channel, time };
        let tail_start = self
            .overrides
            .iter()
            .rposition(|o| match o {
                Override::MuteChannel { channel: c, range } => {
                    *c == channel && in_range(range, time)
                }
                Override::ReplaceChannel { from, to, range } => {
                    (*from == channel || *to == channel) && in_range(range, time)
                }
                _ => false,
            })
            .map_or(0, |i| i + 1);
        if let Some(rel) = self.overrides[tail_start..]
            .iter()
            .position(|o| *o == addition)
        {
            self.overrides.remove(tail_start + rel);
        } else if !self.overrides[tail_start..].contains(&removal) {
            self.overrides.push(removal);
        }
    }

    /// Applies overrides to the base `(channel, time)` events.
    pub fn apply_overrides(
        &self,
        base: impl IntoIterator<Item = (ChannelId, Ms)>,
    ) -> Vec<(ChannelId, Ms)> {
        use std::collections::HashSet;
        let mut events: Vec<(ChannelId, Ms)> = base.into_iter().collect();
        if self.overrides.is_empty() {
            events.sort_by_key(|&(c, t)| (t, c));
            events.dedup();
            return events;
        }
        // Batch consecutive AddEvent / RemoveEvent overrides so N point removals cost
        // one linear pass instead of N passes, while preserving exact order across
        // MuteChannel / ReplaceChannel barriers.
        let mut pending_remove: HashSet<(ChannelId, Ms)> = HashSet::new();
        let mut pending_add: HashSet<(ChannelId, Ms)> = HashSet::new();
        let flush = |events: &mut Vec<(ChannelId, Ms)>,
                     pending_remove: &mut HashSet<(ChannelId, Ms)>,
                     pending_add: &mut HashSet<(ChannelId, Ms)>| {
            if !pending_remove.is_empty() {
                events.retain(|e| !pending_remove.contains(e));
                pending_remove.clear();
            }
            if !pending_add.is_empty() {
                events.extend(pending_add.drain());
            }
        };
        for o in &self.overrides {
            match o {
                Override::AddEvent { channel, time } => {
                    pending_add.insert((*channel, *time));
                }
                Override::RemoveEvent { channel, time } => {
                    let key = (*channel, *time);
                    pending_add.remove(&key);
                    pending_remove.insert(key);
                }
                Override::MuteChannel { channel, range } => {
                    flush(&mut events, &mut pending_remove, &mut pending_add);
                    events.retain(|(c, t)| !(c == channel && in_range(range, *t)));
                }
                Override::ReplaceChannel { from, to, range } => {
                    flush(&mut events, &mut pending_remove, &mut pending_add);
                    for (c, t) in events.iter_mut() {
                        if c == from && in_range(range, *t) {
                            *c = *to;
                        }
                    }
                }
                Override::SliderBody { .. } => {}
            }
        }
        flush(&mut events, &mut pending_remove, &mut pending_add);
        events.sort_by_key(|&(c, t)| (t, c));
        events.dedup();
        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overrides_apply_in_order() {
        let mut d = DiffProfile::new("a.osu", "Hard");
        d.overrides = vec![
            Override::ReplaceChannel {
                from: 1,
                to: 2,
                range: Some(TimeRange {
                    start: 0,
                    end: 1000,
                }),
            },
            Override::RemoveEvent {
                channel: 3,
                time: 500,
            },
            Override::AddEvent {
                channel: 4,
                time: 750,
            },
            Override::MuteChannel {
                channel: 5,
                range: None,
            },
        ];
        let out = d.apply_overrides([(1, 500), (1, 2000), (3, 500), (5, 100)]);
        assert_eq!(out, vec![(2, 500), (4, 750), (1, 2000)]);
    }

    #[test]
    fn slider_body_override_json_round_trip() {
        // Legacy format-2 SliderBody without custom sample fields still loads.
        let legacy: Override = serde_json::from_str(
            r#"{"op":"slider_body","slider_time":1000,"sample_set":"soft","whistle":true}"#,
        )
        .unwrap();
        assert_eq!(
            legacy,
            Override::SliderBody {
                slider_time: 1000,
                sample_set: SampleSet::Soft,
                whistle: true,
                slide: None,
                whistle_sample: None,
            }
        );

        let custom = Override::SliderBody {
            slider_time: 2500,
            sample_set: SampleSet::Auto,
            whistle: true,
            slide: Some(SliderSample::Silent),
            whistle_sample: Some(SliderSample::File {
                path: "samples/w.wav".into(),
                volume: 0.8,
            }),
        };
        let json = serde_json::to_value(&custom).unwrap();
        assert_eq!(serde_json::from_value::<Override>(json).unwrap(), custom);
    }

    #[test]
    fn batched_add_remove_overrides_respect_order_and_barriers() {
        let mut d = DiffProfile::new("hard.osu", "Hard");
        d.overrides = vec![
            Override::AddEvent {
                channel: 1,
                time: 100,
            },
            Override::RemoveEvent {
                channel: 1,
                time: 100,
            }, // cancels earlier add
            Override::RemoveEvent {
                channel: 2,
                time: 200,
            },
            Override::AddEvent {
                channel: 2,
                time: 200,
            }, // re-adds after remove
            Override::AddEvent {
                channel: 3,
                time: 300,
            },
            Override::MuteChannel {
                channel: 3,
                range: Some(TimeRange { start: 0, end: 500 }),
            }, // barrier wipes earlier add on channel 3
            Override::AddEvent {
                channel: 3,
                time: 300,
            }, // added again after mute barrier
            Override::ReplaceChannel {
                from: 2,
                to: 4,
                range: None,
            }, // barrier moves (2, 200) -> (4, 200)
            Override::RemoveEvent {
                channel: 4,
                time: 200,
            }, // removes replaced event
        ];
        let out = d.apply_overrides([(2, 200), (3, 400)]);
        assert_eq!(out, vec![(3, 300)]);
    }
}
