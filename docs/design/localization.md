# Design: Localization (§15, built)

Index: [design.md](../design.md) · Decisions: [decisions/localization.md](../decisions/localization.md) · Roadmap: [roadmap/localization.md](../roadmap/localization.md)

## 15. Localization (D-150 to D-153, built)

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
  - Check every screen in all six locales at both default size (1440 × 860) and
    `MIN_WIDTH` (940 × 560): home, editor, piano roll, App settings, Project settings,
    Difficulty review and Export view, to catch truncation, wrapping or clipping. As
    built, this is a set of deterministic kittests, plus a spot check of Home in the
    running app (§15.9).

### 15.7 Build order

1. **Phase 1, foundation & fonts:** add `fluent-bundle` + `unic-langid`, bundle
   `NotoSansCJK-Regular.ttc` + `NotoSansCJK-OFL.txt` (verify `ab_glyph` TTC parsing and
   Inter Cyrillic coverage), add `AppSettings.language` (`hs-session`), build `i18n.rs`
   (Windows detection, epoch-cached Fluent catalog, `t`/`tf`/`t_en`), wire locale-aware
   font loading in `theme.rs`, add Language selector in App settings, and add `.ftl`
   integrity + glyph-coverage test scaffolding.
2. **Phase 2, shell, settings & dialogs (`en.ftl` extraction):** extract all strings in
   `views.rs` (menus, title/status bar, home/setup, App/Project settings, help, about,
   toasts, separation card), `palette.rs` (with dual-language search), `mapset_picker.rs`,
   `shortcuts.rs`, `update.rs`, `crash.rs`, `main.rs`, and `export_view.rs`.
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

### 15.9 As built (after v1.1.0)

What shipped, where it differs from or adds to the plan above.

- **Language picker:** pinned above the four App settings tabs, so it is on every tab
  (`views::language_picker`). Its label keeps the English word beside the translated
  one (`言語 · Language`), and the first entry is *System default (<native name>)*.
  The command palette has one entry per language too. `main` reads the saved choice
  (`hs_session::settings::peek_language`) and sets the locale before the first frame.
- **CJK faces:** `NotoSansCJK-Regular.ttc` is Noto Sans CJK 2.004, a 10-face
  collection. The faces used are **JP = 0, KR = 1, SC = 2**, checked by PostScript
  name in `i18n::tests` and loaded through `ab_glyph` as egui loads them. JP serves
  `ja`, `en`, `ru` and `es`.
- **CJK baseline:** egui centres each font's line box on the row rather than sharing
  one baseline, so Noto's taller box (ascent 1.16 em) put ideographs about 0.1 em
  low beside Inter. `theme::CJK_BASELINE_SHIFT` (a `FontTweak` of −0.07 em) corrects
  it; `cjk_glyphs_centre_on_the_latin_line` checks the glyphs centre within 0.05 em at
  body, title and heading sizes (they were 1.5 px low at 13 px).
- **Starter drum kit names stay English.** They come from
  `hs_core::Template::starter_drum_kit()` and are saved in the project as channel
  names, so a project reads the same whoever opens it. The kit's own title in the
  Browser and the menus is translated (D-216).
- **Core boundary (D-48):** `hs_session::Notice` and `hs_export::Notice` are structured
  enums that `notice_text.rs` maps to Fluent keys. `update::UpdateError` keeps an
  `update-error-*` key plus any detail the system wrote, and formats only when shown,
  so a language switch re-renders it. The panic hook formats through
  `i18n::tf_in_panic`, which never blocks, panics or forces a lazy value, and falls
  back to English.
