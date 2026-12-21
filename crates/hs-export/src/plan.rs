//! From a project and one difficulty to the hits that get written, and to what they
//! sound like. Export and preview both go through here.

use crate::apply::{WrittenHit, apply_hits_with_default};
use crate::simulate::edge_sounds;
use crate::slider::{self, Bodies, SliderPlaying};
use hs_core::packing::{
    self, CustomIndex, PackingError, ResolvedPackage, SliderSound, Source, SourceMix,
};
use hs_core::project::{DefaultHitnormal, ExportSettings};
use hs_core::projection::{self, DiffTimeline, EdgeKind, HitKind, Projection, Target};
use hs_core::resolve::Playing;
use hs_core::{ChannelId, DiffProfile, Ms, Project, SliderSample};
use osu_format::sample::sample_file_stem;
use osu_format::{HitObject, Hitsound, SampleSet, TimingPoint};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// One difficulty projected and packed, before indices are assigned.
#[derive(Debug, Clone)]
pub struct DiffPlan {
    pub timeline: DiffTimeline,
    pub projection: Projection,
    /// One per sounding edge or custom tick, in time order.
    pub resolved: Vec<ResolvedPackage>,
    pub(crate) bodies: Bodies,
    /// Empty slider edges promoted solely to carry an explicit per-slider custom
    /// `SliderBody` sample; they keep the active greenline volume (D-144).
    pub(crate) body_only_edges: BTreeSet<usize>,
    /// `(set, sound)` pairs carrying at least one per-slider custom `SliderBody` sample
    /// in this difficulty, used for cross-slider anti-leakage (D-144).
    pub(crate) overridden_body_slots: BTreeSet<(SampleSet, SliderSound)>,
}

impl DiffPlan {
    /// Projects the base layer onto `timeline` with `profile`'s overrides.
    pub fn for_diff(project: &Project, profile: &DiffProfile, timeline: DiffTimeline) -> Self {
        let projection = projection::project(project, profile, &timeline);
        let bodies = slider::bodies(profile, &timeline);
        Self::from_projection(project, Some(profile), timeline, projection, bodies)
    }

    /// The base layer as a virtual difficulty (one circle per moment), with the sample
    /// sets of `sets` when given (D-91).
    pub fn for_base(project: &Project, sets: Option<&DiffTimeline>) -> Self {
        let (timeline, projection) = projection::base_view(project, sets);
        Self::from_projection(project, None, timeline, projection, Bodies::new())
    }

    fn from_projection(
        project: &Project,
        profile: Option<&DiffProfile>,
        timeline: DiffTimeline,
        projection: Projection,
        bodies: Bodies,
    ) -> Self {
        // The volume envelope scales each hit's greenline, never the mix (D-44).
        let envelope = project.volume_for(profile);
        let mut resolved: Vec<ResolvedPackage> = packing::packages_for(project, &projection)
            .iter()
            .map(|p| match p.target {
                Target::Edge(i) => packing::resolve(
                    p,
                    &project.export.default_hitnormal,
                    timeline.edges[i].point_set,
                ),
                Target::Tick(i) => {
                    let set = bodies
                        .get(&timeline.ticks[i].object)
                        .map_or(SampleSet::Auto, |b| b.sample_set);
                    packing::resolve_tick(p, set)
                }
            })
            .map(|mut r| {
                // Read where stable reads the hit's greenline: edges at +5 ms, ticks at
                // +2 ms, so a point just after an object still sets it (D-171).
                r.volume = match r.target {
                    Target::Edge(_) => envelope.scale_hit(r.volume, r.time),
                    Target::Tick(_) => {
                        envelope.scale(r.volume, f64::from(r.time) + slider::TICK_LOOKAHEAD_MS)
                    }
                };
                r
            })
            .collect();

        // D-144: attach per-slider custom `SliderBody` samples directly to the slider's
        // head and repeat edges. Empty edges with an explicit custom body sample get a
        // skin-hitnormal + custom-body package preserving active greenline volume.
        let mut body_only_edges = BTreeSet::new();
        let mut overridden_body_slots = BTreeSet::new();
        if !bodies.is_empty() {
            let mut by_edge: BTreeMap<usize, usize> = resolved
                .iter()
                .enumerate()
                .filter_map(|(idx, r)| match r.target {
                    Target::Edge(e) => Some((e, idx)),
                    Target::Tick(_) => None,
                })
                .collect();
            for (edge_idx, edge) in timeline.edges.iter().enumerate() {
                if !matches!(edge.kind, EdgeKind::SliderHead | EdgeKind::SliderRepeat) {
                    continue;
                }
                let Some(body) = bodies.get(&edge.object).filter(|b| b.has_custom_sample()) else {
                    continue;
                };
                let body_set = effective_body_set(body.sample_set, edge.point_set);
                let mut body_slots: Vec<(String, BTreeSet<SourceMix>)> = Vec::new();
                if let Some(slide) = &body.slide
                    && let Some(stem) = SliderSound::Slide.stem(body_set, 1)
                {
                    overridden_body_slots.insert((body_set, SliderSound::Slide));
                    body_slots.push((
                        stem,
                        BTreeSet::from([slide.to_source_mix(body_set, SliderSound::Slide)]),
                    ));
                }
                if body.whistle
                    && let Some(whistle) = &body.whistle_sample
                    && let Some(stem) = SliderSound::Whistle.stem(body_set, 1)
                {
                    overridden_body_slots.insert((body_set, SliderSound::Whistle));
                    body_slots.push((
                        stem,
                        BTreeSet::from([whistle.to_source_mix(body_set, SliderSound::Whistle)]),
                    ));
                }
                if body_slots.is_empty() {
                    continue;
                }
                if let Some(&pkg_idx) = by_edge.get(&edge_idx) {
                    for (stem, mixes) in body_slots {
                        resolved[pkg_idx].requirement.slots.insert(stem, mixes);
                    }
                } else {
                    let normal_set = effective_body_set(SampleSet::Auto, edge.point_set);
                    let mut requirement = CustomIndex::default();
                    if let Some(stem) = sample_file_stem(normal_set, Hitsound::Normal, 1) {
                        requirement.slots.insert(
                            stem,
                            single(Source::Skin {
                                set: normal_set,
                                sound: Hitsound::Normal,
                            }),
                        );
                    }
                    for (stem, mixes) in body_slots {
                        requirement.slots.insert(stem, mixes);
                    }
                    let pkg_idx = resolved.len();
                    resolved.push(ResolvedPackage {
                        time: edge.time,
                        target: Target::Edge(edge_idx),
                        normal_set,
                        addition_set: normal_set,
                        whistle: false,
                        finish: false,
                        clap: false,
                        volume: 100,
                        requirement,
                    });
                    by_edge.insert(edge_idx, pkg_idx);
                    body_only_edges.insert(edge_idx);
                }
            }
            // Also attach custom body slots to any custom slider tick on an overridden
            // slider so its 5 ms tick greenline keeps the slider body seamless (D-144).
            for r in &mut resolved {
                let Target::Tick(tick_idx) = r.target else {
                    continue;
                };
                let obj = timeline.ticks[tick_idx].object;
                let Some(body) = bodies.get(&obj).filter(|b| b.has_custom_sample()) else {
                    continue;
                };
                let body_set = effective_body_set(body.sample_set, r.normal_set);
                if let Some(slide) = &body.slide
                    && let Some(stem) = SliderSound::Slide.stem(body_set, 1)
                {
                    overridden_body_slots.insert((body_set, SliderSound::Slide));
                    r.requirement.slots.insert(
                        stem,
                        BTreeSet::from([slide.to_source_mix(body_set, SliderSound::Slide)]),
                    );
                }
                if body.whistle
                    && let Some(whistle) = &body.whistle_sample
                    && let Some(stem) = SliderSound::Whistle.stem(body_set, 1)
                {
                    overridden_body_slots.insert((body_set, SliderSound::Whistle));
                    r.requirement.slots.insert(
                        stem,
                        BTreeSet::from([whistle.to_source_mix(body_set, SliderSound::Whistle)]),
                    );
                }
            }
            resolved.sort_by_key(|r| (r.time, matches!(r.target, Target::Tick(_))));
        }

        Self {
            timeline,
            projection,
            resolved,
            bodies,
            body_only_edges,
            overridden_body_slots,
        }
    }

