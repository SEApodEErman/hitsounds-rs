# Roadmap: Localization (D-150 to D-153)

Active roadmap: [roadmap.md](../roadmap.md) · Spec: [design/localization.md](../design/localization.md) · Decisions: [decisions/localization.md](../decisions/localization.md)

## Localization (built, D-150 to D-153)
Spec: [design/localization.md](../design/localization.md) §15; §15.8 lists what the user
already decided, and §15.9 records what was built. Ships English (`en`) plus Japanese
(`ja`), Simplified Chinese (`zh-CN`), Korean (`ko`), Russian (`ru`) and Spanish (`es`)
via embedded Fluent (`.ftl`) files and a bundled open-source CJK fallback font.
- [x] **Phase 1, foundation & fonts.** Add `fluent-bundle` + `unic-langid`; bundle
  `NotoSansCJK-Regular.ttc` + `NotoSansCJK-OFL.txt` (verify `ab_glyph` TTC face loading
  and Inter Cyrillic coverage); add `AppSettings.language` (`hs-session`); implement
  `i18n.rs` (Windows UI locale detection, epoch-cached plain-string lookup,
  `set_use_isolating(false)`, `t`/`tf`/`t_en`); wire locale-aware font selection in
  `theme.rs`; add the native-name Language selector in App settings; add `.ftl` syntax,
  key-parity and glyph-coverage tests.
  *Verified:* faces JP = 0, KR = 1, SC = 2 checked by PostScript name and loaded
  through `ab_glyph`; Inter, Inter Display and IBM Plex Mono cover Russian and Spanish;
  `settings.json` round-trips `language`.
- [x] **Phase 2, shell, settings & dialogs (`en.ftl`).** Extract strings across
  `views.rs`, `palette.rs` (with dual-language English + active-locale search, D-153),
  `mapset_picker.rs`, `shortcuts.rs`, `update.rs`, `crash.rs`, `main.rs`, and `export_view.rs`.
  *Verified:* palette tests match English queries against Spanish commands.
- [x] **Phase 3, editor workspace (`en.ftl`).** Extract strings across `editor/*.rs`,
  `widgets.rs`, `app.rs`, and `worker.rs`, mapping structured core/export/session
  warnings and errors to Fluent keys at the UI boundary (keeping core crates pure, D-48).
  *Verified:* `hs_session::Notice` and `hs_export::Notice` map to keys in `notice_text.rs`;
  a test fails on any key the code names that `en.ftl` lacks, and on any unused key.
- [x] **Phase 4, translations (`ja`, `zh-CN`, `ko`, `ru`, `es`).** Author complete,
  natural translations for all five languages with a consistent osu! hitsounding
  glossary (keeping canonical osu! technical terms clear, D-153) and pass 100 % key,
  variable and glyph-coverage checks.
  *Verified:* key and variable parity with `en.ftl`, every message formats, and every
  character has a glyph in Inter or the locale's CJK face.
- [x] **Phase 5, layout audit, packaging & docs.** Run on-screen QA captures across all
  six locales at 1440 × 860 and 940 × 560 to fix any clipping or overflow; re-verify the
  144 Hz frame-budget tests; update `THIRD_PARTY_NOTICES.md`, `tools/package.ps1`,
  `installer/hitsounds-rs.iss`, `decisions.md`, `roadmap.md` and `wiki/`.
  *Verified:* the audit is a set of multi-locale kittests (`layout_check.rs`; Home, App
  settings, Help, Project settings, Export, Difficulty review and the piano roll) in
  all six languages at both sizes. It caught the overflows fixed in §15.9, among them
  the inspector running off a 940 px window in Russian and Spanish and the piano roll
  header running into the Browser. The CJK baseline is corrected and tested. Home was
  also checked by eye in the running app, in Japanese and Russian at both sizes; the
  other screens are covered by the kittests only. Release
  frame budget p95: 1.86 / 1.89 ms (fit to song), 1.90 / 3.38 ms (piano roll), against
  6.94 ms. `NotoSansCJK-OFL.txt` ships in the portable archive and the installer, and
  a portable update tidies its `.old` copy.
