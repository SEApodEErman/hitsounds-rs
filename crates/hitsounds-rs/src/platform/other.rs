//! The macOS and Linux side of the platform layer (D-164). Phase 2 of the port runs
//! these OSes on the stock window frame with simple stand-ins. None of them panics;
//! each falls back to what the app does when the feature is missing. A
//! `TODO(port 3a)` is replaced by the functional platform layer, a `TODO(port 3b)` by
//! the shared title bar (design §17.3, §17.13).

use eframe::egui::{Context, Pos2, Rect, Vec2};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The parent for native dialogs. Off Windows it names no window, so `rfd` opens its
/// dialogs unparented.
// TODO(port 3a): open dialogs on the UI thread (§17.9), which needs no owner at all.
#[derive(Clone, Copy)]
pub struct Owner;

impl Owner {
    pub fn new(_window: &impl HasWindowHandle) -> Result<Self, HandleError> {
        Ok(Self)
    }
}

impl HasWindowHandle for Owner {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        Err(HandleError::NotSupported)
    }
}

impl HasDisplayHandle for Owner {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Err(HandleError::NotSupported)
    }
}

/// Installs the custom window frame. `false`: the window keeps the stock frame, so the
/// top bar draws no caption buttons of its own.
// TODO(port 3b): the shared egui title bar (traffic lights on macOS, a frameless
// window with edge zones on Linux).
pub fn install(_owner: Owner, _ctx: Context) -> bool {
    false
}

/// Where the top bar's drag area and maximize button are. The stock frame needs
/// neither.
// TODO(port 3b): drive `StartDrag` and the maximize hover from these.
pub fn layout(_drag: Rect, _max: Rect, _pixels_per_point: f32) {}

/// `false`: the caller sets the minimum size through eframe, which is right for the
/// stock frame.
pub fn set_min_size(_size: Vec2, _pixels_per_point: f32) -> bool {
    false
}

/// `None`: eframe saves the window size itself on the stock frame (§17.3).
pub fn restore_rect() -> Option<Rect> {
    None
}

/// `None`, as [`restore_rect`].
pub fn scale_factor() -> Option<f32> {
    None
}

/// The stock frame draws its own maximize button.
pub fn maximize_hovered() -> bool {
    false
}

/// Alt+Space as a transport key (D-46).
// TODO(port 3b): read Alt+Space from egui input.
pub fn take_alt_space() -> bool {
    false
}

/// Files pasted with Ctrl+V (D-124). None yet off Windows.
// TODO(port 3a): `NSPasteboard` file URLs on macOS, `text/uri-list` on Linux.
pub fn take_pasted_files() -> Vec<PathBuf> {
    Vec::new()
}

/// Where the mouse is over the window, in points (D-124). egui's own pointer, since
/// Wayland has no global cursor position.
// TODO(port 3a): check the drop position on macOS and on X11, where egui may see no
// pointer moves during an outside drag.
pub fn cursor_point(ctx: &Context) -> Option<Pos2> {
    ctx.input(|i| i.pointer.latest_pos())
}

/// The QA hook's Ctrl+V clipboard read (D-124). Nothing to read yet.
// TODO(port 3a): read the clipboard's files as `take_pasted_files` will.
#[cfg(debug_assertions)]
pub fn paste_clipboard_files() {}

/// Whether the OS asks for less motion. Off for now.
// TODO(port 3a): the `NSWorkspace` setting on macOS, the GTK or portal one on Linux.
pub fn reduce_motion() -> bool {
    false
}

/// The user's language as a locale name such as `ja-JP` (D-150), from the POSIX
/// locale variables.
// TODO(port 3a): the preferred languages from `NSLocale` on macOS, where an app
// started from Finder has no `LANG`.
pub fn locale_name() -> Option<String> {
    let var = |name| std::env::var(name).ok();
    posix_locale_name(
        var("LC_ALL")
            .filter(|v| !v.is_empty())
            .or_else(|| var("LC_MESSAGES").filter(|v| !v.is_empty()))
            .or_else(|| var("LANG"))
            .as_deref(),
    )
}

/// `ja_JP.UTF-8@euro` → `ja-JP`. `C` and `POSIX` name no language.
fn posix_locale_name(value: Option<&str>) -> Option<String> {
    let name = value?.split(['.', '@']).next()?.trim();
    (!name.is_empty() && name != "C" && name != "POSIX").then(|| name.replace('_', "-"))
}

