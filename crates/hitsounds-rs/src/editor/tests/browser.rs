//! The Browser: the library's rows, kits, search and the keyboard (D-198).

use super::{Fixture, Workspace, clips::with_clip, harness, pointer, workspace};
use crate::editor::{EditorAction, channel_rack::DragItem, render_data::Layer, ruler::BeatGrid};
use crate::{
    app::Intent,
    theme,
    worker::{Job, Snapshot},
};
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, pos2, vec2};
use egui_kittest::{Harness, kittest::Queryable};
use hs_core::Channel;
use std::{path::PathBuf, sync::Arc};

#[test]
fn kits_drop_on_instrument_rows_and_add_channel_and_samples_skip_them() {
    let mut fixture = Fixture::new(1);
    let piano = Channel::instrument(0, "Piano", None);
    fixture.view.project.add_channel(piano);
    fixture.view.layer = Layer::new(&fixture.view.project, None, BeatGrid::default(), None, None);
    let mut h = harness(fixture);
    // The instrument row is there with its name; a kit or sample only drops where it fits.
    let _ = h.get_by_label("Piano");
    let g = h.state().geometry();
    let at = |row: usize| pos2(g.rack.center().x, g.row(row, 0.0).center().y);
    let kit = PathBuf::from("Synthetic Piano");
    let sample = PathBuf::from("synthetic.wav");
    for (item, row) in [
        (DragItem::Kit(kit.clone()), 1),
        (DragItem::Kit(kit.clone()), 0),
        (DragItem::Sample(sample.clone()), 1),
        (DragItem::Kit(kit.clone()), 2),
    ] {
        egui::DragAndDrop::set_payload(&h.ctx, item);
        h.hover_at(at(row));
        pointer(&h, at(row), PointerButton::Primary, false, Modifiers::NONE);
        h.step();
    }
    assert_eq!(h.state().kits, [(Some(2), kit.clone()), (None, kit)]);
    assert!(h.state().imported.is_empty());
}

#[test]
fn the_browser_marks_kits_and_uses_them_on_instrument_channels() {
    use hs_session::library_folders::LibraryFolder;
    struct Browser {
        library: crate::editor::browser::Browser,
        state: Snapshot,
        channel: Channel,
        kits: Vec<(Option<u32>, PathBuf)>,
    }
    let root = PathBuf::from("Library");
    let files = (0..12).map(|k| {
        format!(
            "Keys/Grand/Piano_{}5.wav",
            [
                "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"
            ][k]
        )
    });
    // A loop beside the kit, so Keys stays a folder rather than *Keys › Grand* (D-114).
    let files = files.chain(["Keys/Loops/loop 1.wav".to_owned()]);
    let listing = LibraryFolder::from_paths(&root, files);
    assert_eq!(listing.kits.len(), 1, "Keys/Grand is a kit");
    assert_eq!(listing.kits[0].path, "Keys/Grand");
    let mut settings = hs_session::settings::AppSettings::default();
    settings.library.push(root.clone());
    let mut channel = Channel::instrument(0, "Piano", None);
    channel.id = 4;
    let browser = Browser {
        library: Default::default(),
        state: Snapshot {
            settings,
            skin_ready: false,
            model_ready: false,
            made_model: None,
            runtime_ready: false,
            recent_exists: Vec::new(),
            songs_dir: None,
            songs_detected: false,
            projects_ready: false,
            warning: None,
            active: None,
            library: Some(Arc::new(vec![Arc::new(listing)])),
            library_status: Vec::new(),
            soundfonts: Arc::default(),
            templates: Arc::default(),
        },
        channel,
        kits: Vec::new(),
    };
    let mut initialized = false;
    let mut h = Harness::builder()
        .with_size(vec2(320.0, 480.0))
        .build_ui_state(
            move |ui, b: &mut Browser| {
                if !initialized {
                    theme::install(ui.ctx());
                    initialized = true;
                    return;
                }
                let mut intents = Vec::new();
                b.library
                    .show(ui, &b.state, Some(&b.channel), true, &mut |i| {
                        intents.push(i)
                    });
                for intent in intents {
                    if let Intent::Job(Job::UseKit {
                        channel,
                        path: Some(path),
                    }) = intent
                    {
                        b.kits.push((channel, path));
                    }
                }
            },
            browser,
        );
    h.run_steps(3);
    h.get_by_label_contains(" Keys").click();
    h.run_steps(3);
    h.get_by_label_contains("12 keys · C5–B5").click();
    h.run_steps(3);
    h.get_by_label("Use on Piano").click();
    h.run_steps(3);
    h.get_by_label("New instrument channel").click();
    h.run_steps(3);
    let kit = root.join("Keys").join("Grand");
    assert_eq!(h.state().kits, [(Some(4), kit.clone()), (None, kit)]);
    // Opening the kit lists its files like any folder.
    let _ = h.get_by_label_contains("Piano_C5.wav");
}

