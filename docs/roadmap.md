# Roadmap

## M0: Scaffold ✅ (2026-11-10)
- Cargo workspace (`osu-format`, `hs-core`, `hs-audio`, `hs-export`) and an egui app shell.
- Lossless `.osu` document; timing points; hit objects; `TimingPointChange` port.
- Project model + JSON; projection; hierarchy packing; index schema; osu! resolve.
- WAV encoder, 44-byte blank, RC sample checks, backups, `apply_hits`.
- Documentation: findings, methodology, architecture, decisions, references.

## M1: Channels, timeline, preview ✅
- Open a mapset: list diffs, read red lines, build the beat-snap grid.
- Channel CRUD and reordering (priority); sample browser + import into `samples/`.
- Custom-drawn timeline: zoom/scroll, snap divisor, place/remove/drag events, select.
- Audio engine: cpal + symphonia + rubato; play/pause/seek/rate; music + hitsound voices.
- Preview through `hs_core::resolve` + packing (exact osu! simulation, D-26).
- Skin folder setting (D-30), with a warning if a needed default sample is missing.
- Project save/load, undo/redo.

## M2: Export, merging and indices ✅
- Render mixes (`hs-audio::mix`) per `(index, slot)`; WAV output.
- Saved schema with growth; export manifest; stale-file cleanup.
- RC check UI with auto-fixes (trim leading silence, pad to 25 ms).
- Hitsound-only `.osu` export.
- Parity tests against Mapping Tools Hitsound Studio output.

## M3: Stem toggle ✅
- One stem file per project; Original ↔ Stem toggle (keyboard shortcut); seamless switch.

## M4: Per-difficulty projection and overrides ✅
- Diff tabs; diff objects lane; matched/fallback/orphaned/tick states on the timeline.
- Override editing (add/remove/mute/replace/slider body), per-diff fallback, leniency.
- "Mute slider ends" dialog (divisors, muted divisors, min length, set/index/volume), with a preview of the affected ends.
- Tick rendering writer: set the slider's object set to Auto, add the tick greenline, revert at +5 ms.

## M5: Direct write + live sync ✅
- Backups → `apply_hits` → verify → write, for every enabled diff (D-19).
- Diff/preview of what will change before writing.
- Watch mapset `.osu` files (`notify`), re-project on change (D-20).

## MVP feedback round (2026-11-10)
- Recent projects on the home screen and in the app menu (D-41).
- App-wide skin folder in Settings, migrated from older projects (D-40).
- osu!-style wheel: seek by snap, Alt zoom, Ctrl divisor; stable snap colours (D-42).
- Compact editor layout with live-apply panels (D-43).
- Master volume envelope with ramps, shared or per difficulty (D-44).
- Sample library browser with audition and drag-and-drop (D-45).
- Alt+Space plays instead of opening the window menu (D-46).
- Box select by dragging, cross-channel moves, double-click rename (D-47).

## Verification

- Synthetic standard and catch difficulties exercise the desktop workflow and
  export. Rust tests check backup bytes, stale previews, rollback, repeated
  writes, and `.osu` round-tripping.
- The hierarchy parity fixture compares generated sample names and resolved
  sets, indices, and volumes against Mapping Tools 1.12.20 Hitsound Studio
  output from the same synthetic layers.
- Playback timing and sample selection are tested in the mixer and simulator.
  Listening to the exported map in osu!stable is **unverified in-game**.

## Editor workspace (D-48 to D-65)
Windows-only egui app, FL Studio-style workspace (D-61) on the quiet graphite palette
(D-60, D-63), flagship polish.
See [design.md](design.md) §8 for the steps.
- [x] `hs-session`, the GUI-free session layer (D-48).
- [x] Flagship shell (D-55) with theme tokens, fonts, icons, reduced motion, custom title bar
  (D-57), guided first run, create/open, settings, a project popover, worker, and toasts.
- [x] Timeline with ghost hits, diff outlines and
  projection marks. Gesture tests cover §8 step 3; the 144 Hz budget test (`cargo test
  --release -- --ignored fit_to_song_frame_budget`) measured p95 2.8 ms CPU with 30 channels
  and 43,200 hits.
