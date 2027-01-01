// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A strip that runs through screens that stand side by side.
//!
//! **Data.** The strip keeps the free area of each screen, left to right.
//! Its own area reaches from the first to the last, and is as high as what
//! they have in common. A strip on one screen keeps none, and no rule here
//! concerns it.
//!
//! **Invariants.** A window that scrolls may be cut by the edge between two
//! screens and goes on at the other. The one with the focus never is, when a
//! screen has room for it: the row moves the least distance that puts it on
//! the screen with its larger part, or, when both have about the same, on the
//! one in the direction the focus went. A window is as high as the screens it
//! is on allow. Widths are shares of the narrowest screen, so that no window
//! changes its width on the way.

use super::{EPSILON, Rect, Strip, WindowId};

/// The left one of two screens with the same part of a window.
const LARGER: (bool, f64) = (false, EPSILON);

/// The width that `[left, left + wide]` and a screen have in common.
fn common(left: f64, wide: f64, pane: &Rect) -> f64 {
    (left + wide).min(pane.x + pane.w) - left.max(pane.x)
}

/// The area from the first screen to the last, as high as all of them allow.
pub(crate) fn hull(panes: &[Rect]) -> Rect {
    let least = |of: fn(&Rect) -> f64| panes.iter().map(of).fold(f64::INFINITY, f64::min);
    let most = |of: fn(&Rect) -> f64| panes.iter().map(of).fold(f64::NEG_INFINITY, f64::max);
    let (x, y) = (least(|p| p.x), most(|p| p.y));
    Rect {
        x,
        y,
        w: most(|p| p.x + p.w) - x,
        h: least(|p| p.y + p.h) - y,
    }
}

impl Strip {
    /// Run through these screens, each with its free area.
    pub(crate) fn run_across(&mut self, panes: &[Rect], gap: f64) {
        self.gap = gap;
        self.panes = if panes.len() > 1 { panes.to_vec() } else { Vec::new() };
        self.reframe_pin(hull(panes));
    }

