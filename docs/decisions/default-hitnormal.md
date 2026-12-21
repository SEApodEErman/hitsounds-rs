# Decisions: Default hitnormal (D-202)

Index: [decisions.md](../decisions.md) · Spec: [design/default-hitnormal.md](../design/default-hitnormal.md) · Checklist: [roadmap/v1-5-0.md](../roadmap/v1-5-0.md)

## Custom default hitnormal & unified fallback (2026-12-21)

Testers who wanted a custom hitnormal sample (such as a soft hitnormal `.wav`) across
the mapset hit a split in Project settings: *Fallback channel* (D-18) applied only to
empty objects, while *Hitnormal under lone additions* (D-31, D-78, D-91) accepted only
skin defaults or silence, forcing mappers to copy their `.wav` into every generated
custom index by hand. Inspired by Mapping Tools' `DefaultSample`, closing its two gaps
(coverage across custom indices/empty objects, and an opt-in toggle for layering under
other hitnormal banks).

| ID | Decision |
|---|---|
| D-202 | **Unified Default hitnormal with custom file, fallback integration, smart index filling, and opt-in layering** (user, 2026-12-21; extends D-18, D-31, D-78, D-81, D-91; project format 5). (1) **File in Project settings (not a channel):** `ExportSettings::default_hitnormal` (`DefaultHitnormal`) replaces `addition_only_normal` with `source` (`Difficulty`, `AdditionsSet`, `SkinSoft`, `SkinNormal`, `SkinDrum`, `Silent`, or `File { path }` copied into `samples/` with D-180 silence trim), `sample_set` (`Auto` / `Normal` / `Soft` / `Drum`), `volume: Option<f32>` (`None` = match the moment's volume like Mapping Tools `-0.01`, or `Some(v)` in `0.05..=1.0`), and `merge_with_hitnormals: bool` (default `false`). Choosing a file directly keeps the channel rack uncluttered (user chose this over a channel reference). (2) **Fallback integration:** `Project::fallback` and `DiffProfile::fallback` become `FallbackTarget` (`None`, `Channel(ChannelId)`, or `DefaultHitnormal`), deserializing legacy `null` and integer channel IDs unchanged. Choosing a custom file while `Project::fallback` is `None` switches `Project::fallback` to `DefaultHitnormal`, projecting empty edges with an explicit sample set (`HitKind::Fallback`) so a `Soft` default reaches Normal-set sections too. Per-difficulty fallback overrides still win. (3) **Smart index filling:** D-81's `plays_skin` generalises to *plays the expected default* before `apply_hits`. In **Direct export**, `<set>-hitnormal<idx>` is filled only on custom indices actually ridden by an object across exported diffs (never emitting unused RC files). In **Hitsound-only and Base hitsound difficulty (D-95) exports**, empty `<set>-hitnormal` slots are filled across all exported custom indices when `source` is `File` and `sample_set != Auto`, so Hitsound Copier gets full coverage. (4) **Opt-in layering under explicit hitnormals:** when `merge_with_hitnormals` is `true` (hidden for `Silent`), `packing::resolve()` injects the default hitnormal into the winning `normal_set` hitnormal slot at moments that already have a hitnormal channel—inside `resolve()`, not `package()`, so `set_clashes()` and `stack()` stay clean and explicit hitnormals keep their `max_volume`. (5) **Exclusions & migration:** never applies to slider ticks (`resolve_tick`), slider bodies, or muted slider ends (D-33). Base preview borrows the first difficulty's sets (D-91). Format 1–4 `addition_only_normal` migrates via a `skip_serializing` legacy field in `Project::upgrade()`, keeping format-4 exports bit-identical. |
