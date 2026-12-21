//! Writing resolved hitsounds into a difficulty.
//!
//! Ownership contract (D-19): hitsounds-rs owns, and only owns,
//! * hit object hitsound bits and normal/addition sets (per object or per slider edge),
//! * per-object `index`/`volume` (reset to 0 so greenlines control them),
//! * the `sampleSet`/`sampleIndex`/`volume` fields of timing points.
//!
//! SV, kiai, meter, redlines, positions and everything else are preserved; greenlines
//! are merged with [`TimingPointChange`] exactly like Mapping Tools does.

use hs_core::packing::{CustomIndex, Source, SourceMix};
use hs_core::projection::{DiffTimeline, EdgeKind};
use osu_format::sample::{HitsoundFlags, sample_file_stem, slider_file_stem};
use osu_format::timing::{active_point, active_point_sorted};
use osu_format::{HitObject, Hitsound, SampleSet, TimingPoint, TimingPointChange};
use std::collections::HashMap;

/// One edge hit, ready to write.
#[derive(Debug, Clone, PartialEq)]
pub struct WrittenHit {
    /// Index into the timeline's edges.
    pub edge: usize,
    pub normal_set: SampleSet,
    pub addition_set: SampleSet,
    pub whistle: bool,
    pub finish: bool,
    pub clap: bool,
    /// `None` keeps whatever index is active (used by muted ends).
    pub index: Option<u32>,
    /// `None` keeps whatever volume is active (used by reset edges).
    pub volume: Option<u32>,
    /// A reset edge (D-36). Its index is decided once the other hits are written: it
    /// keeps the active index unless that index has a file for a sound it plays (D-81).
    pub reset: bool,
}

impl WrittenHit {
    /// A slider/spinner end silenced by [`hs_core::SliderEndMute`]: no additions, the
    /// configured set, quiet greenline (Hitsound Copier "mute sliderends").
    pub fn muted(edge: usize, mute: &hs_core::SliderEndMute) -> Self {
        Self {
            edge,
            normal_set: mute.sample_set,
            addition_set: SampleSet::Auto,
            whistle: false,
            finish: false,
            clap: false,
            index: mute.index,
            volume: Some(mute.volume),
            reset: false,
        }
    }

    /// An edge with no event and no fallback (D-36): a plain default hit. No additions,
    /// Auto sets, the skin's sound, whatever volume is active. The index stays as it is
    /// when the skin's sound is what plays there anyway, else it goes back to 0 (D-81).
    pub fn reset(edge: usize) -> Self {
        Self {
            edge,
            normal_set: SampleSet::Auto,
            addition_set: SampleSet::Auto,
            whistle: false,
            finish: false,
            clap: false,
            index: None,
            volume: None,
            reset: true,
        }
    }
}

/// How far past an object stable looks for its hitsound greenline (findings 1).
const LOOKAHEAD_MS: f64 = osu_format::timing::HITSOUND_LOOKAHEAD_MS;

/// Applies `hits` to the objects and timing points of one difficulty.
///
/// `schema` is the custom indices the export writes and `general_set` the difficulty's
/// `[General] SampleSet`; reset edges need both to know what an index would play.
pub fn apply_hits(
    timeline: &DiffTimeline,
    objects: &mut [HitObject],
    points: &mut Vec<TimingPoint>,
    hits: &[WrittenHit],
    schema: &[CustomIndex],
    general_set: SampleSet,
) {
    apply_hits_with_default(timeline, objects, points, hits, schema, general_set, None);
}

