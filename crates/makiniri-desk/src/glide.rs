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
//! A window that goes to another screen is drawn on both while it glides: it
//! leaves the one at the edge where it arrives on the other.
//!
//! It is all in whole numbers: the same milliseconds give the same picture.

use crate::{Desk, overview::touch};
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
    /// The key of the screen it is on.
    home: u64,
    /// The screen it came from, while it glides.
    left: Option<u64>,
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
        // The way between the desk and the overview is the overview's own.
        let zooms = self.glide_views(now, at_once || still);
        let jump = at_once || still || self.lifted.is_some() || old.small != self.overview || zooms.0;
        let way = |(id, [x, y, _, _], home): (u32, [i32; 4], u64)| {
            let rests = Way {
                to: (x, y),
                from: (0, 0),
                since: now,
                home,
                left: None,
            };
            let way = match old.ways.get(&id).filter(|_| !jump) {
                Some(way) if way.to == (x, y) && way.home == home => *way,
                Some(way) => {
                    let off = way.off(now);
                    let from = (way.to.0 + off.0 - x, way.to.1 + off.1 - y);
                    // One that turns within its new screen is still seen on the old one.
                    let left = Some(way.home).filter(|old| *old != home);
                    let left = left.or(way.left.filter(|old| off != (0, 0) && *old != home));
                    Way { from, left, ..rests }
                }
                None => rests,
            };
            (id, way)
        };
        let ways: BTreeMap<_, _> = self.all_drawn().into_iter().map(way).collect();
        self.gliding = Glide {
            ways,
            now,
            small: self.overview,
            calm: old.calm,
        };
        let ways = self.gliding.ways.values();
        ways.into_iter().any(|way| way.off(now) != (0, 0)) || zooms.0 || zooms.1
    }

    /// Every window where it is to be drawn, and the display that is its
    /// home. In one row no window leaves its display.
    fn all_drawn(&self) -> Vec<(u32, [i32; 4], u64)> {
        let homes = (0..self.screens.len()).filter_map(|at| self.home_key(at).map(|home| (at, home)));
        let on = |(at, home): (usize, u64)| self.drawn_on(at).into_iter().map(move |(id, area)| (id, area, home));
        homes.flat_map(on).collect()
    }

    /// The same for the overview, and for the windows that go aside.
    fn glide_views(&mut self, now: u64, at_once: bool) -> (bool, bool) {
        self.zoom.0.turn(self.overview, now, at_once);
        self.zoom.1 = now;
        let zooms = self.zoom.0.moves(now);
        if !zooms && !self.overview {
            self.only = None;
        }
        (zooms, self.aside.glide(now, at_once))
    }

    /// Everything to draw on screen `at` now: its own windows, and in front
    /// of them those that are leaving it for another screen.
    #[must_use]
    pub fn seen_on(&self, at: usize) -> Vec<(u32, [i32; 4])> {
        if self.layout.in_row() && !self.is_small() {
            self.row_on(at)
        } else {
            self.own_on(at)
        }
    }

    fn own_on(&self, at: usize) -> Vec<(u32, [i32; 4])> {
        let mut all = self.gliding_on(at);
        let (Some(screen), key) = (self.screens.get(at), self.layout.keys().nth(at)) else {
            return all;
        };
        let others = (0..self.screens.len()).filter(|other| *other != at);
        let others = others.flat_map(|other| self.gliding_on(other));
        all.extend(others.filter(|(id, area)| self.leaves(*id, key) && touch(*area, screen.area)));
        all
    }

    /// Whether a window is on its way out of the screen with this key.
    fn leaves(&self, id: u32, key: Option<u64>) -> bool {
        let way = self.gliding.ways.get(&id);
        way.is_some_and(|way| way.left == key && way.off(self.gliding.now) != (0, 0))
    }

    /// The windows of screen `at` where they are drawn now: on their way to
    /// the places of [`Desk::drawn_on`].
    pub(crate) fn gliding_on(&self, at: usize) -> Vec<(u32, [i32; 4])> {
        if let Some(all) = self.zoomed_on(at) {
            return all;
        }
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

    /// Two screens and a window on each; the first goes to the other screen.
    fn crossing() -> Desk {
        let mut desk = crate::desk::tests::desk(2);
        assert!(!desk.glide(0, false));
        desk.focus(1);
        desk.glide(0, false);
        desk.glide(TIME, false);
        desk.command(&["move-to-display-right"]).unwrap();
        desk
    }

    fn has(desk: &Desk, at: usize) -> bool {
        desk.seen_on(at).iter().any(|(id, _)| *id == 1)
    }

    #[test]
    fn a_window_that_goes_to_another_screen_is_seen_on_both() {
        let mut desk = crossing();
        assert!(desk.glide(1000, false));
        let place = |desk: &Desk, at| desk.seen_on(at).into_iter().find(|(id, _)| *id == 1).unwrap().1;
        assert!(has(&desk, 0), "it begins where it was");
        let mut both = 0;
        for now in 1000..1000 + TIME {
            desk.glide(now, false);
            if has(&desk, 0) && place(&desk, 1)[0] + place(&desk, 1)[2] > 1920 {
                assert_eq!(place(&desk, 0), place(&desk, 1), "one window, one place");
                both += 1;
            }
        }
        assert!(both > 10, "{both}");
        assert_eq!(
            desk.gliding_on(0).len() + desk.gliding_on(1).len(),
            2,
            "one ring and one shadow for each"
        );
        assert!(!desk.glide(1000 + TIME, false));
        assert!(!has(&desk, 0) && has(&desk, 1));
    }

    #[test]
    fn a_window_that_returns_on_its_way_belongs_to_the_first_screen_again() {
        let mut desk = crossing();
        desk.glide(1000, false);
        desk.glide(1050, false);
        desk.command(&["move-to-display-left"]).unwrap();
        assert!(desk.glide(1050, false));
        assert!(has(&desk, 0));
        assert!(!desk.glide(1050 + TIME, false));
        assert!(has(&desk, 0) && !has(&desk, 1));
        assert!(desk.seen_on(7).is_empty(), "there is no such screen");
    }

    #[test]
    fn nothing_moves_for_who_wants_that() {
        let ways: [fn(&mut Desk) -> bool; 3] = [
            |desk| {
                desk.still = true;
                false
            },
            |desk| {
                desk.set_calm(true);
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
            // Neither does the overview.
            desk.set_overview(true);
            assert!(!desk.glide(1001, at_once));
            assert_eq!(desk.seen_on(0), desk.drawn_on(0));
        }
    }

    #[test]
    fn the_overview_opens_and_closes_like_a_camera() {
        let mut desk = three();
        desk.focus(1);
        assert!(!desk.glide(1000, true));
        let (near, wide) = (desk.shown_on(0), |all: &[(u32, [i32; 4])]| {
            all.iter().map(|w| w.1[2]).max()
        });
        desk.set_overview(true);
        assert!(desk.glide(2000, false));
        // One lies just beyond the edge, where nobody sees it.
        for (id, area) in near.iter().filter(|w| w.1[0] < 1920) {
            assert!(desk.seen_on(0).contains(&(*id, *area)), "it begins where it was");
        }
        let mut before = wide(&desk.seen_on(0));
        for now in (2020..2420).step_by(20) {
            assert!(desk.glide(now, false));
            let next = wide(&desk.seen_on(0));
            assert!(next <= before, "only smaller");
            before = next;
        }
        assert!(!desk.glide(2420, false));
        assert_eq!(desk.seen_on(0), desk.drawn_on(0));
        desk.set_overview(false);
        assert!(desk.glide(3000, false));
        assert_eq!(wide(&desk.seen_on(0)), before);
        assert!(!desk.glide(3420, false));
        assert_eq!(desk.seen_on(0), near);
    }
}
