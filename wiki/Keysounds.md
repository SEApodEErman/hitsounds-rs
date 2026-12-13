> **Note:** Core keysounding (kits, SoundFonts, the piano roll and linked MIDI import)
> works end to end, though the keysound workflow is still evolving and some features are
> not finished yet.

Keysounding means a hitsound that plays a note of the song: a piano chord, a synth
lead, a bass line. hitsounds-rs does this with **instrument channels**. One rack row
plays a whole instrument, however many keys it uses, and you write its notes in a
**piano roll**. The sound comes from a **keysound kit** (a folder of per-note samples)
or a **SoundFont** preset. You can draw the notes yourself or import them from a MIDI
file made in your DAW.

If you haven't made a project yet, start with [[First Project|First-Project]]:
instrument channels sit in the same rack and export the same way as sample channels.
The screenshots continue that walkthrough's practice copy of **yama - Mahi (TV Size)**
with a made-up kit, SoundFont and MIDI file.

## What you need

One of these:

- **A keysound kit**: a folder of samples named by note. The name can be the whole
  file name or a word in it: `C#4.wav`, `Db4.wav`, `Piano_C4.wav`, `piano-c4.wav`.
  A sharp can also be written `s` (`Cs4`), and octaves can be negative (`C-1`).
  Files can also be named by MIDI number (`60.wav` is middle C). A folder counts as a
  kit when at least 8 files, and at least 4 in 5 of its audio files, are named this
  way. Put kit folders under one of your **Sample folders** (**App settings**,
  **Ctrl+,** > **Setup & Libraries**) so the Browser finds them.
- **A SoundFont** (`.sf2`). Add it under **App settings** > **Setup & Libraries** >
  **SoundFonts**, or with
  **Add SoundFont…** in any SoundFont menu. hitsounds-rs doesn't include one; use any
  General MIDI SoundFont you have the right to use.

Kits can have **length variants**: a folder holding subfolders with the same notes,
such as `Piano/Short` and `Piano/Long`, is one kit whose note length picks the
variant. A kit kept in a single subfolder shows as one Browser row, such as
**Piano › Half**.

## Make an instrument channel

Any of these works:

- **From the Browser** (**F8**): select a **kit (1)**. It has a keys icon and a
  summary such as *36 keys · C3–B5 · 2 lengths*, and its **length variants (2)** are
  listed under it. Press **▶ (3)** to hear a few notes of it, then click **New
  instrument channel (4)**, or drag the kit onto **Add channel**.

  ![Browser with the Demo Keys kit selected, its Long and Short variants, the preview button and New instrument channel](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/keysounds/01-kit-in-browser.png)

