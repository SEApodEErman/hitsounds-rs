# Roadmap: Large sample libraries

Index: [roadmap.md](../roadmap.md) · Decisions: [decisions/large-libraries.md](../decisions/large-libraries.md) · Spec: [design/large-libraries.md](../design/large-libraries.md)

For a tester whose library holds more than 20,000 samples (D-195 to D-199). Built on
`main` on 2026-12-19, not pushed; the hand checks below remain.

## 1. Listing model (D-197)

- [x] `hs_session::library_folders::LibraryFolder` is the depth-first folder table: sibling
  links, `subtree_end`, separate `name` and `lower` spans, NFC-normalized `lower`, file
  ranges, `total`, `stopped`. The walk sorts each folder as it reads it. It skips `.`
  folders, Hidden+System folders on Windows and non-UTF-8 names, reads each folder's
  time before its entries, and follows a link only at the root. `MAX_FILES` is gone.
- [x] An allocation-free `natural_cmp` that agrees with `natural_key`.
- [x] `keysounds::kit_folders` reads stems from the folder table and ignores folders
  with no audio (D-114); `KitFolder::folder` is its folder index.
- [x] Browser rows are compact indexes with a section, notes in a side list, expanded
  state as a set of (section, library folder, folder index) carried over by path.
  Every folder row shows its `total`; folders with no audio stay hidden.
- [x] Search: words match the folder path or the name, words with `/` span both,
  narrowing per D-197, kits first and counted, no `MAX_RESULTS`, a count row.
  `browser-limit` and `browser-truncated` are gone from every locale.
- [x] Tests: natural order, `natural_cmp` against `natural_key`, totals and subtree
  slices, search across path and name and `/`, narrowing against fresh searches (with an
  edit mid-word), `İ`/`ẞ` and NFD names, the existing kit tests unchanged, skipped
  folders, links not followed (Unix), the 16-byte `File`.

## 2. Scanner and wiring (D-195)

- [x] `library_scanner::Scanner`, polled each frame: a thread per library folder's walk or
  check, `sync`/`rescan`/`refresh`/`stop`, a live count, repaint requests,
  cancellation every 256 entries.
- [x] The app writes the listings and states into `state.library` and
  `state.library_status` each frame. `Job::ScanLibrary`, `Busy::ScanningLibrary` and
  `busy-scanning-library` are gone.
- [x] *Add library folder* asks first for a drive root (no parent, or `/Volumes/<name>`)
  or the home folder, each with its own wording (`Outcome::ConfirmLibrary`,
  `Job::AddLibraryFolder`).
- [x] `Outcome::LibraryAdded` carries the folder; `refresh` updates every library
  folder it is under, runs kit detection, and never saves a stopped listing.
- [x] Folder rows show *Scanning… N files* with Stop, *Stopped at N files* with Resume,
  *Checking…*, and errors as before.
- [x] The header Rescan button is always enabled; a library folder's menu has *Rescan
  this folder* and *Remove from library*; the palette has *Rescan library*.
- [x] Tests: scan, save and load on the next start; refresh of nested library folders
  from a canonical path; a stopped scan keeps its files and saves nothing; a removed
  folder loses its index.

## 3. Saved index (D-196)

- [x] `hs_session::library_folders::index`: `HSLX` v1 with the root record, front coding,
  varints and CRC-32, named by SHA-256 of the host key without a trailing separator,
  written through `NamedTempFile::persist` in `<local app data>/library`.
- [x] Hardened reads: CRC first, counts bounded by length, parents before children
  (depth-first checked), clean names.
- [x] The check: every folder's time, re-reads of changed and race-window folders, new
  subfolders walked, gone ones and links dropped, exact names; rewritten only on a
  change.
- [x] Index deleted when its folder is removed; a sweep at start deletes stray `*.idx`.
- [x] Tests: round trips (shared prefixes, multi-byte names, empty folders, deep
  nesting, files in the root), every damaged and crafted input, a check that finds
  added, removed and renamed files and folders and a pack dropped into the root, the
  race window, and the size budget (20,000 files under 16 bytes a file).

## 4. Finding a sample (D-198)

- [x] `AppSettings::library_recent` (30, newest first, library paths only), filled by
  `UseSample`, `UseSampleWhole`, `NewChannels`, `UseKit`, `MidiSample` and `MidiKit`;
  Recent shows 8 until *Show all*, is resolved in memory, and has *Remove from Recent*
  and *Clear Recent*.
- [x] `AppSettings::library_favourites`, the right-click items, the star after a name,
  and favourite folders opening apart from the tree. Neither list joins
  `network_trust()`.
- [x] Recent and Favourites collapse and hide during a search; row IDs are salted by
  section.
