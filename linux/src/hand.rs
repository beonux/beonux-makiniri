// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What keys do here, and a letter pressed with Super, handed to the app as
//! one with Control.

use crate::wm::Wm;
use makiniri_desk::{
    Way,
    hand::{self, After},
    setup::{Does, Held},
};
use makiniri_ipc::{Action, used};
use smithay::{
    backend::input::{InputTime, KeyState},
    input::keyboard::{FilterResult, KeyboardTarget, Keycode, Keysym, KeysymHandle, ModifiersState, keysyms, xkb},
    reexports::wayland_server::DisplayHandle,
    utils::SERIAL_COUNTER,
    wayland::keyboard_shortcuts_inhibit::{
        KeyboardShortcutsInhibitHandler, KeyboardShortcutsInhibitState, KeyboardShortcutsInhibitor,
        KeyboardShortcutsInhibitorSeat,
    },
};

/// Keys whose way up is ours to watch.
pub struct Ours {
    /// Those that did something here. No app hears of them.
    pub keys: Vec<Keycode>,
    /// The one that an app got with other keys held than the person holds.
    lent: Option<Keycode>,
    /// Those that wait for a launcher.
    pub early: Option<crate::early::Early>,
    all: KeyboardShortcutsInhibitState,
}

impl Ours {
    /// Let programs ask for every key.
    pub fn new(display: &DisplayHandle) -> Self {
        Self {
            keys: Vec::new(),
            lent: None,
            early: None,
            all: KeyboardShortcutsInhibitState::new::<Wm>(display),
        }
    }
}

// The places of the first eight modifiers are the same in every keymap.
const SHIFT: u32 = 1;
const CONTROL: u32 = 1 << 2;
const ALT: u32 = 1 << 3;
const LOGO: u32 = 1 << 6;

/// The same state with these keys held in place of the real ones.
fn instead(real: ModifiersState, held: Held) -> ModifiersState {
    let bits = [
        (held.shift, SHIFT),
        (held.ctrl, CONTROL),
        (held.alt, ALT),
        (held.logo, LOGO),
    ];
    let on = bits.into_iter().filter(|(on, _)| *on).map(|(_, bit)| bit);
    let mut state = ModifiersState {
        ctrl: held.ctrl,
        alt: held.alt,
        shift: held.shift,
        logo: held.logo,
        ..real
    };
    // Any others, such as the one for a third letter on a key, stay.
    let others = real.serialized.depressed & 0xFF & !(SHIFT | CONTROL | ALT | LOGO);
    state.serialized.depressed = others | on.sum::<u32>();
    state
}

/// Keys that are ours and not the program's.
pub enum Pressed {
    /// Another session, by its number.
    Console(u32),
    /// What the pill of a window offers.
    Offer(u32, &'static str),
    /// What the config file says of it, and what follows.
    Does(Does, After),
    /// A way through the overview.
    See(Way),
    /// The app gets it, as if these were held.
    Hand(Held),
    /// Nothing more: it was let go, or it is bound to nothing.
    LetGo,
}

/// The letter on this key, whatever else is held.
fn letter_of(key: &KeysymHandle<'_>) -> Option<char> {
    key.raw_latin_sym_or_raw_current_sym().and_then(Keysym::key_char)
}

/// What is held, in our own words.
fn held_of(held: ModifiersState) -> Held {
    Held {
        ctrl: held.ctrl,
        alt: held.alt,
        shift: held.shift,
        logo: held.logo,
    }
}

impl Wm {
    /// Whether this key is for us, and what it does.
    pub fn meant(&mut self, held: ModifiersState, key: &KeysymHandle<'_>, down: bool) -> FilterResult<Pressed> {
        if let Some(at) = self.ours.keys.iter().position(|k| *k == key.raw_code()) {
            if !down {
                self.ours.keys.swap_remove(at);
            }
            return FilterResult::Intercept(Pressed::LetGo);
        }
        if !down {
            return FilterResult::Forward;
        }
        self.meant_down(held, key)
    }

    fn meant_down(&mut self, held: ModifiersState, key: &KeysymHandle<'_>) -> FilterResult<Pressed> {
        // Before all else: no app may keep a person from stopping an agent.
        if key.modified_sym() == Keysym::Escape && held.logo && held.alt && self.stops_agent() {
            return FilterResult::Intercept(Pressed::LetGo);
        }
        let raw = self.wants_all_keys();
        if let Some((id, name)) = letter_of(key).filter(|_| !raw).and_then(|l| self.offer_at(held, l)) {
            return FilterResult::Intercept(Pressed::Offer(id, name));
        }
        // Ctrl, Alt and a function key: another session, even when locked.
        if let Some(n @ ..12) = key.modified_sym().raw().checked_sub(keysyms::KEY_XF86Switch_VT_1) {
            return FilterResult::Intercept(Pressed::Console(n + 1));
        }
        let name = name_of(key.raw_latin_sym_or_raw_current_sym().unwrap_or(key.modified_sym()));
        self.chosen(held_of(held), key, name, raw)
    }

