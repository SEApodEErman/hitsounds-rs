//! The MIDI (D-101) and hitsound (D-139) import tabs.

use super::{Fixture, harness, roll::with_piano};
use crate::{app::Intent, theme, worker::Job};
use eframe::egui::{self, vec2};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use osu_format::{Hitsound, SampleSet};
use std::sync::Arc;

/// keysounds.md §12.9: the import tab sends each change to the session, and pending hits
/// draw as ghosts on their lanes.
#[test]
fn the_import_tab_nudges_maps_imports_and_its_ghosts_draw() {
    use hs_core::SampleSource;
    use hs_core::midi::{Division, ImportSettings, SourceInfo, SourceKey, Summary, Timing};
    use hs_session::midi_import::{Choice, ImportChange, Row};
    let kick = SourceKey::Drum {
        track: 1,
        channel: 10,
        key: 36,
    };
    let piano = SourceKey::Instrument {
        track: 2,
        channel: 1,
        bank: 0,
        program: 0,
    };
    let import = crate::worker::ImportView {
        file_name: "song.mid".into(),
        format: 1,
        division: Division::Ticks(480),
        tracks: vec![(1, "Drums".into(), 4), (2, "Piano".into(), 2)],
        notes: 6,
        tempo_changes: 0,
        signatures: 1,
        length_ms: 4000.0,
        settings: ImportSettings::new(15.0),
        rows: vec![
            Row {
                info: SourceInfo {
                    key: kick,
                    name: "Bass Drum".into(),
                    notes: 4,
                    velocity: (100, 100),
                    keys: (36, 36),
                },
                choice: Choice::NewSample {
                    name: "Bass Drum".into(),
                    sample_set: SampleSet::Normal,
                    hitsound: Hitsound::Normal,
                    sample: SampleSource::SkinDefault,
                },
            },
            Row {
                info: SourceInfo {
                    key: piano,
                    name: "Piano · Acoustic Grand Piano".into(),
                    notes: 2,
                    velocity: (80, 100),
                    keys: (60, 64),
                },
                choice: Choice::NewInstrument {
                    name: "Piano".into(),
                    source: None,
                },
            },
        ],
        summary: Ok(Summary {
            hits: 4,
            notes: 2,
            mapped: 6,
            ..Summary::default()
        }),
        status: Default::default(),
        keep_linked: true,
        layer: None,
        map: Some("Band".into()),
        link: None,
        new_ids: [1].into(),
        ghosts: [(1, 500), (2, 500)].into(),
        grouped: [(2, 500)].into(),
    };
    let mut fixture = with_piano();
    fixture.view.import = Some(Arc::new(import));
    // The timeline draws the ghosts and the dimmed new row without trouble.
    let mut h = harness(fixture);
    h.run_steps(2);
    let fixture = std::mem::replace(h.state_mut(), with_piano());

    struct Dock {
        inspector: crate::editor::inspector::Inspector,
        fixture: Fixture,
        intents: Vec<Intent>,
    }
    let mut inspector = crate::editor::inspector::Inspector::default();
    inspector.tab = crate::editor::inspector::Tab::Midi;
    inspector.midi_maps = vec!["Band".into()];
    let dock = Dock {
        inspector,
        fixture,
        intents: Vec::new(),
    };
    let mut initialized = false;
    let mut h = Harness::builder()
        .with_size(vec2(360.0, 1400.0))
        .build_ui_state(
            move |ui, d: &mut Dock| {
                if !initialized {
                    theme::install(ui.ctx());
                    initialized = true;
                    return;
                }
                let mut intents = Vec::new();
                d.inspector.show(
                    ui,
                    &d.fixture.view,
                    &Arc::new(Vec::new()),
                    &mut d.fixture.timeline,
                    &d.fixture.clock,
                    true,
                    &mut |i| intents.push(i),
                );
                d.intents.extend(intents);
            },
            dock,
        );
    h.run_steps(3);
    let changes = |h: &Harness<'_, Dock>| -> Vec<ImportChange> {
        h.state()
            .intents
            .iter()
            .filter_map(|i| match i {
                Intent::Job(Job::MidiImport(change)) => Some(change.clone()),
                _ => None,
            })
            .collect()
    };
    h.get_by_label("+1").click();
    h.run_steps(2);
    assert_eq!(
        changes(&h),
        [ImportChange::Timing(Timing {
            offset_ms: 1.0,
            ..Timing::default()
        })]
    );
    // The piano row's target: skip it.
    h.get(egui_kittest::kittest::By::new().value("New instrument channel"))
        .click();
    h.run_steps(2);
    h.get_by_label("Skip").click();
    h.run_steps(2);
    assert_eq!(
        changes(&h).last(),
        Some(&ImportChange::Row {
            source: piano,
            choice: Choice::Skip
        })
    );
    // D-118: an instrument row picks a kit from a menu, not only by a drop, and Import
    // stays pinned in view below the scrolling choices.
    let _ = h.get_by_label("Kit");
    assert!(h.get_by_label_contains("Import").rect().bottom() <= 1400.0);
    // keysounds.md §12.9: the rows save as a named mapping, and a saved one can be
    // dropped again.
    h.get_by_label_contains("Save as").click();
    h.run_steps(2);
    h.get(
        egui_kittest::kittest::By::new()
            .role(egui::accesskit::Role::ComboBox)
            .value("Band"),
    )
    .click();
    h.run_steps(2);
    h.get_by_label("None").click();
    h.run_steps(2);
    let maps: Vec<_> = h
        .state()
        .intents
        .iter()
        .filter_map(|i| match i {
            Intent::Job(Job::SaveMidiMap(name)) => Some(format!("save {name}")),
            Intent::Job(Job::UseMidiMap(name)) => Some(format!("use {name:?}")),
            _ => None,
        })
        .collect();
    assert_eq!(maps, ["save Band", "use None"]);
    let import_button = h
        .get_all_by_role(egui::accesskit::Role::Button)
        .find(|node| {
            node.accesskit_node()
                .label()
                .is_some_and(|l| l.ends_with("Import"))
        })
        .expect("the Import button");
    import_button.click();
    h.run_steps(2);
    h.get_by_label("Cancel").click();
    h.run_steps(2);
    let jobs: Vec<_> = h
        .state()
        .intents
        .iter()
        .filter(|i| matches!(i, Intent::Job(Job::CommitMidi | Job::CancelMidi)))
        .map(|i| matches!(i, Intent::Job(Job::CommitMidi)))
        .collect();
    assert_eq!(jobs, [true, false]);
}

