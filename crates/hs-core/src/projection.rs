// SPDX-License-Identifier: MIT
// Copyright (c) 2026 hitsounds-rs contributors
// https://github.com/SEApodEErman/hitsounds-rs

//! Projection: base layer + diff overrides, intersected with one difficulty's objects.
//!
//! The base layer covers the whole song; a difficulty can only play hitsounds where
//! it has something to play them on. Projection decides, per difficulty:
//! * which events land on which clickable edge (circle, slider head/repeat/tail, spinner end),
//! * which edges got nothing: muted slider ends, or the fallback,
//! * which events have no object (orphaned) or land on a slider tick.

use crate::diff_profile::TickPolicy;
use crate::{ChannelId, DiffProfile, FallbackTarget, Ms, Project};
use osu_format::hitobject::MAX_EDGES;
use osu_format::timing::{HITSOUND_LOOKAHEAD_MS, active_point_sorted};
use osu_format::{HitObject, HitObjectKind, OsuDocument, SampleSet, TimingPoint};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeKind {
    Circle,
    SliderHead,
    SliderRepeat,
    SliderTail,
    SpinnerEnd,
}

/// A moment where the player triggers a hitsound.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Edge {
    pub time: Ms,
    pub kind: EdgeKind,
    /// Index into the difficulty's hit objects.
    pub object: usize,
    /// Edge index within a slider (0 = head); 0 otherwise.
    pub edge: usize,
    /// Number of slides of the owning slider (1 = no repeats); 0 for non-sliders.
    pub slides: u32,
    /// Duration of the owning object in ms (0 for circles).
    pub object_duration_ms: f64,
    /// The sample set the difficulty's greenline gives this edge, or `[General]
    /// SampleSet` when the greenline says 0: what a hitnormal with an Auto set plays
    /// (D-91). `Auto` when there is no difficulty (the base layer).
    pub point_set: SampleSet,
    /// 1-based osu! combo number for circles and slider heads; 0 for repeats, tails
    /// and spinners (D-147).
    pub combo_number: u32,
}

/// The most slider ticks one difficulty may have (D-210), for the same reason as
/// [`MAX_EDGES`]. The most in 11,439 difficulties measured was 3,585.
const MAX_TICKS: usize = 500_000;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Tick {
    pub time: Ms,
    pub object: usize,
}

/// A redline, kept for beat-snap queries (slider end muting).
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Redline {
    pub time: f64,
    pub beat_length: f64,
    /// Beats per measure, for the timeline's bar lines.
    pub meter: u32,
}

/// The hitsound-relevant shape of one difficulty.
#[derive(Debug, Clone, Default, Serialize)]
pub struct DiffTimeline {
    /// Sorted by time.
    pub edges: Vec<Edge>,
    /// Sorted by time.
    pub ticks: Vec<Tick>,
    /// Sorted by time.
    pub redlines: Vec<Redline>,
    /// Each timing point's time and the set it gives an Auto hitnormal (`[General]
    /// SampleSet` for a point that says 0), sorted by time (D-91). Empty for the base
    /// layer.
    pub sample_sets: Vec<(f64, SampleSet)>,
    /// Each timing point's time and clamped volume (`5..=100`), sorted by time, so an
    /// empty object playing the default hitnormal at Match-hit volume keeps the
    /// difficulty's own volume when no Hit Volume curve is drawn (D-220). Empty for
    /// the base layer.
    pub point_volumes: Vec<(f64, u32)>,
}

impl DiffTimeline {
    /// Builds the timeline from a parsed `.osu`.
    ///
    /// Slider timing follows osu!stable (findings 3):
    /// * `px_per_beat = 100 * SliderMultiplier * sv`, tick spacing `px_per_beat / SliderTickRate`;
    /// * a tick is skipped if it is within 10 ms of travel from the span's end;
    /// * on later spans ticks mirror the previous span, unless the last tick of a span
    ///   was skipped - then each span restarts its ticks from its own start.
    pub fn from_document(doc: &OsuDocument) -> osu_format::Result<Self> {
        let points = doc.timing_points()?;
        let objects = doc.hit_objects()?;
        Self::from_parts(doc, &points, &objects)
    }

