// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A window that stays at one side, and the room it leaves for the others.

/// The lesser golden share, 0.381966, in parts of 2^20, rounded down. A
/// multiplication and a shift, not a division, so that Anneal can follow it.
const LESSER: i64 = 400_520;
const PARTS: u32 = 20;

/// The length of a pinned window that would like to be `wish` long in a
/// space of `room`: at most the lesser golden share, so the others keep
/// the greater one.
///
/// ```
/// use makiniri_rules::pin::length;
///
/// assert_eq!(length(100, 377), 100);
/// assert_eq!(length(300, 377), 144);
/// ```
#[must_use]
#[allow(clippy::cast_possible_truncation)] // less than `room`
pub const fn length(wish: i32, room: i32) -> i32 {
    let most = ((room as i64 * LESSER) >> PARTS) as i32;
    if wish < most { wish } else { most }
}

/// Where a pinned window `length` long starts, with `gap` around it, in
/// the space that starts at `edge` and is `room` long.
///
/// ```
/// use makiniri_rules::pin::start;
///
/// assert_eq!(start(100, 0, 1000, 10, true), 10);
/// assert_eq!(start(100, 0, 1000, 10, false), 890);
/// ```
#[must_use]
pub const fn start(length: i32, edge: i32, room: i32, gap: i32, first: bool) -> i32 {
    if first { edge + gap } else { edge + room - gap - length }
}

/// Where the space for the others starts; it is `room - length - gap`
/// long. The gap between them and the window is the others' own.
///
/// ```
/// use makiniri_rules::pin::rest;
///
/// assert_eq!(rest(100, 0, 10, true), 110);
/// assert_eq!(rest(100, 0, 10, false), 0);
/// ```
#[must_use]
pub const fn rest(length: i32, edge: i32, gap: i32, first: bool) -> i32 {
    if first { edge + gap + length } else { edge }
}

#[cfg(test)]
mod tests {
    use super::{length, rest, start};
    use crate::LIMIT;

    #[test]
    fn the_window_and_the_others_share_the_room() {
        for (wish, edge, room, gap) in [(50, -7, 400, 5), (900, 0, 1000, 12), (1, 3, 9, 0)] {
            let long = length(wish, room);
            assert!(long <= wish && f64::from(long) <= 0.382 * f64::from(room));
            let left = room - long - gap;
            for first in [true, false] {
                let (window, others) = (start(long, edge, room, gap, first), rest(long, edge, gap, first));
                assert!(window - gap >= edge && window + long + gap <= edge + room);
                assert!(others >= edge && others + left <= edge + room);
                assert!(window + long <= others || others + left <= window, "they are apart");
            }
        }
    }

    #[test]
    fn the_largest_length_does_not_overflow() {
        let long = length(LIMIT, LIMIT);
        assert_eq!(long, 97_783_203);
        for edge in [-LIMIT, LIMIT] {
            for first in [true, false] {
                let _ = (start(long, edge, LIMIT, LIMIT, first), rest(long, edge, LIMIT, first));
            }
        }
    }
}
