//! Hitsound templates (D-216): the Browser's Templates tab and the other ways in.

use super::{
    Fixture, Workspace, click, harness, pointer, rack::pending_midi, take_hint, workspace,
};
use crate::editor::{
    Editor, browser::BrowserTab, channel_rack::DragItem, render_data::Layer, ruler::BeatGrid,
    template_menu::can_save,
};
use crate::{
    app::Intent,
    worker::{Job, TemplateSource},
};
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, accesskit::Role, pos2};
use egui_kittest::{Harness, kittest::Queryable};
use hs_core::project::{DefaultHitnormal, DefaultHitnormalSource, Project};
use hs_core::{
    BuiltinTemplate, Channel, Edit, FallbackTarget, SampleSource, SliderSample, Template,
};
use hs_session::template_folder::{Listing, SavedTemplate};
use osu_format::{Hitsound, SampleSet};
use std::{path::PathBuf, sync::Arc};

pub(super) fn dir(name: &str) -> PathBuf {
    PathBuf::from("templates").join(name)
}

/// Two saved templates: *My rack*, with a Soft group of Clap (a sample file) and Hat (the
/// skin's) beside Kick (another file) and every project-wide sound, and *Layout*, which
/// has no files.
pub(super) fn listing() -> Arc<Listing> {
    let mut project = Project::new("Song", "mapset");
    let file = |name: &str| SampleSource::File {
        path: format!("samples/{name}").into(),
    };
    for (name, sound, sample) in [
        ("Clap", Hitsound::Clap, Some("soft-hitclap.wav")),
        ("Hat", Hitsound::Whistle, None),
        ("Kick", Hitsound::Normal, Some("kick.wav")),
    ] {
        let mut channel = Channel::new(0, name, SampleSet::Soft, sound);
        if let Some(sample) = sample {
            channel.sample = file(sample);
        }
        project.add_channel(channel);
    }
    let group = Edit::AddGroup {
        name: "Soft".into(),
        channels: vec![1, 2],
    };
    project.apply(&group).unwrap();
    project.fallback = FallbackTarget::Channel(3);
    project.export.default_hitnormal = DefaultHitnormal::new(DefaultHitnormalSource::File {
        path: "samples/base.wav".into(),
    });
    project.export.slider_samples.slide.all = SliderSample::Silent;
    let saved = |name: &str, template: Template| SavedTemplate {
        dir: dir(name),
        template: Template {
            name: name.into(),
            ..template
        },
    };
    Arc::new(Listing {
        templates: vec![
            saved("Layout", Template::starter_drum_kit()),
            saved("My rack", Template::from_project(&project, "", None).0),
        ],
        skipped: Vec::new(),
    })
}

/// The workspace with Templates open. There is no sample library, which it doesn't need.
fn templates_tab(fixture: Fixture) -> Harness<'static, Workspace> {
    let mut editor = Editor::new(None);
    editor.browser.tab = BrowserTab::Templates;
    let mut h = workspace(fixture, editor);
    h.state_mut().state.templates = listing();
    h.run_steps(3);
    h
}

/// The jobs asked for since the last call.
fn jobs(h: &mut Harness<'_, Workspace>) -> Vec<Job> {
    std::mem::take(&mut h.state_mut().intents)
        .into_iter()
        .filter_map(|intent| match intent {
            Intent::Job(job) => Some(job),
            _ => None,
        })
        .collect()
}

fn click_at(h: &mut Harness<'_, Workspace>, label: &str, button: PointerButton, times: usize) {
    let pos = h.get_by_label_contains(label).rect().center();
    click_pos(h, pos, button, times);
}

