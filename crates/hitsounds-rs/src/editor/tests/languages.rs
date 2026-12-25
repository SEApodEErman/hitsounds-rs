//! The whole workspace at its smallest window, in every language (D-153), and the palette.

use super::{Fixture, Workspace, clips::with_clip, roll::with_piano, workspace_at};
use crate::editor::{EditorAction, render_data::Layer, ruler::BeatGrid};
use crate::theme;
use eframe::egui;
use egui_kittest::{Harness, kittest::Queryable};
use hs_core::{DiffProfile, Edit};

/// Checks one workspace for localization.md §15.3: everything on screen, no control over
/// another, and every docked panel's controls inside that panel.
pub(super) fn check_workspace(
    problems: &mut crate::layout_check::Problems,
    h: &Harness<'_, Workspace>,
) {
    use crate::layout_check::placed;
    use egui::containers::panel::PanelState;
    let widgets = placed(h);
    let window = h.ctx.content_rect();
    problems.on_screen(&widgets, window.size());
    problems.apart(&widgets, window);
    use egui::Id;
    for (id, what) in [
        (Id::new("header"), "title bar"),
        (Id::new("toolbar"), "toolbar"),
        (Id::new("layer-bar"), "layer strip"),
        (Id::new("library-pane"), "Browser"),
        (Id::new("inspector-pane"), "inspector"),
        (Id::new("piano-roll"), "piano roll"),
        (Id::new("status"), "status bar"),
    ] {
        if let Some(panel) = PanelState::load(&h.ctx, id) {
            problems.inside(&widgets, panel.rect, what);
        }
    }
}

/// localization.md §15.3, §15.6: a difficulty layer with Difficulty review open, under
/// the title bar, fits in every language at the default window and the smallest window
/// (D-63): the toolbar folds its words by the room they need, the rack's Song / Stem
/// switch and Use shared button keep to the rack, and nothing runs past its panel.
#[test]
fn difficulty_workspace_fits_in_every_language() {
    use crate::editor::{Panel, Words};
    use crate::{i18n::Locale, layout_check};
    layout_check::every_locale(|locale, size| {
        let mut problems = layout_check::Problems::new("Difficulty review", locale, size);
        let mut fixture = Fixture::new(2).diff();
        // Its own hit volume, so the rack shows Use shared.
        fixture.view.project.diffs[0].volume = Some(Default::default());
        let mut editor = crate::editor::Editor::new(None);
        editor.layer_changed(true);
        editor.set_panel(Panel::Review, true);
        let mut h = workspace_at(fixture, editor, size, true);
        // The toolbar settles on its words within a few frames.
        h.run_steps(6);
        check_workspace(&mut problems, &h);
        let words = h.state().editor.words.words;
        // English spells out every word, panel names included, at the default size.
        if locale == Locale::En && size.x >= theme::INITIAL_WIDTH && words < Words::Panels {
            problems.fail(format_args!("the toolbar dropped words: {words:?}"));
        }
        for key in ["rail-song", "rail-stem", "rail-use-shared"] {
            let text = crate::i18n::t(key);
            if h.query_by_label(&text).is_none() {
                problems.fail(format_args!("{key} ({text:?}) is not drawn"));
            }
        }
        problems.into_report()
    });
}

/// localization.md §15.3: with no channel selected nothing holds the right dock open, so
/// at the smallest window its tabs have the least room beside the close button.
#[test]
fn an_empty_right_dock_fits_in_every_language() {
    use crate::layout_check;
    layout_check::every_locale(|locale, size| {
        let mut problems = layout_check::Problems::new("Right dock", locale, size);
        let editor = crate::editor::Editor::new(None);
        let mut h = workspace_at(Fixture::new(2), editor, size, true);
        h.run_steps(6);
        check_workspace(&mut problems, &h);
        problems.into_report()
    });
}

/// localization.md §15.3, §15.6: the Base layer with Channel settings and the piano roll
/// open on an instrument fits in every language at both window sizes.
#[test]
fn piano_roll_workspace_fits_in_every_language() {
    use crate::editor::Panel;
    use crate::layout_check;
    layout_check::every_locale(|locale, size| {
        let mut problems = layout_check::Problems::new("Piano roll", locale, size);
        let mut editor = crate::editor::Editor::new(None);
        editor.timeline.channel = Some(2);
        editor.piano.fold.insert(2, false);
        editor.set_panel(Panel::Piano, true);
        editor.set_panel(Panel::Channel, true);
        // A difficulty to pick as the Base layer's Guide.
        let mut fixture = with_piano();
        fixture
            .view
            .project
            .diffs
            .push(DiffProfile::new("hard.osu", "Hard"));
        fixture.view.available_diffs.push("hard.osu".into());
        let mut h = workspace_at(fixture, editor, size, true);
        h.run_steps(6);
        if h.state().editor.piano.layout.is_none() {
            problems.fail(format_args!("the piano roll shows no instrument"));
        }
        // The header folds only when short of room: English keeps every word at the
        // default size.
        let caption = crate::i18n::t("piano-check-against");
        if locale == crate::i18n::Locale::En
            && size.x >= theme::INITIAL_WIDTH
            && h.query_by_label(&caption).is_none()
        {
            problems.fail(format_args!("the header folded away {caption:?}"));
        }
        check_workspace(&mut problems, &h);
        problems.into_report()
    });
}

