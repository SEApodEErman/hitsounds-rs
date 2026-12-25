//! The channel rack: rows, their controls, groups (D-177), badges and the stem menu.

use super::{Fixture, act, click, double_click, drag, drag_with, harness, pointer, type_value};
use crate::editor::{EditorAction, channel_rack::DragItem, render_data::Layer, ruler::BeatGrid};
use crate::{
    app::Intent,
    theme,
    worker::{Job, Snapshot},
};
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, Rect, pos2, vec2};
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use hs_core::{Channel, Curve, Edit, Target};
use hs_session::{Clock, Transport};
use osu_format::{Hitsound, SampleSet};
use std::{path::PathBuf, sync::Arc};

/// D-184: the resize edge reaches past the seam into the next row's top, a tall row
/// keeps its controls at the default height, and its menu resets the height.
#[test]
fn a_tall_row_keeps_its_controls_and_its_menu_resets_it() {
    let mut fixture = Fixture::new(2);
    let id = fixture.view.project.channels[0].id;
    fixture.apply(&Edit::SetRowHeight {
        id,
        height: Some(90),
    });
    let mut h = harness(fixture);
    h.step();
    let name = h.get_by_label("Track 1").rect();
    let slot = h.get_by_label("Hitsound slot of Track 1").rect();
    let row = h.state().geometry().row(0, 0.0);
    assert!(name.height() < theme::ROW_HEIGHT, "{name:?}");
    assert!(slot.height() < theme::ROW_HEIGHT, "{slot:?}");
    assert!(name.bottom() <= row.top() + theme::ROW_HEIGHT);
    // A drag from just below the seam still resizes the upper row.
    let x = h.state().geometry().rack.center().x;
    let edge = row.bottom() + 2.0;
    drag_with(&mut h, pos2(x, edge), pos2(x, edge + 10.0));
    assert_eq!(h.state().view.project.channels[0].row_height, Some(100));
    h.step();
    click(
        &mut h,
        name.center(),
        PointerButton::Secondary,
        Modifiers::NONE,
    );
    h.run_steps(2);
    h.get_by_label("Reset row height").click();
    h.run_steps(2);
    assert_eq!(h.state().view.project.channels[0].row_height, None);
}

#[test]
fn a_rows_bottom_edge_drags_its_height_and_a_double_click_resets_it() {
    // D-176: the rack row's bottom edge resizes the row; rows below follow, and the
    // lane's hits sit in the taller row's middle.
    let mut h = harness(Fixture::new(2));
    let g = h.state().geometry();
    let x = g.rack.center().x;
    let edge = g.row(0, 0.0).bottom() - 1.5;
    let below = g.row(1, 0.0);
    drag_with(&mut h, pos2(x, edge), pos2(x, edge + 30.0));
    let id = h.state().view.project.channels[0].id;
    assert_eq!(
        h.state().edits.last(),
        Some(&Edit::SetRowHeight {
            id,
            height: Some(60)
        })
    );
    assert_eq!(h.state().view.project.channels[0].row_height, Some(60));
    h.step();
    let g = h.state().geometry();
    assert_eq!(g.row(0, 0.0).height(), 60.0);
    assert_eq!(g.row(1, 0.0).top(), below.top() + 30.0);
    // Past the range, the row stops at four default rows.
    let edge = g.row(0, 0.0).bottom() - 1.5;
    drag_with(&mut h, pos2(x, edge), pos2(x, edge + 400.0));
    assert_eq!(h.state().view.project.channels[0].row_height, Some(120));
    h.step();
    let edge = h.state().geometry().row(0, 0.0).bottom() - 1.5;
    double_click(&mut h, pos2(x, edge));
    assert_eq!(h.state().view.project.channels[0].row_height, None);
    assert_eq!(
        h.state().edits.last(),
        Some(&Edit::SetRowHeight { id, height: None })
    );
}

/// The screen rect of the first group header the timeline lays out (D-177).
fn group_header(h: &Harness<'_, Fixture>) -> Rect {
    let g = h.state().geometry();
    let row = g
        .layout
        .all()
        .iter()
        .find(|row| matches!(row.slot, crate::editor::timeline_rows::Slot::Group(_)))
        .copied()
        .expect("a group header");
    let lane = g.place(row, h.state().timeline.scroll);
    Rect::from_min_max(
        pos2(g.rack.left(), lane.top()),
        pos2(g.rack.right(), lane.bottom()),
    )
}

