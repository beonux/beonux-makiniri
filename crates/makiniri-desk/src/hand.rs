// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Command in apps, as on a Mac: Super and C copies.
//!
//! Apps on Linux listen to Control. When the config file asks for it, a
//! letter pressed with Super alone reaches the app as if Control were held.
//! In a terminal it is Control and Shift, because Control alone stops
//! programs there. What we bind ourselves never comes here.

use crate::setup::Held;

/// What follows a key that did something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    /// Nothing.
    Nothing,
    /// The same again, while it is held.
    Again,
    /// A person types into what it opened.
    Typing,
}

/// Terminals, by the start of their names.
const TERMINALS: [&str; 11] = [
    "org.beonux.terminal",
    "kitty",
    "foot",
    "alacritty",
    "com.mitchellh.ghostty",
    "org.gnome.console",
    "org.gnome.ptyxis",
    "org.gnome.terminal",
    "org.wezfurlong.wezterm",
    // Our installer and an update: Control and C alone would stop them.
    "org.beonux.install",
    "org.beonux.update",
];

/// What a terminal is told of: copy, paste, a new tab or window, close, and
/// the size of the letters. With any other key it would open a tool of its
/// own, or write the key out as signs.
const IN_TERMINALS: &str = "cvtnw+=-";

/// What the text editor of Beonux answers to besides: all, find, save, cut
/// and undo. It runs in our terminal or in kitty, and both keep these keys
/// from every other program there.
const IN_EDITOR: &str = "afsxz";

/// The terminals that the text editor of Beonux runs in.
const WITH_EDITOR: [&str; 2] = ["org.beonux.terminal", "kitty"];

/// Apps that show another computer, which wants the key itself.
const OTHERS: [&str; 5] = [
    "virt-manager",
    "remote-viewer",
    "org.gnome.boxes",
    "org.gnome.connections",
    "org.remmina.remmina",
];

/// What the key at this place says on a US keyboard, for the numbers and the
/// signs around them. A French keyboard has no numbers there without Shift,
/// and a German one no brackets.
#[must_use]
pub fn place(code: u32) -> Option<&'static str> {
    const NUMBERS: [&str; 12] = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "minus", "equal"];
    match code {
        34 => Some("bracketleft"),
        35 => Some("bracketright"),
        51 => Some("backslash"),
        10..=21 => Some(NUMBERS[(code - 10) as usize]),
        _ => None,
    }
}

/// The places of the keys that say something, as Linux numbers them: the
/// row of numbers, the three rows of letters, and the space bar.
pub fn signs() -> impl Iterator<Item = u32> {
    let rows = [41..=41, 2..=13, 16..=27, 30..=40, 43..=43, 86..=86, 44..=53, 57..=57];
    rows.into_iter().flatten()
}

const ACCENTS: &[(&str, &str)] = &[
    ("grave", "`"),
    ("acute", "´"),
    ("circumflex", "^"),
    ("tilde", "~"),
    ("macron", "¯"),
    ("breve", "˘"),
    ("abovedot", "˙"),
    ("diaeresis", "¨"),
    ("abovering", "˚"),
    ("doubleacute", "˝"),
    ("caron", "ˇ"),
    ("cedilla", "¸"),
    ("ogonek", "˛"),
];

/// The accent that a key waits with for the next letter, by the key's name.
#[must_use]
pub fn accent(name: &str) -> Option<&'static str> {
    let suffix = name.strip_prefix("dead_")?;
    ACCENTS.iter().find(|(k, _)| *k == suffix).map(|(_, v)| *v)
}

/// Whether the key at this place is a number whatever the layout says.
#[must_use]
pub fn is_number(code: u32) -> bool {
    (10..20).contains(&code)
}

/// What an app is told is held, for this key pressed in it. None when it
/// gets the key as it is.
#[must_use]
pub fn for_app(held: Held, key: char, app: &str) -> Option<Held> {
    if !is_shortcut_key(held, key) {
        return None;
    }
    let app = app.to_ascii_lowercase();
    let terminal = is_terminal(&app);
    let allowed = allows_key(&app, terminal, key.to_ascii_lowercase());
    allowed.then_some(Held {
        ctrl: true,
        alt: false,
        shift: held.shift || terminal,
        logo: false,
    })
}

fn is_shortcut_key(held: Held, key: char) -> bool {
    // Hide and minimise on a Mac. Control and H is something else in apps.
    let ours = matches!(key.to_ascii_lowercase(), 'h' | 'm');
    held.logo && !held.ctrl && !held.alt && key.is_ascii_graphic() && !ours
}

