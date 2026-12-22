use super::*;
use crate::library_folders::{Entry, scan};

/// A listing made in memory: `paths` are `/`-separated files, `dirs` extra folders
/// with nothing in them. Folders come out depth first in natural order, as a walk
/// would list them.
fn synthetic(root: &Path, paths: &[String], dirs: &[&str]) -> LibraryFolder {
    #[derive(Default)]
    struct Node {
        dirs: std::collections::BTreeMap<String, Node>,
        files: Vec<String>,
    }
    let mut top = Node::default();
    let mut insert = |path: &str, file: bool| {
        let mut node = &mut top;
        let parts: Vec<&str> = path.split('/').collect();
        let (dirs, last) = if file {
            (&parts[..parts.len() - 1], parts.last().copied())
        } else {
            (&parts[..], None)
        };
        for part in dirs {
            node = node.dirs.entry((*part).to_owned()).or_default();
        }
        if let Some(name) = last {
            node.files.push(name.to_owned());
        }
    };
    for path in paths {
        insert(path, true);
    }
    for dir in dirs {
        insert(dir, false);
    }
    fn add(tables: &mut Tables, node: &mut Node, index: u32, time: &mut u64) {
        node.files
            .sort_by(|a, b| crate::library_folders::natural_order(a, b));
        for name in &node.files {
            assert!(tables.push_file(index, name));
        }
        let mut names: Vec<String> = node.dirs.keys().cloned().collect();
        names.sort_by(|a, b| crate::library_folders::natural_order(a, b));
        for name in names {
            let child = tables.push_folder(index, &name).unwrap();
            *time += 1_000_000_007;
            tables.set_modified(child, *time);
            add(tables, node.dirs.get_mut(&name).unwrap(), child, time);
        }
    }
    let mut tables = Tables::default();
    let top_index = tables.push_folder(NONE, "").unwrap();
    tables.set_modified(top_index, 1_700_000_000_000_000_000);
    let mut time = 1_700_000_000_000_000_000;
    add(&mut tables, &mut top, top_index, &mut time);
    tables.finish(root, None, false)
}

fn same(a: &LibraryFolder, b: &LibraryFolder) {
    assert!(a.same_as(b));
    assert_eq!(a.kits, b.kits);
    for f in 0..a.folders.len() as u32 {
        assert_eq!(a.folder_lower(f), b.folder_lower(f));
        assert_eq!(
            a.folders[f as usize].subtree_end,
            b.folders[f as usize].subtree_end
        );
        assert_eq!(a.folders[f as usize].total, b.folders[f as usize].total);
    }
}

#[test]
fn an_index_round_trips() {
    let root = Path::new("Library");
    let mut files: Vec<String> = [
        "loose.wav",
        "Pack 001/Kicks/PK001 Kick Hard 001.wav",
        "Pack 001/Kicks/PK001 Kick Hard 002.wav",
        "Pack 001/Kicks/PK001 Kick Hard 010.wav",
        "Pack 001/Snares/日本 スネア 1.wav",
        "Pack 001/Snares/日本 スネア 2.wav",
        "Pack 001/Snares/Ölfass.wav",
        "Pack 001/Snares/İstanbul.wav",
        "a/b/c/d/e/f/g/deep.wav",
    ]
    .map(String::from)
    .to_vec();
    files.extend((1..=12).map(|k| {
        let note = [
            "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
        ][k - 1];
        format!("Keys/Grand/Piano_{note}5.wav")
    }));
    let listing = synthetic(root, &files, &["Empty", "Pack 001/Presets"]);
    assert!(!listing.kits.is_empty());
    let bytes = encode(&listing, 42);
    let (back, written_at) = decode(&bytes, root).expect("decodes");
    assert_eq!(written_at, 42);
    same(&listing, &back);
}

#[test]
fn a_real_scan_round_trips_through_a_file() {
    let library = tempfile::tempdir().unwrap();
    let cache = tempfile::tempdir().unwrap();
    for f in ["a/1.wav", "a/2.wav", "b/c/3.ogg", "4.flac"] {
        let path = library.path().join(f);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"").unwrap();
    }
    std::fs::create_dir(library.path().join("empty")).unwrap();
    let listing = scan(library.path());
    save(cache.path(), &listing, 7).unwrap();
    let (back, written_at) = load(cache.path(), library.path()).expect("loads");
    assert_eq!(written_at, 7);
    same(&listing, &back);
    assert!(back.find(&library.path().join("b/c/3.ogg")).is_some());
    // Only the index is in the folder: the temporary file was renamed over it.
    let names: Vec<_> = std::fs::read_dir(cache.path()).unwrap().collect();
    assert_eq!(names.len(), 1);
    forget(cache.path(), library.path());
    assert!(load(cache.path(), library.path()).is_none());
}

