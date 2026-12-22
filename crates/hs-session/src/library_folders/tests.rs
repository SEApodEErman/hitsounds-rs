use super::*;

/// Every file's path from the root, in the listing's order.
fn paths(listing: &LibraryFolder) -> Vec<String> {
    (0..listing.files.len() as u32)
        .map(|f| {
            let folder = listing.folder_relative(listing.files[f as usize].folder);
            match folder.as_str() {
                "" => listing.file_name(f).to_owned(),
                dir => format!("{dir}/{}", listing.file_name(f)),
            }
        })
        .collect()
}

fn write(root: &Path, files: &[&str]) {
    for f in files {
        let path = root.join(f);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"").unwrap();
    }
}

fn folder(listing: &LibraryFolder, path: &Path) -> u32 {
    match listing.find(path) {
        Some(Entry::Folder(f)) => f,
        other => panic!("{}: {other:?}", path.display()),
    }
}

#[test]
fn lists_audio_recursively_and_sorted() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        &[
            "b.wav",
            "A.ogg",
            "notes.txt",
            "Kicks/k.WAV",
            "Kicks/Deep/sub.flac",
        ],
    );
    std::fs::create_dir_all(root.join("Empty")).unwrap();
    let listed = scan(root);
    assert!(listed.error.is_none());
    assert!(!listed.stopped);
    // D-197: depth first, each folder's own files before its subfolders' files.
    assert_eq!(
        paths(&listed),
        ["A.ogg", "b.wav", "Kicks/k.WAV", "Kicks/Deep/sub.flac"]
    );
    assert_eq!(listed.folders[0].total, 4);
    let kicks = folder(&listed, &root.join("Kicks"));
    assert_eq!(listed.folders[kicks as usize].total, 2);
    // A folder with no audio is listed (the check needs it) with nothing under it.
    let empty = folder(&listed, &root.join("Empty"));
    assert_eq!(listed.folders[empty as usize].total, 0);
}

#[test]
fn subtrees_are_slices_and_children_are_linked() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        &[
            "a/1.wav",
            "a/x/2.wav",
            "a/x/y/3.wav",
            "a/z/4.wav",
            "b/5.wav",
            "6.wav",
        ],
    );
    let listed = scan(root);
    let a = folder(&listed, &root.join("a"));
    let names = |f: u32| -> Vec<&str> {
        listed
            .files_beneath(f)
            .map(|i| listed.file_name(i))
            .collect()
    };
    assert_eq!(names(a), ["1.wav", "2.wav", "3.wav", "4.wav"]);
    let children: Vec<&str> = listed.children(a).map(|c| listed.folder_name(c)).collect();
    assert_eq!(children, ["x", "z"]);
    let end = listed.folders[a as usize].subtree_end;
    let below: Vec<String> = (a + 1..end).map(|f| listed.folder_relative(f)).collect();
    assert_eq!(below, ["a/x", "a/x/y", "a/z"]);
    assert_eq!(names(0).len(), 6);
}

#[test]
fn natural_order_puts_2_before_10() {
    let mut names = vec![
        "electro kick 10.wav",
        "electro kick 2.wav",
        "Electro kick 1.wav",
        "electro kick 20.wav",
        "electro hard kick + hihat 2.wav",
        "breakcore kick 1.wav",
        "kick 02.wav",
        "kick 2.wav",
        "Toms/Phat/t 10.wav",
        "Toms/Phat/t 9.wav",
        "Toms 2/a.wav",
    ];
    names.sort_by_cached_key(|f| natural_key(f));
    assert_eq!(
        names,
        vec![
            "breakcore kick 1.wav",
            "electro hard kick + hihat 2.wav",
            "Electro kick 1.wav",
            "electro kick 2.wav",
            "electro kick 10.wav",
            "electro kick 20.wav",
            "kick 2.wav",
            "kick 02.wav",
            "Toms/Phat/t 9.wav",
            "Toms/Phat/t 10.wav",
            "Toms 2/a.wav",
        ]
    );
}

