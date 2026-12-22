//! The macOS side of the platform layer (D-164): AppKit calls, all made on the main
//! thread, where the window lives.

use super::Owner;
use eframe::egui::{Context, Pos2, Rect, ViewportBuilder, pos2};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::sel;
use objc2_app_kit::{
    NSApplication, NSEvent, NSView, NSWindow, NSWindowButton, NSWindowStyleMask, NSWorkspace,
};
use objc2_foundation::{NSLocale, NSPoint};
use raw_window_handle::RawWindowHandle;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

thread_local! {
    /// The window's content view, kept alive while the app runs.
    static VIEW: RefCell<Option<Retained<NSView>>> = const { RefCell::new(None) };
}

/// Set by Cmd+Q, the app menu's Quit, the Dock's Quit, or a logout or restart, until
/// the app takes it.
static QUIT: AtomicBool = AtomicBool::new(false);
/// Whether a quit must wait for the app: a project has unsaved changes or a job is
/// running. The app publishes it every frame ([`set_quit_blocked`]). It starts `true`,
/// so a quit before the first frame still goes through the save prompt.
static QUIT_BLOCKED: AtomicBool = AtomicBool::new(true);
/// A quit was answered with `NSTerminateLater`, so AppKit is still waiting for a
/// reply. The app only ever sends the refusal ([`refuse_quit`]); to let the quit go on
/// it closes itself instead.
static REPLY_OWED: AtomicBool = AtomicBool::new(false);
static CONTEXT: OnceLock<Context> = OnceLock::new();

/// Keeps the window for [`cursor_point`] and routes Quit through the save prompt
/// (D-131). `false`: the traffic lights are the window's buttons, so the top bar draws
/// none of its own ([`window_style`], D-164).
pub fn install(owner: Owner, ctx: Context) -> bool {
    let _ = CONTEXT.set(ctx);
    if let Some(RawWindowHandle::AppKit(handle)) = owner.window
        && MainThreadMarker::new().is_some()
    {
        // SAFETY: the handle names the window's live NSView, on its own thread.
        let view = unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<NSView>()) };
        VIEW.with_borrow_mut(|slot| *slot = view);
    }
    install_quit_hook();
    false
}

/// `NSApplicationTerminateReply`: quit now.
const TERMINATE_NOW: usize = 1;
/// `NSApplicationTerminateReply`: wait; the app calls
/// `replyToApplicationShouldTerminate:` when it has decided.
const TERMINATE_LATER: usize = 2;

/// What `applicationShouldTerminate:` answers. With nothing to ask the user, quit at
/// once: that is what lets a logout or restart go on. Otherwise `NSTerminateLater`,
/// which holds the quit while the app asks to save (D-131). When the user decides to
/// leave, the app closes itself (the normal close path) and the process ends with the
/// quit still waiting; when the user cancels, [`refuse_quit`] tells AppKit. Answering
/// "cancel" here instead would stop a logout for good, even after the user chose to
/// discard.
fn terminate_reply(blocked: bool) -> usize {
    if blocked {
        TERMINATE_LATER
    } else {
        TERMINATE_NOW
    }
}

/// winit's app delegate doesn't answer `applicationShouldTerminate:`, so Cmd+Q and
/// the menus' Quit end the process at once, without the save prompt (cross-platform.md
/// cross-platform.md §17.9). This adds the method to the delegate's class. It answers as
/// [`terminate_reply`] says, and when the quit has to wait it asks the app to close,
/// which then asks to save, as closing the window does (D-131). The same method receives
/// a logout or restart. An approved close ends the event loop without asking the delegate
/// again.
///
/// AppKit calls this method from `terminate:`, which the menu's Quit, the Dock's Quit
/// and a logout's quit event reach from AppKit's own event dispatch. That is outside
/// winit's event handler, which is borrowed only while it runs the app's callbacks (the
/// egui frame among them). So answering `NSTerminateNow` here is safe: the
/// `applicationWillTerminate:` that follows gets to winit's handler while it is free.
/// Nothing in the app may make AppKit terminate from inside a frame (see
/// [`refuse_quit`]).
fn install_quit_hook() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    let Some(delegate) = app.delegate() else {
        return;
    };
    let object: &AnyObject = delegate.as_ref();
    let class: &AnyClass = object.class();
    unsafe extern "C-unwind" fn should_terminate(
        _this: *mut AnyObject,
        _cmd: Sel,
        _sender: *mut AnyObject,
    ) -> usize {
        let reply = terminate_reply(QUIT_BLOCKED.load(Ordering::SeqCst));
        if reply == TERMINATE_LATER {
            REPLY_OWED.store(true, Ordering::SeqCst);
            QUIT.store(true, Ordering::SeqCst);
            if let Some(ctx) = CONTEXT.get() {
                ctx.request_repaint();
            }
        }
        reply
    }
    let imp: unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> usize =
        should_terminate;
    // SAFETY: the types string matches the function: returns an NSUInteger (`Q`),
    // takes self (`@`), the selector (`:`) and the sender (`@`). `class_addMethod`
    // does nothing when the class already has the method.
    unsafe {
        objc2::ffi::class_addMethod(
            (class as *const AnyClass).cast_mut(),
            sel!(applicationShouldTerminate:),
            std::mem::transmute::<
                unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> usize,
                Imp,
            >(imp),
            c"Q@:@".as_ptr(),
        );
    }
}

