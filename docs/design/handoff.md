# Design: Workspace status & handoff (§11)

Index: [design.md](../design.md) · Workspace spec: [workspace.md](workspace.md)

## 11. Where we left off (2026-11-13)

Current state:

- **Steps 1–5 are implemented, and the workspace was then reworked in FL Studio's
  manner** (D-61 to D-65): menu bar and hint bar, toolbar with the four pointer tools,
  channel rack with step pads, docked Browser / Channel settings / Difficulty review /
  Mixer on F8 / F6 / F7 / F9. The app lives in `crates/hitsounds-rs`. Run it with
  `cargo run -p hitsounds-rs` on Windows. `cargo test --workspace` and clippy pass.
  The frame-budget test (release, 180 s song, 30 channels, 43,200 hits, playing)
  measured p95 1.7 ms CPU fitted to the song and 1.6 ms at the step-pad zoom.
- **Where things are**: `widgets.rs` (hint bar, light, knob, fader, segmented switch,
  form rows), `views.rs` (title bar, menus, status bar, dialogs, home), `editor/mod.rs`
  (toolbar, layer strip, docks, `EditorAction`), `editor/timeline.rs` (tools and gestures),
  `editor/timeline/paint_timeline.rs` (pads and hits), `editor/channel_rack.rs` (rack rows), `editor/inspector.rs`
  (the two right-hand tabs), `editor/mixer.rs`, `editor/browser.rs` (Browser).
- **Checked on screen** with the synthetic smoke project at 1440 × 860 and 960 × 600:
  home, base layer, a difficulty layer, every menu, the slot popup, the channel menu,
  Project and App settings, the gesture sheet, the mixer, Export, and a paint stroke.
  **Not checked**: playback visuals (hit flash, mute-light flash), since the QA pass ran
  without audio, a real mapset, and the visible Snap Layouts flyout. Windows 10 was
  confirmed working by the user on 2026-11-24.
- **Next:** a hands-on pass over the editor in a real mapset.
- **2026-11-14, after the first hands-on pass:** empty objects keep the custom index
  before them when it changes nothing (D-81); mapsets are picked by name from the osu!
  Songs folder, new projects can go to a projects folder without asking, and a moved
  mapset is found again (D-82, `mapset_picker.rs`); a maximized window starts maximized (D-83).
  The picker was checked on screen with a synthetic Songs folder (create, keyboard,
  moved mapset) and against the developer's real install (8,261 mapsets, found through
  the registry).
- **2026-11-14, tester feedback:** tools reordered to Select, Draw, Paint, Delete on
  1–4 (D-86); listening levels take a typed value (D-87); copy, cut and paste of hits at
  the playhead (D-88, `Timeline::paste` in `editor/timeline.rs`); the Hit volume lane adds
  points only with Ctrl+click, and a click on a point switches ramp and step (D-89).
  Covered by editor tests; **not yet checked on screen**.
- **2026-11-14, second tester round (D-92):** every shortcut can be rebound in App
  settings (`shortcuts.rs`); wheel steps while playing chain from the last step instead of
  the lagging audio clock (engine seek counting in `hs-audio/src/engine.rs`); the Hit
  volume lane has its own tinted ground, a filled band, scale labels and an empty-curve
  hint, and the waveform is neutral grey; the waveform can be hidden (button beside
  Follow, View menu, palette). **Checked on screen** with the synthetic demo
  (`tools/demo-mapset`) at 1440 × 860: the lane, hiding the waveform, the shortcut
  list, a rebind with a conflict, and the rebound key playing. **Not checked by ear**:
  wheel steps during real playback (covered by an editor test with a lagging clock).
- **2026-11-15, Hit volume readout (D-93):** hovering the lane shows the value in a
  bubble at the curve (the point under the pointer, or the curve where the pointer is),
  and a double-click on a point opens a typed-value field over it. A click's ramp/step
  switch is sent after the double-click time. **Checked on screen** with the synthetic
  demo plus four volume points at 1440 × 860: the bubble on a point and between points,
  the field opening with the value selected and no ramp/step switch, Esc closing it
  without an edit. Typing into the field is covered by an editor test, since the QA
  hook sends no text.
