//! Turns a panic while reading a file into an error (D-130). Songs, samples, SoundFonts
//! and MIDI files can come from anyone, and the decoders that read them are third-party
//! code. A bug they hit on a damaged or hostile file should fail that one file, not
//! close the app with unsaved work.
//!
//! The app's panic hook still logs every panic to `crash.log` (D-75). It asks
//! [`active`] whether the panic is inside a guard: if so, it leaves the panic to the
//! guard; if not, it reports it and ends the app as before.

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};

thread_local! {
    static DEPTH: Cell<u32> = const { Cell::new(0) };
}

/// Whether this thread is inside [`catch`].
pub fn active() -> bool {
    DEPTH.get() > 0
}

/// Runs `read`, turning a panic in it into an error that names `what`. Only wrap work
/// on data the closure owns or borrows read-only, so nothing is left half-changed.
pub fn catch<T>(what: &str, read: impl FnOnce() -> T) -> Result<T, String> {
    DEPTH.set(DEPTH.get() + 1);
    let result = catch_unwind(AssertUnwindSafe(read));
    DEPTH.set(DEPTH.get() - 1);
    result.map_err(|payload| {
        let detail = payload
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "no details".to_owned());
        format!("{what} could not be read: the decoder failed ({detail}). The file may be damaged.")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_becomes_an_error_and_the_depth_unwinds() {
        assert!(!active());
        assert_eq!(catch("a.wav", || 7), Ok(7));
        let error = catch("a.wav", || {
            assert!(active());
            let nested = catch("b.wav", || panic!("inner"));
            assert!(nested.is_err_and(|e| e.contains("b.wav") && e.contains("inner")));
            assert!(active(), "still inside the outer guard");
            panic!("outer {}", 1)
        })
        .unwrap_err();
        assert!(
            error.contains("a.wav") && error.contains("outer 1"),
            "{error}"
        );
        assert!(!active());
    }
}