    /// The screens, each without what a pinned window takes.
    fn seats(&self) -> impl Iterator<Item = (usize, Rect)> + '_ {
        let area = self.viewport;
        self.panes.iter().enumerate().filter_map(move |(at, p)| {
            let x = p.x.max(area.x);
            let w = (p.x + p.w).min(area.x + area.w) - x;
            (w > 0.0).then_some((at, Rect { x, w, ..*p }))
        })
    }

    /// Whether there is more than one screen.
    pub(super) fn crosses(&self) -> bool {
        !self.panes.is_empty()
    }

    /// The width that a column's width is a share of.
    pub(super) fn base(&self) -> f64 {
        self.panes.iter().map(|p| p.w).fold(self.viewport.w, f64::min)
    }

    /// The screen with the larger part of what is `wide` from `left` on; of
    /// two that differ by no more than `near`, the right one if `right`. What
    /// is on no screen belongs to the one it is nearest to.
    fn seat(&self, left: f64, wide: f64, (right, near): (bool, f64)) -> (usize, Rect) {
        let fits = self.seats().any(|(_, p)| wide <= p.w + EPSILON);
        let mut best = (f64::NEG_INFINITY, (0, self.viewport));
        for (at, pane) in self.seats().filter(|(_, p)| !fits || wide <= p.w + EPSILON) {
            let part = common(left, wide, &pane);
            let more = if right { -near } else { near };
            if part > best.0 + more {
                best = (part, (at, pane));
            }
        }
        best.1
    }

    /// The screen that a window at `frame` belongs to, from 0.
    #[must_use]
    pub fn screen_of(&self, frame: Rect) -> usize {
        self.seat(frame.x, frame.w, LARGER).0
    }

    /// Where a window with the focus stands, or where the first one opens.
    fn spot_in_use(&self) -> Rect {
        let focused = self.focused();
        let mut spot = Rect {
            x: self.viewport.x - self.view_x,
            w: 1.0,
            ..self.viewport
        };
        self.each_frame(|window, frame| {
            if Some(window) == focused {
                spot = frame;
            }
        });
        spot
    }

    /// The screen in use, from 0.
    pub(crate) fn screen_in_use(&self) -> usize {
        self.screen_of(self.spot_in_use())
    }

    /// The free area of the screen in use.
    pub(super) fn room(&self) -> Rect {
        let spot = self.spot_in_use();
        self.seat(spot.x, spot.w, LARGER).1
    }

    /// Where the screen in use begins in the strip's area, and its width.
    pub(super) fn lens(&self) -> (f64, f64) {
        let room = self.room();
        (room.x - self.viewport.x, room.w)
    }

    /// The top and the height that a window has which is `wide` from `left`
    /// on: what the screens it is on have in common.
    pub(super) fn band(&self, left: f64, wide: f64) -> (f64, f64) {
        let on = self.seats().filter(|(_, p)| common(left, wide, p) > EPSILON);
        let on: Vec<Rect> = on.map(|(_, p)| p).collect();
        let area = if on.is_empty() {
            self.seat(left, wide, LARGER).1
        } else {
            hull(&on)
        };
        (area.y, area.h)
    }

    /// Put the focused column, from `left` to `right` on the strip with its
    /// gaps, whole on one screen; `centred` puts it in the middle there.
    pub(super) fn place_across(&mut self, (left, right): (f64, f64), previous: usize, centred: bool) {
        let side = (self.focus >= previous, 2.0 * self.gap + EPSILON);
        let (start, end) = self.stretch(left, right);
        let (at, pane) = self.seat(start, end - start, side);
        let from = pane.x - self.viewport.x;
        if centred || right - left > pane.w {
            self.view_x = (left + right - pane.w) / 2.0 - from;
        } else if let Some(at_left) = self.crossed((start, end), at, pane) {
            self.view_x = if at_left { left } else { right - pane.w } - from;
        }
    }

    /// Where a column stands on the desktop that is on the strip from `left`
    /// to `right` with its gaps.
    fn stretch(&self, left: f64, right: f64) -> (f64, f64) {
        let start = self.viewport.x - self.view_x;
        (start + left + self.gap, start + right - self.gap)
    }

    /// The edge of screen `at` that a column from `start` to `end` is over,
    /// or too near to: the left one, or not.
    fn crossed(&self, (start, end): (f64, f64), at: usize, pane: Rect) -> Option<bool> {
        let (before, after) = self.clear(at);
        let early = start < pane.x + before - EPSILON;
        let late = end > pane.x + pane.w - after + EPSILON;
        (early || late).then_some(early)
    }

    /// The space that stays free at the left and right of a screen. Between
    /// two screens there is no edge to keep clear of.
    fn clear(&self, at: usize) -> (f64, f64) {
        let gap = |ends| if ends { self.gap } else { 0.0 };
        (gap(at == 0), gap(at + 1 == self.panes.len()))
    }

    /// The way back along the row: no empty space stays before the first
    /// column, when the focused one is whole on its screen without it too.
    pub(super) fn close_up(&mut self) {
        let Some((left, right)) = self.span(self.focus).filter(|_| self.crosses() && self.view_x < 0.0) else {
            return;
        };
        let pane = self.room();
        let from = pane.x - self.viewport.x;
        if left >= from && right <= from + pane.w {
            self.view_x = 0.0;
        }
    }

    /// The focused column stands on one screen, when it has room there.
    pub(super) fn check_across(&self, frame: Rect) -> Result<(), String> {
        let (_, pane) = self.seat(frame.x, frame.w, LARGER);
        let whole = frame.x >= pane.x - EPSILON && frame.x + frame.w <= pane.x + pane.w + EPSILON;
        if whole || frame.w + 2.0 * self.gap > pane.w {
            return Ok(());
        }
        Err(format!("focused frame {frame:?} is cut by the edge of a screen"))
    }

    /// Focus the nearest column on the screen beside the one in use. With no
    /// window at all, the next one opens there.
    pub(crate) fn focus_screen(&mut self, to: usize) {
        if self.is_empty() {
            self.view_x = self.panes.get(to).map_or(0.0, |p| self.viewport.x - p.x);
            return;
        }
        let left = to < self.screen_in_use();
        let mut there = Vec::new();
        self.each_frame(|window, frame| {
            let seen = self
                .panes
                .get(to)
                .is_some_and(|p| common(frame.x, frame.w, p) > EPSILON);
            if seen && self.locate(window).is_some() {
                there.push(window);
            }
        });
        let near = if left { there.last() } else { there.first() };
        let Some(window) = near.copied() else { return };
        self.focus(window);
        // It may have been cut, with its larger part on the other one.
        if self.screen_in_use() != to {
            self.bring_to_screen(to);
        }
    }

    /// Bring what has the focus to screen `to`: the row moves until its
    /// column stands there, and a floating window goes alone.
    pub(crate) fn bring_to_screen(&mut self, to: usize) {
        let (from, Some(pane)) = (self.room(), self.panes.get(to).copied()) else {
            return;
        };
        let spot = self.spot_in_use();
        if let Some(window) = self.focused_loose() {
            return self.move_to(window, pane.x + spot.x - from.x, spot.y);
        }
        if let Some((left, _)) = self.span(self.focus) {
            self.view_x = left - (pane.x - self.viewport.x);
            self.reveal_focus();
        }
    }

    /// Take the columns of `other` in, right of the others, and its floating
    /// windows where they are.
    pub(crate) fn join(&mut self, mut other: Self) {
        other.unpin();
        self.columns.append(&mut other.columns);
        self.loose.append(&mut other.loose);
    }

    /// Take out what stands on screen `at`, with all that belongs to it.
    pub(crate) fn part(&mut self, at: usize) -> Self {
        self.unpin();
        let mut out = self.empty_like();
        let mut homes = Vec::new();
        self.each_everything(|window, frame| homes.push((window, self.screen_of(frame))));
        let goes = |window: WindowId| homes.iter().any(|(w, home)| *w == window && *home == at);
        let owners: Vec<bool> = self.loose.iter().map(|l| goes(self.owner(l.window()))).collect();
        let (leaves, stays) = std::mem::take(&mut self.columns)
            .into_iter()
            .partition(|c| goes(c.windows()[0]));
        (out.columns, self.columns) = (leaves, stays);
        let mut owners = owners.into_iter();
        (out.loose, self.loose) = std::mem::take(&mut self.loose)
            .into_iter()
            .partition(|_| owners.next().unwrap_or(false));
        self.focus = 0;
        self.reveal_focus();
        out
    }

    /// Every window with its frame, also those behind a tab.
    fn each_everything(&self, mut each: impl FnMut(WindowId, Rect)) {
        self.each_loose(&mut each);
        let mut left = self.viewport.x + self.gap - self.view_x;
        for column in &self.columns {
            let w = self.column_width(column);
            let frame = Rect {
                x: left,
                w,
                ..self.viewport
            };
            column.windows().iter().for_each(|window| each(*window, frame));
            left += w + self.gap;
        }
    }
}

#[cfg(test)]
#[path = "strip_panes_tests.rs"]
mod tests;
