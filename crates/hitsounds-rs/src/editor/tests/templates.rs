//! Hitsound templates (D-216): the Browser's Templates tab and the other ways in.

use super::{Fixture, Workspace, click, harness, rack::pending_midi, workspace};
use crate::editor::{Editor, browser::BrowserTab, template_menu::can_save};
use crate::{
    app::Intent,
    worker::{Job, TemplateSource},
};
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2, accesskit::Role};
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
    // D-157: the skin's own sound isn't played, so its row isn't a button.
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
    assert_eq!(h.query_all_by_role(Role::TextInput).count(), 1);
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
    assert_eq!(h.query_all_by_role(Role::TextInput).count(), 0);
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
    assert_eq!(h.query_all_by_role(Role::TextInput).count(), 0);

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
    assert_eq!(h.query_all_by_role(Role::TextInput).count(), 1);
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
