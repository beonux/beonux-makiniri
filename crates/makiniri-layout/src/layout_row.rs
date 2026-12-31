// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! One row of windows through displays that stand side by side, and what it
//! means to go from one display to the next.
//!
//! **Data.** With `row`, the first display has every window, and its
//! workspaces run through the areas of all displays. Each other display
//! keeps one empty workspace, so that a display's index means the same as
//! ever; what is told of a window names the display it stands on.

use super::{Display, Layout, displays::check};
use crate::{Rect, Strip, WindowId, strip::hull};

impl Layout {
    /// Whether one row runs through all displays when they stand side by
    /// side: `on` or `off`.
    ///
    /// # Errors
    ///
    /// Any other word.
    pub fn row_across_screens(&mut self, word: &str) -> Result<(), String> {
        self.options.across = match word {
            "on" => true,
            "off" => false,
            _ => return Err("row-across-screens takes on or off".into()),
        };
        Ok(())
    }

    /// Whether one row runs through the displays now.
    #[must_use]
    pub fn in_row(&self) -> bool {
        self.row && self.displays.len() > 1
    }

    /// Take `displays`, as [`Layout::rearrange`] does, with one row of
    /// windows through all of them. Every window stays in its place in the
    /// row, whichever display comes or goes.
    ///
    /// # Errors
    ///
    /// As [`Layout::rearrange`], or displays that have no height in common;
    /// the layout is then unchanged.
    pub fn rearrange_as_row(&mut self, displays: Vec<(u64, Strip)>) -> Result<(), String> {
        check(&displays)?;
        let gap = displays[0].1.gap();
        let panes: Vec<Rect> = displays.iter().map(|(_, s)| s.viewport()).collect();
        Strip::checked(hull(&panes), gap)?;
        let focused = self.focused();
        let old: Vec<u64> = self.displays.iter().map(|d| d.key).collect();
        // The first one takes all windows. There always is one.
        let mut whole = self.displays.remove(0);
        for other in std::mem::take(&mut self.displays) {
            whole.join(other);
        }
        whole.key = displays[0].0;
        for workspace in &mut whole.workspaces {
            workspace.set_home(None);
            workspace.run_across(&panes, gap);
        }
        self.displays.push(whole);
        let rest = displays.into_iter().skip(1);
        self.displays.extend(rest.map(|(key, strip)| Display::new(strip, key)));
        self.remap_aside(&old);
        self.focus = 0;
        self.row = true;
        self.tidy();
        if let Some(window) = focused {
            self.focus(window);
        }
        Ok(())
    }

    /// End the row: each display takes the windows that stand on it.
    pub(super) fn leave_row(&mut self) {
        let used = self.display_in_use();
        if !std::mem::take(&mut self.row) {
            return;
        }
        for at in (1..self.displays.len()).rev() {
            let shown = self.displays[0].active;
            for place in 0..self.displays[0].workspaces.len() {
                let part = self.displays[0].workspaces[place].part(at);
                let display = &mut self.displays[at];
                if place == shown {
                    display.shown_mut().join(part);
                } else if !part.is_empty() {
                    display.workspaces.push(part);
                }
            }
        }
        self.focus = used;
        self.tidy();
    }

    /// The display whose workspaces take a window meant for `display`.
    pub(super) fn row_or(&self, display: usize) -> Result<usize, String> {
        let known = (display < self.displays.len()).then_some(display);
        let known = known.ok_or("no such display")?;
        Ok(if self.row { 0 } else { known })
    }

    /// The display that a window of `strip`, on display `at`, stands on.
    pub(super) fn screen(&self, at: usize, strip: &Strip, frame: Rect) -> usize {
        if self.in_row() { strip.screen_of(frame) } else { at }
    }

    /// The window that has the focus on display `at`, or would have it if
    /// the focus went there. In one row only the display in use has one.
    #[must_use]
    pub fn focused_on(&self, at: usize) -> Option<WindowId> {
        if self.in_row() {
            return self.focused().filter(|_| at == self.display_in_use());
        }
        self.displays.get(at)?.shown().focused()
    }

    /// Which display has the focus, also when nothing is open there.
    #[must_use]
    pub fn display_in_use(&self) -> usize {
        if self.in_row() {
            self.current().screen_in_use()
        } else {
            self.focus
        }
    }

    /// Focus the display at this index, or in one row the window there that
    /// is nearest.
    pub(super) fn focus_at(&mut self, at: usize) {
        if !self.in_row() {
            self.focus = at;
        } else if at != self.display_in_use() {
            self.current_mut().focus_screen(at);
        }
    }

    /// Focus the display left or right of this one.
    pub fn focus_display(&mut self, left: bool) {
        if let Some(to) = self.beside(left) {
            self.focus_at(to);
        }
    }

    /// Move the focused column to the display beside, and follow; a stack
    /// too tall for that display, every row at least a point, stays. In one
    /// row the row moves until the column stands there.
    pub fn move_to_display(&mut self, left: bool) {
        let Some(to) = self.beside(left) else { return };
        if self.in_row() {
            return self.current_mut().bring_to_screen(to);
        }
        if !self.displays[to].shown().holds_focused(self.current()) {
            return;
        }
        if !self.current().is_empty() {
            let (area, group) = (self.current().viewport(), self.current_mut().take_focus());
            self.displays[to].shown_mut().put_group(group, area);
            self.focus = to;
        }
        self.tidy();
    }

    /// Call `each` with each window shown, its display's index, and its
    /// frame, or `None` where it is parked (see [`Strip::each_placed`]).
    pub fn each_placed(&self, mut each: impl FnMut(usize, WindowId, Option<Rect>)) {
        for (at, display) in self.displays.iter().enumerate() {
            let strip = display.shown();
            strip.each_placed(|window, rect| each(rect.map_or(at, |r| self.screen(at, strip, r)), window, rect));
        }
    }

    /// The display left or right of the one in use.
    fn beside(&self, left: bool) -> Option<usize> {
        let at = self.display_in_use();
        if left {
            at.checked_sub(1)
        } else {
            Some(at + 1).filter(|n| *n < self.displays.len())
        }
    }

    /// The display past the end of the columns; in one row there is none.
    pub(super) fn past_the_end(&self, left: bool) -> Option<usize> {
        self.beside(left).filter(|_| !self.in_row())
    }
}

impl Display {
    /// Take in the workspaces of `other`: what it shows beside what is shown
    /// here, and the others below.
    fn join(&mut self, other: Self) {
        for (place, strip) in other.workspaces.into_iter().enumerate() {
            if place == other.active {
                self.shown_mut().join(strip);
            } else if !strip.is_empty() {
                self.workspaces.push(strip);
            }
        }
    }
}

#[cfg(test)]
#[path = "layout_row_tests.rs"]
mod tests;
