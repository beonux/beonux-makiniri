// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an agent does with the desktop: clicks, the wheel, letters and keys.
//!
//! All of it goes to the window below, never to the shell and never to our
//! own shortcuts, and none of it counts as a person who is there. A place is
//! a pixel of the newest picture. When another window is there now, or the
//! same one moved, nothing is done. Letters go only to the window that the
//! agent has seen in use.
//!
//! Terminals are closed, by what they do and not by their name: a program
//! that holds a terminal could be told to say yes to the agent itself.

use crate::{typing::Sign, windows::root, wm::Wm};
use makiniri_desk::hand;
use makiniri_ipc::{Act, Button, Spot, handled};
use smithay::{
    backend::input::{Axis, AxisSource, ButtonState, InputTime},
    desktop::{PopupKind, find_popup_root_surface},
    input::pointer::{AxisFrame, ButtonEvent},
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Point, SERIAL_COUNTER},
};

/// Our own windows in which a person decides something about the computer.
const PERSONS_ONLY: [&str; 2] = ["org.beonux.settings", "org.beonux.desktopstopped"];
const SHIFT: u32 = 1;
const CONTROL: u32 = 1 << 2;
const ALT: u32 = 1 << 3;

/// A refusal: its word, and why.
pub type No = (&'static str, &'static str);
const CHANGED: No = (
    "changed",
    "something else is there now, or it moved. Take a new picture first",
);
const CLOSED: No = (
    "off_limits",
    "only a person uses this window: a terminal, a password, System Settings or a part of the desktop",
);

/// What the newest picture shows.
#[derive(Debug, Default)]
pub struct Shown {
    pub picture: u64,
    /// The part of the desktop: left, top, width and height.
    pub area: [f64; 4],
    /// The picture in pixels.
    pub size: [u32; 2],
    /// The windows on that screen, the one in front last.
    pub windows: Vec<(u32, [i32; 4])>,
}

impl Shown {
    /// The place on the desktop that this pixel shows: its middle.
    fn place(&self, at: Spot) -> Option<Point<f64, Logical>> {
        let [left, top, wide, high] = self.area;
        let [w, h] = self.size;
        let there = at.picture == self.picture && at.x < w && at.y < h;
        let part = |pixel: u32, of: u32, length: f64| (f64::from(pixel) + 0.5) / f64::from(of) * length;
        there.then(|| (left + part(at.x, w, wide), top + part(at.y, h, high)).into())
    }

    /// Whether this window was at `at`, as it is `now`. A menu may reach
    /// further than its window, which then has to be where it was.
    fn holds(&self, id: u32, now: [i32; 4], at: Point<f64, Logical>) -> bool {
        let front = self.windows.iter().rev().find(|(_, area)| within(*area, at));
        let was = self.windows.contains(&(id, now));
        was && (front.is_some_and(|(there, _)| *there == id) || !within(now, at))
    }
}

fn within([x, y, w, h]: [i32; 4], at: Point<f64, Logical>) -> bool {
    let inside = |v: f64, from: i32, long: i32| v >= f64::from(from) && v < f64::from(from) + f64::from(long);
    inside(at.x, x, w) && inside(at.y, y, h)
}

/// Whether this program has a terminal in its hands, as every terminal and
/// some editors do. One that cannot be read may have.
fn holds_terminal(pid: i32) -> bool {
    let Ok(files) = std::fs::read_dir(format!("/proc/{pid}/fd")) else {
        return true;
    };
    let open = files.flatten().filter_map(|file| std::fs::read_link(file.path()).ok());
    open.into_iter().any(|file| file.ends_with("ptmx"))
}

impl Wm {
    /// Do what the agent asks, as far as it may. It has the permission to
    /// see the desktop, or this is not called.
    pub fn agent_acts(&mut self, act: &Act) -> Result<String, No> {
        if !self.agents.may_use() {
            return Err(("look_only", "the person let you see the screen, not use it"));
        }
        if self.desk.in_overview() || self.desk.is_aside() {
            return Err(("no_window", "the person looks at all windows, or at the desktop"));
        }
        self.dirty = true;
        self.agent_does(act)?;
        let noted = &mut self.agents.noted;
        match act {
            Act::Click { .. } | Act::Scroll { .. } => noted.clicks += 1,
            Act::Type(_) | Act::Press(_) => noted.writings += 1,
            Act::Focus(_) => {}
        }
        Ok(handled())
    }

