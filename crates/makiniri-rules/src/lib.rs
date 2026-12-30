// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rules for where a window goes, written to be proven (plan D35).
//!
//! Every length is a whole number of 1/256 of a point, so a sum is exact
//! and a rule has one answer. The functions take and give plain numbers:
//! no memory, no loops, no text. That is what Anneal can check. They are
//! tested here, and `proofs/anneal` holds what Anneal has checked of the
//! compiled functions.
//!
//! Each works along one direction, across or down.

#![no_std]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod agent;
pub mod lock;
pub mod part;
pub mod pin;

/// How many units make a point.
pub const UNITS: i32 = 256;

/// The largest coordinate or length, a million points: sums of three of
/// them stay within an `i32`.
pub const LIMIT: i32 = 1_000_000 * UNITS;

/// Where something `length` long, that would like to start at `start`,
/// starts so that it lies within the space that starts at `edge` and is
/// `room` long.
///
/// It moves by the least distance. When it is longer than the space, it
/// starts at the edge: the start of a window holds its title bar, and a
/// person must always be able to reach that.
///
/// ```
/// use makiniri_rules::within;
///
/// assert_eq!(within(40, 100, 0, 200), 40);
/// assert_eq!(within(150, 100, 0, 200), 100);
/// assert_eq!(within(-30, 100, 0, 200), 0);
/// assert_eq!(within(50, 300, 0, 200), 0);
/// ```
#[must_use]
pub const fn within(start: i32, length: i32, edge: i32, room: i32) -> i32 {
    let last = edge + room - length;
    if start < edge || last < edge {
        edge
    } else if start > last {
        last
    } else {
        start
    }
}

/// Where something `length` long starts to be in the middle of the space
/// that starts at `edge` and is `room` long. An odd unit left over goes
/// after it.
///
/// ```
/// use makiniri_rules::centred;
///
/// assert_eq!(centred(100, 0, 200), 50);
/// assert_eq!(centred(101, 0, 200), 49);
/// assert_eq!(centred(300, 0, 200), -50);
/// ```
#[must_use]
pub const fn centred(length: i32, edge: i32, room: i32) -> i32 {
    edge + ((room - length) >> 1)
}

#[cfg(test)]
mod tests {
    use super::{LIMIT, centred, within};

    #[test]
    fn a_window_that_fits_ends_up_whole_and_moves_the_least() {
        for (edge, room, length) in [(-3, 9, 0), (-3, 9, 4), (0, 9, 9), (5, 9, 1)] {
            for start in -20..20 {
                let got = within(start, length, edge, room);
                assert!(got >= edge && got + length <= edge + room, "{start} {length} {edge}");
                let best = (edge..=edge + room - length).map(|p| (p - start).abs()).min();
                assert_eq!(Some((got - start).abs()), best);
                assert_eq!(within(got, length, edge, room), got, "a second time changes nothing");
            }
        }
    }

    #[test]
    fn a_window_too_long_starts_at_the_edge() {
        for start in -20..20 {
            assert_eq!(within(start, 10, 2, 9), 2);
        }
    }

    #[test]
    fn the_middle_leaves_the_same_on_both_sides() {
        for length in 0..30 {
            let before = centred(length, 7, 15) - 7;
            let after = 15 - length - before;
            assert!(after - before == 0 || after - before == 1, "{length}: {before} {after}");
        }
    }

    #[test]
    fn the_largest_numbers_do_not_overflow() {
        for start in [-LIMIT, LIMIT] {
            for edge in [-LIMIT, LIMIT] {
                assert_eq!(within(start, LIMIT, edge, LIMIT), edge);
                assert_eq!(centred(LIMIT, edge, LIMIT), edge);
                let _ = (within(start, 1, edge, LIMIT), within(start, LIMIT, edge, 1));
            }
        }
    }
}