- **2026-11-15, export choices (D-94, D-95):** Export lists every difficulty with a
  checkbox, and can also write the base layer as one hitsound difficulty for Hitsound
  Copier. **Checked on screen** with the synthetic demo at 1440 × 860: leaving Hard out
  and adding the base difficulty rebuilt the preview and renamed the write button; the
  written file landed in the mapset, and the editor's layer strip did not list it.
  **Not checked** in osu! or with Hitsound Copier.
- **Debug-only QA hooks** in `app.rs` and `main.rs`: `HITSOUNDS_RS_QA_INPUT` (a file with
  one pointer, key or wheel event per write), `HITSOUNDS_RS_QA_CAPTURE` (a file naming the
  PNG to write) and `HITSOUNDS_RS_QA_SIZE` (`960x600`). They are compiled out of release
  builds.

The shell uses Inter Display Medium for headings (D-60, replacing Space Grotesk
Bold). Inter Regular handles controls and body text. IBM Plex Mono Medium gives the
timecode fixed-width digits. The app mark is a teal pulse pattern on a graphite tile,
and orchid marks difficulty context. The shell uses a solid graphite backdrop. The maximize button returns `HTMAXBUTTON` for the Windows snap menu.
[Microsoft's snap layout guidance](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/ui/apply-snap-layout-menu)

The projection colours chosen for step 3 pair each colour with a mark. Matched
uses lime `#B9E776` with a check, fallback amber `#FFC66D` with a chevron, muted
slate `#A4A1B8` with a dash, empty coral `#FF806D` with a cross, and ticks
periwinkle `#9DAEFF` with a dot. Check the marks at timeline scale when implementing
the Objects lane.

F1 and the menu bar cover every action. Ctrl+K opens a command palette
(D-59, `crates/hitsounds-rs/src/palette.rs`): type to filter, Up/Down to choose, Enter to
run. It offers play and seek, layer and channel switching, issue stepping, the tools,
zoom, export, save, undo and redo, panels, stem and mapset actions, and the dialogs.
The hidden encore is Ctrl+Alt+Shift+H, which opens a variant of About.

Windows 11 smoke checks covered first-run setup, project creation, format-1
opening, Alt+Space, stem import, unsaved-change handling, live mapset refresh,
and the title bar at default and compact sizes. The user confirmed Windows 10 works
(2026-11-24). The visible Snap Layouts flyout still needs hands-on verification.

- **2026-11-24, planned (not built):** keysounds, a piano roll and MIDI import, for
  GitHub issue #2. The whole plan is §12 (D-96 to D-105). An implementing session
  should read §12 end to end before writing code.
- **2026-11-24, keysounds being built: phases 1 and 2 done, phase 3 started.** Read
  §12 and D-106 (the calls made while building) first. What exists:
  - `hs-core`: `instrument.rs` (`Note`, `ChannelKind`, `InstrumentSource` with `Kit`
    and `SoundFontPreset`, `note_file`, `length_bucket`, `group_notes` for Ctrl+G,
    `Kit::with_middle_c`); `kit.rs` (note-name parsing, `is_kit`, `guess_middle_c`,
    `build_variant`, `are_variants`); `grid.rs` (`BeatGrid` moved out of the UI, with
    `snap_within` for the import's snap); note edits in `edit.rs` (`AddNotes`,
    `RemoveNotes`, `MoveNotes`, `ResizeNotes`, `SetNoteVolumes`) and the instrument
    rules for event edits and overrides; `ProjectedHit::events` so packing finds each
    moment's notes; format 2 in `project.rs` (`Project::upgrade`).
  - `hs-audio`: `soundfont.rs` (`Font::render`, `test_sine_sf2` for tests); the
    per-file voice limit in `realtime_mixer.rs` (`Scheduled::max_voices`); `duration_ms`.
  - `hs-session`: `keysounds.rs` (`kit_folders` for the Browser, `scan_kit`,
    `Keysounds::prepare`, which copies used kit keys and renders SoundFont notes on
    every `sync_playback`, and `file_for` for auditions); `Session::use_kit`,
    `use_soundfont`, `set_kit_middle_c`, `audition_note`, `object_times`,
    `instruments` (missing and unavailable keys); settings `soundfonts` and
    `kit_middle_c`.
  - `hs-export`: under *Same as source*, files under `samples/kits/` and
    `samples/rendered/` are written as 16-bit PCM unless they already are (OQ-12).
  - Ignored tests for real material, paths from environment variables only:
    `HITSOUNDS_RS_SF2` (`hs-audio` soundfont) and `HITSOUNDS_RS_KIT_LIBRARY`
    (`hs-session` keysounds). The user's library passed the latter; never write its
    location anywhere.
- **2026-11-26, phase 3 steps 1, 2, 3 and 5 done** (committed):
  - Browser: library listings carry their kits (`LibraryFolder::kits`, found in
    `library_folders::scan`); kit folders show the keys icon and summary, search finds them,
    and a selected kit offers *Use on <channel>* and *New instrument channel*.
    `DragItem::Kit` drops on *Add channel* or an instrument row; rows light up only for
    drops that fit (`DragItem::fits`).
  - Rack: keys icon before an instrument's name; the channel menu has *Choose kit…*
    instead of the sample items; *Add channel* has a right-click menu (*Sample
    channel*, *Instrument from a kit…*, *Instrument from a SoundFont* ›).
  - Timeline: `paint_timeline::note_row` draws an instrument lane as dashes by pitch over
    `Lane::keys`; no pads there. Draw and Paint select instead of placing; a moment is
    grabbed anywhere along its notes (`hit_at`); a drag never moves moments onto a
    sample row or back; paste sends `AddNotes` (`Timeline::clip_notes`) and skips
    instrument channels in a difficulty.
  - Channel settings: a *Sound* section for instruments (kit, keys, middle C with a
    play button, variant rule, missing-key count; SoundFont preset picker and render
    velocity), `channel_rack::soundfont_menu`; App settings lists SoundFonts.
  - QA: `sandbox/keysound-qa` (ignored) holds a synthetic mapset, a 24-key sine kit and
    a format 2 project; run the app with `HITSOUNDS_RS_CONFIG_DIR` pointing at its
    `config`. Pass Windows paths (`pwd -W`) to the QA hooks: a POSIX path panics the
    capture.
- **2026-11-26, the piano roll is built** (D-108): `editor/piano_roll.rs`, a bottom
  panel (`Panel::Piano`, F10) drawn after the side panels and before the timeline.
  `Timeline::advance` moves the shared view first and `Timeline::wheel_over` is the
  shared wheel; `timeline::rack_width` keeps the keyboard column as wide as the rack.
  Gestures, the velocity lane, Fold, *Objects from*, the difficulty limits, Ctrl+G
  (also the Edit menu, the palette and a right-click menu on empty space), the arrows
  and the note clipboard are in; the lane opens it with a double-click and the channel
  menu has *Open piano roll*. `Editor::keys` runs the piano roll's keys before the
  timeline's. kittest covers every gesture (`editor/tests.rs`, the `piano_harness`
  fixture draws it under the timeline). Frame budget with 5,000 notes over 60 keys
  open: p95 1.4 ms fitted, 2.3 ms at the step-pad zoom. **Checked on screen** with the
  QA hooks on `sandbox/keysound-qa`: the picker, placing and moving, Fold, the Hard
  layer, and a real F10 key press (SendKeys) followed by another key.
