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
    Corners, Look, Names, Veil,
    cursor::is_name,
    hand::{After, chord},
};
use makiniri_ipc::{Shape, TURNS};
use makiniri_layout::{
    actions, config,
    kdl::{self, Node, Value},
};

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
    /// Windows that float from the start.
    pub floats: Names,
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
        match node.name.as_str() {
            "binds" => node.children.iter().for_each(|b| self.bind(b)),
            "spawn-at-startup" => self.start.push(words(node)),
            "spawn-agent" => self.agent = Some(words(node)).filter(|w| !w.is_empty()),
            "agents" => self.agents = Agents::read(node),
            "pictures-by" => self.pictures = Some(words(node)),
            "first-pill" => self.first_pill = node.args != [Value::Bool(false)],
            "spawn-sh-at-startup" => self.start.push(in_shell(node)),
            "environment" => {
                let named = node.children.iter().map(|n| (n.name.clone(), text_of(n)));
                self.env.extend(named);
            }
            "cursor" => node.children.iter().for_each(|c| self.pointer(c)),
            "animations" => self.calm = node.children.iter().any(|c| c.name == "off"),
            "gestures" => self.corners.read(node),
            "output" => self.screen(node),
            "layout" => self.shadow(node),
            "overview" => self.card(node),
            "window-rule" => {
                self.radius(node);
                let floats = |c: &Node| c.name == "open-floating" && c.args == [Value::Bool(true)];
                if node.children.iter().any(floats) {
                    self.floats.add(node);
                }
                let told = node.children.iter().filter(|c| c.name == "tiled-state");
                let left = told.map(|c| format!("line {}: window-rule: {TILED}", c.line));
                self.left.extend(left);
            }
            "input" => node.children.iter().for_each(|d| self.device(d)),
            _ => {}
        }
    }

    /// What the layout reads too, at the place of this node: a file that is
    /// included later has the last word.
    fn settings(&mut self, node: &Node) {
        for line in config::read(std::slice::from_ref(node)).settings {
            let words: Vec<String> = line.split(' ').map(str::to_owned).collect();
            if words[0] == "gaps" {
                self.gap = words[1].parse().ok();
            } else if words[0] == "default-width" {
                self.share = words[1].parse().ok();
            } else if known(&words) {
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
                let says = |name: &str, what| node.props.iter().any(|p| p == &(name.into(), Value::Bool(what)));
                let locked = says("allow-when-locked", true);
                let once = matches!(
                    does,
                    Does::Close | Does::Full | Does::Float | Does::Overview | Does::App | Does::Aside | Does::Quit
                );
                let after = match says("types-into", true) {
                    true => After::Typing,
                    false if once || says("repeat", false) => After::Nothing,
                    false => After::Again,
                };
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

    fn card(&mut self, node: &Node) {
        let colour = node.children.iter().find(|c| c.name == "backdrop-color");
        if let Some(colour) = colour.and_then(|c| colour_of(&text_of(c)?)) {
            self.look.card = Some(colour);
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
            let shape = match (child.name.as_str(), child.args.first()) {
                ("mode", Some(Value::Str(size))) => size_of(size).map(|s| Shape::Mode(Some(s))),
                ("scale", Some(Value::Num(n))) if (0.5..=10.0).contains(n) => Some(Shape::Scale(Some(*n))),
                ("transform", Some(Value::Str(turn))) => turn_of(turn).map(Shape::Turn),
                ("off", None) => Some(Shape::On(false)),
                ("position", None) => place_of(child).map(|at| Shape::Place(Some(at))),
                _ => None,
            };
            match shape {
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
        let number = |low: f64| match node.args.as_slice() {
            [Value::Num(n)] if (low..=10_000.0).contains(n) => Some(*n as i32),
            _ => None,
        };
        match node.name.as_str() {
            "repeat-delay" => keyboard.delay = number(1.0).unwrap_or(keyboard.delay),
            "repeat-rate" => keyboard.rate = number(0.0).unwrap_or(keyboard.rate),
            "super-for-apps" => keyboard.hands = node.args != [Value::Bool(false)],
            "xkb" => {
                for child in &node.children {
                    let value = text_of(child);
                    match child.name.as_str() {
                        "layout" => keyboard.layout = value.unwrap_or_default(),
                        "variant" => keyboard.variant = value.unwrap_or_default(),
                        "options" => keyboard.options = value,
                        _ => {}
                    }
                }
            }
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

/// The words of `hotkey-overlay-title`.
fn titled((name, value): &(String, Value)) -> Option<String> {
    match value {
        Value::Str(title) if name == "hotkey-overlay-title" => Some(title.clone()),
        _ => None,
    }
}

/// How a screen is turned, from niri's word: `90`, `flipped-90`.
fn turn_of(word: &str) -> Option<u8> {
    let at = TURNS
        .iter()
        .position(|t| t.to_ascii_lowercase() == word.replace('-', ""))?;
    u8::try_from(at).ok()
}

/// Where a screen's corner is: `position x=1920 y=0`.
#[allow(clippy::cast_possible_truncation)] // the range is checked
fn place_of(node: &Node) -> Option<(i32, i32)> {
    let at = |name: &str| {
        node.props.iter().find_map(|(member, value)| match value {
            Value::Num(n) if member == name && n.abs() <= 65_536.0 => Some(n.round() as i32),
            _ => None,
        })
    };
    Some((at("x")?, at("y")?))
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

fn does(node: &Node) -> Result<Does, &'static str> {
    let [action] = node.children.as_slice() else {
        return Err("takes one action");
    };
    match action.name.as_str() {
        "spawn" if text_of(action).is_some() => Ok(Does::Start(words(action))),
        "spawn-sh" if text_of(action).is_some() => Ok(Does::Start(in_shell(action))),
        "spawn" | "spawn-sh" => Err("names no program"),
        "close-window" => Ok(Does::Close),
        "minimize-window" => Ok(Does::Away),
        "fullscreen-window" => Ok(Does::Full),
        "toggle-window-floating" => Ok(Does::Float),
        "toggle-overview" => Ok(Does::Overview),
        "show-app-windows" => Ok(Does::App),
        "show-desktop" => Ok(Does::Aside),
        "quit" => Ok(Does::Quit),
        _ => {
            let words: Vec<String> = config::command(action)?.split(' ').map(str::to_owned).collect();
            let ours = known(&words);
            ours.then_some(Does::Command(words)).ok_or("not on Linux yet")
        }
    }
}

/// Whether the layout itself has this command.
fn known(words: &[String]) -> bool {
    actions::find(&words[0]).is_some_and(|a| a.run.is_some())
}

/// `1920x1080@60`: the size, and the rate when it is given.
fn size_of(text: &str) -> Option<(i32, i32, Option<f64>)> {
    let (size, rate) = text.split_once('@').map_or((text, None), |(s, r)| (s, Some(r)));
    let (width, height) = size.split_once('x')?;
    let rate = rate.map(str::parse).transpose().ok()?;
    Some((width.parse().ok()?, height.parse().ok()?, rate))
}

fn text_of(node: &Node) -> Option<String> {
    match node.args.first() {
        Some(Value::Str(text)) => Some(text.clone()),
        _ => None,
    }
}

/// `#0d0d18` as red, green and blue.
fn colour_of(text: &str) -> Option<[u8; 3]> {
    let digits = text.strip_prefix('#').filter(|d| d.len() == 6 && !d.starts_with('+'))?;
    let all = u32::from_str_radix(digits, 16).ok()?;
    let [_, r, g, b] = all.to_be_bytes();
    Some([r, g, b])
}

fn words(node: &Node) -> Vec<String> {
    let texts = node.args.iter().filter_map(|a| match a {
        Value::Str(text) => Some(text.clone()),
        _ => None,
    });
    texts.collect()
}

fn in_shell(node: &Node) -> Vec<String> {
    let line = text_of(node).unwrap_or_default();
    vec!["sh".into(), "-c".into(), line]
}

#[cfg(test)]
#[path = "setup_tests.rs"]
mod tests;
