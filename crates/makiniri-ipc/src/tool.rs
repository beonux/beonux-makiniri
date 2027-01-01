// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The question about one call of a tool. A guard stands between an agent
//! and the tools that the person gave it, and has the person asked before a
//! call. The question belongs to the connection on which the guard asked.

use crate::{
    agent::{NAME, spelled},
    json::{Value, map},
};
use alloc::string::{String, ToString};

/// The longest text about a call that a person is shown.
const ABOUT: usize = 1200;

/// The longest name of a tool, as the protocol for tools has it. Two tools with
/// the same beginning must not look the same.
const TOOL: usize = 128;

/// One request about the call of a tool.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tool {
    /// May it be called?
    Ask(Call),
    /// The person chose an answer on the question with this number.
    Answer {
        /// The number.
        serial: u64,
        /// What the person said.
        said: Said,
    },
}

/// What a person can say to a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Said {
    /// Not this one.
    No,
    /// This one.
    Once,
    /// This tool, as long as the agent works.
    Session,
}

impl Said {
    /// The word for it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::No => "no",
            Self::Once => "once",
            Self::Session => "session",
        }
    }
}

/// The call of a tool.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Call {
    /// The name that the person gave to the program with the tool.
    pub server: String,
    /// What the agent calls itself. Nobody has checked that.
    pub agent: String,
    /// The tool.
    pub tool: String,
    /// What the tool is given, a line for each part.
    pub about: String,
}

impl Tool {
    /// Read one from the member `BeonuxTool` of a request.
    pub(crate) fn read(value: &Value) -> Option<Self> {
        if let Some(ask) = value.get("Ask") {
            return Call::read(ask).map(Self::Ask);
        }
        let answer = value.get("Answer")?;
        let word = answer.get("said")?.text()?;
        let said = [Said::No, Said::Once, Said::Session]
            .into_iter()
            .find(|said| said.word() == word)?;
        let serial = answer.get("serial")?.count()?;
        Some(Self::Answer { serial, said })
    }
}

impl Call {
    fn read(ask: &Value) -> Option<Self> {
        let text = |part| ask.get(part)?.text();
        // What an agent calls itself is no more than its word, so a long one may be cut.
        let agent: String = text("agent")?.trim().chars().take(NAME).collect();
        Some(Self {
            server: name(text("server")?)?,
            agent: name(&agent)?,
            tool: name(text("tool")?)?,
            about: lines(text("about")?),
        })
    }
}

/// A name as a person can tell it from others. A longer one than there can be
/// is refused and not cut: another one could have the same beginning.
fn name(text: &str) -> Option<String> {
    let name = text.trim();
    let fits = !name.is_empty() && name.chars().count() <= TOOL;
    fits.then(|| spelled(name, ' '))
}

/// A text of several lines, each with a code for a sign that hides something.
/// One that is too long says so.
fn lines(text: &str) -> String {
    let text = spelled(text, '\n');
    let mut seen = text.chars();
    let mut shown: String = seen.by_ref().take(ABOUT).collect();
    if seen.next().is_some() {
        shown.push('…');
    }
    shown
}

/// The event that tells the shell which question there is, or that there is
/// none.
#[must_use]
pub fn tool_changed(question: Option<(u64, &Call)>) -> String {
    let told = question.map_or(Value::Null, |(serial, call)| {
        map([
            ("serial", serial.into()),
            ("server", call.server.as_str().into()),
            ("agent", call.agent.as_str().into()),
            ("tool", call.tool.as_str().into()),
            ("about", call.about.as_str().into()),
        ])
    });
    map([("BeonuxToolChanged", map([("question", told)]))]).to_string()
}

/// What the guard hears: the word of the person, or none if they gave none.
#[must_use]
pub fn tool_answered(said: Option<Said>) -> String {
    let word = said.map(Said::word);
    map([("BeonuxToolAnswered", map([("said", word.into())]))]).to_string()
}

#[cfg(test)]
mod tests {
    use super::{Call, NAME, Said, TOOL, Tool, tool_answered, tool_changed};
    use crate::Request;
    use alloc::format;

