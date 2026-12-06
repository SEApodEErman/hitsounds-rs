# Roadmap: macOS and Linux (D-163 to D-170)

Active roadmap: [roadmap.md](../roadmap.md) · Spec: [design/cross-platform.md](../design/cross-platform.md) · Decisions: [decisions/cross-platform.md](../decisions/cross-platform.md)

## macOS and Linux (planned, D-163 to D-170)
Spec: [design/cross-platform.md](../design/cross-platform.md) §17. §17.13 gives the order
and §17.15 lists what is settled.

**How a phase closes** (user, 2026-12-06):
- Only a Windows regression, red CI, or a bug or data loss a real user meets in a normal
  workflow blocks a phase. Every other finding goes to the [Backlog](#backlog).
- At most 2 review rounds per phase; after that the lead triages what is left.
- A review starts only when CI is green on Windows, macOS and Linux.
- Tests assert the outcome for the disk or OS they run on; they don't skip it.

- [x] **Phase 1, paths and file names (§17.4, D-165, D-166).**
  - Parse stored paths with Windows rules in `hs-core::paths`.
  - Fix `is_under`.
  - Fold case only on Windows for host path keys.
  - Split stored project paths on both separators.
  - Look up `AudioFilename`, mapset samples and skin samples ignoring case.
  - Follow symlinks when reading Songs and mapsets.
  - Canonicalize linked MIDI watch paths.
  - Tests: round-trip of a project with `\` paths, and lookups on a case-sensitive
    folder.

  - File ownership by disk identity: a name that differs only in case is ours only
    where the disk makes it the same file (D-166).

  **Closed** (2026-12-06, after four review rounds). *Verified:* `cargo test --workspace
  --locked` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass on
  Windows (NTFS) and in WSL Ubuntu on ext4, and the export, core and session crates
  pass with the temp folder on `/mnt/c`, an NTFS mount that ignores case under Linux.
  CI is green on Windows, macOS (APFS) and Linux. The Wine and Wine-prefix behaviour is
  still **unverified** (Phase 4); edge cases left open are in the [Backlog](#backlog).
- [x] **Phase 2, compiles everywhere (§17.11, §17.6).**
  - Remove the `cfg(windows)` gates and add `platform/` with no-op versions.
  - Fix the Cargo features (`eframe` x11/wayland, `rfd` portal) and `build.rs`
    (runtime copy, `winresource`).
  - Restart audio after a device change on every OS. Agree on a sample rate. Handle
    every sample format.
  - Let the updater check without write access.
  - CI matrix on Windows, macOS and Linux.

  **Built** (2026-12-06). *Verified:* `cargo test --workspace --locked` and `cargo
  clippy --workspace --all-targets --locked -- -D warnings` pass on Windows and in WSL
  Ubuntu, and CI is green on Windows, macOS and Linux with the real app compiled. The
  app crate runs 160 tests on Linux (0 before) and 159 on Windows (157 before; the two
  new ones are the updater's). `hs-audio` went from 52 to 61 tests. Under WSLg the
  debug build opens its window on Wayland and on X11, lists a synthetic mapset from
  the Songs folder, and creates and opens a project through the QA hooks. With no
  desktop portal, Ctrl+O returns without a dialog and the worker carries on. On a Mac,
  only CI has run it; the stand-ins are in 3a and 3b below.
- [ ] **Phase 3a, platform layer, functional (§17.3, §17.9).** On the stock window
  frame, for an early `.app` to test by hand on a real Mac.
  - File dialogs on the UI thread.
  - Cmd+Q through `request_exit`.
  - File paste, and drop position with a fallback.
  - UI locale, reveal and open folder, open URL, process lookup, local time.
  - Crash dialog safety.
  - Replace the Phase 2 stand-ins marked `TODO(port 3a)` in `platform/other.rs`: the
    dialog owner, reduce motion, the macOS locale (`NSLocale`, since an app started
    from Finder has no `LANG`), the macOS process lookup (`proc_pidpath`), and
    selecting the file when revealing it on Linux.
- [ ] **Phase 3b, chrome polish (§17.3, D-164).** After the 3a feedback.
  - The shared egui title bar on every OS.
  - macOS: full-size content view with the native traffic lights.
  - Linux: frameless window with edge zones for resize.
  - Alt+Space.
  - Drop winit's `wayland-csd-adwaita`, which Phase 2 turned on for the stock frame,
    and use `platform::layout` and `maximize_hovered` off Windows (`TODO(port 3b)`).
- [ ] **Phase 4, osu! under Wine (§17.5, D-167).** Prefix search and `dosdevices`
  path conversion for `BeatmapDirectory`. Confirm on real installs and record the
  results in `findings.md`.
- [ ] **Phase 5, shortcuts and copy (§17.7, §17.10).**
  - `⌘` labels, the keycap font fallback, and Mac defaults (Backspace deletes).
  - OS-neutral wording in all six `.ftl` files.
- [ ] **Phase 6, drum separation (§17.8, D-168).** POSIX fetch script, runtime names
  for each OS (`build.rs` copies only `onnxruntime.dll`, `TODO(port 6)`),
  `make-drums-model.sh`, and requirements locked for each platform.
- [ ] **Phase 7, packaging and updates (§17.11, D-169, D-170).**
  - An ad-hoc-signed `.app` in a `.dmg`, with `Info.plist`/`.icns`.
  - An AppImage (static runtime, glibc 2.35 floor) with a `.desktop` file.
  - `package.sh` and debug symbols for each OS.
  - Release jobs for each OS, with the new files in the signed `SHA256SUMS.txt`.
  - Notify-only updater on macOS and Linux: Phase 2 built the check
    (`Install::Notify`, `Status::Available`). Still to do: look for the `.dmg` or
    `.AppImage` asset, and announce a new release with a toast (`TODO(port 7)`).
  - *Open Anyway* steps in the release notes and wiki.
- [ ] **Phase 8, hands-on QA (§17.12).** Export, then play in osu! under Wine on
  macOS and Linux, plus the manual checklist. Then update `CLAUDE.md`, the crate
  description, and the Windows wording in D-74, D-132 and D-133.

## Backlog
Edge cases that don't block a phase (see *How a phase closes*). Each needs a real
setup, or is safe as it is.

- **File IDs on exFAT, FAT32, SMB and FUSE:** untested. `disk::FileId` holds its
  Windows handle while comparing and treats a file number of 0 as unknown (foreign),
  but real behaviour on these file systems is unverified.
- **`same_mapset_path` on a case-insensitive Linux mount** when the mapset folder's case
  has changed: the manifest no longer applies, so owned files count as foreign. Fails
  safe (reported, never deleted).
- **`seen_diffs` dedup uses `cfg!(windows)`** (`export.rs` `plan`). Harmless: a project
  diff whose spelling isn't on disk fails `out.inputs.contains_key` and is reported, so
  no file is written twice.
- **macOS APFS and NFD names:** composed and decomposed spellings are one file on APFS;
  check ownership and lookup with real NFD names on a Mac.
- **Audio at a rate the device can't run:** when a replacement device can't run the
  mixer's rate, `RateConverter` feeds it by linear interpolation (§17.6). That is
  audible on bright material. A better resampler, or conforming the project to the
  new rate, would fix it. It only happens after a device change on macOS or Linux.
- **`async-std` through `rfd`'s portal backend:** RustSec lists `async-std` as
  unmaintained. `cargo audit` reports it as a warning, not a failure. Revisit if
  `rfd` offers another runtime that needs no `tokio` runtime of our own.
- **Audio under WSLg:** with no ALSA-to-PulseAudio plugin, `cpal` finds no device.
  The app keeps running, and pressing Play shows "audio device error: The requested
  audio device is not available". Not a real Linux setup, so not tested further.
- **QA hook clicks under WSLg:** the `HITSOUNDS_RS_QA_INPUT` clicks don't register
  there (keys do), maybe because the real pointer leaves the window between frames.
  The Phase 2 run used keys only.
- **A Windows CI stall in `hs-session`:** once, on run 47658259455,
  `mapset::tests::audio_is_found_ignoring_case_and_in_subfolders_written_with_either_separator`
  hung for over 8 minutes on `windows-latest`. Every other suite had passed, and the
  code was the same as two green runs where it took under 2 s. A rerun passed, and
  300 runs in a loop on a local Windows machine never hung. Nothing on its path
  loops or locks, so it looks like the runner (file scanning or the disk). Watch
  for it again; if it repeats, run it with `--test-threads=1` and a timeout to find
  the call.