#[test]
fn a_channel_menu_makes_a_group_and_its_header_folds_it() {
    // D-177: New group from a channel, then a click on the header folds the members away.
    let mut h = harness(Fixture::new(3));
    let second = h.state().lane(1, 0.0);
    let name = pos2(h.state().geometry().rack.center().x + 40.0, second.y);
    click(&mut h, name, PointerButton::Secondary, Modifiers::NONE);
    h.get_by_label("Put in new group").click();
    h.step();
    let id = h.state().view.project.channels[1].id;
    assert_eq!(
        h.state().edits.last(),
        Some(&Edit::AddGroup {
            name: "Group 1".into(),
            channels: vec![id]
        })
    );
    assert_eq!(h.state().view.project.channels[1].group, Some(1));
    // D-191: the new group's name opens for typing; Escape keeps "Group 1".
    h.run_steps(2);
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert_eq!(h.state().view.project.groups[0].name, "Group 1");
    let header = group_header(&h);
    let below = h.state().geometry().row(2, 0.0).top();
    click(
        &mut h,
        header.center(),
        PointerButton::Primary,
        Modifiers::NONE,
    );
    assert_eq!(
        h.state().edits.last(),
        Some(&Edit::FoldGroup {
            id: 1,
            folded: true
        })
    );
    h.step();
    let g = h.state().geometry();
    assert_eq!(g.row(1, 0.0), Rect::NOTHING, "a folded member has no row");
    assert_eq!(g.row(2, 0.0).top(), below - 30.0);
    assert_eq!(g.rows(0.0), vec![0, 2]);
    // The folded group's lane is no place to put a hit.
    let at = pos2(h.state().x(2_000.0), header.center().y);
    click(&mut h, at, PointerButton::Primary, Modifiers::NONE);
    assert!(
        !h.state()
            .edits
            .iter()
            .any(|e| matches!(e, Edit::AddEvents { .. }))
    );
}

/// A fixture of three channels whose second sits alone in a folded group (D-177).
fn with_folded_group() -> Fixture {
    let mut fixture = Fixture::new(3);
    let second = fixture.view.project.channels[1].id;
    for edit in [
        Edit::AddGroup {
            name: "Drums".into(),
            channels: vec![second],
        },
        Edit::FoldGroup {
            id: 1,
            folded: true,
        },
    ] {
        fixture.apply(&edit);
    }
    fixture.edits.clear();
    fixture
}

#[test]
fn select_all_leaves_out_the_hits_of_a_folded_group() {
    let mut h = harness(with_folded_group());
    let at = h.state().lane(0, 3_000.0);
    click(&mut h, at, PointerButton::Primary, Modifiers::NONE);
    h.key_press_modifiers(Modifiers::CTRL, Key::A);
    h.step();
    let second = h.state().view.project.channels[1].id;
    let selection = &h.state().timeline.selection;
    assert!(!selection.is_empty());
    assert!(
        selection.iter().all(|&(channel, _)| channel != second),
        "{selection:?}"
    );
}

#[test]
fn picking_a_folded_channel_opens_its_group() {
    let fixture = with_folded_group();
    let second = fixture.view.project.channels[1].id;
    let mut editor = crate::editor::Editor::new(None);
    let mut intents = Vec::new();
    editor.pick_channel(&fixture.view, second, &mut |i| intents.push(i));
    assert_eq!(editor.timeline.channel, Some(second));
    assert!(intents.iter().any(|i| matches!(
        i,
        Intent::Job(Job::Edit(Edit::FoldGroup {
            id: 1,
            folded: false
        }))
    )));
    // A channel already in view needs nothing.
    let mut intents = Vec::new();
    let first = fixture.view.project.channels[0].id;
    editor.pick_channel(&fixture.view, first, &mut |i| intents.push(i));
    assert!(intents.is_empty());
}

