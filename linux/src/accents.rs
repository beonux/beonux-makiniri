// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Letters of two keys: ^ and then e writes ê. GTK leaves that to the window
//! manager as soon as one offers text input, and drops the first key without
//! it. So for a field that takes text the two are put together here.
//!
//! **Data.** The state of the sequence, by the table of the person's language,
//! and the accent that waits.

use crate::wm::Wm;
use makiniri_desk::hand;
use smithay::{
    input::keyboard::{
        Keysym,
        xkb::{self, compose},
    },
    wayland::text_input::TextInputSeat as _,
};

/// The table of a language that has no UTF-8 of its own, such as "C".
const PLAIN: &str = "en_US.UTF-8";

/// A letter on its way.
#[derive(Default)]
pub struct Accents {
    state: Option<compose::State>,
    /// What shows while the second key is awaited.
    waits: String,
}

/// What a key means for the letter on its way.
#[derive(Debug, PartialEq, Eq)]
enum Step {
    /// Nothing: the app gets the key.
    Pass,
    /// The first key, and what shows meanwhile.
    Wait(String),
    /// The letter is there.
    Write(String),
    /// The two make no letter: the accent is written, and the key goes on.
    Split(String),
    /// The person changed their mind.
    Drop,
}

/// The language that a program reads its letters by.
fn language(read: impl Fn(&str) -> Option<String>) -> String {
    let named = ["LC_ALL", "LC_CTYPE", "LANG"]
        .iter()
        .find_map(|name| read(name).filter(|v| !v.is_empty()));
    let whole = named.filter(|name| name.to_lowercase().replace('-', "").contains("utf8"));
    whole.unwrap_or_else(|| PLAIN.to_owned())
}

/// The table of this language, or else the plain one.
fn table(language: &str) -> Option<compose::State> {
    let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    let read = |name: &str| compose::Table::new_from_locale(&context, name.as_ref(), compose::COMPILE_NO_FLAGS).ok();
    let table = read(language).or_else(|| read(PLAIN))?;
    Some(compose::State::new(&table, compose::STATE_NO_FLAGS))
}

impl Accents {
    /// The next key goes down.
    fn step(&mut self, key: Keysym) -> Step {
        if key.is_modifier_key() {
            return Step::Pass;
        }
        if self.state.is_none() {
            self.state = table(&language(|name| std::env::var(name).ok()));
        }
        let Some(state) = &mut self.state else {
            return Step::Pass;
        };
        state.feed(key);
        match state.status() {
            compose::Status::Nothing => Step::Pass,
            compose::Status::Composing => {
                self.waits
                    .push_str(hand::accent(&xkb::keysym_get_name(key)).unwrap_or_default());
                Step::Wait(self.waits.clone())
            }
            compose::Status::Composed => {
                let letter = state.utf8().unwrap_or_default();
                self.reset();
                Step::Write(letter)
            }
            compose::Status::Cancelled => {
                let accent = std::mem::take(&mut self.waits);
                self.reset();
                let writes = key.key_char().is_some_and(|c| !c.is_control());
                if writes { Step::Split(accent) } else { Step::Drop }
            }
        }
    }

    /// Nothing is on its way any more.
    pub fn reset(&mut self) {
        self.waits.clear();
        self.state.as_mut().into_iter().for_each(compose::State::reset);
    }
}

impl Wm {
    /// A key that writes goes down in the app in use. Whether it is used up
    /// here, as a part of a letter.
    pub fn composes(&mut self, key: Keysym) -> bool {
        let texts = self.seat.text_input().clone();
        let mut takes_text = false;
        texts.with_active_text_input(|_, _| takes_text = true);
        if !takes_text {
            return false;
        }
        let step = self.hands.accents.step(key);
        let Some((shows, writes)) = compose_output(&step) else {
            return false;
        };
        send_compose(&texts, shows, writes);
        !matches!(step, Step::Split(_))
    }
}

fn compose_output(step: &Step) -> Option<(Option<&String>, Option<&String>)> {
    match step {
        Step::Pass => None,
        Step::Wait(accent) => Some((Some(accent), None)),
        Step::Write(text) | Step::Split(text) => Some((None, Some(text))),
        Step::Drop => Some((None, None)),
    }
}

fn send_compose(
    texts: &smithay::wayland::text_input::TextInputHandle,
    shows: Option<&String>,
    writes: Option<&String>,
) {
    texts.with_active_text_input(|field, _| {
        let end = shows.map_or(0, |accent| i32::try_from(accent.len()).unwrap_or(0));
        field.preedit_string(shows.cloned(), end, end);
        if let Some(text) = writes.filter(|text| !text.is_empty()) {
            field.commit_string(Some(text.clone()));
        }
    });
    texts.done(false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_accent_state_without_table_passes_every_key() {
        let mut accents = Accents::default();
        assert_eq!(accents.step(xkb::keysyms::KEY_a.into()), Step::Pass);
    }

    /// What the keys with these names do, one after the other.
    fn steps(names: &[&str]) -> Vec<Step> {
        let mut accents = Accents {
            state: table(PLAIN),
            ..Accents::default()
        };
        let key = |name: &&str| xkb::keysym_from_name(name, xkb::KEYSYM_NO_FLAGS);
        names.iter().map(key).map(|key| accents.step(key)).collect()
    }

    #[test]
    fn an_accent_and_a_letter_write_one_sign() {
        for (accent, waits, letter, sign) in [
            ("dead_circumflex", "^", "e", "ê"),
            ("dead_diaeresis", "¨", "u", "ü"),
            ("dead_grave", "`", "a", "à"),
            ("dead_tilde", "~", "n", "ñ"),
            ("dead_acute", "´", "E", "É"),
        ] {
            let wanted = [
                Step::Wait(waits.into()),
                Step::Pass,
                Step::Write(sign.into()),
                Step::Pass,
            ];
            assert_eq!(steps(&[accent, "Shift_L", letter, letter]), wanted);
        }
    }

    #[test]
    fn a_pair_without_a_letter_writes_both() {
        assert_eq!(
            steps(&["dead_circumflex", "x", "e"])[1..],
            [Step::Split("^".into()), Step::Pass]
        );
    }

    #[test]
    fn escape_takes_the_accent_back() {
        assert_eq!(
            steps(&["dead_circumflex", "Escape", "e"])[1..],
            [Step::Drop, Step::Pass]
        );
    }

    #[test]
    fn the_language_is_the_first_that_is_named_and_whole() {
        let said = |all: &'static [(&str, &str)]| {
            language(move |name| all.iter().find(|(n, _)| *n == name).map(|(_, v)| (*v).to_owned()))
        };
        assert_eq!(said(&[("LANG", "fr_FR.UTF-8")]), "fr_FR.UTF-8");
        assert_eq!(
            said(&[("LC_ALL", ""), ("LC_CTYPE", "de_DE.utf8"), ("LANG", "C")]),
            "de_DE.utf8"
        );
        assert_eq!(said(&[("LANG", "C")]), PLAIN);
        assert_eq!(said(&[]), PLAIN);
    }

    #[test]
    fn an_unknown_language_has_the_plain_table() {
        assert!(table("xx_XX.UTF-8").is_some());
    }
}
