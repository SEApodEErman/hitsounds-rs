Keysounding means hitsounds that play the song's notes, such as a piano or synth line.
In hitsounds-rs, an **instrument channel** plays a whole instrument, and you write its
notes in a **piano roll**.

> Keysounding works from start to export, but parts of it are still being improved.

New here? Do the [[First Project|First-Project]] first. Numbers in brackets match the
screenshots.

## What you need

One of these:

- **A keysound kit**: a folder of samples named by note, such as `C4.wav`, `C#4.wav` or
  `Piano_C4.wav`. MIDI numbers (`60.wav`) work too. Put the folder inside one of your
  sample folders. It needs at least 8 note files.
- **A SoundFont** (`.sf2`): add it in **App settings** > **Setup & Libraries** >
  **SoundFonts**.

If a kit has subfolders with the same notes, such as `Short` and `Long`, the app picks
one by note length.

## Make an instrument channel

**From the Browser** (**F8**): select a **kit (1)**. Its **lengths (2)** are listed under
it. Press **▶ (3)** to hear it, then click **New instrument channel (4)**.

![A kit selected in the Browser](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/keysounds/01-kit-in-browser.png)

**From the channel list**: click **▾ (1)** beside **Add channel**, then **Instrument from
a kit (2)** and a **kit (3)** or **folder (4)**.

![The Add channel menu open on Instrument from a kit](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/keysounds/02-add-instrument.png)

**From a SoundFont**: use **Instrument from a SoundFont** in the same menu. **Search (1)**
and pick a **preset (2)**.

![Searching a SoundFont's presets for str](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/keysounds/04-preset-picker.png)

### Instrument settings

Open **Channel** (**F6**).

| Setting | What it does |
| --- | --- |
| **Kit**, **Keys** (1) | The kit and how many keys it has. |
| **Middle C** (2) | Which file name is middle C. If notes sound an octave off or are silent, try another one. **▶** plays it. |
| **Length** (3) | Choose a sample length by note, or always use one. |
| **Cut at note end** (4) | Stops each sample when its note ends. Turn it off to let notes ring. |
| **Change kit**, **SoundFont preset** (5) | Swap the sound and keep your notes. |
| **Hitsound in osu!** (6) | The osu! slot. Give each instrument its own. |

![Channel settings for a keysound kit](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/keysounds/03-instrument-settings.png)

## Write notes

Open the piano roll with **F10**, or double-click the channel's lane. Click a **key (1)** to
hear it. Greyed-out keys have no sample. **Fold (2)** shows only the keys you use.

![The piano roll with chords, a melody and the velocity lane](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/keysounds/06-piano-roll.png)

| To do this | Use |
| --- | --- |
| Place a note | **Draw** (**2**), click |
| Change its length | Drag its right edge |
| Fill every step | **Paint** (**3**), drag |
| Delete a note | Right-click it |
| Move a semitone or an octave | **Up** and **Down**, or with **Shift** |
| Change its volume | Drag its bar in the **Velocity lane (3)**, or double-click the bar to type |

### Make sure notes are heard

A note plays only where an object lands. **Check against (1)** a difficulty to see which
notes it won't play. They're drawn **hollow (2, 3)**.

![Hollow notes that Take's Normal has no objects for](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/keysounds/07-check-against.png)

If only part of a chord plays, its notes are slightly apart. Select them and press
**Ctrl+G** to line them up.

Notes are shared by every difficulty. On a **difficulty tab (1)** you can only remove
them, as the **labels (2, 3)** say.

![The Insane tab, where notes can only be removed](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/keysounds/09-difficulty-layer.png)

## Import a MIDI file

Line your DAW project up with the song and export one `.mid`. Then choose **File** >
**Import MIDI…**, or drop the file on the window.

1. The new notes show as **striped previews (1)** and play with the song.
2. In **Mapping (2)**, choose a channel for each drum sound and instrument, or **Skip**.
3. If the notes are early or late, change **Offset (3)** while the song plays. If the MIDI
   wasn't made for this song, choose **Map timing**.
4. Click **Import (4)**.

![The MIDI import tab with its mapping, offset and Import button](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/keysounds/05-midi-import.png)

Leave **Keep linked** on, and the app notices when you export the MIDI again. **Reload
(1)** applies what changed and keeps your own edits. **Review (2)** shows the changes
first.

![A message offering to reload a changed MIDI file](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/keysounds/08-linked-reload.png)

## Import keysounds from a map

**File** > **Import hitsounds from a difficulty…** reads a keysounded map. It collects
pitched sounds into one instrument instead of a channel for every key.

1. Leave **Group detected keysounds into piano roll (1)** on.
2. Check each **instrument (2)** and its **notes (4)**. **Unfold (3)** splits it back into
   separate channels.
3. Read the **Summary (5)**, then click **Import**.

![The Import tab with eight keys grouped into one instrument](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/keysounds/10-import-fold.png)

Grouped instruments import to **Base** only.

## If something sounds wrong

- **Every key is grey, or notes are silent.** Try another **Middle C** in **Channel**.
- **My kit isn't in the Browser.** Check that its files are named by note and that it's
  inside a sample folder, then press refresh.
- **Notes are cut off in osu!.** osu!stable plays one sample at most 8 times at once.
  **Review** (**F7**) lists these as **Cut short**. Shorter notes help.
- **The map has a lot of samples.** Every different chord needs its own. Fewer chords and
  fewer different velocities keep the number down.
