use super::*;
use crate::DiffProfile;
use crate::channel::ROW_HEIGHTS;

#[test]
fn a_format_4_set_export_replays_its_addition_only_normal() {
    // D-202: a recovery journal written before format 5 still sets the default
    // hitnormal's source, and leaves nothing legacy behind.
    let mut export = serde_json::to_value(crate::project::ExportSettings::default()).unwrap();
    export["addition_only_normal"] = "skin_soft".into();
    let json = serde_json::json!({ "type": "set_export", "export": export });
    let edit: Edit = serde_json::from_value(json).unwrap();
    let mut project = Project::new("Journal", "mapset");
    project.apply(&edit).unwrap();
    assert_eq!(
        project.export.default_hitnormal.source,
        crate::DefaultHitnormalSource::SkinSoft
    );
    assert_eq!(project.export.legacy_addition_only_normal, None);
}

fn props(name: &str, set: SampleSet, sound: Hitsound) -> ChannelProps {
    ChannelProps {
        name: name.into(),
        color: "#ffffff".into(),
        sample_set: set,
        hitsound: sound,
        sample: SampleSource::SkinDefault,
        volume: 1.0,
        sample_fx: crate::SampleFx::default(),
        stacked: Default::default(),
        kind: ChannelKind::Sample,
        instrument: None,
    }
}

fn project() -> Project {
    let mut p = Project::new("t", ".");
    p.apply(&Edit::AddChannel {
        props: props("Kick", SampleSet::Drum, Hitsound::Normal),
        index: None,
        events: vec![],
        notes: vec![],
    })
    .unwrap();
    p.apply(&Edit::AddChannel {
        props: props("Snare", SampleSet::Drum, Hitsound::Clap),
        index: None,
        events: vec![],
        notes: vec![],
    })
    .unwrap();
    p.diffs.push(DiffProfile::new("hard.osu", "Hard"));
    p
}

#[test]
fn base_events_add_move_remove() {
    let mut p = project();
    p.apply(&Edit::AddEvents {
        diff: None,
        events: vec![(1, 1000), (1, 1500), (2, 1250)],
    })
    .unwrap();
    p.apply(&Edit::MoveEvents {
        diff: None,
        events: vec![(1, 1000), (1, 1500)],
        delta: 500,
        rows: 0,
    })
    .unwrap();
    assert_eq!(p.channels[0].events, vec![1500, 2000]);
    p.apply(&Edit::RemoveEvents {
        diff: None,
        events: vec![(2, 1250)],
    })
    .unwrap();
    assert!(p.channels[1].events.is_empty());
}

#[test]
fn events_move_to_another_channel() {
    let mut p = project();
    p.apply(&Edit::AddEvents {
        diff: None,
        events: vec![(1, 1000), (1, 1500), (2, 1250)],
    })
    .unwrap();
    // Kick events placed by mistake go one row down to Snare, and a beat later.
    p.apply(&Edit::MoveEvents {
        diff: None,
        events: vec![(1, 1000), (1, 1500)],
        delta: 0,
        rows: 1,
    })
    .unwrap();
    assert!(p.channels[0].events.is_empty());
    assert_eq!(p.channels[1].events, vec![1000, 1250, 1500]);
    // Off the end of the channel list: rejected and nothing changes.
    let before = p.clone();
    let err = p
        .apply(&Edit::MoveEvents {
            diff: None,
            events: vec![(2, 1000)],
            delta: 0,
            rows: 1,
        })
        .unwrap_err();
    assert_eq!(err, EditError::ChannelOutOfRange);
    assert_eq!(p, before);
}

#[test]
fn diff_events_move_across_channels_as_overrides() {
    let mut p = project();
    p.apply(&Edit::AddEvents {
        diff: None,
        events: vec![(2, 1000)],
    })
    .unwrap();
    let diff = Some("hard.osu".to_string());
    p.apply(&Edit::MoveEvents {
        diff: diff.clone(),
        events: vec![(2, 1000)],
        delta: 10,
        rows: -1,
    })
    .unwrap();
    assert_eq!(
        p.channels[1].events,
        vec![1000],
        "the base layer is untouched"
    );
    let d = p.diff("hard.osu").unwrap();
    assert_eq!(d.apply_overrides(p.base_events()), vec![(1, 1010)]);
}

