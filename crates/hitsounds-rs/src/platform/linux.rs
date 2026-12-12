//! The Linux side of the platform layer (D-164), for X11 and Wayland alike.

use super::Owner;
use eframe::egui::{Context, Pos2, pos2};
use raw_window_handle::RawWindowHandle;
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};

thread_local! {
    /// The X11 window, when the app runs on X11.
    static X11_WINDOW: Cell<Option<u32>> = const { Cell::new(None) };
    /// The connection [`cursor_point`] asks the X server on, opened on first use.
    static X11: RefCell<Option<x11rb::rust_connection::RustConnection>> =
        const { RefCell::new(None) };
}

/// Keeps the X11 window for [`cursor_point`], and reads the animation setting.
/// `false`: the window keeps the stock frame, so the top bar draws no caption buttons
/// of its own. That is the Linux design, not a stand-in: the window manager's frame
/// keeps snapping, tiling and its own resize edges (D-164).
pub fn install(owner: Owner, _ctx: Context) -> bool {
    let window = match owner.window {
        Some(RawWindowHandle::Xlib(handle)) => u32::try_from(handle.window).ok(),
        Some(RawWindowHandle::Xcb(handle)) => Some(handle.window.get()),
        _ => None,
    };
    X11_WINDOW.set(window);
    read_reduce_motion();
    false
}

/// Quit always comes as a window close on Linux.
pub fn take_quit_request() -> bool {
    false
}

/// Nothing to publish: a close is asked of the app, never of the OS.
pub fn set_quit_blocked(_blocked: bool) {}

/// Nothing waits for an answer on Linux.
pub fn refuse_quit() {
    #[cfg(test)]
    super::quit_answers::note();
}

/// Where the mouse is over the window, in points (D-124). On X11 the window gets no
/// mouse moves while files are dragged over it, so ask the X server. Wayland has no
/// global pointer, and winit 0.30 takes no drops there, so egui's own pointer is the
/// answer.
pub fn cursor_point(ctx: &Context) -> Option<Pos2> {
    x11_pointer()
        .map(|(x, y)| {
            let scale = ctx.pixels_per_point();
            pos2(f32::from(x) / scale, f32::from(y) / scale)
        })
        .or_else(|| ctx.input(|i| i.pointer.latest_pos()))
}

/// The pointer in window pixels, from the X server.
fn x11_pointer() -> Option<(i16, i16)> {
    use x11rb::protocol::xproto::ConnectionExt as _;
    let window = X11_WINDOW.get()?;
    X11.with_borrow_mut(|slot| {
        if slot.is_none() {
            *slot = Some(x11rb::connect(None).ok()?.0);
        }
        // `reply` sends the request and waits for the answer, a single round trip.
        let reply = slot.as_ref()?.query_pointer(window).ok()?.reply();
        match reply {
            Ok(reply) => reply.same_screen.then_some((reply.win_x, reply.win_y)),
            Err(_) => {
                // A broken connection is opened again next time.
                *slot = None;
                None
            }
        }
    })
}

static REDUCE_MOTION: AtomicBool = AtomicBool::new(false);

/// Whether the desktop turned animations off. GNOME's setting, read once at start;
/// other desktops leave motion on.
pub fn reduce_motion() -> bool {
    REDUCE_MOTION.load(Ordering::Relaxed)
}

/// Reads GNOME's animation setting on a thread, so a slow or missing `gsettings`
/// never holds up the window.
fn read_reduce_motion() {
    let _ = std::thread::Builder::new()
        .name("reduce-motion".into())
        .spawn(|| {
            let output = Command::new("gsettings")
                .args(["get", "org.gnome.desktop.interface", "enable-animations"])
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .output();
            if let Ok(output) = output
                && output.status.success()
            {
                let off = String::from_utf8_lossy(&output.stdout).trim() == "false";
                REDUCE_MOTION.store(off, Ordering::Relaxed);
            }
        });
}