- **From the rack**: click the **▾ (1)** beside **Add channel** and choose **Instrument
  from a kit (2)**, then a **kit (3)** from your library or **Choose folder… (4)**.
  **Instrument from a SoundFont** works the same way. A click on **Add channel**
  itself still adds a sample channel.

  ![Add channel's menu open on Instrument from a kit, listing Demo Keys, its variants and Choose folder](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/keysounds/02-add-instrument.png)

- **From an empty piano roll** (**F10**): it offers **New instrument from a kit**,
  **New instrument from a SoundFont** and **Import MIDI…**.
- **By importing a MIDI file**: see [Import a MIDI file](#import-a-midi-file).
- **From a keysounded map**: see [Import keysounds from a map](#import-keysounds-from-a-map).

A SoundFont menu lists your SoundFonts with their preset counts. Pick one to open the
preset list. Type in the **search field (1)** to filter by name or number (`str`,
`piano`, `48`), then click a **preset (2)** or use the arrow keys and **Enter**.

![The Choose a preset window searching for str, listing Strings and Slow Strings](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/keysounds/04-preset-picker.png)

A new instrument channel exports on **soft-hitwhistle**. Change the slot in **Channel**
(**F6**) like any channel's. Each instrument channel needs its own slot, just as two
sample channels that play together do.

### Channel settings for an instrument

**Channel** (**F6**) shows the channel's **Sound**. The numbers match the screenshot
below.

| Setting | What it does |
| --- | --- |
| **Kit**, **Keys** (1) | The kit folder and how many keys it has. **Change kit** swaps the kit and keeps your notes. |
| **Middle C** (2) | Which file name is middle C (MIDI 60): **C3**, **C4** or **C5**. Kits disagree: an 88-key set from A1 to C9 (FL Studio's naming) means C5, A0 to C8 means C4. hitsounds-rs works it out from a full piano, and otherwise picks the setting that centres the kit on middle C. **▶** plays middle C, or the kit's nearest C. Changing it moves the kit's files by octaves; your notes stay on their keys. It matters most for MIDI from a DAW. |
| **Length** (3) | For a kit with variants: **By note length** uses the shortest variant at least as long as each note, or the longest. You can also fix one variant. |
| **Cut at note end** (4) | On by default. Each note stops at its length, rounded up to 125, 250, 500, 1000, 2000 or 4000 ms, with a short fade. That keeps the number of samples per key down. Turn it off to let every note ring to the end of its sample, as osu! plays any hitsound. |
| **SoundFont**, **Preset** | For a SoundFont channel. Click **Preset** to choose another from the searchable list. |
| **Render velocity** | Every SoundFont note is rendered at this velocity. A note's own velocity sets its hit volume instead, so it never counts twice. |

**Change kit** and **SoundFont preset (5)** swap the sound and keep the notes. The
**slot (6)** is where the channel's notes go in osu!.

![Channel settings for Demo Keys: kit, keys, middle C, length rule, Cut at note end, Change kit and SoundFont preset, and the Soft Whistle slot](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/keysounds/03-instrument-settings.png)

If notes sit on keys the sound has no sample for, Channel settings says how many.
They make no sound.

## Write notes in the piano roll

Open it with **F10**, **View** > **Piano roll**, double-click an instrument channel's
lane, or click an empty spot in the lane with **Draw**. It opens under the timeline
and shares its zoom, scroll, playhead and **Snap**, so the two always line up. Drag its
top edge to make it taller.

The **keyboard (1)** on the left names keys in the kit's convention. Click a key to
hear it. Keys the sound has no sample for are greyed out, and the Draw tool's outline
turns amber over them. Use the wheel over the keyboard to scroll through the keys, and
**Fold (2)** to show only the keys in use. The **Velocity lane (3)** is under the
notes.

![The piano roll for Demo Keys: a folded keyboard, chords and a melody, Fold, and the velocity lane with an 88% value bubble](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/keysounds/06-piano-roll.png)

The tools are the timeline's, with the same keys:

| Tool | In the piano roll |
| --- | --- |
| **Select** (**1**) | Click a note to select it, **Ctrl+click** to add to the selection, drag on empty space to box-select. Drag a note to move it in time and pitch. |
| **Draw** (**2**) | Click to place a note with the last length and volume you used. Drag a note to move it, or its right edge to change its length. |
| **Paint** (**3**) | Drag along a key to place a note on every snap step. |
| **Delete** (**4**) | Click or drag across notes to delete them. |

With any tool, right-click a note to delete it. Right-click empty space for the
selection menu. Placing or moving a note plays it.

| Keys (piano roll focused) | Action |
| --- | --- |
| **Up** / **Down** | Move the selected notes a semitone |
| **Shift+Up** / **Shift+Down** | Move them an octave |
| **Ctrl+A**, **Delete**, **Esc** | Select all, delete, clear the selection |
| **Ctrl+C**, **Ctrl+X**, **Ctrl+V** | Copy, cut and paste notes. Paste starts at the snapped playhead. |
| **Enter** | Place a note at the playhead on the last key you used |
| **Ctrl+G** | Group the selected notes into moments (below) |

Every shortcut can be changed in **App settings** > **Shortcuts**.

### Velocity

The **Velocity** lane under the notes has one bar per note. A note's velocity is its
hit volume. Hover a bar to see its value, drag it to set it, or drag across several
bars to draw a line through them. Double-click a bar to type a value. With notes
selected, a drag changes the selected ones; grabbing a bar outside the selection
selects its chord instead.

### Chords and objects

A hitsound plays only where an object (a circle or a slider edge) lands. Notes are
written once, on **Base**, and every difficulty plays the ones that fall on its
objects.

- **Check against (1)** in the header shows a difficulty's objects as faint lines. A
  note drawn **hollow (2)** has no object under it, so that difficulty never plays it.
  The **legend (3)** beside it is a reminder.

  ![Check against set to Take's Normal: the first notes are hollow because that difficulty has no objects there](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/keysounds/07-check-against.png)

- A chord played a few milliseconds apart can land partly off an object. Select the
  notes and press **Ctrl+G** (*Group selected notes into moments*). Notes within the
  project's grouping leniency move to the time of the first one and keep their end.
- On a **difficulty tab (1)**, you can only remove a moment for that difficulty:
  **Delete** tool or right-click. The **header tag (2)** and the **strip (3)** at the
  bottom of the piano roll say so.

  ![The Insane tab with the piano roll open: the Insane tag in its header and the strip saying notes are edited on the base layer](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/keysounds/09-difficulty-layer.png)


On the timeline, an instrument lane shows its notes as short dashes. A **moment** (all
the notes that start together) can be selected, moved in time, copied and deleted
there like a hit.

## Import a MIDI file

Compose in your DAW with the song lined up, then export **one** `.mid` for the whole
song. Tempo changes are fine. In hitsounds-rs, choose **File** > **Import MIDI…**, or
drop the file on the window. The **MIDI import** tab opens on the right. The notes
appear on the timeline as hatched ghosts, and they play with the song, so you can
check the import before you commit it.

1. **File** shows what's in it: tracks, notes, tempo changes and length.
2. **Mapping** has one row per drum sound and one per instrument track:
   - A **drum row** (each key on MIDI channel 10) becomes a new sample channel on a
     default slot: kick on normal-hitnormal, snare and claps on soft-hitclap, crashes
     on soft-hitfinish, hi-hats and rides on soft-hitwhistle, toms on the drum set.
     Change the slot on the row, map it to an existing channel, or choose **Skip**.
     Drop a Browser sample on a row to make its channel play that sample.
   - An **instrument row** becomes an instrument channel. Give it a sound with
     **Kit** or **SoundFont** (or drop a kit on the row). A SoundFont's preset list
     shows the track's own program first. **Treat this track as drums** splits a
     track into one row per key.
   - **Save as** stores the mapping by name. The next import starts from the last
     mapping you used, so your DAW's kit layout carries over.
3. **Timing**: **Absolute** uses the MIDI's own tempo map, for a DAW project lined up
   with the song. Play the song and nudge **Offset** until the ghosts line up (the
   arrow keys nudge by 1 ms while the field has focus, with Shift by 10), or use
   **Align first note to playhead**. **Map timing** lays the MIDI's beats onto the
   map's red lines from an anchor, for a MIDI that wasn't made against this song.
4. **Snap, grouping and velocity** (folded away, the defaults suit most imports):
   snap notes within a few ms of the beat grid, group notes played close together
   into one moment, and scale velocities so the loudest note is 100 %. Drum hits keep
   their channel's volume.
5. The summary and **Import** stay pinned at the bottom. **Summary**, at the end of
   the tab, lists what will be created and anything to check: notes off the grid,
   notes outside the song, keys a kit has no sample for, moments on no object, and
   how many custom indices the export will need.
6. Click **Import**. It's one undo step, and the new hits and notes are selected.

In the screenshot, the **ghost notes (1)** sit on the Demo Keys lane. In the
**Mapping (2)**, the kick and snare rows go to the existing **kick** and **snare**
channels and the Keys track to **Demo Keys**. **Offset (3)** is 0 because the MIDI was
made against the song. **Import (4)** stays at the bottom however far you scroll.

![The MIDI import tab: kick, snare and Keys rows mapped to existing channels, hatched ghost notes on the Demo Keys lane, Offset and Import](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/keysounds/05-midi-import.png)

### Keep the MIDI linked

With **Keep linked** on (the default), the project remembers the file and its
settings. When you export it again from your DAW, a message says what changed and
offers **Reload (1)** and **Review (2)**.

![A message reading mahi-keys.mid changed: +2 -0, with Reload and Review buttons](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/keysounds/08-linked-reload.png)

A reload applies only what changed in the file: notes you moved, deleted or edited in
hitsounds-rs stay as they are. **Review** shows the changes as ghosts first, and lets
you map any new sounds.

**File** > **Reload MIDI** reloads by hand. **File** > **Linked MIDI** has **Edit link
settings…** and **Unlink** for each file. Imports into a difficulty tab are one-off
and can't stay linked; link from **Base**.

## Import keysounds from a map

A keysounded map plays its notes through custom samples, often one per key. **File** >
**Import hitsounds from a difficulty…** (or **New project from a hitsounded
difficulty…**, or dropping the `.osu` on the window) reads them back. When one slot
plays at least six different pitched sounds, the import treats them as a kit: it folds
them into an **instrument channel** with a piano roll, one note per hit, instead of one
sample channel per key. Drums and other unpitched sounds stay sample channels.

![The Import tab with Group detected keysounds into piano roll on, a Keysounds card with 8 keys C4–C5 and 54 notes, ghost notes on its lane, and 54 of 54 hits rebuild exactly](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/keysounds/10-import-fold.png)

1. **Group detected keysounds into piano roll (1)** is on by default; the count is how
   many sounds it found. Untick it to import every key as its own sample channel.
2. Each folded instrument gets a **card (2)** with its key count, range and notes. Press
   **▶** to hear its keys, untick it to leave it out, and use the arrows to move it in
   the rack order like any other row.
3. **Unfold (3)** splits one instrument back into sample rows.
4. Its **notes (4)** show as ghosts on the lane until you import. Read the
   **Summary (5)**: every hit should rebuild exactly, as with any import.
5. Click **Import**. The kit's keys are copied into the project (`samples\kits\`), and
   one **Ctrl+Z** undoes the whole import. Double-click the instrument's lane to open
   the piano roll.

A few things to know:

- Keys that sound at the same moment on one slot become up to four instrument layers.
  A pitched sound that shares its pitch with another, or belongs to a group too small
  to fold, stays a sample row, so no audio is lost; the tab says how many.
- Folded instruments import to **Base** only. To bring in one difficulty's own
  keysounds as overrides, unfold them first.

## Export and review

- Each note joins its moment's sample like any hit. A chord becomes one mixed sample,
  and the loudest note sets the greenline volume. Every different chord can need its
  own custom index, so keysounded maps use more indices.
- Only the kit keys you use are copied into the project (`samples\kits\`), without the
  silence at their start and end (WAV and OGG keys), and SoundFont notes are rendered
  once into `samples\rendered\`. Under **Same as source**,
  32-bit kit files and renders are written as 16-bit PCM WAV.
- osu!stable plays at most 8 copies of one sample at a time (5 for its built-in
  defaults); one more takes over the oldest. The preview does the same, and
  **Review** (**F7**) lists **Cut short** where that happens. Shorter notes (with
  **Cut at note end**) ring less.
- **Review** also lists **No sample for this key**, and Export warns about notes that
  make no sound.

## If something sounds wrong

- **Every key is grey, or the notes are silent.** The kit's **Middle C** may be off,
  so its files sit on other keys than you expect. Try the other settings in
  **Channel** and press **▶**. Check that the kit's folder still exists; copied keys
  keep playing, but a note on a new key needs the kit again (**Change kit**).
- **A kit doesn't show in the Browser.** Its files need note names (see [What you
  need](#what-you-need)), and its folder must be under a **Sample folder**. Use the
  refresh button at the top of the Browser after adding files in Explorer. Files you
  drop or paste into the Browser show up at once.
- **A chord only partly plays on a difficulty.** Some notes are off the object.
  Select them and press **Ctrl+G**, or raise the import's grouping leniency.
- **The imported notes are early or late.** Nudge **Offset** while the song plays.
  If the MIDI wasn't made against this song, use **Map timing**.
- **A long note is cut short in osu!.** With **Cut at note end** on, notes longer than
  4 s play their sample whole, and shorter samples can't ring longer than they are.
