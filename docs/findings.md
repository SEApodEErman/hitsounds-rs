# Findings: how osu!stable hitsounds actually work

> From [hitsounds-rs](https://github.com/SEApodEErman/hitsounds-rs), MIT licensed. If this
> helped your project, a credit is appreciated.

This is the ground truth hitsounds-rs's model is built on. Each fact has a source:
**[wiki]** is the osu! wiki, **[MT]** is the Mapping Tools source (commit
`1fa4171`, 2026-11-07), **[RC]** is the Ranking Criteria, and **[stable]** is osu!stable's
own playback behaviour. See [references.md](references.md). Anything marked **unverified** still needs an
in-game test before code relies on it.

**Contents:** §1 The sample model · §2 Filenames and lookup · §3 What each object type can carry · §4 Timing point merge semantics · §5 Mapping Tools Hitsound Studio pipeline · §6 Mapping Tools Hitsound Copier · §7 Ranking Criteria rules · §8 What this means for hitsounds-rs · §9 Editor conventions · §10 Mania hitsound layer diffs (D-66) · §11 Song decode timing · §12 Songs folder & `osu!.db` (D-82) · §13 MIDI files, kits & keysounds (D-96–D-110) · §14 Merged hitsound files (D-135–D-139) · §15 Integer times (D-171)

---

## 1. The sample model

| Concept | Values | Notes |
|---|---|---|
| Sample set | Normal (1), Soft (2), Drum (3), Auto (0) | Auto = inherit. **[wiki]** |
| Hitsound | hitnormal + additions whistle / finish / clap | Bits 0/1/2/3 of `hitSound`. **[wiki]** |
| Custom index | integer | Selects `<set>-hit<sound><index>.wav` in the mapset. **[wiki]** |
| Volume | 5–100 % | Per greenline, or per object for circles. **[wiki]** |

- **The hitnormal always plays** in osu!standard and catch. This comes from the skin's
  `LayeredHitSounds`, which is on by default. Bit 0 only matters in mania. **[wiki]**
  MT encodes this as `normal = mode != Mania || Normal || !(additions)`. **[MT `TimelineObject`]**
- Each object has **one normal set and one addition set**. All three additions
  share the addition set and the index. **[wiki]**
- The resolution order is **[wiki][MT `GiveHitsoundTimingPoint`]**:
  - `normalSet` 0 takes the timing point's set, and if that is 0 too, `[General] SampleSet`.
  - `additionSet` 0 takes the **resolved normal set**.
  - `index` 0 takes the timing point's index. `volume` 0 takes the timing point's volume.
- **The hitsound greenline is looked up at `object time + 5 ms`.** A greenline placed
  up to 5 ms after an object still controls it. This holds for circles, slider
  heads, repeats and tails. **[MT `Timeline.GiveTimingPoints`][stable]**
- **Slider ticks look up their greenline at `tick time + 2 ms`.** **[stable]**
- **Playback gain** **[stable]**: the volume is floored at
  **8 %**, then the hitnormal plays at ×0.8, whistle and clap at ×0.85, and finish at
  ×1.0. Preview applies this (`resolve::Playing::gain`). Merging never moves a sound
  between types, so mixes keep the right factor. One consequence: a 5 % "muted"
  greenline plays at about 6.4 %, which is not silent (OQ-7).

## 2. Filenames and lookup

- The file is `<set>-hit<sound><index>.wav|.ogg`. The number is **omitted for index 0 and 1**.
  So `soft-hitclap.wav` is the index-1 file. **[wiki][MT `GetFileName`]**
- The lookup order is **[wiki]**:
  1. The beatmap folder, but only when the index is not 0.
  2. The skin, with the index removed.
  3. The osu! default resources.
- **Extension order for indexed hitsounds is `.wav`, `.mp3`, `.ogg`** **[stable]**. So a leftover
  `soft-hitclap2.wav` shadows a new `soft-hitclap2.ogg`; export removes its own file of
  the same stem when it changes format (D-69). `filename` samples use a different order
  (§10).
- **Files under 1024 bytes load as silence** **[stable]**, for both indexed and `filename` samples. The 44-byte blank relies on this.
  Export warns about any other file that small.
- **A missing indexed file falls back to the skin sound.** hitsounds-rs relies on this.
  A custom index only needs files for the slots it actually customises. A slot whose
  content is "the skin's own sound" needs no file. (`CustomIndex::needs_file`)
- Slider body and tick samples follow the same scheme: `<set>-sliderslide<index>`,
  `-sliderwhistle`, `-slidertick`. **[MT `HitsoundFilename`]**

## 3. What each object type can carry

| Edge | Hitsound bits | Normal/addition set | Per-object index/volume | Filename |
|---|---|---|---|---|
| Circle | ✔ | ✔ (`hitSample`) | ✔ | catch/mania only |
| Slider head / repeat / tail | ✔ (`edgeSounds`) | ✔ (`edgeSets`) | ✘, from the greenline | ✘ |
| Spinner end | ✔ | ✔ | ✔ | ✘ |
| Slider tick | ✘ | slider `normalSet`, or the greenline if Auto | ✘, from the greenline at +2 ms | ✘ |

Sources: **[wiki][MT `CanCustoms => IsCircle || IsHoldnoteHead`][stable]**

**Consequence.** Slider edges can't carry their own index or volume, so the
index/volume of *every* hit must come from a greenline at that time. This is how
Mapping Tools exports: one greenline per hitsound event. **[MT `BuildStandardTimingPoints`]**
hitsounds-rs does the same.

### The `filename` field

The wiki says that when `filename` is set, "no addition sounds play and that file
plays instead". MT applies this to circles and hold heads in every mode. **Verified
in stable:** only **catch and mania** load the file. In osu!standard
gameplay it is ignored. The editor loads it in compose mode, which is why it seems
to work while editing. We never write it (D-08).

### Slider ticks and bodies

- MT's Hitsound Copier has an option, `CopyToSliderTicks`, for hitsounds that land on
  a slider tick in the target diff. It works like this **[MT `HitsoundCopierEngine`]**:
  1. Render the source moment's sounds into one custom `slidertick` sample at a new
     index. Indices start at **100**.
  2. Set the slider's object-level sample set to **Auto**, so greenlines control it.
  3. Place a greenline at the tick with the new index and sample set.
  4. Place a **revert greenline 5 ms later**.
- `CopyToSliderSlides` does the same for `sliderslide`, without the revert.
- **Verified in stable**: the tick sample set is
  the slider's object `normalSet` when it isn't Auto; otherwise it's the greenline
  at `tick + 2 ms`. The index and volume always come from that greenline. hitsounds-rs
  normally sets the slider to Auto for a custom tick. If a body override sets a
  concrete sample set, hitsounds-rs renders the tick file under that set too.
  The revert at `tick + 5 ms` sits after the +2 ms lookup.
- **Tick placement** (stable, verified, implemented in `DiffTimeline::from_document`):
  - Tick spacing is `100 * SliderMultiplier * sv / SliderTickRate` px.
  - A tick is dropped if it lies within 10 ms of travel (`0.01 * velocity`) of the
    span's end.
  - On repeat spans, ticks mirror the previous span. But if the last tick of a span
    was dropped, every span restarts its ticks from its own start.
- **Slider body** (`sliderslide`/`sliderwhistle`): in v14 maps it uses the slider's
  object `normalSet`/`additionSet` (falling back to the live active greenline's set when
  Auto). The custom index follows the **live** active greenline (looked up at `now + 5 ms`
  while playing). **Verified in stable:** the slide channel is only stopped and reloaded
  when either the custom index or the resolved sample set changes, so an existing
  mid-slider SV greenline that keeps both the custom index and resolved sample set (D-144)
  lets a custom `sliderslide` keep looping seamlessly without restarting or cutting out;
  mid-slider volume changes alone do not restart an already-playing slide.
- A greenline placed at a slider head also governs that slider's ticks and body,
  unless another greenline changes it.

## 4. Timing point merge semantics (Mapping Tools `TimingPointChange`)

This is the non-destructive greenline merge. Without it, writing hitsounds would wreck SV.

1. A change says *which fields* it sets: sample set, index, volume, or kiai. All other
   fields are left alone.
2. Existing points within **±2 ms** are edited in place. Redline changes use 0.4 ms.
3. Otherwise a new greenline is inserted as a **copy of the previous point**, so SV is
   kept. A copy of a redline becomes a 1.0× greenline (`-100`).
4. The new greenline is **skipped if it would have the same effect** as the previous point.
5. The optional `allAfter` setting propagates the fields to every later point. This is
   Hitsound Copier's "overwrite everything" mode.

The port is `osu_format::TimingPointChange`, and it has tests.

## 5. Mapping Tools Hitsound Studio pipeline

- **Layers.** Each layer has `(name, sampleSet, hitsound, priority, sampleArgs, times[])`.
  Priority is the order in the list.
- **ZipLayers.** Events from all layers within **15 ms** of each other become one
  `SamplePackage`. Packages without a hitnormal get a default normal sample:
  sample set Auto, lowest priority.
- **Hierarchy** (`SamplePackage.GetSampleSet` / `GetAdditions` / `GetCustomIndex`):
  - The normal set is the set of the **highest-priority hitnormal** sample. If there
    are only additions, it's taken from the additions.
  - The addition set is the set of the **highest-priority addition**. If there are no
    additions, it's taken from the normals.
  - **All** hitnormal sources are mixed into `<normalSet>-hitnormal`. All whistles go
    into `<additionSet>-hitwhistle`, and the same for finish and clap.

  This is the rule you described: a lower layer gets mixed into the sample set of the
  layer above it.
- **hitsounds-rs departs from this at addition-only moments** (D-91): by default the
  hitnormal's set is the one the difficulty's greenline gives the object (`[General]
  SampleSet` when the greenline says 0), so a lone drum clap on a soft map plays over
  `soft-hitnormal`. This is the sound an Auto normal set gives in stable (§1), and it
  is what the object played before it got any hitsounds. The Mapping Tools rule above
  is still an option.
- **hitsounds-rs lets a channel opt out of the hierarchy where it is stacked** (D-178).
  A channel set to *Drop* is left out of a moment a higher channel plays; one set to
  *Mix in* is mixed into the highest channel's own slot file (the highest hitnormal's
  `<set>-hitnormal<idx>` when that is the top channel, its addition file when an
  addition is) and sets no flag of its own. That follows from the lookup in §1–§2
  rather than changing it: an object only plays the slots its flags name, so audio
  baked into one of those files plays wherever the file does, and a player who
  ignores beatmap hitsounds hears the skin's sound for those flags only (as D-125
  says). Alone, the channel plays its own slot as usual.
