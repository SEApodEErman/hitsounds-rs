use super::*;
use super::{
    autosave::{AUTOSAVE_BUSY, Autosave, Open},
    drums_model::{
        EXPORT_DRUMS_PY, MADE_MODEL, REFERENCE_PY, model_bundle_for, runtime_path_for,
        write_model_scripts_for,
    },
    run::{added_notice, as_library_has_it, free_project_path},
};
use hs_core::{ChannelProps, Edit, Project};
use hs_session::library_folders;
use std::{
    path::Path,
    time::{Duration, Instant},
};

#[test]
fn library_paths_go_back_under_the_root_as_written() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("Library");
    std::fs::create_dir_all(root.join("Kicks")).unwrap();
    let roots = vec![root.clone()];
    let kicks = root.join("Kicks").canonicalize().unwrap();
    assert_eq!(as_library_has_it(&kicks, &roots), root.join("Kicks"));
    let top = root.canonicalize().unwrap();
    assert_eq!(as_library_has_it(&top, &roots), root);
    let elsewhere = dir.path().canonicalize().unwrap();
    assert_eq!(
        as_library_has_it(&elsewhere, &roots),
        PathBuf::from(hs_core::paths::strip_verbatim(&elsewhere.to_string_lossy()))
    );
}

#[cfg(unix)]
#[test]
fn a_library_reached_through_a_symlink_keeps_its_spelling() {
    let dir = tempfile::tempdir().unwrap();
    let real = dir.path().join("Real");
    std::fs::create_dir_all(real.join("Kicks")).unwrap();
    let link = dir.path().join("Linked");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let kicks = link.join("Kicks").canonicalize().unwrap();
    assert_eq!(
        as_library_has_it(&kicks, std::slice::from_ref(&link)),
        link.join("Kicks")
    );
}

#[test]
fn model_scripts_are_written_without_touching_a_made_model() {
    for (os, arch, expected_script, expected_req) in [
        (
            "windows",
            "x86_64",
            "make-drums-model.ps1",
            "requirements.txt",
        ),
        (
            "linux",
            "x86_64",
            "make-drums-model.sh",
            "requirements-linux-x86_64.txt",
        ),
        (
            "linux",
            "aarch64",
            "make-drums-model.sh",
            "requirements-linux-aarch64.txt",
        ),
        (
            "macos",
            "aarch64",
            "make-drums-model.sh",
            "requirements-macos-arm64.txt",
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("drums-model");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join(MADE_MODEL), b"model").unwrap();
        let bundle = model_bundle_for(os, arch).unwrap();
        let script = write_model_scripts_for(&folder, os, arch).unwrap();
        assert_eq!(script, folder.join(expected_script));
        assert_eq!(bundle.script_name, expected_script);
        assert_eq!(bundle.requirements_name, expected_req);
        assert_eq!(
            std::fs::read_to_string(&script).unwrap(),
            bundle.script_text
        );
        assert_eq!(
            std::fs::read_to_string(folder.join("export_drums_onnx.py")).unwrap(),
            EXPORT_DRUMS_PY
        );
        assert_eq!(
            std::fs::read_to_string(folder.join("reference.py")).unwrap(),
            REFERENCE_PY
        );
        let req_text = std::fs::read_to_string(folder.join(expected_req)).unwrap();
        assert_eq!(req_text, bundle.requirements_text);
        assert!(
            req_text.contains("--hash=sha256:"),
            "{expected_req} must contain SHA-256 hashes"
        );
        assert!(!req_text.contains('\r'), "{expected_req} must use LF");
        assert_eq!(std::fs::read(folder.join(MADE_MODEL)).unwrap(), b"model");
        if os == "windows" {
            // The PowerShell script must run in Windows PowerShell 5.1, which reads it as ANSI.
            assert!(bundle.script_text.is_ascii());
        } else {
            assert!(
                !bundle.script_text.contains('\r'),
                "{expected_script} must use LF"
            );
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = std::fs::metadata(&script).unwrap().permissions().mode() & 0o777;
                assert_eq!(mode, 0o755, "{expected_script} must be executable");
            }
        }
    }
    // Unsupported OS/arch fails clearly without writing a broken bundle.
    let dir = tempfile::tempdir().unwrap();
    let err = write_model_scripts_for(dir.path(), "macos", "x86_64").unwrap_err();
    assert!(err.contains("macos") && err.contains("x86_64"), "{err}");
    assert!(!dir.path().join("make-drums-model.sh").exists());
}

