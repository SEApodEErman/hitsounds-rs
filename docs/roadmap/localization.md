# Roadmap: Localization (D-150 to D-153)

Active roadmap: [roadmap.md](../roadmap.md) · Spec: [design/localization.md](../design/localization.md) · Decisions: [decisions/localization.md](../decisions/localization.md)

## Localization (planned, D-150 to D-153)
Spec: [design/localization.md](../design/localization.md) §15; §15.8 lists what the user already decided; no planning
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