#[test]
fn dropping_a_channel_on_a_group_header_moves_it_into_the_group() {
    let mut fixture = Fixture::new(3);
    let first = fixture.view.project.channels[0].id;
    fixture
        .view
        .project
        .apply(&Edit::AddGroup {
            name: "Drums".into(),
            channels: vec![first],
        })
        .unwrap();
    fixture.view.layer = Layer::new(&fixture.view.project, None, BeatGrid::default(), None, None);
    let mut h = harness(fixture);
    let last = h.state().view.project.channels[2].id;
    let header = group_header(&h).center();
    egui::DragAndDrop::set_payload(&h.ctx, DragItem::Channel(last));
    h.hover_at(header);
    pointer(&h, header, PointerButton::Primary, false, Modifiers::NONE);
    h.step();
    assert_eq!(
        h.state().edits.last(),
        Some(&Edit::SetChannelGroup {
            channel: last,
            group: Some(1)
        })
    );
    let names: Vec<&str> = h
        .state()
        .view
        .project
        .channels
        .iter()
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(names, ["Track 1", "Track 3", "Track 2"]);
}

#[test]
fn files_dropped_from_explorer_load_into_a_row_or_become_channels() {
    let dir = tempfile::tempdir().unwrap();
    let file = |name: &str| {
        let path = dir.path().join(name);
        std::fs::write(&path, b"synthetic").unwrap();
        path
    };
    let (kick, snare, notes) = (file("kick.wav"), file("snare.ogg"), file("notes.txt"));
    let mut h = harness(Fixture::new(2));
    let g = h.state().geometry();
    let at = |row: usize| pos2(g.rack.center().x, g.row(row, 0.0).center().y);
    let drop = |h: &mut Harness<'_, Fixture>, pos: Pos2, files: Vec<PathBuf>| {
        h.state_mut().timeline.rack.drop = Some(crate::editor::OsDrop { pos, files });
        h.step();
        assert!(
            h.state().timeline.rack.drop.is_none(),
            "the row takes the drop"
        );
    };
    // D-124: one sample loads into the row it lands on.
    drop(&mut h, at(1), vec![kick.clone()]);
    assert_eq!(h.state().imported, [(Some(2), kick.clone())]);
    // Several on a row: the first loads, and the user hears why the rest didn't.
    drop(
        &mut h,
        at(0),
        vec![notes.clone(), snare.clone(), kick.clone()],
    );
    assert_eq!(h.state().imported[1], (Some(1), snare.clone()));
    assert!(h.state().notices.last().unwrap().contains("Add channel"));
    // Several on Add channel: a channel each, in one job.
    drop(
        &mut h,
        at(2),
        vec![kick.clone(), notes.clone(), snare.clone()],
    );
    assert_eq!(h.state().new_channels, [vec![kick.clone(), snare]]);
    // Nothing that is audio: nothing loads.
    let before = h.state().imported.len();
    drop(&mut h, at(0), vec![notes]);
    assert_eq!(h.state().imported.len(), before);
    assert!(
        h.state()
            .notices
            .last()
            .unwrap()
            .contains("Only audio files")
    );
}

#[test]
fn rack_name_mute_and_solo_edit_the_selected_channel() {
    let mut h = harness(Fixture::new(2));
    let name = h.get_by_label("Track 1").rect().center();
    click(&mut h, name, PointerButton::Primary, Modifiers::NONE);
    click(&mut h, name, PointerButton::Primary, Modifiers::NONE);
    h.step();
    h.key_press_modifiers(Modifiers::CTRL | Modifiers::COMMAND, Key::A);
    h.event(Event::Text("Kick".into()));
    h.key_press(Key::Enter);
    h.step();
    assert_eq!(h.state().view.project.channels[0].name, "Kick");
    let mute = h.get_by_label("Mute Kick").rect().center();
    click(&mut h, mute, PointerButton::Primary, Modifiers::NONE);
    let solo = h.get_by_label("Solo Kick").rect().center();
    click(&mut h, solo, PointerButton::Primary, Modifiers::NONE);
    assert!(h.state().view.project.channels[0].muted);
    assert!(h.state().view.project.channels[0].solo);
    // FL's shortcut: a right-click on the mute light toggles solo.
    click(&mut h, mute, PointerButton::Secondary, Modifiers::NONE);
    assert!(!h.state().view.project.channels[0].solo);
    assert!(h.state().view.project.channels[0].muted);
}

#[test]
fn rack_knob_sets_the_channel_volume_as_one_edit() {
    let mut h = harness(Fixture::new(2));
    let knob = h.get_by_label("Volume of Track 2").rect().center();
    drag(&mut h, knob, knob + vec2(0.0, 50.0));
    let volume = h.state().view.project.channels[1].volume;
    assert!(
        (volume - 0.7).abs() < 0.011,
        "50 points down is 30 %, got {volume}"
    );
    assert_eq!(h.state().view.project.channels[0].volume, 1.0);
}