#[test]
fn natural_cmp_agrees_with_natural_key() {
    let names = [
        "",
        "a",
        "A",
        "a1",
        "a01",
        "a001",
        "a2",
        "a10",
        "a 2",
        "a  2",
        "1",
        "01",
        "10",
        "9a",
        "kick",
        "Kick 2.wav",
        "kick 10.wav",
        "kick02.wav",
        "Ölfass",
        "öl",
        "Éclair",
        "eclair",
        "x٣",
        "日本 3",
        "日本 12",
        "z",
        "_",
        "-",
        "Ab",
        "aB",
        "1.wav",
        "a.wav",
        "18446744073709551616",
        "18446744073709551615",
    ];
    for a in names {
        for b in names {
            assert_eq!(
                natural_cmp(a, b),
                natural_key(a).cmp(&natural_key(b)),
                "{a:?} vs {b:?}"
            );
        }
    }
}

#[test]
fn missing_folder_reports_an_error() {
    let listed = scan(Path::new("this/folder/does/not/exist"));
    assert!(listed.error.is_some());
    assert!(listed.files.is_empty());
    assert_eq!(listed.folders.len(), 1);
}

#[test]
fn skips_dot_folders_and_non_audio() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        &[
            ".git/kick.wav",
            ".hidden/x/snare.wav",
            "keep/hat.wav",
            "keep/readme.md",
        ],
    );
    let listed = scan(root);
    assert_eq!(paths(&listed), ["keep/hat.wav"]);
}

#[cfg(unix)]
#[test]
fn links_inside_the_library_are_not_followed() {
    let dir = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    write(outside.path(), &["far.wav"]);
    write(dir.path(), &["near.wav"]);
    std::os::unix::fs::symlink(outside.path(), dir.path().join("link")).unwrap();
    std::os::unix::fs::symlink(dir.path(), dir.path().join("loop")).unwrap();
    assert_eq!(paths(&scan(dir.path())), ["near.wav"]);
    // The root itself may be a link (D-196).
    let via = outside.path().join("via");
    std::os::unix::fs::symlink(dir.path(), &via).unwrap();
    assert_eq!(paths(&scan(&via)), ["near.wav"]);
}

#[test]
fn find_names_files_and_folders() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, &["Kicks/Deep/sub.wav", "top.wav"]);
    let listed = scan(root);
    assert_eq!(listed.find(root), Some(Entry::Folder(0)));
    let sub = listed.find(&root.join("Kicks/Deep/sub.wav")).unwrap();
    assert_eq!(
        listed.entry_path(sub),
        root.join("Kicks").join("Deep").join("sub.wav")
    );
    assert!(matches!(
        listed.find(&root.join("top.wav")),
        Some(Entry::File(_))
    ));
    assert_eq!(listed.find(&root.join("Kicks/missing.wav")), None);
    assert_eq!(listed.find(Path::new("elsewhere/top.wav")), None);
    if cfg!(windows) {
        // D-165: Windows names ignore case.
        assert!(listed.find(&root.join("kicks/deep/SUB.wav")).is_some());
    }
}

#[test]
fn folded_names_keep_their_own_spans() {
    // D-197: lowercasing changes these names' byte lengths, so `names` and `lower`
    // can't share offsets.
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let decomposed = "Cafe\u{301} kick.wav";
    write(
        root,
        &[
            "İstanbul perc.wav",
            "GROẞ snare.wav",
            decomposed,
            "plain.wav",
        ],
    );
    let listed = scan(root);
    let lower: Vec<&str> = (0..listed.files.len() as u32)
        .map(|f| listed.file_lower(f))
        .collect();
    let names: Vec<&str> = (0..listed.files.len() as u32)
        .map(|f| listed.file_name(f))
        .collect();
    assert!(names.contains(&"İstanbul perc.wav"), "{names:?}");
    assert!(lower.contains(&"i\u{307}stanbul perc.wav"), "{lower:?}");
    assert!(lower.contains(&"groß snare.wav"), "{lower:?}");
    assert!(lower.contains(&"plain.wav"), "{lower:?}");
    // An NFD name is found by an NFC query, as typed on a keyboard.
    let query = fold("CAFÉ");
    assert!(lower.iter().any(|l| l.contains(&query)), "{lower:?}");
}

