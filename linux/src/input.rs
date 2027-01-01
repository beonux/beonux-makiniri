// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The keyboard, the pointer, and who gets them.

use crate::kept::kept;
use crate::{hand::Pressed, plain, wm::Wm};
use makiniri_desk::{
    Way,
    hand::After,
    setup::{Does, Held},
};
use makiniri_ipc::Action;
use smithay::{
    backend::{
        input::{
            AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, InputBackend, InputEvent, InputTime, KeyState,
            KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent, PointerMotionEvent,
        },
        libinput::{LibinputInputBackend, LibinputSessionInterface},
        session::{Event as SessionEvent, Session, libseat::LibSeatSession},
    },
    input::{
        keyboard::Keycode,
        pointer::{AxisFrame, ButtonEvent, MotionEvent},
    },
    reexports::{
        calloop::{
            LoopHandle,
            timer::{TimeoutAction, Timer},
        },
        input::{Device, DeviceCapability, Libinput},
        wayland_server::protocol::wl_surface::WlSurface,
    },
    utils::{Logical, Point, SERIAL_COUNTER},
};
use std::{
    error::Error,
    time::{Duration, Instant},
};

/// A surface, and where its corner is.
pub type Under = (WlSurface, Point<f64, Logical>);

/// Take the seat: its devices, and word of when another session has it.
pub fn start(events: &LoopHandle<'static, Wm>) -> Result<LibSeatSession, Box<dyn Error>> {
    let (session, notifier) = LibSeatSession::new()?;
    let mut devices = Libinput::new_with_udev(LibinputSessionInterface::from(session.clone()));
    devices
        .udev_assign_seat(&session.seat())
        .map_err(|()| "no input devices on this seat")?;
    register_input(events, devices.clone())?;
    register_session(events, notifier, devices)?;
    Ok(session)
}

fn register_input(events: &LoopHandle<'static, Wm>, devices: Libinput) -> Result<(), Box<dyn Error>> {
    let plugged = LibinputInputBackend::new(devices);
    events.insert_source(plugged, |event, (), wm| match event {
        InputEvent::DeviceAdded { device } => wm.plugged_in(device),
        InputEvent::DeviceRemoved { device } => wm.unplugged(&device),
        event => wm.input(event),
    })?;
    Ok(())
}

fn register_session(
    events: &LoopHandle<'static, Wm>,
    notifier: smithay::backend::session::libseat::LibSeatSessionNotifier,
    mut devices: Libinput,
) -> Result<(), Box<dyn Error>> {
    events.insert_source(notifier, move |event, (), wm| match event {
        SessionEvent::PauseSession => {
            devices.suspend();
            wm.pause();
        }
        SessionEvent::ActivateSession => {
            let _ = devices.resume();
            wm.resume();
        }
    })?;
    Ok(())
}

/// How long after the screens were lit nobody can see yet what is under the hand.
const UNSEEN: Duration = Duration::from_millis(500);

/// Keys handled directly in overview mode.
const OVERVIEW_KEYS: &[(&str, Way)] = &[
    ("Return", Way::Go),
    ("KP_Enter", Way::Go),
    ("Left", Way::Left),
    ("Right", Way::Right),
    ("Up", Way::Up),
    ("Down", Way::Down),
];

/// Takes this one out of a list, and says whether it was there.
pub fn is_taken<T: PartialEq>(from: &mut Vec<T>, one: &T) -> bool {
    let at = from.iter().position(|other| other == one);
    at.map(|at| from.swap_remove(at)).is_some()
}

impl Wm {
    /// Where the pointer is.
    pub fn pointer(&self) -> (f64, f64) {
        self.mouse.current_location().into()
    }

    fn plugged_in(&mut self, device: Device) {
        self.board_joined(device.clone());
        if device.has_capability(DeviceCapability::Touch) && self.seat.get_touch().is_none() {
            self.seat.add_touch();
        }
        if device.config_tap_finger_count() > 0 {
            self.pads.push(device);
            self.set_pads();
        }
    }

