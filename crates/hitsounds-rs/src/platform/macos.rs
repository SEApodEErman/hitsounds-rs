//! The macOS side of the platform layer (D-164): AppKit calls, all made on the main
//! thread, where the window lives.

use super::Owner;
use eframe::egui::{Context, Pos2, pos2};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::sel;
use objc2_app_kit::{NSApplication, NSEvent, NSView, NSWorkspace};
use objc2_foundation::NSLocale;
use raw_window_handle::RawWindowHandle;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

thread_local! {
    /// The window's content view, kept alive while the app runs.
    static VIEW: RefCell<Option<Retained<NSView>>> = const { RefCell::new(None) };
}

/// Set by Cmd+Q, the app menu's Quit or the Dock's Quit, until the app takes it.
static QUIT: AtomicBool = AtomicBool::new(false);
static CONTEXT: OnceLock<Context> = OnceLock::new();

/// Keeps the window for [`cursor_point`] and routes Quit through the save prompt
/// (D-131). `false`: the window keeps the stock frame, so the top bar draws no caption
/// buttons of its own.
// TODO(port 3b): the full-size content view with the native traffic lights (D-164).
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

/// winit's app delegate doesn't answer `applicationShouldTerminate:`, so Cmd+Q and
/// the menus' Quit end the process at once, without the save prompt (§17.9). This adds
/// the method to the delegate's class: it cancels the quit and asks the app to close,
/// which then asks to save, as closing the window does (D-131). An approved close ends
/// the event loop without asking the delegate again.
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
    /// `NSTerminateCancel`.
    const CANCEL: usize = 0;
    unsafe extern "C-unwind" fn should_terminate(
        _this: *mut AnyObject,
        _cmd: Sel,
        _sender: *mut AnyObject,
    ) -> usize {
        QUIT.store(true, Ordering::SeqCst);
        if let Some(ctx) = CONTEXT.get() {
            ctx.request_repaint();
        }
        CANCEL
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

/// Whether the user asked to quit from the menu or with Cmd+Q since the last call.
pub fn take_quit_request() -> bool {
    QUIT.swap(false, Ordering::SeqCst)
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
    fn the_system_names_a_language() {
        // Every Mac has at least one preferred language, CI runners included.
        let name = locale_name().expect("a preferred language");
        assert!(!name.is_empty() && !name.contains('_'), "{name}");
    }
}
