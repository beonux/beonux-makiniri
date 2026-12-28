// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fingers on the screen itself. A finger uses a window as a click does,
//! and the program under it hears of every finger. One that rests at the
//! top edge of a window shows its pill.

use crate::{plain, windows::close_menus, wm::Wm};
use smithay::{
    backend::input::{AbsolutePositionEvent, Event, InputBackend, InputEvent, TouchEvent},
    input::touch::{DownEvent, MotionEvent, UpEvent},
    utils::{Logical, Point, SERIAL_COUNTER},
    wayland::compositor::get_parent,
};

impl Wm {
    /// Fingers that touch the screen, move on it and leave it.
    pub fn on_glass<B: InputBackend>(&mut self, event: InputEvent<B>) {
        match event {
            InputEvent::TouchDown { event } => self.finger_down::<B>(&event),
            InputEvent::TouchMotion { event } => self.finger_moves::<B>(&event),
            InputEvent::TouchUp { event } => self.finger_up::<B>(&event),
            InputEvent::TouchFrame { .. } => {
                if let Some(touch) = self.seat.get_touch() {
                    touch.frame(self);
                }
            }
            InputEvent::TouchCancel { .. } => {
                if let Some(touch) = self.seat.get_touch() {
                    touch.cancel(self);
                }
            }
            _ => {}
        }
    }

    /// Where on the desktop a finger is. The glass belongs to the built-in
    /// screen, and it does not turn when the picture does.
    fn place<B: InputBackend>(&self, event: &impl AbsolutePositionEvent<B>) -> Option<Point<f64, Logical>> {
        let names: Vec<_> = self.desk.screens().iter().map(|s| s.name.as_str()).collect();
        let screen = &self.desk.screens()[plain::with_glass(&names)?];
        let output = self.outputs().into_iter().find(|o| o.name() == screen.name)?;
        let ([x, y, w, h], turn) = (screen.area, output.current_transform());
        let glass = turn.invert().transform_size((w, h).into());
        let at = turn.transform_point_in(event.position_transformed(glass), &glass.to_f64());
        Some(at + Point::from((x, y)).to_f64())
    }

    fn finger_down<B: InputBackend>(&mut self, event: &B::TouchDownEvent) {
        let (Some(touch), Some(location)) = (self.seat.get_touch(), self.place::<B>(event)) else {
            return;
        };
        self.clocks.finger = location.into();
        let mut under = self.under(location);
        let mut root = under.as_ref().map(|(surface, _)| surface.clone());
        while let Some(parent) = root.as_ref().and_then(get_parent) {
            root = Some(parent);
        }
        let in_menu = root.is_some_and(|root| self.popups.find_popup(&root).is_some());
        if !in_menu {
            if self.seat.get_keyboard().is_some_and(|k| k.is_grabbed()) {
                // As with a click beside a menu: it closes, and that is all.
                close_menus(self);
                under = None;
            } else {
                self.clicked(location);
            }
        }
        self.near_edge(location, under.as_ref().map(|(surface, _)| surface), true);
        self.note_pill(location);
        let down = DownEvent {
            slot: event.slot(),
            location,
            serial: SERIAL_COUNTER.next_serial(),
            time: event.time(),
        };
        touch.down(self, under, &down);
        self.dirty = true;
    }

    fn finger_moves<B: InputBackend>(&mut self, event: &B::TouchMotionEvent) {
        let (Some(touch), Some(location)) = (self.seat.get_touch(), self.place::<B>(event)) else {
            return;
        };
        self.clocks.finger = location.into();
        let under = self.under(location);
        self.near_edge(location, under.as_ref().map(|(surface, _)| surface), true);
        let motion = MotionEvent {
            slot: event.slot(),
            location,
            time: event.time(),
        };
        touch.motion(self, under, &motion);
        self.dirty = true;
    }

    fn finger_up<B: InputBackend>(&mut self, event: &B::TouchUpEvent) {
        let Some(touch) = self.seat.get_touch() else { return };
        self.lifted();
        self.note_pill(self.clocks.finger.into());
        let up = UpEvent {
            slot: event.slot(),
            serial: SERIAL_COUNTER.next_serial(),
            time: event.time(),
        };
        touch.up(self, &up);
        self.dirty = true;
    }
}
