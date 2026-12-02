# Design: the hitsounds-rs app

Status: **agreed** (D-48 to D-58, 2026-11-10), then **reworked as an FL Studio-style
workspace** (D-61 to D-65, 2026-11-12). Sections 4, 5.1, 5.2, 5.6, 5.8 and 10.2 describe
the workspace as built; where an older paragraph disagrees with §4, §4 wins. Section 5.9
is deferred (D-53). **Picking this up later? Start at §11.** Sections 12–14 cover
keysounds, piano roll and MIDI import (D-96 to D-110), hitsound import (D-135 to
D-141), and custom slider sounds (D-142 to D-148), all built. Section 15 plans
localization (D-150 to D-153).

## 1. What the app is for

hitsounds-rs exists for five jobs. They aren't equally frequent, and the layout should
reflect that.

| Job | How often | Where it should live |
|---|---|---|
| 1. Set up (mapset, skin folder, stem, sample library) | Once per project or machine | Home screen, Settings, project popover |
| 2. Build channels (pick and audition samples, choose the osu! slot) | Bursts, early on | Channel rack, Channel settings, Browser |
| 3. **Hitsound the base layer** (listen, place, adjust, toggle the stem) | Most of the time | The timeline. This is the app |
| 4. **Review each difficulty** (find empty, fallback, orphaned and tick hits, fix them) | Once per diff, repeated after mapping changes | The timeline in a difficulty layer, plus an issue list |
| 5. Export (choose output, review changes, write) | A few times | A dedicated export view |

So the screen is built around job 3, job 4 is a *review loop* through problems, and
jobs 1, 2 and 5 are panels and views that get out of the way.

## 2. What made the first layout unintuitive

1. **Gestures are invisible.** Click to place, drag to box-select, right-click to delete,
   wheel to seek, Alt+wheel to zoom: all of it is only in tooltips.
2. **The difficulty view is a hidden mode.** Picking a difficulty from a dropdown
   silently turns every edit into a per-diff override. Nothing on the timeline says so.
3. **Problems can't be found, only counted.** The panel says "7 empty", but finding
   them means scrolling the whole song.
4. **Overrides are a form with raw millisecond fields**, although the timeline already
   knows the time and the channel you're pointing at.
5. **One panel, three unrelated jobs.** Channel, Samples and Difficulty share one tab
   strip, and the app switches tabs for you.
6. **The main menu hides behind the logo**, and Settings mixes app-wide things (skin,
   library) with project things (stem, default fallback).
7. **Export opens with nine technical options** and a "Build preview" button before you
   see anything.

## 3. Principles

- **The timeline is the app.** Everything else is a panel that can close.
- **Always show where an edit goes.** Base layer or a named difficulty, on screen, all
  the time.
- **Teach in place.** Show what a click will do before you click: a ghost hit under
  the cursor, hints in empty lanes, a gesture sheet one key away.
- **Keep osu! editor muscle memory** (D-42): wheel seeks by snap, Alt+wheel zooms,
  Ctrl+wheel changes the divisor, stable's snap colours.
- **Act on the thing.** Edits happen where you're looking (timeline, rail, context
  menus), not in forms.
- **Fields apply on change**, each change one undo step (kept from D-43).

## 4. Layout

FL Studio's arrangement, for hitsounding (D-61): menus and a hint bar on top, one
toolbar, a channel rack whose lanes are step pads, and docked panels.

```text
┌──────────────────────────────────────────────────────────────────────────────────────┐
│ ▮ File Edit View Tools Help │ Kick at 01:24.012  [Click] Place hit  [Drag] Select     My Song •  – □ × │ title bar
├──────────────────────────────────────────────────────────────────────────────────────┤
│ ▶ ■  01:23.456 034:2 │ Speed 1.00× Snap 1/4 │ Select Draw Paint Delete │ ↶ ↷     Browser Channel Review Mixer │ Export │ toolbar
├──────────────────────────────────────────────────────────────────────────────────────┤
│ Editing  [Base]  Easy ✓  Normal 2  Hard 7           Hits on the base layer play in every difficulty │ layer strip
├───────────┬───────────────────────────┬──────────────────────────────┬───────────────┤
│ Browser   │ Channels 8        ⌖ − + ⇔ │ 1 · · · 2 · · · 3 · · ·      │ Channel│Difficulty │
│ [search ] │ Listen to     [Song|Stem] │ waveform                      │  Sample        │
│ ▾ Drums   │ Hit volume                │ volume envelope               │  Hitsound in   │
│   kick    │ Objects (difficulty only) │ ✓ › – ✕ •                     │  osu! (3 × 4)  │
│   snare   ├───────────────────────────┼──────────────────────────────┤  Level         │
│ ▸ Claps   │ ⠿ ● S ◔ [Kick ] Drum Normal│ ▮▯▯▯ ▮▯▯▯ ▮▯▯▯ ▮▯▯▯        │  Appearance    │
│           │ ⠿ ● S ◔ [Snare] Drum Clap  │ ▯▯▯▯ ▮▯▯▯ ▯▯▯▯ ▮▯▯▯        │                │
│ [Load into│ ⠿ ○ S ◔ [Hat  ] Soft Whistle│ ▮▯▮▯ ▮▯▮▯ ▮▯▮▯ ▮▯▮▯        │                │
│  Kick]    │ + Add channel             │ ═══ song overview ═══         │                │
├───────────┴───────────────────────────┴──────────────────────────────┴───────────────┤
│ Mixer (F9):  Listening │ Hit volume │ 1 Kick ▮ │ 2 Snare ▮ │ 3 Hat ▮ │ …              │
├──────────────────────────────────────────────────────────────────────────────────────┤
│ Saved · ⚠ 2 warnings                         Kick at 01:24.012 · 3 selected · Draw · Snap 1/4 │ status bar
└──────────────────────────────────────────────────────────────────────────────────────┘
```

- **Title bar** (D-57): the app mark, the **menu bar**, the **hint bar** and the project
  name (with a dot while unsaved). The menus list every action by name with its shortcut:
  File (projects, export, Project settings, App settings), Edit (undo, selection, add or
  rename a channel), View (the four panels, zoom, follow, layer), Tools (the pointer
  tools, snap, Song or Stem, issue stepping, refresh, stem import), Help (gesture sheet,
  palette, warnings, About). The hint bar names the thing under the pointer and shows the
  gestures that act on it as keycaps; with nothing hovered it says what the current tool
  does. Everything between the menus and the window buttons drags the window.
- **Toolbar**: play and stop, the time display (time, then bar:beat), speed, snap, the
  tools (D-62), undo/redo, the panel switches and Export. Text labels drop away as the
  window narrows; the hint bar and the menus still name everything.
- **Layer strip**: `Base` plus one tab per difficulty with its open issue count (a check
  when clear, a warning when the file is missing, dimmed when left out of export). The
  right side says where edits go. In a difficulty the strip is tinted orchid, says
  *Changes here apply to Hard only*, and has next/previous issue buttons (D-50).
- **Channel rack and lanes**: see §5.1 and §5.2. The rack cells beside the top lanes
  label them and hold their controls: zoom, fit and follow beside the ruler, Song/Stem
  beside the waveform, *Use shared* beside the volume lane, the legend beside Objects. A
  horizontal scrollbar under the lanes shows where the view sits in the song.
- **Browser** (left, F8), **Channel settings** and **Difficulty review** (right, two tabs,
  F6 and F7), **Mixer** (bottom, F9). All docked, closable, and remembered between runs.
- **Status bar**: save state, warnings, hover readout, selection count, tool and snap.

## 5. Interactions

### 5.1 Placing and editing hits

- Each lane is a row of **step pads**, one per snap step, shaded alternately by beat.
  A hit is a lit pad in the channel's colour. A pad is centred on its tick, so the ruler
  tick above it, the waveform transient and the playhead crossing all line up, and a
  click anywhere on a pad means that tick (D-25). Hits on a finer snap than the current
  one are drawn at their own time. Once a step is narrower than 10 points the pads go
  away and hits are thin markers.
- Under the pointer, a **ghost pad** shows where a click will land. The hint bar says
  what click, drag and right-click do with the current tool.
- **Tools** (D-62, D-86): Select (1) never places; Draw (2) places on click, selects on
  a drag over empty space and moves hits on a drag; Paint (3) fills every snap step the
  stroke crosses on the row it began on; Delete (4) deletes what it is clicked or dragged
  across. Right-click deletes a hit with every tool (D-51).
- **Copy and paste** (D-88): Ctrl+C / Ctrl+X copy or cut the selection; Ctrl+V pastes it
  at the snapped playhead, replacing the pasted span on the channels it holds, as one
  undo step, and selects the pasted hits.
- Unchanged: Ctrl-click toggles selection, drag hits up/down to change channel, Enter
  places at the playhead, Delete removes the selection, Ctrl+A selects all (D-47), and
  the wheel follows the osu! editor (D-42, D-64).

### 5.2 Channel rack

One 30 px row per channel, left to right: reorder handle, **mute light**, solo, volume
**knob**, the coloured **name button**, and the osu! slot (`Drum Clap`).