/// The script checks its arguments before it does anything else, so an empty output
/// path is refused at once. It runs on macOS and Linux only.
#[cfg(unix)]
#[test]
fn the_model_script_refuses_an_empty_output_path() {
    use std::process::{Command, Stdio};
    let dir = tempfile::tempdir().unwrap();
    let script = write_model_scripts_for(dir.path(), "linux", "x86_64").unwrap();
    let run = |args: &[&str]| {
        Command::new("bash")
            .arg(&script)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .unwrap()
    };
    for args in [
        &["--out"][..],
        &["--out", ""],
        &["--out="],
        &["--no-pause", "--out="],
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("--out requires a path"),
            "{args:?}"
        );
    }
    // A path is accepted: `--help` then stops the script right after the arguments.
    for args in [
        &["--out=model.onnx", "-h"][..],
        &["--out", "model.onnx", "-h"],
    ] {
        assert_eq!(run(args).status.code(), Some(0), "{args:?}");
    }
}

#[test]
fn runtime_path_resolves_per_os_and_macos_bundle() {
    let win_exe = PathBuf::from("app").join("hitsounds-rs.exe");
    assert_eq!(
        runtime_path_for(&win_exe, "windows"),
        Some(PathBuf::from("app").join("onnxruntime.dll"))
    );
    assert_eq!(
        runtime_path_for(Path::new("/usr/local/bin/hitsounds-rs"), "linux"),
        Some(PathBuf::from("/usr/local/bin/libonnxruntime.so"))
    );
    assert_eq!(
        runtime_path_for(Path::new("/Users/me/target/debug/hitsounds-rs"), "macos"),
        Some(PathBuf::from("/Users/me/target/debug/libonnxruntime.dylib"))
    );
    assert_eq!(
        runtime_path_for(
            Path::new("/Applications/hitsounds-rs.app/Contents/MacOS/hitsounds-rs"),
            "macos"
        ),
        Some(PathBuf::from(
            "/Applications/hitsounds-rs.app/Contents/Frameworks/libonnxruntime.dylib"
        ))
    );
    // Plain MacOS folder without a .app bundle keeps the sibling lookup.
    assert_eq!(
        runtime_path_for(Path::new("/tmp/Contents/MacOS/hitsounds-rs"), "macos"),
        Some(PathBuf::from("/tmp/Contents/MacOS/libonnxruntime.dylib"))
    );
}

#[test]
fn a_library_copy_says_what_it_did() {
    let folder = Path::new("lib").join("Drums");
    let added = library_folders::Added {
        copied: vec![folder.join("kick.wav")],
        present: vec![folder.join("hat.wav"), folder.join("clap.wav")],
        skipped: 1,
    };
    assert_eq!(
        added_notice(&added, &folder),
        "Copied kick.wav into Drums · Already there: 2 samples · Skipped 1 file that isn't audio"
    );
    let present = library_folders::Added {
        present: vec![folder.join("hat.wav")],
        ..Default::default()
    };
    assert_eq!(added_notice(&present, &folder), "Already there: hat.wav");
    assert_eq!(
        added_notice(&library_folders::Added::default(), &folder),
        "Nothing to copy"
    );
}

#[test]
fn project_names_avoid_taken_and_forbidden_names() {
    let dir = tempfile::tempdir().unwrap();
    let first = free_project_path(dir.path(), "A: B?");
    assert_eq!(first, dir.path().join("A_ B_.hsproj"));
    std::fs::create_dir(&first).unwrap();
    assert_eq!(
        free_project_path(dir.path(), "A: B?"),
        dir.path().join("A_ B_ (2).hsproj")
    );
    assert_eq!(
        free_project_path(dir.path(), " . "),
        dir.path().join("New project.hsproj")
    );
}

fn make_synthetic_project(root: &Path) -> PathBuf {
    synthetic_session(root).file().to_path_buf()
}

/// A saved project over a one-note synthetic mapset under `root`.
fn synthetic_session(root: &Path) -> Session {
    let mapset = root.join("1 A - B");
    std::fs::create_dir_all(&mapset).unwrap();
    std::fs::write(
        mapset.join("A - B (me) [Hard].osu"),
        "osu file format v14\n\n[General]\nMode: 0\n\n[Metadata]\nVersion:Hard\n\n[TimingPoints]\n0,500,4,2,0,100,1,0\n\n[HitObjects]\n256,192,1000,1,0,0:0:0:0:\n",
    )
    .unwrap();
    let mapset = mapset.canonicalize().unwrap();
    let mut session =
        Session::create(Arc::new(|_| {}), &mapset, &root.join("song.hsproj"), None).unwrap();
    session.save().unwrap();
    session
}