#[test]
fn a_cancelled_walk_is_marked_stopped() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), &["a/1.wav", "b/2.wav"]);
    let cancel = AtomicBool::new(true);
    let progress = AtomicUsize::new(0);
    let listed = scan_with(
        dir.path(),
        &Control {
            cancel: &cancel,
            progress: &progress,
        },
    );
    assert!(listed.stopped);
    assert!(listed.files.is_empty());
}

#[test]
fn progress_counts_files_as_they_are_listed() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), &["a/1.wav", "b/2.wav", "b/3.wav"]);
    let cancel = AtomicBool::new(false);
    let progress = AtomicUsize::new(0);
    let listed = scan_with(
        dir.path(),
        &Control {
            cancel: &cancel,
            progress: &progress,
        },
    );
    assert_eq!(progress.load(Atomic::Relaxed), listed.files.len());
}

/// [`check`] run well after every folder's time, as on a later start.
fn check_later(
    old: &LibraryFolder,
    written_at: u64,
    force: &[PathBuf],
    control: &Control<'_>,
) -> Checked {
    let latest = old.folders.iter().map(|f| f.modified).max().unwrap_or(0);
    check(
        old,
        written_at,
        latest.max(written_at) + 10 * RACE_WINDOW_NS,
        force,
        control,
    )
}

/// When an index written well after every folder's time would have been written, so
/// no folder is in the race window.
fn settled(listing: &LibraryFolder) -> u64 {
    listing.folders.iter().map(|f| f.modified).max().unwrap() + 10 * RACE_WINDOW_NS
}

#[test]
fn a_check_finds_what_changed() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(
        root,
        &["Kicks/k1.wav", "Kicks/k2.wav", "Snares/s1.wav", "Old/o.wav"],
    );
    let old = scan(root);
    // Folder times only change on a later tick, so step past it.
    std::thread::sleep(std::time::Duration::from_millis(20));
    write(root, &["Kicks/k3.wav", "New/n.wav", "loose.wav"]);
    std::fs::remove_file(root.join("Kicks/k1.wav")).unwrap();
    std::fs::remove_dir_all(root.join("Old")).unwrap();
    let checked = check_later(&old, settled(&old), &[], &Control::none());
    assert!(checked.changed);
    let mut now = paths(&checked.listing);
    now.sort();
    assert_eq!(
        now,
        [
            "Kicks/k2.wav",
            "Kicks/k3.wav",
            "New/n.wav",
            "Snares/s1.wav",
            "loose.wav"
        ]
    );
    // Nothing changed since: the same listing, and no index to write.
    let again = check_later(
        &checked.listing,
        settled(&checked.listing),
        &[],
        &Control::none(),
    );
    assert!(!again.changed);
    assert_eq!(paths(&again.listing), paths(&checked.listing));
}

#[test]
fn a_check_shows_a_case_only_rename() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, &["pack/a.wav"]);
    let old = scan(root);
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::rename(root.join("pack"), root.join("Pack")).unwrap();
    let checked = check_later(&old, settled(&old), &[], &Control::none());
    assert_eq!(paths(&checked.listing), ["Pack/a.wav"]);
}