/// D-134: Track 2's hits at 500 and 1125 are merged under Track 1's normal set.
fn merged_fixture() -> Fixture {
    let mut fixture = Fixture::new(2).diff();
    fixture.view.project.channels[0].sample_set = SampleSet::Normal;
    let ids: Vec<_> = fixture.view.project.channels.iter().map(|c| c.id).collect();
    let clash = |time, target| hs_core::packing::SetClash {
        time,
        target: Target::Edge(target),
        additions: false,
        winner: ids[0],
        merged: vec![ids[1]],
        // 1126 is not on the lane, so it gets no mark.
        events: vec![(ids[1], time), (ids[1], 1126)],
    };
    let project = fixture.view.project.clone();
    fixture
        .view
        .layer
        .add_set_clashes(&project, &[clash(500, 0), clash(1125, 1)]);
    fixture
}

/// D-134: merged hits are marked on their lane and counted on their rack row, whose
/// mark steps through them.
#[test]
fn the_rack_marks_a_channel_whose_sample_set_merges() {
    let fixture = merged_fixture();
    let ids: Vec<_> = fixture.view.project.channels.iter().map(|c| c.id).collect();
    let layer = &fixture.view.layer;
    assert_eq!(
        layer.merged.keys().copied().collect::<Vec<_>>(),
        [(ids[1], 500), (ids[1], 1125)]
    );
    assert_eq!(
        layer.merged[&(ids[1], 500)].note(),
        "Plays in the normal set here, under Track 1"
    );
    assert_eq!(layer.merge_counts.get(&ids[1]), Some(&2));
    assert_eq!(
        layer.merge_counts.get(&ids[0]),
        None,
        "the winner is not marked"
    );

    let mut h = harness(fixture);
    assert!(h.query_by_label_contains("of Track 1 merged").is_none());
    h.get_by_label("2 hits of Track 2 merged into another sample set")
        .click();
    h.run_steps(2);
    assert!(matches!(h.state().acts[..], [EditorAction::NextMerge(id)] if id == ids[1]));

    // The act steps through Track 2's merged hits after the playhead, wrapping round.
    let state = h.state_mut();
    let mut seeks = Vec::new();
    for position in [0.0, 500.0, 1125.0] {
        let mut intents = Vec::new();
        state
            .timeline
            .next_merge(&state.view, position, ids[1], &mut |i| intents.push(i));
        seeks.extend(intents.into_iter().filter_map(|i| match i {
            Intent::Transport(Transport::Seek { ms }) => Some(ms),
            _ => None,
        }));
    }
    assert_eq!(seeks, [500.0, 1125.0, 500.0]);
    assert_eq!(state.timeline.selection, [(ids[1], 500)].into());
    assert_eq!(state.timeline.channel, Some(ids[1]));
    assert_eq!(state.timeline.object, Some(Target::Edge(0)));
    assert_eq!(
        state.timeline.issue.map(|i| (i.time, i.kind)),
        Some((500, crate::editor::render_data::IssueKind::SetsMerged))
    );
}

#[test]
fn os_drop_reaches_rack_when_browser_is_closed() {
    let dir = tempfile::tempdir().unwrap();
    let kick = dir.path().join("kick.wav");
    std::fs::write(&kick, b"wav").unwrap();
    let fixture = Fixture::new(1);
    let state = Snapshot {
        settings: Default::default(),
        skin_ready: false,
        model_ready: false,
        made_model: None,
        runtime_ready: false,
        recent_exists: Vec::new(),
        songs_dir: None,
        songs_detected: false,
        projects_ready: false,
        warning: None,
        active: Some(Arc::new(fixture.view)),
        library: None,
        library_status: Vec::new(),
        soundfonts: Arc::default(),
        templates: Arc::default(),
    };
    let mut editor = crate::editor::Editor::new(None);
    editor.browser_open = false;
    editor.inspector_open = false;
    struct HarnessState {
        editor: crate::editor::Editor,
        snapshot: Snapshot,
        clock: Clock,
        intents: Vec<Intent>,
    }
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1000.0, 600.0))
        .build_state(
            |ctx, s: &mut HarnessState| {
                // Install fonts on the first empty pass, then draw Editor on subsequent frames.
                if ctx.cumulative_pass_nr() == 0 {
                    theme::install(ctx);
                    return;
                }
                let view = s.snapshot.active.as_deref().unwrap();
                s.editor.show(
                    ctx,
                    &s.snapshot,
                    view,
                    &s.clock,
                    true,
                    true,
                    false,
                    &mut |intent| {
                        s.intents.push(intent);
                    },
                );
            },
            HarnessState {
                editor,
                snapshot: state,
                clock: fixture.clock,
                intents: Vec::new(),
            },
        );
    h.run_steps(2);
    let target = h.get_by_label("Track 1").rect().center();
    h.state_mut().editor.os_drop = Some(crate::editor::OsDrop {
        pos: target,
        files: vec![kick.clone()],
    });
    h.step();
    assert!(
        h.state().intents.iter().any(|intent| matches!(
            intent,
            Intent::Job(Job::UseSample { channel: Some(1), path: Some(p) }) if *p == kick
        )),
        "expected UseSample on row 1 with Browser closed"
    );
}

