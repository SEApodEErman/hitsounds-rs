# Roadmap: macOS and Linux (D-163 to D-170)

Active roadmap: [roadmap.md](../roadmap.md) · Spec: [design/cross-platform.md](../design/cross-platform.md) · Decisions: [decisions/cross-platform.md](../decisions/cross-platform.md)

## Resume here (handoff, 2026-12-12)

**Where it stands:**
- **Merged into `main` on 2026-12-12** (user), before Phase 7. Phases 1, 2, 3a, 5 and 6
  are closed, and a tester has used the Mac build without problems so far. The
  `cross-platform` branch is done; the rest of the port is committed on `main`, and CI
  checks every push to `main` on Windows, macOS and Linux.
- **Phase 4 is closed by decision** (D-167 amended): no Wine prefix search. Only the
  osu! app for macOS is found; every other setup chooses the Songs folder by hand.
- **Phase 3b is closed for Linux by decision** (D-164 amended): it keeps the stock frame.
- **Phase 3b (macOS) and Phase 7 are built** (2026-12-12): the traffic lights in the
  top bar, the `.dmg`, the AppImage, the release jobs and the update notice. The
  AppImage was built and started under WSLg. Nothing of the macOS side has run on a
  real Mac yet, and the release jobs run in full only on a tag.
- **v1.2.0 ships without waiting for the hand checks** (user, 2026-12-12; it replaced a 1.1.1 patch). Run them on the published build; a problem they find goes in a 1.2.1.
- **Hand checks still owed:**
  - **The macOS title bar:** the traffic lights sit centred in the top bar at 80 %,
    100 % and 150 % UI scale, and after resizing and leaving full screen; the menus
    still open from a click near the top edge; the empty bar drags the window and a
    double-click zooms it; files dropped on a row land under the pointer.
  - **The `.dmg`:** it opens, the app drags to Applications, and *Open Anyway* in
    Privacy & Security lets it start (unverified on macOS 15 and later). A tester on
    macOS 27.2 (2026-12-18): the 1.3.1 app bounced in the Dock with no prompt, held at
    `_dyld_start` by syspolicyd/XProtect; *Open Anyway* did not help, and removing
    the quarantine flag (`xattr -dr`, with Terminal allowed under App Management) did.
    The release notes and wiki now give that step.
  - **Quit on macOS with unsaved changes:** Cmd+Q, Quit from the menu bar and the Dock,
    and a logout, answering *Cancel*, *Discard changes* and *Save and continue*
    (`NSTerminateLater`, §17.9). Never run on a real Mac yet.
  - **Live reload under Wine:** with a project open, save a difficulty in osu! (the
    macOS app, and on Linux) and check that hitsounds-rs reloads it. It rests on the
    file watcher (`hs_session::session` `watch`).
  - **A real Linux desktop:** X11 and Wayland, audio (PipeWire or ALSA), the portal
    file dialogs, *Reveal* through D-Bus, and later the AppImage without `libfuse2`.
  - **Drum separation on real hardware** with `make-drums-model.sh`.