#[test]
fn a_folder_in_the_race_window_is_read_again() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, &["Kicks/k1.wav"]);
    let mut old = scan(root);
    write(root, &["Kicks/k2.wav"]);
    // As if the file landed in the same clock tick as the scan read the folder.
    let kicks = folder(&old, &root.join("Kicks"));
    let time = modified(&std::fs::metadata(root.join("Kicks")).unwrap());
    old.folders[kicks as usize].modified = time;
    let quiet = settled(&old);
    // Well after the folder's time: trusted, so the new file stays unseen.
    let trusted = check_later(&old, quiet, &[], &Control::none());
    assert_eq!(paths(&trusted.listing), ["Kicks/k1.wav"]);
    // Written within the window: read again, and the index is rewritten.
    let raced = check_later(&old, time + RACE_WINDOW_NS / 2, &[], &Control::none());
    assert_eq!(paths(&raced.listing), ["Kicks/k1.wav", "Kicks/k2.wav"]);
    assert!(raced.changed);
    // A folder something was copied into is read again whatever its time (D-124).
    let forced = check_later(&old, quiet, &[root.join("Kicks")], &Control::none());
    assert_eq!(paths(&forced.listing), ["Kicks/k1.wav", "Kicks/k2.wav"]);
}

#[test]
fn a_folder_dated_in_the_future_never_forces_a_rewrite() {
    // Clock skew, a NAS or an archive's dates: however often the index is rewritten,
    // the folder stays in the race window, so it is read again but not saved again.
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, &["Kicks/k1.wav"]);
    let old = scan(root);
    let newest = old.folders.iter().map(|f| f.modified).max().unwrap();
    // The index and the check both dated at the folders' own time: still in the window.
    let skewed = check(&old, newest, newest, &[], &Control::none());
    assert_eq!(paths(&skewed.listing), ["Kicks/k1.wav"]);
    assert!(!skewed.changed);
    // Once the clock is well past it, one rewrite takes it out of the window.
    let later = check(
        &old,
        newest,
        newest + 2 * RACE_WINDOW_NS,
        &[],
        &Control::none(),
    );
    assert!(later.changed);
}

#[test]
fn every_forced_folder_is_read_again() {
    // Files dropped into two folders while a walk ran: both are refreshed (D-124).
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write(root, &["A/a1.wav", "B/b1.wav"]);
    let mut old = scan(root);
    write(root, &["A/a2.wav", "B/b2.wav"]);
    for name in ["A", "B"] {
        let f = folder(&old, &root.join(name));
        old.folders[f as usize].modified = modified(&std::fs::metadata(root.join(name)).unwrap());
    }
    let quiet = settled(&old);
    let forced = check_later(
        &old,
        quiet,
        &[root.join("A"), root.join("B")],
        &Control::none(),
    );
    assert_eq!(
        paths(&forced.listing),
        ["A/a1.wav", "A/a2.wav", "B/b1.wav", "B/b2.wav"]
    );
}

#[cfg(unix)]
#[test]
fn an_unlistable_library_folder_keeps_its_saved_listing() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("lib");
    write(&root, &["a.wav"]);
    let old = scan(&root);
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o000)).unwrap();
    // Forced, so the library folder itself is read again and fails.
    let checked = check_later(
        &old,
        settled(&old),
        std::slice::from_ref(&root),
        &Control::none(),
    );
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o755)).unwrap();
    if std::fs::read_dir(&root).is_ok() && checked.listing.error.is_none() {
        // Running as root: the folder stayed readable, nothing to check.
        return;
    }
    assert!(checked.listing.error.is_some());
    assert!(
        !checked.changed,
        "an empty listing must not replace the saved one"
    );
}

#[test]
fn a_gone_root_keeps_its_error() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("lib");
    write(&root, &["a.wav"]);
    let old = scan(&root);
    std::fs::remove_dir_all(&root).unwrap();
    let checked = check_later(&old, settled(&old), &[], &Control::none());
    assert!(checked.listing.error.is_some());
    // The index isn't rewritten, so a drive plugged back in opens at once (D-196).
    assert!(!checked.changed);
}