    fn unplugged(&mut self, device: &Device) {
        self.pads.retain(|pad| pad != device);
        self.boards.retain(|board| board != device);
    }

    /// Every touchpad does what the config file says.
    pub fn set_pads(&mut self) {
        for pad in &mut self.pads {
            let _ = pad.config_tap_set_enabled(self.setup.touchpad.tap);
            let _ = pad.config_scroll_set_natural_scroll_enabled(self.setup.touchpad.natural);
        }
    }

    /// A person is here. No app hears of what lights the dark screens, and only a shortcut that the
    /// lock screen also allows works. On a locked screen a password may begin in the dark, and no app is there.
    fn person_used<B: InputBackend>(&mut self, event: &InputEvent<B>) {
        self.touched();
        self.person_is_here();
        // The key that sent the screens to sleep still has to come up.
        let ends = match event {
            InputEvent::Keyboard { event } => event.state() == KeyState::Released,
            InputEvent::PointerButton { event } => event.state() == ButtonState::Released,
            _ => false,
        };
        if !ends && self.wake_screens() {
            self.hands.lit = Some(Instant::now());
        }
    }

    /// Whether the screens were dark until now. A hand on a mouse moves it a little before it clicks.
    pub fn is_blind(&self) -> bool {
        !self.locked.state.hides() && self.hands.lit.is_some_and(|lit| lit.elapsed() < UNSEEN)
    }

    fn input<B: InputBackend>(&mut self, event: InputEvent<B>) {
        self.person_used(&event);
        match event {
            InputEvent::Keyboard { event } => self.keyboard_event::<B>(&event),
            InputEvent::PointerMotion { event } => {
                self.with_finger(false);
                self.pushed(event.delta(), event.delta_unaccel(), event.time());
            }
            InputEvent::PointerMotionAbsolute { event } => self.pointer_abs::<B>(&event),
            InputEvent::PointerButton { event } => self.button::<B>(&event),
            InputEvent::PointerAxis { event } => self.turned::<B>(&event),
            other => self.fingers(other),
        }
    }

    fn keyboard_event<B: InputBackend>(&mut self, event: &B::KeyboardKeyEvent) {
        self.with_finger(false);
        let (key, state, time) = (event.key_code(), event.state(), event.time());
        self.note_agent_key(key, state);
        if !self.is_early(key, state, time) {
            self.key(key, state, time);
        }
    }

    fn pointer_abs<B: InputBackend>(&mut self, event: &B::PointerMotionAbsoluteEvent) {
        if let Some([x, y, w, h]) = self.desk.screens().first().map(|s| s.area) {
            let at = event.position_transformed((w, h).into()) + Point::from((x, y)).to_f64();
            self.moved(at, event.time());
        }
    }

    /// A key goes down or up.
    pub fn key(&mut self, code: Keycode, state: KeyState, time: InputTime) {
        let keyboard = self.keyboard.clone();
        self.held.take().into_iter().for_each(|t| self.events.remove(t));
        let (serial, down) = (SERIAL_COUNTER.next_serial(), state == KeyState::Pressed);
        let pressed = keyboard.input(self, code, state, serial, time, |wm, held, key| {
            wm.meant(*held, &key, down)
        });
        self.super_key(keyboard.modifier_state().logo);
        self.typed(down, pressed.is_none());
        self.shell_used = self.bar_with_keys().map(|_| Instant::now()).or(self.shell_used);
        if let Some(Pressed::Hand(held)) = pressed {
            return self.lend(code, held, time);
        }
        if !down {
            self.take_back(code);
        }
        if down && pressed.is_some() {
            self.ours.keys.push(code);
        }
        if let Some(pressed) = pressed {
            self.handle_pressed(pressed);
        }
    }