    fn agent_does(&mut self, act: &Act) -> Result<(), No> {
        match act {
            Act::Click { at, button, count } => {
                let place = self.agent_points(*at)?;
                self.agent_clicks(place, *button, *count);
            }
            Act::Scroll { at, down, right } => {
                self.agent_points(*at)?;
                self.agent_scrolls(*down, *right);
            }
            Act::Type(text) => self.agent_types(text)?,
            Act::Press(keys) => self.agent_presses(keys)?,
            Act::Focus(id) => {
                let known = u32::try_from(*id).ok().filter(|id| self.windows.contains_key(id));
                let id = known.ok_or(("no_window", "there is no such window"))?;
                self.agent_may_act(id, true)?;
                self.agent_focuses(id);
            }
        }
        Ok(())
    }

    /// Whether the agent may act in this window. The rule is proved; what is
    /// told to it is decided here. A yes notes the app, for the person.
    fn agent_may_act(&mut self, id: u32, same: bool) -> Result<(), No> {
        let closed = self.is_for_persons(id);
        if self.agents.may_act(closed, same) {
            if let Some(top) = self.windows.get(&id).and_then(|w| w.toplevel()) {
                let app = self.told(top).app;
                self.agents.noted.app(app);
            }
            return Ok(());
        }
        Err(if closed { CLOSED } else { CHANGED })
    }

    /// Whether only a person may use this window.
    fn is_for_persons(&self, id: u32) -> bool {
        let Some(top) = self.windows.get(&id).and_then(|w| w.toplevel()) else {
            return true;
        };
        let told = self.told(top);
        let app = told.app.to_ascii_lowercase();
        self.is_secret(id)
            || PERSONS_ONLY.contains(&app.as_str())
            || hand::is_terminal(&app)
            || told.pid == self.agents.shell()
            || told.pid.is_none_or(holds_terminal)
    }

    /// The window that a surface belongs to, also when it is a menu.
    fn window_with(&self, surface: &WlSurface) -> Option<u32> {
        let root = root(surface);
        self.window_of(&root).or_else(|| {
            let menu: PopupKind = self.popups.find_popup(&root)?;
            self.window_of(&find_popup_root_surface(&menu).ok()?)
        })
    }

    /// Put the pointer on a pixel of the picture, where the person sees it.
    fn agent_points(&mut self, at: Spot) -> Result<Point<f64, Logical>, No> {
        let place = self.agents.shown.place(at).ok_or(CHANGED)?;
        let bare = ("no_window", "there is no window at this place");
        let under = self.under(place).ok_or(bare)?;
        let id = self.window_with(&under.0).ok_or(CLOSED)?;
        let now = self.desk.place_of(id).map(|(_, area)| area);
        let same = now.is_some_and(|now| self.agents.shown.holds(id, now, place));
        self.agent_may_act(id, same)?;
        self.tell_place(Some(under), place, InputTime::now());
        Ok(place)
    }

    fn agent_focuses(&mut self, id: u32) {
        self.bar = None;
        self.desk.focus(id);
        self.give_focus();
        self.agents.used_window = Some(id);
    }

    fn agent_clicks(&mut self, place: Point<f64, Logical>, button: Button, count: u32) {
        // A menu has no focus of its own; its window has it already.
        let below = self.under(place).map(|(surface, _)| root(&surface));
        if let Some(id) = below.and_then(|root| self.window_of(&root)) {
            self.agent_focuses(id);
        }
        let button = match button {
            Button::Left => 0x110,
            Button::Right => 0x111,
            Button::Middle => 0x112,
        };
        let pointer = self.mouse.clone();
        for state in [ButtonState::Pressed, ButtonState::Released].repeat(count as usize) {
            let (serial, time) = (SERIAL_COUNTER.next_serial(), InputTime::now());
            let event = ButtonEvent {
                button,
                state,
                serial,
                time,
            };
            pointer.button(self, &event);
            pointer.frame(self);
        }
    }

