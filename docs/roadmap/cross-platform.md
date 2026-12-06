# Roadmap: macOS and Linux (D-163 to D-170)

Active roadmap: [roadmap.md](../roadmap.md) · Spec: [design/cross-platform.md](../design/cross-platform.md) · Decisions: [decisions/cross-platform.md](../decisions/cross-platform.md)

## macOS and Linux (planned, D-163 to D-170)
Spec: [design/cross-platform.md](../design/cross-platform.md) §17. §17.13 gives the order
and §17.15 lists what is settled.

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

  *Verified:* `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D
  warnings` pass on Windows and in WSL Ubuntu, where the six path tests that failed
  before now pass. The portable crates also pass with the temp folder behind a symlink,
  as macOS has `/var` → `/private/var`. Not yet run on a Mac or on the CI matrix, and
  the Wine and Wine-prefix behaviour is still **unverified** (Phase 4).
- [ ] **Phase 2, compiles everywhere (§17.11, §17.6).**
  - Remove the `cfg(windows)` gates and add `platform/` with no-op versions.
  - Fix the Cargo features (`eframe` x11/wayland, `rfd` portal) and `build.rs`
    (runtime copy, `winresource`).
  - Restart audio after a device change on every OS. Agree on a sample rate. Handle
    every sample format.
  - Let the updater check without write access.
  - CI matrix on Windows, macOS and Linux.
- [ ] **Phase 3, platform layer (§17.3, §17.9, D-164).**
  - Window frame for each OS.
  - File paste, and drop position with a fallback.
  - Alt+Space.
  - File dialogs on the UI thread.
  - Cmd+Q through `request_exit`.
  - Crash dialog safety.
  - UI locale, reveal and open folder, open URL, process lookup, local time.
- [ ] **Phase 4, osu! under Wine (§17.5, D-167).** Prefix search and `dosdevices`
  path conversion for `BeatmapDirectory`. Confirm on real installs and record the
  results in `findings.md`.
- [ ] **Phase 5, shortcuts and copy (§17.7, §17.10).**
  - `⌘` labels, the keycap font fallback, and Mac defaults (Backspace deletes).
  - OS-neutral wording in all six `.ftl` files.
- [ ] **Phase 6, drum separation (§17.8, D-168).** POSIX fetch script, runtime names
  for each OS, `make-drums-model.sh`, and requirements locked for each platform.
- [ ] **Phase 7, packaging and updates (§17.11, D-169, D-170).**
  - An ad-hoc-signed `.app` in a `.dmg`, with `Info.plist`/`.icns`.
  - An AppImage (static runtime, glibc 2.35 floor) with a `.desktop` file.
  - `package.sh` and debug symbols for each OS.
  - Release jobs for each OS, with the new files in the signed `SHA256SUMS.txt`.
  - Notify-only updater on macOS and Linux.
  - *Open Anyway* steps in the release notes and wiki.
- [ ] **Phase 8, hands-on QA (§17.12).** Export, then play in osu! under Wine on
  macOS and Linux, plus the manual checklist. Then update `CLAUDE.md`, the crate
  description, and the Windows wording in D-74, D-132 and D-133.