- **Layout resilience:**
  - `widgets::field`: the label column of the rows in one `Ui` widens to the longest
    label, from `FIELD_LABEL_WIDTH` up to 40 % of the row. A label longer than that
    wraps to two lines, then ends in "…" with the whole label on hover. The control
    side wraps its own text (a checkbox's) instead of widening the row.
  - Toolbar: words fold by the room they need in the language in use, measured as
    drawn, instead of at fixed widths: the Export label, then the Speed and Snap
    captions, then the tool names, then the panel names (`editor::ToolbarFit`). At
    1440 px English shows every word, the panel names included, with about 6 px to
    spare. `widgets::tool_button` is padded like a `segmented` switch, 6 px a side
    around a bare icon and 8 px around icon and word; the style's 10 px made Stop,
    Undo and Redo 36 px wide and ran *Browser* into Redo.
  - Piano roll header: the right-hand group is laid out first and folds the same way
    (the *Not heard* legend, then the *Check against* caption, whose hint moves to the
    Guide picker, then the Fold button's word). The channel name and its sound end in
    "…" (`piano_roll::HeaderFit`). The fit starts over, every word shown, when the
    language, the layer's kind (Base with a Guide picker, or a difficulty) or whether
    an instrument is shown changes, since the widths it saw no longer apply.
  - Rail: row labels end in "…" with the whole label on hover before the controls
    beside them (`widgets::fitted_text`). The Song / Stem switch and *Use shared* are
    sized to their words in the language in use.
  - Home: the setup action column is as wide as its button reads. Difficulty review:
    the summary names cut short before their counts in the half-width columns, and the
    issue filter moves under Previous / Next when it does not fit beside them.
  - Translation: Russian `rules-ticks-leave` is *Пропуск*, short enough for the Slider
    ticks switch in a 300 px inspector.
  - egui pitfall: a vertical `ScrollArea`, and `ui.columns`, widen to their widest row,
    and wrapped text below then fills the extra width. One row too wide for a 300 px
    inspector pushed the whole panel past a 940 px window, so rows that cannot wrap
    (segmented switches, rows of buttons) must fit on their own.
- **Layout tests (§15.6):** `layout_check.rs` draws each screen in all six languages
  (each on its own test catalog, `i18n::with_test_locale`, so the shared locale never
  changes) at 1440 × 860 and 940 × 560. It asserts that every named widget is on
  screen, that no two controls overlap, and that widgets starting inside a panel or
  modal end inside it. Tests: `home_fits_in_every_language`,
  `app_settings_fit_in_every_language` (all four tabs, tabs on one line, inside
  `MODAL_WIDTH`), `help_fits_in_every_language`, `project_settings_fit_in_every_language`,
  `export_view_fits_in_every_language` (Advanced options open, inside
  `EXPORT_OPTIONS_WIDTH`), `difficulty_workspace_fits_in_every_language` (title bar,
  toolbar, layer strip, rail, inspector, status bar) and
  `piano_roll_workspace_fits_in_every_language`. A negative test
  (`the_layout_check_catches_an_overflowing_tab_bar`) proves the check catches an
  overflowing tab bar. `piano_header_unfolds_after_switching_from_base_to_a_difficulty`
  checks that the piano roll header fits afresh after a layer switch.
- **On-screen spot check (2026-12-06):** Home in the running debug app, captured
  through `HITSOUNDS_RS_QA_CAPTURE` with a throwaway `HITSOUNDS_RS_CONFIG_DIR`, in
  Japanese and Russian at 1440 × 860 and 940 × 560. Kana, kanji and Latin in one run
  (*osu! Songs フォルダー*, *SoundFont を追加…*) share a baseline, Cyrillic is crisp
  in Inter and in Plex Mono, and long help lines end in "…". The other screens and
  languages are checked by the kittests only.
- **144 Hz frame budget (re-run after the layout fixes, release build, 2026-12-06):**
  `fit_to_song_frame_budget` CPU p95 **1.86 ms** (fit and playing) and **1.89 ms**
  (step pads); `piano_roll_frame_budget` (5,000 notes) p95 **1.90 ms** and
  **3.38 ms**. All are well inside the 6.94 ms budget for 144 Hz.
