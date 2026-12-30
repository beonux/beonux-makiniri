// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows that a person drags with the mouse: with Super held, anywhere on
//! the window, or by the bar and the edges that a program draws itself. Left
//! moves, right sizes by the nearest corner. While it lasts, no program has
//! the pointer. A finger drags by the bar and the edges too, and the edges
//! reach further for it.

use crate::{rest::Rest, wm::Wm};
use makiniri_desk::{Drag, Edges};
use smithay::{
    backend::input::{InputTime, TouchSlot},
    input::pointer::MotionEvent,
    reexports::{
        wayland_protocols::xdg::shell::server::xdg_toplevel::ResizeEdge,
        wayland_server::protocol::wl_surface::WlSurface,
    },
    utils::{Logical, Point, SERIAL_COUNTER, Serial},
    wayland::shell::wlr_layer::Layer,
};

const LEFT: u32 = 0x110;
const RIGHT: u32 = 0x111;

/// The edges that a program names, as the desk has them.
pub fn edges(edge: ResizeEdge) -> (i32, i32) {
    match edge {
        ResizeEdge::Top => (0, -1),
        ResizeEdge::Bottom => (0, 1),
        ResizeEdge::Left => (-1, 0),
        ResizeEdge::Right => (1, 0),
        ResizeEdge::TopLeft => (-1, -1),
        ResizeEdge::TopRight => (1, -1),
        ResizeEdge::BottomLeft => (-1, 1),
        ResizeEdge::BottomRight => (1, 1),
        _ => (0, 0),
    }
}

impl Wm {
    /// A button went down here. With Super held it takes hold of the window
    /// under it.
    pub fn grip(&mut self, button: u32, at: Point<f64, Logical>, time: InputTime) {
        let held = self.keyboard.modifier_state().logo;
        if !held || self.locked.state.hides() {
            return;
        }
        let Some((surface, _)) = self.under(at) else { return };
        let window = self.window_of(&crate::windows::root(&surface));
        let placed = window.and_then(|id| Some((id, self.desk.place_of(id)?.1)));
        let Some((id, [x, y, w, h])) = placed else { return };
        let side = |at: f64, start: i32, length: i32| if at < f64::from(start + length / 2) { -1 } else { 1 };
        let edges = match button {
            LEFT => (0, 0),
            RIGHT => (side(at.x, x, w), side(at.y, y, h)),
            _ => return,
        };
        let drag = self.desk.hold(id, (at.x, at.y), edges);
        self.hold_window(drag, at, time);
    }

    /// A program says that a person drags its window. Only for the button
    /// that is down on it now, or for the finger.
    pub fn grip_for(&mut self, surface: &WlSurface, serial: Serial, edges: (i32, i32)) {
        let Some(id) = self.window_of(surface) else { return };
        let pointer = self.mouse.clone();
        if self.seat.get_touch().is_some_and(|t| t.has_grab(serial)) {
            return self.finger_grips(surface, id, edges);
        }
        let Some(start) = pointer.grab_start_data() else { return };
        let on = start.focus.map(|(s, _)| crate::windows::root(&s));
        if !pointer.has_grab(serial) || on.as_ref() != Some(surface) {
            return;
        }
        let time = InputTime::from_millis(0);
        pointer.unset_grab(self, serial, time);
        // The program needed a moment to answer, and the pointer went on.
        let now = pointer.current_location();
        let from = start.location;
        let drag = self.desk.hold_by_bar(id, (from.x, from.y), edges);
        self.hold_window(drag, from, time);
        self.dragged(now, time);
    }