#[test]
fn a_stopped_listing_is_never_saved() {
    let cache = tempfile::tempdir().unwrap();
    let mut listing = synthetic(Path::new("L"), &["a.wav".into()], &[]);
    listing.stopped = true;
    save(cache.path(), &listing, 1).unwrap();
    assert!(load(cache.path(), Path::new("L")).is_none());
}

#[test]
fn a_sweep_keeps_only_indexes_of_library_folders() {
    let cache = tempfile::tempdir().unwrap();
    let keep = Path::new("Kept");
    let gone = Path::new("Gone");
    save(cache.path(), &synthetic(keep, &["a.wav".into()], &[]), 1).unwrap();
    save(cache.path(), &synthetic(gone, &["a.wav".into()], &[]), 1).unwrap();
    let other = cache.path().join("notes.txt");
    std::fs::write(&other, b"not an index").unwrap();
    // An index written after the sweep started (a folder added meanwhile) stays.
    let started = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    sweep(cache.path(), &[keep.to_path_buf()], started);
    assert!(load(cache.path(), gone).is_some());
    sweep(
        cache.path(),
        &[keep.to_path_buf()],
        std::time::SystemTime::now() + std::time::Duration::from_secs(1),
    );
    assert!(load(cache.path(), keep).is_some());
    assert!(load(cache.path(), gone).is_none());
    assert!(other.exists());
}

#[test]
fn a_trailing_separator_names_the_same_index() {
    let dir = Path::new("cache");
    let sep = std::path::MAIN_SEPARATOR;
    assert_eq!(
        path_for(dir, Path::new("Samples")),
        path_for(dir, Path::new(&format!("Samples{sep}")))
    );
    assert_ne!(
        path_for(dir, Path::new("Samples")),
        path_for(dir, Path::new("Samples 2"))
    );
}

#[test]
fn an_index_loads_whatever_its_trailing_separator() {
    // D-196: `Samples` and `Samples\` share one file, so they must also accept it.
    let sep = std::path::MAIN_SEPARATOR;
    let with = std::path::PathBuf::from(format!("Samples{sep}"));
    let listing = synthetic(&with, &["a.wav".into()], &[]);
    let bytes = encode(&listing, 1);
    assert!(decode(&bytes, Path::new("Samples")).is_some());
    assert!(decode(&bytes, &with).is_some());
}

