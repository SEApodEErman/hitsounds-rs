//! The Windows side of the platform layer (D-164). The app draws its
//! own title bar (D-57): the egui client extends into the caption, and the Win32 window
//! styles stay, so snapping and resizing still work. Below it
//! are the shell, process, time, locale and registry calls the app makes.

use eframe::egui::{Context, Pos2, Rect, Vec2, pos2};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawWindowHandle,
    Win32WindowHandle, WindowHandle,
};
use std::{
    cell::RefCell,
    mem::size_of,
    num::NonZeroIsize,
    os::windows::{ffi::OsStringExt, process::CommandExt},
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::{
        Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute},
        Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect,
            MonitorFromWindow, ScreenToClient,
        },
    },
    System::DataExchange::{
        CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    },
    UI::{
        HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow, GetSystemMetricsForDpi},
        Input::KeyboardAndMouse::{
            GetKeyState, TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent, VK_CONTROL,
            VK_MENU, VK_SHIFT, VK_SPACE,
        },
        Shell::{DefSubclassProc, DragQueryFileW, HDROP, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

const SUBCLASS_ID: usize = 0x4853_5354;
/// The clipboard format Explorer's Copy puts files in (`CF_HDROP` in `System::Ole`,
/// a large feature for one constant).
const CF_HDROP: u32 = 15;

/// Native file dialogs use the live root window as owner. The shell waits for the
/// worker before closing it. The integer handle is safe to send to the dialog thread.
#[derive(Clone, Copy)]
pub struct Owner(NonZeroIsize);

impl Owner {
    pub fn new(window: &impl HasWindowHandle) -> Result<Self, HandleError> {
        match window.window_handle()?.as_raw() {
            RawWindowHandle::Win32(handle) => Ok(Self(handle.hwnd)),
            _ => Err(HandleError::NotSupported),
        }
    }

    fn hwnd(self) -> HWND {
        self.0.get() as HWND
    }

    #[cfg(test)]
    pub fn for_test() -> Self {
        Self(NonZeroIsize::new(1).expect("1 is non-zero"))
    }
}

impl HasWindowHandle for Owner {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // SAFETY: the owner remains alive while a worker dialog is running.
        Ok(unsafe { WindowHandle::borrow_raw(Win32WindowHandle::new(self.0).into()) })
    }
}

impl HasDisplayHandle for Owner {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::windows())
    }
}

struct State {
    hwnd: HWND,
    ctx: Context,
    drag: RECT,
    max: RECT,
    max_hover: bool,
    alt_space: bool,
    /// Files on the clipboard when Ctrl+V was pressed (D-124). egui sees no paste at all
    /// when the clipboard holds no text, so the window procedure reads them.
    pasted: Vec<PathBuf>,
    reduce_motion: bool,
    /// Minimum client size in physical pixels (D-63, scaled by D-68). Zero = winit's.
    min_size: POINT,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

pub fn install(owner: Owner, ctx: Context) -> bool {
    let hwnd = owner.hwnd();
    // SAFETY: installing on the live window's own thread, with the Win32 callback ABI.
    unsafe {
        let mut client = RECT::default();
        let have_size = GetClientRect(hwnd, &mut client) != 0;
        if SetWindowSubclass(hwnd, Some(window_proc), SUBCLASS_ID, 0) == 0 {
            return false;
        }
        STATE.set(Some(State {
            hwnd,
            ctx,
            drag: RECT::default(),
            max: RECT::default(),
            max_hover: false,
            alt_space: false,
            pasted: Vec::new(),
            reduce_motion: system_reduces_motion(),
            min_size: POINT::default(),
        }));
        let dark = 1_i32;
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&raw const dark).cast(),
            4,
        );
        if IsZoomed(hwnd) != 0 {
            // eframe restores a maximized window hidden, with WS_MAXIMIZE already set, so
            // winit's SW_MAXIMIZE on show changes nothing. Shrinking it to its client
            // size here would leave it zoomed but short of the right and bottom edges.
            fit_maximized(hwnd);
        } else {
            let mut flags = SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED;
            if !have_size {
                flags |= SWP_NOSIZE;
            }
            SetWindowPos(hwnd, null_mut(), 0, 0, client.right, client.bottom, flags);
        }
    }
    true
}

