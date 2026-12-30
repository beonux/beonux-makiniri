// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The list of open windows, for a dock: also those that were put away,
//! which come back from there.

use crate::Desk;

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

impl Desk {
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
    /// where it was. It is no larger than the screen. One that has less room
    /// for now, as the keyboard is there, chose nothing. Whether that changed
    /// anything; a window that fills its screen or stands in a column stays.
    pub fn fit(&mut self, id: u32, size: (i32, i32)) -> bool {
        let is_free = self.floats(id) && !self.is_full(id) && !self.squeezed.contains_key(&id);
        let place = self.place_of(id).filter(|_| is_free);
        let Some(([_, _, wide, high], [x, y, w, h])) = place.map(|(screen, area)| (screen.free, area)) else {
            return false;
        };
        let (new_w, new_h) = (size.0.clamp(1, wide), size.1.clamp(1, high));
        if (new_w, new_h) == (w, h) {
            return false;
        }
        let corner = (x + (w - new_w) / 2, y + (h - new_h) / 2);
        self.put(id, [corner.0, corner.1, new_w, new_h]);
        true
    }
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
    fn a_dialog_chooses_its_size() {
        let mut desk = desk(1);
        let id = desk.open_floating(told("app"), Some(1), (600, 400), 0).unwrap();
        let [x, y, w, h] = desk.place_of(id).unwrap().1;
        assert!(desk.fit(id, (300, 200)));
        assert!(!desk.fit(id, (300, 200)), "it has this size");
        assert_eq!(desk.place_of(id).unwrap().1, [x + 150, y + 100, w - 300, h - 200]);
        assert!(desk.fit(id, (9999, 0)));
        let (screen, [left, _, wide, high]) = desk.place_of(id).unwrap();
        assert_eq!((left, wide, high), (screen.free[0], screen.free[2], 1));
        let before = desk.place_of(1).unwrap().1;
        assert!(!desk.fit(1, (300, 200)));
        assert!(!desk.fit(99, (300, 200)));
        assert_eq!(desk.place_of(1).unwrap().1, before, "a column keeps its width");
        desk.set_full(id, true);
        assert!(!desk.fit(id, (300, 200)), "it fills the screen");
    }
}
