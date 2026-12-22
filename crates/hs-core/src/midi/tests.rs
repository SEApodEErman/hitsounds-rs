//! Synthetic MIDI only (CLAUDE.md): files are written by `midly` or by hand here.

use super::*;
use crate::Ms;
use crate::projection::Redline;
use midly::num::{u4, u7, u15, u24, u28};
use midly::{Format, Header, MetaMessage, MidiMessage, Smf, TrackEvent, TrackEventKind};

pub(crate) type Event = (u32, TrackEventKind<'static>);

pub(crate) fn on(channel: u8, key: u8, vel: u8) -> TrackEventKind<'static> {
    TrackEventKind::Midi {
        channel: u4::new(channel - 1),
        message: MidiMessage::NoteOn {
            key: u7::new(key),
            vel: u7::new(vel),
        },
    }
}

pub(crate) fn off(channel: u8, key: u8) -> TrackEventKind<'static> {
    TrackEventKind::Midi {
        channel: u4::new(channel - 1),
        message: MidiMessage::NoteOff {
            key: u7::new(key),
            vel: u7::new(0),
        },
    }
}

pub(crate) fn tempo(us: u32) -> TrackEventKind<'static> {
    TrackEventKind::Meta(MetaMessage::Tempo(u24::new(us)))
}

fn program(channel: u8, program: u8) -> TrackEventKind<'static> {
    TrackEventKind::Midi {
        channel: u4::new(channel - 1),
        message: MidiMessage::ProgramChange {
            program: u7::new(program),
        },
    }
}

/// A file from tracks of (delta ticks, event); each track gets its end-of-track.
pub(crate) fn file(format: Format, timing: midly::Timing, tracks: Vec<Vec<Event>>) -> Vec<u8> {
    let tracks = tracks
        .into_iter()
        .map(|events| {
            let mut track: Vec<TrackEvent<'static>> = events
                .into_iter()
                .map(|(delta, kind)| TrackEvent {
                    delta: u28::new(delta),
                    kind,
                })
                .collect();
            track.push(TrackEvent {
                delta: u28::new(0),
                kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
            });
            track
        })
        .collect();
    let smf = Smf {
        header: Header::new(format, timing),
        tracks,
    };
    let mut bytes = Vec::new();
    smf.write_std(&mut bytes).unwrap();
    bytes
}

pub(crate) fn ppq480(tracks: Vec<Vec<Event>>) -> Vec<u8> {
    file(
        Format::Parallel,
        midly::Timing::Metrical(u15::new(480)),
        tracks,
    )
}

fn starts_ms(midi: &Midi) -> Vec<f64> {
    midi.notes.iter().map(|n| midi.ms(n.start)).collect()
}

#[test]
fn tempo_from_a_conductor_track_applies_after_120_bpm() {
    // The first tempo event comes at tick 960: two beats of the default 120 BPM first.
    let conductor = vec![(960, tempo(1_000_000))];
    let notes = vec![
        (0, on(1, 60, 100)),
        (240, off(1, 60)),
        (240, on(1, 62, 100)),
        (240, off(1, 62)),
        (240, on(1, 64, 100)),
        (240, off(1, 64)),
        (240, on(1, 65, 100)),
        (240, off(1, 65)),
    ];
    let midi = Midi::parse(&ppq480(vec![conductor, notes])).unwrap();
    assert_eq!(midi.format, 1);
    assert_eq!(midi.tempo, [(0, DEFAULT_TEMPO), (960, 1_000_000)]);
    assert_eq!(starts_ms(&midi), [0.0, 500.0, 1000.0, 2000.0]);
    assert_eq!(midi.tracks[1].notes, 4);
    assert_eq!(midi.length_ms(), 2500.0);
}