- The mute light is lit while the channel is audible and flashes as its hits play. Click
  it to mute, right-click it to solo (FL's shortcut); the `S` button also solos. Both are
  monitoring only (D-14a).
- Drag the knob to set the channel volume, Shift for fine steps, double-click to reset.
  One drag is one undo step. The Mixer (F9) shows the same volume as a fader.
- Click the name button to select the channel, double-click to rename, right-click for
  its menu (settings, rename, preview, choose sample, move, per-difficulty mute and
  replace, delete).
- Click the slot for the 3 × 4 grid: sample sets down, sounds across. The same grid is
  always visible in Channel settings, with the file name it exports as.
- **Drag the handle to change priority**. The hint bar explains that higher rows win
  clashes (D-09).
- Drop a browser sample on a row to load it, or on *Add channel* to make a new one (D-45).

### 5.3 Difficulty layers: a visible mode

- Selecting a difficulty tab tints the layer strip, which then reads:
  **Editing Hard: changes apply to this difficulty only.**
- The **Objects** lane appears only in difficulty layers, coloured by projection state
  (matched, fallback, muted, empty, tick), with a legend in the lane's rail label.
- Diff-only hits are drawn with an outline, and base hits removed in this diff as
  hollow ghosts, so the difference from the base is visible on the timeline. The UI
  works this out from `overrides`; no core change is needed.

### 5.4 Review loop: the issue list (new)

The Difficulty review tab opens with a count of each projection state (matched, empty,
fallback, orphaned, muted ends, custom ticks), which doubles as the legend, then an
**issue list**: empty, fallback, orphaned and tick hits, filterable by kind, each with
its time and bar:beat. Click a row to jump there and
select the object. **N / Shift+N** step to the next or previous issue from anywhere,
so reviewing a diff becomes: press N, listen, fix, press N.

### 5.5 Overrides from the timeline (new)

The override form goes away; overrides are made where they apply:

| Override | Gesture |
|---|---|
| Add event | Place a hit in a difficulty layer (as now), or right-click an object → *Add Kick here* |
| Remove event | Delete a hit in a difficulty layer (as now) |
| Mute channel | Channel rail menu → *Mute in Hard* (whole diff, or the selected time range) |
| Replace channel | Channel rail menu → *Replace in Hard with…* (whole diff or range) |
| Slider body | Right-click a slider head → *Slider body…* |

The Difficulty review tab keeps the override list (*Changes from the base layer*) for review: each row can jump to its
time or be removed.

### 5.6 Library

The Browser (F8): search, folder tree, click to audition, Up/Down to audition the next
sample, then double-click or drag to load it (D-45). An action bar pinned to the bottom
names the selected file and offers *Load into Kick* (the selected channel) and *New
channel*.

### 5.7 Export view

Export becomes a full view instead of a dialog over the editor.

- **Left: options, grouped and explained.** *Where to write* as two choices with one
  line each (into the mapset, with backups; or hitsound-only copies), and below them
  *Also write a base hitsound difficulty* (D-95). Then *What to export*, a checkbox per
  difficulty (D-94). Then *Indices*
  (first custom index, first tick index), *Mixing* (grouping, silent hitnormal), and
  *Checks and cleanup* (auto-fix, schema growth, blank slides and ticks, take over
  existing samples).
- **Right: the preview, built automatically** when the view opens and rebuilt when an
  option changes. There's no Build button. Each difficulty row shows its counts and
  opens a **real line diff** of the `.osu` (changed lines only), not two full text
  dumps.
- Blocking problems sit above the preview. The write button names what it will do:
  *Back up and write 5 difficulties*.

### 5.8 Home, setup and help

- Home: *New project from mapset*, *Open project*, and recent projects (D-41). If the
  skin folder isn't set, the home screen asks for it first, since playback needs it.
- **App settings** are app-wide only (skin folder, sample folders, motion). **Project
  settings** (mapset, drum stem, fallback channel) is a dialog under File (D-61).
- **Gesture sheet** (`?` or F1): every mouse gesture and shortcut in one overlay,
  grouped by area.

### 5.9 Further features (deferred, D-53)

| Feature | Why |
|---|---|
| **Loop range**: drag on the ruler, play loops it | Hitsounders replay one section at slow speed all the time |
| ~~**Copy / paste hits** at the playhead~~ | Built (D-88) |
| **Tap to record**: while playing, keys 1–9 place a hit on channel 1–9, snapped | Lets you hitsound by playing along, like finger drumming |

Loop range needs a loop point in the audio engine to be sample-accurate. The other
two need only the UI.

## 6. Building it in egui

### What fits well

- The timeline is custom-drawn with egui's painter, and hit-testing is done by hand.
- The UI reads `Project` directly every frame. There's no mirror to keep in sync, and
  the playhead comes straight from the audio clock each frame.
- egui provides resizable side panels, context menus, modals, tooltips, drag-and-drop
  with typed payloads (library → channel), and drag-to-change number fields (good for
  ms, volume and leniency).
- `egui_kittest` (same release as egui) can drive the UI in tests (click, drag, type)
  and take snapshot images, so timeline gestures get regression tests.

### What needs care

- **Visual polish is on us.** A custom `Style`/`Visuals`, embedded fonts and an icon
  font (`egui-phosphor`, MIT). egui text has no OpenType features, so the timecode
  needs a font whose default digits are tabular.
- **Nothing may block a frame.** Opening a project, decoding the stem, building the
  waveform, export preview and write, and library scans run on a worker thread with a
  busy state.
- **Keyboard focus.** One input pass handles global shortcuts and skips them while a
  text field has focus.
- **Alt+Space** (D-46) is handled in the same Win32 window procedure as the custom
  title bar (§10.3).
- **Iteration speed**: no hot reload. Keep the UI crate small so rebuilds stay quick.

## 7. Architecture

```text
crates/
  osu-format/  hs-core/  hs-audio/  hs-export/  hs-separate/
  hs-session/   session, settings, library, mapset watch, playback
                (no GUI dependency, unit-testable)
  hitsounds-rs/    the eframe binary: UI state, views, timeline widget, theme
```

- The mapset watcher in `hs-session` reports changes through a callback, which
  `hitsounds-rs` wires to `request_repaint`.
- The session sits behind a mutex. The UI uses `try_lock`, so a long job shows the busy
  state instead of freezing the window. Lock order stays session, then settings.
- Rules: `hitsounds-rs` holds UI state only; behaviour lives in `hs-session` and the core
  crates.

## 8. Build order

1. **`hs-session`**: the editor session with no GUI dependency, tested on its own.
2. **Flagship shell** (D-55): theme tokens and motion, bundled fonts, icons, the custom
   title bar (D-57), home screen with a guided first run, create/open, settings, project
   popover, worker thread, toasts.
3. **Timeline**, then the visuals (ghost hit, diff-mode strip, override
   marks). Checklist, each with a kittest:
   - wheel seeks by snap, Shift ×4, one beat while playing; Alt zooms at the cursor;
     Ctrl changes the divisor; plain wheel over the rail scrolls (D-42)
   - snap grid and ruler in stable's colours, bar labels when there's room
   - click places, drag selects, Ctrl-click toggles, drag moves in time and across
     channels, right-click deletes, Enter, Delete, Ctrl+A, Escape (D-47)
   - volume lane: add, drag, right-click delete, Ctrl+click ramp/step, readout (D-44);
     since D-89, Ctrl+click adds and a click on a point switches ramp/step; since D-93,
     a value bubble follows the pointer and a double-click on a point types its value
   - objects lane: hit states, ticks, click to select and seek
   - follow playhead, zoom/fit, double-click rename, mute/solo, sample drop (D-45)
4. **Rail, inspector, library, difficulty panel** with the issue list and timeline
   overrides.
5. **Export view.**

## 9. Answered questions

| # | Question | Answer |
|---|---|---|
| R-1 | Which features from 5.9, and when? | None for now (D-53). Issue navigation and timeline overrides are part of the first version |
| R-2 | Right-click: osu!'s *delete*, or a context menu? | Right-click on a hit deletes it; on the rail, objects or empty lane space it opens a menu (D-51) |
| R-3 | Retire the override form in favour of timeline actions? | Yes; the list stays for review (D-51) |
| R-4 | Auto-build the export preview? | Yes, with a progress state (D-52) |
| R-5 | Dark theme only? | Dark only for now (D-49) |
| R-6 | Library on the left, inspector on the right? | Yes (D-49) |

## 10. Look, feel and polish

### 10.1 The bar (D-55)

hitsounds-rs should feel like a flagship product from a major tech company, built with
complete seriousness for an audience of exactly one hitsounder. "Basic" isn't a
milestone. Concretely:

- **One token system** in a single `theme` module: colour roles, type scale, spacing
  scale, radii, elevation, and motion (durations and easing). No colour or size is
  written ad hoc in a view.
- **Bundled typefaces**, chosen on screen (§11), with tabular digits for the timecode.
- **One icon set** (`egui-phosphor`), used the same way everywhere.
- **Every state is designed**: empty (an invitation to act), loading (progress, not a
  frozen window), error (what happened and how to fix it), success (a short toast).
- **Motion with a purpose**: panels slide, popovers and tabs animate, zoom eases, hits
  pulse as they play. *Reduce motion* turns it off, and it starts off if Windows
  animations are disabled.
- **Keyboard-first**: visible focus, every tooltip shows its shortcut, the gesture
  sheet (§5.8) covers everything.
- **A guided first run**: skin folder, sample library, first project, as three clear
  steps instead of an empty screen.
- **Performance is part of polish**: the timeline stays smooth at 144 Hz with a full
  song zoomed out and 30 channels. Measure frame time, don't guess.

### 10.2 Visual direction: quiet graphite, one accent (D-60, supersedes D-54)

D-54 set a neon-indigo "rhythm-game vivid" look. D-60 replaced it after an unslop
pass: the chrome is quiet so the timeline carries the colour.

| Role | Value | Use |
|---|---|---|
| Chrome / base / surface / raised | `#0F0F10` / `#141415` / `#19191B` / `#232325` | Title bar, window and timeline lanes, panels, controls |
| Hairline | `#303032` (`#46464A` on hover) | Borders and dividers |
| Text | `#EDEDED` / `#A1A1A6` / `#85858B` | Primary, secondary, muted |
| Accent | `#4DD6C8` teal | Primary action, selection, focus, the base layer, the timecode |
| Difficulty | `#DE78C8` orchid | Inside a difficulty layer only (D-50) |

No static glow or colour wash. The only glow is the hit flash as the playhead crosses
a hit, repeated on the channel's mute light. Labels are sentence case. Since D-63 the
workspace uses FL's density: controls are 26 px, channel rows 30 px, body text 13 px,
and radii nest at 5 (control), 8 (card), 10 (panel). Wells that hold a value (the time
display, segmented switches, the slot chip) are recessed in `#0A0A0B`; step pads are
`#222225` and `#2C292E` by beat. Headings are Inter Display Medium.

- **Colour carries meaning.** Teal means "you're working on the base layer or
  interacting", orchid means "you're inside a difficulty". The mode from §5.3 is visible
  from across the room.
- **Hits play visibly**: as the playhead crosses a hit it flashes in its channel colour
  and fades, so you can watch the pattern as well as hear it.
- **Projection-state colours** stay distinguishable from the accents and from each
  other, including for colour-blind users, because each is paired with a mark (see §11).
- **The snap grid keeps stable's colours** (D-42), drawn subdued.
- **Not osu!'s branding.** No osu! logo or circle motif, and the orchid stays a
  secondary accent that must not read as osu!'s brand pink. Check them side by side
  when building.

### 10.3 Window and platform (D-57, D-58)

- **Windows 10 and 11 only.**
- **The top bar is the title bar.** Empty areas drag the window, double-click maximises,
  and the app draws its own minimize/maximize/close. The maximize button answers
  `HTMAXBUTTON` hit-tests so Windows 11 snap layouts appear on hover. Resize edges, Aero
  snap and the system menu keep working. Alt+Space (D-46) is handled in the same window
  procedure. A window restored maximized fills the work area, and Restore returns to
  the size it had before (D-83).
- **Backdrop**: try Mica behind the chrome (for example with the `window-vibrancy`
  crate), falling back to the solid base colour on Windows 10 or if it costs frames.

### 10.4 Easter eggs (D-56)

The working UI stays plain and clear. The joke that this is a flagship product for one
person lives only in a few hidden places:

- **About** reads like a product launch: *Introducing hitsounds-rs. Engineered for an
  audience of one.*
- **Release codenames**, for example 0.2 *Market of One*.
- **A startup line**, one of a few, shown under the logo while the app loads.
- **A key combo** that does something harmless and silly (to be decided). It never
  touches the project.

Never in errors, warnings, empty states, the gesture sheet or the export review.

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
  (toolbar, layer strip, docks, `Act`), `editor/canvas.rs` (tools and gestures),
  `editor/paint.rs` (pads and hits), `editor/rail.rs` (rack rows), `editor/inspector.rs`
  (the two right-hand tabs), `editor/mixer.rs`, `editor/library.rs` (Browser).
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
  mapset is found again (D-82, `mapsets.rs`); a maximized window starts maximized (D-83).
  The picker was checked on screen with a synthetic Songs folder (create, keyboard,
  moved mapset) and against the developer's real install (8,261 mapsets, found through
  the registry).
- **2026-11-14, tester feedback:** tools reordered to Select, Draw, Paint, Delete on
  1–4 (D-86); listening levels take a typed value (D-87); copy, cut and paste of hits at
  the playhead (D-88, `Timeline::paste` in `editor/canvas.rs`); the Hit volume lane adds
  points only with Ctrl+click, and a click on a point switches ramp and step (D-89).
  Covered by editor tests; **not yet checked on screen**.
- **2026-11-14, second tester round (D-92):** every shortcut can be rebound in App
  settings (`keys.rs`); wheel steps while playing chain from the last step instead of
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
    per-file voice limit in `mixer.rs` (`Scheduled::max_voices`); `duration_ms`.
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
    `library::scan`); kit folders show the keys icon and summary, search finds them,
    and a selected kit offers *Use on <channel>* and *New instrument channel*.
    `DragItem::Kit` drops on *Add channel* or an instrument row; rows light up only for
    drops that fit (`DragItem::fits`).
  - Rack: keys icon before an instrument's name; the channel menu has *Choose kit…*
    instead of the sample items; *Add channel* has a right-click menu (*Sample
    channel*, *Instrument from a kit…*, *Instrument from a SoundFont* ›).
  - Timeline: `paint::note_row` draws an instrument lane as dashes by pitch over
    `Lane::keys`; no pads there. Draw and Paint select instead of placing; a moment is
    grabbed anywhere along its notes (`hit_at`); a drag never moves moments onto a
    sample row or back; paste sends `AddNotes` (`Timeline::clip_notes`) and skips
    instrument channels in a difficulty.
  - Channel settings: a *Sound* section for instruments (kit, keys, middle C with a
    play button, variant rule, missing-key count; SoundFont preset picker and render
    velocity), `rail::soundfont_menu`; App settings lists SoundFonts.
  - QA: `sandbox/keysound-qa` (ignored) holds a synthetic mapset, a 24-key sine kit and
    a format 2 project; run the app with `HITSOUNDS_RS_CONFIG_DIR` pointing at its
    `config`. Pass Windows paths (`pwd -W`) to the QA hooks: a POSIX path panics the
    capture.
- **2026-11-26, the piano roll is built** (D-108): `editor/piano_roll.rs`, a bottom
  panel (`Panel::Piano`, F10) drawn after the side panels and before the timeline.
  `Timeline::advance` moves the shared view first and `Timeline::wheel_over` is the
  shared wheel; `canvas::rail_width` keeps the keyboard column as wide as the rack.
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
  `settings::MidiMap`), and the import tab (`editor/midi.rs`, `ImportView` in
  `worker.rs`). The session shows the project as if imported (`Session::shown`), so
  ghosts play; paint.rs hatches them and the rack marks new rows. **Checked on screen**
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
    `plain_click_adds`, `paint::VolumeLane`). **Checked on screen:** the setting, plain
    clicks adding points, the lit segment with its hint, and a right-click turning a
    step into a ramp.
  - D-124: files from Explorer drop on rack rows, Add channel and Browser folders, and
    paste into the Browser (`chrome::cursor_point`, `chrome::take_pasted_files`,
    `hs_session::library::add_files`, `Job::AddToLibrary`, `Job::NewChannels`).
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
  name plate (`rail::merge_badge`, a click is `Act::NextMerge` and
  `Timeline::next_merge`), an amber bar under each merged hit (`paint::merge_mark`),
  and the hint bar says which set the hit plays in (`Layer::merged`,
  `Layer::merge_counts`, from `SetClash::events`). **Checked on screen** in
  `sandbox/feedback-qa` on Hard: the `≡ 2` mark on the soft row, bars under its two
  merged hits, the mark's hint, two clicks stepping 0.5 s then 1.0 s with the review
  issue highlighted, and the hit's hover line. The base layer showed none.

## 12. Keysounds, piano roll and MIDI import (D-96 to D-110)

Status: **planned 2026-11-24; built 2026-11-27** (the roadmap tracks the phases; the
calls made while building are D-106 to D-110). It answers GitHub issue #2,
*Midi Import (can be used as keysounds/drums)*. This section is the spec. §12.18 lists
what the user already decided, so an implementing session doesn't ask again. §12.17
lists what is still open. Where this section says *Claude's call*, the user didn't
discuss that detail: it's the intended default, and changing it is fine if building
shows a better way, but record the change in decisions.md.

### 12.1 What it is for

The requester (issue #2) composes keysounds and drums in a DAW and imports them into
Mapping Tools. On maps with several BPMs they export one MIDI per BPM section, import
each into Mapping Tools, export each, and stitch the results with MT's pattern gallery.
Unquantized songs are "almost impossible" for them. The user also keysounds by hand
from a library of per-note keysound samples.

Three things are built, all in one release:

1. **Instrument channels with a piano roll** (D-96, D-97). One rack row per instrument,
   however many keys it plays. Its notes are edited in a piano roll.
2. **Two kinds of sound for an instrument:** a **keysound kit**, a folder of per-note
   samples like the user's library (D-99), or a **SoundFont preset** (D-100). Both are
   in v1.
3. **MIDI import** into the open project: drum notes become sample channels, instrument
   tracks become instrument channels. The `.mid` stays linked and is offered for
   reload when it changes (D-101 to D-104).

Every note's **hit volume comes from its velocity** (D-98).

**Why not one channel per pitch:** that's what MT does (a layer per bank, patch, key,
length and velocity), and the user rejected it: "spamming 10 billion channels for piano
alone makes it really hard for people to track stuff". Drum channels stay as they are,
a few channels with step pads.

**Not in v1:** pattern clips (D-64 still stands), pitch bend and other controllers,
sustain pedal (CC 64), MIDI export (D-69), MIDI input devices or recording, per-diff
note editing beyond removing moments (§12.13), repitching samples to fill missing
keys, velocity layers.

### 12.2 Workflows

**Drawing in the app.**

1. Drag a kit from the Browser onto *Add channel*. A new instrument channel appears in
   the rack.
2. Double-click its lane (or use the channel menu, *Open piano roll*, or F10). The
   piano roll opens in the bottom dock for that channel.
3. With the song playing, draw notes. With a kit that has length variants, the note's
   length picks the variant. The velocity lane sets each note's hit volume.

**From a DAW.**

1. Compose in the DAW with the song's audio lined up. Export **one** `.mid` for the
   whole song, whatever its BPM changes.
2. File › Import MIDI…, the palette, or drop the `.mid` on the window. The **MIDI
   import** tab opens in the right dock and the notes appear as ghost hits on the
   timeline. They play with the song.
3. Nudge the offset while it plays until it lines up. Map each drum sound to a channel
   and each instrument track to a kit or SoundFont preset.
4. Import. That's one undo step, and the new hits are selected.
5. Edit in the DAW and export again. A toast says *drums.mid changed: +12 −3 notes ·
   Reload · Review*. A reload applies only what changed in the MIDI, so edits made in
   the app survive.

**An existing MIDI** (the issue mentions MIDIs found online, whose tempo map may not
match the song): use *Map timing* (§12.10), which lays the MIDI's beats onto the map's
red lines from an anchor. The user's old per-BPM files can be imported one by one,
each at its own anchor, each as its own link.

### 12.3 Instrument channels (D-96)

