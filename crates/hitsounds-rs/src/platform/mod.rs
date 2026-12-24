//! The platform layer (D-164): everything that talks to the OS outside the portable
//! crates sits behind this one set of functions, so the rest of the app never names
//! an OS. `windows.rs` holds the Win32 code (the D-57 window frame and the rest).
//! `unix.rs` holds what macOS and Linux share, and `macos.rs` and `linux.rs` what
//! differs (cross-platform.md §17.3). Linux keeps the stock window frame; macOS draws the
//! top bar under its traffic lights (D-164).
//!
//! The surface, the same on every OS:
//! - window frame: [`Owner`], [`install`], [`window_style`], [`place_top_bar`],
//!   [`BAR_MOVES_WINDOW`], [`layout`], [`set_min_size`], [`restore_rect`],
//!   [`scale_factor`], [`maximize_hovered`], [`take_alt_space`]
//! - input: [`watch_paste`], [`take_pasted_files`], [`cursor_point`],
//!   [`take_quit_request`], [`set_quit_blocked`], [`refuse_quit`],
//!   `paste_clipboard_files` (QA hook)
//! - settings: [`reduce_motion`], [`locale_name`], [`local_time`]
//! - shell: [`reveal`], [`open_folder`], [`open_url`]
//! - files: [`is_drive_root`]
//! - processes: [`process_image`]
//! - startup: [`harden_dll_search`]
//! - osu!: [`registered_osu_install`]

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(not(windows))]
mod unix;
#[cfg(not(windows))]
pub use unix::*;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

#[cfg(all(unix, not(target_os = "macos")))]
mod linux;
#[cfg(all(unix, not(target_os = "macos")))]
pub use linux::*;

/// A whole drive: a path with no parent (`C:\`, `/`, a network share's root), or on
/// macOS a volume under `/Volumes`. Adding one to the library asks first (D-195).
pub fn is_drive_root(path: &std::path::Path) -> bool {
    path.parent().is_none()
        || (cfg!(target_os = "macos") && path.parent() == Some(std::path::Path::new("/Volumes")))
}

/// A wall-clock time in the user's time zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

/// How often the app refused a quit the OS was waiting on, recorded on the calling
/// thread for the app's tests. Every OS's `refuse_quit` notes a call here in test
/// builds, so the tests can check the app's side of the exchange on any OS. There is
/// no call for letting a quit go on: the app closes itself for that.
#[cfg(test)]
pub(crate) mod quit_answers {
    use std::cell::Cell;

    thread_local! {
        static REFUSALS: Cell<usize> = const { Cell::new(0) };
    }

    pub fn note() {
        REFUSALS.set(REFUSALS.get() + 1);
    }

    /// The refusals on this thread since the last call.
    pub fn take() -> usize {
        REFUSALS.replace(0)
    }
}
