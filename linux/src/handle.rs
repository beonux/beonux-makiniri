// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The handle at the top of each window. A press on it opens the pill at
//! once, and the pill stays until something is chosen or a person presses
//! elsewhere. A press that moves takes the window along, from the handle and
//! from anywhere on the pill. The program below hears nothing of either.

use crate::{rest::Rest, windows::root, wm::Wm};
use smithay::{
    backend::input::{ButtonState, InputTime, TouchSlot},
    utils::{Logical, Point},
    wayland::shell::wlr_layer::Layer,
};

/// The left button, as the kernel numbers it.
const LEFT: u32 = 0x110;
/// How far a pointer goes before it drags: a hand is never quite still.
const STILL: f64 = 5.0;

/// The mouse button that is down on a handle, or on the pill.
pub struct Press {
    window: u32,
    from: Point<f64, Logical>,
    /// On the handle: letting go of it there keeps the pill.
    keeps: bool,
}

impl Wm {
    /// What is held here: the window, and whether by its handle and not by
    /// its pill.
    #[allow(clippy::cast_possible_truncation)] // a screen's units fit an i32
    fn held_at(&self, at: Point<f64, Logical>, finger: bool) -> Option<(u32, bool)> {
        if self.locked.state.hides() {
            return None;
        }
        let bar = self.under(at).and_then(|(s, _)| self.layer_of(&root(&s)));
        match bar.filter(|b| matches!(b.layer(), Layer::Overlay | Layer::Top)) {
            Some(bar) if bar.namespace() == crate::pill::NAME => {
                let window = self.desk.pill()?.window;
                Some((u32::try_from(window).ok()?, false))
            }
            Some(_) => None,
            None => Some((self.desk.handle_at(at.x as i32, at.y as i32, finger)?, true)),
        }
    }

    /// A mouse button goes down. The pill stays only when it is on the pill
    /// or on a handle.
    pub fn presses_handle(&mut self, button: u32, at: Point<f64, Logical>, time: InputTime) {
        let held = self.held_at(at, false);
        if held.is_none() {
            self.desk.keep_pill(None);
        }
        self.hands.press = held.filter(|_| button == LEFT).map(|(window, keeps)| Press {
            window,
            from: at,
            keeps,
        });
        if self.hands.press.as_ref().is_some_and(|press| press.keeps) {
            self.leave_all(at, time);
        }
    }

    /// The pointer is here with the button down: far enough from where it
    /// was pressed, the window comes along.
    pub fn pulls_handle(&mut self, at: Point<f64, Logical>, time: InputTime) {
        let far = |press: &mut Press| (at.x - press.from.x).hypot(at.y - press.from.y) > STILL;
        let Some(press) = self.hands.press.take_if(far) else {
            return;
        };
        // What was pressed on the pill is not chosen any more.
        self.clocks.used = None;
        self.desk.keep_pill(None);
        let (pointer, serial) = (self.mouse.clone(), smithay::utils::SERIAL_COUNTER.next_serial());
        pointer.unset_grab(self, serial, time);
        let drag = self.desk.hold_by_bar(press.window, press.from.into(), (0, 0));
        self.hold_window(drag, at, time);
    }

    /// The button comes up. Whether it was on a handle all the time.
    pub fn leaves_handle(&mut self, button: u32, state: ButtonState) -> bool {
        if button != LEFT || state != ButtonState::Released {
            return false;
        }
        let press = self.hands.press.take().filter(|press| press.keeps);
        if let Some(press) = &press {
            self.desk.keep_pill(Some(press.window));
            self.dirty = true;
        }
        press.is_some()
    }

    /// A finger comes down. Whether it is on a handle.
    pub fn touches_handle(&mut self, finger: TouchSlot, at: Point<f64, Logical>, time: InputTime) -> bool {
        self.hands.touched = None;
        let held = self.held_at(at, true).filter(|_| self.hands.glass.is_one());
        let Some((window, keeps)) = held else {
            self.desk.keep_pill(None);
            return false;
        };
        self.hands.rim = Some((Rest::new(finger, at, time), window, (0, 0)));
        self.hands.touched = keeps.then_some(window);
        keeps
    }

    /// The finger leaves. One that stayed on a handle keeps the pill.
    pub fn untouches_handle(&mut self) {
        let window = self.hands.touched.take().filter(|_| self.hands.rim.is_some());
        if window.is_some() {
            self.desk.keep_pill(window);
            self.dirty = true;
        }
    }
}
