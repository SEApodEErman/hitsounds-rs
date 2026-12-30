# Architecture

This is the reference: crates, rules, data flow and storage. If you are new to the code,
start with the [code tour](code-tour.md).

## Overview

```text
┌──────────────────────── hitsounds-rs (egui / eframe) ───────────────────────┐
│  ┌──────────────┐  direct calls   ┌──────────────────────────────────┐   │
│  │ timeline     │ ──────────────► │ hs-session                       │   │
│  │ channel rack │ ◄────────────── │ Session: project, undo, watcher, │   │
│  │ panels       │  reads / clock  │          playback, settings      │   │
│  └──────────────┘                 └───────┬───────────┬──────────────┘   │
└───────────────────────────────────────────┼───────────┼──────────────────┘
                                            │           │
        ┌───────────────────┬───────────────┘           │
        ▼                   ▼                           ▼
  ┌───────────┐      ┌──────────────┐               ┌─────────────┐
  │ hs-core   │◄─────│ hs-export    │──────────────►│ hs-audio    │
  │ model,    │      │ apply, wav,  │  render mixes │ buffers,    │
  │ projection│      │ backup,      │               │ mix,        │
  │ packing,  │      │ RC checks    │               │ transport,  │
  │ resolve   │      └──────┬───────┘               │ (cpal)      │
  └─────┬─────┘             │                       └─────────────┘
        └──────────┬────────┘
                   ▼
            ┌─────────────┐
            │ osu-format  │  lossless .osu read/write, TimingPointChange
            └─────────────┘
```

**Rules**
- `osu-format` and `hs-core` are pure: no I/O beyond explicit load/save helpers, no
  audio, no GUI. All the hard logic lives here and is unit-tested.
- `hs-audio` has no osu! knowledge. `hs-export` is the only crate that writes into a
  mapset.
- `hs-session` holds the editor session (open project, history, mapset watching, playback,
  app settings) with no GUI dependency (D-48). `hitsounds-rs` holds UI state only and calls
  it directly.
- The UI never computes osu! semantics. It renders what the core returns
  (projections, warnings, resolved sounds).

## Crates

| Crate | Responsibility | Key types |
|---|---|---|
| `osu-format` | Line-preserving `.osu` document; typed timing points, hit objects, hit samples; greenline merge | `OsuDocument`, `TimingPoint`, `TimingPointChange`, `HitObject`, `HitSample` |
| `hs-core` | Project file, channels (sample and instrument, with notes), diff profiles and overrides, projection, packing and index allocation, osu! playback resolution, the beat grid (`grid`), keysound kits (`kit`, `instrument`), hitsound templates (`template`, D-216), and MIDI import: parsing, timing, grouping and the linked-reload difference (`midi`) | `Project`, `Channel`, `Note`, `InstrumentSource`, `DiffProfile`, `Override`, `DiffTimeline`, `Projection`, `CustomIndex`, `ResolvedPackage`, `midi::{Midi, ImportSettings, MidiLink}` |
| `hs-audio` | PCM buffers, offline mix, transport state; real-time engine with stable's 8-playback limit per file and the *cut short* check (`realtime_mixer::cut_short`); SoundFont rendering (`soundfont`, rustysynth) | `AudioBuffer`, `mix`, `Transport`, `Scheduled`, `soundfont::Font` |
| `hs-export` | Apply hits to a diff, WAV and Ogg Vorbis encoding, backups and restore, ranking checks | `apply_hits`, `WrittenHit`, `blank_wav`, `encode`, `backup::{list_backups, restore_backup}`, `check_sample` |
| `hs-session` | Editor session: project + undo history, mapset reading and watching, playback, sample library scan, the pending hitsound import with its merges taken apart (`hitsound_import`, D-139), finding a hitsound diff's mapset (`import`), drum separation runs (stem write, reuse, out-of-date check), keysound kits and SoundFont renders (`keysounds`), the pending MIDI import and linked-file reload (`midi_import`, `Session::check_links`), app settings with saved MIDI mappings, the Songs folder list (D-82), saving and adding hitsound templates (`template_folder`, D-216) | `Session`, `Playback`, `Settings`, `hs_import::PendingHitsounds`, `separation::Separation`, `keysounds::Keysounds`, `midi_import::PendingImport`, `songs::{SongIndex, Scan}` |
| `hs-separate` | Drum stem separation (D-70 to D-73): HT-Demucs FT drums through ONNX Runtime on the CPU, torch-compatible STFT and chunked overlap-add. Pure: audio in, drum audio out; loads only ONNX Runtime and the model from given paths | `separate`, `DrumsModel`, `SegmentModel`, `Progress` |
| `hitsounds-rs` | The app: egui views, the worker thread, and the code for each OS in `platform/` | `Studio`, `Intent`, `Worker`, `Job` |

