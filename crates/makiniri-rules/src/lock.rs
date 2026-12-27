// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! When the desktop may be seen again after the screen was locked.
//!
//! The program that shows the password field is not part of the window
//! manager: it can stop, and another can take its place. This rule holds
//! whatever they do: once a lock is confirmed, only the program that holds
//! a confirmed lock can open the desktop.

/// Where the lock stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lock {
    /// Not locked.
    #[default]
    Open,
    /// A program asked; the desktop is hidden, but not yet on every screen.
    Asked,
    /// Confirmed, and the program that holds it runs.
    Held,
    /// Hidden, and no program holds it: the last one stopped.
    Orphan,
    /// Another program took over from a stopped one and waits for its
    /// confirmation.
    Retaken,
}

/// What can happen to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A program asks for the lock.
    Ask,
    /// Every screen has shown a picture without the desktop.
    Covered,
    /// The program that holds the lock says the password was right.
    Unlock,
    /// It takes its request back, and still runs.
    TakeBack,
    /// It stopped.
    Die,
}

impl Lock {
    /// Whether the desktop, and every way to it by key or pointer, is shut.
    #[must_use]
    pub const fn hides(self) -> bool {
        !matches!(self, Self::Open)
    }

    /// Whether a program that asks gets the lock: only when none has it.
    #[must_use]
    pub const fn accepts(self) -> bool {
        matches!(self, Self::Open | Self::Orphan)
    }

    /// The lock after `event`. An event that makes no sense in this state
    /// changes nothing.
    #[must_use]
    pub const fn after(self, event: Event) -> Self {
        match (self, event) {
            (Self::Open, Event::Ask) => Self::Asked,
            (Self::Orphan, Event::Ask) => Self::Retaken,
            (Self::Asked | Self::Retaken, Event::Covered) => Self::Held,
            // Nobody was told that it is locked, so nobody relies on it.
            (Self::Asked, Event::TakeBack) | (Self::Held, Event::Unlock) => Self::Open,
            // Taking back a confirmed lock is not the right password.
            (Self::Held | Self::Retaken, Event::TakeBack) | (Self::Asked | Self::Held | Self::Retaken, Event::Die) => {
                Self::Orphan
            }
            _ => self,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Event, Lock};

    const STATES: [Lock; 5] = [Lock::Open, Lock::Asked, Lock::Held, Lock::Orphan, Lock::Retaken];
    const EVENTS: [Event; 5] = [Event::Ask, Event::Covered, Event::Unlock, Event::TakeBack, Event::Die];

    #[test]
    fn only_two_ways_open_the_desktop() {
        for state in STATES.into_iter().filter(|s| s.hides()) {
            for event in EVENTS {
                let opens = !state.after(event).hides();
                let may = matches!(
                    (state, event),
                    (Lock::Held, Event::Unlock) | (Lock::Asked, Event::TakeBack)
                );
                assert_eq!(opens, may, "{state:?} {event:?}");
            }
        }
    }

    #[test]
    fn a_program_that_replaces_a_stopped_one_cannot_open_by_taking_back() {
        let stopped = Lock::Open.after(Event::Ask).after(Event::Covered).after(Event::Die);
        assert_eq!(stopped, Lock::Orphan);
        assert!(stopped.after(Event::Ask).after(Event::TakeBack).hides());
        assert!(
            stopped.after(Event::Ask).after(Event::Unlock).hides(),
            "not before it is confirmed"
        );
        assert_eq!(
            stopped.after(Event::Ask).after(Event::Covered).after(Event::Unlock),
            Lock::Open
        );
    }

    #[test]
    fn a_program_gets_the_lock_only_when_none_has_it() {
        for state in STATES {
            assert_eq!(state.after(Event::Ask) != state, state.accepts(), "{state:?}");
        }
    }

    #[test]
    fn a_new_program_can_always_bring_the_password_field_back() {
        for state in STATES {
            let back = state.after(Event::Die).after(Event::Ask).after(Event::Covered);
            assert_eq!(back.after(Event::Unlock), Lock::Open, "{state:?}");
        }
    }
}