/// The time now in the user's time zone, from the C library.
pub fn local_time() -> super::LocalTime {
    // SAFETY: `time` with a null pointer only returns the time. `localtime_r` and
    // `gmtime_r` write only the `tm` they are given and return null on failure.
    let tm = unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() {
            libc::gmtime_r(&now, &mut tm);
        }
        tm
    };
    let part = |v: libc::c_int| u32::try_from(v).unwrap_or(0);
    super::LocalTime {
        year: tm.tm_year + 1900,
        month: part(tm.tm_mon + 1),
        day: part(tm.tm_mday),
        hour: part(tm.tm_hour),
        minute: part(tm.tm_min),
        second: part(tm.tm_sec).min(59),
    }
}

/// The program that opens files, folders and URLs with the user's default app.
fn opener() -> Command {
    Command::new(if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    })
}

/// Runs `command` without waiting for it, and reaps it on a thread so it leaves no
/// zombie process. `false` when it could not start.
fn launch(mut command: Command) -> bool {
    match command.spawn() {
        Ok(mut child) => {
            let _ = std::thread::Builder::new()
                .name("opener".into())
                .spawn(move || child.wait());
            true
        }
        Err(_) => false,
    }
}

/// Shows `path` in the file manager: selected in Finder, or its folder on Linux.
// TODO(port 3a): select the file on Linux through D-Bus `FileManager1.ShowItems`.
pub fn reveal(path: &Path) {
    let mut command = opener();
    if cfg!(target_os = "macos") {
        command.arg("-R").arg(path);
    } else {
        command.arg(path.parent().unwrap_or(path));
    }
    launch(command);
}

/// Opens `path` as a folder in the file manager (D-160). Returns `false` when the
/// folder doesn't exist or no opener could start.
pub fn open_folder(path: &Path) -> bool {
    if !path.is_dir() {
        return false;
    }
    let mut command = opener();
    command.arg(path);
    launch(command)
}

/// Opens a page the caller has already checked in the default browser.
pub fn open_url(url: &str) {
    let mut command = opener();
    command.arg(url);
    launch(command);
}

/// The full path of the program process `pid` runs, if this user may ask.
// TODO(port 3a): `proc_pidpath` on macOS.
pub fn process_image(pid: u32) -> Option<PathBuf> {
    if cfg!(target_os = "linux") {
        std::fs::read_link(format!("/proc/{pid}/exe")).ok()
    } else {
        None
    }
}

/// Nothing to do: Unix has no DLL search to narrow, and ONNX Runtime is loaded by
/// full path (D-132, D-168).
pub fn harden_dll_search() {}

/// The osu!stable install the OS registered for `.osz` files. Not found off Windows.
// TODO(port 4): look in the usual Wine prefixes (D-167).
pub fn registered_osu_install() -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn posix_locale_names_become_locale_tags() {
        for (value, expected) in [
            (Some("ja_JP.UTF-8"), Some("ja-JP")),
            (Some("zh_CN.utf8@pinyin"), Some("zh-CN")),
            (Some("ko"), Some("ko")),
            (Some("C"), None),
            (Some("C.UTF-8"), None),
            (Some("POSIX"), None),
            (Some(""), None),
            (None, None),
        ] {
            assert_eq!(posix_locale_name(value).as_deref(), expected, "{value:?}");
        }
    }

    #[test]
    fn local_time_is_a_real_date() {
        let t = local_time();
        assert!(t.year >= 2024, "{t:?}");
        assert!(
            (1..=12).contains(&t.month) && (1..=31).contains(&t.day),
            "{t:?}"
        );
        assert!(t.hour < 24 && t.minute < 60 && t.second < 60, "{t:?}");
    }

    #[test]
    fn a_folder_that_is_not_there_is_not_opened() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!open_folder(&dir.path().join("missing")));
    }

    #[test]
    fn this_process_runs_the_test_binary() {
        let image = process_image(std::process::id());
        if cfg!(target_os = "linux") {
            let exe = std::env::current_exe().unwrap();
            assert_eq!(
                image.map(|p| p.canonicalize().unwrap()),
                exe.canonicalize().ok()
            );
        } else {
            assert_eq!(image, None);
        }
    }
}
