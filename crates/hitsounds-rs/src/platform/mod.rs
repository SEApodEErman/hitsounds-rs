//! The platform layer (D-164): everything that talks to the OS outside the portable
//! crates sits behind this one set of functions, so the rest of the app never names
//! an OS. `windows.rs` holds the Win32 code (the D-57 window frame and the rest).
//! `unix.rs` holds what macOS and Linux share, and `macos.rs` and `linux.rs` what
//! differs (design §17.3). Both still run on the stock window frame until Phase 3b
//! (`TODO(port 3b)`).
//!
//! The surface, the same on every OS:
//! - window frame: [`Owner`], [`install`], [`layout`], [`set_min_size`],
//!   [`restore_rect`], [`scale_factor`], [`maximize_hovered`], [`take_alt_space`]
//! - input: [`watch_paste`], [`take_pasted_files`], [`cursor_point`],
//!   [`take_quit_request`], [`set_quit_blocked`], [`answer_quit`],
//!   `paste_clipboard_files` (QA hook)
//! - settings: [`reduce_motion`], [`locale_name`], [`local_time`]
//! - shell: [`reveal`], [`open_folder`], [`open_url`]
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

/// What the app answered a quit that was told to wait, recorded on the calling thread
/// for the app's tests. Every OS's `answer_quit` notes its argument here in test
/// builds, so the tests can check the app's side of the exchange on any OS.
#[cfg(test)]
pub(crate) mod quit_answers {
    use std::cell::RefCell;

    thread_local! {
        static ANSWERS: RefCell<Vec<bool>> = const { RefCell::new(Vec::new()) };
    }

    pub fn note(allow: bool) {
        ANSWERS.with_borrow_mut(|answers| answers.push(allow));
    }

    /// The answers given on this thread since the last call.
    pub fn take() -> Vec<bool> {
        ANSWERS.with_borrow_mut(std::mem::take)
    }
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