- [x] *Search in this folder* (menu, or Ctrl/Cmd+F with a folder selected), the chip,
  Backspace and ✕ to clear it.
- [x] Results show their folder path, dimmed and cut in the middle; the full path on
  hover.
- [x] *Show in folder*, and *Show in File Explorer / Finder / the file manager*.
- [x] *Collapse all*, and Alt/Option+click for a whole subtree.
- [x] Keyboard: folders selectable, Up and Down through every row, Left and Right only
  while the Browser has the focus (the app skips its D-174 seek then), Enter, an action
  bar per selection.
- [x] Strings in all six locales with plurals and per-OS names; the help line cut to
  one sentence and gestures moved to the hint bar (D-198 (11)).
- [x] Tests: Recent order, limit and hiding, favourites apart from the tree, no ID
  clash, the scoped search with kits, Alt+click and Collapse all, the arrows, and the
  keyboard in the real Browser.

## 5. Long paths (D-199)

- [x] The Windows manifest declares `longPathAware` and `asInvoker`; the app starts
  with it.

## Second review (2026-12-20)

- [x] A click on a row gives it the keyboard (the arrows did nothing after a click).
- [x] The whole-drive question is `Dialog::ConfirmLibrary`: nothing acts behind it, and
  closing it returns to the dialog it came from.
- [x] A library folder that can't be listed during a check keeps its index and shows
  its error.
- [x] Index: the root ignores a trailing separator; decoded names are capped (64 times
  the file, at least 1 MiB); no copy of every folder name while decoding.
- [x] Scanner: every queued refresh runs; writes and deletes share a lock and a
  cancelled walk never saves; the sweep spares newer indexes; a damaged index shows as
  a scan with its count and Stop; no file check on the UI thread.
- [x] Browser: kits in Recent and results (no arrow, double-click, *Remove from
  Recent*), Recent and Favourites collapse kept, favourites by host key with stable
  tokens, nested library folders keep their open folders, the action bar reads the
  selected row, Ctrl+F only when nothing is over the Browser, a kit library folder
  shows its scan, kit folders take drops.
- [x] Smaller: a MIDI kit joins Recent only once taken; the confirmation shows a plain
  path and resolves the home folder; revealing a gone sample says the file is gone; the
  check stops at once and skips folders swapped for links.
- [x] Tests: forced refreshes of two folders, an unlistable root (Unix), the trailing
  separator, the decode cap, the sweep's age rule, queued refreshes, the dialog's
  return, Recent kits, favourites' tokens and case, the keyboard after a plain click.

## Before release

- [x] A synthetic 25,000-file library in the running app: listed in full, 5,000
  matches for one word, index 239 KB.
- [x] Original measurements with 200,000 files in 20,836 folders, release build, this machine (SSD, files just
  written): first walk 4 s; index 2.0 MB (10.3 bytes a file), saved in 16 ms, loaded in
  157 ms; check 995 ms; tables 21 bytes a file plus names. In the Browser: the first
  search 8.9 ms (it builds the folder paths once), a fresh search 5.8 ms, a growing one
  under 1 ms, Alt+click opening all 220,835 rows 6.2 ms. Re-run with
  `cargo test -p hs-session --release -- --ignored a_200k_file_library --nocapture` and
  `cargo test -p hitsounds-rs --release -- --ignored speed_tests --nocapture --test-threads=1`.
- [x] The first-search benchmark starts each query with an empty path cache and the
  folder tree visible. It checks the result count and reports median and p95 times
  over 21 runs for broad, selective, unsuccessful, multi-word, path-spanning and
  scoped searches. The typing benchmark also covers narrowing and clearing the query.
- [x] Browser search, 2026-12-22, Windows release build, 200,000 synthetic files.
  Across 21 alternating runs per build, the first `k` (every file) fell from
  9.31 to 4.66 ms median, and a fresh `snare` after typing `kick 1` fell from
  6.12 to 2.64 ms. Clearing rose from 0.05 to 0.17 ms. Expanding all 220,835
  rows reused the row allocation and took 6.80 ms median, 9.42 ms p95, with
  4 of 21 runs over 8 ms. In the separate first-search benchmark all eight
  cases had p95 below 8 ms, including a miss (4.66 ms) and `s 0/pk` (3.96 ms).
- [ ] Optional: the index load (157 ms) misses its 100 ms target. It runs off the UI
  thread, and the folder rows show at once, so nothing waits on it; decoding names
  without a `String` each and skipping kit detection until the check would bring it
  down.
- [ ] By hand: the tester's library opens, lists every file, and its index size is
  noted here.
- [ ] By hand: Stop and Resume on a slow drive, a drive root's question, a USB stick
  (exFAT) with Rescan.
- [x] Wiki: *Setting Up* covers Recent, Favourites, search in a folder, Alt+click and
  Rescan.
