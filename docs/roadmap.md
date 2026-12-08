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
- [ ] Push `main` and tag `v1.1.0`; review the drafted notes, publish, and run
  `tools/publish-wiki.ps1`.

## Planned milestones

| Milestone | Decisions | Checklist |
|---|---|---|
| macOS and Linux | [D-163 to D-170](decisions/cross-platform.md) | [roadmap/cross-platform.md](roadmap/cross-platform.md) |

**The macOS and Linux port is in progress on the `cross-platform` branch** (pushed to
`origin`; it merges into `main` when the port is done). This copy of the port's docs
is out of date. To resume, read `docs/roadmap/cross-platform.md` *on that branch*
(`git show origin/cross-platform:docs/roadmap/cross-platform.md`) and start at its
*Resume here* section. As of 2026-12-08, Phases 1, 2, 3a, 5 and 6 are closed; the Mac
test build is ready for hands-on testing before Phase 3b, with Phases 4, 7 and 8 left.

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