fn start_dirty_worker(root: &Path) -> (Worker, PathBuf, PathBuf) {
    let recovery_dir = root.join("recovery");
    let file = make_synthetic_project(root);
    let worker = Worker::start_for_test(Context::default(), recovery_dir.clone()).unwrap();
    let startup = worker
        .replies
        .recv_timeout(Duration::from_secs(10))
        .unwrap();
    assert!(startup.result.is_ok());

    worker.jobs.send(Job::OpenRecent(file.clone())).unwrap();
    let opened = worker
        .replies
        .recv_timeout(Duration::from_secs(10))
        .unwrap();
    assert!(opened.result.is_ok());

    worker.jobs.send(Job::AddChannel).unwrap();
    let edited = worker
        .replies
        .recv_timeout(Duration::from_secs(10))
        .unwrap();
    assert!(edited.result.is_ok());
    assert!(edited.snapshot.active.as_ref().is_some_and(|p| p.dirty));

    let copy = recovery::path_for(&recovery_dir, &file);
    assert!(copy.is_file(), "recovery copy should be written on edit");
    (worker, file, copy)
}

/// D-189: loading a sample with silence at its ends names what was cut.
#[test]
fn a_trimmed_sample_load_says_what_it_cut() {
    let root = tempfile::tempdir().unwrap();
    let (worker, _, _) = start_dirty_worker(root.path());
    // A 16-bit mono WAV at 44.1 kHz: 10 ms of silence, 100 ms of sound, 20 ms more.
    let mut frames = vec![0_i16; 441];
    frames.extend(vec![16_000_i16; 4410]);
    frames.extend(vec![0_i16; 882]);
    let data: Vec<u8> = frames.iter().flat_map(|f| f.to_le_bytes()).collect();
    let mut wav = Vec::new();
    wav.extend(b"RIFF");
    wav.extend((36 + data.len() as u32).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    wav.extend(1_u16.to_le_bytes());
    wav.extend(1_u16.to_le_bytes());
    wav.extend(44_100_u32.to_le_bytes());
    wav.extend((44_100_u32 * 2).to_le_bytes());
    wav.extend(2_u16.to_le_bytes());
    wav.extend(16_u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend((data.len() as u32).to_le_bytes());
    wav.extend(&data);
    let file = root.path().join("kick.wav");
    std::fs::write(&file, wav).unwrap();
    worker
        .jobs
        .send(Job::UseSample {
            channel: None,
            path: Some(file),
        })
        .unwrap();
    let reply = worker
        .replies
        .recv_timeout(Duration::from_secs(10))
        .unwrap();
    match reply.result {
        Ok(Some(Outcome::Selected {
            notice: Some(text), ..
        })) => assert_eq!(text, "Loaded kick.wav (trimmed 10 ms start, 20 ms tail)"),
        Ok(_) => panic!("the trim is named"),
        Err(e) => panic!("{e}"),
    }
}

#[test]
fn unapproved_exit_with_unsaved_changes_preserves_recovery_copy() {
    let root = tempfile::tempdir().unwrap();
    let (worker, file, copy) = start_dirty_worker(root.path());
    drop(worker);

    assert!(
        copy.is_file(),
        "unapproved exit must leave the recovery copy on disk"
    );
    let (loaded_file, project) = recovery::load(&copy).unwrap();
    assert_eq!(loaded_file, file);
    assert_eq!(project.channels.len(), 1);
}

#[test]
fn approved_exit_with_unsaved_changes_removes_recovery_copy() {
    let root = tempfile::tempdir().unwrap();
    let (mut worker, _, copy) = start_dirty_worker(root.path());
    worker.approve_exit();
    drop(worker);

    assert!(
        !copy.exists(),
        "approved exit must remove the recovery copy"
    );
}

/// End to end: a save removes the copy, and the exit that follows finds nothing to
/// remove. The shutdown branch itself is tested by
/// `unapproved_exit_when_nothing_is_unsaved_leaves_no_recovery_copy`.
#[test]
fn unapproved_exit_after_a_save_leaves_no_recovery_copy() {
    let root = tempfile::tempdir().unwrap();
    let (worker, _, copy) = start_dirty_worker(root.path());
    worker.jobs.send(Job::Save).unwrap();
    let saved = worker
        .replies
        .recv_timeout(Duration::from_secs(10))
        .unwrap();
    assert!(saved.result.is_ok());
    assert!(!saved.snapshot.active.as_ref().is_some_and(|p| p.dirty));
    drop(worker);

    assert!(
        !copy.exists(),
        "clean project shutdown must leave no recovery copy"
    );
}

/// A worker state with a recovery folder, and a saved project open in it.
fn state_with_open_project(root: &Path) -> (State, Option<Session>, PathBuf) {
    let ctx = Context::default();
    #[cfg(windows)]
    let opener = Owner::for_test();
    #[cfg(not(windows))]
    let (opener, _host) = file_dialog::channel(&ctx);
    let state = State::new(
        ctx,
        opener,
        None,
        Some(root.join("recovery")),
        Some(root.join("templates")),
    );
    let session = synthetic_session(root);
    let file = session.file().to_path_buf();
    (state, Some(session), file)
}

/// Changes the open project, which makes it unsaved.
fn edit(slot: &mut Option<Session>, name: &str) {
    slot.as_mut().unwrap().project.name = name.into();
    assert!(slot.as_ref().unwrap().dirty());
}

#[test]
fn unapproved_exit_when_nothing_is_unsaved_leaves_no_recovery_copy() {
    let root = tempfile::tempdir().unwrap();
    let (mut state, mut slot, file) = state_with_open_project(root.path());
    let copy = recovery::path_for(&root.path().join("recovery"), &file);
    edit(&mut slot, "edited");
    state.autosave(&slot, false);
    assert!(copy.is_file(), "the edit should have a recovery copy");
    // The save happens outside the autosave, so the copy is still there when the
    // exit arrives: `shut_down` itself must see that nothing is unsaved.
    slot.as_mut().unwrap().save().unwrap();
    assert!(copy.is_file());
    state.shut_down(&slot, false);

    assert!(
        !copy.exists(),
        "an exit with nothing unsaved must remove this run's recovery copy"
    );
}

#[test]
fn unapproved_exit_with_unsaved_changes_writes_the_newest_project_to_the_copy() {
    let root = tempfile::tempdir().unwrap();
    let (mut state, mut slot, file) = state_with_open_project(root.path());
    let copy = recovery::path_for(&root.path().join("recovery"), &file);
    edit(&mut slot, "first");
    state.autosave(&slot, false);
    edit(&mut slot, "second");
    // The busy interval holds this one back; the exit must not leave it out.
    state.autosave(&slot, false);
    state.shut_down(&slot, false);

    let (loaded, project) = recovery::load(&copy).unwrap();
    assert_eq!(loaded, file);
    assert_eq!(project.name, "second");
}

#[test]
fn unapproved_exit_flushes_an_edit_the_busy_interval_held_back() {
    let root = tempfile::tempdir().unwrap();
    let (worker, _, copy) = start_dirty_worker(root.path());
    // A second edit right after the first lands inside the busy interval.
    worker.jobs.send(Job::AddChannel).unwrap();
    let edited = worker
        .replies
        .recv_timeout(Duration::from_secs(10))
        .unwrap();
    assert!(edited.result.is_ok());
    drop(worker);

    let (_, project) = recovery::load(&copy).unwrap();
    assert_eq!(
        project.channels.len(),
        2,
        "the copy must hold the project as it was at exit"
    );
}

fn named(name: &str) -> Project {
    Project::new(name, "mapset")
}

fn open<'a>(file: &'a Path, project: &'a Project, dirty: bool) -> Option<Open<'a>> {
    Some(Open {
        file,
        dirty,
        project,
    })
}

/// The name of the project the copy for `file` holds, if there is a copy.
fn copy_name(dir: &Path, file: &Path) -> Option<String> {
    let copy = recovery::path_for(dir, file);
    copy.is_file()
        .then(|| recovery::load(&copy).unwrap().1.name)
}

#[test]
fn busy_edits_are_written_at_most_once_per_busy_interval() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("song.hsproj");
    let (a, b, c) = (named("a"), named("b"), named("c"));
    let mut autosave = Autosave::default();
    let t0 = Instant::now();
    let copy = || copy_name(dir.path(), &file);

    autosave.sync(dir.path(), open(&file, &a, true), false, t0);
    assert_eq!(copy().as_deref(), Some("a"));
    // Jobs keep coming: the copy waits until the interval is up.
    let nearly = t0 + AUTOSAVE_BUSY - Duration::from_millis(1);
    for at in [t0 + Duration::from_secs(1), nearly] {
        autosave.sync(dir.path(), open(&file, &b, true), false, at);
        assert_eq!(copy().as_deref(), Some("a"), "at {at:?}");
    }
    autosave.sync(dir.path(), open(&file, &b, true), false, t0 + AUTOSAVE_BUSY);
    assert_eq!(copy().as_deref(), Some("b"));
    // An idle wake writes at once, whatever the interval says.
    let soon = t0 + AUTOSAVE_BUSY + Duration::from_secs(1);
    autosave.sync(dir.path(), open(&file, &c, true), true, soon);
    assert_eq!(copy().as_deref(), Some("c"));
}

#[test]
fn the_first_edit_after_a_save_gets_a_copy_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("song.hsproj");
    let (a, b) = (named("a"), named("b"));
    let mut autosave = Autosave::default();
    let t0 = Instant::now();
    let second = Duration::from_secs(1);

    autosave.sync(dir.path(), open(&file, &a, true), false, t0);
    assert_eq!(copy_name(dir.path(), &file).as_deref(), Some("a"));
    // A save cleans the project, which removes the copy.
    autosave.sync(dir.path(), open(&file, &a, false), false, t0 + second);
    assert_eq!(copy_name(dir.path(), &file), None);
    // The edit that follows must not wait for the interval of a copy that is gone.
    autosave.sync(dir.path(), open(&file, &b, true), false, t0 + 2 * second);
    assert_eq!(copy_name(dir.path(), &file).as_deref(), Some("b"));
}