- `Channel` gets a **kind**: `sample` (today's channels, the default) or `instrument`.
- **A new instrument channel starts on Soft hitwhistle** (the user's answer to OQ-13),
  whether it comes from a kit drop, a SoundFont preset or a MIDI track. The slot can
  be changed like any channel's, and a saved program map (§12.9) can give one.
- An instrument channel keeps everything a channel has (name, colour, slot, volume,
  mute, solo, priority by row order) and adds:
  - `instrument`: the sound source (§12.6).
  - `notes`: `Note { time: Ms, key: u8, length: Ms, volume: f32 }`, sorted by time,
    then key. `key` is a MIDI note number (0–127, 60 = middle C). `length` is at least
    1 ms. `volume` is linear 0–1.
- **Moments.** An instrument channel's `events` holds the distinct note start times
  and is kept equal to them by every core edit. A debug assertion and a test check
  it. Projection, overrides, the issue list, hit flashes, box select, moving, copy and
  paste all keep working on times without changes. *Why:* every one of those reads
  `events`, and a parallel model would mean touching all of them.
- Edits that move or delete `events` on an instrument channel move or delete that
  moment's notes with them. `MoveEvents` across channels can't move instrument
  moments onto a sample channel or the other way; it refuses with an error, which the
  UI shows in the hint bar.
- New `Edit` variants for notes: add, remove, move (time and key), resize, and set
  volume, all on sets of notes, so one gesture is one undo step. They also live inside
  `Batch`.
- D-13 (one sample assignment per channel) still holds for sample channels. An
  instrument channel has one **source**, which yields one sample per key.

### 12.4 Rack and timeline

- An instrument row looks like a sample row (handle, mute light, solo, knob, name
  button, slot chip), plus a small keys icon at the left of the name.
- *Add channel* is a split button: one click adds a sample channel, and its arrow
  offers an instrument from a library kit, a kit folder or a SoundFont preset
  (D-115).
- Its lane shows a **mini piano roll** instead of step pads: short dashes placed by
  pitch, spread over the channel's used key range, in the channel colour. A moment
  flashes as the playhead crosses it, like a hit.
- In the lane, all four tools act on **moments**: select, box select, drag in time,
  delete, copy and paste. Draw and Paint don't place anything there, because a moment
  has no pitch. A Draw click on empty lane, or a double-click with any tool, opens the
  piano roll scrolled to that time (D-117).
- Channel settings for an instrument channel shows the source (kit or SoundFont), the
  kit's middle-C convention and variant rule, the missing-key count, and the slot grid
  as today.

### 12.5 Piano roll (D-97)

- **Where:** its own bottom panel in the timeline's column, under the timeline, so
  their time axes line up; the full-width Mixer stays as it is (D-106 (8), which
  replaces the first plan of two tabs in one dock).
  Key **F10**, also View › Piano roll and the palette. F10 is a system key on Windows,
  but winit keeps it from opening the window menu, so it arrives as a plain key
  (checked with real key presses, D-108).
- **Which channel:** the selected instrument channel. If the selected channel is a
  sample channel, the panel says so and lists the instrument channels to pick from.
  The header shows the channel name and its source.
- **Time axis:** the same as the timeline's: same zoom, scroll, playhead, snap divisor
  and snap colours, scrolled together. The wheel follows D-42 over the note grid
  (seek, Alt zoom, Ctrl divisor). Over the keyboard column the wheel scrolls pitch. A
  vertical scrollbar sits on the right.
- **Keyboard column:** key names in the kit's convention (§12.6). Clicking a key plays
  it. Keys the source lacks are greyed out.
- **Fold:** a header switch that shows only the keys in use, plus any key holding a
  selected note. Off by default for an empty channel, on once it has notes (*Claude's
  call*).
- **Tools** (D-62, D-86), same keys 1–4:
  - Select: click selects, drag on empty space box-selects, drag a note to move it in
    time and pitch, Ctrl-click toggles.
  - Draw: click places a note with the last used length and volume (to start with, one
    beat and 100 %), drag on a note moves it, drag its right edge to resize it.
  - Paint: fills each snap step the stroke crosses, on the key row it began on.
  - Delete: deletes what it is clicked or dragged across.
  - Right-click deletes a note with every tool (D-51).
- **Keys:** Delete, Ctrl+A, Escape and Enter as on the timeline. Up/Down move the
  selection one semitone, Shift+Up/Down one octave. Ctrl+C/X/V work on notes with
  D-88's rules (paste at the snapped playhead; on this channel the pasted span
  replaces what was there). Check `keys.rs` for clashes before binding the arrows;
  every new shortcut must be rebindable (D-92).
- **Group selection** (OQ-10, answered yes; in v1). Chords drawn or dragged by hand
  can end up a few ms apart, and in a difficulty each note must sit within 5 ms of
  the object (D-16), so a stray note goes unheard. The command fixes that:
  - **Where:** the piano roll's right-click menu on a selection, the Edit menu while
    the piano roll has focus, and the palette. Shortcut **Ctrl+G** (*Claude's call*;
    nothing in `keys.rs` uses G today), rebindable.
  - **Rule:** the same as import grouping (§12.11). `zip_events` over the selected
    notes, in time order (they're all on one channel), with the project's
    `export.grouping_leniency_ms`. A group takes its first note's time, each note
    keeps its end time, and duplicates on one key merge, keeping the larger volume and
    the longer length. Notes that aren't selected never move. Nothing is snapped.
  - **Result:** one undo step, with the selection kept. The hint bar says *Grouped 12
    notes into 4 moments* or *Nothing to group*. With fewer than two notes selected,
    the command is disabled.
  - Tests: a 12 ms rolled chord becomes one moment at its first note; notes 20 ms
    apart with a 15 ms leniency stay apart; unselected notes don't move; undo restores
    every time and length.
- **Velocity lane:** under the notes, one bar per note showing its volume as %. Drag a
  bar to set it, drag across bars to draw a line through several. Every bar answers,
  even with notes selected; grabbing one outside the selection selects its chord
  (D-113). A value bubble
  follows the pointer (D-93), and a double-click on a bar types a value.
- **Objects:** in a difficulty layer, the layer's objects show as faint vertical
  lines, and a note with no object under it is drawn hollow, the projection's
  orphaned state (§5.3). In the base layer a header field *Check against* (D-117) picks a
  difficulty to show (by default the one with the most objects; *Claude's call*),
  because the base layer is where notes are written and a note between objects in
  standard or catch is never heard.
- **Audition:** placing a note, or moving it to another key, plays it once.
- Every gesture gets an `egui_kittest` test, like §8 step 3.

### 12.6 Sound sources (D-99, D-100)

**Keysound kits.**

- **What counts as a kit:** a folder where at least 8 files, and at least 80 % of its
  audio files, are named by note (*Claude's call*). The Browser (D-45) marks it with a
  keys icon and a summary like *88 keys · A1–C9*, and a play button previews it
  (D-114).
- **Note names** (pure parsing in `hs-core`): a letter A–G in either case, an optional
  accidental (`#`, `b` or `s` for sharp), and an octave number that may be negative.
  The name may be the whole stem (`C#4`) or be separated from other words by a space,
  `_` or `-` (`Piano_C#4`). A stem that is a number 0–127 is a MIDI key (`60.wav`).
  Two files for one key: the first in natural sort order wins, with a warning.
- **Middle C.** Three conventions are common: C3, C4 or C5 = MIDI 60 (findings §13).
  The app guesses from a full 88-key set: if it spans A*n* to C*n*+8, middle C is
  C*n*+4. So A0–C8 means C4 and A1–C9 means C5. The user's own library is A1–C9,
  FL Studio's naming. If there's no full set, or the guess fails, the kit takes the
  convention that centres its keys nearest MIDI 60 (D-112), and the kit's settings
  offer *Middle C is C3 / C4 / C5* with a button to play it. The
  answer is remembered per kit in app settings. Kits named by MIDI number need no
  convention.
- **Length variants.** A folder whose subfolders are kits with the same keys (at least
  80 % overlap) is **one kit with variants**, one per subfolder. Each variant's length
  is the median duration of its files. The channel's **variant rule**:
  - *By note length*: each note uses the shortest variant at least as long as the
    note, or the longest if none is. This is the default when a kit has variants.
  - *Fixed*: one chosen variant.

- **Cut at note end** (D-107, the user's call on 2026-11-26: keysounds follow the
  piano roll or MIDI, so a kit acts as a makeshift SoundFont). On by default, per kit
  channel. A note's length is rounded up to the SoundFont length steps (125, 250, 500,
  1000, 2000, 4000 ms); when that step is shorter than the chosen variant's files, the
  note plays a cut copy: the sample up to the step, then a 60 ms fade, cached as
  `samples/rendered/kits/<kit>/<variant>/<stem>-<step>ms.wav` and made from the library
  file, or from the project's uncut copy when the library is gone. Notes longer than
  4 s, and samples already shorter than the step, play whole. The steps bound the
  files per key at 6, the same as a SoundFont preset. With cutting off, a kit note
  plays its sample to the end and length only picks the variant.
- **Missing keys.** Greyed out in the keyboard. A note on a missing key gets a warning
  mark and makes no sound. It appears in the Difficulty review issue list as *no
  sample for this key* and as an export warning (not blocking). Nothing is repitched.
- **Copying.** The library is never written to. When a note first needs a key (placed,
  imported, or after a kit swap), the session copies that one file into
  `samples/kits/<kit>/<variant>/<file>` and the channel uses the copy. Unused copies
  stay until a later cleanup command (not in v1), the same as stems kept for undo.
  *Why:* a whole kit can be hundreds of MB (32-bit float stereo, several variants),
  and copying only what's used keeps projects portable without that.
- **Library path.** The channel stores the kit's folder in the library (an app
  setting, D-45) and its middle-C and variant settings. If that folder is missing on
  another machine, the copied keys still play. A note that needs an uncopied key is
  flagged until the kit is pointed at again (channel menu › *Choose kit…*).
- **Swapping.** Dropping a kit on an instrument channel replaces its source and keeps
  its notes, as one undo step.
- **Formats.** Kit files are often 32-bit float or 32-bit integer WAVs with extra
  chunks (`smpl`, `acid`, `PEAK`, `id3`, `LIST`). Decoding them needs tests (synthetic
  files in that layout). Export converts them as D-69 says, so the user's manual
  ffmpeg step to 16-bit isn't needed. Under *Same as source*, kit keys and SoundFont
  renders that aren't 16-bit PCM are written as **16-bit PCM WAV** instead of copied,
  because that's what people expect a hitsound file to be (the user's answer to OQ-12).
  A kit key that already is 16-bit PCM WAV is copied byte for byte as D-69 says.

**SoundFonts.**

- **Library:** `rustysynth` (pure Rust, MIT; check its licence and version when
  adding). SoundFont files are an app-settings list, each checked when added, like the
  drums model (D-71). Never bundle one, and never add one to the repo (CLAUDE.md:
  synthetic fixtures only).
- **Preset:** from the MIDI track's bank and program change when imported, otherwise
  bank 0, preset 0. It can be changed in Channel settings. Presets are chosen in a
  searchable picker, which also opens right after a SoundFont is added (D-116).
- **Rendering:** note-on at a fixed **render velocity** (127 by default, per channel),
  note-off after the note's length, then the release tail until it falls below
  −60 dB, capped at 4 s past note-off. Output is 44.1 kHz stereo 32-bit float WAV in
  `samples/rendered/`. Hit volume comes from velocity as gain (D-98), not from the
  render, so velocity never doubles up and files don't multiply by velocity
  (*Claude's call*).
- **Length buckets:** a note's length is rounded up to 125, 250, 500, 1000, 2000 or
  4000 ms (longer notes use 4000), so one preset makes at most 128 × 6 files
  (*Claude's call*; MT rounds by a "roughness" power instead, findings §13).
- **Cache key:** SoundFont SHA-256, bank, preset, key, render velocity, length bucket.
  It's checked before rendering, so reloads and re-exports don't render again.
- **Where it runs:** on the worker thread with a busy state (§6). A note drawn on a new
  key plays once its render is done.

### 12.7 Hit volume from velocity (D-98)

- Import sets `note.volume = velocity / 127`. With *Scale so the loudest note is
  100 %* (an import option, **on** by default, matching MT, which stretches velocities
  so the loudest is 127), every volume is divided by the loudest volume in the import.
- Notes drawn in the app start at the last used volume (100 % at first).
- **Export uses the existing rule, with no new one:** packing already lets the loudest
  sample of a moment set the greenline volume and mixes quieter ones in at a relative
  gain, quantised to `GAIN_STEP_PCT` (5 %) (`hs-core/src/packing.rs`; findings §5,
  BalanceVolumes). Each note joins its moment's package as one sample at
  `channel.volume × note.volume`.
  - A lone note costs no extra file: its volume goes on the greenline.
  - A chord with mixed volumes makes its own mix, and the 5 % step bounds how many.
  - The D-44 envelope still scales the greenline.
  - Greenline volume is clamped to 5–100 % as today; stable floors 5 % to 8 % (OQ-7).
- **There are no velocity layers.** Velocity never picks a different sample.
- **Drum hits from MIDI ignore velocity** (the user's answer to OQ-8, "for now").
  Sample channels keep one volume per channel and get no per-hit volume in this
  work. Don't add one unless the user asks again.

### 12.8 Export and preview

- `packing::packages_for` expands an instrument channel at a matched hit into **one
  `PackedSample` per note** of that channel at that moment. Each has the channel's
  slot, the key's file (the kit variant the rule picks, or the render) as
  `Source::File`, and the volume from §12.7.
- Notes of one channel at one moment share the slot, so they mix into that slot's
  sample. The hierarchy (D-09) then merges them with other channels as usual.
- Every distinct chord (keys, variants, gains) is a distinct mix and can need its own
  custom index. The MIDI import summary and the Export view show the custom index
  count. There's no cap (D-11).
- A sample plays to its end in osu!, so note length picks the variant, the render
  length, or the cut length of a kit key (D-107); preview plays each file to its end
  too.
- **Overlap limit** (OQ-11, verified in stable, findings §13). Replaying a file doesn't
  cut it short, but each file allows 8 simultaneous playbacks (5 for built-in skin
  defaults), and one more takes over the playback that has run longest. The preview
  mixer (`hs-audio/src/mixer.rs`) has the same limit, for D-26 parity (**built**,
  `Scheduled::max_voices`):
  - Count voices per buffer (`Arc<AudioBuffer>` identity, which is one export file).
  - At 8, the new voice replaces the one with the most frames played, stopping it on
    the frame the new one starts.
  - Skin-default sources get 5. Auditions, looped slider bodies and the song don't
    count.

  This applies to every sample, not only keysounds, so it goes in phase 1 with its
  own mixer test. The Difficulty review issue list adds *cut short: more than 8 of
  the same sample ringing* where a moment's file already has 8 voices running, since a
  hitsounder can't hear that coming (*Claude's call*).
- The base hitsound difficulty (D-95) and the base preview group moments with
  `zip_events` as today. Instrument moments are just events.
- Ranking checks and auto-fix (D-12) run on kit copies and renders like any sample.

### 12.9 MIDI import panel (D-101)

- **Opening it:** File › Import MIDI…, the palette, or dropping a `.mid`/`.midi` on
  the window. It needs an open project. Unlike the mania import (D-66), this one works
  inside the open project.
- **Where:** a third tab in the right dock, *MIDI import*, that exists only while an
  import is pending. It closes on Import or Cancel. The timeline and playback stay
  usable, so you can listen while adjusting.
- **Ghosts:** pending notes are drawn on their target lanes with a diagonal hatch in
  the channel colour (*Claude's call*; outlines and hollow ghosts already mean
  diff-only and removed hits, §5.3). Pending new channels show as dimmed rows at the
  bottom of the rack marked *new*. Pending notes **play** in the preview, which is the
  point of nudging the offset while listening.
- **Contents, top to bottom** (as planned; D-118 moved Mapping up to second place,
  folded Snap, Grouping and Velocity together, and pinned the summary's headline,
  Keep linked, Import and Cancel below the scrolling part):
  1. **File:** name, tracks, notes, tempo changes, time signatures, length, division.
  2. **Timing** (§12.10): *Absolute* or *Map timing*. Offset in ms with −10, −1, +1
     and +10 buttons (arrow keys, Shift for 10, while the field has focus) and *Align
     first note to playhead*. In map mode, also the anchor.
  3. **Snap:** on or off, tolerance (§12.10).
  4. **Grouping:** leniency (§12.11).
  5. **Velocity:** *Scale so the loudest note is 100 %*.
  6. **Mapping:** one row per source (below).
  7. **Summary:** channels to create, notes and hits, off-grid notes, chords grouped
     (with the widest spread), notes out of a kit's range, notes outside the song,
     notes on no object in the worst difficulty, and the custom index estimate.
  8. **Keep linked** (on by default, D-104), then **Import** and **Cancel**.
- **Sources (mapping rows):**
  - **Drum sources** are one row per key on MIDI channel 10, or on any track switched
    to *Drums* in its row. Each row shows the GM drum name, count and velocity range.
    Target: an existing sample channel, a new sample channel (drop a Browser sample on
    the row, or a skin slot), or *Skip*.
  - **Instrument sources** are one row per (track, MIDI channel, bank, program). Each
    row shows the track name, GM program name, note count, key range and velocity
    range. Target: an existing instrument channel, a new instrument channel (drop a
    kit on the row, or pick a SoundFont preset, defaulting to the track's program), or
    *Skip*. A row can be switched to *Drums*, which splits it into one row per key.
  - **Slots for new drum channels** (the user's convention, 2026-11-24; saved maps
    override them). Each row is one new channel per GM key, on this slot:
    | GM keys | Slot |
    |---|---|
    | 35, 36 kick | Normal hitnormal |
    | 38, 40 snare | Soft hitclap |
    | 49, 57 crash, 52 china, 55 splash | Soft hitfinish |
    | 42, 44, 46 hi-hats, 51, 53, 59 rides | Soft hitwhistle |
    | 47 low-mid tom, 48 hi-mid tom, 50 high tom | Drum hitclap |
    | 41 low floor tom, 43 high floor tom, 45 low tom | Drum hitfinish |
    | 37 side stick, 39 hand clap | Soft hitclap |
    | 54 tambourine, 56 cowbell, 70 maracas, 82 shaker (GM2) | Drum hitwhistle |
    | 75 claves, 76 hi wood block, 77 low wood block | Drum hitnormal |
    | 80 mute triangle, 81 open triangle | Soft hitwhistle |
    | 60 hi bongo, 62 mute hi conga, 63 open hi conga, 65 high timbale, 67 high agogo | Drum hitclap |
    | 61 low bongo, 64 low conga, 66 low timbale, 68 low agogo, 69 cabasa | Drum hitfinish |
    | anything else: 73/74 guiro, 78/79 cuica, 86/87 surdo (GM2), 58 vibraslap, 71/72 whistles, GM2 27–34 and 83–85, and any key not listed | Normal hitnormal (the user: "ignore … for now") |

    A new channel is named after its GM key (*Hand Clap*), and saved maps (below)
    replace any of these.
  - **Saved maps:** app settings keep named maps from a drum key to a library sample
    or skin slot and a channel name, and from a program to a kit or SoundFont preset.
    The last used map applies automatically when keys match, and *Save mapping as…*
    stores a new one. The user's DAW kit layout then carries over to the next song.
- **Commit:** creates channels, copies kit keys and renders as needed, adds the
  notes and hits, and stores the link, all as **one undo step** (`Batch`). The new
  hits and notes are selected afterwards.
- **Where it lands:** the current layer. In a difficulty layer the hits become
  overrides as paste does (D-88), only for sample channels, and the import can't stay
  linked (§12.13). Instrument sources are disabled there, with the reason shown.

### 12.10 Timing (D-102)

The pipeline, in order: **parse → convert to ms → offset → group (§12.11) → snap →
round to integer ms (D-32) → merge duplicates.** Times are `f64` until rounding.

- **Parsing** (`midly`; check its licence when adding):
  - Formats 0 and 1. Format 2 is refused with a clear error.
  - Running status is handled by the parser. A note-on with velocity 0 is a note-off.
  - Notes are paired per (track, channel, key) first in, first out.
  - A note with no note-off ends at its track's end-of-track event.
  - Tempo events from **all** tracks make one tempo map (format 1 keeps it in the
    first track, but don't rely on that). 120 BPM (500,000 µs per quarter note)
    applies before the first tempo event.
  - Division is ticks per quarter note, or SMPTE (frames per second × ticks per
    frame). SMPTE converts straight to ms, and map timing is unavailable for it.
- **Absolute (the default):** ms from the tempo map, plus the offset. One file covers
  any number of BPM changes. Unquantized songs work when the DAW project was lined up
  with the audio. Offset 0 means MIDI time 0 is song time 0. *Align first note to
  playhead* sets offset = playhead − first note.
- **Map timing:** a note's position in quarter notes (ticks ÷ PPQ) counted from an
  **anchor** goes onto the base layer's red lines. The base layer's timing comes from
  the first difficulty by file name (D-95). The anchor is a MIDI position (bar:beat,
  from the MIDI's time signatures, 1:1 by default) and a map time (the first red line
  by default; *Set to playhead* in the panel). One osu! beat is one quarter note. Green
  lines are ignored.
  - Beats count continuously through red lines. At each red line the beat count is
    rounded to the nearest whole beat when within 0.1 beat, because mappers add red
    lines on a beat to fix drift. Otherwise it keeps the fraction, and the summary
    warns *red line at 01:23.456 isn't on a beat* (*Claude's call*).
  - Positions before the anchor count backwards through the earlier red lines, or
    with the first red line's beat length before it.
  - Known limit: compound meters timed in dotted quarters don't map. Use absolute mode
    there.
- **Snap** (optional, in both modes, **on** by default with a 5 ms tolerance, range
  0–20; *Claude's call*):
  - The nearest tick of the base layer's grid over divisors 1, 2, 3, 4, 6, 8, 12 and
    16 (the timeline's `DIVISORS`) wins, if it's within the tolerance; a tie goes to
    the coarser divisor. A group (§12.11) snaps as one unit.
  - Notes further off keep their time and are counted as *off-grid*.
  - The time logic of `BeatGrid` (`snap`, `step_ms`, `bar_beat`, bar numbering,
    ticks) is now in `hs_core::grid` (**done**), so the import and the editor snap the
    same way; `BeatGrid::snap_within` is the import's snap over every divisor. The
    colours stay in the UI crate (`editor/grid.rs`).
- **Outside the song:** notes before 0 ms or after the song's end are dropped and
  counted in the summary.
- **Duplicates after rounding:** the same sample channel and time keeps one hit. The
  same instrument channel, key and time keeps one note, with the larger volume and the
  longer length.

### 12.11 Grouping at import (D-103)

- **Why:** export already groups the base layer's hits into moments with
  `grouping_leniency_ms` (15 ms default), a port of MT's `ZipLayers` leniency
  (`hs-core/src/projection.rs`, `zip_events`). But in a real difficulty each hit is
  matched to an object separately, within the 5 ms match leniency (D-16). A
  humanized chord spread over 12 ms in the DAW would be partly **orphaned** in every
  difficulty. So grouping happens at import as well.
- **Rule:** call `zip_events` over all imported notes and hits, across every target
  channel (drums and instruments together), visited in **target-channel priority**
  (rack order after the import, new channels in mapping-table order), then time. As
  at export, a group takes the time of the **first visited note**, so the
  highest-priority channel decides. What you see after import is what export
  produces.
- **Leniency:** the field starts at the project's `export.grouping_leniency_ms`.
  Changing it affects only this import (and is stored in the link). 0 disables
  grouping.
- Existing project hits are not part of grouping and never move (*Claude's call*).
- A moved note keeps its **end time**: length = old end − group time, at least 1 ms.
- Duplicates inside a group (same sample channel; or same instrument channel and key)
  merge, keeping the larger volume and the longer length. That catches double
  triggers and flams written as two notes.
- The summary reports *38 chords grouped, widest 11 ms*, and grouped ghosts are
  marked, so an intended roll is easy to spot and the leniency can be lowered.
- **Group selection** in the piano roll applies the same rule to notes placed by hand
  (the user's answer to OQ-10: yes, in v1). See §12.5.

### 12.12 Linked MIDI and reload (D-104)

- **Stored in the project** (so undo covers it): `midi_links`, one per linked file.
  Each holds:
  - the path (relative to the project folder when inside it, else absolute, like
    `mapset_dir`) and the SHA-256 of the file as last imported;
  - every import setting: mode, offset, anchor, snap and tolerance, grouping
    leniency, velocity scaling, the mapping (source → channel id or skip, and drums
    or instrument per track);
  - `produced`: what the last import produced, sample hits as (channel, time) and
    notes as (channel, time, key, length, volume).
- **Several links** per project are fine (for example `drums.mid` and `piano.mid`).
- **Watching:** a `notify` watcher on each linked file, like the mapset watcher
  (D-20). Changes are debounced for 500 ms, since DAWs write in several steps. A file
  whose SHA-256 didn't change is ignored. A file that doesn't parse is retried on the
  next change, with a status bar warning in the meantime.
- **Never automatic:** a change shows a toast *drums.mid changed: +12 −3 notes ·
  Reload · Review*. Reload applies it; Review opens the import tab with the
  difference shown as ghosts. *Why:* an automatic edit would surprise the user
  mid-gesture and land in undo unasked.
- **Reload is a difference, not a replace.** Re-run the import with the stored
  settings to get the new result, then compare it with `produced`:
  - Gone from the MIDI: removed from the project if it's still there exactly as
    imported.
  - New in the MIDI: added, unless something is already there.
  - Same identity (channel, time, and key for notes) with a changed length or volume:
    updated if the project's copy still has the old value.
  - Anything the user moved, deleted or changed in the app is left alone. A note the
    user moved and the MIDI also moved can end up twice; the toast says *kept 3 notes
    you edited*.
- **New sources** in the changed file (a new drum key, a new track) have no mapping.
  The reload applies the rest, and the toast adds *1 new sound needs a channel ·
  Review*.
- **A deleted target channel:** its items are skipped, with a warning.
- **One undo step** per reload, including the updated link.
- **Commands:** File › Reload MIDI, *Edit link settings* (reopens the tab with the
  stored settings; applying is a reload with the new settings), and *Unlink* (keeps
  hits, drops the link). All are in the palette too. A missing file shows a status bar
  warning and the link is kept.

### 12.13 Difficulty layers

- Notes are written on the base layer. In a difficulty the piano roll shows the base
  notes and allows only **removing a moment** (a `RemoveEvent` override, D-17). Removed
  moments are drawn as hollow ghosts like removed hits (§5.3). The hint bar says
  *Notes are edited on the base layer. Here you can remove a moment for Hard only.*
  Notes dragged on the base layer stay hidden on Hard where they land, unless they
  join a moment Hard plays; a chord split by a drag stays hidden in both parts (D-120).
- `AddEvent` and `ReplaceChannel` overrides into or out of an instrument channel are
  refused in v1, because a moment carries no pitch on its own. `MuteChannel` works as
  today.
- **Linked imports go to the base layer only** (the user's answer to OQ-9). An import
  into a difficulty layer is always one-off (§12.9).

### 12.14 Code layout

| Crate | Adds |
|---|---|
| `hs-core` | `Note`, the channel kind and source types, note edits and the events invariant (`channel.rs`, `edit.rs`); expanding notes in `packing.rs`; `midi` (parsing with `midly`, tempo map, both timing modes, snap, grouping, mapping, the reload difference); `kit` (note-name parsing, middle-C guess, variant grouping and choice); the grid logic moved out of the UI |
| `hs-audio` | `soundfont` (rendering with `rustysynth`); decoding tests for 32-bit float and integer WAVs with extra chunks |
| `hs-session` | Kits in `library.rs`; copying kit keys; the render cache and worker jobs; the pending import (preview schedule with ghosts); `midi_links` watching and reload; saved drum and program maps and the SoundFont list in `settings.rs` |
| `hitsounds-rs` | `editor/piano_roll.rs`; `editor/midi.rs` (the import tab); the instrument lane in `paint.rs` and `canvas.rs`; the rack row in `rail.rs`; Browser kit rows in `library.rs`; menus, palette entries, F10, file drop; App settings sections for SoundFonts and saved maps |

`osu-format`, `hs-core` and `hs-separate` stay pure (CLAUDE.md). Parsing MIDI bytes is
pure; reading the file and walking kit folders happen in `hs-session`.

### 12.15 Project format 2 (draft, D-105)

`format_version` becomes 2. Older builds refuse it (project-format.md compatibility
rules). Format 1 files load with every channel as `"kind": "sample"`. Draft:

```jsonc
{
  "format_version": 2,
  "channels": [
    { "id": 1, "kind": "sample", "...": "as in format 1" },
    {
      "id": 9, "kind": "instrument", "name": "Piano", "color": "#4dd6c8",
      "sample_set": "soft", "hitsound": "whistle", "volume": 1.0,   // OQ-13 default
      "muted": false, "solo": false,
      "instrument": {
        "kind": "kit",
        "library_path": "<kit folder, absolute, from the library>",
        "name": "<kit name>",
        "middle_c": "c5",                      // "c3" | "c4" | "c5"; null for MIDI-number names
        "variants": [ { "name": "<subfolder>", "length_ms": 670 } ],
        "variant_rule": { "kind": "by_length" }, // or { "kind": "fixed", "variant": "<subfolder>" }
        "cut_at_note_end": true                  // D-107; true when missing
      },
      // or "instrument": { "kind": "soundfont", "path": "<sf2>", "sha256": "…",
      //                    "bank": 0, "preset": 0, "render_velocity": 127 }
      "events": [1000, 1500],                  // distinct note times, kept equal to notes (D-96)
      "notes": [ { "time": 1000, "key": 60, "length": 480, "volume": 0.8 } ]
    }
  ],
  "midi_links": [
    {
      "path": "midi/drums.mid", "sha256": "…",
      "timing": { "mode": "absolute", "offset_ms": 0.0 },
      // or { "mode": "map", "anchor_midi": "1:1", "anchor_ms": 1234.0 }
      "snap": { "enabled": true, "tolerance_ms": 5.0 },
      "grouping_leniency_ms": 15.0,
      "scale_velocity": true,
      "mapping": [
        { "source": { "track": 1, "channel": 10, "key": 36 }, "target": 1 },
        { "source": { "track": 2, "channel": 1, "bank": 0, "program": 0 }, "target": 9 },
        { "source": { "track": 1, "channel": 10, "key": 51 }, "target": null }
      ],
      "produced": [ [1, 1000], [9, 1000, 60, 480, 0.8] ]
    }
  ]
}
```

The shape is a draft: names may change when building, but every field listed is needed
by §12.6 to §12.12. Update project-format.md once it's built.

### 12.16 Build order and tests

All of it ships in one release. Within it:

1. **Core model.** Channel kind, `Note`, note edits, the events invariant, packing
   expansion, format 2 with loading of format 1. Move the grid logic into `hs-core`.
   Tests: one chord makes one package with one sample per note; gains quantise; a lone
   note sets the greenline volume; format 1 round trip; refusing `MoveEvents` between
   kinds. The preview's overlap limit (§12.8), with a mixer test: a 2 s sample
   scheduled every 200 ms keeps 8 voices and stops the oldest at the 9th; a
   skin-default source keeps 5; two different buffers don't limit each other.
2. **Sound sources.** Note-name parsing (sharps, flats, `s`, negative octaves, prefixes,
   MIDI numbers, duplicates), the middle-C guess (A0–C8, A1–C9, A−1–C7, partial sets),
   variant grouping and choice by length, kit-key copying, SoundFont rendering and the
   cache. Fixtures are **synthetic only**: generated WAVs in the 32-bit float and
   integer layouts with `smpl`, `acid` and `PEAK` chunks, and a tiny sine-wave SF2
   written by the test itself. A test with a real SoundFont is `#[ignore]`d and reads
   its path from an environment variable. Never commit the user's kits.
3. **Piano roll and instrument lanes.** kittest for every gesture in §12.5, the lane
   behaviour in §12.4, the difficulty-layer limits in §12.13. Re-run the 144 Hz frame
   budget (`fit_to_song_frame_budget`) with the piano roll open on a dense part (for
   example 5,000 notes over 60 keys) next to 30 channels.
4. **MIDI import.** Synthetic MIDI built with `midly` in the tests: tempo changes in a
   format 1 conductor track, a first tempo event after tick 0, SMPTE division, running
   status, velocity-0 note-offs, overlapping same-key notes, a missing note-off. Both
   timing modes, including a red line that isn't on a beat. Snap with ties and the
   tolerance. Grouping: a rolled chord becomes one moment at the time of the
   highest-priority note; a group snaps as one; duplicates merge with the larger
   volume; leniency 0 changes nothing; in a difficulty, a chord spread over 12 ms
   matches its object with nothing orphaned. Velocity scaling. Notes outside the song.
   The one-step commit and its undo.
5. **Linked reload.** The difference rules in §12.12, each as a test: removed,
   added, changed, user-moved, user-deleted, new source, deleted channel. Watcher
   debounce and an unchanged hash. Undo of a reload.
6. **Docs and QA.** Decisions, findings, architecture, project-format, README,
   `THIRD_PARTY_NOTICES.md` (`midly`, `rustysynth`), the roadmap. An on-screen pass
   with the QA hooks on synthetic MIDI and a synthetic kit. A hands-on pass with the
   user's kits and a real DAW export, done by the user.

### 12.17 Open questions

None. OQ-8 to OQ-13 were all answered or verified on 2026-11-24 (§12.18). If building
raises a new question, add it to decisions.md as OQ-14 onwards and ask the user.

### 12.18 Settled in planning (don't ask again)

| Question | Answer |
|---|---|
| Drums only first, or keysounds too? | **Both in v1** |
| One channel per pitch? | **No.** One instrument channel per instrument with a piano roll |
| Piano roll scope in v1 | **Full drawing and editing**, not only showing imported MIDI |
| Kits or SoundFonts? | **Both**, side by side |
| The user's keysound library | Must be easy to use: kits in the Browser, drag to use (D-99). The user supplies paths; none go in the docs |
| What velocity does | **Sets each note's hit volume** |
| Timing modes | **Both**: absolute from the MIDI tempo map (default) and map timing |
| After import | **Linked**, with an offer to reload when the file changes |
| Grouping leniency at import | **Yes**, the same logic as MT's `ZipLayers` leniency and the export's |
| Drum velocities from MIDI (OQ-8) | **Ignored for now**; no per-hit volume on sample channels |
| Linked imports in difficulty layers (OQ-9) | **No, base layer only** |
| *Group selection* in the piano roll (OQ-10) | **Yes, in v1** (§12.5) |
| *Same as source* for 32-bit kit files (OQ-12) | **Export what people expect**: 16-bit PCM WAV |
| Slots for new drum channels | The full table by GM key in §12.9. In short: kick Normal hitnormal; snare, side stick, clap Soft hitclap; crashes, china, splash Soft hitfinish; hats, rides, triangles Soft hitwhistle; tambourine, cowbell, maracas, shaker Drum hitwhistle; claves, wood blocks Drum hitnormal; high toms and high hand percussion Drum hitclap; low toms, low hand percussion, cabasa Drum hitfinish; everything else Normal hitnormal |
| Slot for new instrument channels (OQ-13) | **Soft hitwhistle** ("for piano make them soft-hitwhistle") |
| Does stable cut a replayed sample short? (OQ-11) | **Verified in stable: no**, up to 8 playbacks per file (5 for built-in defaults); the 9th takes over the oldest. Preview gets the same limit (§12.8) |

## 13. Importing hitsounds, with merges taken apart (D-135 to D-139)

Status: **planned and built 2026-11-30** (the roadmap tracks the phases; the calls
made while building are D-140, summed up in §13.12). This section is the spec. §13.11 lists what
the user already decided, so an implementing session doesn't ask again. As in §12,
*Claude's call* marks a default the user didn't discuss; changing it is fine if
building shows a better way, but record the change in decisions.md.

### 13.1 What it is for

A mapper wants to keysound a map that already has hitsounds. Most mappers already
have a hitsound difficulty that serves as the base. Today the app imports only Mapping
Tools' mania layer diffs, and only into a new project (D-66). There each note is
already one sample. A played difficulty is different: its custom-index files are often
**mixes**. The hierarchy (D-09) bakes several sources that sound at one moment into one
file per slot. And because all additions of an object share one addition set (findings
§1), a sound can be **moved to another set** when it plays with an addition from that
set.

Importing those files as they are would give one channel per mixed file. A keysound
added later (§12) would be merged on top of a sound that was already merged; export
couldn't re-balance it, and the rack would make no sense. So the import **takes the
merges apart**. Every sound that was ever mixed in becomes one channel on its own home
slot. Export then rebuilds the merges, with the new keysound channels in the
hierarchy as well. Nothing is merged twice, and the MIDI import's custom index count
(§12.9) is right from the start.

### 13.2 What a real mapset looks like

The planning example is beatmapset 1953106, difficulty [HYMN] (osu!standard,
`SampleSet: Soft`). Findings §14 records what it shows. In short:
- about 60 indexed files hold only 19 distinct sounds;
- some copies differ in bytes but decode to the same audio;
- a soft whistle appears as `drum-hitwhistle2` on objects with a drum clap or finish;
- real mixes fit their parts with 3–6 % of the energy left over, while files that
  aren't mixes leave at least 29 %.

Nothing from that mapset goes into the repo or the tests (CLAUDE.md).

### 13.3 The pipeline

The import runs on the worker thread with a progress card, in this order:

**read → resolve → find the distinct sounds → split mixes into parts → give each part a
home slot → order the channels → build the channels → check the result → preview →
commit.**

**Read and resolve** (pure, `hs-core`).

- **Input:** one difficulty (D-135). It can be any difficulty of the open project's
  mapset, or any `.osu`, whose folder then supplies the files as in D-66. Standard and
  catch difficulties take the path below. Mania layer diffs keep D-66's reader, then
  join at *find the distinct sounds*, since their samples can be mixes too.
- **Edges:** every clickable edge (circle, slider head, repeat and tail, spinner end)
  is resolved with the code export verification already uses:
  `DiffTimeline::from_document`, `hs_export::simulate::edge_sounds` and
  `resolve::locate`. If `hs-core` needs `edge_sounds`, move it there. Each edge gives
  its time, its normal set, its addition set, a file or skin sound for each sounding
  slot, and the greenline volume.
- **Ticks and slider bodies** don't become channels. When every index has a blank
  `sliderslide` or `slidertick`, the import turns on `mute_slider_slides` or
  `mute_slider_ticks` (D-39). Custom tick and slide samples are counted in the summary
  as *not imported*.

**Find the distinct sounds** (`hs-audio`, pure DSP on decoded buffers).

- Each file is decoded once and conformed to one rate and layout
  (`resample::conform`).
- **Two files are one sound** when their normalised correlation is at least 0.98 at the
  best lag within ±10 ms. This ignores gain, so a copy baked at 50 % is the same sound,
  with its gain ratio kept.
- Files under 1024 bytes are silence (findings §2) and never a sound.

**Split mixes into parts** (D-136).

- **The fit:** each distinct sound gets a non-negative least squares fit over the
  others, target ≈ Σ gᵢ · sourceᵢ, with a lag search per source. The problem is small:
  the Gram matrix is n × n for n ≤ about 100 sounds, built from dot products and
  solved with Lawson–Hanson.
- **A part** is a sound the others can't fit: more than 15 % of its energy is left
  over. That is the default, and the panel's advanced section can change it.
- **A mix** is then fitted again from the parts alone. Every part with g ≥ 0.05 is a
  component. If more than 15 % is still left over, the mix holds a sound that never
  plays alone. That sound becomes a part of its own, marked *unresolved*, so nothing is
  lost.
- **Gains inside a mix** are taken relative to the loudest component. A uniform scale
  (0.93 and 0.93) is the clip normalisation that `hs_audio::mix` and Mapping Tools
  apply, not a volume choice.
- **Clipped samples:** samples at full scale (a 16-bit WAV mix that clipped) are left
  out of the fit.

**Give each part a home slot** (D-137). A merge never changes the sound type (a
whistle stays a whistle); only the set can change. For each part:

1. Collect every edge where it **plays alone in its slot**, meaning the slot's file is
   that part.
2. Drop the edges where it was **moved**. An addition was moved when another addition
   on the same edge has its home in that set, since one addition set covers them all.
   A hitnormal was moved when its slot also holds a louder part from another set.
3. **Home** is the set with the most remaining solo plays. A tie goes to the set the
   difficulty's greenlines use most.
4. A part that never plays alone, only inside mixes, takes the set where it occurs
   most often (the user's answer). The summary marks it *guessed*.

**Order the channels** (priority is rack order, D-09).

- **Constraints:** each moved or mixed slot is one. The part whose home set the slot
  plays in must rank above the parts moved into it. A soft snare mixed into
  `drum-hitclap` puts the drum tom above the snare.
- **Order:** the parts are sorted topologically. Parts with no constraint keep slot
  order (hitnormal, whistle, finish, clap), then first appearance.
- **Cycles:** a cycle can't be honoured by any order. It is broken at the constraint
  with the fewest edges, and the moments it affects are listed.

**Build the channels.**

- **One sample channel per part.** It goes on the part's home slot. Its sample is the
  cleanest file that holds the part alone (WAV before Ogg, then the most used), copied
  into `samples/` (D-45 reuses identical copies).
- A skin part becomes a skin channel, as `LayerSample::Skin` does today.
- Names follow D-66: the file stem, or *soft-hitwhistle (skin)*.
- **Events:** every edge time where the part sounds, alone or in a mix.
- **Skin hitnormals:** a skin hitnormal is a hitsound only when its set differs from
  what an empty object plays there (D-91). The plain one (255 edges of skin
  `soft-hitnormal` in [HYMN]) gets no channel.
- **Volume** (D-138, the user's answer: mappers set volume with greenlines). Greenline
  volume becomes the base volume envelope, as in D-66. Each part gets **one channel at
  its most common gain**, rounded to 5 % and capped at 100 %, with no extra channels
  per volume. Hits where the part sat at another gain inside a mix come back at the
  channel's volume. The summary counts them.
- **Mania sources** keep D-66's channel per sound and volume, since there the note
  volume is how the Preview Helper stores each layer's own volume, not a greenline
  change (*Claude's call*).

**Check the result.** Before the preview is shown, the would-be project is projected
onto the source difficulty (`projection::project`, then `packing::packages_for`). Each
edge's planned parts and gains are compared with what it played originally:

- **Match:** the same parts in the same slots, with gains within 5 %.
- **Close:** the same parts and slots, with gains further off. These are expected after
  D-138 and are listed folded.
- **Different:** a part missing or extra, or a slot that changed set (usually from a
  broken cycle).

The headline reads like *412 of 418 hits rebuild exactly*. Each *different* or *close*
row seeks to its hit when clicked.

### 13.4 Into the open project or a new one (D-139)

Both work, for **standard, catch and mania** sources (the user's answer). This extends
D-66, which only made a new project from a mania diff.

- **New project:** *New project* offers *Start from a hitsounded difficulty*, which
  replaces D-66's mania-only path. The mapset is found as D-66 says.
- **Open project:** File › *Import hitsounds from a difficulty…* and the palette.
  The import goes to the base layer, and is refused in a difficulty layer, since the
  result is the base that the difficulties project from.
- **Existing channels** (*Claude's call*). A part whose sound matches an existing
  sample channel's sample (the same test as *find the distinct sounds*) on the same
  slot adds its hits to that channel instead of making a new one. Its row says
  *→ Snare (existing)* and can be switched to *new channel*. Hits already at a time are
  kept once.
- **Volume curve** (*Claude's call*). A row offers *Replace the hit volume curve with
  the difficulty's greenlines* or *Keep the current curve*. Replace is the default only
  when the project's curve is empty.
- **Undo:** the import is one step either way.

### 13.5 The import tab

It follows the pattern of the MIDI import (D-101, D-109 (3)). A right-dock tab,
*Hitsound import*, holds the pending import as if it were applied, and its ghost hits
play with the song. Top to bottom:

1. **Source:** a difficulty picker (the open mapset's difficulties, or *Choose
   .osu…*).
2. **Sounds:** one row per part, in the planned rack order. Each row has a play button
   and shows:
   - the home slot and why it was chosen (*alone 113× on Soft whistle; moved to Drum
     8×*), with *guessed* or *unresolved* when it applies;
   - how many hits the part plays on, and how many mixes it is in;
   - the target channel, new or existing.

   The home slot can be changed and rows can be dragged; either re-runs the channel
   order and the check. A row can be **merged** into another (two parts that are
   really one sound) or skipped.
3. **Mixes:** a folded section with each mixed file, its components and gains, and how
   much was left over. A mix can be played next to its rebuilt version.
4. **Options:** the volume curve row (§13.4) and, folded, the thresholds of §13.3.
5. **Summary:** channels new and reused, hits, parts *guessed* or *unresolved*, hits
   whose gain changed, cycles broken, tick and slide sounds not imported, and the
   check's headline.
6. Pinned below the scrolling part, as D-118 does: the headline, **Import** and
   **Cancel**.

### 13.6 Not in v1

- Recognising imported parts as notes of a keysound kit and folding them into an
  instrument channel.
- Splitting a sound that never plays alone with source separation.
- Custom slider tick and slide sounds as channels.
- Storyboard samples.

### 13.7 Code layout

| Crate | Adds |
|---|---|
| `hs-core` | `import/standard.rs`: resolving edges into slot plays, home slots, priority constraints and the order, building channels and the check. Pure; it takes the split as input. D-66's mania reader moves beside it as `import/mania.rs` |
| `hs-audio` | `unmix.rs`: sound identity and the NNLS split, on `AudioBuffer`s |
| `hs-session` | Reading the difficulty and its files, decoding, the worker job, the pending import as a project (like `midi_import.rs`), matching existing channels, the commit |
| `hitsounds-rs` | `editor/hs_import.rs` (the tab), the File menu and palette entries, the New project choice |

### 13.8 Tests (synthetic only)

The fixtures are generated: sine or noise bursts as parts, mixed by the test with
`hs_audio::mix` (clip normalisation included), encoded to WAV and Ogg, and placed in a
generated `.osu`. The tests:

- A re-encoded copy is one sound; a copy at 50 % is one sound with its gain.
- Mixes of two and of three parts split exactly, with their gains. A mix holding an
  unseen sound gives an *unresolved* part.
- A snare alone on Soft clap and a tom alone on Drum clap, mixed into `drum-hitclap3`:
  the snare's home is Soft clap, the tom ranks above it, and re-export writes the same
  slots.
- A Soft whistle moved to Drum by a drum clap on the same edge keeps its Soft home.
- A part that never plays alone takes the set it occurs in most and is marked
  *guessed*.
- A plain skin hitnormal gets no channel; a skin hitnormal of another set does.
- A priority cycle is broken and its moments are listed.
- A part's channel volume is its most common gain; hits at other gains are counted,
  not split.
- Exporting a project with hitsounds-rs and importing it back reports every hit as
  *match*.
- Into the open project: a matching existing channel is reused, a non-matching one
  isn't, and the volume curve choice behaves as §13.4 says. Mania into the open
  project works the same way.
- The commit and its undo are one step.

### 13.9 Build order

1. The split (`hs-audio::unmix`) with its tests.
2. Resolving, home slots, the order, building channels and the check (`hs-core`).
3. The session job, the pending import, matching existing channels, and the commit,
   for standard, catch and mania sources.
4. The tab, the entry points and the New project choice, with kittest.
5. Docs (decisions, findings, architecture, README) and an on-screen pass on a
   synthetic mapset. A hands-on pass with a real hitsounded set, done by the user.

### 13.10 Open questions

None. New questions go into decisions.md as OQ-14 onwards.

### 13.11 Settled in planning (don't ask again)

| Question | Answer |
|---|---|
| What the import is for | **Import a map's hitsounds cleanly, then add keysounds on top**. Turning keysounds already in a map into instrument channels is not in v1 |
| Merged samples | **Taken apart** into their parts, each on its home slot; export rebuilds the merges |
| How many source difficulties | **One**, into the base layer; most mappers already have a base hitsound difficulty |
| A part heard at several volumes | **One channel at the most common volume**; mappers set volume with greenlines, which become the volume curve |
| A part that never plays alone | **Its set is guessed from where it occurs most** |
| Into which project | **The open project as well as a new one**, and mania layer diffs can go into the open project too |

### 13.12 Built (2026-11-30)

What building changed or settled (D-140):

- **Finding the parts.** "The others can't fit it" is symmetric for one sound
  against one other, so it can't tell a part from a mix dominated by that part. The
  parts are the smallest set that explains every sound: sounds nothing else fits,
  then, one at a time, the unexplained sound that leaves the rest best explained.
- **Unresolved mixes** stay whole as a part, and a bigger mix can be split into one
  and other parts.
- **Cost.** Files are compared as mono at 22.05 kHz over their first 6 s, with the
  lag of no shift or of lined-up onsets. On the planning mapset, 44 files gave 16
  sounds and 4 mixes in 0.13 s, and the whole plan of [HYMN] took 0.15 s.
- **Result on the planning mapset:** [HYMN] imports as 12 channels, and all 572
  sounding edges rebuild exactly. One order constraint is broken; it is stronger
  than the hierarchy needs, and its moment still rebuilds.
- **The tab** is called *Import*. Rows move with up and down arrows. New channels
  go below the open project's channels.
- **A dropped `.osu`** opens the import, or starts a new project from it when no
  project is open.
- **Code:** `hs_audio::unmix` (the stereo-aware split and `same_sound`),
  `hs_core::import::{source, plan, overrides}` (the mania reader moved to
  `import/mania.rs`, and `edge_sounds` to `hs_core::resolve`),
  `hs_session::hs_import` (the pending import), and `editor/hs_import.rs` (the tab).
- **Refinements (D-141, 2026-12-01):** timing-point volume curve skipping isolated
  ≤ 5 % slider-tail mutes; stereo comparison, cached lags and real mix gain
  preservation; exact disjunctive priority constraints; open-project `check()` with
  per-edge gains, silent-hitnormal reporting and `DiffReason` tooltips; optional
  reordering of reused existing channels; opt-in per-diff override import in the same
  pass (`import/overrides.rs`); in-memory preview without eager `samples/` copies;
  inline row rename/volume and clickable `broken`/`close` seek buttons.

---

## 14. Custom slider ticks, slides and whistles (D-142 to D-147)

Status: **planned and built 2026-12-01** (the roadmap tracks the phases; build-time
calls are summed up in §14.13). This section
is the spec. §14.12 lists what the user already decided, so an implementing session
doesn't ask again. As in §12 and §13, *Claude's call* marks a default the user didn't
discuss; changing it is fine if building shows a better way, but record the change in
decisions.md.

### 14.1 What it is for

Today hitsounds-rs handles slider sounds in three limited ways:

- **`TickPolicy::Render` (D-05):** channel hits landing on a slider tick render into
  `<set>-slidertick<index>` (starting at `body_sample_first_index`, default 100) with a
  revert greenline at `tick + 5 ms`.
- **Blanking at custom indices (D-39):** `export.mute_slider_slides` and
  `export.mute_slider_ticks` write 44-byte silent WAVs for every `(set, index)` with
  `index != 0` that sliders play under.
- **Per-slider body override (D-05):** `Override::SliderBody { slider_time, sample_set,
  whistle }` changes a slider's object-level `normalSet` and whistle bit, but cannot
  attach a custom audio file.

Everything needed for simulation and looping preview is already built:
`hs_export::slider::slides` tracks live greenline changes mid-slider (`now + 5 ms`),
`slider::tick_at` resolves ticks (`tick + 2 ms`), `hs_export::plan` feeds both into the
preview, `hs_audio::Mixer` loops sustained voices until `end_ms`, `CustomIndex.slots`
is keyed by arbitrary slot stems, and `apply.rs` (D-81) already inspects `sliderslide`,
`sliderwhistle` and `slidertick` slots when deciding whether a reset slider head can
keep the preceding index.

This feature builds two layers on top of that foundation:

1. **Mapset / sample-set defaults (D-142, D-143):** replace the binary mute toggles
   with a choice of **Skin default**, **Silent**, or **Custom file** (with relative
   volume) for `sliderslide`, `sliderwhistle` and `slidertick`, globally or overridden
   per sample set (`Normal`, `Soft`, `Drum`), applied at custom indices.
2. **Per-slider custom slide and whistle overrides (D-144):** extend
   `Override::SliderBody` with optional custom `sliderslide` and `sliderwhistle`
   samples, packed directly into `CustomIndex` slots with no extra greenlines.

### 14.2 Data model and project format 3 (D-142, D-146)

In `hs-core` (pure, no I/O):

```rust
/// What a slider sound slot (`sliderslide`, `sliderwhistle`, `slidertick`) plays.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SliderSample {
    /// Leave to the skin (no file written).
    #[default]
    SkinDefault,
    /// Write the 44-byte blank WAV (silence, D-39).
    Silent,
    /// Custom sample file (project-relative under `samples/` or absolute),
    /// with relative gain `0.0..=1.0` baked into the rendered file.
    File {
        path: PathBuf,
        #[serde(default = "one_f32")]
        volume: f32,
    },
}

/// One default for all sample sets, with optional per-set overrides.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PerSet<T> {
    #[serde(default)]
    pub all: T,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normal: Option<T>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soft: Option<T>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drum: Option<T>,
}

/// Default sounds for `sliderslide`, `sliderwhistle` and `slidertick` at custom indices.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SliderDefaults {
    #[serde(default)]
    pub slide: PerSet<SliderSample>,
    #[serde(default)]
    pub whistle: PerSet<SliderSample>,
    #[serde(default)]
    pub tick: PerSet<SliderSample>,
}
```

- **Resolution:** `SliderDefaults::resolve(sound: SliderSound, set: SampleSet) -> &SliderSample`
  checks the concrete set override (`normal` / `soft` / `drum`) first, then `all`.
- **On `ExportSettings`:** add `#[serde(default)] pub slider_samples: SliderDefaults`.
- **On `Override::SliderBody`:** extend with backwards-compatible optional fields:
  ```rust
  SliderBody {
      slider_time: Ms,
      sample_set: SampleSet,
      whistle: bool,
      #[serde(default, skip_serializing_if = "Option::is_none")]
      slide: Option<SliderSample>,
      #[serde(default, skip_serializing_if = "Option::is_none")]
      whistle_sample: Option<SliderSample>,
  }
  ```
  Allow `sample_set: SampleSet::Auto` so a mapper can give a slider a custom slide or
  whistle file without overriding the difficulty's greenline sample set.
- **Format version 3 (D-146):** bump `hs_core::project::FORMAT_VERSION` from `2` to
  `3` (older builds would silently drop `slider_samples` and custom `SliderBody` fields
  and write skin defaults instead). Format 1 and format 2 projects load and upgrade in
  `Project::upgrade()`:
  - Keep `mute_slider_slides` and `mute_slider_ticks` as `#[serde(default,
    skip_serializing)]` legacy fields (like `legacy_skin_dir` in D-40).
  - If `mute_slider_slides` is true and `slider_samples.slide.all` is `SkinDefault`,
    set `slide.all = SliderSample::Silent` and (when `whistle.all` is `SkinDefault`)
    `whistle.all = SliderSample::Silent`, matching the previous blanking of both
    `Slide` and `Whistle`.
  - If `mute_slider_ticks` is true and `slider_samples.tick.all` is `SkinDefault`, set
    `tick.all = SliderSample::Silent`.
- **Relative volume:** `SliderSample::File { volume, .. }` converts to a `SourceMix`
  with `gain_pct` (rounded to `1..=100` or `GAIN_STEP_PCT`; at `100`, `single_source`
  copies matching WAV/OGG files unchanged per D-69). Greenline hit volumes are never
  altered.
- **Security (D-127):** custom slider file paths go through `SampleLibrary::allows` and
  `NetworkTrust` just like channel samples.

### 14.3 Mapset / sample-set defaults at custom indices (D-142, D-143)

Defaults apply **only where a slider or tick plays under a custom index (`index != 0`)**,
leaving index-0 sliders on the skin (the user's choice, matching D-39).

- **Export (`hs-export/src/export.rs`):**
  - Replace the `blanks: BTreeSet<String>` collection with a map of default slider
    outputs (`stem -> BTreeSet<SourceMix>`), populated after `written_objects` and
    `written_points` are verified:
    - For every `(start, stop, playing)` in `slider::slides(tl, &written_objects,
      &written_points, general_set)` and every `tick` in `tl.ticks` via
      `slider::tick_at(...)`:
      - Skip when `playing.index == 0`.
      - Resolve `project.export.slider_samples.resolve(playing.sound, playing.set)`.
      - Skip `SkinDefault`; record `Silent` as `single(Source::Silent)` or `File` as
        `single_at_gain(Source::File { path }, gain_pct)`.
  - **Precedence:**
    1. Per-tick rendered events (`TickPolicy::Render`) and per-slider custom
       `SliderBody` slots already in `needed` always win (`needed.contains_key(stem)`).
    2. Default slider files respect the same `protected_audio`, `retained_indices` and
       `foreign` / `take_over_samples` guards as blanks do today.
    3. `Silent` writes the 44-byte blank WAV (`blank_sample`); `File` renders through
       the same `SampleLibrary::render` + format (`single_format`, D-69) path as hit
       samples, with the sustained-sample check rule of §14.5.
- **Cost:** zero extra custom indices and zero extra greenlines.
- **Preview parity (`hs-export/src/plan.rs`, D-26):**
  - In `preview_with_mapset`, `slider_sound` resolves in the same order:
    1. `schema` slot (when present and `CustomIndex::needs_file` is true — covers both
       `TickPolicy::Render` ticks and per-slider custom `SliderBody` slots);
    2. existing foreign mapset file at `p.index != 0`;
    3. `project.export.slider_samples.resolve(p.sound, p.set)` when `p.index != 0`
       (`Silent` → `Source::Silent`, `File` → `Source::File` at its baked gain,
       `SkinDefault` → fall through);
    4. `Source::SkinSlider { set: p.set, sound: p.sound }`.
  - `hs-session::playback` already schedules sustained voices with `end_ms` and caches
    by `(content, auto_fix)`, so custom slides, whistles and ticks are heard in preview
    immediately.

### 14.4 Per-slider custom `SliderBody` overrides (D-144)

Per-slider custom `sliderslide` and `sliderwhistle` samples are **slot-baked into
`CustomIndex`**, avoiding extra greenlines at slider heads (`head + 5 ms` lookahead)
and letting body volume follow the active greenline / volume envelope (D-44).

1. **Skin slider fallback in `CustomIndex::needs_file` (`hs-core/src/packing.rs`):**
   - Teach `CustomIndex::needs_file(slot, mixes)` that a single
     `Source::SkinSlider { set, sound }` at `gain_pct == 100` needs **no file** when
     `sound.stem(*set, 1).as_deref() == Some(slot)` (matching how `Source::Skin`
     already works for hit slots).
2. **Preventing index leakage across sliders (`hs-export/src/plan.rs`):**
   - A `CustomIndex` with `{ "soft-hitnormal": skin, "soft-sliderslide": custom.wav }`
     would otherwise `fit` a normal slider whose requirement only names
     `"soft-hitnormal"`, causing the normal slider to accidentally play `custom.wav`.
   - Rule: whenever any enabled difficulty in the export uses a per-slider custom
     `SliderSample` override for `(set, sound)` (i.e. a concrete slot such as
     `soft-sliderslide` or `soft-sliderwhistle`), **every** `SliderHead` and
     `SliderRepeat` package that plays under that `(set, sound)` without a per-slider
     override adds its expected default to `requirement.slots`:
     - `SkinDefault` → `Source::SkinSlider { set, sound }` at 100 % (writes no file
       thanks to step 1, but blocks merging with the custom-slide index);
     - `Silent` → `Source::Silent`;
     - `File` → `Source::File` at its baked gain.
   - Circles and spinner ends do not play `sliderslide` / `sliderwhistle`, so they can
     still share indices freely with either custom-slide or default sliders.
   - `apply.rs` D-81 (`plays_skin`) already checks `CustomIndex::needs_file` on
     `sliderslide`, `sliderwhistle` and `slidertick`, so an empty reset slider head
     after a custom-slide slider leaves that custom index automatically.
   - When no per-slider custom body overrides exist for `(set, sound)`, no slider slots
     are added to edge requirements and packing is unchanged.
3. **Explicit override on an otherwise-empty slider head (*Claude's call*):**
   - If a mapper explicitly sets a custom `slide` or `whistle_sample` on a slider whose
     `SliderHead` (or `SliderRepeat`) is `HitKind::Empty` (no event and no fallback,
     normally reset to index 0), emit a resolved package for that edge whose hitnormal
     is `Source::Skin { set: edge.point_set, sound: Normal }` plus the custom body
     slot(s), with `volume: None` on `WrittenHit` so the active greenline volume is
     preserved. That way an explicit per-slider override always plays instead of being
     silently dropped at index 0.
4. **Mid-slider greenlines and re-export history (`hs-export/src/slider.rs`):**
   - In `slider::apply`, for each span `[edge_start, next_edge)` of a slider carrying a
     custom body sample, propagate the span's assigned `sample_index` onto any existing
     non-tick greenlines strictly inside `(edge_start + 5 ms, next_edge - 2 ms)` (before
     applying `TickPolicy::Render` ticks and their `+5 ms` reverts), keeping SV, BPM,
     volume, kiai and sample set untouched.
   - Record custom-slide adjustments in `Manifest.sliders` (`slider::History`) where
     needed so direct re-exports cleanly restore previous slider writes.
   - **Verified in stable:** mid-slider SV greenlines keeping both the custom index and
     resolved sample set let a custom `sliderslide` keep looping seamlessly without
     restarting or cutting out (D-144).
5. **Export verification (`hs-export/src/export.rs`):**
   - Mirror the existing `slider::tick_at` check with a verification pass over
     `slider::slides(tl, &written_objects, &written_points, general_set)`: confirm that
     every span belonging to a slider with a custom `SliderBody` sample resolves to its
     expected `(set, sound, index)` and that `needed` contains the matching rendered
     sample. Report any greenline conflict as a blocking export problem.
   - In `WriteMode::HitsoundOnly`, keep the existing warning that slider body overrides
     apply to direct export.

### 14.5 Ranking checks and `auto_fix` for sustained slider sounds (D-145)

*Claude's call.* Ranking Criteria require clicked hitsounds to reach their impact within
5 ms (`LatePeak`), and `auto_fix` trims leading silence before a late impact.

- **`slidertick`:** percussive, so keep all checks (`TooShort`, `LatePeak`, `TooSmall`,
  `SilentNotBlank`) and both `auto_fix` steps (trim leading silence + pad to 25 ms).
- **`sliderslide` and `sliderwhistle`:** continuous looping sounds (often soft swells or
  seamless loops whose peak is naturally > 5 ms in, and where trimming start frames can
  break loop alignment). Add a `sustained: bool` (or `SampleClass`) parameter to
  `check_sample` and `auto_fix` in `hs-export/src/checks.rs` so `sliderslide` and
  `sliderwhistle`:
  - **skip** `LatePeak` and `TrimmedLeadingSilence`;
  - **keep** `TooShort` (pad to 25 ms), `TooSmall` (< 1024 bytes) and `SilentNotBlank`.
- Preview passes the same flag when running `auto_fix` on generated slider samples so
  preview and export stay identical (D-26).

### 14.6 Session and UI

- **Sample copying (`hs-session`):**
  - Add a session helper reusing the existing channel-sample copy and byte-dedup logic
    (D-45) to import a chosen file into `samples/` for either a `SliderDefaults` slot or
    a `SliderBody` override, registering trusted network servers (D-127).
  - Clear/invalidate cached renders when a slider sample changes, and support auditioning
    a configured slider sample directly.
  - Update `hs-session/src/hs_import.rs` so imported muted slides/ticks write
    `SliderSample::Silent` into `export.slider_samples` instead of the legacy booleans.
- **Project settings › Slider sounds (`hitsounds-rs/src/views.rs`):**
  - Same home as *Hitnormal under lone additions* (D-78), because slider sounds affect
    both preview and export.
  - Three rows: **Slider slide**, **Slider whistle**, **Slider tick**.
  - Each row has:
    - mode picker: **Skin default** / **Silent** / **Custom file**;
    - when **Custom file**: file name, audition button, *Choose…* (plus drag-drop from
      Browser or Explorer), relative volume control (`5–100 %`), and Clear;
    - collapsible **Per sample set (Normal / Soft / Drum)** disclosure (collapsed by
      default), where each set defaults to *Same as all* or picks its own `SliderSample`.
  - One-line help text: *"Applies wherever a slider plays on a custom index (sliders on
    index 0 keep the skin's sound). Custom ticks from Difficulty review › Slider ticks
    override this."*
  - All changes emit `Edit::SetExport` (one undo step, apply on change, D-49).
- **Export view (`hitsounds-rs/src/export_view.rs`):**
  - Replace the two *Blank slider … at custom indices* checkboxes with a compact
    read-only summary of the project's slider sound settings (matching *Lone additions*),
    with a note pointing to *File › Project settings…*.
- **Difficulty Objects lane — osu!-style object timeline (`paint.rs`, `canvas.rs`, `model.rs`, D-147):**
  - Upgrade the Difficulty **Objects** lane from disconnected diamonds into an osu!-editor-style object strip:
    - **Circles** draw as round nodes showing their **osu! combo number** (`1, 2, 3…`, reset on `new_combo` bit `0x04` and after spinners, computed on `Edge` in `DiffTimeline::from_document`), with the **projection state on the outer ring colour** (matched lime, fallback amber, muted slate, empty coral).
    - **Sliders** draw a filled **body capsule** connecting head → repeats → tail, with the head circle carrying its combo number, repeat and tail circles unnumbered (each keeping its own edge projection-state ring colour), and slider ticks sitting along the body.
    - **Body appearance:** subtle graphite fill for default/skin, dim/dashed for `Silent`, tinted fill + accent border (and truncated sample name when zoomed in) when carrying a custom `sliderslide` or `sliderwhistle` override. Hovering a body names its time, duration and resolved slide/whistle sample in the hint bar.
  - **Clicking, selecting and dropping on slider bodies:**
    - Clicking a **head / repeat / tail circle center** selects that edge (`Target::Edge`, unchanged) and also displays its **Selected slider body** section in Difficulty review (so very short sliders where head and tail nearly touch stay effortless to edit).
    - Clicking a **slider body capsule** selects that slider body (`Target::SliderBody`); **Ctrl+click**, **Shift+click** or **box-dragging** across the Objects lane selects **multiple slider bodies** at once so entire song sections can be assigned in one undo step.
    - **Dropping an audio file** (from Browser or Explorer) directly onto a slider body (or onto any body in a multi-slider selection) pops a compact 2-button choice at the drop point — **Slide** / **Whistle** — and applies the sample to the target slider(s) in one undo step.
    - Right-clicking a slider body or slider head keeps the **Slider body sound** menu (`Auto / Normal / Soft / Drum`, `Slide` / `Slide and whistle`, *Custom slide sample…*, *Custom whistle sample…*, *Clear override*).
- **Difficulty review (`inspector.rs`):**
  - When one or more slider bodies (or a slider edge) are selected in a difficulty layer, show **Selected slider body** (or **Selected slider bodies (N sliders)** for multi-selection, showing mixed state where values differ) with: sample set (`Auto / Normal / Soft / Drum`), whistle toggle, custom slide sample (*Project default* / *Skin default* / *Silent* / *Custom file* + volume + audition + Browser drop), custom whistle sample (enabled when whistle is on), and *Clear override*.
  - Update `override_label` in `inspector.rs` to show custom file names (e.g. `Slider body Soft slide (synth_loop.wav) at 01:23.456`).

### 14.7 Not in v1

- Dedicated timeline channels or time-range lanes for `sliderslide` / `slidertick`.
- Forcing index-0 sliders onto a custom index for mapset/set-wide defaults (D-143).
- **Dedicated `100+` body indices with independent greenline volume for `sliderslide`.**
- Importing non-uniform per-tick `CopyToSliderTicks` files as channels in hitsound import (custom `sliderslide`, `sliderwhistle` and uniform `slidertick` files are imported as of D-148).

### 14.8 Code layout

| Crate | Changes |
|---|---|
| `hs-core` | `SliderSample`, `PerSet<T>`, `SliderDefaults` (`slider.rs` or `project.rs`); `ExportSettings.slider_samples` + legacy migration in `Project::upgrade()`; `FORMAT_VERSION = 3`; `Override::SliderBody` `slide` and `whistle_sample` fields; `CustomIndex::needs_file` handling `Source::SkinSlider`; `Edge.combo_number` in `DiffTimeline::from_document` (D-147) |
| `hs-export` | `export.rs` default slider file rendering, `slider::slides` verification, `needed` precedence; `plan.rs` preview resolution and `DiffPlan` per-slider body slots + anti-leakage + empty-head handling; `slider.rs` extended `Bodies`, mid-slider index propagation, `History` updates; `checks.rs` sustained-sample check/auto-fix rule |
| `hs-session` | Project `samples/` copy helper + `NetworkTrust` for slider samples; `hs_import.rs` writing `slider_samples`; audition & preview cache invalidation |
| `hitsounds-rs` | Project settings *Slider sounds* section (`views.rs`); Export view summary (`export_view.rs`); osu!-style Objects timeline with combo numbers, projection-state rings, clickable/multi-selectable slider bodies and 2-button Slide/Whistle drop popover (`paint.rs`, `canvas.rs`, `model.rs`, `rail.rs`, D-147); Selected slider body (single + batch) inspector & `override_label` (`inspector.rs`), worker jobs (`worker.rs`) |

### 14.9 Tests (synthetic only)

- **Core (`hs-core`):**
  - Format 1 and 2 projects with `mute_slider_slides` / `mute_slider_ticks` upgrade to
    format 3 (`Silent` on slide+whistle / tick) and round-trip cleanly; format > 3 is
    refused.
  - `SliderDefaults::resolve` prefers per-set overrides over `all`.
  - `Override::SliderBody` JSON round-trip with and without `slide` / `whistle_sample`
    and with `SampleSet::Auto`.
  - `CustomIndex::needs_file` returns `false` for matching `Source::SkinSlider` at 100 %
    and `true` for mismatched set, non-100 % gain, `File`, or `Silent`.
- **Export & preview (`hs-export`):**
  - Mapset-wide and per-set custom `sliderslide`, `sliderwhistle`, and `slidertick`
    export the expected files (with baked volume and D-69 single-format copy-paste at
    100 %) and play identically in `preview`.
  - Sliders/ticks on index 0 keep the skin default (D-143).
  - `TickPolicy::Render` custom ticks take precedence over default custom `slidertick`
    on those ticks while other ticks keep the default.
  - Two sliders with identical head hitsounds — one with a custom `SliderBody` slide
    and one default — split into separate indices and never leak onto each other; a
    circle with the same head hitsound still shares an index.
  - An explicit custom `SliderBody` on an empty slider head plays its custom slide with
    the skin hitnormal and keeps the active greenline volume.
  - A mid-slider SV greenline inside a custom-slide slider keeps the slider's custom
    index and passes `slider::slides` verification.
  - A looping `sliderslide` / `sliderwhistle` with a slow attack (> 5 ms peak) triggers
    neither `LatePeak` nor `TrimmedLeadingSilence`, while a `< 25 ms` slide is padded;
    a late-peak `slidertick` still warns/trims.
  - Changing or clearing a custom slider sample removes the stale exported file on
    re-export.
- **Session & UI (`hs-session`, `hitsounds-rs`):**
  - Picking a slider sample copies and deduplicates into `samples/` and respects
    `NetworkTrust`.
  - `hs_import` sets `slider_samples` to `Silent` for blank mapset slider files.
  - Kittest covering Project settings *Slider sounds* (mode switch, per-set override,
    undo), clicking & multi-selecting slider bodies on the osu!-style Objects lane, the
    2-button Slide/Whistle drop popover, and Difficulty review *Selected slider body*
    override editing (single and batch).

### 14.10 Build order

1. **Phase 1, core model (`hs-core`):** `SliderSample`, `PerSet`, `SliderDefaults`,
   format-3 upgrade from legacy `mute_slider_*`, extended `Override::SliderBody`,
   `CustomIndex::needs_file` for `SkinSlider`, `Edge.combo_number` in `DiffTimeline`,
   unit & JSON round-trip tests.
2. **Phase 2, packing, export and preview (`hs-export`):** mapset/set default slider
   rendering and preview, per-slider `SliderBody` slot packing with anti-leakage,
   empty-head handling, mid-slider index propagation, `slider::slides` verification,
   sustained-sample `checks.rs` rule, full export/preview/re-export tests.
3. **Phase 3, session (`hs-session`):** copy-into-`samples/` helper for slider samples,
   `hs_import.rs` migration, audition and preview cache invalidation.
4. **Phase 4, UI (`hitsounds-rs`):** Project settings *Slider sounds*, Export view
   summary, osu!-style Objects lane (combo numbers, projection-state rings, clickable &
   multi-selectable slider bodies, 2-button Slide/Whistle drop popover), Difficulty
   review *Selected slider body* single/batch inspector, kittest.
5. **Phase 5, docs and QA:** update `decisions.md` (mark built, record any build-time
   calls), `project-format.md` (format 3 example), `findings.md` (mark mid-slider
   verification status), `roadmap.md`, and run an on-screen QA pass on a synthetic
   mapset.

### 14.11 Open questions

None. New questions go into decisions.md as OQ-14 onwards.

### 14.12 Settled in planning (don't ask again)

| Question | Answer |
|---|---|
| Which levels of custom slider sounds to support | **Mapset / sample-set defaults** (`SkinDefault` / `Silent` / `File`, globally or per Normal/Soft/Drum) **and per-slider custom `SliderBody` overrides** (D-142, D-144). Timeline channels for slider slides/ticks are out of scope for v1 |
| Sliders and ticks at index 0 | **Apply defaults at custom indices only** — leave index-0 sliders on the skin, matching D-39's blanking behaviour (D-143) |
| Include `sliderwhistle` | **Yes** — support `sliderslide`, `sliderwhistle` and `slidertick` together (D-142, D-144) |
| Objects lane look & slider body editing | **osu!-editor-style object strip** with **combo numbers** inside nodes, **projection state on the ring colour**, clickable + multi-selectable slider body capsules, and a **tiny 2-button Slide / Whistle popover** when dropping a file onto a slider body (D-147) |

### 14.13 Built (2026-12-01)

Build-time calls recorded while implementing Phases 1–5 (D-142 to D-147):

- **Compact `PerSet<T>` storage (`hs-core/src/slider.rs`):** per-set overrides
  (`normal`, `soft`, `drum`) are stored as `Option<Box<T>>` so `ExportSettings` and
  `Edit::SetExport` stay small without changing the JSON representation.
- **Saved-schema anti-leakage (`hs-export/src/plan.rs`):** `apply_body_anti_leakage`
  checks both active per-slider `SliderBody` overrides and stale non-skin slider body
  slots still present in `project.schema`, preventing normal sliders from matching an
  old custom-slide index after overrides are cleared and re-exported.
- **Mid-slider greenline restore & tail guard (`hs-export/src/slider.rs`):** mid-slider
  custom-index edits are recorded in `Manifest.sliders.mid_points` (`MidPointEdit`) for
  clean restore on re-export, skip greenlines within 5 ms of any timeline edge, and
  revert at the slider tail when no tail greenline already sets the expected index.
- **Preview sustained cache key (`hs-session/src/playback.rs`):** preview renders cache
  by `(content, auto_fix, sustained)` (`end_ms.is_some()`) and pass `sustained` to
  `auto_fix_with`, keeping preview and export byte-consistent for slow-attack loops
  (D-145).
- **osu!-style Objects lane (`hitsounds-rs`):** `OBJECTS_HEIGHT` is `30.0` (`theme.rs`)
  so combo numbers, projection-state rings and slider capsules read cleanly without
  crowding lanes; `Objects` builds `SliderSpan` records (`editor/model.rs`) from
  `DiffTimeline`; the 2-button Slide / Whistle drop popover uses a non-movable
  foreground `egui::Area` dismissed with `clicked_elsewhere()` while pausing timeline
  presses beneath it.

## 15. Localization (D-150 to D-153, planned)

Make hitsounds-rs comfortable for non-native English speakers while preserving the
flagship polish bar (D-55), the flat portable archive (D-84, D-85), pure core crates
(D-48), and the 144 Hz frame budget.

### 15.1 Supported locales and detection (D-150)

Initial release ships six locales:

| Tag | Native name | Script / font stack |
|---|---|---|
| `en` | English | Inter / Inter Display / IBM Plex Mono (source & fallback) |
| `ja` | 日本語 | Inter + Noto Sans CJK (JP face) |
| `zh-CN` | 简体中文 | Inter + Noto Sans CJK (SC face) |
| `ko` | 한국어 | Inter + Noto Sans CJK (KR face) |
| `ru` | Русский | Inter / Inter Display / IBM Plex Mono (Cyrillic) |
| `es` | Español | Inter / Inter Display / IBM Plex Mono (Latin) |

- **Storage (`hs-session`):** `AppSettings.language: Option<String>`
  (`#[serde(default, skip_serializing_if = "Option::is_none")]`). `None` means *Follow
  Windows* (detects the system UI language via `GetUserDefaultLocaleName` /
  `GetUserDefaultUILanguage`, mapping e.g. `ja-*` → `ja`, `zh-Hans*` / `zh-CN` /
  `zh-SG` → `zh-CN`, `ko-*` → `ko`, `ru-*` → `ru`, `es-*` → `es`, anything else →
  `en`).
- **UI:** a **Language** selector near the top of App settings (plus quick-switch entries
  in the command palette). Every option renders in its own native name (e.g. `English`,
  `日本語`, `简体中文`, `한국어`, `Русский`, `Español`) alongside *System default (<name>)*,
  so anyone who accidentally switches into an unfamiliar language can always get back.
  Switching applies live on the next frame (re-installing the CJK font face index and
  re-rendering all UI strings) with no restart.

### 15.2 Fluent catalog and 144 Hz performance (D-151)

- **Source files:** `crates/hitsounds-rs/locales/{en,ja,zh-CN,ko,ru,es}.ftl`, embedded
  into the binary with `include_str!`. No loose `locales/` directory is shipped at
  runtime, keeping portable archives flat (D-84, D-85) and preventing missing-file
  failures. New languages are contributed via PRs.
- **Runtime (`crates/hitsounds-rs/src/i18n.rs`):**
  - Uses `fluent-bundle` + `unic-langid` (MIT / Apache-2.0; verify `cargo audit`).
  - Always calls `bundle.set_use_isolating(false)` so Fluent does not wrap interpolated
    values in Unicode bidi-isolation characters (`\u{2068}` / `\u{2069}`), which render
    as tofu boxes in egui.
  - **Per-key fallback:** if a key is missing or fails to format in the active locale,
    fall back to the English bundle (and only to the raw key if missing from `en.ftl`,
    which unit tests forbid).
  - **Hot-path caching:** an `Arc<Catalog>` sits behind a global `RwLock` paired with an
    `AtomicU64` epoch. Each thread caches `(u64, Arc<Catalog>)` in a `thread_local!`.
    Plain parameterless messages are pre-formatted once into a `HashMap<String, String>`
    when the locale activates, so `i18n::t("key")` on the UI thread is one relaxed atomic
    check plus a hash lookup — zero Fluent AST evaluation per frame. Parameterized
    messages (`i18n::tf("key", &[...])`) format on demand through the cached bundle.
  - `i18n::t_en("key")` exposes the English string directly for dual-language search in
    the command palette.

### 15.3 Bundled CJK typography and layout resilience (D-152)

- **Bundled font:** `crates/hitsounds-rs/assets/NotoSansCJK-Regular.ttc` (SIL OFL 1.1,
  from `notofonts/noto-cjk` Super OTC / OTC), plus `NotoSansCJK-OFL.txt`.
  - Credit in `THIRD_PARTY_NOTICES.md` and ship `NotoSansCJK-OFL.txt` in
    `tools/package.ps1` and `installer/hitsounds-rs.iss`.
  - `FontData::from_static(BYTES)` shares the static slice with zero heap duplication and
    sets `FontData.index` to the regional face matching the active locale (JP for `ja`
    and non-CJK locales so Japanese osu! song titles render with Japanese kanji forms;
    SC for `zh-CN`; KR for `ko`).
  - Verify during Phase 1 that `ab_glyph` / `ttf-parser` in `eframe 0.33.3` parses all
    selected faces of `NotoSansCJK-Regular.ttc` cleanly (no CFF2 incompatibility), and
    confirm Inter 4.1 + IBM Plex Mono cover every Cyrillic and Spanish character needed.
- **Layout resilience:** Russian and Spanish strings run 20–40 % longer than English, and
  CJK glyphs are visually taller/wider per character.
  - Audit fixed-width containers (`MENU_WIDTH`, `FIELD_LABEL_WIDTH`, `MIN_ROW_LABEL_WIDTH`,
    `SETUP_ACTION_WIDTH`, `EXPORT_OPTIONS_WIDTH`, `RAIL_WIDTH`, toolbar collapse
    breakpoints, layer strip tabs, modal widths) so nothing clips or collides at
    `MIN_WIDTH` (940 × 560, D-63) across all six locales.
  - Keep `keycaps` (`Ctrl+Shift+Z`, `F8`, etc.) and numeric/timecode readouts in
    `IBM Plex Mono`.

### 15.4 Scope, osu! terminology and Command Palette (D-153)

- **Full UI scope:** cover every user-visible string in `crates/hitsounds-rs/src/`:
  - Title bar menus (`File`, `Edit`, `View`, `Tools`, `Help`), hint bar, status bar
  - Toolbar, layer strip, channel rack, step-pad/waveform/volume/objects lanes, piano
    roll, context menus
  - Docked panels: Browser, Channel settings, Difficulty review (including issue labels,
    override labels, Selected slider body), Hitsound import, MIDI import, Mixer
  - Home screen (hero, Get set up checklist, recent projects), Export view (options,
    preview review, diff header, backups, complete screen), Mapset picker, App settings,
    Project settings, Gestures & shortcuts, Warnings, Confirm dialogs, About, toasts,
    drum separation card, update status, crash/startup dialogs
  - Keep Easter-egg humour (D-56) intact or naturally adapted; working UI copy stays
    plain and concise.
- **osu! terminology policy:** keep canonical osu!stable technical terms clear and
  unambiguous across locales — `hitnormal`, `hitwhistle`, `hitfinish`, `hitclap`,
  `sliderslide`, `slidertick`, `sliderwhistle`, `.osu`, `SoundFont`, `MIDI`, and sample
  set names (`Normal` / `Soft` / `Drum`) where keeping the osu! term prevents confusion
  with game filenames and Mapping Tools docs. Establish a short glossary per language
  before translating so terms stay consistent across all ~20 UI files.
- **Dual-language Command Palette (`palette.rs`):** `Command` stores both `label`
  (active locale) and `english` (English label when different). Fuzzy/substring filtering
  matches against either string, so searching `"export"`, `"settings"`, `"group"` or
  `"piano"` works in every language.
- **Core crate boundary (D-48):** `osu-format`, `hs-core`, `hs-audio`, `hs-export`,
  `hs-separate` and `hs-session` remain GUI- and locale-free. For structured warnings,
  issues, export verification errors and session statuses displayed in the UI, map their
  enum variants to Fluent keys in `hitsounds-rs` (introducing structured error/status
  variants only where free-form strings currently block clean translation).

### 15.5 Code layout

| Crate / path | Changes |
|---|---|
| `hs-session` | `AppSettings.language: Option<String>`, `Settings::set_language`, round-trip test |
| `hitsounds-rs/assets/` | `NotoSansCJK-Regular.ttc`, `NotoSansCJK-OFL.txt` |
| `hitsounds-rs/locales/` | `en.ftl`, `ja.ftl`, `zh-CN.ftl`, `ko.ftl`, `ru.ftl`, `es.ftl` |
| `hitsounds-rs/src/i18n.rs` | Locale enum, Windows detection, Fluent loading, epoch/thread-local plain cache, `t()` / `tf()` / `t_en()`, integrity & glyph-coverage tests |
| `hitsounds-rs/src/theme.rs` | Install `NotoSansCJK-Regular.ttc` fallback with locale-appropriate TTC face index; `set_locale_fonts(ctx, locale)` on language switch |
| `hitsounds-rs/src/worker.rs`, `app.rs` | `Job::Language(Option<String>)`, live language & font switching |
| `hitsounds-rs/src/*.rs`, `editor/*.rs` | Replace hardcoded UI strings with `i18n::t` / `i18n::tf`; dual-language search in `palette.rs`; native-name Language picker in `views.rs` |
| `THIRD_PARTY_NOTICES.md`, `tools/package.ps1`, `installer/hitsounds-rs.iss` | Credit and ship `NotoSansCJK-OFL.txt` |

### 15.6 Tests and verification

- **Locale integrity tests (`i18n.rs`):**
  - Every `.ftl` parses with zero errors.
  - Exact key parity between `en.ftl` and every other locale (no missing keys, no stale
    extra keys).
  - Every message with parameters formats cleanly with dummy arguments (no missing
    variable references or Fluent runtime errors).
  - **Glyph coverage test:** parse the bundled font bytes with `ttf-parser` and assert
    that every non-whitespace character used in every `.ftl` file is covered by either
    `Inter` or the locale's `NotoSansCJK-Regular.ttc` face (zero tofu `□` guaranteed).
- **Unit & kittest:**
  - `AppSettings.language` serialization/round-trip in `hs-session`.
  - Windows locale-tag mapping tests (`ja-JP`, `zh-Hans-CN`, `zh-SG`, `zh-Hant-TW`,
    `ko-KR`, `ru-RU`, `es-MX`, `es-ES`, `fr-FR` → `en`).
  - Command palette dual-language search test (English query matches localized command
    when locale is `ja` / `ru`).
  - Existing `editor::tests` keep passing (tests initialize in `en` by default, plus
    targeted kittest renders in non-English locales).
- **Performance & on-screen QA:**
  - Re-run ignored 144 Hz frame-budget tests (`fit_to_song_frame_budget`,
    `piano_roll_frame_budget`) to confirm zero regression.
  - Capture screenshots with the QA hooks across all six locales at both default size
    (1440 × 860) and `MIN_WIDTH` (940 × 560) covering home, editor, piano roll, App
    settings, Project settings, Difficulty review and Export view to catch truncation,
    wrapping or clipping.

### 15.7 Build order

1. **Phase 1, foundation & fonts:** add `fluent-bundle` + `unic-langid`, bundle
   `NotoSansCJK-Regular.ttc` + `NotoSansCJK-OFL.txt` (verify `ab_glyph` TTC parsing and
   Inter Cyrillic coverage), add `AppSettings.language` (`hs-session`), build `i18n.rs`
   (Windows detection, epoch-cached Fluent catalog, `t`/`tf`/`t_en`), wire locale-aware
   font loading in `theme.rs`, add Language selector in App settings, and add `.ftl`
   integrity + glyph-coverage test scaffolding.
2. **Phase 2, shell, settings & dialogs (`en.ftl` extraction):** extract all strings in
   `views.rs` (menus, title/status bar, home/setup, App/Project settings, help, about,
   toasts, separation card), `palette.rs` (with dual-language search), `mapsets.rs`,
   `keys.rs`, `update.rs`, `crash.rs`, `main.rs`, and `export_view.rs`.
3. **Phase 3, editor workspace (`en.ftl` extraction):** extract all strings in
   `editor/{mod,rail,canvas,paint,inspector,library,mixer,piano_roll,midi,hs_import,presets,model}.rs`,
   `widgets.rs`, `app.rs`, and `worker.rs` (mapping structured session/core/export
   statuses and warnings cleanly at the UI boundary).
4. **Phase 4, translations (`ja`, `zh-CN`, `ko`, `ru`, `es`):** define a per-language
   osu! hitsounding glossary, translate all five `.ftl` files completely with proper
   plural rules and natural idiomatic phrasing, and verify 100 % key/variable parity and
   glyph coverage via tests.
5. **Phase 5, layout audit, packaging & docs:** run QA captures across all six locales at
   1440 × 860 and 940 × 560, fix any clipped labels or cramped columns, re-check the
   144 Hz frame-budget tests, update `THIRD_PARTY_NOTICES.md`, `tools/package.ps1`,
   `installer/hitsounds-rs.iss`, `decisions.md`, `roadmap.md` and `wiki/`.

### 15.8 Settled in planning (don't ask again)

| Question | Answer |
|---|---|
| Initial languages alongside English | **Japanese (`ja`), Simplified Chinese (`zh-CN`), Korean (`ko`), Russian (`ru`), Spanish (`es`)** (D-150) |
| Translation format & loading | **Fluent (`.ftl`) embedded in the binary only** — no external `locales/` folder; new languages via PRs (D-151) |
| Non-Latin / CJK font strategy | **Bundle an open-source CJK font** (`NotoSansCJK-Regular.ttc`, SIL OFL 1.1) inside the binary for identical rendering across all machines (D-152) |
| Scope, osu! terms & command palette | **Full UI translation**, keeping osu! technical terms (`hitnormal`, `hitwhistle`, `hitfinish`, `hitclap`, `sliderslide`, `slidertick`, `sliderwhistle`, `.osu`, etc.) clear; **Ctrl+K searches both the active language and English** (D-153) |