/// hitsound-import.md §13.5: the hitsound import tab sends each change to the session,
/// lists why each sound has its slot, and keeps Import in view; its hits draw as ghosts.
#[test]
fn the_hitsound_import_tab_changes_rows_and_imports() {
    use hs_core::import::plan::{Check, DiffReason, Home, PartKey, PartSound, Row, RowKey};
    use hs_core::import::source::{Mode, SliderBodies};
    use hs_session::hitsound_import::{HsChange, Target};
    let key = |part: usize, hitsound| RowKey {
        part: PartKey {
            sound: PartSound::Audio(part),
            hitsound,
        },
        layer_volume: None,
    };
    let (tom, hat) = (key(0, Hitsound::Clap), key(1, Hitsound::Whistle));
    let row = |key: RowKey, name: &str, set, home| crate::worker::HsRowView {
        row: Row {
            key,
            set,
            home,
            sample: Some(format!("{name}.wav")),
            name: name.into(),
            volume: 1.0,
            events: vec![500, 1000],
            mixes: 1,
            unresolved: false,
            off_volume: 0,
            skipped: false,
        },
        target: Target::New,
    };
    let import = crate::worker::HsImportView {
        file_name: "map [Hitsounds].osu".into(),
        path: "map [Hitsounds].osu".into(),
        label: "Hitsounds".into(),
        mode: Mode::Standard,
        rows: vec![
            row(
                tom,
                "drum-hitclap2",
                SampleSet::Drum,
                Home::Alone {
                    count: 3,
                    moved: vec![],
                },
            ),
            row(
                hat,
                "soft-hitwhistle",
                SampleSet::Soft,
                Home::Alone {
                    count: 113,
                    moved: vec![(SampleSet::Drum, 8)],
                },
            ),
        ],
        instruments: Vec::new(),
        rack_entries: vec![
            hs_core::import::plan::RackEntry::Row(tom),
            hs_core::import::plan::RackEntry::Row(hat),
        ],
        group_keysounds: true,
        detected_keysounds: 0,
        overflow_keysounds: 0,
        broken: Vec::new(),
        check: Some(Check {
            total: 4,
            matched: 3,
            close: Vec::new(),
            different: vec![(
                1000,
                DiffReason::WrongSet {
                    expected: SampleSet::Drum,
                    got: SampleSet::Soft,
                    sound: Hitsound::Clap,
                },
            )],
            silent_normals: 0,
        }),
        mixes: vec![(
            "drum-hitwhistle3.wav".into(),
            vec![
                ("drum-hitclap2".into(), 1.0),
                ("soft-hitwhistle".into(), 0.8),
            ],
            0.03,
        )],
        replace_volume: true,
        volume_points: 2,
        project_has_volume: false,
        reorder_existing: false,
        existing_order_conflict: true,
        override_candidates: vec![("map [Gimmick].osu".into(), "Gimmick".into())],
        override_diffs: Default::default(),
        override_summary: Vec::new(),
        extra_channels: 0,
        bodies: SliderBodies::default(),
        import_slider_bodies: true,
        slider_body_count: 0,
        slider_file_count: 0,
        unreadable: Vec::new(),
        copy_failed: Vec::new(),
        settings: Default::default(),
        merged: Vec::new(),
        sources: Vec::new(),
        new_ids: [3, 4].into(),
        ghosts: [(1, 500)].into(),
        hits: 4,
        has_changes: true,
    };
    let mut fixture = with_piano();
    fixture.view.hs_import = Some(Arc::new(import));
    let mut h = harness(fixture);
    h.run_steps(2);
    let fixture = std::mem::replace(h.state_mut(), with_piano());
    assert_eq!(fixture.view.ghost(&(1, 500)), Some(false));
    assert!(fixture.view.pending_channel(3));

    struct Dock {
        inspector: crate::editor::inspector::Inspector,
        fixture: Fixture,
        intents: Vec<Intent>,
    }
    let mut inspector = crate::editor::inspector::Inspector::default();
    inspector.tab = crate::editor::inspector::Tab::Hitsounds;
    let dock = Dock {
        inspector,
        fixture,
        intents: Vec::new(),
    };
    let mut initialized = false;
    let mut h = Harness::builder()
        .with_size(vec2(360.0, 1400.0))
        .build_ui_state(
            move |ui, d: &mut Dock| {
                if !initialized {
                    theme::install(ui.ctx());
                    initialized = true;
                    return;
                }
                let mut intents = Vec::new();
                d.inspector.show(
                    ui,
                    &d.fixture.view,
                    &Arc::new(Vec::new()),
                    &mut d.fixture.timeline,
                    &d.fixture.clock,
                    true,
                    &mut |i| intents.push(i),
                );
                d.intents.extend(intents);
            },
            dock,
        );
    h.run_steps(3);
    let changes = |h: &Harness<'_, Dock>| -> Vec<HsChange> {
        h.state()
            .intents
            .iter()
            .filter_map(|i| match i {
                Intent::Job(Job::HsImport(change)) => Some(change.clone()),
                _ => None,
            })
            .collect()
    };
    // Why the hat is on Soft whistle, and the check's headline.
    let _ = h.get_by_label_contains("alone 113× on Soft whistle; moved to Drum 8×");
    // In the pinned headline and in the summary.
    assert_eq!(
        h.get_all_by_label_contains("3 of 4 hits rebuild exactly")
            .count(),
        2
    );
    // Raise the hat above the tom.
    h.get_all_by_label("Higher priority")
        .nth(1)
        .expect("the hat's arrow")
        .click();
    h.run_steps(2);
    assert_eq!(
        changes(&h),
        [HsChange::MoveRackEntry {
            entry: hs_core::import::plan::RackEntry::Row(hat),
            delta: -1,
        }]
    );
    // Put the tom on Soft clap.
    h.get(egui_kittest::kittest::By::new().value("Drum Clap"))
        .click();
    h.run_steps(2);
    h.get_by_label("Soft Clap").click();
    h.run_steps(2);
    assert_eq!(
        changes(&h).last(),
        Some(&HsChange::Home {
            part: tom.part,
            set: SampleSet::Soft
        })
    );
    // Skip the hat.
    h.get_all(egui_kittest::kittest::By::new().value("New channel"))
        .nth(1)
        .expect("the hat's target")
        .click();
    h.run_steps(2);
    h.get_by_label("Skip").click();
    h.run_steps(2);
    assert_eq!(
        changes(&h).last(),
        Some(&HsChange::Skip {
            row: hat,
            skip: true
        })
    );
    // Picking a target for a skipped row is one change: a second from the same click
    // would be dropped while the first runs.
    let fixture = &mut h.state_mut().fixture;
    let import = fixture.view.hs_import.as_mut().expect("the import");
    Arc::get_mut(import).expect("only the view holds it").rows[1]
        .row
        .skipped = true;
    let existing = &fixture.view.project.channels[0];
    let (add_to, id) = (format!("Add to {}", existing.name), existing.id);
    for (label, target) in [
        ("New channel", Target::New),
        (add_to.as_str(), Target::Existing(id)),
    ] {
        h.run_steps(2);
        let before = changes(&h).len();
        h.get(egui_kittest::kittest::By::new().value("Skip"))
            .click();
        h.run_steps(2);
        h.get_all_by_label_contains(label)
            .next()
            .expect("the target")
            .click();
        h.run_steps(2);
        assert_eq!(
            changes(&h)[before..],
            [HsChange::Target { row: hat, target }],
            "{label}"
        );
    }
    // Reorder existing channels checkbox sends ReorderExisting(true).
    h.get_by_label("Reorder existing channels to match imported priority")
        .click();
    h.run_steps(2);
    assert_eq!(changes(&h).last(), Some(&HsChange::ReorderExisting(true)));
    // Import stays pinned in view below the scrolling rows. The tab is called Import
    // too; the button comes after it.
    let import_button = h
        .get_all_by_role(egui::accesskit::Role::Button)
        .rfind(|node| {
            node.accesskit_node()
                .label()
                .is_some_and(|l| l.ends_with("Import"))
        })
        .expect("the Import button");
    assert!(import_button.rect().bottom() <= 1400.0);
    import_button.click();
    h.run_steps(2);
    h.get_by_label("Cancel").click();
    h.run_steps(2);
    let jobs: Vec<_> = h
        .state()
        .intents
        .iter()
        .filter(|i| matches!(i, Intent::Job(Job::CommitHs | Job::CancelHs)))
        .map(|i| matches!(i, Intent::Job(Job::CommitHs)))
        .collect();
    assert_eq!(jobs, [true, false]);
}