- **2026-11-26, phase 3 done:** the Difficulty review lists *No sample for this key*
  and *Cut short* (`Layer::add_sound_issues`, `hs_audio::cut_short` over the preview
  schedule, `Session::cut_short`), and export warns about notes that make no sound
  (`hs_export::silent_notes`). D-108 (9).
- **2026-11-27, phase 4 done** (D-109): `hs_core::midi` (parse with `midly`, timing,
  snap, grouping, GM names and slots), `hs_session::midi_import` (`PendingImport`,
  `Session::begin_import`, `change_import`, `commit_import`, saved mappings in
  `settings::MidiMap`), and the import tab (`editor/midi_import_tab.rs`, `ImportView` in
  `worker.rs`). The session shows the project as if imported (`Session::shown`), so
  ghosts play; paint_timeline.rs hatches them and the rack marks new rows. **Checked on screen**
  with a synthetic `.mid` in `sandbox/keysound-qa` (made by a script, not committed):
  drop, ghosts, a kit dropped on a row, Import.
- **2026-11-27, phase 5 done** (D-110): `midi_links` with `midi::MidiLink`,
  `Produced`, `Edit::SetMidiLink` and the difference rule `midi::reload`;
  `Session::check_links`, `reload_link`, `edit_link` and `unlink`; the link watcher in
  `Session::watch_links`; the toast (`ToastAction::MidiChanged`), File › Reload MIDI and
  Linked MIDI, and palette entries. **Checked on screen** with the QA sandbox: import,
  change the file on disk, the toast, Reload.
