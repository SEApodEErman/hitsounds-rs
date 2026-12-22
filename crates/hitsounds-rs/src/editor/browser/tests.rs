use super::*;
use super::{
    keyboard::{near_offset, row_section},
    listing::{RECENT_SHOWN, spans},
    rows::folder_hint,
};
use hs_session::library_folders::{Entry, LibraryFolder};

fn library(paths: &[&str]) -> Browser {
    let listing =
        LibraryFolder::from_paths(Path::new("Lib"), paths.iter().map(|p| (*p).to_owned()));
    let mut library = Browser::default();
    library.replace_listing(Some(Arc::new(vec![Arc::new(listing)])));
    library.rebuild();
    library
}

fn names(library: &Browser) -> Vec<String> {
    library
        .rows
        .iter()
        .filter_map(|&row| {
            let (root, entry) = library.row_entry(row)?;
            let listing = library.listing(root)?;
            Some(match entry {
                Entry::Folder(f) => format!("{}/", listing.folder_relative(f)),
                Entry::File(f) => listing
                    .file_path(f)
                    .strip_prefix("Lib")
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/"),
            })
        })
        .collect()
}

fn search(library: &mut Browser, query: &str) -> Vec<String> {
    library.query = query.to_owned();
    library.rebuild();
    names(library)
}

/// Sample packs, a loose file and a 12-key kit with a loop beside it (so Keys
/// stays a folder, D-114).
fn packs() -> Browser {
    let notes = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let keys: Vec<String> = notes
        .iter()
        .map(|n| format!("Keys/Grand/Piano_{n}5.wav"))
        .collect();
    let mut paths = vec![
        "Pack A/Kicks/Hard 01.wav",
        "Pack A/Kicks/Soft 02.wav",
        "Pack A/Snares/Hard 01.wav",
        "Pack B/Kicks/Hard 03.wav",
        "Pack B/Deep/Er/Kicks/x.wav",
        "loose kick.wav",
        "Keys/Loops/loop.wav",
    ];
    paths.extend(keys.iter().map(String::as_str));
    library(&paths)
}

#[test]
fn a_word_matches_the_folder_path_or_the_name() {
    let mut library = packs();
    assert_eq!(
        search(&mut library, "kicks hard"),
        ["Pack A/Kicks/Hard 01.wav", "Pack B/Kicks/Hard 03.wav"]
    );
    // A word with `/` spans the folder and the name, as the joined path did.
    assert_eq!(
        search(&mut library, "kicks/hard"),
        ["Pack A/Kicks/Hard 01.wav", "Pack B/Kicks/Hard 03.wav"]
    );
    assert_eq!(
        search(&mut library, "a/kicks/s"),
        ["Pack A/Kicks/Soft 02.wav"]
    );
    assert_eq!(search(&mut library, "LOOSE"), ["loose kick.wav"]);
    assert!(search(&mut library, "nothing here").is_empty());
    // Kits come first and are counted.
    let keys = search(&mut library, "grand");
    assert_eq!(keys[0], "Keys/Grand/");
    assert!(matches!(library.notes[0], Note::Matches(13)));
}

#[test]
fn a_growing_query_narrows_to_the_same_rows_as_a_fresh_search() {
    let mut growing = packs();
    for query in [
        "k", "ki", "kick", "kicks h", "kicks ha", "kxcks", "kicks", "a kicks", "kicks",
    ] {
        let narrowed = search(&mut growing, query);
        let fresh = search(&mut packs(), query);
        assert_eq!(narrowed, fresh, "{query:?}");
    }
}