/// [`apply_hits`] where a hitnormal slot holding exactly `default_hitnormal` at full
/// gain plays the expected default too (D-81 generalised by D-202): a reset edge keeps
/// such an index, as it keeps one that plays the skin's sound.
pub fn apply_hits_with_default(
    timeline: &DiffTimeline,
    objects: &mut [HitObject],
    points: &mut Vec<TimingPoint>,
    hits: &[WrittenHit],
    schema: &[CustomIndex],
    general_set: SampleSet,
    default_hitnormal: Option<&Source>,
) {
    let fallback_volume = points.first().map_or(100, |p| p.volume);
    let mut changes = Vec::with_capacity(hits.len());
    for hit in hits {
        let edge = timeline.edges[hit.edge];
        let mut flags = HitsoundFlags::default();
        flags.set(Hitsound::Whistle, hit.whistle);
        flags.set(Hitsound::Finish, hit.finish);
        flags.set(Hitsound::Clap, hit.clap);

        let obj = &mut objects[edge.object];
        match edge.kind {
            EdgeKind::Circle | EdgeKind::SpinnerEnd => {
                obj.hitsound = flags;
                obj.hit_sample.normal_set = hit.normal_set;
                obj.hit_sample.addition_set = hit.addition_set;
                obj.hit_sample.index = 0;
                obj.hit_sample.volume = 0;
                // D-08: clear any pre-existing filename (osu!catch & editor compose play
                // `filename` instead of hitsounds whenever non-empty).
                obj.hit_sample.filename.clear();
            }
            EdgeKind::SliderHead | EdgeKind::SliderRepeat | EdgeKind::SliderTail => {
                let edges = obj.slides.max(1) as usize + 1;
                obj.edge_sounds.resize(edges, obj.hitsound);
                obj.edge_sets.resize(
                    edges,
                    (obj.hit_sample.normal_set, obj.hit_sample.addition_set),
                );
                obj.edge_sounds[edge.edge] = flags;
                obj.edge_sets[edge.edge] = (hit.normal_set, hit.addition_set);
            }
        }

        // Decided below, once every other hit's greenline is in place (D-81).
        if hit.reset {
            continue;
        }
        // Slider edges have no per-edge index/volume, so the greenline carries them for
        // every edge type (Mapping Tools convention). Its sample set is left alone (D-79);
        // when inserting before the map's first timing point (`previous == None`), seed the
        // fallback point with the difficulty's own set and volume instead of `hit.normal_set`.
        let fallback_set = if edge.point_set != SampleSet::Auto {
            edge.point_set
        } else {
            general_set
        };
        let point = TimingPoint {
            time: f64::from(edge.time),
            beat_length: -100.0,
            meter: 4,
            sample_set: fallback_set,
            sample_index: hit.index.unwrap_or(0),
            volume: hit.volume.unwrap_or(fallback_volume),
            uninherited: false,
            effects: 0,
        };
        let mut change = TimingPointChange::hitsound(point);
        change.index = hit.index.is_some();
        change.volume = hit.volume.is_some();
        // D-79: the greenline keeps the difficulty's own sample set. Every hit carries
        // concrete sets on its object or slider edge, so it doesn't need the greenline's.
        // Whatever stays on Auto (objects with no hit, slider slides and unrendered
        // ticks) then plays the mapset's set instead of the set of the hit before it.
        change.sample_set = false;
        changes.push(change);
    }
    changes.sort_by(|a, b| a.point.time.total_cmp(&b.point.time));
    merge(points, &changes);

    // D-81: a reset edge plays the skin's hitnormal. An index without its own file for
    // that sound plays exactly that, so the index of the hit before it can stay, and
    // the map doesn't switch back to index 0 and out again around every empty object.
    // In time order: a reset that does go back to 0 makes 0 the active index for the
    // resets after it, up to the next hit.
    let mut resets: Vec<&WrittenHit> = hits.iter().filter(|h| h.reset).collect();
    if resets.is_empty() {
        return;
    }
    resets.sort_by_key(|h| timeline.edges[h.edge].time);
    let schema_by_index: HashMap<u32, &CustomIndex> =
        schema.iter().filter_map(|c| Some((c.index?, c))).collect();
    let max_fuzz = changes.iter().map(|c| c.fuzziness).fold(0.0_f64, f64::max);
    let points_sorted = points.windows(2).all(|w| w[0].time <= w[1].time);
    for hit in resets {
        let edge = timeline.edges[hit.edge];
        let time = f64::from(edge.time);
        // Never overwrite a coinciding sounding hit's greenline with index 0.
        let near_lo = changes.partition_point(|c| c.point.time < time - max_fuzz);
        if changes[near_lo..]
            .iter()
            .take_while(|c| c.point.time <= time + max_fuzz)
            .any(|c| c.index && (c.point.time - time).abs() <= c.fuzziness)
        {
            continue;
        }
        let point = if points_sorted {
            active_point_sorted(points, time + LOOKAHEAD_MS)
        } else {
            active_point(points, time + LOOKAHEAD_MS)
        };
        let Some(point) = point else {
            continue;
        };
        let resolve = |set: SampleSet| match (set, point.sample_set) {
            (SampleSet::Auto, SampleSet::Auto) => general_set,
            (SampleSet::Auto, set) | (set, _) => set,
        };
        let edge_set = resolve(hit.normal_set);
        let mut stems: Vec<String> = sample_file_stem(edge_set, Hitsound::Normal, 1)
            .into_iter()
            .collect();
        // A slider body after a head or repeat plays at the same greenline.
        if matches!(edge.kind, EdgeKind::SliderHead | EdgeKind::SliderRepeat) {
            let body_set = resolve(objects[edge.object].hit_sample.normal_set);
            for set in [edge_set, body_set] {
                for kind in ["sliderslide", "sliderwhistle", "slidertick"] {
                    stems.extend(slider_file_stem(set, kind, 1));
                }
            }
        }
        if plays_default(
            &schema_by_index,
            point.sample_index,
            &stems,
            default_hitnormal,
        ) {
            continue;
        }
        let mut change = TimingPointChange::hitsound(TimingPoint {
            time,
            beat_length: -100.0,
            meter: 4,
            sample_set: SampleSet::Auto,
            sample_index: 0,
            volume: 100,
            uninherited: false,
            effects: 0,
        });
        change.sample_set = false;
        change.volume = false;
        merge(points, &[change]);

        // The merge leaves out a hit's greenline when the point before it already gives
        // its index and volume. This reset's greenline now sits between them, so the
        // next hit that actually sets an index gets its greenline back (skipping any
        // intervening muted slider ends whose `index == false`); later hits inherit from
        // that one as they did before.
        let start = changes.partition_point(|c| c.point.time <= time);
        if let Some(next_idx) = changes[start..].iter().position(|c| c.index) {
            let next_time = changes[start + next_idx].point.time;
            for hit_change in changes[start + next_idx..]
                .iter()
                .take_while(|c| c.point.time == next_time)
            {
                merge(points, std::slice::from_ref(hit_change));
            }
        }
    }
}