    /// Edges the slider-end mute silenced. A muted end rides whatever index is active
    /// but never asks for a default-filled hitnormal of its own (D-202).
    pub(crate) fn muted_edges(&self) -> HashSet<usize> {
        self.projection
            .hits
            .iter()
            .filter(|h| h.kind == HitKind::Muted)
            .filter_map(|h| match h.target {
                Target::Edge(edge) => Some(edge),
                Target::Tick(_) => None,
            })
            .collect()
    }

    /// The hits to write once `indices` (one per resolved package, from
    /// [`packing::assign`]) are known.
    pub fn written_hits(&self, profile: Option<&DiffProfile>, indices: &[u32]) -> Vec<WrittenHit> {
        let mut out: Vec<WrittenHit> = self
            .resolved
            .iter()
            .zip(indices)
            .filter_map(|(r, &index)| match r.target {
                Target::Edge(edge) => Some(WrittenHit {
                    edge,
                    normal_set: r.normal_set,
                    addition_set: r.addition_set,
                    whistle: r.whistle,
                    finish: r.finish,
                    clap: r.clap,
                    index: Some(index),
                    volume: (!self.body_only_edges.contains(&edge)).then_some(r.volume),
                    reset: false,
                }),
                Target::Tick(_) => None,
            })
            .collect();
        let mute = profile.and_then(|p| p.slider_end_mute.as_ref());
        for hit in &self.projection.hits {
            let Target::Edge(edge) = hit.target else {
                continue;
            };
            if self.body_only_edges.contains(&edge) {
                continue;
            }
            match (hit.kind, mute) {
                (HitKind::Muted, Some(m)) => out.push(WrittenHit::muted(edge, m)),
                (HitKind::Empty, _) => out.push(WrittenHit::reset(edge)),
                _ => {}
            }
        }
        out.sort_by_key(|h| self.timeline.edges[h.edge].time);
        out
    }
}

fn effective_body_set(body_set: SampleSet, point_set: SampleSet) -> SampleSet {
    if body_set != SampleSet::Auto {
        body_set
    } else if point_set != SampleSet::Auto {
        point_set
    } else {
        SampleSet::Soft
    }
}

/// D-144 anti-leakage: whenever any difficulty in the export uses a per-slider custom
/// `SliderBody` sample for `(set, sound)`, every non-overridden `SliderHead` /
/// `SliderRepeat` playing under `(set, sound)` records its expected default slot in its
/// requirement so `packing::optimize` cannot merge a custom-slide index onto a normal
/// slider. Circles and spinner ends still share indices freely.
pub(crate) fn apply_body_anti_leakage<'a>(
    project: &Project,
    plans: impl IntoIterator<Item = &'a mut DiffPlan>,
) {
    let mut plans: Vec<&mut DiffPlan> = plans.into_iter().collect();
    let mut custom_slots: BTreeSet<(SampleSet, SliderSound)> = plans
        .iter()
        .flat_map(|p| p.overridden_body_slots.iter().copied())
        .collect();
    // Also protect against stale slider-body slots carried in the saved `project.schema`
    // after a mapper clears a per-slider override, so normal sliders never match an old
    // custom-slide index on re-export (D-144).
    for entry in &project.schema {
        for (slot, mixes) in &entry.slots {
            if mixes.is_empty() || !CustomIndex::needs_file(slot, mixes) {
                continue;
            }
            for set in [SampleSet::Normal, SampleSet::Soft, SampleSet::Drum] {
                for sound in [SliderSound::Slide, SliderSound::Whistle] {
                    if sound.stem(set, 1).as_deref() == Some(slot.as_str()) {
                        custom_slots.insert((set, sound));
                    }
                }
            }
        }
    }
    if custom_slots.is_empty() {
        return;
    }
    for plan in &mut plans {
        for r in &mut plan.resolved {
            let set = match r.target {
                Target::Edge(edge_idx) => {
                    let edge = plan.timeline.edges[edge_idx];
                    if !matches!(edge.kind, EdgeKind::SliderHead | EdgeKind::SliderRepeat) {
                        continue;
                    }
                    let body_set = plan
                        .bodies
                        .get(&edge.object)
                        .map_or(SampleSet::Auto, |b| b.sample_set);
                    effective_body_set(body_set, edge.point_set)
                }
                Target::Tick(tick_idx) => {
                    let obj = plan.timeline.ticks[tick_idx].object;
                    let body_set = plan
                        .bodies
                        .get(&obj)
                        .map_or(SampleSet::Auto, |b| b.sample_set);
                    effective_body_set(body_set, r.normal_set)
                }
            };
            for sound in [SliderSound::Slide, SliderSound::Whistle] {
                if !custom_slots.contains(&(set, sound)) {
                    continue;
                }
                let Some(stem) = sound.stem(set, 1) else {
                    continue;
                };
                if r.requirement.slots.contains_key(&stem) {
                    continue;
                }
                let default_sample = project.export.slider_samples.resolve(sound, set);
                r.requirement.slots.insert(
                    stem,
                    BTreeSet::from([default_sample.to_source_mix(set, sound)]),
                );
            }
        }
    }
}

/// How many custom indices the enabled difficulties of `project` would need, packed as
/// a first export would pack them, with the base hitsound difficulty when the export
/// writes one (D-95). The MIDI import summary and the volume curve's cost show it
/// (design.md §12.8, D-179); it reads nothing from disk and renders nothing.
pub fn custom_index_count<'a>(
    project: &Project,
    diffs: impl IntoIterator<Item = (&'a DiffProfile, &'a DiffTimeline)>,
) -> usize {
    let diffs: Vec<(&DiffProfile, &DiffTimeline)> = diffs.into_iter().collect();
    let mut plans: Vec<DiffPlan> = diffs
        .iter()
        .filter(|(profile, _)| profile.enabled)
        .map(|(profile, timeline)| DiffPlan::for_diff(project, profile, (*timeline).clone()))
        .collect();
    if project.export.base_hitsound_diff {
        // The export's template is the first difficulty by file name, enabled or not;
        // its sample sets go with the base layer's moments (D-91).
        let template = diffs
            .iter()
            .min_by(|a, b| a.0.file.cmp(&b.0.file))
            .map(|(_, timeline)| *timeline);
        plans.push(DiffPlan::for_base(project, template));
    }
    apply_body_anti_leakage(project, &mut plans);
    build_schema(&plans, &[], &project.export, &BTreeSet::new()).len()
}