    fn handle_pressed(&mut self, pressed: Pressed) {
        match pressed {
            Pressed::Console(n) => {
                kept(self.session.change_vt(n.cast_signed()), "no other session");
            }
            Pressed::Offer(id, name) => self.choose(id, name),
            Pressed::Does(does, after) => {
                self.carry(&does);
                match after {
                    After::Again => self.hold_key(does),
                    After::Typing => self.wait_for_launcher(),
                    After::Nothing => {}
                }
            }
            Pressed::See(way) => {
                self.dirty = true;
                self.desk.steer(way);
            }
            Pressed::LetGo | Pressed::Hand(_) => {}
        }
    }

    /// Do it again and again until the next key, up or down. The lock ends
    /// it, and so does another session.
    fn hold_key(&mut self, does: Does) {
        let keys = &self.setup.keyboard;
        let (Ok(delay), Ok(rate @ 1..)) = (u64::try_from(keys.delay), u64::try_from(keys.rate)) else {
            return;
        };
        let locked = self.locked.state.hides();
        let first = Timer::from_duration(Duration::from_millis(delay));
        let added = self.events.insert_source(first, move |_, (), wm| {
            if wm.locked.state.hides() != locked || wm.card.as_ref().is_none_or(|c| !c.active) {
                wm.held = None;
                return TimeoutAction::Drop;
            }
            wm.carry(&does);
            TimeoutAction::ToDuration(Duration::from_millis(1000 / rate))
        });
        self.held = added.ok();
    }

    /// Do what the pill of a window offers, chosen by its keys.
    fn choose(&mut self, id: u32, name: &str) {
        let action = Action::WindowAction {
            id: id.into(),
            name: name.into(),
        };
        self.dirty = true;
        if let Ok(Some(effect)) = self.desk.act(&action) {
            self.carry_out(&effect);
        }
    }

    pub fn moved(&mut self, at: Point<f64, Logical>, time: InputTime) {
        let pointer = self.mouse.clone();
        self.hands.no_arrow = false;
        let areas: Vec<_> = self.desk.screens().iter().map(|s| s.area).collect();
        let location = plain::on_screen(&areas, at.x, at.y).into();
        self.pulls_handle(location, time);
        self.points_at_handle(location);
        if self.dragged(location, time) {
            return;
        }
        self.near_corner(location);
        let under = self.under(location);
        self.near_edge(location, under.as_ref().map(|(surface, _)| surface), false);
        let held = pointer.is_grabbed();
        self.tell_place(under, location, time);
        if held && !pointer.is_grabbed() {
            // The move only ended a menu; what is below hears of it now.
            return self.moved(at, time);
        }
        self.start_hold();
        self.dirty = true;
    }

    /// The program below hears where the pointer is.
    pub fn tell_place(&mut self, under: Option<Under>, location: Point<f64, Logical>, time: InputTime) {
        let pointer = self.mouse.clone();
        self.clocks.below.clone_from(&under);
        let serial = SERIAL_COUNTER.next_serial();
        pointer.motion(self, under, &MotionEvent { location, serial, time });
        pointer.frame(self);
    }

    /// Windows came, left or glide below a pointer that rests: without this
    /// a click would go to what was there before.
    pub fn look_below(&mut self) {
        let pointer = self.mouse.clone();
        let location = pointer.current_location();
        let under = self.under(location);
        if under != self.clocks.below && !pointer.is_grabbed() && self.drag.is_none() {
            self.tell_place(under, location, InputTime::now());
        }
    }

    fn button<B: InputBackend>(&mut self, event: &B::PointerButtonEvent) {
        let (code, state, time) = (event.button_code(), event.state(), event.time());
        let is_down = state == ButtonState::Pressed;
        if self.is_unheard(code, is_down) {
            return;
        }
        let pointer = self.mouse.clone();
        let at = pointer.current_location();
        self.before_button(&pointer, code, at, time, is_down);
        self.send_button(&pointer, code, state, time);
        self.after_button(code, state, at, time, is_down);
    }

