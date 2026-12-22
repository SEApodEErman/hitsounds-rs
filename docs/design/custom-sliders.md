# Design: Custom slider ticks, slides and whistles (§14)

Index: [design.md](../design.md) · Decisions: [decisions/custom-sliders.md](../decisions/custom-sliders.md)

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
`hs_export::slider_sounds::slides` tracks live greenline changes mid-slider (`now + 5 ms`),
`slider_sounds::tick_at` resolves ticks (`tick + 2 ms`), `hs_export::diff_plan` feeds both into the
preview, `hs_audio::Mixer` loops sustained voices until `end_ms`, `CustomIndex.slots`
is keyed by arbitrary slot stems, and `write_hits.rs` (D-81) already inspects `sliderslide`,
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
  with `gain_pct` (rounded to `1..=100`; at `100`, `single_source`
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
    - For every `(start, stop, playing)` in `slider_sounds::slides(tl, &written_objects,
      &written_points, general_set)` and every `tick` in `tl.ticks` via
      `slider_sounds::tick_at(...)`:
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
- **Preview parity (`hs-export/src/diff_plan.rs`, D-26):**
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
2. **Preventing index leakage across sliders (`hs-export/src/diff_plan.rs`):**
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
   - `write_hits.rs` D-81 (`plays_skin`) already checks `CustomIndex::needs_file` on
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
4. **Mid-slider greenlines and re-export history (`hs-export/src/slider_sounds.rs`):**
   - In `slider_sounds::apply`, for each span `[edge_start, next_edge)` of a slider carrying a
     custom body sample, propagate the span's assigned `sample_index` onto any existing
     non-tick greenlines strictly inside `(edge_start + 5 ms, next_edge - 2 ms)` (before
     applying `TickPolicy::Render` ticks and their `+5 ms` reverts), keeping SV, BPM,
     volume, kiai and sample set untouched.
   - Record custom-slide adjustments in `Manifest.sliders` (`slider_sounds::History`) where
     needed so direct re-exports cleanly restore previous slider writes.
   - **Verified in stable:** mid-slider SV greenlines keeping both the custom index and
     resolved sample set let a custom `sliderslide` keep looping seamlessly without
     restarting or cutting out (D-144).
5. **Export verification (`hs-export/src/export.rs`):**
   - Mirror the existing `slider_sounds::tick_at` check with a verification pass over
     `slider_sounds::slides(tl, &written_objects, &written_points, general_set)`: confirm that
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
  `check_sample` and `auto_fix` in `hs-export/src/sample_checks.rs` so `sliderslide` and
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
  - Update `hs-session/src/hitsound_import.rs` so imported muted slides/ticks write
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
- **Difficulty Objects lane — osu!-style object timeline (`paint_timeline.rs`, `timeline.rs`, `render_data.rs`, D-147):**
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
| `hs-core` | `SliderSample`, `PerSet<T>`, `SliderDefaults` (`slider_samples.rs` or `project.rs`); `ExportSettings.slider_samples` + legacy migration in `Project::upgrade()`; `FORMAT_VERSION = 3`; `Override::SliderBody` `slide` and `whistle_sample` fields; `CustomIndex::needs_file` handling `Source::SkinSlider`; `Edge.combo_number` in `DiffTimeline::from_document` (D-147) |
| `hs-export` | `export.rs` default slider file rendering, `slider_sounds::slides` verification, `needed` precedence; `diff_plan.rs` preview resolution and `DiffPlan` per-slider body slots + anti-leakage + empty-head handling; `slider_sounds.rs` extended `Bodies`, mid-slider index propagation, `History` updates; `sample_checks.rs` sustained-sample check/auto-fix rule |
| `hs-session` | Project `samples/` copy helper + `NetworkTrust` for slider samples; `hitsound_import.rs` writing `slider_samples`; audition & preview cache invalidation |
| `hitsounds-rs` | Project settings *Slider sounds* section (`views.rs`); Export view summary (`export_view.rs`); osu!-style Objects timeline with combo numbers, projection-state rings, clickable/multi-selectable slider bodies and 2-button Slide/Whistle drop popover (`paint_timeline.rs`, `timeline.rs`, `render_data.rs`, `channel_rack.rs`, D-147); Selected slider body (single + batch) inspector & `override_label` (`inspector.rs`), worker jobs (`worker.rs`) |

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
    index and passes `slider_sounds::slides` verification.
  - A looping `sliderslide` / `sliderwhistle` with a slow attack (> 5 ms peak) triggers
    neither `LatePeak` nor `TrimmedLeadingSilence`, while a `< 25 ms` slide is padded;
    a late-peak `slidertick` still warns/trims.
  - Changing or clearing a custom slider sample removes the stale exported file on
    re-export.
- **Session & UI (`hs-session`, `hitsounds-rs`):**
  - Picking a slider sample copies and deduplicates into `samples/` and respects
    `NetworkTrust`.
  - `hitsound_import` sets `slider_samples` to `Silent` for blank mapset slider files.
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
   empty-head handling, mid-slider index propagation, `slider_sounds::slides` verification,
   sustained-sample `sample_checks.rs` rule, full export/preview/re-export tests.
3. **Phase 3, session (`hs-session`):** copy-into-`samples/` helper for slider samples,
   `hitsound_import.rs` migration, audition and preview cache invalidation.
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

- **Compact `PerSet<T>` storage (`hs-core/src/slider_samples.rs`):** per-set overrides
  (`normal`, `soft`, `drum`) are stored as `Option<Box<T>>` so `ExportSettings` and
  `Edit::SetExport` stay small without changing the JSON representation.
- **Saved-schema anti-leakage (`hs-export/src/diff_plan.rs`):** `apply_body_anti_leakage`
  checks both active per-slider `SliderBody` overrides and stale non-skin slider body
  slots still present in `project.schema`, preventing normal sliders from matching an
  old custom-slide index after overrides are cleared and re-exported.
- **Mid-slider greenline restore & tail guard (`hs-export/src/slider_sounds.rs`):** mid-slider
  custom-index edits are recorded in `Manifest.sliders.mid_points` (`MidPointEdit`) for
  clean restore on re-export, skip greenlines within 5 ms of any timeline edge, and
  revert at the slider tail when no tail greenline already sets the expected index.
- **Preview sustained cache key (`hs-session/src/playback.rs`):** preview renders cache
  by `(content, auto_fix, sustained)` (`end_ms.is_some()`) and pass `sustained` to
  `auto_fix_with`, keeping preview and export byte-consistent for slow-attack loops
  (D-145).
- **osu!-style Objects lane (`hitsounds-rs`):** `OBJECTS_HEIGHT` is `30.0` (`theme.rs`)
  so combo numbers, projection-state rings and slider capsules read cleanly without
  crowding lanes; `Objects` builds `SliderSpan` records (`editor/render_data.rs`) from
  `DiffTimeline`; the 2-button Slide / Whistle drop popover uses a non-movable
  foreground `egui::Area` dismissed with `clicked_elsewhere()` while pausing timeline
  presses beneath it.