#[test]
fn a_crafted_index_cannot_ask_for_gigabytes() {
    // D-130: one long name, then thousands of records that repeat it in four bytes
    // each. Front coding would turn a small file into gigabytes of names.
    let long = "a".repeat(60_000) + ".wav";
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    varint(&mut out, 1);
    out.extend_from_slice(b"L");
    varint(&mut out, 1);
    varint(&mut out, 1);
    // The root holds every file.
    varint(&mut out, 0);
    front_coded(&mut out, "", "");
    varint(&mut out, 5);
    let repeats = 50_000u64;
    varint(&mut out, repeats + 1);
    front_coded(&mut out, "", &long);
    for _ in 0..repeats {
        varint(&mut out, long.len() as u64);
        varint(&mut out, 0);
    }
    let crc = crc32fast::hash(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    // About 250 KB that would decode to 3 GB of names: refused.
    assert!(out.len() < 300_000);
    assert!(decode(&out, Path::new("L")).is_none());
}

#[test]
fn every_damaged_index_is_thrown_away() {
    let root = Path::new("Library");
    let listing = synthetic(
        root,
        &["a/1.wav".into(), "a/2.wav".into(), "b.wav".into()],
        &[],
    );
    let good = encode(&listing, 9);
    assert!(decode(&good, root).is_some());
    let resealed = |mut body: Vec<u8>| {
        body.truncate(body.len().saturating_sub(4));
        let crc = crc32fast::hash(&body);
        body.extend_from_slice(&crc.to_le_bytes());
        body
    };
    // A bad CRC.
    let mut flipped = good.clone();
    let last = flipped.len() - 5;
    flipped[last] ^= 0x40;
    assert!(decode(&flipped, root).is_none());
    // Bad magic and version, even with a matching CRC.
    let mut magic = good.clone();
    magic[0] = b'X';
    assert!(decode(&resealed(magic), root).is_none());
    let mut version = good.clone();
    version[4] = 2;
    assert!(decode(&resealed(version), root).is_none());
    // Another library folder's index.
    assert!(decode(&good, Path::new("Elsewhere")).is_none());
    // Cut short anywhere.
    for len in 0..good.len() {
        assert!(decode(&good[..len], root).is_none(), "{len}");
        assert!(
            decode(&resealed(good[..len].to_vec()), root).is_none(),
            "{len}"
        );
    }
}

/// An index body written by hand: `folders` as (parent + 1, name, file count), then
/// `files` in order, none front-coded.
fn crafted(root: &str, folders: &[(u64, &str, u64)], files: &[&str]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    varint(&mut out, root.len() as u64);
    out.extend_from_slice(root.as_bytes());
    varint(&mut out, 1);
    varint(&mut out, folders.len() as u64);
    for (parent, name, count) in folders {
        varint(&mut out, *parent);
        front_coded(&mut out, "", name);
        varint(&mut out, 5);
        varint(&mut out, *count);
    }
    for name in files {
        front_coded(&mut out, "", name);
    }
    let crc = crc32fast::hash(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    out
}

#[test]
fn crafted_indexes_are_checked_before_use() {
    let root = Path::new("L");
    let fine = crafted(
        "L",
        &[(0, "", 0), (1, "a", 1), (2, "b", 0), (1, "c", 0)],
        &["x.wav"],
    );
    let (listing, _) = decode(&fine, root).expect("a sound index");
    assert!(matches!(
        listing.find(Path::new("L/a/x.wav")),
        Some(Entry::File(_))
    ));
    // A parent after its child.
    assert!(
        decode(
            &crafted("L", &[(0, "", 0), (3, "a", 0), (1, "b", 0)], &[]),
            root
        )
        .is_none()
    );
    // A parent that is no longer open (not depth first): c's parent a was closed by b.
    let closed = crafted(
        "L",
        &[(0, "", 0), (1, "a", 0), (1, "b", 0), (2, "c", 0)],
        &[],
    );
    assert!(decode(&closed, root).is_none());
    // The root with a parent, or a folder with none.
    assert!(decode(&crafted("L", &[(1, "", 0)], &[]), root).is_none());
    assert!(decode(&crafted("L", &[(0, "", 0), (0, "a", 0)], &[]), root).is_none());
    // Names that could step outside the library or be two entries.
    for bad in ["..", ".", "a/b", "a\\b", "nul\0", ""] {
        let folder = crafted("L", &[(0, "", 0), (1, bad, 0)], &[]);
        assert!(decode(&folder, root).is_none(), "folder {bad:?}");
        let file = crafted("L", &[(0, "", 1)], &[bad]);
        assert!(decode(&file, root).is_none(), "file {bad:?}");
    }
    // More files than the bytes could hold.
    assert!(decode(&crafted("L", &[(0, "", u64::MAX)], &[]), root).is_none());
    assert!(decode(&crafted("L", &[(0, "", 1_000_000)], &["a.wav"]), root).is_none());
}

#[test]
fn an_index_costs_under_16_bytes_a_file() {
    // D-196's budget, on 20,000 files named the way sample packs name them.
    let kinds = [
        "Kick", "Snare", "Hat", "Clap", "Perc", "Cymbal", "FX", "Tom",
    ];
    let moods = ["Hard", "Soft", "Punchy", "Dry", "Wet"];
    let mut files = Vec::new();
    'packs: for pack in 0.. {
        for kind in kinds {
            for n in 0..30 {
                if files.len() == 20_000 {
                    break 'packs;
                }
                let mood = moods[n % moods.len()];
                files.push(format!(
                    "Producer {} Vol {}/{kind}s/PK{pack:03} {kind} {mood} {n:03}.wav",
                    pack % 9,
                    pack
                ));
            }
        }
    }
    let listing = synthetic(Path::new("Library"), &files, &["Producer 0 Vol 0/MIDI"]);
    let bytes = encode(&listing, 1);
    let per_file = bytes.len() as f64 / files.len() as f64;
    assert!(per_file < 16.0, "{per_file:.1} bytes a file");
}
