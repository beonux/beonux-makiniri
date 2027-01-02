// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The keyboard on the screen, for a person with no other one at hand. The
//! shell draws it; what its keys say, and that they are pressed, is decided
//! here. Only while a person touches it does it type, and only the program
//! that drew it can ask: another one could write into any window.

use crate::{plain, windows::root, wm::Wm};
use makiniri_desk::hand;
use makiniri_ipc::{failed, keys, text_wanted, touched};
use smithay::{
    backend::input::{InputTime, KeyState},
    input::keyboard::{Keycode, ModifiersState, xkb},
    reexports::{
        wayland_protocols::wp::text_input::zv3::server::zwp_text_input_v3::ZwpTextInputV3,
        wayland_server::{Client, Resource, backend::ObjectId},
    },
    utils::{Logical, Point, SERIAL_COUNTER},
    wayland::text_input::{TextInputActivation, TextInputSeat},
};
use std::time::{Duration, Instant};

/// The name that the shell gives this keyboard.
pub const NAME: &str = "beonux:keyboard";
/// How long after the finger left a key may still be asked for.
const LEFT: Duration = Duration::from_secs(1);
/// The height of a fingertip: a tap this near to the line of the caret means it.
const FINGER: i32 = 44;
const LOCK: u32 = 1 << 1;
const CONTROL: u32 = 1 << 2;
const ALT: u32 = 1 << 3;

/// A key, and what must be held for what it shall say.
#[derive(Clone, Copy)]
pub struct Sign(Keycode, u32);

/// A person at the keyboard on the screen.
#[derive(Default)]
pub struct Typing {
    /// The process that drew it, while it is touched or just was.
    owner: Option<i32>,
    /// When the finger left.
    left: Option<Instant>,
    /// What it came down on: a window, a bar or a menu.
    place: Option<ObjectId>,
    /// A finger was used last, and no key and no mouse.
    touch: bool,
    /// That person is in a field for text.
    text: bool,
    /// When the finger that came down last opened the keyboard, once.
    given: Option<Instant>,
    /// The app in use has such a field in use, touched or not.
    field: bool,
    /// The one that says that it is in use, until it has said all.
    asks: Option<ObjectId>,
    /// The one that said what is written in it, until it has said all.
    kind: Option<ObjectId>,
    /// Where the next letter goes in that window.
    caret: Option<[i32; 4]>,
    /// The same, until the field has said all.
    moves: Option<(ObjectId, [i32; 4])>,
    /// When it moved last, and when a finger tapped beside it.
    moved: Option<Instant>,
    beside: Option<Instant>,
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
        self.owner.is_some() && self.owner == asker && self.is_near()
    }

    /// Whether the finger is on the screen, or just was.
    fn is_near(&self) -> bool {
        self.left.is_none_or(|left| left.elapsed() < LEFT)
    }

    fn wants_keyboard(&mut self, id: &ObjectId, used: bool, guesses: bool) -> bool {
        let said = self.kind.take().as_ref() == Some(id);
        let asks = self.asks.take().as_ref() == Some(id);
        let moves = self.update_caret(id, used);
        if !used {
            return false;
        }
        let new = said && !std::mem::replace(&mut self.field, true);
        new || self.wants_again(asks) || self.wants_after_move(guesses, moves)
    }

    fn wants_again(&self, asks: bool) -> bool {
        asks && self.field && self.is_near() && self.given.is_none()
    }

    fn wants_after_move(&self, guesses: bool, moves: bool) -> bool {
        guesses && moves && self.field && is_fresh(self.beside)
    }

    fn update_caret(&mut self, id: &ObjectId, used: bool) -> bool {
        let caret = self
            .moves
            .take()
            .filter(|(of, _)| used && of == id)
            .map(|(_, place)| place);
        let moves = caret.is_some() && caret != self.caret;
        if moves {
            (self.caret, self.moved) = (caret, Some(Instant::now()));
        }
        moves
    }

    fn tap_means_text(
        &mut self,
        surface: &smithay::reexports::wayland_server::protocol::wl_surface::WlSurface,
        touched: &smithay::reexports::wayland_server::protocol::wl_surface::WlSurface,
        down: f64,
        app: &str,
    ) -> bool {
        let on = self
            .caret
            .is_none_or(|caret| surface == touched && is_on_line(down, caret));
        let means = on || (!hand::is_terminal(app) && is_fresh(self.moved));
        self.beside = (!means).then(Instant::now);
        means
    }
}

/// Whether that was a moment ago.
fn is_fresh(when: Option<Instant>) -> bool {
    when.is_some_and(|when| when.elapsed() < LEFT)
}

/// Whether a tap this far down in a window is on the line of the caret.
fn is_on_line(down: f64, [_, y, _, high]: [i32; 4]) -> bool {
    let line = f64::from(y - FINGER / 2)..f64::from(y.saturating_add(high) + FINGER / 2);
    line.contains(&down)
}