- [x] Rail, inspector, library, difficulty panel with issue list (N / Shift+N) and timeline overrides.
- [x] Export view with an automatic preview and a changed-lines `.osu` diff.
- [x] Ctrl+K command palette (D-59).
- [x] FL Studio-style workspace (D-61 to D-65): menu bar and hint bar, toolbar with Draw /
  Paint / Erase / Select, channel rack with step pads, mute lights and volume knobs, docked
  Browser, Channel settings, Difficulty review and Mixer (F8, F6, F7, F9), labelled panels.
  The frame-budget test now covers both zooms: p95 1.7 ms fitted, 1.6 ms with step pads.
- [x] New project from a mania hitsound layer diff (D-66), change the mapset (D-67),
  interface scale (D-68).
- [ ] Hands-on pass over a real mapset.

## Built-in drum separation ✅ (D-70 to D-74)
Separate the drum stem inside the app instead of importing one from a website.
- [x] **Phase 0, spike (go/no-go): go.** See `tools/demucs-export/README.md` for results.
  - [x] Export script (`tools/demucs-export/export_drums_onnx.py`): the drums model of
    `htdemucs_ft` to ONNX (opset 17, 185 MB fp32) with the STFT outside the graph.
  - [x] NumPy reference of the outside parts (`reference.py verify`): 92.5 dB SNR
    against PyTorch Demucs on a synthetic signal, exact length.
  - [x] Timing (6-core desktop CPU, entry-level GPU): CPU 2.7 s per 7.8 s segment, about 2 minutes
    for a 4-minute song. DirectML was slower and wrong, so v1 is CPU only (D-72).
  - [x] Listening test on one of the user's songs: "decent, I can work with this".
    Not a 1:1 match for vocalremover.org, which stays available through import.
- [x] **Phase 1, `hs-separate`.** Resampling, normalisation, torch-compatible STFT/iSTFT,
  Demucs padding and complex-as-channels, chunked overlap-add, `ort` 2.0.0-rc.13 CPU
  session (runtime loaded at run time, model inputs and outputs checked), progress and
  cancel. 16 tests with stand-in models (no weights in CI): STFT round trip and torch
  scaling, overlap-add reproduces the input at any length, a click keeps its sample
  (also through 48 kHz), the spectral branch lines up, cancel and progress, wrong-shape
  model. Ignored `tests/parity.rs` with the real model: **92.5 dB SNR against PyTorch
  Demucs**, 12 s for 20 s of audio on a 6-core desktop CPU.
- [x] **Phase 2, session (`hs_session::separation`).** Separation on its own thread with
  stages, per-segment progress and cancel; peak limiting, OGG write and decode check
  (D-73); `audio.stem_origin`; reuse for the same song and model, including stems in the
  undo history; out-of-date warning from the mapset watcher; one undo step. Tests: the
  whole flow with a synthetic song (apply, song changes, warning, undo, reuse), plus an
  ignored end-to-end run with the real model (`tests/separation.rs`: 12 s of 48 kHz
  audio in 10.6 s, exact length, reuse, cancel writes nothing).
- [x] **Phase 3, UI.** Drum stem section in Project settings (Separate from song or
  again, Import file…, Remove); progress card with segment count, time left and Cancel;
  drums model in App settings (checked when chosen); optional step in Get set up and an
  offer after creating a project; Tools menu and palette entries; the disabled Stem
  toggle says how to get one. Checked on screen with the QA hooks on a synthetic 30 s
  song: separate, listen to the stem (T), reuse, out-of-date warning after replacing the
  song, cancel, undo.
- [x] **Phase 4, docs and packaging.** ONNX Runtime 1.31.1 CPU bundled next to the exe
  (D-74, `tools/fetch-onnxruntime.ps1`); `THIRD_PARTY_NOTICES.md`, architecture,
  methodology, project format, README, CLAUDE.md.
- **Not checked yet:** a separation of a full song in the release build through the UI
  (the 4-minute song was separated through the Python reference in phase 0, and 20 s
  through Rust), the model picker dialog itself (the QA run set the model in the
  settings file), and listening to the stem in game.

## Hands-on pass follow-ups (2026-11-14)
- [x] Empty objects keep the custom index before them when it has no file for their
  hitnormal, so the map stops switching back to the skin's index around them (D-81).
- [x] Mapset picker over the osu! Songs folder, cached list seeded from `osu!.db`,
  projects folder, moved-mapset recovery (D-82). First scan of 8,261 mapsets 0.5 s.
- [x] Starting maximized fills the screen; Restore returns to the earlier size (D-83).
- [x] Tiny viewport frames no longer panic when the editor's 30% panel-width cap drops
  below its 220 px minimum. A synthetic UI regression reproduces the reported bounds
  and checks zero-size frames and restoration while refresh disables editing, with
  animations on and off.
