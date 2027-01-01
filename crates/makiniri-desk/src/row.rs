// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The windows of one workspace in a row, for the overview: when one of them
//! covers another, or is not on the screen, they stand beside each other, so
//! that a person sees each of them. Leaving the overview changes no place.

use crate::{Desk, Screen, desk::whole, overview::SIZE};
use makiniri_layout::{Rect, WindowId};
use std::collections::BTreeMap;

/// The space between two, as a share of the screen's height: the golden
/// ratio, six times.
const SPACE: f64 = 0.055_728;

/// A window and its place on the desk.
pub(crate) type Placed = (WindowId, Rect);

/// The columns from left to right, each from top to bottom, then the floating
/// windows as they were opened. Neither the focus nor what lies over what
/// changes that, so the keys go through them in one order.
fn in_order(windows: &mut [Placed], floats: impl Fn(WindowId) -> bool) {
    windows.sort_by(|(a, r), (b, s)| {
        let kind = floats(*a).cmp(&floats(*b));
        let place = r.x.total_cmp(&s.x).then(r.y.total_cmp(&s.y));
        let place = if floats(*a) { a.0.cmp(&b.0) } else { place };
        kind.then(place)
    });
}

fn rect_apart(r: &Rect, s: &Rect) -> bool {
    r.x + r.w <= s.x || s.x + s.w <= r.x || r.y + r.h <= s.y || s.y + s.h <= r.y
}

/// Whether every window is seen whole, and beside the others, when `half` is
/// half of what is seen from the `middle` to the left and to the right.
fn is_clear(windows: &[Placed], middle: f64, half: f64) -> bool {
    let (low, high) = (middle - half, middle + half);
    windows
        .iter()
        .enumerate()
        .all(|(at, (_, r))| r.x >= low && r.x + r.w <= high && windows[at + 1..].iter().all(|(_, s)| rect_apart(r, s)))
}

/// The windows in a row around the middle of `[x, y]`, no wider than `room`,
/// all as large as each other allows, and never larger than the workspaces.
fn row(windows: &[Placed], (x, y): (f64, f64), room: f64, space: f64) -> Vec<(u32, [i32; 4])> {
    #[allow(clippy::cast_precision_loss)] // there are not that many
    let gaps = windows.len() as f64 - 1.0;
    let space = space.min(room * SIZE / gaps.max(1.0));
    let sum: f64 = windows.iter().map(|(_, r)| r.w).sum();
    let size = SIZE.min((room - space * gaps) / sum.max(1.0));
    let mut left = x - f64::midpoint(sum * size, space * gaps);
    let place = |(window, r): &Placed| {
        let (w, h) = (r.w * size, r.h * size);
        let area = whole(Rect {
            x: left,
            y: y - h / 2.0,
            w,
            h,
        });
        left += w + space;
        (window.0, area)
    };
    windows.iter().map(place).collect()
}

impl Desk {
    /// The windows of screen `at`, workspace by workspace, each in the order
    /// of the row.
    pub(crate) fn windows_on(&self, at: usize) -> BTreeMap<usize, Vec<Placed>> {
        let mut spaces = BTreeMap::<usize, Vec<Placed>>::new();
        self.layout.each_everywhere(|display, place, window, rect| {
            if display == at {
                spaces.entry(place).or_default().push((window, rect));
            }
        });
        let columns = self.places();
        let floats = |window: WindowId| !columns.contains_key(&window.0);
        for all in spaces.values_mut() {
            in_order(all, floats);
        }
        spaces
    }

    /// Where these windows of one workspace stand in the overview, when they
    /// cannot stay as they are; the workspace is `lower` than the middle.
    pub(crate) fn row_of(&self, screen: &Screen, windows: &[Placed], lower: f64) -> Option<Vec<(u32, [i32; 4])>> {
        let [left, top, wide, high] = screen.area.map(f64::from);
        let middle = (left + wide / 2.0, top + high / 2.0 + lower);
        if is_clear(windows, middle.0, wide / 2.0 / SIZE) {
            return None;
        }
        // Those that were put away stand right of the workspaces.
        let room = if self.away().is_empty() {
            wide - 2.0 * SPACE * high
        } else {
            wide * SIZE
        };
        Some(row(windows, middle, room, SPACE * high))
    }

    /// The key of the screen in use, and its windows in the order of the row.
    fn in_use(&self) -> (Option<u64>, Vec<WindowId>) {
        let used = self.layout.spaces().find(|s| s.focused).map(|s| (s.key, s.place));
        let at = used.and_then(|(key, _)| self.layout.keys().position(|k| k == key));
        let place = used.map_or(0, |(_, place)| place);
        let all = at.map(|at| self.along(at)).into_iter().flatten();
        let windows = all.filter_map(|at| self.windows_on(at).remove(&place));
        let ids = windows.flatten().map(|(window, _)| window);
        (used.map(|(key, _)| key), ids.collect())
    }

    /// To the window beside the one in use, in the overview; past the last
    /// one to the screen on that side, if there is one.
    pub(crate) fn step(&mut self, left: bool) {
        let (screen, all) = self.in_use();
        let before = self.layout.focused();
        if let Some(next) = next_in_row(&all, before, left) {
            return self.layout.focus(next);
        }
        self.step_to_screen(&all, screen, before, left);
    }

    fn step_to_screen(&mut self, all: &[WindowId], screen: Option<u64>, before: Option<WindowId>, left: bool) {
        // The way to another screen starts at a column.
        if let Some(window) = all.iter().rfind(|window| !self.floats(window.0)) {
            self.layout.focus(*window);
        }
        self.layout.focus_column(left);
        if let Some(window) = before.filter(|_| self.in_use().0 == screen) {
            self.layout.focus(window);
        }
    }
}

fn next_in_row(all: &[WindowId], before: Option<WindowId>, left: bool) -> Option<WindowId> {
    let now = all.iter().position(|window| Some(*window) == before);
    let next = now.and_then(|n| if left { n.checked_sub(1) } else { Some(n + 1) });
    next.and_then(|n| all.get(n)).copied()
}

#[cfg(test)]
#[path = "row_tests.rs"]
mod tests;
