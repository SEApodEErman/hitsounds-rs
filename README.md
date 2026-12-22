<p align="center"><img src="crates/hitsounds-rs/assets/icon.png" width="128" alt="hitsounds-rs"></p>

<h1 align="center">hitsounds-rs</h1>

A DAW-style hitsounding studio for **osu!stable** (standard and catch), for Windows, macOS and Linux.

Build a song's hitsounds once, on as many channels as you like, while you listen to
the song or its drum stem. hitsounds-rs then fits them to every difficulty, makes the
merged samples, custom indices and greenlines the way
[Mapping Tools](https://github.com/OliBomby/Mapping_Tools) does, and writes them into
your `.osu` files, with backups.

![The hitsounds-rs editor: a channel rack with a hit grid for each sample, the song waveform above it and the channel inspector on the right](docs/images/editor.png)

## Quick start

Follow along with the [hitsounds-rs video tutorial](https://youtu.be/Sqws6Muv4F4) on YouTube.

1. **Download** the latest build from [Releases](../../releases):
   - Windows: `hitsounds-rs-<version>-setup.exe` installs for your user (no admin), or
     `hitsounds-rs-<version>-portable.zip`: unzip it to any folder you can write to.
   - macOS (Apple Silicon): `hitsounds-rs-<version>-macos-arm64.dmg`. Drag the app to
     Applications.
   - Linux: `hitsounds-rs-<version>-linux-x86_64.AppImage`. Make it executable and run it.

   Builds aren't code signed, so the OS asks once. On Windows, choose **More info** >
   **Run anyway**. On macOS, open **System Settings** > **Privacy & Security** and
   choose **Open Anyway**. If the Dock icon keeps bouncing instead, see
   [the setup guide](../../wiki/Setting-Up).
2. **Get set up** on the home screen. Pick a skin folder for the default hitsounds;
   your osu! Songs folder is usually found for you.
3. **New project from mapset**: choose a mapset from your Songs folder.
4. **Place hits.** Add channels, give each one a sample or skin sound, and click the
   grid. **Space** plays, **T** switches between the song and the drum stem. You can
   drop a sample from your file manager on a channel row, or several on **Add channel** to make
   a channel for each.
5. **Check each difficulty.** Open its tab to see how the hits land on its objects and
   fix what's missing. Those fixes apply to that difficulty only.
6. **Export** (**Ctrl+E**). Review the changes, then write them into the mapset.

The [wiki](../../wiki) has the full [setup guide](../../wiki/Setting-Up), a
[first-project walkthrough](../../wiki/First-Project) and the [FAQ](../../wiki/FAQ).

## What it does

| | |
|---|---|
| **One score, every difficulty** | Hits live on a base layer. Each difficulty gets the hits that land on its objects, plus its own overrides and a fallback sound for the objects with none. Its review lists empty and orphaned objects, and it can also show where sample sets merge, on the channels and in the review. |
| **Unlimited channels** | Each channel is a sample in an osu! slot (for example `drum-hitclap`), with its own volume, mute and solo. Channel order sets priority. Fold channels into named groups, resize rows, and choose per channel what happens on shared hits: keep it, drop it, or mix it into the higher channel's sample so the map sounds right with beatmap hitsounds off. A volume curve changes one channel's level over the song. |
| **Pattern clips** | Turn a groove into a pattern and place it as clips across the song. Stretch a clip to repeat it; editing the pattern changes every clip at once. |
| **Keysounds and MIDI** *(in progress)* | Instrument channels play a keysound kit from your sample library or a SoundFont preset, and their notes are drawn in a piano roll (**F10**). Import a MIDI file from your DAW: drums become channels, instruments become notes, and the file stays linked so a re-export reloads only what changed. Core keysounding works, though parts of this workflow are still being rounded out. |
| **Import existing hitsounds** | Start from a map that already has hitsounds. Merged samples are taken apart, so each sound becomes one channel on its own slot (with optional per-difficulty overrides and custom slider sounds), and export merges them again with anything you add. Pitched keysounds fold into a piano roll instrument instead of one channel per key. |
| **Custom slider sounds** | Set project-wide `sliderslide`, `sliderwhistle` and `slidertick` samples in Project settings, or click a slider body in the osu!-style Objects lane (or drop a sample onto it) for a per-slider override. |
| **Song or drum stem** | Switch the waveform and playback between the song and its drum stem. hitsounds-rs can separate the stem itself or use one you import. Separation is [optional](../../wiki/Drum-Separation) and needs a model you build once with a script the app saves for you. |
| **Preview that matches the game** | Playback resolves every hit the way osu!stable will: sample sets, additions, custom indices and greenline volume. |
| **Mapping Tools-style export** | Merged samples, custom indices and greenlines are generated for you. The result is read back and checked before anything is written. |
| **Six languages** | English, 日本語, 简体中文, 한국어, Русский and Español, picked from your system language and switched live in App settings. The command palette (**Ctrl+K**) also finds every command by its English name. |
| **Safe writes** | Direct export backs up every changed `.osu` and sample file first, and any backup can be restored right from the Export view. Unsaved edits are backed up to a recovery copy if the app crashes. Hitsound-only export leaves the mapset alone. |

| Difficulty review | Mixer | Export |
|---|---|---|
| ![A difficulty's review panel listing matched, empty and orphaned objects](docs/images/review.png) | ![The mixer with listening levels and one strip per channel](docs/images/mixer.png) | ![The export page with its settings and review](docs/images/export.png) |

## Looking for a fuller DAW workflow?

If you are looking for a far more capable DAW-style workflow for osu! hitsounding,
take a look at **[dawsu!](https://github.com/YogeGod/dawsu-rs)** (dawsu-rs). Compared
to hitsounds-rs, it adds:

- **Virtual instruments and drum kits:** Load your own virtual drum and music
  instruments straight inside the editor, switch into a dedicated drum kit mode with
  built-in kits, and keep an eye on your mapset's file size against osu!'s ranking limit.
- **Looping and live recording:** Loop any section of the song while you work, tap or
  record hits and melodies live from your computer keyboard, a musical keyboard, or a
  drum pad, or lay down patterns with built-in beat pads.
- **Note-polishing tools:** Shape melodies inside the piano roll with strumming,
  humanising, and tools for combining overlapping chord notes cleanly onto a single hit.
- **Live connection with osu!stable and osu!lazer:** Open the map you already have open
  in osu!, bring saved changes back into the game, keep your work safe if you save in
  osu! at the same time, or try the editor out in a built-in practice mapset without
  touching your own maps.

## Updates

hitsounds-rs checks GitHub Releases when it starts, downloads and signature-verifies a
newer version in the background, and installs it when you close the app. Nothing else
is sent. You can turn this off in **App settings** > **Updates**.

## Help and feedback

- Questions: start with the [FAQ](../../wiki/FAQ).
- Bugs: [open a bug report](../../issues/new?template=bug_report.yml). If the app
  crashed, attach `crash.log` ([where to find it](../../wiki/Reporting-Bugs)).
- Ideas: [request a feature](../../issues/new?template=feature_request.yml).

## Building from source

Rust 1.88 or newer on Windows 10 or 11, macOS or Linux (Linux also needs
`pkg-config libasound2-dev libxkbcommon-dev libwayland-dev`, or your distro's
equivalents):

```sh
powershell -ExecutionPolicy Bypass -File tools/fetch-onnxruntime.ps1   # Windows, once, for drum separation
bash tools/fetch-onnxruntime.sh                                        # macOS and Linux, once
cargo run -p hitsounds-rs --release
```

New to the code? Start with the [code tour](docs/code-tour.md).
See [Development](../../wiki/Development) for tests, the crate layout, the design
documents in [`docs/`](docs/README.md) and how releases are made.

## Licence

MIT. The hitsound algorithms are modelled on, and partly ported from,
[Mapping Tools](https://github.com/OliBomby/Mapping_Tools) (MIT). See
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and
[THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) for everything hitsounds-rs ships.
hitsounds-rs is a fan-made tool and isn't affiliated with osu! or ppy.
