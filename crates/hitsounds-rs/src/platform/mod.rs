//! The platform layer (D-164): everything that talks to the OS outside the portable
//! crates sits behind this one set of functions, so the rest of the app never names
//! an OS. `windows.rs` holds the Win32 code (the D-57 window frame and the rest).
//! `other.rs` serves macOS and Linux: Phase 2 of the port gives them simple stand-ins
//! that never panic, each marked with the sub-phase (`port 3a`, `port 3b`) that
//! replaces it (design §17.3, §17.13).
//!
//! The surface, the same on every OS:
//! - window frame: [`Owner`], [`install`], [`layout`], [`set_min_size`],
//!   [`restore_rect`], [`scale_factor`], [`maximize_hovered`], [`take_alt_space`]
//! - input: [`take_pasted_files`], [`cursor_point`], `paste_clipboard_files` (QA hook)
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
mod other;
#[cfg(not(windows))]
pub use other::*;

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
