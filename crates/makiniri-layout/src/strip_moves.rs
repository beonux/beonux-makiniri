// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a layout of several strips needs from one: whether a window is
//! in it, whether the focus is at an end, and moving a whole column (its
//! windows, width and row heights) from one strip to another.

use super::{Column, Rect, Strip, WindowId, count};

impl Strip {
    /// The gap around columns.
    #[must_use]
    pub fn gap(&self) -> f64 {
        self.gap
    }

    /// Whether `window` is in this strip.
    #[must_use]
    pub fn contains(&self, window: WindowId) -> bool {
        self.locate(window).is_some() || self.floats(window)
    }

    /// Every window, column by column, top to bottom, then the floating
    /// ones, bottom to top.
    pub fn ids(&self) -> impl Iterator<Item = WindowId> + '_ {
        let tiled = self.columns.iter().flat_map(|c| c.windows.iter().copied());
        tiled.chain(self.loose_ids())
    }

    /// Whether the focus is on the first column (`left`) or the last; an
    /// empty strip is at both ends.
    #[must_use]
    pub fn at_end(&self, left: bool) -> bool {
        if left {
            self.focus == 0
        } else {
            self.focus + 1 >= self.columns.len()
        }
    }

    /// Swap the focused column with its left neighbour; focus follows it.
    pub fn move_left(&mut self) {
        if self.focus > 0 && !self.on_loose() {
            self.columns.swap(self.focus, self.focus - 1);
            self.focus -= 1;
        }
        self.reveal_focus();
    }

    /// Swap the focused column with its right neighbour; focus follows it.
    pub fn move_right(&mut self) {
        if self.focus + 1 < self.columns.len() && !self.on_loose() {
            self.columns.swap(self.focus, self.focus + 1);
            self.focus += 1;
        }
        self.reveal_focus();
    }

    /// Whether this strip can hold `other`'s focused column with every row
    /// at least a point tall; true when `other` has no column,
    /// or a floating window has the focus and moves instead.
    pub(crate) fn holds_focused(&self, other: &Strip) -> bool {
        other
            .columns
            .get(other.focus)
            .filter(|_| !other.on_loose())
            .is_none_or(|c| self.row_height(c.windows.len()) >= 1.0)
    }

    /// Take the focused column out; the focus moves to the column that
    /// takes its place, or the one left of it at the end.
    pub(super) fn take_focused(&mut self) -> Option<Column> {
        let column = (!self.columns.is_empty()).then(|| self.columns.remove(self.focus));
        self.focus = self.focus.min(self.columns.len().saturating_sub(1));
        self.reveal_focus();
        column
    }

    /// Fill `viewport`, with `gap` around columns, as on a display that
    /// changed size or took this workspace in; the focused column stays
    /// in view.
    pub(crate) fn reframe(&mut self, viewport: Rect, gap: f64) {
        self.panes.clear();
        self.gap = gap;
        self.reframe_pin(viewport);
    }

    pub(super) fn reframe_columns(&mut self, viewport: Rect) {
        let focused = self.focused_tile();
        let old = std::mem::replace(&mut self.viewport, viewport);
        self.reframe_loose(old);
        self.fit_rows();
        if let Some((at, row)) = focused.and_then(|w| self.locate(w)) {
            self.focus = at;
            self.columns[at].active = row;
        }
        self.reveal_focus();
    }

    /// A display can be too short for a stack it already holds, and cannot
    /// refuse it as a move would: a stack's lowest rows that cannot each
    /// be a point tall leave it, each a column of its own right of it,
    /// and the rows left share the height equally, as do the rows of a
    /// stack that fits only if none is shorter than a point. Tabbed
    /// columns too: their rows show again when the tabs are let out, and
    /// a row height can be set on them. The focus is found again by its
    /// window afterwards (`reframe`).
    fn fit_rows(&mut self) {
        let mut at = 0;
        while at < self.columns.len() {
            let rows = self.columns[at].windows.len();
            let fit = (1..=rows).rev().find(|n| self.row_height(*n) >= 1.0).unwrap_or(1);
            let room = self.row_height(1) - self.gap * count(rows - 1);
            let column = &mut self.columns[at];
            if fit == rows {
                let total: f64 = column.weights.iter().sum();
                if column.weights.iter().any(|w| room * w / total < 1.0) {
                    column.weights = vec![1.0; rows];
                }
                at += 1;
                continue;
            }
            let out = column.windows.split_off(fit);
            column.weights = vec![1.0; fit];
            column.active = column.active.min(fit - 1);
            let width = column.width;
            for (n, window) in out.into_iter().enumerate() {
                self.columns.insert(at + 1 + n, Column::single(window, width));
            }
            at += 1 + rows - fit;
        }
    }

    /// The key of the display this workspace belongs on, while it is on
    /// another.
    pub(crate) fn home(&self) -> Option<u64> {
        self.home
    }

    pub(crate) fn set_home(&mut self, home: Option<u64>) {
        self.home = home;
    }

    /// Put a column in right of the focus, as `open` does, and focus it.
    pub(crate) fn put(&mut self, column: Column) {
        let at = if self.columns.is_empty() { 0 } else { self.focus + 1 };
        self.columns.insert(at, column);
        self.focus = at;
        self.reveal_focus();
    }

    /// The column and row holding `window`.
    pub(super) fn locate(&self, window: WindowId) -> Option<(usize, usize)> {
        self.columns
            .iter()
            .enumerate()
            .find_map(|(at, c)| c.windows.iter().position(|w| *w == window).map(|row| (at, row)))
    }
}