/// Whether a quit has to wait for the user (unsaved changes) or a job. The app calls it
/// every frame, so `applicationShouldTerminate:` can answer without asking the UI.
pub fn set_quit_blocked(blocked: bool) {
    QUIT_BLOCKED.store(blocked, Ordering::SeqCst);
}

/// Whether a quit that has to wait was asked for, from the menu, with Cmd+Q, or by a
/// logout or restart, since the last call. The app takes it as a close request.
pub fn take_quit_request() -> bool {
    QUIT.swap(false, Ordering::SeqCst)
}

/// Tells AppKit that a quit it was told to wait for is off, and with it a logout: the
/// user cancelled the save prompt, the save failed, or the worker is lost. Does nothing
/// when no quit is waiting, so the app may call it whenever it gives up an exit. AppKit
/// wants the reply on the main thread, where the UI runs.
///
/// There is deliberately no way to answer yes. `replyToApplicationShouldTerminate:YES`
/// makes AppKit terminate, and its `applicationWillTerminate:` runs winit's
/// `will_terminate` -> `internal_exit` -> `EventHandler::handle`. The app calls this
/// from inside an egui frame, which winit runs inside that same handler, so winit 0.30
/// panics ("tried to handle event while another event is currently being handled") in
/// an Objective-C callback, which aborts: `Worker::drop` never runs and eframe saves
/// nothing. An approved exit goes the normal way instead: `ViewportCommand::Close`
/// ends eframe's loop, the `Worker` drops with `approved: true`, `window.ron` is saved
/// and the process ends, and a logout that was waiting goes on because the app is gone.
///
/// A refusal ends the wait without terminating. AppKit's header says only that the reply
/// must be YES or NO once the app has decided; a NO doesn't terminate, so no
/// `applicationWillTerminate:` follows and nothing reaches winit's handler.
pub fn refuse_quit() {
    #[cfg(test)]
    super::quit_answers::note();
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    if REPLY_OWED.swap(false, Ordering::SeqCst) {
        NSApplication::sharedApplication(mtm).replyToApplicationShouldTerminate(false);
    }
}

/// Where the mouse is over the window, in points (D-124). AppKit sends the view no
/// mouse moves while files are dragged over it, so egui's pointer is stale then; ask
/// AppKit where the mouse is instead.
pub fn cursor_point(ctx: &Context) -> Option<Pos2> {
    let appkit = VIEW.with_borrow(|view| {
        let view = view.as_ref()?;
        let window = view.window()?;
        let in_window = window.convertPointFromScreen(NSEvent::mouseLocation());
        let in_view = view.convertPoint_fromView(in_window, None);
        let y = if view.isFlipped() {
            in_view.y
        } else {
            view.bounds().size.height - in_view.y
        };
        // AppKit points are egui points before the app's own zoom (D-68).
        let zoom = ctx.zoom_factor();
        Some(pos2(in_view.x as f32 / zoom, y as f32 / zoom))
    });
    appkit.or_else(|| ctx.input(|i| i.pointer.latest_pos()))
}

/// Whether *Reduce motion* is on in System Settings → Accessibility → Display.
pub fn reduce_motion() -> bool {
    NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

/// The first of the user's preferred languages, such as `ja-JP` or `zh-Hans-CN`
/// (D-150). An app started from Finder has no `LANG`, so this asks the system, and
/// reads `LANG` only when the system names no language.
pub fn locale_name() -> Option<String> {
    let first = NSLocale::preferredLanguages()
        .firstObject()
        .map(|language| language.to_string())
        .filter(|language| !language.is_empty());
    first.or_else(|| super::unix::posix_locale_name(std::env::var("LANG").ok().as_deref()))
}

/// Shows `path` selected in Finder.
pub fn reveal(path: &Path) {
    let mut command = super::unix::opener();
    command.arg("-R").arg(super::unix::absolute(path));
    super::unix::launch(command);
}

/// The full path of the program process `pid` runs, if this user may ask (D-131).
pub fn process_image(pid: u32) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let pid = libc::c_int::try_from(pid).ok()?;
    let mut buffer = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: the buffer is valid for its whole length, which the call is given.
    let written =
        unsafe { libc::proc_pidpath(pid, buffer.as_mut_ptr().cast(), buffer.len() as u32) };
    let len = usize::try_from(written).ok().filter(|&n| n > 0)?;
    Some(PathBuf::from(std::ffi::OsStr::from_bytes(&buffer[..len])))
}

/// The full-size content view (D-164): the window has no title bar of its own, so the
/// app's top bar runs to the top edge with the native traffic lights in it.
pub fn window_style(builder: ViewportBuilder) -> ViewportBuilder {
    builder
        .with_fullsize_content_view(true)
        .with_titlebar_shown(false)
        .with_title_shown(false)
}

