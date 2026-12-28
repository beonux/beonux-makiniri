// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The other end: words on a command line as a request, and what to print
//! of the answer. The words are those that scripts for niri use, such as
//! `msg --json windows` and `msg action focus-workspace 2`.

use crate::json::{Value, map, parse};

/// The words after `msg` as the line to send.
///
/// # Errors
///
/// Why they are no request, for the person who typed them.
pub fn line(words: &[&str]) -> Result<String, String> {
    let words: Vec<&str> = words
        .iter()
        .copied()
        .filter(|w| !matches!(*w, "-j" | "--json"))
        .collect();
    match words.as_slice() {
        [] => Err("msg takes a request, such as windows, or action and its name".into()),
        ["action"] => Err("action takes a name, such as close-window".into()),
        ["action", name, rest @ ..] => {
            let words = members(name, rest)?;
            let action = Value::Map(vec![(camel(name), Value::Map(words))]);
            Ok(map([("Action", action)]).to_string())
        }
        [name] => Ok(Value::from(camel(name).as_str()).to_string()),
        [_, extra, ..] => Err(format!("one word too many: {extra}")),
    }
}

/// `focus-window` as the messages spell it: `FocusWindow`.
fn camel(name: &str) -> String {
    let word = |part: &str| {
        let mut letters = part.chars();
        let first = letters.next().map(|c| c.to_ascii_uppercase());
        first.into_iter().chain(letters).collect::<String>()
    };
    name.split('-').map(word).collect()
}

/// `--id 3 --skip-confirmation`, or one bare word where an action has a
/// place for it.
fn members(action: &str, words: &[&str]) -> Result<Vec<(String, Value)>, String> {
    let mut found = Vec::new();
    let mut words = words.iter().copied().peekable();
    while let Some(word) = words.next() {
        let member = if let Some(flag) = word.strip_prefix("--") {
            let value = words.next_if(|w| !w.starts_with("--")).map_or(Value::Bool(true), value);
            (flag.replace('-', "_"), value)
        } else {
            match (action, value(word)) {
                ("focus-workspace", place @ Value::Whole(_)) => ("reference".into(), map([("Index", place)])),
                ("focus-workspace", name) => ("reference".into(), map([("Name", name)])),
                ("focus-monitor", name) => ("output".into(), name),
                _ => return Err(format!("{action} takes no {word}")),
            }
        };
        found.push(member);
    }
    Ok(found)
}

fn value(word: &str) -> Value {
    word.parse::<u64>().map_or_else(|_| word.into(), Value::from)
}

/// What to print of an answer: what was asked for, without its wrapping.
///
/// # Errors
///
/// What the window manager said against it.
pub fn answer(line: &str) -> Result<String, String> {
    let answer = parse(line).map_err(|e| format!("the answer is not JSON: {e}"))?;
    if let Some(why) = answer.get("Err").and_then(Value::text) {
        return Err(why.into());
    }
    match answer.get("Ok") {
        Some(Value::Map(members)) if members.len() == 1 => Ok(members[0].1.to_string()),
        Some(_) => Ok(String::new()),
        None => Err("the answer says neither yes nor no".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::{answer, line};
    use crate::{Action, Request, Which};

    fn read(words: &str) -> Request {
        let words: Vec<&str> = words.split(' ').collect();
        Request::parse(&line(&words).unwrap()).unwrap()
    }

    #[test]
    fn words_are_the_requests_that_programs_send() {
        assert_eq!(read("-j outputs"), Request::Outputs);
        assert_eq!(read("--json focused-window"), Request::FocusedWindow);
        assert_eq!(read("action quit --skip-confirmation"), Request::Act(Action::Quit));
        let close = Action::CloseWindow(Some(3));
        assert_eq!(read("action close-window --id 3"), Request::Act(close));
        let to = |which| Request::Act(Action::FocusWorkspace(which));
        assert_eq!(read("action focus-workspace 2"), to(Which::Index(2)));
        assert_eq!(read("action focus-workspace mail"), to(Which::Name("mail".into())));
        let screen = Action::FocusMonitor("DP-1".into());
        assert_eq!(read("action focus-monitor DP-1"), Request::Act(screen));
    }

    #[test]
    fn wrong_words_are_named() {
        assert!(line(&["--json"]).unwrap_err().starts_with("msg takes"));
        assert!(line(&["action"]).unwrap_err().starts_with("action takes"));
        assert_eq!(line(&["windows", "now"]).unwrap_err(), "one word too many: now");
        assert_eq!(line(&["action", "quit", "now"]).unwrap_err(), "quit takes no now");
    }

    #[test]
    fn an_answer_is_printed_without_its_wrapping() {
        assert_eq!(answer(r#"{"Ok":{"Windows":[]}}"#).unwrap(), "[]");
        assert_eq!(answer(r#"{"Ok":"Handled"}"#).unwrap(), "");
        assert_eq!(answer(r#"{"Err":"no such window"}"#).unwrap_err(), "no such window");
        assert!(answer("[]").unwrap_err().contains("neither"));
        assert!(answer("{").unwrap_err().contains("not JSON"));
    }
}