**How the work is run** (user's choices, 2026-12-06):
- **Branch** *(until the merge on 2026-12-12; the rest is committed on `main`)*. All
  port work was on `cross-platform`, pushed to `origin`.
  - Never push `main` or force-push, never open a PR, and never rewrite pushed commits.
  - Agents work in their own worktree with
    `git checkout -B <name> origin/cross-platform`, and push with
    `git push origin HEAD:cross-platform` (fast-forward only).
  - An older agent worktree may still hold a local branch named `cross-platform`, so
    don't check that name out locally.
- **CI.** It ran on every push to `cross-platform` through a temporary
  `on.push.branches` entry, removed at the merge. It covers windows-latest,
  ubuntu-22.04, macos-latest and `cargo audit`, now on every push to `main`.
- **Loop.** For each phase, an implementer agent (Gemini 4 Hydrogen, **high** effort;
  Claude Opus 5.5 medium was used earlier) builds it, pushes, and gets CI green on all
  three OSes. Then a fresh reviewer agent (Gemini 4 Neon, **high**) checks it against
  the phase's acceptance list and the rules in *How a phase closes*.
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
- [x] **Phase 3a, platform layer, functional (§17.3, §17.9).** On the stock window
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
  **Built** (2026-12-07). Design §17.3 and §17.9 say how. Against the list:
  1. Off Windows the worker hands each dialog to the UI thread (`file_dialog.rs`),
     which opens it as an `rfd` async dialog parented to the window (a sheet on
     macOS, the XDG portal on Linux) and polls it each frame. `Worker::drop` drops
     the host before the join, which cancels an open dialog. Windows still opens
     them on the worker, owned by the main window, through the same `rfd` calls.
  2. An `applicationShouldTerminate:` added to winit's app delegate turns Cmd+Q and
     the app, Dock and menu Quit into `request_exit`. Window close was already
     routed. Alt+F4 and the close button on Windows are untouched.
  3. Off Windows the panic hook writes `crash.log`, then stderr, and shows no
     dialog. A test panics a worker thread in a child process and checks both.
  4. Paste through `arboard` (NSPasteboard file URLs; `text/uri-list` on X11). The
     drop point comes from AppKit or the X server; a drop with no point asks where
     to drop. Wayland drops and Wayland-only paste are in the Backlog.
  5. All in `platform/unix.rs`, `macos.rs` and `linux.rs` (§17.3).
  6. CI job `test-build`; [tester checklist](#tester-checklist-for-the-mac-build)
     below. Drum separation says it isn't available on macOS or Linux yet, in the
     home setup row, the Stem menu and Project settings, and the PowerShell model
     script isn't offered there.
  7. Windows code paths are as before; the Windows test count went from 614 to 618.
  8. No `TODO(port 3a)` is left.

  *Verified:* `cargo test --workspace --locked` and `cargo clippy --workspace
  --all-targets --locked -- -D warnings` pass on Windows (618 passed, 11 ignored;
  614 before) and in WSL Ubuntu (628 passed, 11 ignored; the app crate has 169, 160
  before). `cargo clippy -p hitsounds-rs --target aarch64-apple-darwin --all-targets
  -- -D warnings` passes on Windows, with `zig cc` as the C compiler, so the macOS
  code was checked before CI. CI run 47833089725 is green on Windows (618 passed),
  macOS (628 passed, including `proc_pidpath`, `NSLocale` and the crash hook) and
  Linux (628 passed), with `cargo audit` passing after `serde_json` went to 1.0.157
  for RUSTSEC-2026-0649 and -0650. It uploaded both test builds; the `.app` passed
  `plutil -lint` and `codesign --verify --deep --strict`. Under WSLg on Wayland, with
  no portal, two Ctrl+O dialog requests went through the UI thread (including the
  Wayland parent export) and the app stayed responsive and went back to idle. **Unverified until a real Mac:**
  the dialogs as sheets, Cmd+Q and Dock Quit through the prompt, Finder paste and
  drop position, Reveal in Finder, reduce motion, the `.app` launching after
  *Open Anyway*. **Unverified on a Linux desktop:** the portal dialog's parent,
  `ShowItems` in a real file manager, X11 drop position and paste (WSLg has no
  portal or file manager).
  **Reviewed: FAIL in round 1** (2026-12-07). One blocking finding: an unapproved
  exit deleted the recovery copy (D-131). Fixed in `1bbedfb` (2026-12-08) by gating
  recovery removal in `State::shut_down` on `Studio::exit_approved` or nothing
  unsaved, with 10 new `Worker`/`Studio` tests and updated §17.9 docs; Windows (627
  passed), WSL Ubuntu (638 passed), and CI run `48054511570` (Windows, macOS, Linux,
  `cargo audit`, both `test-build` artifacts) are all green.
  **Reviewed: PASS in round 2** (2026-12-08), with no blocking findings. **Closed.**
  Non-blocking items from both rounds are in the [Backlog](#backlog).

  #### Tester checklist for the Mac build

  For someone who isn't a developer, on a Mac with Apple Silicon (M1 or newer).

  **Get it**
  1. Open the repository's *Actions* tab on GitHub, pick the newest green *CI* run
     on `cross-platform`, and download `hitsounds-rs-test-macos-arm64` under
     *Artifacts* (you need to be signed in to GitHub).
  2. Double-click the downloaded zip, then the `hitsounds-rs-…-macos-arm64.zip`
     inside it. Move `hitsounds-rs.app` to *Applications*.
  3. Open it. macOS says it can't check the app. Click *Done*, then open
     System Settings → Privacy & Security, scroll down, and click *Open Anyway*
     next to hitsounds-rs. Confirm with your password. After this it opens normally.

  **Try**
  - Create a project from a mapset in your Songs folder, and open one with
    *Open project*. Each file or folder dialog should slide down from the window.
  - Copy a few `.wav` files in Finder, then press Cmd+V over a Browser folder. Drag
    a `.wav` from Finder onto a sample row, and check it lands on the row under the
    pointer.
  - Make a change, then press Cmd+Q: the app should ask to save. Try *Cancel*,
    then quit from the menu bar (hitsounds-rs → Quit) and from the Dock.
  - Play the song (Space), and change the output device while it plays (AirPods).
  - Use *Reveal in Finder* on an exported or backed-up file.
  - Export to the mapset, and check the result in osu! if you have it under Wine.
  - Optional (Phase 6): in App settings → *Drum separation model*, write
    `make-drums-model.sh`, run it in Terminal, and test separating a song's drums.

  **Report back**
  - What didn't work, what you did just before, and a screenshot if you can.
  - If the app closed by itself, send
    `~/Library/Application Support/dev.hitsounds-rs.app/crash.log` (in Finder:
    Go → Go to Folder…, paste that path).
  - Your macOS version and Mac model (Apple menu → About This Mac).

- [x] **Phase 3b, chrome polish (§17.3, D-164).** After the 3a feedback.
  - **Closed for Linux by decision** (2026-12-12, D-164 amended): the stock frame,
    `wayland-csd-adwaita` and the window manager's Alt+Space stay.
  - **Built for macOS** (2026-12-12): see §17.3. **Unverified** on a real Mac
    (*Resume here*). Option+Space moved to the Backlog. The plan as written:
  - The shared egui title bar on every OS.
  - macOS: full-size content view with the native traffic lights.
  - Linux: frameless window with edge zones for resize.
  - Alt+Space.
  - Drop winit's `wayland-csd-adwaita`, which Phase 2 turned on for the stock frame,
    and use `platform::layout` and `maximize_hovered` off Windows (`TODO(port 3b)`).
- [x] **Phase 4, osu! under Wine (§17.5, D-167).** ~~Prefix search and `dosdevices`
  path conversion for `BeatmapDirectory`.~~ **Closed by decision** (2026-12-12, D-167
  amended): the user chooses the Songs folder. Only the osu! app for macOS is found
  (`platform::macos::registered_osu_install`, findings §12); Settings and the
  Mapsets screen say for each OS why nothing was found. Live reload under Wine is a
  hand check (*Resume here*).
- [x] **Phase 5, shortcuts and copy (§17.7, §17.10).**
  - `⌘` labels, the keycap font fallback, and Mac defaults (Backspace deletes).
  - OS-neutral wording in all six `.ftl` files.

  **Built** (2026-12-08, head `b1fc720`). Design §17.7 and §17.10 say how.
  *Verified:* `cargo test --workspace --locked` and `cargo clippy --workspace
  --all-targets --locked -- -D warnings` pass on Windows (636 passed, 11 ignored;
  627 before) and in WSL Ubuntu (647 passed, 11 ignored; 638 before), and CI run
  `48062804371` is green on Windows, macOS, Linux, `cargo audit`, and both
  `test-build` artifacts.
  **Reviewed: PASS in round 1** (2026-12-08), with no blocking findings. **Closed.**
  Non-blocking items are in the [Backlog](#backlog).
- [x] **Phase 6, drum separation (§17.8, D-168).** POSIX fetch script, runtime names
  for each OS (`build.rs` copies only `onnxruntime.dll`, `TODO(port 6)`),
  `make-drums-model.sh`, and requirements locked for each platform.

  **Built** (2026-12-08, heads `9905f13` and `e9f4852`). Design §17.8 says how.
  *Verified:* `cargo test --workspace --locked` and `cargo clippy --workspace
  --all-targets --locked -- -D warnings` pass on Windows (638 passed, 11 ignored;
  636 before) and in WSL Ubuntu (650 passed, 11 ignored; 647 before, with ONNX Runtime
  fetched via `tools/fetch-onnxruntime.sh` and loaded by
  `onnx_runtime_loads_from_the_bundled_path`). CI run `48075665056` is green on
  Windows (638 passed), macOS (650 passed, loading `libonnxruntime.dylib`), Linux (650
  passed, loading `libonnxruntime.so`), `cargo audit`, and both `test-build` artifacts
  (macOS `.app` passes `codesign --verify --deep --strict` with `libonnxruntime.dylib`
  in `Contents/Frameworks/`).
  **Reviewed: PASS in round 1** (2026-12-08), with no blocking findings. **Closed.**
  Non-blocking items are in the [Backlog](#backlog). **Unverified until a real
  machine (Phase 8):** running `make-drums-model.sh` end-to-end and separating drums
  on Apple Silicon and Linux aarch64.
- [x] **Phase 7, packaging and updates (§17.11, D-169, D-170).** Built 2026-12-12
  (§17.11): every item below. The `.dmg` and a tagged release run are unverified.
  - An ad-hoc-signed `.app` in a `.dmg`, with `Info.plist`/`.icns`.
  - An AppImage (static runtime, glibc 2.35 floor) with a `.desktop` file.
  - `package.sh` and debug symbols for each OS.
  - Release jobs for each OS, with the new files in the signed `SHA256SUMS.txt`.
  - Notify-only updater on macOS and Linux: Phase 2 built the check
    (`Install::Notify`, `Status::Available`); Phase 7 looks for the `.dmg` or
    `.AppImage` asset and announces a new release with a toast.
  - *Open Anyway* steps in the release notes and wiki.
- [ ] **Phase 8, hands-on QA (§17.12).** Export, then play in osu! under Wine on
  macOS and Linux, plus the manual checklist. ~~Then update `CLAUDE.md`, the crate
  description, and the Windows wording in D-74, D-132 and D-133.~~ Done at the merge
  into `main` (2026-12-12), which came before this phase; the hand checks left are in
  *Resume here*.

## Backlog
Edge cases that don't block a phase (see *How a phase closes*). Each needs a real
setup, or is safe as it is.

From Phase 3b and 7 (2026-12-12):
- **Option+Space on macOS** (D-46): read it from egui input (`take_alt_space` in
  `unix.rs`). Option+Space types a non-breaking space, so check it in text fields.
- **Intel Macs:** no package until ONNX Runtime ships an `osx-x64` build again.
- **Linux on ARM:** the updater names `…-linux-aarch64.AppImage`, which no release
  has, so such a build is never told about updates.

From the Phase 6 review, round 1 (2026-12-08), none of them blocking:
- ~~**Test runtime lookup under a `build/` ancestor** (`main.rs`
  `onnx_runtime_loads_from_the_bundled_path`): looks for an ancestor ending in `build`
  (logic meant for `build.rs`'s `OUT_DIR`) before falling back to `deps`'s grandparent.
  A checkout or `CARGO_TARGET_DIR` inside any parent directory named `build` resolves
  the wrong folder.~~ Fixed in the backlog cleanup (2026-12-09): `profile_dir` takes the
  grandparent of a binary in `deps/` without searching, and otherwise (Cargo 1.100's
  `<profile>/build/<package>/<hash>/out/` layout, which WSL's toolchain uses) the
  nearest `build` above the binary. A test covers both layouts under paths with
  `build` in them.
- **Symlinked macOS binary path in `runtime_path_for`** (`worker.rs`):
  `std::env::current_exe()` on macOS uses `_NSGetExecutablePath` without resolving
  symlinks, so launching via a symlink outside `*.app/Contents/MacOS/` looks beside the
  symlink instead of `Contents/Frameworks/`. Normal `.app` launches are unaffected.
- ~~**`make-test-app.sh` license copy errors and `mktemp` cleanup** (`tools/make-test-app.sh`):
  `cp ... 2>/dev/null || true` could hide a copy error on the ONNX license files
  (existence is checked beforehand), and `mktemp -d` dirs (`iconset`, `stage`) have no
  `EXIT` cleanup trap (pre-existing from 3a).~~ Fixed in the backlog cleanup
  (2026-12-09): the `cp` calls no longer hide errors, and one scratch folder from
  `mktemp -d` is removed by an `EXIT` trap. Checked by hand under WSL (normal run,
  missing license, temp folder empty after both, and the old script fails the same
  checks); the macOS branch is the same code and is **unverified** until CI runs it.
- ~~**Empty `--out=` value in `make-drums-model.sh`**: `--out=` sets `out=""` instead
  of rejecting an empty path (unlike bare `--out` with no argument).~~ Fixed in the
  backlog cleanup (2026-12-09): `--out=` and `--out ""` are refused like a bare `--out`
  (exit 2, "--out requires a path"); a test runs the script with `bash` on macOS and
  Linux.

From the Phase 5 review, round 1 (2026-12-08), none of them blocking:
- ~~**Shortcut search by modifier name on macOS** (`views.rs` `keybinds_section`):
  search matches `binding.display().to_lowercase()`, which renders `⌘S` / `⇧⌘Z` on
  macOS, so typing `cmd`, `command`, `opt`, or `shift` doesn't match by modifier name
  (key letters and action names still match). Matching `binding.text()` or modifier
  aliases as well would cover that.~~ Fixed in the backlog cleanup (2026-12-09):
  `Binding::matches_search` matches the rendered text, the stored text and the
  modifier names (`cmd`, `command`, `ctrl`, `control`, `opt`, `option`, `alt`,
  `shift`, from two letters on) on every OS; `keybinds_section` calls it.
- **MacBook `Home` and function-key defaults** (`shortcuts.rs`): MacBooks have no
  dedicated `Home` key (`GoToStart`) and default `F1`/`F6`–`F10` to media keys. Phase
  5 adds `Backspace` to `DeleteSelection` and leaves `Home`/F-keys rebindable; revisit
  if Mac testers want secondary defaults.
- ~~**Minor prose consistency in `midi-offset-help`** (`locales/*.ftl`): says `Shift`
  in prose rather than `{ $shift }`. Still accurate on macOS keyboards.~~ Fixed in the
  backlog cleanup (2026-12-09): all six files use `{ $shift }` and `editor/midi_import_tab.rs`
  formats the string through `shortcuts::t`, which passes `$shift` (`⇧` on macOS); the
  platform copy test in `i18n.rs` checks the string on each OS.

From the Phase 3a review, round 2 (2026-12-08), none of them blocking:
- ~~**Unflushed recent edit on unapproved exit** (`worker.rs` `State::autosave` /
  `shut_down`): `autosave` throttles writes during `AUTOSAVE_BUSY` (10 s) and waits
  3 s (`AUTOSAVE_IDLE`) for subsequent edits (and `autosave.last` isn't reset when a
  save cleans the copy). If an unapproved exit drops `Studio` inside that window,
  `shut_down` preserves the copy already on disk without flushing the newer in-memory
  project. Pre-existing D-131 cadence; flushing on `!approved && unsaved` (and
  clearing `autosave.last` when clean) would narrow the window.~~ Fixed in the
  backlog cleanup (2026-12-09): the autosave logic moved into `Autosave::sync` and
  `finish` with injected time. An unapproved exit with unsaved changes first writes
  the in-memory project to the copy, and `last` is cleared when the project is clean,
  so the first edit after a save is written at once. The cadence while editing is
  unchanged (tests with fake time).
- ~~**Clean-shutdown test nuance** (`worker.rs`
  `unapproved_exit_when_nothing_is_unsaved_leaves_no_recovery_copy`): `Job::Save`
  already removes the recovery copy via `autosave` before `drop(worker)` runs, so the
  test checks the end-to-end invariant rather than the `!unsaved` branch inside
  `State::shut_down` directly. Safe as-is.~~ Fixed in the backlog cleanup
  (2026-12-09): the test now saves outside the autosave and calls `State::shut_down`
  itself; the old end-to-end check stays as
  `unapproved_exit_after_a_save_leaves_no_recovery_copy`.

From the Phase 3a review, round 1 (2026-12-07), none of them blocking:
- ~~**Command palette offers drum separation off Windows** (`palette.rs`, the
  `palette-separate` entry).~~ Fixed in Phase 6: drum separation is enabled on macOS
  and Linux.
- ~~**Cmd+V in a text field with files on the clipboard** (`platform/unix.rs`
  `watch_paste`): Finder puts both file URLs and the file name text on the
  pasteboard. `watch_paste` strips `Event::Paste` whenever there are files, and
  `take_files` (`app.rs`) then ignores them because a text field has focus, so the
  text never arrives. The text should stay when the files won't be used.~~ Fixed in
  the backlog cleanup (2026-12-09): `watch_paste` takes `text_focus`; with a text
  field focused it neither reads the clipboard nor strips the text paste, and without
  one it takes the files and drops the names as before.
- ~~**`LANGUAGE` fallback lists on Linux** (`platform/linux.rs` `locale_from`): only the
  first entry is used, so `LANGUAGE=fr:ja` gives English instead of Japanese.~~ Fixed
  in the backlog cleanup (2026-12-09): `locale_from` takes the first entry that
  `Locale::from_language_tag` knows (English counts, Traditional Chinese doesn't), and
  falls back to the first entry as before; the `LC_ALL`/`LC_MESSAGES`/`LANG`
  precedence has a test of its own.

- **File IDs on exFAT, FAT32, SMB and FUSE:** untested. `same_file::FileId` holds its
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
- **A Windows CI stall in `hs-session`:** seen twice on `windows-latest`: run
  47658259455 hung in
  `mapset::tests::audio_is_found_ignoring_case_and_in_subfolders_written_with_either_separator`,
  and run 48062804371 hung once in
  `songs::tests::rescan_reuses_unchanged_folders_and_rereads_changed_ones` before
  passing in 3m18s on rerun. Both do plain directory scans; 300 local Windows loops
  never hung, so it looks like the runner's disk/file scanning. Watch for it again; if
  it repeats, run with `--test-threads=1` and a timeout to find the call.

From the Phase 2 review (2026-12-06), none of them blocking:
- ~~**Audio reopen loop:** `hs-audio` `run_output` has no back-off when a device fails
  right after it opens. A late callback from the stream being dropped can also
  trigger one extra reopen of the new stream.~~ Fixed in the backlog cleanup
  (2026-12-09): `Keeper` waits 0.2 s doubling to 5 s after each stream that fails
  within 2 s of opening, and each stream has its own failure flag, so a late callback
  from a dropped stream can't restart its replacement (tests with fake streams and
  time).
- ~~**Reveal and open folder off Windows** pass the path straight to `open`/`xdg-open`.~~
  Fixed in 3a: paths are made absolute first.
- ~~**`zip` is an unconditional dependency** of `hitsounds-rs`. Off Windows only the
  tests use it, so Linux and macOS builds warn "unused dependency". Make it a Windows
  dependency plus a dev-dependency elsewhere.~~ Fixed in the backlog cleanup
  (2026-12-09): `zip` is under `[target.'cfg(windows)'.dependencies]` plus
  `[dev-dependencies]`; `cargo tree` shows it in the normal tree only for Windows
  (`Cargo.lock` is unchanged).
- ~~**`update::tidy()` scans the exe folder** at startup off Windows, where nothing is
  ever staged. Harmless.~~ Fixed in the backlog cleanup (2026-12-09): `tidy_in` skips
  the exe-folder scan unless `windows` (a test covers both).
- ~~**`default_output` (`engine.rs`) lists the device's configs** even when the default
  one already plays at the right rate.~~ Fixed in the backlog cleanup (2026-12-09):
  `config_for` takes the configs through a closure that runs only when the default
  doesn't fit (a test panics if it is called).
- ~~**Unclear audio error:** with a default format the app can't play, such as DSD,
  and no configs listed, the error says "none listed" instead of naming the format.~~
  Fixed in the backlog cleanup (2026-12-09): `choose_config` names the default's
  format first, then the listed ones.
- ~~**Replaced binary on Linux:** `/proc/<pid>/exe` reads `<path> (deleted)`.~~ Fixed
  in 3a: the suffix is removed.
- **`rfd` portal dependencies:** its async feature pulls `async-io`/`async-fs`, not
  the `async-std` crate itself. `zbus`/`zvariant` add three unmaintained warnings to
  `cargo audit`, which don't fail it.

From Phase 3a (2026-12-07), none of them blocking:
- **No file drops on Wayland:** winit 0.30 has no drag and drop on Wayland, so files
  dropped on the window in a native Wayland session never arrive (X11 and XWayland
  work). Needs a winit with Wayland drops, or the app to prefer X11; not the
  user's call to make silently, since D-164 wants native Wayland.
- **File paste on Wayland** reads the clipboard through XWayland (`arboard` without
  its `wayland-data-control` feature). GNOME and KDE sync it, so it usually works; a
  session with no XWayland gets no file paste. Text paste is unaffected.
- **Linux paste key:** the shortcut is seen through egui's input, so a clipboard
  read waits for V's release when the clipboard holds only files.
- ~~**No crash dialog off Windows:** a crash writes `crash.log` and stderr, which an
  app started from Finder or a launcher doesn't show. Telling the user on the next
  start would close that gap.~~ Fixed in the backlog cleanup (2026-12-09): a crash that
  ends the app leaves `crash.notice` beside `crash.log`; the next start shows an error
  toast once (`app-crash-notice`, in all six `.ftl` files) with the log's path, after
  any restore offer, and removes the marker (design §17.9).
- ~~**macOS logout with the app open:** `applicationShouldTerminate:` always cancels,
  so a logout or restart stops at hitsounds-rs even with nothing unsaved (the app
  then closes). Replying `NSTerminateLater` would let the logout go on.~~ Fixed in the
  backlog cleanup (2026-12-09): the app publishes each frame whether a quit has to
  wait (`set_quit_blocked`). With nothing to wait for the method answers
  `NSTerminateNow`; otherwise `NSTerminateLater`. An approved exit (Discard, or a
  successful save) then leaves through the app's normal close, never through
  `replyToApplicationShouldTerminate:YES`: a yes makes AppKit terminate from inside an
  egui frame, and winit 0.30's `applicationWillTerminate:` handler would re-enter its
  borrowed event handler and abort (found in review; `platform` has no call for yes).
  Only a refusal (`refuse_quit`: Cancel, a failed save, a lost worker) is sent, so a
  logout stops (design §17.9). The app's side is tested on every OS, including that an
  approved quit closes the window and sends no reply. The AppKit calls are
  **unverified until a real Mac** (they compile on CI): a logout with nothing unsaved,
  one with unsaved changes answered by Save, Discard and Cancel, whether the UI keeps
  drawing while AppKit waits on `NSTerminateLater`, and whether closing the window
  ends the process while a quit is still waiting.
- **Reduce motion on Linux** reads GNOME's `enable-animations` once at start; other
  desktops and a change while running aren't seen.
- **Reveal on Linux** needs `dbus-send` (the `dbus` package, almost always
  installed); without it the folder opens instead.
- **The Mac test download is a zip in a zip:** GitHub zips every artifact, and the
  `.app` must stay in its own `ditto` zip to keep its signature and permissions.
