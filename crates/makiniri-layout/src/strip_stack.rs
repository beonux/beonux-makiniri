// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What lies over what. Floating windows are over the columns, but the
//! window in use is not hidden: when a column gets the focus, the floating
//! windows that cover it go behind the columns, and each stays there until
//! it is used again. A dialog is never behind the window it belongs to.

use super::{Rect, Strip, WindowId};

/// Whether two frames share more than an edge.
fn meet(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

impl Strip {
    /// After a change of the focus or of a place: what has the focus is not
    /// covered.
    pub(super) fn uncover(&mut self) {
        if self.loose.is_empty() {
            return;
        }
        // The floating window in use closed, and those left are behind.
        self.on_loose &= self.loose.last().is_some_and(|l| !l.behind);
        if self.columns.is_empty() {
            for l in &mut self.loose {
                l.behind = false;
            }
        } else if !self.on_loose {
            self.send_behind();
        }
    }

    /// Send every floating window that covers the column window in use
    /// behind the columns, with all that belongs to it; its own dialogs come
    /// before them.
    fn send_behind(&mut self) {
        let covering = self.covering();
        let used = self.focused_tile();
        for at in 0..self.loose.len() {
            let owner = self.owner(self.loose[at].window());
            let behind = self.loose[at].behind || covering.contains(&owner);
            self.loose[at].behind = behind && Some(owner) != used;
        }
        // Those behind come first, and keep their order.
        self.loose.sort_by_key(|l| !l.behind);
    }

    /// The windows whose floating ones, or they themselves, lie over the
    /// column window in use and do not belong to it.
    pub(super) fn covering(&self) -> Vec<WindowId> {
        let (used, mut place) = (self.focused_tile(), None);
        self.walk(false, |window, rect, _| {
            if Some(window) == used {
                place = Some(rect);
            }
        });
        let covers = |rect| place.is_some_and(|p| meet(p, rect));
        let over = self.loose.iter().filter(|l| !l.behind && covers(l.frame()));
        over.map(|l| self.owner(l.window()))
            .filter(|owner| Some(*owner) != used)
            .collect()
    }

    /// Whether a dialog of this column window is behind; the window is then
    /// behind it.
    fn has_behind(&self, window: WindowId) -> bool {
        self.loose.iter().any(|l| l.behind && self.owner(l.window()) == window)
    }

    /// Call `each` with every window, the front last, its frame, and whether
    /// it is parked (see [`Strip::each_placed`]).
    pub(super) fn each_in_order(&self, park: bool, mut each: impl FnMut(WindowId, Rect, bool)) {
        let behind = self.loose.partition_point(|l| l.behind);
        if behind > 0 {
            self.walk_matching(park, true, &mut each);
            each_loose_slice(&self.loose[..behind], &mut each);
        }
        self.walk_matching(park, false, &mut each);
        each_loose_slice(&self.loose[behind..], &mut each);
    }

    fn walk_matching(&self, park: bool, want_behind: bool, each: &mut impl FnMut(WindowId, Rect, bool)) {
        self.walk(park, |window, rect, away| {
            if self.has_behind(window) == want_behind {
                each(window, rect, away);
            }
        });
    }
}

fn each_loose_slice(loose: &[super::Loose], each: &mut impl FnMut(WindowId, Rect, bool)) {
    for l in loose {
        each(l.window(), l.frame(), false);
    }
}

impl Strip {
    /// What has the focus is seen, and those behind come first.
    pub(super) fn check_stack(&self) -> Result<(), String> {
        if !self.loose.is_sorted_by_key(|l| !l.behind) {
            return Err("a floating window that is behind lies over one that is not".into());
        }
        if self.on_loose() && self.loose.last().is_some_and(|l| l.behind) {
            return Err("the floating window in use is behind".into());
        }
        match self.covering().first().filter(|_| !self.on_loose()) {
            Some(window) => Err(format!("window {} covers the one in use", window.0)),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
#[path = "strip_stack_tests.rs"]
mod tests;