/// A pending MIDI import that would make the channel `pending_id`.
pub(super) fn pending_midi(pending_id: hs_core::ChannelId) -> crate::worker::ImportView {
    crate::worker::ImportView {
        file_name: "drums.mid".into(),
        format: 1,
        division: hs_core::midi::Division::Ticks(480),
        tracks: Vec::new(),
        notes: 0,
        tempo_changes: 0,
        signatures: 0,
        length_ms: 0.0,
        settings: hs_core::midi::ImportSettings::new(15.0),
        rows: Vec::new(),
        summary: Ok(hs_core::midi::Summary::default()),
        status: hs_session::ImportStatus::default(),
        keep_linked: false,
        layer: None,
        map: None,
        link: None,
        new_ids: [pending_id].into(),
        ghosts: Default::default(),
        grouped: Default::default(),
    }
}

#[test]
fn pending_import_rows_in_rack_are_non_interactive() {
    let mut fixture = Fixture::new(1);
    let pending_id = fixture.view.project.next_channel_id;
    let ch = Channel::new(pending_id, "New Kick", SampleSet::Drum, Hitsound::Normal);
    fixture.view.project.add_channel(ch);
    fixture.view.layer = Layer::new(&fixture.view.project, None, BeatGrid::default(), None, None);
    fixture.view.import = Some(Arc::new(pending_midi(pending_id)));
    let mut h = harness(fixture);
    let row1 = h.state().geometry().row(1, 0.0);
    let row_center = pos2(h.state().geometry().rack.center().x, row1.center().y);
    click(&mut h, row_center, PointerButton::Primary, Modifiers::NONE);
    assert_ne!(
        h.state().timeline.channel,
        Some(pending_id),
        "clicking a pending 'new' import row must not select it"
    );
    assert!(h.state().edits.is_empty());
}

/// D-158: Stem stays clickable without a stem and then offers to make one.
#[test]
fn stem_button_offers_to_separate_or_import_when_there_is_no_stem() {
    let mut fixture = Fixture::new(1);
    fixture.timeline.model_ready = true;
    fixture.timeline.runtime_ready = true;
    let mut h = harness(fixture);
    h.step();
    h.get_by_label("Stem").click();
    h.run_steps(3);
    assert!(h.query_by_label("Set up drums model…").is_none());
    h.get_by_label("Separate drums from song").click();
    h.run_steps(2);
    assert_eq!((h.state().separations, h.state().stem_imports), (1, 0));

    // Without the model the menu points to App settings, and importing still works.
    let mut fixture = Fixture::new(1);
    fixture.timeline.runtime_ready = true;
    let mut h = harness(fixture);
    h.step();
    h.get_by_label("Stem").click();
    h.run_steps(3);
    assert!(h.query_by_label("Separate drums from song").is_none());
    let _ = h.get_by_label("Set up drums model…");
    h.get_by_label("Import drum stem…").click();
    h.run_steps(2);
    assert_eq!((h.state().separations, h.state().stem_imports), (0, 1));
}

