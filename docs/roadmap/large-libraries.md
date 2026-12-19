# Roadmap: Large sample libraries

Index: [roadmap.md](../roadmap.md) · Decisions: [decisions/large-libraries.md](../decisions/large-libraries.md) · Spec: [design/large-libraries.md](../design/large-libraries.md)

For a tester whose library holds more than 20,000 samples (D-195 to D-198). Build it in
this order: each step works on its own.

## 1. Listing model (D-197)

- [ ] `hs_session::library::LibraryFolder` becomes the folder table: `folders`,
  `files`, `names`, `lower`, `state`. A natural-order walk sorts each folder as it
  reads it, and `MAX_FILES` goes.
- [ ] `keysounds::kit_folders` reads stems from the folder table.
- [ ] Browser rows hold indexes; paths are built for drawn rows and the selection
  only. Every folder row shows its `total`.
- [ ] Search with spans and no allocation, narrowing when the query only grows, no
  `MAX_RESULTS`, and a count row. `browser-limit` and `browser-truncated` are removed
  from every locale.
- [ ] Tests: natural order kept (files and subfolders sorted together), totals,
  search across the folder path and the name, search narrowing gives the same result
  as a fresh search, kits found as before (the existing kit tests pass unchanged).

## 2. Scanner thread (D-195)

- [ ] The scanner thread and its messages (`Load`, `Scan`, `Refresh`, `Stop`,
  `Forget`), with a progress count about four times a second and a repaint request.
  `Job::ScanLibrary` and `Busy::ScanningLibrary` are removed.
- [ ] Root row states: *Scanning… N files* with Stop, *Stopped at N files* with
  Resume, *Checking…*, and errors as now.
- [ ] `AddFiles` (D-124) sends `Refresh(folder)` instead of rescanning every root.
- [ ] The confirmation for a drive root or the home folder on *Add library folder*.
- [ ] Skip folders that start with `.`, and on Windows those that are both Hidden and
  System.
- [ ] *Rescan library* in the Browser folder menu and the command palette.
- [ ] Tests: Stop cancels at the next folder and keeps what was found; Refresh adds
  and removes files in one folder only; skipped folders; a scan never takes the job
  worker.

## 3. Saved index (D-196)

- [ ] `hs_session::library::index`: write and read the `HSLX` v1 format, with front
  coding, varints and a CRC-32, written through a temporary file and a rename.
- [ ] Check on load: stat every folder, re-read the changed ones, walk new subfolders,
  drop gone ones; write the index again only if something changed.
- [ ] Delete the index when a root is removed; at startup, delete indexes that belong
  to no root.
- [ ] Tests: round-trip of a synthetic tree (names with shared prefixes, multi-byte
  UTF-8, empty folders, deep nesting); bad magic, version, CRC, root and truncated
  files each fall back to a scan; a check finds an added file, a removed file, a new
  subfolder and a removed subfolder; **size budget: a 20,000-file synthetic library
  stays under 16 bytes a file.**

## 4. Finding a sample (D-198)

- [ ] `AppSettings::library_recent` (30, newest first), filled when a library sample
  or kit is loaded onto a channel, and the Recent section.
- [ ] `AppSettings::library_favourites`, the right-click menu items, stars, and the
  Favourites section with favourite folders expanding in place.
- [ ] *Search in this folder* (right-click, Ctrl+F with a folder selected), the scope
  chip, and clearing it.
- [ ] Results show their folder path, dimmed.
- [ ] *Collapse all*, and Alt+click to expand or collapse a whole subtree.
- [ ] Strings in all six locales; the `?` sheet and the hint bar cover the new
  gestures.
- [ ] Tests in `editor/tests.rs`: Recent order and limit, favourites added and
  removed, the scoped search, Alt+click subtree.

## Before release

- [ ] A benchmark (ignored test or example) on a synthetic 200,000-file library checks
  the §24.3 targets on this machine.
- [ ] By hand: the tester's library opens, lists every file, and the index size is
  noted here.
- [ ] Wiki: the Browser page covers Recent, Favourites, search in a folder and Rescan.