#[test]
fn folder_filtering_keeps_the_same_files_in_order_as_searching_full_paths() {
    use hs_session::library_folders::fold;

    let mut browser = Browser::default();
    let roots = [
        (
            "One",
            vec![
                "soft.wav",
                "Soft/Kick 1.wav",
                "Soft/Kick 2.wav",
                "Soft/Deep/Clap.wav",
            ],
        ),
        (
            "Two",
            vec![
                "Hard/Soft Kick.wav",
                "Hard/Kit.wav",
                "Cafe\u{301}/Deep/Kick 2.wav",
            ],
        ),
    ];
    let listing: Arc<Libraries> = Arc::new(
        roots
            .into_iter()
            .map(|(root, paths)| {
                Arc::new(LibraryFolder::from_paths(
                    Path::new(root),
                    paths.into_iter().map(str::to_owned),
                ))
            })
            .collect(),
    );
    browser.replace_listing(Some(listing.clone()));
    // Include narrowing, backspacing, words entirely inside a path, and
    // compatible and conflicting requirements on the same filename prefix.
    for query in [
        "s",
        "so",
        "soft",
        "soft k",
        "soft kick",
        "soft kick 2",
        "soft/k",
        "soft/k /ki",
        "/ki soft/k",
        "/ki /cl",
        "ft/deep/c",
        "soft/deep",
        "deep/",
        "/soft",
        "café",
        "CAFÉ/deep/k",
        "k 2.wav",
        "///",
        "wav",
    ] {
        let terms = fold(query);
        let mut expected = Vec::new();
        for (root, library) in listing.iter().enumerate() {
            for file in 0..library.files.len() as u32 {
                let path = library.file_path(file);
                let relative = path.strip_prefix(&library.root).unwrap().to_string_lossy();
                let full = fold(&relative.replace('\\', "/"));
                if terms.split_whitespace().all(|word| full.contains(word)) {
                    expected.push((root as u16, file));
                }
            }
        }
        browser.query = query.to_owned();
        browser.rebuild();
        let actual: Vec<_> = browser
            .rows
            .iter()
            .filter_map(|row| match row {
                Row::Sample { root, file, .. } => Some((*root, *file)),
                _ => None,
            })
            .collect();
        assert_eq!(actual, expected, "{query:?}");
    }
}

#[test]
fn a_search_in_a_folder_stays_in_it() {
    let mut library = packs();
    library.scope = Some(Path::new("Lib").join("Pack A"));
    assert_eq!(
        search(&mut library, "hard"),
        ["Pack A/Kicks/Hard 01.wav", "Pack A/Snares/Hard 01.wav"]
    );
    // With no words, the chip lists everything in the folder.
    assert_eq!(search(&mut library, "").len(), 3);
    // Kits outside the folder are left out; inside it, they are found.
    assert!(search(&mut library, "grand").is_empty());
    library.scope = Some(Path::new("Lib").join("Keys"));
    assert_eq!(search(&mut library, "grand")[0], "Keys/Grand/");
}

#[test]
fn recent_shows_eight_then_all_and_skips_what_is_gone() {
    let files: Vec<String> = (1..=12).map(|n| format!("Pack/{n}.wav")).collect();
    let paths: Vec<&str> = files.iter().map(String::as_str).collect();
    let mut library = library(&paths);
    library.recent = (1..=12)
        .rev()
        .map(|n| Path::new("Lib").join("Pack").join(format!("{n}.wav")))
        .chain([
            Path::new("Lib").join("gone.wav"),
            Path::new("Lib").join("Pack"),
        ])
        .collect();
    library.rebuild();
    let recent = |library: &Browser| {
        library
            .rows
            .iter()
            .filter(|row| row_section(**row) == Some(Section::Recent))
            .count()
    };
    assert!(matches!(library.rows[0], Row::Header(Head::Recent)));
    assert_eq!(recent(&library), RECENT_SHOWN);
    assert!(library.rows.iter().any(|row| matches!(row, Row::More(12))));
    library.recent_all = true;
    library.rebuild();
    // The missing file and the plain folder (not a kit) aren't listed.
    assert_eq!(recent(&library), 12);
    assert!(!library.rows.iter().any(|row| matches!(row, Row::More(_))));
    assert_eq!(names(&library)[0], "Pack/12.wav");
}

#[test]
fn a_favourite_folder_opens_apart_from_the_tree() {
    let mut library = packs();
    library.set_favourites(vec![Path::new("Lib").join("Pack A")]);
    library.rebuild();
    let Some(Row::Folder {
        root,
        folder,
        section,
        ..
    }) = library
        .rows
        .iter()
        .copied()
        .find(|row| row_section(*row) == Some(Section::Favourite(0)))
    else {
        panic!("no favourite row: {:?}", library.rows);
    };
    library.toggle(section, root, folder, false);
    let rows = names(&library);
    assert!(rows.contains(&"Pack A/Kicks/".to_owned()), "{rows:?}");
    // The tree's own Pack A stays closed.
    assert!(!library.expanded.contains(&(Section::Tree, root, folder)));
    // A sample in both places is two widgets with two ids.
    let ids: HashSet<Id> = library
        .rows
        .iter()
        .filter_map(|&row| match row {
            Row::Folder {
                section,
                root,
                folder,
                ..
            } => Some(Id::new(("browser-folder", section, root, folder))),
            _ => None,
        })
        .collect();
    assert_eq!(
        ids.len(),
        library
            .rows
            .iter()
            .filter(|r| matches!(r, Row::Folder { .. }))
            .count()
    );
}

