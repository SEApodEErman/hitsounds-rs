# Design: Hitsound templates (§28)

Index: [design.md](../design.md) · Decisions: [decisions/templates.md](../decisions/templates.md) · Checklist: [roadmap/templates.md](../roadmap/templates.md)

Status: **Built** (D-216).

## 28.1 Why

Mappers build a favourite channel layout—groups such as *Soft*, *Normal* and *Drum*,
channels with their osu! slots, colours, volumes, *On shared hits* rules, sample shaping
and samples—or import one from a hitsounded difficulty (D-135 to D-141), and want to
reuse it on another mapset without rebuilding every row by hand. Some want the exact
samples; others want the layout alone so they can drop fresh samples onto each row.

Before D-216, the only reusable setup in the app was the hardcoded four-channel *Starter
drum kit* (D-155). Templates generalise that mechanism into one pure model and apply path
shared by built-in and user-saved setups, leaving `Project` format 5 untouched.

## 28.2 Data model (`hs-core/src/template.rs`)

A template stores only a project's reusable sample-channel rack and optional project-level
sound defaults—never base events, notes, patterns/clips, difficulty overrides, volume
envelopes (`level` points are song times, D-179), monitoring state (D-14a), row heights
(D-176), folded flags (D-177), or mapset paths.

```text
Template
  format_version: u32                  # currently 1; newer versions are refused (TooNew)
  name: String                         # display name
  groups: Vec<String>                  # group names, top to bottom (non-empty only)
  channels: Vec<TemplateChannel>       # priority order (0 = highest, D-09)
    props: ChannelProps                # exact existing Edit::AddChannel props (no drift)
    group: Option<usize>               # index into `groups`
  default_hitnormal: Option<DefaultHitnormal>  # only when non-default (whole-rack save)
  fallback: TemplateFallback           # None | DefaultHitnormal | Channel(usize)
  slider_samples: Option<SliderDefaults>       # only when non-default (whole-rack save)
```

- **Reusing `ChannelProps`**: embedding `ChannelProps` directly guarantees every future
  channel property automatically carries into templates. On load, `Template::from_value`
  and `check_names()` refuse `ChannelKind::Instrument`, `instrument.is_some()`,
  `SampleSet::Auto`, non-inside relative paths (`!paths::is_inside`), and invalid group or
  fallback indexes.
- **Built-in *Starter drum kit* (`Template::starter_drum_kit`)**: the exact D-155 four
  channels (`Kick` Drum/Normal, `Snare` Normal/Clap, `Hat` Soft/Whistle, `Finish`
  Soft/Finish) with `SampleSource::SkinDefault` and empty `props.color` (meaning *pick
  unused palette colours first* when compiled to edits, preserving D-155). Its display
  title is localized in the UI while its channel names stay English (localization.md §15.9).
- **Instrument channels & empty groups**: instrument channels (`ChannelKind::Instrument`)
  are skipped on save because kits and SoundFonts rely on machine-specific paths and large
  multi-key folders. Any group whose members were all instruments is dropped both at save
  and on load so `Edit::AddGroup` never sees an empty group. If instruments were skipped
  (including keysounds folded by D-192), the save toast names how many were left out.
- **No project format bump**: `Template::to_edits` compiles any template into one existing
  `Edit::Batch` of `AddChannel`, `AddGroup`, and (when applicable) `SetFallback` /
  `SetExport`. Undo/redo, crash recovery (D-131), dirty tracking and preview work without
  touching `Project::FORMAT_VERSION` (5) or `apply_edit.rs`.

## 28.3 Storage, safety and sharing (`hs-session/src/template_folder.rs`)

Saved templates live under `<local_folder>/templates/` (respecting `HITSOUNDS_RS_CONFIG_DIR`
for tests and QA, keeping audio copies out of roaming profiles and `~/.config`):

```text
<local_folder>/templates/
└── <slug>/
    ├── template.json
    └── samples/          # optional; deduplicated audio copies used by channels/defaults
        └── soft-hitclap.wav
```

- **Folder identity**: each template is identified by its folder path (direct child of
  `templates/`), never solely by display name. Names compare via `hs_core::paths::name_key`
  when generating unique default names (`Song`, `Song (2)`).
- **Renaming moves the folder**: `template_folder::rename` writes the new name to
  `template.json` first, then renames the folder to the slug a new template of that name
  would get, numbered when another folder has it. When only the case differs, the folder
  goes by a free numbered name in between, since Windows and macOS take both names for one
  folder. If the system won't move it (File Explorer or a player has a file open), the
  folder keeps its old name and the rename still counts. `Outcome::TemplateRenamed` carries
  both paths, so the row stays selected, open and in view.
- **Safe filenames (D-126, D-165, D-211)**: both the folder slug and every sample
  filename copied into `samples/` are sanitized with `hs_core::paths::plain_name` and
  deduplicated by byte content through the shared numbered copy helper (`copy_unique.rs`).