    /// What this name of a key does with what is held. `raw` is an app that takes every key.
    fn chosen(&mut self, held: Held, key: &KeysymHandle<'_>, name: String, raw: bool) -> FilterResult<Pressed> {
        let code = key.raw_code().raw();
        if !key.modified_sym().is_modifier_key() && self.is_unseen(held, code, &name, raw) {
            return FilterResult::Intercept(Pressed::LetGo);
        }
        if raw && !(held.ctrl && held.alt && name == "Delete") {
            return FilterResult::Forward;
        }
        if let Some(way) = self.in_overview(held, &name) {
            return FilterResult::Intercept(Pressed::See(way));
        }
        let name = self.name_at(held, code, name);
        self.bound(held, key, &name)
    }

    /// What the settings file says to this key, and what an app hears when it says nothing.
    fn bound(&mut self, held: Held, key: &KeysymHandle<'_>, name: &str) -> FilterResult<Pressed> {
        match self.setup.does(held, name, self.locked.state.hides()) {
            Some(does) => {
                let does = Pressed::Does(does.clone(), self.setup.after(held, name));
                self.tell_keys(held, name);
                FilterResult::Intercept(does)
            }
            None => match self.lent_as(held, letter_of(key)) {
                Some(instead) => {
                    self.tell_keys(held, name);
                    FilterResult::Intercept(Pressed::Hand(instead))
                }
                None if self.is_lost(held, key.modified_sym()) => FilterResult::Intercept(Pressed::LetGo),
                None if self.is_part(held, key.modified_sym()) => FilterResult::Intercept(Pressed::LetGo),
                None => self.goes_on(key.modified_sym()),
            },
        }
    }

    /// The window or workspace that this letter names, with Super and Alt. With Ctrl or Shift as well it is another
    /// key, of the settings file.
    fn offer_at(&self, held: ModifiersState, letter: char) -> Option<(u32, &'static str)> {
        let chord = held.logo && held.alt && !held.ctrl && !held.shift;
        let seen = !self.is_blind() && !self.locked.state.hides();
        (chord && seen).then(|| self.desk.offer_for(letter)).flatten()
    }

    /// Whether this key comes before a person can see what it would do. Then it does only what the lock screen also
    /// allows, such as a louder sound: no app hears of it, and it closes no window.
    fn is_unseen(&self, held: Held, code: u32, name: &str, raw: bool) -> bool {
        let name = hand::place(code).filter(|_| hand::is_number(code)).unwrap_or(name);
        self.is_blind() && (raw || self.setup.does(held, name, true).is_none())
    }

    /// The app gets this key. Who types is done with the pill.
    fn goes_on(&mut self, key: Keysym) -> FilterResult<Pressed> {
        if key.key_char().is_some() {
            // Nothing is drawn anew for a letter when there was none.
            self.dirty |= self.desk.keep_pill(None);
        }
        FilterResult::Forward
    }

    /// Whether nobody hears of this key: see `hand::is_lost`. Super itself,
    /// Alt and the others that are held go on.
    fn is_lost(&self, held: Held, key: Keysym) -> bool {
        self.setup.keyboard.hands && !key.is_modifier_key() && hand::is_lost(held, &self.app_in_use())
    }

    /// Whether this key is a part of a letter that two keys write. With
    /// Control, Alt or Super it is a shortcut of the app.
    fn is_part(&mut self, held: Held, key: Keysym) -> bool {
        !(held.ctrl || held.alt || held.logo) && self.composes(key)
    }

    /// The shell shows for a moment which shortcut was used, on the screen in
    /// use, so it hears of it when the work is done (`settle`). It hears of
    /// those with Super, or with Control and Alt, and of nothing that is
    /// typed; and of none on a locked screen.
    fn tell_keys(&mut self, held: Held, name: &str) {
        if (held.logo || held.ctrl && held.alt) && !self.locked.state.hides() {
            let line = used(&hand::name_of(held, name), self.setup.title(held, name));
            self.shell.signs.push(line);
        }
    }

    /// What this key is called in the config file: by what it says, or by its
    /// place when that is a number or when what it says does nothing.
    fn name_at(&self, held: Held, code: u32, name: String) -> String {
        let locked = self.locked.state.hides();
        let does = |name: &str| self.setup.does(held, name, locked).is_some();
        let place = hand::place(code).filter(|p| does(p) && (hand::is_number(code) || !does(&name)));
        place.map_or(name, str::to_owned)
    }

    /// What the app is to hear in place of Super, when the person wants that.
    fn lent_as(&self, held: Held, letter: Option<char>) -> Option<Held> {
        let wanted = self.setup.keyboard.hands && held.logo && !self.locked.state.hides();
        letter
            .filter(|_| wanted)
            .and_then(|l| hand::for_app(held, l, &self.app_in_use()))
    }

