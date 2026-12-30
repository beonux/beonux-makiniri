// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a window does, and what a person can do with it now.
//!
//! A window has no buttons for its shape. Its border says how it is
//! ([`Status`]), and a small pill offers the two to four things that make
//! sense for what it is ([`Role`]). Both are data: a host draws them.

/// How the work in a window stands, the least pressing first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    /// Nothing to see.
    #[default]
    Idle,
    /// It writes, builds or runs.
    Streaming,
    /// It failed, and nobody has said yet that they saw it.
    Error,
    /// It is stopped until a person decides.
    AwaitingApproval,
}

impl Status {
    /// Every one.
    pub const ALL: [Self; 4] = [Self::Idle, Self::Streaming, Self::Error, Self::AwaitingApproval];

    /// Its name in messages.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Streaming => "streaming",
            Self::Error => "error",
            Self::AwaitingApproval => "awaiting_approval",
        }
    }

    /// The one with this name.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.name() == name)
    }
}

/// The status of one window. An error stays until a person has seen it,
/// whatever its program says next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Signal {
    failed: bool,
    said: Status,
}

impl Signal {
    /// What to show.
    #[must_use]
    pub fn status(self) -> Status {
        self.said.max(if self.failed { Status::Error } else { Status::Idle })
    }

    /// The program says how it stands.
    pub fn say(&mut self, status: Status) {
        self.failed |= status == Status::Error;
        self.said = status;
    }

    /// A person has seen the error.
    pub fn acknowledge(&mut self) {
        self.failed = false;
        if self.said == Status::Error {
            self.said = Status::Idle;
        }
    }
}

/// What a window is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Role {
    /// Something to read, watch or use: any window that does not say more.
    #[default]
    Reference,
    /// An agent works in it.
    Agent,
    /// A person writes in it.
    Editor,
}

impl Role {
    /// Every one.
    pub const ALL: [Self; 3] = [Self::Reference, Self::Agent, Self::Editor];

    /// Its name in messages.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Reference => "reference",
            Self::Agent => "agent",
            Self::Editor => "editor",
        }
    }

    /// The one with this name.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.name() == name)
    }
}

/// Who carries out an action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    /// The window manager, at once.
    Desk,
    /// The program, which hears of it.
    Program,
}

/// One thing the pill can offer.
#[derive(Debug, PartialEq, Eq)]
pub struct Offer {
    /// Its name in messages.
    pub name: &'static str,
    /// What the pill says.
    pub label: &'static str,
    /// The keys that do the same.
    pub keys: &'static str,
    /// Who does it.
    pub by: By,
}

const fn offer(name: &'static str, label: &'static str, keys: &'static str, by: By) -> Offer {
    Offer { name, label, keys, by }
}

/// The person has seen the error.
pub static ACKNOWLEDGE: Offer = offer("acknowledge", "Got it", "Super+Alt+K", By::Desk);
/// Let the agent go on.
pub static APPROVE: Offer = offer("approve", "Approve", "Super+Alt+A", By::Program);
/// Show what the agent changed.
pub static DIFF: Offer = offer("diff", "Show changes", "Super+Alt+D", By::Program);
/// Out of sight; the work goes on.
pub static YIELD: Offer = offer("yield", "Hide", "Super+Alt+Y", By::Desk);
/// End the agent.
pub static TERMINATE: Offer = offer("terminate", "Stop the agent", "Super+Alt+X", By::Desk);
/// The next width: half of the screen, good to read, all of it.
pub static WIDTH: Offer = offer("width", "Width", "Super+Alt+F", By::Desk);
/// Stay in place while the strip scrolls.
pub static PIN: Offer = offer("pin", "Keep in view", "Super+Alt+P", By::Desk);
/// Scroll with the strip again.
pub static UNPIN: Offer = offer("pin", "Let it scroll", "Super+Alt+P", By::Desk);
/// Float over the strip.
pub static POP_OUT: Offer = offer("pop_out", "Float", "Super+Alt+U", By::Desk);
/// Back into the strip.
pub static PUT_BACK: Offer = offer("pop_out", "Put back", "Super+Alt+U", By::Desk);
/// Close the window.
pub static DISMISS: Offer = offer("dismiss", "Close", "Super+Alt+W", By::Desk);
/// Start an agent beside this window.
pub static SPAWN: Offer = offer("spawn_agent", "New agent", "Super+Alt+N", By::Desk);
/// Stack this window with its neighbour, or take it out.
pub static SPLIT: Offer = offer("split_column", "Stack", "Super+Alt+S", By::Desk);
/// Put this window and all that belong to it away.
pub static ARCHIVE: Offer = offer("archive", "Hide together", "Super+Alt+B", By::Desk);

