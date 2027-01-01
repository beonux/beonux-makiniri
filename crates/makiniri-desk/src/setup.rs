// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a person's config file asks of the desk on Linux: keys, programs
//! to start, the keyboard and the touchpad. The file is niri's own format,
//! which [`makiniri_layout::kdl`] reads.
//!
//! **Data.** A [`Setup`] is plain lists in file order. A later line wins
//! over an earlier one, so a file that is included last has the last word.
//! What the desk cannot do is named in `left`, never dropped in silence.

pub use crate::keyboard::{Keyboard, Touchpad};
use crate::{
    Corners, Look, Rules, Veil,
    cursor::is_name,
    hand::{After, chord},
};
use makiniri_ipc::Shape;
use makiniri_layout::{
    actions, config,
    kdl::{self, Node, Value},
};
use read::{
    bind_after, colour, does, has_bool_prop, in_shell, key_number, read_xkb, screen_shape, text_of, titled, words,
};

#[path = "setup_read.rs"]
mod read;

/// How deep one file may include another.
const DEPTH: usize = 8;

/// What a key does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Does {
    /// Start a program: its name and its words.
    Start(Vec<String>),
    /// A command of the layout, for [`crate::Desk::command`].
    Command(Vec<String>),
    /// Ask the window with the focus to close.
    Close,
    /// Put the window with the focus away, into the dock.
    Away,
    /// Let the window with the focus fill its screen, or no longer.
    Full,
    /// Let the window with the focus float, or put it back.
    Float,
    /// Show all windows, or the desk again.
    Overview,
    /// Show the windows of the app in use, or the desk again.
    App,
    /// Move the windows aside, or back.
    Aside,
    /// End the session.
    Quit,
}

/// The keys held with another one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)] // four keys, each up or down
pub struct Held {
    /// Control.
    pub ctrl: bool,
    /// Alt.
    pub alt: bool,
    /// Shift.
    pub shift: bool,
    /// Super, which niri calls `Mod`.
    pub logo: bool,
}

/// One key and what it does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bind {
    held: Held,
    /// The name of the key, in small letters.
    key: String,
    /// It works on a locked screen too.
    locked: bool,
    after: After,
    does: Does,
    /// What it does, in a person's words.
    title: Option<String>,
}

const TILED: &str = "tiled-state changes nothing: a window in a column has it, and one that floats has not";

/// Whether a program that works for a person may ask to see the desktop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Agents {
    /// It is refused at once, and the person hears nothing of it.
    #[default]
    Off,
    /// The person is asked each time.
    Ask,
}

impl Agents {
    fn read(node: &Node) -> Self {
        if node.args == [Value::Str("ask".into())] {
            Self::Ask
        } else {
            Self::Off
        }
    }
}

/// Everything read from the config file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Setup {
    /// Programs to start with the session.
    pub start: Vec<Vec<String>>,
    /// The program that the pill starts as an agent.
    pub agent: Option<Vec<String>>,
    /// What agents may do that would like to see the desktop.
    pub agents: Agents,
    /// The files of the programs that may take pictures of the screen
    /// without a question. Without this line each program may.
    pub pictures: Option<Vec<String>>,
    /// The first window of a person opens its pill by itself, once.
    pub first_pill: bool,
    /// Names for the programs we start; no value takes one away.
    pub env: Vec<(String, Option<String>)>,
    /// Commands for the layout, such as the widths of columns.
    pub layout: Vec<Vec<String>>,
    /// The space between windows.
    pub gap: Option<f64>,
    /// The share of the screen that a new window takes.
    pub share: Option<f64>,
    /// The keyboard.
    pub keyboard: Keyboard,
    /// The touchpad.
    pub touchpad: Touchpad,
    /// Screens, by name or by maker, model and serial number, and what each
    /// is to become.
    pub screens: Vec<(String, Shape)>,
    /// The theme of the pointer, and its size.
    pub pointer: (Option<String>, Option<u32>),
    /// Nothing moves on its own.
    pub calm: bool,
    /// What the corners of a screen do.
    pub corners: Corners,
    /// How windows look.
    pub look: Look,
    /// What nobody else sees when the screen is shared.
    pub veil: Veil,
    /// Windows that float, or open with a width of their own.
    pub rules: Rules,
    /// Lines that the desk cannot do, and why.
    pub left: Vec<String>,
    binds: Vec<Bind>,
}

