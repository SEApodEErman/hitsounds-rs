// SPDX-License-Identifier: MIT
// Copyright (c) 2026 hitsounds-rs contributors
// https://github.com/SEApodEErman/hitsounds-rs

//! Write and simulate slider tick and body samples (D-05, D-142 to D-144).

use hs_core::packing::{ResolvedPackage, SliderSound};
use hs_core::projection::{DiffTimeline, EdgeKind, Target, Tick};
use hs_core::{DiffProfile, Ms, Override, SliderSample};
use osu_format::timing::{HITSOUND_LOOKAHEAD_MS, active_point, active_point_sorted};
use osu_format::{HitObject, HitObjectKind, Hitsound, SampleSet, TimingPoint, TimingPointChange};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Per-slider body override resolved to a concrete hit-object index (D-05, D-144).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BodyOverride {
    pub sample_set: SampleSet,
    pub whistle: bool,
    pub slide: Option<SliderSample>,
    pub whistle_sample: Option<SliderSample>,
}

impl BodyOverride {
    /// Whether this slider carries an explicit custom `sliderslide` or `sliderwhistle`
    /// sample override (D-144).
    pub fn has_custom_sample(&self) -> bool {
        self.slide.is_some() || (self.whistle && self.whistle_sample.is_some())
    }
}

pub(crate) type Bodies = BTreeMap<usize, BodyOverride>;
/// How far past a slider tick stable looks for its greenline (findings §1).
pub(crate) const TICK_LOOKAHEAD_MS: f64 = 2.0;
const TICK_REVERT_MS: f64 = 5.0;
const MID_SLIDER_TAIL_GUARD_MS: f64 = 2.0;

/// Direct exports are applied to files that may already contain the last export.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct History {
    pub tick_indices: BTreeSet<u32>,
    pub bodies: BTreeMap<String, Vec<BodyEdit>>,
    /// Existing mid-slider greenlines whose `sample_index` was updated to keep a custom
    /// `SliderBody` playing across SV changes (D-144).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub mid_points: BTreeMap<String, Vec<MidPointEdit>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct MidPointEdit {
    time: f64,
    before: u32,
    after: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    before_set: Option<SampleSet>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    after_set: Option<SampleSet>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct BodyFields {
    set: SampleSet,
    addition: SampleSet,
    whistle: bool,
}

impl BodyFields {
    pub fn read(object: &HitObject) -> Self {
        Self {
            set: object.hit_sample.normal_set,
            addition: object.hit_sample.addition_set,
            whistle: object.hitsound.has(Hitsound::Whistle),
        }
    }

