# Design: Sample shaping (§26)

Index: [design.md](../design.md) · Decisions: [decisions/sample-shaping.md](../decisions/sample-shaping.md) · Checklist: [roadmap/v1-5-0.md](../roadmap/v1-5-0.md)

Status: built (v1.5.0, project format 5).

## 26.1 Why

osu!stable caps timing-point volume at 100 %. Mappers who have a quiet sample, a long
tail, or a loose drum transient had to leave hitsounds-rs for an external wave editor
just to boost gain past 100 %, trim an ending, or tighten speed—and needed a waveform
view to see whether boosting clips too hard.

## 26.2 Rules & data model (format 5)

- **Channel volume stays strictly `0–100 %`** everywhere (rack knob, mixer fader,
  Channel settings slider, volume curves, greenlines).
- **Non-destructive `SampleFx`** lives on `Channel::sample_fx` (omitted in JSON when
  default, carried in `ChannelProps`, sanitized/clamped in `Project::upgrade()`),
  available on sample channels with `SampleSource::File`:
  - `gain: f32` (`0.10..=4.00`, snapped to 1 % steps; default `1.00`).
  - `soft_clip: bool` (default `false`: hard clip `clamp(-1.0, 1.0)`; `true`: linear
    for `|s| <= 0.75`, smooth `0.75 + 0.25 * tanh((|s| - 0.75) / 0.25)` above).
  - `start_ms: u32` (default `0`), `end_ms: Option<u32>` (source ms), `fade_out_ms: u32`
    (default `0`), `anti_click_in: bool` (2 ms fade-in toggle, default `false`).
  - `speed: f32` (`0.25..=4.00`, snapped to 1 % steps; default `1.00`),
    `keep_pitch: bool` (default `false`).
- **Exact packing & cache identity**:
  - `hs_core::packing::Source::File` adds `fx: Option<SampleFxKey>`
    (`#[serde(default, skip_serializing_if = "Option::is_none")]`), using exact integer
    units matching UI snapping (`gain_pct: u16`, `soft_clip: bool`, `start_ms: u32`,
    `end_ms: Option<u32>`, `fade_out_ms: u32`, `anti_click_in: bool`, `speed_pct: u16`,
    `keep_pitch: bool`).
  - `CompactPool::intern_source` keys `Source::File` on `(path, fx)`, so two channels
    using the same file with different `fx` never share an index.
  - `single_source` (`hs-export`) allows byte-for-byte copy only when `fx.is_none()`.
  - `SampleLibrary` caches raw decodes by `PathBuf` and processed buffers by
    `(PathBuf, SampleFxKey)`.
  - `Job::AuditionChannel` plays the processed buffer.

## 26.3 DSP pipeline (`hs-audio`, pure)

`hs_audio::fx::process(buf, fx)` runs in deterministic order:
1. **Trim**: `[start_ms..end_ms]` in source coordinates (so speed never shifts trim
   handles).
2. **Anti-click / Fade-out**: optional 2 ms linear ramp at start; smooth fade-out over
   `fade_out_ms` at end (clamped to buffer length).
3. **Speed**:
   - Varispeed (`!keep_pitch`, default): resample via `rubato` (with cubic/sinc fallback
     if the FFT ratio exceeds `MAX_FFT_RATIO`) and stamp the original sample rate back.
   - Keep pitch (`keep_pitch`): offline `hs_audio::stretch::stretch_one_shot` passes
     the first ~12 ms attack transient unstretched and stretches only the tail, avoiding
     doubled drum attacks.
4. **Gain & Clip**: multiply by `gain`, record pre-clip peak, then hard-clip or
   soft-clip to `[-1.0, 1.0]`. Because per-sample clipping occurs before
   `hs_audio::offline_mix::mix`, single-source boosted samples are never pulled back down by
   `mix()`'s overflow normalization; multi-channel mixes still guard sums `> 1.0`.

## 26.4 In the editor

In **Channel settings → Sample** (backed by `f32` min/max waveform peaks cached in
`hs-session` so the UI never touches disk or decodes audio, D-48):
- **Waveform box** (~72 pt tall): ±1.0 ceiling rails, channel-tinted waveform scaled
  visually by `gain`, clipped regions painted red (`t::ERROR`, or amber `t::WARNING`
  with Soft clip), draggable Start/End trim curtains with dimmed cut-away regions,
  top-right Fade-out handle, click to audition, corner **Expand** button for a wider
  floating editor (Escape closes it).
- **Telemetry pill**: `Peak -3.2 dB` / `CLIP +4.1 dB` / `SOFT +4.1 dB`, resulting
  duration (`142 ms`), **`Late peak (> 5 ms)`** amber RC badge if peak shifts past
  5 ms, and `< 25 ms` badge.
- **Always-visible row**: **Gain** (`10–400 %`, typeable, dB tooltip), **Normalize**
  (fits trimmed peak to 0 dBFS, clamped to 400 %), **Soft clip** toggle, **Reset**.
- **Collapsible `Trim & speed` section** (auto-opens when non-default or when a handle
  is dragged): Start/End/Fade-out `ms` values, 2 ms anti-click toggle, **Speed**
  (`0.25×–4.00×`, showing semitones when varispeed e.g. `1.25× · +3.9 st`), and
  **Keep pitch** toggle.
- Shows a D-188 file-cost note when `fx` adds custom files or disables *Same as source*
  OGG passthrough. Replacing the sample keeps Gain & Speed and resets Start/End/Fades.
  Disabled with a short explanation on *Skin default* and instrument channels.

## 26.5 Settled in planning

| Question | Answer |
|---|---|
| Where does volume > 100 % live? | **Strictly on the sample (`SampleFx`)** (user, 2026-12-21); channel volume stays 0–100 %. |
| Default speed mode? | **Varispeed (changes pitch)** with a **Keep pitch** toggle (user, 2026-12-21). |
| Include soft clipping? | **Yes**, as a toggle beside Gain (user, 2026-12-21). |
| Full fade-in? | *Review call:* **2 ms anti-click toggle only**, to avoid `LatePeak` (> 5 ms) RC failures. |