/// What this key says there: a sign, the accent it waits with, or nothing.
/// And whether it waits.
fn says(map: &xkb::Keymap, code: u32, layout: u32, level: u32) -> (String, bool) {
    let [sym] = map.key_get_syms_by_level(Keycode::new(code + 8), layout, level) else {
        return (String::new(), false);
    };
    let sign = xkb::keysym_to_utf8(*sym);
    let sign = sign.trim_end_matches('\0');
    if sign.chars().any(|c| !c.is_control()) {
        return (sign.to_owned(), false);
    }
    let accent = hand::accent(&xkb::keysym_get_name(*sym));
    (accent.unwrap_or_default().to_owned(), accent.is_some())
}

/// What must be held for this level of a key: of the ways to it the shortest,
/// and never with Caps Lock.
fn way(map: &xkb::Keymap, key: Keycode, layout: u32, level: u32) -> Option<u32> {
    let mut masks = [0; 8];
    let count = map.key_get_mods_for_level(key, layout, level, &mut masks);
    let ways = masks.iter().take(count).filter(|m| *m & LOCK == 0);
    ways.min_by_key(|m| m.count_ones()).copied()
}

impl Wm {
    /// A finger, or a button of the mouse, goes down here.
    pub fn note_typing(&mut self, at: Point<f64, Logical>) {
        let under = self.under(at).map(|(surface, _)| root(&surface));
        self.hands.typing.place = under.as_ref().map(Resource::id);
        let keyboard = under.filter(|s| self.layer_of(s).is_some_and(|l| l.namespace() == NAME));
        let owner = keyboard.and_then(|s| s.client());
        let owner = owner.and_then(|client| client.get_credentials(&self.display).ok());
        self.hands.typing.owner = owner.map(|o| o.pid);
        (self.hands.typing.left, self.hands.typing.given) = (None, None);
    }

    /// It goes up again.
    pub fn end_typing(&mut self) {
        self.hands.typing.left = Some(Instant::now());
    }

    /// The shell offers its keyboard while a person uses the screen itself.
    pub fn with_finger(&mut self, on: bool) {
        if std::mem::replace(&mut self.hands.typing.touch, on) != on {
            self.tell_all(&self.touch_used());
            self.with_text(false);
        }
    }

    /// The app in use has a field for text in use now, or no more. One that
    /// was not touched, such as the search of a window that opens, does not
    /// count; one that is touched again does, as its keyboard may be closed.
    pub fn with_text(&mut self, on: bool) {
        let typing = &mut self.hands.typing;
        let on = on && typing.touch && typing.is_near();
        if on || typing.text {
            (typing.text, typing.given) = (on, on.then(Instant::now));
            self.tell_all(&text_wanted(on));
        }
    }

    /// The app in use has no field for text in use any more, or is another one.
    pub fn no_field(&mut self) {
        let typing = &mut self.hands.typing;
        (typing.field, typing.caret, typing.moved, typing.beside) = (false, None, None, None);
        self.hands.accents.reset();
        self.with_text(false);
    }

    /// A program that is in use already has a new field. Smithay tells such a
    /// field that somebody writes only for an input method of another program.
    pub fn greets_field(&mut self, client: &Client) {
        let texts = self.seat.text_input();
        if texts.focus().and_then(|surface| surface.client()).as_ref() == Some(client) {
            texts.enter();
        }
    }

    /// A field says that it is in use. One that is in use already asks for the
    /// keyboard, as GTK does for a finger in a text.
    pub fn hears_use(&mut self, field: &ZwpTextInputV3) {
        self.hands.typing.asks = Some(field.id());
    }

    /// A field says what is written in it.
    pub fn hears_kind(&mut self, field: &ZwpTextInputV3) {
        self.hands.typing.kind = Some(field.id());
    }

    /// And where its next letter goes.
    pub fn hears_caret(&mut self, field: &ZwpTextInputV3, place: [i32; 4]) {
        self.hands.typing.moves = Some((field.id(), place));
    }

    /// It has said all. In use it counts, once: it speaks at every letter.
    /// The finger must have been there, or on a key of ours: a window that is
    /// in use again because a panel closed did not ask for anything.
    pub fn hears_field(&mut self, field: &ZwpTextInputV3) {
        let id = field.id();
        let used = self.is_active_field(field);
        let guesses = !hand::is_terminal(&self.app_in_use());
        let here = self.field_is_touched();
        // It must hear this also when the finger was elsewhere: it keeps what
        // the field said for the next tap.
        let wants = self.hands.typing.wants_keyboard(&id, used, guesses);
        if here && wants {
            self.with_text(true);
        }
    }

