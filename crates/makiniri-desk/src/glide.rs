// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows glide to a new place instead of jumping there, so that a person
//! sees where each one went.
//!
//! The desk is at its new place at once: a click, the keyboard and every
//! program see that. Only the drawing comes after, by a distance that gets
//! smaller and is gone after [`WINDOW`] milliseconds. For each window it is
//! a pair of numbers for each change of its goal within that time.
//!
//! A window that goes to another screen is drawn on both while it glides: it
//! leaves the one at the edge where it arrives on the other.

use crate::{
    Desk,
    motion::{Steps, WINDOW},
    overview::touch,
    pop::{Seen, room},
};
use std::collections::{BTreeMap, BTreeSet};

/// One window's way.
#[derive(Clone, Debug)]
struct Way {
    /// Where it goes.
    to: [i32; 2],
    /// How far it still is from there.
    steps: Steps,
    /// The key of the screen it is on.
    home: u64,
    /// The screen it came from, while it glides.
    left: Option<u64>,
    seen: Seen,
}

/// The ways of all windows on a screen.
#[derive(Clone, Debug, Default)]
pub(crate) struct Glide {
    ways: BTreeMap<u32, Way>,
    pub(crate) now: u64,
    /// All windows were shown small.
    small: bool,
    /// The config file wants no movement.
    pub(crate) calm: bool,
    /// Windows that have no picture yet.
    pub(crate) waits: BTreeSet<u32>,
    /// Windows that are to come with a pop, wherever they were.
    pub(crate) fresh: BTreeSet<u32>,
}

impl Glide {
    /// Whether a window is seen; none for one that nobody asked for.
    pub(crate) fn seen(&self, id: u32) -> Option<Seen> {
        self.ways.get(&id).map(|way| way.seen)
    }
}

impl Way {
    fn off(&self, now: u64) -> [i32; 2] {
        self.steps.off(now, WINDOW)
    }

    fn moves(&self, now: u64) -> bool {
        self.steps.moves(now, WINDOW)
    }

    /// The same window with a new goal, from where it is and as fast.
    fn turned(mut self, to: [i32; 2], home: u64, now: u64) -> Self {
        // One that turns within its new screen is still seen on the old one.
        let still = self.left.filter(|old| *old != home && self.moves(now));
        self.left = Some(self.home).filter(|old| *old != home).or(still);
        let far = [self.to[0] - to[0], self.to[1] - to[1]];
        self.steps.add(far, now, WINDOW);
        Self { to, home, ..self }
    }
}

impl Desk {
    /// Look where the windows are to be at `now` milliseconds. `at_once`
    /// when a person holds one: it is where the hand is. Whether any still
    /// moves, so that the host draws again.
    pub fn glide(&mut self, now: u64, at_once: bool) -> bool {
        let still = self.is_still();
        let mut old = std::mem::take(&mut self.gliding);
        // The way between the desk and the overview is the overview's own.
        let zooms = self.glide_views(now, at_once || still);
        let jump = self.should_jump(at_once || still, old.small, zooms.0);
        let mut ways = BTreeMap::new();
        for (id, area, home) in self.all_drawn() {
            let previous = (!jump).then(|| old.ways.remove(&id)).flatten();
            let fresh = old.fresh.contains(&id) && !jump;
            ways.insert(id, self.step_way(previous, fresh, area, home, now));
        }
        let any = ways
            .values()
            .any(|way| way.moves(now) || matches!(way.seen, Seen::Comes(_)));
        self.gliding = Glide {
            ways,
            now,
            small: self.overview,
            fresh: BTreeSet::new(),
            ..old
        };
        any || zooms.0 || zooms.1
    }

    fn should_jump(&self, immediate: bool, was_small: bool, zooming: bool) -> bool {
        immediate || self.lifted.is_some() || was_small != self.overview || zooming
    }

    fn step_way(&self, previous: Option<Way>, fresh: bool, area: [i32; 4], home: u64, now: u64) -> Way {
        let to = [area[0], area[1]];
        let mut way = match previous {
            Some(way) if way.to == to && way.home == home => way,
            Some(way) => way.turned(to, home, now),
            None => self.rests(area, home),
        };
        if fresh {
            way.seen = Seen::Out;
        }
        way.seen = self.next_seen(&way, area, now);
        way
    }

    fn next_seen(&self, way: &Way, area: [i32; 4], now: u64) -> Seen {
        let off = way.off(now);
        let here = [way.to[0] + off[0], way.to[1] + off[1], area[2], area[3]];
        way.seen.next(now, self.room_of(way, here), self.room_of(way, area))
    }