## Data flow

### Editing
1. The UI edits the `Project` (channels, events, overrides) by sending `Edit`s to the
   worker thread, which runs them through `hs-session`. The core is the source of truth;
   the UI draws the latest `ProjectView` the worker built from it. The code tour follows
   [one edit all the way](code-tour.md#what-happens-when-you-turn-a-volume-knob).
2. When the base layer or a diff profile changes, or a watched `.osu` changes, the
   affected diffs are re-projected and the UI draws the new projection and warnings.
   Projection is linear in events + edges and cheap enough to rerun on every edit.

### Preview
1. Resolve each hit to the files osu! would play (`hs_core::resolve`), with the same
   packing as export. The ear hears the real merge result.
2. The audio engine schedules sample voices against the music clock, using stable's
   playback gain (8 % floor, ×0.8 normal, ×0.85 whistle/clap). Music is the original
   or the stem (toggle).

### Export pipeline
1. **Project** every enabled diff → packages → `resolve` → `ResolvedPackage`s.
2. **Schema**: `build_schema(all requirements, saved schema, allow_growth, first_index)`,
   one schema for the mapset.
3. **Assign** indices per diff (`assign`, longest-run greedy).
4. **Apply and verify in memory** with `apply_hits` and the slider writer. Re-parse
   the proposed files and check their edge and custom tick sounds.
5. **Render** required sample slots in the chosen format (D-69), copying an unchanged
   single source when it already matches. Run ranking checks (on the decoded file for
   OGG) and optional auto-fixes. Show
   the planned `.osu` changes, sample files, and cleanup in the export preview.
6. **Direct export** rechecks the reviewed files, stages replacements, and backs
   up the files it replaces or removes under `<project>/backups/`. It restores
   earlier writes if a later replacement fails. Any saved backup can also be restored
   in-app (`hs_export::backup`, D-149), which backs up current mapset files first,
   restores the snapshot, removes files written by later exports, and updates the
   export manifest.
7. **Clean up** stale files recorded in the export manifest. Existing mapset
   samples are kept by default. Taking them over requires opting in and backs
   up every affected file.
8. **Hitsound-only export** writes a new folder with circles for edge and custom
   tick hits, the generated samples, and the original song when available. Here and in
   step 9, every circle starts a combo and nothing stacks (D-214).
9. **The base hitsound difficulty** (D-95), when asked for, is planned as one more
   difficulty: the first difficulty's settings and timing with a circle per base-layer
   moment. It shares the schema of step 2, goes through steps 3 to 5 with the others,
   and is written by step 6 or 8.

## Audio engine

The real-time stack uses the following components.

- **cpal** output stream. The audio callback owns the clock, and the UI reads the
  playback position every frame.
- **symphonia** decodes the song (mp3/ogg) and samples (wav/ogg). Ogg Vorbis is decoded
  without per-packet trims and cut only at the stream's ends, as BASS does (D-111).
  **rubato** resamples everything to the device rate once, at load time.
- **Voices**. The app sends transport commands and the compiled hitsound schedule
  through a channel. The mixer starts voices at their frame within the output
  block and loops sustained slider sounds through their scheduled end.
- **Monitor toggle**: the original and the single stem are decoded and kept time-aligned. Switching
  changes which bus is audible, so it's instant and keeps the position.
- **Listening levels** (D-77): `MixerCommand::SetVolumes` carries the music, hitsound and
  audition gains, applied while mixing so a change reaches voices already sounding.
  `hs_session::Levels` turns master, music, effects and the two mutes into those gains.
  Each session has its own engine, so the worker applies the saved levels when a project
  opens; a dragged fader goes straight to the engine and is saved on release.
- **Slowed playback** (D-90): below 1x the mixer plays the song through
  `hs_audio::stretch`, a WSOLA time-stretcher that keeps the pitch and places each
  grain from the song clock, so the music stays on the hitsound clock. At 1x, or with
  *Keep the song's pitch when slowed down* off, the song is read directly as before.
  `MixerCommand::SetKeepPitch` carries the setting; the worker applies it when a project opens.
- **Seeks and the clock** (D-92): `Engine::send` shows a seek at once, dated one output
  latency ahead as the callback will report it, and counts it. A callback that rendered
  before handling every sent seek keeps that position instead of writing its older one.
- **Output delay** (D-218): the clock dates each block by the delay cpal reports. On Windows
  `engine/output_delay.rs` checks that delay against the block's size first, because cpal
  derives it from lifetime counts that can slip.
- **Offline render** (export, bounce) reuses `hs_audio::mix`, so preview and export
  produce the same output.

Preview and export share one engine, so what you hear is what gets written.

## App shell

The app calls `hs-session` directly (D-48). A worker handles file dialogs,
settings I/O, mapset refresh, and audio loading. Drum separation runs on a thread of its
own (`hs_session::separation::Separation`, D-72): the worker builds the request, the
shell polls its stage for the progress card, and the finished stem goes back through the
worker as one undo step. `onnxruntime.dll` ships next to the exe (D-74). egui renders the latest workspace
view and reads the playback clock with `try_lock`. A watcher requests repaint and
the shell debounces refreshes. Keyboard shortcuts go through `shortcuts.rs` (D-92): the
shell installs the keymap from `AppSettings::keybinds` each frame, and every shortcut
check, menu label and tooltip reads it.

- The timeline is custom-drawn with egui's painter; hit-testing is done by hand.
- File watching uses the `notify` crate on the mapset folder, debounced. osu!
  writes a temp file and then renames it.
- App-wide settings (`hs-session/src/settings.rs`) live in `settings.json` in the app's
  config folder: the skin folder (D-40), recent projects (D-41), sample library folders
  (D-45), listening levels (D-77), the Songs and projects folders (D-82) and UI
  preferences.
- `hs-session/src/songs.rs` lists the osu! Songs folder for the mapset picker (D-82,
  `hitsounds-rs/src/mapset_picker.rs`). It runs on its own thread (`songs::Scan`), caches the
  list in `songs.json` next to `settings.json`, and seeds changed folders from osu!'s
  `osu!.db` (`hs-session/src/osudb.rs`) before falling back to `.osu` headers.
- `hs-session/src/library_folders.rs` lists library folders.
- `hitsounds-rs/src/views/title_bar.rs` draws the title bar. `platform/windows.rs` holds the
  Win32 window frame under it (D-57) and turns Alt+Space into play/pause (D-46).
- The piano roll (`editor/piano_roll.rs`, D-97) is a bottom panel added after the side
  panels, so it spans the timeline's column; `Timeline::advance` moves the shared view
  before either draws (D-106 (8), D-108).
- A pending MIDI import (D-101) lives in the session, which shows and plays the project
  as if it were imported (`Session::shown`); the import tab is `editor/midi_import_tab.rs`. Linked
  files (D-104) are watched through the same change callback as the mapset; the app
  tells them apart by extension and checks them 500 ms after the last change (D-110).
- The session lock is always taken before the settings lock.

## Storage

```text
<anywhere>/MyMapset.hsproj/
├── project.json          # hs_core::Project (see project-format.md)
├── samples/              # imported custom samples (copied in for portability)
│   ├── kits/<kit>/<variant>/   # the kit keys notes use (D-99, D-106)
│   └── rendered/               # SoundFont renders and cut kit notes, named by cache key (D-100, D-107)
├── stems/                # optional stem: an imported copy, or drums.ogg separated in-app (D-73)
├── backups/<timestamp>/ # replaced and removed files before direct export
└── exports/
    ├── manifest.json    # owned samples, previous slider writes, base hitsound difficulty
    └── hitsound-only/   # separate folder per hitsound-only export
```

Nothing hitsounds-rs needs internally goes into the mapset folder (RC: no unused files).

App-wide hitsound templates (D-216) live outside projects in the local app data folder:

```text
<local app data>/templates/<slug>/
├── template.json         # hs_core::template::Template (versioned)
└── samples/              # deduplicated audio copies bundled with the template
```

## Testing strategy

- Unit tests next to the code (`cargo test`). The core rules have tests that mirror
  the examples in methodology.md.
- **Golden round-trip**: every `.osu` fixture must serialise byte-identically when
  untouched. Fixtures must be synthetic or licensed; never commit real mapsets.
- **Export verification**: after applying, `resolve` must reproduce the intended
  sounds. This is the same check export runs at runtime.
- **Parity tests vs Mapping Tools** (planned, not built): run the same layers through MT's Hitsound
  Studio and through hitsounds-rs, then compare the hitsound diff and sample sets.