#[test]
fn smpte_files_convert_straight_to_ms_and_refuse_map_timing() {
    let notes = vec![(500, on(1, 60, 100)), (100, off(1, 60))];
    let bytes = file(
        Format::SingleTrack,
        midly::Timing::Timecode(midly::Fps::Fps25, 40),
        vec![notes],
    );
    let midi = Midi::parse(&bytes).unwrap();
    assert_eq!(starts_ms(&midi), [500.0]);
    assert_eq!(midi.tick_of(1, 1), None);
    let settings = ImportSettings {
        timing: Timing {
            mode: TimingMode::Map,
            ..Timing::default()
        },
        ..ImportSettings::new(15.0)
    };
    assert_eq!(
        import(&midi, &settings, &BTreeMap::new(), &[], &[], 10_000.0),
        Err(MidiError::SmpteMapTiming)
    );
}

#[test]
fn running_status_and_velocity_zero_end_notes() {
    #[rustfmt::skip]
    let bytes: Vec<u8> = [
        &b"MThd"[..], &[0, 0, 0, 6, 0, 0, 0, 1, 0, 96],
        b"MTrk", &[0, 0, 0, 17],
        // Note on C4, then running status: C4 velocity 0 (off), D4 on, D4 velocity 0.
        &[0x00, 0x90, 60, 100, 0x60, 60, 0, 0x00, 62, 80, 0x60, 62, 0],
        &[0x00, 0xFF, 0x2F, 0x00],
    ]
    .concat();
    let midi = Midi::parse(&bytes).unwrap();
    let notes: Vec<_> = midi
        .notes
        .iter()
        .map(|n| (n.key, n.velocity, n.start, n.end))
        .collect();
    assert_eq!(notes, [(60, 100, 0, 96), (62, 80, 96, 192)]);
}

#[test]
fn same_key_notes_pair_first_in_first_out_and_unreleased_notes_end_with_their_track() {
    let notes = vec![
        (0, on(1, 60, 100)),
        (100, on(1, 60, 90)),
        (100, off(1, 60)),
        (100, off(1, 60)),
        (0, on(1, 67, 50)),
        (660, (TrackEventKind::Meta(MetaMessage::Text(b"end")))),
    ];
    let midi = Midi::parse(&ppq480(vec![notes])).unwrap();
    let pairs: Vec<_> = midi
        .notes
        .iter()
        .map(|n| (n.key, n.velocity, n.start, n.end))
        .collect();
    assert_eq!(
        pairs,
        [(60, 100, 0, 200), (60, 90, 100, 300), (67, 50, 300, 960)]
    );
}

#[test]
fn format_2_is_refused() {
    let bytes = file(
        Format::Sequential,
        midly::Timing::Metrical(u15::new(480)),
        vec![vec![], vec![]],
    );
    assert_eq!(Midi::parse(&bytes), Err(MidiError::Format2));
    assert!(matches!(Midi::parse(b"not midi"), Err(MidiError::Parse(_))));
}

#[test]
fn bars_and_beats_count_through_time_signatures() {
    let three_four = TrackEventKind::Meta(MetaMessage::TimeSignature(3, 2, 24, 8));
    let midi = Midi::parse(&ppq480(vec![vec![(3840, three_four)]])).unwrap();
    assert_eq!(midi.signatures, [(0, 4, 4), (3840, 3, 4)]);
    assert_eq!(midi.tick_of(1, 1), Some(0));
    assert_eq!(midi.tick_of(2, 3), Some(1920 + 960));
    assert_eq!(midi.tick_of(3, 1), Some(3840));
    assert_eq!(
        midi.tick_of(4, 2),
        Some(3840 + 1440 + 480),
        "3/4 from bar 3"
    );
}

/// Drums on channel 10 (Kick 36 and Hand Clap 39) and a piano on channel 1.
fn band() -> Midi {
    let drums = vec![
        (0, on(10, 36, 100)),
        (10, off(10, 36)),
        (230, on(10, 39, 60)),
        (10, off(10, 39)),
    ];
    let piano = vec![
        (0, program(1, 4)),
        (0, on(1, 60, 127)),
        (480, off(1, 60)),
        (0, on(1, 64, 64)),
        (240, off(1, 64)),
    ];
    Midi::parse(&ppq480(vec![drums, piano])).unwrap()
}

