// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an agent asks, what the shell answers for the person, and what both
//! hear. An agent is a program that works for a person and wants to see the
//! desktop. Its permission belongs to the connection on which it asked.
//!
//! A refusal begins with one word that never changes, for the program, and
//! goes on with a sentence, for whoever reads it.

use crate::{
    act::Act,
    json::{Value, map},
};
use alloc::{
    borrow::ToOwned,
    format,
    string::{String, ToString},
};

/// The longest name that a person is shown.
pub(crate) const NAME: usize = 40;

/// One request about an agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Agent {
    /// It would like the permission.
    Ask {
        /// What it calls itself. Nobody has checked that.
        name: String,
        /// It would like to click and type too.
        uses: bool,
    },
    /// It would like a picture.
    See {
        /// Of this window, or of the screen in use.
        window: Option<u64>,
        /// The longer side of the picture has at most so many pixels.
        largest: u32,
    },
    /// It would like to know which windows there are.
    Windows,
    /// It would like to see this terminal too, and to use it if it may use
    /// the desktop. The person is asked for each one.
    Terminal(u64),
    /// It is done.
    End,
    /// The person chose an answer on the question with this number.
    Answer {
        /// The number.
        serial: u64,
        /// Yes.
        yes: bool,
        /// It may click and type too. Without this it only sees.
        uses: bool,
    },
    /// It clicks or types.
    Act(Act),
    /// The person lets it go on.
    Resume,
    /// The person stops it. Anyone may ask this: it only takes away.
    Stop,
}

impl Agent {
    /// Whether only an agent asks this. Its connection then hears less of
    /// the desktop in the ordinary ways too.
    #[must_use]
    pub const fn is_from_agent(&self) -> bool {
        !matches!(self, Self::Answer { .. } | Self::Resume | Self::Stop)
    }

    /// Read one from the member `BeonuxAgent` of a request.
    pub(crate) fn read(value: &Value) -> Option<Self> {
        if let Some(word) = value.text() {
            return read_word(word);
        }
        if let Some(ask) = value.get("Ask") {
            return read_ask(ask);
        }
        if let Some(see) = value.get("See") {
            return read_see(see);
        }
        if let Some(answer) = value.get("Answer") {
            return read_answer(answer);
        }
        if let Some(terminal) = value.get("Terminal") {
            return terminal.get("window")?.count().map(Self::Terminal);
        }
        Act::read(value).map(Self::Act)
    }
}

fn read_word(word: &str) -> Option<Agent> {
    match word {
        "Windows" => Some(Agent::Windows),
        "End" => Some(Agent::End),
        "Resume" => Some(Agent::Resume),
        "Stop" => Some(Agent::Stop),
        _ => None,
    }
}

fn read_ask(ask: &Value) -> Option<Agent> {
    let name = readable(ask.get("name")?.text()?, NAME);
    let uses = ask.get("use").and_then(Value::truth).unwrap_or(false);
    (!name.is_empty()).then_some(Agent::Ask { name, uses })
}

fn read_see(see: &Value) -> Option<Agent> {
    let window = see.get("window").filter(|w| **w != Value::Null);
    Some(Agent::See {
        window: window.map(|w| w.count().ok_or(())).transpose().ok()?,
        largest: u32::try_from(see.get("largest")?.count()?).ok()?,
    })
}

fn read_answer(answer: &Value) -> Option<Agent> {
    Some(Agent::Answer {
        serial: answer.get("serial")?.count()?,
        yes: answer.get("yes")?.truth()?,
        uses: answer.get("use").map_or(Some(false), Value::truth)?,
    })
}

/// A name as a person can read it: on one line, not too long, and without
/// the signs that turn or hide the letters beside them.
fn readable(name: &str, longest: usize) -> String {
    let seen: String = name.chars().filter(|c| !is_hidden(*c)).take(longest).collect();
    seen.trim().to_owned()
}

/// The same text with a code in the place of each sign that nobody can see:
/// two that differ in one of them do not look the same.
pub(crate) fn spelled(text: &str, stays: char) -> String {
    let mut seen = String::with_capacity(text.len());
    for c in text.chars() {
        if c != stays && is_hidden(c) {
            seen.extend(["‹U+", &format!("{:04X}", u32::from(c)), "›"]);
        } else {
            seen.push(c);
        }
    }
    seen
}