- **Symlinks & untrusted paths (D-127, D-196)**: saving checks `SampleLibrary::allows` on
  every source file before copying; listing and loading refuse symlinked template folders
  and symlinked entries inside them (`symlink_metadata`).
- **Atomic updates & all-or-nothing copies (D-212)**: saving or updating writes all new
  samples into `samples/` first (failing cleanly without touching `template.json` if any
  copy fails), writes `template.json` atomically via `NamedTempFile::persist`, and then
  removes sample files in `samples/` no longer referenced by the new `template.json`.
- **Damaged folders (D-130)**: an unreadable, unsafe, or `TooNew` folder under `templates/`
  is skipped safely when listing and never breaks startup or other templates.
- **Delete safety**: deleting a template confirms the target is a direct child of the app's
  `templates/` folder (like `DiscardRecovery`), never following a link.
- **Sharing**: folders can be zipped and shared directly, just like `.hsproj`. The
  Templates header provides **Open templates folder** and **Rescan**.

## 28.4 Applying a template (`hs-session/src/session/apply_template.rs`)

- **Always append, one undo step**: template channels always append below existing project
  channels (matching D-140 (6)). *Replace* is intentionally excluded from v1 because
  `RemoveChannel` leaves empty clips/patterns, inert difficulty overrides and broken MIDI
  links behind; `Ctrl+Z` undoes an unwanted apply in one step. Note that under existing
  channels, a template channel set to *On shared hits: Drop* (D-178) may be silenced by
  higher existing channels.
- **Pending import guard**: saving is disabled and refused while a MIDI or hitsound import
  is pending (`session.import.is_some() || session.hs_import.is_some()`), and saving
  always reads `session.project` (never `Session::shown()`).
- **Sample copying (`import_audio_whole`)**: when `include_samples` is true, every file
  referenced by channels or applied project defaults is copied into `<project>/samples/`
  with `import_audio_whole` (validating decode, deduplicating identical files, and
  preserving intentional silence kept via D-189 without re-trimming). Copying is
  all-or-nothing (D-212): if any file is missing or unreadable, nothing is edited and the
  error names the file.
- **Add without samples**: when `include_samples` is false, every channel is added with
  `SampleSource::SkinDefault` and `SampleFx::default()` (never keeping gain/speed on skin
  defaults, D-203), and `default_hitnormal` / `slider_samples` are not applied. A
  channel-based fallback (`TemplateFallback::Channel`) still carries over when the target
  project has both default `default_hitnormal` and `fallback == None`, since it is pure
  layout wiring pointing to one of the template's own channels.
- **Project-level defaults (two atomic units, D-202)**:
  1. **`default_hitnormal` + `fallback` (one unit)**: when `include_samples` is true,
     applied only when the target project still has BOTH
     `default_hitnormal == DefaultHitnormal::default()` and
     `fallback == FallbackTarget::None`. Keeping them atomic prevents a template's
     `FallbackTarget::DefaultHitnormal` from activating the target project's own custom
     hitnormal on empty objects. When `include_samples` is false, only a channel-based
     `TemplateFallback::Channel` carries over under that same target-default check.
  2. **`slider_samples` (second unit)**: applied only when `include_samples` is true, the
     template specifies non-default `slider_samples`, AND the target project still has
     `slider_samples.is_all_default()`.
  - Group templates never carry either unit, and neither does a single channel. Applying clones current `ExportSettings` and
    replaces only the applied unit(s), noting separately in the toast whether
    *Default hitnormal*, *Fallback*, and/or *Slider sounds* were set (and whether samples
    were omitted).

- **One channel**: `Template::single_channel` makes a template of one channel, without its
  group or any project default, and `Job::ApplyTemplateChannel` applies it through
  `Session::apply_template` like any other. The toast reads *Added Kick from My rack*, or
  *(without sample)*; one from a built-in template stays silent, as the whole kit does.

## 28.5 In the editor (`hitsounds-rs`)

- **Browser tabs (`Samples | Patterns | Templates`)**: `BrowserTab` adds `Templates`
  (`editor/browser/template_list.rs`). `widgets::segmented` supports a 3-tier fit
  (icon+label → label-only → icon-only) so English and CJK show readable labels at the
  default dock width (`LIBRARY_WIDTH = 264.0`) while Russian/Spanish and narrow docks down
  to `EDITOR_PANEL_MIN` (220 pt) degrade gracefully without overflowing.
- **Tab-contextual Browser header & paste fix**: moving `browser_panel` out of
  `editor/mod.rs` into `editor/browser/` makes the header buttons follow the active tab
  (`Samples`: Rescan, Collapse all, Add folder; `Patterns`: New pattern; `Templates`:
  Save current setup, Open templates folder, Rescan) and fixes `paste_files` so `Ctrl+V`
  only pastes files into the library when `Samples` is active.
- **1-click Save + inline rename (D-191, D-198)**: clicking *Save current setup* (or
  *Save group as template* on a group header) saves immediately with all samples bundled,
  opens the Browser on `Templates`, selects the new row, and starts inline rename right
  away (using a shared inline-rename widget across channels, groups, patterns and
  templates).