- **BalanceVolumes.** The loudest sample sets the greenline volume. Quieter samples
  get baked into the mix at their relative amplitude, with roughness quantisation to
  limit the number of distinct mixes.
- **CustomIndex.** There are 12 slots (3 sets × 4 sounds), and each slot holds a set of
  sources.
  - `Fits`: every non-empty slot of the requirement equals ours.
  - `CanMerge`: no conflicting non-empty slots.
  - `Optimize`: greedy merge, then drop indices nothing needs exclusively.
  - `GiveIndices`: numbers start at `FirstCustomIndex`, default 1.
  - `MatchPackages`: greedy, picking the index that fits the longest run of upcoming
    packages, so there are fewer greenline changes.
- **SampleSchema.** The index→sources assignment is saved so a later export can reuse
  the same numbers. "Allow growth" adds new ones.
- **Export modes.** Standard (custom indices), Coinciding/Storyboard (named files), and MIDI.
- **Hitsound Preview Helper.** This is a mania map where lane = zone = (sample set,
  hitsound, filename/index). The Preview Helper writes `Filename` per object so the
  mania editor previews each lane. Lanes are capped at **18**, the mania key limit
  (`GenerateManiaPositions` clamps to 18). hitsounds-rs channels don't have this limit.

## 6. Mapping Tools Hitsound Copier

