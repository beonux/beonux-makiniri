// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! When the pill of a window is seen, and where.
//!
//! It is there while a person holds Super or rests the pointer on the
//! middle of a window's top edge, and as long as the window in use waits
//! for them. The desk knows that; the shell draws it and says what was
//! chosen. One window at a time has a pill.

use crate::{Desk, Line, ring::make_handle, status::Status};
use makiniri_ipc::Pill;

/// What a person did that shows a pill.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Asked {
    /// Super is held: the window in use.
    pub(crate) held: bool,
    /// The pointer rests at the edge of this window.
    near: Option<u32>,
    /// The handle of this window was pressed: the pill stays.
    kept: Option<u32>,
    /// The first window that a person opened: it shows its pill by itself
    /// while it is the one in use.
    first: Option<u32>,
    /// The pointer is on the handle of this window.
    over: Option<u32>,
}

/// The number that the handle of a window is drawn under, beside its own.
pub const HANDLES: u32 = 1 << 30;
/// The handle: how wide and high it is, and how far below the top edge.
const HANDLE: [i32; 3] = [55, 5, 5];
/// The room around a handle that belongs to it: how wide, and how far above
/// and below the top edge of the window it reaches.
const ROOM: [i32; 3] = [144, 8, 13];
/// And for a finger, which needs 44.
const FINGER_ROOM: [i32; 3] = [144, 21, 23];

/// How far the pill, and the edge that calls it, reach above a window.
const ABOVE: i32 = 8;
/// How far that edge reaches into the window.
const EDGE: i32 = 3;
/// And for a finger, which needs 44 in all.
const FINGER: i32 = 36;
/// The height of a target, and the space around it.
const TARGET: i32 = 44;
const SPACE: i32 = 5;
/// How wide the edge is that calls the pill, at most: the pill is not
/// wider, and what a program has at its corners stays free.
const REACH: i32 = 610;

/// How high a pill with this many rows is.
const fn height(rows: i32) -> i32 {
    SPACE + rows * (TARGET + SPACE)
}

fn on_area([left, top, w, h]: [i32; 4], (x, y): (i32, i32), over: i32) -> bool {
    (left..left + w).contains(&x) && (top - over..top + h).contains(&y)
}

fn front_window(drawn: &[(u32, [i32; 4])], pt: (i32, i32), above: i32) -> Option<(u32, [i32; 4])> {
    drawn
        .iter()
        .rfind(|(_, area)| on_area(*area, pt, 0))
        .or_else(|| drawn.iter().rfind(|(_, area)| on_area(*area, pt, above)))
        .copied()
}

impl Desk {
    /// Super is held, or no longer.
    pub fn hold_pill(&mut self, held: bool) {
        self.asked.held = held;
    }

    /// The pointer rests at the edge of this window, or at none.
    pub fn near_pill(&mut self, window: Option<u32>) {
        self.asked.near = window;
    }

    /// A person pressed the handle of this window, or elsewhere. Whether that
    /// is new.
    pub fn keep_pill(&mut self, window: Option<u32>) -> bool {
        let was_first = self.asked.first.take().is_some();
        std::mem::replace(&mut self.asked.kept, window) != window || was_first
    }

    /// The first window that a person ever opened shows its pill by itself,
    /// until something is pressed, typed or chosen, and only while it is in use: in
    /// a row that moved on, the pill would lie over another window.
    pub fn show_first_pill(&mut self, window: u32) {
        self.asked.first = Some(window);
    }

    /// A person types into a window. The pill that came by itself lies over
    /// the field at the top, so it goes. Whether it was there.
    pub fn end_first_pill(&mut self) -> bool {
        self.asked.first.take().is_some()
    }

    /// The pointer is on the handle of this window, or on none. Whether that
    /// is new.
    pub fn point_at_handle(&mut self, window: Option<u32>) -> bool {
        std::mem::replace(&mut self.asked.over, window) != window
    }

    /// Something was chosen: the pill has done its work.
    pub(crate) fn drop_pill(&mut self) {
        self.asked.near = None;
        self.asked.kept = None;
        self.asked.first = None;
    }

    /// The handle at the top of each window that is drawn, under the number
    /// that [`HANDLES`] gives it. A window that fills the screen has none,
    /// and neither has one that is too narrow for it.
    #[must_use]
    pub fn handles(&self) -> Vec<(u32, Vec<Line>)> {
        let full: Vec<u32> = (0..self.screens.len()).filter_map(|at| self.full_on(at)).collect();
        let all = self
            .all_gliding()
            .into_iter()
            .filter(|(id, area)| self.has_handle(*id, *area, &full));
        all.map(|(id, [x, y, w, _])| {
            let [wide, high, below] = HANDLE;
            let area = [x + (w - wide) / 2, y + below, wide, high];
            (
                HANDLES | id,
                self.clear(
                    id,
                    vec![make_handle(area, self.asked.over == Some(id), self.look.ink())],
                ),
            )
        })
        .collect()
    }