    /// Builds the timeline from already-parsed timing points and hit objects, avoiding a
    /// duplicate `.osu` parse when callers also keep the raw lists.
    pub fn from_parts(
        doc: &OsuDocument,
        raw_points: &[TimingPoint],
        objects: &[HitObject],
    ) -> osu_format::Result<Self> {
        let mut points: Vec<TimingPoint> = raw_points
            .iter()
            .filter(|p| p.time.is_finite())
            .cloned()
            .collect();
        points.sort_by(|a, b| a.time.total_cmp(&b.time));
        let multiplier: f64 = doc
            .value("Difficulty", "SliderMultiplier")
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.4);
        let tick_rate: f64 = doc
            .value("Difficulty", "SliderTickRate")
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.0);
        let mut reds: Vec<_> = points.iter().filter(|p| p.uninherited).cloned().collect();
        reds.retain(|p| p.time.is_finite() && p.beat_length.is_finite() && p.beat_length > 0.0);
        reds.sort_by(|a, b| a.time.total_cmp(&b.time));

        let mut tl = DiffTimeline {
            redlines: reds
                .iter()
                .map(|p| Redline {
                    time: p.time,
                    beat_length: p.beat_length,
                    meter: p.meter.max(1),
                })
                .collect(),
            ..Default::default()
        };
        let mut combo: u32 = 0;
        let mut force_new_combo = true;
        for (i, o) in objects.iter().enumerate() {
            match o.kind {
                HitObjectKind::Circle | HitObjectKind::Hold => {
                    if force_new_combo || (o.type_bits & 4 != 0) {
                        combo = 1;
                        force_new_combo = false;
                    } else {
                        combo = combo.saturating_add(1);
                    }
                    tl.edges.push(Edge {
                        time: o.time,
                        kind: EdgeKind::Circle,
                        object: i,
                        edge: 0,
                        slides: 0,
                        object_duration_ms: 0.0,
                        point_set: SampleSet::Auto,
                        combo_number: combo,
                    });
                }
                HitObjectKind::Spinner => {
                    force_new_combo = true;
                    let end = o.explicit_end_time().unwrap_or(o.time);
                    tl.edges.push(Edge {
                        time: end,
                        kind: EdgeKind::SpinnerEnd,
                        object: i,
                        edge: 0,
                        slides: 0,
                        object_duration_ms: f64::from(end) - f64::from(o.time),
                        point_set: SampleSet::Auto,
                        combo_number: 0,
                    });
                }
                HitObjectKind::Slider => {
                    if force_new_combo || (o.type_bits & 4 != 0) {
                        combo = 1;
                        force_new_combo = false;
                    } else {
                        combo = combo.saturating_add(1);
                    }
                    let t = f64::from(o.time);
                    let beat = active_point_sorted(&reds, t).map_or(500.0, |p| p.beat_length);
                    let sv = active_point_sorted(&points, t).map_or(1.0, |p| p.sv_multiplier());
                    let px_per_beat = 100.0 * multiplier * sv;
                    let span = o.length / px_per_beat * beat;
                    let slides = o.slides.max(1) as usize;
                    let duration = span * slides as f64;
                    let tick_px = px_per_beat / tick_rate;
                    let tick_count = if tick_rate > 0.0 {
                        o.length / tick_px * slides as f64
                    } else {
                        0.0
                    };
                    let invalid = |message: &str| osu_format::ParseError::Invalid {
                        line: i,
                        message: message.into(),
                    };
                    if !duration.is_finite() || span < 0.0 || !tick_count.is_finite() {
                        return Err(invalid("invalid slider timing"));
                    }
                    // Checked before anything is stored: running out of memory can't be
                    // caught, and a file of a few KB could ask for gigabytes (D-210).
                    if tl.edges.len().saturating_add(slides) >= MAX_EDGES
                        || tl.ticks.len() as f64 + tick_count > MAX_TICKS as f64
                    {
                        return Err(invalid("the sliders have too many repeats or ticks"));
                    }
                    for e in 0..=slides {
                        let kind = match e {
                            0 => EdgeKind::SliderHead,
                            e if e == slides => EdgeKind::SliderTail,
                            _ => EdgeKind::SliderRepeat,
                        };
                        // Stable truncates edge and tick times to whole ms, toward 0 (D-171).
                        tl.edges.push(Edge {
                            time: (t + span * e as f64).trunc() as Ms,
                            kind,
                            object: i,
                            edge: e,
                            slides: slides as u32,
                            object_duration_ms: duration,
                            point_set: SampleSet::Auto,
                            combo_number: if e == 0 { combo } else { 0 },
                        });
                    }
                    if tick_rate > 0.0 && px_per_beat.is_finite() && px_per_beat > 0.0 {
                        let min_from_end_px = 10.0 / beat * px_per_beat;
                        let mut offsets = Vec::new();
                        let mut k = 1.0;
                        let mut skipped = false;
                        while k * tick_px <= o.length {
                            if o.length - k * tick_px <= min_from_end_px {
                                skipped = true;
                                break;
                            }
                            offsets.push(k * tick_px / px_per_beat * beat);
                            k += 1.0;
                        }
                        for s in 0..slides {
                            let start = t + span * s as f64;
                            let mirror = !skipped && s % 2 == 1;
                            for &off in &offsets {
                                let off = if mirror { span - off } else { off };
                                tl.ticks.push(Tick {
                                    time: (start + off).trunc() as Ms,
                                    object: i,
                                });
                            }
                        }
                    }
                }
            }
        }
        tl.edges.sort_by_key(|e| e.time);
        tl.ticks.sort_by_key(|t| t.time);

        // `points` is already finite and stably sorted by time (keeping file order at
        // equal times, so the later of two points at one time wins, D-91, D-220).
        let general = crate::import::general_sample_set(doc);
        tl.sample_sets = points
            .iter()
            .map(|p| {
                (
                    p.time,
                    if p.sample_set == SampleSet::Auto {
                        general
                    } else {
                        p.sample_set
                    },
                )
            })
            .collect();
        if tl.sample_sets.is_empty() {
            tl.sample_sets.push((0.0, general));
        }
        tl.point_volumes = points
            .iter()
            .map(|p| (p.time, p.volume.clamp(5, 100)))
            .collect();
        for i in 0..tl.edges.len() {
            tl.edges[i].point_set = tl.point_set_at(tl.edges[i].time);
        }
        Ok(tl)
    }

    /// The set a hitnormal with an Auto set plays at `time`, looked up 5 ms ahead as
    /// osu! does (D-91). `Auto` when the timeline has no timing points (the base layer).
    pub fn point_set_at(&self, time: Ms) -> SampleSet {
        let t = f64::from(time) + HITSOUND_LOOKAHEAD_MS;
        let pos = self.sample_sets.partition_point(|&(at, _)| at <= t);
        if pos > 0 {
            self.sample_sets[pos - 1].1
        } else {
            self.sample_sets
                .first()
                .map_or(SampleSet::Auto, |&(_, set)| set)
        }
    }

    /// The volume the difficulty's timing points give `time`, looked up 5 ms ahead as
    /// osu! does (findings §1, D-220). `None` when the timeline has no timing points
    /// (the base layer).
    pub fn point_volume_at(&self, time: Ms) -> Option<u32> {
        let t = f64::from(time) + HITSOUND_LOOKAHEAD_MS;
        let pos = self.point_volumes.partition_point(|&(at, _)| at <= t);
        if pos > 0 {
            Some(self.point_volumes[pos - 1].1)
        } else {
            self.point_volumes.first().map(|&(_, vol)| vol)
        }
    }

    /// The redline governing `time`.
    pub fn redline_at(&self, time: f64) -> Option<Redline> {
        let pos = self.redlines.partition_point(|r| r.time <= time);
        if pos > 0 {
            Some(self.redlines[pos - 1])
        } else {
            self.redlines.first().copied()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(tag = "kind", content = "index", rename_all = "snake_case")]
pub enum Target {
    /// Index into [`DiffTimeline::edges`].
    Edge(usize),
    /// Index into [`DiffTimeline::ticks`].
    Tick(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HitKind {
    /// One or more events landed here.
    Matched,
    /// Nothing landed; the fallback channel plays, or the project's default hitnormal
    /// when the hit has no channel (D-202).
    Fallback,
    /// Nothing landed and the slider-end mute filter selected it.
    Muted,
    /// Nothing landed, nothing muted it and no fallback is configured. Export resets
    /// the edge to a plain default hit (no additions, Auto sets, the skin's sound) and
    /// reports it (D-36). It keeps the active custom index when that plays the skin's
    /// sound too (D-81).
    Empty,
}

/// The channels that sound at one target in one difficulty.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProjectedHit {
    pub time: Ms,
    pub target: Target,
    /// Empty for `Muted` and `Empty`, and for a `Fallback` to the default hitnormal
    /// (D-202).
    pub channels: Vec<ChannelId>,
    pub kind: HitKind,
    /// The events that landed here as `(channel, event time)`, sorted. An instrument
    /// channel sounds the notes of these moments (D-96, D-98). Empty for a fallback.
    pub events: Vec<(ChannelId, Ms)>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Warning {
    /// An edge with no event and no fallback configured.
    Unhitsounded { time: Ms },
    /// Events that have nothing to play on in this difficulty.
    Orphaned { time: Ms, channels: Vec<ChannelId> },
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Projection {
    pub hits: Vec<ProjectedHit>,
    pub warnings: Vec<Warning>,
}

/// Index and distance of the entry of `times` (sorted ascending) nearest to `t`.
/// Ties go to the earlier entry.
fn nearest(times: &[Ms], t: Ms) -> Option<(usize, u32)> {
    let pos = times.partition_point(|&et| et < t);
    [pos.checked_sub(1), (pos < times.len()).then_some(pos)]
        .into_iter()
        .flatten()
        .map(|i| (i, times[i].abs_diff(t)))
        .min_by_key(|&(i, d)| (d, i))
}

/// Groups `(channel, time)` events into moments the way Mapping Tools `ZipLayers`
/// does (`HitsoundStudioEngine.cs`): events are visited in the given order (channel
/// priority, then time) and each joins the first-created moment within `leniency` ms,
/// else starts a new one. A moment keeps the time of its first event.
pub fn zip_events(
    events: impl IntoIterator<Item = (ChannelId, Ms)>,
    leniency: Ms,
) -> Vec<(Ms, Vec<ChannelId>)> {
    zip_moments(events, leniency)
        .into_iter()
        .map(|(t, events)| {
            let mut channels: Vec<ChannelId> = Vec::new();
            for (c, _) in events {
                if !channels.contains(&c) {
                    channels.push(c);
                }
            }
            (t, channels)
        })
        .collect()
}

/// [`zip_events`] keeping every event of a moment as `(channel, time)`, in visiting
/// order, so callers can tell which original times were grouped (D-96, D-103).
pub fn zip_moments(
    events: impl IntoIterator<Item = (ChannelId, Ms)>,
    leniency: Ms,
) -> Vec<(Ms, Vec<(ChannelId, Ms)>)> {
    let leniency = leniency.max(0);
    let mut moments: Vec<(Ms, Vec<(ChannelId, Ms)>)> = Vec::new();
    let mut by_time: std::collections::BTreeMap<Ms, usize> = std::collections::BTreeMap::new();
    for (channel, t) in events {
        let found = by_time
            .range(t.saturating_sub(leniency)..=t.saturating_add(leniency))
            .map(|(_, &i)| i)
            .min();
        match found {
            Some(i) => {
                if !moments[i].1.contains(&(channel, t)) {
                    moments[i].1.push((channel, t));
                }
            }
            None => {
                by_time.insert(t, moments.len());
                moments.push((t, vec![(channel, t)]));
            }
        }
    }
    moments.sort_by_key(|m| m.0);
    moments
}

/// The base layer as if it were a difficulty with one circle per moment. Preview of
/// the base uses it so the full hitsound score gets exactly the packing a real
/// difficulty gets (D-26). The circles take their sample sets from `sets`, a real
/// difficulty's timeline, when given (D-91): the base layer has no greenlines of its
/// own.
pub fn base_view(project: &Project, sets: Option<&DiffTimeline>) -> (DiffTimeline, Projection) {
    let leniency = project.export.grouping_leniency_ms.round() as Ms;
    let moments = zip_moments(project.base_events(), leniency);
    let mut timeline = DiffTimeline::default();
    let mut projection = Projection::default();
    for (i, (time, mut events)) in moments.into_iter().enumerate() {
        let point_set = sets.map_or(SampleSet::Auto, |tl| tl.point_set_at(time));
        timeline.edges.push(Edge {
            time,
            kind: EdgeKind::Circle,
            object: i,
            edge: 0,
            slides: 0,
            object_duration_ms: 0.0,
            point_set,
            combo_number: (i + 1) as u32,
        });
        events.sort_unstable();
        let mut channels: Vec<ChannelId> = events.iter().map(|&(c, _)| c).collect();
        channels.dedup();
        projection.hits.push(ProjectedHit {
            time,
            target: Target::Edge(i),
            channels,
            kind: HitKind::Matched,
            events,
        });
    }
    (timeline, projection)
}

/// Projects the base layer onto one difficulty.
pub fn project(project: &Project, diff: &DiffProfile, timeline: &DiffTimeline) -> Projection {
    let events = diff.apply_overrides(project.base_events());
    let leniency = diff.match_leniency_ms.round().max(0.0) as u32;

    let edge_times: Vec<Ms> = timeline.edges.iter().map(|e| e.time).collect();
    let tick_times: Vec<Ms> = timeline.ticks.iter().map(|k| k.time).collect();
    let mut on_edge: Vec<Vec<(ChannelId, Ms)>> = vec![Vec::new(); timeline.edges.len()];
    let mut on_tick: Vec<Vec<(ChannelId, Ms)>> = vec![Vec::new(); timeline.ticks.len()];
    let mut orphans: Vec<(Ms, ChannelId)> = Vec::new();

    let valid_channels: std::collections::HashSet<ChannelId> =
        project.channels.iter().map(|c| c.id).collect();
    for (channel, t) in events {
        if !valid_channels.contains(&channel) {
            // An override that still names a deleted channel (ids are never reused).
            continue;
        }
        if let Some((i, dist)) = nearest(&edge_times, t)
            && dist <= leniency
        {
            on_edge[i].push((channel, t));
            continue;
        }
        if diff.tick_policy == TickPolicy::Render
            && let Some((i, dist)) = nearest(&tick_times, t)
            && dist <= leniency
        {
            on_tick[i].push((channel, t));
            continue;
        }
        orphans.push((t, channel));
    }

    // A fallback has no pitch, so an instrument channel never is one (D-96). The
    // difficulty's own fallback wins over the project's (D-18, D-202). `Some(None)` is
    // the default hitnormal.
    let usable = |target: FallbackTarget| match target {
        FallbackTarget::Channel(id) => project
            .channel(id)
            .is_some_and(|c| !c.is_instrument())
            .then_some(Some(id)),
        FallbackTarget::DefaultHitnormal => Some(None),
        FallbackTarget::None => None,
    };
    let fallback = usable(diff.fallback).or_else(|| usable(project.fallback));
    let channels_of = |events: &mut Vec<(ChannelId, Ms)>| {
        events.sort_unstable();
        events.dedup();
        let mut channels: Vec<ChannelId> = events.iter().map(|&(c, _)| c).collect();
        channels.dedup();
        channels
    };
    let mut out = Projection::default();
    for (i, mut events) in on_edge.into_iter().enumerate() {
        let edge = &timeline.edges[i];
        let time = edge.time;
        let channels = channels_of(&mut events);
        let target = Target::Edge(i);
        if !channels.is_empty() {
            out.hits.push(ProjectedHit {
                time,
                target,
                channels,
                kind: HitKind::Matched,
                events,
            });
        } else if diff
            .slider_end_mute
            .as_ref()
            .is_some_and(|m| m.should_mute(edge, timeline))
        {
            // Events win over muting: only otherwise-empty ends are muted (Hitsound Copier rule).
            out.hits.push(ProjectedHit {
                time,
                target,
                channels,
                kind: HitKind::Muted,
                events,
            });
        } else if let Some(fb) = fallback {
            out.hits.push(ProjectedHit {
                time,
                target,
                channels: fb.into_iter().collect(),
                kind: HitKind::Fallback,
                events,
            });
        } else {
            out.hits.push(ProjectedHit {
                time,
                target,
                channels,
                kind: HitKind::Empty,
                events,
            });
            out.warnings.push(Warning::Unhitsounded { time });
        }
    }
    for (i, mut events) in on_tick.into_iter().enumerate() {
        if events.is_empty() {
            continue;
        }
        let channels = channels_of(&mut events);
        out.hits.push(ProjectedHit {
            time: timeline.ticks[i].time,
            target: Target::Tick(i),
            channels,
            kind: HitKind::Matched,
            events,
        });
    }
    out.hits.sort_by_key(|h| h.time);

    orphans.sort_unstable();
    for (t, c) in orphans {
        match out.warnings.last_mut() {
            Some(Warning::Orphaned { time, channels }) if *time == t => channels.push(c),
            _ => out.warnings.push(Warning::Orphaned {
                time: t,
                channels: vec![c],
            }),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Channel;
    use crate::slider_end_mute::SliderEndMute;
    use osu_format::{Hitsound, SampleSet};

    fn circle(i: usize, time: Ms) -> Edge {
        Edge {
            time,
            kind: EdgeKind::Circle,
            object: i,
            edge: 0,
            slides: 0,
            object_duration_ms: 0.0,
            point_set: SampleSet::Auto,
            combo_number: (i + 1) as u32,
        }
    }

    fn timeline(times: &[Ms]) -> DiffTimeline {
        DiffTimeline {
            edges: times
                .iter()
                .enumerate()
                .map(|(i, &t)| circle(i, t))
                .collect(),
            ticks: vec![Tick {
                time: 1250,
                object: 0,
            }],
            redlines: vec![Redline {
                time: 0.0,
                beat_length: 500.0,
                meter: 4,
            }],
            ..Default::default()
        }
    }

    #[test]
    fn edge_without_event_or_fallback_is_an_empty_hit_with_a_warning() {
        let (mut p, _, _) = project_with_kick_and_fallback();
        p.fallback = crate::FallbackTarget::None;
        let out = project(
            &p,
            &DiffProfile::new("hard.osu", "Hard"),
            &timeline(&[1000, 2000]),
        );
        assert_eq!(out.hits[1].kind, HitKind::Empty);
        assert!(out.warnings.contains(&Warning::Unhitsounded { time: 2000 }));
    }

    #[test]
    fn a_default_hitnormal_fallback_is_a_fallback_with_no_channel() {
        // D-202: the difficulty's own target wins over the project's, and a muted end
        // stays muted.
        let (mut p, kick, soft) = project_with_kick_and_fallback();
        p.fallback = crate::FallbackTarget::DefaultHitnormal;
        let diff = DiffProfile::new("hard.osu", "Hard");
        let out = project(&p, &diff, &timeline(&[1000, 2000]));
        assert_eq!(out.hits[0].channels, vec![kick]);
        assert_eq!(
            (out.hits[1].kind, out.hits[1].channels.clone()),
            (HitKind::Fallback, vec![])
        );
        assert!(!out.warnings.contains(&Warning::Unhitsounded { time: 2000 }));
        let mut own = diff.clone();
        own.fallback = crate::FallbackTarget::Channel(soft);
        let out = project(&p, &own, &timeline(&[1000, 2000]));
        assert_eq!(out.hits[1].channels, vec![soft]);
        p.fallback = crate::FallbackTarget::Channel(soft);
        own.fallback = crate::FallbackTarget::DefaultHitnormal;
        let out = project(&p, &own, &timeline(&[1000, 2000]));
        assert!(out.hits[1].channels.is_empty());
        assert_eq!(out.hits[1].kind, HitKind::Fallback);
    }

    #[test]
    fn nearest_prefers_closest_then_earliest() {
        assert_eq!(nearest(&[100, 200, 300], 240), Some((1, 40)));
        assert_eq!(nearest(&[100, 200, 300], 250), Some((1, 50)));
        assert_eq!(nearest(&[100], 500), Some((0, 400)));
        assert_eq!(nearest(&[], 5), None);
    }

    #[test]
    fn zip_events_matches_mapping_tools_grouping() {
        // Channel 1 creates moments at 1000 and 1020. Channel 2's 1010 is within 15 ms
        // of both and joins the first created (1000), as MT's FirstOrDefault does.
        let zipped = zip_events([(1, 1000), (1, 1020), (2, 1010), (2, 1036)], 15);
        assert_eq!(
            zipped,
            vec![(1000, vec![1, 2]), (1020, vec![1]), (1036, vec![2])]
        );
    }

    #[test]
    fn base_view_has_one_circle_per_moment() {
        let (p, kick, _) = project_with_kick_and_fallback();
        let (tl, proj) = base_view(&p, None);
        assert_eq!(
            tl.edges.iter().map(|e| e.time).collect::<Vec<_>>(),
            vec![1000, 1250, 1500]
        );
        assert!(
            proj.hits
                .iter()
                .all(|h| h.channels == vec![kick] && h.kind == HitKind::Matched)
        );
        assert!(tl.edges.iter().all(|e| e.point_set == SampleSet::Auto));
    }

    #[test]
    fn base_view_borrows_a_difficultys_sample_sets() {
        // D-91: soft until a drum greenline at 1245, which the 1250 moment sees 5 ms ahead.
        let (p, _, _) = project_with_kick_and_fallback();
        let diff = DiffTimeline::from_document(&OsuDocument::parse(
            "osu file format v14\n\n[TimingPoints]\n0,500,4,2,0,70,1,0\n1245,-100,4,3,0,70,0,0\n",
        ))
        .unwrap();
        let (tl, _) = base_view(&p, Some(&diff));
        assert_eq!(
            tl.edges.iter().map(|e| e.point_set).collect::<Vec<_>>(),
            vec![SampleSet::Soft, SampleSet::Drum, SampleSet::Drum]
        );
    }

    fn project_with_kick_and_fallback() -> (Project, ChannelId, ChannelId) {
        let mut p = Project::new("t", ".");
        let mut kick = Channel::new(0, "Kick", SampleSet::Drum, Hitsound::Normal);
        for t in [1000, 1250, 1500] {
            kick.add_event(t);
        }
        let kick = p.add_channel(kick);
        let soft = p.add_channel(Channel::new(
            0,
            "Soft normal",
            SampleSet::Soft,
            Hitsound::Normal,
        ));
        p.fallback = crate::FallbackTarget::Channel(soft);
        (p, kick, soft)
    }

    #[test]
    fn base_events_follow_diff_rhythm() {
        let (p, kick, soft) = project_with_kick_and_fallback();
        let diff = DiffProfile::new("hard.osu", "Hard");
        // Diff has objects at 1000 and 2000 only: 1000 matches, 2000 needs fallback,
        // 1250/1500 are orphaned.
        let out = project(&p, &diff, &timeline(&[1002, 2000]));
        assert_eq!(out.hits.len(), 2);
        assert_eq!(out.hits[0].channels, vec![kick]);
        assert_eq!(
            (out.hits[1].kind, out.hits[1].channels.clone()),
            (HitKind::Fallback, vec![soft])
        );
        assert_eq!(
            out.warnings,
            vec![
                Warning::Orphaned {
                    time: 1250,
                    channels: vec![kick]
                },
                Warning::Orphaned {
                    time: 1500,
                    channels: vec![kick]
                },
            ]
        );
    }

    #[test]
    fn tick_policy_render_claims_tick_events() {
        let (p, kick, _) = project_with_kick_and_fallback();
        let mut diff = DiffProfile::new("hard.osu", "Hard");
        diff.tick_policy = TickPolicy::Render;
        let out = project(&p, &diff, &timeline(&[1000, 1500]));
        let tick = out
            .hits
            .iter()
            .find(|h| matches!(h.target, Target::Tick(_)))
            .unwrap();
        assert_eq!((tick.time, tick.channels.clone()), (1250, vec![kick]));
        assert!(out.warnings.is_empty());
    }

    #[test]
    fn empty_slider_end_on_muted_snap_is_muted_not_fallback() {
        let (p, _, _) = project_with_kick_and_fallback();
        let mut diff = DiffProfile::new("hard.osu", "Hard");
        diff.slider_end_mute = Some(SliderEndMute::default());
        let mut tl = timeline(&[1000]);
        // 1-slide slider 1000 -> 1250 (half a beat at 120 bpm): tail on 1/2 -> muted by default.
        tl.edges = vec![
            Edge {
                time: 1000,
                kind: EdgeKind::SliderHead,
                object: 0,
                edge: 0,
                slides: 1,
                object_duration_ms: 250.0,
                point_set: SampleSet::Auto,
                combo_number: 1,
            },
            Edge {
                time: 1250,
                kind: EdgeKind::SliderTail,
                object: 0,
                edge: 1,
                slides: 1,
                object_duration_ms: 250.0,
                point_set: SampleSet::Auto,
                combo_number: 0,
            },
        ];
        let out = project(&p, &diff, &tl);
        // 1250 has a kick event in the base, so it is Matched, not muted.
        assert_eq!(out.hits[1].kind, HitKind::Matched);
        let mut diff2 = diff.clone();
        diff2.overrides.push(crate::Override::MuteChannel {
            channel: 1,
            range: None,
        });
        let out = project(&p, &diff2, &tl);
        assert_eq!(out.hits[1].kind, HitKind::Muted);
    }

    fn doc(slider: &str, tick_rate: u32) -> OsuDocument {
        OsuDocument::parse(&format!(
            "osu file format v14\n\n[Difficulty]\nSliderMultiplier:1\nSliderTickRate:{tick_rate}\n\n[TimingPoints]\n0,500,4,2,0,70,1,0\n\n[HitObjects]\n{slider}\n"
        ))
    }

    /// `count` lines of the slider `rest` describes, 10 ms apart.
    fn many(count: usize, rest: &str) -> String {
        (0..count)
            .map(|i| format!("0,0,{},2,0,L|1:0,{rest}", i * 10))
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn sliders_that_would_fill_memory_are_refused_and_their_file_is_left_alone() {
        for (what, sliders, tick_rate) in [
            // Under 2 KB of text that asked for hundreds of MB.
            ("repeats", many(60, "9000,1"), 1),
            // Few edges, but 200 sliders of 10,000 ticks.
            ("ticks", many(200, "1,1000000"), 1),
            ("ticks over repeats", many(1, "9000,10000"), 1),
        ] {
            let doc = doc(&sliders, tick_rate);
            let text = doc.serialize();
            assert!(DiffTimeline::from_document(&doc).is_err(), "{what}");
            // D-126: refusing a file never changes it.
            assert_eq!(OsuDocument::parse(&text).serialize(), text, "{what}");
        }
        // Objects parsed elsewhere are held to the same limit, even if constructed with
        // an extreme repeat count outside `HitObject::parse`.
        let doc = doc("", 0);
        let one = osu_format::HitObject::parse("0,0,0,2,0,L|1:0,9000,1", 0).unwrap();
        assert!(DiffTimeline::from_parts(&doc, &[], &vec![one.clone(); 60]).is_err());
        let mut extreme = one;
        extreme.slides = u32::MAX;
        assert!(DiffTimeline::from_parts(&doc, &[], &[extreme]).is_err());
    }

    #[test]
    fn a_slider_that_never_ends_is_refused() {
        // Each span is finite, but all of them together are not.
        let doc = OsuDocument::parse(
            "[Difficulty]\nSliderMultiplier:1\nSliderTickRate:0\n\n[TimingPoints]\n0,1e306,4,2,0,70,1,0\n\n[HitObjects]\n0,0,0,2,0,L|1:0,9000,1000\n",
        );
        assert!(DiffTimeline::from_document(&doc).is_err());
    }

    #[test]
    fn a_long_but_playable_difficulty_still_opens() {
        // More than twice the most slides measured in a played map, on 2,000 sliders.
        let tl = DiffTimeline::from_document(&doc(&many(2000, "200,1"), 1)).unwrap();
        assert_eq!(tl.edges.len(), 2000 * 201);
    }

    #[test]
    fn edges_take_the_greenline_set_or_the_general_one() {
        // D-91: soft redline, a drum greenline at 1995 (within the 5 ms lookahead of the
        // 2000 circle) and a 0-set greenline at 3000 that falls back to [General].
        let doc = OsuDocument::parse(
            "osu file format v14

[General]
SampleSet: Normal

[TimingPoints]
3000,-100,4,0,0,70,0,0
0,500,4,2,0,70,1,0
1995,-100,4,3,0,70,0,0

[HitObjects]
0,0,1000,1,0,0:0:0:0:
0,0,2000,1,0,0:0:0:0:
0,0,3500,1,0,0:0:0:0:
",
        );
        let tl = DiffTimeline::from_document(&doc).unwrap();
        assert_eq!(
            tl.edges.iter().map(|e| e.point_set).collect::<Vec<_>>(),
            vec![SampleSet::Soft, SampleSet::Drum, SampleSet::Normal]
        );
    }

    #[test]
    fn slider_ticks_match_stable_spacing() {
        // 100 px/beat, 500 ms/beat; 300 px slider = 1500 ms, ticks at 500 and 1000.
        let tl = DiffTimeline::from_document(&doc("0,0,0,2,0,L|300:0,1,300", 1)).unwrap();
        assert_eq!(
            tl.ticks.iter().map(|t| t.time).collect::<Vec<_>>(),
            vec![500, 1000]
        );
        assert_eq!(tl.edges.last().unwrap().time, 1500);
    }

    #[test]
    fn slider_edge_and_tick_times_truncate_like_stable() {
        // 101.3 px = 506.5 ms: stable ends the slider at 506 (D-171). Tick rate 3 puts
        // ticks at 166.67 and 333.33 ms.
        let tl = DiffTimeline::from_document(&doc("0,0,0,2,0,L|102:0,1,101.3", 3)).unwrap();
        assert_eq!(tl.edges.last().unwrap().time, 506);
        assert_eq!(
            tl.ticks.iter().map(|t| t.time).collect::<Vec<_>>(),
            vec![166, 333]
        );
    }

    #[test]
    fn tick_within_10ms_of_end_is_skipped_and_spans_restart() {
        // 202 px = 1010 ms; tick at 1000 ms is 10 ms from the end -> skipped.
        // Reverse span restarts ticks from the repeat point: 1010 + 500.
        let tl = DiffTimeline::from_document(&doc("0,0,0,2,0,L|202:0,2,202", 1)).unwrap();
        assert_eq!(
            tl.ticks.iter().map(|t| t.time).collect::<Vec<_>>(),
            vec![500, 1510]
        );
    }

    #[test]
    fn combo_numbers_follow_new_combo_and_spinners() {
        // Circle (1), circle (2), slider head (3) + repeat (0) + tail (0), new-combo circle (1),
        // spinner (0), circle after spinner (1).
        let objects = "\
0,0,100,1,0,0:0:0:0:
0,0,200,1,0,0:0:0:0:
0,0,300,2,0,L|100:0,2,100
0,0,1500,5,0,0:0:0:0:
256,192,2000,12,0,2500,0:0:0:0:
0,0,3000,1,0,0:0:0:0:";
        let tl = DiffTimeline::from_document(&doc(objects, 1)).unwrap();
        let nums: Vec<(EdgeKind, u32)> =
            tl.edges.iter().map(|e| (e.kind, e.combo_number)).collect();
        assert_eq!(
            nums,
            vec![
                (EdgeKind::Circle, 1),
                (EdgeKind::Circle, 2),
                (EdgeKind::SliderHead, 3),
                (EdgeKind::SliderRepeat, 0),
                (EdgeKind::SliderTail, 0),
                (EdgeKind::Circle, 1),
                (EdgeKind::SpinnerEnd, 0),
                (EdgeKind::Circle, 1),
            ]
        );
    }

    #[test]
    fn ticks_mirror_on_reverse_when_not_skipped() {
        // 250 px = 1250 ms, tick at 500 and 1000. Reverse span mirrors: 1250 + 250, + 750.
        let tl = DiffTimeline::from_document(&doc("0,0,0,2,0,L|250:0,2,250", 1)).unwrap();
        assert_eq!(
            tl.ticks.iter().map(|t| t.time).collect::<Vec<_>>(),
            vec![500, 1000, 1500, 2000]
        );
    }

    #[test]
    fn point_volume_at_follows_osu_lookahead_and_filters_non_finite_points() {
        // Empty timeline (base layer) returns None.
        assert_eq!(DiffTimeline::default().point_volume_at(1000), None);

        let pt = |time: f64, volume: u32, uninherited: bool| TimingPoint {
            time,
            beat_length: if uninherited { 500.0 } else { -100.0 },
            meter: 4,
            sample_set: SampleSet::Soft,
            sample_index: 0,
            volume,
            uninherited,
            effects: 0,
        };
        let points = vec![
            pt(f64::NAN, 99, false),
            pt(500.0, 0, true), // clamps to 5
            pt(1005.0, 40, false),
            pt(1005.0, 65, false),  // later point at equal time wins
            pt(2006.0, 150, false), // clamps to 100; 6 ms ahead does not govern 2000
        ];
        let tl = DiffTimeline::from_parts(&OsuDocument::parse(""), &points, &[]).unwrap();
        // Before the first timing point: uses the first point (clamped 0 -> 5).
        assert_eq!(tl.point_volume_at(0), Some(5));
        // +5 ms lookahead: 1005 governs 1000, with the later equal-time point winning.
        assert_eq!(tl.point_volume_at(1000), Some(65));
        // +6 ms is outside lookahead: 2000 still sees 65, while 2001 sees 100.
        assert_eq!(tl.point_volume_at(2000), Some(65));
        assert_eq!(tl.point_volume_at(2001), Some(100));
    }
}