fn removed(channel: ChannelId, time: Ms) -> Override {
    Override::RemoveEvent { channel, time }
}

#[test]
fn a_hidden_base_hit_stays_hidden_when_it_moves() {
    // D-119: Hard hides the kick at 1000. Nudging it on the base layer must not
    // bring it back on Hard, and must not leave a removal at the old time.
    let mut p = project();
    p.apply(&Edit::AddEvents {
        diff: None,
        events: vec![(1, 1000), (1, 2000)],
    })
    .unwrap();
    p.apply(&Edit::RemoveEvents {
        diff: Some("hard.osu".into()),
        events: vec![(1, 1000)],
    })
    .unwrap();
    p.apply(&Edit::MoveEvents {
        diff: None,
        events: vec![(1, 1000)],
        delta: 10,
        rows: 0,
    })
    .unwrap();
    let d = p.diff("hard.osu").unwrap();
    assert_eq!(d.overrides, vec![removed(1, 1010)]);
    assert_eq!(d.apply_overrides(p.base_events()), vec![(1, 2000)]);
    // Moving it to another channel carries the removal there too.
    p.apply(&Edit::MoveEvents {
        diff: None,
        events: vec![(1, 1010)],
        delta: 0,
        rows: 1,
    })
    .unwrap();
    assert_eq!(
        p.diff("hard.osu").unwrap().overrides,
        vec![removed(2, 1010)]
    );
    // A hit placed later at the old time plays on Hard.
    p.apply(&Edit::AddEvents {
        diff: None,
        events: vec![(1, 1000)],
    })
    .unwrap();
    let d = p.diff("hard.osu").unwrap();
    assert_eq!(
        d.apply_overrides(p.base_events()),
        vec![(1, 1000), (1, 2000)]
    );
}

#[test]
fn a_shifted_run_keeps_each_removal_on_its_own_hit() {
    // Hits at 1000 and 1010 shift together by 10: the hidden one is now at 1010, and
    // the one that moved off 1010 to 1020 still plays.
    let mut p = project();
    p.apply(&Edit::AddEvents {
        diff: None,
        events: vec![(1, 1000), (1, 1010)],
    })
    .unwrap();
    p.apply(&Edit::RemoveEvents {
        diff: Some("hard.osu".into()),
        events: vec![(1, 1000)],
    })
    .unwrap();
    p.apply(&Edit::MoveEvents {
        diff: None,
        events: vec![(1, 1000), (1, 1010)],
        delta: 10,
        rows: 0,
    })
    .unwrap();
    let d = p.diff("hard.osu").unwrap();
    assert_eq!(d.overrides, vec![removed(1, 1010)]);
    assert_eq!(d.apply_overrides(p.base_events()), vec![(1, 1020)]);
}

#[test]
fn a_hidden_hit_landing_on_a_played_one_keeps_it_playing() {
    let hard = || Some("hard.osu".to_string());
    // Onto a base hit that stays: the two merge, and Hard keeps playing it.
    let mut p = project();
    p.apply(&Edit::AddEvents {
        diff: None,
        events: vec![(1, 1000), (1, 1010)],
    })
    .unwrap();
    p.apply(&Edit::RemoveEvents {
        diff: hard(),
        events: vec![(1, 1000)],
    })
    .unwrap();
    p.apply(&Edit::MoveEvents {
        diff: None,
        events: vec![(1, 1000)],
        delta: 10,
        rows: 0,
    })
    .unwrap();
    let d = p.diff("hard.osu").unwrap();
    assert!(d.overrides.is_empty());
    assert_eq!(d.apply_overrides(p.base_events()), vec![(1, 1010)]);

    // Onto Hard's own hit: that hit keeps playing.
    let mut p = project();
    p.apply(&Edit::AddEvents {
        diff: None,
        events: vec![(1, 1000)],
    })
    .unwrap();
    p.apply(&Edit::RemoveEvents {
        diff: hard(),
        events: vec![(1, 1000)],
    })
    .unwrap();
    p.apply(&Edit::AddEvents {
        diff: hard(),
        events: vec![(1, 1500)],
    })
    .unwrap();
    p.apply(&Edit::MoveEvents {
        diff: None,
        events: vec![(1, 1000)],
        delta: 500,
        rows: 0,
    })
    .unwrap();
    let d = p.diff("hard.osu").unwrap();
    assert_eq!(
        d.overrides,
        vec![Override::AddEvent {
            channel: 1,
            time: 1500
        }]
    );
    assert_eq!(d.apply_overrides(p.base_events()), vec![(1, 1500)]);

    // Onto another moved hit that Hard plays: it keeps playing.
    let mut p = project();
    p.apply(&Edit::AddEvents {
        diff: None,
        events: vec![(1, 1000), (2, 1000)],
    })
    .unwrap();
    p.apply(&Edit::RemoveEvents {
        diff: hard(),
        events: vec![(1, 1000)],
    })
    .unwrap();
    p.apply(&Edit::MoveEvents {
        diff: None,
        events: vec![(1, 1000)],
        delta: 0,
        rows: 1,
    })
    .unwrap();
    let d = p.diff("hard.osu").unwrap();
    assert!(d.overrides.is_empty());
    assert_eq!(d.apply_overrides(p.base_events()), vec![(2, 1000)]);
}

