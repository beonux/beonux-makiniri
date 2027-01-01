// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The handle at the top of each window. A press on it opens the pill at
//! once, and the pill stays until something is chosen or a person presses
//! elsewhere or types. A press that moves takes the window along, from the handle and
//! from anywhere on the pill. The program below hears nothing of either.

use crate::{noted::place, rest::Rest, windows::root, wm::Wm};
use smithay::{
    backend::input::{ButtonState, InputTime, TouchSlot},
    utils::{Logical, Point},
    wayland::shell::wlr_layer::Layer,
};
use std::{
    fs::{DirBuilder, File},
    os::unix::fs::DirBuilderExt,
    path::Path,
    time::{Duration, Instant},
};

/// The left button, as the kernel numbers it.
const LEFT: u32 = 0x110;
/// How far a pointer goes before it drags: a hand is never quite still.
const STILL: f64 = 5.0;
/// Until when a press where the pill has just come was not meant for it: as one half of a double click, or on its way
/// to the window below.
const DOUBLE: Duration = Duration::from_millis(400);
/// How far apart the two presses of a double click, or of a double tap, are.
const APART: f64 = 21.0;

/// The mouse button that is down on a handle, or on the pill.
pub struct Press {
    window: u32,
    from: Point<f64, Logical>,
    /// On the handle: letting go of it there keeps the pill.
    keeps: bool,
}

/// Whether this is the first time ever, and note that it was. When it cannot
/// be noted it does not count, or it would come at every start.
fn is_first(file: &Path) -> bool {
    let folder = file.parent().unwrap_or(file);
    let made = DirBuilder::new().recursive(true).mode(0o700).create(folder);
    made.and_then(|()| File::create_new(file)).is_ok()
}

impl Wm {
    /// Show once, on the first window that a person opens, what can be done
    /// with a window. A question or a greeting floats, and is not meant.
    pub fn shows_first(&mut self, window: u32) {
        if self.setup.first_pill && place("pill-shown").is_some_and(|file| is_first(&file)) {
            self.desk.show_first_pill(window);
        }
    }

    /// What is held here: the window, and whether by its handle and not by
    /// its pill.
    #[allow(clippy::cast_possible_truncation)] // a screen's units fit an i32
    fn held_at(&self, at: Point<f64, Logical>, finger: bool) -> Option<(u32, bool)> {
        if self.locked.state.hides() {
            return None;
        }
        if let Some(bar) = self.top_bar_at(at) {
            return (bar == crate::pill::NAME)
                .then(|| u32::try_from(self.desk.pill()?.window).ok())
                .flatten()
                .map(|w| (w, false));
        }
        Some((self.desk.handle_at(at.x as i32, at.y as i32, finger)?, true))
    }

    fn top_bar_at(&self, at: Point<f64, Logical>) -> Option<String> {
        let bar = self.under(at).and_then(|(s, _)| self.layer_of(&root(&s)))?;
        matches!(bar.layer(), Layer::Overlay | Layer::Top).then(|| bar.namespace().to_owned())
    }

    /// Whether this is the second press of a double click on a handle, or one
    /// that came just after the pill. The pill lies there by now, and nobody
    /// chose the word that happens to be under the pointer.
    /// One that lit the dark screens is none either.
    pub fn is_second_press(&mut self, at: Point<f64, Logical>) -> bool {
        let again = self.hands.opened.take();
        let again =
            again.is_some_and(|(when, from)| when.elapsed() < DOUBLE && (at.x - from.x).hypot(at.y - from.y) < APART);
        again || self.is_blind()
    }

    /// Whether nobody hears of this button: it came down at once after another press or in the dark, or is let go after that.
    pub fn is_unheard(&mut self, button: u32, is_down: bool) -> bool {
        if !is_down {
            return crate::input::is_taken(&mut self.hands.unheard, &button);
        }
        let unheard = self.is_second_press(self.mouse.current_location());
        self.hands.unheard.extend(unheard.then_some(button));
        unheard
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

    /// The pointer is here: the handle that it is on shows it.
    pub fn points_at_handle(&mut self, at: Point<f64, Logical>) {
        let on = self.held_at(at, false).filter(|(_, is_handle)| *is_handle);
        self.dirty |= self.desk.point_at_handle(on.map(|(window, _)| window));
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
            self.hands.opened = Some((Instant::now(), press.from));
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
            self.hands.opened = Some((Instant::now(), self.clocks.finger.into()));
            self.dirty = true;
        }
    }
}
