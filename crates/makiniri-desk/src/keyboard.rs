// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a config file says of the keyboard and the touchpad.

/// What the config file says about the touchpad.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Touchpad {
    /// A tap is a click.
    pub tap: bool,
    /// The page follows the fingers.
    pub natural: bool,
}

/// The keyboard: how letters lie on it, and how a held key repeats.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keyboard {
    /// The layouts, such as `us` or `gb,fr`.
    pub layout: String,
    /// The variant of each.
    pub variant: String,
    /// Options, such as `caps:escape`.
    pub options: Option<String>,
    /// Milliseconds before a held key repeats.
    pub delay: i32,
    /// How often it repeats in a second.
    pub rate: i32,
    /// Super and a letter is Control and that letter in apps, see [`crate::hand`].
    pub hands: bool,
}

impl Default for Keyboard {
    fn default() -> Self {
        Self {
            layout: String::new(),
            variant: String::new(),
            options: None,
            delay: 400,
            rate: 30,
            hands: false,
        }
    }
}

impl Keyboard {
    /// Take the layout of the system, from the text of `vconsole.conf`,
    /// when the config file names none.
    pub fn or_system(&mut self, text: &str) {
        if !self.layout.is_empty() {
            return;
        }
        for line in text.lines() {
            let (name, value) = line.split_once('=').unwrap_or_default();
            let value = value.trim_matches('"').to_owned();
            match name {
                "XKBLAYOUT" => self.layout = value,
                "XKBVARIANT" => self.variant = value,
                "XKBOPTIONS" => self.options = Some(value),
                _ => {}
            }
        }
    }
}