    /// Those of these windows of screen `at` that have a handle.
    fn with_handle(&self, at: usize, mut windows: Vec<(u32, [i32; 4])>) -> Vec<(u32, [i32; 4])> {
        let full: Vec<u32> = self.full_on(at).into_iter().collect();
        windows.retain(|(id, area)| self.has_handle(*id, *area, &full));
        windows
    }

    fn has_handle(&self, id: u32, area: [i32; 4], full: &[u32]) -> bool {
        let is_open = self.room_for_pill().is_some_and(|(open, _)| open == id);
        !self.is_small() && !full.contains(&id) && area[2] >= ROOM[0] && !is_open
    }

    /// The window whose handle is at this point, or under this finger.
    #[must_use]
    pub fn handle_at(&self, x: i32, y: i32, finger: bool) -> Option<u32> {
        let [wide, above, below] = if finger { FINGER_ROOM } else { ROOM };
        let at = self.screen_at(x, y);
        // The front window counts, also where another lies below it.
        let drawn = self.with_handle(at, self.drawn_on(at));
        let (id, [left, top, w, _]) = front_window(&drawn, (x, y), above)?;
        let near = (x - left - w / 2).abs() <= wide / 2 && (top - above..top + below).contains(&y);
        near.then_some(id)
    }

    /// The window at whose edge this point, or this finger, is.
    #[must_use]
    pub fn edge_at(&self, x: i32, y: i32, finger: bool) -> Option<u32> {
        let into = if finger { FINGER } else { EDGE };
        if self.overview {
            return None;
        }
        let near = |[left, top, wide, _]: [i32; 4]| {
            // A third of the window, or what the pill needs if that is less.
            let half = (wide / 3).min(REACH) / 2;
            (top - ABOVE..top + into).contains(&y) && (x - left - wide / 2).abs() <= half
        };
        let drawn = self.drawn_on(self.screen_at(x, y));
        drawn.into_iter().rfind(|(_, area)| near(*area)).map(|(id, _)| id)
    }

    /// Whether this point is on the pill that is seen, or close to it.
    #[must_use]
    pub fn on_pill(&self, x: i32, y: i32) -> bool {
        self.pill()
            .zip(self.screens.get(self.screen_at(x, y)))
            .is_some_and(|(pill, screen)| {
                let [left, top, _, _] = screen.area;
                let middle = left + pill.x + pill.width / 2;
                let y = y - top - pill.y;
                pill.output == screen.name && (x - middle).abs() <= REACH / 2 && (0..pill.height + ABOVE).contains(&y)
            })
    }

    /// The window that goes down so that its pill covers nothing of it, and
    /// how far. One that a person holds follows the hand. While Super is held
    /// the next key may be a shortcut, so the pill stands above the window
    /// then, and nothing moves as long as there is a place for it.
    pub(crate) fn room_for_pill(&self) -> Option<(u32, i32)> {
        if self.lifted.is_some() || self.overview {
            return None;
        }
        let called = self.pill_window(false);
        let id = self.pill_window(true).filter(|id| !self.is_full(*id))?;
        let (pill, over) = self.pill_at(id)?;
        let fits = pill.y - over >= -EDGE - SPACE;
        (called.is_some() || self.asked.held && !fits).then_some((id, over))
    }

    /// The window that shows its pill: the one that a person asked for, or
    /// else the one in use when it has something to say, or while Super is
    /// `held`.
    fn pill_window(&self, held: bool) -> Option<u32> {
        let used = self.focused();
        let waits = |id: &u32| matches!(self.status(*id), Status::Error | Status::AwaitingApproval);
        self.asked
            .kept
            .filter(|id| self.homes().contains_key(id))
            .or(self.asked.near)
            .or_else(|| used.filter(|id| held || self.asked.first == used || waits(id)))
    }

    /// The pill that is seen now.
    #[must_use]
    pub fn pill(&self) -> Option<Pill> {
        if self.overview {
            return None;
        }
        let (mut pill, over) = self.pill_at(self.pill_window(self.asked.held)?)?;
        if self.room_for_pill().is_none() {
            // Over the bar for that moment.
            pill.y = (pill.y - over).max(0);
        }
        Some(pill)
    }

    /// The pill of this window, and how far it would reach over it.
    fn pill_at(&self, id: u32) -> Option<(Pill, i32)> {
        let (screen, [x, y, width, _]) = self.place_of(id)?;
        let [left, top, _, _] = screen.area;
        let pill = Pill {
            window: id.into(),
            output: screen.name.clone(),
            x: x - left,
            y: (y - top - ABOVE).max(0),
            width,
            height: height(if self.is_alone(id) { 1 } else { 2 }),
        };
        let over = top + pill.y + pill.height + SPACE - y;
        Some((pill, over))
    }
}

#[cfg(test)]
#[path = "pill_tests.rs"]
mod tests;