#[test]
fn sources_split_drums_by_key_and_instruments_by_program() {
    let midi = band();
    let rows: Vec<_> = midi
        .sources(&BTreeSet::new())
        .into_iter()
        .map(|r| (r.key, r.name, r.notes, r.velocity, r.keys))
        .collect();
    assert_eq!(
        rows,
        [
            (
                SourceKey::Drum {
                    track: 1,
                    channel: 10,
                    key: 36
                },
                "Bass Drum".into(),
                1,
                (100, 100),
                (36, 36)
            ),
            (
                SourceKey::Drum {
                    track: 1,
                    channel: 10,
                    key: 39
                },
                "Hand Clap".into(),
                1,
                (60, 60),
                (39, 39)
            ),
            (
                SourceKey::Instrument {
                    track: 2,
                    channel: 1,
                    bank: 0,
                    program: 4
                },
                "Track 2 · Electric Piano 1".into(),
                2,
                (64, 127),
                (60, 64)
            ),
        ]
    );
    // A track switched to Drums splits into one row per key.
    let rows = midi.sources(&BTreeSet::from([2]));
    assert_eq!(rows.len(), 4);
    assert!(rows.iter().all(|r| r.key.is_drum()));
    // Source keys are stored in links as the draft's plain objects (keysounds.md §12.15).
    let json = serde_json::to_value(SourceKey::Drum {
        track: 1,
        channel: 10,
        key: 36,
    })
    .unwrap();
    assert_eq!(
        json,
        serde_json::json!({ "track": 1, "channel": 10, "key": 36 })
    );
    let back: SourceKey = serde_json::from_value(
        serde_json::json!({ "track": 2, "channel": 1, "bank": 0, "program": 4 }),
    )
    .unwrap();
    assert!(!back.is_drum());
}

fn map_all(midi: &Midi, settings: &ImportSettings) -> BTreeMap<SourceKey, Target> {
    midi.sources(&settings.drum_tracks)
        .iter()
        .enumerate()
        .map(|(i, row)| (row.key, Target::New(i)))
        .collect()
}

fn run(midi: &Midi, settings: &ImportSettings, lines: &[Redline]) -> ImportOutcome {
    let mapping = map_all(midi, settings);
    let priority: Vec<Dest> = (0..mapping.len()).map(Dest::New).collect();
    import(midi, settings, &mapping, &priority, lines, 60_000.0).unwrap()
}

type Row = (Dest, Ms, Option<(u8, Ms, f32)>);

fn items(outcome: &ImportOutcome) -> Vec<Row> {
    outcome
        .items
        .iter()
        .map(|i| {
            (
                i.dest,
                i.time,
                i.note
                    .map(|n| (n.key, n.length, (n.volume * 100.0).round() / 100.0)),
            )
        })
        .collect()
}

#[test]
fn absolute_timing_offsets_scales_velocity_and_drops_notes_outside_the_song() {
    let midi = band();
    let mut settings = ImportSettings::new(0.0);
    settings.snap.enabled = false;
    settings.timing.offset_ms = 100.0;
    let out = run(&midi, &settings, &[]);
    assert_eq!(
        items(&out),
        [
            (Dest::New(0), 100, None),
            (Dest::New(1), 350, None),
            (Dest::New(2), 100, Some((60, 500, 1.0))),
            (Dest::New(2), 600, Some((64, 250, 0.5))),
        ]
    );
    assert_eq!(
        (out.summary.hits, out.summary.notes, out.summary.mapped),
        (2, 2, 4)
    );
    // Without scaling the volume is velocity / 127; the loudest is already 127 here,
    // so try a quieter file by skipping the loud note.
    settings.scale_velocity = false;
    settings.timing.offset_ms = -200.0;
    let out = run(&midi, &settings, &[]);
    assert_eq!(
        out.summary.outside_song, 2,
        "the kick and the first piano note start before 0 ms"
    );
    assert_eq!(items(&out)[0], (Dest::New(1), 50, None));
}