/// Gives a zoomed window the rectangle Windows maximizes a resizable window to: the
/// monitor's work area plus the resize frame on every side. `WM_NCCALCSIZE` then fits
/// the client to the work area.
///
/// # Safety
/// `hwnd` must be a live window owned by this thread.
unsafe fn fit_maximized(hwnd: HWND) {
    // SAFETY: the caller passes a live window; the output structs are live.
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let flags = SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED;
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            SetWindowPos(
                hwnd,
                null_mut(),
                0,
                0,
                0,
                0,
                flags | SWP_NOMOVE | SWP_NOSIZE,
            );
            return;
        }
        let dpi = GetDpiForWindow(hwnd);
        // winit sized the restore rectangle as the saved client plus a standard frame,
        // which this window doesn't have; trim it so Restore gives the saved size.
        let mut placement = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        let mut frame = RECT::default();
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32 & !WS_MAXIMIZE;
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        if GetWindowPlacement(hwnd, &mut placement) != 0
            && AdjustWindowRectExForDpi(&mut frame, style, 0, ex_style, dpi) != 0
        {
            let normal = &mut placement.rcNormalPosition;
            normal.right -= frame.right - frame.left;
            normal.bottom -= frame.bottom - frame.top;
            // Still hidden: eframe shows the window after its first frame.
            placement.showCmd = SW_HIDE as u32;
            SetWindowPlacement(hwnd, &placement);
        }
        let pad = GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
        let x = GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi) + pad;
        let y = GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + pad;
        let work = info.rcWork;
        SetWindowPos(
            hwnd,
            null_mut(),
            work.left - x,
            work.top - y,
            work.right - work.left + 2 * x,
            work.bottom - work.top + 2 * y,
            flags,
        );
    }
}

pub fn layout(drag: Rect, max: Rect, pixels_per_point: f32) {
    let to_px = |r: Rect| RECT {
        left: (r.min.x * pixels_per_point).round() as i32,
        top: (r.min.y * pixels_per_point).round() as i32,
        right: (r.max.x * pixels_per_point).round() as i32,
        bottom: (r.max.y * pixels_per_point).round() as i32,
    };
    STATE.with_borrow_mut(|s| {
        if let Some(s) = s {
            s.drag = to_px(drag);
            s.max = to_px(max);
        }
    });
}

/// Sets the minimum window size in points. winit adds the standard frame to its own
/// minimum, which this window doesn't have, so resizing to it grows the window; the
/// subclass answers `WM_GETMINMAXINFO` itself instead. False when not installed.
pub fn set_min_size(size: Vec2, pixels_per_point: f32) -> bool {
    STATE.with_borrow_mut(|s| {
        s.as_mut().is_some_and(|s| {
            s.min_size = POINT {
                x: (size.x * pixels_per_point).round() as i32,
                y: (size.y * pixels_per_point).round() as i32,
            };
            true
        })
    })
}

