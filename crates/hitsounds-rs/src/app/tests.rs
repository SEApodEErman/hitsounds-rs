use super::*;
use eframe::egui::{Event, Key, Modifiers};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

fn make_synthetic_project(root: &Path) -> PathBuf {
    let mapset = root.join("1 A - B");
    std::fs::create_dir_all(&mapset).unwrap();
    std::fs::write(
        mapset.join("A - B (me) [Hard].osu"),
        "osu file format v14\n\n[General]\nMode: 0\n\n[Metadata]\nVersion:Hard\n\n[TimingPoints]\n0,500,4,2,0,100,1,0\n\n[HitObjects]\n256,192,1000,1,0,0:0:0:0:\n",
    )
    .unwrap();
    let mapset = mapset.canonicalize().unwrap();
    let mut session =
        hs_session::Session::create(Arc::new(|_| {}), &mapset, &root.join("song.hsproj"), None)
            .unwrap();
    session.save().unwrap();
    session.file().to_path_buf()
}

fn poll_until(studio: &mut Studio, ctx: &Context, mut done: impl FnMut(&Studio) -> bool) {
    let started = std::time::Instant::now();
    while !done(studio) {
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "timed out waiting for Studio state"
        );
        studio.poll(ctx, 1.0);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn open_dirty_studio(root: &Path) -> (Studio, Context, PathBuf, PathBuf) {
    let recovery_dir = root.join("recovery");
    let file = make_synthetic_project(root);
    let ctx = Context::default();
    let mut studio = Studio::new_for_test(&ctx, recovery_dir.clone());
    poll_until(&mut studio, &ctx, |s| s.state.is_some() && s.ready());
    studio.start(Job::OpenRecent(file.clone()), 1.0);
    poll_until(&mut studio, &ctx, |s| s.active().is_some() && s.ready());
    studio.dispatch(Intent::Job(Job::AddChannel), &ctx, 1.0);
    poll_until(&mut studio, &ctx, |s| {
        s.active().is_some_and(|p| p.dirty) && s.ready()
    });
    let copy = hs_session::recovery::path_for(&recovery_dir, &file);
    assert!(copy.is_file(), "recovery copy should exist after edit");
    (studio, ctx, file, copy)
}

#[test]
fn a_pitch_preview_leaves_the_roll_ready_and_cannot_swallow_the_move() {
    use hs_core::{Channel, Edit, Note};

    let root = tempfile::tempdir().unwrap();
    let (mut studio, ctx, _, _) = open_dirty_studio(root.path());
    let channel = studio.active().unwrap().project.next_channel_id;
    let add = Edit::AddChannel {
        props: (&Channel::instrument(0, "Piano", None)).into(),
        index: None,
        events: vec![],
        notes: vec![Note {
            time: 500,
            key: 60,
            length: 250,
            volume: 1.0,
        }],
    };
    studio.start(Job::Edit(add), 1.0);
    poll_until(&mut studio, &ctx, |s| s.ready());

    // Mouse-up comes before the app polls the pitch preview's reply. A kitless
    // channel deliberately makes the preview fail without needing audio hardware.
    studio.start(
        Job::AuditionNote {
            channel,
            key: 62,
            length: 250,
        },
        1.0,
    );
    assert!(studio.ready(), "the roll must keep tracking the pointer");
    let movement = Edit::MoveNotes {
        channel,
        notes: vec![(500, 60)],
        delta: 250,
        keys: 2,
    };
    studio.dispatch(Intent::Job(Job::Edit(movement)), &ctx, 1.0);
    poll_until(&mut studio, &ctx, |s| !s.preview_in_flight);
    assert!(studio.toast.as_ref().is_some_and(|t| t.error));
    assert_eq!(studio.busy, Some(Busy::UpdatingTimeline));
    poll_until(&mut studio, &ctx, |s| s.ready());
    let piano = studio.active().unwrap().project.channel(channel).unwrap();
    assert!(piano.note((500, 60)).is_none());
    assert!(piano.note((750, 62)).is_some());
}

#[test]
fn transport_queued_during_a_preview_replays_when_it_finishes() {
    use hs_core::{Channel, Edit};

    let root = tempfile::tempdir().unwrap();
    let (mut studio, ctx, _, _) = open_dirty_studio(root.path());
    let channel = studio.active().unwrap().project.next_channel_id;
    let add = Edit::AddChannel {
        props: (&Channel::instrument(0, "Piano", None)).into(),
        index: None,
        events: vec![],
        notes: vec![],
    };
    studio.start(Job::Edit(add), 1.0);
    poll_until(&mut studio, &ctx, |s| s.ready());

    studio.start(
        Job::AuditionNote {
            channel,
            key: 60,
            length: 250,
        },
        1.0,
    );
    // Simulate a transport action arriving while the preview held the session lock,
    // followed by an ordinary edit so it must wait for both before replaying.
    studio.pending_transport = Some(Transport::Seek { ms: 1200.0 });
    studio.dispatch(Intent::Job(Job::AddChannel), &ctx, 1.0);
    poll_until(&mut studio, &ctx, |s| !s.preview_in_flight);
    assert!(
        studio.pending_transport.is_some(),
        "transport stays queued until the ordinary job finishes too"
    );
    studio.settle_until = 0.0;
    studio.toast = None;
    poll_until(&mut studio, &ctx, |s| s.ready());
    assert!(studio.pending_transport.is_none());
    let busy_msg = i18n::t("worker-playback-busy");
    assert!(
        studio.toast.as_ref().is_none_or(|t| t.message != busy_msg),
        "replayed transport should not report playback busy"
    );
    if studio.toast.is_none() {
        assert!(studio.settle_until > 0.0);
    }
}

#[test]
fn unapproved_studio_drop_preserves_recovery_copy() {
    let root = tempfile::tempdir().unwrap();
    let (studio, _, _, copy) = open_dirty_studio(root.path());
    drop(studio);
    assert!(copy.is_file());
}

#[test]
fn unapproved_studio_drop_with_confirm_dialog_open_preserves_recovery_copy() {
    let root = tempfile::tempdir().unwrap();
    let (mut studio, ctx, _, copy) = open_dirty_studio(root.path());
    let mut input = egui::RawInput::default();
    input
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    let output = ctx.run(input, |ctx| {
        studio.handle_exit_requests(ctx, 1.0);
    });
    assert!(
        output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .is_some_and(|v| v.commands.contains(&ViewportCommand::CancelClose))
    );
    assert!(studio.dialog == Some(Dialog::Confirm));
    assert!(!studio.exit_approved);
    drop(studio);
    assert!(copy.is_file());
}

#[test]
fn the_whole_drive_question_blocks_and_returns_to_its_dialog() {
    // D-195: asked from App settings, it is a dialog of its own (so no shortcut or
    // drop acts behind it), and closing it goes back to App settings.
    let ctx = Context::default();
    let recovery = tempfile::tempdir().unwrap();
    let mut studio = Studio::new_for_test(&ctx, recovery.path().to_path_buf());
    studio.dialog = Some(Dialog::Settings);
    studio.library_confirm = Some((std::path::PathBuf::from("C:\\"), false, studio.dialog));
    studio.dialog = Some(Dialog::ConfirmLibrary);
    assert!(studio.shortcut(&ctx, false).is_none());
    studio.dispatch(Intent::DismissDialog, &ctx, 1.0);
    assert!(studio.dialog == Some(Dialog::Settings));
    assert!(studio.library_confirm.is_none());
    // Dismissing App settings then closes it as before.
    studio.dispatch(Intent::DismissDialog, &ctx, 1.0);
    assert!(studio.dialog.is_none());
}

#[test]
fn approved_discard_exit_removes_recovery_copy() {
    let root = tempfile::tempdir().unwrap();
    let (mut studio, ctx, _, copy) = open_dirty_studio(root.path());
    studio.dispatch(Intent::Exit, &ctx, 1.0);
    studio.dispatch(Intent::Confirm(Decision::Discard), &ctx, 1.0);
    assert!(studio.exit_approved);
    drop(studio);
    assert!(!copy.exists());
}

#[test]
fn approved_save_exit_removes_recovery_copy() {
    let root = tempfile::tempdir().unwrap();
    let (mut studio, ctx, _, copy) = open_dirty_studio(root.path());
    studio.dispatch(Intent::Exit, &ctx, 1.0);
    studio.dispatch(Intent::Confirm(Decision::Save), &ctx, 1.0);
    poll_until(&mut studio, &ctx, |s| s.exit_approved);
    drop(studio);
    assert!(!copy.exists());
}

/// How often the app refused a quit the OS was waiting on (macOS Quit, logout,
/// restart) since the last call. Each OS notes its `refuse_quit` calls in test
/// builds. Letting a quit go on has no platform call at all: the app closes itself.
fn quit_refusals() -> usize {
    crate::platform::quit_answers::take()
}

/// Runs `step` as one egui frame, as the real app's `update` runs inside winit's
/// event handler, and says whether the frame asked the window to close.
fn closes_in_frame(ctx: &Context, mut step: impl FnMut(&Context)) -> bool {
    let output = ctx.run(egui::RawInput::default(), |ctx| step(ctx));
    output
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .is_some_and(|v| v.commands.contains(&ViewportCommand::Close))
}

/// Runs frames that poll the worker until one asks the window to close.
fn polls_until_close(studio: &mut Studio, ctx: &Context) -> bool {
    let started = std::time::Instant::now();
    while started.elapsed() < Duration::from_secs(10) {
        if closes_in_frame(ctx, |ctx| studio.poll(ctx, 1.0)) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    false
}

#[test]
fn an_approved_quit_closes_the_window_and_never_replies_to_the_os_from_a_frame() {
    let root = tempfile::tempdir().unwrap();
    let (mut studio, ctx, _, _) = open_dirty_studio(root.path());
    quit_refusals();
    studio.dispatch(Intent::Exit, &ctx, 1.0);
    assert!(studio.dialog == Some(Dialog::Confirm));
    assert_eq!(
        quit_refusals(),
        0,
        "nothing is decided while the prompt is up"
    );
    // Discard: the app leaves by its normal close, which ends winit's loop. A reply
    // that made AppKit terminate from here would re-enter winit's handler and abort.
    let closed = closes_in_frame(&ctx, |ctx| {
        studio.dispatch(Intent::Confirm(Decision::Discard), ctx, 1.0)
    });
    assert!(studio.exit_approved);
    assert!(closed, "the app closes itself");
    assert_eq!(quit_refusals(), 0);
}

#[test]
fn a_quit_the_os_waits_on_is_refused_when_the_user_cancels() {
    let root = tempfile::tempdir().unwrap();
    let (mut studio, ctx, _, copy) = open_dirty_studio(root.path());
    quit_refusals();
    studio.dispatch(Intent::Exit, &ctx, 1.0);
    let closed = closes_in_frame(&ctx, |ctx| studio.dispatch(Intent::DismissDialog, ctx, 1.0));
    assert!(!studio.exit_approved && !closed);
    assert_eq!(quit_refusals(), 1);
    assert!(copy.is_file(), "the unsaved work is still protected");
    // Dismissing some other dialog is not a refusal.
    studio.dispatch(Intent::DismissDialog, &ctx, 1.0);
    assert_eq!(quit_refusals(), 0);
}

#[test]
fn a_saved_quit_closes_the_window_once_the_save_it_asked_for_is_done() {
    let root = tempfile::tempdir().unwrap();
    let (mut studio, ctx, _, _) = open_dirty_studio(root.path());
    quit_refusals();
    studio.dispatch(Intent::Exit, &ctx, 1.0);
    studio.dispatch(Intent::Confirm(Decision::Save), &ctx, 1.0);
    assert!(!studio.exit_approved, "the save is still running");
    assert!(
        polls_until_close(&mut studio, &ctx),
        "the app closes itself"
    );
    assert!(studio.exit_approved);
    assert_eq!(quit_refusals(), 0);
}

#[test]
fn a_quit_the_os_waits_on_is_refused_when_the_save_it_asked_for_fails() {
    let root = tempfile::tempdir().unwrap();
    let (mut studio, ctx, file, copy) = open_dirty_studio(root.path());
    // A folder where the project file goes, so saving can't work.
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    quit_refusals();
    studio.dispatch(Intent::Exit, &ctx, 1.0);
    studio.dispatch(Intent::Confirm(Decision::Save), &ctx, 1.0);
    poll_until(&mut studio, &ctx, |s| s.ready());
    assert!(!studio.exit_approved);
    assert_eq!(quit_refusals(), 1);
    assert!(studio.toast.as_ref().is_some_and(|toast| toast.error));
    assert!(copy.is_file(), "the unsaved work is still protected");
}

#[test]
fn a_quit_waits_for_unsaved_changes_and_running_jobs_only() {
    let root = tempfile::tempdir().unwrap();
    let (mut studio, ctx, _, _) = open_dirty_studio(root.path());
    assert!(studio.quit_blocked(), "unsaved changes");
    studio.start(Job::Save, 1.0);
    assert!(studio.quit_blocked(), "a job is running");
    poll_until(&mut studio, &ctx, |s| s.ready());
    assert!(!studio.quit_blocked(), "saved and idle: a logout may go on");
    studio.dispatch(Intent::Job(Job::AddChannel), &ctx, 1.0);
    poll_until(&mut studio, &ctx, |s| s.ready());
    assert!(studio.quit_blocked());
    studio.dispatch(Intent::Exit, &ctx, 1.0);
    studio.dispatch(Intent::Confirm(Decision::Discard), &ctx, 1.0);
    assert!(!studio.quit_blocked(), "the exit is decided");
}

#[test]
fn a_crash_on_the_last_run_is_announced_once_when_nothing_else_is_showing() {
    let root = tempfile::tempdir().unwrap();
    let ctx = Context::default();
    let mut studio = Studio::new_for_test(&ctx, root.path().join("recovery"));
    let log = root.path().join("config").join("crash.log");
    let marker = root.path().join(crash::NOTICE);
    std::fs::write(&marker, log.to_string_lossy().as_bytes()).unwrap();
    studio.crash_notice = crash::pending_in(root.path());
    assert!(studio.crash_notice.is_some());

    // Not before the app has loaded, and not over another toast or a dialog: the
    // offer to restore the unsaved project that follows a crash comes first.
    studio.watch_crash_notice(1.0);
    assert!(studio.toast.is_none() && studio.crash_notice.is_some());
    poll_until(&mut studio, &ctx, |s| s.state.is_some() && s.ready());
    studio.announce("restore?", false, 1.0);
    studio.watch_crash_notice(1.0);
    assert!(studio.crash_notice.is_some());
    studio.toast = None;
    studio.dialog = Some(Dialog::Settings);
    studio.watch_crash_notice(2.0);
    assert!(studio.crash_notice.is_some());
    assert!(marker.is_file(), "not used up before it is shown");

    studio.dialog = None;
    studio.watch_crash_notice(3.0);
    let toast = studio.toast.as_ref().expect("the crash notice");
    assert!(toast.error, "it stays until dismissed");
    assert!(
        toast.message.contains(&log.display().to_string()),
        "{}",
        toast.message
    );
    assert!(studio.crash_notice.is_none());
    assert!(!marker.exists(), "told once: the next start stays quiet");
    assert!(crash::pending_in(root.path()).is_none());

    studio.toast = None;
    studio.watch_crash_notice(4.0);
    assert!(studio.toast.is_none());
}

#[test]
fn clean_close_request_approves_exit_without_cancelling() {
    let root = tempfile::tempdir().unwrap();
    let recovery_dir = root.path().join("recovery");
    let file = make_synthetic_project(root.path());
    let ctx = Context::default();
    let mut studio = Studio::new_for_test(&ctx, recovery_dir.clone());
    poll_until(&mut studio, &ctx, |s| s.state.is_some() && s.ready());
    studio.start(Job::OpenRecent(file.clone()), 1.0);
    poll_until(&mut studio, &ctx, |s| s.active().is_some() && s.ready());

    let mut input = egui::RawInput::default();
    input
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    let output = ctx.run(input, |ctx| {
        studio.handle_exit_requests(ctx, 1.0);
    });
    assert!(
        !output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .is_some_and(|v| v.commands.contains(&ViewportCommand::CancelClose))
    );
    assert!(studio.exit_approved);
    drop(studio);
    assert!(!hs_session::recovery::path_for(&recovery_dir, &file).exists());
}

#[test]
fn encore_shortcut_accepts_ctrl_and_command() {
    let root = tempfile::tempdir().unwrap();
    for modifiers in [
        Modifiers::CTRL | Modifiers::SHIFT | Modifiers::ALT,
        Modifiers::COMMAND | Modifiers::SHIFT | Modifiers::ALT,
    ] {
        let ctx = Context::default();
        let studio = Studio::new_for_test(&ctx, root.path().join("recovery"));
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let input = egui::RawInput {
            modifiers,
            events: vec![Event::Key {
                key: Key::H,
                physical_key: Some(Key::H),
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..Default::default()
        };
        let mut intent = None;
        let _ = ctx.run(input, |ctx| {
            if intent.is_none() {
                intent = studio.shortcut(ctx, false);
            }
        });
        assert!(matches!(intent, Some(Intent::Show(Dialog::Encore))));
    }
}