/// Whether this sign cannot be seen, or turns or hides the letters beside it.
/// The list is that of Unicode for signs that a program may leave out when it
/// draws, with those that end a line or stand for nothing.
fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(c,
            '\u{AD}' | '\u{34F}' | '\u{61C}' | '\u{115F}'..='\u{1160}' | '\u{17B4}'..='\u{17B5}'
            | '\u{180B}'..='\u{180F}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}' | '\u{3164}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}'
            | '\u{FFA0}' | '\u{FFF0}'..='\u{FFFB}' | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}' | '\u{E0000}'..='\u{E0FFF}')
}

/// What the shell shows of an agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asks {
    /// The number of its question.
    pub serial: u64,
    /// What it calls itself.
    pub name: String,
    /// The program that started it, from the root of the disk.
    pub program: String,
    /// It wants to click and type, or may.
    pub uses: bool,
    /// `asked`, `working` or `paused`.
    pub state: &'static str,
    /// The title of the terminal, when the question is about one.
    pub terminal: Option<String>,
}

impl Asks {
    /// The same for a program that may not know what a terminal shows: there
    /// is a question about one, and no word of which.
    #[must_use]
    pub fn without_title(&self) -> Self {
        Self {
            terminal: self.terminal.as_ref().map(|_| String::new()),
            ..self.clone()
        }
    }
}

/// The event that tells the shell which agent there is, or that there is
/// none.
#[must_use]
pub fn agent_changed(agent: Option<&Asks>) -> String {
    let told = agent.map_or(Value::Null, |a| {
        map([
            ("serial", a.serial.into()),
            ("name", a.name.as_str().into()),
            ("program", a.program.as_str().into()),
            ("use", a.uses.into()),
            ("state", a.state.into()),
            ("terminal", a.terminal.as_deref().into()),
        ])
    });
    map([("BeonuxAgentChanged", map([("agent", told)]))]).to_string()
}

/// The news for the agent itself: how its permission stands, and why it
/// ended.
#[must_use]
pub fn agent_state(state: &str, why: Option<&str>) -> String {
    let words = map([("state", state.into()), ("why", why.into())]);
    map([("BeonuxAgentState", words)]).to_string()
}

/// The answer that names the file with a picture.
#[must_use]
pub fn agent_picture(id: u64, path: &str, [width, height]: [u32; 2]) -> String {
    let about = map([
        ("id", id.into()),
        ("path", path.into()),
        ("width", u64::from(width).into()),
        ("height", u64::from(height).into()),
    ]);
    map([("Ok", map([("Picture", about)]))]).to_string()
}

/// The answer that lists windows: the number, the app and the title of each.
#[must_use]
pub fn agent_windows(windows: &[(u64, String, String)]) -> String {
    let one = |(id, app, title): &(u64, String, String)| {
        map([
            ("id", (*id).into()),
            ("app_id", app.as_str().into()),
            ("title", title.as_str().into()),
        ])
    };
    let all = Value::List(windows.iter().map(one).collect());
    map([("Ok", map([("Windows", all)]))]).to_string()
}

#[cfg(test)]
mod tests {
    use super::{Agent, Asks, agent_changed, agent_picture, agent_state, agent_windows};
    use crate::Request;
    use alloc::{format, string::String};

    fn read(line: &str) -> Option<Agent> {
        match Request::parse(&format!("{{\"BeonuxAgent\":{line}}}")) {
            Ok(Request::Agent(agent)) => Some(agent),
            _ => None,
        }
    }

