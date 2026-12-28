// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The keyboard on the screen, for a person with no other one at hand. The
//! shell draws it; what its keys say, and that they are pressed, is decided
//! here. Only while a person touches it does it type, and only the program
//! that drew it can ask: another one could write into any window.

use crate::{plain, windows::root, wm::Wm};
use makiniri_desk::hand;
use makiniri_ipc::{keys, touched};
use smithay::{
    backend::input::{InputTime, KeyState},
    desktop::{WindowSurfaceType, layer_map_for_output},
    input::keyboard::{Keycode, ModifiersState, xkb},
    reexports::wayland_server::{Resource, protocol::wl_surface::WlSurface},
    utils::{Logical, Point, SERIAL_COUNTER},
};
use std::time::{Duration, Instant};

/// The name that the shell gives this keyboard.
const NAME: &str = "beonux:keyboard";
/// How long after the finger left a key may still be asked for.
const LEFT: Duration = Duration::from_secs(1);
const LOCK: u32 = 1 << 1;
const CONTROL: u32 = 1 << 2;

/// A person at the keyboard on the screen.
#[derive(Default)]
pub struct Typing {
    /// The process that drew it, while it is touched or just was.
    owner: Option<i32>,
    /// When the finger left.
    left: Option<Instant>,
    /// A finger was used last, and no key and no mouse.
    touch: bool,
    /// The layout in use, to read what a key says.
    map: Option<xkb::Keymap>,
}

impl Typing {
    /// The keyboard has another layout now.
    pub fn forget(&mut self) {
        self.map = None;
    }

    /// Whether a person touches the keyboard that this process drew.
    fn by(&self, asker: Option<i32>) -> bool {
        self.owner.is_some() && self.owner == asker && self.left.is_none_or(|left| left.elapsed() < LEFT)
    }
}

/// What this key says there: a sign, the accent it waits with, or nothing.
fn says(map: &xkb::Keymap, code: u32, layout: u32, level: u32) -> String {
    let [sym] = map.key_get_syms_by_level(Keycode::new(code + 8), layout, level) else {
        return String::new();
    };
    let sign = xkb::keysym_to_utf8(*sym);
    let sign = sign.trim_end_matches('\0');
    if sign.chars().any(|c| !c.is_control()) {
        return sign.to_owned();
    }
    hand::accent(&xkb::keysym_get_name(*sym)).unwrap_or_default().to_owned()
}

impl Wm {
    /// A finger, or a button of the mouse, goes down here.
    pub fn note_typing(&mut self, at: Point<f64, Logical>) {
        let under = self.under(at).map(|(surface, _)| root(&surface));
        let owner = under.filter(|s| self.is_keyboard(s)).and_then(|s| s.client());
        let owner = owner.and_then(|client| client.get_credentials(&self.display).ok());
        self.hands.typing.owner = owner.map(|o| o.pid);
        self.hands.typing.left = None;
    }

    /// It goes up again.
    pub fn end_typing(&mut self) {
        self.hands.typing.left = Some(Instant::now());
    }

    fn is_keyboard(&self, surface: &WlSurface) -> bool {
        self.outputs().iter().any(|output| {
            let map = layer_map_for_output(output);
            let layer = map.layer_for_surface(surface, WindowSurfaceType::TOPLEVEL);
            layer.is_some_and(|l| l.namespace() == NAME)
        })
    }

    /// The shell offers its keyboard while a person uses the screen itself.
    pub fn with_finger(&mut self, on: bool) {
        if std::mem::replace(&mut self.hands.typing.touch, on) != on {
            self.tell_all(&self.touch_used());
        }
    }

    /// Which screen a person uses with a finger now.
    pub fn touch_used(&self) -> String {
        let names: Vec<_> = self.desk.screens().iter().map(|s| s.name.as_str()).collect();
        let glass = plain::with_glass(&names).filter(|_| self.hands.typing.touch);
        touched(glass.map(|at| names[at]))
    }

    /// Whether this program may press keys now.
    pub fn may_type(&self, asker: Option<i32>) -> bool {
        self.hands.typing.by(asker)
    }

    /// The layout in use: its number, and what it says.
    fn layout(&mut self) -> Option<(u32, &xkb::Keymap)> {
        let keyboard = self.seat.get_keyboard()?;
        let (active, text) = keyboard.with_xkb_state(self, |context| {
            let xkb = context.xkb().lock().ok()?;
            Some((xkb.active_layout().0, xkb.keymap_as_string()))
        })?;
        let map = &mut self.hands.typing.map;
        if map.is_none() {
            let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
            *map = xkb::Keymap::new_from_string(&context, text, xkb::KEYMAP_FORMAT_TEXT_V1, xkb::COMPILE_NO_FLAGS);
        }
        map.as_ref().map(|map| (active, map))
    }

    /// The answer to a program that wants to draw the keys.
    pub fn tell_signs(&mut self) -> String {
        let Some((layout, map)) = self.layout() else {
            return makiniri_ipc::failed("no keyboard");
        };
        let all = hand::signs().map(|code| (code, (0..4).map(|level| says(map, code, layout, level)).collect()));
        keys(map.layout_get_name(layout), map.num_layouts(), &all.collect::<Vec<_>>())
    }

    /// Press a key in the app in use, and let it go.
    pub fn type_key(&mut self, code: u32, level: u32, ctrl: bool) {
        let key = Keycode::new(code + 8);
        let Some((layout, map)) = self.layout() else { return };
        let mut masks = [0; 8];
        let count = map
            .key_get_mods_for_level(key, layout, level, &mut masks)
            .min(masks.len());
        // Of the ways to this sign the shortest, and never with Caps Lock.
        let ways = masks[..count].iter().filter(|m| *m & LOCK == 0);
        let shift = ways.min_by_key(|m| m.count_ones()).copied().unwrap_or(0);
        let Some(keyboard) = self.seat.get_keyboard() else {
            return;
        };
        let mut held = ModifiersState {
            ctrl,
            shift: shift & 1 != 0,
            ..ModifiersState::default()
        };
        held.serialized.depressed = shift | if ctrl { CONTROL } else { 0 };
        held.serialized.layout_effective = layout;
        self.tell_held(held);
        for state in [KeyState::Pressed, KeyState::Released] {
            let serial = SERIAL_COUNTER.next_serial();
            keyboard.input_forward(self, key, state, serial, InputTime::now(), false);
        }
        self.tell_held(keyboard.modifier_state());
    }

    /// The next of the person's layouts.
    pub fn next_layout(&mut self) {
        if let Some(keyboard) = self.seat.get_keyboard() {
            keyboard.with_xkb_state(self, |mut context| context.cycle_next_layout());
        }
    }
}
