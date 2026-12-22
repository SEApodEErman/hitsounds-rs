# Design: macOS and Linux (§17)

Index: [design.md](../design.md) · Decisions: [decisions/cross-platform.md](../decisions/cross-platform.md) · Checklist: [roadmap/cross-platform.md](../roadmap/cross-platform.md)

Status: **planned** (D-163 to D-170). §17.4 is built and Phase 1 is closed. Phase 2
(the app compiles and runs everywhere, §17.6 audio, the notify-only check) is built.

## 17. macOS and Linux (D-163 to D-170, planned)

### 17.1 Goal and scope

hitsounds-rs runs on Windows, macOS and Linux (D-163). osu!stable itself runs under
Wine on macOS and Linux, so the app must find a Wine install and write files that
osu! reads correctly through Wine. Windows behaviour stays as it is.

Not in scope: osu!lazer (still *Later*), and Linux and macOS versions older than the
oldest that eframe, cpal and ONNX Runtime support.

### 17.2 Where the code stands

- **Portable already:** `osu-format`, `hs-core`, `hs-audio` (cpal, symphonia),
  `hs-export`, `hs-session` (`notify`, `dirs`), `hs-separate` (`ort` with
  `load-dynamic`), egui, the bundled fonts and the Fluent catalog. `ureq` uses rustls,
  so it needs no OpenSSL. `egui_kittest` needs no GPU, so UI tests can run on any CI
  runner.
- **Built in Phase 2:** the whole app crate compiles, passes its tests (the
  `egui_kittest` UI tests included) and runs on Windows, macOS and Linux. Only
  `windows-sys` and the `winresource` build dependency are Windows-only. All OS calls
  sit in `platform/` (17.3).
- **Still Windows only:**
  - Packaging (`package.ps1`, Inno Setup) (Phase 7).

### 17.3 Platform layer and window frame (D-164)

`chrome.rs` subclasses the Win32 window procedure for the custom title bar (D-57).
It does more than that, and each job needs a version for every OS:

| Job | Windows (now) | macOS | Linux |
|---|---|---|---|
| Caption drag, maximize, resize edges | `WM_NCHITTEST`, snap hover, `fit_maximized` | Full-size content view, transparent title bar, native traffic lights | `with_decorations(false)`, then egui `StartDrag` / `BeginResize` with 8 edge zones just inside the window, and double-click to maximize. The same code runs on X11 and Wayland |
| Top bar layout (`views.rs`) | Own min/max/close on the right | Left gap for the traffic lights, in OS points: divide by `ctx.zoom_factor()` because of D-68 scale, and drop the gap in full screen. No own buttons, so a separate flag from `custom_frame` | Same as Windows: own min/max/close on the right |
| File paste (D-124) | `CF_HDROP` | `NSPasteboard` file URLs | `text/uri-list`, best effort |
| Drop position (D-124) | `GetCursorPos` | Window pointer | Wayland has no global cursor, so `app.rs` must fall back to `pointer.latest_pos()` and not drop the files |
| Alt+Space playback (D-46) | `take_alt_space` from the window procedure | Read `Alt+Space` from egui input | Same as macOS; many window managers take it first |
| Dialog owner | `Owner(HWND)` | No raw handle across threads (see 17.9) | Same |
| Saved window size | Own `restore_rect` / `scale_factor` | `None`, so eframe saves it | Same |
| Reduce motion | `SPI_GETCLIENTAREAANIMATION` | `NSWorkspace` setting | GTK or portal setting, else off |

*Built in Phase 2:* `src/platform/` with `mod.rs` (the surface and its docs),
`windows.rs` (`chrome.rs` moved unchanged, plus the Win32 calls that were spread
over `crash.rs`, `export_view.rs`, `i18n.rs`, `update.rs`, `worker.rs` and
`main.rs`) and `other.rs`, one file for macOS and Linux while their stand-ins are
alike. It splits into `macos.rs` and `linux.rs` when Phase 3 makes them differ.
Off Windows the stand-ins never panic: the stock frame (`install` returns `false`, so
the top bar draws no caption buttons), no file paste, unparented dialogs, egui's
pointer as the drop point, reduce motion off, the locale from `LC_ALL`,
`LC_MESSAGES` or `LANG`, local time from `localtime_r`, reveal and open through
`open` (`open -R` selects) or `xdg-open` (the folder only), `/proc/<pid>/exe` for
the process lookup on Linux and none on macOS, and no registered osu! install. Each
is marked `TODO(port 3a)`, `TODO(port 3b)` or `TODO(port 4)` in `other.rs`.

*Built in Phase 3a:* `other.rs` became `unix.rs` (what macOS and Linux share) plus
`macos.rs` and `linux.rs`. Still on the stock frame (`TODO(port 3b)`). *Decided
2026-12-12 (D-164 amended):* Linux keeps the stock frame for good, so the Linux column
of the table above is not built; only macOS gets its title bar.

*Built 2026-12-12 (macOS title bar):* `platform::window_style` asks eframe for a
full-size content view, a transparent title bar and no title, so the top bar runs to
the window's top edge. Each frame `platform::place_top_bar` gives the AppKit title
bar container the top bar's height and centres the close, minimize and zoom buttons
in it, writing only what AppKit moved back on a resize, and returns the room they
take (the zoom button's right edge plus 12 pt; 73 pt if AppKit can't be asked; none
in full screen), divided by the UI scale (D-68). The menus start after it. With
`BAR_MOVES_WINDOW`, the empty part of the bar starts `ViewportCommand::StartDrag`
and a double-click zooms. **Unverified** on a real Mac: the button placement at
80 % to 150 % UI scale and after leaving full screen, menu clicks near the top edge,
and drops under the pointer.
- **File dialogs** run on the UI thread off Windows (`file_dialog.rs`, 17.9).
- **Quit:** `take_quit_request` (macOS) reports Cmd+Q and the app, Dock or menu Quit,
  which `app.rs` routes through `request_exit` (17.9).