    fn is_active_field(&self, field: &ZwpTextInputV3) -> bool {
        let mut used = false;
        self.seat
            .text_input()
            .with_active_text_input(|active, _| used = active == field);
        used
    }

    fn field_is_touched(&self) -> bool {
        let there = self.seat.text_input().focus().map(|surface| root(&surface).id());
        self.hands.typing.owner.is_some() || self.hands.typing.place == there
    }

    /// A finger left without having moved. An app may say only once that a
    /// field is in use, so a touch into its window asks for the keyboard again,
    /// which may be closed: on the line of the caret, or where the caret goes
    /// then. A button beside the field does not. A terminal is such a field,
    /// whatever it says, but ours asks by itself: a tap on what it wrote before
    /// can move its caret and is no wish to write.
    pub fn tapped(&mut self) {
        let Some((at, surface, corner)) = self.hands.tap.take().and_then(|tap| {
            let at = tap.at();
            self.under(at).map(|(s, c)| (at, s, c))
        }) else {
            return;
        };
        let touched = root(&surface);
        let app = self.app_in_use();
        let means = self
            .hands
            .typing
            .tap_means_text(&surface, &touched, at.y - corner.y, &app);
        if self.tap_wants_keyboard(&touched, &app, means) {
            self.with_text(true);
        }
    }

    fn tap_wants_keyboard(
        &self,
        touched: &smithay::reexports::wayland_server::protocol::wl_surface::WlSurface,
        app: &str,
        means: bool,
    ) -> bool {
        let used = self.seat.text_input().focus().map(|surface| root(&surface));
        let window = self.window_of(touched);
        let terminal = hand::is_all_text(app) && window.is_some() && window == self.desk.focused();
        terminal || (means && self.hands.typing.field && used.as_ref() == Some(touched))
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
        let keyboard = self.keyboard.clone();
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
        let used = self.layout();
        let Some((layout, map)) = used else {
            return failed("no keyboard");
        };
        let all = hand::signs().map(|code| (code, (0..4).map(|level| says(map, code, layout, level)).collect()));
        keys(map.layout_get_name(layout), map.num_layouts(), &all.collect::<Vec<_>>())
    }

    /// The key that writes this sign in the layout in use, or that has this
    /// name, whatever is held.
    pub fn sign(&mut self, wanted: &str, named: bool) -> Option<Sign> {
        let sym = keysym_for(wanted, named)?;
        let (layout, map) = self.layout()?;
        find_sign(map, layout, sym)
    }

    /// Press a key in the app in use, and let it go.
    pub fn type_key(&mut self, code: u32, level: u32, ctrl: bool) {
        let key = Keycode::new(code + 8);
        let Some((layout, map)) = self.layout() else { return };
        let way = way(map, key, layout, level).unwrap_or(0);
        let sign = map.key_get_syms_by_level(key, layout, level).first().copied();
        if !ctrl && sign.is_some_and(|sign| self.composes(sign)) {
            return;
        }
        self.press(Sign(key, way), if ctrl { CONTROL } else { 0 });
    }

    /// Press this key as if these were held, and let it go. Our own shortcuts
    /// do not hear of it.
    pub fn press(&mut self, Sign(key, way): Sign, with: u32) {
        let Some((layout, _)) = self.layout() else { return };
        let (keyboard, all) = (self.keyboard.clone(), way | with);
        let mut held = ModifiersState {
            ctrl: all & CONTROL != 0,
            alt: all & ALT != 0,
            shift: all & 1 != 0,
            ..ModifiersState::default()
        };
        held.serialized.depressed = all;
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
        let keyboard = self.keyboard.clone();
        keyboard.with_xkb_state(self, |mut context| context.cycle_next_layout());
    }
}

fn keysym_for(wanted: &str, named: bool) -> Option<xkb::Keysym> {
    Some(match wanted {
        "\n" => xkb::keysyms::KEY_Return.into(),
        "\t" => xkb::keysyms::KEY_Tab.into(),
        name if named => xkb::keysym_from_name(hand::plain_name(name), xkb::KEYSYM_CASE_INSENSITIVE),
        sign => xkb::utf32_to_keysym(sign.chars().next()?.into()),
    })
}

fn find_sign(map: &xkb::Keymap, layout: u32, sym: xkb::Keysym) -> Option<Sign> {
    let (first, last) = (map.min_keycode().raw(), map.max_keycode().raw());
    let all = (0..4).flat_map(|level| (first..=last).map(move |code| (Keycode::new(code), level)));
    all.filter(|(key, level)| map.key_get_syms_by_level(*key, layout, *level) == [sym])
        .find_map(|(key, level)| Some(Sign(key, way(map, key, layout, level)?)))
}

impl TextInputActivation for Wm {
    fn deactivated(&mut self) {
        self.no_field();
    }
}
