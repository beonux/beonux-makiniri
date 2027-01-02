// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which windows an agent may use at once, which only after a question, and
//! which never.
//!
//! A terminal is in no picture, and its title in no list, until the person
//! said yes to this one window ([`makiniri_desk::terminals::Terminals`]).

use crate::{acts::No, agent::ASKING, plain, wm::Wm};
use makiniri_desk::hand;
use makiniri_rules::agent::Event;
use std::{
    io::{self, ErrorKind},
    path::PathBuf,
    time::Instant,
};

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
    is_among(files.map(|file| std::fs::read_link(file?.path())))
}

/// Whether a terminal is one of these open files.
fn is_among(files: impl Iterator<Item = io::Result<PathBuf>>) -> Option<bool> {
    for file in files {
        match file {
            Ok(open) if open.ends_with("ptmx") => return Some(true),
            // It was closed since the list was read.
            Err(why) if why.kind() != ErrorKind::NotFound => return None,
            _ => {}
        }
    }
    Some(false)
}

/// Whether this program has ended: then it holds nothing, and cannot be read.
fn is_over(pid: i32) -> bool {
    match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        Ok(stat) => plain::is_over(&stat),
        Err(why) => why.kind() == ErrorKind::NotFound,
    }
}

/// The programs that this one started itself.
fn children(parent: i32) -> Option<Vec<i32>> {
    let Ok(threads) = std::fs::read_dir(format!("/proc/{parent}/task")) else {
        return is_over(parent).then(Vec::new);
    };
    let mut all = Vec::new();
    for thread in threads.flatten() {
        match std::fs::read_to_string(thread.path().join("children")) {
            Ok(text) => all.extend(text.split_whitespace().filter_map(|word| word.parse::<i32>().ok())),
            // A thread that is still there and does not say it hides them.
            Err(_) if thread.path().exists() => return None,
            Err(_) => {}
        }
    }
    Some(all)
}

/// The programs that this one started, and those that they started. One with
/// a window of its own is judged by itself, so the way down ends there.
fn started_by(pid: i32, has_window: &impl Fn(i32) -> bool) -> Option<Vec<i32>> {
    let (mut all, mut at) = (vec![pid], 0);
    while let Some(parent) = all.get(at).copied() {
        all.extend(children(parent)?.into_iter().filter(|child| !has_window(*child)));
        at += 1;
    }
    Some(all.split_off(1))
}

/// What holds for all of them: one terminal is enough, and without one, one
/// that nobody knows of.
fn together(found: impl Iterator<Item = Option<bool>>) -> Option<bool> {
    let mut all = Some(false);
    for one in found {
        match one {
            Some(true) => return one,
            Some(false) => {}
            None => all = None,
        }
    }
    all
}

/// Whether a terminal is behind this window. Some editors keep theirs in a
/// program of its own, which the window's program started.
fn has_terminal(pid: i32, has_window: &impl Fn(i32) -> bool) -> Option<bool> {
    if holds_terminal(pid)? {
        return Some(true);
    }
    let below = started_by(pid, has_window)?.into_iter();
    together(below.map(|child| holds_terminal(child).or_else(|| is_over(child).then_some(false))))
}

/// What a window is, from what is known of it. Any program can call itself
/// System Settings, so such a name opens nothing that holds a terminal.
fn judge(is_secret: bool, is_persons: bool, is_named: bool, holds: impl FnOnce() -> Option<bool>) -> Kind {
    if is_secret || (is_persons && is_named) {
        return Kind::Hidden;
    }
    if is_named {
        return Kind::Terminal;
    }
    judge_held(is_persons, holds())
}

fn judge_held(is_persons: bool, held: Option<bool>) -> Kind {
    match (held, is_persons) {
        (Some(false), true) => Kind::Persons,
        (Some(false), false) => Kind::Open,
        (Some(true), false) => Kind::Terminal,
        _ => Kind::Hidden,
    }
}

/// Whether this program may bring the yes to a terminal: only the one that
/// brought the yes to the desktop, and that shows Stop.
pub fn brings_yes(pid: Option<i32>, shell: Option<i32>) -> bool {
    pid.is_some() && pid == shell
}

impl Wm {
    /// What this window is to an agent.
    pub fn kind_of(&self, id: u32) -> Kind {
        let Some(top) = self.windows.get(&id).and_then(|w| w.toplevel()) else {
            return Kind::Hidden;
        };
        let told = self.told(top);
        let app = told.app.to_ascii_lowercase();
        let of_shell = told.pid.is_some() && told.pid == self.agents.shell();
        let is_persons = PERSONS_ONLY.contains(&app.as_str()) || of_shell;
        judge(self.is_secret(id), is_persons, hand::is_terminal(&app), || {
            let shown = self.programs_shown();
            let found = told
                .pid
                .and_then(|pid| has_terminal(pid, &|child| shown.contains(&child)));
            self.agents.held.borrow_mut().after(id, found)
        })
    }

    /// The programs that show a window themselves.
    fn programs_shown(&self) -> Vec<i32> {
        let tops = self.windows.values().filter_map(|w| w.toplevel());
        tops.filter_map(|top| self.told(top).pid).collect()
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
        let window = u32::try_from(window)
            .ok()
            .filter(|w| self.windows.contains_key(w))
            .ok_or(("no_window", "there is no such window"))?;
        if self.agents.asker == id && self.agents.terminals.is_refused(window) {
            return Err((
                "no_terminal",
                "the person did not allow this terminal. Do not ask again",
            ));
        }
        self.agent_may(id)?;
        if !self.needs_terminal_question(window)? {
            return Ok(());
        }
        self.ask_for_terminal(window)
    }