    fn read(line: &str) -> Option<Tool> {
        match Request::parse(&format!("{{\"BeonuxTool\":{line}}}")) {
            Ok(Request::Tool(tool)) => Some(tool),
            _ => None,
        }
    }

    fn call(about: &str) -> Call {
        Call {
            server: "files".into(),
            agent: "Codex".into(),
            tool: "read_file".into(),
            about: about.into(),
        }
    }

    fn asked(about: &str) -> Option<Tool> {
        read(&format!(
            r#"{{"Ask":{{"server":"files","agent":"Codex","tool":"read_file","about":"{about}"}}}}"#
        ))
    }

    #[test]
    fn a_call_and_each_answer_to_it_are_read() {
        assert_eq!(asked(r"path: a\nline: 2"), Some(Tool::Ask(call("path: a\nline: 2"))));
        assert_eq!(asked(""), Some(Tool::Ask(call(""))), "a tool may need nothing");
        for said in [Said::No, Said::Once, Said::Session] {
            let line = format!(r#"{{"Answer":{{"serial":3,"said":"{}"}}}}"#, said.word());
            assert_eq!(read(&line), Some(Tool::Answer { serial: 3, said }));
        }
    }

    #[test]
    fn a_call_with_wrong_words_is_none() {
        for wrong in [
            r#""Ask""#,
            r#"{"Ask":{"agent":"Codex","tool":"read_file","about":""}}"#,
            r#"{"Ask":{"server":"files","tool":"read_file","about":""}}"#,
            r#"{"Ask":{"server":"files","agent":"Codex","tool":"read_file"}}"#,
            r#"{"Ask":{"server":"files","agent":"Codex","tool":7,"about":""}}"#,
            r#"{"Ask":{"server":"files","agent":"Codex","tool":"x","about":7}}"#,
            r#"{"Ask":{"server":"files","agent":" ","tool":"x","about":""}}"#,
            r#"{"Ask":{"server":" ","agent":"Codex","tool":"x","about":""}}"#,
            r#"{"Answer":{"serial":3,"said":"always"}}"#,
            r#"{"Answer":{"serial":3,"said":true}}"#,
            r#"{"Answer":{"serial":"3","said":"once"}}"#,
            r#"{"Answer":{"said":"once"}}"#,
            r#"{"Answer":{"serial":3}}"#,
        ] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_call_cannot_hide_what_it_does() {
        let spelled = "a‹U+202E›b‹U+200B›c‹U+0007›d";
        assert_eq!(asked(r"a\u202Eb\u200Bc\u0007d"), Some(Tool::Ask(call(spelled))));
        let long = "x".repeat(1200);
        let named = |tool: usize| {
            let tool = "x".repeat(tool);
            read(&format!(
                r#"{{"Ask":{{"server":"files","agent":"{long}","tool":"{tool}","about":""}}}}"#
            ))
        };
        assert_eq!(named(TOOL + 1), None);
        let longest = Call {
            agent: "x".repeat(NAME),
            tool: "x".repeat(TOOL),
            ..call("")
        };
        assert_eq!(named(TOOL), Some(Tool::Ask(longest)));
        assert_eq!(asked(&long), Some(Tool::Ask(call(&long))));
        assert_eq!(asked(&format!("{long}y")), Some(Tool::Ask(call(&format!("{long}…")))));
    }

    #[test]
    fn what_is_told_of_a_call_is_what_was_agreed() {
        assert_eq!(
            tool_changed(Some((3, &call("path: a")))),
            r#"{"BeonuxToolChanged":{"question":{"serial":3,"server":"files","agent":"Codex","tool":"read_file","about":"path: a"}}}"#
        );
        assert_eq!(tool_changed(None), r#"{"BeonuxToolChanged":{"question":null}}"#);
        assert_eq!(
            tool_answered(Some(Said::Session)),
            r#"{"BeonuxToolAnswered":{"said":"session"}}"#
        );
        assert_eq!(tool_answered(None), r#"{"BeonuxToolAnswered":{"said":null}}"#);
    }
}
