This guide takes a map from no hitsounds to a finished export. The screenshots use a
practice copy of **yama - Mahi (TV Size)**, mapped by Amami Yuu. The numbers in brackets
match the numbers in each screenshot.

The idea: you place hits once on **Base**, and every difficulty plays the ones that land
on its objects.

## 1. Create the project

Finish [[Setting Up|Setting-Up]] first. For your first try, work on a copy of the mapset
folder.

1. Choose **New project from mapset** (**Ctrl+N**).
2. **Search (1)** for the map and **select it (2)**. If it's outside your Songs folder,
   use **Browse for a folder… (3)**.
3. Click **Create project (4)**.

![The New project window with a mapset selected](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/01-create-project.png)

If the map has more than one song file, such as a rate-changed difficulty, choose the one
**Base** should use. Each difficulty tab still plays its own song. You can change this
later in **Project settings** > **Song audio**.

![Choose song audio, listing two audio files and the difficulties that use them](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/12-choose-song-audio.png)

## 2. Add channels

A channel is one sound. The quickest start is **Add starter drum kit**, which makes Kick,
Snare, Hat and Finish from your skin's samples.

To use your own samples:

1. Open the **Browser** (**F8**) and click a **sample (1)** to hear it.
2. Click **New channel (2)**, or drop files onto **Add channel (5)**.
3. Select the **channel (3)** and check its slot under **Hitsound in osu! (4)**. The app
   guesses it from the file name, so `kick.wav` starts on Drum / Normal.

