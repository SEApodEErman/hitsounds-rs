//! Checks the output delay cpal reports before it places the playhead (D-218).
//!
//! On Windows, cpal works the delay out as all the audio written since the stream opened
//! minus all the audio the device says it played, and never lets the result go back. If
//! the device's count slips, or one reading is bad, the delay stays wrong until the
//! stream is opened again, and the playhead sits away from the sound all that time.
//!
//! The size of each block shows how much audio is really waiting: WASAPI asks for
//! whatever is free in a buffer of a fixed size. So the delay plus the block's own length
//! stays the same for as long as the stream is open. That sum is learned when the stream
//! starts, and a report that no longer fits it is replaced.

use std::time::Duration;

/// Blocks the sum is learned from, about a second. The middle value is used, so the first
/// blocks, which fill an empty buffer, and a stray bad one don't count.
const LEARN: usize = 99;
/// How far a report may be from the learned delay and still be used. Real reports vary by
/// about 1 ms, and by a few more when another app changes the device's block size.
const TOLERANCE: Duration = Duration::from_millis(15);

/// The delay check of one stream. Doesn't allocate: it runs in the audio callback.
pub(super) struct DelayCheck {
    /// Sums of reported delay and block length seen so far.
    seen: [Duration; LEARN],
    count: usize,
    /// The sum this stream keeps to, once learned.
    total: Option<Duration>,
}

impl DelayCheck {
    pub(super) fn new() -> Self {
        Self {
            seen: [Duration::ZERO; LEARN],
            count: 0,
            total: None,
        }
    }

    /// The delay to use for a block of length `block` that cpal reports as `reported`.
    pub(super) fn check(&mut self, reported: Duration, block: Duration) -> Duration {
        let Some(total) = self.total else {
            self.seen[self.count] = reported.saturating_add(block);
            self.count += 1;
            if self.count == LEARN {
                self.seen.sort_unstable();
                self.total = Some(self.seen[LEARN / 2]);
            }
            return reported;
        };
        let expected = total.saturating_sub(block);
        if reported.abs_diff(expected) <= TOLERANCE {
            reported
        } else {
            expected
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: Duration = Duration::from_millis(10);
    const DELAY: Duration = Duration::from_millis(32);

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    /// A check that has learned a 32 ms delay from a stream that starts as a real one
    /// does: a block that fills the whole buffer, then a delay that climbs.
    fn learned() -> DelayCheck {
        let mut check = DelayCheck::new();
        assert_eq!(check.check(ms(0), ms(22)), ms(0));
        assert_eq!(check.check(ms(22), BLOCK), ms(22));
        for _ in 2..LEARN {
            assert_eq!(check.check(DELAY, BLOCK), DELAY);
        }
        check
    }

    #[test]
    fn a_steady_delay_is_used_as_reported() {
        let mut check = learned();
        for micros in [31_330, 31_940, 32_310, 33_000] {
            let reported = Duration::from_micros(micros);
            assert_eq!(check.check(reported, BLOCK), reported);
        }
    }

    #[test]
    fn a_count_that_slips_does_not_move_the_playhead() {
        // The device's count falls behind by 1 ms every block and never recovers.
        let mut check = learned();
        for slip in 1..=5_000 {
            let used = check.check(DELAY + ms(slip), BLOCK);
            assert!(used.abs_diff(DELAY) <= TOLERANCE, "slip {slip}: {used:?}");
        }
        // Or it runs ahead, which reports no delay at all.
        assert_eq!(check.check(ms(0), BLOCK), DELAY);
    }

    #[test]
    fn one_bad_reading_that_sticks_is_ignored_until_it_wears_off() {
        // cpal holds the latest time it ever gave, so a reading an hour ahead is
        // reported as a delay that shrinks by one block at a time.
        let mut check = learned();
        for reported in (0..3_600_000).rev().step_by(10) {
            let used = check.check(DELAY + ms(reported), BLOCK);
            assert!(used.abs_diff(DELAY) <= TOLERANCE);
        }
        assert_eq!(check.check(DELAY, BLOCK), DELAY);
    }

    #[test]
    fn a_longer_block_means_less_audio_was_waiting() {
        // After a stall the device asks for more at once, because its buffer ran down.
        let mut check = learned();
        assert_eq!(check.check(ms(26), ms(16)), ms(26));
        assert_eq!(check.check(ms(250), ms(16)), ms(26));
        // A block longer than the whole sum can't make the delay negative.
        assert_eq!(check.check(ms(250), ms(100)), ms(0));
    }

    #[test]
    fn bad_readings_while_learning_do_not_become_the_delay() {
        let mut check = DelayCheck::new();
        for block in 0..LEARN {
            let reported = if block % 10 == 0 { ms(900) } else { DELAY };
            check.check(reported, BLOCK);
        }
        assert_eq!(check.check(ms(900), BLOCK), DELAY);
    }

    #[test]
    fn a_long_delay_from_the_start_is_kept() {
        // Bluetooth headphones can really be this late.
        let mut check = DelayCheck::new();
        for _ in 0..=LEARN {
            assert_eq!(check.check(ms(220), BLOCK), ms(220));
        }
    }
}
