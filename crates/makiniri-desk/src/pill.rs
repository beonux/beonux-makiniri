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
        let on = |[left, top, w, h]: [i32; 4], over: i32| {
            (left..left + w).contains(&x) && (top - over..top + h).contains(&y)
        };
        // The front window counts, also where another lies below it.
        let drawn = self.with_handle(at, self.drawn_on(at));
        let inside = drawn.iter().rfind(|(_, area)| on(*area, 0));
        let (id, [left, top, w, _]) = *inside.or_else(|| drawn.iter().rfind(|(_, area)| on(*area, above)))?;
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
    /// how far. One that a person holds follows the hand, and while Super is
    /// held nothing moves: the next key may be a shortcut.
    pub(crate) fn room_for_pill(&self) -> Option<(u32, i32)> {
        if self.lifted.is_some() || self.overview {
            return None;
        }
        let id = self.pill_window(false).filter(|id| !self.is_full(*id))?;
        let places = self.place_of(id).zip(self.pill_at(id));
        places.map(|((screen, [_, y, _, _]), pill)| (id, screen.area[1] + pill.y + pill.height + SPACE - y))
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
        self.pill_at(self.pill_window(self.asked.held)?)
    }

    /// The pill of this window.
    fn pill_at(&self, id: u32) -> Option<Pill> {
        let (screen, [x, y, width, _]) = self.place_of(id)?;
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
        Desk, HANDLES,
        desk::tests::{desk, told},
        ring::ACCENT,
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
        assert_eq!(pill.height, 54);
        assert!(desk.on_pill(x + 300, y));
        assert!(!desk.on_pill(x + 306, y));
        assert!(!desk.on_pill(x, y + 54));
        desk.set_overview(true);
        assert_eq!(desk.pill(), None);
        desk.set_overview(false);
        desk.hold_pill(false);
        assert_eq!(desk.pill(), None);
        assert!(!desk.on_pill(x, y));
    }

    #[test]
    fn a_window_makes_room_for_its_open_pill() {
        let mut desk = desk(1);
        desk.set_share(Some(0.5));
        desk.open(told("beside"), 0).unwrap();
        desk.open(told("used"), 0).unwrap();
        let top = |desk: &Desk, id| desk.drawn_on(0).into_iter().find(|(each, _)| *each == id).unwrap().1[1];
        let (id, x, y) = edge(&desk);
        let handles = desk.handles();
        let other = desk.drawn_on(0).into_iter().find(|(each, _)| *each != id).unwrap();
        desk.keep_pill(Some(id));
        let pill = desk.pill().unwrap();
        assert_eq!(top(&desk, id), pill.y + pill.height + 5, "right below the pill");
        assert_eq!(pill.y, y - 8, "which stays where the handle was");
        assert!(desk.drawn_on(0).contains(&other), "no other window moves");
        assert_eq!(desk.place_of(id).unwrap().1[1], y, "and it still belongs there");
        assert!(desk.handles().iter().all(|(number, _)| *number != HANDLES | id));
        assert_eq!(desk.handle_at(x, top(&desk, id) + 7, false), None);
        desk.keep_pill(None);
        assert_eq!(top(&desk, id), y, "it goes back");
        assert_eq!(desk.handles(), handles);
    }

    #[test]
    fn a_window_stays_while_super_is_held_or_a_hand_has_it() {
        let mut desk = desk(1);
        let (id, _, y) = edge(&desk);
        desk.hold_pill(true);
        assert!(desk.pill().is_some());
        assert_eq!(edge(&desk).2, y, "the next key may be a shortcut");
        desk.hold_pill(false);
        desk.near_pill(Some(id));
        assert_eq!(edge(&desk).2, y + 51);
        desk.set_full(id, true);
        assert_eq!(
            edge(&desk).2,
            desk.screens()[0].area[1],
            "one that fills the screen has no room to give"
        );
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
        assert_eq!(desk.pill().unwrap().height, 103);
    }

    #[test]
    fn each_window_shows_its_handle() {
        let mut desk = desk(2);
        let shown = desk.drawn_on(0);
        let handles = desk.handles();
        assert_eq!(handles.len(), 2);
        for ((id, [x, y, w, _]), (number, lines)) in shown.iter().zip(&handles) {
            assert_eq!(*number, HANDLES | id);
            assert_eq!(lines[0].area, [x + (w - 55) / 2, y + 5, 55, 5]);
        }
        let id = desk.focused().unwrap();
        desk.set_full(id, true);
        assert_eq!(desk.handles().iter().filter(|(n, _)| *n == HANDLES | id).count(), 0);
        desk.set_overview(true);
        assert_eq!(desk.handles(), []);
    }

    #[test]
    fn the_handle_under_the_pointer_has_the_accent() {
        let mut desk = desk(2);
        let id = desk.focused().unwrap();
        let bright = |desk: &Desk| {
            let handles = desk.handles().into_iter().filter(|(_, l)| l[0].colour[..3] == ACCENT);
            handles.map(|(number, _)| number).collect::<Vec<_>>()
        };
        assert_eq!(bright(&desk), []);
        assert!(desk.point_at_handle(Some(id)) && !desk.point_at_handle(Some(id)));
        assert_eq!(bright(&desk), [HANDLES | id]);
        assert!(desk.point_at_handle(None));
        assert_eq!(bright(&desk), []);
    }

    #[test]
    fn a_press_finds_the_handle_and_not_what_is_beside_it() {
        let desk = desk(1);
        let (id, x, y) = edge(&desk);
        for (dx, dy, finger, found) in [
            (0, 7, false, true),
            (72, 12, false, true),
            (73, 7, false, false),
            (0, 13, false, false),
            (0, -8, false, true),
            (0, -9, false, false),
            (-72, 22, true, true),
            (0, 23, true, false),
            (0, -9, true, true),
        ] {
            assert_eq!(desk.handle_at(x + dx, y + dy, finger), found.then_some(id), "{dx} {dy}");
        }
    }

    #[test]
    fn a_window_in_front_covers_the_handle_below() {
        let mut desk = desk(1);
        let (_, x, y) = edge(&desk);
        let front = desk
            .open_floating(crate::desk::tests::told("ask"), None, (300, 200), 0)
            .unwrap();
        desk.put(front, [x - 150, y - 50, 300, 200]);
        let [left, top, wide, _] = desk.place_of(front).unwrap().1;
        let (x, y) = (left + wide / 2, top + 50);
        assert_eq!(desk.handle_at(x, y + 7, false), None);
        assert_eq!(desk.handle_at(x, y - 43, false), Some(front));
    }

    #[test]
    fn a_pressed_handle_keeps_the_pill_until_something_is_chosen() {
        let mut desk = desk(1);
        let (id, ..) = edge(&desk);
        desk.keep_pill(Some(id));
        desk.near_pill(None);
        assert_eq!(desk.pill().unwrap().window, u64::from(id));
        desk.keep_pill(None);
        assert_eq!(desk.pill(), None);
        desk.keep_pill(Some(id));
        let action = Action::WindowAction {
            id: id.into(),
            name: "width".into(),
        };
        desk.act(&action).unwrap();
        assert_eq!(desk.pill(), None);
        desk.keep_pill(Some(id));
        desk.close(id);
        assert_eq!(desk.pill(), None);
    }

    #[test]
    fn the_first_pill_stays_with_its_window() {
        let mut desk = desk(1);
        let (id, ..) = edge(&desk);
        desk.show_first_pill(id);
        assert_eq!(desk.pill().unwrap().window, u64::from(id));
        let next = desk.open(told("next"), 0).unwrap();
        assert_eq!(desk.focused(), Some(next));
        assert_eq!(desk.pill(), None, "it does not lie over the next one");
        desk.focus(id);
        assert!(desk.pill().is_some());
        assert!(desk.keep_pill(None), "a press anywhere ends it");
        assert_eq!(desk.pill(), None);
        assert!(!desk.keep_pill(None));
        desk.show_first_pill(id);
        let action = Action::WindowAction {
            id: id.into(),
            name: "width".into(),
        };
        desk.act(&action).unwrap();
        assert_eq!(desk.pill(), None, "and so does a choice");
        desk.show_first_pill(id);
        assert!(desk.end_first_pill(), "and a letter");
        assert_eq!(desk.pill(), None);
        desk.keep_pill(Some(id));
        assert!(!desk.end_first_pill());
        assert!(desk.pill().is_some(), "one that a person asked for stays");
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