#[test]
fn deleting_a_base_hit_drops_its_removals() {
    let mut p = project();
    p.apply(&Edit::AddEvents {
        diff: None,
        events: vec![(1, 1000)],
    })
    .unwrap();
    p.apply(&Edit::RemoveEvents {
        diff: Some("hard.osu".into()),
        events: vec![(1, 1000)],
    })
    .unwrap();
    // Taken out and put back in one edit (as a paste does): still hidden.
    p.apply(&Edit::Batch {
        edits: vec![
            Edit::RemoveEvents {
                diff: None,
                events: vec![(1, 1000)],
            },
            Edit::AddEvents {
                diff: None,
                events: vec![(1, 1000)],
            },
        ],
    })
    .unwrap();
    assert_eq!(
        p.diff("hard.osu").unwrap().overrides,
        vec![removed(1, 1000)]
    );
    // Deleted: the removal goes, so a new hit there plays on Hard.
    p.apply(&Edit::RemoveEvents {
        diff: None,
        events: vec![(1, 1000)],
    })
    .unwrap();
    assert!(p.diff("hard.osu").unwrap().overrides.is_empty());
    p.apply(&Edit::AddEvents {
        diff: None,
        events: vec![(1, 1000)],
    })
    .unwrap();
    let d = p.diff("hard.osu").unwrap();
    assert_eq!(d.apply_overrides(p.base_events()), vec![(1, 1000)]);
}

#[test]
fn removals_of_absent_hits_and_removed_channels_are_left_alone() {
    let mut p = project();
    // A removal that hides nothing, as an older project can hold.
    p.apply(&Edit::AddOverride {
        file: "hard.osu".into(),
        value: removed(1, 3000),
    })
    .unwrap();
    p.apply(&Edit::AddEvents {
        diff: None,
        events: vec![(2, 1000)],
    })
    .unwrap();
    p.apply(&Edit::RemoveEvents {
        diff: Some("hard.osu".into()),
        events: vec![(2, 1000)],
    })
    .unwrap();
    p.apply(&Edit::AddEvents {
        diff: None,
        events: vec![(1, 500)],
    })
    .unwrap();
    assert_eq!(
        p.diff("hard.osu").unwrap().overrides,
        vec![removed(1, 3000), removed(2, 1000)]
    );
    // Removing the channel keeps its removals inert, for undo.
    p.apply(&Edit::RemoveChannel { id: 2 }).unwrap();
    assert_eq!(
        p.diff("hard.osu").unwrap().overrides,
        vec![removed(1, 3000), removed(2, 1000)]
    );
}

