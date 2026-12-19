# Roadmap: Large sample libraries

Index: [roadmap.md](../roadmap.md) · Decisions: [decisions/large-libraries.md](../decisions/large-libraries.md) · Spec: [design/large-libraries.md](../design/large-libraries.md)

For a tester whose library holds more than 20,000 samples (D-195 to D-198). Build it in
this order: each step works on its own.

## 1. Listing model (D-197)

- [ ] `hs_session::library::LibraryFolder` becomes the depth-first folder table:
  sibling links, `subtree_end`, separate `name` and `lower` spans, NFC-normalized
  `lower`, file ranges, `total`, `state`. A natural-order walk sorts each folder as it
  reads it. It skips `.` folders, Hidden+System folders on Windows and non-UTF-8 names,
  reads each folder's time before its entries, and follows a link only at the root.
  `MAX_FILES` goes.
- [ ] An allocation-free `natural_cmp(&str, &str)` that agrees with `natural_key`.
- [ ] `keysounds::kit_folders` reads stems from the folder table and ignores
  subfolders with `total == 0` (D-114). Kits are keyed by folder index.
- [ ] Browser rows become compact indexes with a section, with notes in a side list.
  Expanded state is a per-listing bit set, carried over by relative path when a
  listing is replaced. Paths are built only for drawn rows and the selection. Every
  folder row shows its `total`, and folders with no audio stay hidden.
- [ ] Search: words match the folder path or the name, and words with `/` match
  across both. Narrowing follows the D-197 rule. Kits come first and are counted. No
  `MAX_RESULTS`; a count row instead. Remove `browser-limit` and `browser-truncated`
  from every locale.
- [ ] Tests:
  - natural order kept (files and subfolders together), and `natural_cmp` agrees with
    `natural_key`;
  - totals and subtree slices;
  - search across the folder path, the name and a `/` word;
  - narrowing gives the same result as a fresh search, with an edit in the middle of a
    word as the counter-case;
  - names whose lowercase changes length (`İ`, `ẞ`), and an NFD name found by an NFC
    query;
  - the existing kit tests pass unchanged, plus a variant kit next to a folder with no
    audio;
  - skipped folders, and a link inside the library that isn't followed.

## 2. Scanner and wiring (D-195)

- [ ] The app-owned scanner: a coordinating thread, a thread per root walk or check,
  the `Load`, `Scan`, `Refresh`, `Stop` and `Forget` messages, a progress count about
  four times a second, and repaint requests. Cancellation is checked every 256
  entries.
- [ ] The listings move from `state.library` to the app and are passed to the Browser,
  the rail channel menu, the inspector, the piano roll, MIDI import and Home setup.
  `Load` runs at startup. Remove `Job::ScanLibrary`, `Busy::ScanningLibrary` and
  `busy-scanning-library` from every locale.
- [ ] *Add library folder* split: the worker picks a folder and returns it; the app
  confirms a drive root (no parent, or `/Volumes/<name>`) or the home folder, each with
  its own wording; a job saves it; the app sends `Scan`. Removing a library folder
  sends `Forget`.
- [ ] `Outcome::LibraryAdded` carries the folder. `Refresh` matches it in plain stored
  form, updates every root it is under, runs kit detection, and saves only `Ready`
  roots.
- [ ] Root row states: *Scanning… N files* with Stop, *Stopped at N files* with
  Resume, *Checking…*, and errors as now.
- [ ] The header Rescan button is always enabled. Add *Rescan this folder* and *Remove
  from library* to a library folder's menu, and *Rescan library* to the palette.
- [ ] Tests:
  - Stop cancels inside a large flat folder and keeps what was found;
  - Refresh adds and removes files in one folder only, updates nested roots, and
    doesn't save a stopped root's index;
  - a verbatim (`\\?\`) path from the worker matches its root;
  - a scan never takes the job worker.

## 3. Saved index (D-196)

- [ ] `hs_session::library::index`: write and read the `HSLX` v1 format, with the root
  record, front coding (folder names against the parent's previous child), varints and
  a CRC-32. Name files by the first 8 bytes of SHA-256 of the host key, with the
  trailing separator stripped. Write through `NamedTempFile::persist`, in the folder
  the app passes in.
- [ ] Hardened reads (D-126, D-130): check the CRC first, bound counts by the file's
  length, require parents before children, and check that names are clean.
- [ ] Check on load: stat every folder; re-read changed folders and folders within the
  2 s race window or with time `0`; walk new subfolders; drop gone ones and ones that
  became links; compare names exactly. Write the index again only if something
  changed.
- [ ] Delete the index when a root is removed; at startup, delete `*.idx` files that
  belong to no root (and no temporary files).
- [ ] Tests:
  - round-trip a synthetic tree: shared prefixes, multi-byte UTF-8, empty folders,
    deep nesting, and files directly in the root;
  - each corrupt input falls back to a scan: bad magic, version, CRC, root, a parent
    after its child, a name with a separator, a truncated file;
  - a check finds an added file, a removed file, a new subfolder, a removed subfolder,
    a new pack dropped straight into the root, and a case-only rename;
  - a folder written in the race window is read again;
  - **size budget: a 20,000-file synthetic library stays under 16 bytes a file.**

## 4. Finding a sample (D-198)

- [ ] `AppSettings::library_recent`: 30 at most, newest first, library paths only,
  kept out of `network_trust()`. Filled by every path that loads a library sample or
  kit onto a channel (`UseSample`, `UseSampleWhole`, `NewChannels`, `UseKit`,
  `CommitMidi`). The Recent section shows 8 until *Show all*, is checked against the
  listing in memory, and has *Remove from Recent* and *Clear Recent*.
- [ ] `AppSettings::library_favourites` (out of `network_trust()`), its right-click
  items, stars, and the Favourites section. Favourite folders expand in place with
  their own expanded state.
- [ ] Recent and Favourites collapse (remembered), hide during search, and salt their
  row IDs by section.
- [ ] *Search in this folder* (right-click, or Ctrl/Cmd+F with a folder selected), the
  scope chip, and clearing it.
- [ ] Results show their folder path, dimmed and cut in the middle when the dock is
  narrow, with the full path on hover.
- [ ] *Show in folder* and *Show in Explorer/Finder* on results, Recent entries and
  favourites.
- [ ] *Collapse all*, and Alt/Option+click on a folder row for its whole subtree.
- [ ] Keyboard: folder selection; Up and Down through every row; Left and Right only
  while the Browser has focus (the timeline keeps D-174); Enter; the action bar
  follows the selection (folder, kit or sample).
- [ ] Strings in all six locales with Fluent plurals for counts and per-OS modifier
  names. Cover the new gestures in the `?` sheet and the hint bar.
- [ ] Tests in `editor/tests.rs`:
  - Recent: order, limit, library-only, and in-memory hiding;
  - favourites added and removed, with separate expanded state;
  - no ID clash between sections;
  - the scoped search, with kits;
  - Alt+click on a subtree;
  - Left and Right in the Browser versus on the timeline.

## Before release

- [ ] A benchmark (ignored test or example) on a synthetic 200,000-file library with
  about 10 files a folder checks the §24.3 targets on this machine.
- [ ] By hand: the tester's library opens, lists every file, and the index size is
  noted here.
- [ ] Wiki: the Browser page covers Recent, Favourites, search in a folder, Show in
  folder, the keyboard and Rescan.

## Follow-up (separate from this milestone)

- [ ] Windows long paths: the app has no `longPathAware` manifest, so a pack deeper
  than 260 characters is skipped by the walk. Add the manifest (`build.rs`) and check
  the rest of the app's file I/O with it.