- [x] Verify empty objects staying on a custom index without `<set>-hitnormal<idx>` fall
  back cleanly to the skin hitnormal (D-81).

## Tester feedback (2026-11-14)
- [x] Tools reordered to Select, Draw, Paint, Delete on keys 1–4 (D-86).
- [x] Listening levels take a typed value (D-87).
- [x] Copy, cut and paste of hits at the playhead, replacing the pasted span (D-88).
- [x] Hit volume lane: Ctrl+click adds a point, a click on a point switches ramp and step (D-89).
- [ ] Check all four on screen in a real mapset.

## Alpha release (D-84, D-85)
- [x] Background update check, download and checksum, applied on exit (installer or
  portable swap), *Restart now* toast and App settings section (D-84). Unit tests for
  release choice, checksum lists and the flat-archive rule.
- [x] Inno Setup per-user installer, portable zip, `tools/package.ps1` (D-85).
- [x] CI workflow; release workflow that drafts a GitHub release from a version tag.
- [x] Push the repository to GitHub (public) and tag `v0.1.0-alpha.1` (and `alpha.2`).
- [ ] End-to-end portable update test: check that the portable zip swap updates and
  restarts cleanly (installed copy verified on `alpha.2` → `beta.1`).
- ~~Code signing before a wider release.~~ Dropped (user decision, 2026-12-02, D-85).

## Beta release (D-85)
- [x] Version `0.1.0-beta.1`; alpha installs pick it up (unit test in `update.rs`).
- [x] Push `main` and tag `v0.1.0-beta.1`; review the drafted notes and publish.
- [x] Check that an installed `alpha.2` updates to the beta and restarts. The user
  confirmed it works (2026-11-24), and that the app runs on Windows 10.

## Second beta (D-85)
- [x] Version `0.1.0-beta.2`: keysounds, the piano roll and MIDI import (D-96 to
  D-110), the Ogg Vorbis timing fix (D-111) and the new-user pass (D-112 to D-118).
  A `beta.1` install picks it up (unit test in `update.rs`).
- [x] Push `main` and tag `v0.1.0-beta.2`; review the drafted notes and publish.

## Third beta (D-85)
- [x] Version `0.1.0-beta.3`: the tester feedback round (D-121 to D-125): the drums
  model from one script, the kept playhead, step hit volume with in-place switching,
  samples dropped or pasted from Explorer, and the optional Sets merged review. A
  `beta.2` install picks it up (unit test in `update.rs`).
- [x] Push `main` and tag `v0.1.0-beta.3`; review the drafted notes and publish.

## Fourth beta (D-85)
- [x] Version `0.1.0-beta.4`: the security hardening (D-126 to D-133): safe project
  names, network paths only on trusted servers, signed updates, a pinned and audited
  workflow, decoder panics as errors, recovery copies of unsaved changes, DLL search
  limited to System32, and a hash-locked drums model script. A `beta.3` install picks
  it up (unit test in `update.rs`).
- [x] Push `main` and tag `v0.1.0-beta.4`; review the drafted notes and publish.

## Fifth beta (D-85)
- [x] Version `0.1.0-beta.5`: sample set merges marked on the channel and its hits
  (D-134), not only in the Difficulty review. A `beta.4` install picks it up (unit
  test in `update.rs`).
- [x] Push `main` and tag `v0.1.0-beta.5`; review the drafted notes and publish.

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
- [ ] Push `main` and tag `v1.0.0`; review the drafted notes, publish, and run
  `tools/publish-wiki.ps1`.

## Keysounds, piano roll and MIDI import ✅ (D-96 to D-110)
GitHub issue #2. Spec: [design.md](design.md) §12; it lists what the user already
decided (§12.18); no planning questions are open. Everything ships in one
release; the phases are build order.
- [x] **Phase 1, core model.** Channel kind, `Note`, note edits and the events
  invariant (D-96); packing expands notes with velocity volumes (D-98); project format
  2 loading format 1 (D-105); move `BeatGrid`'s time logic into `hs-core`; the
  preview's limit of 8 overlapping playbacks per file, 5 for skin defaults (OQ-11,
  design.md §12.8). Build-time calls are D-106. The *cut short* issue-list entry
  (§12.8) moves to phase 3, with the issue list.