#[test]
fn volume_envelope_base_and_diff_override() {
    use crate::{Curve, VolumePoint};
    let mut p = project();
    let points = vec![
        VolumePoint {
            time: 2000,
            volume: 60,
            curve: Curve::Step,
        },
        VolumePoint {
            time: 0,
            volume: 100,
            curve: Curve::Linear,
        },
    ];
    p.apply(&Edit::SetVolume {
        diff: None,
        points: Some(points),
    })
    .unwrap();
    assert_eq!(
        p.volume.points.iter().map(|v| v.time).collect::<Vec<_>>(),
        vec![0, 2000],
        "sorted"
    );
    let hard = Some("hard.osu".to_string());
    assert_eq!(
        p.volume_for(p.diff("hard.osu")).at(1000.0),
        80.0,
        "diffs share the base"
    );
    p.apply(&Edit::SetVolume {
        diff: hard.clone(),
        points: Some(vec![VolumePoint {
            time: 0,
            volume: 50,
            curve: Curve::Step,
        }]),
    })
    .unwrap();
    assert_eq!(
        p.volume_for(p.diff("hard.osu")).at(1000.0),
        50.0,
        "the override replaces it"
    );
    p.apply(&Edit::SetVolume {
        diff: hard,
        points: None,
    })
    .unwrap();
    assert!(p.diff("hard.osu").unwrap().volume.is_none());
    p.apply(&Edit::SetVolume {
        diff: None,
        points: None,
    })
    .unwrap();
    assert!(p.volume.is_empty());
}

#[test]
fn failed_edit_leaves_project_untouched() {
    let mut p = project();
    let before = p.clone();
    let err = p
        .apply(&Edit::AddEvents {
            diff: None,
            events: vec![(1, 1000), (99, 1000)],
        })
        .unwrap_err();
    assert_eq!(err, EditError::NoChannel(99));
    assert_eq!(p, before);
}

#[test]
fn diff_events_become_overrides_and_cancel_out() {
    let mut p = project();
    p.apply(&Edit::AddEvents {
        diff: None,
        events: vec![(1, 1000)],
    })
    .unwrap();
    let hard = || Some("hard.osu".to_owned());

    // Removing a base event in the diff is a RemoveEvent override...
    p.apply(&Edit::RemoveEvents {
        diff: hard(),
        events: vec![(1, 1000)],
    })
    .unwrap();
    assert_eq!(
        p.diffs[0].overrides,
        vec![Override::RemoveEvent {
            channel: 1,
            time: 1000
        }]
    );
    // ...and adding it back cancels the override instead of stacking another.
    p.apply(&Edit::AddEvents {
        diff: hard(),
        events: vec![(1, 1000)],
    })
    .unwrap();
    assert!(p.diffs[0].overrides.is_empty());

    // A diff-only event is an AddEvent override, removed the same way.
    p.apply(&Edit::AddEvents {
        diff: hard(),
        events: vec![(2, 1250)],
    })
    .unwrap();
    assert_eq!(
        p.diffs[0].overrides,
        vec![Override::AddEvent {
            channel: 2,
            time: 1250
        }]
    );
    p.apply(&Edit::RemoveEvents {
        diff: hard(),
        events: vec![(2, 1250)],
    })
    .unwrap();
    assert!(p.diffs[0].overrides.is_empty());
    // The base layer never changed.
    assert_eq!(p.channels[0].events, vec![1000]);
}

#[test]
fn removing_a_channel_clears_fallbacks() {
    let mut p = project();
    p.apply(&Edit::SetFallback {
        channel: crate::FallbackTarget::Channel(2),
    })
    .unwrap();
    p.diffs[0].fallback = crate::FallbackTarget::Channel(2);
    p.apply(&Edit::RemoveChannel { id: 2 }).unwrap();
    assert_eq!(
        (p.fallback, p.diffs[0].fallback),
        (crate::FallbackTarget::None, crate::FallbackTarget::None)
    );
    // The default hitnormal isn't a channel: removing one leaves it.
    p.apply(&Edit::SetFallback {
        channel: crate::FallbackTarget::DefaultHitnormal,
    })
    .unwrap();
    p.apply(&Edit::RemoveChannel { id: 1 }).unwrap();
    assert_eq!(p.fallback, crate::FallbackTarget::DefaultHitnormal);
    // Ids are never reused.
    p.apply(&Edit::AddChannel {
        props: props("Hat", SampleSet::Soft, Hitsound::Whistle),
        index: Some(0),
        events: vec![],
        notes: vec![],
    })
    .unwrap();
    assert_eq!(p.channels[0].id, 3);
}

#[test]
fn channel_order_is_priority() {
    let mut p = project();
    p.apply(&Edit::MoveChannel { id: 2, to: 0 }).unwrap();
    assert_eq!(
        p.channels.iter().map(|c| c.id).collect::<Vec<_>>(),
        vec![2, 1]
    );
    assert_eq!(p.priority(2), Some(0));
}