#[test]
fn added_files_never_replace_and_twins_are_not_copied_again() {
    let from = tempfile::tempdir().unwrap();
    let library = tempfile::tempdir().unwrap();
    let kick = from.path().join("kick.wav");
    let other = from.path().join("other").join("kick.wav");
    let notes = from.path().join("notes.txt");
    std::fs::create_dir(other.parent().unwrap()).unwrap();
    std::fs::write(&kick, b"kick one").unwrap();
    std::fs::write(&other, b"kick two").unwrap();
    std::fs::write(&notes, b"not audio").unwrap();
    std::fs::write(library.path().join("kick.wav"), b"already here").unwrap();

    let files = [kick.clone(), other, notes, from.path().join("other")];
    let added = add_files(library.path(), &files).unwrap();
    let first = library.path().join("kick (2).wav");
    let second = library.path().join("kick (3).wav");
    assert_eq!(added.copied, [first.clone(), second.clone()]);
    assert_eq!(added.skipped, 2);
    assert_eq!(
        std::fs::read(library.path().join("kick.wav")).unwrap(),
        b"already here"
    );
    assert_eq!(std::fs::read(&first).unwrap(), b"kick one");
    assert_eq!(std::fs::read(&second).unwrap(), b"kick two");

    // The same files again are found under their numbered names, not copied again.
    let again = add_files(library.path(), &[kick, first.clone()]).unwrap();
    assert_eq!(
        again,
        Added {
            present: vec![first.clone(), first],
            ..Added::default()
        }
    );
}

#[test]
fn a_file_costs_16_bytes_plus_its_names() {
    // D-197: the memory target is under 40 bytes a file plus names.
    assert_eq!(std::mem::size_of::<File>(), 16);
}

/// `cargo test -p hs-session --release -- --ignored a_200k_file_library --nocapture`
/// times large-libraries.md §24.3's targets on a synthetic 200,000-file library with
/// about ten files a folder, written to a temporary folder.
#[test]
#[ignore = "writes 200,000 files; run by hand"]
fn a_200k_file_library_meets_the_targets() {
    use std::time::Instant;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let kinds = [
        "Kick", "Snare", "Hat", "Clap", "Perc", "Cymbal", "FX", "Tom",
    ];
    let mut made = 0;
    'packs: for pack in 0.. {
        for kind in kinds {
            for part in 0..3 {
                let folder = root
                    .join(format!("Producer {} Vol {pack:04}", pack % 9))
                    .join(format!("{kind}s {part}"));
                std::fs::create_dir_all(&folder).unwrap();
                for n in 0..10 {
                    if made == 200_000 {
                        break 'packs;
                    }
                    std::fs::write(
                        folder.join(format!("PK{pack:04} {kind} {part}-{n:02}.wav")),
                        b"",
                    )
                    .unwrap();
                    made += 1;
                }
            }
        }
    }
    let t = Instant::now();
    let listing = scan(root);
    let walk = t.elapsed();
    assert_eq!(listing.files.len(), 200_000);
    let cache = tempfile::tempdir().unwrap();
    let t = Instant::now();
    index::save(cache.path(), &listing, settled(&listing)).unwrap();
    let save = t.elapsed();
    let size = std::fs::metadata(index::path_for(cache.path(), root))
        .unwrap()
        .len();
    let t = Instant::now();
    let (loaded, written_at) = index::load(cache.path(), root).unwrap();
    let load = t.elapsed();
    let t = Instant::now();
    let checked = check_later(&loaded, written_at, &[], &Control::none());
    let check_time = t.elapsed();
    assert!(!checked.changed);
    let heap = listing.files.len() * std::mem::size_of::<File>()
        + listing.folders.len() * std::mem::size_of::<Folder>();
    eprintln!(
        "200,000 files, {} folders: walk {walk:.0?}, index {} KB ({:.1} B/file) saved in \
         {save:.0?}, loaded in {load:.0?}, checked in {check_time:.0?}; tables {:.1} B/file \
         plus names",
        listing.folders.len(),
        size / 1024,
        size as f64 / 200_000.0,
        heap as f64 / 200_000.0,
    );
    assert!(size as f64 / 200_000.0 < 16.0);
}