/// D-158: while drums are being separated the Stem menu shows that and offers to cancel,
/// and neither starts another separation nor imports a stem over the result.
#[test]
fn stem_menu_shows_a_running_separation_and_cancels_it() {
    let mut fixture = Fixture::new(1);
    fixture.timeline.model_ready = true;
    fixture.timeline.runtime_ready = true;
    fixture.timeline.separating = true;
    let mut h = harness(fixture);
    h.step();
    h.get_by_label("Stem").click();
    h.run_steps(3);
    let _ = h.get_by_label("Separating drums…");
    assert!(h.query_by_label("Separate drums from song").is_none());
    assert!(
        h.get_by_label("Import drum stem…")
            .accesskit_node()
            .is_disabled(),
        "importing a stem would be overwritten by the separation"
    );
    h.get_by_label_contains("Cancel").click();
    h.run_steps(2);
    let state = h.state();
    assert_eq!(
        (
            state.separations,
            state.stem_imports,
            state.separation_cancels
        ),
        (0, 0, 1)
    );
}

/// D-158: without ONNX Runtime the Stem menu says why it can't separate, as Project
/// settings does, and importing a stem still works.
#[test]
fn stem_menu_explains_a_missing_runtime() {
    let mut fixture = Fixture::new(1);
    fixture.timeline.model_ready = true;
    let mut h = harness(fixture);
    h.step();
    h.get_by_label("Stem").click();
    h.run_steps(3);
    let expected = if cfg!(windows) {
        "ONNX Runtime (onnxruntime.dll) is missing next to hitsounds-rs."
    } else if cfg!(target_os = "macos") {
        "ONNX Runtime (libonnxruntime.dylib) is missing from hitsounds-rs."
    } else {
        "ONNX Runtime (libonnxruntime.so) is missing next to hitsounds-rs."
    };
    let _ = h.get_by_label(expected);
    assert!(
        h.get_by_label("Separate drums from song")
            .accesskit_node()
            .is_disabled()
    );
    assert!(h.query_by_label("Set up drums model…").is_none());
    h.get_by_label("Import drum stem…").click();
    h.run_steps(2);
    assert_eq!((h.state().separations, h.state().stem_imports), (0, 1));
}

/// D-157: the slot matrix names the other channels on a slot in rack order, and a
/// narrow rack's pill spells the slot in two letters.
#[test]
fn slot_sharers_are_the_other_channels_in_rack_order() {
    let channel = |id, name: &str, set, sound| Channel::new(id, name.to_owned(), set, sound);
    let channels = [
        channel(1, "Kick", SampleSet::Drum, Hitsound::Normal),
        channel(2, "Snare", SampleSet::Drum, Hitsound::Normal),
        channel(3, "Hat", SampleSet::Soft, Hitsound::Whistle),
    ];
    let names = |on: &Channel, set, sound| -> Vec<String> {
        crate::editor::channel_rack::slot_sharers(&channels, on, set, sound)
            .iter()
            .map(|c| c.name.clone())
            .collect()
    };
    assert_eq!(
        names(&channels[2], SampleSet::Drum, Hitsound::Normal),
        ["Kick", "Snare"]
    );
    assert_eq!(
        names(&channels[0], SampleSet::Drum, Hitsound::Normal),
        ["Snare"]
    );
    assert!(names(&channels[2], SampleSet::Soft, Hitsound::Whistle).is_empty());
    for (set, sound, code) in [
        (SampleSet::Drum, Hitsound::Normal, "D·N"),
        (SampleSet::Normal, Hitsound::Clap, "N·C"),
        (SampleSet::Soft, Hitsound::Whistle, "S·W"),
        (SampleSet::Soft, Hitsound::Finish, "S·F"),
    ] {
        assert_eq!(crate::editor::channel_rack::slot_code(set, sound), code);
    }
}

/// D-185: every group collapses or expands at once, and every row height resets, each
/// in one edit that never reaches undo.
#[test]
fn groups_collapse_and_rows_reset_all_at_once() {
    let mut fixture = Fixture::new(3);
    let ids: Vec<_> = fixture.view.project.channels.iter().map(|c| c.id).collect();
    for edit in [
        Edit::AddGroup {
            name: "A".into(),
            channels: vec![ids[0]],
        },
        Edit::AddGroup {
            name: "B".into(),
            channels: vec![ids[2]],
        },
        Edit::SetRowHeight {
            id: ids[1],
            height: Some(80),
        },
    ] {
        fixture.apply(&edit);
    }
    let mut editor = crate::editor::Editor::new(None);
    let intents = act(&mut fixture, &mut editor, EditorAction::FoldGroups(true));
    assert_eq!(intents.len(), 1, "one edit");
    assert!(fixture.view.project.groups.iter().all(|g| g.folded));
    act(&mut fixture, &mut editor, EditorAction::FoldGroups(false));
    assert!(fixture.view.project.groups.iter().all(|g| !g.folded));
    act(&mut fixture, &mut editor, EditorAction::ResetRowHeights);
    assert!(
        fixture
            .view
            .project
            .channels
            .iter()
            .all(|c| c.row_height.is_none())
    );
    // Nothing left to change sends nothing.
    assert!(act(&mut fixture, &mut editor, EditorAction::ResetRowHeights).is_empty());
}

