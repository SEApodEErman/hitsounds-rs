## What you need

- Windows 10 or 11 (64-bit), macOS 11 or later on Apple Silicon, or 64-bit Linux
  (x86-64, glibc 2.35 or later).
- osu!stable with at least one mapset.
- A skin folder that has osu!'s default hitsound files.

## Install

Download the latest build from
[Releases](https://github.com/SEApodEErman/hitsounds-rs/releases).

| File | How to install |
|---|---|
| `…-setup.exe` | Windows. Run it. It needs no admin rights. |
| `…-portable.zip` | Windows. Unzip it to any folder you can write to, and keep the files together. |
| `…-macos-arm64.dmg` | macOS. Open it and drag **hitsounds-rs** to **Applications**. |
| `…-linux-x86_64.AppImage` | Linux. Make it executable (`chmod +x`) and run it. |

### First-launch warnings

Builds aren't code signed, so your system may stop the app the first time.

- **Windows** ("Windows protected your PC"): choose **More info** > **Run anyway**.
- **macOS** (can't be opened): open **System Settings** > **Privacy & Security**, scroll
  down and choose **Open Anyway**.
- **Linux** (FUSE is missing): run the AppImage with `--appimage-extract-and-run`.

### The Dock icon keeps bouncing (macOS)

If the app never opens and shows no message:

1. Right-click the icon and choose **Force Quit**.
2. In **System Settings** > **Privacy & Security** > **App Management**, turn on
   **Terminal**.
3. Quit Terminal, open it again and run:

   ```sh
   xattr -dr com.apple.quarantine /Applications/hitsounds-rs.app
   ```

4. Open hitsounds-rs. You can turn **Terminal** off again.

You may need to do this again after downloading a new version.

## First run

The home screen lists what to set up. You need the first two. The rest can wait.

![The home screen with the setup list and recent projects](https://raw.githubusercontent.com/SEApodEErman/hitsounds-rs/main/docs/images/home.png)

| Step | What to choose |
|---|---|
| **Skin samples** | A skin folder with files like `normal-hitnormal.wav`. hitsounds-rs can't ship osu!'s default sounds, so it plays them from here. |
| **osu! Songs folder** | Usually found for you. |
| **Sample library** (optional) | The folders where you keep your hitsound samples. |
| **Drum separation** (optional) | A model file you make once. See [Drum Separation](Drum-Separation). |
| **Keysounds** (optional) | A SoundFont or a folder of note samples. See [Keysounds](Keysounds). |

To change any of these later, open **App settings** (**Ctrl+,**) > **Setup & Libraries**.
You can also set a **projects folder** there, so the app stops asking where to save.

**osu! under Wine:** if your Songs folder isn't found, choose the one inside your Wine
prefix. On macOS, press **Cmd+Shift+G** in the folder dialog to type a path.

## Your sample library

Your samples show in the **Browser** (**F8**). Click one to hear it. Double-click it to
load it into the selected channel, or drag it onto any channel. The **Templates** tab keeps
[whole channel setups](First-Project#reuse-your-channels-with-templates) to reuse.

- **Add files**: drop them on a Browser folder, or copy them and press **Ctrl+V** over
  the **Samples** tab.
- **Find files**: **Recent** lists what you used last. Right-click a folder or sample to
  add it to **Favourites**, or a folder to search only inside it.
- **New files missing?** Press the refresh button at the top of the Browser.

## App settings

| Tab | What's in it |
|---|---|
| **Setup & Libraries** | Your folders, SoundFonts and the drum separation model. |
| **Editor & Audio** | Slowed playback, sample set merges, the Hit volume lane, interface scale and motion. |
| **Shortcuts** | Every shortcut. Click **Change** and press a new key. |
| **Updates** | The update check. |

**Language** is at the top, above the tabs. It follows your system until you change it.

Press **F1** for every shortcut and a short **How it works** guide. Press **Ctrl+K** to
search for any command.

## Updates

On Windows, new versions download in the background. Choose **Restart now**, or
**Later** to install when you close the app. On macOS and Linux the app tells you about
a new version and you download it yourself.

> **Going back to an older version?** A project saved in a newer version may not open in
> an older one. Keep a copy of the project folder first.

## Where files are kept

| What | Where on Windows |
|---|---|
| Settings and `crash.log` | `%APPDATA%\dev.hitsounds-rs.app\` |
| Updates, recovery copies and the drum model | `%LOCALAPPDATA%\dev.hitsounds-rs.app\` |
| Templates | `%LOCALAPPDATA%\dev.hitsounds-rs.app\templates\` |
| A project | The `.hsproj` folder you saved it in |
| Export backups | `backups\` inside the project folder |
| Hitsound-only exports | `exports\hitsound-only\` inside the project folder |

On macOS, settings, updates, recovery copies and templates are all in
`~/Library/Application Support/dev.hitsounds-rs.app/`. On Linux, settings are in
`~/.config/dev.hitsounds-rs.app/` and the rest in `~/.local/share/dev.hitsounds-rs.app/`.

Uninstalling leaves your settings, templates and projects in place.
