// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The keyboard, the pointer, and who gets them.

use crate::kept::kept;
use crate::{bars::in_front, hand::Pressed, plain, wm::Wm};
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
    desktop::{WindowSurfaceType, layer_map_for_output},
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
    wayland::shell::wlr_layer::Layer,
};
use std::{
    error::Error,
    time::{Duration, Instant},
};

/// A surface, and where its corner is.
/// A surface, and where its corner is.
pub type Under = (WlSurface, Point<f64, Logical>);

/// Take the seat: its devices, and word of when another session has it.
pub fn start(events: &LoopHandle<'static, Wm>) -> Result<LibSeatSession, Box<dyn Error>> {
    let (session, notifier) = LibSeatSession::new()?;
    let mut devices = Libinput::new_with_udev(LibinputSessionInterface::from(session.clone()));
    devices
        .udev_assign_seat(&session.seat())
        .map_err(|()| "no input devices on this seat")?;
    let plugged = LibinputInputBackend::new(devices.clone());
    events.insert_source(plugged, |event, (), wm| match event {
        InputEvent::DeviceAdded { device } => wm.plugged_in(device),
        InputEvent::DeviceRemoved { device } => {
            wm.pads.retain(|pad| *pad != device);
            wm.boards.retain(|board| *board != device);
        }
        event => wm.input(event),
    })?;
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
    Ok(session)
}