/// D-187: a channel on Drop or Mix in, or with a volume curve, shows it on its row; a
/// collapsed group shows a soloed member; a muted member's ticks fade in its lane.
#[test]
fn rows_show_rules_curves_and_a_collapsed_groups_solo() {
    use egui_phosphor::regular as icons;
    let mut fixture = Fixture::new(3);
    fixture.view.project.channels[0].stacked = hs_core::Stacked::Mix;
    fixture.view.project.channels[1].level =
        hs_core::VolumeEnvelope::new(vec![hs_core::VolumePoint {
            time: 0,
            volume: 50,
            curve: Curve::Linear,
        }]);
    let third = fixture.view.project.channels[2].id;
    let marks = crate::editor::channel_rack::state_marks(&fixture.view.project.channels[0]);
    assert_eq!(marks.len(), 1);
    assert_eq!(marks[0].1, "On shared hits: Mix in");
    let mut h = harness(fixture);
    h.step();
    let texts = |h: &Harness<'_, Fixture>| -> Vec<String> {
        h.output()
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect()
    };
    let shown = texts(&h);
    assert!(shown.iter().any(|t| t == icons::ARROWS_MERGE));
    assert!(shown.iter().any(|t| t == icons::CHART_LINE));
    // A collapsed group with a soloed member says so on its header.
    for edit in [
        Edit::AddGroup {
            name: "Hats".into(),
            channels: vec![third],
        },
        Edit::SetMonitor {
            id: third,
            muted: false,
            solo: true,
        },
        Edit::FoldGroup {
            id: 1,
            folded: true,
        },
    ] {
        h.state_mut().apply(&edit);
    }
    h.run_steps(2);
    let header = group_header(&h);
    let solo = h.output().shapes.iter().any(|s| {
        matches!(&s.shape, egui::Shape::Text(text)
            if text.galley.text() == "S" && header.contains(text.pos))
    });
    assert!(solo, "the header marks the soloed member");
}

/// D-191: a group made from the channel menu opens its name for typing, with the name
/// selected so typing replaces it.
#[test]
fn a_new_group_opens_its_name_for_typing() {
    let mut h = harness(Fixture::new(3));
    let second = h.state().lane(1, 0.0);
    let name = pos2(h.state().geometry().rack.center().x + 40.0, second.y);
    click(&mut h, name, PointerButton::Secondary, Modifiers::NONE);
    h.get_by_label("Put in new group").click();
    h.run_steps(3);
    h.event(Event::Text("Drums".into()));
    h.key_press(Key::Enter);
    h.run_steps(2);
    assert_eq!(h.state().view.project.groups[0].name, "Drums");
}

/// D-191: a double-click on a collapsed group's lane band expands it.
#[test]
fn double_clicking_a_collapsed_groups_lane_expands_it() {
    let mut h = harness(with_folded_group());
    h.step();
    let header = group_header(&h);
    let band = pos2(h.state().x(3_000.0), header.center().y);
    double_click(&mut h, band);
    assert!(
        h.state().edits.contains(&Edit::FoldGroup {
            id: 1,
            folded: false
        }),
        "{:?}",
        h.state().edits
    );
}

