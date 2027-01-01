// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fingers on the screen itself. A finger uses a window as a click does,
//! and the program under it hears of every finger. One that rests at the
//! top edge of a window shows its pill, and one that rests on a part of the
//! shell its menu. Three or four are the desk's.

use crate::input::is_taken;
use crate::{
    plain,
    rest::Rest,
    windows::{close_menus, root},
    wm::Wm,
};
use smithay::{
    backend::input::{AbsolutePositionEvent, Event, InputBackend, InputEvent, InputTime, TouchEvent},
    input::touch::{DownEvent, MotionEvent, UpEvent},
    utils::{Logical, Point, SERIAL_COUNTER},
};

impl Wm {
    /// Fingers that touch the screen, move on it and leave it.
    pub fn on_glass<B: InputBackend>(&mut self, event: InputEvent<B>) {
        if self.is_waker::<B>(&event) {
            return;
        }
        match event {
            InputEvent::TouchDown { event } => self.finger_down::<B>(&event),
            InputEvent::TouchMotion { event } => self.finger_moves::<B>(&event),
            InputEvent::TouchUp { event } => self.finger_up::<B>(&event),
            InputEvent::TouchFrame { .. } => {
                if let Some(touch) = self.seat.get_touch() {
                    touch.frame(self);
                }
            }
            // What is left is TouchCancel: a palm, not a finger.
            _ => {
                self.hands.wakers.clear();
                self.finger_lets_go();
                self.no_fingers(InputTime::now());
            }
        }
    }

    /// Whether this is a finger that came down in the dark: nobody else hears
    /// of it until it is up.
    fn is_waker<B: InputBackend>(&mut self, event: &InputEvent<B>) -> bool {
        match event {
            InputEvent::TouchDown { event } => {
                self.hands.no_arrow = true;
                let blind = self.is_blind();
                self.hands.wakers.extend(blind.then(|| event.slot()));
                blind
            }
            InputEvent::TouchMotion { event } => self.hands.wakers.contains(&event.slot()),
            InputEvent::TouchUp { event } => is_taken(&mut self.hands.wakers, &event.slot()),
            _ => false,
        }
    }

    /// Where on the desktop a finger is. The glass belongs to the built-in
    /// screen, and it does not turn when the picture does.
    fn place<B: InputBackend>(&self, event: &impl AbsolutePositionEvent<B>) -> Option<Point<f64, Logical>> {
        let names: Vec<_> = self.desk.screens().iter().map(|s| s.name.as_str()).collect();
        let at = plain::with_glass(&names)?;
        let (screen, output) = (&self.desk.screens()[at], self.output_of(at)?);
        let ([x, y, w, h], turn) = (screen.area, output.current_transform());
        let glass = turn.invert().transform_size((w, h).into());
        let at = turn.transform_point_in(event.position_transformed(glass), &glass.to_f64());
        Some(at + Point::from((x, y)).to_f64())
    }

    fn finger_down<B: InputBackend>(&mut self, event: &B::TouchDownEvent) {
        self.with_finger(true);
        let place = self.place::<B>(event);
        let (Some(touch), Some(location)) = (self.seat.get_touch(), place) else {
            return;
        };
        if self.third_finger(i32::from(event.slot()), location) {
            self.no_fingers(event.time());
        }
        if self.hands.glass.is_ours() || self.hands.drags.is_some() {
            return;
        }
        let under = self.begin_finger(event.slot(), location, event.time());
        self.note_press(location, true);
        let down = DownEvent {
            slot: event.slot(),
            location,
            serial: SERIAL_COUNTER.next_serial(),
            time: event.time(),
        };
        touch.down(self, under, &down);
        self.dirty = true;
    }

    fn begin_finger(
        &mut self,
        slot: smithay::backend::input::TouchSlot,
        location: Point<f64, Logical>,
        time: InputTime,
    ) -> Option<crate::input::Under> {
        let one = self.hands.glass.is_one();
        self.hands.rests = (one && self.is_for_menus(location)).then(|| Rest::new(slot, location, time));
        self.hands.tap = one.then(|| Rest::new(slot, location, time));
        self.hands.rim = self.rim_under(slot, location, time);
        self.clocks.finger = location.into();
        let again = self.is_second_press(location);
        let on_handle = self.touches_handle(slot, location, time) || again;
        let under = self.touch_focus(location);
        self.near_edge(location, under.as_ref().map(|(surface, _)| surface), true);
        under.filter(|_| !on_handle)
    }

