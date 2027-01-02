# Roadmap

Active and planned milestones live here; each larger planned feature gets its own file in
[`roadmap/`](roadmap/). Completed pre-v1 and v1 checklists live in
[roadmap/archive.md](roadmap/archive.md).

## v1.0.0 release (D-85)
- [x] Version `1.0.0`: hitsound import with unmixing and per-diff overrides (D-135 to
  D-141), custom slider sounds and osu!-style Objects timeline (D-142 to D-148,
  project format 3), in-app backup restore (D-149), workspace-wide hardening and
  large-project performance optimizations, and portable `.pdb.old` cleanup. A
  `0.1.0-beta.5` install picks it up and `1.0.0` ignores later prereleases (unit test
  in `update.rs`).
- [x] Real-mapset verification in osu!stable and shared local builds completed by the
  user; keysounding remains functional end-to-end with further workflow polish planned
  post-v1.
- [x] Push `main` and tag `v1.0.0`; review the drafted notes, publish, and run
  `tools/publish-wiki.ps1`.

## v1.1.0 release
- [x] Version `1.1.0`: the UX and onboarding pass (D-154 to D-161; see
  [roadmap/ux-and-onboarding.md](roadmap/ux-and-onboarding.md)) and its polish
  follow-ups, the wiki pages and screenshots for it. Project format unchanged (3). A
  `1.0.0` install picks it up (unit test in `update.rs`).
- [x] Push `main` and tag `v1.1.0`; review the drafted notes, publish, and run
  `tools/publish-wiki.ps1`.

