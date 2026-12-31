// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The permission of an agent: a program that works for a person and sees
//! the desktop.
//!
//! [`makiniri_rules::agent::Grant`] holds the rule; this file tells it what
//! happened. The permission belongs to the connection on which the agent
//! asked, and is kept nowhere else. A yes counts only after a press of a
//! person on the question, so no program can answer for them. It ends when
//! the person stops it, when the screen locks, and when the agent or the
//! shell that shows the Stop button is gone.

use crate::{
    acts::{No, Shown},
    kept::kept,
    noted::Noted,
    terminals::{Kind, brings_yes},
    tools::Tools,
    wm::Wm,
};
use makiniri_desk::{
    setup::Agents as May,
    terminals::{Held, Terminals},
};
use makiniri_ipc::{Agent, Asks, agent_changed, agent_state, agent_windows, failed, handled};
use makiniri_rules::agent::{Event, Grant};
use smithay::{
    backend::input::{KeyState, Keycode},
    desktop::layer_map_for_output,
    reexports::wayland_server::{Resource, protocol::wl_surface::WlSurface},
    utils::{Logical, Point},
};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    path::PathBuf,
    time::{Duration, Instant},
};

/// The shell's own name for the surface with the question.
const QUESTION: &str = "beonux:agent";
/// Nobody reads a question faster: an earlier press was meant for what was
/// there before.
pub const READ: Duration = Duration::from_secs(1);
/// So long after a person last used the desktop, the agent may begin.
const QUIET: Duration = Duration::from_secs(1);
/// A question without an answer is a no after this time, and after a no
/// there is no other question for as long.
const WAIT: Duration = Duration::from_secs(60);
/// How long a press counts: the shell answers it at once.
const PRESS: Duration = Duration::from_secs(1);
/// Return, space and Enter on the number pad, as xkb counts keys.
const CHOOSES: [u32; 3] = [36, 65, 104];

/// The one that asked last, and how it stands.
pub struct Agents {
    grant: Grant,
    /// The connection that has the permission.
    pub asker: u64,
    pub asks: Asks,
    /// The program that showed the question, and shows Stop.
    shell: Option<i32>,
    pub asked: Instant,
    /// Since when the question is on the screen.
    pub read: Option<Instant>,
    /// When a person last used the desktop.
    used: Instant,
    /// The person has just answered, and still moves the pointer.
    begins: bool,
    /// The last press on a part of the shell: when, whose, and on what.
    press: Option<(Instant, i32, String)>,
    /// Connections that were refused, and with which word.
    refused: BTreeMap<u64, &'static str>,
    /// When the person last said no.
    no: Option<Instant>,
    /// Why the last permission ended.
    why: &'static str,
    /// What the shell and the agent heard last.
    told: (Option<Asks>, &'static str),
    /// How many pictures were made. Each has its number.
    pub pictures: u64,
    /// What the newest one shows.
    pub shown: Shown,
    /// The window in use when the agent last saw or chose one.
    pub used_window: Option<u32>,
    /// What it did, for the person to read later.
    pub noted: Noted,
    /// What the person said about each terminal.
    pub terminals: Terminals,
    /// The windows that held one, whoever asks.
    pub held: RefCell<Held>,
    /// The question about a tool.
    pub tools: Tools,
}

impl Default for Agents {
    fn default() -> Self {
        let now = Instant::now();
        Self {
            grant: Grant::None,
            asker: 0,
            asks: Asks {
                serial: 0,
                name: String::new(),
                program: String::new(),
                uses: false,
                state: "asked",
                terminal: None,
            },
            shell: None,
            asked: now,
            read: None,
            used: now,
            begins: false,
            press: None,
            refused: BTreeMap::new(),
            no: None,
            why: "gone",
            told: (None, "ended"),
            pictures: 0,
            shown: Shown::default(),
            used_window: None,
            noted: Noted::default(),
            terminals: Terminals::default(),
            held: RefCell::default(),
            tools: Tools::default(),
        }
    }
}

impl Agents {
    /// The rule needs a look when no event comes: time goes by.
    pub fn waits(&self) -> bool {
        self.asks_now() || self.begins || self.tools.asks_now()
    }

    /// Whether a question waits for the person: about the desktop, or about
    /// a terminal.
    pub fn asks_now(&self) -> bool {
        self.grant == Grant::Asked || self.terminals.asked().is_some()
    }

    /// Whether the person allowed more than looking.
    pub fn may_use(&self) -> bool {
        self.asks.uses
    }

