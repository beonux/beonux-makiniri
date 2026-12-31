// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The strip's geometry: each window's frame, row heights and column
//! widths.

use super::{Column, EPSILON, Extent, Rect, Strip, Width, WindowId, count};

impl Strip {
    /// Every window's frame on screen in the order to draw them in: the
    /// floating windows that are behind, the columns, each top to bottom,
    /// and the other floating ones, bottom to top.
    #[must_use]
    pub fn frames(&self) -> Vec<(WindowId, Rect)> {
        let mut frames = Vec::new();
        self.each_frame(|window, rect| frames.push((window, rect)));
        frames
    }

    /// Call `each` with the same frames as [`Strip::frames`], in the same
    /// order, without collecting them. Plain loops: a reply walks every
    /// window on every command, and nested iterator adaptors cost several
    /// times the arithmetic.
    pub fn each_frame(&self, mut each: impl FnMut(WindowId, Rect)) {
        self.each_in_order(false, |window, rect, _| each(window, rect));
    }

    /// Call `each` with each window [`Strip::each_frame`] gives, in the
    /// same order, and its frame; or `None` for a window whose column is
    /// more than a screen away on either side, which is parked (P0.6).
    /// Within a screen of either edge a window keeps its frame, so it
    /// glides in and out of view; farther, its frame would change with
    /// every step along the strip, and nobody would see it.
    pub fn each_placed(&self, mut each: impl FnMut(WindowId, Option<Rect>)) {
        self.each_in_order(true, |window, rect, away| each(window, (!away).then_some(rect)));
    }

    /// The frames, column by column, each with whether it is parked: with
    /// `park`, a column wholly more than a screen beyond either edge.
    pub(super) fn walk(&self, park: bool, mut each: impl FnMut(WindowId, Rect, bool)) {
        let (near, far) = (
            self.viewport.x - self.viewport.w,
            self.viewport.x + 2.0 * self.viewport.w,
        );
        let mut x = self.gap;
        for column in &self.columns {
            let w = self.column_width(column);
            let left = self.viewport.x + x - self.view_x;
            x += w + self.gap;
            let away = park && (left + w <= near || left >= far);
            // A tabbed column shows its active tab only; a loop, as
            // `active` is always a row.
            let rows = if column.tabbed {
                column.active..column.active + 1
            } else {
                0..column.windows.len()
            };
            let (top, full) = self.upright(column, left);
            let room = full - self.gap * count(column.windows.len() - 1);
            let total: f64 = column.weights.iter().sum();
            let mut y = top;
            for (window, weight) in column.windows[rows].iter().zip(&column.weights) {
                let h = if column.tabbed { full } else { room * weight / total };
                each(*window, Rect { x: left, y, w, h }, away);
                y += h + self.gap;
            }
        }
    }

    /// The top and the height of a column that stands at `left`.
    fn upright(&self, column: &Column, left: f64) -> (f64, f64) {
        if self.crosses() {
            let (y, h) = self.band(left, self.column_width(column));
            (y + self.gap, h - 2.0 * self.gap)
        } else if column.extent == Extent::Edges {
            // One to the edges takes the whole height too.
            (self.viewport.y, self.viewport.h)
        } else {
            (self.viewport.y + self.gap, self.row_height(1))
        }
    }

    /// How high column `at` is with its rows and the gaps between them.
    fn height_at(&self, at: usize) -> f64 {
        let Some((left, _)) = self.span(at).filter(|_| self.crosses()) else {
            return self.row_height(1);
        };
        self.upright(&self.columns[at], self.viewport.x + left + self.gap - self.view_x)
            .1
    }

    /// Each window's height in a column of `rows` equal windows.
    pub(super) fn row_height(&self, rows: usize) -> f64 {
        let rows = count(rows);
        (self.viewport.h - self.gap * (rows + 1.0)) / rows
    }

    /// Let `window`'s column fill the viewport, or have its own width. One
    /// that has it already, floats or is unknown changes nothing.
    pub fn set_full_width(&mut self, window: WindowId, full: bool) {
        let Some((at, _)) = self.locate(window) else { return };
        let extent = &mut self.columns[at].extent;
        if (*extent == Extent::Own) == full {
            *extent = if full { Extent::Full } else { Extent::Own };
            self.reveal_focus();
        }
    }

    /// Whether `window`'s column fills the viewport.
    #[must_use]
    pub fn is_full_width(&self, window: WindowId) -> bool {
        let column = self.locate(window).map(|(at, _)| &self.columns[at]);
        column.is_some_and(|c| c.extent != Extent::Own)
    }

    /// Give `window` this height in its stack, clamped so every row stays
    /// at least a point tall; the other rows share what is left, keeping
    /// their sizes in proportion above that point. A window alone in its
    /// column, or unknown, changes nothing.
    pub fn set_height(&mut self, window: WindowId, points: f64) {
        let Some((at, row)) = self.locate(window) else { return };
        let rows = self.columns[at].windows.len();
        if rows < 2 {
            return;
        }
        let room = self.height_at(at) - self.gap * count(rows - 1);
        let column = &mut self.columns[at];
        let total: f64 = column.weights.iter().sum();
        let heights: Vec<f64> = column.weights.iter().map(|w| room * w / total).collect();
        let others = count(rows - 1);
        let height = points.clamp(1.0, room - others);
        // What the others have above a point each, before and after.
        let spare: f64 = heights
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != row)
            .map(|(_, h)| h - 1.0)
            .sum();
        let left = room - height - others;
        for (i, weight) in column.weights.iter_mut().enumerate() {
            *weight = if i == row {
                height
            } else if spare > EPSILON {
                1.0 + (heights[i] - 1.0) * left / spare
            } else {
                1.0 + left / others
            };
        }
    }

    pub(super) fn column_width(&self, column: &Column) -> f64 {
        let base = self.base();
        let room = base - 2.0 * self.gap;
        match (column.extent, column.width) {
            (Extent::Edges, _) => base,
            (Extent::Full, _) => room.max(1.0),
            (Extent::Own, Width::Proportion(p)) => ((base - self.gap) * p - self.gap).max(1.0),
            (Extent::Own, Width::Fixed(points)) => points.clamp(1.0, room.max(1.0)),
        }
    }
}
