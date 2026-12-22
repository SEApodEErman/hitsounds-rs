//! The part of the platform layer (D-164) that macOS and Linux share. What differs
//! between them is in `macos.rs` and `linux.rs`. Linux keeps the stock window frame,
//! and macOS draws the top bar under its traffic lights (D-164, cross-platform.md §17.3).

use eframe::egui::{Context, Event, Key, Rect, Vec2};
use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The main window, for the platform calls that need it (the macOS pointer and quit
/// hook, the X11 pointer). Unlike on Windows, the worker never gets it: its file
/// dialogs run on the UI thread, parented there (cross-platform.md §17.9, `file_dialog`).
#[derive(Clone, Copy)]
pub struct Owner {
    pub(super) window: Option<RawWindowHandle>,
}

impl Owner {
    pub fn new(window: &impl HasWindowHandle) -> Result<Self, HandleError> {
        Ok(Self {
            window: window.window_handle().ok().map(|handle| handle.as_raw()),
        })
    }

    #[cfg(test)]
    pub fn for_test() -> Self {
        Self { window: None }
    }
}

/// Where the top bar's drag area and maximize button are, for a window procedure.
/// Neither OS needs it: Linux has the stock frame, and on macOS the top bar starts
/// the drag through egui ([`BAR_MOVES_WINDOW`](super::BAR_MOVES_WINDOW)).
pub fn layout(_drag: Rect, _max: Rect, _pixels_per_point: f32) {}

/// `false`: the caller sets the minimum size through eframe, which is right for the
/// stock frame.
pub fn set_min_size(_size: Vec2, _pixels_per_point: f32) -> bool {
    false
}

/// `None`: eframe saves the window size itself on the stock frame (cross-platform.md
/// cross-platform.md §17.3).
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

/// Alt+Space as a transport key (D-46). Not on Linux, where most window managers
/// open their window menu with it.
// TODO(port backlog): on macOS, read Option+Space from egui input.
pub fn take_alt_space() -> bool {
    false
}

#[derive(Default)]
struct Paste {
    /// V is held as a plain key, which egui saw pressed.
    v_down: bool,
    /// This press of Ctrl/Cmd+V already came as text and was looked at.
    seen: bool,
    pasted: Vec<PathBuf>,
}

impl Paste {
    /// Whether this frame's events hold the paste shortcut: as text, or bare (only
    /// V's release). Either is reported once per press.
    fn scan(&mut self, events: &[Event]) -> (bool, bool) {
        let (mut text, mut bare_release) = (false, false);
        for event in events {
            match event {
                Event::Key {
                    key: Key::V,
                    pressed: true,
                    ..
                } => {
                    self.v_down = true;
                    self.seen = false;
                }
                Event::Paste(_) => text |= !std::mem::replace(&mut self.seen, true),
                Event::Key {
                    key: Key::V,
                    pressed: false,
                    ..
                } => {
                    bare_release |= !self.v_down && !self.seen;
                    self.v_down = false;
                    self.seen = false;
                }
                _ => {}
            }
        }
        (text, bare_release)
    }
}

thread_local! {
    static PASTE: RefCell<Paste> = RefCell::default();
}

/// Watches for Ctrl+V (Cmd+V on macOS) with files on the clipboard (D-124), once per
/// frame before the editor reads its input.
///
/// egui-winit turns the shortcut into `Event::Paste` when the clipboard holds text,
/// and into nothing when it holds only files, and it never passes on V's press. The
/// release of V still arrives, so a release with no press before it is the shortcut.
/// Files copied in Finder also carry their names as text: when files are found, that
/// text paste is dropped, so it doesn't paste hits (D-88) as Explorer's files don't.
///
/// `text_focus` is whether a text field has focus. The app ignores pasted files then
/// (`Studio::take_files`), so the clipboard is left alone and the text paste stays: it
/// is the only thing the user asked for.
pub fn watch_paste(ctx: &Context, text_focus: bool) {
    watch_paste_with(ctx, text_focus, clipboard_files);
}

/// [`watch_paste`] with the clipboard read injected, so a test needs no clipboard.
fn watch_paste_with(ctx: &Context, text_focus: bool, read: impl FnOnce() -> Vec<PathBuf>) {
    let (text, bare_release) =
        ctx.input(|input| PASTE.with_borrow_mut(|paste| paste.scan(&input.events)));
    if !(text || bare_release) || text_focus {
        return;
    }
    let files = read();
    if files.is_empty() {
        return;
    }
    if text {
        ctx.input_mut(|input| input.events.retain(|e| !matches!(e, Event::Paste(_))));
    }
    PASTE.with_borrow_mut(|paste| paste.pasted = files);
    ctx.request_repaint();
}

/// Files pasted with Ctrl/Cmd+V since the last call (D-124).
pub fn take_pasted_files() -> Vec<PathBuf> {
    PASTE.with_borrow_mut(|paste| std::mem::take(&mut paste.pasted))
}

/// The files on the clipboard: file URLs on macOS (Finder's Copy), `text/uri-list` on
/// X11 (and on Wayland through XWayland), as best effort (cross-platform.md §17.3).
fn clipboard_files() -> Vec<PathBuf> {
    arboard::Clipboard::new()
        .and_then(|mut clipboard| clipboard.get().file_list())
        .unwrap_or_default()
}

/// The QA hook's Ctrl+V clipboard read (D-124).
#[cfg(debug_assertions)]
pub fn paste_clipboard_files() {
    let files = clipboard_files();
    if !files.is_empty() {
        PASTE.with_borrow_mut(|paste| paste.pasted = files);
    }
}

/// `ja_JP.UTF-8@euro` → `ja-JP`. `C` and `POSIX` name no language.
pub(super) fn posix_locale_name(value: Option<&str>) -> Option<String> {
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
pub(super) fn opener() -> Command {
    Command::new(if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    })
}

/// `path` made absolute, so it starts with `/` and an opener can never read it as an
/// option, even when its name starts with `-`.
pub(super) fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| Path::new("/").join(path))
}