/// Where and how big the window is when not maximized, in physical pixels (outer
/// rectangle, which is also the client here). `None` unless it is maximized now.
///
/// eframe saves the maximized size as the size to restore to, so a maximized
/// session would come back from Restore taller than the work area. The shell saves
/// this instead.
pub fn restore_rect() -> Option<Rect> {
    let hwnd = STATE.with_borrow(|s| s.as_ref().map(|s| s.hwnd))?;
    // SAFETY: the subclass state is cleared on WM_NCDESTROY, so hwnd is live; the
    // output structs are live.
    unsafe {
        if IsZoomed(hwnd) == 0 {
            return None;
        }
        let mut placement = WINDOWPLACEMENT {
            length: size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        if GetWindowPlacement(hwnd, &mut placement) == 0 {
            return None;
        }
        // The placement is in workspace coordinates: relative to the work area of the
        // monitor the window was restored on.
        let monitor = MonitorFromRect(&placement.rcNormalPosition, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let (dx, dy) = if GetMonitorInfoW(monitor, &mut info) != 0 {
            (
                info.rcWork.left - info.rcMonitor.left,
                info.rcWork.top - info.rcMonitor.top,
            )
        } else {
            (0, 0)
        };
        let r = placement.rcNormalPosition;
        Some(Rect::from_min_max(
            eframe::egui::pos2((r.left + dx) as f32, (r.top + dy) as f32),
            eframe::egui::pos2((r.right + dx) as f32, (r.bottom + dy) as f32),
        ))
    }
}

/// Physical pixels per logical pixel of the window's monitor, as winit reports it.
pub fn scale_factor() -> Option<f32> {
    let hwnd = STATE.with_borrow(|s| s.as_ref().map(|s| s.hwnd))?;
    // SAFETY: as in `restore_rect`.
    let dpi = unsafe { GetDpiForWindow(hwnd) };
    (dpi > 0).then_some(dpi as f32 / 96.0)
}

pub fn maximize_hovered() -> bool {
    STATE.with_borrow(|s| s.as_ref().is_some_and(|s| s.max_hover))
}

/// The window as eframe opens it. Its frame, without a stock title bar (D-57), comes from
/// the window procedure.
pub fn window_style(builder: eframe::egui::ViewportBuilder) -> eframe::egui::ViewportBuilder {
    builder
}

/// No window buttons of the OS sit in the top bar on Windows: it draws its own.
pub fn place_top_bar(_ctx: &Context, _bar: Rect) -> f32 {
    0.0
}

/// The window procedure moves the window from the top bar (`WM_NCHITTEST`), not egui.
pub const BAR_MOVES_WINDOW: bool = false;

pub fn take_alt_space() -> bool {
    STATE.with_borrow_mut(|s| s.as_mut().is_some_and(|s| std::mem::take(&mut s.alt_space)))
}

/// The window procedure already watches Ctrl+V (D-124), so there is nothing to do.
pub fn watch_paste(_ctx: &Context, _text_focus: bool) {}

/// Quit always comes as a window close on Windows (Alt+F4, the close button).
pub fn take_quit_request() -> bool {
    false
}

/// Nothing to publish: a close is asked of the app, never of the OS.
pub fn set_quit_blocked(_blocked: bool) {}

/// Nothing waits for an answer on Windows.
pub fn refuse_quit() {
    #[cfg(test)]
    super::quit_answers::note();
}

/// Files pasted with Ctrl+V since the last call (D-124).
pub fn take_pasted_files() -> Vec<PathBuf> {
    STATE.with_borrow_mut(|s| {
        s.as_mut()
            .map(|s| std::mem::take(&mut s.pasted))
            .unwrap_or_default()
    })
}

/// Where the mouse is over the window, in points (D-124). Windows sends the window no
/// mouse moves while files are dragged over it from another app, and winit 0.30 gives
/// drops no position, so egui's own pointer is stale then.
pub fn cursor_point(ctx: &Context) -> Option<Pos2> {
    let hwnd = STATE.with_borrow(|s| s.as_ref().map(|s| s.hwnd))?;
    let mut point = POINT::default();
    // SAFETY: the handle is the live main window, used on its own thread.
    unsafe {
        if GetCursorPos(&mut point) == 0 || ScreenToClient(hwnd, &mut point) == 0 {
            return None;
        }
    }
    let scale = ctx.pixels_per_point();
    Some(pos2(point.x as f32 / scale, point.y as f32 / scale))
}

/// Reads the files on the clipboard as Ctrl+V does (D-124), for the QA input hook.
#[cfg(debug_assertions)]
pub fn paste_clipboard_files() {
    if let Some(hwnd) = STATE.with_borrow(|s| s.as_ref().map(|s| s.hwnd)) {
        // SAFETY: the live main window, on its own thread.
        unsafe { paste_files_from(hwnd) };
    }
}

/// Keeps the clipboard's files for [`take_pasted_files`].
///
/// # Safety
/// Call on the window's thread with its live handle.
unsafe fn paste_files_from(hwnd: HWND) {
    let files = unsafe { clipboard_files(hwnd) };
    if !files.is_empty() {
        let ctx = STATE.with_borrow_mut(|s| {
            let s = s.as_mut()?;
            s.pasted = files;
            Some(s.ctx.clone())
        });
        if let Some(ctx) = ctx {
            ctx.request_repaint();
        }
    }
}

/// The files Explorer copied, if the clipboard holds any.
///
/// # Safety
/// Call on the window's thread with its live handle.
unsafe fn clipboard_files(hwnd: HWND) -> Vec<PathBuf> {
    const MAX_CLIPBOARD_FILES: u32 = 4096;
    let mut files = Vec::new();
    unsafe {
        if IsClipboardFormatAvailable(CF_HDROP) == 0 || OpenClipboard(hwnd) == 0 {
            return files;
        }
        let drop = GetClipboardData(CF_HDROP) as HDROP;
        if !drop.is_null() {
            let count = DragQueryFileW(drop, u32::MAX, null_mut(), 0).min(MAX_CLIPBOARD_FILES);
            for index in 0..count {
                let length = DragQueryFileW(drop, index, null_mut(), 0);
                if length == 0 {
                    continue;
                }
                let mut name = vec![0_u16; length as usize + 1];
                let written = DragQueryFileW(drop, index, name.as_mut_ptr(), name.len() as u32);
                if written == 0 {
                    continue;
                }
                name.truncate(written as usize);
                files.push(PathBuf::from(std::ffi::OsString::from_wide(&name)));
            }
        }
        CloseClipboard();
    }
    files
}

pub fn reduce_motion() -> bool {
    STATE.with_borrow(|s| {
        s.as_ref()
            .map_or_else(system_reduces_motion, |s| s.reduce_motion)
    })
}

fn system_reduces_motion() -> bool {
    let mut enabled = 1_i32;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes a BOOL into the supplied buffer.
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0) };
    enabled == 0
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _data: usize,
) -> LRESULT {
    // SAFETY: message payloads come from Win32 and are used only for their documented
    // message types. Call the next subclass with no outstanding borrow of STATE.
    unsafe {
        match msg {
            WM_NCCALCSIZE if wparam != 0 => {
                if IsZoomed(hwnd) != 0 {
                    // A maximized HWND extends beyond the monitor by the resize frame.
                    // Fit the drawable client to the monitor's work area.
                    let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                    let mut info = MONITORINFO {
                        cbSize: size_of::<MONITORINFO>() as u32,
                        ..Default::default()
                    };
                    if GetMonitorInfoW(monitor, &mut info) != 0 {
                        (*(lparam as *mut NCCALCSIZE_PARAMS)).rgrc[0] = info.rcWork;
                    }
                }
                return 0;
            }
            WM_GETMINMAXINFO => {
                let result = DefSubclassProc(hwnd, msg, wparam, lparam);
                let min = STATE.with_borrow(|s| s.as_ref().map(|s| s.min_size));
                if let Some(min) = min.filter(|m| m.x > 0 && m.y > 0) {
                    // The client covers the whole window (WM_NCCALCSIZE above).
                    (*(lparam as *mut MINMAXINFO)).ptMinTrackSize = min;
                }
                return result;
            }
            WM_NCACTIVATE => return DefSubclassProc(hwnd, msg, wparam, -1),
            WM_NCPAINT => return 0,
            WM_NCHITTEST => return hit_test(hwnd, lparam) as LRESULT,
            WM_NCMOUSEMOVE => {
                if set_max_hover(wparam == HTMAXBUTTON as usize) && wparam == HTMAXBUTTON as usize {
                    TrackMouseEvent(&mut TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE | TME_NONCLIENT,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    });
                }
            }
            WM_NCMOUSELEAVE | WM_MOUSEMOVE => {
                set_max_hover(false);
            }
            // D-46: Alt+Space follows the transport shortcut. Right-clicking the
            // caption still reaches the native system menu.
            WM_SYSKEYDOWN if wparam == VK_SPACE as usize && lparam & (1 << 29) != 0 => {
                if lparam & (1 << 30) == 0 {
                    let ctx = STATE.with_borrow_mut(|s| {
                        let s = s.as_mut()?;
                        s.alt_space = true;
                        Some(s.ctx.clone())
                    });
                    if let Some(ctx) = ctx {
                        ctx.request_repaint();
                    }
                }
                return 0;
            }
            WM_SYSCHAR if wparam == VK_SPACE as usize && lparam & (1 << 29) != 0 => return 0,
            // D-124: Ctrl+V with files on the clipboard. The key still goes on to egui,
            // which pastes text (hits, D-88) when there is any.
            WM_KEYDOWN
                if wparam == usize::from(b'V')
                    && lparam & (1 << 30) == 0
                    && GetKeyState(i32::from(VK_CONTROL)) < 0
                    && GetKeyState(i32::from(VK_SHIFT)) >= 0
                    && GetKeyState(i32::from(VK_MENU)) >= 0 =>
            {
                paste_files_from(hwnd);
            }
            WM_SETTINGCHANGE => {
                let reduced = system_reduces_motion();
                let ctx = STATE.with_borrow_mut(|s| {
                    let s = s.as_mut()?;
                    s.reduce_motion = reduced;
                    Some(s.ctx.clone())
                });
                if let Some(ctx) = ctx {
                    ctx.request_repaint();
                }
            }
            WM_NCDESTROY => {
                RemoveWindowSubclass(hwnd, Some(window_proc), id);
                STATE.set(None);
            }
            _ => {}
        }
        DefSubclassProc(hwnd, msg, wparam, lparam)
    }
}

