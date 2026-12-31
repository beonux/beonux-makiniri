// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! One row of windows through screens that stand side by side.
//!
//! The layout holds the row. Here is what a screen makes of it: a window
//! that the edge between two screens cuts is on both, and belongs to the one
//! with its larger part. While the row moves, each screen draws what is over
//! it at that moment.

use crate::{Desk, Screen, overview::touch, shadow};

/// Whether these screens, left to right, stand side by side: each begins
/// where the one before ends, and next to at least half of the lower one.
pub(crate) fn side_by_side(screens: &[Screen]) -> bool {
    screens.windows(2).all(|pair| {
        let ([x, y, w, h], [next, top, _, high]) = (pair[0].area, pair[1].area);
        let common = (y + h).min(top + high) - y.max(top);
        next == x + w && 2 * common >= h.min(high)
    })
}

impl Desk {
    /// The screen with the larger part of `area`, or the nearest one.
    pub(crate) fn stands_on(&self, [x, _, w, _]: [i32; 4]) -> usize {
        let part = |s: &Screen| (x + w).min(s.area[0] + s.area[2]) - x.max(s.area[0]);
        let mut best = (i32::MIN, 0);
        for (at, screen) in self.screens().iter().enumerate() {
            best = if part(screen) > best.0 {
                (part(screen), at)
            } else {
                best
            };
        }
        best.1
    }

    /// Whether window `id` at `area`, of the display `home`, is on screen
    /// `at`. In one row it is where it can be seen, unless it fills another
    /// screen.
    pub(crate) fn is_on(&self, at: usize, home: usize, id: u32, area: [i32; 4]) -> bool {
        if !self.layout.in_row() {
            return home == at && at < self.screens().len();
        }
        let seen = |s: &Screen| self.stands_on(area) == at || touch(area, s.area);
        self.screens().get(at).is_some_and(seen) && self.full_beside(home) != Some(id)
    }

    /// The window of the row that fills screen `at` although another screen
    /// is the one in use.
    pub(crate) fn full_beside(&self, at: usize) -> Option<u32> {
        if !self.layout.in_row() || at == self.screen_in_use() {
            return None;
        }
        let mut found = None;
        self.layout.each_placed(|screen, window, _| {
            if screen == at && self.is_full(window.0) {
                found = Some(window.0);
            }
        });
        found
    }

    /// The screen that the shell hears for the workspaces of display `at`.
    /// Those of one row are on the screen in use, where the launcher opens
    /// too; that screen's own empty one takes the place of the row.
    pub(crate) fn shown_as(&self, at: usize) -> usize {
        let used = self.screen_in_use();
        match at {
            _ if !self.layout.in_row() => at,
            0 => used,
            at if at == used => 0,
            at => at,
        }
    }

    /// The screens that the row of screen `at` is on: one row goes on at the
    /// next screen.
    pub(crate) fn along(&self, at: usize) -> std::ops::Range<usize> {
        if self.layout.in_row() {
            0..self.screens().len()
        } else {
            at..at + 1
        }
    }

    /// The key of the display whose workspaces screen `at` shows.
    pub(crate) fn home_key(&self, at: usize) -> Option<u64> {
        let at = if self.layout.in_row() { 0 } else { at };
        self.layout.keys().nth(at)
    }

    /// The windows of the row that are over screen `at` now, the front last.
    pub(crate) fn row_on(&self, at: usize) -> Vec<(u32, [i32; 4])> {
        let mut all = self.gliding_on(at);
        for each in self.others_over(at) {
            if !all.iter().any(|(known, _)| *known == each.0) {
                all.push(each);
            }
        }
        // Those that float stay in front of the row that moves under them.
        all.sort_by_key(|(id, _)| self.floats(*id));
        all
    }

    /// The windows of other screens that are over this one now. None is over
    /// a window that fills its screen, and such a one is over no other.
    fn others_over(&self, at: usize) -> Vec<(u32, [i32; 4])> {
        let open = |at: &usize| self.full_on(*at).is_none();
        let here = self.screens().get(at).filter(|_| open(&at));
        let others = (0..self.screens().len()).filter(|other| *other != at && open(other));
        let all = others.flat_map(|other| self.gliding_on(other));
        all.filter(|(_, area)| here.is_some_and(|s| touch(*area, s.area)))
            .collect()
    }

    /// The windows whose shadow falls on screen `at`. In one row a shadow goes
    /// on at the next screen, as its window does. Where each screen has a row
    /// of its own, a window that waits beyond the edge casts none on the
    /// neighbour.
    #[must_use]
    pub fn shades_on(&self, at: usize) -> Vec<u32> {
        let all = if self.layout.in_row() {
            self.all_gliding()
        } else {
            self.seen_on(at)
        };
        let here = self.screens().get(at);
        let falls = |area| here.is_some_and(|s| touch(shadow(area, 0).area, s.area));
        all.into_iter()
            .filter(|(_, area)| falls(*area))
            .map(|(id, _)| id)
            .collect()
    }

    /// Every window that is drawn, once, also when it is on two screens.
    pub(crate) fn all_gliding(&self) -> Vec<(u32, [i32; 4])> {
        let mut all: Vec<(u32, [i32; 4])> = Vec::new();
        for (id, area) in (0..self.screens().len()).flat_map(|at| self.gliding_on(at)) {
            if !all.iter().any(|(known, _)| *known == id) {
                all.push((id, area));
            }
        }
        all
    }
}

#[cfg(test)]
#[path = "across_tests.rs"]
mod tests;