/// D-191: dragging a channel over a group's member says it will join the group.
#[test]
fn dragging_a_channel_into_a_group_says_it_joins() {
    let mut fixture = Fixture::new(4);
    let ids: Vec<_> = fixture.view.project.channels.iter().map(|c| c.id).collect();
    fixture.apply(&Edit::AddGroup {
        name: "Hats".into(),
        channels: vec![ids[1], ids[2], ids[3]],
    });
    let mut h = harness(fixture);
    h.step();
    let grip = h.get_by_label("Reorder Track 1").rect().center();
    // The middle member: Track 1 lands between Track 3 and Track 4, inside the group.
    let target = h.get_by_label("Track 3").rect().center();
    pointer(&h, grip, PointerButton::Primary, true, Modifiers::NONE);
    h.run_steps(2);
    for i in 1..=6 {
        let t = i as f32 / 6.0;
        h.event(Event::PointerMoved(grip + (target - grip) * t));
        h.run_steps(1);
    }
    // The harness never clears the hint bar's offer: start from nothing over the target.
    h.ctx
        .data_mut(|d| d.remove::<crate::widgets::Hint>(egui::Id::new("hint-next")));
    h.event(Event::PointerMoved(target + vec2(1.0, 0.0)));
    h.run_steps(2);
    let hint = h.ctx.data(|d| {
        d.get_temp::<crate::widgets::Hint>(egui::Id::new("hint-next"))
            .map(|hint| hint.text)
    });
    pointer(&h, target, PointerButton::Primary, false, Modifiers::NONE);
    h.run_steps(2);
    assert_eq!(hint.as_deref(), Some("Drop to join Hats"));
    assert_eq!(h.state().view.project.channels[2].group, Some(1));
}

/// D-205: a right-click on a rack knob offers *Set volume…*, which types an exact value.
#[test]
fn a_rack_knob_takes_a_typed_volume_from_its_menu() {
    let mut h = harness(Fixture::new(2));
    let knob = h.get_by_label("Volume of Track 2").rect().center();
    click(&mut h, knob, PointerButton::Secondary, Modifiers::NONE);
    h.run_steps(2);
    let item = h.get_by_label("Set volume…").rect().center();
    click(&mut h, item, PointerButton::Primary, Modifiers::NONE);
    h.run_steps(3);
    type_value(&mut h, "62", Key::Enter);
    assert!((h.state().view.project.channels[1].volume - 0.62).abs() < 1e-6);
    assert_eq!(h.state().view.project.channels[0].volume, 1.0);
    assert_eq!(h.state().edits.len(), 1, "one undo step");
    // Esc keeps the old value.
    click(&mut h, knob, PointerButton::Secondary, Modifiers::NONE);
    h.run_steps(2);
    let item = h.get_by_label("Set volume…").rect().center();
    click(&mut h, item, PointerButton::Primary, Modifiers::NONE);
    h.run_steps(3);
    type_value(&mut h, "10", Key::Escape);
    assert!((h.state().view.project.channels[1].volume - 0.62).abs() < 1e-6);
    assert_eq!(h.state().edits.len(), 1);
}

/// D-191: renaming in place starts with the old name selected. Enter keeps what was typed,
/// Esc keeps the old name, and a name left empty changes nothing.
#[test]
fn channels_and_groups_are_renamed_in_place() {
    let mut fixture = Fixture::new(2);
    let second = fixture.view.project.channels[1].id;
    fixture.apply(&Edit::AddGroup {
        name: "Drums".into(),
        channels: vec![second],
    });
    let mut h = harness(fixture);
    let open = |h: &mut Harness<'_, Fixture>| {
        // egui counts a click within 0.6 s of the one before last as a triple.
        h.run_steps(80);
        let at = h.get_by_label("Track 1").rect().center();
        double_click(h, at);
        let role = egui::accesskit::Role::TextInput;
        let boxes = h.query_all_by_role(role).count();
        assert_eq!(boxes, 1, "the name is a box");
    };
    let name = |h: &Harness<'_, Fixture>| h.state().view.project.channels[0].name.clone();
    open(&mut h);
    type_value(&mut h, "Other", Key::Escape);
    assert_eq!(name(&h), "Track 1");
    open(&mut h);
    type_value(&mut h, " ", Key::Enter);
    assert_eq!(name(&h), "Track 1");
    open(&mut h);
    type_value(&mut h, "Kick", Key::Enter);
    assert_eq!(name(&h), "Kick", "the typed name replaces the old one");

    let fold = crate::i18n::tf("rail-group-fold", &[("group", "Drums".into())]);
    let header = h.get_by_label(&fold).rect().center();
    click(&mut h, header, PointerButton::Secondary, Modifiers::NONE);
    h.run_steps(2);
    h.get_by_label("Rename").click();
    h.run_steps(3);
    type_value(&mut h, "Perc", Key::Enter);
    assert_eq!(h.state().view.project.groups[0].name, "Perc");
    assert_eq!(h.state().edits.len(), 2, "one undo step each");
}
