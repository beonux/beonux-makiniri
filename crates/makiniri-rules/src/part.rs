// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The picture of the windows parts in the middle, and its two halves leave
//! to their sides. A piece of each stays in sight.

/// The whole of a way, as a power of two: a multiplication and a shift, not
/// a division, so that Anneal can follow it.
const PARTS: u32 = 12;

/// The whole of a way.
pub const FULL: i32 = 1 << PARTS;

/// Where the middle of something `length` long is: the length of the first
/// half. The second one has the rest.
///
/// ```
/// use makiniri_rules::part::half;
///
/// assert_eq!(half(1921), 960);
/// ```
#[must_use]
pub const fn half(length: i32) -> i32 {
    length >> 1
}

/// How far a half `length` long has gone after `far` of [`FULL`], when a
/// piece `stays` long is still seen at the end. One that is not longer than
/// that does not move.
///
/// ```
/// use makiniri_rules::part::{FULL, way};
///
/// assert_eq!(way(960, 21, 0), 0);
/// assert_eq!(way(960, 21, FULL), 939);
/// assert_eq!(way(15, 21, FULL), 0);
/// ```
#[must_use]
#[allow(clippy::cast_possible_truncation)] // at most `length`
pub const fn way(length: i32, stays: i32, far: i32) -> i32 {
    if length <= stays {
        return 0;
    }
    (((length - stays) as i64 * far as i64) >> PARTS) as i32
}

#[cfg(test)]
mod tests {
    use super::{FULL, half, way};
    use crate::LIMIT;

    #[test]
    fn halves_make_the_whole() {
        for length in [0, 1, 2, 1079, 1080, LIMIT] {
            let second = length - half(length);
            assert!(second == half(length) || second == half(length) + 1, "{length}");
        }
    }

    #[test]
    fn a_half_goes_as_far_as_its_piece_allows() {
        for length in [0, 1, 20, 21, 22, 540, 961, LIMIT] {
            let mut last = 0;
            for far in 0..=FULL {
                let gone = way(length, 21, far);
                assert!(gone >= last && gone <= (length - 21).max(0), "{length} {far}");
                last = gone;
            }
            assert_eq!(last, (length - 21).max(0), "{length}");
        }
    }
}