/// One tick is one ms at the default 120 BPM.
fn ppq500(tracks: Vec<Vec<Event>>) -> Vec<u8> {
    file(
        Format::Parallel,
        midly::Timing::Metrical(u15::new(500)),
        tracks,
    )
}

#[test]
fn snap_takes_the_nearest_tick_within_the_tolerance_and_ties_go_coarse() {
    // 120 BPM: 1/1 ticks every 500 ms, 1/16 every 31.25 ms.
    let notes = vec![
        (0, on(1, 60, 100)),
        (10, off(1, 60)),
        // 497 ms: 3 ms before the beat at 500.
        (487, on(1, 62, 100)),
        (10, off(1, 62)),
        // 1015 ms: 15 ms past a beat and 16 ms before the next 1/16 tick.
        (508, on(1, 64, 100)),
        (10, off(1, 64)),
    ];
    let midi = Midi::parse(&ppq500(vec![notes])).unwrap();
    let out = run(&midi, &ImportSettings::new(0.0), &[]);
    let times: Vec<Ms> = out.items.iter().map(|i| i.time).collect();
    assert_eq!(times, [0, 500, 1015], "within 5 ms snaps; further stays");
    assert_eq!(out.summary.off_grid, 1);
    let mut wide = ImportSettings::new(0.0);
    wide.snap.tolerance_ms = 20.0;
    assert_eq!(run(&midi, &wide, &[]).items[2].time, 1000);
    // A tick shared by 1/1 and 1/4 counts as 1/1 and the snap picks it.
    let grid = crate::grid::BeatGrid::default();
    assert_eq!(
        grid.snap_within(498.0, &crate::grid::DIVISORS, 5.0),
        Some((500.0, 1))
    );
}

#[test]
fn a_snapped_note_truncates_like_an_object_on_that_tick() {
    // 1167 ms snaps to the 1/3 tick at 1166.67, where stable keeps an object at 1166
    // (D-171). Off the grid, a note still rounds to the nearest ms.
    let notes = vec![(1167, on(1, 60, 100)), (10, off(1, 60))];
    let midi = Midi::parse(&ppq500(vec![notes])).unwrap();
    assert_eq!(
        run(&midi, &ImportSettings::new(0.0), &[]).items[0].time,
        1166
    );
    let mut free = ImportSettings::new(0.0);
    free.snap.enabled = false;
    assert_eq!(run(&midi, &free, &[]).items[0].time, 1167);
}

/// A kick on channel 10 at 12 ms; a piano chord rolled over 0, 6 and 12 ms ending at
/// 512; a flam on key 72 at 988 and 992; and a note at 1008, 20 ms after the flam.
fn rolled() -> Midi {
    let drums = vec![(12, on(10, 36, 100)), (10, off(10, 36))];
    let piano = vec![
        (0, on(1, 60, 100)),
        (6, on(1, 64, 110)),
        (6, on(1, 67, 90)),
        (500, off(1, 60)),
        (0, off(1, 64)),
        (0, off(1, 67)),
        (476, on(1, 72, 40)),
        (4, off(1, 72)),
        (0, on(1, 72, 120)),
        (16, on(1, 74, 100)),
        (10, off(1, 74)),
        (74, off(1, 72)),
    ];
    Midi::parse(&ppq500(vec![drums, piano])).unwrap()
}

