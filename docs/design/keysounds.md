# Design: Keysounds, piano roll and MIDI import (§12)

Index: [design.md](../design.md) · Decisions: [decisions/keysounds-and-midi.md](../decisions/keysounds-and-midi.md)

## 12. Keysounds, piano roll and MIDI import (D-96 to D-110)

Status: **planned 2026-11-24; built 2026-11-27** (the roadmap tracks the phases; the
calls made while building are D-106 to D-110). It answers GitHub issue #2,
*Midi Import (can be used as keysounds/drums)*. This section is the spec. §12.18 lists
what the user already decided, so an implementing session doesn't ask again. §12.17
lists what is still open. Where this section says *Claude's call*, the user didn't
discuss that detail: it's the intended default, and changing it is fine if building
shows a better way, but record the change in decisions.md.

### 12.1 What it is for

The requester (issue #2) composes keysounds and drums in a DAW and imports them into
Mapping Tools. On maps with several BPMs they export one MIDI per BPM section, import
each into Mapping Tools, export each, and stitch the results with MT's pattern gallery.
Unquantized songs are "almost impossible" for them. The user also keysounds by hand
from a library of per-note keysound samples.

Three things are built, all in one release:

1. **Instrument channels with a piano roll** (D-96, D-97). One rack row per instrument,
   however many keys it plays. Its notes are edited in a piano roll.
2. **Two kinds of sound for an instrument:** a **keysound kit**, a folder of per-note
   samples like the user's library (D-99), or a **SoundFont preset** (D-100). Both are
   in v1.
3. **MIDI import** into the open project: drum notes become sample channels, instrument
   tracks become instrument channels. The `.mid` stays linked and is offered for
   reload when it changes (D-101 to D-104).

Every note's **hit volume comes from its velocity** (D-98).

**Why not one channel per pitch:** that's what MT does (a layer per bank, patch, key,
length and velocity), and the user rejected it: "spamming 10 billion channels for piano
alone makes it really hard for people to track stuff". Drum channels stay as they are,
a few channels with step pads.

**Not in v1:** pattern clips (D-64 still stands), pitch bend and other controllers,
sustain pedal (CC 64), MIDI export (D-69), MIDI input devices or recording, per-diff
note editing beyond removing moments (§12.13), repitching samples to fill missing
keys, velocity layers.

### 12.2 Workflows

**Drawing in the app.**

1. Drag a kit from the Browser onto *Add channel*. A new instrument channel appears in
   the rack.
2. Double-click its lane (or use the channel menu, *Open piano roll*, or F10). The
   piano roll opens in the bottom dock for that channel.
3. With the song playing, draw notes. With a kit that has length variants, the note's
   length picks the variant. The velocity lane sets each note's hit volume.

**From a DAW.**

1. Compose in the DAW with the song's audio lined up. Export **one** `.mid` for the
   whole song, whatever its BPM changes.
2. File › Import MIDI…, the palette, or drop the `.mid` on the window. The **MIDI
   import** tab opens in the right dock and the notes appear as ghost hits on the
   timeline. They play with the song.
3. Nudge the offset while it plays until it lines up. Map each drum sound to a channel
   and each instrument track to a kit or SoundFont preset.
4. Import. That's one undo step, and the new hits are selected.
5. Edit in the DAW and export again. A toast says *drums.mid changed: +12 −3 notes ·
   Reload · Review*. A reload applies only what changed in the MIDI, so edits made in
   the app survive.

**An existing MIDI** (the issue mentions MIDIs found online, whose tempo map may not
match the song): use *Map timing* (§12.10), which lays the MIDI's beats onto the map's
red lines from an anchor. The user's old per-BPM files can be imported one by one,
each at its own anchor, each as its own link.

### 12.3 Instrument channels (D-96)