fn set_max_hover(hover: bool) -> bool {
    let ctx = STATE.with_borrow_mut(|state| {
        let state = state.as_mut()?;
        if state.max_hover != hover {
            state.max_hover = hover;
            return Some(state.ctx.clone());
        }
        None
    });
    if let Some(ctx) = ctx {
        ctx.request_repaint();
        true
    } else {
        false
    }
}

fn hit_test(hwnd: HWND, lparam: LPARAM) -> u32 {
    // Coordinates are signed because a secondary display may be left of the primary.
    let mut point = POINT {
        x: (lparam as i16) as i32,
        y: ((lparam >> 16) as i16) as i32,
    };
    // SAFETY: hwnd is the window being hit-tested and the output structs are live.
    unsafe {
        if IsZoomed(hwnd) == 0 {
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect) != 0 {
                let dpi = GetDpiForWindow(hwnd);
                let pad = GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                let width = GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi) + pad;
                let height = GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + pad;
                let x = if point.x < rect.left + width {
                    -1
                } else if point.x >= rect.right - width {
                    1
                } else {
                    0
                };
                let y = if point.y < rect.top + height {
                    -1
                } else if point.y >= rect.bottom - height {
                    1
                } else {
                    0
                };
                let edge = match (x, y) {
                    (-1, -1) => HTTOPLEFT,
                    (1, -1) => HTTOPRIGHT,
                    (-1, 1) => HTBOTTOMLEFT,
                    (1, 1) => HTBOTTOMRIGHT,
                    (-1, 0) => HTLEFT,
                    (1, 0) => HTRIGHT,
                    (0, -1) => HTTOP,
                    (0, 1) => HTBOTTOM,
                    _ => HTCLIENT,
                };
                if edge != HTCLIENT {
                    return edge;
                }
            }
        }
        ScreenToClient(hwnd, &mut point);
    }
    let contains =
        |r: &RECT| (r.left..r.right).contains(&point.x) && (r.top..r.bottom).contains(&point.y);
    STATE.with_borrow(|s| match s.as_ref() {
        Some(s) if contains(&s.max) => HTMAXBUTTON,
        Some(s) if contains(&s.drag) => HTCAPTION,
        _ => HTCLIENT,
    })
}