    fn agent_scrolls(&mut self, down: i32, right: i32) {
        let pointer = self.mouse.clone();
        let mut frame = AxisFrame::new(InputTime::now()).source(AxisSource::Wheel);
        for (axis, steps) in [(Axis::Vertical, down), (Axis::Horizontal, right)] {
            if steps != 0 {
                frame = frame.value(axis, f64::from(steps) * 15.0).v120(axis, steps * 120);
            }
        }
        pointer.axis(self, frame);
        pointer.frame(self);
    }

    /// The window that gets letters has to be the one that the agent saw or
    /// chose: another one may have come in front since.
    fn agent_may_write(&mut self) -> Result<(), No> {
        let has = self.keyboard.current_focus().ok_or(CLOSED)?;
        let id = self.window_with(&has).ok_or(CLOSED)?;
        self.agent_may_act(id, self.agents.used_window == Some(id))
    }

    fn agent_types(&mut self, text: &str) -> Result<(), No> {
        self.agent_may_write()?;
        let signs: Option<Vec<Sign>> = text.chars().map(|c| self.sign(&c.to_string(), false)).collect();
        // All or nothing: half a word would be worse than none.
        let none = ("untypable", "the keyboard of this person has not all of these letters");
        for sign in signs.ok_or(none)? {
            self.press(sign, 0);
        }
        Ok(())
    }

    fn agent_presses(&mut self, keys: &str) -> Result<(), No> {
        self.agent_may_write()?;
        let (held, key) = hand::chord(keys).map_err(|why| ("untypable", why))?;
        if held.logo {
            return Err(("off_limits", "keys with Super belong to the desktop"));
        }
        let sign = self.sign(&key, true);
        let sign = sign.ok_or((
            "untypable",
            "there is no such key. Names are such as Return, Escape or Page_Down",
        ))?;
        let parts = [(held.ctrl, CONTROL), (held.alt, ALT), (held.shift, SHIFT)];
        let with = parts.iter().filter(|(on, _)| *on).fold(0, |all, (_, one)| all | one);
        self.press(sign, with);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Shown, Spot, holds_terminal};

    fn shown() -> Shown {
        Shown {
            picture: 4,
            area: [100.0, 50.0, 800.0, 600.0],
            size: [400, 300],
            windows: vec![(1, [100, 50, 400, 600]), (2, [300, 50, 400, 600])],
        }
    }

    #[test]
    fn a_pixel_is_a_place_on_the_desktop() {
        let spot = |picture, x, y| Spot { picture, x, y };
        assert_eq!(shown().place(spot(4, 0, 0)), Some((101.0, 51.0).into()));
        assert_eq!(shown().place(spot(4, 399, 299)), Some((899.0, 649.0).into()));
        for wrong in [spot(3, 0, 0), spot(4, 400, 0), spot(4, 0, 300)] {
            assert_eq!(shown().place(wrong), None, "{wrong:?}");
        }
        assert_eq!(Shown::default().place(spot(0, 0, 0)), None, "there was no picture yet");
    }

    #[test]
    fn only_the_window_that_was_seen_there_counts() {
        let (first, second) = ([100, 50, 400, 600], [300, 50, 400, 600]);
        assert!(shown().holds(1, first, (150.0, 60.0).into()));
        assert!(shown().holds(2, second, (350.0, 60.0).into()));
        assert!(
            !shown().holds(1, first, (350.0, 60.0).into()),
            "the other one was in front"
        );
        assert!(!shown().holds(1, [101, 50, 400, 600], (150.0, 60.0).into()), "it moved");
        assert!(!shown().holds(3, first, (150.0, 60.0).into()), "it is new");
        assert!(shown().holds(1, first, (90.0, 60.0).into()), "its menu reaches further");
    }

    #[test]
    fn a_program_that_cannot_be_read_may_hold_a_terminal() {
        assert!(holds_terminal(-1));
    }
}