    /// Whether the app in use gets every key, as it asked: a screen of another
    /// computer, or a page of Settings that waits for new keys. Control, Alt
    /// and Delete stays ours, so nobody is locked in.
    fn wants_all_keys(&self) -> bool {
        let focus = self.keyboard.current_focus();
        let asked = focus.and_then(|s| self.seat.keyboard_shortcuts_inhibitor_for_surface(&s));
        !self.locked.state.hides() && asked.is_some_and(|a| a.is_active())
    }

    /// Do what a key asks.
    pub fn carry(&mut self, does: &Does) {
        self.dirty = true;
        match does {
            Does::Start(words) => {
                self.programs.start(words);
            }
            Does::Command(words) => {
                let words: Vec<&str> = words.iter().map(String::as_str).collect();
                // At the end of the strip there is no next column: no fault.
                let _ = self.desk.command(&words);
            }
            Does::Away => {
                if let Some(id) = self.desk.focused() {
                    self.desk.put_away(id);
                }
            }
            other => {
                if let Some(action) = does_action(other)
                    && let Ok(Some(effect)) = self.desk.act(&action)
                {
                    self.carry_out(&effect);
                }
            }
        }
    }

    /// The app that has the keyboard; empty for the shell.
    pub fn app_in_use(&self) -> String {
        let focus = self.keyboard.current_focus();
        let id = focus.and_then(|surface| self.window_of(&surface));
        let top = id.and_then(|id| self.windows.get(&id)?.toplevel().cloned());
        top.map(|top| self.told(&top).app).unwrap_or_default()
    }

    /// Press this key in the app as if these were held.
    pub fn lend(&mut self, key: Keycode, held: Held, time: InputTime) {
        let keyboard = self.keyboard.clone();
        self.tell_held(instead(keyboard.modifier_state(), held));
        let serial = SERIAL_COUNTER.next_serial();
        keyboard.input_forward(self, key, KeyState::Pressed, serial, time, false);
        self.ours.lent = Some(key);
    }

    /// A key came up. After the one we lent, the app hears what is really held.
    pub fn take_back(&mut self, key: Keycode) {
        if self.ours.lent == Some(key) {
            self.ours.lent = None;
            self.tell_held(self.keyboard.modifier_state());
        }
    }

    pub fn tell_held(&mut self, state: ModifiersState) {
        let focus = self.keyboard.current_focus();
        if let Some(surface) = focus {
            let seat = self.seat.clone();
            surface.modifiers(&seat, self, state, SERIAL_COUNTER.next_serial());
        }
    }
}

fn does_action(does: &Does) -> Option<Action> {
    Some(match does {
        Does::Close => Action::CloseWindow(None),
        Does::Full => Action::Full(None),
        Does::Float => Action::Float(None),
        Does::Overview => Action::Overview(None),
        Does::App => Action::ShowApp(None),
        Does::Aside => Action::ShowDesktop,
        Does::Quit => Action::Quit,
        Does::Start(_) | Does::Command(_) | Does::Away => return None,
    })
}

impl KeyboardShortcutsInhibitHandler for Wm {
    fn keyboard_shortcuts_inhibit_state(&mut self) -> &mut KeyboardShortcutsInhibitState {
        &mut self.ours.all
    }

    fn new_inhibitor(&mut self, inhibitor: KeyboardShortcutsInhibitor) {
        inhibitor.activate();
    }
}

/// The name of a key, as config files write it.
fn name_of(key: Keysym) -> String {
    hand::common(&xkb::keysym_get_name(key)).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_without_a_matching_action_return_none() {
        assert!(does_action(&Does::Away).is_none());
        assert!(does_action(&Does::Command(vec!["focus-left".into()])).is_none());
        assert!(does_action(&Does::Start(vec!["foot".into()])).is_none());
        assert_eq!(does_action(&Does::Quit), Some(Action::Quit));
    }

    #[test]
    fn a_key_has_the_name_that_config_files_use() {
        for name in [
            "Page_Up",
            "Page_Down",
            "Home",
            "End",
            "Up",
            "Down",
            "Left",
            "Right",
            "Return",
            "Escape",
            "Delete",
            "Tab",
            "Print",
            "space",
            "minus",
            "equal",
            "backslash",
            "bracketleft",
            "bracketright",
            "XF86AudioPlay",
            "XF86AudioRaiseVolume",
            "XF86MonBrightnessUp",
        ] {
            assert_eq!(name_of(xkb::keysym_from_name(name, xkb::KEYSYM_NO_FLAGS)), name);
        }
    }

    #[test]
    fn only_the_four_keys_change() {
        let mut real = ModifiersState {
            logo: true,
            caps_lock: true,
            ..ModifiersState::default()
        };
        real.serialized.depressed = LOGO | 1 << 7 | 1 << 12;
        real.serialized.locked = 2;
        let held = Held {
            ctrl: true,
            alt: false,
            shift: true,
            logo: false,
        };
        let state = instead(real, held);
        assert_eq!(state.serialized.depressed, SHIFT | CONTROL | 1 << 7);
        assert_eq!((state.serialized.locked, state.caps_lock), (2, true));
        assert_eq!(
            (state.ctrl, state.shift, state.logo, state.alt),
            (true, true, false, false)
        );
    }
}