/// D-132: a DLL the app loads by name later, such as a graphics or audio driver's, is
/// looked for in the exe's folder and System32 only, never in the current folder or
/// on PATH. ONNX Runtime is always loaded by full path. The exe's own imports are
/// limited to System32 when it is linked (`build.rs`).
pub fn harden_dll_search() {
    use windows_sys::Win32::System::LibraryLoader::{
        LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, SetDefaultDllDirectories,
    };
    // SAFETY: takes flags only and changes nothing but the process's DLL search.
    unsafe {
        SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_DEFAULT_DIRS);
    }
}

/// `explorer.exe` from `%SystemRoot%`, so a planted one in the current folder isn't
/// run (D-75).
fn explorer() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map(|root| PathBuf::from(root).join("explorer.exe"))
        .unwrap_or_else(|| PathBuf::from("explorer.exe"))
}

/// Opens File Explorer with `path` selected (D-75). The path is quoted, so spaces and
/// commas in it are safe.
pub fn reveal(path: &Path) {
    let escaped = path.display().to_string().replace('"', "");
    let _ = std::process::Command::new(explorer())
        .raw_arg(format!("/select,\"{escaped}\""))
        .spawn();
}

/// Opens `path` as a folder in File Explorer (D-160), quoted like [`reveal`]. Returns
/// `false` when the folder doesn't exist.
pub fn open_folder(path: &Path) -> bool {
    if !path.is_dir() {
        return false;
    }
    let escaped = path.display().to_string().replace('"', "");
    std::process::Command::new(explorer())
        .raw_arg(format!("\"{escaped}\""))
        .spawn()
        .is_ok()
}

