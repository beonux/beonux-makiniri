// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The list of open windows, for a dock: also those that were put away,
//! which come back from there.

use crate::Desk;
use makiniri_layout::WindowId;

/// One open window, as a dock shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    /// Its number.
    pub id: u32,
    /// Its title.
    pub title: String,
    /// Its program's name, as desktop files have it.
    pub app: String,
    /// The screen it is on, by its place; none for one that was put away.
    pub screen: Option<usize>,
    /// It has the focus.
    pub used: bool,
    /// It fills its screen.
    pub full: bool,
}

/// What a person had before a window came.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Before {
    pub(crate) focused: Option<u32>,
    pub(crate) view: f64,
}

impl Desk {
    /// What a person has now.
    #[must_use]
    pub fn before(&self) -> Before {
        Before {
            focused: self.focused(),
            view: self.layout.current().view(),
        }
    }

    /// Every open window, the first one first.
    #[must_use]
    pub fn listed(&self) -> Vec<Listed> {
        let (away, used) = (self.away(), self.focused());
        let mut screens = std::collections::BTreeMap::new();
        self.layout.each_everywhere(|screen, _, window, _| {
            screens.insert(window.0, screen);
        });
        let all = self.windows.iter().map(|(id, told)| Listed {
            id: *id,
            title: told.title.clone(),
            app: told.app.clone(),
            screen: screens.get(id).copied().filter(|_| !away.contains(id)),
            used: used == Some(*id),
            full: self.is_full(*id),
        });
        all.collect()
    }

    /// A window that chose its own size has it now, and its middle stays
    /// where it was. It keeps the gap of a column to every edge. One that has less room
    /// for now, as the keyboard is there, chose nothing. Whether that changed
    /// anything; a window that fills its screen or stands in a column stays.
    pub fn fit(&mut self, id: u32, size: (i32, i32)) -> bool {
        let is_free = self.floats(id) && !self.is_full(id) && !self.squeezed.contains_key(&id);
        let place = self.place_of(id).filter(|_| is_free);
        let Some((free, area)) = place.map(|(screen, area)| (screen.free, area)) else {
            return false;
        };
        // Its answer to the size that it was given, also one that a hand pulled over the whole screen.
        if [size.0, size.1] == area[2..] {
            return false;
        }
        #[allow(clippy::cast_possible_truncation)] // a gap is a few points
        let gap = self.gap as i32;
        let (x, w) = resized((area[0], area[2]), size.0, (free[0], free[2]), gap);
        let (y, h) = resized((area[1], area[3]), size.1, (free[1], free[3]), gap);
        if [w, h] == area[2..] {
            return false;
        }
        self.put(id, [x, y, w, h]);
        true
    }

    /// A window said only with its first picture that it has a single size:
    /// it leaves its column and floats in the middle. The others stand as if
    /// it had never been among them: `before` is what a person had when it
    /// came. Whether it did.
    pub fn float_new(&mut self, id: u32, before: Before, size: (i32, i32)) -> bool {
        let screen = self.listed().iter().find(|l| l.id == id).and_then(|l| l.screen);
        let Some(screen) = screen.filter(|_| !self.floats(id)) else {
            return false;
        };
        let used = self.focused();
        self.forget_squeeze(id);
        self.layout.close(WindowId(id));
        if used == Some(id) {
            let known = before.focused.filter(|other| self.windows.contains_key(other));
            // It is in no column now, so for the only window this does nothing.
            self.focus(known.unwrap_or(id));
            self.layout.current_mut().show_from(before.view);
        }
        let size = (f64::from(size.0), f64::from(size.1));
        // It closed just now, so its screen is there.
        let _ = self.layout.float(WindowId(id), None, size, screen);
        self.layout.focus(WindowId(used.unwrap_or(id)));
        true
    }
}

/// Where a window starts and how long it is with another length: around its
/// middle, and inside the room, with a gap to its edges. All of them are a
/// start and a length.
fn resized(now: (i32, i32), wish: i32, room: (i32, i32), gap: i32) -> (i32, i32) {
    let (first, most) = (room.0 + gap, room.1 - 2 * gap);
    let length = wish.min(most).max(1);
    let start = now.0 + (now.1 - length) / 2;
    (start.min(first + most - length).max(first), length)
}

#[cfg(test)]
mod tests {
    use crate::desk::tests::{desk, told};