fn click_pos(h: &mut Harness<'_, Workspace>, pos: Pos2, button: PointerButton, times: usize) {
    // egui counts a click within 0.6 s of the one before last as a triple.
    h.run_steps(if times == 2 { 80 } else { 1 });
    h.hover_at(pos);
    for _ in 0..times {
        for pressed in [true, false] {
            h.event(Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        h.step();
    }
    h.run_steps(3);
}

/// Whether the Browser has a button that reads `label`; the toolbar has a *Delete* too.
fn in_dock(h: &Harness<'_, Workspace>, label: &str) -> Option<Pos2> {
    h.query_all_by_label(label)
        .map(|node| node.rect())
        .find(|rect| rect.right() < crate::theme::LIBRARY_WIDTH + 8.0)
        .map(|rect| rect.center())
}

/// Whether a name is being typed: the search box is the tab's other text box.
fn is_renaming(h: &Harness<'_, Workspace>) -> bool {
    match h.query_all_by_role(Role::TextInput).count() {
        1 => false,
        2 => true,
        other => panic!("{other} text boxes"),
    }
}

const EXPAND: &str = "Show the channels of My rack";
const COLLAPSE: &str = "Hide the channels of My rack";

#[test]
fn a_template_opens_to_its_channels_and_plays_their_files() {
    let mut h = templates_tab(Fixture::new(1));
    assert!(h.query_by_label_contains("Clap ·").is_none(), "closed");
    h.get_by_label(EXPAND).click();
    h.run_steps(3);
    for line in [
        "Soft",
        "Clap · Soft · Clap · soft-hitclap.wav",
        "Hat · Soft · Whistle · Skin sample",
        "Kick · Soft · Normal · kick.wav",
        "Default hitnormal · base.wav",
        "Fallback · Kick",
        "Slider sounds",
    ] {
        assert!(h.query_by_label(line).is_some(), "{line}");
    }
    // Select Layout first, then click a child row of My rack: My rack becomes selected
    // (and clicking Layout right after My rack's caret must not double-click-add Layout).
    click_at(&mut h, "Layout 4", PointerButton::Primary, 1);
    assert!(jobs(&mut h).is_empty());
    let _ = h.get_by_label("Layout");
    h.get_by_label_contains("Kick · Soft").click();
    h.run_steps(3);
    assert!(matches!(
        jobs(&mut h).as_slice(),
        [Job::AuditionTemplateChannel { dir: from, channel: 2 }] if *from == dir("My rack")
    ));
    let _ = h.get_by_label("3 channels · 3 samples");
    // D-157: the skin's own sound isn't played.
    click_at(&mut h, "Hat · Soft", PointerButton::Primary, 1);
    assert!(jobs(&mut h).is_empty());
    h.get_by_label(COLLAPSE).click();
    h.run_steps(3);
    assert!(h.query_by_label_contains("Clap ·").is_none());
}

#[test]
fn a_double_click_adds_a_template_and_leaves_the_list_as_it_is() {
    let mut h = templates_tab(Fixture::new(0));
    click_at(&mut h, "My rack 3", PointerButton::Primary, 2);
    let got = jobs(&mut h);
    let kinds: Vec<_> = got.iter().map(Job::busy).collect();
    assert!(
        matches!(
            got.as_slice(),
            [Job::ApplyTemplate { template: TemplateSource::Saved(from), with_samples: true }]
                if *from == dir("My rack")
        ),
        "got {kinds:?}"
    );
    assert!(h.query_by_label(EXPAND).is_some(), "still closed");
    // The click selected it, so the action bar offers both Add and Without samples.
    let _ = h.get_by_label("3 channels · 3 samples");
    h.get_by_label("Add to project").click();
    h.run_steps(3);
    assert!(matches!(
        jobs(&mut h).as_slice(),
        [Job::ApplyTemplate {
            with_samples: true,
            ..
        }]
    ));
    h.get_by_label("Without samples").click();
    h.run_steps(3);
    assert!(matches!(
        jobs(&mut h).as_slice(),
        [Job::ApplyTemplate {
            with_samples: false,
            ..
        }]
    ));
    click_at(&mut h, "Starter drum kit 4", PointerButton::Primary, 2);
    assert!(matches!(
        jobs(&mut h).as_slice(),
        [Job::ApplyTemplate {
            template: TemplateSource::Builtin(BuiltinTemplate::StarterDrumKit),
            ..
        }]
    ));
}

#[test]
fn a_right_click_offers_the_rest() {
    let mut h = templates_tab(Fixture::new(1));
    let menu = |h: &mut Harness<'_, Workspace>, row: &str, item: &str| {
        click_at(h, row, PointerButton::Secondary, 1);
        // The action bar has a button of the same name: the menu's comes last.
        h.get_all_by_label(item).last().unwrap().click();
        h.run_steps(3);
        jobs(h)
    };
    assert!(matches!(
        menu(&mut h, "My rack 3", "Add without samples").as_slice(),
        [Job::ApplyTemplate {
            with_samples: false,
            ..
        }]
    ));
    // Updating asks before replacing the template, naming both channel counts.
    assert!(menu(&mut h, "My rack 3", "Update from current setup…").is_empty());
    let _ = h.get_by_label("Replace My rack (3) with this project's 1 channel?");
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(in_dock(&h, "Replace").is_none(), "Esc cancels update");
    assert!(menu(&mut h, "My rack 3", "Update from current setup…").is_empty());
    let replace = in_dock(&h, "Replace").expect("the bar asks");
    click_pos(&mut h, replace, PointerButton::Primary, 1);
    assert!(matches!(
        jobs(&mut h).as_slice(),
        [Job::UpdateTemplate(from)] if *from == dir("My rack")
    ));
    assert!(matches!(
        menu(&mut h, "My rack 3", "Add to project").as_slice(),
        [Job::ApplyTemplate {
            with_samples: true,
            ..
        }]
    ));

    assert!(menu(&mut h, "My rack 3", "Rename").is_empty());
    h.event(Event::Text("Drums".into()));
    h.step();
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert!(matches!(
        jobs(&mut h).as_slice(),
        [Job::RenameTemplate { name, .. }] if name == "Drums"
    ));

    // Deleting asks first, in the action bar, and Esc dismisses it too.
    assert!(menu(&mut h, "My rack 3", "Delete…").is_empty());
    let _ = h.get_by_label("Delete My rack and its samples?");
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(in_dock(&h, "Delete").is_none(), "Esc cancels delete");
    assert!(menu(&mut h, "My rack 3", "Delete…").is_empty());
    h.get_by_label("Cancel").click();
    h.run_steps(3);
    assert!(in_dock(&h, "Delete").is_none());
    assert!(menu(&mut h, "My rack 3", "Delete…").is_empty());
    let delete = in_dock(&h, "Delete").expect("the bar asks");
    click_pos(&mut h, delete, PointerButton::Primary, 1);
    assert!(matches!(
        jobs(&mut h).as_slice(),
        [Job::DeleteTemplate(from)] if *from == dir("My rack")
    ));

    // One without files has no samples to leave out, and the app's own can't be changed.
    click_at(&mut h, "Layout 4", PointerButton::Secondary, 1);
    assert!(h.query_by_label("Rename").is_some());
    assert!(h.query_by_label("Add without samples").is_none());
    h.key_press(Key::Escape);
    h.run_steps(3);
    click_at(&mut h, "Starter drum kit 4", PointerButton::Secondary, 1);
    for item in ["Rename", "Delete…", "Update from current setup…"] {
        assert!(h.query_by_label(item).is_none(), "{item}");
    }
}

/// D-191: a template just saved shows in the Browser, wherever it was, with its name
/// ready to be typed over.
#[test]
fn a_saved_template_is_shown_ready_to_be_named() {
    let mut editor = Editor::new(None);
    editor.browser_open = false;
    let mut h = workspace(Fixture::new(1), editor);
    h.state_mut().state.templates = listing();
    h.state_mut()
        .editor
        .show_template(dir("My rack"), "My rack");
    h.run_steps(4);
    assert!(is_renaming(&h));
    h.event(Event::Text("Drums".into()));
    h.step();
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert!(matches!(
        jobs(&mut h).as_slice(),
        [Job::RenameTemplate { dir: from, name }]
            if *from == dir("My rack") && name == "Drums"
    ));
    // Gone from the disk: the list forgets it, and its box and selection with it.
    h.state_mut()
        .editor
        .show_template(dir("My rack"), "My rack");
    h.state_mut().state.templates = Arc::default();
    h.run_steps(3);
    assert!(!is_renaming(&h));
    let _ = h.get_by_label("Double-click a template to add its channels.");
}

/// Pressing and releasing Escape within a single frame cancels an inline rename instead
/// of committing the typed draft.
#[test]
fn escape_cancels_inline_rename_even_on_a_single_frame_tap() {
    let mut h = templates_tab(Fixture::new(1));
    h.state_mut()
        .editor
        .show_template(dir("My rack"), "My rack");
    h.run_steps(3);
    h.event(Event::Text("Garbage".into()));
    h.step();
    for pressed in [true, false] {
        h.event(Event::Key {
            key: Key::Escape,
            physical_key: Some(Key::Escape),
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
    }
    h.run_steps(3);
    assert!(
        jobs(&mut h).is_empty(),
        "Escape must cancel without emitting RenameTemplate"
    );
    assert!(!is_renaming(&h));

    // Same for channel inline rename.
    let channel = h.state().state.active.as_ref().unwrap().project.channels[0].clone();
    h.state_mut().editor.timeline.rack.start_rename(&channel);
    h.run_steps(3);
    h.event(Event::Text("QQQ".into()));
    h.step();
    for pressed in [true, false] {
        h.event(Event::Key {
            key: Key::Escape,
            physical_key: Some(Key::Escape),
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
    }
    h.run_steps(3);
    assert!(
        jobs(&mut h).is_empty(),
        "Escape must cancel channel rename without emitting SetChannel"
    );
}

#[test]
fn a_setup_is_saved_from_the_tab_the_edit_menu_and_a_group() {
    let mut fixture = Fixture::new(2);
    fixture.apply(&Edit::AddGroup {
        name: "Drums".into(),
        channels: vec![1],
    });
    let mut h = templates_tab(fixture);
    h.get_by_label("Save current setup as template").click();
    h.run_steps(3);
    assert!(matches!(
        jobs(&mut h).as_slice(),
        [Job::SaveTemplate { group: None }]
    ));
    h.get_by_label("Rescan templates").click();
    h.run_steps(3);
    assert!(matches!(jobs(&mut h).as_slice(), [Job::RescanTemplates]));
    let fold = crate::i18n::tf("rail-group-fold", &[("group", "Drums".into())]);
    click_at(&mut h, &fold, PointerButton::Secondary, 1);
    h.get_by_label("Save group as template").click();
    h.run_steps(3);
    assert!(matches!(
        jobs(&mut h).as_slice(),
        [Job::SaveTemplate { group: Some(1) }]
    ));
}

/// There has to be a sample channel in the project itself.
#[test]
fn only_a_setup_that_is_there_can_be_saved() {
    let mut fixture = Fixture::new(1);
    assert!(can_save(&fixture.view, None));
    assert!(!can_save(&fixture.view, Some(1)), "no such group");
    fixture.view.import = Some(Arc::new(pending_midi(9)));
    assert!(!can_save(&fixture.view, None), "an import waits");
    let mut fixture = Fixture::new(0);
    assert!(!can_save(&fixture.view, None));
    let piano = Channel::instrument(0, "Piano", None);
    fixture.view.project.add_channel(piano);
    assert!(!can_save(&fixture.view, None), "instruments stay behind");
}

/// D-155: the empty timeline keeps its one-click kit, and offers the user's templates
/// once there are any.
#[test]
fn the_empty_timeline_offers_saved_templates() {
    let mut h = harness(Fixture::new(0));
    h.step();
    assert!(h.query_by_label_contains("Use template").is_none());
    h.state_mut().timeline.rack.templates = listing();
    h.run_steps(3);
    h.get_by_label_contains("Use template").click();
    h.run_steps(3);
    assert!(h.query_by_label_contains("Layout").is_some());
    h.get_by_label_contains("My rack").click();
    h.run_steps(2);
    assert_eq!(h.state().templates, [dir("My rack")]);
}

/// D-115, D-155: *Add channel* offers the same templates, the starter kit first.
#[test]
fn add_channel_offers_templates() {
    let mut h = harness(Fixture::new(1));
    h.state_mut().timeline.rack.templates = listing();
    h.run_steps(2);
    let add = h.get_by_label_contains("Add channel").rect().center();
    click(&mut h, add, PointerButton::Secondary, Modifiers::NONE);
    h.run_steps(2);
    h.get_by_label_contains("From template").click();
    h.run_steps(3);
    assert!(h.query_by_label_contains("My rack").is_some());
    h.get_by_label_contains("Starter drum kit").click();
    h.run_steps(2);
    assert_eq!(h.state().starter_kits, 1);
}

#[test]
fn keyboard_navigates_and_acts_on_templates() {
    let mut h = templates_tab(Fixture::new(1));
    click_at(&mut h, "Layout 4", PointerButton::Primary, 1);
    h.key_press(Key::ArrowDown);
    h.run_steps(3);
    let _ = h.get_by_label("3 channels · 3 samples");
    h.key_press(Key::ArrowRight);
    h.run_steps(3);
    assert!(h.query_by_label_contains("Clap ·").is_some());
    h.key_press(Key::Enter);
    h.run_steps(3);
    let got = jobs(&mut h);
    let kinds: Vec<_> = got.iter().map(Job::busy).collect();
    assert!(
        matches!(
            got.as_slice(),
            [Job::ApplyTemplate { template: TemplateSource::Saved(from), with_samples: true }]
                if *from == dir("My rack")
        ),
        "got {kinds:?}"
    );
    h.key_press(Key::Delete);
    h.run_steps(3);
    let _ = h.get_by_label("Delete My rack and its samples?");
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(in_dock(&h, "Delete").is_none());
    h.key_press(Key::F2);
    h.run_steps(3);
    assert!(is_renaming(&h));
}

/// D-185: every template is a command, and so is saving one when there is a setup.
#[test]
fn the_palette_offers_templates() {
    let templates = listing();
    let labels = |fixture: &Fixture| -> Vec<String> {
        crate::palette::commands(&crate::palette::Offer {
            project: Some(&fixture.view),
            ready: true,
            exporting: false,
            playing: false,
            separating: false,
            larger: None,
            smaller: None,
            levels: Default::default(),
            templates: &templates.templates,
            editor: None,
        })
        .into_iter()
        .map(|command| command.label)
        .collect()
    };
    let offered = labels(&Fixture::new(1));
    for wanted in [
        "Add template: Starter drum kit",
        "Add template: My rack",
        "Save setup as template",
        "Rescan templates",
    ] {
        assert!(offered.iter().any(|label| label == wanted), "{wanted}");
    }
    let empty = labels(&Fixture::new(0));
    assert!(!empty.iter().any(|label| label == "Save setup as template"));
}

/// The single channels asked for: their template, place and whether with the sample.
fn single_channels(jobs: &[Job]) -> Vec<(TemplateSource, usize, bool)> {
    jobs.iter()
        .filter_map(|job| match job {
            Job::ApplyTemplateChannel {
                template,
                channel,
                with_samples,
            } => Some((template.clone(), *channel, *with_samples)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_double_click_on_a_channel_adds_only_it() {
    let rack = TemplateSource::Saved(dir("My rack"));
    let kit = TemplateSource::Builtin(BuiltinTemplate::StarterDrumKit);
    let mut h = templates_tab(Fixture::new(1));
    h.get_by_label(EXPAND).click();
    h.run_steps(3);
    // The first click is heard, as always; the second adds instead of playing again.
    click_at(&mut h, "Kick · Soft", PointerButton::Primary, 2);
    let got = jobs(&mut h);
    assert!(matches!(
        got.as_slice(),
        [
            Job::AuditionTemplateChannel { channel: 2, .. },
            Job::ApplyTemplateChannel { .. }
        ]
    ));
    assert_eq!(single_channels(&got), [(rack.clone(), 2, true)]);
    // One on the skin's sample adds too, in silence (D-157).
    click_at(&mut h, "Hat · Soft", PointerButton::Primary, 2);
    let got = jobs(&mut h);
    assert_eq!(got.len(), 1);
    assert_eq!(single_channels(&got), [(rack, 1, true)]);
    h.get_by_label(COLLAPSE).click();
    h.run_steps(3);
    h.get_by_label("Show the channels of Starter drum kit")
        .click();
    h.run_steps(3);
    click_at(&mut h, "Snare · Normal", PointerButton::Primary, 2);
    assert_eq!(single_channels(&jobs(&mut h)), [(kit, 1, true)]);
}

/// egui counts two quick clicks on different rows as a double-click.
#[test]
fn quick_clicks_on_different_rows_add_nothing() {
    let mut h = templates_tab(Fixture::new(1));
    let quickly = |h: &mut Harness<'_, Workspace>, first: &str, then: &str| {
        h.run_steps(80);
        click_at(h, first, PointerButton::Primary, 1);
        click_at(h, then, PointerButton::Primary, 1);
        jobs(h)
            .iter()
            .filter(|job| !matches!(job, Job::AuditionTemplateChannel { .. }))
            .count()
    };
    assert_eq!(quickly(&mut h, EXPAND, "My rack 3"), 0, "caret, then name");
    assert_eq!(quickly(&mut h, "Clap · Soft", "Kick · Soft"), 0);
    assert_eq!(quickly(&mut h, "Kick · Soft", "My rack 3"), 0);
    assert_eq!(quickly(&mut h, "My rack 3", "Clap · Soft"), 0);
    assert_eq!(quickly(&mut h, "Slider sounds", "Kick · Soft"), 0);
    assert_eq!(quickly(&mut h, "Layout 4", "My rack 3"), 0);
}

#[test]
fn a_channels_menu_adds_it_with_or_without_its_sample() {
    let mut h = templates_tab(Fixture::new(1));
    h.get_by_label(EXPAND).click();
    h.run_steps(3);
    click_at(&mut h, "Layout 4", PointerButton::Primary, 1);
    for (item, with_samples) in [
        ("Add channel to project", true),
        ("Add without sample", false),
    ] {
        click_at(&mut h, "Kick · Soft", PointerButton::Secondary, 1);
        h.get_by_label(item).click();
        h.run_steps(3);
        // Nothing plays: a right-click only opens the menu.
        let got = jobs(&mut h);
        assert_eq!(got.len(), 1);
        let rack = TemplateSource::Saved(dir("My rack"));
        assert_eq!(single_channels(&got), [(rack, 2, with_samples)]);
    }
    let _ = h.get_by_label("3 channels · 3 samples");
    // One on the skin's sample has none to leave out.
    click_at(&mut h, "Hat · Soft", PointerButton::Secondary, 1);
    assert!(h.query_by_label("Add channel to project").is_some());
    assert!(h.query_by_label("Add without sample").is_none());
}

/// A template or a channel of it is dragged out of the Browser with the mouse, onto the
/// lanes or the rack.
#[test]
fn rows_drag_out_of_the_browser_onto_the_timeline() {
    let mut h = templates_tab(Fixture::new(2));
    h.get_by_label(EXPAND).click();
    h.run_steps(3);
    let rack = || TemplateSource::Saved(dir("My rack"));
    let kit = TemplateSource::Builtin(BuiltinTemplate::StarterDrumKit);
    let plot = h.get_by_label("Editing timeline").rect();
    let slot = h
        .query_all_by_label_contains("Add channel")
        .map(|node| node.rect())
        .find(|rect| rect.right() <= plot.left() && plot.y_range().contains(rect.center().y))
        .expect("the rack's row")
        .center();
    let lanes = pos2(plot.center().x, slot.y);
    let drag = |h: &mut Harness<'_, Workspace>, row: &str, to: Pos2| {
        h.run_steps(80);
        let from = h.get_by_label_contains(row).rect().center();
        let press = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        h.hover_at(from);
        h.event(press(from, true));
        h.step();
        let mut hint = String::new();
        for t in [0.3, 0.7, 1.0] {
            h.hover_at(from.lerp(to, t));
            h.step();
            hint = take_hint(&h.ctx);
        }
        h.event(press(to, false));
        h.run_steps(3);
        assert!(!egui::DragAndDrop::has_any_payload(&h.ctx));
        (hint, jobs(h))
    };
    let whole = "Drop to add channels below yours";
    let single = "Drop to add channel below yours";
    for to in [slot, lanes] {
        let (hint, got) = drag(&mut h, "My rack 3", to);
        assert_eq!(hint, whole);
        assert!(matches!(
            got.as_slice(),
            [Job::ApplyTemplate { template, with_samples: true }] if *template == rack()
        ));
        let (hint, got) = drag(&mut h, "Kick · Soft", to);
        assert_eq!(hint, single);
        assert_eq!(got.len(), 1, "a drag plays nothing");
        assert_eq!(single_channels(&got), [(rack(), 2, true)]);
    }
    let (_, got) = drag(&mut h, "Starter drum kit 4", lanes);
    assert!(matches!(
        got.as_slice(),
        [Job::ApplyTemplate { template, .. }] if *template == kit
    ));
    // Let go of anywhere else, nothing happens.
    let ruler = pos2(plot.center().x, plot.top() + 4.0);
    let (hint, got) = drag(&mut h, "My rack 3", ruler);
    assert!(hint != whole && got.is_empty());
}

/// Every row of the rack and every lane takes a template, and none says it can't.
#[test]
fn the_whole_rack_and_the_lanes_take_a_template() {
    let mut fixture = Fixture::new(3);
    let group = Edit::AddGroup {
        name: "Drums".into(),
        channels: vec![1],
    };
    fixture.view.project.apply(&group).unwrap();
    let piano = Channel::instrument(0, "Piano", None);
    fixture.view.project.add_channel(piano);
    fixture.view.layer = Layer::new(&fixture.view.project, None, BeatGrid::default(), None, None);
    let mut h = harness(fixture);
    let g = h.state().geometry();
    let source = TemplateSource::Saved(dir("My rack"));
    let channel = DragItem::TemplateChannel {
        template: source.clone(),
        channel: 2,
    };
    let mut places = Vec::new();
    for row in g.slots(0.0) {
        let y = g.place(*row, 0.0).center().y;
        places.extend([pos2(g.rack.center().x, y), pos2(g.lanes.center().x, y)]);
    }
    assert_eq!(places.len(), 2 * 6, "4 channels, a group and Add channel");
    // Under the last row, where the rack and the lanes are empty.
    let below = g.lanes.bottom() - 4.0;
    places.extend([
        pos2(g.rack.center().x, below),
        pos2(g.lanes.center().x, below),
    ]);
    for (count, at) in places.into_iter().enumerate() {
        for (item, says) in [
            (
                DragItem::Template(source.clone()),
                "Drop to add channels below yours",
            ),
            (channel.clone(), "Drop to add channel below yours"),
        ] {
            egui::DragAndDrop::set_payload(&h.ctx, item);
            h.hover_at(at);
            h.step();
            assert_eq!(take_hint(&h.ctx), says, "at {at:?}");
            pointer(&h, at, PointerButton::Primary, false, Modifiers::NONE);
            h.step();
        }
        assert_eq!(h.state().templates.len(), count + 1, "at {at:?}");
        assert_eq!(h.state().template_channels.len(), count + 1, "at {at:?}");
    }
    let wanted = (source.clone(), 2, true);
    assert!(h.state().template_channels.iter().all(|c| *c == wanted));
    assert!(h.state().edits.is_empty() && h.state().notices.is_empty());

    // Over the ruler it isn't taken, and a new project takes one over its card.
    egui::DragAndDrop::set_payload(&h.ctx, DragItem::Template(source.clone()));
    h.hover_at(g.ruler.center());
    pointer(
        &h,
        g.ruler.center(),
        PointerButton::Primary,
        false,
        Modifiers::NONE,
    );
    h.step();
    let mut empty = harness(Fixture::new(0));
    empty.step();
    let centre = empty.state().geometry().lanes.center();
    egui::DragAndDrop::set_payload(&empty.ctx, DragItem::Template(source));
    empty.hover_at(centre);
    pointer(
        &empty,
        centre,
        PointerButton::Primary,
        false,
        Modifiers::NONE,
    );
    empty.step();
    assert_eq!(empty.state().templates, [dir("My rack")]);
    assert_eq!(h.state().templates.len(), 14);
}

fn type_text(h: &mut Harness<'_, Workspace>, text: &str) {
    h.event(Event::Text(text.into()));
    h.run_steps(3);
}

fn find(h: &mut Harness<'_, Workspace>) {
    h.key_press_modifiers(Modifiers::COMMAND, Key::F);
    h.run_steps(3);
}

/// The templates that show, top to bottom.
fn rows(h: &Harness<'_, Workspace>) -> Vec<&'static str> {
    ["Layout", "My rack", "Starter drum kit"]
        .into_iter()
        .filter(|name| {
            h.query_by_label(&format!("Show the channels of {name}"))
                .is_some()
        })
        .collect()
}

#[test]
fn the_search_box_finds_templates_by_any_of_their_names() {
    let mut h = templates_tab(Fixture::new(1));
    let everything = ["Layout", "My rack", "Starter drum kit"];
    assert_eq!(rows(&h), everything);
    for (query, wanted) in [
        ("LAYOUT", &["Layout"][..]),
        // Group and channel names count, and each word can be in another one.
        ("soft", &["My rack"]),
        ("clap  rack", &["My rack"]),
        ("kick", &everything),
        ("snare", &["Layout", "Starter drum kit"]),
        ("snare rack", &[]),
        ("   ", &everything),
    ] {
        find(&mut h);
        type_text(&mut h, query);
        assert_eq!(rows(&h), wanted, "{query:?}");
        let nothing = h.query_by_label("No templates match.").is_some();
        assert_eq!(nothing, wanted.is_empty(), "{query:?}");
        let heading = h.query_by_label("Built-in").is_some();
        assert_eq!(heading, wanted.contains(&"Starter drum kit"), "{query:?}");
        h.key_press(Key::Escape);
        h.run_steps(3);
        assert_eq!(rows(&h), everything, "Esc clears it");
    }
}

#[test]
fn the_search_box_steps_through_and_adds_what_it_found() {
    let mut h = templates_tab(Fixture::new(1));
    find(&mut h);
    type_text(&mut h, "kick");
    // Nothing is selected yet, so Enter adds nothing and the box keeps the keyboard.
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert!(jobs(&mut h).is_empty());
    h.key_press(Key::ArrowDown);
    h.run_steps(3);
    let _ = h.get_by_label("4 channels");
    h.key_press(Key::ArrowDown);
    h.run_steps(3);
    let _ = h.get_by_label("3 channels · 3 samples");
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert!(matches!(
        jobs(&mut h).as_slice(),
        [Job::ApplyTemplate { template: TemplateSource::Saved(from), with_samples: true }]
            if *from == dir("My rack")
    ));
    // Still in the box: more words narrow the list, and a template it hides isn't added.
    type_text(&mut h, " snare");
    assert_eq!(rows(&h), ["Layout", "Starter drum kit"]);
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert!(jobs(&mut h).is_empty());
    let _ = h.get_by_label("Double-click a template to add its channels.");
    // The arrows skip what is hidden, from a row too.
    click_at(&mut h, "Layout 4", PointerButton::Primary, 1);
    h.key_press(Key::ArrowDown);
    h.run_steps(3);
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert!(matches!(
        jobs(&mut h).as_slice(),
        [Job::ApplyTemplate {
            template: TemplateSource::Builtin(_),
            ..
        }]
    ));
}

/// Esc clears the box, then leaves it, and only then is the editor's again.
#[test]
fn escape_in_the_search_box_stays_out_of_the_editor() {
    let fixture = Fixture::new(1);
    let hit = (fixture.view.project.channels[0].id, 500);
    let mut h = templates_tab(fixture);
    h.state_mut().editor.timeline.selection.insert(hit);
    let selected = |h: &Harness<'_, Workspace>| h.state().editor.timeline.selection.len();
    let in_box = |h: &Harness<'_, Workspace>| {
        h.ctx.memory(|m| m.focused()) == Some(egui::Id::new("template-search"))
    };
    find(&mut h);
    type_text(&mut h, "layout");
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(in_box(&h) && rows(&h).len() == 3 && selected(&h) == 1);
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(!in_box(&h) && selected(&h) == 1);
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert_eq!(selected(&h), 0, "the editor's again");
}

/// A template just saved shows even when it isn't what was searched for, and one renamed
/// during a search keeps its box, then its row.
#[test]
fn a_search_never_hides_a_template_being_named() {
    let mut h = templates_tab(Fixture::new(1));
    find(&mut h);
    type_text(&mut h, "layout");
    h.state_mut()
        .editor
        .show_template(dir("My rack"), "My rack");
    h.run_steps(4);
    assert!(is_renaming(&h));
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert_eq!(rows(&h).len(), 3);
}

/// D-216: a rename moves the folder, and the row stays selected and open.
#[test]
fn a_renamed_template_stays_selected_and_open() {
    let renamed = |to: &str| {
        let mut listing = (*listing()).clone();
        listing.templates[1].dir = dir(to);
        listing.templates[1].template.name = to.into();
        Arc::new(listing)
    };
    let mut h = templates_tab(Fixture::new(1));
    h.get_by_label(EXPAND).click();
    h.run_steps(3);
    // The app's order: the new listing and the outcome come together, before a frame.
    h.state_mut().state.templates = renamed("Zebra");
    h.state_mut()
        .editor
        .template_renamed(&dir("My rack"), dir("Zebra"));
    h.run_steps(3);
    assert!(h.query_by_label("Hide the channels of Zebra").is_some());
    let _ = h.get_by_label("3 channels · 3 samples");

    // A question about it is still about it. Its answer names the new folder. The wait
    // keeps the row's click from pairing with the caret's as a double-click.
    h.run_steps(80);
    click_at(&mut h, "Zebra 3", PointerButton::Primary, 1);
    h.key_press(Key::Delete);
    h.run_steps(3);
    h.state_mut().state.templates = renamed("Yak");
    h.state_mut()
        .editor
        .template_renamed(&dir("Zebra"), dir("Yak"));
    h.run_steps(3);
    let delete = in_dock(&h, "Delete").expect("the bar still asks");
    click_pos(&mut h, delete, PointerButton::Primary, 1);
    assert!(matches!(
        jobs(&mut h).as_slice(),
        [Job::DeleteTemplate(from)] if *from == dir("Yak")
    ));

    // Another template picked in the meantime stays picked.
    click_at(&mut h, "Layout 4", PointerButton::Primary, 1);
    h.state_mut().state.templates = renamed("Emu");
    h.state_mut()
        .editor
        .template_renamed(&dir("Yak"), dir("Emu"));
    h.run_steps(3);
    let _ = h.get_by_label("4 channels");
    assert!(h.query_by_label("Hide the channels of Emu").is_some());
}