#[test]
fn an_unapproved_exit_leaves_the_copy_at_the_latest_project() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("song.hsproj");
    let (a, b, c) = (named("a"), named("b"), named("c"));
    let mut autosave = Autosave::default();
    let t0 = Instant::now();
    let second = Duration::from_secs(1);

    autosave.sync(dir.path(), open(&file, &a, true), false, t0);
    autosave.sync(dir.path(), open(&file, &b, true), false, t0 + second);
    assert_eq!(
        copy_name(dir.path(), &file).as_deref(),
        Some("a"),
        "the busy interval is holding the newer project back"
    );
    autosave.finish(dir.path(), open(&file, &b, true), false, t0 + 2 * second);
    assert_eq!(copy_name(dir.path(), &file).as_deref(), Some("b"));
    // After shutdown nothing is written.
    autosave.sync(dir.path(), open(&file, &c, true), true, t0 + 3 * second);
    assert_eq!(copy_name(dir.path(), &file).as_deref(), Some("b"));
}

#[test]
fn an_approved_exit_removes_the_copy_without_writing_a_newer_one() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("song.hsproj");
    let (a, b) = (named("a"), named("b"));
    let mut autosave = Autosave::default();
    let t0 = Instant::now();

    autosave.sync(dir.path(), open(&file, &a, true), false, t0);
    autosave.sync(dir.path(), open(&file, &b, true), false, t0);
    autosave.finish(dir.path(), open(&file, &b, true), true, t0);
    assert_eq!(copy_name(dir.path(), &file), None);
}

