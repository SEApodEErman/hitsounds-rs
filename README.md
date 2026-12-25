<p align="center"><img src="crates/hitsounds-rs/assets/icon.png" width="128" alt="hitsounds-rs"></p>

<h1 align="center">hitsounds-rs</h1>

A DAW-style hitsounding studio for **osu!stable** (standard and catch), on Windows, macOS and Linux.

Hitsound a song once and hitsounds-rs fits it to every difficulty. It makes the merged
samples, custom indices and greenlines the way
[Mapping Tools](https://github.com/OliBomby/Mapping_Tools) does, and backs up your
mapset before writing to it.

![The hitsounds-rs editor: channels with their hits, the song waveform above them and the channel settings on the right](docs/images/editor.png)

## Quick start

Prefer video? Watch the [tutorial on YouTube](https://youtu.be/Sqws6Muv4F4).

1. **Download** the latest build from [Releases](../../releases):

   | System | File |
   |---|---|
   | Windows | `…-setup.exe`, or `…-portable.zip` to run without installing |
   | macOS (Apple Silicon) | `…-macos-arm64.dmg` |
   | Linux (x86-64) | `…-linux-x86_64.AppImage` |

   Windows and macOS warn you the first time, because builds aren't code signed. See
   [Setting Up](../../wiki/Setting-Up#first-launch-warnings).
2. **Set up**: pick a skin folder for the default hitsounds. Your osu! Songs folder is
   usually found for you.
3. **New project from mapset**: choose your map.
4. **Place hits**: add channels, give each a sample, and click the grid. **Space** plays.
5. **Check each difficulty**: open its tab and fix what's missing. Those fixes stay in
   that difficulty.
6. **Export** (**Ctrl+E**): review the changes, then write them to the mapset.

The [wiki](../../wiki) walks through [a first project](../../wiki/First-Project) step by step.

## What it does

| | |
|---|---|
| **One score, every difficulty** | Place hits once on **Base**. Each difficulty plays the ones that land on its objects, plus its own changes. |
| **Unlimited channels** | One sample and one osu! slot per channel, with volume, mute, solo, groups and volume curves. |
| **Sample shaping** | Boost, trim, fade or change the speed of a sample without leaving the app. |
| **Patterns** | Turn a groove into a pattern and place it across the song. Edit it once and every copy changes. |
| **Templates** | Save your channels, groups and samples once, then add them to any project. |
| **Default hitnormal** | Use your own hitnormal under claps, whistles and finishes, and on objects with no hit. |
| **Keysounds and MIDI** *(in progress)* | Write melodies in a piano roll with a sample kit or SoundFont, or import a MIDI file. |
| **Import hitsounds** | Start from a hitsounded map. Merged samples are split back into separate channels. |
| **Slider sounds** | Custom slide, whistle and tick sounds, for the whole map or one slider. |
| **Drum stem** | Listen to just the drums while you work. [Separate them](../../wiki/Drum-Separation) in the app or import a stem. |
| **Accurate preview** | Playback follows osu!stable's own hitsound rules. |
| **Safe export** | Changed files are backed up first, and you can restore any backup in the app. |
| **Six languages** | English, 日本語, 简体中文, 한국어, Русский and Español. |

| Difficulty review | Mixer | Export |
|---|---|---|
| ![A difficulty's review panel listing matched, empty and orphaned objects](docs/images/review.png) | ![The mixer with listening levels and one strip per channel](docs/images/mixer.png) | ![The export page with its settings and review](docs/images/export.png) |

## Looking for a fuller DAW workflow?

Try **[dawsu!](https://github.com/YogeGod/dawsu-rs)** (dawsu-rs). It adds virtual
instruments and drum kits, looping and live recording, more note-editing tools, and a
live connection to osu!stable and osu!lazer.

## Help

- Questions: read the [FAQ](../../wiki/FAQ).
- Bugs: [open a bug report](../../issues/new?template=bug_report.yml), with
  [`crash.log`](../../wiki/Reporting-Bugs) if the app crashed.
- Ideas: [request a feature](../../issues/new?template=feature_request.yml).

The app checks GitHub for updates when it starts and sends nothing else. You can turn
that off in **App settings** > **Updates**.

## Building from source

You need Rust 1.88 or newer. Linux also needs
`pkg-config libasound2-dev libxkbcommon-dev libwayland-dev` or your distro's equivalents.

```sh
powershell -ExecutionPolicy Bypass -File tools/fetch-onnxruntime.ps1   # Windows, once, for drum separation
bash tools/fetch-onnxruntime.sh                                        # macOS and Linux, once
cargo run -p hitsounds-rs --release
```

New to the code? Start with the [code tour](docs/code-tour.md), then
[Development](../../wiki/Development).

## Licence

MIT. The hitsound algorithms are modelled on, and partly ported from,
[Mapping Tools](https://github.com/OliBomby/Mapping_Tools) (MIT). See
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and
[THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) for everything hitsounds-rs ships.
hitsounds-rs is a fan-made tool and isn't affiliated with osu! or ppy.