impl Setup {
    /// Read a config file. `open` gives the text of a file it includes.
    ///
    /// # Errors
    ///
    /// Why the text cannot be read. A person then keeps the setup they had.
    pub fn read(text: &str, open: &dyn Fn(&str) -> Option<String>) -> Result<Self, String> {
        let mut setup = Self::default();
        setup.add(text, open, DEPTH)?;
        Ok(setup)
    }

    fn add(&mut self, text: &str, open: &dyn Fn(&str) -> Option<String>, depth: usize) -> Result<(), String> {
        let nodes = kdl::parse(text).map_err(|e| e.to_string())?;
        for node in &nodes {
            if node.name == "include" {
                self.include(node, open, depth)?;
            } else {
                self.section(node);
                self.settings(node);
            }
        }
        Ok(())
    }

    /// What Linux alone reads.
    fn section(&mut self, node: &Node) {
        self.left.extend(self.veil.read(node));
        if self.startup_section(node) || self.agent_section(node) {
            return;
        }
        self.look_section(node);
    }

    fn startup_section(&mut self, node: &Node) -> bool {
        match node.name.as_str() {
            "binds" => node.children.iter().for_each(|b| self.bind(b)),
            "spawn-at-startup" => self.start.push(words(node)),
            "spawn-sh-at-startup" => self.start.push(in_shell(node)),
            "environment" => self
                .env
                .extend(node.children.iter().map(|n| (n.name.clone(), text_of(n)))),
            _ => return false,
        }
        true
    }

    fn agent_section(&mut self, node: &Node) -> bool {
        match node.name.as_str() {
            "spawn-agent" => self.agent = Some(words(node)).filter(|w| !w.is_empty()),
            "agents" => self.agents = Agents::read(node),
            "pictures-by" => self.pictures = Some(words(node)),
            "first-pill" => self.first_pill = node.args != [Value::Bool(false)],
            _ => return false,
        }
        true
    }

    fn look_section(&mut self, node: &Node) {
        match node.name.as_str() {
            "cursor" => node.children.iter().for_each(|c| self.pointer(c)),
            "animations" => self.calm = node.children.iter().any(|c| c.name == "off"),
            "gestures" => self.corners.read(node),
            "output" => self.screen(node),
            _ => self.style_section(node),
        }
    }

    fn style_section(&mut self, node: &Node) {
        match node.name.as_str() {
            "layout" => {
                self.shadow(node);
                self.look.ground = colour(node, "background-color").or(self.look.ground);
            }
            "overview" => self.look.card = colour(node, "backdrop-color").or(self.look.card),
            "window-rule" => self.window_rule(node),
            "input" => node.children.iter().for_each(|d| self.device(d)),
            _ => {}
        }
    }

    fn window_rule(&mut self, node: &Node) {
        self.radius(node);
        self.rules.read(node);
        let told = node.children.iter().filter(|c| c.name == "tiled-state");
        self.left
            .extend(told.map(|c| format!("line {}: window-rule: {TILED}", c.line)));
    }

    /// What the layout reads too, at the place of this node: a file that is
    /// included later has the last word.
    fn settings(&mut self, node: &Node) {
        let read = config::read(std::slice::from_ref(node));
        self.left.extend(read.without_effect());
        for line in read.settings {
            let words: Vec<String> = line.split(' ').map(str::to_owned).collect();
            if words[0] == "gaps" {
                self.gap = words[1].parse().ok();
            } else if words[0] == "default-width" {
                self.share = words[1].parse().ok();
            } else if actions::is_command(&words[0]) {
                self.layout.push(words);
            }
        }
    }

    fn include(&mut self, node: &Node, open: &dyn Fn(&str) -> Option<String>, depth: usize) -> Result<(), String> {
        let Some(path) = text_of(node) else {
            return Err(format!("line {}: include takes a path", node.line));
        };
        let may_miss = node.props.iter().any(|p| p == &("optional".into(), Value::Bool(true)));
        match open(&path) {
            Some(_) if depth == 0 => Err(format!("{path}: files include each other")),
            Some(text) => self.add(&text, open, depth - 1).map_err(|e| format!("{path}: {e}")),
            None if may_miss => Ok(()),
            None => Err(format!("{path} cannot be read")),
        }
    }