#[test]
fn auto_sample_set_is_rejected() {
    let mut p = project();
    let err = p
        .apply(&Edit::SetChannel {
            id: 1,
            props: props("Kick", SampleSet::Auto, Hitsound::Normal),
        })
        .unwrap_err();
    assert_eq!(err, EditError::AutoSampleSet);
}

#[test]
fn undo_redo_round_trip() {
    let mut p = project();
    let mut h = History::default();
    let original = p.clone();
    h.record(p.clone());
    p.apply(&Edit::AddEvents {
        diff: None,
        events: vec![(1, 1000)],
    })
    .unwrap();
    let edited = p.clone();
    assert!(h.undo(&mut p));
    assert_eq!(p, original);
    assert!(h.redo(&mut p));
    assert_eq!(p, edited);
    assert!(!h.redo(&mut p));
}

#[test]
fn remove_diff_drops_the_profile_and_undo_restores_it() {
    let mut p = project();
    let mut h = History::default();
    let original = p.clone();
    h.record(p.clone());
    p.apply(&Edit::RemoveDiff {
        file: "hard.osu".into(),
    })
    .unwrap();
    assert!(p.diff("hard.osu").is_none());
    assert_eq!(
        p.apply(&Edit::RemoveDiff {
            file: "hard.osu".into()
        }),
        Err(EditError::NoDiff("hard.osu".into()))
    );
    assert!(h.undo(&mut p));
    assert_eq!(p, original);
}

#[test]
fn row_heights_clamp_and_are_not_undoable() {
    // D-176: layout only, kept within the rack's range.
    let mut p = project();
    let id = p.channels[0].id;
    assert!(
        !Edit::SetRowHeight {
            id,
            height: Some(60)
        }
        .undoable()
    );
    p.apply(&Edit::SetRowHeight {
        id,
        height: Some(60),
    })
    .unwrap();
    assert_eq!(p.channels[0].row_height, Some(60));
    p.apply(&Edit::SetRowHeight {
        id,
        height: Some(4),
    })
    .unwrap();
    assert_eq!(p.channels[0].row_height, Some(*ROW_HEIGHTS.start()));
    p.apply(&Edit::SetRowHeight {
        id,
        height: Some(u16::MAX),
    })
    .unwrap();
    assert_eq!(p.channels[0].row_height, Some(*ROW_HEIGHTS.end()));
    p.apply(&Edit::SetRowHeight { id, height: None }).unwrap();
    assert_eq!(p.channels[0].row_height, None);
    assert_eq!(
        p.apply(&Edit::SetRowHeight {
            id: 999,
            height: None
        }),
        Err(EditError::NoChannel(999))
    );
}

#[test]
fn set_level_replaces_a_channels_curve_and_is_undoable() {
    let mut p = project();
    let id = p.channels[0].id;
    let point = |time, volume| VolumePoint {
        time,
        volume,
        curve: crate::Curve::Linear,
    };
    let set = Edit::SetLevel {
        channel: id,
        points: vec![point(500, 200), point(100, 40)],
    };
    assert!(set.undoable());
    p.apply(&set).unwrap();
    // Sorted and clamped as any envelope (D-179).
    assert_eq!(
        p.channels[0].level.points,
        vec![point(100, 40), point(500, 100)]
    );
    p.apply(&Edit::SetLevel {
        channel: id,
        points: Vec::new(),
    })
    .unwrap();
    assert!(p.channels[0].level.is_empty());
    assert_eq!(
        p.apply(&Edit::SetLevel {
            channel: 999,
            points: Vec::new()
        }),
        Err(EditError::NoChannel(999))
    );
}

#[test]
fn monitoring_is_not_undoable() {
    assert!(
        !Edit::SetMonitor {
            id: 1,
            muted: true,
            solo: false
        }
        .undoable()
    );
    assert!(
        Edit::SetFallback {
            channel: crate::FallbackTarget::None
        }
        .undoable()
    );
}

fn note(time: Ms, key: u8) -> Note {
    Note {
        time,
        key,
        length: 100,
        volume: 1.0,
    }
}

/// Kick (1), Snare (2), then Piano (3) and Bass (4) instrument channels.
fn with_instruments() -> Project {
    let mut p = project();
    for name in ["Piano", "Bass"] {
        let props = ChannelProps {
            kind: ChannelKind::Instrument,
            ..props(name, SampleSet::Soft, Hitsound::Whistle)
        };
        p.apply(&Edit::AddChannel {
            props,
            index: None,
            events: vec![],
            notes: vec![],
        })
        .unwrap();
    }
    p
}

