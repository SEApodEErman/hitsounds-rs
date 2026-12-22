//! Release timings for search and expansion in a 200,000-file Browser (D-197).

use super::*;
use hs_session::library_folders::LibraryFolder;
use std::time::{Duration, Instant};

fn sample_packs() -> Arc<Libraries> {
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
    Arc::new(vec![Arc::new(listing)])
}

fn time(library: &mut Browser, query: &str, matches: usize) -> Duration {
    library.query = query.to_owned();
    let t = Instant::now();
    library.rebuild();
    let elapsed = t.elapsed();
    // A nonempty result has a count row above it (D-198).
    assert_eq!(
        library.rows.len(),
        matches + usize::from(matches > 0),
        "{query:?}"
    );
    elapsed
}

/// `cargo test -p hitsounds-rs --release -- --ignored speed_tests --nocapture --test-threads=1`
/// times large-libraries.md §24.3's UI-thread targets. Every filename starts with
/// PK, so the first 'k' exercises the cost of listing every result.
#[test]
#[ignore = "timing; run in release by hand"]
fn a_keystroke_in_a_200k_library_is_quick() {
    let mut library = Browser::default();
    library.replace_listing(Some(sample_packs()));
    let first = time(&mut library, "k", 200_000);
    let capacity = library.rows.capacity();
    let grow = ["ki", "kic", "kick"].map(|q| time(&mut library, q, 25_020));
    let multi = time(&mut library, "kick 1", 15_588);
    let fresh = time(&mut library, "snare", 25_020);
    library.query.clear();
    let t = Instant::now();
    library.rebuild();
    let cleared = t.elapsed();
    // The library folder starts open: the first Alt+click closes it all, the
    // second opens every folder, listing every row.
    let mut alt = || {
        let t = Instant::now();
        library.toggle(Section::Tree, 0, 0, true);
        (t.elapsed(), library.rows.len())
    };
    let (close_all, open_all) = (alt(), alt());
    assert_eq!(open_all.1, 220_835);
    assert_eq!(
        library.rows.capacity(),
        capacity,
        "expanding reallocated the rows"
    );
    eprintln!(
        "first {first:?}, growing {grow:?}, multi-word {multi:?}, fresh {fresh:?}, cleared {cleared:?}, \
             Alt+click closing {close_all:?}, opening {open_all:?}"
    );
}

#[test]
#[ignore = "timing; run in release by hand"]
fn first_search_after_loading_a_200k_library() {
    let listing = sample_packs();
    let scope = Path::new("Lib").join("Producer 0 Vol 0000");
    for (query, scoped, matches) in [
        ("k", false, 200_000),
        ("kick", false, 25_020),
        ("snare", false, 25_020),
        ("zzzz", false, 0),
        ("kick 1", false, 15_588),
        ("s 0/pk", false, 66_670),
        ("kick", true, 30),
        ("kicks 0/pk", true, 10),
    ] {
        let mut samples = [Duration::ZERO; 21];
        for sample in &mut samples {
            // Show the tree first as the editor does, with no cached search paths
            // or previous results. Building the disk listing is outside the budget.
            let mut library = Browser::default();
            library.replace_listing(Some(listing.clone()));
            library.rebuild();
            library.scope = scoped.then(|| scope.clone());
            *sample = time(&mut library, query, matches);
        }
        samples.sort_unstable();
        eprintln!(
            "first {query:?}, scoped={scoped}, {matches} matches, median {:.2?}, p95 {:.2?}",
            samples[10], samples[19]
        );
    }
}