- Each source hit is matched to the **nearest** target timeline object within the
  **temporal leniency (default 5 ms)**.
- It copies the sample set, addition set and hitsound bits. Circles also get the
  per-object index and volume. Greenline changes carry the index and volume for
  everything.
- **Hold logic.** Target objects with no source hit keep the sound they currently
  produce. A greenline is added at them so the copied greenlines don't change them.
- Other options: copy slider body sounds, copy storyboard samples (off by default),
  mute slider ends by snap divisor (sample set Auto, 5 % volume), and always preserve
  5 % volume.

hitsounds-rs's projection is "Hitsound Copier from a virtual hitsound diff". The base
layer plays the role of the source map. Overrides change the source per diff before
copying.

## 7. Ranking Criteria rules that constrain export

| Rule | Where it lands |
|---|---|
| No unused or 0-byte files in the mapset folder | Project, backups and stems live **outside** the mapset (D-27). Export removes stale files hitsounds-rs created. |
| Clicked hitsounds: clear impact, **peak ≤ 5 ms** late | `hs_export::sample_checks::LatePeak` |
| Active hitsounds must be **WAV or OGG**, not MP3 | Export writes 16-bit WAV by default, or float WAV or Ogg Vorbis (D-69). Sources are copied unchanged only when they are WAV or OGG. |
| Every hitsound file **≥ 25 ms** | `sample_checks::TooShort` |
| Silent files must be the **44-byte** blank WAV | `wav::blank_wav()` |
| Storyboarded hitsounds can't replace active ones | Storyboard fallback is off by default and opt-in later (D-06). |
| Hitsounds must be audible | Warn on very low effective volume (planned). |
| Avoid replacing soft/normal finish with frequent custom samples (guideline) | Possible future lint. |

