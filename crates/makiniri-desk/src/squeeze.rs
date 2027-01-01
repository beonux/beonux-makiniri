// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a floating window had before a bar took its room, such as the
//! keyboard on the screen. It is smaller while the bar is there, and has its
//! own place again when the bar goes.
//!
//! **Data.** For each such window its place and the free room of its screen,
//! both from before the bar came.

use crate::{Desk, Screen};
use std::collections::BTreeMap;

/// The place of a window, and the free room it had there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Before {
    place: [i32; 4],
    free: [i32; 4],
    area: [i32; 4],
}

/// Whether `inner` lies whole within `outer`.
fn holds(outer: [i32; 4], inner: [i32; 4]) -> bool {
    (0..2).all(|at| inner[at] >= outer[at] && inner[at] + inner[at + 2] <= outer[at] + outer[at + 2])
}

impl Before {
    /// The screen has the same size and less room, and the window does not
    /// fit there where it is.
    fn is_squeezed_by(&self, now: &Screen) -> bool {
        now.area == self.area && holds(self.free, now.free) && !holds(now.free, self.place)
    }
}

impl Desk {
    /// The floating windows that are seen, before the screens change.
    pub(crate) fn floating_now(&self) -> BTreeMap<u32, Before> {
        let ids = self.shown().into_iter().map(|(id, _)| id);
        let floating = ids.filter(|id| self.floats(*id) && !self.is_full(*id));
        let place = |id| {
            self.place_of(id).map(|(screen, place)| {
                let (free, area) = (screen.free, screen.area);
                (id, Before { place, free, area })
            })
        };
        floating.filter_map(place).collect()
    }

    /// The screens have changed: a window that lost its room gets what is
    /// left of it, and one whose room is back has its own place again.
    pub(crate) fn squeeze(&mut self, before: BTreeMap<u32, Before>) {
        for (id, was) in before {
            self.squeezed.entry(id).or_insert(was);
        }
        for (id, was) in std::mem::take(&mut self.squeezed) {
            self.squeeze_one(id, was);
        }
    }

    fn squeeze_one(&mut self, id: u32, was: Before) {
        let Some((screen, [x, y, w, h])) = self.place_of(id).filter(|_| self.floats(id)) else {
            // On another workspace, or in the dock: it waits. One that was closed does not.
            self.squeezed
                .extend(self.windows.contains_key(&id).then_some((id, was)));
            return;
        };
        let [_, _, wide, high] = screen.free;
        if was.is_squeezed_by(screen) {
            self.put(id, [x, y, w.min(wide), h.min(high)]);
            self.squeezed.insert(id, was);
        } else if screen.area == was.area {
            self.put(id, was.place);
        }
    }

    /// A person or the window itself gives it another place: that one counts.
    pub(crate) fn forget_squeeze(&mut self, id: u32) {
        self.squeezed.remove(&id);
    }
}

#[cfg(test)]
mod tests {
    use crate::desk::tests::{desk, told};

    /// The keyboard on the screen comes and goes.
    fn keyboard(desk: &mut crate::Desk, high: i32) {
        let mut screens = desk.screens().to_vec();
        screens[0].free[3] = 1041 - high;
        desk.set_screens(screens).unwrap();
    }

    #[test]
    fn a_window_has_its_size_and_place_again_when_the_keyboard_goes() {
        let mut desk = desk(1);
        let id = desk.open_floating(told("player"), None, (900, 709), 0).unwrap();
        let before = desk.place_of(id).unwrap().1;
        for _ in 0..2 {
            keyboard(&mut desk, 500);
            let [x, y, w, h] = desk.place_of(id).unwrap().1;
            assert_eq!((x, y, w, h), (before[0], 39, 900, 541));
            assert!(!desk.fit(id, (900, 405)), "less room is no wish of the program");
            assert_eq!(desk.place_of(id).unwrap().1[3], 541);
            keyboard(&mut desk, 500);
            keyboard(&mut desk, 0);
            assert_eq!(desk.place_of(id).unwrap().1, before);
        }
        assert!(desk.fit(id, (600, 338)), "with its room back it may choose");
    }

    #[test]
    fn a_window_that_has_room_beside_the_keyboard_stays() {
        let mut desk = desk(1);
        let id = desk.open_floating(told("small"), None, (300, 200), 0).unwrap();
        desk.put(id, [100, 100, 300, 200]);
        keyboard(&mut desk, 500);
        assert_eq!(desk.place_of(id).unwrap().1, [100, 100, 300, 200]);
        assert!(desk.fit(id, (310, 210)));
    }

    #[test]
    fn a_window_that_a_person_moves_beside_the_keyboard_stays_there() {
        let mut desk = desk(1);
        let id = desk.open_floating(told("player"), None, (900, 709), 0).unwrap();
        keyboard(&mut desk, 500);
        let drag = desk.hold(id, (600.0, 300.0), (0, 1)).unwrap();
        desk.drag(&drag, (600.0, 200.0));
        desk.let_go();
        let moved = desk.place_of(id).unwrap().1;
        keyboard(&mut desk, 0);
        assert_eq!(desk.place_of(id).unwrap().1, moved);
    }

    #[test]
    fn a_window_that_was_away_or_closed_is_no_trouble() {
        let mut desk = desk(1);
        let away = desk.open_floating(told("away"), None, (900, 709), 0).unwrap();
        let closed = desk.open_floating(told("closed"), None, (900, 709), 0).unwrap();
        let before = desk.place_of(away).unwrap().1;
        keyboard(&mut desk, 500);
        desk.put_away(away);
        desk.close(closed);
        keyboard(&mut desk, 400);
        assert_eq!(desk.squeezed.keys().copied().collect::<Vec<_>>(), [away]);
        desk.layout.bring_back(makiniri_layout::WindowId(away));
        keyboard(&mut desk, 0);
        assert_eq!((desk.place_of(away).unwrap().1, desk.squeezed.len()), (before, 0));
    }

    #[test]
    fn another_size_of_the_screen_is_no_keyboard() {
        let mut desk = desk(1);
        let id = desk.open_floating(told("player"), None, (900, 709), 0).unwrap();
        let mut screens = desk.screens().to_vec();
        (screens[0].area, screens[0].free) = ([0, 0, 1280, 720], [0, 39, 1280, 681]);
        desk.set_screens(screens).unwrap();
        assert!(desk.squeezed.is_empty());
        assert_eq!(desk.place_of(id).unwrap().1[2..], [900, 709]);
    }
}