- **File paste (D-124):** `watch_paste` sees Cmd/Ctrl+V in egui's input (egui-winit
  sends V's release but not its press, and `Event::Paste` only when there is text) and
  reads the clipboard's files through `arboard`: NSPasteboard file URLs on macOS,
  `text/uri-list` on X11. When files are found, the text paste of their names is
  dropped, so it doesn't paste hits (D-88). While a text field has focus the app
  would ignore the files (`Studio::take_files`), so `watch_paste` is told so
  (`text_focus`), leaves the clipboard unread and keeps the text paste: Finder puts
  the names on the pasteboard too, and they are what the field should get. Wayland
  reads go through XWayland's clipboard (best effort, see the roadmap Backlog).
- **Drop position (D-124):** AppKit's mouse location converted into the view (macOS),
  `QueryPointer` on the window (X11), else egui's pointer. A drop with no position at
  all lands outside every target, so the editor asks where to drop instead of losing
  the files. winit 0.30 has no file drops on Wayland at all (Backlog).
- **Reduce motion:** `NSWorkspace.accessibilityDisplayShouldReduceMotion` (macOS);
  GNOME's `enable-animations`, read once at start on a thread (Linux), else off.
- **Locale (D-150):** `NSLocale.preferredLanguages` (then `LANG`) on macOS;
  `LC_ALL`/`LC_MESSAGES`/`LANG`, then `LANGUAGE`'s first choice that the app has a
  translation for (`LANGUAGE=fr:ja` shows Japanese; with none, the first choice stands
  and the app shows English), on Linux. `i18n::from_windows_tag` maps both to the six
  locales.
- **Reveal:** `open -R` (macOS); D-Bus `FileManager1.ShowItems` through `dbus-send` with
  a percent-encoded `file://` URI, falling back to `xdg-open` on the folder (Linux).
  Paths passed to an opener are made absolute, so a name starting with `-` is never
  an option; arguments go without a shell, and nothing waits on the UI thread.
- **Process lookup (D-131):** `proc_pidpath` (macOS); `/proc/<pid>/exe` with a
  trailing ` (deleted)` removed, for a binary replaced since it started (Linux).

The layer also holds: reveal a file and open a folder (`explorer.exe` → `open -R`, and
`xdg-open` or D-Bus `FileManager1.ShowItems`), open URL (`ShellExecuteW` → `open` /
`xdg-open`; used by update notes and the F1 wiki link), "is this PID this app"
(`update::runs_this_app`, used by crash recovery D-131), local time (`GetLocalTime`,
`localtime_r`), and the UI locale.

### 17.4 Paths and file names (D-165, D-166)

Paths are the most important part of the port: path bugs break core features silently
even when the window works.

