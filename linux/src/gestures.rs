// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fingers on a touchpad. Three or four that move together are for the
//! desk; two that pinch, and fingers that rest, are for the program under
//! the pointer, which may make a map larger or stop a page that rolls.

use crate::wm::Wm;
use makiniri_desk::{Glass, Swipe};
use makiniri_ipc::Action;
use smithay::{
    backend::input::{
        Event, GestureBeginEvent, GestureEndEvent, GesturePinchUpdateEvent as _, GestureSwipeUpdateEvent as _,
        InputBackend, InputEvent, TouchSlot,
    },
    input::pointer::{
        GestureHoldBeginEvent, GestureHoldEndEvent, GesturePinchBeginEvent, GesturePinchEndEvent,
        GesturePinchUpdateEvent,
    },
    utils::SERIAL_COUNTER,
};

/// Fingers that move together.
#[derive(Default)]
pub struct Hands {
    /// Over the touchpad.
    pad: Option<Swipe>,
    /// On the screen itself.
    pub glass: Glass,
    /// The finger that drags a window.
    pub drags: Option<TouchSlot>,
    /// The finger on the rim of a window: once it moves, it holds these edges.
    pub rim: Option<(crate::rest::Rest, u32, makiniri_desk::Edges)>,
    /// The mouse button that is down on a handle or on the pill.
    pub press: Option<crate::handle::Press>,
    /// The window whose handle a finger is on.
    pub touched: Option<u32>,
    /// When and where the pill last came under a hand: by a press on a handle, or because the pointer rested. A press
    /// at once was not meant for it.
    pub opened: Option<(std::time::Instant, smithay::utils::Point<f64, smithay::utils::Logical>)>,
    /// The mouse buttons that are down for such a press, which nobody hears.
    pub unheard: Vec<u32>,
    /// When a person lit the dark screens.
    pub lit: Option<std::time::Instant>,
    /// The fingers that came down in the dark, until they are up.
    pub wakers: Vec<TouchSlot>,
    /// A finger was last on the screen, and no mouse moved since: nobody looks for the arrow.
    pub no_arrow: bool,
    /// The one finger that came down and has not moved.
    pub tap: Option<crate::rest::Rest>,
    /// The finger that may ask for a menu.
    pub rests: Option<crate::rest::Rest>,
    /// An accent that waits for its letter.
    pub accents: crate::accents::Accents,
    /// At the keyboard on the screen.
    pub typing: crate::typing::Typing,
}

impl Wm {
    /// Whatever fingers do that is not pointing, clicking or scrolling.
    pub fn fingers<B: InputBackend>(&mut self, event: InputEvent<B>) {
        match event {
            InputEvent::GestureSwipeBegin { event } => {
                self.hands.pad =
                    Swipe::begin(event.fingers()).filter(|_| !self.locked.state.hides() && !self.is_blind());
            }
            InputEvent::GestureSwipeUpdate { event } => self.swiped(event.delta().into()),
            InputEvent::GestureSwipeEnd { .. } => self.hands.pad = None,
            other @ (InputEvent::TouchDown { .. }
            | InputEvent::TouchMotion { .. }
            | InputEvent::TouchUp { .. }
            | InputEvent::TouchFrame { .. }
            | InputEvent::TouchCancel { .. }) => self.on_glass(other),
            other => self.pinched(other),
        }
    }

    fn swiped(&mut self, by: (f64, f64)) {
        let action = self.hands.pad.as_mut().and_then(|swipe| swipe.moved(by));
        self.asked_by_hand(action);
    }

    /// What three or four fingers want, on the touchpad or on the glass.
    pub fn asked_by_hand(&mut self, action: Option<Action>) {
        if let Some(action) = action.filter(|_| !self.locked.state.hides()) {
            // At the last window or workspace there is nowhere to go.
            let _ = self.desk.act(&action);
            self.give_focus();
            self.dirty = true;
        }
    }

    fn pinched<B: InputBackend>(&mut self, event: InputEvent<B>) {
        let pointer = self.mouse.clone();
        let serial = SERIAL_COUNTER.next_serial();
        match event {
            InputEvent::GesturePinchBegin { event } => {
                let ev = GesturePinchBeginEvent {
                    serial,
                    time: event.time(),
                    fingers: event.fingers(),
                };
                pointer.gesture_pinch_begin(self, &ev);
            }
            InputEvent::GesturePinchUpdate { event } => {
                let ev = GesturePinchUpdateEvent {
                    time: event.time(),
                    delta: event.delta(),
                    scale: event.scale(),
                    rotation: event.rotation(),
                };
                pointer.gesture_pinch_update(self, &ev);
            }
            InputEvent::GesturePinchEnd { event } => {
                let ev = GesturePinchEndEvent {
                    serial,
                    time: event.time(),
                    cancelled: event.cancelled(),
                };
                pointer.gesture_pinch_end(self, &ev);
            }
            other => self.held_gesture(&pointer, serial, other),
        }
    }

    fn held_gesture<B: InputBackend>(
        &mut self,
        pointer: &smithay::input::pointer::PointerHandle<Self>,
        serial: smithay::utils::Serial,
        event: InputEvent<B>,
    ) {
        match event {
            InputEvent::GestureHoldBegin { event } => {
                let ev = GestureHoldBeginEvent {
                    serial,
                    time: event.time(),
                    fingers: event.fingers(),
                };
                pointer.gesture_hold_begin(self, &ev);
            }
            InputEvent::GestureHoldEnd { event } => {
                let ev = GestureHoldEndEvent {
                    serial,
                    time: event.time(),
                    cancelled: event.cancelled(),
                };
                pointer.gesture_hold_end(self, &ev);
            }
            _ => {}
        }
    }
}
