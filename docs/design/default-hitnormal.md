# Design: Default hitnormal (§25)

Index: [design.md](../design.md) · Decisions: [decisions/default-hitnormal.md](../decisions/default-hitnormal.md) · Checklist: [roadmap/v1-5-0.md](../roadmap/v1-5-0.md)

Status: built (v1.5.0, project format 5).

## 25.1 Why

In osu!standard and catch, a hitnormal always plays (`LayeredHitSounds`, findings §1).
Before v1.5.0, Project settings split that rule into two disconnected controls:

- **Fallback channel** (D-18) applied only to **empty objects** (edges with no hits).
- **Hitnormal under lone additions** (D-31, D-78, D-91) applied only to **lone
  additions**, and allowed only skin defaults or silence—never a custom audio file.

A mapper who wanted a custom `soft-hitnormal.wav` across the whole mapset had to copy
it manually into every generated custom index. Mapping Tools' `DefaultSample` accepts a
custom file, sample set and volume, but still misses empty objects and leaves
`<set>-hitnormal` empty on indices built only for other banks.

## 25.2 Data model (format 5)

`ExportSettings::default_hitnormal` replaces `addition_only_normal`:

- `source`: `Difficulty` (D-91 default), `AdditionsSet` (D-31), `SkinSoft`,
  `SkinNormal`, `SkinDrum` (D-78), `Silent`, or `File { path: PathBuf }` (project-relative
  copy under `samples/`, trimmed on load per D-180).
- `sample_set: SampleSet`: used when `source` is `File` (`Auto`, `Normal`, `Soft`, or
  `Drum`).
- `volume: Option<f32>`: used when `source` is `File`; `None` matches the moment's
  volume (like Mapping Tools `-0.01`), `Some(v)` in `0.05..=1.0` sets a fixed volume.
- `merge_with_hitnormals: bool` (default `false`): when `true`, also mixes the default
  hitnormal underneath moments that already have an explicit hitnormal channel.

`Project::fallback` and `DiffProfile::fallback` widen from `Option<ChannelId>` to
`FallbackTarget`: `None`, `Channel(ChannelId)`, or `DefaultHitnormal`. Legacy `null`
deserializes as `None` and an integer ID as `Channel(id)`. Legacy `addition_only_normal`
is read through a `skip_serializing` field and migrated in `Project::upgrade()` (with
`skin_default` still mapping to `Difficulty`, D-91), keeping format-4 exports
bit-identical.

## 25.3 Packing, empty objects & index filling

- **Lone additions** (additions, no hitnormal channel): `normal_set` uses `sample_set`
  when `source` is `File` and `sample_set != Auto`; otherwise `point_set`, falling back
  to top addition's set and `Soft`. When `volume` is `None`, `gain_pct` is `100`
  without changing `max_volume`; when `Some(v)`, it participates in `max_volume` and
  `relative_gain(v, max_vol)`.
- **Explicit hitnormals**: when `merge_with_hitnormals` is `false`, untouched. When
  `true` (and `source != Silent`), injected **inside `packing::resolve()`** (never
  `package()`, so `set_clashes()` and `stack()` stay clean) into the winning
  `normal_set` hitnormal slot, left out of `max_volume`, with `gain_pct = 100` (when
  `volume == None`) or `relative_gain(v, max_vol).min(100)`.
- **Empty objects**: `DiffProfile::fallback` overrides `Project::fallback`. When
  `FallbackTarget::DefaultHitnormal` applies, empty edges project as `HitKind::Fallback`
  with an explicit `normal_set` (so a `Soft` custom file reaches Normal-set sections
  too). When `volume` is `None` and the Hit Volume envelope is empty, they keep the
  difficulty's existing greenline volume at `+5 ms` (D-220); otherwise they use
  `volume.unwrap_or(1.0)` scaled by the master volume envelope (D-44).
- **Exclusions**: never applies to slider ticks (`resolve_tick`), slider bodies, or
  muted slider ends (D-33). Base preview borrows the first difficulty's sets (D-91).
- **Smart index filling**:
  - `apply_hits` generalises D-81's `plays_skin` into *plays the expected default*
    before writing reset greenlines.
  - **Direct export**: emits `<set>-hitnormal<idx>` only on custom indices actually
    ridden by an object across exported diffs (zero unused RC files).
  - **Hitsound-only & Base hitsound diff (D-95)**: when `source` is `File` and
    `sample_set != Auto`, fills unused `<set>-hitnormal` slots across all exported
    custom indices so Hitsound Copier gets full coverage.

## 25.4 In the editor

In **Project settings**:
- **Fallback (Empty objects)** dropdown offers `None`, **`Default hitnormal`**, and
  each sample channel. Picking a custom file for *Default hitnormal* while *Fallback*
  is `None` automatically switches *Fallback* to `Default hitnormal`.
- **Default hitnormal** offers the Sound picker (`Difficulty's skin`, `Additions' skin`,
  `Skin Soft`, `Skin Normal`, `Skin Drum`, `Silent`, `Custom sample…`). When `Custom
  sample` is selected, it shows the filename, **Preview (`▶`)**, **Choose file…**,
  **Sample set**, **Volume** (`Match hit` vs `5–100 %`), and **`Also layer under other
  hitnormals`** (hidden for `Silent`).
- The Difficulty panel's *Empty objects* picker mirrors `FallbackTarget`. The Export
  preview shows a one-line summary.

## 25.5 Settled in planning

| Question | Answer |
|---|---|
| Custom default as a Channel or a File in Project settings? | **File in Project settings** (user, 2026-12-21): keeps the channel rack clean without an empty dummy row. |
| Layer under explicit hitnormals on other banks? | **Toggle, off by default** (user, 2026-12-21). |
| Fill unused custom-index slots? | **Automatic** (not a confusing checkbox): only ridden indices in Direct export (no unused RC files), all exported indices in Hitsound-only / Base diff export. |