    /// The finger that is down on this window takes hold of it. Its program
    /// hears no more of the fingers.
    fn finger_grips(&mut self, surface: &WlSurface, id: u32, edges: (i32, i32)) {
        let Some(touch) = self.seat.get_touch() else { return };
        let Some(start) = touch.grab_start_data() else { return };
        let on = start.focus.map(|(s, _)| crate::windows::root(&s));
        if on.as_ref() != Some(surface) {
            return;
        }
        touch.cancel(self);
        self.lifted();
        let from = start.location;
        let drag = self.desk.hold_by_bar(id, (from.x, from.y), edges);
        if self.takes_hold(drag) {
            self.hands.drags = Some(start.slot);
            // The program needed a moment to answer, and the finger went on.
            self.drag_to(self.clocks.finger.into());
        }
    }

    /// The rim of a window under the only finger, unless a bar is there.
    #[allow(clippy::cast_possible_truncation)] // a screen's units fit an i32
    pub fn rim_under(&self, finger: TouchSlot, at: Point<f64, Logical>, time: InputTime) -> Option<(Rest, u32, Edges)> {
        let bar = self
            .under(at)
            .and_then(|(s, _)| self.layer_of(&crate::windows::root(&s)));
        let covered = bar.is_some_and(|b| matches!(b.layer(), Layer::Overlay | Layer::Top));
        if covered || self.locked.state.hides() || !self.hands.glass.is_one() {
            return None;
        }
        let (id, edges) = self.desk.rim_at(at.x as i32, at.y as i32)?;
        Some((Rest::new(finger, at, time), id, edges))
    }

    /// A finger that came down on the rim of a window is here now. Once it has
    /// moved it holds that window, and the program below hears no more of it.
    pub fn pulls_rim(&mut self, finger: TouchSlot, at: Point<f64, Logical>, time: InputTime) -> bool {
        let moved = self.hands.rim.take_if(|(rest, ..)| !rest.holds(finger, at));
        let Some((rest, id, edges)) = moved.filter(|_| self.hands.glass.is_one()) else {
            return false;
        };
        let from = rest.at();
        // A finger that drags the pill has chosen nothing on it.
        self.clocks.used = None;
        self.desk.keep_pill(None);
        let drag = self.desk.hold_by_bar(id, (from.x, from.y), edges);
        if !self.takes_hold(drag) {
            return false;
        }
        self.no_fingers(time);
        self.lifted();
        self.hands.drags = Some(finger);
        self.drag_to(at)
    }

    pub fn hold_window(&mut self, drag: Option<Drag>, at: Point<f64, Logical>, time: InputTime) {
        if self.takes_hold(drag) {
            self.leave_all(at, time);
        }
    }

    fn takes_hold(&mut self, drag: Option<Drag>) -> bool {
        self.drag = drag;
        if self.drag.is_some() {
            self.bar = None;
            self.desk.near_pill(None);
        }
        self.drag.is_some()
    }

    /// The pointer is here, and on no window. Whether a window is dragged.
    pub fn dragged(&mut self, at: Point<f64, Logical>, time: InputTime) -> bool {
        // While a finger drags, the mouse moves only itself.
        let held = self.hands.drags.is_none() && self.drag_to(at);
        if held {
            self.leave_all(at, time);
        }
        held
    }

    /// The window that is dragged goes here. Whether there is one.
    pub fn drag_to(&mut self, at: Point<f64, Logical>) -> bool {
        self.drag = self.drag.take().filter(|_| !self.locked.state.hides());
        let Some(drag) = self.drag else {
            self.desk.let_go();
            return false;
        };
        self.desk.drag(&drag, (at.x, at.y));
        self.dirty = true;
        true
    }

    /// The finger that drags a window lets go of it. Whether one did.
    pub fn finger_lets_go(&mut self) -> bool {
        let did = self.hands.drags.take().is_some();
        if did && self.drag.take().is_some() {
            self.desk.let_go();
            self.give_focus();
            self.dirty = true;
        }
        did
    }

    pub fn leave_all(&mut self, location: Point<f64, Logical>, time: InputTime) {
        let (pointer, serial) = (self.mouse.clone(), SERIAL_COUNTER.next_serial());
        pointer.motion(self, None, &MotionEvent { location, serial, time });
        pointer.frame(self);
        self.dirty = true;
    }
}