## 8. What this means for hitsounds-rs

1. **Greenline per hit** for index and volume, merged with `TimingPointChange`, as
   Mapping Tools does.
2. **One custom-index schema for the whole mapset.** All diffs share the sample files,
   and the saved schema keeps numbering stable between exports, so re-exporting
   doesn't churn the files.
3. **Skin-default slots need no files.** Fewer files, and default sounds stay default.
4. **Slider-tick hitsounds** use MT's tick technique, opt-in per diff (`TickPolicy::Render`).
5. **Default samples come from a skin folder you provide** (D-30). They are needed for
   preview and for mixing a default sound into a custom slot. The folder is an app-wide
   setting (D-40).
6. **Empty objects keep the custom index before them when it has no file for their
   hitnormal** (D-81). **Verified in stable:** for indices 1–2 and indices 3+ alike, a
   missing `<set>-hitnormal<index>` file resolves to the exact index-0 skin/default
   sample handle, so leaving empty objects on a preceding custom index behaves identically
   to index 0.
7. **Custom default hitnormal slot filling and opt-in hitnormal layering** (D-202).
   Filling a custom `<set>-hitnormal<index>` slot on indices ridden by empty objects
   (or across all exported indices in Hitsound-only / Base diff export) and optionally
   mixing the default hitnormal underneath explicit hitnormal channels in `resolve()`
   follow §1–§2's lookup and hierarchy rules. **Unverified in game:** real-mapset
   playback of filled custom-index default hitnormal slots and merged hitnormals in
   osu!stable.

## 9. Editor conventions hitsounds-rs mirrors (UI only)

(See also §1: greenline volume is what the D-44 volume envelope scales.)

These don't affect what gets exported. They keep a stable mapper's muscle memory and
visual memory working (D-42).

- **Beat-snap tick colours**. With `r = tickIndex mod
  divisor`, counted from the redline offset: `r = 0` white (255,255,255); else the first
  of `2r`, `3r`, `4r`, `6r`, `8r` that is a multiple of the divisor gives red (255,0,0),
  violet (200,0,200), blue (50,128,255), magenta (144,64,144) or yellow (255,255,0);
  otherwise grey (160,160,160). So 1/4 reads white, blue, red, blue; 1/3 white, violet,
  violet; 1/12 and 1/16 have grey ticks.
- **Tick heights**: a beat tick is one tick height and a bar line twice that. Ticks between
  beats are 7/8 of a beat tick.
- **Mouse wheel**: wheel up seeks
  back and wheel down seeks forward, one snap tick per notch, or four with Shift. While
  playing, the step is a beat rather than the divisor (stable scales the beat count by
  `250 / beatLength + 1` on fast BPMs). Alt+wheel over the timeline zooms (wheel up zooms
  in). **Verified in stable:** in compose mode Ctrl+wheel doubles or halves the beat snap
  divisor, clamped to `1..=16`.