    /// The program with the Stop button.
    pub fn shell(&self) -> Option<i32> {
        self.shell
    }

    /// Whether the agent may act in a place now. `closed` and `same` are as
    /// the rule has them.
    pub fn may_act(&self, closed: bool, same: bool) -> bool {
        !self.begins && self.grant.may_act(self.asks.uses, closed, same)
    }

    /// Write down how it stands, for the person to read later.
    fn keep(&self, end: &str) {
        self.noted.keep(&self.asks.name, self.asks.uses, end);
    }

    /// What the shell shows.
    fn seen(&self) -> Option<Asks> {
        let state = match self.grant {
            Grant::None => return None,
            _ if self.asks_now() => "asked",
            Grant::Asked | Grant::Working => "working",
            Grant::Paused => "paused",
        };
        Some(Asks {
            state,
            ..self.asks.clone()
        })
    }

    /// What the agent hears. It works only once the person rests.
    fn heard(&self) -> &'static str {
        match self.grant {
            Grant::None => "ended",
            _ if self.asks_now() => "asked",
            Grant::Working if self.begins => self.told.1,
            Grant::Asked | Grant::Working => "working",
            Grant::Paused => "paused",
        }
    }
}

pub const ASKING: No = ("asking", "the person has not answered yet");

/// A refusal: its word, and a sentence.
fn no(word: &str, why: &str) -> String {
    failed(&format!("{word}: {why}"))
}

impl Wm {
    /// Answer what a program asks about agents.
    pub fn agent_asked(&mut self, id: u64, pid: Option<i32>, asked: Agent) -> String {
        match asked {
            Agent::Ask { name, uses } => self.agent_asks(id, pid, name, uses),
            Agent::Answer { serial, yes, uses } => self.agent_answered(serial, yes.then_some(uses), pid),
            Agent::Resume => self.agent_goes_on(pid),
            Agent::Stop => {
                self.end_agent("stopped");
                handled()
            }
            Agent::End => {
                if self.agents.asker == id {
                    self.end_agent("gone");
                }
                handled()
            }
            Agent::Terminal(window) => {
                let said = self.agent_asks_terminal(id, window);
                said.map_or_else(|(word, why)| no(word, why), |()| handled())
            }
            Agent::Windows | Agent::See { .. } | Agent::Act(_) => match (self.agent_may(id), asked) {
                (Err((word, why)), _) => no(word, why),
                (Ok(()), Agent::See { window, largest }) => self.agent_sees(window, largest),
                (Ok(()), Agent::Act(act)) => self.agent_acts(&act).unwrap_or_else(|(word, why)| no(word, why)),
                (Ok(()), _) => self.agent_windows(),
            },
        }
    }

    fn agent_asks(&mut self, id: u64, pid: Option<i32>, name: String, uses: bool) -> String {
        if self.setup.agents == May::Off {
            return no(
                "off",
                "the person has not let agents ask, in System Settings under Privacy",
            );
        }
        if self.locked.state.hides() {
            return no("locked", "the screen is locked");
        }
        if let Some(word) = self.agents.refused.get(&id) {
            return no(word, "the person said no. Do not ask again");
        }
        if self.agents.no.is_some_and(|then| then.elapsed() < WAIT) {
            return no("refused", "the person has just said no to an agent");
        }
        if !self.agents.grant.accepts() || self.agents.tools.asks_now() {
            return no("busy", "an agent has asked already");
        }
        // From now on it is remembered which windows hold a terminal.
        let _ = self.closed_windows();
        let agents = &mut self.agents;
        agents.grant = agents.grant.after(Event::Ask);
        agents.asker = id;
        agents.asks.serial += 1;
        (agents.asks.name, agents.asks.uses) = (name, uses);
        agents.asks.program = pid.and_then(started_by).unwrap_or_default();
        (agents.shell, agents.read, agents.begins) = (None, None, false);
        (agents.shown, agents.used_window) = (Shown::default(), None);
        (agents.asked, agents.noted) = (Instant::now(), Noted::new());
        (agents.terminals, agents.asks.terminal) = (Terminals::default(), None);
        handled()
    }

