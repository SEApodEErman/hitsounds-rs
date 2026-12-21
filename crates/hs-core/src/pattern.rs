//! Linked pattern clips, as in a DAW (D-181): a pattern is a short step rhythm across
//! channels; a clip lays it over a stretch of the song, repeating it; editing the
//! pattern lays every clip of it again.
//!
//! A clip's hits are ordinary base events, so projection, overrides and export see
//! nothing new. The clip remembers which hits it laid, so the next layout can take
//! exactly those back out. Laying a pattern needs the beat grid, which comes from a
//! difficulty's red lines, so the editor works the layout out ([`Pattern::lay`]) and
//! sends it in the edit; applying it needs no grid.

use crate::grid::BeatGrid;
use crate::{ChannelId, Ms, Project};
use serde::{Deserialize, Serialize};

pub type PatternId = u32;
pub type ClipId = u32;

/// Pattern positions are counted in these steps of a beat: every snap divisor the
/// editor offers (1, 2, 3, 4, 6, 8, 12, 16) divides it.
pub const TICKS_PER_BEAT: u32 = 48;

/// The most repeats one clip lays, so a damaged file can't hang the editor.
const MAX_REPEATS: u32 = 100_000;

/// One hit of a pattern: a channel, `at` ticks after the pattern's start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Step {
    pub channel: ChannelId,
    pub at: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pattern {
    pub id: PatternId,
    pub name: String,
    /// The length in ticks ([`TICKS_PER_BEAT`] per beat); the pattern repeats after it.
    pub length: u32,
    /// Sorted and unique, each `at` below `length`.
    pub steps: Vec<Step>,
}

/// A pattern laid over `start..end` of the song.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clip {
    pub id: ClipId,
    pub pattern: PatternId,
    /// Where the first repeat starts, on a beat-grid tick (truncated to whole ms, D-171).
    pub start: Ms,
    /// Where it stops: a step at or after `end` is not laid.
    pub end: Ms,
    /// How many ticks of the pattern a left-edge trim cut off (D-206): `start` plays
    /// the pattern from this step on, so trimming never shifts the pattern's phase.
    /// Read modulo the pattern's length.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub offset_ticks: u32,
    /// The hits this clip laid, sorted: what its next layout takes back out.
    #[serde(default)]
    pub hits: Vec<(ChannelId, Ms)>,
}

fn is_zero_u32(value: &u32) -> bool {
    *value == 0
}

impl Clip {
    /// The hits this clip lays of `pattern` on `grid` (D-206).
    pub fn lay(
        &self,
        pattern: &Pattern,
        project: &Project,
        grid: &BeatGrid,
    ) -> Vec<(ChannelId, Ms)> {
        pattern.lay_from(project, self.start, self.end, self.offset_ticks, grid)
    }
}

/// Where a clip ending at `end` stops, for comparing repeat and step times against: the
/// end is truncated to whole ms like the start, so its tick is found again, less a
/// little slack. Otherwise a repeat landing a rounding error short of the end would be
/// laid as an extra hit 1 ms inside it.
pub fn clip_end(grid: &BeatGrid, end: Ms) -> f64 {
    let end = f64::from(end);
    let tick = grid.nearest_tick(end, TICKS_PER_BEAT);
    (if (tick - end).abs() <= 1.0 { tick } else { end }) - 1e-6
}

impl Pattern {
    /// Sorts and dedups the steps, keeps them inside the length, and keeps the length
    /// at least one tick.
    pub fn normalized(mut self) -> Self {
        self.length = self.length.max(1);
        let length = self.length;
        self.steps.retain(|s| s.at < length);
        self.steps.sort_unstable();
        self.steps.dedup();
        self
    }

    /// The hits a clip of this pattern lays from `start` until `end` on `grid`: each
    /// repeat starts `length` ticks after the last, and a step's time is truncated to
    /// whole ms as stable keeps an object (D-171). Steps on channels `project` doesn't
    /// have, or on instrument channels (a moment needs a pitch, D-96), are skipped.
    pub fn lay(
        &self,
        project: &Project,
        start: Ms,
        end: Ms,
        grid: &BeatGrid,
    ) -> Vec<(ChannelId, Ms)> {
        self.lay_from(project, start, end, 0, grid)
    }

