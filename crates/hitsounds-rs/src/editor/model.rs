//! Render data prepared on the worker. The canvas only visits the visible ranges.

use super::grid::BeatGrid;
use hs_core::{
    ChannelId, DiffTimeline, HitKind, Ms, NoteKey, Project, ProjectedHit, Projection, Target,
    Warning,
};
use hs_session::{Session, Waveform};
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
    /// (OQ-11, design.md §12.8).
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

    pub fn label(self) -> &'static str {
        match self {
            Self::Empty => "Empty",
            Self::Fallback => "Fallback",
            Self::Orphaned => "Orphaned",
            Self::Tick => "Custom tick",
            Self::MissingKey => "No sample for this key",
            Self::CutShort => "Cut short",
            Self::SetsMerged => "Sets merged",
        }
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
    pub merges: HashMap<(Ms, Option<ChannelId>), String>,
    /// Hits whose sample set is mixed into a higher channel's here, marked on their
    /// lane (D-134).
    pub merged: BTreeMap<Hit, Merge>,
    /// How many of each channel's hits are merged, for the mark on its rack row (D-134).
    pub merge_counts: HashMap<ChannelId, usize>,
    pub badges: BTreeMap<String, usize>,
    pub orphans: BTreeSet<Hit>,
}

/// One merged hit (D-134).
pub struct Merge {
    /// The object it plays on.
    pub target: Target,
    /// Words for the hint bar, such as "Plays in the normal set here, under Kick".
    pub note: String,
}

#[derive(Default)]
pub struct Lane {
    pub hits: Vec<Ms>,
    pub removed: Vec<Ms>,
    /// The lowest and highest key of an instrument channel's notes, which its mini
    /// piano roll spreads over (design.md §12.4).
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

pub struct Objects {
    pub timeline: DiffTimeline,
    pub edges: Vec<HitKind>,
    pub ticks: Vec<bool>,
    /// Sorted by `start`.
    pub sliders: Vec<SliderSpan>,
    /// Resolved live playback of every slider body in this difficulty, keyed by head
    /// time (D-148).
    pub slider_plays: BTreeMap<Ms, hs_export::SliderBodyPlay>,
}

impl Objects {
    pub fn time(&self, target: Target) -> Option<Ms> {
        match target {
            Target::Edge(i) => self.timeline.edges.get(i).map(|edge| edge.time),
            Target::Tick(i) => self.timeline.ticks.get(i).map(|tick| tick.time),
        }
    }

    pub fn slider_for_object(&self, object: usize) -> Option<&SliderSpan> {
        self.sliders.iter().find(|s| s.object == object)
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
        self.sliders.iter().find(|s| s.start == start)
    }
}

impl Layer {
    /// `set_clashes` lists where sample sets merge (D-125), as App settings asks.
    pub fn from_session(
        session: &Session,
        view: &hs_session::Workspace<'_>,
        set_clashes: bool,
    ) -> Self {
        // The project as shown, with a pending MIDI import in it (§12.9).
        let mut layer = Self::new(
            session.shown(),
            view.active_diff,
            BeatGrid::new(view.redlines.to_vec()),
            view.events.as_deref(),
            view.timeline.zip(view.projection.as_ref()),
        );
        if let Some(objects) = &mut layer.objects {
            objects.slider_plays = session.slider_plays().clone();
        }
        layer.add_sound_issues(&session.instruments.missing_keys, session.cut_short());
        if set_clashes && let Some(projection) = &view.projection {
            layer.add_set_clashes(
                session.shown(),
                &hs_core::packing::set_clashes(session.shown(), projection),
            );
        }
        for diff in &session.shown().diffs {
            if Some(diff.file.as_str()) == view.active_diff {
                layer.badges.insert(diff.file.clone(), layer.issues.len());
            } else if let Some(projection) = session.projection_for(&diff.file) {
                layer.badges.insert(
                    diff.file.clone(),
                    issue_count(
                        session.shown(),
                        diff,
                        &projection,
                        &session.instruments.missing_keys,
                        set_clashes,
                    ),
                );
            }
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
            Objects {
                timeline: timeline.clone(),
                edges,
                ticks,
                sliders,
                slider_plays: BTreeMap::new(),
            }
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
            badges: BTreeMap::new(),
            orphans,
        }
    }

    /// Adds what a difficulty's review lists about how notes and samples sound
    /// (design.md §12.6, §12.8): notes on keys their kit lacks, at moments heard here,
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
        let name = |id: ChannelId| project.channel(id).map_or("A channel", |c| &c.name);
        for clash in clashes {
            let channel = clash.merged.first().copied();
            let merged: Vec<String> = clash
                .merged
                .iter()
                .filter_map(|&id| project.channel(id))
                .map(|c| {
                    format!(
                        "{} ({})",
                        c.name,
                        osu_format::sample::sample_file_stem(c.sample_set, c.hitsound, 0)
                            .unwrap_or_default()
                    )
                })
                .collect();
            let set = project.channel(clash.winner).map_or_else(String::new, |c| {
                format!("{:?}", c.sample_set).to_lowercase()
            });
            let kind = if clash.additions {
                "additions"
            } else {
                "hitnormals"
            };
            self.merges.insert(
                (clash.time, channel),
                format!(
                    "{} {} mixed into the {set} set, because {} is the highest channel playing {kind} here. Players who ignore beatmap hitsounds hear the {set} skin sound.",
                    merged.join(", "),
                    if merged.len() == 1 { "is" } else { "are" },
                    name(clash.winner),
                ),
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
                            note: format!(
                                "Plays in the {set} set here, under {}",
                                name(clash.winner)
                            ),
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