    /// The person says no, or yes, and whether it may click and type too.
    fn agent_answered(&mut self, serial: u64, yes: Option<bool>, pid: Option<i32>) -> String {
        if !self.agents.asks_now() || self.agents.asks.serial != serial {
            return no("not_granted", "there is no such question");
        }
        let terminal = self.agents.terminals.asked().is_some();
        let Some(uses) = yes else {
            if terminal {
                self.terminal_answered(false);
            } else {
                self.end_agent("refused");
            }
            return handled();
        };
        let read = self.agents.read.is_some_and(|since| since.elapsed() >= READ);
        let is_stranger = terminal && !brings_yes(pid, self.agents.shell);
        if is_stranger || !self.agent_pressed(pid, |name| name == QUESTION) || !read {
            return no("not_granted", "only a person can allow this, on the question");
        }
        if terminal {
            self.terminal_answered(true);
            return handled();
        }
        self.agents.shell = pid;
        self.agents.asks.uses &= uses;
        self.agent_begins(Event::Yes);
        self.agents.keep("working");
        handled()
    }

    fn agent_goes_on(&mut self, pid: Option<i32>) -> String {
        let shell = pid.is_some() && pid == self.agents.shell;
        if self.agents.grant != Grant::Paused || self.agents.asks_now() || !shell || !self.agent_pressed(pid, |_| true)
        {
            return no("not_granted", "only a person can let an agent go on");
        }
        self.agent_begins(Event::Resume);
        handled()
    }

    pub fn agent_begins(&mut self, answer: Event) {
        self.agents.grant = self.agents.grant.after(answer);
        self.agents.begins = true;
        self.agents.used = Instant::now();
    }

    /// Whether this connection may see something now.
    pub fn agent_may(&self, id: u64) -> Result<(), No> {
        if let Some(word) = self.agents.refused.get(&id) {
            return Err((word, "the person said no. Do not ask again"));
        }
        if self.agents.asker != id || self.agents.grant == Grant::None {
            return Err(("not_granted", "ask first"));
        }
        if self.locked.state.hides() || self.card.as_ref().is_none_or(|c| !c.active) {
            return Err(("locked", "the desktop is not on the screen"));
        }
        if self.agents.asks_now() {
            return Err(ASKING);
        }
        if !self.agents.grant.works() || self.agents.begins {
            return Err(("paused", "the person uses the computer"));
        }
        Ok(())
    }

    /// The windows that an agent may know of. The title of a terminal often
    /// says what runs in it, so it needs the yes too.
    fn agent_windows(&self) -> String {
        let windows = self.desk.listed().into_iter().filter_map(|w| match self.kind_of(w.id) {
            Kind::Hidden => None,
            Kind::Terminal if !self.agents.terminals.may(w.id) => Some((w.id.into(), w.app, String::new())),
            _ => Some((w.id.into(), w.app, w.title)),
        });
        agent_windows(&windows.collect::<Vec<_>>())
    }

    /// Whether this window is kept from those that the screen is shared with.
    pub fn is_secret(&self, id: u32) -> bool {
        self.is_veiled(&self.setup.veil.shared, id) || self.is_veiled(&self.setup.veil.pictures, id)
    }

    /// A person used a device. From here on the agent sees nothing.
    pub fn person_is_here(&mut self) {
        let agents = &mut self.agents;
        // The hand that pressed Allow still moves: the agent waits longer.
        if !agents.begins {
            agents.grant = agents.grant.after(Event::Touch);
        }
        agents.used = Instant::now();
    }

    /// The person stops the agent with a key, whatever program has the
    /// others. Whether there was one.
    pub fn stops_agent(&mut self) -> bool {
        let there = self.agents.grant != Grant::None;
        self.end_agent("stopped");
        there
    }

    fn end_agent(&mut self, why: &'static str) {
        let agents = &mut self.agents;
        if agents.grant == Grant::None {
            return;
        }
        agents.grant = agents.grant.after(Event::End);
        (agents.begins, agents.why) = (false, why);
        (agents.terminals, agents.asks.terminal) = (Terminals::default(), None);
        agents.keep(why);
        if matches!(why, "refused" | "stopped") {
            agents.refused.insert(agents.asker, why);
            agents.no = Some(Instant::now());
        }
        if let Some(folder) = agent_folder() {
            let _ = std::fs::remove_dir_all(folder);
        }
    }

    /// See what time and others did to the permission, and tell of it.
    pub fn check_agent(&mut self) {
        if self.agents.grant != Grant::None {
            if let Some(why) = self.agent_lost() {
                self.end_agent(why);
            }
            self.agent_waited();
        }
        self.tell_of_agent();
    }

