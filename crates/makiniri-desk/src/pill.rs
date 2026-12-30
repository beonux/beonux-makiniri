// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! When the pill of a window is seen, and where.
//!
//! It is there while a person holds Super or rests the pointer on the
//! middle of a window's top edge, and as long as the window in use waits
//! for them. The desk knows that; the shell draws it and says what was
//! chosen. One window at a time has a pill.

use crate::{Desk, status::Status};
use makiniri_ipc::Pill;

/// What a person did that shows a pill.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Asked {
    /// Super is held: the window in use.
    held: bool,
    /// The pointer rests at the edge of this window.
    near: Option<u32>,
}

/// How far the pill, and the edge that calls it, reach above a window.
const ABOVE: i32 = 8;
/// How far that edge reaches into the window.
const EDGE: i32 = 3;
/// And for a finger, which needs 44 in all.
const FINGER: i32 = 36;
/// The height of a target, and the space around it.
const TARGET: i32 = 34;
const SPACE: i32 = 5;
/// How wide the edge is that calls the pill, at most: the pill is not
/// wider, and what a program has at its corners stays free.
const REACH: i32 = 610;

/// How high a pill with this many rows is.
const fn height(rows: i32) -> i32 {
    SPACE + rows * (TARGET + SPACE)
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

    /// The pill that is seen now.
    #[must_use]
    pub fn pill(&self) -> Option<Pill> {
        if self.overview {
            return None;
        }
        let used = self.focused();
        let waits = |id: &u32| matches!(self.status(*id), Status::Error | Status::AwaitingApproval);
        let id = self
            .asked
            .near
            .or_else(|| used.filter(|id| self.asked.held || waits(id)))?;
        let find = |at| {
            let drawn = self.drawn_on(at).into_iter().find(|(each, _)| *each == id)?;
            Some((&self.screens[at], drawn.1))
        };
        let (screen, [x, y, width, _]) = (0..self.screens.len()).find_map(find)?;
        let [left, top, _, _] = screen.area;
        Some(Pill {
            window: id.into(),
            output: screen.name.clone(),
            x: x - left,
            y: (y - top - ABOVE).max(0),
            width,
            height: height(if self.is_alone(id) { 1 } else { 2 }),
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        Desk,
        desk::tests::{desk, told},
    };
    use makiniri_ipc::Action;

    /// The top edge of the window in use, in its middle.
    fn edge(desk: &Desk) -> (u32, i32, i32) {
        let id = desk.focused().unwrap();
        let (_, [x, y, w, _]) = desk.drawn_on(0).into_iter().find(|(each, _)| *each == id).unwrap();
        (id, x + w / 2, y)
    }

    #[test]
    fn super_shows_the_pill_of_the_window_in_use() {
        let mut desk = desk(1);
        assert_eq!(desk.pill(), None);
        let (id, x, y) = edge(&desk);
        desk.hold_pill(true);
        let pill = desk.pill().unwrap();
        assert_eq!((pill.window, pill.x + pill.width / 2, pill.y), (id.into(), x, y - 8));
        assert_eq!(pill.height, 44);
        assert!(desk.on_pill(x + 300, y));
        assert!(!desk.on_pill(x + 306, y));
        assert!(!desk.on_pill(x, y + 44));
        desk.set_overview(true);
        assert_eq!(desk.pill(), None);
        desk.set_overview(false);
        desk.hold_pill(false);
        assert_eq!(desk.pill(), None);
        assert!(!desk.on_pill(x, y));
    }

    #[test]
    fn only_the_middle_of_the_top_edge_calls_it() {
        let mut desk = desk(1);
        let (id, x, y) = edge(&desk);
        for (dx, dy, found) in [
            (0, 0, true),
            (0, -8, true),
            (0, -9, false),
            (0, 3, false),
            (400, 0, false),
            (-400, 0, false),
        ] {
            assert_eq!(desk.edge_at(x + dx, y + dy, false), found.then_some(id), "{dx} {dy}");
        }
        for (dy, found) in [(-9, false), (-8, true), (35, true), (36, false)] {
            assert_eq!(desk.edge_at(x, y + dy, true), found.then_some(id), "a finger at {dy}");
        }
        desk.near_pill(Some(id));
        assert_eq!(desk.pill().unwrap().window, u64::from(id));
        desk.set_overview(true);
        assert_eq!(desk.edge_at(x, y, false), None);
        desk.set_overview(false);
        desk.near_pill(None);
        assert_eq!(desk.pill(), None);
    }

    #[test]
    fn a_window_that_waits_shows_it_by_itself() {
        let mut desk = desk(1);
        let (id, ..) = edge(&desk);
        for (status, seen) in [("streaming", false), ("awaiting_approval", true), ("error", true)] {
            desk.say(id, status, Some("agent")).unwrap();
            assert_eq!(desk.pill().is_some(), seen, "{status}");
        }
        // What was chosen is done, and the pill goes.
        desk.near_pill(Some(id));
        let action = Action::WindowAction {
            id: id.into(),
            name: "acknowledge".into(),
        };
        desk.act(&action).unwrap();
        assert_eq!(desk.pill(), None);
    }

    #[test]
    fn a_window_with_others_has_a_second_row() {
        let mut desk = desk(1);
        let (id, ..) = edge(&desk);
        desk.open_from(told("child"), id, 0).unwrap();
        desk.hold_pill(true);
        assert_eq!(desk.pill().unwrap().height, 83);
    }

    #[test]
    fn a_window_that_is_not_seen_has_none() {
        let mut desk = desk(1);
        let (id, ..) = edge(&desk);
        desk.near_pill(Some(id));
        desk.put_away(id);
        assert_eq!(desk.pill(), None);
    }
}
