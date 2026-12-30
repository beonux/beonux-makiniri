// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A finger that rests on a part of the shell, such as an icon in the dock,
//! and leaves without having moved asks for its menu, as the right button of
//! a mouse does. Windows get the finger itself: their programs know what a
//! long press is.

use crate::{typing, windows::root, wm::Wm};
use smithay::{
    backend::input::{ButtonState, InputTime, TouchSlot},
    input::pointer::ButtonEvent,
    utils::{Logical, Point, SERIAL_COUNTER},
};

/// A shorter touch is a click. In microseconds, as the glass counts.
const LONG: u64 = 500_000;

/// A finger is never quite still.
const STILL: f64 = 13.0;

/// The right button, as the kernel numbers it.
const RIGHT: u32 = 0x111;

/// A finger that may ask for a menu.
pub struct Rest {
    finger: TouchSlot,
    at: Point<f64, Logical>,
    /// When, by the clock of the glass: we may hear of it late.
    since: InputTime,
}

impl Rest {
    pub fn new(finger: TouchSlot, at: Point<f64, Logical>, since: InputTime) -> Self {
        Self { finger, at, since }
    }

    /// Whether it still rests, now that this finger is here.
    pub fn holds(&self, finger: TouchSlot, at: Point<f64, Logical>) -> bool {
        let way = at - self.at;
        finger == self.finger && way.x.hypot(way.y) <= STILL
    }

    /// Where it came down.
    pub fn at(&self) -> Point<f64, Logical> {
        self.at
    }

    /// Where it asks for a menu when this finger leaves.
    fn asks(&self, finger: TouchSlot, now: InputTime) -> Option<Point<f64, Logical>> {
        (finger == self.finger && now.micros().saturating_sub(self.since.micros()) >= LONG).then_some(self.at)
    }
}

impl Wm {
    /// The part of the shell at this place, unless its keys are typed there.
    pub fn is_for_menus(&self, at: Point<f64, Logical>) -> bool {
        let layer = self.under(at).and_then(|(surface, _)| self.layer_of(&root(&surface)));
        !self.locked.state.hides() && layer.is_some_and(|l| l.namespace() != typing::NAME)
    }

    /// A finger leaves. If it rested long enough, the shell hears of the
    /// right button instead. Whether it did.
    pub fn asks_for_menu(&mut self, finger: TouchSlot, time: InputTime) -> bool {
        let Some(at) = self.hands.rests.take().and_then(|rest| rest.asks(finger, time)) else {
            return false;
        };
        let pointer = self.mouse.clone();
        self.no_fingers(time);
        self.tell_place(self.under(at), at, time);
        for state in [ButtonState::Pressed, ButtonState::Released] {
            let serial = SERIAL_COUNTER.next_serial();
            let button = RIGHT;
            pointer.button(
                self,
                &ButtonEvent {
                    serial,
                    time,
                    button,
                    state,
                },
            );
            pointer.frame(self);
        }
        true
    }
}