    fn needs_terminal_question(&self, window: u32) -> Result<bool, No> {
        match self.kind_of(window) {
            Kind::Open => Ok(false),
            Kind::Terminal if self.agents.terminals.may(window) => Ok(false),
            Kind::Terminal => Ok(true),
            Kind::Persons | Kind::Hidden => Err(("off_limits", "only a person uses this window")),
        }
    }

    fn ask_for_terminal(&mut self, window: u32) -> Result<(), No> {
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
    use super::{Kind, brings_yes, has_terminal, holds_terminal, is_among, is_over, judge, together};
    use std::{
        io::{BufRead, BufReader, ErrorKind},
        process::{Command, Stdio},
    };

    /// Starts a program of this kind, says its number, and waits.
    const EDITOR: &str = r#"
import subprocess, sys
held = subprocess.Popen([sys.executable, "-c", sys.argv[1]], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
held.stdout.readline()
print(held.pid, flush=True)
sys.stdin.read()
"#;

    /// What `look` finds of an editor and of the program that it started.
    fn beside<T>(child: &str, look: impl Fn(i32, i32) -> T) -> Result<T, Box<dyn std::error::Error>> {
        let mut editor = Command::new("python3")
            .args(["-c", EDITOR, child])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut line = String::new();
        BufReader::new(editor.stdout.take().ok_or("no output")?).read_line(&mut line)?;
        let found = look(i32::try_from(editor.id())?, line.trim().parse()?);
        drop(editor.stdin.take());
        editor.wait()?;
        Ok(found)
    }

    #[test]
    fn a_program_that_cannot_be_read_may_hold_a_terminal() {
        assert_eq!(has_terminal(-1, &|_| false), None);
        assert_eq!(super::children(-1), Some(Vec::new()));
        let own = i32::try_from(std::process::id()).ok();
        assert!(own.and_then(holds_terminal).is_some(), "this one can be read");
    }

    #[test]
    fn a_name_that_only_a_person_uses_opens_no_terminal() {
        let of = |is_persons, is_named, holds| judge(false, is_persons, is_named, || holds);
        assert_eq!(of(true, false, Some(false)), Kind::Persons);
        for holds in [Some(true), None] {
            assert_eq!(of(true, false, holds), Kind::Hidden, "{holds:?}");
        }
        assert_eq!(of(true, true, Some(false)), Kind::Hidden, "the shell shows no terminal");
    }

    #[test]
    fn only_the_program_that_shows_stop_brings_a_yes_to_a_terminal() {
        assert!(brings_yes(Some(7), Some(7)));
        assert!(!brings_yes(Some(8), Some(7)), "another one drew a question too");
        assert!(!brings_yes(None, None) && !brings_yes(None, Some(7)));
    }

    #[test]
    fn every_other_window_is_judged_by_its_name_and_by_what_it_holds() {
        let of = |is_named, holds| judge(false, false, is_named, || holds);
        assert_eq!(of(true, Some(false)), Kind::Terminal);
        assert_eq!(of(false, Some(false)), Kind::Open);
        assert_eq!(of(false, Some(true)), Kind::Terminal);
        assert_eq!(of(false, None), Kind::Hidden);
        assert_eq!(
            judge(true, false, true, || Some(false)),
            Kind::Hidden,
            "the person keeps it private"
        );
    }

    #[test]
    fn an_editor_whose_terminal_is_in_another_program_has_one() -> Result<(), Box<dyn std::error::Error>> {
        let holds = "import os, sys; os.open('/dev/ptmx', os.O_RDWR); print(flush=True); sys.stdin.read()";
        let found = beside(holds, |window, child| {
            [
                holds_terminal(window),
                has_terminal(window, &|_| false),
                has_terminal(window, &|pid| pid == child),
            ]
        })?;
        assert_eq!(
            found,
            [Some(false), Some(true), Some(false)],
            "a child with a window is judged by itself"
        );
        Ok(())
    }

    #[test]
    fn a_child_that_hides_what_it_holds_may_hold_a_terminal() -> Result<(), Box<dyn std::error::Error>> {
        // As a program does that keeps passwords (PR_SET_DUMPABLE is 4).
        let hides = "import ctypes, sys; ctypes.CDLL(None).prctl(4, 0); print(flush=True); sys.stdin.read()";
        let (all, child) = beside(hides, |window, child| {
            (has_terminal(window, &|_| false), holds_terminal(child))
        })?;
        // The system's own user reads it all the same, and then it holds none.
        assert_eq!(all, child);
        Ok(())
    }

    #[test]
    fn a_file_that_cannot_be_read_may_be_a_terminal() {
        let open = |last: Result<&str, ErrorKind>| {
            let files = [Ok("/dev/null"), last, Ok("/dev/null")];
            is_among(files.into_iter().map(|file| Ok(file?.into())))
        };
        assert_eq!(open(Ok("/dev/pts/ptmx")), Some(true));
        assert_eq!(open(Err(ErrorKind::PermissionDenied)), None);
        assert_eq!(open(Err(ErrorKind::NotFound)), Some(false), "it was just closed");
    }

    #[test]
    fn a_child_that_has_ended_holds_nothing() -> Result<(), Box<dyn std::error::Error>> {
        let ends = "print(flush=True)";
        let found = beside(ends, |window, child| {
            while !is_over(child) {
                std::thread::yield_now();
            }
            has_terminal(window, &|_| false)
        })?;
        assert_eq!(found, Some(false));
        assert!(is_over(-1), "nor does one that is gone");
        Ok(())
    }

    #[test]
    fn one_terminal_is_enough_and_one_unknown_program_is_no_no() {
        let all = |found: &[Option<bool>]| together(found.iter().copied());
        assert_eq!(all(&[]), Some(false));
        assert_eq!(all(&[Some(false), None, Some(false)]), None);
        assert_eq!(all(&[None, Some(true)]), Some(true));
    }
}
