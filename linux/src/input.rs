// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The keyboard, the pointer, and who gets them.

use crate::{plain, wm::Wm};
use makiniri_desk::{
    Way,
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
        keyboard::{FilterResult, Keysym, KeysymHandle, ModifiersState, keysyms, xkb},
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

/// Keys that are ours and not the program's.
enum Pressed {
    /// Another session, by its number.
    Console(u32),
    /// What the pill of a window offers.
    Offer(u32, &'static str),
    /// What the config file says of it, and whether it goes on.
    Does(Does, bool),
    /// A way through the overview.
    See(Way),
    /// Nothing more: it was let go.
    LetGo,
}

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
    events.insert_source(
        LibinputInputBackend::new(devices.clone()),
        |event, (), wm| match event {
            InputEvent::DeviceAdded { device } => wm.plugged_in(device),
            InputEvent::DeviceRemoved { device } => {
                wm.pads.retain(|pad| *pad != device);
                wm.boards.retain(|board| *board != device);
            }
            event => wm.input(event),
        },
    )?;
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

impl Wm {
    /// Where the pointer is.
    pub fn pointer(&self) -> (f64, f64) {
        self.seat
            .get_pointer()
            .map_or((0.0, 0.0), |p| p.current_location().into())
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
            let _ = pad.config_tap_set_enabled(self.setup.tap);
            let _ = pad.config_scroll_set_natural_scroll_enabled(self.setup.natural);
        }
    }

    fn input<B: InputBackend>(&mut self, event: InputEvent<B>) {
        self.touched();
        match event {
            InputEvent::Keyboard { event } => self.key::<B>(&event),
            InputEvent::PointerMotion { event } => {
                self.pushed(event.delta(), event.delta_unaccel(), event.time());
            }
            InputEvent::PointerMotionAbsolute { event } => {
                if let Some([x, y, w, h]) = self.desk.screens().first().map(|s| s.area) {
                    let at = event.position_transformed((w, h).into()) + Point::from((x, y)).to_f64();
                    self.moved(at, event.time());
                }
            }
            InputEvent::PointerButton { event } => self.button::<B>(&event),
            InputEvent::PointerAxis { event } => self.scrolled::<B>(&event),
            other => self.fingers(other),
        }
    }

    fn key<B: InputBackend>(&mut self, event: &B::KeyboardKeyEvent) {
        let Some(keyboard) = self.seat.get_keyboard() else {
            return;
        };
        self.held.take().into_iter().for_each(|t| self.events.remove(t));
        let (serial, down) = (SERIAL_COUNTER.next_serial(), event.state() == KeyState::Pressed);
        let pressed = keyboard.input(
            self,
            event.key_code(),
            event.state(),
            serial,
            event.time(),
            |wm, held, key| wm.meant(*held, &key, down),
        );
        self.super_key(keyboard.modifier_state().logo);
        if self.bar_with_keys().is_some() {
            self.shell_used = Some(Instant::now());
        }
        if down && pressed.is_some() {
            self.ours.push(event.key_code());
        }
        match pressed {
            Some(Pressed::Console(n)) => {
                if let Err(why) = self.session.change_vt(n.cast_signed()) {
                    eprintln!("makiniri: no other session: {why}");
                }
            }
            Some(Pressed::Offer(id, name)) => self.choose(id, name),
            Some(Pressed::Does(does, goes_on)) => {
                self.carry(&does);
                if goes_on {
                    self.hold_key(does);
                }
            }
            Some(Pressed::See(way)) => {
                self.dirty = true;
                self.desk.steer(way);
            }
            Some(Pressed::LetGo) | None => {}
        }
    }

    /// Whether this key is for us, and what it does.
    fn meant(&mut self, held: ModifiersState, key: &KeysymHandle<'_>, down: bool) -> FilterResult<Pressed> {
        if let Some(at) = self.ours.iter().position(|k| *k == key.raw_code()) {
            if !down {
                self.ours.swap_remove(at);
            }
            return FilterResult::Intercept(Pressed::LetGo);
        }
        if !down {
            return FilterResult::Forward;
        }
        let letter = key.raw_latin_sym_or_raw_current_sym().and_then(Keysym::key_char);
        if held.logo
            && held.alt
            && !self.locked.state.hides()
            && let Some((id, name)) = letter.and_then(|l| self.desk.offer_for(l))
        {
            return FilterResult::Intercept(Pressed::Offer(id, name));
        }
        // Ctrl, Alt and a function key: another session, even when locked.
        let first = keysyms::KEY_XF86Switch_VT_1;
        if let Some(n @ ..12) = key.modified_sym().raw().checked_sub(first) {
            return FilterResult::Intercept(Pressed::Console(n + 1));
        }
        let held = Held {
            ctrl: held.ctrl,
            alt: held.alt,
            shift: held.shift,
            logo: held.logo,
        };
        let name = xkb::keysym_get_name(key.raw_latin_sym_or_raw_current_sym().unwrap_or(key.modified_sym()));
        if let Some(way) = self.in_overview(held, &name) {
            return FilterResult::Intercept(Pressed::See(way));
        }
        match self.setup.does(held, &name, self.locked.state.hides()) {
            Some(does) => {
                let goes_on = self.setup.repeats(held, &name);
                FilterResult::Intercept(Pressed::Does(does.clone(), goes_on))
            }
            None => FilterResult::Forward,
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
        let Some(pointer) = self.seat.get_pointer() else { return };
        let areas: Vec<_> = self.desk.screens().iter().map(|s| s.area).collect();
        let location = plain::on_screen(&areas, at.x, at.y).into();
        if self.dragged(location, time) {
            return;
        }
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
    fn tell_place(&mut self, under: Option<Under>, location: Point<f64, Logical>, time: InputTime) {
        let Some(pointer) = self.seat.get_pointer() else { return };
        self.clocks.below.clone_from(&under);
        let serial = SERIAL_COUNTER.next_serial();
        pointer.motion(self, under, &MotionEvent { location, serial, time });
        pointer.frame(self);
    }

    /// Windows came, left or glide below a pointer that rests: without this
    /// a click would go to what was there before.
    pub fn look_below(&mut self) {
        let Some(pointer) = self.seat.get_pointer() else { return };
        let location = pointer.current_location();
        let under = self.under(location);
        if under != self.clocks.below && !pointer.is_grabbed() && self.drag.is_none() {
            self.tell_place(under, location, InputTime::now());
        }
    }

    fn button<B: InputBackend>(&mut self, event: &B::PointerButtonEvent) {
        let Some(pointer) = self.seat.get_pointer() else { return };
        if event.state() == ButtonState::Pressed && !pointer.is_grabbed() {
            self.clicked(pointer.current_location());
            self.grip(event.button_code(), pointer.current_location(), event.time());
        }
        self.note_pill(pointer.current_location());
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
        if event.state() == ButtonState::Released && self.drag.take().is_some() {
            self.desk.let_go();
            self.give_focus();
            self.moved(pointer.current_location(), time); // it is over a program again
        }
    }

    /// What a key without others does in the overview, unless a program
    /// that lies over it, such as a search, reads the keys.
    fn in_overview(&self, held: Held, key: &str) -> Option<Way> {
        if held != Held::default() || !self.desk.in_overview() || self.locked.state.hides() {
            return None;
        }
        let way = match key {
            "Escape" => Way::Leave,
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
        if under.is_none() && self.desk.in_overview() {
            #[allow(clippy::cast_possible_truncation)] // a screen's units fit an i32
            self.desk.pick(at.x as i32, at.y as i32);
            self.dirty = true;
            return self.give_focus();
        }
        let Some((surface, _)) = under else { return };
        let mut root = surface;
        while let Some(parent) = smithay::wayland::compositor::get_parent(&root) {
            root = parent;
        }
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
                #[allow(clippy::cast_possible_truncation)] // a screen's units fit an i32
                self.desk.use_screen_at(at.x as i32, at.y as i32);
            }
        }
        self.dirty = true;
        self.give_focus();
    }

    #[allow(clippy::cast_possible_truncation)] // a wheel's steps fit an i32
    fn scrolled<B: InputBackend>(&mut self, event: &B::PointerAxisEvent) {
        let Some(pointer) = self.seat.get_pointer() else { return };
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
        #[allow(clippy::cast_possible_truncation)] // a screen's units fit an i32
        let screen = self.desk.screen_at(at.x as i32, at.y as i32);
        let output = self.outputs().get(screen)?.clone();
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
            map.layers_on(layer).rev().find_map(|l| {
                let place = map.layer_geometry(l)?.loc + corner;
                let (surface, p) = l.surface_under(at - place.to_f64(), WindowSurfaceType::ALL)?;
                Some((surface, (p + place).to_f64()))
            })
        };
        let window = || {
            self.windows_on(&output)
                .into_iter()
                .rev()
                .find_map(|(id, [x, y, _, _])| {
                    let window = self.windows.get(&id)?;
                    let place = Point::from((x, y)) - window.geometry().loc;
                    let (surface, p) = window.surface_under(at - place.to_f64(), WindowSurfaceType::ALL)?;
                    Some((surface, (p + place).to_f64()))
                })
        };
        let front = bar(Layer::Overlay).or_else(|| bar(Layer::Top).filter(|_| !self.is_full(&output)));
        if self.desk.in_overview() {
            return front;
        }
        front
            .or_else(window)
            .or_else(|| bar(Layer::Bottom))
            .or_else(|| bar(Layer::Background))
    }

    /// The keyboard goes to the lock, else to a bar that takes it, else to
    /// the window with the focus.
    pub fn give_focus(&mut self) {
        let Some(keyboard) = self.seat.get_keyboard() else {
            return;
        };
        let locked = self.locked.state.hides();
        let to = if locked {
            let outputs = self.outputs();
            outputs
                .iter()
                .find_map(|o| self.lock_surface(o))
                .map(|s| s.wl_surface().clone())
        } else {
            self.bar_with_keys().or_else(|| {
                if self.desk.in_overview() {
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