    fn touch_focus(&mut self, location: Point<f64, Logical>) -> Option<crate::input::Under> {
        let mut under = self.under(location);
        let in_menu = under
            .as_ref()
            .is_some_and(|(surface, _)| self.popups.find_popup(&root(surface)).is_some());
        if !in_menu {
            if self.keyboard.is_grabbed() {
                // As with a click beside a menu: it closes, and that is all.
                close_menus(self);
                under = None;
            } else {
                self.clicked(location);
            }
        }
        under
    }

    /// The program below hears that its fingers no longer count. Smithay
    /// tells that only of a finger that did something since the last frame,
    /// so each of them moves to where it is.
    pub fn no_fingers(&mut self, time: InputTime) {
        let Some(touch) = self.seat.get_touch() else { return };
        for (finger, at) in self.hands.glass.fingers().to_vec() {
            let (slot, location) = (u32::try_from(finger).ok().into(), at.into());
            let under = self.under(location);
            touch.motion(self, under, &MotionEvent { slot, location, time });
        }
        touch.cancel(self);
    }

    /// Count a finger that came down. Whether the hand is the desk's from now
    /// on: the window in use is then again the one from before its first finger.
    fn third_finger(&mut self, slot: i32, at: Point<f64, Logical>) -> bool {
        let taken = self.hands.glass.down(slot, at.into(), self.desk.focused());
        if taken {
            self.lifted();
            self.finger_lets_go();
            // Not when nothing changed: a focus brings back the windows that are aside.
            let before = self.hands.glass.before();
            if let Some(window) = before.filter(|_| before != self.desk.focused()) {
                self.desk.focus(window);
                self.give_focus();
            }
            self.dirty = true;
        }
        taken
    }

    fn drag_finger(&mut self, slot: smithay::backend::input::TouchSlot, location: Point<f64, Logical>) -> bool {
        let Some(dragged) = self.hands.drags else {
            return false;
        };
        if dragged == slot {
            self.drag_to(location);
        }
        true
    }

    fn drop_broken_rests(&mut self, slot: smithay::backend::input::TouchSlot, location: Point<f64, Logical>) {
        for rest in [&mut self.hands.rests, &mut self.hands.tap] {
            rest.take_if(|rest| !rest.holds(slot, location));
        }
    }

    fn finger_moves<B: InputBackend>(&mut self, event: &B::TouchMotionEvent) {
        let place = self.place::<B>(event);
        let (Some(touch), Some(location)) = (self.seat.get_touch(), place) else {
            return;
        };
        let slot = event.slot();
        let wish = self.hands.glass.moved(i32::from(slot), location.into());
        self.asked_by_hand(wish);
        if self.hands.glass.is_ours() || self.drag_finger(slot, location) {
            return;
        }
        self.clocks.finger = location.into();
        self.drop_broken_rests(slot, location);
        if self.pulls_rim(slot, location, event.time()) {
            return;
        }
        let under = self.under(location);
        self.near_edge(location, under.as_ref().map(|(surface, _)| surface), true);
        let motion = MotionEvent {
            slot,
            location,
            time: event.time(),
        };
        touch.motion(self, under, &motion);
        self.dirty = true;
    }

    fn finger_up<B: InputBackend>(&mut self, event: &B::TouchUpEvent) {
        let Some(touch) = self.seat.get_touch() else { return };
        let finger = i32::from(event.slot());
        if self.hands.glass.is_one() && self.asks_for_menu(event.slot(), event.time()) {
            self.hands.glass.up(finger);
            self.end_typing();
            self.dirty = true;
            return;
        }
        self.untouches_handle();
        self.hands.rim = None;
        if self.hands.glass.up(finger) {
            return;
        }
        if let Some(slot) = self.hands.drags {
            if slot == event.slot() {
                self.finger_lets_go();
            }
            return;
        }
        self.lifted();
        self.end_typing();
        self.tapped();
        self.note_press(self.clocks.finger.into(), false);
        let up = UpEvent {
            slot: event.slot(),
            serial: SERIAL_COUNTER.next_serial(),
            time: event.time(),
        };
        touch.up(self, &up);
        self.dirty = true;
    }
}