    #[test]
    fn a_dock_lists_every_window() {
        let mut desk = desk(2);
        let third = desk.open(told("mail"), 1).unwrap();
        desk.set_full(1, true);
        desk.put_away(third);
        let listed = desk.listed();
        let brief: Vec<_> = listed.iter().map(|l| (l.id, l.screen, l.used, l.full)).collect();
        let used = desk.focused();
        let row = |id, screen, full| (id, screen, used == Some(id), full);
        assert_eq!(
            brief,
            [row(1, Some(0), true), row(2, Some(1), false), row(3, None, false)]
        );
        assert_eq!(
            (listed[2].title.as_str(), listed[2].app.as_str()),
            ("mail window", "mail")
        );
    }

    #[test]
    fn a_late_dialog_leaves_the_row_as_it_was() {
        let mut desk = desk(3);
        desk.focus(1);
        let (row_before, before) = (desk.shown(), desk.before());
        let id = desk.open(told("clock"), 0).unwrap();
        assert!(desk.float_new(id, before, (400, 300)));
        assert!(!desk.float_new(id, before, (400, 300)), "it floats");
        assert!(!desk.float_new(99, before, (400, 300)));
        let (screen, area) = desk.place_of(id).unwrap();
        let [x, y, w, h] = screen.free;
        assert_eq!(area[2..], [400, 300]);
        assert!(
            (2 * area[0] + 400 - 2 * x - w).abs() <= 2 && (2 * area[1] + 300 - 2 * y - h).abs() <= 2,
            "{area:?}"
        );
        assert_eq!(desk.focused(), Some(id));
        let row: Vec<_> = desk.shown().into_iter().filter(|(other, _)| *other != id).collect();
        assert_eq!(row, row_before);
        desk.close(id);
        assert_eq!(desk.focused(), Some(1), "and the focus goes back");
    }

    #[test]
    fn a_late_dialog_leaves_the_view_where_it_was() {
        let mut desk = desk(1);
        desk.open(told("mail"), 0).unwrap();
        let (row, before) = (desk.shown(), desk.before());
        let id = desk.open(told("clock"), 0).unwrap();
        assert_ne!(desk.shown()[..2], row, "a column makes the others move");
        assert!(desk.float_new(id, before, (400, 300)));
        assert_eq!(desk.shown()[..2], row);
    }

    #[test]
    fn a_late_dialog_takes_no_focus_from_what_a_person_chose() {
        let mut desk = desk(2);
        let before = desk.before();
        let id = desk.open(told("clock"), 0).unwrap();
        desk.focus(1);
        assert!(desk.float_new(id, before, (400, 300)));
        assert_eq!(desk.focused(), Some(1));
    }

    #[test]
    fn a_dialog_chooses_its_size() {
        let mut desk = desk(1);
        let id = desk.open_floating(told("app"), Some(1), (600, 400), 0).unwrap();
        let [x, y, w, h] = desk.place_of(id).unwrap().1;
        assert!(desk.fit(id, (300, 200)));
        assert!(!desk.fit(id, (300, 200)), "it has this size");
        assert_eq!(desk.place_of(id).unwrap().1, [x + 150, y + 100, w - 300, h - 200]);
        assert!(desk.fit(id, (9999, 0)));
        let (screen, [left, _, wide, high]) = desk.place_of(id).unwrap();
        let screen = screen.clone();
        assert_eq!((left, wide, high), (screen.free[0] + 13, screen.free[2] - 26, 1));
        assert!(desk.fit(id, (300, 9999)));
        let [_, top, _, high] = desk.place_of(id).unwrap().1;
        let room = (screen.free[1] + 13, screen.free[3] - 26);
        assert_eq!((top, high), room, "a gap to the bar and to the dock, as a column has");
        assert!(!desk.fit(id, (300, 9999)), "it has all the room there is");
        let whole = screen.free;
        desk.put(id, whole);
        assert!(!desk.fit(id, (whole[2], whole[3])), "a person made it that large");
        assert_eq!(desk.place_of(id).unwrap().1, whole);
        let before = desk.place_of(1).unwrap().1;
        assert!(!desk.fit(1, (300, 200)));
        assert!(!desk.fit(99, (300, 200)));
        assert_eq!(desk.place_of(1).unwrap().1, before, "a column keeps its width");
        desk.set_full(id, true);
        assert!(!desk.fit(id, (300, 200)), "it fills the screen");
    }
}