- **`hs-core::paths`:** `is_inside`, `is_network` and `network_server` rely on Windows
  path parsing. On Unix a `\` is part of a name and there is no `Prefix` component, so
  `samples\kits\…` is rejected, and `\\?\C:\…` reads as a network path. Parse stored
  paths with Windows rules on every OS (D-165). The tests in `paths.rs` and
  `hs-export/src/sample_library.rs` cover this and must pass on all three OSes.
- **`is_under` (`worker.rs`)** swapped `/` for `\` and called `Path::starts_with`. On
  Unix the whole path was then one component, so the check only passed for equal
  paths. It guards a project inside a mapset, the projects folder inside Songs, and
  drops into sample-library folders. *Built:* `hs_core::paths::is_under` compares
  whole names and does no I/O, so it is tested on every OS. Windows folds case and
  drops the verbatim prefix there. It reads the root from the text (`/`, `\`, `C:\`,
  `C:`, `\\server\share`), so two paths with different roots are never nested, and an
  empty path or `.` contains nothing. `worker.rs` resolves both paths with
  `canonicalize` and then calls it.
- **Host path keys** (`songs.rs` `path_key`, `session.rs`, `keysounds.rs`,
  `recovery.rs`, `settings.rs`, `update.rs`): fold case only on Windows. *Built:* one
  `hs_core::paths::host_key` replaces the six copies. `settings.rs` still strips the
  verbatim prefix first on every OS, because settings can hold a path from a Windows
  profile. The `osu!.db` lookup in `songs.rs` stays lowercase with `\` (D-165).
- **Project files from Windows** may store `samples\kick.wav`. *Built:*
  `hs_core::paths::from_stored` and `join_stored` split on both separators (a no-op on
  Windows, and for rooted, drive and UNC paths), and every place that joins a stored
  sample, stem, link, kit-copy, `legacy_skin_dir` or `mapset_dir` path to the project
  folder uses them. Only a relative path is joined: a network path, or one with a
  drive or root this OS does not read, comes back unchanged and fails as missing
  (`..` is still caught by `is_inside`, D-126). `export.rs` `is_keysound` reads
  `samples`/`kits` through `stored_parts`.
- **Ignoring case (D-166)** applies in these places. *Built* with one shared rule,
  `hs_core::paths::pick_name` (exact name, then same in NFC, then same ignoring case,
  and the first in sorted order when several remain). `NameIndex` is the same rule over
  a map, and `hs_export::lookup` is the same rule over a folder on disk (the exact name
  first, one `read_dir` only on a miss, and only entries of the wanted kind are
  candidates, so a folder cannot hide a file). `SampleLibrary` keeps one such lookup for
  the skin folder. Names are compared in Unicode NFC through
  `unicode-normalization`, because macOS often stores Japanese and Korean names
  decomposed.
  - `mapset.rs` `AudioFilename`, matched name by name, with `\` or `/` between names, and
    a doubled separator or an inner `.` skipped, as `Path::components` did on Windows
  - the audio copy in `export.rs` `execute_hitsound_only`, where two spellings count
    as one file only if they resolve to the same file
  - skin samples in `hs-export::library::find_sample`: any case of the stem and of
    `.wav`/`.mp3`/`.ogg`, in osu!'s extension order
  - the hitsound importer's `Folder` (it already ignored case, and now shares the rule)
  - the sample takeover and cleanup in `export.rs` and the restore in `backup.rs`,
    which kept only one of two names that differ only in case. A sample or backup file
    now goes onto the mapset file that is the same file on disk (exact name first), and
    each mapset file takes at most one, so a file that is another file is kept or
    removed on its own account, and one file never gets both a write and a delete
  - **Ownership is not matching, and it depends on the disk, not the OS.** Finding a
    file osu! will read ignores case, but deciding what hitsounds-rs owns does not,
    because ownership leads to deleting and overwriting. `hs_core::paths::owns` and
    `claim_owned` are the one rule: *a recorded name owns a file if the names are
    identical, or equal by `name_key` (case and NFC) and the same file on disk.* The
    disk check lives in `hs-export::disk::same_file`, so `hs-core` stays free of I/O.
    It compares the identity of the two names without following links or opening the
    file for reading or writing: `(dev, ino)` from `symlink_metadata` on Unix, and the
    volume serial number and file index from a handle with no access rights on Windows.
    A name that is not there, or can't be read, is another file. So on a
    case-sensitive disk (ext4) a file that only differs in case is the user's: reported
    (`ForeignSample`, or a foreign hitsound that keeps its index free) or taken over
    with *take over samples*, and never deleted or overwritten as ours. On a disk that
    ignores case (Windows, default macOS APFS, NTFS, exFAT or SMB mounted on Linux) the
    spellings are one file, so it is ours under the spelling the disk has, and a
    manifest written with lower-cased names still finds its files, as on Windows
    before. (Round 3 of the review found that a rule keyed on `cfg!(windows)` deleted
    or failed to restore a file on a Linux mount of NTFS.)
  - It applies to: `Manifest::owned` (`manifest.json` records the names as written,
    which is the spelling on disk); the file a sample is written to (`target_name`); the
    stale and taken-over lists; the base difficulty (`hitsound_diff`, matched by
    `name_key` as samples are); where a restore writes each backed-up file
    (`restore_targets`); what a restore removes; and which manifest entries a restore
    keeps (only while the file it recorded is one a backed-up file is written to,
    recorded as the mapset spells it).
  - The tests for a case variant run on every disk and assert the branch that applies
    (`hs-export::disk::ignores_case` probes the temp folder), so Linux CI covers the
    case-sensitive side and Windows and macOS CI the other. To run the other side on
    Linux, point `TMPDIR` at an NTFS mount (under WSL, `/mnt/c/...`).
  - `same_mapset_path` keys both folders with `host_key` (D-165), so off Windows `\` is
    part of a name, not a separator.
- **Symlinks:** the Songs scan (`songs.rs`) and the mapset reader (`mapset.rs`) used
  `DirEntry::file_type()`, which skips symlinked folders and `.osu` files. Symlinks
  are common with Wine setups. *Built:* reading follows them (the scan is only two
  levels deep, so it can't loop), and writes keep refusing them (D-126).
- **File watching:** macOS FSEvents reports resolved paths, such as `/private/tmp/…`.
  *Built:* `watch_links` matches an event against both the stored path and the
  resolved one (a missing file resolves through its folder). The stored path stays
  in the list because a Windows junction reports the path it was watched under.
- **Tests on macOS:** the temp folder is under `/var`, a symlink to `/private/var`.
  The portable crates' tests pass on Linux with `TMPDIR` behind a symlink, which
  stands in for that, and the whole suite passes on the macOS CI runner (APFS, which
  ignores case). NFD names on APFS still need a real Mac (backlog).

### 17.5 osu!stable under Wine (D-167)

*Decided 2026-12-12 (D-167 amended): none of the search below is built.* The user
chooses the Songs folder by hand; only the osu! app for macOS is found, by its fixed
place (`platform::macos::registered_osu_install`). The plan is kept for the record.

- `detect_songs_dir` and `detect_skins_dir` (`songs.rs`) read only
  `%LOCALAPPDATA%\osu!`. The registry fallback (`worker.rs` `registered_install`)
  reads `HKCR`. On macOS and Linux, search the usual prefixes:
  - osu-winello, Lutris and Bottles on Linux, and plain `~/.wine`
  - the osu! macOS app and Whisky or CrossOver on macOS
  - optionally, the `.osz` association in the prefix's `system.reg`
- `songs_dir_of` joins the `BeatmapDirectory` value directly. Under Wine it is a
  Windows path (`Z:\home\…\Songs`), which must go through `<prefix>/dosdevices/z:`.
- **Unverified:** the prefix locations, the `BeatmapDirectory` styles, and whether
  osu! under Wine saves `.osu` files in place or by rename (the file-watcher events
  differ). Record what we confirm in `findings.md`.

### 17.6 Audio

- `hs-audio/src/engine.rs` restarts the stream after `StreamInvalidated` or
  `DeviceNotAvailable` only `if cfg!(windows)`. Off Windows, playback stays silent
  after headphones are unplugged or PipeWire restarts. Restart on every OS.
- Reopening forces the old sample rate. WASAPI shared mode resamples for us, but
  CoreAudio and ALSA can refuse the rate. Agree on a rate the device supports instead.
- Handle all `cpal::SampleFormat` values. Some USB interfaces offer 24-bit only.
- *Built in Phase 2* (`hs-audio/src/engine.rs`): the restart runs on every OS.
  `choose_config` picks the device's default when it runs at the mixer's rate in a
  format we write, else another listed config at that rate (same channel count
  first, then the better format), else the best config at a rate the device does
  run, which `RateConverter` feeds by linear interpolation. The mixer keeps its rate
  either way, so the conformed project buffers stay valid. Windows keeps forcing the
  mixer rate on reopen, as WASAPI shared mode converts. Every PCM format (`i8` to
  `i64`, `u8` to `u64`, 24-bit, `f32`, `f64`) is written; a DSD-only device is
  refused with `EngineError::Format`. Hotplug on real hardware is still by hand
  (17.12).
- *Backlog cleanup (2026-12-09), on every OS:*
  - **Back-off.** `Keeper` (`engine.rs`) holds the one open stream. A stream that fails
    within 2 s of opening makes the next open wait 0.2 s, then 0.4 s and so on up to 5 s
    (`Backoff`), so a device that fails right after it opens is not opened and dropped in
    a loop. A stream that played longer than that and then failed (headphones pulled
    out) is still replaced at once.
  - **Late errors.** Each stream has its own failure flag (`Live`), raised only by its
    own error callback. An error from a stream that was already dropped, arriving late
    from the host's thread, raises a flag nothing reads, so it can't restart the stream
    that replaced it.
  - **Opening a device.** `config_for` uses the device's default when it plays at the
    mixer's rate in a format we write, and asks the device for its list of configs only
    when it doesn't. A default the stream can't write (DSD) with no configs listed is
    refused with the format named (`dsdu8`), not "none listed".
- **No device, or one that doesn't answer (D-209).** `Engine::start` gives the driver 5 s
  to open the first device and closing waits at most 2 s, so a stuck driver can't hang
  the app. Closing signals every stream, including a replacement still opening. Late
  callbacks output silence. Once the worker returns, the app leaves thread-local
  driver cleanup to finish on its own. Without an engine the project opens with a
  *No sound* warning. Speed and levels still work, and the playhead can seek across
  the whole editor timeline even if the song is missing or unreadable.
- Linux builds need `libasound2-dev`. `vorbis_rs` builds C code, so CI needs a C
  compiler.

### 17.7 Input and shortcuts

- The input checks already accept Ctrl or Cmd (`shortcuts.rs`, `timeline.rs`,
  `piano_roll.rs`), and saved bindings already read `cmd`. Still to do on macOS:
  - Show `⌘ ⌥ ⇧` in labels and keycaps.
  - IBM Plex Mono has no `⌘`, so add Inter as a Monospace fallback before Noto CJK,
    or write `Cmd`.
  - `theme::keycaps` splits on `+`.
- Text written into the UI: `Alt+F4` and `Ctrl+X/C/V` in `views.rs`, and the
  `Ctrl+…` strings in the `.ftl` files.
- Defaults: MacBooks have no Delete or Home key, so add Backspace for
  *Delete selection*. F1 and F6–F10 are media keys on macOS by default. winit's app
  menu takes Cmd+H, Cmd+M and Cmd+Q.
- The Easter egg in `app.rs` checks `Modifiers::CTRL` only.

*Built in Phase 5:*
- `shortcuts::Binding::display_for(macos)` formats macOS shortcuts in Apple modifier order
  (`⌥⇧⌘`) with `+` rendered directly as `⌘+` (stored `settings.json` bindings keep
  `Ctrl+…` and parse `Ctrl`/`Cmd`/`Command` on every OS). `theme::keycap_parts` splits
  both `Ctrl+Shift+Z` / `Ctrl++` and `⌘S` / `⇧⌘Z` / `⌘+` / `⌘+click` into separate
  keycaps.
- `theme::font_definitions` places `Inter` right behind `IBM Plex Mono` in
  `FontFamily::Monospace` (before `Noto Sans CJK`, which lacks `⌥`), so `⌘`, `⌥` and
  `⇧` render in both Proportional and Monospace without tofu boxes.
- On macOS, `Shortcut::DeleteSelection` defaults to `[Backspace, Delete]`, `views.rs`
  menu/sheet fixed labels use `⌘Q` / `⌘C` / `⌘X` / `⌘V` (`Alt+F4` / `Ctrl+…`
  elsewhere), and `Binding::reserved_for(true)` additionally reserves `⌘H`, `⌥⌘H`,
  `⌘M` and `⌘Q`.
- `app.rs` uses `shortcuts::encore_binding().pressed(i)`, matching both `Ctrl` and `Command`
  on `Ctrl/Cmd+Shift+Alt+H`.
- The shortcut search in App settings (D-161) uses `Binding::matches_search`: the text
  on screen, the stored form (`Ctrl+Shift+Z`) and, from two letters on, the modifier
  names `cmd`, `command`, `ctrl`, `control`, `opt`, `option`, `alt` and `shift` on
  every OS. Without that, macOS (which shows only `⌘ ⌥ ⇧`) found no binding by `cmd`.

### 17.8 Drum separation (D-168)

- Runtime names per OS: `worker.rs` `runtime_path`, `build.rs`, the `main.rs` DLL
  test, and the "onnxruntime.dll is missing" text.
- The fetch script gets a POSIX version. ONNX Runtime 1.31.1 comes from NuGet
  (`Microsoft.ML.OnnxRuntime`), and its RIDs for `linux-x64`, `linux-arm64`,
  `osx-arm64` and `osx-x64` are **unverified**.
- macOS signing: the dylib is ad-hoc signed with the rest of the `.app` (D-169).
  Without the hardened runtime, library validation does not apply, so it loads.
- `make-drums-model.ps1` uses `uv.exe`, `winget` and `.venv\Scripts`, and
  `requirements.txt` is locked for `x86_64-pc-windows-msvc`. Add
  `make-drums-model.sh` (mode `0755`) and lock files for each platform, chosen by
  `target_os` when the app writes them out.

*Built in Phase 6:*
- **Verified NuGet `Microsoft.ML.OnnxRuntime` 1.31.1 `.nupkg`** (SHA-256
  `6871ccbc97f3d5bdb4095a1dcec33aa78d56f6ed8de5980ef5fa1d9f2e7c679a`): ships
  `runtimes/linux-x64/native/libonnxruntime.so`
  (`a96f132e5eb5ca04e23a7d2fc1078fb95aa591e8d71d0f237702ece3a1e0f4ea`),
  `runtimes/linux-arm64/native/libonnxruntime.so`
  (`7e17c55d675be73f67a218dbecb55522395f61dafb3da03ebc7ade56a4c2f813`), and
  `runtimes/osx-arm64/native/libonnxruntime.dylib`
  (`2685dc296147c47b0dbd8e0615547b12fc0c445d158d1f374cbd0705d9626fdc`), plus
  `win-x64` and `win-arm64`. There is **no `osx-x64` or universal `osx`** binary
  in 1.31.1. `tools/fetch-onnxruntime.sh` checks both the `.nupkg` and the extracted
  library SHA-256 and writes the runtime and licenses into
  `crates/hitsounds-rs/runtime/`.
- **Runtime bundling and lookup:** `build.rs` copies the target OS's runtime and
  licenses into `target/<profile>/` on every OS. `worker.rs` `runtime_path_for`
  resolves `<exe_dir>/onnxruntime.dll` (Windows), `<exe_dir>/libonnxruntime.so`
  (Linux), `<app>/Contents/Frameworks/libonnxruntime.dylib` inside a macOS `.app`
  bundle, and `<exe_dir>/libonnxruntime.dylib` for unpackaged macOS binaries (`cargo
  run` / `cargo test`). `tools/package.sh` places `libonnxruntime.dylib` in
  `Contents/Frameworks/` (and licenses in `Contents/Resources/`) before ad-hoc signing
  with `codesign --force --deep --sign -` and `codesign --verify --deep --strict`,
  and includes `libonnxruntime.so` and licenses in the Linux tarball. `ci.yml` runs
  `tools/fetch-onnxruntime.sh` in both `check` and `test-build` on macOS and Linux.
- **Model export script and locked requirements:** `tools/demucs-export/make-drums-model.sh`
  (mode `0755`) mirrors `make-drums-model.ps1` using `uv` and Python 3.12 with
  `--require-hashes`. Locked requirements files cover Windows x86_64
  (`requirements.txt`), Linux x86_64 (`requirements-linux-x86_64.txt`, CPU PyTorch
  index), Linux aarch64 (`requirements-linux-aarch64.txt`, CPU PyTorch index), and
  macOS arm64 (`requirements-macos-arm64.txt`); Linux installs pass
  `--index-strategy unsafe-best-match` so PyPI and PyTorch's CPU wheel index work
  together while `--require-hashes` still enforces every archive hash. Intel macOS
  (`x86_64`) has no ONNX Runtime 1.31.1 NuGet binary and PyTorch dropped macOS x86_64
  wheels at 2.2.2 (before `torch.onnx.export`'s `dynamo=False` flag), so unsupported
  OS/arch pairs fail cleanly in `worker.rs` `model_bundle_for` instead of writing a
  broken script.
- **UI and copy:** removed the Phase 3a `cfg!(windows)` separation gating in Home
  setup, Stem menu, Project settings, and App settings, removed
  `separation-unavailable-here`, and parameterized runtime and script instructions
  across all six `.ftl` files via `$os`.
- **Verification:** `main.rs` `runtime_tests::onnx_runtime_loads_from_the_bundled_path`
  loads the bundled ONNX Runtime on Windows, Linux, and macOS (and fails in CI if not
  fetched). It finds the profile folder from the test binary with `profile_dir`, for
  Cargo's `deps/` layout and the newer `build/<package>/<hash>/out/` one, whatever the
  checkout's path contains. End-to-end separation of a real song and running
  `make-drums-model.sh` on Apple Silicon and Linux aarch64 stay **unverified** until
  Phase 8 real-machine testing (17.12).

### 17.9 Quit, dialogs and threads (macOS)

- **Unverified:** Cmd+Q may end the app without `close_requested`. That would skip
  the save prompt (`app.rs`) and `update::apply_on_exit`. The D-131 recovery copy
  should survive, because `exit()` does not run `Worker::drop`, but check it.
  Route Quit through `request_exit`.
- `rfd` runs a dialog started from another thread on the main thread on macOS. The
  worker opens about 19 dialogs, and `Worker::drop` joins the worker from the main
  thread, so the two can deadlock. Open dialogs from the UI thread, or start an
  `AsyncFileDialog` there.
- `crash::tell_user` shows an `rfd::MessageDialog` from the thread that panicked.
  On macOS it may hang, or panic if the app has not started yet. Write `crash.log`
  and stderr first.
- The project-creation flow saves `.hsproj` through `save_file` and then creates a
  folder. Check this against NSSavePanel and the portal dialog.

*Built in Phase 3a:*
- **Dialogs.** Windows is unchanged: the worker opens each dialog, owned by the main
  window. Off Windows the worker's `Picker` sends the dialog to the UI thread through
  `file_dialog::Client` and waits. The `Host` there starts it as an `rfd`
  `AsyncFileDialog` parented to the window (a sheet on macOS, the portal's parent on
  Linux) and polls it once per frame, so the window keeps drawing and no AppKit call
  runs off the main thread. `Worker::drop` drops the host before it joins, which
  answers a waiting dialog with "cancelled", so quitting with one open never hangs.
- **Quit.** winit's app delegate has no `applicationShouldTerminate:`, so Cmd+Q ended
  the process at once. `platform::install` adds the method to the delegate's class.
  The same method receives a logout or restart. The app publishes every frame whether
  a quit has to wait (`platform::set_quit_blocked`: unsaved changes or a running job,
  `Studio::quit_blocked`). With nothing to wait for the method answers
  `NSTerminateNow`, so a logout or restart goes on. Otherwise it answers
  `NSTerminateLater` and asks the app to close, and `app.rs` calls `request_exit`, so
  the save prompt (D-131) comes first.
  - *Leaving.* An approved exit (Discard, or a save that succeeded) goes the normal
    way: `depart` sends `ViewportCommand::Close`, eframe ends its loop, `Worker::drop`
    runs with `approved: true` and `window.ron` is saved. The process ends with the
    quit still waiting, and a logout that was waiting goes on because the app is gone.
  - *Never a yes from a frame.* The app does **not** call
    `replyToApplicationShouldTerminate:YES`: it makes AppKit terminate, and its
    `applicationWillTerminate:` runs winit 0.30's `will_terminate` -> `internal_exit` ->
    `EventHandler::handle`, which panics ("tried to handle event while another event is
    currently being handled") when the handler is already borrowed. `approve_exit` runs
    inside an egui frame, which winit runs inside that handler, and a panic in an
    Objective-C callback aborts, so `Worker::drop` and eframe's saving would never run
    and the discarded project's recovery copy would be offered back. `platform` has no
    call for yes at all.
  - *Refusing.* `platform::refuse_quit` replies `replyToApplicationShouldTerminate:NO`
    when the user cancels the prompt, the save fails or the worker is lost, so a logout
    stops. A NO doesn't terminate, so no `applicationWillTerminate:` follows and nothing
    reaches winit's handler.
  - *Why `NSTerminateNow` is safe.* AppKit calls the delegate method from `terminate:`,
    which the menu's Quit, the Dock's Quit and a logout's quit event reach from AppKit's
    own event dispatch, outside winit's handler (which is borrowed only while it runs the
    app's callbacks). The `applicationWillTerminate:` that follows finds it free.
  - Answering "cancel" from the method itself, as the first version did, stopped a
    logout even after the user discarded their work.

  **Unverified until a real Mac:** that the UI keeps drawing while AppKit waits on
  `NSTerminateLater` (it runs the run loop in the modal-panel mode, which belongs to
  the common modes winit observes); that closing the window ends the process while a
  quit is still waiting; that a NO reply is safe inside the frame (the header says only
  that the reply must be YES or NO); and the logout itself.

  An exit the user didn't approve (such as
  `Event::LoopExiting` from `applicationWillTerminate:`, a display server
  disconnect, or an eframe error exit) still drops `Studio` and runs `Worker::drop`,
  so `Worker::drop` passes `Studio::exit_approved` to `State::shut_down`, which
  removes the recovery copy only when the exit was approved or nothing is unsaved
  (while still cancelling any open dialog and joining the worker cleanly). When it
  keeps the copy, it first writes the project as it is in memory (`Autosave::finish`),
  because the busy interval (`AUTOSAVE_BUSY`, 10 s) or the idle wait (`AUTOSAVE_IDLE`,
  3 s) may be holding back the newest edit. The busy interval also restarts when a
  save makes the project clean, so the first edit after a save gets a copy at once.
  Normal editing keeps the D-131 cadence.
- **Crashes.** Off Windows `crash::tell_user` writes to stderr only, after
  `crash.log`: no dialog, so the hook can't hang on the main thread or need zenity.
  Stderr is invisible when the app starts from Finder or a launcher, so a crash that
  ends the app (release builds) also leaves `crash.notice` in the config folder, with
  the path of the log. On the next start `Studio` reads it (`crash::pending`) and, once
  the startup state is loaded and no other toast or dialog is up, shows a toast that
  stays until dismissed (`app-crash-notice`): "closed unexpectedly last time, the
  details are in `<path>`". The offer to restore the unsaved project, which usually
  follows a crash, is shown first and is not pushed aside. The marker is removed when
  the toast is shown, so the user is told once. A caught decoder panic (D-130) and a
  dev build, which keeps running, leave no marker. Windows keeps its dialog and reads
  no marker.


### 17.10 Copy

All six `.ftl` files name Windows, File Explorer, PowerShell, `make-drums-model.ps1`,
`onnxruntime.dll` and Ctrl/Alt. Use OS-neutral wording, or a Fluent argument for the
OS's own name (`Finder`, `Files`). The key-parity and glyph-coverage tests in
`i18n.rs` apply as before.

*Built in Phase 5:*
- Cross-platform `Windows` wording in all six `.ftl` files (display scale and
  reduce-motion settings) is now OS-neutral (`system`).
- `browser-help` selects `Explorer` / `Finder` / `file manager` via Fluent `$os`, and
  shortcut/gesture strings in all six `.ftl` files parameterize `$ctrl`, `$alt`,
  `$shift`, `$copy`, `$cut`, `$paste`, `$undo`, `$larger` and `$smaller` through
  `shortcuts::t` so macOS shows `⌘`/`⌥`/`⇧` while Windows and Linux keep `Ctrl`/`Alt`/`Shift`.
*Built in Phase 6:*
- Removed `separation-unavailable-here` and parameterized drum-separation runtime,
  script (`make-drums-model.ps1` / `make-drums-model.sh`), and file-manager
  instructions across all six `.ftl` files via `$os` (`shortcuts::t`).

### 17.11 Build, packaging and updates

- `eframe` is built with `default-features = false`, so Linux needs `x11` and
  `wayland`, plus winit's `wayland-dlopen` so X11-only systems don't need
  `libwayland-client`. We draw our own frame (D-164), so `wayland-csd-adwaita` is not
  needed in the end. *Phase 2* turns it on all the same, so the stock frame of 3a has
  decorations on compositors without server-side ones (GNOME); 3b drops it. `rfd`
  needs `xdg-portal`, `wayland` and an async runtime: `async-std`, because `tokio`
  would need a runtime the app doesn't run. Its message dialogs need `zenity` or
  `kdialog`, so startup errors also go to stderr (built).
- `winresource` moves to a Windows-only build dependency (built). The icon on macOS is a
  `.icns` with an `Info.plist`. On Linux it is a `.desktop` file whose name matches
  the app id `dev.hitsounds-rs.app`.
- Crash symbols: `.pdb` on Windows, `.dSYM` on macOS, and `split-debuginfo` or
  `objcopy --only-keep-debug` on Linux. Linux binaries otherwise carry their debug
  info inside.
- On macOS, `dirs` puts config and local data in the same folder
  (`Application Support`). That is fine. Put `updates/` in the cache folder.
- Packages (D-169), with no paid signing on any OS:
  - **macOS:** an ad-hoc-signed `.app` (`codesign --force --deep -s -`) in a `.dmg`.
    Build both arm64 and x86_64, or one universal binary with `lipo`. On first launch
    Gatekeeper blocks the app; the user allows it under System Settings → Privacy &
    Security → *Open Anyway*. The release notes and wiki show this, as they do for
    SmartScreen.
  - **Linux:** one AppImage, using the static type 2 runtime so `libfuse2` is not
    needed. Build it on the oldest supported glibc (an Ubuntu 22.04 runner or
    container). Don't bundle the GL, Wayland, X11 or ALSA libraries: they come from
    the host (`wayland-dlopen`). `--appimage-extract-and-run` covers systems without
    FUSE.
  - CI gets `macos-latest` and `ubuntu-22.04` jobs, and `package.sh` sits beside
    `package.ps1`. `SHA256SUMS.txt` lists the new files and is signed as before
    (D-128).
- Updater (`update.rs`, D-84, D-128, D-170):
  - On macOS and Linux it only checks, verifies the signed checksums, and opens the
    release page.
  - It refuses to check when the app folder is read-only, before it even asks
    GitHub. Run that check only for in-place updates on Windows.
  - It filters releases for `setup.exe` and `portable.zip` assets. Off Windows,
    look for the `.dmg` or `.AppImage` instead.
  - *Built in Phase 2:* off Windows the install kind is `Install::Notify`. It never
    checks the folder, needs no download folder, picks the newest release that has
    the signed `SHA256SUMS.txt`, verifies it, and reports `Status::Available` with
    the release page (`update-status-available`, and the *What's new* button opens
    it). `apply_on_exit` does nothing.
  - *Built in Phase 7 (2026-12-12):* the notice needs this OS's package in the
    release (`notice_asset`) and its line in the signed list, and a toast
    (`ToastAction::Available`, *What's new* or *Later*) announces it once per run.
- *Built in Phase 7 (2026-12-12):* `tools/package.sh` beside `package.ps1`.
  - **macOS:** the `.app` (with `Info.plist`, `.icns` and the dylib in
    `Contents/Frameworks/`), signed ad hoc, in a UDZO `.dmg` with a link to
    `/Applications`, plus a `.dSYM` zipped as a build file. Apple Silicon only.
  - **Linux:** an AppDir with `usr/bin/hitsounds-rs`, `libonnxruntime.so` beside it,
    the licenses, `dev.hitsounds-rs.app.desktop` (`StartupWMClass` is the app id) and
    its icon, packed by appimagetool 1.9.1 on the static type 2 runtime
    `20251108`, both pinned by SHA-256 and run from the cache folder. Built on
    ubuntu-22.04, so glibc 2.35 is the floor. The binary keeps its line tables.
  - **CI:** `test-build` uploads both packages on every run. A release runs
    `release` (Windows), `release-unix` (macOS, Linux) and `publish`, which writes
    one `SHA256SUMS.txt` over the four files, signs it for a tag (D-128), and drafts
    the release with `tools/release-notes.md` in front of the generated notes.
  - *Backlog cleanup (2026-12-09):* `zip`, which unpacks the portable archive, is a
    Windows-only dependency of `hitsounds-rs` and a dev-dependency elsewhere, where
    only the tests use it. `update::tidy` scans the exe folder for `.old` files and the
    staging folder only on Windows; it never touches a folder such as `/usr/bin` off
    Windows.

### 17.12 Tests and verification

- CI runs `cargo clippy --workspace --all-targets` and `cargo test --workspace` on all
  three OSes, UI tests included.
- Remove the `cfg(windows)` gates from tests that are not about Win32. Give the
  `C:\Windows\System32\where.exe` copy in the `update.rs` test, the `D:\Games\osu!`
  command tests in `worker.rs`, and the `paths.rs` tests a version for each OS.
  *Phase 2:* the app's tests run on every OS. Two stay Windows-only because they
  test Win32 itself: the `where.exe` test checks the Win32 share mode that locks a
  download only the Windows updater makes (D-170), and the `osu!.exe` command test
  moved to `platform/windows.rs` with the registry read it parses. The D-132 runtime
  load test (`main.rs` `runtime_tests`) now runs on Windows, macOS, and Linux
  (Phase 6).
- Round-trip tests: a project with `\` paths saved on Windows loads on Unix. Lookups
  ignore case on a case-sensitive temporary folder. `BeatmapDirectory` is converted
  through `dosdevices`.
- **By hand, on real machines:**
  - export on macOS and Linux, then play in osu! under Wine
  - drag and drop, and file paste (X11, Wayland, macOS)
  - CJK input methods (IBus/Fcitx5, macOS)
  - the window frame at 125% and 150% scale
  - trackpad scrolling
  - audio hotplug (AirPods, USB, PipeWire restart)
  - drum separation on Apple Silicon and Linux aarch64
  - byte-identical `vorbis_rs` output on ARM (`encode.rs` tests)

### 17.13 Build order

1. **Paths and file names** (17.4), on Windows first. These are pure-crate changes
   that tests can cover now, and they are safe on Windows.
2. **Compiles everywhere:** remove the gates, add `platform/` with no-op versions,
   fix the Cargo features and `build.rs`, and add the CI matrix. Move the audio
   restart (17.6) and the updater check (17.11) here too.
3. **Platform layer**, in two steps (user, 2026-12-06):
   - **3a, functional, on the stock window frame:** dialogs on the UI thread, Cmd+Q
     through `request_exit`, file paste and drop, locale, reveal and open folder, open
     URL, process lookup, crash dialog safety and local time. Its goal is an early
     `.app` to test by hand on a real Mac.
   - **3b, chrome polish**, after the 3a feedback: the shared egui title bar of D-164,
     with the macOS traffic lights, the frameless Linux window and its edge zones, and
     Alt+Space. The stock frame of 3a is a step on the way; D-164 still holds.
4. **osu! under Wine** (17.5), checked on real installs.
5. **Shortcuts and copy** (17.7, 17.10).
6. **Drum separation** (17.8).
7. **Packaging, signing and updates** (17.11).
8. **Hands-on QA** (17.12). Then update `CLAUDE.md`, the crate description, and the
   Windows wording in D-74, D-132 and D-133.

### 17.14 Open questions

None. OQ-14 to OQ-17 are answered in 17.15.

### 17.15 Settled in planning (don't ask again)

| Question | Answer |
|---|---|
| Should hitsounds-rs run on macOS and Linux? | **Yes**, with Windows unchanged as the reference (D-163) |
| Window frame | **One shared egui top bar on every OS, no stock frame anywhere** (OQ-14, D-164). Windows keeps `chrome.rs`. macOS: full-size content view with the native traffic lights. Linux: no decorations, egui drag and resize, X11 and Wayland natively. *Amended 2026-12-12: Linux keeps the stock frame* (D-164) |
| osu! under Wine | **Choose the Songs folder by hand**; only the osu! app for macOS is found, by its fixed place (user, 2026-12-12, D-167 amended) |
| When to merge into `main` | **Before packaging** (user, 2026-12-12), once Phases 1 to 6 were done and a tester had used the Mac build. The macOS title bar, packaging and the hand checks follow in a patch release, since made v1.2.0 (user, 2026-12-12) |
| Paid Apple Developer account, notarization? | **No, and none wanted**, as with SmartScreen on Windows. Ad-hoc-signed `.app` in a `.dmg`, *Open Anyway* on first launch (OQ-15, D-169) |
| Linux packages | **AppImage only**, no per-distro packages. It doesn't affect Wine users: the AppImage is not sandboxed and only reads and writes files in the prefix (OQ-16, D-169) |
| Updates on macOS and Linux | **Notify only:** check, verify, open the release page (OQ-17, D-170) |
| Order of the platform layer | **3a functional on the stock frame first**, for an early `.app` to test on a Mac; **3b chrome polish** (D-164) after that feedback (user, 2026-12-06) |
| How a phase is reviewed | Only Windows regressions, red CI, and real-user bugs or data loss in normal workflows block a phase; the rest goes to the roadmap's Backlog. At most 2 review rounds per phase, then the lead triages. A review starts only when CI is green on all three OSes (user, 2026-12-06) |