#[test]
fn a_favourite_keeps_its_open_folders_when_another_goes() {
    let mut library = packs();
    let a = Path::new("Lib").join("Pack A");
    let b = Path::new("Lib").join("Pack B");
    library.set_favourites(vec![a.clone(), b.clone()]);
    library.rebuild();
    let favourite = |library: &Browser, name: &str| {
        library.rows.iter().copied().find(|&row| {
            matches!(row_section(row), Some(Section::Favourite(_)))
                && library.row_path(row).is_some_and(|p| p.ends_with(name))
        })
    };
    let Some(Row::Folder {
        root,
        folder,
        section,
        ..
    }) = favourite(&library, "Pack B")
    else {
        panic!("Pack B is a favourite");
    };
    library.toggle(section, root, folder, false);
    assert!(names(&library).contains(&"Pack B/Kicks/".to_owned()));
    // Pack A stops being a favourite: Pack B keeps its token and stays open.
    library.set_favourites(vec![b]);
    library.rebuild();
    assert!(names(&library).contains(&"Pack B/Kicks/".to_owned()));
}

#[cfg(windows)]
#[test]
fn a_favourite_is_found_whatever_its_case_on_windows() {
    // D-165: the settings compare paths ignoring case on Windows; so does the star.
    let mut library = packs();
    library.set_favourites(vec![Path::new("lib").join("pack a")]);
    assert!(library.is_favourite(&Path::new("Lib").join("Pack A")));
}

#[test]
fn alt_click_opens_a_whole_subtree_and_collapse_all_closes_it() {
    let mut library = packs();
    let Some((root, Entry::Folder(pack))) = library.find(&Path::new("Lib").join("Pack B")) else {
        panic!("Pack B");
    };
    library.toggle(Section::Tree, root, pack, true);
    let rows = names(&library);
    assert!(
        rows.contains(&"Pack B/Deep/Er/Kicks/x.wav".to_owned()),
        "{rows:?}"
    );
    library.collapse_all();
    assert_eq!(
        names(&library),
        ["/", "Keys/", "loose kick.wav", "Pack A/", "Pack B/"]
    );
}

#[test]
fn the_arrows_reach_folders_and_samples_and_only_samples_are_heard() {
    let mut library = library(&["a/1.wav", "2.wav"]);
    let mut heard = Vec::new();
    let mut emit = |intent: Intent| {
        if let Intent::Job(Job::AuditionFile(path)) = intent {
            heard.push(path);
        }
    };
    // The library folder, `2.wav` (numbers sort first), then the closed `a`.
    library.step(1, false, &mut emit);
    assert_eq!(library.selected.as_ref().unwrap().path, Path::new("Lib"));
    library.step(1, false, &mut emit);
    library.step(1, false, &mut emit);
    assert_eq!(
        library.selected.as_ref().unwrap().path,
        Path::new("Lib").join("a")
    );
    assert_eq!(heard, [Path::new("Lib").join("2.wav")]);
}

#[test]
fn a_library_folder_that_is_a_kit_is_found_by_its_own_name() {
    let notes = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let root = Path::new("Kits").join("Grand Piano");
    let listing = LibraryFolder::from_paths(&root, notes.iter().map(|n| format!("Piano_{n}5.wav")));
    assert_eq!(listing.kits.first().map(|kit| kit.folder), Some(0));
    let mut library = Browser::default();
    library.replace_listing(Some(Arc::new(vec![Arc::new(listing)])));
    library.query = "grand".to_owned();
    library.rebuild();
    assert!(
        matches!(
            library.rows.get(1),
            Some(Row::Folder {
                folder: 0,
                found: true,
                ..
            })
        ),
        "{:?}",
        library.rows
    );
}

#[test]
fn collapse_all_closes_favourite_folders_too() {
    let mut library = packs();
    library.set_favourites(vec![Path::new("Lib").join("Pack A")]);
    library.rebuild();
    let Some(Row::Folder {
        root,
        folder,
        section,
        ..
    }) = library
        .rows
        .iter()
        .copied()
        .find(|row| row_section(*row) == Some(Section::Favourite(0)))
    else {
        panic!("no favourite row: {:?}", library.rows);
    };
    library.toggle(section, root, folder, false);
    assert!(names(&library).contains(&"Pack A/Kicks/".to_owned()));
    library.collapse_all();
    assert!(!names(&library).contains(&"Pack A/Kicks/".to_owned()));
}

