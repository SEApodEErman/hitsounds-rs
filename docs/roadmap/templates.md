# Roadmap: Hitsound templates

Index: [roadmap.md](../roadmap.md) · Decisions: [decisions/templates.md](../decisions/templates.md) · Spec: [design/templates.md](../design/templates.md)

Reusable hitsound setups in the Browser (`D-216`), unifying the D-155 starter drum kit.

## 1. Preparatory cleanups (separate commits)

- [x] **Browser panel & UI helpers (`hitsounds-rs`)**: move `browser_panel` out of
  `editor/mod.rs` into `editor/browser/`, make Browser header icons contextual to the
  active tab, fix `paste_files` so `Ctrl+V` only pastes on `Samples`, add 3-tier fit
  (`icon+label` → `label-only` → `icon-only`) to `widgets::segmented`, and extract a
  shared inline-rename helper used by `row.rs`, `groups.rs` and `pattern_list.rs`.
- [x] **Session helpers (`hs-session`)**: extract the shared numbered no-overwrite copy
  helper (`copy_unique.rs`) used by `project_samples.rs` and `library_folders.rs`, and
  add a direct shaped-sample audition helper in `audition.rs` (using `fx_params` +
  `hs_audio::fx::process`).

## 2. Core template model (`hs-core`)

- [x] Add `hs-core/src/template.rs`: `Template` (`FORMAT_VERSION = 1`, `TooNew`),
  `TemplateChannel` embedding `ChannelProps`, `TemplateFallback`, `BuiltinTemplate`,
  `Template::starter_drum_kit()`, `Template::from_project()`, `Template::to_edits()`, and
  `Template::check_names()`.
- [x] Remove `StarterChannel` and `starter_drum_kit()` from `hs-core/src/channel.rs`;
  add `skip_serializing_if` for default `kind`/`instrument` on `ChannelProps`.
- [x] Unit tests: round-trip, `TooNew`, instrument-only group drop, fallback remapping,
  non-plain/escape/Auto/Instrument rejection, starter kit colour assignment, layout-only
  `SampleFx` reset, and atomic project-default units.

## 3. Storage & session apply/save (`hs-session`)

- [x] Add `hs-session/src/template_folder.rs`: list/load/save/update/rename/delete under
  `<local_folder>/templates/`, `plain_name` on slug & sample filenames, deduplicated copy
  via `copy_unique.rs`, atomic update commit, symlink refusal (D-196), direct-child delete
  guard, damaged-folder skip (D-130).
- [x] Add `hs-session/src/session/apply_template.rs`: `Session::save_template` (reads
  `self.project`, refuses during pending import, checks `library.allows` D-127, skips
  instruments) and `Session::apply_template` (all-or-nothing `import_audio_whole` D-212,
  single `Edit::Batch`, project-default units).
- [x] Session tests: save & apply round-trip with 1 undo step, non-plain source names,
  symlinks, failed copy rolls back cleanly, pending import refusal, audition with `SampleFx`.

## 4. Worker, Browser UI & entry points (`hitsounds-rs`)

- [x] Replace `Job::AddStarterKit` / `Busy::AddingStarterKit` / `add_starter_kit()` with
  unified `Job::ApplyTemplate` + template CRUD/audition/rescan jobs, `Arc`-cached
  `Snapshot::templates`, and `changes_project_view` exclusions.
- [x] Add `BrowserTab::Templates` and `editor/browser/template_list.rs`: 1-click Save +
  inline rename, expandable group/channel/defaults tree, shaped audition (skipping
  `SkinDefault`), bottom action bar (`Add to project`), double-click without toggle,
  6-item context menu with delete confirmation, Built-in section.
- [x] Wire empty timeline card (`Add starter drum kit` + `Use template ▾`), Rack
  `Add channel ▾`, `Edit` menu, Group header menu (*Save group as template*), Command
  Palette (`Ctrl+K`), and `?` Help sheet (D-185).

- [x] Move a template's folder when it is renamed, and keep its row selected and open.
- [x] Add one channel of a template: double-click, right-click menu and
  `Job::ApplyTemplateChannel`.
- [x] Drag templates and their channels onto the rack and the lanes.
- [x] Add a search box to the Templates tab.

## 5. Localization, docs & verification

- [x] Update all 6 `.ftl` files (`en`, `es`, `ja`, `ko`, `ru`, `zh-CN`) removing unused
  starter-kit keys and translating all template keys.
- [x] Add multi-locale layout kittest covering the 3-tab Browser in all 6 languages at
  1440×860 and 940×560.
- [x] Update `docs/code-tour.md`, `docs/design/ux-and-onboarding.md` §16.3,
  `docs/design/localization.md` §15.9, and run `python tools/decision-list.py`,
  `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets`, and
  `cargo test --workspace`.
