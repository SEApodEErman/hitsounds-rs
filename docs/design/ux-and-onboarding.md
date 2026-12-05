# Design: UX & Onboarding Pass (§16)

Index: [design.md](../design.md) · Decisions: [decisions/ux-and-onboarding.md](../decisions/ux-and-onboarding.md) · Checklist: [roadmap/ux-and-onboarding.md](../roadmap/ux-and-onboarding.md)

Status: **built** (D-154 to D-161).

## 16.1 Goals and guardrails

Make hitsounds-rs welcoming for mappers trying hitsounding for the first time and reduce
friction finding existing capabilities, **without changing the FL Studio + osu! editor
mental model** that experienced hitsounders already rely on:

- Every onboarding aid disappears or stays quiet once a project has channels or setup is complete.
- No mandatory tours, popups, or hidden mode switches.
- Keep `osu-format`, `hs-core`, and `hs-session` GUI-free (D-48).

## 16.2 Base layer Reference Objects lane (D-154)

While on `Base`, the timeline can show a read-only **Objects** guide strip above the
channel lanes, using `ProjectView::guides` (already computed for the piano roll, D-97):

- **Rail header cell**: shows `"Guide"` (or `"Objects"` in muted text) plus a compact
  difficulty picker (`<diff label>` / `Off`). Defaults to the difficulty with the most
  objects (matching `piano_roll.rs`'s default) and remembers the user's choice per session.
- **Visual separation from difficulty mode**: uses neutral muted chrome/ticks (`t::MUTED`
  / `t::DIM`) instead of orchid/purple (`t::DIFFICULTY`), so editing `Base` still looks
  unmistakably distinct from editing a difficulty layer.
- **Interaction**: clicking a tick seeks the playhead there; hovering shows the timestamp
  and whether `Base` has hits near it. No right-click diff overrides.

## 16.3 Starter drum kit & interactive empty timeline (D-155)

- **`hs_core::channel::starter_drum_kit()`** defines 4 starter channels:
  1. `Kick` — `Drum / Normal`
  2. `Snare` — `Normal / Clap`
  3. `Hat` — `Soft / Whistle`
  4. `Finish` — `Soft / Finish`
- **`Job::AddStarterKit`** creates all 4 channels in one `Edit::Batch` undo step with
  distinct palette colours (`theme::CHANNEL_COLORS`) and `SampleSource::SkinDefault`,
  selecting the first created channel.
- **Empty timeline**: when `view.project.channels.is_empty()`, replace the static painted
  notice with an interactive card centred over the empty lanes offering:
  - *Add starter drum kit* (primary)
  - *Add blank channel*
  - *Import hitsounds…*
  - *Import MIDI…*
  plus a one-line note that starter channels use skin samples until custom samples are
  dropped onto them.
- **Menus**: add *Starter drum kit (4 channels)* to the `Add channel ▾` split menu and the
  `Edit` menu.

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
  occupied by one or more *other* channels, paint up to 3 small coloured dots (2.5 pt radius)
  along the bottom-right corner of the cell in each channel's colour. The cell's hover/hint
  text lists `slot_file` plus `"Also used by: Kick, Snare"` (in priority order).
- **Narrow rail (`rect.width() < 280.0`)**: keep a compact 38 pt slot pill (`D·N`, `N·C`,
  `S·W`, `S·F`) at the right edge of the row that opens the same `slot_popup` on click.

## 16.6 Direct cross-links (D-158)

- **Rail `Stem` button**: always clickable when `ready`. When `view.stem_ready` is true,
  clicking switches to `Monitor::Stems` as before. When false, clicking opens a compact
  popup anchored to the button offering *Separate from song* (or *Set up drums model…*
  opening `Dialog::Settings` if model isn't ready) and *Import drum stem…*.
- **Difficulty review summary counts**: each stat row in *How the base layer lands here*
  whose kind maps to an `IssueKind` (*Empty*, *Fallback*, *Orphaned*, *Custom ticks*) is
  clickable. Clicking it sets `self.filter = Some(kind)` (or clears it back to `None` if
  already active) and highlights the active stat row.
- **Export view read-only rows**: *Lone additions* and *Slider sounds* show a compact
  `Configure…` button that emits `Intent::Show(Dialog::Project)`. When `Project settings`
  edits `addition_only_normal` or `slider_samples` while Export is open, `app.rs` syncs
  those two fields into `ExportPage` and invalidates the preview so it rebuilds automatically.

## 16.7 Timeline orientation: clickable timecode & ruler cues (D-159)

- **`osu-format`**: `OsuDocument::bookmarks(&self) -> Vec<i32>` reads `[Editor] Bookmarks:`
  (comma-separated integers, ignoring blanks/whitespace). Untouched documents remain
  byte-for-byte identical.
- **`hs-session`**:
  - `Difficulty` stores `bookmarks: Vec<Ms>` (sorted, deduplicated) and
    `kiai_ranges: Vec<(Ms, Ms)>` (derived from sorted `TimingPoint`s where `kiai()` transitions
    on/off, closing an open range at song end or last timing/object time + padding).
  - `Session` exposes `bookmarks()` and `kiai_ranges()` for the active difficulty (or
    `mapset.reference()` on `Base`), carried into `ProjectView` as `Arc<Vec<Ms>>` and
    `Arc<Vec<(Ms, Ms)>>`.
- **Ruler visuals**:
  - Subtle warm-gold Kiai band (`t::WARNING` at low alpha) along the bottom 2.5 pt of `g.ruler`.
  - osu!-blue bookmark ticks (`Color32::from_rgb(0x6B, 0xA8, 0xFF)`) along the top of
    `g.ruler` with hover tooltip showing timestamp.
  - Compact muted BPM labels (e.g. `174 BPM`) next to redline ticks when there is horizontal
    room (`>= 60 pt` from previous BPM label).
- **Bookmark navigation**: `Action::PreviousBookmark` (`[`) and `Action::NextBookmark` (`]`),
  wired to `Act::PreviousBookmark` / `Act::NextBookmark`, in `Tools` menu, palette, and `Help`.
- **Clickable timecode**: clicking the toolbar `01:23.456 034:2` frame toggles an inline
  `TextEdit` focused immediately. Supports:
  - `mm:ss.mmm` or `mm:ss:mmm` or `mm:ss`
  - osu! editor copied timestamp strings such as `00:11:272 (1,2) -` (extracts leading timecode)
  - `bar:beat` (e.g. `34:2` or `b34:2` when clearly not `mm:ss` — specifically: if `mm:ss.mmm`
    or `mm:ss:mmm` or has 3+ digits/dot after colon or osu! suffix, parse as time; if user
    types `bar:beat` like `b12:1` or `12:1`? Better: unambiguous parser! `01:23.456`,
    `01:23:456` → time; `12345` or `12345ms` → ms; `b34:2` or `34.2`? Even simpler:
    `mm:ss.mmm` / `mm:ss:mmm` (2+ digits seconds, optional fractional), `12345` (ms), and
    `bar:beat` via `bar:beat` when preceded by `b` or `bar ` (e.g. `b34:2`) — AND show a
    concise hint `"01:23.456, 00:11:272 (1,2) -, ms, or b34:2"`).
  Pressing Enter seeks and centres the viewport; Esc cancels.

## 16.8 Export view polish & `Base hitsounds only` (D-160)

- Reword `"Also write a base hitsound difficulty"` → **`"Base hitsounds only"`**, with a
  subtle divider separating it from the two `Where to write` radio options, and updated
  help copy explaining it writes a circle-based base hitsound difficulty (into the mapset
  or export folder) for Mapping Tools' Hitsound Copier. Update [First-Project.md](../../wiki/First-Project.md)
  and [workspace.md](workspace.md) to match.
- Keep *Where to write*, *What to export*, and *Backups* always open. Move *Sample files*,
  *Sample indices*, *Mixing*, and *Checks and cleanup* inside a collapsible **Advanced options**
  section (default collapsed). When collapsed, show a muted 1-line summary of any settings
  that differ from defaults (e.g. `"OGG · index 2 · 20 ms"` or `"Defaults"`).
- On **Export complete**, add an **Open output folder** button (`Intent::OpenFolder(report.out_dir.clone())`
  → `crash::open_folder_in_explorer`) and a muted reminder: *"If osu!stable is open, press F5
  at song select to reload the mapset."*

## 16.9 Streamlined Settings, Home setup & `F1` How it works (D-161)

- **App settings tabs**: replace the single long scroll with a 4-tab segmented bar inside
  the modal (`Setup & Libraries`, `Editor & Audio`, `Shortcuts`, `Updates`). The `Shortcuts`
  tab adds a live search box filtering actions by label, group, or key text.
- **Skin folder picker default dir**: `hs_session::songs::detect_skins_dir()` returns
  `<osu_install>/Skins` if it exists; `Job::ChooseSkin` uses `.set_directory(...)` when present.
- **Home screen setup**: separate `Get set up` into **Required** (*Skin samples*, *osu! Songs
  folder*) and **Optional extras** (*Sample library*, *Drum separation*, *Keysounds*), without
  numbering optional extras as mandatory steps. Once both required items are ready (or skin is
  ready and recent projects exist), collapse setup by default behind a compact *"Setup · Ready"*
  header that expands on click, letting *Recent projects* take focus.
- **`F1` Help modal**: two tabs — **Shortcuts & gestures** (default) and **How it works**
  (4 short concept cards: *Base vs. Difficulty layers*, *3×4 osu! slots & priority*, *Three
  volume controls*, *Safe export & backups*, plus a link to the GitHub Wiki).

## 16.10 Settled / Deferred in planning

| Topic | Decision |
|---|---|
| Skin defaults in Browser & slot-matrix skin auditioning | **Excluded** — players' skins often use high-impact hitsounds that don't match osu!'s default sample sets and would mislead newcomers |
| Quick Listening Volume popover on the toolbar | **Deferred** — redundant with Mixer (`F9`) for now; may revisit later |
| Visible Command Palette trigger & synonym search | **Deferred** — may revisit later |
| `Also write a base hitsound difficulty` wording | **Reword to `Base hitsounds only`** (D-160) |
