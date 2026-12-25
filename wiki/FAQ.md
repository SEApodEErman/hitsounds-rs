## General

### Which osu! versions and modes work?

osu!stable, standard and catch. osu!lazer, taiko and mania maps aren't supported, but you
can import hitsounds from a mania hitsound difficulty.

### Is it safe to use on my map?

Yes. Every changed file is backed up first, and you can restore it from **Export** >
**Backups**. The app also checks the result before writing it. To leave the mapset alone,
export **Hitsound-only copies**.

### Can I start from a map that already has hitsounds?

Yes. Use **File** > **Import hitsounds from a difficulty…**, or **New project from a
hitsounded difficulty…**. Merged samples are split back into one channel per sound.

### Does it send any data?

No. It only asks GitHub for new versions, and you can turn that off in **App settings** >
**Updates**. Crash reports stay on your computer.

### Which languages does it have?

English, Japanese, Simplified Chinese, Korean, Russian and Spanish. Change it at the top
of **App settings** (**Ctrl+,**).

### Is this an official osu! tool?

No. It's fan-made and isn't affiliated with osu! or ppy.

## Installing and updating

### My system blocks the app.

That's because builds aren't code signed. See
[[first-launch warnings|Setting-Up#first-launch-warnings]].

### Installer or portable?

Either. Both update themselves and share the same settings. The portable build must be in
a folder it can write to, so not `Program Files`.

### My project won't open in an older version.

Newer versions can change the project format. Update the app, or open an older copy of the
project. Projects saved in 1.5.0 need 1.5.0 or newer.

### How do I uninstall?

Use **Settings** > **Apps** on Windows, or delete the app. To remove your settings too,
delete the [[settings folders|Setting-Up#where-files-are-kept]].

## Projects and maps

### My Songs folder or mapset isn't found.

Choose the Songs folder in **App settings** > **Setup & Libraries**. If you moved one
mapset, open the project and pick its new folder when asked.

### I deleted a difficulty and now export is blocked.

Click **Remove from project** beside it on the Export page.

### Can I edit the map in osu! at the same time?

Yes. hitsounds-rs refreshes when you save in the osu! editor. Close the map in osu! before
you export.

### One difficulty uses a different song file.

That works. **Base** uses the song you chose, and each difficulty tab plays its own. See
[[Create the project|First-Project#1-create-the-project]].

## Hitsounding

### A difficulty has lots of "Empty" or "Orphaned" issues.

Often that's fine. **Empty** objects play a plain hitnormal, and **Orphaned** hits are
silent there because that difficulty has no object. See
[[what the counts mean|First-Project#what-the-counts-mean]].

### Can I use my own hitnormal everywhere?

Yes. In **File** > **Project settings**, set **Default hitnormal** to **Custom sample…**
and **Fallback** to **Default hitnormal**. To add it under hits that already have a
hitnormal, tick **Also layer under other hitnormals**.

### My sample is too quiet, even at 100 %.

Raise its **Gain** in **Channel** (**F6**), up to 400 %. See
[[Shape a sample|First-Project#shape-a-sample]].

### Can I repeat a groove without copying it?

Yes, with [[patterns|First-Project#repeat-a-groove-with-patterns]].

### Can I reuse my channels on another map?

Yes, with [[templates|First-Project#reuse-your-channels-with-templates]].

### My hi-hat adds a whistle to every snare.

Set the hat's **On shared hits** to **Mix in**. See
[[shared hits|First-Project#choose-what-happens-on-shared-hits]].

### Can I change slider sounds?

Yes. Set them for the whole map in **Project settings** > **Slider sounds**. For one
slider, open a difficulty and click the slider's body in the **Objects** lane.

### "Muted" slider ends still make a quiet sound.

That's an osu!stable limit: its lowest volume is about 8 %, not silence.

### Can I see where two sample sets clash?

Yes. Turn on **App settings** > **Editor & Audio** > **Show where sample sets merge**.
Clashing hits get an amber mark. The higher channel's sample set is used.

### Can I keysound or import MIDI?

Yes. See [[Keysounds]].

## Playback

### Can the timeline turn pages instead of scrolling?

Yes. Turn off **View** > **Keep the playhead in place**. To stop it from following at all,
turn off **Follow the playhead**.

### Drum separation is slow or unavailable.

It runs on your CPU and needs a model you make once. See
[[Drum Separation|Drum-Separation]].

### The app closed without warning.

Please [[report it|Reporting-Bugs]] with `crash.log`. When you open the project again,
the app offers any unsaved changes it recovered.