    /// Why the permission cannot go on.
    fn agent_lost(&self) -> Option<&'static str> {
        let agents = &self.agents;
        if self.locked.state.hides() {
            Some("locked")
        } else if !self.shell.is_here(agents.asker) {
            Some("gone")
        } else if self.setup.agents == May::Off || agents.shell.is_some_and(|pid| !self.shell.listens(pid)) {
            Some("stopped")
        } else {
            (agents.grant == Grant::Asked && agents.asked.elapsed() >= WAIT).then_some("refused")
        }
    }

    fn agent_waited(&mut self) {
        self.agents.terminals.keep(|id| self.windows.contains_key(&id));
        let late = self.agents.asked.elapsed() >= WAIT;
        if self.agents.terminals.asked().is_some() && late {
            self.terminal_answered(false);
        }
        if self.agents.terminals.asked().is_none() {
            self.agents.asks.terminal = None;
        }
        if self.agents.asks_now() && self.agents.read.is_none() && self.shows_part(QUESTION) {
            self.agents.read = Some(Instant::now());
        }
        let holds = !self.keyboard.pressed_keys().is_empty() || self.mouse.is_grabbed();
        if self.agents.begins && !holds && self.agents.used.elapsed() >= QUIET {
            self.agents.begins = false;
        }
    }

    /// Whether a part of the shell with this name is on a screen.
    pub fn shows_part(&self, name: &str) -> bool {
        let shows = |output| layer_map_for_output(output).layers().any(|l| l.namespace() == name);
        self.outputs().iter().any(shows)
    }

    fn tell_of_agent(&mut self) {
        let (seen, heard) = (self.agents.seen(), self.agents.heard());
        if self.agents.told.1 != heard {
            self.agents.told.1 = heard;
            let why = (heard == "ended").then_some(self.agents.why);
            self.shell.tell(self.agents.asker, &agent_state(heard, why));
        }
        if self.agents.told.0 != seen {
            let silent = seen.as_ref().map(Asks::without_title);
            self.tell_each(&[agent_changed(seen.as_ref())], &[agent_changed(silent.as_ref())]);
            self.agents.told.0 = seen;
        }
    }

    /// What a program that begins to listen must know.
    pub fn agent_now(&self, is_agent: bool) -> String {
        let told = self.agents.told.0.as_ref();
        let silent = told.filter(|_| is_agent).map(Asks::without_title);
        agent_changed(silent.as_ref().or(told))
    }

    /// A button or a finger went down or up here.
    pub fn note_agent(&mut self, at: Point<f64, Logical>) {
        if let Some((surface, _)) = self.under(at) {
            self.press_on(&surface);
        }
    }

    /// Return and space press the button that has the keyboard.
    pub fn note_agent_key(&mut self, code: Keycode, state: KeyState) {
        let chooses = state == KeyState::Pressed && CHOOSES.contains(&code.raw());
        if let Some(surface) = self.keyboard.current_focus().filter(|_| chooses) {
            self.press_on(&surface);
        }
    }

    fn press_on(&mut self, surface: &WlSurface) {
        let owner = surface.client().and_then(|c| c.get_credentials(&self.display).ok());
        let layer = self.layer_of(surface);
        self.agents.press = owner
            .zip(layer)
            .map(|(owner, layer)| (Instant::now(), owner.pid, layer.namespace().to_owned()));
    }

    /// Whether a person has just pressed something that this program drew.
    /// One press is good for one answer.
    pub fn agent_pressed(&mut self, asker: Option<i32>, on: fn(&str) -> bool) -> bool {
        let press = self
            .agents
            .press
            .take_if(|(_, owner, name)| asker == Some(*owner) && on(name));
        press.is_some_and(|(when, ..)| when.elapsed() < PRESS)
    }
}

/// The program that started this one: the server that an agent brings along
/// is the same for all of them.
fn started_by(pid: i32) -> Option<String> {
    let about = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    let parent = about.lines().find_map(|line| line.strip_prefix("PPid:"))?.trim();
    let program = std::fs::read_link(format!("/proc/{parent}/exe")).ok()?;
    Some(program.display().to_string())
}

/// Where the pictures are, until the agent has read them. Only this user can
/// open it.
pub fn agent_folder() -> Option<PathBuf> {
    let folder = std::env::var_os("XDG_RUNTIME_DIR");
    kept(folder.ok_or("not set"), "XDG_RUNTIME_DIR").map(|f| PathBuf::from(f).join("beonux-agent"))
}