    fn before_button(
        &mut self,
        pointer: &smithay::input::pointer::PointerHandle<Self>,
        code: u32,
        at: Point<f64, Logical>,
        time: InputTime,
        is_down: bool,
    ) {
        if is_down && !pointer.is_grabbed() {
            self.comes_down(code, at, time);
        }
        self.note_press(at, is_down);
        if !is_down {
            self.end_typing();
        }
    }

    fn after_button(&mut self, code: u32, state: ButtonState, at: Point<f64, Logical>, time: InputTime, is_down: bool) {
        if self.leaves_handle(code, state) {
            self.moved(at, time); // it is over a program again
        }
        if !is_down {
            self.end_drag(time);
        }
    }

    fn send_button(
        &mut self,
        pointer: &smithay::input::pointer::PointerHandle<Self>,
        button: u32,
        state: ButtonState,
        time: InputTime,
    ) {
        let serial = SERIAL_COUNTER.next_serial();
        pointer.button(
            self,
            &ButtonEvent {
                button,
                state,
                serial,
                time,
            },
        );
        pointer.frame(self);
    }

    /// A press that no menu or program holds already.
    fn comes_down(&mut self, button: u32, at: Point<f64, Logical>, time: InputTime) {
        self.clicked(at);
        self.presses_handle(button, at, time);
        self.grip(button, at, time);
    }

    /// The mouse lets go of the window that it moved.
    fn end_drag(&mut self, time: InputTime) {
        if self.drag.take().is_some() {
            self.desk.let_go();
            self.give_focus();
            self.moved(self.mouse.current_location(), time); // it is over a program again
        }
    }

    /// What a key without others does in the overview, unless a program
    /// that lies over it, such as a search, reads the keys.
    pub fn in_overview(&self, held: Held, key: &str) -> Option<Way> {
        let sees = self.desk.in_overview() || self.desk.is_aside();
        if held != Held::default() || !sees || self.locked.state.hides() || self.bar_with_keys().is_some() {
            return None;
        }
        if key == "Escape" {
            return Some(Way::Leave);
        }
        if self.desk.is_aside() {
            return None;
        }
        OVERVIEW_KEYS.iter().find(|(name, _)| *name == key).map(|(_, way)| *way)
    }

    fn turned<B: InputBackend>(&mut self, event: &B::PointerAxisEvent) {
        if !self.is_blind() {
            self.scrolled::<B>(event);
        }
    }

    /// The app below hears of the wheel or of two fingers.
    fn scrolled<B: InputBackend>(&mut self, event: &B::PointerAxisEvent) {
        let pointer = self.mouse.clone();
        let mut frame = AxisFrame::new(event.time()).source(event.source());
        for axis in [Axis::Horizontal, Axis::Vertical] {
            frame = apply_axis::<B>(frame, event, axis);
        }
        pointer.axis(self, frame);
        pointer.frame(self);
    }
}

#[allow(clippy::cast_possible_truncation)] // a wheel's steps fit an i32
fn apply_axis<B: InputBackend>(frame: AxisFrame, event: &B::PointerAxisEvent, axis: Axis) -> AxisFrame {
    let steps = event.amount_v120(axis);
    let amount = event.amount(axis).or_else(|| steps.map(|s| s * 15.0 / 120.0));
    match amount {
        Some(amount) if amount != 0.0 => set_axis_value::<B>(frame, event, axis, amount, steps),
        Some(_) if event.source() == AxisSource::Finger => frame.stop(axis),
        _ => frame,
    }
}

#[allow(clippy::cast_possible_truncation)] // a wheel's steps fit an i32
fn set_axis_value<B: InputBackend>(
    frame: AxisFrame,
    event: &B::PointerAxisEvent,
    axis: Axis,
    amount: f64,
    steps: Option<f64>,
) -> AxisFrame {
    let frame = frame
        .relative_direction(axis, event.relative_direction(axis))
        .value(axis, amount);
    match steps {
        Some(steps) => frame.v120(axis, steps as i32),
        None => frame,
    }
}
