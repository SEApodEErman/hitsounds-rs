# Design: UX & Onboarding Pass (§16)

Index: [design.md](../design.md) · Decisions: [decisions/ux-and-onboarding.md](../decisions/ux-and-onboarding.md) · Checklist: [roadmap/ux-and-onboarding.md](../roadmap/ux-and-onboarding.md)

Status: **built** (D-154 to D-162).

## 16.1 Goals and guardrails

Make hitsounds-rs welcoming for mappers trying hitsounding for the first time and reduce
friction finding existing capabilities, **without changing the FL Studio + osu! editor
mental model** that experienced hitsounders already rely on:

- Every onboarding aid disappears or stays quiet once a project has channels or setup is complete.
- No mandatory tours, popups, or hidden mode switches.
- Keep `osu-format`, `hs-core`, and `hs-session` GUI-free (D-48).

## 16.2 Base layer Reference Objects lane (D-154, D-162)

While on `Base`, the timeline can show a read-only **Objects** guide strip above the
channel lanes. It draws the reference difficulty's objects the way a difficulty's
Objects lane does (D-147): circles with combo numbers, slider bodies from head to tail,
repeats, slider ticks and spinner ends (D-162), from `ProjectView::guide_objects` (every
difficulty's `DiffTimeline`, built once per mapset alongside `guides` and `guide_cues`):

- **Rail header cell**: shows `"Guide"` (or `"Objects"` in muted text) plus a compact
  difficulty picker (`<diff label>` / `Off`). Defaults to the difficulty with the most
  objects (matching `piano_roll.rs`'s default) and remembers the user's choice per session.
- **Visual separation from difficulty mode**: node rings are neutral grey (`t::DIM`, or
  a brighter `t::TEXT` tint where `Base` has a hit within 5 ms) and slider bodies use the
  plain `t::RAISED` fill, never orchid/purple (`t::DIFFICULTY`) or projection colours,
  so editing `Base` still looks unmistakably distinct from editing a difficulty layer.
- **Interaction**: clicking an object seeks the playhead there; hovering highlights it and
  names it with its timestamp and difficulty (*Slider end from Hard*). Strictly
  read-only: no selection, box select, right-click sounds, overrides or sample drops on
  slider bodies, so no slider slide/whistle sound can be made universal from `Base`.

## 16.3 Starter drum kit & interactive empty timeline (D-155)

- **`hs_core::Template::starter_drum_kit()`**, a built-in hitsound template
  ([templates.md](templates.md), D-216), defines 4 starter channels:
  1. `Kick` — `Drum / Normal`
  2. `Snare` — `Normal / Clap`
  3. `Hat` — `Soft / Whistle`
  4. `Finish` — `Soft / Finish`
- **`Job::ApplyTemplate`** creates all 4 channels in one `Edit::Batch` undo step with
  distinct palette colours (`theme::CHANNEL_COLORS`) and `SampleSource::SkinDefault`,
  selecting the first created channel.
- **Empty timeline**: when `view.project.channels.is_empty()`, replace the static painted
  notice with an interactive card centred over the empty lanes offering:
  - *Add starter drum kit* (primary)
  - *Use template ▾*, once the user has saved templates (D-216)
  - *Add blank channel*
  - *Import hitsounds…*
  - *Import MIDI…*
  plus a one-line note that starter channels use skin samples until custom samples are
  dropped onto them.
- **Menus**: *Starter drum kit* is the first entry of *From template* in the
  `Add channel ▾` split menu and the `Edit` menu (D-216).

## 16.4 Smart initial osu! slot inference (D-156)

Pure helper `hs_core::channel::infer_slot(path: &Path) -> (SampleSet, Hitsound)`:

- Tokenises the file stem and immediate parent folder name (ASCII lowercase, split on
  non-alphanumeric boundaries and camelCase/digit transitions where appropriate).
- Priority order (checked on stem tokens first, then parent folder tokens):
  1. `kick`, `bd`, `bassdrum`, `subkick` → `(SampleSet::Drum, Hitsound::Normal)`
  2. `snare`, `sd`, `clap`, `rim`, `rimshot`, `sidestick`, `snap` → `(SampleSet::Normal, Hitsound::Clap)`
  3. `hat`, `hihat`, `hh`, `oh`, `ch`, `ride`, `shaker`, `tamb`, `tambourine`, `bell`, `triangle`, `cowbell`, `tick`, `woodblock` → `(SampleSet::Soft, Hitsound::Whistle)`
  4. `crash`, `cymbal`, `cym`, `finish`, `fin`, `splash`, `china`, `rev`, `reverse`, `gong`, `swell` → `(SampleSet::Soft, Hitsound::Finish)`
  5. Fallback → `(SampleSet::Normal, Hitsound::Normal)`
- Used only when creating a **new** sample channel (`Job::UseSample { channel: None, .. }`
  and `Job::NewChannels`). Never alters the slot of an existing channel when swapping its sample.

## 16.5 Occupied slot indicators & narrow-rail slot pill (D-157)

- **`slot_matrix`** accepts `&[Channel]` alongside the active `Channel`. For every cell
  occupied by one or more *other* channels, paint up to 3 small coloured dots (2.2 pt radius)
  along the bottom-right corner of the cell in each channel's colour. The cell's hover/hint
  text lists `slot_file` plus `"Also used by: Kick, Snare"` (in priority order).
- **Narrow rail (`rect.width() < 280.0`)**: keep a compact 36 pt slot pill (`D·N`, `N·C`,
  `S·W`, `S·F`) at the right edge of the row that opens the same `slot_popup` on click.

## 16.6 Direct cross-links (D-158)

- **Rail `Stem` button**: always clickable when `ready`. When `view.stem_ready` is true,
  clicking switches to `Monitor::Stems` as before. When false, clicking opens a compact
  popup anchored to the button, headed *Drum stem*, offering *Separate drums from song*
  (or *Set up drums model…*, which opens App settings on *Setup & Libraries* and says so
  in its hint, if the model isn't ready) and *Import drum stem…*. While a separation runs the
  popup says *Separating drums…* with a *Cancel* button and disables the import, and
  `Job::ImportStem` is refused with a toast until it ends. Without ONNX Runtime the
  separate button is disabled and the popup says why, as Project settings does.
- **Difficulty review summary counts**: each stat row in *How the base layer lands here*
  whose kind maps to an `IssueKind` (*Empty*, *Fallback*, *Orphaned*, *Custom ticks*) is
  clickable. Clicking it sets `self.filter = Some(kind)` (or clears it back to `None` if
  already active) and highlights the active stat row. A row with a count of zero that
  isn't the active filter is inert, and its hint says *No issues of this kind*.
- **Export view read-only rows**: *Lone additions* and *Slider sounds* show their current
  value beside a compact `Configure…` button that emits `Intent::Show(Dialog::Project)`. When `Project settings`
  edits `addition_only_normal` or `slider_samples` while Export is open, `app.rs` syncs
  those two fields into `ExportPage` and invalidates the preview so it rebuilds automatically.

## 16.7 Timeline orientation: clickable timecode & ruler cues (D-159)

- **`osu-format`**: `OsuDocument::bookmarks(&self) -> Vec<i32>` reads `[Editor] Bookmarks:`
  (comma-separated integers, ignoring blanks/whitespace). Untouched documents remain
  byte-for-byte identical.
- **`hs-session`**:
  - `Difficulty` stores `bookmarks: Arc<Vec<Ms>>` (sorted, deduplicated) and
    `kiai_ranges: Arc<Vec<(Ms, Ms)>>` (derived from sorted `TimingPoint`s where `kiai()`
    transitions on/off; a range still open at the last point ends at `i32::MAX` and the UI
    clamps it to the song length). They are `Arc`s so a snapshot clones a pointer.
  - `Session` exposes `bookmarks()` and `kiai_ranges()` for the active difficulty (or
    `mapset.reference()` on `Base`; an active difficulty missing from the mapset has none),
    carried into `ProjectView`. `ProjectView::guide_cues` maps every difficulty to the same
    pair, built and cached alongside `guides`. On `Base` the ruler's Kiai strip, bookmark
    ticks and `[` / `]` follow the difficulty the Guide strip shows (§16.2), and fall back
    to the reference difficulty's with the Guide off.
- **Ruler visuals**:
  - Kiai time tints the ruler's whole height warm gold (`t::WARNING` at 13 %), with a
    firmer 2 pt line (60 %) along its foot. It is painted first, under the ticks, bar
    numbers and BPM labels, so they stay readable on it. (A 2.5 pt underline alone was
    too faint to notice at timeline scale.)
  - osu!-blue bookmark ticks (`t::BOOKMARK`) along the top of `g.ruler`, with a hover
    hint and a pointer cursor.
  - Compact muted BPM labels (e.g. `174 BPM`) on the bar-number line, right after the bar
    number of the bar a red line starts, so the two never overlap. A label shows only when
    it fits before the next bar's tick, and only where the tempo changes: a red line with
    the same tempo as the one before (within 0.01 BPM) adds none.
- **Bookmark navigation**: `Shortcut::PreviousBookmark` (`[`) and `Shortcut::NextBookmark` (`]`),
  wired to `EditorAction::PreviousBookmark` / `EditorAction::NextBookmark`, in `Tools` menu, palette, and `Help`.
- **Clickable timecode**: clicking the toolbar `01:23.456 034:2` frame swaps it for an
  inline `TextEdit` of the same width, focused at once, so the toolbar doesn't shift.
  The click, its pointer cursor and its hint apply only while the editor is `ready`.
  `ruler::parse_jump_target` accepts, ignoring case and surrounding space:
  - `mm:ss`, `mm:ss.f` and `mm:ss.fff`, and osu!'s own `mm:ss:mmm`;
  - an osu! editor timestamp pasted with its selection, such as `00:11:272 (1,2) -`: only
    the first word counts;
  - milliseconds: `11272`, `11272.5` or `11272ms`;
  - a bar and beat on the red lines' grid, always with a `b` or `bar` prefix so it can't
    be mistaken for a time: `b34:2`, `bar 34:2` or `b34` (beat 1).

  The empty box's hint reads `01:23.456 or b34:2`. Enter seeks and centres the viewport,
  Escape or leaving the box cancels, and an unreadable entry keeps the box open with a
  toast.

## 16.8 Export view polish & `Base hitsounds only` (D-160)

- Reword `"Also write a base hitsound difficulty"` → **`"Base hitsounds only"`**, with a
  subtle divider separating it from the two `Where to write` radio options, and updated
  help copy explaining it writes a standalone circle-based base hitsound difficulty (into
  the mapset or export folder) for Mapping Tools' Hitsound Copier, and that unticking every
  difficulty writes it alone. Update [First-Project.md](../../wiki/First-Project.md)
  and [workspace.md](workspace.md) to match.
- Keep *Where to write*, *What to export*, and *Backups* always open. Move *Sample files*,
  *Sample indices*, *Mixing*, and *Checks and cleanup* inside a collapsible **Advanced options**
  section (default collapsed). When collapsed, show a muted 1-line summary of any settings
  that differ from defaults (e.g. `"OGG · index 2 · 20 ms"` or `"Defaults"`).
- On **Export complete**, add an **Open output folder** button (`Intent::OpenFolder(report.out_dir.clone())`
  → `crash::open_folder_in_explorer`, which quotes the path like `reveal_in_explorer` and
  reports a folder that no longer exists) and, after a *Direct* write only, a muted
  reminder: *"If osu!stable is open, press F5 at song select to reload the mapset."*

## 16.9 Streamlined Settings, Home setup & `F1` How it works (D-161)

- **App settings tabs**: replace the single long scroll with a 4-tab segmented bar inside
  the modal (`Setup & Libraries`, `Editor & Audio`, `Shortcuts`, `Updates`), pinned above
  the page's scroll area so it stays in view. The `Shortcuts` tab adds a live search box
  filtering actions by label, group, or key text. A modal always opens on its first tab
  (`Setup & Libraries`; `F1` Help opens on *Shortcuts & gestures*), except that the two
  *drums model* links open App settings on `Setup & Libraries` explicitly
  (`Intent::ShowSettings`).
- **Skin folder picker default dir**: `hs_session::songs::detect_skins_dir()` returns
  `<osu_install>/Skins` if it exists; `Job::ChooseSkin` uses `.set_directory(...)` when present.
- **Home screen setup**: separate `Get set up` into **Required** (*Skin samples*, *osu! Songs
  folder*) and **Optional extras** (*Sample library*, *Drum separation*, *Keysounds*), without
  numbering optional extras as mandatory steps. Once both required items are ready, collapse
  setup by default behind a compact *"Setup · Ready"* header that expands on click, letting
  *Recent projects* take focus. It never says *Ready* while a Required row is unchecked.
- **`F1` Help modal**: two tabs — **Shortcuts & gestures** (default) and **How it works**
  (4 short concept cards: *Base vs. Difficulty layers*, *3×4 osu! slots & priority*, *Three
  volume controls*, *Safe export & backups*, plus a link to the GitHub Wiki, opened with
  `Intent::OpenWiki` and shown only when the build knows its repository, `update::wiki_url`).
  Keys in the text come from the keymap (D-92). The shortcut sheet notes that the bookmark
  keys can be rebound in App settings, for keyboards where `[` and `]` need AltGr.

## 16.10 Settled / Deferred in planning

| Topic | Decision |
|---|---|
| Skin defaults in Browser & slot-matrix skin auditioning | **Excluded** — players' skins often use high-impact hitsounds that don't match osu!'s default sample sets and would mislead newcomers |
| Quick Listening Volume popover on the toolbar | **Deferred** — redundant with Mixer (`F9`) for now; may revisit later |
| Visible Command Palette trigger & synonym search | **Deferred** — may revisit later |
| `Also write a base hitsound difficulty` wording | **Reword to `Base hitsounds only`** (D-160) |