    /// [`Pattern::lay`] for a clip whose left edge was trimmed by `offset_ticks`
    /// (D-206): `start` sits on step `offset_ticks % length`, the steps before it in
    /// the first repeat are cut, and later repeats keep the pattern's phase.
    pub fn lay_from(
        &self,
        project: &Project,
        start: Ms,
        end: Ms,
        offset_ticks: u32,
        grid: &BeatGrid,
    ) -> Vec<(ChannelId, Ms)> {
        let offset = u64::from(offset_ticks % self.length.max(1));
        let usable = |id: ChannelId| project.channel(id).is_some_and(|c| !c.is_instrument());
        let steps: Vec<Step> = self
            .steps
            .iter()
            .copied()
            .filter(|s| usable(s.channel))
            .collect();
        let mut hits = Vec::new();
        if steps.is_empty() || end <= start {
            return hits;
        }
        // A truncated start sits up to 1 ms before its tick; find the tick again.
        let first = grid.nearest_tick(f64::from(start), TICKS_PER_BEAT);
        let end = clip_end(grid, end);
        for repeat in 0..MAX_REPEATS {
            let ticks = u64::from(repeat) * u64::from(self.length);
            if ticks < offset {
                // The trimmed first repeat: its origin is before `start`, so each kept
                // step is counted from `start` itself.
                for step in steps.iter().filter(|s| u64::from(s.at) >= offset) {
                    let time = grid.advance(first, TICKS_PER_BEAT, u64::from(step.at) - offset);
                    if time < end {
                        hits.push((step.channel, time.max(0.0).floor() as Ms));
                    }
                }
                continue;
            }
            let origin = grid.advance(first, TICKS_PER_BEAT, ticks - offset);
            if origin >= end {
                break;
            }
            for step in &steps {
                let time = grid.advance(origin, TICKS_PER_BEAT, u64::from(step.at));
                if time < end {
                    hits.push((step.channel, time.max(0.0).floor() as Ms));
                }
            }
        }
        hits.sort_unstable();
        hits.dedup();
        hits
    }

    /// A pattern from hits: their times as ticks after `origin` on `grid`, rounded to
    /// the nearest tick, over `length` ticks.
    pub fn from_hits(
        id: PatternId,
        name: String,
        hits: &[(ChannelId, Ms)],
        origin: Ms,
        length: u32,
        grid: &BeatGrid,
    ) -> Self {
        let first = grid.nearest_tick(f64::from(origin), TICKS_PER_BEAT);
        let steps = hits
            .iter()
            .map(|&(channel, time)| Step {
                channel,
                at: grid
                    .ticks_between(first, f64::from(time), TICKS_PER_BEAT)
                    .max(0) as u32,
            })
            .collect();
        Self {
            id,
            name,
            length,
            steps,
        }
        .normalized()
    }
}

impl Project {
    pub fn pattern(&self, id: PatternId) -> Option<&Pattern> {
        self.patterns.iter().find(|p| p.id == id)
    }

    pub fn clip(&self, id: ClipId) -> Option<&Clip> {
        self.clips.iter().find(|c| c.id == id)
    }

    /// Whether another clip than `except` laid this hit.
    fn laid_by_other(&self, hit: (ChannelId, Ms), except: ClipId) -> bool {
        self.clips
            .iter()
            .any(|c| c.id != except && c.hits.binary_search(&hit).is_ok())
    }

    /// Takes a clip's hits off the base layer, but not ones another clip lays too.
    pub(crate) fn lift_clip(&mut self, id: ClipId) {
        let Some(hits) = self.clip(id).map(|c| c.hits.clone()) else {
            return;
        };
        for hit in hits {
            if !self.laid_by_other(hit, id)
                && let Some(channel) = self.channel_mut(hit.0)
                && !channel.is_instrument()
            {
                channel.remove_event(hit.1);
            }
        }
    }

    /// Lays `clip` (its `hits` worked out by [`Pattern::lay`]), replacing the clip of the
    /// same id and its old hits.
    pub(crate) fn put_clip(&mut self, mut clip: Clip) {
        self.lift_clip(clip.id);
        clip.hits
            .retain(|&(c, _)| self.channel(c).is_some_and(|c| !c.is_instrument()));
        clip.hits.sort_unstable();
        clip.hits.dedup();
        for &(c, t) in &clip.hits {
            if let Some(channel) = self.channel_mut(c) {
                channel.add_event(t);
            }
        }
        match self.clips.iter_mut().find(|c| c.id == clip.id) {
            Some(old) => *old = clip,
            None => self.clips.push(clip),
        }
        self.clips.sort_by_key(|c| (c.start, c.id));
    }

