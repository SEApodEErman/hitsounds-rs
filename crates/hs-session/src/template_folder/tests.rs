use super::*;
use hs_core::{Channel, Project, SampleSource};
use osu_format::{Hitsound, SampleSet};

/// A template with a channel for each file.
fn template(name: &str, files: &[&Path]) -> Template {
    let mut project = Project::new("p", "m");
    project.add_channel(Channel::new(0, "Skin", SampleSet::Soft, Hitsound::Normal));
    for file in files {
        let mut channel = Channel::new(0, "File", SampleSet::Soft, Hitsound::Clap);
        channel.sample = SampleSource::File {
            path: file.to_path_buf(),
        };
        project.add_channel(channel);
    }
    Template::from_project(&project, name, None).0
}

/// A `templates` folder, and a folder of sources with `kick.wav` in it.
struct Folders {
    _keep: tempfile::TempDir,
    root: PathBuf,
    sources: PathBuf,
}

fn folders() -> Folders {
    let keep = tempfile::tempdir().unwrap();
    let (root, sources) = (keep.path().join("templates"), keep.path().join("sources"));
    std::fs::create_dir(&sources).unwrap();
    std::fs::write(sources.join("kick.wav"), b"kick").unwrap();
    Folders {
        _keep: keep,
        root,
        sources,
    }
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Links a folder: a junction on Windows, which needs no special rights.
fn link_folder(target: &Path, link: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(target, link).unwrap();
    #[cfg(windows)]
    {
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .args([link, target])
            .output()
            .unwrap();
        assert!(made.status.success(), "{made:?}");
    }
}

#[test]
fn a_saved_template_is_listed_with_its_samples() {
    let f = folders();
    let kick = f.sources.join("kick.wav");
    assert_eq!(list(&f.root), Listing::default(), "no folder yet");
    let saved = save(&f.root, template("Song", &[&kick, &kick])).unwrap();
    assert_eq!(saved.dir, f.root.join("Song"));
    assert_eq!(names(&saved.dir), ["samples", "template.json"]);
    assert_eq!(names(&saved.dir.join("samples")), ["kick.wav"], "one copy");
    let stored: Vec<&Path> = saved.template.files().collect();
    assert_eq!(stored, [Path::new("samples/kick.wav"); 2]);
    assert_eq!(
        std::fs::read(saved.sample_path(stored[0])).unwrap(),
        b"kick"
    );
    assert_eq!(list(&f.root).templates, std::slice::from_ref(&saved));
    assert_eq!(load(&f.root, &saved.dir).unwrap(), saved);
}

#[test]
fn a_taken_name_gets_a_number() {
    let f = folders();
    let mut seen = Vec::new();
    for name in ["Song", "song", "Song"] {
        let saved = save(&f.root, template(name, &[])).unwrap();
        seen.push((saved.template.name, names(&f.root).len()));
        assert!(!saved.dir.join("samples").exists(), "nothing to hold");
    }
    assert_eq!(
        seen,
        [
            ("Song".into(), 1),
            ("song (2)".into(), 2),
            ("Song (3)".into(), 3)
        ]
    );
    let listed: Vec<String> = list(&f.root)
        .templates
        .into_iter()
        .map(|t| t.template.name)
        .collect();
    assert_eq!(listed, ["Song", "song (2)", "Song (3)"]);
}

/// D-211: whatever a song is called, its folder can be made on every OS and stays inside.
#[test]
fn any_name_makes_a_plain_folder() {
    let f = folders();
    let long = "x".repeat(300);
    for name in ["a/b: c?", "..", "CON", "", " .hidden ", long.as_str()] {
        let saved = save(&f.root, template(name, &[])).unwrap();
        assert_eq!(saved.dir.parent(), Some(f.root.as_path()));
        let folder = saved.dir.file_name().unwrap().to_str().unwrap();
        assert!(is_plain_name(folder), "{name:?} made {folder:?}");
        assert!(!folder.starts_with('.') && folder.chars().count() <= MAX_FOLDER_NAME + 4);
        assert_eq!(saved.template.name, name, "the shown name is as given");
        load(&f.root, &saved.dir).unwrap();
    }
}

/// Two samples of one name stay two, and names only macOS and Linux allow become plain.
#[test]
fn sample_names_are_plain_and_never_collide() {
    let f = folders();
    let other = f.sources.join("other");
    std::fs::create_dir(&other).unwrap();
    std::fs::write(other.join("kick.wav"), b"another").unwrap();
    let mut files = vec![f.sources.join("kick.wav"), other.join("kick.wav")];
    let mut wanted = vec!["kick (2).wav", "kick.wav"];
    if cfg!(unix) {
        files.push(f.sources.join("C4?.wav"));
        files.push(f.sources.join("aux.wav"));
        std::fs::write(&files[2], b"c4").unwrap();
        std::fs::write(&files[3], b"aux").unwrap();
        wanted.splice(0..0, ["C4_.wav", "_aux.wav"]);
    }
    let files: Vec<&Path> = files.iter().map(PathBuf::as_path).collect();
    let saved = save(&f.root, template("Song", &files)).unwrap();
    assert_eq!(names(&saved.dir.join("samples")), wanted);
    load(&f.root, &saved.dir).unwrap();
}

#[test]
fn a_failed_save_leaves_nothing() {
    let f = folders();
    let (kick, gone) = (f.sources.join("kick.wav"), f.sources.join("gone.wav"));
    let error = save(&f.root, template("Song", &[&kick, &gone])).unwrap_err();
    assert!(error.contains("gone.wav"), "{error}");
    assert!(names(&f.root).is_empty());
    let text = f.sources.join("notes.txt");
    std::fs::write(&text, "x").unwrap();
    assert!(save(&f.root, template("Song", &[&text])).is_err());
    assert!(
        save(&f.root, {
            let mut empty = template("Song", &[]);
            empty.channels.clear();
            empty
        })
        .is_err()
    );
    assert!(names(&f.root).is_empty());
}

#[test]
fn an_update_replaces_the_samples_and_keeps_the_name() {
    let f = folders();
    let kick = f.sources.join("kick.wav");
    let saved = save(&f.root, template("Song", &[&kick])).unwrap();
    let samples = saved.dir.join("samples");
    std::fs::write(samples.join("readme.txt"), "mine").unwrap();

    // One missing file and the template stays as it was, with no half of the new one.
    let clap = f.sources.join("clap.wav");
    std::fs::write(&clap, b"clap").unwrap();
    let gone = f.sources.join("gone.wav");
    let new = template("Another", &[&clap, &gone]);
    assert!(update(&f.root, &saved.dir, new).is_err());
    assert_eq!(load(&f.root, &saved.dir).unwrap(), saved);
    assert_eq!(names(&samples), ["kick.wav", "readme.txt"]);

    // The same name with other bytes is a new file, and the old one goes.
    std::fs::write(&kick, b"new kick").unwrap();
    let updated = update(&f.root, &saved.dir, template("Another", &[&clap, &kick])).unwrap();
    assert_eq!(updated.template.name, "Song");
    assert_eq!(names(&samples), ["clap.wav", "kick (2).wav", "readme.txt"]);
    assert_eq!(load(&f.root, &saved.dir).unwrap(), updated);
}

#[test]
fn renaming_moves_the_folder_with_its_samples() {
    let f = folders();
    let kick = f.sources.join("kick.wav");
    let saved = save(&f.root, template("Song", &[&kick])).unwrap();
    let dir = rename(&f.root, &saved.dir, "  My rack ").unwrap();
    assert_eq!(dir, f.root.join("My rack"));
    assert_eq!(names(&f.root), ["My rack"]);
    assert_eq!(names(&dir), ["samples", "template.json"]);
    let moved = load(&f.root, &dir).unwrap();
    assert_eq!(moved.template.name, "My rack");
    let sample = moved.sample_path(moved.template.files().next().unwrap());
    assert_eq!(std::fs::read(sample).unwrap(), b"kick");

    // The folder is named as a new one's is: plain, short and never hidden (D-211).
    let dir = rename(&f.root, &dir, "..a/b: c?").unwrap();
    assert_eq!(dir, f.root.join("a_b_ c_"));
    assert_eq!(load(&f.root, &dir).unwrap().template.name, "..a/b: c?");
    let dir = rename(&f.root, &dir, &"x".repeat(300)).unwrap();
    assert_eq!(dir, f.root.join("x".repeat(MAX_FOLDER_NAME)));
    // A name that gives the same folder leaves it where it is.
    let same = rename(&f.root, &dir, &"x".repeat(200)).unwrap();
    assert_eq!(same, dir);
    assert_eq!(names(&f.root).len(), 1);
}

#[test]
fn renaming_onto_a_taken_folder_gets_a_number() {
    let f = folders();
    let saved = save(&f.root, template("Song", &[])).unwrap();
    // Folders without a template the list shows still have their names.
    std::fs::create_dir(f.root.join("Drums")).unwrap();
    let dir = rename(&f.root, &saved.dir, "Drums").unwrap();
    assert_eq!(dir, f.root.join("Drums (2)"));
    assert_eq!(load(&f.root, &dir).unwrap().template.name, "Drums");
    assert_eq!(names(&f.root), ["Drums", "Drums (2)"]);
    // Its own folder isn't in its way.
    assert_eq!(rename(&f.root, &dir, "Drums").unwrap(), dir);
    assert_eq!(names(&f.root), ["Drums", "Drums (2)"]);
}

#[test]
fn renaming_can_change_only_the_case() {
    let f = folders();
    let kick = f.sources.join("kick.wav");
    let saved = save(&f.root, template("My rack", &[&kick])).unwrap();
    // The name used on the way is taken too.
    std::fs::create_dir(f.root.join("MY RACK (2)")).unwrap();
    let dir = rename(&f.root, &saved.dir, "MY RACK").unwrap();
    assert_eq!(dir, f.root.join("MY RACK"));
    assert_eq!(names(&f.root), ["MY RACK", "MY RACK (2)"]);
    assert_eq!(names(&dir.join("samples")), ["kick.wav"]);
    assert_eq!(load(&f.root, &dir).unwrap().template.name, "MY RACK");
}

#[test]
fn a_refused_name_moves_nothing() {
    let f = folders();
    let saved = save(&f.root, template("Song", &[])).unwrap();
    let other = save(&f.root, template("Other", &[])).unwrap();
    for refused in ["  ", "other", " Other "] {
        assert!(rename(&f.root, &saved.dir, refused).is_err(), "{refused:?}");
    }
    assert!(rename(&f.root, &f.sources, "Outside").is_err());
    assert_eq!(names(&f.root), ["Other", "Song"]);
    assert_eq!(load(&f.root, &saved.dir).unwrap(), saved);
    assert_eq!(load(&f.root, &other.dir).unwrap(), other);
}

/// The new name counts even while another program holds the folder.
#[cfg(windows)]
#[test]
fn a_folder_in_use_keeps_its_name_and_the_template_gets_the_new_one() {
    use std::os::windows::fs::OpenOptionsExt;
    let f = folders();
    let saved = save(&f.root, template("Song", &[])).unwrap();
    let held = saved.dir.join("held.txt");
    let open = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .open(&held)
        .unwrap();
    for name in ["Drums", "SONG"] {
        assert_eq!(rename(&f.root, &saved.dir, name).unwrap(), saved.dir);
        assert_eq!(names(&f.root), ["Song"]);
        assert_eq!(load(&f.root, &saved.dir).unwrap().template.name, name);
    }
    drop(open);
    let dir = rename(&f.root, &saved.dir, "Drums").unwrap();
    assert_eq!(dir, f.root.join("Drums"));
}

#[test]
fn damaged_and_newer_templates_are_left_out() {
    let f = folders();
    let good = save(&f.root, template("Good", &[])).unwrap();
    for (folder, json) in [
        ("junk", "not json".to_owned()),
        ("newer", r#"{"format_version": 9}"#.to_owned()),
        (
            "escape",
            std::fs::read_to_string(good.dir.join(FILE))
                .unwrap()
                .replace(
                    r#""kind": "skin_default""#,
                    r#""kind": "file", "path": "../../x.wav""#,
                ),
        ),
    ] {
        std::fs::create_dir(f.root.join(folder)).unwrap();
        std::fs::write(f.root.join(folder).join(FILE), json).unwrap();
        assert!(load(&f.root, &f.root.join(folder)).is_err(), "{folder}");
    }
    std::fs::create_dir(f.root.join("not a template")).unwrap();
    std::fs::write(f.root.join("loose.txt"), "x").unwrap();
    let listing = list(&f.root);
    assert_eq!(
        (listing.templates, listing.skipped),
        (
            vec![good],
            vec!["escape".into(), "junk".into(), "newer".into()]
        )
    );
}

/// Only a folder straight inside `templates` can be deleted.
#[test]
fn only_a_template_folder_is_deleted() {
    let f = folders();
    let saved = save(&f.root, template("Song", &[])).unwrap();
    for wrong in [
        f.sources.clone(),
        f.root.clone(),
        f.root.join(".."),
        f.root.join("..").join("sources"),
        saved.dir.join("samples"),
        f.root.join("gone"),
    ] {
        assert!(delete(&f.root, &wrong).is_err(), "{}", wrong.display());
    }
    assert!(f.sources.join("kick.wav").is_file());
    delete(&f.root, &saved.dir).unwrap();
    assert!(names(&f.root).is_empty());
}

/// D-196: a linked template, or one with links in it, is never read, and deleting never
/// reaches what a link points at.
#[test]
fn links_are_refused() {
    let f = folders();
    let saved = save(&f.root, template("Song", &[&f.sources.join("kick.wav")])).unwrap();
    let elsewhere = f.sources.join("elsewhere");
    std::fs::rename(&saved.dir, &elsewhere).unwrap();
    link_folder(&elsewhere, &saved.dir);
    assert_eq!(list(&f.root), Listing::default());
    assert!(load(&f.root, &saved.dir).is_err());
    assert!(delete(&f.root, &saved.dir).is_err());
    assert_eq!(names(&elsewhere), ["samples", "template.json"]);

    // A real folder whose samples are elsewhere.
    let half = f.root.join("Half");
    std::fs::create_dir(&half).unwrap();
    std::fs::copy(elsewhere.join(FILE), half.join(FILE)).unwrap();
    link_folder(&elsewhere.join("samples"), &half.join("samples"));
    let error = load(&f.root, &half).unwrap_err();
    assert!(error.contains("links"), "{error}");
    assert_eq!(list(&f.root).skipped, vec!["Half"]);
    delete(&f.root, &half).unwrap();
    assert_eq!(names(&elsewhere.join("samples")), ["kick.wav"]);
}

#[cfg(unix)]
#[test]
fn a_linked_sample_is_refused() {
    let f = folders();
    let kick = f.sources.join("kick.wav");
    let saved = save(&f.root, template("Song", &[&kick])).unwrap();
    let copy = saved.dir.join("samples").join("kick.wav");
    std::fs::remove_file(&copy).unwrap();
    std::os::unix::fs::symlink(&kick, &copy).unwrap();
    assert!(load(&f.root, &saved.dir).is_err());
}