fn keys(p: &Project, id: ChannelId) -> Vec<NoteKey> {
    p.channel(id).unwrap().notes.iter().map(Note::id).collect()
}

#[test]
fn note_edits_keep_moments_equal_to_note_times() {
    let mut p = with_instruments();
    p.apply(&Edit::AddNotes {
        channel: 3,
        notes: vec![note(1000, 64), note(1000, 60), note(1500, 67)],
    })
    .unwrap();
    assert_eq!(keys(&p, 3), vec![(1000, 60), (1000, 64), (1500, 67)]);
    assert_eq!(p.channel(3).unwrap().events, vec![1000, 1500]);

    // Up an octave and later; the moment at 1000 moves with its last note.
    p.apply(&Edit::MoveNotes {
        channel: 3,
        notes: vec![(1000, 60), (1000, 64)],
        delta: 250,
        keys: 12,
    })
    .unwrap();
    assert_eq!(keys(&p, 3), vec![(1250, 72), (1250, 76), (1500, 67)]);
    assert_eq!(p.channel(3).unwrap().events, vec![1250, 1500]);

    p.apply(&Edit::ResizeNotes {
        channel: 3,
        notes: vec![((1250, 72), 0), ((1500, 67), 900)],
    })
    .unwrap();
    p.apply(&Edit::SetNoteVolumes {
        channel: 3,
        notes: vec![((1250, 76), 0.25), ((1500, 67), 7.0)],
    })
    .unwrap();
    let c = p.channel(3).unwrap();
    assert_eq!(c.note((1250, 72)).unwrap().length, 1, "at least 1 ms");
    assert_eq!(c.note((1500, 67)).unwrap().length, 900);
    assert_eq!(c.note((1250, 76)).unwrap().volume, 0.25);
    assert_eq!(c.note((1500, 67)).unwrap().volume, 1.0, "clamped");

    p.apply(&Edit::RemoveNotes {
        channel: 3,
        notes: vec![(1500, 67), (9999, 1)],
    })
    .unwrap();
    assert_eq!(p.channel(3).unwrap().events, vec![1250]);
    assert!(p.channels.iter().all(Channel::moments_in_sync));
}

#[test]
fn note_edits_refuse_bad_targets_and_leave_the_project_alone() {
    let mut p = with_instruments();
    p.apply(&Edit::AddNotes {
        channel: 3,
        notes: vec![note(1000, 120)],
    })
    .unwrap();
    let before = p.clone();
    let cases = [
        (
            Edit::AddNotes {
                channel: 1,
                notes: vec![note(0, 60)],
            },
            EditError::NotInstrument(1),
        ),
        (
            Edit::MoveNotes {
                channel: 3,
                notes: vec![(1000, 120)],
                delta: 0,
                keys: 12,
            },
            EditError::KeyOutOfRange,
        ),
        (
            Edit::MoveNotes {
                channel: 3,
                notes: vec![(5, 5)],
                delta: 10,
                keys: 0,
            },
            EditError::NoNote {
                channel: 3,
                time: 5,
                key: 5,
            },
        ),
        (
            Edit::ResizeNotes {
                channel: 3,
                notes: vec![((1, 1), 10)],
            },
            EditError::NoNote {
                channel: 3,
                time: 1,
                key: 1,
            },
        ),
        (
            Edit::AddEvents {
                diff: None,
                events: vec![(3, 2000)],
            },
            EditError::InstrumentMoment(3),
        ),
        (
            Edit::SetFallback {
                channel: crate::FallbackTarget::Channel(3),
            },
            EditError::InstrumentFallback,
        ),
        (
            Edit::AddChannel {
                props: props("X", SampleSet::Soft, Hitsound::Normal),
                index: None,
                events: vec![],
                notes: vec![note(0, 60)],
            },
            EditError::KindMismatch,
        ),
    ];
    for (edit, err) in cases {
        assert_eq!(p.apply(&edit).unwrap_err(), err, "{edit:?}");
        assert_eq!(p, before);
    }
    let mut sample_props = ChannelProps::from(p.channel(3).unwrap());
    sample_props.kind = ChannelKind::Sample;
    assert_eq!(
        p.apply(&Edit::SetChannel {
            id: 3,
            props: sample_props
        })
        .unwrap_err(),
        EditError::KindChange
    );
}

