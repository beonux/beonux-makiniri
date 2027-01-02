// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The session around the window manager: how it was called, the config
//! file, and the programs it starts.
//!
//! **Data.** [`Call`] is the command line. [`Programs`] holds what every
//! program is told and the ones that still run, so that none that ended
//! stays behind.

use crate::kept::kept;
use makiniri_desk::setup::Setup;
use makiniri_ipc::client;
use std::{
    cell::RefCell,
    error::Error,
    io::{BufRead as _, BufReader, Write as _},
    os::unix::{
        net::{UnixDatagram, UnixStream},
        process::CommandExt as _,
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::Duration,
};

/// How to call it, for `--help`.
pub const HELP: &str = "usage: makiniri [-c FILE] [--session]
       makiniri msg [--json] REQUEST
       makiniri msg action NAME [--WORD VALUE]...
       makiniri validate [-c FILE]
       makiniri --help | --version

  -c FILE, --config FILE  read this config file, not the person's own
  --session   tell systemd and D-Bus, as the service of a session does
  --help      show this text, as -h does
  --version   show the version, as -V does
  msg         put a request to the one that runs: outputs, workspaces, windows
              and more, or an action such as close-window
  validate    say whether a config file can be read";

/// Where the config file is, under a folder of the person, and ours. A file
/// for niri is used as well, and one for makiniri goes before it.
const OWN: [&str; 2] = ["makiniri/config.kdl", "niri/config.kdl"];
const OURS: &str = "/usr/share/beonux/niri/config.kdl";
/// Where the system keeps the keyboard layout that a person chose.
const SYSTEM: &str = "/etc/vconsole.conf";
/// What the session's other programs need to know of a login.
const LOGIN: [&str; 4] = ["XDG_SESSION_ID", "XDG_SEAT", "XDG_VTNR", "XDG_SESSION_CLASS"];

/// What the command line asks.
#[derive(Debug, PartialEq, Eq)]
pub enum Call {
    /// Run, with this config file, as the service of a session or not.
    Run { config: Option<PathBuf>, session: bool },
    /// Put a request to the one that runs.
    Ask(Vec<String>),
    /// Say whether a config file can be read.
    Validate(Option<PathBuf>),
    /// Say how it is called.
    Help,
    /// Say which version it is.
    Version,
    /// Words that mean nothing here.
    Wrong,
}

impl Call {
    /// Read the words after the program's name.
    pub fn read(words: &[String]) -> Self {
        let Some((first, more)) = words.split_first() else {
            return Self::Run {
                config: None,
                session: false,
            };
        };
        match first.as_str() {
            "msg" => Self::Ask(more.to_vec()),
            "-V" | "--version" if more.is_empty() => Self::Version,
            "validate" => read_validate(more),
            _ => options(words).map_or_else(|other| other, |(config, session)| Self::Run { config, session }),
        }
    }
}

fn read_validate(more: &[String]) -> Call {
    match options(more) {
        Ok((config, false)) => Call::Validate(config),
        Ok(_) => Call::Wrong,
        Err(other) => other,
    }
}

/// The config file among these options, and whether a session runs it, or
/// else what to do instead.
fn options(words: &[String]) -> Result<(Option<PathBuf>, bool), Call> {
    let (mut config, mut session) = (None, false);
    let mut words = words.iter();
    while let Some(word) = words.next() {
        match word.as_str() {
            "-h" | "--help" => return Err(Call::Help),
            "--session" => session = true,
            "-c" | "--config" if config.is_none() => {
                config = Some(words.next().ok_or(Call::Wrong)?.into());
            }
            _ => return Err(Call::Wrong),
        }
    }
    Ok((config, session))
}

/// Read the config file asked for, or else the person's, or else ours. One
/// that cannot be read gives the built-in setup, and says why: a person can
/// always sign in.
pub fn setup(asked: Option<&Path>) -> Setup {
    let first = config_file(asked);
    for path in [first.as_path(), Path::new(OURS)] {
        match read(path).0 {
            Ok(setup) => {
                for line in &setup.left {
                    eprintln!("makiniri: {}: {line}", path.display());
                }
                return setup;
            }
            Err(why) => eprintln!("makiniri: {}: {why}", path.display()),
        }
    }
    built_in()
}

/// What holds without any file: a person can open a terminal, go from window
/// to window, and leave.
fn built_in() -> Setup {
    Setup::read(include_str!("default.kdl"), &|_| None).unwrap_or_default()
}

/// The config file asked for, or else the person's, or else ours.
pub fn config_file(asked: Option<&Path>) -> PathBuf {
    if let Some(path) = asked {
        // From the root, so that the folders above it can be watched.
        return std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    }
    chosen(own_files())
}

/// The first of these files that is there, or else ours.
fn chosen(own: Vec<PathBuf>) -> PathBuf {
    own.into_iter().find(|p| p.exists()).unwrap_or_else(|| OURS.into())
}

/// Where a person's own config file is, or would be, the first choice first.
fn own_files() -> Vec<PathBuf> {
    let folder = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
    let folder = folder.or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")));
    folder.map_or_else(Vec::new, |f| OWN.map(|own| f.join(own)).into())
}

/// Read the config file while the session runs. A person's own one may come
/// only then, so it is among the files even when it is not there.
pub fn read_now(asked: Option<&Path>) -> (Result<Setup, String>, Files) {
    let path = config_file(asked);
    let (setup, mut files) = read(&path);
    if asked.is_none() {
        let others = own_files().into_iter().filter(|own| *own != path);
        files.extend(others.map(|own| (own, None)));
    }
    (setup, files)
}

/// Each file that was looked for, and its text if it is there.
pub type Files = Vec<(PathBuf, Option<String>)>;

/// Read one config file and those it includes.
pub fn read(path: &Path) -> (Result<Setup, String>, Files) {
    let files = RefCell::new(Files::new());
    let open = |path: PathBuf| {
        let text = std::fs::read_to_string(&path);
        files.borrow_mut().push((path, text.as_ref().ok().cloned()));
        text
    };
    let folder = path.parent().unwrap_or(Path::new("/"));
    let text = open(path.to_owned()).map_err(|e| e.to_string());
    let setup = text.and_then(|text| Setup::read(&text, &|other| open(folder.join(other)).ok()));
    // One of the files, so that another keyboard is in use as soon as it is chosen.
    let system = open(SYSTEM.into()).unwrap_or_default();
    let setup = setup.map(|mut setup| {
        setup.keyboard.or_system(&system);
        setup
    });
    (setup, files.into_inner())
}

/// Put a request to the window manager that runs, and give its answer.
pub fn ask(words: &[String]) -> Result<String, Box<dyn Error>> {
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let request = client::line(&words)?;
    let path = std::env::var_os("NIRI_SOCKET").ok_or("no window manager runs here: NIRI_SOCKET is not set")?;
    let mut stream = UnixStream::connect(path)?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    writeln!(stream, "{request}")?;
    let mut answer = String::new();
    BufReader::new(stream).read_line(&mut answer)?;
    Ok(client::answer(&answer)?)
}

/// The programs we started, and what each is told.
#[derive(Debug, Default)]
pub struct Programs {
    told: Vec<(String, Option<String>)>,
    running: Vec<Child>,
}

impl Programs {
    /// Every program from now on gets this name; no value takes it away.
    pub fn tell(&mut self, name: &str, value: Option<&str>) {
        self.told.push((name.to_owned(), value.map(str::to_owned)));
    }

    fn command(&self, words: &[String]) -> Option<Command> {
        let (name, rest) = words.split_first()?;
        let mut command = Command::new(name);
        command.args(rest).stdin(Stdio::null());
        for (name, value) in &self.told {
            match value {
                Some(value) => command.env(name, value),
                None => command.env_remove(name),
            };
        }
        Some(command)
    }

    /// Start a program. It has a group of its own, so that a signal to us
    /// does not end it. Its process comes back.
    pub fn start(&mut self, words: &[String]) -> Option<i32> {
        let started = self.command(words)?.process_group(0).spawn();
        let child = kept(started, format_args!("{} does not start", words[0]))?;
        let pid = child.id().cast_signed();
        self.running.push(child);
        Some(pid)
    }

    /// Let go of those that ended.
    pub fn sweep(&mut self) {
        self.running.retain_mut(|child| matches!(child.try_wait(), Ok(None)));
    }

    /// Tell D-Bus and systemd what our programs are told, so that those
    /// they start find the screen, and then that the session is ready.
    pub fn announce(&self) -> Result<(), Box<dyn Error>> {
        let mut words = vec!["dbus-update-activation-environment".to_owned(), "--systemd".to_owned()];
        words.extend(
            LOGIN
                .iter()
                .filter(|n| std::env::var_os(n).is_some())
                .map(|n| (*n).to_owned()),
        );
        let named = self
            .told
            .iter()
            .filter_map(|(n, v)| Some(format!("{n}={}", v.as_ref()?)));
        words.extend(named);
        if let Some(mut command) = self.command(&words)
            && !command.status()?.success()
        {
            eprintln!("makiniri: D-Bus was not told of the session");
        }
        if let Some(path) = std::env::var_os("NOTIFY_SOCKET") {
            UnixDatagram::unbound()?.send_to(b"READY=1", path)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Call, Programs, SYSTEM, read_now};

    fn call(line: &str) -> Call {
        Call::read(&line.split_whitespace().map(str::to_owned).collect::<Vec<_>>())
    }

    fn run(config: Option<&str>, session: bool) -> Call {
        let config = config.map(Into::into);
        Call::Run { config, session }
    }

    #[test]
    fn the_command_line_is_read() {
        assert_eq!(call(""), run(None, false));
        assert_eq!(call("--session"), run(None, true));
        assert_eq!(call("-c a.kdl --session"), run(Some("a.kdl"), true));
        assert_eq!(call("msg -j windows"), Call::Ask(vec!["-j".into(), "windows".into()]));
        assert_eq!(call("validate --config a"), Call::Validate(Some("a".into())));
        for wrong in [
            "-c",
            "--fast",
            "-c a -c b",
            "--session msg x",
            "validate --session",
            "validate --fast",
            "-V x",
        ] {
            assert_eq!(call(wrong), Call::Wrong, "{wrong}");
        }
        assert_eq!(call("validate --help"), Call::Help);
        for (words, wanted) in [
            ("-h", Call::Help),
            ("--session --help", Call::Help),
            ("-V", Call::Version),
            ("--version", Call::Version),
        ] {
            assert_eq!(call(words), wanted, "{words}");
        }
    }

    #[test]
    fn a_file_for_makiniri_goes_before_one_for_niri_and_ours_comes_last() {
        let folder = std::env::temp_dir().join(format!("makiniri-own-{}", std::process::id()));
        let [first, second] = super::OWN.map(|own| folder.join(own));
        let chosen = || super::chosen(vec![first.clone(), second.clone()]);
        assert_eq!(chosen(), std::path::Path::new(super::OURS));
        for file in [&second, &first] {
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "").unwrap();
            assert_eq!(chosen(), *file);
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }

    // The first name chooses the portals, and those of niri are for GNOME's window manager.
    #[test]
    fn the_session_is_beonux_first_and_speaks_as_niri_does() {
        let session = include_str!("../session/beonux.desktop");
        assert!(session.lines().any(|line| line == "DesktopNames=Beonux;niri"));
    }

    #[test]
    fn the_keyboard_of_the_system_is_among_the_files() {
        let path = std::env::temp_dir().join(format!("makiniri-{}.kdl", std::process::id()));
        std::fs::write(&path, "input { keyboard { xkb { layout \"gb\"; }; }; }").unwrap();
        let (setup, files) = read_now(Some(&path));
        std::fs::remove_file(&path).unwrap();
        assert_eq!(setup.unwrap().keyboard.layout, "gb");
        assert!(
            files
                .iter()
                .any(|(file, _)| file.as_path() == std::path::Path::new(SYSTEM))
        );
    }

    #[test]
    fn without_a_file_a_person_can_open_a_terminal_and_leave() {
        let setup = super::built_in();
        assert_eq!(setup.left, Vec::<String>::new());
        let held = |ctrl, alt, logo| makiniri_desk::setup::Held {
            ctrl,
            alt,
            logo,
            ..Default::default()
        };
        assert!(setup.does(held(false, false, true), "Return", false).is_some());
        assert!(setup.does(held(true, true, false), "Delete", false).is_some());
    }

    #[test]
    fn the_file_that_the_manual_shows_can_be_used_as_it_is() {
        let manual = include_str!("../../docs/USER-MANUAL.md");
        let (_, rest) = manual.split_once("```kdl\n").unwrap();
        let (file, _) = rest.split_once("```").unwrap();
        let setup = makiniri_desk::setup::Setup::read(file, &|_| None).unwrap();
        assert_eq!(setup.left, Vec::<String>::new());
        assert_eq!(setup.keyboard.layout, "fr");
    }

    #[test]
    fn a_program_gets_what_it_is_told_and_is_let_go() {
        let mut programs = Programs::default();
        programs.tell("BEONUX_A", Some("one"));
        programs.tell("HOME", None);
        let line = "test \"$BEONUX_A\" = one && test -z \"$HOME\"";
        programs.start(&["sh".into(), "-c".into(), line.into()]);
        programs.start(&["/no/such/program".into()]);
        programs.start(&[]);
        assert_eq!(programs.running.len(), 1);
        assert!(programs.running[0].wait().is_ok_and(|s| s.success()));
        programs.sweep();
        assert!(programs.running.is_empty());
    }
}