/// What the pill of a window offers now, the most likely first: two to
/// four.
#[must_use]
pub fn offers(role: Role, status: Status) -> Vec<&'static Offer> {
    let all: &[&'static Offer] = match (role, status) {
        (Role::Agent, Status::AwaitingApproval) => &[&APPROVE, &DIFF, &YIELD, &TERMINATE],
        (Role::Agent, _) => &[&DIFF, &YIELD, &TERMINATE],
        // A window with an error is one that a person may well want to close.
        (_, Status::Error) => &[&WIDTH, &YIELD, &DISMISS],
        (Role::Reference | Role::Editor, _) => &[&WIDTH, &PIN, &YIELD, &DISMISS],
    };
    let seen = (status == Status::Error).then_some(&ACKNOWLEDGE);
    seen.into_iter().chain(all.iter().copied()).take(4).collect()
}

/// What only the keys and programs ask for. The pill has the few things
/// that a person needs often.
#[must_use]
pub fn others(role: Role) -> Vec<&'static Offer> {
    match role {
        Role::Agent => vec![],
        Role::Reference => vec![&POP_OUT],
        Role::Editor => vec![&POP_OUT, &SPAWN, &SPLIT, &ARCHIVE],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn an_error_stays_until_a_person_has_seen_it() {
        let mut signal = Signal::default();
        signal.say(Status::Error);
        for later in [Status::Idle, Status::Streaming] {
            signal.say(later);
            assert_eq!(signal.status(), Status::Error, "{later:?}");
        }
        signal.acknowledge();
        assert_eq!(signal.status(), Status::Streaming, "what it said since");
        signal.say(Status::Error);
        signal.acknowledge();
        assert_eq!(signal.status(), Status::Idle);
    }

    #[test]
    fn a_question_is_seen_even_after_an_error() {
        let mut signal = Signal::default();
        signal.say(Status::Error);
        signal.say(Status::AwaitingApproval);
        assert_eq!(signal.status(), Status::AwaitingApproval);
        signal.say(Status::Streaming);
        assert_eq!(signal.status(), Status::Error, "still not seen");
    }

    #[test]
    fn every_pill_has_two_to_four_offers_that_work() {
        for role in Role::ALL {
            for status in Status::ALL {
                let offers = offers(role, status);
                assert!((2..=4).contains(&offers.len()), "{role:?} {status:?}");
                let all = || offers.iter().copied().chain(others(role));
                let keys: BTreeSet<_> = all().map(|o| o.keys).collect();
                assert_eq!(keys.len(), all().count(), "each has keys of its own");
                assert_eq!(offers[0] == &ACKNOWLEDGE, status == Status::Error);
                let end = if role == Role::Agent {
                    TERMINATE.name
                } else {
                    DISMISS.name
                };
                assert!(
                    offers.iter().any(|o| o.name == end),
                    "{role:?} {status:?}: it can always be closed"
                );
                let asks = offers.contains(&&APPROVE);
                assert_eq!(asks, (role, status) == (Role::Agent, Status::AwaitingApproval));
            }
        }
    }

    #[test]
    fn an_offer_is_its_words() {
        let made = offer("diff", "Show changes", "Super+Alt+D", By::Program);
        assert_eq!(made, DIFF);
    }

    #[test]
    fn names_lead_back() {
        assert!(Status::ALL.iter().all(|s| Status::named(s.name()) == Some(*s)));
        assert!(Role::ALL.iter().all(|r| Role::named(r.name()) == Some(*r)));
        assert_eq!((Status::named("x"), Role::named("x")), (None, None));
    }
}