- `Channel` gets a **kind**: `sample` (today's channels, the default) or `instrument`.
- **A new instrument channel starts on Soft hitwhistle** (the user's answer to OQ-13),
  whether it comes from a kit drop, a SoundFont preset or a MIDI track. The slot can
  be changed like any channel's, and a saved program map (§12.9) can give one.
- An instrument channel keeps everything a channel has (name, colour, slot, volume,
  mute, solo, priority by row order) and adds:
  - `instrument`: the sound source (§12.6).
  - `notes`: `Note { time: Ms, key: u8, length: Ms, volume: f32 }`, sorted by time,
    then key. `key` is a MIDI note number (0–127, 60 = middle C). `length` is at least
    1 ms. `volume` is linear 0–1.
- **Moments.** An instrument channel's `events` holds the distinct note start times
  and is kept equal to them by every core edit. A debug assertion and a test check
  it. Projection, overrides, the issue list, hit flashes, box select, moving, copy and
  paste all keep working on times without changes. *Why:* every one of those reads
  `events`, and a parallel model would mean touching all of them.
- Edits that move or delete `events` on an instrument channel move or delete that
  moment's notes with them. `MoveEvents` across channels can't move instrument
  moments onto a sample channel or the other way; it refuses with an error, which the
  UI shows in the hint bar.
- New `Edit` variants for notes: add, remove, move (time and key), resize, and set
  volume, all on sets of notes, so one gesture is one undo step. They also live inside
  `Batch`.
- D-13 (one sample assignment per channel) still holds for sample channels. An
  instrument channel has one **source**, which yields one sample per key.

### 12.4 Rack and timeline

- An instrument row looks like a sample row (handle, mute light, solo, knob, name
  button, slot chip), plus a small keys icon at the left of the name.
- *Add channel* is a split button: one click adds a sample channel, and its arrow
  offers an instrument from a library kit, a kit folder or a SoundFont preset
  (D-115).
- Its lane shows a **mini piano roll** instead of step pads: short dashes placed by
  pitch, spread over the channel's used key range, in the channel colour. A moment
  flashes as the playhead crosses it, like a hit.
- In the lane, all four tools act on **moments**: select, box select, drag in time,
  delete, copy and paste. Draw and Paint don't place anything there, because a moment
  has no pitch. A Draw click on empty lane, or a double-click with any tool, opens the
  piano roll scrolled to that time (D-117).
- Channel settings for an instrument channel shows the source (kit or SoundFont), the
  kit's middle-C convention and variant rule, the missing-key count, and the slot grid
  as today.

### 12.5 Piano roll (D-97)

- **Where:** its own bottom panel in the timeline's column, under the timeline, so
  their time axes line up; the full-width Mixer stays as it is (D-106 (8), which
  replaces the first plan of two tabs in one dock).
  Key **F10**, also View › Piano roll and the palette. F10 is a system key on Windows,
  but winit keeps it from opening the window menu, so it arrives as a plain key
  (checked with real key presses, D-108).
- **Which channel:** the selected instrument channel. If the selected channel is a
  sample channel, the panel says so and lists the instrument channels to pick from.
  The header shows the channel name and its source.
- **Time axis:** the same as the timeline's: same zoom, scroll, playhead, snap divisor
  and snap colours, scrolled together. The wheel follows D-42 over the note grid
  (seek, Alt zoom, Ctrl divisor). Over the keyboard column the wheel scrolls pitch. A
  vertical scrollbar sits on the right.
- **Keyboard column:** key names in the kit's convention (§12.6). Clicking a key plays
  it. Keys the source lacks are greyed out.
- **Fold:** a header switch that shows only the keys in use, plus any key holding a
  selected note. Off by default for an empty channel, on once it has notes (*Claude's
  call*).
- **Tools** (D-62, D-86), same keys 1–4:
  - Select: click selects, drag on empty space box-selects, drag a note to move it in
    time and pitch, Ctrl-click toggles.
  - Draw: click places a note with the last used length and volume (to start with, one
    beat and 100 %), drag on a note moves it, drag its right edge to resize it.
  - Paint: fills each snap step the stroke crosses, on the key row it began on.
  - Delete: deletes what it is clicked or dragged across.
  - Right-click deletes a note with every tool (D-51).
- **Keys:** Delete, Ctrl+A, Escape and Enter as on the timeline. Up/Down move the
  selection one semitone, Shift+Up/Down one octave. Ctrl+C/X/V work on notes with
  D-88's rules (paste at the snapped playhead; on this channel the pasted span
  replaces what was there). The clipboard follows the last editing surface (D-108).
  Seeking on the overview, ruler or waveform keeps notes selected, including notes
  outside the view. Picking another instrument clears the selection and keeps the
  copied notes for pasting there. Editing a timeline lane switches back to hits.
  The Edit menu and command palette follow the same target.
  Check `shortcuts.rs` for clashes before binding the arrows;
  every new shortcut must be rebindable (D-92).
- **Group selection** (OQ-10, answered yes; in v1). Chords drawn or dragged by hand
  can end up a few ms apart, and in a difficulty each note must sit within 5 ms of
  the object (D-16), so a stray note goes unheard. The command fixes that:
  - **Where:** the piano roll's right-click menu on a selection, the Edit menu while
    the piano roll has focus, and the palette. Shortcut **Ctrl+G** (*Claude's call*;
    nothing in `shortcuts.rs` uses G today), rebindable.
  - **Rule:** the same as import grouping (§12.11). `zip_events` over the selected
    notes, in time order (they're all on one channel), with the project's
    `export.grouping_leniency_ms`. A group takes its first note's time, each note
    keeps its end time, and duplicates on one key merge, keeping the larger volume and
    the longer length. Notes that aren't selected never move. Nothing is snapped.
  - **Result:** one undo step, with the selection kept. The hint bar says *Grouped 12
    notes into 4 moments* or *Nothing to group*. With fewer than two notes selected,
    the command is disabled.
  - Tests: a 12 ms rolled chord becomes one moment at its first note; notes 20 ms
    apart with a 15 ms leniency stay apart; unselected notes don't move; undo restores
    every time and length.
- **Velocity lane:** under the notes, one bar per note showing its volume as %. Drag a
  bar to set it, drag across bars to draw a line through several. Every bar answers,
  even with notes selected; grabbing one outside the selection selects its chord
  (D-113). A value bubble
  follows the pointer (D-93), and a double-click on a bar types a value.
- **Objects:** in a difficulty layer, the layer's objects show as faint vertical
  lines, and a note with no object under it is drawn hollow, the projection's
  orphaned state (§5.3). In the base layer a header field *Check against* (D-117) picks a
  difficulty to show (by default the one with the most objects; *Claude's call*),
  because the base layer is where notes are written and a note between objects in
  standard or catch is never heard.
- **Audition:** placing a note, or moving it to another key, plays it once.
- Every gesture gets an `egui_kittest` test, like §8 step 3.

### 12.6 Sound sources (D-99, D-100)

**Keysound kits.**

- **What counts as a kit:** a folder where at least 8 files, and at least 80 % of its
  audio files, are named by note (*Claude's call*). The Browser (D-45) marks it with a
  keys icon and a summary like *88 keys · A1–C9*, and a play button previews it
  (D-114).
- **Note names** (pure parsing in `hs-core`): a letter A–G in either case, an optional
  accidental (`#`, `b` or `s` for sharp), and an octave number that may be negative.
  The name may be the whole stem (`C#4`) or be separated from other words by a space,
  `_` or `-` (`Piano_C#4`). A stem that is a number 0–127 is a MIDI key (`60.wav`).
  Two files for one key: the first in natural sort order wins, with a warning.
- **Middle C.** Three conventions are common: C3, C4 or C5 = MIDI 60 (findings §13).
  The app guesses from a full 88-key set: if it spans A*n* to C*n*+8, middle C is
  C*n*+4. So A0–C8 means C4 and A1–C9 means C5. The user's own library is A1–C9,
  FL Studio's naming. If there's no full set, or the guess fails, the kit takes the
  convention that centres its keys nearest MIDI 60 (D-112), and the kit's settings
  offer *Middle C is C3 / C4 / C5* with a button to play it. The
  answer is remembered per kit in app settings. Kits named by MIDI number need no
  convention.
- **Length variants.** A folder whose subfolders are kits with the same keys (at least
  80 % overlap) is **one kit with variants**, one per subfolder. Each variant's length
  is the median duration of its files. The channel's **variant rule**:
  - *By note length*: each note uses the shortest variant at least as long as the
    note, or the longest if none is. This is the default when a kit has variants.
  - *Fixed*: one chosen variant.

- **Cut at note end** (D-107, the user's call on 2026-11-26: keysounds follow the
  piano roll or MIDI, so a kit acts as a makeshift SoundFont). On by default, per kit
  channel. A note's length is rounded up to the SoundFont length steps (125, 250, 500,
  1000, 2000, 4000 ms); when that step is shorter than the chosen variant's files, the
  note plays a cut copy: the sample up to the step, then a 60 ms fade, cached as
  `samples/rendered/kits/<kit>/<variant>/<stem>-<step>ms.wav` and made from the library
  file, or from the project's uncut copy when the library is gone. Notes longer than
  4 s, and samples already shorter than the step, play whole. The steps bound the
  files per key at 6, the same as a SoundFont preset. With cutting off, a kit note
  plays its sample to the end and length only picks the variant.
- **Missing keys.** Greyed out in the keyboard. A note on a missing key gets a warning
  mark and makes no sound. It appears in the Difficulty review issue list as *no
  sample for this key* and as an export warning (not blocking). Nothing is repitched.
- **Copying.** The library is never written to. When a note first needs a key (placed,
  imported, or after a kit swap), the session copies that one file into
  `samples/kits/<kit>/<variant>/<file>` and the channel uses the copy. Unused copies
  stay until a later cleanup command (not in v1), the same as stems kept for undo.
  *Why:* a whole kit can be hundreds of MB (32-bit float stereo, several variants),
  and copying only what's used keeps projects portable without that.
- **Library path.** The channel stores the kit's folder in the library (an app
  setting, D-45) and its middle-C and variant settings. If that folder is missing on
  another machine, the copied keys still play. A note that needs an uncopied key is
  flagged until the kit is pointed at again (channel menu › *Choose kit…*).
- **Swapping.** Dropping a kit on an instrument channel replaces its source and keeps
  its notes, as one undo step.
- **Formats.** Kit files are often 32-bit float or 32-bit integer WAVs with extra
  chunks (`smpl`, `acid`, `PEAK`, `id3`, `LIST`). Decoding them needs tests (synthetic
  files in that layout). Export converts them as D-69 says, so the user's manual
  ffmpeg step to 16-bit isn't needed. Under *Same as source*, kit keys and SoundFont
  renders that aren't 16-bit PCM are written as **16-bit PCM WAV** instead of copied,
  because that's what people expect a hitsound file to be (the user's answer to OQ-12).
  A kit key that already is 16-bit PCM WAV is copied byte for byte as D-69 says.

**SoundFonts.**

- **Library:** `rustysynth` (pure Rust, MIT; check its licence and version when
  adding). SoundFont files are an app-settings list, each checked when added, like the
  drums model (D-71). Never bundle one, and never add one to the repo (CLAUDE.md:
  synthetic fixtures only).
- **Preset:** from the MIDI track's bank and program change when imported, otherwise
  bank 0, preset 0. It can be changed in Channel settings. Presets are chosen in a
  searchable picker, which also opens right after a SoundFont is added (D-116).
- **Rendering:** note-on at a fixed **render velocity** (127 by default, per channel),
  note-off after the note's length, then the release tail until it falls below
  −60 dB, capped at 4 s past note-off. Output is 44.1 kHz stereo 32-bit float WAV in
  `samples/rendered/`. Hit volume comes from velocity as gain (D-98), not from the
  render, so velocity never doubles up and files don't multiply by velocity
  (*Claude's call*).
- **Length buckets:** a note's length is rounded up to 125, 250, 500, 1000, 2000 or
  4000 ms (longer notes use 4000), so one preset makes at most 128 × 6 files
  (*Claude's call*; MT rounds by a "roughness" power instead, findings §13).
- **Cache key:** SoundFont SHA-256, bank, preset, key, render velocity, length bucket.
  It's checked before rendering, so reloads and re-exports don't render again.
- **Where it runs:** on the worker thread with a busy state (§6). A note drawn on a new
  key plays once its render is done.

### 12.7 Hit volume from velocity (D-98)

- Import sets `note.volume = velocity / 127`. With *Scale so the loudest note is
  100 %* (an import option, **on** by default, matching MT, which stretches velocities
  so the loudest is 127), every volume is divided by the loudest volume in the import.
- Notes drawn in the app start at the last used volume (100 % at first).
- **Export uses the existing rule, with no new one:** packing already lets the loudest
  sample of a moment set the greenline volume and mixes quieter ones in at a relative
  gain, to a whole percent (D-207; `hs-core/src/packing.rs`; findings §5,
  BalanceVolumes). Each note joins its moment's package as one sample at
  `channel.volume × note.volume`.
  - A lone note costs no extra file: its volume goes on the greenline.
  - A chord with mixed volumes makes its own mix; chords share one only when their shares match.
  - The D-44 envelope still scales the greenline.
  - Greenline volume is clamped to 5–100 % as today; stable floors 5 % to 8 % (OQ-7).
- **There are no velocity layers.** Velocity never picks a different sample.
- **Drum hits from MIDI ignore velocity** (the user's answer to OQ-8, "for now").
  Sample channels keep one volume per channel and get no per-hit volume in this
  work. Don't add one unless the user asks again.

### 12.8 Export and preview

- `packing::packages_for` expands an instrument channel at a matched hit into **one
  `PackedSample` per note** of that channel at that moment. Each has the channel's
  slot, the key's file (the kit variant the rule picks, or the render) as
  `Source::File`, and the volume from §12.7.
- Notes of one channel at one moment share the slot, so they mix into that slot's
  sample. The hierarchy (D-09) then merges them with other channels as usual.
- Every distinct chord (keys, variants, gains) is a distinct mix and can need its own
  custom index. The MIDI import summary and the Export view show the custom index
  count. There's no cap (D-11).
- A sample plays to its end in osu!, so note length picks the variant, the render
  length, or the cut length of a kit key (D-107); preview plays each file to its end
  too.
- **Overlap limit** (OQ-11, verified in stable, findings §13). Replaying a file doesn't
  cut it short, but each file allows 8 simultaneous playbacks (5 for built-in skin
  defaults), and one more takes over the playback that has run longest. The preview
  mixer (`hs-audio/src/realtime_mixer.rs`) has the same limit, for D-26 parity (**built**,
  `Scheduled::max_voices`):
  - Count voices per buffer (`Arc<AudioBuffer>` identity, which is one export file).
  - At 8, the new voice replaces the one with the most frames played, stopping it on
    the frame the new one starts.
  - Skin-default sources get 5. Auditions, looped slider bodies and the song don't
    count.

  This applies to every sample, not only keysounds, so it goes in phase 1 with its
  own mixer test. The Difficulty review issue list adds *cut short: more than 8 of
  the same sample ringing* where a moment's file already has 8 voices running, since a
  hitsounder can't hear that coming (*Claude's call*).
- The base hitsound difficulty (D-95) and the base preview group moments with
  `zip_events` as today. Instrument moments are just events.
- Ranking checks and auto-fix (D-12) run on kit copies and renders like any sample.

### 12.9 MIDI import panel (D-101)

- **Opening it:** File › Import MIDI…, the palette, or dropping a `.mid`/`.midi` on
  the window. It needs an open project. Unlike the mania import (D-66), this one works
  inside the open project.
- **Where:** a third tab in the right dock, *MIDI import*, that exists only while an
  import is pending. It closes on Import or Cancel. The timeline and playback stay
  usable, so you can listen while adjusting.
- **Ghosts:** pending notes are drawn on their target lanes with a diagonal hatch in
  the channel colour (*Claude's call*; outlines and hollow ghosts already mean
  diff-only and removed hits, §5.3). Pending new channels show as dimmed rows at the
  bottom of the rack marked *new*. Pending notes **play** in the preview, which is the
  point of nudging the offset while listening.
- **Contents, top to bottom** (as planned; D-118 moved Mapping up to second place,
  folded Snap, Grouping and Velocity together, and pinned the summary's headline,
  Keep linked, Import and Cancel below the scrolling part):
  1. **File:** name, tracks, notes, tempo changes, time signatures, length, division.
  2. **Timing** (§12.10): *Absolute* or *Map timing*. Offset in ms with −10, −1, +1
     and +10 buttons (arrow keys, Shift for 10, while the field has focus) and *Align
     first note to playhead*. In map mode, also the anchor.
  3. **Snap:** on or off, tolerance (§12.10).
  4. **Grouping:** leniency (§12.11).
  5. **Velocity:** *Scale so the loudest note is 100 %*.
  6. **Mapping:** one row per source (below).
  7. **Summary:** channels to create, notes and hits, off-grid notes, chords grouped
     (with the widest spread), notes out of a kit's range, notes outside the song,
     notes on no object in the worst difficulty, and the custom index estimate.
  8. **Keep linked** (on by default, D-104), then **Import** and **Cancel**.
- **Sources (mapping rows):**
  - **Drum sources** are one row per key on MIDI channel 10, or on any track switched
    to *Drums* in its row. Each row shows the GM drum name, count and velocity range.
    Target: an existing sample channel, a new sample channel (drop a Browser sample on
    the row, or a skin slot), or *Skip*.
  - **Instrument sources** are one row per (track, MIDI channel, bank, program). Each
    row shows the track name, GM program name, note count, key range and velocity
    range. Target: an existing instrument channel, a new instrument channel (drop a
    kit on the row, or pick a SoundFont preset, defaulting to the track's program), or
    *Skip*. A row can be switched to *Drums*, which splits it into one row per key.
  - **Slots for new drum channels** (the user's convention, 2026-11-24; saved maps
    override them). Each row is one new channel per GM key, on this slot:
    | GM keys | Slot |
    |---|---|
    | 35, 36 kick | Normal hitnormal |
    | 38, 40 snare | Soft hitclap |
    | 49, 57 crash, 52 china, 55 splash | Soft hitfinish |
    | 42, 44, 46 hi-hats, 51, 53, 59 rides | Soft hitwhistle |
    | 47 low-mid tom, 48 hi-mid tom, 50 high tom | Drum hitclap |
    | 41 low floor tom, 43 high floor tom, 45 low tom | Drum hitfinish |
    | 37 side stick, 39 hand clap | Soft hitclap |
    | 54 tambourine, 56 cowbell, 70 maracas, 82 shaker (GM2) | Drum hitwhistle |
    | 75 claves, 76 hi wood block, 77 low wood block | Drum hitnormal |
    | 80 mute triangle, 81 open triangle | Soft hitwhistle |
    | 60 hi bongo, 62 mute hi conga, 63 open hi conga, 65 high timbale, 67 high agogo | Drum hitclap |
    | 61 low bongo, 64 low conga, 66 low timbale, 68 low agogo, 69 cabasa | Drum hitfinish |
    | anything else: 73/74 guiro, 78/79 cuica, 86/87 surdo (GM2), 58 vibraslap, 71/72 whistles, GM2 27–34 and 83–85, and any key not listed | Normal hitnormal (the user: "ignore … for now") |

    A new channel is named after its GM key (*Hand Clap*), and saved maps (below)
    replace any of these.
  - **Saved maps:** app settings keep named maps from a drum key to a library sample
    or skin slot and a channel name, and from a program to a kit or SoundFont preset.
    The last used map applies automatically when keys match, and *Save mapping as…*
    stores a new one. The user's DAW kit layout then carries over to the next song.
- **Commit:** creates channels, copies kit keys and renders as needed, adds the
  notes and hits, and stores the link, all as **one undo step** (`Batch`). The new
  hits and notes are selected afterwards.
- **Where it lands:** the current layer. In a difficulty layer the hits become
  overrides as paste does (D-88), only for sample channels, and the import can't stay
  linked (§12.13). Instrument sources are disabled there, with the reason shown.

### 12.10 Timing (D-102)

The pipeline, in order: **parse → convert to ms → offset → group (§12.11) → snap →
whole ms (D-32: a snapped note is truncated as stable stores an object on that tick, an
off-grid note rounds; D-171) → merge duplicates.** Times are `f64` until then.

- **Parsing** (`midly`; check its licence when adding):
  - Formats 0 and 1. Format 2 is refused with a clear error.
  - Running status is handled by the parser. A note-on with velocity 0 is a note-off.
  - Notes are paired per (track, channel, key) first in, first out.
  - A note with no note-off ends at its track's end-of-track event.
  - Tempo events from **all** tracks make one tempo map (format 1 keeps it in the
    first track, but don't rely on that). 120 BPM (500,000 µs per quarter note)
    applies before the first tempo event.
  - Division is ticks per quarter note, or SMPTE (frames per second × ticks per
    frame). SMPTE converts straight to ms, and map timing is unavailable for it.
- **Absolute (the default):** ms from the tempo map, plus the offset. One file covers
  any number of BPM changes. Unquantized songs work when the DAW project was lined up
  with the audio. Offset 0 means MIDI time 0 is song time 0. *Align first note to
  playhead* sets offset = playhead − first note.
- **Map timing:** a note's position in quarter notes (ticks ÷ PPQ) counted from an
  **anchor** goes onto the base layer's red lines. The base layer's timing comes from
  the first difficulty by file name (D-95). The anchor is a MIDI position (bar:beat,
  from the MIDI's time signatures, 1:1 by default) and a map time (the first red line
  by default; *Set to playhead* in the panel). One osu! beat is one quarter note. Green
  lines are ignored.
  - Beats count continuously through red lines. At each red line the beat count is
    rounded to the nearest whole beat when within 0.1 beat, because mappers add red
    lines on a beat to fix drift. Otherwise it keeps the fraction, and the summary
    warns *red line at 01:23.456 isn't on a beat* (*Claude's call*).
  - Positions before the anchor count backwards through the earlier red lines, or
    with the first red line's beat length before it.
  - Known limit: compound meters timed in dotted quarters don't map. Use absolute mode
    there.
- **Snap** (optional, in both modes, **on** by default with a 5 ms tolerance, range
  0–20; *Claude's call*):
  - The nearest tick of the base layer's grid over divisors 1, 2, 3, 4, 6, 8, 12 and
    16 (the timeline's `DIVISORS`) wins, if it's within the tolerance; a tie goes to
    the coarser divisor. A group (§12.11) snaps as one unit.
  - Notes further off keep their time and are counted as *off-grid*.
  - The time logic of `BeatGrid` (`snap`, `step_ms`, `bar_beat`, bar numbering,
    ticks) is now in `hs_core::grid` (**done**), so the import and the editor snap the
    same way; `BeatGrid::snap_within` is the import's snap over every divisor. The
    colours stay in the UI crate (`editor/ruler.rs`).
- **Outside the song:** notes before 0 ms or after the song's end are dropped and
  counted in the summary.
- **Duplicates after rounding:** the same sample channel and time keeps one hit. The
  same instrument channel, key and time keeps one note, with the larger volume and the
  longer length.

### 12.11 Grouping at import (D-103)

- **Why:** export already groups the base layer's hits into moments with
  `grouping_leniency_ms` (15 ms default), a port of MT's `ZipLayers` leniency
  (`hs-core/src/projection.rs`, `zip_events`). But in a real difficulty each hit is
  matched to an object separately, within the 5 ms match leniency (D-16). A
  humanized chord spread over 12 ms in the DAW would be partly **orphaned** in every
  difficulty. So grouping happens at import as well.
- **Rule:** call `zip_events` over all imported notes and hits, across every target
  channel (drums and instruments together), visited in **target-channel priority**
  (rack order after the import, new channels in mapping-table order), then time. As
  at export, a group takes the time of the **first visited note**, so the
  highest-priority channel decides. What you see after import is what export
  produces.
- **Leniency:** the field starts at the project's `export.grouping_leniency_ms`.
  Changing it affects only this import (and is stored in the link). 0 disables
  grouping.
- Existing project hits are not part of grouping and never move (*Claude's call*).
- A moved note keeps its **end time**: length = old end − group time, at least 1 ms.
- Duplicates inside a group (same sample channel; or same instrument channel and key)
  merge, keeping the larger volume and the longer length. That catches double
  triggers and flams written as two notes.
- The summary reports *38 chords grouped, widest 11 ms*, and grouped ghosts are
  marked, so an intended roll is easy to spot and the leniency can be lowered.
- **Group selection** in the piano roll applies the same rule to notes placed by hand
  (the user's answer to OQ-10: yes, in v1). See §12.5.

### 12.12 Linked MIDI and reload (D-104)

- **Stored in the project** (so undo covers it): `midi_links`, one per linked file.
  Each holds:
  - the path (relative to the project folder when inside it, else absolute, like
    `mapset_dir`) and the SHA-256 of the file as last imported;
  - every import setting: mode, offset, anchor, snap and tolerance, grouping
    leniency, velocity scaling, the mapping (source → channel id or skip, and drums
    or instrument per track);
  - `produced`: what the last import produced, sample hits as (channel, time) and
    notes as (channel, time, key, length, volume).
- **Several links** per project are fine (for example `drums.mid` and `piano.mid`).
- **Watching:** a `notify` watcher on each linked file, like the mapset watcher
  (D-20). Changes are debounced for 500 ms, since DAWs write in several steps. A file
  whose SHA-256 didn't change is ignored. A file that doesn't parse is retried on the
  next change, with a status bar warning in the meantime.
- **Never automatic:** a change shows a toast *drums.mid changed: +12 −3 notes ·
  Reload · Review*. Reload applies it; Review opens the import tab with the
  difference shown as ghosts. *Why:* an automatic edit would surprise the user
  mid-gesture and land in undo unasked.
- **Reload is a difference, not a replace.** Re-run the import with the stored
  settings to get the new result, then compare it with `produced`:
  - Gone from the MIDI: removed from the project if it's still there exactly as
    imported.
  - New in the MIDI: added, unless something is already there.
  - Same identity (channel, time, and key for notes) with a changed length or volume:
    updated if the project's copy still has the old value.
  - Anything the user moved, deleted or changed in the app is left alone. A note the
    user moved and the MIDI also moved can end up twice; the toast says *kept 3 notes
    you edited*.
- **New sources** in the changed file (a new drum key, a new track) have no mapping.
  The reload applies the rest, and the toast adds *1 new sound needs a channel ·
  Review*.
- **A deleted target channel:** its items are skipped, with a warning.
- **One undo step** per reload, including the updated link.
- **Commands:** File › Reload MIDI, *Edit link settings* (reopens the tab with the
  stored settings; applying is a reload with the new settings), and *Unlink* (keeps
  hits, drops the link). All are in the palette too. A missing file shows a status bar
  warning and the link is kept.

### 12.13 Difficulty layers

- Notes are written on the base layer. In a difficulty the piano roll shows the base
  notes and allows only **removing a moment** (a `RemoveEvent` override, D-17). Removed
  moments are drawn as hollow ghosts like removed hits (§5.3). The hint bar says
  *Notes are edited on the base layer. Here you can remove a moment for Hard only.*
  Notes dragged on the base layer stay hidden on Hard where they land, unless they
  join a moment Hard plays; a chord split by a drag stays hidden in both parts (D-120).
- `AddEvent` and `ReplaceChannel` overrides into or out of an instrument channel are
  refused in v1, because a moment carries no pitch on its own. `MuteChannel` works as
  today.
- **Linked imports go to the base layer only** (the user's answer to OQ-9). An import
  into a difficulty layer is always one-off (§12.9).

### 12.14 Code layout

| Crate | Adds |
|---|---|
| `hs-core` | `Note`, the channel kind and source types, note edits and the events invariant (`channel.rs`, `edit.rs`); expanding notes in `packing.rs`; `midi` (parsing with `midly`, tempo map, both timing modes, snap, grouping, mapping, the reload difference); `kit` (note-name parsing, middle-C guess, variant grouping and choice); the grid logic moved out of the UI |
| `hs-audio` | `soundfont` (rendering with `rustysynth`); decoding tests for 32-bit float and integer WAVs with extra chunks |
| `hs-session` | Kits in `library_folders.rs`; copying kit keys; the render cache and worker jobs; the pending import (preview schedule with ghosts); `midi_links` watching and reload; saved drum and program maps and the SoundFont list in `settings.rs` |
| `hitsounds-rs` | `editor/piano_roll.rs`; `editor/midi_import_tab.rs` (the import tab); the instrument lane in `paint_timeline.rs` and `timeline.rs`; the rack row in `channel_rack.rs`; Browser kit rows in `browser.rs`; menus, palette entries, F10, file drop; App settings sections for SoundFonts and saved maps |

`osu-format`, `hs-core` and `hs-separate` stay pure (CLAUDE.md). Parsing MIDI bytes is
pure; reading the file and walking kit folders happen in `hs-session`.

### 12.15 Project format 2 (draft, D-105)

`format_version` becomes 2. Older builds refuse it (project-format.md compatibility
rules). Format 1 files load with every channel as `"kind": "sample"`. Draft:

```jsonc
{
  "format_version": 2,
  "channels": [
    { "id": 1, "kind": "sample", "...": "as in format 1" },
    {
      "id": 9, "kind": "instrument", "name": "Piano", "color": "#4dd6c8",
      "sample_set": "soft", "hitsound": "whistle", "volume": 1.0,   // OQ-13 default
      "muted": false, "solo": false,
      "instrument": {
        "kind": "kit",
        "library_path": "<kit folder, absolute, from the library>",
        "name": "<kit name>",
        "middle_c": "c5",                      // "c3" | "c4" | "c5"; null for MIDI-number names
        "variants": [ { "name": "<subfolder>", "length_ms": 670 } ],
        "variant_rule": { "kind": "by_length" }, // or { "kind": "fixed", "variant": "<subfolder>" }
        "cut_at_note_end": true                  // D-107; true when missing
      },
      // or "instrument": { "kind": "soundfont", "path": "<sf2>", "sha256": "…",
      //                    "bank": 0, "preset": 0, "render_velocity": 127 }
      "events": [1000, 1500],                  // distinct note times, kept equal to notes (D-96)
      "notes": [ { "time": 1000, "key": 60, "length": 480, "volume": 0.8 } ]
    }
  ],
  "midi_links": [
    {
      "path": "midi/drums.mid", "sha256": "…",
      "timing": { "mode": "absolute", "offset_ms": 0.0 },
      // or { "mode": "map", "anchor_midi": "1:1", "anchor_ms": 1234.0 }
      "snap": { "enabled": true, "tolerance_ms": 5.0 },
      "grouping_leniency_ms": 15.0,
      "scale_velocity": true,
      "mapping": [
        { "source": { "track": 1, "channel": 10, "key": 36 }, "target": 1 },
        { "source": { "track": 2, "channel": 1, "bank": 0, "program": 0 }, "target": 9 },
        { "source": { "track": 1, "channel": 10, "key": 51 }, "target": null }
      ],
      "produced": [ [1, 1000], [9, 1000, 60, 480, 0.8] ]
    }
  ]
}
```

The shape is a draft: names may change when building, but every field listed is needed
by §12.6 to §12.12. Update project-format.md once it's built.

### 12.16 Build order and tests

All of it ships in one release. Within it:

1. **Core model.** Channel kind, `Note`, note edits, the events invariant, packing
   expansion, format 2 with loading of format 1. Move the grid logic into `hs-core`.
   Tests: one chord makes one package with one sample per note; gains quantise; a lone
   note sets the greenline volume; format 1 round trip; refusing `MoveEvents` between
   kinds. The preview's overlap limit (§12.8), with a mixer test: a 2 s sample
   scheduled every 200 ms keeps 8 voices and stops the oldest at the 9th; a
   skin-default source keeps 5; two different buffers don't limit each other.
2. **Sound sources.** Note-name parsing (sharps, flats, `s`, negative octaves, prefixes,
   MIDI numbers, duplicates), the middle-C guess (A0–C8, A1–C9, A−1–C7, partial sets),
   variant grouping and choice by length, kit-key copying, SoundFont rendering and the
   cache. Fixtures are **synthetic only**: generated WAVs in the 32-bit float and
   integer layouts with `smpl`, `acid` and `PEAK` chunks, and a tiny sine-wave SF2
   written by the test itself. A test with a real SoundFont is `#[ignore]`d and reads
   its path from an environment variable. Never commit the user's kits.
3. **Piano roll and instrument lanes.** kittest for every gesture in §12.5, the lane
   behaviour in §12.4, the difficulty-layer limits in §12.13. Re-run the 144 Hz frame
   budget (`fit_to_song_frame_budget`) with the piano roll open on a dense part (for
   example 5,000 notes over 60 keys) next to 30 channels.
4. **MIDI import.** Synthetic MIDI built with `midly` in the tests: tempo changes in a
   format 1 conductor track, a first tempo event after tick 0, SMPTE division, running
   status, velocity-0 note-offs, overlapping same-key notes, a missing note-off. Both
   timing modes, including a red line that isn't on a beat. Snap with ties and the
   tolerance. Grouping: a rolled chord becomes one moment at the time of the
   highest-priority note; a group snaps as one; duplicates merge with the larger
   volume; leniency 0 changes nothing; in a difficulty, a chord spread over 12 ms
   matches its object with nothing orphaned. Velocity scaling. Notes outside the song.
   The one-step commit and its undo.
5. **Linked reload.** The difference rules in §12.12, each as a test: removed,
   added, changed, user-moved, user-deleted, new source, deleted channel. Watcher
   debounce and an unchanged hash. Undo of a reload.
6. **Docs and QA.** Decisions, findings, architecture, project-format, README,
   `THIRD_PARTY_NOTICES.md` (`midly`, `rustysynth`), the roadmap. An on-screen pass
   with the QA hooks on synthetic MIDI and a synthetic kit. A hands-on pass with the
   user's kits and a real DAW export, done by the user.

### 12.17 Open questions

None. OQ-8 to OQ-13 were all answered or verified on 2026-11-24 (§12.18). If building
raises a new question, add it to decisions.md as OQ-14 onwards and ask the user.

### 12.18 Settled in planning (don't ask again)

| Question | Answer |
|---|---|
| Drums only first, or keysounds too? | **Both in v1** |
| One channel per pitch? | **No.** One instrument channel per instrument with a piano roll |
| Piano roll scope in v1 | **Full drawing and editing**, not only showing imported MIDI |
| Kits or SoundFonts? | **Both**, side by side |
| The user's keysound library | Must be easy to use: kits in the Browser, drag to use (D-99). The user supplies paths; none go in the docs |
| What velocity does | **Sets each note's hit volume** |
| Timing modes | **Both**: absolute from the MIDI tempo map (default) and map timing |
| After import | **Linked**, with an offer to reload when the file changes |
| Grouping leniency at import | **Yes**, the same logic as MT's `ZipLayers` leniency and the export's |
| Drum velocities from MIDI (OQ-8) | **Ignored for now**; no per-hit volume on sample channels |
| Linked imports in difficulty layers (OQ-9) | **No, base layer only** |
| *Group selection* in the piano roll (OQ-10) | **Yes, in v1** (§12.5) |
| *Same as source* for 32-bit kit files (OQ-12) | **Export what people expect**: 16-bit PCM WAV |
| Slots for new drum channels | The full table by GM key in §12.9. In short: kick Normal hitnormal; snare, side stick, clap Soft hitclap; crashes, china, splash Soft hitfinish; hats, rides, triangles Soft hitwhistle; tambourine, cowbell, maracas, shaker Drum hitwhistle; claves, wood blocks Drum hitnormal; high toms and high hand percussion Drum hitclap; low toms, low hand percussion, cabasa Drum hitfinish; everything else Normal hitnormal |
| Slot for new instrument channels (OQ-13) | **Soft hitwhistle** ("for piano make them soft-hitwhistle") |
| Does stable cut a replayed sample short? (OQ-11) | **Verified in stable: no**, up to 8 playbacks per file (5 for built-in defaults); the 9th takes over the oldest. Preview gets the same limit (§12.8) |