fn allows_key(app: &str, terminal: bool, key: char) -> bool {
    if OTHERS.iter().any(|name| app.starts_with(name)) {
        return false;
    }
    let editor = WITH_EDITOR.iter().any(|name| app.starts_with(name));
    !terminal || IN_TERMINALS.contains(key) || (editor && IN_EDITOR.contains(key))
}

/// Whether a key with Super stops here when nothing is bound to it. A
/// terminal would write it out as signs, such as `[108;11u`.
#[must_use]
pub fn is_lost(held: Held, app: &str) -> bool {
    held.logo && is_terminal(app)
}

/// Whether this app is a terminal: a field for text and nothing else.
#[must_use]
pub fn is_terminal(app: &str) -> bool {
    let app = app.to_ascii_lowercase();
    TERMINALS.iter().any(|name| app.starts_with(name))
}

/// Whether all of this app is a field for text, whatever it says. Our own
/// terminal says when a person writes in it, and a tap on what it wrote before
/// is none.
#[must_use]
pub fn is_all_text(app: &str) -> bool {
    is_terminal(app) && !app.to_ascii_lowercase().starts_with(TERMINALS[0])
}

/// `Mod+Shift+H`: the keys held, and the key.
///
/// # Errors
///
/// What is wrong with the name.
pub fn chord(name: &str) -> Result<(Held, String), &'static str> {
    let mut held = Held::default();
    let (before, key) = name.rsplit_once('+').unwrap_or(("", name));
    for part in before.split('+').filter(|p| !p.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => held.ctrl = true,
            "alt" => held.alt = true,
            "shift" => held.shift = true,
            "mod" | "super" | "win" => held.logo = true,
            _ => return Err("takes Mod, Ctrl, Alt, Shift or Super before the key"),
        }
    }
    if key.is_empty() {
        return Err("names no key");
    }
    Ok((held, common(key).to_ascii_lowercase()))
}

/// What is written on this key. The system has older names for two of them,
/// and a config file may use either.
#[must_use]
pub fn common(key: &str) -> &str {
    let old = [("Prior", "Page_Up"), ("Next", "Page_Down")];
    let known = old.iter().find(|(name, _)| key.eq_ignore_ascii_case(name));
    known.map_or(key, |(_, name)| name)
}

/// The name that xkb has for a key that people call by a shorter one.
#[must_use]
pub fn plain_name(key: &str) -> &str {
    match key {
        "enter" => "return",
        "esc" => "escape",
        "del" => "delete",
        "pageup" => "page_up",
        "pagedown" => "page_down",
        other => other,
    }
}