## v1.2.0 release
- [x] Version `1.2.0` (user, 2026-12-12; replaces the planned 1.1.1 patch): the app in
  six languages (D-150 to D-153), the Base Guide drawn osu!-style (D-162), macOS and
  Linux with the `.dmg` and the AppImage (D-163 to D-170), times truncated as stable
  keeps them with hit volume read at `+5 ms` (D-171), and the song overview seek bar
  (D-172, issue #3). Project format unchanged (3). A `1.1.0` install picks it up, and
  it is the first release macOS and Linux builds are told about (unit test in
  `update.rs`).
- [x] Push `main` and tag `v1.2.0`; review the drafted notes, publish, run
  `tools/publish-wiki.ps1`, and close issue #3.
- [ ] After the release (user, 2026-12-12: ship without waiting for them): the macOS
  and Linux hand checks under *Resume here* in
  [roadmap/cross-platform.md](roadmap/cross-platform.md). A problem they find goes in a
  1.2.1.

## v1.3.0 release
- [x] Version `1.3.0` (2026-12-13): the tester-feedback round after v1.2.0 (D-173 to
  D-181: a missing difficulty can leave the project, Left and Right step a snap, row
  tints and heights, channel groups, On shared hits, per-channel volume curves, silence
  trimmed on load, linked pattern clips), its UX pass (D-182 to D-191), keysound
  folding on hitsound import (D-192) and the song audio chooser with per-difficulty
  playback (D-193), with wiki pages and screenshots for them. **Project format 4**
  (D-181): 1.2.0 and older can't open a project saved by 1.3.0. A `1.2.0` install
  picks it up on every OS (unit test in `update.rs`).
- [x] Push `main` and tag `v1.3.0`; published.
- [x] The checks in
  [roadmap/tester-feedback-1-2.md](roadmap/tester-feedback-1-2.md) (2026-12-24).

## v1.3.1 hotfix
- [x] Version `1.3.1` (2026-12-13): keeps piano roll drags active through note previews,
  queues transport commands if a preview holds the session lock, and keeps the note
  clipboard, keyboard focus, Clips strip, Edit menu and command palette in sync across
  seeks and instrument switches. Same project format 4 as 1.3.0. A `1.3.0` install picks
  it up on every OS (unit test in `update.rs`).
- [x] Push `main` and tag `v1.3.1`; published.

## v1.3.2 patch
- [x] Version `1.3.2` (2026-12-18): an App settings toggle that locks the playhead
  while clicking or dragging the song overview (D-194, issue #4; off by default), and
  release notes and a wiki step for a macOS app that bounces in the Dock (D-169).
  Same project format 4 as 1.3.0. A `1.3.1` install picks it up on every OS (unit
  test in `update.rs`).
- [x] Push `main` and tag `v1.3.2`; published.

## v1.4.0 release
- [x] Version `1.4.0` (2026-12-21): large sample libraries in the Browser (D-195 to
  D-199: no file limit, a saved index per library folder, Recent, Favourites, search
  in a folder, a long-path-aware Windows manifest), mixer faders that turn with the
  mouse wheel (D-200) and the mascot app icon (D-201). Same project format 4 as 1.3.0.
  A `1.3.2` install picks it up on every OS (unit test in `update.rs`).
- [x] Push `main` and tag `v1.4.0`; published.
- [x] The hand checks in [roadmap/large-libraries.md](roadmap/large-libraries.md)
  (2026-12-24).

## v1.5.0 release
- [x] Version `1.5.0` (2026-12-22): a custom default hitnormal and fallback (D-202),
  sample shaping (D-203), edge auto-scroll and exact volumes (D-204, D-205, D-207),
  FL-style patterns (D-206), licences for everything shipped (D-208) and a warning when
  there is no audio device (D-209), with shorter wiki pages and new screenshots.
  **Project format 5**: 1.4.0 and older can't open a project saved by 1.5.0. A `1.4.0`
  install picks it up on every OS (unit test in `update.rs`).
- [x] Push `main` and tag `v1.5.0`; published, with the wiki.

## v1.5.1 patch
- [x] Version `1.5.1` (2026-12-23): the fixes from a review of the whole codebase. No
  crash on short names that aren't Latin letters (D-126), a limit on slider repeats and
  ticks (D-210), kit names every OS can open again (D-211), hitsound imports that retry
  a failed copy (D-212), portable updates that lose nothing when they fail (D-213), and
  separation, Songs scan and SoundFont errors that no longer close the app (D-130).
  Same project format 5 as 1.5.0. A `1.5.0` install picks it up on every OS (unit test
  in `update.rs`).
- [x] Push `main` and tag `v1.5.1`; published.

## v1.5.5 release
- [x] Version `1.5.5` (2026-12-25): hitsound templates in the Browser (D-216), new combos
  and no stacking in the difficulties made for hitsounds alone (D-214), a hidden combo
  option (D-217), and editor fixes (Escape in rename boxes and the Samples search, the
  right dock's tabs, pasting files on the Patterns tab), with the wiki and its Browser
  screenshots brought up to date. Same project format 5 as 1.5.0. A `1.5.1` install picks
  it up on every OS (unit test in `update.rs`).
- [x] Push `main` and tag `v1.5.5`; published, with the wiki.

## v1.5.6 patch
- [x] Version `1.5.6` (2026-12-30): on Windows, a playhead that stays with the sound when
  the output delay is misreported (D-218; the tester's report could not be reproduced, so
  the cause is unverified), and D-Bus crates patched for three advisories
  (RUSTSEC-2026-0724, 0740 and 0741). The rest is internal: `app.rs` and the editor's
  `mod.rs` split
  into smaller files, and a film-capture build that releases leave out. Same project
  format 5 as 1.5.5. A `1.5.5` install picks it up on every OS (unit test in `update.rs`).
- [x] Push `main` and tag `v1.5.6`; published.
- [ ] The tester who reported the drifting playhead confirms it stays right after an hour
  or more.

## v1.5.7 patch
- [x] Version `1.5.7` (2027-01-02): hotfixes for mixed-sample loudness and custom default
  hitnormal volume. Merged samples now sum unnormalized in float and run through Mapping
  Tools' `SoftLimiterEffect` before 16-bit WAV and Ogg Vorbis output (and matching
  preview) instead of whole-buffer peak normalization, keeping quiet bodies and tails at
  full level while leaving 32-bit float WAV unclipped (D-219). Empty objects playing a
  Match-hit default hitnormal fallback keep the difficulty's existing greenline volume
  when no Hit Volume curve is drawn, with Direct-export baseline volumes tracked in the
  manifest across re-exports and previews (D-220), plus `zbus` updated to 5.19.3 for
  RUSTSEC-2026-0752. Same project format 5 as 1.5.6. A
  `1.5.6` install picks it up on every OS (unit test in `update.rs`).
- [ ] Push `main` and tag `v1.5.7`; the user reviews the drafted notes and publishes.

## Planned milestones

| Milestone | Decisions | Checklist |
|---|---|---|
| macOS and Linux | [D-163 to D-170](decisions/cross-platform.md) | [roadmap/cross-platform.md](roadmap/cross-platform.md) |
| Song overview seek bar (issue #3) and playhead lock (issue #4) | [D-172, D-194](decisions/song-overview.md) | [roadmap/song-overview.md](roadmap/song-overview.md) |
| Tester feedback after v1.2.0 (built and checked, project format 4) | [D-173 to D-181](decisions/tester-feedback-1-2.md) | [roadmap/tester-feedback-1-2.md](roadmap/tester-feedback-1-2.md) |
| UX pass on the tester-feedback round (built and checked) | [D-182 to D-191](decisions/tester-feedback-1-2-ux.md) | [roadmap/tester-feedback-1-2-ux.md](roadmap/tester-feedback-1-2-ux.md) |
| Large sample libraries (built and checked; for a tester with more than 20,000 samples) | [D-195 to D-199](decisions/large-libraries.md) | [roadmap/large-libraries.md](roadmap/large-libraries.md) |
| v1.5.0 release (built and checked, project format 5): Default hitnormal, Sample shaping (>100 % gain, waveform, cut, speed), edge auto-scroll, precise volume entry, FL-style patterns | [D-202 to D-206](decisions/default-hitnormal.md) | [roadmap/v1-5-0.md](roadmap/v1-5-0.md) |
| Hitsound templates in the Browser (unifying the D-155 starter drum kit) | [D-216](decisions/templates.md) | [roadmap/templates.md](roadmap/templates.md) |

**The macOS and Linux port is on `main`** (merged 2026-12-12, before packaging, by the
user's choice). The macOS title bar and packaging are built too; they go out in
v1.2.0 once a few hand checks pass on a Mac: start at *Resume here* in
[roadmap/cross-platform.md](roadmap/cross-platform.md).

## Later (post-v1)
- Keysounds workflow polish and remaining features.
- Loop range, tap-to-record (D-53). Copy/paste of hits is done (D-88).
- Quick Listening Volume popover on the toolbar (deferred from UX pass).
- Visible Command Palette trigger & synonym search (deferred from UX pass).
- Opt-in storyboard-sample fallback (D-06).
- Audibility lint (OGG export for gameplay sounds is done, D-69).
- osu!lazer support.
- Onset/spectrogram assists (D-23 says not needed now).
- Optional silent slider ends with a 44-byte blank index (OQ-7).

## Completed milestones

Full checklists and verification notes live in [roadmap/archive.md](roadmap/archive.md).

| Milestone | Decisions | Spec |
|---|---|---|
| M0–M5 & MVP feedback round | [D-01 to D-47](decisions/core-and-mvp.md) | [architecture.md](architecture.md) |
| Editor workspace (FL-style UI, palette, scale) | [D-48 to D-69](decisions/editor-workspace.md) | [design/workspace.md](design/workspace.md) |
| Built-in drum separation (HT-Demucs FT / ONNX) | [D-70 to D-74](decisions/drum-separation.md) | — |
| Alphas, betas 1–5, auto-updater & security hardening | [D-75 to D-95](decisions/releases-and-feedback.md), [D-119 to D-133](decisions/security.md) | — |
| Keysounds, piano roll and MIDI import | [D-96 to D-118](decisions/keysounds-and-midi.md) | [design/keysounds.md](design/keysounds.md) |
| Hitsound import with NNLS unmixing & per-diff overrides | [D-134 to D-141](decisions/hitsound-import.md) | [design/hitsound-import.md](design/hitsound-import.md) |
| Custom slider ticks/slides/whistles & backup restore | [D-142 to D-149](decisions/custom-sliders.md) | [design/custom-sliders.md](design/custom-sliders.md) |
| UX & onboarding pass | [D-154 to D-162](decisions/ux-and-onboarding.md) | [design/ux-and-onboarding.md](design/ux-and-onboarding.md) |
| Localization (6 languages, Fluent `.ftl`, bundled CJK font); checklist in [roadmap/localization.md](roadmap/localization.md) | [D-150 to D-153](decisions/localization.md) | [design/localization.md](design/localization.md) |