    fn bind(&mut self, node: &Node) {
        match chord(&node.name).and_then(|(held, key)| Ok((held, key, does(node)?))) {
            Ok((held, key, does)) => {
                let locked = has_bool_prop(node, "allow-when-locked", true);
                let after = bind_after(node, &does);
                self.binds.push(Bind {
                    held,
                    key,
                    locked,
                    after,
                    does,
                    title: node.props.iter().find_map(titled),
                });
            }
            Err(why) => self.left.push(format!("line {}: {}: {why}", node.line, node.name)),
        }
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // the range is checked first
    fn pointer(&mut self, node: &Node) {
        match (node.name.as_str(), node.args.first()) {
            ("xcursor-theme", Some(Value::Str(name))) if is_name(name) => self.pointer.0 = Some(name.clone()),
            ("xcursor-size", Some(Value::Num(n))) if (8.0..=256.0).contains(n) => self.pointer.1 = Some(*n as u32),
            _ => self
                .left
                .push(format!("line {}: {}: does nothing in cursor", node.line, node.name)),
        }
    }

    fn shadow(&mut self, node: &Node) {
        for shadow in node.children.iter().filter(|c| c.name == "shadow") {
            self.look.shadow = shadow.children.iter().any(|c| c.name == "on");
        }
    }

    /// Every window has the same corners; a rule for some windows is not
    /// for this.
    #[allow(clippy::cast_possible_truncation)] // the range is checked first
    fn radius(&mut self, node: &Node) {
        let some = |name: &str| node.children.iter().any(|c| c.name == name);
        let radius = node.children.iter().find(|c| c.name == "geometry-corner-radius");
        let Some([Value::Num(n)]) = radius.map(|c| c.args.as_slice()) else {
            return;
        };
        if (0.0..=100.0).contains(n) && !some("match") {
            self.look.radius = n.round() as i32;
        }
    }

    fn screen(&mut self, node: &Node) {
        let Some(name) = text_of(node) else { return };
        for child in &node.children {
            match screen_shape(child) {
                Some(shape) => self.screens.push((name.clone(), shape)),
                None => self
                    .left
                    .push(format!("line {}: output {}: not on Linux yet", child.line, child.name)),
            }
        }
    }

    fn device(&mut self, node: &Node) {
        let on = |name: &str| {
            node.children
                .iter()
                .any(|c| c.name == name && c.args != [Value::Bool(false)])
        };
        match node.name.as_str() {
            "keyboard" => node.children.iter().for_each(|c| self.key_setting(c)),
            "touchpad" => {
                self.touchpad = Touchpad {
                    tap: on("tap"),
                    natural: on("natural-scroll"),
                };
            }
            _ => {}
        }
    }

    #[allow(clippy::cast_possible_truncation)] // the range is checked first
    fn key_setting(&mut self, node: &Node) {
        let keyboard = &mut self.keyboard;
        match node.name.as_str() {
            "repeat-delay" => keyboard.delay = key_number(node, 1.0).unwrap_or(keyboard.delay),
            "repeat-rate" => keyboard.rate = key_number(node, 0.0).unwrap_or(keyboard.rate),
            "super-for-apps" => keyboard.hands = node.args != [Value::Bool(false)],
            "xkb" => read_xkb(keyboard, node),
            _ => {}
        }
    }

    /// What this key does, with these keys held. On a locked screen only
    /// what the file allows there.
    #[must_use]
    pub fn does(&self, held: Held, key: &str, locked: bool) -> Option<&Does> {
        let found = self.bound(held, key)?;
        (found.locked || !locked).then_some(&found.does)
    }

    /// What follows this key. A window is closed once.
    #[must_use]
    pub fn after(&self, held: Held, key: &str) -> After {
        self.bound(held, key).map_or(After::Nothing, |b| b.after)
    }

    /// What this key does, in the words of the file.
    #[must_use]
    pub fn title(&self, held: Held, key: &str) -> Option<&str> {
        self.bound(held, key)?.title.as_deref()
    }

    fn bound(&self, held: Held, key: &str) -> Option<&Bind> {
        self.binds
            .iter()
            .rfind(|b| b.held == held && b.key.eq_ignore_ascii_case(key))
    }
}

/// The fuzz target's body: any bytes, read as a config file that includes
/// empty ones, give one setup, the same each time.
///
/// # Errors
///
/// What went wrong, for the fuzzer to report.
pub fn check(data: &[u8]) -> Result<(), String> {
    let text = String::from_utf8_lossy(data).into_owned();
    let read = || Setup::read(&text, &|_| Some(String::new()));
    (read() == read()).then_some(()).ok_or("read two ways".into())
}

#[cfg(test)]
#[path = "setup_tests.rs"]
mod tests;
