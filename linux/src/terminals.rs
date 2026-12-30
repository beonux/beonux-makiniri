// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which windows an agent may use at once, which only after a question, and
//! which never.
//!
//! A terminal is in no picture, and its title in no list, until the person
//! said yes to this one window ([`makiniri_desk::terminals::Terminals`]).

use crate::{acts::No, agent::ASKING, wm::Wm};
use makiniri_desk::hand;
use makiniri_rules::agent::Event;
use std::time::Instant;

/// Our own windows in which a person decides something about the computer.
const PERSONS_ONLY: [&str; 2] = ["org.beonux.settings", "org.beonux.desktopstopped"];

/// What a window is to an agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The yes to the desktop is enough.
    Open,
    /// It holds a terminal: the person is asked for this window.
    Terminal,
    /// Seen like the others, but only a person uses it.
    Persons,
    /// Nobody can say what its program holds, such as one that guards its
    /// memory because it keeps passwords, or the person keeps it private.
    Hidden,
}

/// Whether this program has a terminal in its hands, as every terminal and
/// some editors do. Of one that cannot be read, nobody knows.
fn holds_terminal(pid: i32) -> Option<bool> {
    let files = std::fs::read_dir(format!("/proc/{pid}/fd")).ok()?;
    let open = files.flatten().filter_map(|file| std::fs::read_link(file.path()).ok());
    Some(open.into_iter().any(|file| file.ends_with("ptmx")))
}

/// The programs that this one started, and those that they started. One with
/// a window of its own is judged by itself, so the way down ends there.
fn started_by(pid: i32, has_window: &impl Fn(i32) -> bool) -> Vec<i32> {
    let (mut all, mut at) = (vec![pid], 0);
    while let Some(parent) = all.get(at).copied() {
        let threads = std::fs::read_dir(format!("/proc/{parent}/task"));
        for thread in threads.into_iter().flatten().flatten() {
            let text = std::fs::read_to_string(thread.path().join("children")).unwrap_or_default();
            let children = text.split_whitespace().filter_map(|word| word.parse().ok());
            all.extend(children.filter(|child| !has_window(*child)));
        }
        at += 1;
    }
    all.split_off(1)
}

/// Whether a terminal is behind this window. Some editors keep theirs in a
/// program of its own, which the window's program started.
fn has_terminal(pid: i32, has_window: &impl Fn(i32) -> bool) -> Option<bool> {
    let own = holds_terminal(pid)?;
    let below = || started_by(pid, has_window).into_iter();
    Some(own || below().any(|child| holds_terminal(child) == Some(true)))
}

impl Wm {
    /// What this window is to an agent.
    pub fn kind_of(&self, id: u32) -> Kind {
        let Some(top) = self.windows.get(&id).and_then(|w| w.toplevel()) else {
            return Kind::Hidden;
        };
        let told = self.told(top);
        let app = told.app.to_ascii_lowercase();
        if self.is_secret(id) {
            Kind::Hidden
        } else if PERSONS_ONLY.contains(&app.as_str()) || told.pid == self.agents.shell() {
            Kind::Persons
        } else if hand::is_terminal(&app) {
            Kind::Terminal
        } else {
            let has_window = |pid| self.has_window(pid);
            match told.pid.and_then(|pid| has_terminal(pid, &has_window)) {
                Some(false) => Kind::Open,
                Some(true) => Kind::Terminal,
                None => Kind::Hidden,
            }
        }
    }

    /// Whether this program shows a window itself.
    fn has_window(&self, pid: i32) -> bool {
        let mut tops = self.windows.values().filter_map(|w| w.toplevel());
        tops.any(|top| self.told(top).pid == Some(pid))
    }

    /// Whether the agent may see what is in this window.
    pub fn agent_may_read(&self, id: u32) -> bool {
        match self.kind_of(id) {
            Kind::Open | Kind::Persons => true,
            Kind::Terminal => self.agents.terminals.may(id),
            Kind::Hidden => false,
        }
    }

    /// The agent would like to see this terminal, and to use it if it may use
    /// the desktop. It hears `asking` until the person has answered.
    pub fn agent_asks_terminal(&mut self, id: u64, window: u64) -> Result<(), No> {
        let known = u32::try_from(window).ok().filter(|w| self.windows.contains_key(w));
        let window = known.ok_or(("no_window", "there is no such window"))?;
        let agents = &self.agents;
        if agents.asker == id && agents.terminals.is_refused(window) {
            return Err(("no_terminal", "the person said no to this terminal. Do not ask again"));
        }
        self.agent_may(id)?;
        match self.kind_of(window) {
            Kind::Open => return Ok(()),
            Kind::Terminal if self.agents.terminals.may(window) => return Ok(()),
            Kind::Terminal => {}
            Kind::Persons | Kind::Hidden => return Err(("off_limits", "only a person uses this window")),
        }
        if self.desk.in_overview() || self.desk.is_aside() {
            return Err(("no_window", "the person looks at all windows, or at the desktop"));
        }
        // It comes to the front, so that the person sees which one is meant.
        self.desk.focus(window);
        self.give_focus();
        self.dirty = true;
        let top = self.windows.get(&window).and_then(|w| w.toplevel());
        let told = top.map(|top| self.told(top)).unwrap_or_default();
        let agents = &mut self.agents;
        agents.terminals.ask(window);
        agents.asks.serial += 1;
        agents.asks.terminal = Some(if told.title.is_empty() { told.app } else { told.title });
        (agents.asked, agents.read) = (Instant::now(), None);
        Err(ASKING)
    }

    /// The person said yes or no to the terminal that they were asked about.
    /// After a yes the agent goes on, after a no as it was.
    pub fn terminal_answered(&mut self, yes: bool) {
        self.agents.terminals.answer(yes);
        self.agents.asks.terminal = None;
        if yes {
            self.agent_begins(Event::Resume);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{has_terminal, holds_terminal};
    use std::{
        io::{BufRead, BufReader},
        process::{Command, Stdio},
    };

    /// Starts a child that holds a terminal, says its number, and waits.
    const EDITOR: &str = r#"
import os, subprocess, sys
child = "import os, sys; os.open('/dev/ptmx', os.O_RDWR); print(os.getpid(), flush=True); sys.stdin.read()"
held = subprocess.Popen([sys.executable, "-c", child], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
print(held.stdout.readline().strip(), flush=True)
sys.stdin.read()
"#;

    #[test]
    fn a_program_that_cannot_be_read_may_hold_a_terminal() {
        assert_eq!(has_terminal(-1, &|_| false), None);
        let own = i32::try_from(std::process::id()).ok();
        assert!(own.and_then(holds_terminal).is_some(), "this one can be read");
    }

    #[test]
    fn an_editor_whose_terminal_is_in_another_program_has_one() -> Result<(), Box<dyn std::error::Error>> {
        let mut editor = Command::new("python3")
            .args(["-c", EDITOR])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut line = String::new();
        BufReader::new(editor.stdout.take().ok_or("no output")?).read_line(&mut line)?;
        let (window, child) = (i32::try_from(editor.id())?, line.trim().parse()?);
        let found = [
            holds_terminal(window),
            has_terminal(window, &|_| false),
            has_terminal(window, &|pid| pid == child),
        ];
        drop(editor.stdin.take());
        editor.wait()?;
        assert_eq!(
            found,
            [Some(false), Some(true), Some(false)],
            "a child with a window is judged by itself"
        );
        Ok(())
    }
}
