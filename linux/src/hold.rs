// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A mouse that a program holds: a game that turns the view with it, or a
//! drawing that must not lose it. It holds only while its window has the
//! keyboard and the pointer, so the lock, a key or a menu always frees it.

use crate::{windows::root, wm::Wm};
use smithay::{
    backend::input::InputTime,
    input::pointer::{PointerHandle, RelativeMotionEvent},
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Point},
    wayland::pointer_constraints::{
        PointerConstraint, PointerConstraintRef, PointerConstraintsHandler, with_pointer_constraint,
    },
};

type At = Point<f64, Logical>;

/// What the mouse may do.
enum Hold {
    /// Go anywhere.
    Free,
    /// Stay where it is.
    Still,
    /// Stay in this window, or in a part of it.
    Inside,
}

impl Wm {
    /// The mouse was pushed by `delta`, or by `raw` before it was made
    /// faster or slower for the desktop.
    pub fn pushed(&mut self, delta: At, raw: At, time: InputTime) {
        let Some(pointer) = self.seat.get_pointer() else { return };
        let at = pointer.current_location();
        let under = self.under(at);
        let event = RelativeMotionEvent {
            delta,
            delta_unaccel: raw,
            time,
        };
        pointer.relative_motion(self, under.clone(), &event);
        let hold = under.as_ref().map_or(Hold::Free, |(s, _)| self.hold(s, &pointer));
        // At an edge it slides along it.
        let slides = [delta, (delta.x, 0.0).into(), (0.0, delta.y).into()];
        let to = match (hold, under) {
            (Hold::Still, _) => None,
            (Hold::Inside, Some((surface, _))) => {
                let may = |by: &At| self.may_hold(&surface, &pointer, at + *by);
                slides.into_iter().find(may)
            }
            _ => Some(delta),
        };
        match to {
            Some(by) => self.moved(at + by, time),
            None => pointer.frame(self),
        }
    }

    /// Give the mouse to the program under it, when it asked for that.
    pub fn start_hold(&mut self) {
        let Some(pointer) = self.seat.get_pointer() else { return };
        let at = pointer.current_location();
        if let Some((surface, _)) = self.under(at)
            && self.has_keys(&surface)
            && self.may_hold(&surface, &pointer, at)
        {
            with_pointer_constraint(&surface, &pointer, |c| {
                c.iter().for_each(PointerConstraintRef::activate);
            });
        }
    }

    /// What a program that holds the mouse asked; one without the keyboard
    /// loses it.
    fn hold(&self, surface: &WlSurface, pointer: &PointerHandle<Self>) -> Hold {
        let keys = self.has_keys(surface);
        with_pointer_constraint(surface, pointer, |held| match held {
            Some(c) if c.is_active() && !keys => {
                c.deactivate();
                Hold::Free
            }
            Some(c) if c.is_active() => match &*c {
                PointerConstraint::Locked(_) => Hold::Still,
                PointerConstraint::Confined(_) => Hold::Inside,
            },
            _ => Hold::Free,
        })
    }

    /// Whether this point is on the surface, in the part that it named.
    fn may_hold(&self, surface: &WlSurface, pointer: &PointerHandle<Self>, at: At) -> bool {
        let Some((there, corner)) = self.under(at) else {
            return false;
        };
        there == *surface
            && with_pointer_constraint(surface, pointer, |held| {
                let on = (at - corner).to_i32_floor();
                held.is_some_and(|c| c.region().is_none_or(|r| r.contains(on)))
            })
    }

    fn has_keys(&self, surface: &WlSurface) -> bool {
        let to = self.seat.get_keyboard().and_then(|k| k.current_focus());
        to == Some(root(surface))
    }
}

impl PointerConstraintsHandler for Wm {
    fn new_constraint(&mut self, _: &WlSurface, _: &PointerHandle<Self>) {
        self.start_hold();
    }

    /// A game that draws its own pointer says where ours continues. Only on
    /// its own surface: no program moves the pointer elsewhere.
    fn cursor_position_hint(&mut self, surface: &WlSurface, pointer: &PointerHandle<Self>, hint: At) {
        let Some((there, corner)) = self.under(pointer.current_location()) else {
            return;
        };
        let to = corner + hint;
        let same = |p: Option<(WlSurface, At)>| p.is_some_and(|(s, _)| s == *surface);
        if there == *surface && matches!(self.hold(surface, pointer), Hold::Still) && same(self.under(to)) {
            pointer.set_location(to);
            self.dirty = true;
        }
    }
}