/// The top bar moves the window: there is no title bar left to drag (D-164).
pub const BAR_MOVES_WINDOW: bool = true;

/// Space between the zoom button and the app's logo, in OS points.
const LIGHTS_PADDING: f64 = 12.0;
/// The room the traffic lights take when AppKit can't be asked, in OS points: three
/// 14 pt buttons 6 pt apart from x = 7, plus the padding.
const LIGHTS_ROOM: f64 = 73.0;

/// Centres the traffic lights in the top bar `bar` and returns the room they take at
/// its left, in points, so the logo and menus start after them (D-164). In full screen
/// the title bar slides in over the app, so nothing is reserved.
pub fn place_top_bar(ctx: &Context, bar: Rect) -> f32 {
    if ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) {
        return 0.0;
    }
    let zoom = f64::from(ctx.zoom_factor());
    let room = VIEW
        .with_borrow(|view| {
            let window = view.as_ref()?.window()?;
            MainThreadMarker::new()?;
            if window.styleMask().contains(NSWindowStyleMask::FullScreen) {
                return Some(0.0);
            }
            centre_traffic_lights(&window, f64::from(bar.height()) * zoom)
        })
        .unwrap_or(LIGHTS_ROOM);
    // egui points are OS points scaled by the app's UI scale (D-68).
    (room / zoom) as f32
}

/// Centres the close, minimize and zoom buttons vertically in a top bar `height` OS
/// points tall, and returns how far from the window's left edge they reach, padding
/// included. AppKit lays the title bar out again when the window resizes or leaves full
/// screen, so this runs every frame and writes only what moved. On the main thread.
fn centre_traffic_lights(window: &NSWindow, height: f64) -> Option<f64> {
    let [Some(close), Some(minimize), Some(zoom)] = [
        NSWindowButton::CloseButton,
        NSWindowButton::MiniaturizeButton,
        NSWindowButton::ZoomButton,
    ]
    .map(|button| window.standardWindowButton(button)) else {
        return None;
    };
    // SAFETY: on the main thread (the caller checks); the buttons sit in AppKit's title
    // bar view, which sits in the title bar container.
    let container = unsafe { close.superview()?.superview()? };
    let top = window.frame().size.height - height;
    let mut frame = container.frame();
    if frame.size.height != height || frame.origin.y != top {
        frame.size.height = height;
        frame.origin.y = top;
        container.setFrame(frame);
    }
    for button in [&close, &minimize, &zoom] {
        let button_frame = button.frame();
        let y = ((height - button_frame.size.height) / 2.0).round();
        if button_frame.origin.y != y {
            button.setFrameOrigin(NSPoint::new(button_frame.origin.x, y));
        }
    }
    let zoom_frame = zoom.frame();
    Some(zoom_frame.origin.x + zoom_frame.size.width + LIGHTS_PADDING)
}

/// The osu!stable install inside the official osu! app for macOS, which runs it under
/// Wine (D-167): in `/Applications`, then `~/Applications`. Only that app's fixed place
/// is looked at; any other Wine setup chooses its Songs folder by hand. The folder
/// picker can't open the `.app` package, which is why this one place is found for
/// the user.
pub fn registered_osu_install() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Applications"));
    [Some(PathBuf::from("/Applications")), home]
        .into_iter()
        .flatten()
        .map(|applications| osu_app_install(&applications))
        .find(|install| install.is_dir())
}

/// Where the osu! app in `applications` keeps osu!stable's own folder.
fn osu_app_install(applications: &Path) -> PathBuf {
    applications.join("osu!.app/Contents/Resources/drive_c/osu!")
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
    fn a_process_that_is_not_there_has_no_image() {
        assert_eq!(process_image(u32::MAX), None);
    }

    #[test]
    fn a_quit_with_nothing_to_ask_goes_on_and_one_with_work_to_save_waits() {
        // A logout or restart proceeds only if the app answers "terminate" (or later).
        assert_eq!(terminate_reply(false), TERMINATE_NOW);
        assert_eq!(terminate_reply(true), TERMINATE_LATER);
        assert_ne!(
            TERMINATE_NOW, 0,
            "0 is NSTerminateCancel, which stops a logout"
        );
        assert_ne!(TERMINATE_LATER, 0);
    }

    #[test]
    fn the_osu_app_keeps_stable_in_its_wine_drive() {
        // The layout of the official osu! app, as a tester's install has it (D-167).
        let apps = tempfile::tempdir().unwrap();
        let install = osu_app_install(apps.path());
        assert_eq!(
            install,
            apps.path()
                .join("osu!.app")
                .join("Contents/Resources/drive_c/osu!")
        );
        std::fs::create_dir_all(install.join("Songs")).unwrap();
        assert_eq!(
            hs_session::songs::songs_dir_of(&install),
            Some(install.join("Songs"))
        );
    }

    #[test]
    fn the_system_names_a_language() {
        // Every Mac has at least one preferred language, CI runners included.
        let name = locale_name().expect("a preferred language");
        assert!(!name.is_empty() && !name.contains('_'), "{name}");
    }
}
