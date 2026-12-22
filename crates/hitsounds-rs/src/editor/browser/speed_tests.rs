use super::*;
use hs_session::library_folders::LibraryFolder;
use std::time::Instant;

/// `cargo test -p hitsounds-rs --release -- --ignored a_keystroke_in_a_200k --nocapture`
/// times large-libraries.md §24.3's UI-thread targets: a search keystroke and an
/// Alt+click.
#[test]
#[ignore = "timing; run in release by hand"]
fn a_keystroke_in_a_200k_library_is_quick() {
    let kinds = [
        "Kick", "Snare", "Hat", "Clap", "Perc", "Cymbal", "FX", "Tom",
    ];
    let paths: Vec<String> = (0..200_000)
        .map(|i| {
            let (pack, kind, part, n) = (i / 240, kinds[(i / 30) % 8], (i / 10) % 3, i % 10);
            format!(
                "Producer {} Vol {pack:04}/{kind}s {part}/PK{pack:04} {kind} {part}-{n:02}.wav",
                pack % 9
            )
        })
        .collect();
    let listing = LibraryFolder::from_paths(Path::new("Lib"), paths);
    let mut library = Browser::default();
    library.replace_listing(Some(Arc::new(vec![Arc::new(listing)])));
    let time = |library: &mut Browser, query: &str| {
        library.query = query.to_owned();
        let t = Instant::now();
        library.rebuild();
        (t.elapsed(), library.rows.len())
    };
    // The first search builds the folder paths once; then keystrokes.
    let first = time(&mut library, "k");
    let grow: Vec<_> = ["ki", "kic", "kick", "kick 1"]
        .iter()
        .map(|q| time(&mut library, q))
        .collect();
    let fresh = time(&mut library, "snare");
    let cleared = time(&mut library, "");
    // The library folder starts open: the first Alt+click closes it all, the
    // second opens every folder, listing every row.
    let mut alt = || {
        let t = Instant::now();
        library.toggle(Section::Tree, 0, 0, true);
        (t.elapsed(), library.rows.len())
    };
    let (close_all, open_all) = (alt(), alt());
    eprintln!(
        "first {first:?}, growing {grow:?}, fresh {fresh:?}, cleared {cleared:?}, \
             Alt+click closing {close_all:?}, opening {open_all:?}"
    );
}