#[test]
fn an_exit_with_nothing_unsaved_removes_only_the_copy_this_run_wrote() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("song.hsproj");
    let a = named("a");
    let t0 = Instant::now();

    let mut ours = Autosave::default();
    ours.sync(dir.path(), open(&file, &a, true), false, t0);
    ours.finish(dir.path(), open(&file, &a, false), false, t0);
    assert_eq!(copy_name(dir.path(), &file), None);

    // A copy an earlier run left stays until the user decides about it (D-131).
    recovery::write(dir.path(), &file, &named("earlier")).unwrap();
    let mut theirs = Autosave::default();
    theirs.sync(dir.path(), open(&file, &a, false), false, t0);
    theirs.finish(dir.path(), open(&file, &a, false), false, t0);
    assert_eq!(copy_name(dir.path(), &file).as_deref(), Some("earlier"));
}

#[test]
fn panic_unwinding_keeps_recovery_copy_even_when_exit_was_approved() {
    let root = tempfile::tempdir().unwrap();
    let (mut worker, _, copy) = start_dirty_worker(root.path());
    worker.approve_exit();
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let _worker = worker;
        panic!("simulated UI panic");
    }));
    assert!(caught.is_err());
    assert!(
        copy.is_file(),
        "panic unwinding must keep the recovery copy"
    );
}