/// Use one mapset-wide pool for edges and a separate range for generated ticks.
pub(crate) fn build_schema<'a>(
    plans: impl IntoIterator<Item = &'a DiffPlan>,
    previous: &[CustomIndex],
    settings: &ExportSettings,
    reserved: &BTreeSet<u32>,
) -> Vec<CustomIndex> {
    let (ticks, edges): (Vec<_>, Vec<_>) = plans
        .into_iter()
        .flat_map(|p| &p.resolved)
        .partition(|r| matches!(r.target, Target::Tick(_)));
    let (prev_ticks, prev_edges): (Vec<_>, Vec<_>) = previous
        .iter()
        .cloned()
        .partition(|c| c.slots.keys().any(|slot| slot.ends_with("-slidertick")));
    let old = |entries: &[CustomIndex]| {
        entries
            .iter()
            .filter(|c| settings.allow_growth || c.index.is_none_or(|i| !reserved.contains(&i)))
            .cloned()
            .collect::<Vec<_>>()
    };
    let prev_edges = old(&prev_edges);
    let prev_ticks = old(&prev_ticks);
    let mut reserved_edges = reserved.clone();
    reserved_edges.extend(prev_ticks.iter().filter_map(|c| c.index));
    let mut schema = packing::build_schema(
        &edges
            .into_iter()
            .map(|r| r.requirement.clone())
            .collect::<Vec<_>>(),
        (!previous.is_empty()).then_some(&prev_edges),
        settings.allow_growth,
        settings.first_custom_index,
        &reserved_edges,
    );
    let mut reserved_ticks = reserved.clone();
    reserved_ticks.extend(schema.iter().filter_map(|c| c.index));
    schema.extend(packing::build_schema(
        &ticks
            .into_iter()
            .map(|r| r.requirement.clone())
            .collect::<Vec<_>>(),
        (!previous.is_empty()).then_some(&prev_ticks),
        settings.allow_growth,
        settings.body_sample_first_index,
        &reserved_ticks,
    ));
    schema
}

/// The source a custom default hitnormal fills empty hitnormal slots with (D-202):
/// only a custom file, as a skin default needs no file and silence is never spread.
pub(crate) fn default_fill_source(default: &DefaultHitnormal) -> Option<Source> {
    default.file().map(|path| Source::File {
        path: path.to_path_buf(),
        fx: None,
    })
}

/// The hitnormal sets a custom default hitnormal fills (D-202): its own set, or every
/// set when it follows the difficulty. `exhaustive` asks for its own set only, as the
/// hitsound-only and base hitsound difficulty exports write every filled slot.
pub(crate) fn default_fill_sets(default: &DefaultHitnormal, exhaustive: bool) -> Vec<SampleSet> {
    match default.sample_set {
        SampleSet::Auto if exhaustive => Vec::new(),
        SampleSet::Auto => vec![SampleSet::Normal, SampleSet::Soft, SampleSet::Drum],
        set => vec![set],
    }
}

/// Fills the empty hitnormal slots of `sets` on the schema's indices (all, or those in
/// `only`) with the custom default hitnormal (D-202). An object riding such an index
/// without a hitnormal of its own, such as a reset edge (D-81), then plays the
/// project's default rather than the skin's. Direct export writes a filled slot's file
/// only where a non-muted object plays it: a muted end never makes a filled file exist,
/// and plays one only when another hit already needs it. The returned stems are what the
/// hitsound-only and base exports write for full coverage.
pub(crate) fn fill_default_hitnormals(
    schema: &mut [CustomIndex],
    default: &DefaultHitnormal,
    sets: &[SampleSet],
    only: Option<&BTreeSet<u32>>,
) -> Vec<(String, BTreeSet<SourceMix>)> {
    let Some(source) = default_fill_source(default) else {
        return Vec::new();
    };
    let mix = single(source);
    let mut filled = Vec::new();
    for entry in schema.iter_mut() {
        let Some(index) = entry.index else {
            continue;
        };
        if only.is_some_and(|only| !only.contains(&index)) {
            continue;
        }
        // Slider tick indices play no hitnormal.
        if entry.slots.keys().any(|k| k.ends_with("-slidertick")) {
            continue;
        }
        for &set in sets {
            let (Some(slot), Some(stem)) = (
                sample_file_stem(set, Hitsound::Normal, 1),
                sample_file_stem(set, Hitsound::Normal, index),
            ) else {
                continue;
            };
            let mixes = entry.slots.entry(slot).or_default();
            if mixes.is_empty() {
                *mixes = mix.clone();
            }
            if *mixes == mix {
                filled.push((stem, mix.clone()));
            }
        }
    }
    filled
}

/// The content of the sample osu! would load for `playing`: the schema's mix if the
/// export writes a file for that slot, else the skin's own sound.
pub fn sound_content(playing: &Playing, schema: &[CustomIndex]) -> BTreeSet<SourceMix> {
    sound_content_lookup(playing, |idx| schema.iter().find(|c| c.index == Some(idx)))
}

fn sound_content_lookup<'a>(
    playing: &Playing,
    find_index: impl FnOnce(u32) -> Option<&'a CustomIndex>,
) -> BTreeSet<SourceMix> {
    let skin = || {
        BTreeSet::from([SourceMix {
            source: Source::Skin {
                set: playing.set,
                sound: playing.sound,
            },
            gain_pct: 100,
        }])
    };
    let Some(slot) = sample_file_stem(playing.set, playing.sound, 1) else {
        return BTreeSet::new();
    };
    if playing.index == 0 {
        return skin();
    }
    find_index(playing.index)
        .and_then(|c| c.slots.get(&slot))
        .filter(|mixes| !mixes.is_empty() && CustomIndex::needs_file(&slot, mixes))
        .cloned()
        .unwrap_or_else(skin)
}

/// One sound of a previewed hit: what to render, and the gain stable plays it at.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewSound {
    pub content: BTreeSet<SourceMix>,
    pub gain: f32,
    /// A generated file receives the same optional RC fixes in preview and export.
    pub generated: bool,
    /// Body sounds loop until this song time; edges and ticks play once.
    pub end_ms: Option<Ms>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewHit {
    pub time: Ms,
    pub sounds: Vec<PreviewSound>,
}

/// A difficulty to preview: its profile and its parsed objects and timing.
pub struct PreviewDiff<'a> {
    pub profile: &'a DiffProfile,
    pub timeline: &'a DiffTimeline,
    pub objects: &'a [HitObject],
    pub points: &'a [TimingPoint],
    pub general_set: SampleSet,
}

/// Where a resolved slider body sound came from in preview / export (D-148).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliderSampleOrigin {
    Override,
    ProjectDefault,
    Mapset,
}

/// The resolved sound a slider body plays for `sliderslide` or `sliderwhistle` (D-148).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedSliderSample {
    Skin,
    Silent {
        from: SliderSampleOrigin,
    },
    File {
        path: PathBuf,
        volume_pct: u8,
        from: SliderSampleOrigin,
    },
}

/// What a single slider's body actually plays right now in a difficulty (D-148).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SliderBodyPlay {
    pub slider_time: Ms,
    pub set: SampleSet,
    pub whistle: bool,
    pub slide: ResolvedSliderSample,
    pub whistle_sample: Option<ResolvedSliderSample>,
}

/// What the monitored project sounds like: the base layer (`diff: None`) or one
/// difficulty. The hits are written into a scratch copy of the difficulty and read
/// back with stable's rules, exactly as export does, so the preview is the export
/// (D-26). Channels muted or not soloed are left out, which export never does (D-14a).
pub fn preview(
    project: &Project,
    diff: Option<&PreviewDiff<'_>>,
) -> Result<Vec<PreviewHit>, PackingError> {
    preview_with_mapset(project, diff, None, None).map(|(hits, _)| hits)
}

