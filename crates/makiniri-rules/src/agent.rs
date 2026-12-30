// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! When a program that works for a person, an agent, may see the desktop.
//!
//! Such a program can be wrong, or be told by a page on the screen to do
//! harm. This rule holds whatever it does: it sees something only after a
//! person said yes, never beside a person who uses the desktop, and after
//! that only when the person says so again. It clicks and types only when the
//! person allowed that too, and never where nobody but a person may.

/// Where the permission stands. One program has it, or none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Grant {
    /// Nobody has it.
    #[default]
    None,
    /// A program asked, and the person has not answered.
    Asked,
    /// The person said yes.
    Working,
    /// The person used the desktop since. The program waits.
    Paused,
}

/// What can happen to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A program asks.
    Ask,
    /// The person says yes.
    Yes,
    /// The person uses the keyboard, the pointer or the screen.
    Touch,
    /// The person lets the program go on.
    Resume,
    /// The person says no or stops it, or it ends by itself.
    End,
}

impl Grant {
    /// Whether the program may see anything now.
    #[must_use]
    pub const fn works(self) -> bool {
        matches!(self, Self::Working)
    }

    /// Whether a program that asks is heard: only when none has it.
    #[must_use]
    pub const fn accepts(self) -> bool {
        matches!(self, Self::None)
    }

    /// The permission after `event`. An event that makes no sense in this
    /// state changes nothing.
    #[must_use]
    pub const fn after(self, event: Event) -> Self {
        match (self, event) {
            (Self::None, Event::Ask) => Self::Asked,
            (Self::Asked, Event::Yes) | (Self::Paused, Event::Resume) => Self::Working,
            (Self::Working, Event::Touch) => Self::Paused,
            (_, Event::End) => Self::None,
            _ => self,
        }
    }

    /// Whether the program may click or type here now.
    ///
    /// `uses` says that the person allowed more than looking, `closed` that
    /// this place is for persons only, or that nobody knows what it is, and
    /// `same` that it still is what the program has seen.
    #[must_use]
    pub const fn may_act(self, uses: bool, closed: bool, same: bool) -> bool {
        matches!(self, Self::Working) && uses && !closed && same
    }
}

#[cfg(test)]
mod tests {
    use super::{Event, Grant};

    const STATES: [Grant; 4] = [Grant::None, Grant::Asked, Grant::Working, Grant::Paused];
    const EVENTS: [Event; 5] = [Event::Ask, Event::Yes, Event::Touch, Event::Resume, Event::End];

    #[test]
    fn only_a_person_lets_a_program_work() {
        for state in STATES.into_iter().filter(|s| !s.works()) {
            for event in EVENTS {
                let may = matches!(
                    (state, event),
                    (Grant::Asked, Event::Yes) | (Grant::Paused, Event::Resume)
                );
                assert_eq!(state.after(event).works(), may, "{state:?} {event:?}");
            }
        }
    }

    #[test]
    fn a_program_acts_only_where_it_may_and_on_what_it_saw() {
        for state in STATES {
            for n in 0..8 {
                let (uses, closed, same) = (n & 1 > 0, n & 2 > 0, n & 4 > 0);
                let may = state == Grant::Working && uses && !closed && same;
                assert_eq!(state.may_act(uses, closed, same), may, "{state:?} {n}");
                assert!(!may || state.works(), "acting needs seeing");
            }
        }
    }

    #[test]
    fn a_touch_and_an_end_always_stop_it() {
        for state in STATES {
            assert!(!state.after(Event::Touch).works(), "{state:?}");
            assert_eq!(state.after(Event::End), Grant::None, "{state:?}");
        }
    }

    #[test]
    fn a_program_that_asks_never_takes_the_place_of_another() {
        for state in STATES {
            assert_eq!(state.after(Event::Ask) != state, state.accepts(), "{state:?}");
        }
    }

    #[test]
    fn a_question_waits_while_the_person_moves_the_pointer_to_it() {
        assert_eq!(Grant::Asked.after(Event::Touch), Grant::Asked);
    }
}
