// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The question whether an agent may call one tool.
//!
//! A guard asks it, a program between the agent and the tool. There is one
//! question at a time, about a tool or about the desktop, so that nobody
//! presses on one and means the other. The answer goes to the connection
//! that asked. A yes counts only after a press of a person on the question.

use crate::{presses::TOOL, wm::Wm};
use makiniri_ipc::{Call, Said, Tool, failed, handled, tool_answered, tool_changed};
use makiniri_rules::agent::{Event, Grant};
use std::time::{Duration, Instant};

/// The guard waits two minutes. Before that, a question without an answer
/// goes away.
const WAIT: Duration = Duration::from_secs(110);
/// A person who says no this often is asked nothing for a minute: a question
/// takes the keyboard, and an agent that goes on would keep them from working.
const NOES: usize = 3;
const REST: Duration = Duration::from_secs(60);

/// The question there is, and how many there were.
#[derive(Default)]
pub struct Tools {
    serial: u64,
    open: Option<Open>,
    /// When the person last said no, the newest at the end.
    noes: Vec<Instant>,
}

/// A question that waits for the person.
struct Open {
    asker: u64,
    call: Call,
    since: Instant,
    /// Since when it is on the screen.
    read: Option<Instant>,
    /// An agent was at work on the desktop when it came, and since then the
    /// person has used nothing but the question.
    works: bool,
}

impl Tools {
    /// Whether a question waits for the person.
    pub fn asks_now(&self) -> bool {
        self.open.is_some()
    }

    /// Since when a person can read the question.
    pub fn read(&self) -> Option<Instant> {
        self.open.as_ref()?.read
    }

    /// The person uses something else while the question is open.
    pub fn leave(&mut self) {
        if let Some(open) = &mut self.open {
            open.works = false;
        }
    }

    /// Whether the person has said no so often that they want to be left alone.
    fn rests(&mut self) -> bool {
        self.noes.retain(|then| then.elapsed() < REST);
        self.noes.len() >= NOES
    }
}

/// What a program hears when there is no such question for it to answer.
fn nobody(why: &str) -> String {
    failed(&format!("not_granted: {why}"))
}

impl Wm {
    /// Answer what a program asks about a tool.
    pub fn tool_asked(&mut self, id: u64, pid: Option<i32>, asked: Tool) -> String {
        match asked {
            Tool::Ask(call) => self.tool_asks(id, call),
            Tool::Answer { serial, said } => self.tool_answers(serial, said, pid),
        }
    }

    fn tool_asks(&mut self, id: u64, call: Call) -> String {
        if self.locked.state.hides() {
            return failed("locked: the screen is locked");
        }
        if self.agents.tools.asks_now() || self.agents.asks_now() {
            return failed("busy: another question waits for the person");
        }
        if self.agents.tools.rests() {
            return failed("refused: the person has just said no several times");
        }
        let works = self.agents.is(Grant::Working);
        self.agents.tools.serial += 1;
        self.agents.tools.open = Some(Open {
            asker: id,
            call,
            since: Instant::now(),
            read: None,
            works,
        });
        self.tell_of_tool();
        handled()
    }

    fn tool_answers(&mut self, serial: u64, said: Said, pid: Option<i32>) -> String {
        let Some(open) = self
            .agents
            .tools
            .open
            .as_ref()
            .filter(|_| self.agents.tools.serial == serial)
        else {
            return nobody("there is no such question");
        };
        let works = open.works;
        if said == Said::No {
            // One that no person pressed takes the question away, and that is all.
            if self.agent_pressed(pid, None) {
                self.agents.tools.noes.push(Instant::now());
            }
        } else if !self.agent_pressed(pid, Some(TOOL)) {
            return nobody("only a person can allow this, on the question");
        } else if works && self.agents.is(Grant::Paused) {
            // The hand that said yes to a tool did not take the desktop back.
            self.agent_begins(Event::Resume);
        }
        self.end_tool(Some(said));
        handled()
    }

    /// Take the question away, and tell the one that asked.
    fn end_tool(&mut self, said: Option<Said>) {
        if let Some(open) = self.agents.tools.open.take() {
            self.shell.tell(open.asker, &tool_answered(said));
            self.tell_of_tool();
        }
    }

    /// See what time and others did to the question.
    pub fn check_tool(&mut self) {
        let since = self.read_since(TOOL, self.agents.tools.read());
        let is_locked = self.locked.state.hides();
        let Some(open) = &mut self.agents.tools.open else {
            return;
        };
        open.read = since;
        if is_locked || !self.shell.is_here(open.asker) || open.since.elapsed() >= WAIT {
            self.end_tool(None);
        }
    }

    /// What a program that begins to listen must know. An agent does not hear
    /// what others are asked.
    pub fn tool_now(&self, is_agent: bool) -> String {
        let open = self.agents.tools.open.as_ref().filter(|_| !is_agent);
        tool_changed(open.map(|open| (self.agents.tools.serial, &open.call)))
    }

    fn tell_of_tool(&mut self) {
        self.tell_each(&[self.tool_now(false)], &[]);
    }
}