- **Expandable rows & shaped audition (D-203, D-157)**:
  - Clicking a template row (or any child row inside it) selects it; clicking its caret
    expands/collapses its groups, channels (name, slot code, sample filename) and any
    included project defaults (each with a hover hint).
  - Double-clicking a template row adds it to the project without toggling expansion
    (matching kits in D-198 (10b)). Keyboard focus supports arrows, `Enter`, `F2`,
    `Delete`, and `Esc`.
  - Clicking a file-backed channel inside an expanded template auditions it via
    `Job::AuditionTemplateChannel`, decoding directly and applying `hs_audio::fx::process`
    with `fx_params` and `volume` (never going through the project's `SampleLibrary`, so
    updating a template never plays stale cached audio). `SkinDefault` rows do not
    audition (D-157).
  - Double-clicking a channel row adds that channel alone, with its sample. A right-click
    selects its template and offers *Add channel to project* and, for a channel with a
    file, *Add without sample*.
  - The list remembers the row clicked last, and a double-click adds only when both clicks
    were on it: egui also counts two quick clicks on neighbouring rows as a double-click.
  - Bottom action bar shows the selected template's name, summary, primary **Add to
    project** button, and (when samples exist) a secondary **Without samples** button.
  - Context menu on a saved template (6 items): *Add to project*, *Add without samples*
    (when it has samples), *Update from current setup…* (confirming old and current
    channel counts in the action bar), *Rename*, *Show in Explorer/Finder*, and *Delete…*
    (confirming in the action bar; `Esc` cancels either confirmation).
  - Built-in section at the bottom lists *Starter drum kit* (expandable, double-clickable,
    cannot be renamed or deleted).
- **Search box**: above the list, as on *Samples*. A template shows when every word of the
  query is in its name, a group's or a channel's, in any case; each word can be in another
  one. `Ctrl+F` focuses it. While it has the keyboard, `↑`/`↓` step through what it found
  and `Enter` adds the selected one, unless the search hides it. `Esc` clears it, then
  leaves it, and never reaches the editor. Saving a template clears it, and the one being
  renamed always shows, so a name box is never out of sight.
- **Drag and drop**: a template or one of its channels drags out of the list
  (`DragItem::Template`, `DragItem::TemplateChannel`). Templates always go below the last
  channel, so the rack's rows, *Add channel* and the lanes are one target
  (`editor/timeline/template_drop.rs`), and no single row takes or refuses one. While it is
  held there, *Add channel*'s row lights up under a line below the last channel (at the
  lanes' edge while that row is scrolled out of view), and the hint bar says what letting
  go adds.
- **Other entry points (D-185)**:
  - **Empty timeline card**: keeps 1-click *Add starter drum kit* primary button + compact
    *Use template ▾* menu button when saved templates exist.
  - **Rack `Add channel ▾` & `Edit` menu**: *From template ▸* submenu (Starter drum kit
    and saved templates); `Edit` menu also exposes *Save current setup as template*
    directly beside it.
  - **Group header menu**: *Save group as template*.
  - **Command Palette (`Ctrl+K`)**: *Save setup as template*, *Rescan templates*, and
    *Add template: \<name\>* (including Starter drum kit).
  - **`?` Help sheet**: a short *Templates* section (D-185), with adding one channel,
    dragging and `Ctrl+F`.

## 28.6 Settled in planning

| Question | Answer |
|---|---|
| Unify D-155 *Starter drum kit* into Templates? | **Yes** (user, 2026-12-25): remove `StarterChannel`, `Job::AddStarterKit` and `Busy::AddingStarterKit`, keeping 1-click onboarding on the empty timeline. |
| Support *Replace current setup*? | **No** (v1): always append in one undo step; `RemoveChannel` leaves dead clips/overrides/MIDI links behind. |
| Save dialog vs. 1-click save + inline rename? | **1-click save + inline rename** (matching D-191 new groups and D-198 "few words"). Always bundle samples at save time; offer *Add without samples* on apply. |
| Instrument channels in templates? | **Skip them** (with count in save toast) and drop instrument-only groups, keeping templates self-contained and portable. |
| Project defaults (`default_hitnormal`, `fallback`, `slider_samples`)? | **Include on whole-rack save** as two atomic units (`default_hitnormal` + `fallback`, and `slider_samples`), applied only when target is still default. On *Add without samples*, only a channel-based fallback (`TemplateFallback::Channel`) carries over when target empty-object settings are at defaults. Never on group templates. |
| Sharing / importing? | **Self-contained folders** under `<local_folder>/templates/` + *Open templates folder* and *Rescan* (no `.hstpl` archive or separate Import flow). |
| Drop a template between two channels? | **No**: it goes below the last one wherever it is let go, as every other way of adding it does. |
| Which folder does a renamed template have? | **One named after it**, so *Open templates folder* and a shared folder show the name the app does. |
| Built-in templates? | **Starter drum kit only** (no extra 3-set empty layout). |