- **Wheel steps in quick succession while playing** (D-92): hitsounds-rs moves one beat
  on from the previous notch rather than from the playing clock, which shows a seek only
  once it is heard. (Stable computes each step from the live audio time.)
- **Playback speed keeps the pitch** (D-90). **Verified in stable:** keeping pitch is the
  default when changing playback speed in the editor. Below 1x the editor time-stretches
  the song, so it plays slower at its own pitch; the option *Don't stretch audio when
  changing speed* switches to tape-style varispeed (slower and lower, which the option
  describes as making timing more precise). The stretch is grain-based (WSOLA, about
  30 ms grains with 4 ms crossfades), so slowed transients can sound doubled.

- **Editor bookmarks** (D-159). `[Editor]` may hold `Bookmarks: 1000,2500,400`: a
  comma-separated list of times in whole milliseconds. hitsounds-rs reads it for the ruler
  and `[` / `]` stepping only, skipping blank and non-numeric entries, sorting and dropping
  repeats, and never writes the line (it round-trips byte for byte). **Unverified** in game: the format stable writes
  (its order, limits and whether it ever writes anything but whole numbers).

## 10. Mania hitsound layer difficulties (importer, D-66)

How osu!stable plays a mania note, which is what `hs_core::import` reproduces when it
turns a Hitsound Preview Helper style difficulty into channels. Verified unless marked.

- **A `filename` that loads plays alone.** The note plays that one sample instead of
  its hitsound bits, at the resolved volume. If the file can't be loaded, the
  note falls back to its bits like any other note.
- **Filename lookup**: a name whose first dot comes
  after a character is tried as written; otherwise, or when that file is missing, the
  name up to its last dot is tried as `.wav`, `.ogg` and `.mp3`. The Preview Helper
  writes names without an extension (`kick`). Windows makes the lookup case-insensitive.
- **No layered hitnormal in mania.** The hitnormal is added only
  when no bit is set, or when the skin's `LayeredHitSounds` is on and the mode isn't
  mania. So in mania a note plays its own bits: the normal bit for the hitnormal, the
  addition bits for the additions.
- **Volume**: the note's own volume when it isn't 0, else the timing point's. Index, sets and the `+5 ms` greenline lookup work
  as in §1.
- Files under 1024 bytes load as an empty (silent) sample.
- **Verified in stable:** indexed files above 2 use the same `.wav`, `.mp3`, `.ogg`
  lookup as indices 1–2 (the importer checks `.wav` and `.ogg`, as §2 and RC expect), and
  native mania hold-note tails do not play a hitsound (only converted sliders play an end
  sound), so reading holds at their head only matches playback.

- **Ogg Vorbis samples.** osu! loads them through BASS like WAV. libvorbis output decodes
  to exactly the input length with the onset in place (tested with hs-audio's decoder
  in `hs_export::encode`). **Unverified in game:** that BASS decodes them with
  the same alignment, and that 32-bit float WAVs are converted to 16-bit on load (BASS
  documents this for `BASS_SampleLoad` without `BASS_SAMPLE_FLOAT`, which stable doesn't
  pass).

**What the importer keeps.** Each distinct sound (slot, mapset file or skin, note
volume) becomes one channel, in column order. Greenline volume becomes step points of
the master envelope (D-44) at the greenline's time, rounded up to whole ms. A hit
reads the envelope at `+5 ms` just as stable reads the greenline (D-171, §15), so each
point is heard by exactly the notes that heard the line. A note's own volume becomes
its channel's volume, which the envelope then scales. That matches what the layer map *means*: the Preview Helper sets
every note to 100 and puts the intended hit volume on greenlines. In the mania preview
itself those notes ignore the greenlines.

Exported through a standard slot, a filename sample that played at ×1.0 in mania gets
that slot's playback gain (×0.8 for hitnormal, §1), so it sounds slightly quieter than
it did in the mania preview.

## 11. Song decode timing