/// localization.md §15.3: a rack with a group header, and Channel settings on a channel
/// whose *when stacked* rule is Mix in, fit in every language (D-177, D-178).
#[test]
fn groups_and_the_stacked_rule_fit_in_every_language() {
    use crate::editor::Panel;
    use crate::layout_check;
    layout_check::every_locale(|locale, size| {
        let mut problems = layout_check::Problems::new("Groups and When stacked", locale, size);
        let mut fixture = Fixture::new(3);
        let members = vec![
            fixture.view.project.channels[1].id,
            fixture.view.project.channels[2].id,
        ];
        fixture
            .view
            .project
            .apply(&Edit::AddGroup {
                name: "Drums".into(),
                channels: members,
            })
            .unwrap();
        fixture.view.project.channels[0].stacked = hs_core::Stacked::Mix;
        fixture.view.layer =
            Layer::new(&fixture.view.project, None, BeatGrid::default(), None, None);
        let mut editor = crate::editor::Editor::new(None);
        editor.timeline.channel = Some(fixture.view.project.channels[0].id);
        editor.set_panel(Panel::Channel, true);
        let mut h = workspace_at(fixture, editor, size, true);
        h.run_steps(6);
        check_workspace(&mut problems, &h);
        for key in [
            "channel-when-stacked",
            "channel-stacked-keep",
            "channel-stacked-drop",
            "channel-stacked-mix",
        ] {
            let text = crate::i18n::t(key);
            if h.query_by_label(&text).is_none() {
                problems.fail(format_args!("{key} ({text:?}) is not drawn"));
            }
        }
        let fold = crate::i18n::tf("rail-group-fold", &[("group", "Drums".into())]);
        if h.query_by_label(&fold).is_none() {
            problems.fail(format_args!("the group header ({fold:?}) is not drawn"));
        }
        problems.into_report()
    });
}

/// localization.md §15.3: the Clips strip and the pattern editor fit in every language at
/// both window sizes (D-181).
#[test]
fn clips_and_the_pattern_editor_fit_in_every_language() {
    use crate::layout_check;
    layout_check::every_locale(|locale, size| {
        let mut problems = layout_check::Problems::new("Pattern editor", locale, size);
        let fixture = with_clip();
        let pattern = fixture.view.project.patterns[0].clone();
        let mut editor = crate::editor::Editor::new(None);
        editor.timeline.clips.open(&pattern);
        let mut h = workspace_at(fixture, editor, size, true);
        h.run_steps(6);
        let widgets = crate::layout_check::placed(&h);
        problems.on_screen(&widgets, h.ctx.content_rect().size());
        for key in ["pattern-name", "pattern-length", "pattern-snap"] {
            let text = crate::i18n::t(key);
            if h.query_all_by_label(&text).next().is_none() {
                problems.fail(format_args!("{key} ({text:?}) is not drawn"));
            }
        }
        let cell = crate::i18n::tf(
            "pattern-cell",
            &[
                ("channel", "Track 1".into()),
                ("beat", 1.into()),
                ("step", 1.into()),
            ],
        );
        if h.query_by_label(&cell).is_none() {
            problems.fail(format_args!("the first step cell ({cell:?}) is not drawn"));
        }
        if h.query_by_label(&crate::i18n::t("clips-strip")).is_none() {
            problems.fail(format_args!("the Clips strip is not drawn"));
        }
        problems.into_report()
    });
}

/// D-183, D-185: the palette offers the new actions where they make sense.
#[test]
fn the_palette_offers_patterns_groups_rows_and_the_volume_curve() {
    let mut fixture = Fixture::new(2);
    let first = fixture.view.project.channels[0].id;
    fixture.apply(&Edit::AddGroup {
        name: "Drums".into(),
        channels: vec![first],
    });
    fixture.apply(&Edit::SetRowHeight {
        id: first,
        height: Some(60),
    });
    let mut editor = crate::editor::Editor::new(None);
    editor.select_channel(first);
    editor.timeline.selection.insert((first, 500));
    let offer = |view, editor: &crate::editor::Editor| crate::palette::Offer {
        project: Some(view),
        ready: true,
        exporting: false,
        playing: false,
        separating: false,
        larger: None,
        smaller: None,
        levels: Default::default(),
        editor: Some(editor.status(view)),
    };
    let acts: Vec<EditorAction> = crate::palette::editor_acts(&offer(&fixture.view, &editor))
        .into_iter()
        .map(|(_, act)| act)
        .collect();
    for wanted in [
        EditorAction::MakePattern,
        EditorAction::NewPattern,
        EditorAction::FoldGroups(true),
        EditorAction::ResetRowHeights,
        EditorAction::EditLevel(Some(first)),
    ] {
        assert!(acts.contains(&wanted), "{wanted:?} in {acts:?}");
    }
    assert!(
        !acts.contains(&EditorAction::FoldGroups(false)),
        "nothing is collapsed"
    );
    // On a difficulty layer there are no patterns.
    let diff = Fixture::new(2).diff();
    let acts: Vec<EditorAction> = crate::palette::editor_acts(&offer(&diff.view, &editor))
        .into_iter()
        .map(|(_, act)| act)
        .collect();
    assert!(!acts.contains(&EditorAction::NewPattern));
}