#[cfg(not(windows))]
#[test]
fn unapproved_exit_with_open_dialog_preserves_recovery_copy_and_joins() {
    let root = tempfile::tempdir().unwrap();
    let (mut worker, _, copy) = start_dirty_worker(root.path());
    worker.jobs.send(Job::Open).unwrap();
    let started = std::time::Instant::now();
    while !worker.poll_pending_dialog_for_test() {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "worker did not open the file dialog"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(worker);

    assert!(
        copy.is_file(),
        "unapproved exit with an open dialog must preserve the recovery copy"
    );
}

// --- v1.5.0 Default hitnormal & Sample shaping ---

/// A 16-bit mono 44.1 kHz WAV of `ms` milliseconds at `amp`, starting loud so the
/// load keeps it whole.
fn tone(ms: usize, amp: i16) -> Vec<u8> {
    let frames: Vec<i16> = (0..ms * 441 / 10)
        .map(|i| if i % 4 < 2 { amp } else { -amp })
        .collect();
    let data: Vec<u8> = frames.iter().flat_map(|f| f.to_le_bytes()).collect();
    let mut wav = Vec::new();
    wav.extend(b"RIFF");
    wav.extend((36 + data.len() as u32).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    wav.extend(1_u16.to_le_bytes());
    wav.extend(1_u16.to_le_bytes());
    wav.extend(44_100_u32.to_le_bytes());
    wav.extend((44_100_u32 * 2).to_le_bytes());
    wav.extend(2_u16.to_le_bytes());
    wav.extend(16_u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend((data.len() as u32).to_le_bytes());
    wav.extend(&data);
    wav
}

fn send(worker: &Worker, job: Job) -> Reply {
    worker.jobs.send(job).unwrap();
    let reply = worker
        .replies
        .recv_timeout(Duration::from_secs(20))
        .unwrap();
    if let Err(e) = &reply.result {
        panic!("{e}");
    }
    reply
}

/// D-203: the view carries each sample channel's waveform, what its shaping makes
/// of it and what that costs; replacing the sample keeps gain, clipping and speed
/// and drops the old file's trims and fades.
#[test]
fn a_replaced_sample_keeps_gain_and_speed_and_drops_its_trims() {
    let root = tempfile::tempdir().unwrap();
    let (worker, _, _) = start_dirty_worker(root.path());
    let kick = root.path().join("kick.wav");
    std::fs::write(&kick, tone(100, 12_000)).unwrap();
    let reply = send(
        &worker,
        Job::UseSample {
            channel: None,
            path: Some(kick),
        },
    );
    let view = reply.snapshot.active.unwrap();
    let channel = view.project.channels.last().unwrap().clone();
    let shape = &view.samples[&channel.id];
    assert!((shape.wave.duration_ms - 100.0).abs() < 0.5);
    assert!(shape.stats.is_some_and(|s| !s.clipped));
    assert_eq!(shape.fx_file_cost, None, "an unshaped sample costs nothing");

    let shaped = hs_core::SampleFx {
        gain: 3.0,
        soft_clip: true,
        start_ms: 5,
        end_ms: Some(60),
        fade_out_ms: 10,
        anti_click_in: true,
        speed: 1.5,
        keep_pitch: true,
    };
    let mut props = ChannelProps::from(&channel);
    props.sample_fx = shaped;
    let reply = send(
        &worker,
        Job::Edit(Edit::SetChannel {
            id: channel.id,
            props,
        }),
    );
    let view = reply.snapshot.active.unwrap();
    let shape = &view.samples[&channel.id];
    let stats = shape.stats.unwrap();
    assert!(stats.clipped && stats.pre_clip_peak > 1.0, "{stats:?}");
    // Keep pitch stretches by whole grains, so the length is near, not exact.
    assert!((stats.duration_ms - 55.0 / 1.5).abs() < 5.0, "{stats:?}");
    assert!(
        shape.fx_file_cost.is_some(),
        "a shaped sample shows its cost"
    );

    let snare = root.path().join("snare.wav");
    std::fs::write(&snare, tone(80, 12_000)).unwrap();
    let reply = send(
        &worker,
        Job::UseSample {
            channel: Some(channel.id),
            path: Some(snare),
        },
    );
    let view = reply.snapshot.active.unwrap();
    let fx = view.project.channel(channel.id).unwrap().sample_fx;
    assert_eq!(
        fx,
        hs_core::SampleFx {
            gain: 3.0,
            soft_clip: true,
            speed: 1.5,
            keep_pitch: true,
            ..hs_core::SampleFx::default()
        }
    );
    assert!((view.samples[&channel.id].wave.duration_ms - 80.0).abs() < 0.5);
}

/// D-202: a chosen file becomes the default hitnormal, with the fallback following
/// it when none was set, in one undo step.
#[test]
fn a_default_hitnormal_file_is_imported_as_one_step() {
    let root = tempfile::tempdir().unwrap();
    let (worker, _, _) = start_dirty_worker(root.path());
    let file = root.path().join("soft-hn.wav");
    std::fs::write(&file, tone(60, 6_000)).unwrap();
    let reply = send(&worker, Job::ImportDefaultHitnormal(Some(file)));
    let view = reply.snapshot.active.unwrap();
    let default = &view.project.export.default_hitnormal;
    assert!(
        default
            .file()
            .is_some_and(|p| p.file_name().unwrap() == "soft-hn.wav")
    );
    assert_eq!(
        view.project.fallback,
        hs_core::FallbackTarget::DefaultHitnormal
    );
    let reply = send(&worker, Job::History { redo: false });
    let view = reply.snapshot.active.unwrap();
    assert_eq!(view.project.export.default_hitnormal.file(), None);
    assert_eq!(view.project.fallback, hs_core::FallbackTarget::None);
}

/// D-216: a setup is saved, named, added to the project and deleted, and the list follows
/// each time. Only adding one builds the project's picture again.
#[test]
fn templates_are_saved_listed_added_and_deleted() {
    let root = tempfile::tempdir().unwrap();
    let (worker, _, _) = start_dirty_worker(root.path());
    let run = |job| {
        worker.jobs.send(job).unwrap();
        let reply = worker.replies.recv_timeout(Duration::from_secs(10));
        reply.unwrap()
    };
    let names = |snapshot: &Snapshot| -> Vec<String> {
        let templates = snapshot.templates.templates.iter();
        templates.map(|t| t.template.name.clone()).collect()
    };
    let saved = run(Job::SaveTemplate { group: None });
    let Ok(Some(Outcome::TemplateSaved { dir, name, notice })) = saved.result else {
        panic!("it is saved");
    };
    assert!(dir.starts_with(root.path().join("templates")), "{dir:?}");
    assert_eq!(names(&saved.snapshot), [name.as_str()]);
    assert_eq!(notice, None, "nothing was left out");
    let picture = saved.snapshot.active.unwrap();

    let renamed = run(Job::RenameTemplate {
        dir: dir.clone(),
        name: "Mine".into(),
    });
    let Ok(Some(Outcome::TemplateRenamed { old_dir, new_dir })) = renamed.result else {
        panic!("it is renamed");
    };
    assert_eq!(old_dir, dir);
    assert_eq!(new_dir, root.path().join("templates").join("Mine"));
    assert!(new_dir.is_dir() && !old_dir.exists(), "its folder too");
    assert_eq!(renamed.snapshot.templates.templates[0].dir, new_dir);
    let dir = new_dir;
    assert_eq!(names(&renamed.snapshot), ["Mine"]);
    assert!(
        Arc::ptr_eq(&picture, renamed.snapshot.active.as_ref().unwrap()),
        "the project didn't change"
    );

    let added = run(Job::ApplyTemplate {
        template: TemplateSource::Saved(dir.clone()),
        with_samples: true,
    });
    match added.result {
        Ok(Some(Outcome::TemplateAdded {
            first: 2,
            notice: Some(text),
        })) => assert_eq!(text, "Added Mine (1 channel)"),
        _ => panic!("it is added and said"),
    }
    assert_eq!(added.snapshot.active.unwrap().project.channels.len(), 2);

    let layout = run(Job::ApplyTemplate {
        template: TemplateSource::Saved(dir.clone()),
        with_samples: false,
    });
    match layout.result {
        Ok(Some(Outcome::TemplateAdded {
            first: 3,
            notice: Some(text),
        })) => assert_eq!(text, "Added Mine (1 channel, without samples)"),
        _ => panic!("layout-only apply says without samples"),
    }
    let _ = run(Job::History { redo: false });

    let kit = run(Job::ApplyTemplate {
        template: TemplateSource::Builtin(hs_core::BuiltinTemplate::StarterDrumKit),
        with_samples: true,
    });
    match &kit.result {
        Ok(Some(Outcome::TemplateAdded { first, notice })) => {
            assert_eq!((*first, notice.as_deref()), (4, None));
        }
        Ok(_) => panic!("unexpected ok variant"),
        Err(e) => panic!("kit failed: {e}"),
    }
    assert_eq!(kit.snapshot.active.unwrap().project.channels.len(), 6);
    let undone = run(Job::History { redo: false });
    assert_eq!(undone.snapshot.active.unwrap().project.channels.len(), 2);

    // One channel comes alone, and leaves the project's fallback and groups as they are.
    let channel = |template: TemplateSource, channel, with_samples| {
        run(Job::ApplyTemplateChannel {
            template,
            channel,
            with_samples,
        })
    };
    for (with_samples, said) in [
        (true, "Added Channel 1 from Mine"),
        (false, "Added Channel 1 from Mine (without sample)"),
    ] {
        let added = channel(TemplateSource::Saved(dir.clone()), 0, with_samples);
        match added.result {
            Ok(Some(Outcome::TemplateAdded {
                notice: Some(text), ..
            })) => assert_eq!(text, said),
            _ => panic!("one channel is added and said"),
        }
        let project = &added.snapshot.active.unwrap().project;
        assert_eq!(project.channels.len(), 3);
        let undone = run(Job::History { redo: false });
        assert_eq!(undone.snapshot.active.unwrap().project.channels.len(), 2);
    }
    let kit = TemplateSource::Builtin(hs_core::BuiltinTemplate::StarterDrumKit);
    let snare = channel(kit, 1, true);
    assert!(matches!(
        snare.result,
        Ok(Some(Outcome::TemplateAdded { notice: None, .. }))
    ));
    let project = &snare.snapshot.active.unwrap().project;
    assert_eq!(project.channels.last().unwrap().name, "Snare");
    let _ = run(Job::History { redo: false });
    let gone = channel(TemplateSource::Saved(dir.clone()), 9, true);
    assert!(gone.result.is_err(), "no such channel");

    // One put in the folder that can't be read is named and flagged as a warning.
    let junk = root.path().join("templates").join("junk");
    std::fs::create_dir(&junk).unwrap();
    std::fs::write(junk.join("template.json"), "{}").unwrap();
    match run(Job::RescanTemplates).result {
        Ok(Some(Outcome::Warning(text))) => {
            assert_eq!(
                text,
                "1 saved template · Skipped 1 that can't be read (junk)"
            );
        }
        _ => panic!("the rescan warns and names what was skipped"),
    }

    let deleted = run(Job::DeleteTemplate(dir.clone()));
    assert!(names(&deleted.snapshot).is_empty() && !dir.exists());
    match deleted.result {
        Ok(Some(Outcome::Notice(text))) => assert_eq!(text, "Deleted Mine"),
        _ => panic!("it is deleted and said"),
    }
    let gone = run(Job::ApplyTemplate {
        template: TemplateSource::Saved(dir),
        with_samples: true,
    });
    assert!(gone.result.is_err());

    // A hand-edited template with an empty name falls back to its folder in toasts too,
    // and setting only Fallback reports "Fallback set" rather than "Default hitnormal set".
    let unnamed = root.path().join("templates").join("FallbackFolder");
    std::fs::create_dir(&unnamed).unwrap();
    let blank = r##"{
        "format_version": 1,
        "name": "",
        "fallback": { "channel": 0 },
        "channels": [{
            "props": {
                "name": "Kick",
                "color": "#ED8B8F",
                "sample_set": "drum",
                "hitsound": "normal",
                "sample": { "kind": "skin_default" },
                "volume": 1.0
            }
        }]
    }"##;
    std::fs::write(unnamed.join("template.json"), blank).unwrap();
    match run(Job::ApplyTemplate {
        template: TemplateSource::Saved(unnamed.clone()),
        with_samples: true,
    })
    .result
    {
        Ok(Some(Outcome::TemplateAdded {
            notice: Some(text), ..
        })) => assert_eq!(text, "Added FallbackFolder (1 channel) · Fallback set"),
        _ => panic!("expected folder fallback notice"),
    }
    match run(Job::DeleteTemplate(unnamed)).result {
        Ok(Some(Outcome::Notice(text))) => assert_eq!(text, "Deleted FallbackFolder"),
        _ => panic!("expected folder fallback delete notice"),
    }
}