osu!stable opens the song as a BASS decoding stream (`BASS_STREAM_DECODE |
BASS_STREAM_PRESCAN`, under BASS_FX tempo) and reads the song time from the stream's
position, converted from bytes to milliseconds. Every frame the decoder outputs
therefore moves the song clock, and a decode that is missing frames plays ahead of the
map from that point on.

### MP3

osu!stable sets BASS config option 68 to 1.
The installed BASS 2.4.15.2 decoder, tested with that setting, removed the 1105
leading frames and the trailing padding signalled by the affected song's LAME
tag. A synthetic tagged MP3 matched the same rule. A synthetic MP3 without the
tag kept its full frame count with option 68 enabled. hitsounds-rs uses Symphonia's
packet trim metadata to follow this timing in both Song and Stem monitoring
(D-26, D-73). This was verified against decoded PCM, and the user finds MP3 songs in
sync in osu! (2026-12-24, by ear).

For the affected song, 829 identifiable drum transients matched the original
sample for sample. The first full-mix attack loses much of its level during
HT-Demucs separation. Its first 5%-of-full-scale peak was about 35 ms later in
the model output, at the same sample as in the encoded Ogg.

### Ogg Vorbis (D-111)

BASS uses granule positions as libvorbis does: it discards the first packet's output
and the padding signalled by the last page, and ignores the granule positions between
them. Some songs have mid-stream pages whose granule position is a few hundred frames
lower than the frames decoded so far (ffmpeg reports "non monotonically increasing
dts" for them). Symphonia 0.6.1's Ogg demuxer treats the excess on every such page as
end padding, so its gapless decode drops real audio there. One 5 min 28 s song lost
412 frames at each of 18 pages, 7,416 frames (168 ms) in all. Song monitoring and the
drum stem separated from that decode drifted earlier against the map, in 9.3 ms steps.
In stable, the same song stays on the beat. hitsounds-rs now decodes Vorbis without
per-packet trims and cuts the track's delay and padding at the ends only.

Verified against decoded PCM: the installed BASS 2.4.15.2, called with stable's stream
flags, ffmpeg and hitsounds-rs all gave the song's 14,450,295 frames, matching to within
4e-7. The user finds Ogg songs in sync in osu! too (2026-12-24, by ear, not measured).

## 12. The Songs folder and `osu!.db` (D-82)

- **The Songs folder** is `Songs` in the install folder unless the user's
  `osu!.<name>.cfg` sets `BeatmapDirectory` (relative to the install folder or
  absolute). `osu!.cfg` without a name holds machine settings, not this. **[stable]**
- **The osu! app for macOS** runs osu!stable under Wine from inside its bundle, so
  the install folder is `osu!.app/Contents/Resources/drive_c/osu!` and Songs is in it.
  **Verified** on a tester's install in `/Applications` (2026-12-12). The macOS folder
  picker shows the `.app` as one file, so hitsounds-rs looks there itself (D-167).
- **The installer registers** `HKEY_CLASSES_ROOT\osustable.File.osz\shell\open\command`
  as `"<install>\osu!.exe" "%1"`, which finds an install outside `%LOCALAPPDATA%`.
  Seen on the developer's machine. **[stable]**
- **`osu!.db`** in the install folder lists every imported difficulty with artist, title
  (both also in Unicode), creator, difficulty name, `.osu` file name, mode, online set
  ID, source, tags and its folder under Songs, in the layout on the osu! wiki ("osu!.db").
  Star ratings are `0x08, Int, 0x0d, Double` pairs; the reader also accepts `0x0c,
  Single`. Verified on a real `osu!.db` (35 MB, 32,841 difficulties): a sample of 207
  mapsets matched their `.osu` headers in every field except the set ID, where the
  database has the online ID and some files have a different or no `BeatmapSetID`.
- **Nested folders**: hitsounds-rs reads one level down when a folder under Songs has no
  `.osu` files of its own, as packs unpack. **Verified in stable:** osu! recurses
  arbitrarily deep through subfolders that contain no `.osu` files, stopping once `.osu`
  files are found.

## 13. MIDI files, keysound kits and keysounds in stable (D-96 to D-110)

Background for design.md §12, which is built (2026-11-27).

### Standard MIDI files (the SMF 1.0 spec, not osu!)

- **Header** `MThd`: format 0 (one track), 1 (parallel tracks, tempo map usually in
  the first), or 2 (independent sequences, rare; hitsounds-rs will refuse it).
  **Division** is ticks per quarter note, or, if the top bit is set, SMPTE: frames per
  second × ticks per frame.
- **Tempo** is meta event `FF 51 03` in µs per quarter note. Before the first tempo
  event the tempo is **120 BPM** (500,000 µs). In format 1 a tempo event can sit in
  any track, so read them from all tracks.
- **Time signature** `FF 58 04`, **track name** `FF 03`, **end of track** `FF 2F 00`.
- **A note-on with velocity 0 is a note-off.** Running status leaves out repeated
  status bytes; the parser has to handle it.
- **Channel 10** (index 9) is General MIDI percussion: the key picks the drum (35/36
  kick, 38/40 snare, 39 clap, 42/44/46 hi-hats, 49/57 crash, 51/59 ride, 52 china, 55
  splash). Program change picks an instrument on other channels; bank select is CC 0
  (MSB) and CC 32 (LSB).
- **Octave names differ between programs.** MIDI 60 is called C4 (scientific pitch),
  C5 (FL Studio, and the user's keysound library, whose 88 keys run A1–C9), or C3
  (Yamaha, Cubase and others). A full 88-key set runs A0–C8, A1–C9 or A−1–C7
  respectively, which is how hitsounds-rs will guess (D-99).

### Mapping Tools' MIDI import [MT]

Read in `Mapping_Tools/Classes/HitsoundStuff/HitsoundImporter.cs` (`ImportMidi`), at
commit `385432b` (2026-05-15, the WPF application's layout, older than the `1fa4171`
layout cited elsewhere in this file). It uses NAudio's `MidiFile`.

- **One layer per distinct (bank, patch, key, length, velocity)**, each with its own
  times. Layers are named `instrument,key,length,velocity` and sorted by name. Each
  new layer starts on Normal hitnormal.
- **Channel 10 starts with bank 128** (percussion). For percussion, the key always
  separates layers.
- **Tempo** comes from all tracks, sorted by tick. Before the first tempo event it
  uses 120 BPM.
- **A quirk not to copy:** `CalculateCumulativeTime` seeds the first tempo event's
  time in ms with its **tick** position, so times are wrong when the first tempo event
  isn't at tick 0.
- **Velocities are stretched** so the loudest layer's velocity becomes 127.
- **Rounding:** velocity rounds to a multiple of *velocity roughness*. Length rounds
  up as `ceil(length^(1/r))^r` for *length roughness* r. A note with no note-off has
  length −1.
- **Offset** is added to every time.
- **Samples** come from a SoundFont through `SampleGeneratingArgs` (bank, patch, key,
  length, velocity).
- **Reload** (`ImportReloading`) re-reads the file with the stored offset and
  roughness. The instrument, key, length and velocity switches come back as their
  defaults (all on), not as stored.
- **Grouping:** `HitsoundConverter.ZipLayers` puts events within **15 ms** of each
  other in one package (§5). hitsounds-rs already ports it as `zip_events`, and D-103
  applies it at import too.

### Keysounds in stable

- **A keysound only plays on an object** in standard and catch (§3, §8). Notes between
  circles are never heard, so the piano roll marks them (D-97).
- **A sample plays to its end.** Note length can only pick which file plays (a
  variant, or a render length), not stop it.
- **Replaying a file doesn't cut it short, up to 8 at once** **[stable]** (verified in
  stable, OQ-11). Each hit starts a new playback of the sample, and earlier
  playbacks of the same file keep ringing. Every loaded sample file allows **8
  simultaneous playbacks** (beatmap and skin samples), or **5** for the game's
  built-in default samples. A playback past that limit takes over the one that has
  played longest, which stops. Different files never limit each other. The count is
  per file name, so in hitsounds-rs output it is per mix file (`soft-hitwhistle12`):
  every chord that exports to the same mix shares those 8. Fast repeated long notes
  can reach it: a 2 s sample retriggered every 200 ms has 10 playbacks due at once,
  so the oldest 2 are cut. The preview applies the same limit, and the Difficulty
  review lists the moments it cuts (*Cut short*, D-108 (9)).
- **unverified:** whether stable plays 32-bit float or 32-bit integer PCM WAVs. The
  user converted such keysounds to 16-bit by hand before using them. hitsounds-rs
  never writes them anyway: export writes 16-bit by default (D-69), and *Same as
  source* writes kit keys and renders as 16-bit PCM WAV (OQ-12, answered). So no
  hitsounds-rs output depends on the answer.

## 14. Merged hitsound files in published maps (D-135 to D-139)

Observed in one ranked set (beatmapset 1953106, [HYMN], osu!standard) while planning
the hitsound import (design.md §13). These describe how mappers' files look, not how
stable plays them; stable's rules are §1 and §2.

- **Most indexed files are copies.** About 60 indexed files held 19 distinct sounds.
  A new index needs a file for every slot it customises, so a slot that didn't change
  is copied to the new number.
- **Copies can differ in bytes.** Two pairs had different hashes but decoded to the
  same audio (a fit left nothing over), so they were re-encoded. Identity has to be
  judged on decoded audio.
- **Sounds move between sets.** One addition set covers all of an object's additions
  (§1), so a soft whistle that plays with a drum clap must sound as `drum-hitwhistle`.
  The set had the soft whistle's audio as `drum-hitwhistle2`, used only on objects with
  a drum clap or drum finish.
- **Mixes are sums of their parts.** A non-negative least squares fit of each file
  over the others left 3 % and 6 % of the energy over for the two real mixes (Ogg
  noise), and at least 29 % for files that weren't mixes. The importer's split
  (D-140) found four mixes among the 16 sounds, each two whistles at about equal
  gain, with 3 to 4 % left over. One mix had both parts at
  0.93, which is peak normalisation of a mix that would clip (`hs_audio::mix` does the
  same). The other had parts at 1.31 and 0.90, so a part can sit louder in a mix than
  in its solo file.
- **The plain hitnormal is mostly the skin's.** 255 edges played the skin's
  `soft-hitnormal` (no file for their index), the sound every object makes. Five played
  the skin's `drum-hitnormal`, a deliberate choice.
- **Muted slides** were 44-byte blank `soft-sliderslide` files on every index (D-39).

## 15. Integer times (D-171)

Stable keeps object times in whole milliseconds, and it gets there by **truncating**.
hitsounds-rs used to round, which put a snapped hit or volume point 1 ms after the
object about half the time.

- **A snapped object's time is the tick truncated.** At 220 BPM from 43 ms, beat 16
  falls at 4406.64 ms and the object is stored at 4406, never 4407. **Measured** on a
  sample of 400 local mapsets: over 821,720 snapped objects in v14 difficulties,
  `floor(offset + k × beatLength / divisor)` in f64 gave the stored time for 96.8 %,
  rounding for 58.9 %. Ticks with a fraction of .5 or more were stored truncated 94 % of
  the time. The f64 value is cut even when it sits a hair under a whole ms (such as
  30441.99999999997 → 30441): adding an epsilon matched worse (94.1 %). The rest are
  presumably objects moved by hand or saved by other tools. Mapping Tools'
  `Timing.Resnap` floors by default too. **[MT]**
- **Slider repeats and tails are truncated** the same way: Mapping Tools floors them in
  `HitObject.GetEndTime` and `UpdateTimelineObjectTimes`. **[MT]** hitsounds-rs
  truncates slider tick times as well. **Unverified** in game for ticks, but a 1 ms
  difference stays inside the `+2 ms` tick lookup (§1) either way.
- **Why 1 ms matters.** Greenlines are read at `+5 ms` (`+2 ms` for ticks, §1), so a
  greenline 1 ms late still controls its object. A rule that reads at the exact time
  does not: the volume envelope (D-44) did, so a point 1 ms after an object reached only
  the next object. It is now read at `+5 ms` like a greenline (D-171).
- **A whole-ms time is up to 1 ms before its tick.** Anything that asks which beat or
  tick an integer time is on needs that much slack: bar and beat readouts allow just
  under 1 ms, wheel steps 1 ms (D-42), and the slider-end mute 1.5 ms (D-33).