/// Runs `command` without waiting for it, and reaps it on a thread so it leaves no
/// zombie process. `false` when it could not start. Arguments go to the program as
/// they are, with no shell, so spaces and any Unicode in them are safe.
pub(super) fn launch(mut command: Command) -> bool {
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

/// Opens `path` as a folder in the file manager (D-160). Returns `false` when the
/// folder doesn't exist or no opener could start.
pub fn open_folder(path: &Path) -> bool {
    if !path.is_dir() {
        return false;
    }
    let mut command = opener();
    command.arg(absolute(path));
    launch(command)
}

/// Opens a page the caller has already checked in the default browser.
pub fn open_url(url: &str) {
    // Callers pass only `https://` links, which can't be read as an option.
    if url.starts_with('-') {
        return;
    }
    let mut command = opener();
    command.arg(url);
    launch(command);
}

/// Nothing to do: Unix has no DLL search to narrow, and ONNX Runtime is loaded by
/// full path (D-132, D-168).
pub fn harden_dll_search() {}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::Modifiers;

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
        // The C library's idea of now, against the clock: within a day of UTC.
        let utc_days = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs()
            / 86_400;
        let days = days_from_civil(t.year, t.month, t.day);
        assert!(days.abs_diff(utc_days as i64) <= 1, "{t:?}");
    }

    /// Days since 1970-01-01 of a Gregorian date.
    fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
        let y = i64::from(year) - i64::from(month <= 2);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let m = i64::from(month);
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(day) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    #[test]
    fn a_folder_that_is_not_there_is_not_opened() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!open_folder(&dir.path().join("missing")));
    }

    #[test]
    fn paths_given_to_an_opener_never_start_with_a_dash() {
        for name in ["-R", "--help", "-a b ü.wav"] {
            let path = absolute(Path::new(name));
            assert!(path.is_absolute(), "{path:?}");
            assert!(path.to_string_lossy().starts_with('/'), "{path:?}");
            assert!(path.ends_with(name), "{path:?}");
        }
    }

    fn key(key: Key, pressed: bool) -> Event {
        Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers: Modifiers::COMMAND,
        }
    }

    #[test]
    fn the_paste_shortcut_is_seen_with_or_without_text_on_the_clipboard() {
        let mut paste = Paste::default();
        // Only files on the clipboard: no press and no text, just V's release.
        assert_eq!(paste.scan(&[key(Key::V, false)]), (false, true));
        // Text too: the paste event, then a release that asks nothing more.
        assert_eq!(paste.scan(&[Event::Paste("a.wav".into())]), (true, false));
        assert_eq!(paste.scan(&[key(Key::V, false)]), (false, false));
        // Both in one frame.
        assert_eq!(
            paste.scan(&[Event::Paste("a.wav".into()), key(Key::V, false)]),
            (true, false)
        );
        // Typing a plain v is no paste.
        assert_eq!(paste.scan(&[key(Key::V, true)]), (false, false));
        assert_eq!(paste.scan(&[key(Key::V, false)]), (false, false));
        // A paste key held down repeats as text each time.
        assert_eq!(
            paste.scan(&[Event::Paste("a".into()), Event::Paste("a".into())]),
            (true, false)
        );
    }

    /// One frame whose input holds `events`, run through [`watch_paste_with`] with
    /// `clipboard` as the files on the clipboard. Returns the events the rest of the
    /// frame sees, whether the clipboard was read, and the files taken.
    fn paste_frame(
        events: Vec<Event>,
        text_focus: bool,
        clipboard: &[&str],
    ) -> (Vec<Event>, bool, Vec<PathBuf>) {
        // Each frame is its own paste press, so the shortcut's state starts afresh.
        PASTE.with_borrow_mut(|paste| *paste = Paste::default());
        let ctx = Context::default();
        let (mut seen, mut read) = (Vec::new(), false);
        let _ = ctx.run(
            eframe::egui::RawInput {
                events,
                ..Default::default()
            },
            |ctx| {
                watch_paste_with(ctx, text_focus, || {
                    read = true;
                    clipboard.iter().map(PathBuf::from).collect()
                });
                seen = ctx.input(|input| input.events.clone());
            },
        );
        (seen, read, take_pasted_files())
    }

    fn pastes(events: &[Event]) -> Vec<&str> {
        events
            .iter()
            .filter_map(|e| match e {
                Event::Paste(text) => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn text_pasted_into_a_focused_field_survives_files_on_the_clipboard() {
        // Finder puts the files and their names on the pasteboard together. A text field
        // ignores the files, so the names are the paste.
        let (seen, read, files) =
            paste_frame(vec![Event::Paste("a.wav".into())], true, &["/music/a.wav"]);
        assert_eq!(pastes(&seen), ["a.wav"]);
        assert!(!read, "files nobody will use are not read");
        assert!(files.is_empty());
        // Files alone: no text to keep, and the shortcut is still left alone.
        let (_, read, files) = paste_frame(vec![key(Key::V, false)], true, &["/music/a.wav"]);
        assert!(!read);
        assert!(files.is_empty());
    }

    #[test]
    fn files_are_taken_and_their_names_dropped_when_no_field_has_focus() {
        let (seen, read, files) =
            paste_frame(vec![Event::Paste("a.wav".into())], false, &["/music/a.wav"]);
        assert!(pastes(&seen).is_empty(), "the names must not paste as text");
        assert!(read);
        assert_eq!(files, [PathBuf::from("/music/a.wav")]);
        // Files alone arrive as V's release.
        let (_, read, files) = paste_frame(vec![key(Key::V, false)], false, &["/music/a.wav"]);
        assert!(read);
        assert_eq!(files, [PathBuf::from("/music/a.wav")]);
    }

    #[test]
    fn plain_text_is_pasted_whether_or_not_a_field_has_focus() {
        for text_focus in [false, true] {
            let (seen, _, files) = paste_frame(vec![Event::Paste("hello".into())], text_focus, &[]);
            assert_eq!(pastes(&seen), ["hello"], "text_focus {text_focus}");
            assert!(files.is_empty());
        }
    }
}