    /// The way of a window that is where it stays.
    fn rests(&self, area: [i32; 4], home: u64) -> Way {
        let mut way = Way {
            to: [area[0], area[1]],
            steps: Steps::default(),
            home,
            left: None,
            seen: Seen::Out,
        };
        way.seen = Seen::at_once(self.room_of(&way, area));
        way
    }

    /// How much of a window at `area` is seen on the screens it may be on.
    fn room_of(&self, way: &Way, area: [i32; 4]) -> f64 {
        let any = self.layout.in_row();
        let is_home = |key| any || key == Some(way.home) || way.left.is_some() && key == way.left;
        let screens = self.screens.iter().zip(self.layout.keys());
        room(
            area,
            screens.filter(|(_, key)| is_home(Some(*key))).map(|(s, _)| s.area),
        )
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
        way.is_some_and(|way| way.left == key && way.moves(self.gliding.now))
    }

    /// The windows of screen `at` where they are drawn now: on their way to
    /// the places of [`Desk::drawn_on`].
    pub(crate) fn gliding_on(&self, at: usize) -> Vec<(u32, [i32; 4])> {
        if let Some(all) = self.zoomed_on(at) {
            return self.popped(all);
        }
        let mut all = self.drawn_on(at);
        for (id, [x, y, _, _]) in &mut all {
            if let Some(way) = self.gliding.ways.get(id) {
                let off = way.off(self.gliding.now);
                (*x, *y) = (way.to[0] + off[0], way.to[1] + off[1]);
            }
        }
        self.popped(all)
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
        assert!(!desk.glide(1100 + WINDOW, false));
        assert_eq!(edges(&desk, 1), (before, before));
    }

    /// Two screens and a window on each; the first goes to the other screen.
    fn crossing() -> Desk {
        let mut desk = crate::desk::tests::desk(2);
        assert!(!desk.glide(0, false));
        desk.focus(1);
        desk.glide(0, false);
        desk.glide(WINDOW, false);
        desk.command(&["move-to-display-right"]).unwrap();
        desk
    }

    fn has(desk: &Desk, at: usize) -> bool {
        desk.seen_on(at).iter().any(|(id, _)| *id == 1)
    }

    fn place_of(desk: &Desk, at: usize) -> [i32; 4] {
        desk.seen_on(at).into_iter().find(|(id, _)| *id == 1).unwrap().1
    }

    #[test]
    fn a_window_that_goes_to_another_screen_is_seen_on_both() {
        let mut desk = crossing();
        assert!(desk.glide(1000, false));
        assert!(has(&desk, 0), "it begins where it was");
        let mut both = 0;
        for now in 1000..1000 + WINDOW {
            desk.glide(now, false);
            let right = place_of(&desk, 1);
            if has(&desk, 0) && right[0] + right[2] > 1920 {
                assert_eq!(place_of(&desk, 0), right, "one window, one place");
                both += 1;
            }
        }
        assert!(both > 10, "{both}");
        assert_eq!(
            desk.gliding_on(0).len() + desk.gliding_on(1).len(),
            2,
            "one ring and one shadow for each"
        );
        assert!(!desk.glide(1000 + WINDOW, false));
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
        assert!(!desk.glide(1050 + WINDOW, false));
        assert!(has(&desk, 0) && !has(&desk, 1));
        assert!(desk.seen_on(7).is_empty(), "there is no such screen");
    }

    #[test]
    fn a_window_that_turns_on_its_new_screen_is_still_seen_on_the_old_one() {
        let mut desk = crossing();
        desk.glide(1000, false);
        desk.glide(1050, false);
        let before = desk.gliding.ways[&1].to;
        desk.open(told("beside it"), 1).unwrap();
        assert!(desk.glide(1060, false));
        assert_ne!(desk.gliding.ways[&1].to, before, "it has a new goal");
        assert!(has(&desk, 0) && has(&desk, 1));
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
        for now in (2020..2382).step_by(20) {
            assert!(desk.glide(now, false));
            let next = wide(&desk.seen_on(0));
            assert!(next <= before, "only smaller");
            before = next;
        }
        assert!(!desk.glide(2382, false));
        assert_eq!(desk.seen_on(0), desk.drawn_on(0));
        desk.set_overview(false);
        assert!(desk.glide(3000, false));
        assert_eq!(wide(&desk.seen_on(0)), before);
        assert!(!desk.glide(3382, false));
        assert_eq!(desk.seen_on(0), near);
    }
}