- **2026-11-27, phase 6 done:** docs updated (architecture, findings §13,
  project-format, README, CLAUDE.md); the keysound work is built. **Next:** the user's
  hands-on pass with real kits, a SoundFont and a DAW export.
- **2026-11-28, new-user pass on keysounds** (D-112 to D-118): a partial kit centres on
  middle C and an empty channel opens on its keys; every velocity bar answers; kits
  in the Browser are one row each and can be previewed; *Add channel* is a split
  button and the empty piano roll, Channel settings and the channel menu list library
  kits; SoundFont presets are chosen in a searchable picker; the piano roll header
  names its sound and explains hollow notes, and a Draw click on an instrument lane
  opens it; the MIDI import tab leads with the mapping and pins Import. **Checked on
  screen** with `sandbox/keysound-qa` and a synthetic sine SoundFont at 1440 × 860.
  **Not checked:** by ear (no audio in the QA run), and with the user's library.
- **2026-11-29, tester feedback round (D-121 onward):**
  - D-121: the drums model is made by `make-drums-model.ps1`, which the app writes out
    and then picks up. **Checked:** the script end to end from a clean environment
    (verify passed, 92.5 dB), and on screen in `sandbox/feedback-qa`: the steps, the
    written folder, *Use this model* appearing within two seconds, and the setting
    saved. **Not checked:** winget installing uv, since uv was already installed.
  - D-122: playing keeps the playhead at 35 % and scrolls the lanes
    (`Timeline::advance`, `keep_playhead`); View › *Keep the playhead in place* turns
    pages again. Covered by an editor test for both styles and reduced motion.
    **Checked on screen:** the playhead held at the same x during playback, and the
    View menu item.
  - D-123: new Hit volume points step, a right-click on the lit segment switches it,
    and App settings can let a plain click add points (`Timeline::volume_segment`,
    `plain_click_adds`, `paint_timeline::VolumeLane`). **Checked on screen:** the setting, plain
    clicks adding points, the lit segment with its hint, and a right-click turning a
    step into a ramp.
  - D-124: files from Explorer drop on rack rows, Add channel and Browser folders, and
    paste into the Browser (`chrome::cursor_point`, `chrome::take_pasted_files`,
    `hs_session::library_folders::add_files`, `Job::AddToLibrary`, `Job::NewChannels`).
    **Checked on screen** through the QA hook (`drop`, and `pastefiles`, which runs
    Ctrl+V's clipboard read on a real `CF_HDROP` clipboard): a drop on a folder, on Add
    channel, and a paste with one new file and one already there. **Not checked:** a
    real drag from Explorer (the cursor read during the drag, and the lit targets) and
    a real Ctrl+V key press.
  - D-125: *Sets merged* issues (`IssueKind::SetsMerged`, `Layer::add_set_clashes`,
    `Layer::merges` for the hover), behind an App setting. **Checked on screen** with a
    normal-hitnormal channel over a soft one: off, 46 issues; on, 48, and the hover
    names the channels and the set.
- **2026-11-29, merges on the channel (D-134):** with the same setting on, a difficulty
  marks merges in the rack and the lanes as well: an amber count at the end of the
  name plate (`channel_rack::merge_badge`, a click is `EditorAction::NextMerge` and
  `Timeline::next_merge`), an amber bar under each merged hit (`paint_timeline::merge_mark`),
  and the hint bar says which set the hit plays in (`Layer::merged`,
  `Layer::merge_counts`, from `SetClash::events`). **Checked on screen** in
  `sandbox/feedback-qa` on Hard: the `≡ 2` mark on the soft row, bars under its two
  merged hits, the mark's hint, two clicks stepping 0.5 s then 1.0 s with the review
  issue highlighted, and the hit's hover line. The base layer showed none.