#[test]
fn grouping_puts_a_rolled_chord_on_the_highest_priority_note_and_merges_duplicates() {
    let midi = rolled();
    let mut settings = ImportSettings::new(15.0);
    settings.snap.enabled = false;
    settings.scale_velocity = false;
    let mapping = map_all(&midi, &settings);
    let kick = Dest::New(0);
    let piano = Dest::New(1);
    // The piano is above the kick in the rack.
    let out = import(&midi, &settings, &mapping, &[piano, kick], &[], 60_000.0).unwrap();
    let times = |dest: Dest| -> Vec<Ms> {
        out.items
            .iter()
            .filter(|i| i.dest == dest)
            .map(|i| i.time)
            .collect()
    };
    assert_eq!(times(kick), [0], "the kick joins the piano's chord at 0 ms");
    let note = |i: &ImportItem| i.note.unwrap();
    let chord: Vec<_> = out
        .items
        .iter()
        .filter(|i| i.dest == piano && i.time < 100)
        .map(|i| (note(i).key, note(i).length, i.grouped))
        .collect();
    // A moved note keeps its end time: all three ended at 512.
    assert_eq!(chord, [(60, 512, false), (64, 512, true), (67, 512, true)]);
    // The flam merges, keeping the louder volume and the longer length (992 to 1092).
    let flam: Vec<_> = out
        .items
        .iter()
        .filter(|i| i.note.is_some_and(|n| n.key == 72))
        .map(|i| (i.time, note(i).length, (note(i).volume * 127.0).round()))
        .collect();
    assert_eq!(flam, [(988, 104, 120.0)]);
    assert_eq!(out.summary.merged, 1);
    // 20 ms after the flam is past the 15 ms leniency.
    assert!(
        out.items
            .iter()
            .any(|i| i.time == 1008 && note(i).key == 74)
    );
    assert_eq!(out.summary.chords_grouped, 2);
    assert_eq!(out.summary.widest_ms, 12.0);

    // With the kick first in the rack, its time decides.
    let out = import(&midi, &settings, &mapping, &[kick, piano], &[], 60_000.0).unwrap();
    assert!(
        out.items
            .iter()
            .filter(|i| i.time < 100)
            .all(|i| i.time == 12)
    );

    // Leniency 0 changes nothing.
    settings.grouping_leniency_ms = 0.0;
    let out = import(&midi, &settings, &mapping, &[piano, kick], &[], 60_000.0).unwrap();
    assert_eq!(out.summary.chords_grouped, 0);
    let early: Vec<Ms> = out
        .items
        .iter()
        .filter(|i| i.time < 100)
        .map(|i| i.time)
        .collect();
    assert_eq!(early, [12, 0, 6, 12]);
}

#[test]
fn a_group_snaps_as_one_unit() {
    let midi = rolled();
    let mut settings = ImportSettings::new(15.0);
    // The kick (first by mapping order) lands at 502 and decides the group, which
    // snaps to the beat at 500 as a whole, notes 12 ms earlier included.
    settings.timing.offset_ms = 490.0;
    let out = run(&midi, &settings, &[]);
    let first: BTreeSet<Ms> = out
        .items
        .iter()
        .filter(|i| i.time < 700)
        .map(|i| i.time)
        .collect();
    assert_eq!(first, BTreeSet::from([500]), "{:?}", items(&out));
    assert_eq!(
        out.summary.off_grid, 2,
        "the flam (1478 ms) finds no tick within 5 ms"
    );
}