- [x] **Phase 2, sound sources.** Kit detection, note names, middle-C guess, variants,
  missing keys, copying used keys (D-99); SoundFont list, rendering with `rustysynth`
  and the render cache (D-100); decoding 32-bit float and integer WAVs. Synthetic
  fixtures only. Kit detection was also run (ignored test, `HITSOUNDS_RS_KIT_LIBRARY`)
  against the user's own library: four length variants of one piano grouped, C5
  guessed from A1–C9, numbered samples not taken for a kit (D-106).
- [x] **Phase 3, piano roll.** Instrument lanes in the rack; the piano roll dock with
  tools, fold, velocity lane, object guides, Group selection, difficulty-layer limits
  (D-97); kittest
  for every gesture; frame budget re-measured with a dense part open. Kits in the
  Browser and on the rack, instrument lanes on the timeline, Channel and App settings
  for kits and SoundFonts, and the piano roll with its keys (F10, Ctrl+G, the arrows)
  are built (D-108); kittest covers every gesture, and with 5,000 notes open the frame
  budget's p95 is 2.3 ms. The Difficulty review lists *No sample for this key* and
  *Cut short*, and export warns about notes that make no sound.
- [x] **Phase 4, MIDI import.** Parsing with `midly`; absolute and map timing, snap
  (D-102); grouping (D-103); the import tab with ghosts that play, mapping rows, saved
  maps and summary; one-step commit (D-101).
- [x] **Phase 5, linked reload.** `midi_links`, watcher, toast, the difference rules,
  Edit link settings and Unlink (D-104).
- [x] **Phase 6, docs and QA.** Decisions (D-108 to D-110), findings, architecture,
  project-format, README, `THIRD_PARTY_NOTICES.md` (`midly`, `rustysynth`). On-screen
  passes with the QA hooks on a synthetic kit and synthetic MIDI: the piano roll and its
  keys (with real F10 presses), the import tab with ghosts, a kit dropped on a row,
  Import, and a linked file changed on disk, its toast and Reload.
- [ ] The user's hands-on pass with real kits, a SoundFont and a real DAW export.

## Hitsound import with merges taken apart ✅ (D-135 to D-140)

Spec: design.md §13. Import one hitsounded difficulty (standard, catch or mania) into
the open project or a new one, splitting merged samples into their parts so keysounds
can be added on top.

- [x] **Phase 1, the split.** Sound identity and the NNLS split in `hs-audio::unmix`
  (D-136).
- [x] **Phase 2, the model.** Resolving edges, home slots, the rebuilt order, channels
  at their most common volume, and the check, in `hs-core` (D-135, D-137, D-138).
- [x] **Phase 3, the session.** The worker job, the pending import, matching existing
  channels, the commit, for all three modes (D-139).
- [x] **Phase 4, the tab.** *Hitsound import* in the right dock, the entry points and the
  New project choice, with kittest.
- [x] **Phase 5, docs and QA.** Decisions (D-140), findings §14, architecture, the
  wiki. An on-screen pass with the QA hooks on a synthetic mapset: a dropped `.osu`
  starting a project, the tab with its ghosts, Mixes, Import, and the same difficulty
  dropped again reusing all six channels. The ignored tests ran the split and the
  plan on the planning mapset (`HITSOUNDS_RS_UNMIX_MAPSET`, `HITSOUNDS_RS_IMPORT_OSU`).
- [x] The user's hands-on pass with a real hitsounded set (confirmed in osu!stable,
  2026-12-02; keysounds workflow polish continues post-v1).

## Custom slider ticks, slides and whistles ✅ (D-142 to D-147)
Spec: [design.md](design.md) §14; §14.12 lists what the user already decided; no planning
questions are open.

- [x] **Phase 1, core model (`hs-core`).** `SliderSample`, `PerSet`, `SliderDefaults`
  (`slider.rs`), project format 3 upgrading legacy `mute_slider_slides` /
  `mute_slider_ticks` (D-142, D-146), extended `Override::SliderBody` (D-144),
  `CustomIndex::needs_file` for `SkinSlider`, `Edge.combo_number` in `DiffTimeline`
  (D-147), unit and JSON round-trip tests.
- [x] **Phase 2, packing, export and preview (`hs-export`).** Mapset/sample-set default
  slider rendering at custom indices and preview parity (D-142, D-143); per-slider
  `SliderBody` slot packing with anti-leakage (including stale saved-schema protection),
  empty-head handling, mid-slider index propagation with manifest restoration and
  `slider::slides` verification (D-144); sustained-sample `checks.rs` rule (D-145); full
  export, preview and re-export tests.