/// The other way round: these keys as the config file names them. A letter
/// is a capital one, as on the key.
#[must_use]
pub fn name_of(held: Held, key: &str) -> String {
    let parts = [
        (held.ctrl, "Ctrl"),
        (held.logo, "Super"),
        (held.alt, "Alt"),
        (held.shift, "Shift"),
    ];
    let mut all: Vec<_> = parts.iter().filter(|(on, _)| *on).map(|(_, name)| *name).collect();
    let capital = key.to_uppercase();
    all.push(if key.chars().count() == 1 { &capital } else { key });
    all.join("+")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn our_terminal_says_itself_when_a_person_writes() {
        assert!(super::is_all_text("kitty") && super::is_terminal("org.beonux.Terminal"));
        assert!(!super::is_all_text("org.beonux.Terminal") && !super::is_all_text("mail"));
    }

    #[test]
    fn a_name_is_read_back_as_the_same_keys() {
        for n in 0..16 {
            let held = Held {
                ctrl: n & 1 > 0,
                alt: n & 2 > 0,
                shift: n & 4 > 0,
                logo: n & 8 > 0,
            };
            for key in ["c", "Page_Up", "1", "eacute"] {
                assert_eq!(chord(&name_of(held, key)), Ok((held, key.to_lowercase())), "{key}");
            }
        }
        assert_eq!(name_of(SUPER, "c"), "Super+C");
    }

    #[test]
    fn a_short_name_means_the_same_key() {
        for (short, long) in [
            ("enter", "return"),
            ("esc", "escape"),
            ("del", "delete"),
            ("pageup", "page_up"),
            ("pagedown", "page_down"),
            ("f5", "f5"),
        ] {
            assert_eq!(plain_name(short), long);
        }
    }

    #[test]
    fn a_key_with_two_names_is_one_key() {
        for (old, new) in [("Prior", "Page_Up"), ("Next", "Page_Down")] {
            assert_eq!(common(old), new);
            assert_eq!(chord(&format!("Mod+{old}")), chord(&format!("Mod+{new}")));
        }
        assert_eq!(common("Right"), "Right");
    }

    #[test]
    fn every_key_that_says_something_is_there_once() {
        let all: Vec<_> = signs().collect();
        let once: std::collections::BTreeSet<_> = all.iter().collect();
        assert_eq!((all.len(), once.len()), (49, 49));
        // Not Escape, Backspace, Tab, Return, Control or a Shift.
        assert!([1, 14, 15, 28, 29, 42, 54].iter().all(|code| !once.contains(code)));
    }

    #[test]
    fn an_accent_that_waits_is_shown() {
        let marks =
            "grave acute circumflex tilde macron breve abovedot diaeresis abovering doubleacute caron cedilla ogonek";
        let shown: String = marks.split(' ').filter_map(|m| accent(&format!("dead_{m}"))).collect();
        assert_eq!(shown, "`´^~¯˘˙¨˚˝ˇ¸˛");
        assert_eq!((accent("dead_other"), accent("acute")), (None, None));
    }

    const SUPER: Held = Held {
        ctrl: false,
        alt: false,
        shift: false,
        logo: true,
    };
    const CONTROL: Held = Held {
        ctrl: true,
        logo: false,
        ..SUPER
    };

    #[test]
    fn a_letter_with_super_is_one_with_control() {
        for key in ['c', 'V', '1', ','] {
            assert_eq!(for_app(SUPER, key, "org.gnome.TextEditor"), Some(CONTROL), "{key}");
        }
        let shift = |held| Held { shift: true, ..held };
        assert_eq!(for_app(shift(SUPER), 'z', ""), Some(shift(CONTROL)));
        assert_eq!(for_app(SUPER, 'c', "kitty"), Some(shift(CONTROL)), "a terminal");
        assert_eq!(for_app(SUPER, 'c', "org.gnome.Ptyxis"), Some(shift(CONTROL)));
        for ours in ["org.beonux.Install", "org.beonux.Update"] {
            assert_eq!(for_app(SUPER, 'c', ours), Some(shift(CONTROL)));
        }
    }

    #[test]
    fn a_terminal_hears_of_no_key_with_super() {
        assert!(is_lost(SUPER, "kitty") && is_lost(Held { alt: true, ..SUPER }, "org.gnome.Ptyxis"));
        assert!(!is_lost(CONTROL, "kitty") && !is_lost(SUPER, "org.gnome.TextEditor"));
    }

    #[test]
    fn a_terminal_hears_only_of_keys_it_has_a_use_for() {
        for key in ['d', 'i', 'j', 'u', '1', ','] {
            assert_eq!(for_app(SUPER, key, "kitty"), None, "{key}");
        }
        for key in ['s', 'z', 'a', 'f', 'X'] {
            assert!(for_app(SUPER, key, "kitty").is_some(), "{key}");
            assert!(for_app(SUPER, key, "org.beonux.Terminal").is_some(), "{key}");
            assert_eq!(for_app(SUPER, key, "foot"), None, "{key}");
            assert_eq!(for_app(SUPER, key, "org.beonux.install"), None, "{key}");
        }
        assert!(
            ['c', 'v', 'T', 'n', 'w', '+', '=']
                .iter()
                .all(|k| for_app(SUPER, *k, "kitty").is_some())
        );
    }

    #[test]
    fn a_terminal_is_known_by_its_name() {
        assert!(is_terminal("kitty") && is_terminal("org.gnome.Ptyxis") && is_terminal("org.beonux.Terminal"));
        assert!(!is_terminal("org.gnome.TextEditor") && !is_terminal(""));
    }

    #[test]
    fn numbers_and_signs_have_their_place() {
        let places = [10, 19, 20, 21, 34, 35, 51].map(|code| place(code).unwrap());
        let names = ["1", "0", "minus", "equal", "bracketleft", "bracketright", "backslash"];
        assert_eq!(places, names);
        assert_eq!([0, 9, 22, 38].map(place), [None; 4]);
        assert_eq!([9, 10, 19, 20].map(is_number), [false, true, true, false]);
    }

    #[test]
    fn other_keys_and_other_computers_get_what_was_pressed() {
        for held in [
            Held::default(),
            CONTROL,
            Held { alt: true, ..SUPER },
            Held { ctrl: true, ..SUPER },
        ] {
            assert_eq!(for_app(held, 'c', ""), None, "{held:?}");
        }
        for key in ['h', 'M', ' ', '\r', 'é'] {
            assert_eq!(for_app(SUPER, key, ""), None, "{key:?}");
        }
        assert_eq!(for_app(SUPER, 'c', "org.gnome.Boxes"), None);
    }
}
