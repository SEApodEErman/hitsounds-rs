//! The edits that make, move and copy patterns and clips.

use super::step_editor::MAX_BEATS;
use crate::editor::ruler::BeatGrid;
use crate::{i18n, worker::ProjectView};
use hs_core::{
    ChannelId, Clip, ClipId, Edit, Ms, Pattern, PatternId,
    pattern::{TICKS_PER_BEAT, clip_end},
};

/// Every clip of `pattern`, laid again on the layer's beat grid: the edit that makes a
/// change to the pattern reach all of them (D-181).
pub(crate) fn relaid(view: &ProjectView, pattern: Pattern) -> Edit {
    let clips = view
        .project
        .clips
        .iter()
        .filter(|c| c.pattern == pattern.id)
        .map(|c| Clip {
            hits: c.lay(&pattern, &view.project, &view.layer.grid),
            ..c.clone()
        })
        .collect();
    Edit::PutPattern { pattern, clips }
}

/// Lays `clips` (new ones with id 0) as one undo step (D-206): one `PutPattern` per
/// pattern, in order of first use. Also gives the ids the clips will have, new ones as
/// `hs-core` hands them out.
pub(super) fn put_clips(view: &ProjectView, clips: Vec<Clip>) -> Option<(Edit, Vec<ClipId>)> {
    let mut groups: Vec<(Pattern, Vec<Clip>)> = Vec::new();
    for clip in clips {
        let pattern = view.project.pattern(clip.pattern)?;
        let clip = Clip {
            hits: clip.lay(pattern, &view.project, &view.layer.grid),
            ..clip
        };
        match groups.iter_mut().find(|(p, _)| p.id == pattern.id) {
            Some((_, list)) => list.push(clip),
            None => groups.push((pattern.clone(), vec![clip])),
        }
    }
    let mut next = view.project.next_clip_id.max(1);
    let mut ids = Vec::new();
    for clip in groups.iter().flat_map(|(_, list)| list) {
        if clip.id == 0 {
            ids.push(next);
            next += 1;
        } else {
            ids.push(clip.id);
        }
    }
    let mut edits: Vec<Edit> = groups
        .into_iter()
        .map(|(pattern, clips)| Edit::PutPattern { pattern, clips })
        .collect();
    let edit = match edits.len() {
        0 => return None,
        1 => edits.remove(0),
        _ => Edit::Batch { edits },
    };
    Some((edit, ids))
}

/// `time`, on a tick, moved `ticks` 1/48-beat steps along the grid, back for negative.
pub(super) fn shift(grid: &BeatGrid, time: f64, ticks: i64) -> f64 {
    if ticks >= 0 {
        grid.advance(time, TICKS_PER_BEAT, ticks.unsigned_abs())
    } else {
        grid.step(
            time,
            TICKS_PER_BEAT,
            i32::try_from(ticks).unwrap_or(i32::MIN),
        )
    }
}

/// Where `clip` lies moved by `ticks`, as long in ticks as it was; `None` when that
/// would start before the song.
pub(super) fn shifted(grid: &BeatGrid, clip: &Clip, ticks: i64) -> Option<(Ms, Ms)> {
    let first = grid.nearest_tick(f64::from(clip.start), TICKS_PER_BEAT);
    let length = grid
        .ticks_between(first, f64::from(clip.end), TICKS_PER_BEAT)
        .max(1)
        .unsigned_abs();
    let begin = shift(grid, first, ticks);
    if ticks < 0 && grid.ticks_between(begin, first, TICKS_PER_BEAT) != -ticks {
        return None;
    }
    let end = grid.advance(begin, TICKS_PER_BEAT, length);
    Some((begin.max(0.0).floor() as Ms, end.floor() as Ms))
}

/// The beat at or before `time`.
fn beat_before(grid: &BeatGrid, time: f64) -> f64 {
    let tick = grid.nearest_tick(time, 1);
    if tick > time + 1.0 {
        grid.step(tick, 1, -1)
    } else {
        tick
    }
}

