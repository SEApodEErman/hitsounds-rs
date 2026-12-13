Build one hitsound arrangement on **Base**, check it on your mapset's top difficulties,
then write it into the mapset and play it in osu!stable. The screenshots use a practice
copy of **yama - Mahi (TV Size)** mapped by Amami Yuu. **Extreme** is the rhythm reference
and **Insane** is the second difficulty. The example follows the first phrase so you can
see each step clearly. Use the same process through the rest of your song.

This guide uses the default shortcuts. **F1** opens the app's shortcut and gesture list,
and its **How it works** tab sums up the ideas this guide uses.

## 1. Create the project

1. Follow [[Setting Up|Setting-Up]] to configure your osu!stable **Songs** folder and
   skin samples. Add the folder with your own hitsound samples under **App settings**
   (**Ctrl+,**) > **Setup & Libraries** > **Sample folders** so they appear in the
   Browser.
2. For a first run, copy the whole mapset folder, including the song and any assets it
   needs. Give the copy a distinct folder name. In the example, the copy also has
   **[wiki practice]** in the song title, which makes it easy to find in osu!stable.
3. Choose **New project from mapset** (**Ctrl+N**). Use the **search field (1)** to find
   the **mapset row (2)** by title, artist, mapper, difficulty or set ID. Use **Browse
   for a folder… (3)** to pick a practice folder outside the configured Songs folder.
4. Select the mapset and click **Create project (4)**. Choose where to save the
   `.hsproj` folder if the app asks. Keep it separate from the mapset folder.

![New project picker with markers on the search box, practice mapset, Browse for a folder and Create project](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/01-create-project.png)

Some mapsets have more than one song file, for example a rate-changed or practice
difficulty such as `[Extreme 0.9x]`. Then **Choose song audio** opens before the
project is made. It lists each audio file and the difficulties that use it, with the
one most difficulties use picked. **Base** plays that song and uses its difficulties'
timing, bookmarks and Kiai. A difficulty tab still plays its own song. Change the choice
later under **File** > **Project settings** > **Song audio**. A drum stem belongs to
the chosen song, so it's off on a difficulty with another one.

![Choose song audio, with audio.mp3 used by four difficulties picked and audio 0.9x.mp3 used by Extreme 0.9x](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/12-choose-song-audio.png)

The `.hsproj` holds your channels, placed hits and difficulty edits. The mapset folder
holds the song and playable `.osu` files. You can check which mapset the project points
to in **File** > **Project settings**. Use **File** > **Open recent** when you come back.

## 2. Add your channels

A new project starts with an empty timeline and a **Start building hitsounds** card in
the middle of it:

- **Add starter drum kit** adds four channels in one step (one **Ctrl+Z** undoes it):
  **Kick** on Drum / Normal, **Snare** on Normal / Clap, **Hat** on Soft / Whistle and
  **Finish** on Soft / Finish. They play your skin's samples until you drop your own
  onto them. It's also under **Edit** and the **▾** beside **Add channel**.