    #[test]
    fn each_request_is_read() {
        let see = |window| Some(Agent::See { window, largest: 1568 });
        assert_eq!(read(r#"{"See":{"window":12,"largest":1568}}"#), see(Some(12)));
        assert_eq!(read(r#"{"See":{"window":null,"largest":1568}}"#), see(None));
        assert_eq!(read(r#"{"See":{"largest":1568}}"#), see(None));
        assert_eq!(read(r#""Windows""#), Some(Agent::Windows));
        assert_eq!(read(r#"{"Terminal":{"window":12}}"#), Some(Agent::Terminal(12)));
        assert_eq!(read(r#""End""#), Some(Agent::End));
        assert_eq!(read(r#""Resume""#), Some(Agent::Resume));
        assert_eq!(read(r#""Stop""#), Some(Agent::Stop));
        let answer = |uses| Agent::Answer {
            serial: 3,
            yes: true,
            uses,
        };
        assert_eq!(read(r#"{"Answer":{"serial":3,"yes":true}}"#), Some(answer(false)));
        assert_eq!(
            read(r#"{"Answer":{"serial":3,"yes":true,"use":true}}"#),
            Some(answer(true))
        );
    }

    #[test]
    fn what_only_an_agent_asks_is_known() {
        for of_agent in [
            r#""Windows""#,
            r#""End""#,
            r#"{"See":{"largest":1568}}"#,
            r#"{"Terminal":{"window":12}}"#,
            r#"{"Ask":{"name":"Codex"}}"#,
            r#"{"Focus":{"window":12}}"#,
        ] {
            assert!(read(of_agent).is_some_and(|a| a.is_from_agent()), "{of_agent}");
        }
        for of_shell in [r#""Resume""#, r#""Stop""#, r#"{"Answer":{"serial":3,"yes":true}}"#] {
            assert!(read(of_shell).is_some_and(|a| !a.is_from_agent()), "{of_shell}");
        }
    }

    #[test]
    fn a_request_with_wrong_words_is_none() {
        for wrong in [
            r#""Look""#,
            r#"{"See":{"window":"twelve","largest":1568}}"#,
            r#"{"See":{"window":12}}"#,
            r#"{"See":{"largest":99999999999}}"#,
            r#"{"Terminal":{"window":"twelve"}}"#,
            r#"{"Terminal":{}}"#,
            r#"{"Answer":{"serial":3}}"#,
            r#"{"Answer":{"yes":true}}"#,
            r#"{"See":{"largest":"big"}}"#,
            r#"{"Answer":{"serial":"3","yes":true}}"#,
            r#"{"Answer":{"serial":3,"yes":"yes"}}"#,
            r#"{"Answer":{"serial":3,"yes":true,"use":1}}"#,
            r#"{"Ask":{"name":7}}"#,
            r#"{"Ask":{}}"#,
            r#"{"Ask":{"name":" "}}"#,
            "{}",
        ] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_name_cannot_hide_what_it_is() {
        let name = |text: &str| match read(&format!(r#"{{"Ask":{{"name":"{text}","use":true}}}}"#)) {
            Some(Agent::Ask { name, uses: true }) => name,
            _ => String::new(),
        };
        assert_eq!(name("Claude Code"), "Claude Code");
        assert_eq!(name(r"a\nb\u202Ec\u200Bd"), "abcd");
        assert_eq!(name(&"é".repeat(90)).chars().count(), 40);
        assert_eq!(name(r"\u202E"), "", "nothing is left of it");
        let asks = r#"{"Ask":{"name":"Codex"}}"#;
        assert!(matches!(read(asks), Some(Agent::Ask { uses: false, .. })));
    }

    #[test]
    fn what_is_told_is_what_was_agreed() {
        let asks = Asks {
            serial: 3,
            name: "Codex".into(),
            program: "/usr/bin/node".into(),
            uses: true,
            state: "asked",
            terminal: None,
        };
        let said = r#"{"BeonuxAgentChanged":{"agent":{"serial":3,"name":"Codex","program":"/usr/bin/node","use":true,"state":"asked","terminal":null}}}"#;
        assert_eq!(agent_changed(Some(&asks)), said);
        let terminal = Some("~ - fish".into());
        let named = said.replace("null", r#""~ - fish""#);
        let named_asks = Asks {
            terminal,
            ..asks.clone()
        };
        assert_eq!(agent_changed(Some(&named_asks)), named);
        let silent = said.replace("null", r#""""#);
        assert_eq!(agent_changed(Some(&named_asks.without_title())), silent);
        assert_eq!(asks.without_title(), asks, "a question about the desktop has none");
        assert_eq!(agent_changed(None), r#"{"BeonuxAgentChanged":{"agent":null}}"#);
        assert_eq!(
            agent_state("ended", Some("stopped")),
            r#"{"BeonuxAgentState":{"state":"ended","why":"stopped"}}"#
        );
        assert_eq!(
            agent_picture(7, "/run/7.png", [300, 200]),
            r#"{"Ok":{"Picture":{"id":7,"path":"/run/7.png","width":300,"height":200}}}"#
        );
        assert_eq!(
            agent_windows(&[(1, "kitty".into(), "fish".into())]),
            r#"{"Ok":{"Windows":[{"id":1,"app_id":"kitty","title":"fish"}]}}"#
        );
    }
}