/// The user's language as a locale name such as `ja-JP` (D-150), from the POSIX
/// locale variables, then `LANGUAGE`'s first choice the app has a translation for, as
/// gettext reads them.
pub fn locale_name() -> Option<String> {
    locale_name_from(|name| std::env::var(name).ok())
}

/// [`locale_name`] with the environment injected, so a test needs no real variables.
fn locale_name_from(get: impl Fn(&str) -> Option<String>) -> Option<String> {
    let var = |name: &str| get(name).filter(|v| !v.is_empty());
    locale_from(
        var("LANGUAGE").as_deref(),
        var("LC_ALL")
            .or_else(|| var("LC_MESSAGES"))
            .or_else(|| var("LANG"))
            .as_deref(),
    )
}

/// gettext's rule: `LANGUAGE` is a list of choices in order of preference, used only
/// when the locale is not `C`. The first choice the app has a translation for wins, so
/// `fr:ja` shows Japanese. When it has none, the first choice stands and the app falls
/// back to English, as gettext does.
fn locale_from(language: Option<&str>, locale: Option<&str>) -> Option<String> {
    let base = super::unix::posix_locale_name(locale)?;
    let choices: Vec<String> = language
        .into_iter()
        .flat_map(|list| list.split(':'))
        .filter_map(|choice| super::unix::posix_locale_name(Some(choice)))
        .collect();
    choices
        .iter()
        .find(|choice| crate::i18n::Locale::from_language_tag(choice).is_some())
        .or(choices.first())
        .cloned()
        .or(Some(base))
}

/// Shows `path` selected in the file manager, through the
/// `org.freedesktop.FileManager1.ShowItems` D-Bus call that Files, Dolphin, Nemo and
/// others answer. Without it, opens the folder. Runs on a thread, so the UI never
/// waits for D-Bus.
pub fn reveal(path: &Path) {
    let path = super::unix::absolute(path);
    let _ = std::thread::Builder::new()
        .name("reveal".into())
        .spawn(move || {
            let shown = Command::new("dbus-send")
                .args([
                    "--session",
                    "--print-reply",
                    "--dest=org.freedesktop.FileManager1",
                    "--type=method_call",
                    "/org/freedesktop/FileManager1",
                    "org.freedesktop.FileManager1.ShowItems",
                ])
                .arg(format!("array:string:{}", file_uri(&path)))
                .arg("string:")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok_and(|status| status.success());
            if !shown {
                let mut command = super::unix::opener();
                command.arg(path.parent().unwrap_or(&path));
                super::unix::launch(command);
            }
        });
}

