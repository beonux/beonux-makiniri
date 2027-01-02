// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The socket on which the top bar and the dock ask and listen.

use crate::kept::kept;
use crate::{named::may_look, terminals::Kind, wm::Wm};
use makiniri_desk::{Desk, Effect};
use makiniri_ipc::{Inbox, Key, Outbox, Request, State, chosen, failed, handled, shaped, shot};
use smithay::reexports::{
    calloop::{Interest, LoopHandle, Mode, PostAction, generic::Generic},
    rustix::net::sockopt::socket_peercred,
};
use std::{
    collections::BTreeMap,
    error::Error,
    io::{ErrorKind, Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::PathBuf,
};

/// One program that asks.
struct Asker {
    /// Its place among all.
    id: u64,
    stream: UnixStream,
    inbox: Inbox,
    outbox: Outbox,
    /// It hears of every change.
    listens: bool,
    /// It has asked something that only an agent asks.
    is_agent: bool,
    /// The number of its process.
    pid: Option<i32>,
}

/// All of them, and what they know.
pub struct Shell {
    askers: BTreeMap<u64, Asker>,
    last: u64,
    told: Option<State>,
    /// The shortcuts that were used and that it has not heard of yet.
    pub signs: Vec<String>,
    pub path: PathBuf,
}

impl Drop for Shell {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

impl Asker {
    /// Send what fits now; the rest goes when there is room.
    fn send(&mut self) -> Result<(), ErrorKind> {
        while !self.outbox.next().is_empty() {
            match self.stream.write(self.outbox.next()) {
                Ok(0) => return Err(ErrorKind::WriteZero),
                Ok(count) => self.outbox.wrote(count),
                Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(()),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(e.kind()),
            }
        }
        Ok(())
    }

    fn say(&mut self, lines: &[String]) -> Result<(), ErrorKind> {
        for line in lines {
            self.outbox.push(line).map_err(|_| ErrorKind::OutOfMemory)?;
        }
        self.send()
    }

    /// The whole lines that arrived; none left to come is an error.
    fn read(&mut self) -> Result<Vec<String>, ErrorKind> {
        let (mut lines, mut bytes) = (Vec::new(), [0; 4096]);
        while self.read_chunk(&mut bytes, &mut lines)? {}
        Ok(lines)
    }

    fn read_chunk(&mut self, bytes: &mut [u8; 4096], lines: &mut Vec<String>) -> Result<bool, ErrorKind> {
        match self.stream.read(bytes) {
            Ok(0) if lines.is_empty() => Err(ErrorKind::UnexpectedEof),
            Ok(0) => Ok(false),
            Ok(n) => {
                lines.extend(self.inbox.push(&bytes[..n]).map_err(|_| ErrorKind::OutOfMemory)?);
                Ok(true)
            }
            Err(e) => read_err(e.kind()),
        }
    }
}

fn read_err(kind: ErrorKind) -> Result<bool, ErrorKind> {
    match kind {
        ErrorKind::WouldBlock => Ok(false),
        ErrorKind::Interrupted => Ok(true),
        other => Err(other),
    }
}

impl Shell {
    /// Open the socket, in the folder only this user can read.
    pub fn listen(events: &LoopHandle<'static, Wm>) -> Result<Self, Box<dyn Error>> {
        let folder = std::env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR is not set")?;
        let path = PathBuf::from(folder).join(format!("makiniri.{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let socket = UnixListener::bind(&path)?;
        socket.set_nonblocking(true)?;
        println!("NIRI_SOCKET={}", path.display());
        events.insert_source(Generic::new(socket, Interest::READ, Mode::Level), |_, socket, wm| {
            while let Ok((stream, _)) = socket.accept() {
                kept(wm.joined(stream), "a program could not ask");
            }
            Ok(PostAction::Continue)
        })?;
        Ok(Self {
            askers: BTreeMap::new(),
            last: 0,
            told: None,
            signs: Vec::new(),
            path,
        })
    }

    /// Whether this connection is still there.
    pub fn is_here(&self, id: u64) -> bool {
        self.askers.contains_key(&id)
    }

    /// Whether this program hears of every change.
    pub fn listens(&self, pid: i32) -> bool {
        self.askers.values().any(|a| a.listens && a.pid == Some(pid))
    }

    /// One line for one program.
    pub fn tell(&mut self, id: u64, line: &str) {
        let line = [line.to_owned()];
        self.askers.retain(|at, asker| *at != id || asker.say(&line).is_ok());
    }
}

/// Most concurrent IPC clients accepted on the control socket, so a client
/// flood cannot exhaust file descriptors or compositor memory.
const MAX_ASKERS: usize = 128;

fn may_accept(open: usize) -> bool {
    open < MAX_ASKERS
}

/// Whether a program may write a picture of a window to a file. An agent asks
/// for its pictures in its own way, where the person has a word.
fn may_shoot(is_agent: bool, is_named: impl FnOnce() -> bool) -> bool {
    !is_agent && is_named()
}

impl Wm {
    fn joined(&mut self, stream: UnixStream) -> Result<(), Box<dyn Error>> {
        if !may_accept(self.shell.askers.len()) {
            return Err("too many socket connections".into());
        }
        stream.set_nonblocking(true)?;
        self.shell.last += 1;
        let (id, watched) = (self.shell.last, stream.try_clone()?);
        self.events
            .insert_source(Generic::new(watched, Interest::BOTH, Mode::Edge), move |_, _, wm| {
                Ok(if wm.heard(id) {
                    PostAction::Continue
                } else {
                    PostAction::Remove
                })
            })?;
        let asker = Asker {
            id,
            pid: socket_peercred(&stream).ok().map(|who| who.pid.as_raw_nonzero().get()),
            stream,
            inbox: Inbox::default(),
            outbox: Outbox::default(),
            listens: false,
            is_agent: false,
        };
        self.shell.askers.insert(id, asker);
        Ok(())
    }

    /// Answer what program `id` asked. False when it is gone.
    fn heard(&mut self, id: u64) -> bool {
        let Some(mut asker) = self.shell.askers.remove(&id) else {
            return false;
        };
        let done = asker.read().and_then(|lines| {
            for line in lines {
                let answers = self.answer(&mut asker, &line);
                asker.say(&answers)?;
            }
            asker.send()
        });
        let stays = done.is_ok();
        if stays {
            self.shell.askers.insert(id, asker);
        }
        stays
    }

    fn answer(&mut self, asker: &mut Asker, line: &str) -> Vec<String> {
        let request = match Request::parse(line) {
            Ok(request) => request,
            Err(why) => return vec![failed(&why)],
        };
        if request == Request::Keys {
            return vec![self.tell_signs()];
        }
        if let Request::Agent(asked) = request {
            asker.is_agent |= asked.is_from_agent();
            return vec![self.agent_asked(asker.id, asker.pid, asked)];
        }
        if let Request::Tool(asked) = request {
            return vec![self.tool_asked(asker.id, asker.pid, asked)];
        }
        let Request::Act(action) = &request else {
            let state = self.state_for(asker.is_agent);
            let mut lines = vec![state.answer(&request, env!("CARGO_PKG_VERSION"))];
            if request == Request::EventStream {
                lines.extend(self.begins_to_listen(asker, &state));
            }
            return lines;
        };
        if let Some(why) = self.may_not(asker, action) {
            return vec![failed(why)];
        }
        self.dirty = true;
        vec![match self.desk.act(action) {
            Ok(effect) => {
                if let Some(effect) = &effect {
                    self.carry_out(effect);
                }
                match effect {
                    Some(Effect::ShapeScreen(name, _)) => shaped(self.outputs().iter().any(|o| o.name() == name)),
                    _ => handled(),
                }
            }
            Err(why) => failed(&why),
        }]
    }

    /// All that a program must know that hears of every change from now on.
    fn begins_to_listen(&mut self, asker: &mut Asker, state: &State) -> Vec<String> {
        asker.listens = true;
        // Those who listen already hear of this state first, so that
        // everyone's next news starts from the same one.
        self.tell_shell();
        let mut lines = state.events(None);
        lines.push(self.touch_used());
        lines.push(self.agent_now(asker.is_agent));
        lines.push(self.tool_now(asker.is_agent));
        lines.push(self.awake_now());
        lines
    }

    /// Why this program may not do this now.
    fn may_not(&mut self, asker: &Asker, action: &makiniri_ipc::Action) -> Option<&'static str> {
        // A locked desktop is not to be changed, only its screens.
        if self.locked.state.hides() && !matches!(action, makiniri_ipc::Action::Screens(_)) {
            return Some("the screen is locked");
        }
        if Desk::needs_a_person(action) && !self.pill_clicked(asker.pid) {
            return Some("only a person can choose this, on the pill or with its keys");
        }
        if matches!(action, makiniri_ipc::Action::Keyboard(Key::Type { .. })) && !self.may_type(asker.pid) {
            return Some("only the keyboard on the screen types, while a person touches it");
        }
        let named = || may_look(asker.pid, self.setup.pictures.as_deref());
        if matches!(action, makiniri_ipc::Action::ShootWindow { .. }) && !may_shoot(asker.is_agent, named) {
            return Some("only the programs that the settings name take pictures, and an agent asks with See");
        }
        None
    }

    pub fn ask_to_close(&self, ids: &[u32]) {
        let windows = ids.iter().filter_map(|id| self.windows.get(id));
        for top in windows.filter_map(|w| w.toplevel()) {
            top.send_close();
        }
    }

    /// Those who listen hear what a person chose for a window.
    fn tell_choice(&mut self, id: u32, name: &str) {
        self.tell_all(&chosen(id.into(), name));
    }

    /// One line for all who listen.
    pub fn tell_all(&mut self, line: &str) {
        let lines = [line.to_owned()];
        self.tell_each(&lines, &lines);
    }

    /// These lines for all who listen, and others for the agents among them.
    pub fn tell_each(&mut self, lines: &[String], agents: &[String]) {
        let told = |a: &mut Asker| a.say(if a.is_agent { agents } else { lines }).is_ok();
        self.shell.askers.retain(|_, a| !a.listens || told(a));
    }

    /// All there is to tell a program. An agent hears no title that says what
    /// a terminal does: it asks for the terminal, and then for the windows.
    fn state_for(&self, is_agent: bool) -> State {
        let state = self.desk.state();
        if is_agent {
            state.without_titles(&self.closed_windows())
        } else {
            state
        }
    }

    /// The windows that an agent does not see without a question.
    pub fn closed_windows(&self) -> Vec<u64> {
        let ids = self.windows.keys().copied();
        let closed = ids.filter(|id| !matches!(self.kind_of(*id), Kind::Open | Kind::Persons));
        closed.map(u64::from).collect()
    }

    /// The shortcuts of this turn, after all that they changed.
    pub fn tell_signs_used(&mut self) {
        for line in std::mem::take(&mut self.shell.signs) {
            self.tell_all(&line);
        }
    }

    pub fn carry_out(&mut self, effect: &Effect) {
        match effect {
            Effect::Quit => self.running = false,
            Effect::Reload => self.reload(),
            Effect::Shoot(id, path, pointer) => self.shoot_and_tell(*id, path, *pointer),
            Effect::ShapeScreen(name, shape) => {
                self.wishes.push((name.clone(), *shape));
                self.shape_screens();
            }
            Effect::Screens(on) => self.light_screens(*on),
            Effect::Close(ids) => self.ask_to_close(ids),
            other => self.carry_out_shell(other),
        }
    }

    fn carry_out_shell(&mut self, effect: &Effect) {
        match effect {
            Effect::Keyboard(Key::Type { code, level, ctrl }) => self.type_key(*code, *level, *ctrl),
            Effect::Keyboard(Key::NextLayout) => self.next_layout(),
            Effect::Agent(id) => self.start_agent_beside(*id),
            Effect::Tell(id, name) => self.tell_choice(*id, name),
            Effect::Commit { lead, close } => {
                self.tell_choice(*lead, "commit");
                self.ask_to_close(close);
            }
            _ => {}
        }
    }

    fn shoot_and_tell(&mut self, id: u32, path: &str, pointer: bool) {
        let done = self.shoot(id, path, pointer);
        if kept(done, format_args!("no picture of window {id}")).is_some() {
            self.tell_all(&shot(path));
        }
    }

    fn start_agent_beside(&mut self, id: u32) {
        let words = self.setup.agent.clone().unwrap_or_default();
        if let Some(pid) = self.programs.start(&words) {
            self.desk.agent_started(pid, id);
        }
    }

    /// Tell those who listen what changed.
    pub fn tell_shell(&mut self) {
        let state = self.desk.state();
        if self.shell.told.as_ref() == Some(&state) {
            return;
        }
        let news = state.events(self.shell.told.as_ref());
        // To know what a window is takes a while, so only for a new list.
        let new = self
            .shell
            .told
            .as_ref()
            .is_none_or(|told| told.windows != state.windows);
        let of_agents = if self.shell.askers.values().any(|a| a.listens && a.is_agent) {
            let closed = if new { self.closed_windows() } else { Vec::new() };
            let before = self.shell.told.as_ref().map(|told| told.without_titles(&closed));
            state.without_titles(&closed).events(before.as_ref())
        } else {
            Vec::new()
        };
        self.tell_each(&news, &of_agents);
        self.shell.told = Some(state);
    }
}

#[test]
fn only_a_named_program_that_is_no_agent_takes_a_picture_of_a_window() {
    assert!(may_shoot(false, || true));
    assert!(!may_shoot(false, || false), "the settings name others");
    assert!(!may_shoot(true, || true) && !may_shoot(true, || false));
    assert!(may_accept(0) && may_accept(MAX_ASKERS - 1) && !may_accept(MAX_ASKERS));
    assert_eq!(read_err(ErrorKind::WouldBlock), Ok(false));
    assert_eq!(read_err(ErrorKind::Interrupted), Ok(true));
    assert_eq!(read_err(ErrorKind::BrokenPipe), Err(ErrorKind::BrokenPipe));
}
