# Design: Importing hitsounds, with merges taken apart (§13)

Index: [design.md](../design.md) · Decisions: [decisions/hitsound-import.md](../decisions/hitsound-import.md)

## 13. Importing hitsounds, with merges taken apart (D-135 to D-139)

Status: **planned and built 2026-11-30** (the roadmap tracks the phases; the calls
made while building are D-140, summed up in §13.12). This section is the spec. §13.11 lists what
the user already decided, so an implementing session doesn't ask again. As in §12,
*Claude's call* marks a default the user didn't discuss; changing it is fine if
building shows a better way, but record the change in decisions.md.

### 13.1 What it is for

A mapper wants to keysound a map that already has hitsounds. Most mappers already
have a hitsound difficulty that serves as the base. Today the app imports only Mapping
Tools' mania layer diffs, and only into a new project (D-66). There each note is
already one sample. A played difficulty is different: its custom-index files are often
**mixes**. The hierarchy (D-09) bakes several sources that sound at one moment into one
file per slot. And because all additions of an object share one addition set (findings
§1), a sound can be **moved to another set** when it plays with an addition from that
set.

Importing those files as they are would give one channel per mixed file. A keysound
added later (§12) would be merged on top of a sound that was already merged; export
couldn't re-balance it, and the rack would make no sense. So the import **takes the
merges apart**. Every sound that was ever mixed in becomes one channel on its own home
slot. Export then rebuilds the merges, with the new keysound channels in the
hierarchy as well. Nothing is merged twice, and the MIDI import's custom index count
(§12.9) is right from the start.

### 13.2 What a real mapset looks like

The planning example is beatmapset 1953106, difficulty [HYMN] (osu!standard,
`SampleSet: Soft`). Findings §14 records what it shows. In short:
- about 60 indexed files hold only 19 distinct sounds;
- some copies differ in bytes but decode to the same audio;
- a soft whistle appears as `drum-hitwhistle2` on objects with a drum clap or finish;
- real mixes fit their parts with 3–6 % of the energy left over, while files that
  aren't mixes leave at least 29 %.

Nothing from that mapset goes into the repo or the tests (CLAUDE.md).

### 13.3 The pipeline

The import runs on the worker thread with a progress card, in this order:

**read → resolve → find the distinct sounds → split mixes into parts → give each part a
home slot → order the channels → build the channels → check the result → preview →
commit.**

**Read and resolve** (pure, `hs-core`).

- **Input:** one difficulty (D-135). It can be any difficulty of the open project's
  mapset, or any `.osu`, whose folder then supplies the files as in D-66. Standard and
  catch difficulties take the path below. Mania layer diffs keep D-66's reader, then
  join at *find the distinct sounds*, since their samples can be mixes too.
- **Edges:** every clickable edge (circle, slider head, repeat and tail, spinner end)
  is resolved with the code export verification already uses:
  `DiffTimeline::from_document`, `hs_export::simulate::edge_sounds` and
  `resolve::locate`. If `hs-core` needs `edge_sounds`, move it there. Each edge gives
  its time, its normal set, its addition set, a file or skin sound for each sounding
  slot, and the greenline volume.
- **Ticks and slider bodies** don't become channels. When every index has a blank
  `sliderslide` or `slidertick`, the import turns on `mute_slider_slides` or
  `mute_slider_ticks` (D-39). Custom tick and slide samples are counted in the summary
  as *not imported*.

**Find the distinct sounds** (`hs-audio`, pure DSP on decoded buffers).

- Each file is decoded once and conformed to one rate and layout
  (`resample::conform`).
- **Two files are one sound** when their normalised correlation is at least 0.98 at the
  best lag within ±10 ms. This ignores gain, so a copy baked at 50 % is the same sound,
  with its gain ratio kept.
- Files under 1024 bytes are silence (findings §2) and never a sound.

**Split mixes into parts** (D-136).

- **The fit:** each distinct sound gets a non-negative least squares fit over the
  others, target ≈ Σ gᵢ · sourceᵢ, with a lag search per source. The problem is small:
  the Gram matrix is n × n for n ≤ about 100 sounds, built from dot products and
  solved with Lawson–Hanson.