![The Browser, three channels, and the hat's Soft Whistle slot](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/02-add-channels.png)

Rows are sample sets and columns are sounds. Give sounds that play together **different
columns**. If two channels want the same column at once, the higher one wins and the
other is mixed into it. Drag a row's left edge to reorder it.

Made a setup you like? Save it as a [template](#reuse-your-channels-with-templates) and
start your next map from it.

Silence at the start and end of a sample is cut when you load it. To keep it, right-click
the channel and pick **Choose again without trimming…**.

## 3. Place hits on Base

### Find the rhythm

1. Open your **top difficulty (1)**. The **Objects lane (2)** shows everything that can
   make a sound.
2. Press **N** to jump to the first object with no hit **(3)**.
3. Listen with **Space**. Lower **Speed** if the part is fast.

![Extreme's objects, with the playhead on the first one](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/03-read-top-difficulty.png)

To hear only the drums, add a [[drum stem|Drum-Separation]] and press **T**.

### Place and listen

1. Go back to **Base (1)**. The **Guide** row keeps showing one difficulty's objects.
2. With **Draw (2)**, click a step to place a hit. Hits can stack **(3)**.
3. With **Paint (4)**, drag along a row to fill every step **(5)**.

![Base with a stacked kick and snare, and three painted hats](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/04-build-base.png)

| To do this | Use |
| --- | --- |
| Delete a hit | Right-click it |
| Select hits | **Select** (**1**), then drag a box |
| Copy and paste at the playhead | **Ctrl+C**, **Ctrl+V** |
| Step through the song | Mouse wheel, or **Left** and **Right** |
| Zoom | **Alt+wheel** |
| Change the snap | **Ctrl+wheel** |
| Jump anywhere | Click the bar at the bottom of the timeline |
| Go to a time or bar | Click the time and type `01:23.456` or `b34:2`, or paste an osu! timestamp |
| Go to a bookmark | **[** and **]** |

**F1** lists every shortcut. **Ctrl+S** saves.

## 4. Check each difficulty

1. Open a **difficulty (1)** and its **Review** (**F7**).
2. See how [your hits land **(2)**](#what-the-counts-mean) and scan the **Objects lane (3)**.
3. Click an **issue (4)** to jump to it, or press **N** and **Shift+N**.

![Extreme's review with its counts and issues](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/05-review-extreme.png)

If something is wrong everywhere, fix it on **Base**. If only one difficulty needs a
change, make it on that **difficulty's tab (1)**:

1. Click the **issue (2)**.
2. Select the channel you want, then right-click the **object (3)**.
3. Choose **Add hat here (4)**.

![Insane's right-click menu with Add hat here](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/06-edit-insane.png)

### What the counts mean

| Count | Meaning |
| --- | --- |
| Matched | Your hits land on this object. |
| Empty | No hit lands here, so it plays a plain hitnormal. Often that's fine. |
| Fallback | No hit lands here, so it plays the fallback you chose. |
| Orphaned | This hit has no object under it, so it's silent here. That's normal on easier difficulties. |
| Muted ends, Custom ticks | Slider ends and ticks changed by this difficulty's rules. |

### Choose what plain objects play

osu! always plays a hitnormal, even under a clap or whistle. To choose which one, open
**File** > **Project settings**:

- **Default hitnormal** plays under claps, whistles and finishes that have no hitnormal
  of their own. Pick a skin sound, **Silent**, or **Custom sample…** for your own file.
- **Fallback** plays on every Empty object. Set it to **Default hitnormal** or to one of
  your channels.

![Project settings with the Fallback and Default hitnormal choices](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/14-default-hitnormal.png)

**Slider sounds**, on the same page, sets custom slide, whistle and tick sounds. To change
one slider, open a difficulty and click the slider's body in the Objects lane.

## 5. Balance the levels

1. Open the **Mixer (1)** (**F9**).
2. Set the **Listening faders (2)** so you hear the song and hitsounds well. These, and
   **Mute** and **Solo**, never change the export.
3. Set each **channel fader (3)**. These are exported. Click a percentage to type it.
4. To make a section louder or quieter, **Ctrl+click** the **Hit volume lane (4)** to add
   a point, then drag it.

![The Mixer with listening levels, channel faders and the Hit volume lane](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/07-balance-levels.png)

For fine control, hold **Shift** while you drag. The mouse wheel turns a fader by 1 %.

### Shape a sample

If a sample is too quiet, too long or starts late, fix it in **Channel** (**F6**). Your
original file isn't changed.

- **Waveform (1)**: click to hear it. Drag its edges to trim and its top corner to fade
  out. Red parts are clipping.
- **Gain (2)**: up to 400 %. **Normalize** makes it as loud as it can be without clipping.
  **Soft clip** makes clipping less harsh.
- **Trim & speed (3)**: exact times, and speed with or without a pitch change.

![A snare boosted to 200 % and trimmed, with clipping shown in red](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/13-shape-sample.png)

A **Late peak** or **< 25 ms** label means the sample may break osu!'s ranking criteria.

## 6. Export

1. In osu!, save and close the map in the editor.
2. Open **Export** (**Ctrl+E**) and choose **Into the mapset (1)**.
3. Tick the **difficulties (2)** to write.
4. Read any warnings. **Compare .osu (3)** shows exactly what will change.
5. Click **Back up and write (4)**.

![The Export page with two difficulties ticked](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/08-export.png)

In osu!, press **F5** at song select to reload the map, then listen through each
difficulty.

**To undo an export**, use **Backups** on the Export page.

**Other ways to export:** **Hitsound-only copies** writes to the project folder and leaves
the mapset alone. **Base hitsounds only** writes one hitsound difficulty for Mapping
Tools' Hitsound Copier. In both, every circle starts a new combo and nothing stacks.

## Work faster

### Repeat a groove with patterns

A pattern is a groove you can place many times. Edit it once and every copy changes.

1. On **Base**, select the hits and choose **Edit** > **Make pattern from selection**. For
   an empty one, click **+** at the top of the Browser's **Patterns** tab.
2. Pick the pattern in the **Patterns list (1)** or on the **Clips strip (5)**.
3. With **Draw**, click the Clips strip to place it. With **Paint**, drag to place several.
4. Double-click a **clip (2)** to edit its **steps (3)**.

![The Patterns list, two clips on the strip, and the pattern editor](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/10-pattern-clips.png)

| To do this | Use |
| --- | --- |
| Move a clip | Drag it |
| Repeat or shorten it | Drag its right edge |
| Trim its start | Drag its left edge |
| Copy it | **Shift+drag**, or **Ctrl+B** to place a copy right after |
| Change only this copy | Right-click > **Make unique** |
| Turn it back into plain hits | Right-click > **Convert to hits** |

In the editor **(4)**, **Loop** plays the pattern, **Edit in place** lets you edit it on the
timeline, and **×2** doubles its length.

### Reuse your channels with templates

A template keeps your channels, groups and samples, so your next map starts with the same
setup. It doesn't keep hits or keysound instruments.

**To save one**, open the Browser's **Templates (1)** tab, click the **save button (2)** and
type a name. To save one group, right-click its header and choose **Save group as
template**.

**To add one**, double-click the **template (3)**. Its channels go below yours, and one undo
removes them. **Without samples (4)** adds only the channels and groups, playing your skin's
samples.

![The Templates tab with a saved template open](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/15-templates.png)

| To do this | Use |
| --- | --- |
| Hear a channel | Open the template and click the channel |
| Add one channel | Double-click it, or drag it onto the timeline |
| Rename, update or delete | Right-click the template |
| Share a template | **Open templates folder**, then send its folder. The other person puts it in theirs and clicks **Rescan templates**. |

### Organize the channels

- **Groups (1, 2)**: right-click a channel and choose **Put in new group**. Drag more
  channels in, and click the header to fold it. Folded channels still play and export.
- **Row height (3)**: drag a row's bottom edge. Double-click the edge to reset it.

![A Drums group, a folded Cymbals group, and the hat set to Mix in](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/09-groups-and-shared-hits.png)

### Choose what happens on shared hits

**On shared hits (4)**, in **Channel**, sets what a channel does when a higher one plays
at the same time:

- **Keep**: play as usual.
- **Drop**: stay silent there.
- **Mix in**: go inside the higher channel's sample. Use it when you don't want a skin
  whistle or clap to sound for players who turn beatmap hitsounds off.

The channel gets a **badge (5)**, and mixed hits get a coloured **cap (6)**.

### Change one channel over time

Select a channel and click **Volume curve** in **Channel**. The Hit volume lane now
shows **that channel's curve (2)**. Click **Done (1)** when you finish. The channel gets a
**badge (4)**.

A curve can need more custom sample indices. The **number (3)** shows how many.

![The hat's volume curve, stepping down and back up](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/first-project/11-volume-curve.png)

## If something sounds wrong

- **A sample is silent.** Check **Plays** in **Channel**. For a skin sound, check that the
  file is in your skin folder.
- **A hit plays on Base but not on a difficulty.** It's probably **Orphaned**: there's no
  object at that time.
- **A clap or whistle also plays a hitnormal.** osu! always does this. Choose which one
  under [Default hitnormal](#choose-what-plain-objects-play).
- **osu! plays the old sounds.** Press **F5** at song select. In osu!'s options, turn off
  **Ignore beatmap hitsounds** and **Use skin's sound samples**.

Next: [[Keysounds]], or start from an already hitsounded map with **File** > **Import
hitsounds from a difficulty…**.
