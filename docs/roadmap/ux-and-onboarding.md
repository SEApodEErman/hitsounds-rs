# Roadmap: UX & Onboarding Pass

Index: [roadmap.md](../roadmap.md) · Decisions: [decisions/ux-and-onboarding.md](../decisions/ux-and-onboarding.md) · Spec: [design/ux-and-onboarding.md](../design/ux-and-onboarding.md)

## Phase 1 — Core, session & worker plumbing
- [x] `osu-format`: parse `[Editor] Bookmarks:` (`OsuDocument::bookmarks`) with byte-identical round-trip test (D-159).
- [x] `hs-core`: pure `infer_slot` and `starter_drum_kit` helpers with unit tests (D-155, D-156).
- [x] `hs-session`: extract `bookmarks` and `kiai_ranges` on `Difficulty` / `Session`, plus `songs::detect_skins_dir()` (D-159, D-161).
- [x] `hitsounds-rs` shell plumbing: `crash::open_folder_in_explorer`, `Job::AddStarterKit`, smart slot inference on new sample channels, `ChooseSkin` default dir, `bookmarks` & `kiai_ranges` on `ProjectView`, `Intent::OpenFolder`, Export ↔ Project settings sync, and `PreviousBookmark` / `NextBookmark` actions & palette entries (D-155 to D-161).

## Phase 2 — UI implementation (parallel, disjoint modules)
- [x] **Views (`views.rs`)**: tabbed App settings + shortcut search, Required vs. Optional collapsible Home setup, `F1` Help *How it works* tab + Wiki link, and menu entries for starter kit and bookmark navigation (D-155, D-159, D-161).
- [x] **Export & Inspector (`export_view.rs`, `editor/inspector.rs`, `wiki/First-Project.md`)**: `"Base hitsounds only"` rewording, collapsible *Advanced options* with summary, *Configure…* links to Project settings, *Open output folder* + F5 hint on completion, and clickable Difficulty review stat filters (D-158, D-160).
- [x] **Editor & Timeline (`editor/{mod,canvas,paint,rail,grid,tests}.rs`)**: Base Reference Objects lane, interactive empty-timeline buttons + `Add channel ▾` starter kit, occupied slots in 3×4 matrix + narrow-rail pill, clickable Rail `Stem` setup popover, ruler Kiai / Bookmarks / Redline BPMs + bookmark stepping, and clickable timecode jump/paste (D-154, D-155, D-157, D-158, D-159).

## Phase 3 — Verification & release readiness
- [x] `cargo test --workspace` and `cargo clippy --workspace --all-targets` pass cleanly.
- [x] All checklist items marked done and committed cleanly.

## Follow-up — Guide objects drawn osu!-style (D-162)
- [x] `hs-session`: `Session::object_timelines()`; worker caches `ProjectView::guide_objects` with `guides`.
- [x] `editor/{model,paint,canvas}.rs`: `Objects::reference`, Guide strip drawn through `object_lane` in a read-only neutral look, hover names the object kind (all six locales).
- [x] Tests: slider head/tail pair into one body, hover/seek, and a drag on the Guide edits and selects nothing.