- **A part** is a sound the others can't fit: more than 15 % of its energy is left
  over. That is the default, and the panel's advanced section can change it.
- **A mix** is then fitted again from the parts alone. Every part with g ≥ 0.05 is a
  component. If more than 15 % is still left over, the mix holds a sound that never
  plays alone. That sound becomes a part of its own, marked *unresolved*, so nothing is
  lost.
- **Gains inside a mix** are taken relative to the loudest component. A uniform scale
  (0.93 and 0.93) is the clip normalisation that `hs_audio::mix` and Mapping Tools
  apply, not a volume choice.
- **Clipped samples:** samples at full scale (a 16-bit WAV mix that clipped) are left
  out of the fit.

**Give each part a home slot** (D-137). A merge never changes the sound type (a
whistle stays a whistle); only the set can change. For each part:

1. Collect every edge where it **plays alone in its slot**, meaning the slot's file is
   that part.
2. Drop the edges where it was **moved**. An addition was moved when another addition
   on the same edge has its home in that set, since one addition set covers them all.
   A hitnormal was moved when its slot also holds a louder part from another set.
3. **Home** is the set with the most remaining solo plays. A tie goes to the set the
   difficulty's greenlines use most.
4. A part that never plays alone, only inside mixes, takes the set where it occurs
   most often (the user's answer). The summary marks it *guessed*.

**Order the channels** (priority is rack order, D-09).

- **Constraints:** each moved or mixed slot is one. The part whose home set the slot
  plays in must rank above the parts moved into it. A soft snare mixed into
  `drum-hitclap` puts the drum tom above the snare.
- **Order:** the parts are sorted topologically. Parts with no constraint keep slot
  order (hitnormal, whistle, finish, clap), then first appearance.
- **Cycles:** a cycle can't be honoured by any order. It is broken at the constraint
  with the fewest edges, and the moments it affects are listed.

**Build the channels.**

- **One sample channel per part.** It goes on the part's home slot. Its sample is the
  cleanest file that holds the part alone (WAV before Ogg, then the most used), copied
  into `samples/` (D-45 reuses identical copies).
- A skin part becomes a skin channel, as `LayerSample::Skin` does today.
- Names follow D-66: the file stem, or *soft-hitwhistle (skin)*.
- **Events:** every edge time where the part sounds, alone or in a mix.
- **Skin hitnormals:** a skin hitnormal is a hitsound only when its set differs from
  what an empty object plays there (D-91). The plain one (255 edges of skin
  `soft-hitnormal` in [HYMN]) gets no channel.
- **Volume** (D-138, the user's answer: mappers set volume with greenlines). Greenline
  volume becomes the base volume envelope, as in D-66. Each part gets **one channel at
  its most common gain**, rounded to 5 % and capped at 100 %, with no extra channels
  per volume. Hits where the part sat at another gain inside a mix come back at the
  channel's volume. The summary counts them.
- **Mania sources** keep D-66's channel per sound and volume, since there the note
  volume is how the Preview Helper stores each layer's own volume, not a greenline
  change (*Claude's call*).

**Check the result.** Before the preview is shown, the would-be project is projected
onto the source difficulty (`projection::project`, then `packing::packages_for`). Each
edge's planned parts and gains are compared with what it played originally:

- **Match:** the same parts in the same slots, with gains within 5 %.
- **Close:** the same parts and slots, with gains further off. These are expected after
  D-138 and are listed folded.
- **Different:** a part missing or extra, or a slot that changed set (usually from a
  broken cycle).

The headline reads like *412 of 418 hits rebuild exactly*. Each *different* or *close*
row seeks to its hit when clicked.

### 13.4 Into the open project or a new one (D-139)

Both work, for **standard, catch and mania** sources (the user's answer). This extends
D-66, which only made a new project from a mania diff.

- **New project:** *New project* offers *Start from a hitsounded difficulty*, which
  replaces D-66's mania-only path. The mapset is found as D-66 says.
- **Open project:** File › *Import hitsounds from a difficulty…* and the palette.
  The import goes to the base layer, and is refused in a difficulty layer, since the
  result is the base that the difficulties project from.
- **Existing channels** (*Claude's call*). A part whose sound matches an existing
  sample channel's sample (the same test as *find the distinct sounds*) on the same
  slot adds its hits to that channel instead of making a new one. Its row says
  *→ Snare (existing)* and can be switched to *new channel*. Hits already at a time are
  kept once.
- **Volume curve** (*Claude's call*). A row offers *Replace the hit volume curve with
  the difficulty's greenlines* or *Keep the current curve*. Replace is the default only
  when the project's curve is empty.
- **Undo:** the import is one step either way.

### 13.5 The import tab

It follows the pattern of the MIDI import (D-101, D-109 (3)). A right-dock tab,
*Hitsound import*, holds the pending import as if it were applied, and its ghost hits
play with the song. Top to bottom:

1. **Source:** a difficulty picker (the open mapset's difficulties, or *Choose
   .osu…*).
2. **Sounds:** one row per part, in the planned rack order. Each row has a play button
   and shows:
   - the home slot and why it was chosen (*alone 113× on Soft whistle; moved to Drum
     8×*), with *guessed* or *unresolved* when it applies;
   - how many hits the part plays on, and how many mixes it is in;
   - the target channel, new or existing.

   The home slot can be changed and rows can be dragged; either re-runs the channel
   order and the check. A row can be **merged** into another (two parts that are
   really one sound) or skipped. Choosing a target for a skipped row takes it back in.
3. **Mixes:** a folded section with each mixed file, its components and gains, and how
   much was left over. A mix can be played next to its rebuilt version.
4. **Options:** the volume curve row (§13.4) and, folded, the thresholds of §13.3.
5. **Summary:** channels new and reused, hits, parts *guessed* or *unresolved*, hits
   whose gain changed, cycles broken, tick and slide sounds not imported, and the
   check's headline.
6. Pinned below the scrolling part, as D-118 does: the headline, **Import** and
   **Cancel**.

### 13.6 Not in v1

- Recognising imported parts as notes of a keysound kit and folding them into an
  instrument channel.
- Splitting a sound that never plays alone with source separation.
- Custom slider tick and slide sounds as channels.
- Storyboard samples.

### 13.7 Code layout

| Crate | Adds |
|---|---|
| `hs-core` | `import/standard.rs`: resolving edges into slot plays, home slots, priority constraints and the order, building channels and the check. Pure; it takes the split as input. D-66's mania reader moves beside it as `import/mania.rs` |
| `hs-audio` | `unmix.rs`: sound identity and the NNLS split, on `AudioBuffer`s |
| `hs-session` | Reading the difficulty and its files, decoding, the worker job, the pending import as a project (like `midi_import.rs`), matching existing channels, the commit |
| `hitsounds-rs` | `editor/hitsound_import_tab.rs` (the tab), the File menu and palette entries, the New project choice |

### 13.8 Tests (synthetic only)

The fixtures are generated: sine or noise bursts as parts, mixed by the test with
`hs_audio::mix` (clip normalisation included), encoded to WAV and Ogg, and placed in a
generated `.osu`. The tests:

- A re-encoded copy is one sound; a copy at 50 % is one sound with its gain.
- Mixes of two and of three parts split exactly, with their gains. A mix holding an
  unseen sound gives an *unresolved* part.
- A snare alone on Soft clap and a tom alone on Drum clap, mixed into `drum-hitclap3`:
  the snare's home is Soft clap, the tom ranks above it, and re-export writes the same
  slots.
- A Soft whistle moved to Drum by a drum clap on the same edge keeps its Soft home.
- A part that never plays alone takes the set it occurs in most and is marked
  *guessed*.
- A plain skin hitnormal gets no channel; a skin hitnormal of another set does.
- A priority cycle is broken and its moments are listed.
- A part's channel volume is its most common gain; hits at other gains are counted,
  not split.
- Exporting a project with hitsounds-rs and importing it back reports every hit as
  *match*.
- Into the open project: a matching existing channel is reused, a non-matching one
  isn't, and the volume curve choice behaves as §13.4 says. Mania into the open
  project works the same way.
- The commit and its undo are one step.

### 13.9 Build order

1. The split (`hs-audio::unmix`) with its tests.
2. Resolving, home slots, the order, building channels and the check (`hs-core`).
3. The session job, the pending import, matching existing channels, and the commit,
   for standard, catch and mania sources.
4. The tab, the entry points and the New project choice, with kittest.
5. Docs (decisions, findings, architecture, README) and an on-screen pass on a
   synthetic mapset. A hands-on pass with a real hitsounded set, done by the user.

### 13.10 Open questions

None. New questions go into decisions.md as OQ-14 onwards.

### 13.11 Settled in planning (don't ask again)

| Question | Answer |
|---|---|
| What the import is for | **Import a map's hitsounds cleanly, then add keysounds on top**. Turning keysounds already in a map into instrument channels is not in v1 |
| Merged samples | **Taken apart** into their parts, each on its home slot; export rebuilds the merges |
| How many source difficulties | **One**, into the base layer; most mappers already have a base hitsound difficulty |
| A part heard at several volumes | **One channel at the most common volume**; mappers set volume with greenlines, which become the volume curve |
| A part that never plays alone | **Its set is guessed from where it occurs most** |
| Into which project | **The open project as well as a new one**, and mania layer diffs can go into the open project too |

### 13.12 Built (2026-11-30)

What building changed or settled (D-140):

- **Finding the parts.** "The others can't fit it" is symmetric for one sound
  against one other, so it can't tell a part from a mix dominated by that part. The
  parts are the smallest set that explains every sound: sounds nothing else fits,
  then, one at a time, the unexplained sound that leaves the rest best explained.
- **Unresolved mixes** stay whole as a part, and a bigger mix can be split into one
  and other parts.
- **Cost.** Files are compared as mono at 22.05 kHz over their first 6 s, with the
  lag of no shift or of lined-up onsets. On the planning mapset, 44 files gave 16
  sounds and 4 mixes in 0.13 s, and the whole plan of [HYMN] took 0.15 s.
- **Result on the planning mapset:** [HYMN] imports as 12 channels, and all 572
  sounding edges rebuild exactly. One order constraint is broken; it is stronger
  than the hierarchy needs, and its moment still rebuilds.
- **The tab** is called *Import*. Rows move with up and down arrows. New channels
  go below the open project's channels.
- **A dropped `.osu`** opens the import, or starts a new project from it when no
  project is open.
- **Code:** `hs_audio::unmix` (the stereo-aware split and `same_sound`),
  `hs_core::import::{source, plan, overrides}` (the mania reader moved to
  `import/mania.rs`, and `edge_sounds` to `hs_core::resolve`),
  `hs_session::hs_import` (the pending import), and `editor/hitsound_import_tab.rs` (the tab).
- **Refinements (D-141, 2026-12-01):** timing-point volume curve skipping isolated
  ≤ 5 % slider-tail mutes; stereo comparison, cached lags and real mix gain
  preservation; exact disjunctive priority constraints; open-project `check()` with
  per-edge gains, silent-hitnormal reporting and `DiffReason` tooltips; optional
  reordering of reused existing channels; opt-in per-diff override import in the same
  pass (`import/overrides.rs`); in-memory preview without eager `samples/` copies;
  inline row rename/volume and clickable `broken`/`close` seek buttons.
- **Fast keysound-scale unmixing & piano-roll folding (D-192, 2026-12-13):**
  Parseval spectral-band pruning, lag-0 bias in `FitCache`, lazy-column NNLS capped at
  10 simultaneous parts, KKT-pruned incremental greedy selection, and parallel decoding
  keep large keysounded mapsets fast. `hs_audio::pitch::detect` (YIN) detects pitched
  monophonic keysounds (rejecting noise drums and pitch-sweeping kicks), folding slots
  with ≥ 6 distinct keys into self-contained `Instrument` piano-roll channels backed by
  project-local kits under `samples/kits/` (toggleable in the Import tab).
- **Multi-audio mapset chooser (D-193, 2026-12-13):** creating a project on a mapset
  with multiple `AudioFilename`s warns the user and lets them choose the song audio and
  base timing (persisted in `project.audio.reference_diff`, defaulting to the imported
  difficulty's or majority audio file), while switching to another difficulty plays its
  own audio.

---
