//! The right dock: Channel settings, the preset picker, the stacking rule and the issue list.

use super::{Fixture, roll::with_piano, workspace};
use crate::{app::Intent, theme, worker::Job};
use eframe::egui::{self, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use hs_core::{Channel, Edit, Target};
use osu_format::SampleSet;
use std::{path::PathBuf, sync::Arc};

#[test]
fn channel_settings_show_an_instruments_kit_and_soundfont_preset() {
    use hs_core::{
        InstrumentSource,
        instrument::{Kit, KitVariant, MiddleC, SoundFontPreset, VariantRule},
    };
    use hs_session::keysounds::PresetInfo;
    struct Dock {
        inspector: crate::editor::inspector::Inspector,
        fixture: Fixture,
        soundfonts: crate::worker::SoundFonts,
        intents: Vec<Intent>,
    }
    let variant = |name: &str, length_ms| KitVariant {
        name: name.into(),
        length_ms,
        keys: (60..72).map(|k| (k, format!("Piano_{k}.wav"))).collect(),
    };
    let kit = Kit {
        library_path: PathBuf::from("Library").join("Grand"),
        name: "Grand".into(),
        middle_c: Some(MiddleC::C5),
        variants: vec![variant("short", 300), variant("long", 2400)],
        variant_rule: VariantRule::ByLength,
        cut_at_note_end: true,
    };
    let font = PathBuf::from("Synthetic.sf2");
    let mut fixture = Fixture::new(0);
    let mut piano = Channel::instrument(0, "Piano", Some(InstrumentSource::Kit(kit)));
    piano.id = 0;
    fixture.view.project.add_channel(piano);
    let sf = SoundFontPreset {
        path: font.clone(),
        sha256: "00".into(),
        bank: 0,
        preset: 0,
        render_velocity: 127,
    };
    fixture.view.project.add_channel(Channel::instrument(
        0,
        "Strings",
        Some(InstrumentSource::SoundFont(sf)),
    ));
    fixture
        .view
        .missing_keys
        .insert(1, vec![(500, 30), (750, 31)]);
    fixture.timeline.channel = Some(1);
    let presets = vec![
        PresetInfo {
            bank: 0,
            preset: 0,
            name: "Sine".into(),
        },
        PresetInfo {
            bank: 0,
            preset: 48,
            name: "Strings".into(),
        },
    ];
    let dock = Dock {
        inspector: Default::default(),
        fixture,
        soundfonts: Arc::new(vec![(font.clone(), Ok(presets))]),
        intents: Vec::new(),
    };
    let mut initialized = false;
    let mut h = Harness::builder()
        .with_size(vec2(360.0, 900.0))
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
                    &d.soundfonts,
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
    let _ = h.get_by_label_contains("2 notes are on keys this sound has no sample for");
    let _ = h.get_by_label("12 keys · 2 lengths");
    h.get_by_label("C4").click();
    h.run_steps(3);
    h.get_by_label("Play middle C (MIDI 60) with this kit")
        .click();
    h.run_steps(3);
    let jobs: Vec<String> = h
        .state()
        .intents
        .iter()
        .filter_map(|i| match i {
            Intent::Job(Job::KitMiddleC { channel, middle_c }) => {
                Some(format!("middle C {channel} {middle_c:?}"))
            }
            Intent::Job(Job::AuditionNote { channel, key, .. }) => {
                Some(format!("play {channel} {key}"))
            }
            _ => None,
        })
        .collect();
    assert_eq!(jobs, ["middle C 1 C4", "play 1 60"]);
    // Cutting at the note's end can be turned off for a kit (D-107).
    h.get_by_label("Cut at note end").click();
    h.run_steps(3);
    assert!(h.state().intents.iter().any(|i| matches!(
        i,
        Intent::Job(Job::Edit(Edit::SetChannel { id: 1, props }))
            if matches!(&props.instrument, Some(InstrumentSource::Kit(k)) if !k.cut_at_note_end)
    )));

    // The SoundFont channel's preset opens the picker on its SoundFont (D-116).
    h.state_mut().fixture.timeline.channel = Some(2);
    h.state_mut().intents.clear();
    h.run_steps(3);
    h.get_by_label_contains("000:000  Sine").click();
    h.run_steps(3);
    assert!(h.state().intents.iter().any(|i| matches!(
        i,
        Intent::Editor(crate::editor::EditorAction::PickPreset(
            0,
            crate::editor::preset_picker::PresetFor::Channel(Some(2))
        ))
    )));
}

#[test]
fn the_preset_picker_searches_and_uses_a_preset() {
    use crate::editor::preset_picker::{PresetFor, PresetPicker};
    use hs_session::keysounds::PresetInfo;
    struct Picker {
        picker: PresetPicker,
        soundfonts: crate::worker::SoundFonts,
        intents: Vec<Intent>,
        closed: bool,
    }
    let font = PathBuf::from("Synthetic.sf2");
    let preset = |preset, name: &str| PresetInfo {
        bank: 0,
        preset,
        name: name.into(),
    };
    let presets = vec![
        preset(0, "Piano"),
        preset(48, "Strings"),
        preset(49, "Slow Strings"),
    ];
    let state = Picker {
        picker: PresetPicker::new(font.clone(), PresetFor::Channel(None)),
        soundfonts: Arc::new(vec![(font.clone(), Ok(presets))]),
        intents: Vec::new(),
        closed: false,
    };
    let mut initialized = false;
    let mut h = Harness::builder()
        .with_size(vec2(800.0, 700.0))
        .build_state(
            move |ctx, p: &mut Picker| {
                if !initialized {
                    theme::install(ctx);
                    initialized = true;
                    return;
                }
                let mut intents = Vec::new();
                if !p.closed {
                    p.closed = p.picker.show(
                        ctx,
                        &p.soundfonts,
                        "for a new instrument channel",
                        None,
                        None,
                        &mut |i| intents.push(i),
                    );
                }
                p.intents.extend(intents);
            },
            state,
        );
    h.run_steps(3);
    let _ = h.get_by_label("000:000  Piano");
    h.get_by_role(egui::accesskit::Role::TextInput)
        .type_text("slow");
    h.run_steps(3);
    assert!(
        h.query_by_label("000:000  Piano").is_none(),
        "the search filters"
    );
    h.get_by_label("000:049  Slow Strings").click();
    h.run_steps(3);
    assert!(h.state().closed);
    assert!(h.state().intents.iter().any(|i| matches!(
        i,
        Intent::Job(Job::UseSoundFont { channel: None, path, bank: 0, preset: 49 }) if *path == font
    )));
}

/// D-125: a merge of sample sets is listed on the merged channel, with words for why.
#[test]
fn the_issue_list_says_where_sample_sets_merge() {
    use crate::editor::render_data::IssueKind;
    let mut fixture = Fixture::new(2).diff();
    fixture.view.project.channels[1].sample_set = SampleSet::Normal;
    let ids: Vec<_> = fixture.view.project.channels.iter().map(|c| c.id).collect();
    let clash = hs_core::packing::SetClash {
        time: 500,
        target: Target::Edge(0),
        additions: false,
        winner: ids[0],
        merged: vec![ids[1]],
        events: vec![(ids[1], 500)],
    };
    let project = fixture.view.project.clone();
    fixture.view.layer.add_set_clashes(&project, &[clash]);
    let issue = *fixture
        .view
        .layer
        .issues
        .iter()
        .find(|i| i.kind == IssueKind::SetsMerged)
        .expect("listed");
    assert_eq!((issue.time, issue.channel), (500, Some(ids[1])));
    assert_eq!(fixture.view.layer.issue_groups[6].len(), 1);
    assert_eq!(
        fixture.view.layer.merges[&(500, Some(ids[1]))].describe(),
        "Track 2 (normal-hitnormal) is mixed into the soft set, because Track 1 is the highest channel playing hitnormals here. Players who ignore beatmap hitsounds hear the soft skin sound."
    );
    // The base layer has no review, so it lists nothing.
    let mut base = Fixture::new(2);
    let project = base.view.project.clone();
    base.view.layer.add_set_clashes(&project, &[]);
    assert!(base.view.layer.issues.is_empty());
}

/// keysounds.md §12.6, §12.8: a difficulty's review lists notes on keys the kit lacks, at
/// moments heard there, and the moments where a sample gets cut short.
#[test]
fn the_issue_list_shows_missing_keys_and_samples_cut_short() {
    use crate::editor::render_data::IssueKind;
    let mut fixture = with_piano().diff();
    let missing = std::collections::BTreeMap::from([(2, vec![(500, 60), (500, 64), (9000, 61)])]);
    fixture.view.layer.add_sound_issues(&missing, &[1500]);
    let kinds: Vec<_> = fixture
        .view
        .layer
        .issues
        .iter()
        .filter(|i| matches!(i.kind, IssueKind::MissingKey | IssueKind::CutShort))
        .map(|i| (i.kind, i.time, i.channel))
        .collect();
    assert_eq!(
        kinds,
        [
            (IssueKind::MissingKey, 500, Some(2)),
            (IssueKind::CutShort, 1500, None),
        ],
        "one entry per moment, and none for notes the difficulty doesn't hear"
    );
    assert_eq!(fixture.view.layer.issue_groups[4].len(), 1);
    // Jumping to it selects the moment.
    let issue = fixture
        .view
        .layer
        .issues
        .iter()
        .copied()
        .find(|i| i.kind == IssueKind::MissingKey)
        .unwrap();
    let mut intents = Vec::new();
    fixture
        .timeline
        .select_issue(&fixture.view, issue, &mut |i| intents.push(i));
    assert_eq!(fixture.timeline.selection, [(2, 500)].into());
    // The base layer has no issue list.
    let mut base = with_piano();
    base.view.layer.add_sound_issues(&missing, &[1500]);
    assert!(base.view.layer.issues.is_empty());
}

/// D-158: a count in *How the base layer lands here* filters the issues below it, and
/// a second click clears the filter.
#[test]
fn review_counts_toggle_the_issue_filter() {
    use crate::editor::render_data::IssueKind;
    let fixture = Fixture::new(2).diff();
    let mut editor = crate::editor::Editor::new(None);
    editor.layer_changed(true);
    let mut h = workspace(fixture, editor);
    assert!(h.state().editor.inspector.filter.is_none());
    h.get_by_label("Filter issues to Empty").click();
    h.run_steps(2);
    assert!(h.state().editor.inspector.filter == Some(IssueKind::Empty));
    h.get_by_label("Filter issues to Custom ticks").click();
    h.run_steps(2);
    assert!(h.state().editor.inspector.filter == Some(IssueKind::Tick));
    h.get_by_label("Filter issues to Custom ticks").click();
    h.run_steps(2);
    assert!(h.state().editor.inspector.filter.is_none());
}

/// The Channel settings' *When stacked* switch sets the channel's rule (D-178).
#[test]
fn the_when_stacked_switch_sets_the_rule() {
    use crate::editor::Panel;
    let fixture = Fixture::new(2);
    let id = fixture.view.project.channels[1].id;
    let mut editor = crate::editor::Editor::new(None);
    editor.timeline.channel = Some(id);
    editor.set_panel(Panel::Channel, true);
    let mut h = workspace(fixture, editor);
    h.run_steps(3);
    h.get_by_label("Mix in").click();
    h.run_steps(3);
    let set = h.state().intents.iter().any(|intent| {
        matches!(intent, Intent::Job(Job::Edit(Edit::SetChannel { id: c, props }))
            if *c == id && props.stacked == hs_core::Stacked::Mix)
    });
    assert!(set, "a SetChannel with the Mix rule was sent");
}

#[test]
fn index_costs_read_as_a_short_change() {
    assert_eq!(
        crate::editor::inspector::index_cost(4, 7),
        "+3 custom indices (4 → 7)"
    );
    assert_eq!(
        crate::editor::inspector::index_cost(4, 5),
        "+1 custom index (4 → 5)"
    );
    assert_eq!(
        crate::editor::inspector::index_cost(5, 3),
        "−2 custom indices (5 → 3)"
    );
    assert_eq!(
        crate::editor::inspector::index_cost(4, 4),
        "No extra custom indices (4)"
    );
}

/// D-188: Mix in shows what it costs, and the top channel's rule can't be changed.
#[test]
fn mix_in_shows_its_cost_and_the_top_channel_has_no_rule() {
    use crate::editor::Panel;
    let mut fixture = Fixture::new(2);
    let ids: Vec<_> = fixture.view.project.channels.iter().map(|c| c.id).collect();
    fixture.view.project.channels[1].stacked = hs_core::Stacked::Mix;
    fixture.view.stacked_costs.insert(ids[1], (6, 4));
    let mut editor = crate::editor::Editor::new(None);
    editor.timeline.channel = Some(ids[1]);
    editor.set_panel(Panel::Channel, true);
    let mut h = workspace(fixture, editor);
    h.run_steps(3);
    let _ = h.get_by_label_contains("+2 custom indices (4 → 6)");
    // The top channel.
    h.state_mut().editor.timeline.channel = Some(ids[0]);
    h.run_steps(3);
    let _ = h.get_by_label_contains("Nothing sits above the top channel");
    h.get_by_label("Mix in").click();
    h.run_steps(3);
    assert!(
        !h.state()
            .intents
            .iter()
            .any(|i| matches!(i, Intent::Job(Job::Edit(Edit::SetChannel { .. })))),
        "the top channel's rule doesn't change"
    );
}

/// D-190: a difficulty whose .osu is gone can leave the project from its own panel.
#[test]
fn a_missing_difficultys_panel_removes_it() {
    use crate::editor::Panel;
    let mut fixture = Fixture::new(2).diff();
    fixture.view.available_diffs.clear();
    let mut editor = crate::editor::Editor::new(None);
    editor.layer_changed(true);
    editor.set_panel(Panel::Review, true);
    let mut h = workspace(fixture, editor);
    h.run_steps(3);
    h.get_by_label_contains("Remove from project").click();
    h.run_steps(3);
    assert!(h.state().intents.iter().any(|i| matches!(
        i,
        Intent::Job(Job::Edit(Edit::RemoveDiff { file })) if file == "hard.osu"
    )));
}
