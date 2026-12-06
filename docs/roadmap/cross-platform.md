# Roadmap: macOS and Linux (D-163 to D-170)

Active roadmap: [roadmap.md](../roadmap.md) · Spec: [design/cross-platform.md](../design/cross-platform.md) · Decisions: [decisions/cross-platform.md](../decisions/cross-platform.md)

## Resume here (handoff, 2026-12-06)

**Where it stands:**
- **Phase 1 is closed.** Its final review round (round 4) found one small item, which
  was then fixed and closed without a further review, per the rules below.
- **Phase 2 is closed.** Its review passed in round 1, and that review's non-blocking
  items are in the [Backlog](#backlog).
- **Phase 3a is next and has not started.** Its first attempt was stopped before it
  committed anything. Start it again from the head of this branch, using the
  acceptance list under Phase 3a below.
- **CI is green** on Windows, macOS and Linux at the head of this branch.

**How the work is run** (user's choices, 2026-12-06):
- **Branch.** All port work is on `cross-platform`, pushed to `origin`. It merges into
  `main` only when the port is done.
  - Never push `main` or force-push, never open a PR, and never rewrite pushed commits.
  - Agents work in their own worktree with
    `git checkout -B <name> origin/cross-platform`, and push with
    `git push origin HEAD:cross-platform` (fast-forward only).
  - An older agent worktree may still hold a local branch named `cross-platform`, so
    don't check that name out locally.
- **CI.** It runs on every push to `cross-platform`: a temporary `on.push.branches`
  entry in `.github/workflows/ci.yml`, to remove at merge. It covers windows-latest,
  ubuntu-22.04, macos-latest and `cargo audit`.
- **Loop.** For each phase, an implementer agent (Claude Opus 5.5, **medium** effort)
  builds it, pushes, and gets CI green on all three OSes. Then a fresh reviewer agent
  (Gemini 4 Neon, **high**) checks it against the phase's acceptance list and the
  rules in *How a phase closes*.
  - On FAIL, the lead checks the findings against the code and sends the confirmed
    ones back.
  - At most 2 review rounds per phase, then the lead triages.
- **Briefs.** They state what must hold, the steps to reproduce, and the
  constraints, not a prescribed fix. A fix prescribed this way once caused a
  regression (Phase 1, round 3).
- **Local Linux.** WSL Ubuntu on the user's PC has rustup plus `pkg-config`,
  `libasound2-dev`, `libxkbcommon-dev` and `libwayland-dev`, and WSLg can show the app.
  - Use a WSL-side `CARGO_TARGET_DIR`.
  - Run commands from an LF `.sh` file passed to `wsl.exe -d Ubuntu -- bash <script>`,
    because nested quoting of Windows paths breaks.
  - Under Linux, `/mnt/c` is an NTFS mount that ignores case, so it stands in for
    macOS APFS in tests.
- **macOS.** CI only, until the user's friend tests the Phase 3a build on an Apple
  Silicon Mac.
- **Windows.** Run `tools/fetch-onnxruntime.ps1` once per worktree, so the
  drum-separation tests run.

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
  **Reviewed: PASS in round 1** (2026-12-06), with no blocking findings. The
  reviewer's non-blocking items are in the [Backlog](#backlog).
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

  **Acceptance list for 3a.** The implementer designs how. Keep the stock window
  frame off Windows.
  1. **Dialogs are safe on macOS.** AppKit dialogs must run on the main thread. Today
     the worker thread opens about 19 `rfd` dialogs, and `Worker::drop` joins it from
     the main thread, which can deadlock (§17.9).
     - Every dialog works on macOS with no deadlock and no AppKit call off the main
       thread.
     - Windows dialogs behave exactly as now, owner window included. Linux uses the
       XDG portal.
     - Quitting while a dialog is open doesn't hang.
     - Dialogs are parented or modal to the app window where the OS supports it.
  2. **Quitting never loses work.** Cmd+Q, the macOS app-menu Quit, and closing the
     window all go through the save/discard prompt (`request_exit`, D-131).
     - An exit the user didn't approve keeps the recovery copy.
     - Alt+F4 and the close button on Windows behave exactly as now.
  3. **Crashes are reported without hanging.** A panic on any thread on macOS or
     Linux writes `crash.log` (D-75) and keeps the recovery copy. The panic hook
     never hangs or panics again. A dialog is optional off Windows.
  4. **Paste and drop (D-124).** Ctrl/Cmd+V of files copied in Finder (NSPasteboard
     file URLs) adds them, as on Windows. Linux (`text/uri-list` /
     `x-special/gnome-copied-files`) is best effort: if it isn't reasonable, put it in
     the Backlog with the reason. Dropped files land where the pointer is on macOS,
     X11 and Wayland, even with no global cursor position.
  5. **System integration.**
     - Reveal selects the file in Finder or the Linux file manager (D-Bus
       `org.freedesktop.FileManager1.ShowItems`, falling back to opening the
       folder). Open folder and open URL also work.
     - External commands are safe with spaces, unicode and paths starting with `-`,
       and never block the UI thread.
     - The UI locale comes from NSLocale on macOS and `LANG`/`LC_*` on Linux, mapped
       to the six locales (D-150).
     - Process lookup works on macOS (for D-131).
     - Reduce motion follows the OS on macOS, and on Linux where it's cheap to read.
     - Local time is correct.
  6. **A test build for the user's friend.** CI's macOS job uploads a downloadable
     artifact: a zipped, ad-hoc-signed `hitsounds-rs.app` for Apple Silicon, with a
     minimal `Info.plist`, plus an `.icns` icon if that's easy (`sips`/`iconutil`
     from `assets/icon.png`).
     - It is an artifact only: not a release, and not the Phase 7 packaging.
     - Drum separation says plainly that it is unavailable on the Mac until Phase 6.
     - Linux gets a binary tarball too, if that's cheap.
     - Add a short checklist below for a tester who isn't a developer:
       - how to download it and get past Gatekeeper (System Settings → Privacy &
         Security → *Open Anyway*)
       - what to try: create or open a project, file dialogs, paste and drag from
         Finder, Cmd+Q with unsaved changes, playback, Reveal in Finder, export
       - what to report back
  7. **Windows is unchanged,** including the D-57 frame. The test count doesn't drop.
  8. **Every `TODO(port 3a)` is replaced** or moved to a later phase with a reason.
     Docs are updated, and anything deferred goes to the Backlog or 3b.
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

From the Phase 2 review (2026-12-06), none of them blocking:
- **Audio reopen loop:** `hs-audio` `run_output` has no back-off when a device fails
  right after it opens. A late callback from the stream being dropped can also
  trigger one extra reopen of the new stream.
- **Reveal and open folder off Windows** (`platform/other.rs`) pass the path straight
  to `open`/`xdg-open`. A relative path or one starting with `-` would be read as an
  option. Every caller passes an absolute path today, and 3a reworks this code.
- **`zip` is an unconditional dependency** of `hitsounds-rs`. Off Windows only the
  tests use it, so Linux and macOS builds warn "unused dependency". Make it a Windows
  dependency plus a dev-dependency elsewhere.
- **`update::tidy()` scans the exe folder** at startup off Windows, where nothing is
  ever staged. Harmless.
- **`default_output` (`engine.rs`) lists the device's configs** even when the default
  one already plays at the right rate.
- **Unclear audio error:** with a default format the app can't play, such as DSD,
  and no configs listed, the error says "none listed" instead of naming the format.
- **Replaced binary on Linux:** `/proc/<pid>/exe` reads `<path> (deleted)` after the
  binary is replaced, so `update::runs_this_app` misses that process.
- **`rfd` portal dependencies:** its async feature pulls `async-io`/`async-fs`, not
  the `async-std` crate itself. `zbus`/`zvariant` add three unmaintained warnings to
  `cargo audit`, which don't fail it.