/// Opens a page the caller has already checked in the default browser.
pub fn open_url(url: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (verb, file) = (wide("open"), wide(url));
    // SAFETY: both strings are NUL-terminated and outlive the call.
    unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

/// The time now in the user's time zone.
pub fn local_time() -> super::LocalTime {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    // SAFETY: `GetLocalTime` only writes the SYSTEMTIME it is given.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    super::LocalTime {
        year: i32::from(t.wYear),
        month: u32::from(t.wMonth),
        day: u32::from(t.wDay),
        hour: u32::from(t.wHour),
        minute: u32::from(t.wMinute),
        second: u32::from(t.wSecond),
    }
}

/// The user's Windows display language as a locale name, such as `ja-JP`: the UI
/// language first, then the user locale (D-150).
pub fn locale_name() -> Option<String> {
    use windows_sys::Win32::Globalization::{
        GetUserDefaultLocaleName, GetUserDefaultUILanguage, LCIDToLocaleName,
    };
    // LOCALE_NAME_MAX_LENGTH.
    const MAX: usize = 85;
    let read = |buffer: &[u16], written: i32| -> Option<String> {
        // `written` counts the terminating null.
        let len = usize::try_from(written).ok()?.checked_sub(1)?;
        let name = String::from_utf16(buffer.get(..len)?).ok()?;
        (!name.is_empty()).then_some(name)
    };
    let mut buffer = [0u16; MAX];
    // SAFETY: takes no arguments and only reads the user's language setting.
    let language = unsafe { GetUserDefaultUILanguage() };
    // MAKELCID(language, SORT_DEFAULT) is the language id itself.
    // SAFETY: the buffer is valid for MAX UTF-16 units, as its length says.
    let written =
        unsafe { LCIDToLocaleName(u32::from(language), buffer.as_mut_ptr(), MAX as i32, 0) };
    if let Some(name) = read(&buffer, written) {
        return Some(name);
    }
    // SAFETY: as above.
    let written = unsafe { GetUserDefaultLocaleName(buffer.as_mut_ptr(), MAX as i32) };
    read(&buffer, written)
}