    /// Restores the clip invariants: a clip's pattern exists, and it only lists hits
    /// that are still on the base layer (a hit deleted or moved in a lane is the user's
    /// own from then on, until the pattern lays it again).
    pub fn tidy_clips(&mut self) {
        let patterns: Vec<PatternId> = self.patterns.iter().map(|p| p.id).collect();
        self.clips.retain(|c| patterns.contains(&c.pattern));
        let channels = &self.channels;
        for clip in &mut self.clips {
            clip.hits.sort_unstable();
            clip.hits.dedup();
            clip.hits.retain(|&(id, time)| {
                channels
                    .iter()
                    .find(|c| c.id == id)
                    .is_some_and(|c| !c.is_instrument() && c.events.binary_search(&time).is_ok())
            });
        }
        self.patterns = std::mem::take(&mut self.patterns)
            .into_iter()
            .map(Pattern::normalized)
            .collect();
        let last_pattern = self.patterns.iter().map(|p| p.id).max().unwrap_or_default();
        self.next_pattern_id = self
            .next_pattern_id
            .max(last_pattern.saturating_add(1))
            .max(1);
        let last_clip = self.clips.iter().map(|c| c.id).max().unwrap_or_default();
        self.next_clip_id = self.next_clip_id.max(last_clip.saturating_add(1)).max(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projection::Redline;
    use crate::{Channel, Edit};
    use osu_format::{Hitsound, SampleSet};

    /// 120 BPM from 0: a beat is 500 ms, a tick 10.4166… ms.
    fn grid() -> BeatGrid {
        BeatGrid::default()
    }

    fn project() -> Project {
        let mut p = Project::new("t", "m");
        p.add_channel(Channel::new(0, "Kick", SampleSet::Drum, Hitsound::Normal));
        p.add_channel(Channel::new(0, "Hat", SampleSet::Soft, Hitsound::Whistle));
        p
    }

    /// Hits on 1/4 and 3/4 of a beat for the hat, and the kick on the beat.
    fn offbeats() -> Pattern {
        Pattern {
            id: 1,
            name: "Offbeats".into(),
            length: TICKS_PER_BEAT,
            steps: vec![
                Step { channel: 1, at: 0 },
                Step { channel: 2, at: 12 },
                Step { channel: 2, at: 36 },
            ],
        }
    }

    #[test]
    fn a_pattern_repeats_over_its_clip_and_truncates_like_stable() {
        let p = project();
        let hits = offbeats().lay(&p, 1000, 2000, &grid());
        assert_eq!(
            hits,
            vec![
                (1, 1000),
                (1, 1500),
                (2, 1125),
                (2, 1375),
                (2, 1625),
                (2, 1875)
            ]
        );
        // 1/3 steps fall between whole ms: truncated, as stable keeps an object.
        let thirds = Pattern {
            steps: vec![Step { channel: 2, at: 16 }],
            ..offbeats()
        };
        assert_eq!(thirds.lay(&p, 0, 500, &grid()), vec![(2, 166)]);
    }

    #[test]
    fn a_pattern_follows_the_red_lines_it_crosses() {
        // 120 BPM, then 60 BPM from 1000 ms: a beat pattern lays 500 ms apart, then 1000.
        let grid = BeatGrid::new(vec![
            Redline {
                time: 0.0,
                beat_length: 500.0,
                meter: 4,
            },
            Redline {
                time: 1000.0,
                beat_length: 1000.0,
                meter: 4,
            },
        ]);
        let beat = Pattern {
            steps: vec![Step { channel: 1, at: 0 }],
            ..offbeats()
        };
        let times: Vec<Ms> = beat
            .lay(&project(), 0, 3500, &grid)
            .into_iter()
            .map(|h| h.1)
            .collect();
        assert_eq!(times, vec![0, 500, 1000, 2000, 3000]);
    }

    /// At 180 BPM, beat 3 is a rounding error short of 1000 ms: no extra repeat at 999.
    #[test]
    fn a_clip_ending_on_a_beat_lays_no_repeat_a_rounding_error_short_of_it() {
        let grid = BeatGrid::new(vec![Redline {
            time: 0.0,
            beat_length: 60_000.0 / 180.0,
            meter: 4,
        }]);
        let beat = Pattern {
            steps: vec![Step { channel: 1, at: 0 }],
            ..offbeats()
        };
        let times = |start, end| -> Vec<Ms> {
            beat.lay(&project(), start, end, &grid)
                .into_iter()
                .map(|h| h.1)
                .collect()
        };
        assert_eq!(times(0, 1000), vec![0, 333, 666]);
        assert_eq!(times(1666, 2000), vec![1666]);
    }

    #[test]
    fn a_pattern_is_read_back_from_hits() {
        let hits = [(2, 1125), (2, 1375), (1, 1000)];
        let pattern = Pattern::from_hits(4, "P".into(), &hits, 1000, TICKS_PER_BEAT, &grid());
        assert_eq!(pattern.steps, offbeats().steps);
        assert_eq!(pattern.lay(&project(), 1000, 1500, &grid()), {
            let mut h = hits.to_vec();
            h.sort_unstable();
            h
        });
    }

    #[test]
    fn editing_a_pattern_relays_every_clip_and_leaves_other_hits_alone() {
        let mut p = project();
        p.channels[1].add_event(4000); // the user's own hat hit
        let pattern = offbeats();
        let clip = |id, start, end, pattern: &Pattern, p: &Project| Clip {
            id,
            pattern: pattern.id,
            start,
            end,
            offset_ticks: 0,
            hits: pattern.lay(p, start, end, &grid()),
        };
        let clips = vec![
            clip(1, 0, 1000, &pattern, &p),
            clip(2, 3000, 4000, &pattern, &p),
        ];
        p.apply(&Edit::PutPattern {
            pattern: pattern.clone(),
            clips,
        })
        .unwrap();
        assert_eq!(p.channels[0].events, vec![0, 500, 3000, 3500]);
        assert_eq!(
            p.channels[1].events,
            vec![125, 375, 625, 875, 3125, 3375, 3625, 3875, 4000]
        );
        // Drop the 3/4 hat: both clips change, the 4000 hit stays.
        let edited = Pattern {
            steps: vec![Step { channel: 1, at: 0 }, Step { channel: 2, at: 12 }],
            ..pattern
        };
        let clips = p
            .clips
            .iter()
            .map(|c| clip(c.id, c.start, c.end, &edited, &p))
            .collect();
        p.apply(&Edit::PutPattern {
            pattern: edited,
            clips,
        })
        .unwrap();
        assert_eq!(p.channels[1].events, vec![125, 625, 3125, 3625, 4000]);
        assert_eq!(p.channels[0].events, vec![0, 500, 3000, 3500]);
    }

    #[test]
    fn a_hit_deleted_in_a_lane_leaves_the_clip_and_removing_a_clip_takes_its_hits() {
        let mut p = project();
        let pattern = offbeats();
        let hits = pattern.lay(&p, 0, 500, &grid());
        p.apply(&Edit::PutPattern {
            pattern: pattern.clone(),
            clips: vec![Clip {
                id: 1,
                pattern: 1,
                start: 0,
                end: 500,
                offset_ticks: 0,
                hits,
            }],
        })
        .unwrap();
        p.apply(&Edit::RemoveEvents {
            diff: None,
            events: vec![(2, 125)],
        })
        .unwrap();
        assert_eq!(p.clips[0].hits, vec![(1, 0), (2, 375)]);
        // Unlinked, the hits stay as the user's own.
        let mut unlinked = p.clone();
        unlinked
            .apply(&Edit::RemoveClip {
                id: 1,
                keep_hits: true,
            })
            .unwrap();
        assert!(unlinked.clips.is_empty());
        assert_eq!(unlinked.channels[1].events, vec![375]);
        p.apply(&Edit::RemoveClip {
            id: 1,
            keep_hits: false,
        })
        .unwrap();
        assert!(p.channels.iter().all(|c| c.events.is_empty()));
        // A pattern's removal takes its clips (and their hits) with it.
        let hits = pattern.lay(&p, 0, 500, &grid());
        p.apply(&Edit::PutPattern {
            pattern,
            clips: vec![Clip {
                id: 2,
                pattern: 1,
                start: 0,
                end: 500,
                offset_ticks: 0,
                hits,
            }],
        })
        .unwrap();
        p.apply(&Edit::RemovePattern { id: 1 }).unwrap();
        assert!(p.patterns.is_empty() && p.clips.is_empty());
        assert!(p.channels.iter().all(|c| c.events.is_empty()));
    }

    #[test]
    fn id_zero_asks_for_new_ids() {
        let mut p = project();
        let pattern = Pattern {
            id: 0,
            ..offbeats()
        };
        let hits = pattern.lay(&p, 0, 500, &grid());
        let clip = Clip {
            id: 0,
            pattern: 0,
            start: 0,
            end: 500,
            offset_ticks: 0,
            hits,
        };
        p.apply(&Edit::PutPattern {
            pattern: pattern.clone(),
            clips: vec![clip.clone(), clip],
        })
        .unwrap();
        assert_eq!(p.patterns[0].id, 1);
        assert_eq!(
            p.clips
                .iter()
                .map(|c| (c.id, c.pattern))
                .collect::<Vec<_>>(),
            vec![(1, 1), (2, 1)]
        );
        assert_eq!((p.next_pattern_id, p.next_clip_id), (2, 3));
    }

    #[test]
    fn a_left_trimmed_clip_keeps_the_pattern_phase() {
        // D-206: offbeats at 120 BPM (a beat is 500 ms): kick on 0, hats on 12 and 36.
        let p = project();
        let pattern = offbeats();
        // Offset 0 is the old layout exactly.
        for (start, end) in [(0, 500), (1000, 2000), (333, 2777)] {
            assert_eq!(
                pattern.lay_from(&p, start, end, 0, &grid()),
                pattern.lay(&p, start, end, &grid())
            );
        }
        // Trimmed by a quarter beat: the clip starts on the first hat, and every hit
        // lands where an untrimmed clip from 1000 puts it.
        let trimmed = pattern.lay_from(&p, 1125, 2000, 12, &grid());
        assert_eq!(
            trimmed,
            vec![(1, 1500), (2, 1125), (2, 1375), (2, 1625), (2, 1875)]
        );
        let untrimmed = pattern.lay(&p, 1000, 2000, &grid());
        assert_eq!(
            trimmed,
            untrimmed
                .into_iter()
                .filter(|h| h.1 >= 1125)
                .collect::<Vec<_>>()
        );
        // A trim past the last step of the first repeat cuts it whole.
        assert_eq!(
            pattern.lay_from(&p, 0, 600, 40, &grid()),
            vec![(1, 83), (1, 583), (2, 208), (2, 458)],
            "the next repeat starts 8 ticks in"
        );
        // Offsets wrap at the pattern's length.
        assert_eq!(
            pattern.lay_from(&p, 1125, 2000, 12 + 3 * TICKS_PER_BEAT, &grid()),
            trimmed
        );
        assert_eq!(
            pattern.lay_from(&p, 1000, 2000, TICKS_PER_BEAT, &grid()),
            pattern.lay(&p, 1000, 2000, &grid())
        );
        // A clip carries its offset into its layout, and the file leaves 0 out.
        let clip = Clip {
            id: 1,
            pattern: 1,
            start: 1125,
            end: 2000,
            offset_ticks: 12,
            hits: Vec::new(),
        };
        assert_eq!(clip.lay(&pattern, &p, &grid()), trimmed);
        let json = serde_json::to_value(&clip).unwrap();
        assert_eq!(json["offset_ticks"], 12);
        let plain = Clip {
            offset_ticks: 0,
            ..clip
        };
        assert!(
            serde_json::to_value(&plain)
                .unwrap()
                .get("offset_ticks")
                .is_none()
        );
    }

    #[test]
    fn overlapping_clips_keep_a_shared_hit() {
        let mut p = project();
        let pattern = offbeats();
        let lay = |start, end, p: &Project| pattern.lay(p, start, end, &grid());
        let a = Clip {
            id: 1,
            pattern: 1,
            start: 0,
            end: 1000,
            offset_ticks: 0,
            hits: lay(0, 1000, &p),
        };
        let b = Clip {
            id: 2,
            pattern: 1,
            start: 500,
            end: 1500,
            offset_ticks: 0,
            hits: lay(500, 1500, &p),
        };
        p.apply(&Edit::PutPattern {
            pattern: pattern.clone(),
            clips: vec![a, b],
        })
        .unwrap();
        p.apply(&Edit::RemoveClip {
            id: 2,
            keep_hits: false,
        })
        .unwrap();
        // 500 and 625 are clip 1's too, so they stay.
        assert_eq!(p.channels[0].events, vec![0, 500]);
        assert_eq!(p.channels[1].events, vec![125, 375, 625, 875]);
    }
}