- **Add blank channel** adds one empty sample channel.
- **Import hitsounds…** and **Import MIDI…** start from an existing difficulty or a MIDI
  file; see [If something sounds wrong](#if-something-sounds-wrong) and [[Keysounds]].

This example builds its channels from samples instead:

1. Stay on **Base**. Open the **Browser** (**F8**) and select a **sample (1)** to hear
   it. At the bottom of the Browser, click **New channel (2)** to create a row that
   plays that sample. Repeat for `kick.wav`, `snare.wav` and `hat.wav` in this example.
2. Select a **channel row (3)** and open **Channel** (**F6**). The **Hitsound in osu!
   grid (4)** assigns the sample set (row) and sound (column). The app shows the
   resulting slot below the grid. Use these assignments for the example.

   | Channel | Row | Column | Purpose |
   | --- | --- | --- | --- |
   | kick | Drum | Normal | Low accents and downbeats |
   | snare | Normal | Clap | Backbeats and sharper accents |
   | hat | Soft | Whistle | A lighter sound for the quick notes |

   A new channel made from a sample guesses its slot from the words in the file name,
   or else its folder's name (`Kick_01`, `HiHat Open` and `snare-tight` all count), so
   these three land on the right slots by themselves:

   | Name has the word | Slot |
   | --- | --- |
   | `kick`, `bd`, `bassdrum` | Drum / Normal |
   | `snare`, `sd`, `clap`, `rim`, `snap` | Normal / Clap |
   | `hat`, `hh`, `ride`, `shaker`, `tamb`, `bell`, `cowbell`, `tick` | Soft / Whistle |
   | `crash`, `cymbal`, `finish`, `splash`, `china`, `reverse`, `gong` | Soft / Finish |
   | anything else | Normal / Normal |

   It's only a first guess: check the grid and change it if the sound belongs
   elsewhere. Swapping the sample on an existing channel never changes its slot.

   Small coloured dots in a grid cell mark slots other channels already use. Hover a
   cell to see **Also used by:** and their names. When the rack is narrow, each row
   shows its slot as a short pill, such as **D·N** for Drum / Normal; click it to
   change the slot there.

3. To change the sample on an existing channel, select the row and double-click a
   file in the Browser, or drag the file onto the row. **Choose file…** in **Channel**
   also works. Use **Add channel (5)** below the rack when starting with a skin sample.
   The **▾** beside it adds an instrument channel for keysounds instead; see
   [[Keysounds]]. Double-click a channel name in the rack to rename it.
4. Samples can also come straight from Explorer. Drop a file on a channel row to load
   it, or drop several on **Add channel** to make a channel for each. To add files to
   your library, drop them on a folder in the Browser, or copy them in Explorer and
   press **Ctrl+V** with the pointer over the Browser. They go into the folder you
   clicked last. Nothing in the folder is ever replaced: a taken name gets ` (2)`.

   A sample loaded onto a channel is copied into the project without the silence at its
   start and end (anything 60 dB quieter than its loudest point), so a hit sounds right
   on its tick. A message says what was cut, such as `Loaded kick.wav (trimmed 14 ms
   start, 120 ms tail)`. The file in your library is never changed. For a sound whose
   quiet start or tail matters, right-click the channel and pick **Choose again without
   trimming…**.

![Browser with a selected sample and New channel button, a three-channel rack, and the hat's Soft Whistle slot in Channel settings](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/02-add-channels.png)

Give sounds that need to play together different columns in the slot grid. When
channels compete for the same sound, the higher row has priority. Use the handle at
the left of a row to reorder it.

### Organize a bigger rack

Each row is tinted in its channel's colour, in the rack and on the Mixer, so channels
are easy to tell apart. As the rack grows:

- **Groups (1, 2).** Right-click a channel and pick **Put in new group**, then type the
  group's name. Drag more channels onto the group's header to add them; a line and a
  **Drop to join** hint show where a channel will land. Click the header to collapse
  the group (**Collapse all groups** and **Expand all groups** are in **View** and the
  command palette). A collapsed group keeps one band in the lanes with a tick for each
  hit, and double-clicking the band expands it. Right-click the header to rename or
  ungroup it. Groups only hide rows: collapsed channels still play and export, and the
  row order still decides priority, so dragging a group moves all its channels together.
- **Row height (3).** Drag a row's bottom edge to make it taller, for a channel you edit
  a lot. Double-click the edge, or pick **Reset row height** in the channel's menu, to
  go back. **View** > **Reset all row heights** resets every row.

![The rack with a Drums group, a taller kick row, a collapsed Cymbals group, and the hat on Drum Whistle set to Mix in under On shared hits](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/09-groups-and-shared-hits.png)

### Choose what a channel does on shared hits

**On shared hits (4)**, in **Channel**, says what a channel does at a moment where a
higher row also plays:

- **Keep** is the usual merge: it adds its own hitsound.
- **Drop** leaves it out there, and plays only where it's alone.
- **Mix in** bakes its sound into the highest channel's custom sample, so it adds no
  hitsound of its own there.

Mix in is for a map that should also sound right to players who turn beatmap hitsounds
off. In the example the hat is on Drum / Whistle with **Mix in**: under a kick or snare
it rides inside their sample, and it whistles only where it is alone, so nobody hears a
stray skin whistle on every snare. Mixing can need more custom sample indices, and
**Channel** shows how many under the switch. The top channel has nothing above it, so
its switch is off.

A channel on Drop or Mix in shows a **badge (5)** by its name, in the rack and on its
Mixer strip. In the lane, dropped hits are dimmed, and mixed hits get a **cap (6)** in
the colour of the channel they ride in.

### Repeat a groove with pattern clips

When the same groove comes back across the song, make it a pattern once. On **Base**,
select its hits (drag a box over them in **Select**), then pick **Edit** > **Make
pattern from selection** (also in the command palette, and on the right-click menu of
empty lane space). **Edit** > **New pattern…** starts an empty 4-beat pattern at the
playhead instead.

A **Clips** strip appears above the lanes with a **clip (1)** where the hits were. Each
pattern has its own colour, and selecting a clip highlights the other clips of the same
pattern.

- Drag a clip to move it. Drag its **right end (2)** to repeat the pattern for longer.
- Right-click a clip for **Duplicate right after**, **Make unique** (gives this clip its
  own copy of the pattern), **Convert to hits** (removes the clip and keeps its hits)
  and **Delete clip**. **Delete** also removes the selected clip.
- Right-click empty strip space to place a pattern there. Patterns not placed yet are
  listed there too, to edit or delete.
- Where two clips overlap, both are marked and their hits mix.

Double-click a clip to open its pattern. Click or drag across the **step cells (3)** to
add hits (you hear each one), and right-click a cell to remove its hit. If some steps
sit on a finer snap than the grid shows, a note says so. Change **Length** and **Snap**
above the grid. Every clip of the pattern changes at once, and the editor says how many
**clips (4)** use it. **Escape** closes it.

![The Clips strip with two clips of Pattern 1, the second stretched, and the pattern editor with kick, snare and hat steps](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/10-pattern-clips.png)

A clip's hits are ordinary hits on the channels, so difficulties, overrides and export
treat them like any other. To save room on a small window, untick **View** > **Show the
Clips strip**.

## 3. Use the top difficulty to build Base

### Find the rhythm

1. Click **Extreme (1)**, or your own top difficulty. The **Objects lane (2)** appears
   above the channel rows. It shows the moments that can trigger a hitsound on that
   chart. Click a mark in the lane to seek to it. In a blank project, press **N** from
   the start to jump to the first Empty object. Here it is at **00:09.022 (3)**.
2. Press **Space** to listen and pause. Choose a slower **Speed** if the phrase is
   quick. Use the waveform and the closest drum attack to pick the accents you want
   to reinforce. After adding a drum stem, switch between **Song** and **Stem** with
   **T**. With no stem yet, clicking **Stem** offers to separate the drums from the song
   or import a stem. See [[Drum Separation|Drum-Separation]].
3. Click **Base** and keep the playhead at the same phrase. Use **Alt+wheel** over the
   phrase to zoom until you can see the step pads. Click the ruler to seek. Use the
   wheel over the timeline, or **Left** and **Right**, to step by snap when paused
   (hold **Shift** for four snaps). The **Snap** dropdown or **Ctrl+wheel** changes the
   divisor. The example uses **1/4**.
4. On **Base**, the **Guide** row above the channels keeps showing one difficulty's
   objects, read-only, so you can place hits against them without switching tabs. It
   starts on the difficulty with the most objects. Pick another, or **Off**, in the
   dropdown at the start of the row. Click a mark to seek to it.

![Extreme as the reference difficulty, with the Objects lane and playhead at the opening note, 00:09.022](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/03-read-top-difficulty.png)

### Find your way around the song

The ruler shows what you set up in the osu! editor:

- **Bookmarks** are blue ticks along the top of the ruler. Hover one to see its time and
  click it to seek. **[** and **]** step to the previous and next bookmark (also in
  **Tools**).
- **Kiai time** tints the ruler gold.
- **Tempo changes** show their BPM next to the bar number, where there's room.

On **Base** these follow the difficulty the Guide row shows.

The bar along the bottom of the timeline is the whole song, like the progress bar in
osu!'s editor. Click or drag anywhere on it to move the playhead there; the lanes
follow, so **Space** plays from where you let go. It shows the same bookmarks and Kiai
time, and an outline marks the part of the song on screen. Click a bookmark's tick to
land on it exactly.

To jump to a time, click the timecode in the toolbar and type, then press **Enter**
(**Esc** cancels). It takes:

- a time: `01:23.456`, or osu!'s own `01:23:456`;
- an osu! editor timestamp pasted with its selection, such as `00:11:272 (1,2) -`;
- milliseconds: `11272` or `11272ms`;
- a bar and beat with a `b` in front: `b34:2`, or `b34` for its first beat.

### Place and listen

1. Check that **Base (1)** is highlighted and set **Snap** to 1/4. Pick **Draw (2)** or
   press **2**. Click a step on the kick row for each low accent, then add the snare
   on its own row. You can stack both on a step, as at **00:09.922 (3)**.
2. Pick **Paint (4)** or press **3** and drag across the hat row from **00:11.272**
   to **00:11.422 (5)**. At 1/4 snap this puts a hat on each of the three quick notes.
   Listen to the phrase from just before the first kick.

   | Channel | Example hits |
   | --- | --- |
   | kick | `00:09.022`, `00:09.472`, `00:09.922`, `00:10.222`, `00:10.672`, `00:10.972`, `00:11.422` |
   | snare | `00:09.322`, `00:09.772`, `00:09.922`, `00:10.072`, `00:10.522`, `00:11.122` |
   | hat | `00:11.272`, `00:11.347`, `00:11.422` |

![Base showing a layered kick and snare at 00:09.922 and three adjacent hat hits at 1/4 snap](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/04-build-base.png)

Use **Select** (**1**) to box-select a phrase and drag selected hits in time or to
another channel. In **Draw**, you can drag a hit to move it and right-click it to
delete it. Use **Delete** (**4**) to remove several hits in a stroke. **Ctrl+Z** undoes
an edit. **Ctrl+C**, **Ctrl+X** and **Ctrl+V** copy, cut and paste selected hits. Paste
starts at the snapped playhead and replaces the hits in that span on the copied
channels. Use it when the same pattern returns, then listen through the join.

Work through the song one section at a time. Use the top difficulty again if you lose
where a rhythm is mapped. **Ctrl+S** saves your work to the project.

## 4. Check each difficulty

### Listen to Extreme first

1. Select **Extreme (1)** and open **Review** (**F7**). Listen to the same phrase on
   this tab to hear the sounds as projected onto Extreme's objects.
2. Read **How the base layer lands here (2)** and scan the **Objects lane (3)**. Click
   an entry in **Issues (4)** to jump to that time. Use **N** and **Shift+N** for the
   next and previous issues. The counts cover the whole difficulty, including sections
   you have yet to hitsound. Click the **Empty**, **Fallback**, **Orphaned** or **Custom
   ticks** count to show only that kind in Issues, and click it again to show all.
3. If the same musical accent needs fixing across difficulties, go back to **Base**.
   Keep the difficulty tab open for an edit that belongs to this chart.

![Extreme's Difficulty review with projected objects, Matched and Empty counts, and issues to jump to](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/05-review-extreme.png)

| Review status | What you hear or what to check |
| --- | --- |
| Matched | One or more placed sounds land at an object or slider edge. |
| Empty | The object plays its default hitnormal. Leave it if that fits, add a hit, or set a fallback. Direct export can clear old additions from these moments. |
| Fallback | A configured channel fills an object where no placed hit landed. Set it under **File** > **Project settings** > **Fallback channel**, or for one difficulty under **Rules for this difficulty** > **Empty objects**. |
| Orphaned | A placed hit has nowhere to play on this chart. Check the Objects lane before moving it. It may already land correctly on another difficulty. |
| Muted ends / Custom ticks | These reflect the difficulty's slider rules. Check slider heads, repeats and tails as you listen. |
| Sets merged | Shown only with **App settings** > **Editor & Audio** > **Sample set merges** > **Show where sample sets merge** on. Channels of different sample sets play together, so the higher channel's set wins. Hover the issue to see which channels were merged. The merged channels also get an amber mark on their rack row, and their merged hits an amber bar underneath. |

### Make one edit on Insane

1. Select **Insane (1)** and replay the phrase. Compare the object marks and the sounds
   that carry over.
2. In **Issues (2)** click **00:11.572 Empty**. This moves the playhead to the circle
   in the Objects lane. Select the **hat** channel and right-click that **object (3)**.
3. Choose **Add hat here (4)**. The Empty entry disappears and the object becomes
   Matched. The menu places the hit at the object's exact time, which also works for
   an edge that falls between snap points. Switch back to Extreme to confirm that its
   object at this time is still marked Empty.

![Insane's selected Empty issue at 00:11.572 and the object's right-click menu with Add hat here](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/06-edit-insane.png)

If a hit sits just beside an object, check its timestamp and the difficulty's **Match
within** setting. Start with the default **5.0 ms**. Correct the snap or use the object
menu for one exact edit. Increase the window carefully and listen to the closest notes
to make sure a hit has landed where you intended.

For custom slider body and tick sounds, set project-wide defaults under **File** >
**Project settings** > **Slider sounds**. To give an individual slider its own
`sliderslide` or `sliderwhistle`, click its body in the **Objects** lane on that
difficulty tab (or drag a sample from the Browser directly onto the slider body). Save
the project after the review.

## 5. Balance the levels

1. Open **Mixer (1)** (**F9**). Set the **Listening faders (2)** so you can hear the song
   and the added hitsounds clearly. **Master**, **Music**, **Effects**, **Mute** and
   **Solo** are for preview. Click a listening percentage to type a value.
2. Use the **channel faders (3)** to set the exported balance. Start with the kick as
   the strongest layer and lower the hat so the three fast notes stay light. Audition
   both difficulties with the song on, especially where two sounds land together.
3. For a section that needs an overall level change, use the **Hit volume lane (4)**.
   **Ctrl+click** to add a point, drag to move it, double-click to type its value and
   right-click to delete it. A new curve holds each value until the next point (a step).
   Right-click a segment of the curve, or click the point it starts at, to switch it
   between a step and a ramp. To add points with a plain click, turn it on in **App
   settings** > **Editor & Audio** > **Hit volume lane**. Edit the curve on **Base** to share it across
   difficulties. Editing it on a difficulty creates a curve for that tab. Use **Use
   shared** to go back to the Base curve.

![Mixer showing the Listening controls, three channel faders, and the Hit volume lane above the grid](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/07-balance-levels.png)

osu! uses one greenline volume at a hit. hitsounds-rs scales the loudest channel at
that moment by the Hit volume curve and packs the other layers at their relative
levels. Check the result with the same song section in osu!stable after export.

### Give one channel a volume curve

To change one channel's level over the song, select it and click **Volume curve**
in **Channel**, under the Volume fader (or **Edit** > **Edit volume curve of the
selected channel**). The Hit volume lane turns into that channel's **curve (2)**, in
its colour, with the same mouse controls, and the button becomes **Done (1)**. Click
**Done** there or in the lane's label, select another channel, or press **Escape** to
go back to Hit volume. Later the button reads **Edit volume curve**.

The curve sets the channel's share inside mixes, in percent of its volume. Each new
level under a louder channel can need another custom sample index, so **Channel** shows
the **cost (3)**, such as `+2 custom indices (2 → 4)`. The greenline volume still
follows Hit volume. A channel with a curve shows a **badge (4)** by its name; the bin
button beside **Done** removes the curve.

![The hat's volume curve on the Hit volume lane, stepping from 100% down to 50% and back up, with the Done button and the custom index cost in Channel](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/11-volume-curve.png)

## 6. Export into the mapset

1. Verify the mapset folder in **File** > **Project settings**. Save and close that
   mapset in the osu! editor before writing so it reloads the new files on the next
   open. If you changed objects or timing in osu!, let hitsounds-rs refresh and check
   the affected section again first.
2. Save the project and open **Export** (**Ctrl+E**). Under **Where to write (1)**
   choose **Into the mapset**. Under **What to export (2)** tick **Extreme** and
   **Insane** only for this pass. The preview rebuilds when you change the selection.
3. Read the counts for each selected difficulty. Expand any **Warnings** and review
   **Generated samples**. Use **Compare .osu (3)** to inspect the changes to hits and
   timing points before writing. An **Export blocked** message needs attention before
   the write button is available.
4. Click **Back up and write 2 difficulties (4)**. Wait for **Export complete** and
   check the reported **Output folder** and **Backup folder**. **Open output folder**
   shows the written files in Explorer. The backup of replaced files is under
   `<project>.hsproj\backups\`, and you can roll back to it directly with **Restore this
   backup…** or later from **Backups** in the Export view. If osu!stable is open, press
   **F5** at song select so it reloads the mapset.

![Export preview with Into the mapset selected, Extreme and Insane checked, Compare .osu, and the backup-and-write button](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/08-export.png)

**Hitsound-only copies** puts separate `.osu` files and their samples under
`<project>.hsproj\exports\hitsound-only\`. Use it to inspect an export outside the
mapset. **Base hitsounds only** writes a separate circle-based
**Hitsounds (base layer)** difficulty to the chosen destination for Mapping Tools'
Hitsound Copier. Untick every difficulty under **What to export** to write it alone;
any difficulty left ticked is written as well. Rarely changed
options (sample file type, indices, mixing, cleanup) sit under **Advanced options**,
which stays closed and summarizes anything you changed. Two of them, **Lone additions**
and **Slider sounds**, belong to the project: their **Configure…** button opens
**Project settings**, and the preview rebuilds when you change them there.

## 7. Verify in osu!stable

1. Open the exported mapset in osu!stable. If you worked outside the game's Songs
   folder, copy the whole **Output folder** into Songs with a distinct name. If the
   copy is missing from song select or the old files are still loaded, press **F5**
   there to refresh the beatmap list.
2. Select **Extreme** and enter the osu! editor. Find the section you worked on. Use
   **Test** (**F5** inside the editor) to play it. You can use the test mode's Autoplay
   control to hear every hit while you check the timing and balance. **Ctrl+Enter**
   at song select starts the selected difficulty with Auto from the beginning. In
   the example, listen for the combined kick and snare at `00:09.922` and the three
   quick hats at `00:11.272`–`00:11.422`.
3. Repeat on **Insane**. Listen past the shared phrase for the extra hat at `00:11.572`.
   On your own mapset, check every exported difficulty and listen through transitions
   and sliders before sharing it.
4. If something needs changing, close the osu! editor, fix it in the `.hsproj`, then
   save, export and test again. To roll back the mapset to an earlier export, open
   **Export** (**Ctrl+E**) and restore a snapshot from **Backups** — it restores the
   backed-up `.osu` and sample files, removes files written by later exports, and saves
   a backup of the current files first.

For the game controls, see the [osu! editor menu](https://osu.ppy.sh/wiki/en/Client/Beatmap_editor/Menu),
[test mode](https://osu.ppy.sh/wiki/en/Client/Beatmap_editor/Test_mode) and [song select shortcuts](https://osu.ppy.sh/wiki/en/Client/Keyboard_shortcuts#song-select).

## If something sounds wrong

- **A sample is missing or silent in the editor.** Preview it in the Browser and check
  **Plays** in **Channel**. For a skin sound, confirm the matching slot file exists in
  the selected skin folder. If you edited a source sample outside the app, load the
  updated file into the channel again.
- **A hit sounds on Base and disappears on a difficulty.** Look for **Orphaned** in
  Review and confirm the chart has an object or slider edge at that time. Check the
  output of that difficulty separately before changing the shared arrangement.
- **A clap or whistle also plays a normal sound.** osu! adds a hitnormal under those
  sounds. The default is the difficulty's hitnormal when no channel supplies one.
- **The exported map sounds like the old version.** Confirm the Output folder and
  difficulty and reload the map in osu!stable. In osu!'s options, turn off **Ignore
  beatmap hitsounds** and **Use skin's sound samples** if either is on. [osu! options](https://osu.ppy.sh/wiki/en/Client/Options)
- **You want piano, synth or other melodic hitsounds.** Use an instrument channel with
  a keysound kit or a SoundFont, or import the notes from a MIDI file. See [[Keysounds]].
- **You are working with an already hitsounded map.** Use a copy or open **Hitsound-only
  copies** first. Read the warning about Empty edges and the `.osu` comparison before
  writing any original difficulty. To start from a map's existing hitsounds,
  **File** > **Import hitsounds from a difficulty…** imports them as one channel per
  sound, with merged samples taken apart. It reads standard, catch and mania hitsound
  difficulties.
