## General

### Which osu! versions and modes does it support?

osu!stable, standard and catch. osu!lazer, taiko and mania maps aren't supported. You
can still import the hitsounds of a standard, catch or mania hitsound difficulty, into
a new project or the open one: see the next question.

### Can I start from a map that already has hitsounds?

Yes. **File** > **Import hitsounds from a difficulty…** (or drop the `.osu` on the
window) reads a hitsounded difficulty into the open project. **File** > **New project
from a hitsounded difficulty…** starts a project from one. Custom samples there are
often mixes: several sounds baked into one file, sometimes moved to another sample
set. The import takes them apart, so each sound becomes one channel on the slot where
it plays alone. The **Import** tab shows why each sound got its slot, lets you change
it, and checks that the channels rebuild every hit. You can also bring in custom slider
body and tick sounds, or import another difficulty as per-difficulty overrides on top of
**Base**. Keysounds you add afterwards merge with them at export, as any channel does.
A keysounded map's pitched keys fold into a piano roll instrument instead of one
channel per key: see [[Keysounds|Keysounds#import-keysounds-from-a-map]].

### Is it safe to use on my mapset?

Direct export backs up every `.osu` file and sample it changes to
`<project>.hsproj\backups\` first, and you can roll back to any backup directly from
**Export** > **Backups** (which backs up the current files before restoring). It reads
the result back and checks every hit before it writes, and blocks the export if anything
doesn't match. **Hitsound-only copies** never touches the mapset. While you edit,
unsaved changes are also saved to a recovery copy so you can restore them if the app
closes unexpectedly. Keep your own backups of maps you care about.

### Does hitsounds-rs send any data?

Only the update check: one request to GitHub Releases when the app starts, with the
app's version as the user agent. Crash reports are written to a local file and never
sent. Turn the update check off in **App settings** > **Updates**.

### Can I use hitsounds-rs in my language?

Yes, if it's English, Japanese, Simplified Chinese, Korean, Russian or Spanish. It
follows your system's display language at first. Change it any time in **App settings**
(**Ctrl+,**) with the **Language** picker at the top, or type `language` in the command
palette (**Ctrl+K**); the change applies at once. The palette also finds commands by
their English names. See [[Setting Up|Setting-Up#language]]. To add a language, open a
pull request with a new `crates/hitsounds-rs/locales/<language>.ftl`.

### Is this an official osu! tool?

No. It's a fan-made tool and isn't affiliated with osu! or ppy. Its hitsound rules
follow the osu! wiki, Mapping Tools and listening tests in osu!stable.

## Installing and updating

### Windows says "Windows protected your PC".

Builds aren't code signed. Choose **More info** > **Run anyway**. See
[[Setting Up|Setting-Up]].

### Installer or portable?

The installer puts hitsounds-rs in your user's programs folder with a Start menu
shortcut. The portable zip runs from any folder you can write to. Both update
themselves and share the same settings.

### The portable build says it can't update.

It needs to write to its own folder. Move it out of a read-only location (such as
`Program Files`), or download new versions from Releases by hand.

### An older version can't open my project.

Newer versions sometimes bump the project file format for new features (format 2 in
0.1.0-beta.2, format 3 in 1.0.0 for custom slider sounds), and earlier versions refuse to open a
newer format. Update to the latest version, or open a copy you saved before.

### How do I uninstall?

**Settings** > **Apps** > **hitsounds-rs** > **Uninstall**, or delete the portable
folder. To remove your settings, recovery copies, updates and drum model as well,
delete `%APPDATA%\dev.hitsounds-rs.app` and `%LOCALAPPDATA%\dev.hitsounds-rs.app`.

## Using it

### Where do the default hitsounds come from?

From a skin folder you choose under **App settings** > **Setup & Libraries**. The osu!
default samples can't be redistributed, so hitsounds-rs doesn't include them.

### Why doesn't my Songs folder show up?

hitsounds-rs looks for the folder of a standard osu!stable install. If you installed
osu! somewhere unusual, choose the Songs folder in **App settings** > **Setup &
Libraries**. The list refreshes each time you open it.

### I moved a mapset folder and the project can't find it.

Open the project anyway. hitsounds-rs looks the mapset up in your Songs folder by name;
if it can't find it, the mapset picker opens so you can choose the new location.

### I deleted a difficulty and now the export is blocked.

A difficulty that is missing from the mapset, or can't be read, gets a notice. If you
deleted it on purpose, remove it from the project: click **Remove from project** on
its **Difficulty** panel, or beside it on the **Export** page. Its rules and settings
go with it, and **Ctrl+Z** brings them back. If it was moved by mistake, put it back
and the project picks it up again.

### My mapset has a rate-changed difficulty with its own song.

When a mapset uses more than one audio file, hitsounds-rs asks which one the project
uses when you create it (**Choose song audio**). **Base** plays that song and uses
its timing; each difficulty tab plays its own song. Change it later under **File** >
**Project settings** > **Song audio**. See
[[First Project|First-Project#1-create-the-project]].

### A difficulty shows lots of "Orphaned" or "Empty" issues.

- **Orphaned**: a hit with no object under it in that difficulty. It doesn't play
  there. That's normal for easier difficulties with fewer objects.
- **Empty**: an object with no hit and no fallback. It plays the default hitnormal.

Set a fallback channel, adjust **Match within**, or add hits on that difficulty's tab.
Click a count in **How the base layer lands here** to list only that kind of issue.
See [[First Project|First-Project#4-check-each-difficulty]].

### How do I start a project quickly?

On an empty project, **Add starter drum kit** makes Kick, Snare, Hat and Finish
channels on the usual slots in one step. They play your skin's samples until you drop
your own onto them. A channel made from a sample also guesses its slot from the file
name, so `kick.wav` starts on Drum / Normal. See
[[First Project|First-Project#2-add-your-channels]].

### Can I repeat a drum groove without copying it everywhere?

Yes. Select the groove's hits on **Base** and pick **Edit** > **Make pattern from
selection**. It becomes a clip on the **Clips** strip that you can move, stretch to
repeat and duplicate. Editing the pattern changes every clip of it at once. See
[[First Project|First-Project#repeat-a-groove-with-pattern-clips]].

### My hi-hat adds a whistle on every snare. Can it stay inside the snare instead?

Set the hat's **On shared hits** to **Mix in** in **Channel**. Where a higher channel
plays at the same moment, its sound is baked into that channel's custom sample with
no whistle of its own, so the map also sounds right with beatmap hitsounds off.
**Drop** leaves it out there instead. See
[[First Project|First-Project#choose-what-a-channel-does-on-shared-hits]].

### How do I jump to a time, bar or bookmark?

To get somewhere quickly, click or drag the bar along the bottom of the timeline: it is
the whole song, with its bookmarks and Kiai time. To land on an exact spot, click the
timecode in the toolbar and type a time (`01:23.456`), milliseconds, a bar
and beat such as `b34:2`, or paste a timestamp from the osu! editor. **[** and **]**
step through the map's editor bookmarks, which show as blue ticks on the ruler. See
[[First Project|First-Project#find-your-way-around-the-song]].

### Can I change the keyboard shortcuts?

Yes, in **App settings** > **Shortcuts**. Type in **Search shortcuts** to find one by
name or key.

### Can I keysound, or import a MIDI file?

Yes. Instrument channels play a keysound kit or a SoundFont preset, and you write their
notes in the piano roll (**F10**) or import them with **File** > **Import MIDI…**. One
channel holds a whole instrument. See [[Keysounds]].

### My kit's keys are grey, or its notes are silent.

The kit's **Middle C** setting in **Channel** decides which file plays which key.
Try **C3**, **C4** and **C5** and press **▶** to hear middle C. See
[[Keysounds|Keysounds#if-something-sounds-wrong]].

### Some notes of a chord don't play on a difficulty.

Each note plays only if it lands on an object. Select the chord in the piano roll and
press **Ctrl+G** to group it onto one moment. Hollow notes in the piano roll are the
ones a difficulty won't play.

### Can I set custom slider slide, whistle or tick sounds?

Yes. **File** > **Project settings** > **Slider sounds** sets project-wide custom
`sliderslide`, `sliderwhistle` and `slidertick` samples (or mutes them). On a
difficulty tab, click a slider's body in the **Objects** lane to see what it plays or
assign a per-slider `sliderslide` or `sliderwhistle` override — or drag a sample from
the Browser directly onto the slider body.

### The lanes scroll under the playhead while the song plays. Can the page turn instead?

While the song plays, the playhead stays in one place and the lanes scroll under it,
as in the osu! editor. Turn off **View** > **Keep the playhead in place** to have the
playhead move across the view, which then jumps a page when it nears the edge. Turn
off **View** > **Follow the playhead** to keep the view where you put it. With reduced
motion on, the view always turns pages.

### Can I see where two sample sets clash?

When channels of different sample sets play the same kind of sound at once, the higher
channel's set wins and the others are mixed into it, as in Mapping Tools. The map
sounds as you built it. Turn on **App settings** > **Editor & Audio** > **Sample set
merges** > **Show where sample sets merge** to see them in each difficulty:

- An amber mark with a count at the end of a channel's name shows how many of its hits
  were merged into a higher channel's set. Click it to jump to the next one.
- An amber bar under a hit marks it. Hover the hit to see which set it plays in, and
  under which channel.
- The Difficulty review lists each moment as a **Sets merged** issue. Hover one to see
  which channels were merged into which set.

### Can I edit the map in osu! while hitsounds-rs is open?

Yes. hitsounds-rs watches the mapset and refreshes when you save in the osu! editor.

### Muted slider ends still make a quiet sound.

osu!stable plays a 5 % greenline at about 8 %, so "muted" ends are very quiet rather
than silent. This is a known limitation.

### Separation is slow or unavailable.

Separation runs on the CPU and takes about half the song's length on a 6-core
desktop CPU. It needs the model file you make yourself, and `onnxruntime.dll` next to
`hitsounds-rs.exe`. See [[Drum Separation|Drum-Separation]].

### The song drifts ahead of the beat markers, but not in osu!.

Before 0.1.0-beta.2, some Ogg Vorbis songs were decoded a little short, so they played
ahead of the map. Update to fix it. A drum stem separated from the old decode is
marked out of date: choose **Separate again**.

### The app closed without warning.

hitsounds-rs writes `crash.log` when it crashes. Please
[[report it|Reporting-Bugs]].
