// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows glide to a new place instead of jumping there, so that a person
//! sees where each one went.
//!
//! The desk is at its new place at once: a click, the keyboard and every
//! program see that. Only the drawing comes after, by a distance that gets
//! smaller and is gone after [`TIME`] milliseconds. For each window it is
//! one pair of numbers; nothing is kept once a window rests.
//!
//! It is all in whole numbers: the same milliseconds give the same picture.

use crate::Desk;
use std::collections::BTreeMap;

/// How long a window glides, in milliseconds.
const TIME: u64 = 233;

/// One window's way.
#[derive(Clone, Copy, Debug)]
struct Way {
    /// Where it goes.
    to: (i32, i32),
    /// How far from there it began.
    from: (i32, i32),
    /// When.
    since: u64,
}

/// The ways of all windows on a screen.
#[derive(Clone, Debug, Default)]
pub(crate) struct Glide {
    ways: BTreeMap<u32, Way>,
    now: u64,
    /// All windows were shown small.
    small: bool,
    /// The config file wants no movement.
    pub(crate) calm: bool,
}

/// How much of `far` is left after so many milliseconds: fast at first,
/// then slower, never past the end.
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)] // at most `far`
fn left(far: i32, gone: u64) -> i32 {
    let rest = TIME.saturating_sub(gone) as i64;
    let whole = TIME as i64;
    (i64::from(far) * rest * rest * rest / (whole * whole * whole)) as i32
}

impl Way {
    fn off(&self, now: u64) -> (i32, i32) {
        let gone = now.saturating_sub(self.since);
        (left(self.from.0, gone), left(self.from.1, gone))
    }
}

impl Desk {
    /// Look where the windows are to be at `now` milliseconds. `at_once`
    /// when a person holds one: it is where the hand is. Whether any still
    /// moves, so that the host draws again.
    pub fn glide(&mut self, now: u64, at_once: bool) -> bool {
        let still = self.is_still();
        let old = std::mem::take(&mut self.gliding);
        // Between the sizes of the overview and the desk there is no way.
        let jump = at_once || still || self.lifted.is_some() || old.small != self.overview;
        let all = (0..self.screens.len()).flat_map(|at| self.drawn_on(at));
        let way = |(id, [x, y, _, _]): (u32, [i32; 4])| {
            let rests = Way {
                to: (x, y),
                from: (0, 0),
                since: now,
            };
            let way = match old.ways.get(&id).filter(|_| !jump) {
                Some(way) if way.to == (x, y) => *way,
                Some(way) => {
                    let off = way.off(now);
                    let from = (way.to.0 + off.0 - x, way.to.1 + off.1 - y);
                    Way { from, ..rests }
                }
                None => rests,
            };
            (id, way)
        };
        let ways: BTreeMap<_, _> = all.map(way).collect();
        self.gliding = Glide {
            ways,
            now,
            small: self.overview,
            calm: old.calm,
        };
        let ways = self.gliding.ways.values();
        ways.into_iter().any(|way| way.off(now) != (0, 0))
    }

    /// The windows of screen `at` where they are drawn now: on their way to
    /// the places of [`Desk::drawn_on`].
    #[must_use]
    pub fn seen_on(&self, at: usize) -> Vec<(u32, [i32; 4])> {
        let mut all = self.drawn_on(at);
        for (id, [x, y, _, _]) in &mut all {
            if let Some(way) = self.gliding.ways.get(id) {
                let off = way.off(self.gliding.now);
                (*x, *y) = (way.to.0 + off.0, way.to.1 + off.1);
            }
        }
        all
    }

    /// Whether the person or the config file wants no movement.
    #[must_use]
    pub fn is_still(&self) -> bool {
        self.still || self.gliding.calm
    }

    /// The config file wants no movement.
    pub fn set_calm(&mut self, calm: bool) {
        self.gliding.calm = calm;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::tests::{desk, told};

    /// The left edge of a window, as it is drawn and as it is.
    fn edges(desk: &Desk, id: u32) -> (i32, i32) {
        let find = |all: Vec<(u32, [i32; 4])>| all.into_iter().find(|(each, _)| *each == id).unwrap().1[0];
        (find(desk.seen_on(0)), find(desk.drawn_on(0)))
    }

    /// Three windows at rest, the first out of sight.
    fn three() -> Desk {
        let mut desk = desk(1);
        desk.open(told("two"), 0).unwrap();
        desk.open(told("three"), 0).unwrap();
        assert!(!desk.glide(0, false), "a new window is there at once");
        desk
    }

    #[test]
    fn what_is_left_gets_smaller_and_ends() {
        for far in [-4000, -1, 0, 1, 377, i32::MAX, i32::MIN] {
            assert_eq!((left(far, 0), left(far, TIME), left(far, u64::MAX)), (far, 0, 0));
            for gone in 0..TIME {
                let (now, next) = (left(far, gone).unsigned_abs(), left(far, gone + 1).unsigned_abs());
                assert!(next <= now, "{far} at {gone}");
            }
        }
    }

    #[test]
    fn a_window_glides_to_its_new_place() {
        let mut desk = three();
        let (_, before) = edges(&desk, 1);
        desk.focus(1);
        assert!(desk.glide(1000, false));
        let (seen, to) = edges(&desk, 1);
        assert_eq!(seen, before, "it begins where it was");
        assert_ne!(to, before);
        assert!(desk.glide(1100, false));
        let (seen, _) = edges(&desk, 1);
        assert!((before.min(to)..before.max(to)).contains(&seen));
        // Back again on the way: it turns where it is.
        desk.focus(3);
        assert!(desk.glide(1100, false));
        assert_eq!(edges(&desk, 1), (seen, before));
        assert!(!desk.glide(1100 + TIME, false));
        assert_eq!(edges(&desk, 1), (before, before));
    }

    #[test]
    fn nothing_moves_for_who_wants_that() {
        let ways: [fn(&mut Desk) -> bool; 4] = [
            |desk| {
                desk.still = true;
                false
            },
            |desk| {
                desk.set_calm(true);
                false
            },
            |desk| {
                desk.set_overview(true);
                false
            },
            |_| true,
        ];
        for way in ways {
            let mut desk = three();
            desk.focus(1);
            let at_once = way(&mut desk);
            assert!(!desk.glide(1000, at_once));
            assert_eq!(desk.seen_on(0), desk.drawn_on(0));
        }
    }
}