#[test]
fn moments_move_and_delete_with_their_notes_but_not_across_kinds() {
    let mut p = with_instruments();
    p.apply(&Edit::AddEvents {
        diff: None,
        events: vec![(2, 1000)],
    })
    .unwrap();
    p.apply(&Edit::AddNotes {
        channel: 3,
        notes: vec![note(1000, 60), note(1000, 64), note(2000, 62)],
    })
    .unwrap();

    // The timeline drags the moment at 1000 a beat later, then down to Bass.
    p.apply(&Edit::MoveEvents {
        diff: None,
        events: vec![(3, 1000)],
        delta: 500,
        rows: 0,
    })
    .unwrap();
    assert_eq!(keys(&p, 3), vec![(1500, 60), (1500, 64), (2000, 62)]);
    p.apply(&Edit::MoveEvents {
        diff: None,
        events: vec![(3, 1500)],
        delta: 0,
        rows: 1,
    })
    .unwrap();
    assert_eq!(keys(&p, 3), vec![(2000, 62)]);
    assert_eq!(keys(&p, 4), vec![(1500, 60), (1500, 64)]);

    // Snare → Piano and Piano → Snare are refused.
    let before = p.clone();
    let err = p
        .apply(&Edit::MoveEvents {
            diff: None,
            events: vec![(2, 1000)],
            delta: 0,
            rows: 1,
        })
        .unwrap_err();
    assert_eq!(err, EditError::KindMismatch);
    let err = p
        .apply(&Edit::MoveEvents {
            diff: None,
            events: vec![(3, 2000)],
            delta: 0,
            rows: -1,
        })
        .unwrap_err();
    assert_eq!(err, EditError::KindMismatch);
    assert_eq!(p, before);

    // Deleting the moment deletes its notes.
    p.apply(&Edit::RemoveEvents {
        diff: None,
        events: vec![(4, 1500)],
    })
    .unwrap();
    assert!(p.channel(4).unwrap().notes.is_empty() && p.channel(4).unwrap().events.is_empty());
}

#[test]
fn a_difficulty_can_only_remove_an_instrument_moment() {
    let mut p = with_instruments();
    p.apply(&Edit::AddNotes {
        channel: 3,
        notes: vec![note(1000, 60)],
    })
    .unwrap();
    let hard = || Some("hard.osu".to_string());
    p.apply(&Edit::RemoveEvents {
        diff: hard(),
        events: vec![(3, 1000)],
    })
    .unwrap();
    assert_eq!(
        p.diffs[0].overrides,
        vec![Override::RemoveEvent {
            channel: 3,
            time: 1000
        }]
    );
    // Bringing it back cancels the removal.
    p.apply(&Edit::AddEvents {
        diff: hard(),
        events: vec![(3, 1000)],
    })
    .unwrap();
    assert!(p.diffs[0].overrides.is_empty());

    let refused = [
        Edit::AddEvents {
            diff: hard(),
            events: vec![(3, 1250)],
        },
        Edit::MoveEvents {
            diff: hard(),
            events: vec![(3, 1000)],
            delta: 10,
            rows: 0,
        },
        Edit::AddOverride {
            file: "hard.osu".into(),
            value: Override::AddEvent {
                channel: 3,
                time: 5,
            },
        },
        Edit::AddOverride {
            file: "hard.osu".into(),
            value: Override::ReplaceChannel {
                from: 1,
                to: 3,
                range: None,
            },
        },
        Edit::AddOverride {
            file: "hard.osu".into(),
            value: Override::ReplaceChannel {
                from: 3,
                to: 1,
                range: None,
            },
        },
    ];
    for edit in refused {
        assert_eq!(
            p.apply(&edit).unwrap_err(),
            EditError::InstrumentOverride,
            "{edit:?}"
        );
    }
    p.apply(&Edit::AddOverride {
        file: "hard.osu".into(),
        value: Override::MuteChannel {
            channel: 3,
            range: None,
        },
    })
    .unwrap();
}