/// A new pattern from the selected hits of sample channels on Base, with a clip where
/// they are (D-181): from the beat at or before the first hit, as many whole beats as
/// they need. The hits are taken out and laid again by the clip, in one undo step.
pub(crate) fn from_selection(view: &ProjectView, hits: &[(ChannelId, Ms)]) -> Option<Edit> {
    if view.layer.file.is_some() {
        return None;
    }
    let hits: Vec<(ChannelId, Ms)> = hits
        .iter()
        .copied()
        .filter(|&(c, _)| view.project.channel(c).is_some_and(|c| !c.is_instrument()))
        .collect();
    let first = hits.iter().map(|h| h.1).min()?;
    let last = hits.iter().map(|h| h.1).max()?;
    let grid = &view.layer.grid;
    let origin = beat_before(grid, f64::from(first));
    let span = grid
        .ticks_between(origin, f64::from(last), TICKS_PER_BEAT)
        .max(0) as u32;
    let beats = (span / TICKS_PER_BEAT + 1).min(MAX_BEATS);
    let length = beats * TICKS_PER_BEAT;
    let start = origin.max(0.0).floor() as Ms;
    let end = grid
        .advance(origin, TICKS_PER_BEAT, u64::from(length))
        .floor() as Ms;
    // A selection longer than MAX_BEATS: only the hits the pattern holds move into it;
    // the rest stay where they are.
    let stop = clip_end(grid, end);
    let hits: Vec<(ChannelId, Ms)> = hits
        .into_iter()
        .filter(|&(_, time)| f64::from(time) < stop)
        .collect();
    let name = i18n::tf(
        "pattern-default-name",
        &[("number", view.project.next_pattern_id.into())],
    );
    let pattern = Pattern::from_hits(0, name, &hits, start, length, grid);
    let laid = pattern.lay(&view.project, start, end, grid);
    Some(Edit::Batch {
        edits: vec![
            Edit::RemoveEvents {
                diff: None,
                events: hits,
            },
            Edit::PutPattern {
                pattern,
                clips: vec![Clip {
                    id: 0,
                    pattern: 0,
                    start,
                    end,
                    offset_ticks: 0,
                    hits: laid,
                }],
            },
        ],
    })
}

/// The beats a new empty pattern has (D-183).
const NEW_PATTERN_BEATS: u32 = 4;

/// A new, empty pattern of four beats with a clip from the beat at or before `at`, or
/// the song's first beat when `at` comes before it, and the id it will have (D-183). On
/// Base only; the editor opens on it once it exists.
pub(crate) fn new_pattern(view: &ProjectView, at: f64) -> Option<(Edit, PatternId)> {
    if view.layer.file.is_some() {
        return None;
    }
    let grid = &view.layer.grid;
    let mut origin = beat_before(grid, at.max(0.0));
    // `BeatGrid::step` stops at 0 ms, which is no beat when the song starts later.
    if origin < 0.0 || (grid.nearest_tick(origin, 1) - origin).abs() > 1.0 {
        origin = grid.step(origin.max(0.0), 1, 1);
    }
    let length = NEW_PATTERN_BEATS * TICKS_PER_BEAT;
    let start = origin.floor() as Ms;
    let end = grid
        .advance(origin, TICKS_PER_BEAT, u64::from(length))
        .floor() as Ms;
    // hs-core gives a new pattern the next id (D-181), so the editor knows what to open.
    let id = view.project.next_pattern_id.max(1);
    let pattern = Pattern {
        id: 0,
        name: i18n::tf("pattern-default-name", &[("number", id.into())]),
        length,
        steps: Vec::new(),
    };
    let edit = Edit::PutPattern {
        pattern,
        clips: vec![Clip {
            id: 0,
            pattern: 0,
            start,
            end,
            offset_ticks: 0,
            hits: Vec::new(),
        }],
    };
    Some((edit, id))
}

/// A copy of `pattern` with no clips, and the id it will have (D-206).
pub(crate) fn duplicate_pattern(view: &ProjectView, pattern: &Pattern) -> (Edit, PatternId) {
    let id = view.project.next_pattern_id.max(1);
    let copy = Pattern {
        id: 0,
        name: i18n::tf(
            "clips-copy-name",
            &[("pattern", pattern.name.as_str().into())],
        ),
        ..pattern.clone()
    };
    (
        Edit::PutPattern {
            pattern: copy,
            clips: Vec::new(),
        },
        id,
    )
}

/// `pattern` twice as long, its steps repeated in the new half (D-206).
pub(crate) fn doubled_pattern(pattern: &Pattern) -> Pattern {
    let length = pattern
        .length
        .saturating_mul(2)
        .min(MAX_BEATS * TICKS_PER_BEAT);
    let mut steps = pattern.steps.clone();
    steps.extend(pattern.steps.iter().map(|s| hs_core::Step {
        at: s.at + pattern.length,
        ..*s
    }));
    Pattern {
        length,
        steps,
        ..pattern.clone()
    }
    .normalized()
}