- [x] **Phase 3, session (`hs-session`).** Copy-into-`samples/` helper and `NetworkTrust`
  for slider samples (`import_slider_sample`), `hs_import.rs` migration, audition
  (`audition_slider_sample`) and sustained-aware preview cache (`auto_fix_with`).
- [x] **Phase 4, UI (`hitsounds-rs`).** Project settings *Slider sounds*, Export view
  summary, osu!-style Objects lane (combo numbers, projection-state rings, clickable &
  multi-selectable slider bodies, 2-button Slide/Whistle drop popover, D-147),
  Difficulty review single/batch Selected slider body inspector, with kittest.
- [x] **Phase 5, docs and verification.** Updated `decisions.md`, `project-format.md`,
  `findings.md`, `design.md` and `roadmap.md`; `cargo clippy --workspace --all-targets
  -- -D warnings` and `cargo test --workspace` pass.
- [x] Verified in osu!stable that mid-slider SV greenlines keeping both the custom index
  and resolved sample set let a custom `sliderslide` loop seamlessly (D-144), and fixed
  mid-slider `sample_set` propagation/restore for `SampleSet::Auto` custom-body sliders.
- [x] **In-app backup restore (D-149):** list and atomically restore direct-export backups
  from the Export view (and the Export complete screen) with inline confirmation,
  pre-restore safety backup, generated-file cleanup, manifest update, and mapset reload.
- [x] Hands-on pass on a real mapset for custom slider sounds and the osu!-style Objects
  timeline (verified in osu!stable, 2026-12-02).

## Localization (planned, D-150 to D-153)
Spec: [design.md](design.md) §15; §15.8 lists what the user already decided; no planning
questions are open. Ships English (`en`) plus Japanese (`ja`), Simplified Chinese
(`zh-CN`), Korean (`ko`), Russian (`ru`) and Spanish (`es`) via embedded Fluent (`.ftl`)
files and a bundled open-source CJK fallback font.
- [ ] **Phase 1, foundation & fonts.** Add `fluent-bundle` + `unic-langid`; bundle
  `NotoSansCJK-Regular.ttc` + `NotoSansCJK-OFL.txt` (verify `ab_glyph` TTC face loading
  and Inter Cyrillic coverage); add `AppSettings.language` (`hs-session`); implement
  `i18n.rs` (Windows UI locale detection, epoch-cached plain-string lookup,
  `set_use_isolating(false)`, `t`/`tf`/`t_en`); wire locale-aware font selection in
  `theme.rs`; add the native-name Language selector in App settings; add `.ftl` syntax,
  key-parity and glyph-coverage tests.
- [ ] **Phase 2, shell, settings & dialogs (`en.ftl`).** Extract strings across
  `views.rs`, `palette.rs` (with dual-language English + active-locale search, D-153),
  `mapsets.rs`, `keys.rs`, `update.rs`, `crash.rs`, `main.rs`, and `export_view.rs`.
- [ ] **Phase 3, editor workspace (`en.ftl`).** Extract strings across `editor/*.rs`,
  `widgets.rs`, `app.rs`, and `worker.rs`, mapping structured core/export/session
  warnings and errors to Fluent keys at the UI boundary (keeping core crates pure, D-48).
- [ ] **Phase 4, translations (`ja`, `zh-CN`, `ko`, `ru`, `es`).** Author complete,
  natural translations for all five languages with a consistent osu! hitsounding
  glossary (keeping canonical osu! technical terms clear, D-153) and pass 100 % key,
  variable and glyph-coverage checks.
- [ ] **Phase 5, layout audit, packaging & docs.** Run on-screen QA captures across all
  six locales at 1440 × 860 and 940 × 560 to fix any clipping or overflow; re-verify the
  144 Hz frame-budget tests; update `THIRD_PARTY_NOTICES.md`, `tools/package.ps1`,
  `installer/hitsounds-rs.iss`, `decisions.md`, `roadmap.md` and `wiki/`.

## Later (post-v1)
- Keysounds workflow polish and remaining features.
- Loop range, tap-to-record (D-53). Copy/paste of hits is done (D-88).
- Opt-in storyboard-sample fallback (D-06).
- Audibility lint (OGG export for gameplay sounds is done, D-69).
- osu!lazer support.
- Onset/spectrogram assists (D-23 says not needed now).
- Optional silent slider ends with a 44-byte blank index (OQ-7).