/// How long after the screens were lit nobody can see yet what is under the hand.
const UNSEEN: Duration = Duration::from_millis(500);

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
            InputEvent::Keyboard { event } => {
                self.with_finger(false);
                let (key, state, time) = (event.key_code(), event.state(), event.time());
                self.note_agent_key(key, state);
                if !self.is_early(key, state, time) {
                    self.key(key, state, time);
                }
            }
            InputEvent::PointerMotion { event } => {
                self.with_finger(false);
                self.pushed(event.delta(), event.delta_unaccel(), event.time());
            }
            InputEvent::PointerMotionAbsolute { event } => {
                if let Some([x, y, w, h]) = self.desk.screens().first().map(|s| s.area) {
                    let at = event.position_transformed((w, h).into()) + Point::from((x, y)).to_f64();
                    self.moved(at, event.time());
                }
            }
            InputEvent::PointerButton { event } => self.button::<B>(&event),
            InputEvent::PointerAxis { event } => self.turned::<B>(&event),
            other => self.fingers(other),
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
        match pressed {
            Some(Pressed::Console(n)) => {
                kept(self.session.change_vt(n.cast_signed()), "no other session");
            }
            Some(Pressed::Offer(id, name)) => self.choose(id, name),
            Some(Pressed::Does(does, after)) => {
                self.carry(&does);
                match after {
                    After::Again => self.hold_key(does),
                    After::Typing => self.wait_for_launcher(),
                    After::Nothing => {}
                }
            }
            Some(Pressed::See(way)) => {
                self.dirty = true;
                self.desk.steer(way);
            }
            Some(Pressed::LetGo | Pressed::Hand(_)) | None => {}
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
        let pointer = self.mouse.clone();
        let is_down = event.state() == ButtonState::Pressed;
        if self.is_unheard(event.button_code(), is_down) {
            return;
        }
        if is_down && !pointer.is_grabbed() {
            self.comes_down(event.button_code(), pointer.current_location(), event.time());
        }
        self.note_press(pointer.current_location(), is_down);
        if !is_down {
            self.end_typing();
        }
        let (serial, time) = (SERIAL_COUNTER.next_serial(), event.time());
        pointer.button(
            self,
            &ButtonEvent {
                button: event.button_code(),
                state: event.state(),
                serial,
                time,
            },
        );
        pointer.frame(self);
        if self.leaves_handle(event.button_code(), event.state()) {
            self.moved(pointer.current_location(), time); // it is over a program again
        }
        if !is_down {
            self.end_drag(time);
        }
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
        if held != Held::default() || !sees || self.locked.state.hides() {
            return None;
        }
        let way = match key {
            "Escape" => Way::Leave,
            _ if self.desk.is_aside() => return None,
            "Return" | "KP_Enter" => Way::Go,
            "Left" => Way::Left,
            "Right" => Way::Right,
            "Up" => Way::Up,
            "Down" => Way::Down,
            _ => return None,
        };
        self.bar_with_keys().is_none().then_some(way)
    }

    /// A click gives the focus, unless the screen is locked.
    pub fn clicked(&mut self, at: Point<f64, Logical>) {
        if self.locked.state.hides() {
            return;
        }
        let under = self.under(at);
        #[allow(clippy::cast_possible_truncation)] // a screen's units fit an i32
        let (x, y) = (at.x as i32, at.y as i32);
        if self.desk.is_piece(x, y) {
            self.desk.set_aside(false);
            self.dirty = true;
            return self.give_focus();
        }
        if under.is_none() && self.desk.in_overview() {
            self.desk.pick(x, y);
            self.dirty = true;
            return self.give_focus();
        }
        let Some((surface, _)) = under else { return };
        let root = crate::windows::root(&surface);
        if let Some(id) = self.window_of(&root) {
            self.bar = None;
            self.desk.focus(id);
        } else {
            self.shell_used = Some(Instant::now());
            // A menu that takes no keys leaves them where they are: a
            // program that loses them during a click drops the click.
            if self.takes_keys(&root) {
                self.bar = Some(root);
            } else if self.gives_keys_back(&root) {
                self.bar = None;
                self.desk.use_screen_at(x, y);
            }
        }
        self.dirty = true;
        self.give_focus();
    }

    fn turned<B: InputBackend>(&mut self, event: &B::PointerAxisEvent) {
        if !self.is_blind() {
            self.scrolled::<B>(event);
        }
    }

    /// The app below hears of the wheel or of two fingers.
    #[allow(clippy::cast_possible_truncation)] // a wheel's steps fit an i32
    fn scrolled<B: InputBackend>(&mut self, event: &B::PointerAxisEvent) {
        let pointer = self.mouse.clone();
        let mut frame = AxisFrame::new(event.time()).source(event.source());
        for axis in [Axis::Horizontal, Axis::Vertical] {
            let steps = event.amount_v120(axis);
            let amount = event.amount(axis).or(steps.map(|s| s * 15.0 / 120.0));
            match amount {
                Some(amount) if amount != 0.0 => {
                    frame = frame
                        .relative_direction(axis, event.relative_direction(axis))
                        .value(axis, amount);
                    if let Some(steps) = steps {
                        frame = frame.v120(axis, steps as i32);
                    }
                }
                Some(_) if event.source() == AxisSource::Finger => frame = frame.stop(axis),
                _ => {}
            }
        }
        pointer.axis(self, frame);
        pointer.frame(self);
    }

    /// The surface at a point, front to back. While the screen is locked,
    /// only the lock's.
    pub fn under(&self, at: Point<f64, Logical>) -> Option<Under> {
        let output = self.output_at(at.into())?;
        let corner = output.current_location();
        if self.locked.state.hides() {
            let surface = self.lock_surface(&output)?.wl_surface();
            let from = at - corner.to_f64();
            let kind = WindowSurfaceType::ALL;
            let found = smithay::desktop::utils::under_from_surface_tree(surface, from, (0, 0), kind);
            return found.map(|(s, p)| (s, (p + corner).to_f64()));
        }
        let bar = |layer| {
            let map = layer_map_for_output(&output);
            in_front(&map, layer).into_iter().find_map(|l| {
                let place = map.layer_geometry(&l)?.loc + corner;
                let (surface, p) = l.surface_under(at - place.to_f64(), WindowSurfaceType::ALL)?;
                Some((surface, (p + place).to_f64()))
            })
        };
        let window = |kind| {
            self.windows_on(&output)
                .into_iter()
                .rev()
                .find_map(|(id, [x, y, _, _])| {
                    let window = self.windows.get(&id)?;
                    let place = Point::from((x, y)) - window.geometry().loc;
                    let (surface, p) = window.surface_under(at - place.to_f64(), kind)?;
                    Some((surface, (p + place).to_f64()))
                })
        };
        let front = bar(Layer::Overlay).or_else(|| bar(Layer::Top).filter(|_| !self.is_full(&output)));
        if self.desk.in_overview() {
            return front;
        }
        if self.desk.is_aside() {
            return front.or_else(|| bar(Layer::Bottom)).or_else(|| bar(Layer::Background));
        }
        front
            .or_else(|| window(WindowSurfaceType::POPUP | WindowSurfaceType::SUBSURFACE))
            .or_else(|| window(WindowSurfaceType::ALL))
            .or_else(|| bar(Layer::Bottom))
            .or_else(|| bar(Layer::Background))
    }

    /// A shortcut or a new window takes the keys out of a panel. A window that
    /// closes behind one does not: the next letter is meant for the panel.
    fn leave_panel(&mut self) {
        let has = self.desk.focused();
        let had = std::mem::replace(&mut self.had_focus, has);
        if has.is_some() && has != had && had.is_none_or(|id| self.windows.contains_key(&id)) {
            self.bar = None;
        }
    }

    /// The keyboard goes to the lock, else to a bar that takes it, else to
    /// the window with the focus.
    pub fn give_focus(&mut self) {
        self.leave_panel();
        let keyboard = self.keyboard.clone();
        let locked = self.locked.state.hides();
        let to = if locked {
            let outputs = self.outputs();
            outputs
                .iter()
                .find_map(|o| self.lock_surface(o))
                .map(|s| s.wl_surface().clone())
        } else {
            self.bar_with_keys().or_else(|| {
                if self.desk.in_overview() || self.desk.is_aside() {
                    return None;
                }
                let window = self.windows.get(&self.desk.focused()?)?;
                Some(window.toplevel()?.wl_surface().clone())
            })
        };
        // An open menu keeps the keys whatever is said here. One that was closed
        // must hear it: it would give the next key to the window below it, and
        // that may be the first letter of a password.
        if keyboard.current_focus() != to || keyboard.is_grabbed() {
            keyboard.set_focus(self, to, SERIAL_COUNTER.next_serial());
        }
    }
}
