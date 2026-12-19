## Requirements

- Windows 10 or 11 (64-bit), macOS 11 or later on Apple Silicon, or 64-bit Linux
  (x86-64) with glibc 2.35 or later.
- osu!stable with at least one mapset in its Songs folder.
- A skin folder with osu!'s default hitsound files (see [Skin samples](#skin-samples)).

## Install

Download the latest build from
[Releases](https://github.com/SEApodEErman/hitsounds-rs/releases). On Windows there
are two kinds:

| File | What it does |
|---|---|
| `hitsounds-rs-<version>-setup.exe` | Installs to `%LOCALAPPDATA%\Programs\hitsounds-rs` for your Windows user, with a Start menu shortcut. It needs no administrator rights. Uninstall it from **Settings** > **Apps**. |
| `hitsounds-rs-<version>-portable.zip` | Unzip it to any folder you can write to and run `hitsounds-rs.exe`. Keep the files together: `onnxruntime.dll` is needed for drum separation. |

Both kinds keep their settings in the same place, so you can switch between them.

| File | What it does |
|---|---|
| `hitsounds-rs-<version>-macos-arm64.dmg` | macOS on Apple Silicon (M1 or later). Open it and drag **hitsounds-rs** to **Applications**. |
| `hitsounds-rs-<version>-linux-x86_64.AppImage` | Linux on x86-64. Make it executable (`chmod +x`, or **Allow executing** in its Properties) and run it. It needs no install. |

Windows installs updates itself. On macOS and Linux, hitsounds-rs tells you when a new
version is out, and you download it from Releases.

### "Windows protected your PC"

Builds aren't code signed, so Microsoft Defender SmartScreen doesn't know
them. The first time you run the setup or the exe, choose **More info** >
**Run anyway**. Updates that hitsounds-rs downloads itself don't ask again.

### "hitsounds-rs" can't be opened (macOS)

The app isn't notarized by Apple, so macOS stops it the first time. Open
**System Settings** > **Privacy & Security**, scroll down to the message about
hitsounds-rs, and choose **Open Anyway**. macOS asks once more; after that it opens
normally.

### The Dock icon keeps bouncing (macOS)

If hitsounds-rs bounces in the Dock and never opens, with no message, macOS is
holding the app while it checks it, and *Open Anyway* may not help. Remove the
"downloaded from the internet" mark from the app:

1. Right-click the bouncing icon and choose **Force Quit**.
2. Open **System Settings** > **Privacy & Security** > **App Management** and turn on
   **Terminal** (add it with **+** if it isn't listed). Without this, the next step
   says "Operation not permitted".
3. Quit Terminal (Cmd+Q), open it again, paste this line and press Return:

   ```sh
   xattr -dr com.apple.quarantine /Applications/hitsounds-rs.app
   ```

4. Open hitsounds-rs. You can turn **Terminal** off again under **App Management**.

Each new version is a new download, so it may need this again.

### The AppImage won't start (Linux)

If it says FUSE is missing, run it with `--appimage-extract-and-run`. It needs no
`libfuse2`.

### osu! under Wine

hitsounds-rs finds the osu! app for macOS by itself. For any other Wine setup, choose
the Songs folder inside its Wine prefix once, under **App settings** > **osu! Songs folder**
(on macOS, press **Cmd+Shift+G** in the folder dialog to type a path).

## First run

The home screen has a **Get set up** list in two parts. **Required** has the skin
samples and the osu! Songs folder. **Optional extras** has the sample library, drum
separation and keysounds, which you can set up whenever you need them. Each step shows
**Ready** when it's done.

Once both required steps are ready, the list folds into a single **Setup · Ready** line
that counts your optional extras, so **Recent projects** gets the focus. Click
**Configure** to open the list again.

![The home screen with the Get set up list and recent projects](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/home.png)

### Skin samples

hitsounds-rs plays and exports the osu! default hitsounds (`normal-hitnormal.wav`,
`soft-hitclap.wav` and so on) from a skin folder you choose. It doesn't ship them,
because the osu! default samples aren't freely redistributable.

Choose a skin folder that has the default hitsound files. The skin you play with
usually does. The folder picker opens in your osu! install's `Skins` folder when it
finds one. Change it later in **App settings** (**Ctrl+,**) > **Setup & Libraries**.

### osu! Songs folder

New projects are created by picking a mapset from your Songs folder. hitsounds-rs finds
the folder of a standard osu!stable install by itself, including a moved Songs
folder. If yours wasn't found, choose it in **App settings** > **Setup & Libraries**.

### Sample library (optional)

Add the folders where you keep your hitsound samples. The **Browser** (**F8**) lists
them: click a sample to hear it, double-click it or drag it onto a channel to use it.
To add samples, drop files from Explorer on a Browser folder, or copy them in Explorer
and press **Ctrl+V** over the Browser. Folders of per-note samples show as keysound
kits; see [[Keysounds]].

Libraries of any size are listed in full. The first scan runs in the background, and
later starts open the Browser at once. In a big library:

- **Recent** at the top lists the samples and kits you loaded last.
- **Right-click** a folder or sample to add it to **Favourites**, or to **Search in this
  folder** (also **Ctrl+F** with a folder selected).
- **Alt+click** a folder to open or close everything inside it.
- Files added outside the app show up the next time it starts. To see them now, use the
  refresh button at the top of the Browser.

### Keysounds (optional)

To keysound with a SoundFont, add the `.sf2` file here with **Add SoundFont…**, or
later under **App settings** > **Setup & Libraries** > **SoundFonts**. Keysound kits need no setup beyond a
sample folder. This step shows **Ready** once the library has a kit or a SoundFont is
added. See [[Keysounds]].

### Drum separation (optional)

hitsounds-rs can separate the song's drums into a stem, so you can hear what you are
hitsounding. It needs a model file you make once: **Make model…** saves a script that
builds it, and **Use model** loads the result. See [[Drum Separation|Drum-Separation]].
Everything else works without it, and you can always import a stem you separated
elsewhere.

### Projects folder (optional)

Set a projects folder in **App settings** > **Setup & Libraries**, and new projects are
created there without asking. Without one, hitsounds-rs asks where to save each project.

## App settings

**App settings** (**Ctrl+,**) has four tabs:

| Tab | What's in it |
|---|---|
| **Setup & Libraries** | Skin sample folder, osu! Songs folder, projects folder, sample folders, SoundFonts and the drum separation model. |
| **Editor & Audio** | Slowed playback, sample set merges, the Hit volume lane, interface scale and motion. |
| **Shortcuts** | Every keyboard shortcut. Type in **Search shortcuts** to filter them by name, group or key, then click **Change** and press the new key. |
| **Updates** | The update check, described below. |

### Language

hitsounds-rs speaks English, 日本語 (Japanese), 简体中文 (Simplified Chinese), 한국어
(Korean), Русский (Russian) and Español (Spanish). On first run it follows your system's
display language, and uses English if yours isn't one of these.

To change it, open **App settings** (**Ctrl+,**). The **Language** picker sits at the
top, above the tabs, so it's there whichever tab is open. Each language is listed in
its own name, and the label always keeps the English word beside it (for example
**言語 · Language**), so you can find your way back from a language you can't read.
**System default** goes back to following your system. The change applies at once, with no
restart. You can also type `language` in the command palette (**Ctrl+K**).

The command palette searches in English as well as in your language, so the command
names in English guides and videos still work.

Canonical osu! terms stay as osu! writes them in every language: sample file names
such as `soft-hitclap` and `slidertick`, `.osu`, the Normal, Soft and Drum sample sets,
SoundFont and MIDI. Japanese, Chinese and Korean text uses the bundled Noto Sans CJK
font, so it looks the same on every computer whatever language packs are installed. Channel
names you type, and the names of the starter drum kit's channels, are project data and
stay as they are when you switch.

**F1** opens the shortcut and gesture list. Its **How it works** tab explains, in a few
lines each, the Base and difficulty layers, the 3×4 osu! slots and their priority, the
three volume controls, and how export keeps backups.

## Updates

hitsounds-rs checks GitHub Releases about five seconds after it starts. When a newer
version is out, it downloads it in the background and shows a message:

- **Restart now** saves (it asks first), installs the update and opens hitsounds-rs again.
- **Later** installs it the next time you close hitsounds-rs.

The download is checked against a signed SHA-256 list before anything is installed. The check
sends nothing except the request itself. Turn it off, or check by hand, in
**App settings** > **Updates**.

Alpha and beta builds move to newer prereleases and then to the first stable release.
A stable build never gets a prerelease.

> **Project format:** Newer versions can upgrade `project.json` when new features are
> added (format 2 in 0.1.0-beta.2, format 3 in 1.0.0 for custom slider sounds). Older versions
> refuse to open newer formats, so keep a copy of a project folder if you might go back.

## Where hitsounds-rs keeps things

| What | Where |
|---|---|
| App settings, the Songs list cache, `crash.log` | `%APPDATA%\dev.hitsounds-rs.app\` |
| Downloaded updates, unsaved-change recovery copies, drum-model script and model | `%LOCALAPPDATA%\dev.hitsounds-rs.app\` |
| A project | The `.hsproj` folder you saved it in: `project.json`, samples, stems |
| Backups made by direct export (also restorable in **Export** > **Backups**) | `<project>.hsproj\backups\<time>\` |
| Hitsound-only exports | `<project>.hsproj\exports\hitsound-only\` |

Uninstalling leaves your settings and projects in place.