#[test]
fn map_timing_lays_quarter_notes_on_the_red_lines() {
    // The MIDI has 60 BPM (1 s quarters) but the map is 120 BPM from 1000 ms, then a
    // red line on beat 4 at 2500 ms going to 150 BPM, then one off the beat.
    let notes = vec![
        (0, on(1, 60, 100)),
        (480, off(1, 60)),
        (960, on(1, 62, 100)),
        (480, off(1, 62)),
        (0, on(1, 64, 100)),
        (480, off(1, 64)),
    ];
    let midi = Midi::parse(&ppq480(vec![vec![(0, tempo(1_000_000))], notes])).unwrap();
    let lines = [
        Redline {
            time: 1000.0,
            beat_length: 500.0,
            meter: 4,
        },
        Redline {
            time: 2500.0,
            beat_length: 400.0,
            meter: 4,
        },
        Redline {
            time: 4130.0,
            beat_length: 400.0,
            meter: 4,
        },
    ];
    let mut settings = ImportSettings::new(0.0);
    settings.snap.enabled = false;
    settings.timing = Timing {
        mode: TimingMode::Map,
        offset_ms: 0.0,
        anchor: Anchor {
            bar: 1,
            beat: 1,
            ms: 1000.0,
        },
    };
    let out = run(&midi, &settings, &lines);
    let notes: Vec<_> = out
        .items
        .iter()
        .map(|i| (i.time, i.note.unwrap().length))
        .collect();
    // Beat 0 at 1000; beat 3 at 2500 (the red line); beat 4 at 2900, 400 ms long.
    assert_eq!(notes, [(1000, 500), (2500, 400), (2900, 400)]);
    // 4130 ms is beat 7.075 from the anchor (within 0.1 of beat 7), so it counts as on the beat.
    assert!(out.summary.off_beat.is_empty());
    let lines = [
        lines[0],
        lines[1],
        Redline {
            time: 4200.0,
            beat_length: 400.0,
            meter: 4,
        },
    ];
    let out = run(&midi, &settings, &lines);
    assert_eq!(out.summary.off_beat, [4200.0], "4200 ms is beat 7.25");
    // Before the anchor, beats count backwards with the first red line's length.
    settings.timing.anchor = Anchor {
        bar: 1,
        beat: 3,
        ms: 2000.0,
    };
    let out = run(&midi, &settings, &lines);
    assert_eq!(out.items[0].time, 1000, "two beats before 2000 ms");
}

#[test]
fn a_grouped_chord_matches_its_object_in_a_difficulty_with_nothing_orphaned() {
    use crate::projection::{DiffTimeline, Edge, EdgeKind, Warning, project};
    use crate::{Channel, DiffProfile, Project};
    let midi = rolled();
    let mut settings = ImportSettings::new(15.0);
    settings.snap.enabled = false;
    let mapping = map_all(&midi, &settings);
    let out = import(
        &midi,
        &settings,
        &mapping,
        &[Dest::New(1), Dest::New(0)],
        &[],
        600.0,
    )
    .unwrap();
    let mut p = Project::new("Synthetic", "mapset");
    let mut piano = Channel::instrument(0, "Piano", None);
    piano.add_notes(out.items.iter().filter_map(|i| i.note));
    p.add_channel(piano);
    let diff = DiffProfile::new("hard.osu", "Hard");
    let edge = Edge {
        time: 0,
        kind: EdgeKind::Circle,
        object: 0,
        edge: 0,
        slides: 0,
        object_duration_ms: 0.0,
        point_set: osu_format::SampleSet::Auto,
        combo_number: 1,
    };
    let timeline = DiffTimeline {
        edges: vec![edge],
        ..DiffTimeline::default()
    };
    let projection = project(&p, &diff, &timeline);
    assert!(
        !projection
            .warnings
            .iter()
            .any(|w| matches!(w, Warning::Orphaned { .. })),
        "{:?}",
        projection.warnings
    );
    // Without grouping, the notes at 6 and 12 ms miss the object's 5 ms window.
    settings.grouping_leniency_ms = 0.0;
    let out = import(
        &midi,
        &settings,
        &mapping,
        &[Dest::New(1), Dest::New(0)],
        &[],
        600.0,
    )
    .unwrap();
    let mut p = Project::new("Synthetic", "mapset");
    let mut piano = Channel::instrument(0, "Piano", None);
    piano.add_notes(out.items.iter().filter_map(|i| i.note));
    p.add_channel(piano);
    let projection = project(&p, &diff, &timeline);
    assert!(
        projection
            .warnings
            .iter()
            .any(|w| matches!(w, Warning::Orphaned { .. }))
    );
}