/// Piano (3) with a C-E chord at 1000, hidden on Hard, and a C at 2000.
fn hidden_chord() -> Project {
    let mut p = with_instruments();
    p.apply(&Edit::AddNotes {
        channel: 3,
        notes: vec![note(1000, 60), note(1000, 64), note(2000, 60)],
    })
    .unwrap();
    p.apply(&Edit::RemoveEvents {
        diff: Some("hard.osu".into()),
        events: vec![(3, 1000)],
    })
    .unwrap();
    p
}

fn hard_plays(p: &Project) -> Vec<(ChannelId, Ms)> {
    p.diff("hard.osu").unwrap().apply_overrides(p.base_events())
}

#[test]
fn dragged_notes_stay_hidden_where_they_land() {
    // D-120: the whole chord moves, and its removal with it.
    let mut p = hidden_chord();
    p.apply(&Edit::MoveNotes {
        channel: 3,
        notes: vec![(1000, 60), (1000, 64)],
        delta: 250,
        keys: 2,
    })
    .unwrap();
    assert_eq!(
        p.diff("hard.osu").unwrap().overrides,
        vec![removed(3, 1250)]
    );
    assert_eq!(hard_plays(&p), vec![(3, 2000)]);

    // Half the chord moves: both halves stay hidden.
    let mut p = hidden_chord();
    p.apply(&Edit::MoveNotes {
        channel: 3,
        notes: vec![(1000, 64)],
        delta: 250,
        keys: 0,
    })
    .unwrap();
    assert_eq!(
        p.diff("hard.osu").unwrap().overrides,
        vec![removed(3, 1000), removed(3, 1250)]
    );
    assert_eq!(hard_plays(&p), vec![(3, 2000)]);

    // Transposing alone keeps the moment where it is, hidden.
    let mut p = hidden_chord();
    p.apply(&Edit::MoveNotes {
        channel: 3,
        notes: vec![(1000, 60)],
        delta: 0,
        keys: 1,
    })
    .unwrap();
    assert_eq!(
        p.diff("hard.osu").unwrap().overrides,
        vec![removed(3, 1000)]
    );
}

#[test]
fn dragged_notes_landing_on_a_moment_take_its_state() {
    // Onto a moment Hard plays: they merge into it, and Hard keeps playing it.
    let mut p = hidden_chord();
    p.apply(&Edit::MoveNotes {
        channel: 3,
        notes: vec![(1000, 60), (1000, 64)],
        delta: 1000,
        keys: 0,
    })
    .unwrap();
    assert!(p.diff("hard.osu").unwrap().overrides.is_empty());
    assert_eq!(hard_plays(&p), vec![(3, 2000)]);

    // A played note dragged onto the hidden chord joins it, hidden.
    let mut p = hidden_chord();
    p.apply(&Edit::MoveNotes {
        channel: 3,
        notes: vec![(2000, 60)],
        delta: -1000,
        keys: 7,
    })
    .unwrap();
    assert_eq!(
        p.diff("hard.osu").unwrap().overrides,
        vec![removed(3, 1000)]
    );
    assert!(hard_plays(&p).is_empty());
}

#[test]
fn swapping_the_source_keeps_the_notes() {
    use crate::instrument::SoundFontPreset;
    let mut p = with_instruments();
    p.apply(&Edit::AddNotes {
        channel: 3,
        notes: vec![note(1000, 60)],
    })
    .unwrap();
    let mut props = ChannelProps::from(p.channel(3).unwrap());
    props.instrument = Some(InstrumentSource::SoundFont(SoundFontPreset {
        path: "gm.sf2".into(),
        sha256: "ab".into(),
        bank: 0,
        preset: 0,
        render_velocity: 127,
    }));
    p.apply(&Edit::SetChannel {
        id: 3,
        props: props.clone(),
    })
    .unwrap();
    assert_eq!(p.channel(3).unwrap().instrument, props.instrument);
    assert_eq!(keys(&p, 3), vec![(1000, 60)]);
}

#[test]
fn edits_round_trip_through_json() {
    let e = Edit::AddEvents {
        diff: Some("hard.osu".into()),
        events: vec![(1, 1000)],
    };
    let json = serde_json::to_string(&e).unwrap();
    assert_eq!(
        json,
        r#"{"type":"add_events","diff":"hard.osu","events":[[1,1000]]}"#
    );
    assert_eq!(serde_json::from_str::<Edit>(&json).unwrap(), e);
}
