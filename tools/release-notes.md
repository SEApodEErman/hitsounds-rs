## Which file to download

| File | For |
|---|---|
| `…-setup.exe` | Windows. Installs for your user, with a Start menu shortcut. |
| `…-portable.zip` | Windows. Unzip it anywhere you can write to and run `hitsounds-rs.exe`. |
| `…-macos-arm64.dmg` | macOS on Apple Silicon (M1 or later). |
| `…-linux-x86_64.AppImage` | Linux on x86-64. |

## The first time you open it

- **Windows:** SmartScreen says "Windows protected your PC". Choose **More info** >
  **Run anyway**.
- **macOS:** open the `.dmg` and drag **hitsounds-rs** to **Applications**. macOS stops
  it the first time, because the app isn't notarized. Open **System Settings** >
  **Privacy & Security**, scroll down to the message about hitsounds-rs, and choose
  **Open Anyway**.

  If the Dock icon keeps bouncing and no window or message appears, macOS is still
  holding the app. Right-click the icon and choose **Force Quit**. In **System
  Settings** > **Privacy & Security** > **App Management**, turn on **Terminal**. Quit
  Terminal and open it again, then run
  `xattr -dr com.apple.quarantine /Applications/hitsounds-rs.app` and open the app.
- **Linux:** make the AppImage executable (`chmod +x hitsounds-rs-*.AppImage`, or
  **Allow executing** in its Properties) and run it. If it says FUSE is missing, run it
  with `--appimage-extract-and-run`.

Windows installs updates itself. On macOS and Linux the app tells you when a new
version is out, and you download it from here.