/// Whether every sound in `stems` plays the expected default at `index` (D-81, D-202):
/// the index is 0, or the export writes it and has no file for any of them, or the
/// file of a hitnormal is the project's default hitnormal alone at full gain. An index
/// the export doesn't write (the mapper's own files) may have any file, so it never
/// counts.
fn plays_default(
    schema: &HashMap<u32, &CustomIndex>,
    index: u32,
    stems: &[String],
    default_hitnormal: Option<&Source>,
) -> bool {
    let is_default = |stem: &str, mixes: &std::collections::BTreeSet<SourceMix>| {
        stem.ends_with("-hitnormal")
            && default_hitnormal.is_some_and(|source| {
                mixes.len() == 1
                    && mixes
                        .iter()
                        .all(|m| &m.source == source && m.gain_pct == 100)
            })
    };
    index == 0
        || schema.get(&index).is_some_and(|c| {
            stems.iter().all(|stem| {
                c.slots.get(stem).is_none_or(|mixes| {
                    mixes.is_empty()
                        || !CustomIndex::needs_file(stem, mixes)
                        || is_default(stem, mixes)
                })
            })
        })
}

/// Merges greenline changes as Mapping Tools does (D-07), then copies them onto points
/// the merge leaves alone but stable still reads.
fn merge(points: &mut Vec<TimingPoint>, changes: &[TimingPointChange]) {
    TimingPointChange::apply_all(points, changes, false);

    // Stable reads the greenline at `time + 5 ms`, but the merge only edits points
    // within 2 ms. A point the mapper left 3-5 ms after an object would therefore
    // still decide that object's sound, so it gets the same fields.
    let sorted = points.windows(2).all(|w| w[0].time <= w[1].time);
    for change in changes {
        let t = change.point.time;
        let lo_time = t + change.fuzziness;
        let hi_time = t + LOOKAHEAD_MS;
        let slice = if sorted {
            let start = points.partition_point(|p| p.time <= lo_time);
            let end = points.partition_point(|p| p.time <= hi_time);
            &mut points[start..end]
        } else {
            points.as_mut_slice()
        };
        for p in slice
            .iter_mut()
            .filter(|p| p.time > lo_time && p.time <= hi_time)
        {
            if change.sample_set {
                p.sample_set = change.point.sample_set;
            }
            if change.index {
                p.sample_index = change.point.sample_index;
            }
            if change.volume {
                p.volume = change.point.volume;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use osu_format::OsuDocument;

    const MAP: &str = "osu file format v14\n\n[Difficulty]\nSliderMultiplier:1.4\nSliderTickRate:1\n\n[TimingPoints]\n0,500,4,2,0,70,1,0\n\n[HitObjects]\n256,192,1000,1,0,0:0:0:0:\n";

    #[test]
    fn writes_object_fields_and_greenline() {
        let doc = OsuDocument::parse(MAP);
        let tl = DiffTimeline::from_document(&doc).unwrap();
        let mut objects = doc.hit_objects().unwrap();
        let mut points = doc.timing_points().unwrap();
        apply_hits(
            &tl,
            &mut objects,
            &mut points,
            &[WrittenHit {
                edge: 0,
                normal_set: SampleSet::Soft,
                addition_set: SampleSet::Drum,
                whistle: false,
                finish: false,
                clap: true,
                index: Some(3),
                volume: Some(60),
                reset: false,
            }],
            &[],
            SampleSet::Normal,
        );
        assert_eq!(objects[0].serialize(), "256,192,1000,1,8,2:3:0:0:");
        assert_eq!(points.len(), 2);
        assert_eq!(points[1].serialize(), "1000,-100,4,2,3,60,0,0");
    }

    #[test]
    fn muted_end_keeps_index_and_sets_quiet_volume() {
        const SLIDER: &str = "osu file format v14

[Difficulty]
SliderMultiplier:1
SliderTickRate:1

[TimingPoints]
0,500,4,2,7,70,1,0

[HitObjects]
0,0,0,2,0,L|50:0,1,50,0|0,0:0|0:0,0:0:0:0:
";
        let doc = OsuDocument::parse(SLIDER);
        let tl = DiffTimeline::from_document(&doc).unwrap();
        let mut objects = doc.hit_objects().unwrap();
        let mut points = doc.timing_points().unwrap();
        let tail = tl
            .edges
            .iter()
            .position(|e| e.kind == EdgeKind::SliderTail)
            .unwrap();
        apply_hits(
            &tl,
            &mut objects,
            &mut points,
            &[WrittenHit::muted(tail, &hs_core::SliderEndMute::default())],
            &[],
            SampleSet::Normal,
        );
        assert_eq!(points.len(), 2);
        assert_eq!(points[1].serialize(), "250,-100,4,2,7,5,0,0");
    }

    #[test]
    fn reset_edge_clears_additions_and_uses_the_skin_index() {
        let doc = OsuDocument::parse(
            &MAP.replace("1,0,0:0:0:0:", "1,10,3:1:4:30:")
                .replace("0,500,4,2,0,70,1,0", "0,500,4,2,6,70,1,0"),
        );
        let tl = DiffTimeline::from_document(&doc).unwrap();
        let mut objects = doc.hit_objects().unwrap();
        let mut points = doc.timing_points().unwrap();
        apply_hits(
            &tl,
            &mut objects,
            &mut points,
            &[WrittenHit::reset(0)],
            &[],
            SampleSet::Normal,
        );
        assert_eq!(objects[0].serialize(), "256,192,1000,1,0,0:0:0:0:");
        // Index back to 0 (skin), set and volume untouched.
        assert_eq!(points[1].serialize(), "1000,-100,4,2,0,70,0,0");
    }

    /// Index 7 holds a custom `drum-hitclap` (the snare) and, optionally, a custom
    /// `soft-hitnormal`.
    fn schema_7(soft_hitnormal: bool) -> Vec<CustomIndex> {
        let file = |path: &str| {
            std::collections::BTreeSet::from([SourceMix {
                source: Source::File {
                    path: path.into(),
                    fx: None,
                },
                gain_pct: 100,
            }])
        };
        let mut slots =
            std::collections::BTreeMap::from([("drum-hitclap".to_owned(), file("snare.wav"))]);
        if soft_hitnormal {
            slots.insert("soft-hitnormal".to_owned(), file("kick.wav"));
        }
        vec![CustomIndex {
            index: Some(7),
            slots,
        }]
    }

    fn snare(edge: usize) -> WrittenHit {
        WrittenHit {
            edge,
            normal_set: SampleSet::Soft,
            addition_set: SampleSet::Drum,
            whistle: false,
            finish: false,
            clap: true,
            index: Some(7),
            volume: Some(80),
            reset: false,
        }
    }

    /// A snare at 1000 on index 7, then an empty circle at 1500.
    fn snare_then_empty(
        schema: &[CustomIndex],
        redline: &str,
    ) -> (Vec<HitObject>, Vec<TimingPoint>) {
        let doc = OsuDocument::parse(&MAP.replace("0,500,4,2,0,70,1,0", redline).replace(
            "256,192,1000,1,0,0:0:0:0:\n",
            "256,192,1000,1,0,0:0:0:0:\n256,192,1500,1,8,0:0:0:0:\n",
        ));
        let tl = DiffTimeline::from_document(&doc).unwrap();
        let mut objects = doc.hit_objects().unwrap();
        let mut points = doc.timing_points().unwrap();
        apply_hits(
            &tl,
            &mut objects,
            &mut points,
            &[snare(0), WrittenHit::reset(1)],
            schema,
            SampleSet::Normal,
        );
        (objects, points)
    }

    fn lines(points: &[TimingPoint]) -> Vec<String> {
        points.iter().map(TimingPoint::serialize).collect()
    }

    #[test]
    fn a_reset_between_two_hits_on_one_index_keeps_the_later_hit_on_it() {
        // The Mahi export: two snares on index 7 with an empty circle between them. The
        // second snare's greenline changes nothing at first, so the merge leaves it out;
        // the empty circle then goes back to index 0 (index 7 has its own
        // soft-hitnormal), and the second snare must not inherit that.
        let doc = OsuDocument::parse(&MAP.replace(
            "256,192,1000,1,0,0:0:0:0:
",
            "256,192,1000,1,0,0:0:0:0:
256,192,1500,1,8,0:0:0:0:
256,192,2000,1,0,0:0:0:0:
",
        ));
        let tl = DiffTimeline::from_document(&doc).unwrap();
        let mut objects = doc.hit_objects().unwrap();
        let mut points = doc.timing_points().unwrap();
        let hits = [snare(0), WrittenHit::reset(1), snare(2)];
        apply_hits(
            &tl,
            &mut objects,
            &mut points,
            &hits,
            &schema_7(true),
            SampleSet::Normal,
        );
        let lines: Vec<_> = points.iter().map(TimingPoint::serialize).collect();
        assert_eq!(
            lines,
            vec![
                "0,500,4,2,0,70,1,0",
                "1000,-100,4,2,7,80,0,0",
                "1500,-100,4,2,0,80,0,0",
                "2000,-100,4,2,7,80,0,0",
            ]
        );
    }

    #[test]
    fn reset_keeps_a_custom_index_that_has_no_file_for_its_hitnormal() {
        // D-81: index 7 has no soft-hitnormal7, so the empty circle plays the skin's
        // soft-hitnormal at index 7 as well. No greenline back to index 0.
        let (objects, points) = snare_then_empty(&schema_7(false), "0,500,4,2,0,70,1,0");
        assert_eq!(objects[1].serialize(), "256,192,1500,1,0,0:0:0:0:");
        assert_eq!(
            lines(&points),
            ["0,500,4,2,0,70,1,0", "1000,-100,4,2,7,80,0,0"]
        );
    }

    #[test]
    fn reset_goes_back_to_the_skin_when_the_index_customises_its_hitnormal() {
        let (_, points) = snare_then_empty(&schema_7(true), "0,500,4,2,0,70,1,0");
        assert_eq!(
            lines(&points),
            [
                "0,500,4,2,0,70,1,0",
                "1000,-100,4,2,7,80,0,0",
                "1500,-100,4,2,0,80,0,0"
            ]
        );
    }

    #[test]
    fn reset_decides_by_the_set_it_will_play() {
        // The redline is Normal, so the empty circle plays normal-hitnormal: a custom
        // soft-hitnormal7 is no reason to leave index 7.
        let (_, points) = snare_then_empty(&schema_7(true), "0,500,4,1,0,70,1,0");
        assert_eq!(
            lines(&points),
            ["0,500,4,1,0,70,1,0", "1000,-100,4,1,7,80,0,0"]
        );
    }

    #[test]
    fn reset_never_keeps_an_index_the_export_does_not_write() {
        // The mapper's own index 6 may have any file, so the reset goes back to 0.
        let doc = OsuDocument::parse(&MAP.replace("0,500,4,2,0,70,1,0", "0,500,4,2,6,70,1,0"));
        let tl = DiffTimeline::from_document(&doc).unwrap();
        let mut objects = doc.hit_objects().unwrap();
        let mut points = doc.timing_points().unwrap();
        apply_hits(
            &tl,
            &mut objects,
            &mut points,
            &[WrittenHit::reset(0)],
            &schema_7(false),
            SampleSet::Normal,
        );
        assert_eq!(points[1].serialize(), "1000,-100,4,2,0,70,0,0");
    }

    #[test]
    fn a_reset_slider_head_leaves_an_index_with_a_custom_slider_body() {
        let doc = OsuDocument::parse(
            "osu file format v14\n\n[Difficulty]\nSliderMultiplier:1\nSliderTickRate:1\n\n[TimingPoints]\n0,500,4,2,0,70,1,0\n\n[HitObjects]\n256,192,1000,1,0,0:0:0:0:\n0,0,1500,2,0,L|50:0,1,50,0|0,0:0|0:0,0:0:0:0:\n",
        );
        let tl = DiffTimeline::from_document(&doc).unwrap();
        let head = tl
            .edges
            .iter()
            .position(|e| e.kind == EdgeKind::SliderHead)
            .unwrap();
        let mut schema = schema_7(true);
        let slide = schema[0].slots.remove("soft-hitnormal").unwrap();
        schema[0].slots.insert("soft-sliderslide".to_owned(), slide);
        let mut objects = doc.hit_objects().unwrap();
        let mut points = doc.timing_points().unwrap();
        apply_hits(
            &tl,
            &mut objects,
            &mut points,
            &[snare(0), WrittenHit::reset(head)],
            &schema,
            SampleSet::Normal,
        );
        assert_eq!(points.last().unwrap().serialize(), "1500,-100,4,2,0,80,0,0");
    }

    #[test]
    fn greenline_just_after_the_object_cannot_override_the_hit() {
        // A greenline 4 ms after the circle is outside the 2 ms merge window but inside
        // stable's 5 ms lookahead.
        let doc = OsuDocument::parse(&MAP.replace(
            "0,500,4,2,0,70,1,0",
            "0,500,4,2,0,70,1,0\n1004,-100,4,1,9,20,0,0",
        ));
        let tl = DiffTimeline::from_document(&doc).unwrap();
        let mut objects = doc.hit_objects().unwrap();
        let mut points = doc.timing_points().unwrap();
        apply_hits(
            &tl,
            &mut objects,
            &mut points,
            &[WrittenHit {
                edge: 0,
                normal_set: SampleSet::Drum,
                addition_set: SampleSet::Drum,
                whistle: false,
                finish: false,
                clap: false,
                index: Some(2),
                volume: Some(80),
                reset: false,
            }],
            &[],
            SampleSet::Normal,
        );
        let late = points.iter().find(|p| p.time == 1004.0).unwrap();
        // Index and volume follow the hit; the set stays the mapper's (D-79), which the
        // circle's own drum sets override anyway.
        assert_eq!(
            (late.sample_set, late.sample_index, late.volume),
            (SampleSet::Normal, 2, 80)
        );
        assert_eq!(objects[0].serialize(), "256,192,1000,1,0,3:3:0:0:");
    }

    #[test]
    fn hit_greenlines_keep_the_difficultys_sample_set() {
        // D-79: a drum hit must not turn the soft greenline into drum, or every Auto
        // field after it (empty objects, slider slides, ticks) would play drum too.
        let doc = OsuDocument::parse(MAP);
        let tl = DiffTimeline::from_document(&doc).unwrap();
        let mut objects = doc.hit_objects().unwrap();
        let mut points = doc.timing_points().unwrap();
        apply_hits(
            &tl,
            &mut objects,
            &mut points,
            &[WrittenHit {
                edge: 0,
                normal_set: SampleSet::Drum,
                addition_set: SampleSet::Normal,
                whistle: true,
                finish: false,
                clap: false,
                index: Some(4),
                volume: Some(90),
                reset: false,
            }],
            &[],
            SampleSet::Normal,
        );
        assert_eq!(objects[0].serialize(), "256,192,1000,1,2,3:1:0:0:");
        assert_eq!(points[1].serialize(), "1000,-100,4,2,4,90,0,0");
    }
}