/// [`preview`] with the mapset's own samples. `base_sets` is the difficulty whose
/// greenline sample sets the base layer borrows (D-91); it is ignored for a difficulty.
pub fn preview_in_project(
    project: &Project,
    diff: Option<&PreviewDiff<'_>>,
    base_sets: Option<&DiffTimeline>,
    project_dir: &Path,
) -> Result<Vec<PreviewHit>, PackingError> {
    preview_with_mapset(project, diff, base_sets, Some(project_dir)).map(|(hits, _)| hits)
}

/// [`preview_in_project`] plus the resolved body playback of every slider in `diff`,
/// keyed by slider head time (D-148).
pub fn preview_in_project_with_sliders(
    project: &Project,
    diff: Option<&PreviewDiff<'_>>,
    base_sets: Option<&DiffTimeline>,
    project_dir: &Path,
) -> Result<(Vec<PreviewHit>, BTreeMap<Ms, SliderBodyPlay>), PackingError> {
    preview_with_mapset(project, diff, base_sets, Some(project_dir))
}

fn preview_with_mapset(
    project: &Project,
    diff: Option<&PreviewDiff<'_>>,
    base_sets: Option<&DiffTimeline>,
    project_dir: Option<&Path>,
) -> Result<(Vec<PreviewHit>, BTreeMap<Ms, SliderBodyPlay>), PackingError> {
    let (timeline, mut projection, bodies) = match diff {
        Some(d) => (
            d.timeline.clone(),
            projection::project(project, d.profile, d.timeline),
            slider::bodies(d.profile, d.timeline),
        ),
        None => {
            let (timeline, projection) = projection::base_view(project, base_sets);
            (timeline, projection, Bodies::new())
        }
    };

    // Monitoring: drop inaudible channels, and whole hits that become empty, BEFORE
    // resolving packages so `DiffPlan::from_projection` runs only once (D-14a).
    let any_solo = project.channels.iter().any(|c| c.solo);
    let all_audible = !any_solo && project.channels.iter().all(|c| !c.muted);
    let mut silenced = HashSet::new();
    if !all_audible {
        let audible: HashSet<ChannelId> = project
            .channels
            .iter()
            .filter(|c| !c.muted && (!any_solo || c.solo))
            .map(|c| c.id)
            .collect();
        let key = |target: Target| match target {
            Target::Edge(i) => (false, i),
            Target::Tick(i) => (true, i),
        };
        for hit in &mut projection.hits {
            // D-202: a default hitnormal fallback has no channel to mute.
            let default_hitnormal = hit.kind == HitKind::Fallback && hit.channels.is_empty();
            if matches!(hit.kind, HitKind::Matched | HitKind::Fallback) && !default_hitnormal {
                hit.channels.retain(|c| audible.contains(c));
                if hit.channels.is_empty() {
                    silenced.insert(key(hit.target));
                }
            }
        }
        projection
            .hits
            .retain(|h| !silenced.contains(&key(h.target)));
    }
    let mut plan = DiffPlan::from_projection(
        project,
        diff.map(|d| d.profile),
        timeline,
        projection,
        bodies,
    );
    apply_body_anti_leakage(project, [&mut plan]);

    let manifest = project_dir
        .filter(|_| diff.is_some())
        .map(crate::Manifest::load);
    let existing = manifest
        .as_ref()
        .map(|m| crate::export::existing_samples(project, m));
    let reserved = existing
        .as_ref()
        .map(|files| files.values().map(|entry| entry.name.index).collect())
        .unwrap_or_default();
    let settings = ExportSettings {
        allow_growth: true,
        ..project.export.clone()
    };
    let mut schema = build_schema([&plan], &[], &settings, &reserved);
    // D-202: as a direct export fills them, so a reset edge sounds the same.
    let unfilled = schema.clone();
    let default_hitnormal = &project.export.default_hitnormal;
    fill_default_hitnormals(
        &mut schema,
        default_hitnormal,
        &default_fill_sets(default_hitnormal, false),
        None,
    );
    let default_fill = default_fill_source(default_hitnormal);
    let schema_by_index: HashMap<u32, &CustomIndex> =
        schema.iter().filter_map(|c| Some((c.index?, c))).collect();
    let unfilled_by_index: HashMap<u32, &CustomIndex> = unfilled
        .iter()
        .filter_map(|c| Some((c.index?, c)))
        .collect();
    let indices = packing::assign(&plan.resolved, &schema)?;
    let hits = plan.written_hits(diff.map(|d| d.profile), &indices);

    let (mut objects, mut points, general_set) = match diff {
        Some(d) => (d.objects.to_vec(), d.points.to_vec(), d.general_set),
        None => base_scratch(&plan.timeline),
    };
    if let Some((manifest, diff)) = manifest.as_ref().zip(diff)
        && manifest.applies_to(&project.mapset_dir)
    {
        manifest
            .sliders
            .restore(&diff.profile.file, &mut objects, &mut points);
    }
    apply_hits_with_default(
        &plan.timeline,
        &mut objects,
        &mut points,
        &hits,
        &schema,
        general_set,
        default_fill.as_ref(),
    );
    slider::apply(
        &plan.timeline,
        &mut objects,
        &mut points,
        &plan.bodies,
        &plan.resolved,
        &indices,
        general_set,
    );
    let sounds = edge_sounds(&plan.timeline, &objects, &points, general_set);

    let file = |stem: &str| {
        existing.as_ref().and_then(|files| {
            let entry = files.get(stem)?;
            Some((project.mapset_dir.join(&entry.file), entry.len))
        })
    };
    // D-202, as export: a muted end plays a default-filled hitnormal only when a
    // non-muted edge already makes that file exist.
    let muted = plan.muted_edges();
    let ridden: HashSet<(u32, String)> = sounds
        .iter()
        .enumerate()
        .filter(|(edge, _)| !muted.contains(edge))
        .flat_map(|(_, playing)| playing)
        .filter(|p| p.index != 0)
        .filter_map(|p| Some((p.index, sample_file_stem(p.set, p.sound, 1)?)))
        .collect();
    let mut preview: Vec<_> = plan
        .timeline
        .edges
        .iter()
        .zip(sounds)
        .enumerate()
        .filter(|(i, _)| !silenced.contains(&(false, *i)))
        .map(|(i, (edge, playing))| PreviewHit {
            time: edge.time,
            sounds: playing
                .iter()
                .map(|p| {
                    let unfilled_only = muted.contains(&i)
                        && !sample_file_stem(p.set, p.sound, 1)
                            .is_some_and(|slot| ridden.contains(&(p.index, slot)));
                    let lookup = if unfilled_only {
                        &unfilled_by_index
                    } else {
                        &schema_by_index
                    };
                    let mut content = sound_content_lookup(p, |idx| lookup.get(&idx).copied());
                    let generated = sample_file_stem(p.set, p.sound, 1)
                        .is_some_and(|slot| CustomIndex::needs_file(&slot, &content));
                    if p.index != 0
                        && !generated
                        && let Some((path, _)) =
                            sample_file_stem(p.set, p.sound, p.index).and_then(|s| file(&s))
                    {
                        content = single(Source::File { path, fx: None });
                    }
                    PreviewSound {
                        content,
                        gain: p.gain(),
                        generated,
                        end_ms: None,
                    }
                })
                .collect(),
        })
        .collect();
    let slider_sound = |obj: Option<usize>, p: SliderPlaying, end_ms| {
        let slot = p.sound.stem(p.set, 1);
        let mixes = (p.index != 0)
            .then(|| {
                let slot_name = slot.as_deref()?;
                schema_by_index
                    .get(&p.index)
                    .and_then(|c| c.slots.get(slot_name))
                    .filter(|m| !m.is_empty() && CustomIndex::needs_file(slot_name, m))
            })
            .flatten();
        let has_override = obj.is_some_and(|o| {
            plan.bodies.get(&o).is_some_and(|b| match p.sound {
                SliderSound::Slide => b.slide.is_some(),
                SliderSound::Whistle => b.whistle && b.whistle_sample.is_some(),
                SliderSound::Tick => false,
            })
        });
        let (content, generated, resolved) = if let Some(mixes) = mixes {
            let from = if has_override {
                SliderSampleOrigin::Override
            } else {
                SliderSampleOrigin::ProjectDefault
            };
            let resolved = match mixes.iter().next() {
                Some(SourceMix {
                    source: Source::Silent,
                    ..
                }) => ResolvedSliderSample::Silent { from },
                Some(SourceMix {
                    source: Source::File { path, .. },
                    gain_pct,
                }) => ResolvedSliderSample::File {
                    path: path.clone(),
                    volume_pct: (*gain_pct).clamp(1, 100),
                    from,
                },
                _ => ResolvedSliderSample::Skin,
            };
            (mixes.clone(), true, resolved)
        } else if let Some((path, len)) = (p.index != 0)
            .then(|| p.stem().and_then(|s| file(&s)))
            .flatten()
        {
            let is_silent = len < 1024;
            let resolved = if is_silent {
                ResolvedSliderSample::Silent {
                    from: SliderSampleOrigin::Mapset,
                }
            } else {
                ResolvedSliderSample::File {
                    path: path.clone(),
                    volume_pct: 100,
                    from: SliderSampleOrigin::Mapset,
                }
            };
            (single(Source::File { path, fx: None }), false, resolved)
        } else if p.index != 0 {
            match project.export.slider_samples.resolve(p.sound, p.set) {
                SliderSample::SkinDefault => (
                    single(Source::SkinSlider {
                        set: p.set,
                        sound: p.sound,
                    }),
                    false,
                    ResolvedSliderSample::Skin,
                ),
                SliderSample::Silent => (
                    single(Source::Silent),
                    false,
                    ResolvedSliderSample::Silent {
                        from: SliderSampleOrigin::ProjectDefault,
                    },
                ),
                file_sample @ SliderSample::File { path, volume } => (
                    BTreeSet::from([file_sample.to_source_mix(p.set, p.sound)]),
                    true,
                    ResolvedSliderSample::File {
                        path: path.clone(),
                        volume_pct: if volume.is_finite() {
                            (volume * 100.0).round().clamp(5.0, 100.0) as u8
                        } else {
                            100
                        },
                        from: SliderSampleOrigin::ProjectDefault,
                    },
                ),
            }
        } else {
            (
                single(Source::SkinSlider {
                    set: p.set,
                    sound: p.sound,
                }),
                false,
                ResolvedSliderSample::Skin,
            )
        };
        (
            PreviewSound {
                content,
                gain: p.gain(),
                generated,
                end_ms,
            },
            resolved,
        )
    };
    let sorted_points;
    let tick_points = if points.windows(2).all(|w| w[0].time <= w[1].time) {
        points.as_slice()
    } else {
        sorted_points = {
            let mut v = points.clone();
            v.sort_by(|a, b| a.time.total_cmp(&b.time));
            v
        };
        sorted_points.as_slice()
    };
    for (i, &tick) in plan.timeline.ticks.iter().enumerate() {
        if !silenced.contains(&(true, i)) {
            let playing = slider::tick_at_sorted(tick, &objects, tick_points, general_set);
            preview.push(PreviewHit {
                time: tick.time,
                sounds: vec![slider_sound(None, playing, None).0],
            });
        }
    }
    let head_times: BTreeMap<usize, Ms> = plan
        .timeline
        .edges
        .iter()
        .filter(|e| e.kind == EdgeKind::SliderHead)
        .map(|e| (e.object, e.time))
        .collect();
    let sample_rank = |s: &ResolvedSliderSample| -> u8 {
        match s {
            ResolvedSliderSample::File { .. } => 2,
            ResolvedSliderSample::Silent { .. } => 1,
            ResolvedSliderSample::Skin => 0,
        }
    };
    // Keep the longest-duration segment per `(object, sound)` so a slider with a brief
    // head-transition greenline reports its dominant body sound (D-148).
    let mut slide_best: BTreeMap<usize, (Ms, SampleSet, ResolvedSliderSample)> = BTreeMap::new();
    let mut whistle_best: BTreeMap<usize, (Ms, SampleSet, ResolvedSliderSample)> = BTreeMap::new();
    for (obj, time, end, playing) in
        slider::slides_with_object(&plan.timeline, &objects, &points, general_set)
    {
        let (sound, resolved) = slider_sound(Some(obj), playing, Some(end));
        preview.push(PreviewHit {
            time,
            sounds: vec![sound],
        });
        let dur = end.saturating_sub(time).max(1);
        let map = match playing.sound {
            SliderSound::Whistle => &mut whistle_best,
            _ => &mut slide_best,
        };
        let replace = match map.get(&obj) {
            None => true,
            Some((best_dur, _, best_sample)) => {
                dur > *best_dur
                    || (dur == *best_dur && sample_rank(&resolved) > sample_rank(best_sample))
            }
        };
        if replace {
            map.insert(obj, (dur, playing.set, resolved));
        }
    }
    let mut slider_plays: BTreeMap<Ms, SliderBodyPlay> = BTreeMap::new();
    for (&obj, &slider_time) in &head_times {
        let slide_entry = slide_best.remove(&obj);
        let whistle_entry = whistle_best.remove(&obj);
        let (set, slide) = match slide_entry {
            Some((_, set, sample)) => (set, sample),
            None => (general_set, ResolvedSliderSample::Skin),
        };
        let (whistle, whistle_sample, final_set) = match whistle_entry {
            Some((_, wset, wsample)) => {
                let s = if slide == ResolvedSliderSample::Skin
                    && wsample != ResolvedSliderSample::Skin
                {
                    wset
                } else {
                    set
                };
                (true, Some(wsample), s)
            }
            None => (false, None, set),
        };
        slider_plays.insert(
            slider_time,
            SliderBodyPlay {
                slider_time,
                set: final_set,
                whistle,
                slide,
                whistle_sample,
            },
        );
    }
    preview.sort_by_key(|h| h.time);
    Ok((preview, slider_plays))
}