#[test]
fn the_arrows_scroll_only_as_far_as_they_must() {
    let view = 10.0 * ROW;
    // In view: left alone. Above: brought to the top. Below: to the bottom.
    assert_eq!(near_offset(5, 0.0, view), None);
    assert_eq!(near_offset(2, 4.0 * ROW, view), Some(2.0 * ROW));
    assert_eq!(near_offset(10, 0.0, view), Some(ROW));
    let mut library = library(&["a/1.wav", "2.wav"]);
    library.step(1, false, &mut |_| {});
    assert_eq!(library.reveal, Some(Reveal::Near(0)));
    // *Show in folder* jumps, so it centres.
    library.show_file(Path::new("Lib").join("a").join("1.wav"));
    assert!(matches!(library.reveal, Some(Reveal::Centre(_))));
}

#[test]
fn the_arrows_and_show_in_folder_move_where_ctrl_v_pastes() {
    // D-124: into a folder row, beside a sample.
    let mut library = library(&["a/1.wav", "2.wav"]);
    let mut emit = |_| {};
    library.step(1, false, &mut emit);
    library.step(1, false, &mut emit);
    assert_eq!(library.folder.as_deref(), Some(Path::new("Lib")), "2.wav");
    library.step(1, false, &mut emit);
    assert_eq!(library.folder, Some(Path::new("Lib").join("a")));
    library.step(-1, false, &mut emit);
    // *Show in folder* on a folder pastes into it, as a click on it would.
    library.show_file(Path::new("Lib").join("a"));
    assert_eq!(library.folder, Some(Path::new("Lib").join("a")));
}

#[cfg(windows)]
#[test]
fn ctrl_v_finds_its_library_folder_whatever_the_case_on_windows() {
    // D-165: the host's rules, as everywhere else paths are compared.
    let library = Browser {
        folder: Some(Path::new("lib").join("pack")),
        ..Browser::default()
    };
    let roots = [PathBuf::from("Lib"), PathBuf::from("Other")];
    assert_eq!(
        library.paste_target(&roots),
        Some(Path::new("lib").join("pack"))
    );
}

#[test]
fn a_row_in_a_nested_library_folder_stays_selected_in_it() {
    let outer = LibraryFolder::from_paths(Path::new("Lib"), ["Pack/Kicks/k.wav".to_owned()]);
    let inner =
        LibraryFolder::from_paths(&Path::new("Lib").join("Pack"), ["Kicks/k.wav".to_owned()]);
    let mut library = Browser::default();
    library.replace_listing(Some(Arc::new(vec![Arc::new(outer), Arc::new(inner)])));
    library.rebuild();
    // The outer Pack is closed; the inner library folder's Kicks is listed.
    let kicks = library
        .rows
        .iter()
        .position(|&row| matches!(row, Row::Folder { root: 1, folder, .. } if folder != 0))
        .expect("the inner Kicks row");
    library.select_row(kicks);
    let Row::Folder {
        root,
        folder,
        section,
        ..
    } = library.rows[kicks]
    else {
        unreachable!()
    };
    library.toggle(section, root, folder, false);
    let at = library.selected_row.expect("still selected");
    assert!(
        matches!(library.rows[at], Row::Folder { root: 1, .. }),
        "{:?}",
        library.rows[at]
    );
}

#[test]
fn rows_stay_small() {
    // D-197: a row is indexes, so 200,000 results stay cheap.
    assert!(
        std::mem::size_of::<Row>() <= 16,
        "{}",
        std::mem::size_of::<Row>()
    );
}

#[test]
fn a_long_folder_path_is_cut_in_the_middle() {
    let listing = LibraryFolder::from_paths(Path::new("L"), ["a/b/c/d/x.wav".to_owned()]);
    let folder = listing.files[0].folder;
    assert_eq!(folder_hint(&listing, folder), "a/…/d");
    let short = LibraryFolder::from_paths(Path::new("L"), ["a/b/x.wav".to_owned()]);
    assert_eq!(folder_hint(&short, short.files[0].folder), "a/b");
    let long = LibraryFolder::from_paths(
        Path::new("L"),
        ["Producer Name Here Vol 000/Snares Hard/x.wav".to_owned()],
    );
    assert_eq!(
        folder_hint(&long, long.files[0].folder),
        "Producer Name…00/Snares Hard"
    );
    assert!(spans("pack/kicks", "hard.wav", "kicks/ha"));
    assert!(spans("pack/kicks", "hard.wav", "ks/hard"));
    assert!(!spans("pack/kicks", "hard.wav", "pack/hard"));
}