#[test]
fn the_browser_arrows_open_folders_while_it_has_the_keyboard() {
    // D-198: Left and Right close and open the selected folder while a Browser row has
    // the focus; the app then leaves the playhead alone (D-174).
    use hs_session::library_folders::LibraryFolder;
    struct Browser {
        library: crate::editor::browser::Browser,
        state: Snapshot,
        fixture: Fixture,
    }
    let root = PathBuf::from("Library");
    let listing = LibraryFolder::from_paths(
        &root,
        ["Pack/kick.wav".to_owned(), "Pack/snare.wav".to_owned()],
    );
    let mut settings = hs_session::settings::AppSettings::default();
    settings.library.push(root.clone());
    let browser = Browser {
        library: Default::default(),
        fixture: with_clip(),
        state: Snapshot {
            settings,
            skin_ready: false,
            model_ready: false,
            made_model: None,
            runtime_ready: false,
            recent_exists: Vec::new(),
            songs_dir: None,
            songs_detected: false,
            projects_ready: false,
            warning: None,
            active: None,
            library: Some(Arc::new(vec![Arc::new(listing)])),
            library_status: Vec::new(),
            soundfonts: Arc::default(),
            templates: Arc::default(),
        },
    };
    let mut initialized = false;
    let mut h = Harness::builder()
        .with_size(vec2(320.0, 480.0))
        .build_ui_state(
            move |ui, b: &mut Browser| {
                if !initialized {
                    theme::install(ui.ctx());
                    initialized = true;
                    return;
                }
                if b.library.tabs(ui) == crate::editor::browser::BrowserTab::Patterns {
                    b.library.patterns(
                        ui,
                        &b.fixture.view,
                        &mut b.fixture.timeline.clips,
                        0.0,
                        true,
                        &mut |_| {},
                    );
                } else {
                    b.library.show(ui, &b.state, None, true, &mut |_| {});
                }
            },
            browser,
        );
    h.run_steps(3);
    assert!(h.query_by_label_contains("kick.wav").is_none());
    h.get_by_label_contains(" Pack").click();
    h.run_steps(3);
    assert!(h.query_by_label_contains("kick.wav").is_some());
    // The click alone gives the row the keyboard; the arrows take it from there.
    h.run_steps(2);
    assert!(h.state().library.has_focus());
    h.key_press(Key::ArrowLeft);
    h.run_steps(3);
    assert!(h.query_by_label_contains("kick.wav").is_none());
    h.key_press(Key::ArrowRight);
    h.run_steps(3);
    assert!(h.query_by_label_contains("kick.wav").is_some());
    assert!(h.state().library.has_focus());
    h.get_by_label("Patterns").click();
    h.run_steps(2);
    assert!(h.query_by_label("Groove").is_some());
    assert!(
        !h.state().library.has_focus(),
        "arrows seek again on Patterns"
    );
}

