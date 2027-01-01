// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which terminals an agent may use.
//!
//! Whoever types in a terminal can do whatever the person can. So a yes to
//! the desktop is none to a terminal: the person is asked for each window
//! anew, one question at a time, and a no is not asked again.

use std::collections::{BTreeMap, BTreeSet};

/// What the person said about each window that holds a terminal.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Terminals {
    /// The window that the person is asked about now.
    asked: Option<u32>,
    /// Their answers.
    said: BTreeMap<u32, bool>,
}

impl Terminals {
    /// Whether the person said yes to this window.
    #[must_use]
    pub fn may(&self, window: u32) -> bool {
        self.said.get(&window) == Some(&true)
    }

    /// Whether the person said no to it.
    #[must_use]
    pub fn is_refused(&self, window: u32) -> bool {
        self.said.get(&window) == Some(&false)
    }

    /// The window of the open question.
    #[must_use]
    pub const fn asked(&self) -> Option<u32> {
        self.asked
    }

    /// Ask about this window. Whether there is a new question: none while
    /// another one is open, and none after an answer.
    pub fn ask(&mut self, window: u32) -> bool {
        let new = self.asked.is_none() && !self.said.contains_key(&window);
        if new {
            self.asked = Some(window);
        }
        new
    }

    /// The person answers the open question.
    pub fn answer(&mut self, yes: bool) {
        if let Some(window) = self.asked.take() {
            self.said.insert(window, yes);
        }
    }

    /// Forget the windows that are gone, and a question about one of them.
    pub fn keep(&mut self, is_there: impl Fn(u32) -> bool) {
        self.asked = self.asked.filter(|window| is_there(*window));
        self.said.retain(|window, _| is_there(*window));
    }
}

/// The windows whose program held a terminal once. When it has ended, the
/// window may still show what was written there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Held(BTreeSet<u32>);

impl Held {
    /// What counts for this window, of which this was just found: whether it
    /// holds a terminal, or nothing when nobody knows.
    pub fn after(&mut self, window: u32, found: Option<bool>) -> Option<bool> {
        if found == Some(true) {
            self.0.insert(window);
        }
        found.map(|_| self.0.contains(&window))
    }

    /// The window is gone.
    pub fn forget(&mut self, window: u32) {
        self.0.remove(&window);
    }
}

#[cfg(test)]
mod tests {
    use super::{Held, Terminals};

    #[test]
    fn a_window_that_held_a_terminal_counts_as_one_until_it_is_gone() {
        let mut held = Held::default();
        assert_eq!(held.after(1, Some(false)), Some(false));
        assert_eq!(held.after(1, Some(true)), Some(true));
        assert_eq!(held.after(1, Some(false)), Some(true), "its text is still there");
        assert_eq!(held.after(1, None), None, "nobody knows what it holds now");
        assert_eq!(held.after(2, Some(false)), Some(false), "another window");
        held.forget(1);
        assert_eq!(held, Held::default());
    }

    #[test]
    fn a_yes_opens_the_window_that_was_asked_about_and_no_other() {
        let mut terminals = Terminals::default();
        assert!(!terminals.may(1) && terminals.ask(1));
        assert!(!terminals.may(1), "a question is no yes");
        assert!(!terminals.ask(2), "one question at a time");
        assert_eq!(terminals.asked(), Some(1));
        terminals.answer(true);
        assert!(terminals.may(1) && !terminals.may(2) && terminals.asked().is_none());
        assert!(!terminals.ask(1), "it has its yes");
    }

    #[test]
    fn a_no_holds_and_an_answer_without_a_question_changes_nothing() {
        let mut terminals = Terminals::default();
        terminals.answer(true);
        assert_eq!(terminals, Terminals::default());
        terminals.ask(1);
        terminals.answer(false);
        assert!(terminals.is_refused(1) && !terminals.may(1) && !terminals.ask(1));
        terminals.answer(true);
        assert!(!terminals.may(1), "the question was answered already");
        assert!(terminals.ask(2) && !terminals.is_refused(2));
    }

    #[test]
    fn a_window_that_is_gone_takes_its_answer_and_its_question_along() {
        let mut terminals = Terminals::default();
        terminals.ask(1);
        terminals.answer(true);
        terminals.ask(2);
        terminals.keep(|window| window == 1);
        assert!(terminals.may(1) && terminals.asked().is_none());
        terminals.keep(|_| false);
        assert_eq!(terminals, Terminals::default());
    }

    fn apply_event(terminals: &mut Terminals, open: &mut [bool; 2], code: u32, row: u32) {
        let asked = terminals.asked();
        match code {
            0..=1 => apply_ask(terminals, asked, code, row),
            2..=3 => apply_answer(terminals, open, asked, code == 3),
            there => apply_keep(terminals, open, there),
        }
    }

    fn apply_ask(terminals: &mut Terminals, asked: Option<u32>, window: u32, row: u32) {
        let new = terminals.ask(window);
        assert!(!new || asked.is_none(), "row {row}: one question at a time");
        assert_eq!(terminals.asked(), asked.or(new.then_some(window)), "row {row}");
    }

    fn apply_answer(terminals: &mut Terminals, open: &mut [bool; 2], asked: Option<u32>, yes: bool) {
        terminals.answer(yes);
        for (window, is_open) in (0..).zip(open.iter_mut()) {
            *is_open |= asked == Some(window) && yes;
        }
    }

    fn apply_keep(terminals: &mut Terminals, open: &mut [bool; 2], there: u32) {
        let is_there = |window: u32| (there >> window) & 1 == 1;
        terminals.keep(is_there);
        for (window, is_open) in (0..).zip(open.iter_mut()) {
            *is_open &= is_there(window);
        }
    }

    /// What `proofs/` proves of the model, tried with the code: every row of
    /// four events about two windows.
    #[test]
    fn a_window_is_open_only_after_a_yes_to_this_very_window() {
        for row in 0..8_u32.pow(4) {
            let (mut terminals, mut open) = (Terminals::default(), [false; 2]);
            for at in 0..4 {
                apply_event(&mut terminals, &mut open, row / 8_u32.pow(at) % 8, row);
                assert_eq!(
                    [0, 1].map(|window| terminals.may(window)),
                    open,
                    "row {row}, event {at}"
                );
                let asks = terminals
                    .asked()
                    .is_some_and(|w| terminals.may(w) || terminals.is_refused(w));
                assert!(!asks, "row {row}: an answer is not asked for again");
            }
        }
    }
}