    fn write(self, object: &mut HitObject) {
        object.hit_sample.normal_set = self.set;
        object.hit_sample.addition_set = self.addition;
        object.hitsound.set(Hitsound::Whistle, self.whistle);
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct BodyEdit {
    identity: (Ms, i32, i32),
    before: BodyFields,
    after: BodyFields,
}

impl History {
    /// Restore only our previous slider changes, keeping edits made in osu! since then.
    pub fn restore(&self, file: &str, objects: &mut [HitObject], points: &mut [TimingPoint]) {
        if let Some(edits) = self.bodies.get(file) {
            let mut by_object: BTreeMap<_, Vec<_>> = BTreeMap::new();
            for edit in edits {
                by_object.entry(edit.identity).or_default().push(edit);
            }
            for object in objects
                .iter_mut()
                .filter(|o| o.kind == HitObjectKind::Slider)
            {
                if let Some(edits) = by_object.get_mut(&(object.time, object.x, object.y))
                    && let Some(i) = edits
                        .iter()
                        .position(|e| e.after == BodyFields::read(object))
                {
                    edits.remove(i).before.write(object);
                }
            }
        }
        if let Some(edits) = self.mid_points.get(file) {
            let mut remaining = edits.clone();
            for point in points.iter_mut() {
                if let Some(i) = remaining.iter().position(|e| {
                    (e.time - point.time).abs() < 0.01
                        && e.after == point.sample_index
                        && e.after_set.is_none_or(|set| set == point.sample_set)
                }) {
                    let edit = remaining.remove(i);
                    point.sample_index = edit.before;
                    if let Some(before_set) = edit.before_set {
                        point.sample_set = before_set;
                    }
                }
            }
        }
        if self.tick_indices.is_empty() {
            return;
        }
        let mut i = 0;
        let mut previous = None;
        while i < points.len() {
            if !self.tick_indices.contains(&points[i].sample_index) {
                previous = Some(i);
                i += 1;
                continue;
            }
            let next = points[i + 1..]
                .iter()
                .position(|p| !self.tick_indices.contains(&p.sample_index))
                .map_or(points.len(), |offset| i + offset + 1);
            for j in i..next {
                let revert = (next < points.len()
                    && points[next].time <= points[j].time + TICK_REVERT_MS)
                    .then_some(next)
                    .or(previous);
                if let Some(k) = revert {
                    points[j].sample_set = points[k].sample_set;
                    points[j].sample_index = points[k].sample_index;
                    points[j].volume = points[k].volume;
                } else {
                    points[j].sample_index = 0;
                }
            }
            i = next;
        }
    }

    pub fn remember_bodies(&mut self, file: &str, before: &[BodyFields], objects: &[HitObject]) {
        let edits: Vec<_> = objects
            .iter()
            .zip(before)
            .filter_map(|(o, &before)| {
                let after = BodyFields::read(o);
                (o.kind == HitObjectKind::Slider && before != after).then_some(BodyEdit {
                    identity: (o.time, o.x, o.y),
                    before,
                    after,
                })
            })
            .collect();
        if edits.is_empty() {
            self.bodies.remove(file);
        } else {
            self.bodies.insert(file.to_owned(), edits);
        }
    }

    pub fn remember_mid_points(&mut self, file: &str, edits: Vec<MidPointEdit>) {
        if edits.is_empty() {
            self.mid_points.remove(file);
        } else {
            self.mid_points.insert(file.to_owned(), edits);
        }
    }
}

pub(crate) fn bodies(profile: &DiffProfile, timeline: &DiffTimeline) -> Bodies {
    let heads: BTreeMap<_, Vec<_>> = timeline
        .edges
        .iter()
        .filter(|e| e.kind == EdgeKind::SliderHead)
        .fold(BTreeMap::<Ms, Vec<usize>>::new(), |mut starts, edge| {
            starts.entry(edge.time).or_default().push(edge.object);
            starts
        });
    let mut result = Bodies::new();
    for edit in &profile.overrides {
        if let Override::SliderBody {
            slider_time,
            sample_set,
            whistle,
            slide,
            whistle_sample,
        } = edit
        {
            for &object in heads.get(slider_time).into_iter().flatten() {
                result.insert(
                    object,
                    BodyOverride {
                        sample_set: *sample_set,
                        whistle: *whistle,
                        slide: slide.clone(),
                        whistle_sample: whistle_sample.clone(),
                    },
                );
            }
        }
    }
    result
}

pub(crate) fn apply(
    timeline: &DiffTimeline,
    objects: &mut [HitObject],
    points: &mut Vec<TimingPoint>,
    bodies: &Bodies,
    resolved: &[ResolvedPackage],
    indices: &[u32],
    general: SampleSet,
) -> Vec<MidPointEdit> {
    for (&object, body) in bodies {
        let o = &mut objects[object];
        o.hit_sample.normal_set = body.sample_set;
        o.hit_sample.addition_set = SampleSet::Auto;
        o.hitsound.set(Hitsound::Whistle, body.whistle);
    }

    // D-144: propagate an overridden slider's span index (and, when the slider uses
    // SampleSet::Auto, its resolved sample set) onto existing non-tick greenlines
    // strictly inside `(edge_start + 5 ms, next_edge - 2 ms)` so mid-slider SV changes
    // keep the custom slide/whistle playing seamlessly without restarting or falling
    // back to another sample set.
    let mut mid_edits = Vec::new();
    let custom_objects: BTreeSet<usize> = bodies
        .iter()
        .filter(|(_, b)| b.has_custom_sample())
        .map(|(&obj, _)| obj)
        .collect();
    if !custom_objects.is_empty() {
        let mut by_obj: BTreeMap<usize, Vec<(usize, Ms)>> = BTreeMap::new();
        for (edge_idx, edge) in timeline.edges.iter().enumerate() {
            if custom_objects.contains(&edge.object) {
                by_obj
                    .entry(edge.object)
                    .or_default()
                    .push((edge_idx, edge.time));
            }
        }
        let assigned_edge: BTreeMap<usize, u32> = resolved
            .iter()
            .zip(indices)
            .filter_map(|(r, &idx)| match r.target {
                Target::Edge(i) => Some((i, idx)),
                Target::Tick(_) => None,
            })
            .collect();
        let edges_sorted = timeline.edges.windows(2).all(|w| w[0].time <= w[1].time);
        let no_other_edge_near = |t: f64, end_ms: Ms| -> bool {
            let interferes = |e: &hs_core::projection::Edge| {
                e.time != end_ms
                    && t >= f64::from(e.time) - MID_SLIDER_TAIL_GUARD_MS
                    && t <= f64::from(e.time) + HITSOUND_LOOKAHEAD_MS
            };
            if edges_sorted {
                let lo = timeline
                    .edges
                    .partition_point(|e| f64::from(e.time) < t - HITSOUND_LOOKAHEAD_MS);
                timeline.edges[lo..]
                    .iter()
                    .take_while(|e| f64::from(e.time) <= t + MID_SLIDER_TAIL_GUARD_MS)
                    .all(|e| !interferes(e))
            } else {
                timeline.edges.iter().all(|e| !interferes(e))
            }
        };
        for (object, mut edges) in by_obj {
            let propagate_set = bodies
                .get(&object)
                .is_some_and(|b| b.sample_set == SampleSet::Auto);
            edges.sort_by_key(|&(_, t)| t);
            for window in edges.windows(2) {
                let (start_edge, start_ms) = window[0];
                let (_, end_ms) = window[1];
                let pts_sorted = points.windows(2).all(|w| w[0].time <= w[1].time);
                let start_point = if pts_sorted {
                    active_point_sorted(points, f64::from(start_ms) + HITSOUND_LOOKAHEAD_MS)
                } else {
                    active_point(points, f64::from(start_ms) + HITSOUND_LOOKAHEAD_MS)
                };
                let span_index = assigned_edge
                    .get(&start_edge)
                    .copied()
                    .unwrap_or_else(|| start_point.map_or(0, |p| p.sample_index));
                if span_index == 0 {
                    continue;
                }
                let span_set = set_at(SampleSet::Auto, start_point, general);
                let lo = f64::from(start_ms) + HITSOUND_LOOKAHEAD_MS;
                let hi = f64::from(end_ms) - MID_SLIDER_TAIL_GUARD_MS;
                if hi <= lo {
                    continue;
                }
                let mut changed_index = false;
                let mut changed_set = false;
                let last_before = if pts_sorted {
                    active_point_sorted(points, f64::from(end_ms) + HITSOUND_LOOKAHEAD_MS).cloned()
                } else {
                    active_point(points, f64::from(end_ms) + HITSOUND_LOOKAHEAD_MS).cloned()
                };
                let end_lo = f64::from(end_ms) - MID_SLIDER_TAIL_GUARD_MS;
                let end_hi = f64::from(end_ms) + HITSOUND_LOOKAHEAD_MS;
                let end_has_own_point = if pts_sorted {
                    let e_lo = points.partition_point(|p| p.time < end_lo);
                    points[e_lo..]
                        .iter()
                        .take_while(|p| p.time <= end_hi)
                        .any(|p| p.time >= end_lo && p.time <= end_hi)
                } else {
                    points.iter().any(|p| p.time >= end_lo && p.time <= end_hi)
                };
                let slice = if pts_sorted {
                    let p_lo = points.partition_point(|p| p.time <= lo);
                    let p_hi = points.partition_point(|p| p.time < hi);
                    &mut points[p_lo..p_hi]
                } else {
                    points.as_mut_slice()
                };
                // Propagate onto both greenlines and mid-slider BPM redlines (editing only
                // sample_index / sample_set per D-19; BPM, meter, SV and kiai are untouched).
                for point in slice
                    .iter_mut()
                    .filter(|p| p.time > lo && p.time < hi && no_other_edge_near(p.time, end_ms))
                {
                    let index_diff = point.sample_index != span_index;
                    let set_diff =
                        propagate_set && set_at(SampleSet::Auto, Some(point), general) != span_set;
                    if index_diff || set_diff {
                        mid_edits.push(MidPointEdit {
                            time: point.time,
                            before: point.sample_index,
                            after: span_index,
                            before_set: set_diff.then_some(point.sample_set),
                            after_set: set_diff.then_some(span_set),
                        });
                        if index_diff {
                            point.sample_index = span_index;
                            changed_index = true;
                        }
                        if set_diff {
                            point.sample_set = span_set;
                            changed_set = true;
                        }
                    }
                }
                if (changed_index || changed_set)
                    && !end_has_own_point
                    && let Some(prev) = last_before
                {
                    let need_index = changed_index && prev.sample_index != span_index;
                    let need_set =
                        changed_set && set_at(SampleSet::Auto, Some(&prev), general) != span_set;
                    if need_index || need_set {
                        let mut revert = TimingPointChange::hitsound(TimingPoint {
                            time: f64::from(end_ms),
                            sample_set: prev.sample_set,
                            sample_index: prev.sample_index,
                            volume: prev.volume,
                            ..prev
                        });
                        revert.sample_set = need_set;
                        revert.index = need_index;
                        revert.volume = false;
                        revert.fuzziness = 0.0;
                        TimingPointChange::apply_all(points, &[revert], false);
                    }
                }
            }
        }
    }

    if !resolved.iter().any(|r| matches!(r.target, Target::Tick(_))) {
        return mid_edits;
    }
    let baseline = points.clone();
    for (tick, hit, index) in assigned_ticks(timeline, resolved, indices) {
        if !bodies.contains_key(&tick.object) {
            objects[tick.object].hit_sample.normal_set = SampleSet::Auto;
        }
        let start = f64::from(tick.time);
        let revert = start + TICK_REVERT_MS;
        // Use the pre-tick state for the revert, including any mapper timing point
        // in this window. Only sample fields change; SV, BPM, kiai and meter survive.
        let Some(restore) = active_point(&baseline, revert) else {
            continue;
        };
        let write = |point: &TimingPoint, time, set, index, volume| {
            let mut change = TimingPointChange::hitsound(TimingPoint {
                time,
                sample_set: set,
                sample_index: index,
                volume,
                ..point.clone()
            });
            change.fuzziness = 0.0;
            change
        };
        let enter = write(restore, start, hit.normal_set, index, hit.volume);
        let exit = write(
            restore,
            revert,
            restore.sample_set,
            restore.sample_index,
            restore.volume,
        );
        TimingPointChange::apply_all(points, &[enter], false);
        for point in points
            .iter_mut()
            .filter(|p| p.time > start && p.time < revert)
        {
            point.sample_set = hit.normal_set;
            point.sample_index = index;
            point.volume = hit.volume;
        }
        TimingPointChange::apply_all(points, &[exit], false);
    }
    mid_edits
}

pub(crate) fn assigned_ticks<'a>(
    timeline: &'a DiffTimeline,
    resolved: &'a [ResolvedPackage],
    indices: &'a [u32],
) -> impl Iterator<Item = (Tick, &'a ResolvedPackage, u32)> {
    resolved
        .iter()
        .zip(indices)
        .filter_map(|(hit, &index)| match hit.target {
            Target::Tick(i) => Some((timeline.ticks[i], hit, index)),
            Target::Edge(_) => None,
        })
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SliderPlaying {
    pub set: SampleSet,
    pub sound: SliderSound,
    pub index: u32,
    pub volume: u32,
}

impl SliderPlaying {
    pub fn gain(self) -> f32 {
        self.volume.clamp(8, 100) as f32 / 100.0
    }

    pub fn stem(self) -> Option<String> {
        self.sound.stem(self.set, self.index)
    }
}

fn set_at(own: SampleSet, point: Option<&TimingPoint>, general: SampleSet) -> SampleSet {
    if own != SampleSet::Auto {
        own
    } else {
        point
            .map(|p| p.sample_set)
            .filter(|s| *s != SampleSet::Auto)
            .unwrap_or(general)
    }
}

pub(crate) fn tick_at(
    tick: Tick,
    objects: &[HitObject],
    points: &[TimingPoint],
    general: SampleSet,
) -> SliderPlaying {
    let point = active_point(points, f64::from(tick.time) + TICK_LOOKAHEAD_MS);
    SliderPlaying {
        set: set_at(objects[tick.object].hit_sample.normal_set, point, general),
        sound: SliderSound::Tick,
        index: point.map_or(0, |p| p.sample_index),
        volume: point.map_or(100, |p| p.volume),
    }
}

pub(crate) fn tick_at_sorted(
    tick: Tick,
    objects: &[HitObject],
    points: &[TimingPoint],
    general: SampleSet,
) -> SliderPlaying {
    let point = active_point_sorted(points, f64::from(tick.time) + TICK_LOOKAHEAD_MS);
    SliderPlaying {
        set: set_at(objects[tick.object].hit_sample.normal_set, point, general),
        sound: SliderSound::Tick,
        index: point.map_or(0, |p| p.sample_index),
        volume: point.map_or(100, |p| p.volume),
    }
}

/// While a slider plays, its slide and whistle follow the live control point, keeping
/// the owning slider's hit-object index for verification and playback inspection (D-144, D-148).
pub(crate) fn slides_with_object(
    timeline: &DiffTimeline,
    objects: &[HitObject],
    points: &[TimingPoint],
    general: SampleSet,
) -> Vec<(usize, Ms, Ms, SliderPlaying)> {
    let sorted;
    let points = if points.windows(2).all(|w| w[0].time <= w[1].time) {
        points
    } else {
        sorted = {
            let mut v = points.to_vec();
            v.sort_by(|a, b| a.time.total_cmp(&b.time));
            v
        };
        &sorted
    };
    let ends: BTreeMap<_, _> = timeline
        .edges
        .iter()
        .filter(|e| e.kind == EdgeKind::SliderTail)
        .map(|e| (e.object, e.time))
        .collect();
    let mut spans: Vec<(usize, Ms, Ms, SliderPlaying)> = Vec::new();
    for edge in timeline
        .edges
        .iter()
        .filter(|e| e.kind == EdgeKind::SliderHead)
    {
        let Some(&end) = ends.get(&edge.object).filter(|&&end| end > edge.time) else {
            continue;
        };
        let object = &objects[edge.object];
        let mut start = edge.time;
        let start_point = active_point_sorted(points, f64::from(start) + HITSOUND_LOOKAHEAD_MS);
        let after = points.partition_point(|p| p.time <= f64::from(start) + HITSOUND_LOOKAHEAD_MS);
        let mut point = start_point;
        let mut segments: Vec<(Ms, Ms, SliderPlaying)> = Vec::new();
        for next in points[after..].iter().map(Some).chain([None]) {
            let stop = next.map_or(end, |p| {
                ((p.time - HITSOUND_LOOKAHEAD_MS).ceil() as Ms).min(end)
            });
            if stop > start {
                let set = set_at(object.hit_sample.normal_set, point, general);
                let index = point.map_or(0, |p| p.sample_index);
                let volume = point.map_or(100, |p| p.volume);
                segments.push((
                    start,
                    stop,
                    SliderPlaying {
                        set,
                        sound: SliderSound::Slide,
                        index,
                        volume,
                    },
                ));
                if object.hitsound.has(Hitsound::Whistle) {
                    let set = if object.hit_sample.addition_set == SampleSet::Auto {
                        set
                    } else {
                        object.hit_sample.addition_set
                    };
                    segments.push((
                        start,
                        stop,
                        SliderPlaying {
                            set,
                            sound: SliderSound::Whistle,
                            index,
                            volume,
                        },
                    ));
                }
            }
            start = stop;
            point = next;
            if stop == end {
                break;
            }
        }
        segments.sort_by_key(|(_, _, p)| u8::from(p.sound == SliderSound::Whistle));
        let first = spans.len();
        for (start, stop, sound) in segments {
            let has_previous = spans.len() > first;
            if let Some(last) = spans.last_mut().filter(|last| {
                has_previous && last.0 == edge.object && last.2 == start && last.3 == sound
            }) {
                last.2 = stop;
            } else {
                spans.push((edge.object, start, stop, sound));
            }
        }
    }
    spans
}
