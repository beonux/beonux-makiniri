// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A window that takes a whole screen, over the bars, as for a film.
//!
//! It is kept as one mark on the window; its place among the others stays.
//! It fills the screen while it is the one in use there, so another window
//! that gets the focus is seen at once, and going back fills the screen
//! again.

use crate::Desk;

impl Desk {
    /// A window wants the whole screen, or no longer.
    pub fn set_full(&mut self, id: u32, full: bool) {
        self.kept.entry(id).and_modify(|k| k.full = full);
    }

    /// The window with the focus takes the whole screen, or gives it back.
    pub fn toggle_full(&mut self) {
        if let Some(id) = self.focused() {
            self.kept.entry(id).and_modify(|k| k.full = !k.full);
        }
    }

    /// Whether this window fills its screen whenever it is used.
    pub(crate) fn is_full(&self, id: u32) -> bool {
        self.kept.get(&id).is_some_and(|k| k.full)
    }

    /// The window that fills screen `at` now.
    #[must_use]
    pub fn full_on(&self, at: usize) -> Option<u32> {
        let used = self.layout.focused_on(at)?.0;
        self.kept.get(&used).filter(|k| k.full).map(|_| used)
    }
}

#[cfg(test)]
mod tests {
    use crate::desk::tests::{desk, told};

    #[test]
    fn a_full_window_is_alone_on_its_screen() {
        let mut desk = desk(2);
        let before = desk.shown();
        desk.focus(1);
        desk.toggle_full();
        assert_eq!(
            (desk.full_on(0), desk.full_on(1), desk.full_on(2)),
            (Some(1), None, None)
        );
        assert_eq!(desk.shown_on(0), [(1, [0, 0, 1920, 1080])]);
        assert_eq!(desk.shown_on(1), [before[1]], "the other screen stays");
        assert_eq!(desk.shown().len(), 2);
        let (rings, _) = desk.rings(0);
        assert_eq!(
            rings.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            [2],
            "no ring around it"
        );
        desk.set_look(crate::Look {
            radius: 13,
            shadow: true,
        });
        let (rings, _) = desk.rings(0);
        assert_eq!(
            (rings[1].0, rings[1].1.len()),
            (0, 1),
            "one shadow, for the other window"
        );
        assert_eq!(desk.radius(), 13);
        desk.focus(2);
        assert_eq!(desk.full_on(0), Some(1), "it stays while the person works beside it");
        desk.focus(1);
        desk.toggle_full();
        assert_eq!(desk.shown(), before);
    }

    #[test]
    fn another_window_in_use_is_seen() {
        let mut desk = desk(1);
        desk.set_full(1, true);
        let id = desk.open(told("new"), 0).unwrap();
        assert_eq!((desk.full_on(0), desk.shown_on(0).len()), (None, 2));
        desk.focus(1);
        assert_eq!(desk.full_on(0), Some(1), "and going back fills it again");
        desk.set_full(1, false);
        desk.set_full(99, true);
        assert_eq!((desk.full_on(0), id), (None, 2));
        desk.close(1);
        desk.close(2);
        desk.toggle_full();
        assert_eq!(desk.full_on(0), None);
    }
}
