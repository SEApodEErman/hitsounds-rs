//! Render data prepared on the worker. The canvas only visits the visible ranges.

use super::ruler::BeatGrid;
use crate::i18n;
use hs_core::{
    ChannelId, DiffTimeline, HitKind, Ms, NoteKey, Override, Project, ProjectedHit, Projection,
    SliderSample, Target, Warning,
};
use hs_session::{Session, Waveform};
use osu_format::SampleSet;
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub type Hit = (ChannelId, Ms);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum IssueKind {
    Empty,
    Fallback,
    Orphaned,
    Tick,
    /// A note on a key its kit has no sample for: it makes no sound (D-99).
    MissingKey,
    /// More than 8 playbacks of one file ring at once here, so stable stops the oldest
    /// (OQ-11, keysounds.md §12.8).
    CutShort,
    /// Channels of different sample sets share a sound here, so the lower ones are mixed
    /// into the top one's set (D-09). Listed only when App settings asks (D-125).
    SetsMerged,
}

impl IssueKind {
    pub const ALL: [Self; 7] = [
        Self::Empty,
        Self::Fallback,
        Self::Orphaned,
        Self::Tick,
        Self::MissingKey,
        Self::CutShort,
        Self::SetsMerged,
    ];

    pub fn label(self) -> String {
        i18n::t(match self {
            Self::Empty => "issue-empty",
            Self::Fallback => "issue-fallback",
            Self::Orphaned => "issue-orphaned",
            Self::Tick => "issue-tick",
            Self::MissingKey => "issue-missing-key",
            Self::CutShort => "issue-cut-short",
            Self::SetsMerged => "issue-sets-merged",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Issue {
    pub kind: IssueKind,
    pub time: Ms,
    pub target: Option<Target>,
    pub channel: Option<ChannelId>,
}

fn hit_issue(hit: &ProjectedHit) -> Option<IssueKind> {
    match (hit.target, hit.kind) {
        (Target::Tick(_), _) => Some(IssueKind::Tick),
        (_, HitKind::Empty) => Some(IssueKind::Empty),
        (_, HitKind::Fallback) => Some(IssueKind::Fallback),
        _ => None,
    }
}

fn issue_count(
    project: &Project,
    diff: &hs_core::DiffProfile,
    projection: &Projection,
    missing: &BTreeMap<ChannelId, Vec<NoteKey>>,
    set_clashes: bool,
) -> usize {
    let missing_moments = if missing.is_empty() {
        0
    } else {
        let events = diff.apply_overrides(project.base_events());
        let mut found = BTreeSet::new();
        for (&channel, notes) in missing {
            for &(time, _) in notes {
                if events.contains(&(channel, time)) {
                    found.insert((channel, time));
                }
            }
        }
        found.len()
    };
    projection
        .hits
        .iter()
        .filter(|h| hit_issue(h).is_some())
        .count()
        + projection
            .warnings
            .iter()
            .filter(|w| matches!(w, Warning::Orphaned { .. }))
            .count()
        + missing_moments
        + if set_clashes {
            hs_core::packing::set_clashes(project, projection).len()
        } else {
            0
        }
}

pub struct Layer {
    pub file: Option<String>,
    pub grid: BeatGrid,
    pub lanes: Vec<Lane>,
    pub rows: HashMap<ChannelId, usize>,
    pub objects: Option<Objects>,
    pub issues: Vec<Issue>,
    pub issue_groups: [Vec<usize>; 7],
    /// What a merge of sample sets did, by issue time and merged channel (D-125).
    pub merges: HashMap<(Ms, Option<ChannelId>), SetMerge>,
    /// Hits whose sample set is mixed into a higher channel's here, marked on their
    /// lane (D-134).
    pub merged: BTreeMap<Hit, Merge>,
    /// How many of each channel's hits are merged, for the mark on its rack row (D-134).
    pub merge_counts: HashMap<ChannelId, usize>,
    /// Hits a *when stacked* rule dropped or mixed into a higher channel's sample, with
    /// that channel (D-178).
    pub stacked: BTreeMap<Hit, (hs_core::Stacked, ChannelId)>,
    pub badges: BTreeMap<String, usize>,
    pub orphans: BTreeSet<Hit>,
}

/// One merged hit (D-134). Kept as data and put into words when shown, so a language
/// switch rewords it at once (D-151).
pub struct Merge {
    /// The object it plays on.
    pub target: Target,
    /// The set it plays in: the highest channel's.
    pub set: SampleSet,
    /// The highest channel playing here, by name.
    pub winner: Option<String>,
}

impl Merge {
    /// Words for the hint bar, such as "Plays in the normal set here, under Kick".
    pub fn note(&self) -> String {
        i18n::tf(
            "issue-merge-note",
            &[
                ("set", set_word(self.set).into()),
                ("channel", winner_name(self.winner.as_deref()).into()),
            ],
        )
    }
}

/// What a merge of sample sets did at one moment (D-125), put into words when shown.
pub struct SetMerge {
    /// Each merged channel's name and its sample file, such as `Kick (soft-hitnormal)`.
    pub merged: Vec<(String, String)>,
    /// The set they are mixed into: the highest channel's.
    pub set: SampleSet,
    /// The highest channel playing here, by name.
    pub winner: Option<String>,
    /// Additions merged, rather than hitnormals.
    pub additions: bool,
}

impl SetMerge {
    /// The issue list's hover text for the merge.
    pub fn describe(&self) -> String {
        let merged: Vec<String> = self
            .merged
            .iter()
            .map(|(name, file)| {
                i18n::tf(
                    "issue-merged-channel",
                    &[
                        ("channel", name.as_str().into()),
                        ("file", file.as_str().into()),
                    ],
                )
            })
            .collect();
        i18n::tf(
            "issue-merge-detail",
            &[
                ("channels", crate::notice_text::list(&merged).into()),
                ("count", merged.len().into()),
                ("set", set_word(self.set).into()),
                ("winner", winner_name(self.winner.as_deref()).into()),
                (
                    "kind",
                    if self.additions {
                        "additions"
                    } else {
                        "hitnormals"
                    }
                    .into(),
                ),
            ],
        )
    }
}

/// A sample set as the merge notes name it: the osu! set name in lower case (D-153).
fn set_word(set: SampleSet) -> String {
    format!("{set:?}").to_lowercase()
}

fn winner_name(name: Option<&str>) -> String {
    name.map_or_else(|| i18n::t("issue-a-channel"), str::to_owned)
}

#[derive(Default)]
pub struct Lane {
    pub hits: Vec<Ms>,
    pub removed: Vec<Ms>,
    /// The lowest and highest key of an instrument channel's notes, which its mini
    /// piano roll spreads over (keysounds.md §12.4).
    pub keys: Option<(u8, u8)>,
}

/// One slider span on a difficulty's Objects lane, for rendering and clicking slider
/// bodies (D-147).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SliderSpan {
    pub object: usize,
    pub head_edge: usize,
    pub tail_edge: usize,
    pub start: Ms,
    pub end: Ms,
}

/// Precomputed display metadata for one slider body on the Objects lane, built on the
/// worker so `object_lane` allocates nothing and scans no overrides per frame.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SliderVisual {
    pub has_override: bool,
    pub has_custom: bool,
    pub is_silent: bool,
    pub has_whistle: bool,
    pub label: Option<String>,
}

pub struct Objects {
    pub timeline: DiffTimeline,
    pub edges: Vec<HitKind>,
    pub ticks: Vec<bool>,
    /// Sorted by `(start, end)`.
    pub sliders: Vec<SliderSpan>,
    /// Parallel to `sliders`, precomputed from diff overrides and `slider_plays`.
    pub slider_visuals: Vec<SliderVisual>,
    /// Longest slider duration in `sliders`, for exact monotonic visibility slicing.
    pub max_slider_len: Ms,
    /// Maps `HitObject` index (`edge.object`) to its index in `sliders`.
    object_to_slider: HashMap<usize, usize>,
    /// Resolved live playback of every slider body in this difficulty, keyed by head
    /// time (D-148).
    pub slider_plays: BTreeMap<Ms, hs_export::SliderBodyPlay>,
}

impl Objects {
    /// The lane data for `timeline`, with each edge's projected kind and whether each
    /// tick plays a custom sound. Slider spans are paired from heads and tails here, so
    /// painting never does it per frame.
    pub fn from_timeline(timeline: DiffTimeline, edges: Vec<HitKind>, ticks: Vec<bool>) -> Self {
        let mut heads: BTreeMap<usize, (usize, Ms)> = BTreeMap::new();
        let mut tails: BTreeMap<usize, (usize, Ms)> = BTreeMap::new();
        for (i, edge) in timeline.edges.iter().enumerate() {
            match edge.kind {
                hs_core::EdgeKind::SliderHead => {
                    heads.insert(edge.object, (i, edge.time));
                }
                hs_core::EdgeKind::SliderTail => {
                    tails.insert(edge.object, (i, edge.time));
                }
                _ => {}
            }
        }
        let mut sliders: Vec<SliderSpan> = heads
            .into_iter()
            .filter_map(|(object, (head_edge, start))| {
                let (tail_edge, end) = tails.get(&object).copied()?;
                (end >= start).then_some(SliderSpan {
                    object,
                    head_edge,
                    tail_edge,
                    start,
                    end,
                })
            })
            .collect();
        sliders.sort_by_key(|s| (s.start, s.end));
        let max_slider_len = sliders
            .iter()
            .map(|s| s.end.saturating_sub(s.start))
            .max()
            .unwrap_or(0);
        let object_to_slider = sliders
            .iter()
            .enumerate()
            .map(|(idx, s)| (s.object, idx))
            .collect();
        Self {
            timeline,
            edges,
            ticks,
            sliders,
            slider_visuals: Vec::new(),
            max_slider_len,
            object_to_slider,
            slider_plays: BTreeMap::new(),
        }
    }

    /// A reference difficulty's objects for the Base layer's read-only Guide strip
    /// (D-154): no projection, so no edge kinds, custom ticks or slider sounds.
    pub fn reference(timeline: DiffTimeline) -> Self {
        let edges = vec![HitKind::Matched; timeline.edges.len()];
        let ticks = vec![false; timeline.ticks.len()];
        Self::from_timeline(timeline, edges, ticks)
    }

    pub fn time(&self, target: Target) -> Option<Ms> {
        match target {
            Target::Edge(i) => self.timeline.edges.get(i).map(|edge| edge.time),
            Target::Tick(i) => self.timeline.ticks.get(i).map(|tick| tick.time),
        }
    }

    pub fn slider_for_object(&self, object: usize) -> Option<&SliderSpan> {
        self.object_to_slider
            .get(&object)
            .and_then(|&idx| self.sliders.get(idx))
    }

    pub fn slider_at_edge(&self, edge_index: usize) -> Option<&SliderSpan> {
        let edge = self.timeline.edges.get(edge_index)?;
        match edge.kind {
            hs_core::EdgeKind::SliderHead
            | hs_core::EdgeKind::SliderRepeat
            | hs_core::EdgeKind::SliderTail => self.slider_for_object(edge.object),
            _ => None,
        }
    }

    pub fn slider_by_time(&self, start: Ms) -> Option<&SliderSpan> {
        let i = self.sliders.partition_point(|s| s.start < start);
        self.sliders.get(i).filter(|s| s.start == start)
    }

    /// Rebuilds [`Self::slider_visuals`] from the difficulty's `SliderBody` overrides and
    /// [`Self::slider_plays`].
    pub fn rebuild_slider_visuals(&mut self, diff: Option<&hs_core::DiffProfile>) {
        let mut overrides: HashMap<Ms, &Override> = HashMap::new();
        if let Some(diff) = diff {
            for ov in &diff.overrides {
                if let Override::SliderBody { slider_time, .. } = ov {
                    overrides.insert(*slider_time, ov);
                }
            }
        }
        let sample_stem = |sample: &SliderSample| match sample {
            SliderSample::File { path, .. } => {
                path.file_stem().map(|s| s.to_string_lossy().into_owned())
            }
            _ => None,
        };
        let resolved_stem = |sample: &hs_export::ResolvedSliderSample| match sample {
            hs_export::ResolvedSliderSample::File { path, .. } => {
                path.file_stem().map(|s| s.to_string_lossy().into_owned())
            }
            _ => None,
        };
        self.slider_visuals.clear();
        self.slider_visuals.reserve(self.sliders.len());
        for span in &self.sliders {
            let visual = match overrides.get(&span.start) {
                Some(Override::SliderBody {
                    whistle,
                    slide,
                    whistle_sample,
                    ..
                }) => {
                    let has_custom = matches!(slide, Some(SliderSample::File { .. }))
                        || (*whistle && matches!(whistle_sample, Some(SliderSample::File { .. })));
                    let is_silent = matches!(slide, Some(SliderSample::Silent))
                        && (!*whistle
                            || matches!(whistle_sample, None | Some(SliderSample::Silent)));
                    let label = (*whistle)
                        .then(|| whistle_sample.as_ref().and_then(sample_stem))
                        .flatten()
                        .or_else(|| slide.as_ref().and_then(sample_stem));
                    SliderVisual {
                        has_override: true,
                        has_custom,
                        is_silent,
                        has_whistle: *whistle,
                        label,
                    }
                }
                _ => match self.slider_plays.get(&span.start) {
                    Some(play) => {
                        let w_stem = play.whistle_sample.as_ref().and_then(resolved_stem);
                        let s_stem = resolved_stem(&play.slide);
                        let has_custom = w_stem.is_some() || s_stem.is_some();
                        let is_silent =
                            matches!(play.slide, hs_export::ResolvedSliderSample::Silent { .. })
                                && (!play.whistle
                                    || matches!(
                                        play.whistle_sample,
                                        None | Some(hs_export::ResolvedSliderSample::Silent { .. })
                                    ));
                        SliderVisual {
                            has_override: false,
                            has_custom,
                            is_silent,
                            has_whistle: play.whistle,
                            label: w_stem.or(s_stem),
                        }
                    }
                    None => SliderVisual::default(),
                },
            };
            self.slider_visuals.push(visual);
        }
    }
}

impl Layer {
    /// `set_clashes` lists where sample sets merge (D-125), as App settings asks.
    /// Reuses cached non-active difficulty badge counts across layer switches and
    /// non-mutating jobs.
    pub fn from_session(
        session: &Session,
        view: &hs_session::Workspace<'_>,
        set_clashes: bool,
        cached_badges: &mut Option<BTreeMap<String, usize>>,
    ) -> Self {
        // The project as shown, with a pending MIDI import in it (keysounds.md §12.9).
        let shown = session.shown();
        let mut layer = Self::new(
            shown,
            view.active_diff,
            BeatGrid::new(view.redlines.to_vec()),
            view.events.as_deref(),
            view.timeline.zip(view.projection.as_ref()),
        );
        if let Some(objects) = &mut layer.objects {
            objects.slider_plays = session.slider_plays().clone();
            let diff = view.active_diff.and_then(|f| shown.diff(f));
            objects.rebuild_slider_visuals(diff);
        }
        layer.add_sound_issues(&session.instruments.missing_keys, session.cut_short());
        if set_clashes && let Some(projection) = &view.projection {
            layer.add_set_clashes(shown, &hs_core::packing::set_clashes(shown, projection));
        }
        // D-178: where a rule dropped or mixed a hit, on Base as in a difficulty.
        if shown.channels.iter().any(|c| !c.stacked.is_keep()) {
            let marks = match &view.projection {
                Some(projection) => hs_core::packing::stacked_hits(shown, projection),
                None if view.active_diff.is_none() => {
                    let (_, base) = hs_core::projection::base_view(shown, None);
                    hs_core::packing::stacked_hits(shown, &base)
                }
                None => Vec::new(),
            };
            layer.add_stacked(&marks);
        }
        let base_badges = cached_badges.get_or_insert_with(|| {
            let mut badges = BTreeMap::new();
            for diff in &shown.diffs {
                if Some(diff.file.as_str()) == view.active_diff {
                    if let Some(projection) = &view.projection {
                        badges.insert(
                            diff.file.clone(),
                            issue_count(
                                shown,
                                diff,
                                projection,
                                &session.instruments.missing_keys,
                                set_clashes,
                            ),
                        );
                    }
                } else if let Some(projection) = session.projection_for(&diff.file) {
                    badges.insert(
                        diff.file.clone(),
                        issue_count(
                            shown,
                            diff,
                            &projection,
                            &session.instruments.missing_keys,
                            set_clashes,
                        ),
                    );
                }
            }
            badges
        });
        layer.badges.clone_from(base_badges);
        if let Some(active) = view.active_diff
            && shown.diff(active).is_some()
        {
            layer.badges.insert(active.to_owned(), layer.issues.len());
        }
        layer
    }

    pub fn new(
        project: &Project,
        file: Option<&str>,
        grid: BeatGrid,
        events: Option<&[Hit]>,
        projection: Option<(&DiffTimeline, &Projection)>,
    ) -> Self {
        let rows: HashMap<_, _> = project
            .channels
            .iter()
            .enumerate()
            .map(|(row, c)| (c.id, row))
            .collect();
        let mut lanes: Vec<Lane> = project
            .channels
            .iter()
            .map(|channel| Lane {
                keys: channel.notes.iter().map(|note| note.key).fold(
                    None,
                    |range, key| match range {
                        None => Some((key, key)),
                        Some((low, high)) => Some((key.min(low), key.max(high))),
                    },
                ),
                ..Lane::default()
            })
            .collect();
        if let Some(events) = events {
            for &(channel, time) in events {
                if let Some(&row) = rows.get(&channel) {
                    lanes[row].hits.push(time);
                }
            }
            // D-50: show what disappeared even after range mute or channel replacement.
            for (channel, lane) in project.channels.iter().zip(&mut lanes) {
                lane.removed.extend(
                    channel
                        .events
                        .iter()
                        .copied()
                        .filter(|t| lane.hits.binary_search(t).is_err()),
                );
            }
        } else {
            for (channel, lane) in project.channels.iter().zip(&mut lanes) {
                lane.hits.clone_from(&channel.events);
                lane.hits.sort_unstable();
                lane.hits.dedup();
            }
        }

        let mut issues = Vec::new();
        let mut orphans = BTreeSet::new();
        let objects = projection.map(|(timeline, projection)| {
            let mut edges = vec![HitKind::Empty; timeline.edges.len()];
            let mut ticks = vec![false; timeline.ticks.len()];
            for hit in &projection.hits {
                match hit.target {
                    Target::Edge(i) => edges[i] = hit.kind,
                    Target::Tick(i) => ticks[i] = true,
                }
                if let Some(kind) = hit_issue(hit) {
                    issues.push(Issue {
                        kind,
                        time: hit.time,
                        target: Some(hit.target),
                        channel: hit.channels.first().copied(),
                    });
                }
            }
            for warning in &projection.warnings {
                if let Warning::Orphaned { time, channels } = warning {
                    orphans.extend(channels.iter().map(|&id| (id, *time)));
                    issues.push(Issue {
                        kind: IssueKind::Orphaned,
                        time: *time,
                        target: None,
                        channel: channels.first().copied(),
                    });
                }
            }
            issues.sort_by_key(|issue| (issue.time, issue.kind));
            let mut objects = Objects::from_timeline(timeline.clone(), edges, ticks);
            objects.rebuild_slider_visuals(file.and_then(|f| project.diff(f)));
            objects
        });

        Self {
            file: file.map(str::to_owned),
            grid,
            lanes,
            rows,
            objects,
            issue_groups: group_issues(&issues),
            issues,
            merges: HashMap::new(),
            merged: BTreeMap::new(),
            merge_counts: HashMap::new(),
            stacked: BTreeMap::new(),
            badges: BTreeMap::new(),
            orphans,
        }
    }

    /// Keeps the hits a *when stacked* rule acted on, for their lane marks (D-178).
    pub fn add_stacked(&mut self, marks: &[hs_core::packing::StackedHit]) {
        for mark in marks {
            if self.contains(&mark.event) {
                self.stacked.insert(mark.event, (mark.rule, mark.under));
            }
        }
    }

    /// Adds what a difficulty's review lists about how notes and samples sound
    /// (keysounds.md §12.6, §12.8): notes on keys their kit lacks, at moments heard here,
    /// and the moments where the preview cuts a sample short. The base layer has no
    /// issue list, so it gets neither.
    pub fn add_sound_issues(&mut self, missing: &BTreeMap<ChannelId, Vec<NoteKey>>, cut: &[Ms]) {
        if self.objects.is_none() {
            return;
        }
        let mut found = BTreeSet::new();
        for (&channel, notes) in missing {
            for &(time, _) in notes {
                if self.contains(&(channel, time)) && found.insert((channel, time)) {
                    self.issues.push(Issue {
                        kind: IssueKind::MissingKey,
                        time,
                        target: None,
                        channel: Some(channel),
                    });
                }
            }
        }
        for &time in cut {
            self.issues.push(Issue {
                kind: IssueKind::CutShort,
                time,
                target: None,
                channel: None,
            });
        }
        self.issues.sort_by_key(|issue| (issue.time, issue.kind));
        self.issue_groups = group_issues(&self.issues);
    }

    /// Lists each moment where channels of different sample sets share a sound (D-125),
    /// naming the first merged channel, with words for the issue list's hover. Every
    /// merged hit is also kept for its lane's mark and counted for its rack row (D-134).
    pub fn add_set_clashes(&mut self, project: &Project, clashes: &[hs_core::packing::SetClash]) {
        if self.objects.is_none() {
            return;
        }
        let channel_of = |id: ChannelId| {
            self.rows
                .get(&id)
                .and_then(|&row| project.channels.get(row))
        };
        let name = |id: ChannelId| channel_of(id).map(|c| c.name.clone());
        for clash in clashes {
            let channel = clash.merged.first().copied();
            let merged: Vec<(String, String)> = clash
                .merged
                .iter()
                .filter_map(|&id| channel_of(id))
                .map(|c| {
                    (
                        c.name.clone(),
                        osu_format::sample::sample_file_stem(c.sample_set, c.hitsound, 0)
                            .unwrap_or_default(),
                    )
                })
                .collect();
            let set = channel_of(clash.winner).map_or(SampleSet::Auto, |c| c.sample_set);
            self.merges.insert(
                (clash.time, channel),
                SetMerge {
                    merged,
                    set,
                    winner: name(clash.winner),
                    additions: clash.additions,
                },
            );
            self.issues.push(Issue {
                kind: IssueKind::SetsMerged,
                time: clash.time,
                target: Some(clash.target),
                channel,
            });
            for &hit in &clash.events {
                if self.contains(&hit) {
                    self.merged.insert(
                        hit,
                        Merge {
                            target: clash.target,
                            set,
                            winner: name(clash.winner),
                        },
                    );
                }
            }
        }
        self.merge_counts.clear();
        for &(channel, _) in self.merged.keys() {
            *self.merge_counts.entry(channel).or_default() += 1;
        }
        self.issues.sort_by_key(|issue| (issue.time, issue.kind));
        self.issue_groups = group_issues(&self.issues);
    }

    pub fn contains(&self, &(id, time): &Hit) -> bool {
        self.rows
            .get(&id)
            .is_some_and(|&row| self.lanes[row].hits.binary_search(&time).is_ok())
    }
}

fn group_issues(issues: &[Issue]) -> [Vec<usize>; 7] {
    IssueKind::ALL.map(|kind| {
        issues
            .iter()
            .enumerate()
            .filter_map(|(i, issue)| (issue.kind == kind).then_some(i))
            .collect()
    })
}

/// Min/max pairs at successive powers of two, so fit-to-song never scans the full
/// audio or loses narrow transients. All levels are built off the render thread.
#[derive(Default)]
pub struct Wave {
    pub bucket_ms: f64,
    pub levels: Vec<Vec<[i8; 2]>>,
}

impl Wave {
    pub fn new(wave: Waveform<'_>) -> Self {
        let pairs: Vec<_> = wave.peaks.as_chunks::<2>().0.to_vec();
        let mut levels = vec![pairs];
        while let Some(level) = levels.last().filter(|l| l.len() > 1) {
            let next = level
                .chunks(2)
                .map(|chunk| match chunk {
                    [a, b] => [a[0].min(b[0]), a[1].max(b[1])],
                    [a] => *a,
                    _ => unreachable!(),
                })
                .collect();
            levels.push(next);
        }
        Self {
            bucket_ms: wave.bucket_ms,
            levels,
        }
    }

    pub fn at_scale(&self, ms_per_point: f64) -> Option<(f64, &[[i8; 2]])> {
        let level = ((ms_per_point / self.bucket_ms).log2().floor() as usize)
            .min(self.levels.len().checked_sub(1)?);
        let points = self.levels.get(level)?.as_slice();
        (!points.is_empty()).then_some((self.bucket_ms * 2_f64.powi(level as i32), points))
    }
}