#[test]
fn a_kit_in_recent_loads_on_double_click_and_opens_nothing() {
    // D-198: a kit in Recent is a shortcut. A click selects it without an arrow to
    // open, a double-click uses it, and its menu can take it off Recent.
    use hs_session::library_folders::LibraryFolder;
    struct Browser {
        library: crate::editor::browser::Browser,
        state: Snapshot,
        intents: Vec<Intent>,
    }
    let root = PathBuf::from("Library");
    let notes = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let files = notes
        .iter()
        .map(|n| format!("Keys/Grand/Piano_{n}5.wav"))
        .chain(["Keys/Loops/loop.wav".to_owned()]);
    let listing = LibraryFolder::from_paths(&root, files);
    let kit = root.join("Keys").join("Grand");
    let mut settings = hs_session::settings::AppSettings::default();
    settings.library.push(root.clone());
    settings.library_recent.push(kit.clone());
    let browser = Browser {
        library: Default::default(),
        state: Snapshot {
            settings,
            skin_ready: false,
            model_ready: false,
            made_model: None,
            runtime_ready: false,
            recent_exists: Vec::new(),
            songs_dir: None,
            songs_detected: false,
            projects_ready: false,
            warning: None,
            active: None,
            library: Some(Arc::new(vec![Arc::new(listing)])),
            library_status: Vec::new(),
            soundfonts: Arc::default(),
            templates: Arc::default(),
        },
        intents: Vec::new(),
    };
    let mut initialized = false;
    let mut h = Harness::builder()
        .with_size(vec2(320.0, 480.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            move |ui, b: &mut Browser| {
                if !initialized {
                    theme::install(ui.ctx());
                    initialized = true;
                    return;
                }
                let mut intents = Vec::new();
                b.library
                    .show(ui, &b.state, None, true, &mut |i| intents.push(i));
                b.intents.extend(intents);
            },
            browser,
        );
    h.run_steps(3);
    // Recent's row comes first (the tree's is inside the closed Keys folder).
    h.get_by_label_contains("Grand 12 keys").click();
    h.run_steps(3);
    assert!(
        h.query_by_label_contains("Piano_C5.wav").is_none(),
        "nothing opens under a kit in Recent"
    );
    // Two clicks a frame apart: a double-click.
    let at = h.get_by_label_contains("Grand 12 keys").rect().center();
    for _ in 0..2 {
        h.hover_at(at);
        for pressed in [true, false] {
            h.event(Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        h.step();
    }
    h.run_steps(3);
    let used = h
        .state()
        .intents
        .iter()
        .any(|i| matches!(i, Intent::Job(Job::UseKit { path: Some(p), .. }) if *p == kit));
    assert!(used, "a double-click uses the kit");
}

/// A Browser drawn alone in a dock `width` points wide, with what it asks for kept.
struct Browser {
    library: crate::editor::browser::Browser,
    state: Snapshot,
    intents: Vec<Intent>,
}

fn browser(
    listings: Vec<hs_session::library_folders::LibraryFolder>,
    width: f32,
) -> Harness<'static, Browser> {
    let settings = hs_session::settings::AppSettings {
        library: listings.iter().map(|l| l.root.clone()).collect(),
        ..Default::default()
    };
    let browser = Browser {
        library: Default::default(),
        state: Snapshot {
            settings,
            skin_ready: false,
            model_ready: false,
            made_model: None,
            runtime_ready: false,
            recent_exists: Vec::new(),
            songs_dir: None,
            songs_detected: false,
            projects_ready: false,
            warning: None,
            active: None,
            library: Some(Arc::new(listings.into_iter().map(Arc::new).collect())),
            library_status: Vec::new(),
            soundfonts: Arc::default(),
            templates: Arc::default(),
        },
        intents: Vec::new(),
    };
    let mut initialized = false;
    let mut h = Harness::builder()
        .with_size(vec2(width, 480.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            move |ui, b: &mut Browser| {
                if !initialized {
                    theme::install(ui.ctx());
                    initialized = true;
                    return;
                }
                let mut intents = Vec::new();
                b.library
                    .show(ui, &b.state, None, true, &mut |i| intents.push(i));
                b.intents.extend(intents);
            },
            browser,
        );
    h.run_steps(3);
    h
}

fn piano_kit(root: &std::path::Path) -> hs_session::library_folders::LibraryFolder {
    let notes = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let files = notes
        .iter()
        .map(|n| format!("Keys/Grand/Piano_{n}5.wav"))
        // A loop beside the kit, so Keys stays a folder (D-114).
        .chain(["Keys/Loops/loop.wav".to_owned()]);
    hs_session::library_folders::LibraryFolder::from_paths(root, files)
}

#[test]
fn enter_in_the_browser_search_loads_the_row_the_arrows_reached() {
    // D-198: Ctrl+F, a word, Down, Enter. The box keeps the keyboard while Down
    // reaches a match, so Enter there loads it.
    let root = PathBuf::from("Library");
    let listing = hs_session::library_folders::LibraryFolder::from_paths(
        &root,
        ["Pack/kick.wav".to_owned(), "Pack/snare.wav".to_owned()],
    );
    let mut h = browser(vec![listing], 320.0);
    h.key_press_modifiers(Modifiers::COMMAND, Key::F);
    h.run_steps(2);
    h.event(Event::Text("kick".into()));
    h.run_steps(2);
    h.key_press(Key::ArrowDown);
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(2);
    let kick = root.join("Pack").join("kick.wav");
    let loaded = h
        .state()
        .intents
        .iter()
        .any(|i| matches!(i, Intent::Job(Job::UseSample { path: Some(p), .. }) if *p == kick));
    assert!(loaded, "Enter in the box loads the match");
}

#[test]
fn a_double_click_on_a_kit_in_the_tree_uses_it_and_leaves_it_open() {
    // The first click opens the kit; the second, being a double-click, only uses it.
    let root = PathBuf::from("Library");
    let mut h = browser(vec![piano_kit(&root)], 320.0);
    h.get_by_label_contains(" Keys").click();
    h.run_steps(3);
    let at = h.get_by_label_contains("Grand").rect().center();
    for _ in 0..2 {
        h.hover_at(at);
        for pressed in [true, false] {
            h.event(Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        h.step();
    }
    h.run_steps(3);
    let kit = root.join("Keys").join("Grand");
    let used = h
        .state()
        .intents
        .iter()
        .any(|i| matches!(i, Intent::Job(Job::UseKit { path: Some(p), .. }) if *p == kit));
    assert!(used, "a double-click uses the kit");
    assert!(
        h.query_by_label_contains("Piano_C5.wav").is_some(),
        "the double-click's second click doesn't close the kit again"
    );
}

#[test]
fn a_long_scope_chip_leaves_room_to_type() {
    // D-198: the chip is cut to half the row, so a narrow dock keeps its search box.
    let root = PathBuf::from("Library");
    let pack = "A Very Long Sample Pack Folder Name, Volume Three (Deluxe Edition)";
    let listing =
        hs_session::library_folders::LibraryFolder::from_paths(&root, [format!("{pack}/kick.wav")]);
    let mut h = browser(vec![listing], 240.0);
    h.get_by_label_contains("Volume Three").click();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::F);
    h.run_steps(3);
    let chip = h.get_by_label_contains("in A Very").rect();
    let search = h.get_by_role(egui::accesskit::Role::TextInput).rect();
    assert!(chip.right() <= search.left() + 0.5, "{chip:?} {search:?}");
    assert!(search.right() <= 240.0 + 0.5, "{search:?}");
    assert!(search.width() >= 80.0, "{search:?}");
}

#[test]
fn ctrl_f_in_the_search_box_keeps_a_cleared_scope_cleared() {
    let root = PathBuf::from("Library");
    let listing = hs_session::library_folders::LibraryFolder::from_paths(
        &root,
        ["Pack/kick.wav".to_owned(), "Other/snare.wav".to_owned()],
    );
    let mut h = browser(vec![listing], 320.0);
    h.get_by_label_contains(" Pack").click();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::F);
    h.run_steps(3);
    assert!(h.query_by_label_contains("in Pack").is_some());
    // Backspace in the empty box drops the chip; Ctrl+F again in the box leaves it off.
    h.key_press(Key::Backspace);
    h.run_steps(2);
    assert!(h.query_by_label_contains("in Pack").is_none());
    h.key_press_modifiers(Modifiers::COMMAND, Key::F);
    h.run_steps(3);
    assert!(h.query_by_label_contains("in Pack").is_none());
}

/// D-216: the heading's buttons are the open tab's own.
#[test]
fn the_browser_heading_follows_its_tab() {
    let mut h = workspace(with_clip(), crate::editor::Editor::new(None));
    let shown = |h: &Harness<'_, Workspace>, label: &str| h.query_by_label(label).is_some();
    let library = ["Rescan the sample folders", "Collapse all folders"];
    assert!(library.iter().all(|label| shown(&h, label)));
    assert!(!shown(&h, "New pattern"));
    h.get_by_label("Patterns").click();
    h.run_steps(3);
    assert!(!library.iter().any(|label| shown(&h, label)));
    h.get_by_label("New pattern").click();
    h.run_steps(3);
    let asked = |i: &Intent| matches!(i, Intent::Editor(EditorAction::NewPattern));
    assert!(h.state().intents.iter().any(asked));
}

/// D-124, D-216: only the library takes pasted files. On another tab they would land in a
/// folder that isn't on screen.
#[test]
fn ctrl_v_pastes_files_only_into_the_library() {
    let root = PathBuf::from("Library");
    let mut h = workspace(with_clip(), crate::editor::Editor::new(None));
    h.state_mut().state.settings.library.push(root.clone());
    h.run_steps(3);
    let over = h.get_by_label("Samples").rect().center();
    let paste = |h: &mut Harness<'_, Workspace>| {
        let mut sent = Vec::new();
        let files = vec![PathBuf::from("kick.wav")];
        let roots = [root.clone()];
        h.state_mut()
            .editor
            .paste_files(files, Some(over), &roots, &mut |i| sent.push(i));
        sent
    };
    assert!(matches!(
        paste(&mut h).as_slice(),
        [Intent::Job(Job::AddToLibrary { folder, .. })] if *folder == root
    ));
    h.get_by_label("Patterns").click();
    h.run_steps(3);
    assert!(paste(&mut h).is_empty());
    h.get_by_label("Samples").click();
    h.run_steps(3);
    assert_eq!(paste(&mut h).len(), 1);
}

#[test]
fn escape_in_samples_search_clears_without_deselecting_timeline() {
    use hs_session::library_folders::LibraryFolder;
    let root = PathBuf::from("Library");
    let listing = LibraryFolder::from_paths(
        &root,
        ["Pack/kick.wav".to_owned(), "Other/snare.wav".to_owned()],
    );
    let mut h = workspace(Fixture::new(1), crate::editor::Editor::new(None));
    h.state_mut().state.settings.library.push(root);
    h.state_mut().state.library = Some(Arc::new(vec![Arc::new(listing)]));
    let hit = (1, 500);
    h.state_mut().editor.timeline.selection.insert(hit);
    h.run_steps(3);

    h.get_by_label_contains(" Pack").click();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::F);
    h.run_steps(3);
    assert!(h.query_by_label_contains("in Pack").is_some());
    h.event(Event::Text("kick".into()));
    h.run_steps(3);
    assert!(h.query_by_label_contains("kick.wav").is_some());

    // First Esc clears the query, keeping the scope, focus, and timeline selection.
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(h.query_by_label_contains("in Pack").is_some());
    assert!(h.state().editor.browser_has_focus());
    assert!(h.state().editor.timeline.selection.contains(&hit));

    // Second Esc drops the scope chip, still keeping focus and timeline selection.
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(h.query_by_label_contains("in Pack").is_none());
    assert!(h.state().editor.browser_has_focus());
    assert!(h.state().editor.timeline.selection.contains(&hit));

    // Third Esc leaves the empty search box without clearing the timeline selection.
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(!h.state().editor.browser_has_focus());
    assert!(h.state().editor.timeline.selection.contains(&hit));

    // Once focus has left the search box, Esc clears the timeline selection again.
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(h.state().editor.timeline.selection.is_empty());
}