/// The full path of the exe process `pid` runs, if this user may ask.
pub fn process_image(pid: u32) -> Option<PathBuf> {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{
            OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
            QueryFullProcessImageNameW,
        },
    };
    let mut buffer = vec![0u16; 32_768];
    let mut len = buffer.len() as u32;
    // SAFETY: the handle is checked and closed; `len` holds the buffer's length in
    // characters and is set to the written length on success.
    let written = unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let ok =
            QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buffer.as_mut_ptr(), &mut len);
        CloseHandle(process);
        ok != 0
    };
    written.then(|| PathBuf::from(std::ffi::OsString::from_wide(&buffer[..len as usize])))
}

/// Other running processes named `exe_name` that run this very file (compared as
/// [`hs_core::paths::host_key`], D-165), so another program of the same name doesn't
/// count (D-128). Only the in-place updater asks (D-170).
pub fn other_instances(exe_name: &str) -> usize {
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
    };
    let key = hs_core::paths::host_key;
    let Some(own) = std::env::current_exe().ok().map(|p| key(&p)) else {
        return 0;
    };
    let me = std::process::id();
    let mut count = 0;
    // SAFETY: the snapshot handle is checked and closed, and `entry` has its size set.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return 0;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry) != 0;
        while more {
            let len = entry
                .szExeFile
                .iter()
                .position(|&c| c == 0)
                .unwrap_or(entry.szExeFile.len());
            let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
            if entry.th32ProcessID != me
                && name.eq_ignore_ascii_case(exe_name)
                && process_image(entry.th32ProcessID).is_some_and(|p| key(&p) == own)
            {
                count += 1;
            }
            more = Process32NextW(snapshot, &mut entry) != 0;
        }
        CloseHandle(snapshot);
    }
    count
}

/// The folder of the `osu!.exe` that opens `.osz` files, from
/// `HKEY_CLASSES_ROOT\osustable.File.osz\shell\open\command` (D-82).
pub fn registered_osu_install() -> Option<PathBuf> {
    use windows_sys::Win32::System::Registry::{HKEY_CLASSES_ROOT, RRF_RT_REG_SZ, RegGetValueW};
    let key: Vec<u16> = r"osustable.File.osz\shell\open\command"
        .encode_utf16()
        .chain([0])
        .collect();
    let mut buffer = vec![0u16; 1024];
    let mut bytes = (buffer.len() * 2) as u32;
    // SAFETY: the key is NUL-terminated, the buffer holds `bytes` bytes, and a null
    // value name reads the key's default value.
    let status = unsafe {
        RegGetValueW(
            HKEY_CLASSES_ROOT,
            key.as_ptr(),
            std::ptr::null(),
            RRF_RT_REG_SZ,
            null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if status != 0 {
        return None;
    }
    let len = (bytes as usize / 2).saturating_sub(1).min(buffer.len());
    install_from_command(&String::from_utf16_lossy(&buffer[..len]))
}

/// `"D:\Games\osu!\osu!.exe" "%1"` → `D:\Games\osu!`.
fn install_from_command(command: &str) -> Option<PathBuf> {
    let command = command.trim();
    let exe = match command.strip_prefix('"') {
        Some(rest) => rest.split('"').next()?,
        None => command.split(" \"").next()?.trim(),
    };
    let exe = Path::new(exe);
    exe.file_name()?
        .to_string_lossy()
        .eq_ignore_ascii_case("osu!.exe")
        .then(|| exe.parent().map(Path::to_path_buf))
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_folder_comes_from_the_osz_open_command() {
        assert_eq!(
            install_from_command(r#""D:\Games\osu!\osu!.exe" "%1""#),
            Some(PathBuf::from(r"D:\Games\osu!"))
        );
        assert_eq!(
            install_from_command(r#"C:\osu!\osu!.exe "%1""#),
            Some(PathBuf::from(r"C:\osu!"))
        );
        assert_eq!(install_from_command(r#""C:\Other\app.exe" "%1""#), None);
    }
}
