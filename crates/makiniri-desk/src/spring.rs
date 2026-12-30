// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A spring that does not bounce: fast at first, then slower, never past the
//! end. A person who changes their mind on the way turns it where it is.
//!
//! It lasts a quarter of a second as springs are counted, and is at rest
//! after 420 milliseconds. All in whole numbers: the same milliseconds give
//! the same picture.

// The whole way.
pub(crate) use makiniri_rules::part::FULL;
/// Milliseconds between two entries of [`LEFT`].
const STEP: u64 = 20;
/// How much of the way is left every [`STEP`]: (1 + a) / e^a, where a is 25
/// times the seconds.
const LEFT: [i32; 22] = [
    4096, 3727, 3014, 2285, 1663, 1177, 816, 557, 375, 250, 166, 109, 71, 46, 30, 19, 12, 8, 5, 3, 2, 0,
];

/// How much of [`FULL`] is left after so many milliseconds.
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)] // less than STEP
fn left(gone: u64) -> i32 {
    let at = usize::try_from(gone / STEP).unwrap_or(LEFT.len());
    let (Some(now), next) = (LEFT.get(at), LEFT.get(at + 1).copied().unwrap_or(0)) else {
        return 0;
    };
    now - (now - next) * (gone % STEP) as i32 / STEP as i32
}

/// Something that opens and closes.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Spring {
    pub(crate) open: bool,
    /// How far open it was when it last turned.
    from: i32,
    since: u64,
}

impl Spring {
    /// How far open it is: 0 to [`FULL`].
    pub(crate) fn at(self, now: u64) -> i32 {
        let to = if self.open { FULL } else { 0 };
        to + (self.from - to) * left(self.gone(now)) / FULL
    }

    /// Open or close it from here on; `at_once` without a movement.
    pub(crate) fn turn(&mut self, open: bool, now: u64, at_once: bool) {
        if at_once {
            let from = if open { FULL } else { 0 };
            *self = Self { open, from, since: 0 };
        } else if open != self.open {
            *self = Self {
                open,
                from: self.at(now),
                since: now,
            };
        }
    }

    /// Whether it is on its way.
    pub(crate) fn moves(self, now: u64) -> bool {
        self.at(now) != if self.open { FULL } else { 0 }
    }

    /// Milliseconds since it last turned.
    pub(crate) fn gone(self, now: u64) -> u64 {
        now.saturating_sub(self.since)
    }
}

/// The place between two rectangles, `at` of [`FULL`].
pub(crate) fn between(from: [i32; 4], to: [i32; 4], at: i32) -> [i32; 4] {
    #[allow(clippy::cast_possible_truncation)] // between two that fit
    let mix = |a: i32, b: i32| (i64::from(a) + (i64::from(b) - i64::from(a)) * i64::from(at) / i64::from(FULL)) as i32;
    std::array::from_fn(|i| mix(from[i], to[i]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::cast_precision_loss)] // small numbers
    fn the_table_is_the_spring() {
        for (n, entry) in LEFT.iter().enumerate().take(21) {
            let a = n as f64 / 2.0;
            assert!(
                (f64::from(*entry) - 4096.0 * (1.0 + a) * (-a).exp()).abs() <= 0.5,
                "{n}"
            );
        }
    }

    #[test]
    fn it_only_gets_nearer_and_ends() {
        assert_eq!((left(0), left(420), left(u64::MAX)), (FULL, 0, 0));
        assert!((0..500).all(|t| left(t + 1) <= left(t)));
        let mut spring = Spring::default();
        spring.turn(true, 1000, false);
        assert_eq!((spring.at(1000), spring.at(1420)), (0, FULL));
        assert!(spring.moves(1100) && !spring.moves(1420));
        assert!((1960..2140).contains(&spring.at(1067)), "half way after 67 ms");
    }

    #[test]
    fn it_turns_where_it_is() {
        let mut spring = Spring::default();
        spring.turn(true, 0, false);
        let half = spring.at(67);
        spring.turn(true, 67, false);
        assert_eq!(spring.at(67), half, "asked twice, it goes on");
        spring.turn(false, 67, false);
        assert_eq!((spring.at(67), spring.at(487)), (half, 0));
        spring.turn(true, 500, true);
        assert_eq!((spring.at(500), spring.moves(500)), (FULL, false));
    }

    #[test]
    fn a_window_on_its_way_is_between_two_places() {
        let (from, to) = ([0, 0, 100, 50], [i32::MIN, 10, 50, i32::MAX]);
        assert_eq!((between(from, to, 0), between(from, to, FULL)), (from, to));
        assert_eq!(between([0; 4], [10, 20, -10, 4], FULL / 2), [5, 10, -5, 2]);
    }
}