/// `file://` and the path, with every byte but the unreserved ones and `/`
/// percent-encoded. That keeps commas out, which `dbus-send` reads as separators in
/// an array.
fn file_uri(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut uri = String::from("file://");
    for &byte in path.as_os_str().as_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-_.~".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

/// The full path of the program process `pid` runs, if this user may ask (D-131).
/// A binary replaced since it started reads as `<path> (deleted)`; that process still
/// runs the app at `<path>`.
pub fn process_image(pid: u32) -> Option<PathBuf> {
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    let link = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
    let bytes = link.as_os_str().as_bytes();
    Some(match bytes.strip_suffix(b" (deleted)") {
        Some(path) => PathBuf::from(std::ffi::OsString::from_vec(path.to_vec())),
        None => link,
    })
}

/// The window as eframe opens it: Linux keeps the stock frame (D-164).
pub fn window_style(builder: eframe::egui::ViewportBuilder) -> eframe::egui::ViewportBuilder {
    builder
}

/// No window buttons sit in the top bar on Linux: they are in the stock frame above it.
pub fn place_top_bar(_ctx: &Context, _bar: eframe::egui::Rect) -> f32 {
    0.0
}

/// The stock frame moves the window, not the top bar.
pub const BAR_MOVES_WINDOW: bool = false;

/// None on Linux: osu! under Wine has no one place (Wine, osu-winello, Lutris, Bottles
/// and others each keep their own prefix), so the user chooses the Songs folder once
/// (D-167).
pub fn registered_osu_install() -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_process_runs_the_test_binary() {
        let exe = std::env::current_exe().unwrap();
        let image = process_image(std::process::id());
        assert_eq!(
            image.map(|p| p.canonicalize().unwrap()),
            exe.canonicalize().ok()
        );
    }

    #[test]
    fn language_is_a_choice_only_for_a_real_locale() {
        assert_eq!(
            locale_from(Some("ja:en"), Some("en_US.UTF-8")).as_deref(),
            Some("ja")
        );
        assert_eq!(
            locale_from(None, Some("ko_KR.UTF-8")).as_deref(),
            Some("ko-KR")
        );
        assert_eq!(locale_from(Some("ja"), Some("C")), None);
        assert_eq!(
            locale_from(Some(""), Some("ru_RU")).as_deref(),
            Some("ru-RU")
        );
    }

    #[test]
    fn language_picks_the_first_choice_the_app_has_a_translation_for() {
        for (language, expected) in [
            // The first supported entry wins, not the first entry.
            ("fr:ja", "ja"),
            ("fr:de:ko_KR.UTF-8:ja", "ko-KR"),
            // Traditional Chinese has no translation, Simplified does.
            ("zh_TW:zh_CN", "zh-CN"),
            ("zh_TW:ru", "ru"),
            // English is a translation too, and ends the search.
            ("de:en:ja", "en"),
            ("ja:fr", "ja"),
            // Empty and `C` entries name nothing.
            (":C::es", "es"),
            // None supported: the first choice stands, which shows English.
            ("fr:de", "fr"),
            ("fr_CA.UTF-8:de", "fr-CA"),
        ] {
            assert_eq!(
                locale_from(Some(language), Some("en_US.UTF-8")).as_deref(),
                Some(expected),
                "LANGUAGE={language}"
            );
        }
        // Nothing usable in the list: the locale itself.
        for language in ["", ":", "C:POSIX"] {
            assert_eq!(
                locale_from(Some(language), Some("ko_KR.UTF-8")).as_deref(),
                Some("ko-KR"),
                "LANGUAGE={language}"
            );
        }
        // A `C` locale ignores the list.
        assert_eq!(locale_from(Some("fr:ja"), Some("C")), None);
        assert_eq!(locale_from(Some("fr:ja"), Some("POSIX")), None);
    }

    /// The names the app asks the environment for, with these values.
    fn locale_in(environment: &[(&str, &str)]) -> Option<String> {
        locale_name_from(|name| {
            environment
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        })
    }

    #[test]
    fn the_locale_variables_keep_their_precedence() {
        // LC_ALL beats LC_MESSAGES, which beats LANG.
        let all = [
            ("LC_ALL", "ja_JP.UTF-8"),
            ("LC_MESSAGES", "ko_KR.UTF-8"),
            ("LANG", "ru_RU.UTF-8"),
        ];
        assert_eq!(locale_in(&all).as_deref(), Some("ja-JP"));
        assert_eq!(locale_in(&all[1..]).as_deref(), Some("ko-KR"));
        assert_eq!(locale_in(&all[2..]).as_deref(), Some("ru-RU"));
        // An empty variable is as good as unset.
        assert_eq!(
            locale_in(&[("LC_ALL", ""), ("LANG", "es_ES.UTF-8")]).as_deref(),
            Some("es-ES")
        );
        // LANGUAGE leads only when the locale is a real one.
        assert_eq!(
            locale_in(&[("LANGUAGE", "fr:ja"), ("LANG", "en_US.UTF-8")]).as_deref(),
            Some("ja")
        );
        assert_eq!(
            locale_in(&[("LANGUAGE", "fr:ja"), ("LC_ALL", "C"), ("LANG", "ko_KR")]),
            None
        );
        assert_eq!(locale_in(&[("LANGUAGE", "fr:ja")]), None);
        assert_eq!(locale_in(&[]), None);
    }

    #[test]
    fn file_uris_keep_commas_and_spaces_out() {
        assert_eq!(
            file_uri(Path::new("/home/a b/x,y ü-1.wav")),
            "file:///home/a%20b/x%2Cy%20%C3%BC-1.wav"
        );
    }
}