fn single(source: Source) -> BTreeSet<SourceMix> {
    BTreeSet::from([SourceMix {
        source,
        gain_pct: 100,
    }])
}
/// Objects and timing for the virtual base difficulty: a circle per edge and one redline.
fn base_scratch(timeline: &DiffTimeline) -> (Vec<HitObject>, Vec<TimingPoint>, SampleSet) {
    let objects = timeline
        .edges
        .iter()
        .enumerate()
        .map(|(i, e)| {
            HitObject::parse(&format!("256,192,{},1,0,0:0:0:0:", e.time), i)
                .expect("synthetic circle parses")
        })
        .collect();
    let redline = TimingPoint {
        time: 0.0,
        beat_length: 500.0,
        meter: 4,
        sample_set: SampleSet::Normal,
        sample_index: 0,
        volume: 100,
        uninherited: true,
        effects: 0,
    };
    (objects, vec![redline], SampleSet::Normal)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hs_core::{Channel, SampleSource};
    use osu_format::{Hitsound, OsuDocument};

    fn file(path: &str) -> SourceMix {
        SourceMix {
            source: Source::File {
                path: path.into(),
                fx: None,
            },
            gain_pct: 100,
        }
    }

    fn skin(set: SampleSet, sound: Hitsound) -> SourceMix {
        SourceMix {
            source: Source::Skin { set, sound },
            gain_pct: 100,
        }
    }

    fn project() -> Project {
        let mut p = Project::new("t", ".");
        let mut kick = Channel::new(0, "Kick", SampleSet::Drum, Hitsound::Normal);
        kick.sample = SampleSource::File {
            path: "samples/kick.wav".into(),
        };
        kick.events = vec![1000, 2000];
        p.add_channel(kick);
        let mut snare = Channel::new(0, "Snare", SampleSet::Drum, Hitsound::Clap);
        snare.sample = SampleSource::File {
            path: "samples/snare.wav".into(),
        };
        snare.volume = 0.5;
        snare.events = vec![2000, 3000];
        p.add_channel(snare);
        p
    }

    #[test]
    fn volume_envelope_scales_greenlines_without_new_samples() {
        use hs_core::{Curve, VolumePoint};
        let flat = project();
        let mut ramped = project();
        // 100 % at 1000 ms, ramping to 50 % at 3000 ms (D-44).
        ramped.volume = hs_core::VolumeEnvelope::new(vec![
            VolumePoint {
                time: 1000,
                volume: 100,
                curve: Curve::Linear,
            },
            VolumePoint {
                time: 3000,
                volume: 50,
                curve: Curve::Linear,
            },
        ]);
        let (a, b) = (
            DiffPlan::for_base(&flat, None),
            DiffPlan::for_base(&ramped, None),
        );
        let volumes = |p: &DiffPlan| p.resolved.iter().map(|r| r.volume).collect::<Vec<_>>();
        assert_eq!(volumes(&a), vec![100, 100, 50]);
        assert_eq!(volumes(&b), vec![100, 75, 25], "greenlines follow the ramp");
        let mixes = |p: &DiffPlan| {
            p.resolved
                .iter()
                .map(|r| r.requirement.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(mixes(&a), mixes(&b), "the sample content is unchanged");

        // Preview hears the same scaling: the 2000 ms kick plays at 75 % x 0.8.
        let hits = preview(&ramped, None).unwrap();
        assert!((hits[1].sounds[0].gain - 0.75 * 0.8).abs() < 1e-6);
    }

    #[test]
    fn a_volume_point_up_to_5_ms_after_a_hit_sets_its_greenline() {
        use hs_core::{Curve, VolumePoint};
        // A tester's map: the object sits at 4406 (beat 16 at 4406.64 ms, truncated)
        // and the 70 % point at 4407. Stable reads the greenline at hit + 5 ms, so the
        // envelope is read there too and the hit gets 70 %, not the 40 % before it
        // (D-171).
        let mut p = Project::new("t", ".");
        let mut kick = Channel::new(0, "Kick", SampleSet::Drum, Hitsound::Normal);
        kick.sample = SampleSource::File {
            path: "samples/kick.wav".into(),
        };
        kick.events = vec![4380, 4406, 4440, 4480];
        p.add_channel(kick);
        let step = |time, volume| VolumePoint {
            time,
            volume,
            curve: Curve::Step,
        };
        p.volume = hs_core::VolumeEnvelope::new(vec![
            step(3452, 40),
            step(4407, 70),
            step(4445, 30),
            step(4486, 80),
        ]);
        let plan = DiffPlan::for_base(&p, None);
        let volumes = plan.resolved.iter().map(|r| r.volume).collect::<Vec<_>>();
        // 4380 + 5 is before the 70 % point, 4440 + 5 reaches the 30 % point exactly,
        // and 4480 + 5 stops 1 ms short of the 80 % one.
        assert_eq!(volumes, vec![40, 70, 30, 30]);
    }

    #[test]
    fn base_preview_plays_merged_content_at_stable_gains() {
        let hits = preview(&project(), None).unwrap();
        assert_eq!(
            hits.iter().map(|h| h.time).collect::<Vec<_>>(),
            vec![1000, 2000, 3000]
        );

        // Kick alone: one hitnormal at 100 % x 0.8.
        assert_eq!(
            hits[0].sounds,
            vec![PreviewSound {
                content: BTreeSet::from([file("samples/kick.wav")]),
                gain: 0.8,
                generated: true,
                end_ms: None
            }]
        );

        // Kick + half-volume snare: greenline at 100 %, snare baked in at 50 %.
        let snare_half = SourceMix {
            source: Source::File {
                path: "samples/snare.wav".into(),
                fx: None,
            },
            gain_pct: 50,
        };
        assert_eq!(
            hits[1].sounds[1],
            PreviewSound {
                content: BTreeSet::from([snare_half]),
                gain: 0.85,
                generated: true,
                end_ms: None
            }
        );

        // Snare alone (addition only): the skin's drum-hitnormal plays under it (D-31),
        // and the greenline carries the snare's 50 %.
        assert_eq!(
            hits[2].sounds[0].content,
            BTreeSet::from([skin(SampleSet::Drum, Hitsound::Normal)])
        );
        assert!((hits[2].sounds[0].gain - 0.5 * 0.8).abs() < 1e-6);
        assert_eq!(
            hits[2].sounds[1].content,
            BTreeSet::from([file("samples/snare.wav")])
        );
    }

    #[test]
    fn a_level_ramp_inside_a_mix_costs_an_index_per_new_level() {
        // D-179: kick and snare together four times. Flat, that is one mix and one
        // index; with the snare's level ramping down, each new share is a new mix.
        use hs_core::{Curve, DiffProfile, Edge, EdgeKind, VolumePoint};
        let mut p = project();
        let times = [1000, 2000, 3000, 4000];
        p.channels[0].events = times.to_vec();
        p.channels[1].events = times.to_vec();
        p.channels[1].volume = 1.0;
        let profile = DiffProfile::new("hard.osu", "Hard");
        let timeline = DiffTimeline {
            edges: times
                .iter()
                .enumerate()
                .map(|(i, &time)| Edge {
                    time,
                    kind: EdgeKind::Circle,
                    object: i,
                    edge: 0,
                    slides: 0,
                    object_duration_ms: 0.0,
                    point_set: SampleSet::Soft,
                    combo_number: (i + 1) as u32,
                })
                .collect(),
            ..Default::default()
        };
        let count = |p: &Project| custom_index_count(p, [(&profile, &timeline)]);
        assert_eq!(count(&p), 1);
        p.channels[1].level = hs_core::VolumeEnvelope::new(vec![
            VolumePoint {
                time: 995,
                volume: 100,
                curve: Curve::Linear,
            },
            VolumePoint {
                time: 3995,
                volume: 20,
                curve: Curve::Linear,
            },
        ]);
        // Shares 100, 73, 47 and 20 %, kept to 5 % steps: four mixes.
        assert_eq!(count(&p), 4);
        // With *Base hitsounds only* the export writes the base difficulty alone, and
        // the count follows it (D-95).
        let mut only_base = profile.clone();
        only_base.enabled = false;
        p.export.base_hitsound_diff = true;
        assert_eq!(custom_index_count(&p, [(&only_base, &timeline)]), 4);
        p.export.base_hitsound_diff = false;
        assert_eq!(custom_index_count(&p, [(&only_base, &timeline)]), 0);
    }

    #[test]
    fn a_snare_mixed_when_stacked_rides_in_the_kick_and_claps_alone() {
        // D-178: with the snare on *mix*, the kick + snare moment is one drum hitnormal
        // holding both (the snare at its 50 % share), with no clap flag; alone, the snare
        // plays its own drum hitclap. Export packs from the same plan.
        let mut p = project();
        p.channels[1].stacked = hs_core::Stacked::Mix;
        let hits = preview(&p, None).unwrap();
        let snare_half = SourceMix {
            source: Source::File {
                path: "samples/snare.wav".into(),
                fx: None,
            },
            gain_pct: 50,
        };
        assert_eq!(
            hits[1].sounds,
            vec![PreviewSound {
                content: BTreeSet::from([file("samples/kick.wav"), snare_half]),
                gain: 0.8,
                generated: true,
                end_ms: None
            }]
        );
        assert_eq!(
            hits[2].sounds.len(),
            2,
            "alone, the snare claps over a hitnormal"
        );
        assert_eq!(
            hits[2].sounds[1].content,
            BTreeSet::from([file("samples/snare.wav")])
        );
        let plan = DiffPlan::for_base(&p, None);
        assert!(!plan.resolved[1].clap && plan.resolved[2].clap);
        // On *drop*, the kick plays alone there.
        p.channels[1].stacked = hs_core::Stacked::Drop;
        let hits = preview(&p, None).unwrap();
        assert_eq!(
            hits[1].sounds[0].content,
            BTreeSet::from([file("samples/kick.wav")])
        );
        assert_eq!(hits[1].sounds.len(), 1);
    }

    #[test]
    fn a_fixed_hitnormal_set_plays_under_lone_additions_in_preview() {
        // D-78: the snare alone at 3000 ms gets the project's soft-hitnormal, not the
        // drum-hitnormal of its own set, and the snare keeps its drum slot.
        let mut p = project();
        p.export.default_hitnormal =
            hs_core::DefaultHitnormal::new(hs_core::DefaultHitnormalSource::SkinSoft);
        let hits = preview(&p, None).unwrap();
        assert_eq!(
            hits[2].sounds[0].content,
            BTreeSet::from([skin(SampleSet::Soft, Hitsound::Normal)])
        );
        let plan = DiffPlan::for_base(&p, None);
        assert_eq!(
            (plan.resolved[2].normal_set, plan.resolved[2].addition_set),
            (SampleSet::Soft, SampleSet::Drum)
        );
        // The kick's own drum hitnormal is untouched where it plays.
        assert_eq!(plan.resolved[1].normal_set, SampleSet::Drum);
    }

    #[test]
    fn a_lone_addition_plays_over_the_difficultys_hitnormal() {
        // D-91: the snare alone at 3000 ms sits on a soft greenline, so it plays over
        // the skin's soft-hitnormal, not the drum-hitnormal of its own set.
        let p = project();
        let doc = OsuDocument::parse(
            "osu file format v14

[General]
SampleSet: Normal

[TimingPoints]
0,500,4,2,0,60,1,0

[HitObjects]
0,0,1000,1,0,0:0:0:0:
0,0,2000,1,0,0:0:0:0:
0,0,3000,1,0,0:0:0:0:
",
        );
        let timeline = DiffTimeline::from_document(&doc).unwrap();
        let objects = doc.hit_objects().unwrap();
        let points = doc.timing_points().unwrap();
        let profile = DiffProfile::new("d.osu", "D");
        let hits = preview(
            &p,
            Some(&PreviewDiff {
                profile: &profile,
                timeline: &timeline,
                objects: &objects,
                points: &points,
                general_set: SampleSet::Normal,
            }),
        )
        .unwrap();
        assert_eq!(
            hits[2].sounds[0].content,
            BTreeSet::from([skin(SampleSet::Soft, Hitsound::Normal)])
        );
        assert_eq!(
            hits[2].sounds[1].content,
            BTreeSet::from([file("samples/snare.wav")])
        );
        let plan = DiffPlan::for_diff(&p, &profile, timeline);
        assert_eq!(
            (plan.resolved[2].normal_set, plan.resolved[2].addition_set),
            (SampleSet::Soft, SampleSet::Drum)
        );
        // The kick's own drum hitnormal still plays where it is.
        assert_eq!(plan.resolved[1].normal_set, SampleSet::Drum);
    }

    #[test]
    fn muted_channels_are_left_out_of_the_preview_only() {
        let mut p = project();
        p.channels[0].muted = true;
        let hits = preview(&p, None).unwrap();
        // 1000 had only the kick: nothing plays there at all.
        assert_eq!(
            hits.iter().map(|h| h.time).collect::<Vec<_>>(),
            vec![2000, 3000]
        );
        // 2000 is now the snare alone.
        assert_eq!(
            hits[0].sounds[1].content,
            BTreeSet::from([file("samples/snare.wav")])
        );
    }

    #[test]
    fn solo_silences_everything_else() {
        let mut p = project();
        p.channels[0].solo = true;
        let hits = preview(&p, None).unwrap();
        assert_eq!(
            hits.iter().map(|h| h.time).collect::<Vec<_>>(),
            vec![1000, 2000]
        );
        assert_eq!(hits[1].sounds.len(), 1);
    }

    #[test]
    fn slider_slides_keep_the_difficultys_set_after_a_hit() {
        // D-79: the slider (sets 0:0) follows the soft greenline, even though its head
        // gets the project's drum kick.
        let p = project();
        let doc = OsuDocument::parse(
            "osu file format v14\n\n[General]\nSampleSet: None\n\n[Difficulty]\nSliderMultiplier:1\nSliderTickRate:1\n\n[TimingPoints]\n0,500,4,2,0,80,1,0\n\n[HitObjects]\n0,0,1000,2,0,L|100:0,1,100,0|0,0:0|0:0,0:0:0:0:\n",
        );
        let timeline = DiffTimeline::from_document(&doc).unwrap();
        let objects = doc.hit_objects().unwrap();
        let points = doc.timing_points().unwrap();
        let profile = DiffProfile::new("d.osu", "D");
        let hits = preview(
            &p,
            Some(&PreviewDiff {
                profile: &profile,
                timeline: &timeline,
                objects: &objects,
                points: &points,
                general_set: SampleSet::Normal,
            }),
        )
        .unwrap();
        let slides: Vec<_> = hits
            .iter()
            .flat_map(|h| &h.sounds)
            .filter(|s| s.end_ms.is_some())
            .collect();
        assert!(!slides.is_empty());
        for slide in slides {
            assert_eq!(
                slide.content,
                single(Source::SkinSlider {
                    set: SampleSet::Soft,
                    sound: SliderSound::Slide,
                })
            );
        }
    }

    #[test]
    fn an_empty_object_after_a_custom_snare_stays_on_its_index() {
        // D-81, the case from the first hands-on pass: a lone custom snare gets an
        // index, and the empty object after it plays the skin's soft-hitnormal at that
        // index, since the index has no soft-hitnormal of its own. So no greenline
        // goes back to index 0.
        let mut p = Project::new("t", ".");
        let mut snare = Channel::new(0, "Snare", SampleSet::Drum, Hitsound::Clap);
        snare.sample = SampleSource::File {
            path: "samples/snare.wav".into(),
        };
        snare.events = vec![1000];
        p.add_channel(snare);
        let doc = OsuDocument::parse(
            "osu file format v14\n\n[General]\nSampleSet: Soft\n\n[TimingPoints]\n0,500,4,2,0,60,1,0\n\n[HitObjects]\n0,0,1000,1,0,0:0:0:0:\n0,0,1500,1,0,0:0:0:0:\n",
        );
        let timeline = DiffTimeline::from_document(&doc).unwrap();
        let profile = DiffProfile::new("d.osu", "D");
        let plan = DiffPlan::for_diff(&p, &profile, timeline.clone());
        let schema = build_schema([&plan], &[], &p.export, &BTreeSet::new());
        let indices = packing::assign(&plan.resolved, &schema).unwrap();
        let hits = plan.written_hits(Some(&profile), &indices);
        let mut objects = doc.hit_objects().unwrap();
        let mut points = doc.timing_points().unwrap();
        crate::apply::apply_hits(
            &timeline,
            &mut objects,
            &mut points,
            &hits,
            &schema,
            SampleSet::Soft,
        );
        assert_eq!(points.len(), 2, "{points:?}");
        assert_ne!(points[1].sample_index, 0);

        let objects = doc.hit_objects().unwrap();
        let points = doc.timing_points().unwrap();
        let hits = preview(
            &p,
            Some(&PreviewDiff {
                profile: &profile,
                timeline: &timeline,
                objects: &objects,
                points: &points,
                general_set: SampleSet::Soft,
            }),
        )
        .unwrap();
        assert_eq!(
            hits[1]
                .sounds
                .iter()
                .map(|s| s.content.clone())
                .collect::<Vec<_>>(),
            vec![BTreeSet::from([skin(SampleSet::Soft, Hitsound::Normal)])]
        );
    }

    #[test]
    fn diff_preview_plays_fallback_and_reset_edges() {
        let mut p = project();
        let fb = p.add_channel(Channel::new(
            0,
            "Fallback",
            SampleSet::Soft,
            Hitsound::Normal,
        ));
        let doc = OsuDocument::parse(
            "osu file format v14\n\n[General]\nSampleSet: Normal\n\n[TimingPoints]\n0,500,4,1,3,60,1,0\n\n[HitObjects]\n0,0,1000,1,0,0:0:0:0:\n0,0,1500,1,8,3:3:0:0:\n",
        );
        let timeline = DiffTimeline::from_document(&doc).unwrap();
        let objects = doc.hit_objects().unwrap();
        let points = doc.timing_points().unwrap();
        let mut profile = DiffProfile::new("d.osu", "D");
        let view = |profile: &DiffProfile| {
            preview(
                &p,
                Some(&PreviewDiff {
                    profile,
                    timeline: &timeline,
                    objects: &objects,
                    points: &points,
                    general_set: SampleSet::Normal,
                }),
            )
            .unwrap()
        };

        // No fallback: the object at 1500 is reset to a plain hit on the skin's samples
        // (its old clap is gone), at the volume of the hit before it. Its set is the
        // difficulty's own (the redline's normal), not the drum kick's before it (D-79).
        let hits = view(&profile);
        assert_eq!(
            hits[1].sounds,
            vec![PreviewSound {
                content: BTreeSet::from([skin(SampleSet::Normal, Hitsound::Normal)]),
                gain: 0.8,
                generated: false,
                end_ms: None
            }]
        );

        // With a fallback channel it plays the fallback's soft-hitnormal instead.
        profile.fallback = hs_core::FallbackTarget::Channel(fb);
        let hits = view(&profile);
        assert_eq!(
            hits[1].sounds,
            vec![PreviewSound {
                content: BTreeSet::from([skin(SampleSet::Soft, Hitsound::Normal)]),
                gain: 0.8,
                generated: false,
                end_ms: None
            }]
        );
    }

    #[test]
    fn slider_body_plays_reports_override_project_default_and_mapset_origins() {
        let dir = tempfile::tempdir().unwrap();
        let mapset = dir.path().join("mapset");
        let proj_dir = dir.path().join("proj");
        std::fs::create_dir_all(&mapset).unwrap();
        std::fs::create_dir_all(&proj_dir).unwrap();
        // Existing mapset files on index 16: 44-byte blank slide + >1024 B whistle.
        std::fs::write(mapset.join("normal-sliderslide16.wav"), vec![0u8; 44]).unwrap();
        std::fs::write(mapset.join("normal-sliderwhistle16.ogg"), vec![1u8; 2048]).unwrap();

        let text = "\
osu file format v14

[General]
SampleSet: Soft
Mode: 0

[Difficulty]
SliderMultiplier: 1
SliderTickRate: 1

[TimingPoints]
0,500,4,2,1,100,1,0
1000,-100,4,2,16,80,0,0
1020,-100,4,1,16,50,0,0

[HitObjects]
0,0,1000,2,2,L|200:0,1,200,0|0,0:0|0:0,0:0:0:0:
0,0,3000,2,0,L|100:0,1,100,0|0,0:0|0:0,0:0:0:0:
";
        let doc = OsuDocument::parse(text);
        let timeline = DiffTimeline::from_document(&doc).unwrap();
        let objects = doc.hit_objects().unwrap();
        let points = doc.timing_points().unwrap();
        let mut p = Project::new("test", mapset.clone());
        let mut ch = Channel::new(0, "Kick", SampleSet::Soft, Hitsound::Normal);
        ch.sample = SampleSource::File {
            path: "samples/kick.wav".into(),
        };
        ch.events = vec![3000];
        p.add_channel(ch);
        p.export.slider_samples.slide.all = SliderSample::File {
            path: "samples/default_slide.wav".into(),
            volume: 0.8,
        };
        let mut profile = DiffProfile::new("d.osu", "D");
        profile.overrides.push(hs_core::Override::SliderBody {
            slider_time: 3000,
            sample_set: SampleSet::Auto,
            whistle: true,
            slide: Some(SliderSample::Silent),
            whistle_sample: Some(SliderSample::File {
                path: "samples/custom_whistle.wav".into(),
                volume: 0.75,
            }),
        });

        let (_, plays) = preview_in_project_with_sliders(
            &p,
            Some(&PreviewDiff {
                profile: &profile,
                timeline: &timeline,
                objects: &objects,
                points: &points,
                general_set: SampleSet::Soft,
            }),
            None,
            &proj_dir,
        )
        .unwrap();

        // Slider at 1000: no override, empty head, switches to Normal idx 16 at 1020 ->
        // reports mapset silent slide + mapset whistle file.
        let s1 = &plays[&1000];
        assert_eq!(s1.set, SampleSet::Normal);
        assert!(s1.whistle);
        assert_eq!(
            s1.slide,
            ResolvedSliderSample::Silent {
                from: SliderSampleOrigin::Mapset
            }
        );
        assert!(matches!(
            &s1.whistle_sample,
            Some(ResolvedSliderSample::File { path, from: SliderSampleOrigin::Mapset, .. })
                if path.ends_with("normal-sliderwhistle16.ogg")
        ));

        // Slider at 3000: explicit SliderBody override -> reports Override origins.
        let s2 = &plays[&3000];
        assert!(s2.whistle);
        assert_eq!(
            s2.slide,
            ResolvedSliderSample::Silent {
                from: SliderSampleOrigin::Override
            }
        );
        assert_eq!(
            s2.whistle_sample,
            Some(ResolvedSliderSample::File {
                path: "samples/custom_whistle.wav".into(),
                volume_pct: 75,
                from: SliderSampleOrigin::Override,
            })
        );
    }
}
