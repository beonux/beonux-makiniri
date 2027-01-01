// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The other end: words on a command line as a request, and what to print
//! of the answer. The words are those that scripts for niri use, such as
//! `msg --json windows` and `msg action focus-workspace 2`.

use crate::TURNS;
use crate::json::{Value, map, parse};
use alloc::{
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};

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
    if let ["output", name, rest @ ..] = words.as_slice() {
        if let Some(result) = output_line(name, rest) {
            return result;
        }
    }
    match words.as_slice() {
        [] => Err("msg takes a request, such as windows, or action and its name".into()),
        ["action"] => Err("action takes a name, such as close-window".into()),
        ["action", name, rest @ ..] => action_line(name, rest),
        [name] => Ok(Value::from(camel(name).as_str()).to_string()),
        [_, extra, ..] => Err(format!("one word too many: {extra}")),
    }
}

fn action_line(name: &str, rest: &[&str]) -> Result<String, String> {
    let words = members(name, rest)?;
    let action = Value::Map(vec![(camel(name), Value::Map(words))]);
    Ok(map([("Action", action)]).to_string())
}

fn output_line(name: &str, rest: &[&str]) -> Option<Result<String, String>> {
    match rest {
        ["position", "set", x, y] => Some(output_position(name, x, y)),
        [what, to] => Some(shape(name, what, to)),
        [on @ ("on" | "off")] => {
            let words = map([("output", name.into()), ("action", camel(on).as_str().into())]);
            Some(Ok(map([("Output", words)]).to_string()))
        }
        _ => None,
    }
}

fn output_position(name: &str, x: &str, y: &str) -> Result<String, String> {
    let far = |word: &str| word.parse::<i32>().map_err(|_| format!("{word} is no whole number"));
    let at = map([("x", f64::from(far(x)?).into()), ("y", f64::from(far(y)?).into())]);
    Ok(shaped(name, "position", map([("Specific", at)])))
}

/// `output DP-1 mode 1920x1080@60`, `scale 1.5` or `transform 90`; `auto`
/// leaves it to us.
fn shape(name: &str, what: &str, to: &str) -> Result<String, String> {
    let value = match (what, to) {
        ("mode" | "scale" | "position", "auto") => Some("Automatic".into()),
        ("mode", size) => mode(size).map(|m| map([("Specific", m)])),
        ("scale", factor) => factor.parse::<f64>().ok().map(|f| map([("Specific", f.into())])),
        ("transform", turn) => {
            let same = |t: &&str| t.eq_ignore_ascii_case(&turn.replace('-', ""));
            TURNS.into_iter().find(same).map(Value::from)
        }
        _ => None,
    };
    let value = value.ok_or(
        "an output takes mode WIDTHxHEIGHT[@RATE], scale NUMBER, transform normal|90|flipped-90 or position set X Y",
    )?;
    Ok(shaped(name, what, value))
}

/// The line that makes one thing about a screen this.
fn shaped(name: &str, what: &str, value: Value) -> String {
    let action = Value::Map(vec![(camel(what), map([(what, value)]))]);
    map([("Output", map([("output", name.into()), ("action", action)]))]).to_string()
}

fn mode(size: &str) -> Option<Value> {
    let (size, rate) = size.split_once('@').map_or((size, None), |(s, r)| (s, Some(r)));
    let (width, height) = size.split_once('x')?;
    let rate = rate.map(str::parse::<f64>).transpose().ok()?;
    Some(map([
        ("width", width.parse::<u64>().ok()?.into()),
        ("height", height.parse::<u64>().ok()?.into()),
        ("refresh", rate.into()),
    ]))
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
                ("set-column-width", _) => ("change".into(), wide(word)?),
                _ => return Err(format!("{action} takes no {word}")),
            }
        };
        found.push(member);
    }
    Ok(found)
}

/// `33.3%` of the screen, or `+10%` and `-10%` of it more and less.
fn wide(word: &str) -> Result<Value, String> {
    let number = word.strip_suffix('%').and_then(|n| n.parse::<f64>().ok());
    let number = number.ok_or_else(|| format!("{word} is no part of the screen, such as 50%"))?;
    let what = if word.starts_with(['+', '-']) {
        "AdjustProportion"
    } else {
        "SetProportion"
    };
    Ok(map([(what, number.into())]))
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
    use crate::{Action, Request, Shape, Which, shaped};
    use alloc::{format, vec::Vec};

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
        let half = Request::Act(Action::Width(0.5));
        assert_eq!(read("action set-column-width 50%"), half);
        for (word, by) in [("+25%", 0.25), ("-25%", -0.25)] {
            let by = Request::Act(Action::WidthBy(by));
            assert_eq!(read(&format!("action set-column-width {word}")), by);
        }
        let screen = Action::FocusMonitor("DP-1".into());
        assert_eq!(read("action focus-monitor DP-1"), Request::Act(screen));
    }

    #[test]
    fn words_give_a_screen_its_shape() {
        let shape = |shape| Request::Act(Action::ShapeScreen("DP-1".into(), shape));
        let mode = Shape::Mode(Some((1920, 1080, Some(59.9))));
        assert_eq!(read("output DP-1 mode 1920x1080@59.9"), shape(mode));
        let mode = Shape::Mode(Some((800, 600, None)));
        assert_eq!(read("output DP-1 mode 800x600"), shape(mode));
        assert_eq!(read("output DP-1 mode auto"), shape(Shape::Mode(None)));
        assert_eq!(read("output DP-1 scale 1.5"), shape(Shape::Scale(Some(1.5))));
        assert_eq!(read("output DP-1 scale auto"), shape(Shape::Scale(None)));
        assert_eq!(read("output DP-1 on"), shape(Shape::On(true)));
        assert_eq!(read("output DP-1 off"), shape(Shape::On(false)));
        let place = Shape::Place(Some((-5000, 0)));
        assert_eq!(read("output DP-1 position set -5000 0"), shape(place));
        assert_eq!(read("output DP-1 position auto"), shape(Shape::Place(None)));
        assert_eq!(read("output DP-1 transform normal"), shape(Shape::Turn(0)));
        assert_eq!(read("output DP-1 transform 270"), shape(Shape::Turn(3)));
        assert_eq!(read("output DP-1 transform flipped-90"), shape(Shape::Turn(5)));
    }

    #[test]
    fn wrong_words_are_named() {
        assert!(line(&["--json"]).unwrap_err().starts_with("msg takes"));
        assert!(line(&["action"]).unwrap_err().starts_with("action takes"));
        assert_eq!(line(&["windows", "now"]).unwrap_err(), "one word too many: now");
        assert_eq!(line(&["output", "DP-1"]).unwrap_err(), "one word too many: DP-1");
        for wrong in [
            "mode wide",
            "mode 1x",
            "mode ax1",
            "mode 1x1@fast",
            "scale big",
            "colour auto",
            "transform 45",
            "position left",
        ] {
            let words: Vec<&str> = ["output", "DP-1"].into_iter().chain(wrong.split(' ')).collect();
            assert!(line(&words).unwrap_err().starts_with("an output takes"), "{wrong}");
        }
        for (x, y, word) in [("left", "0", "left"), ("0", "1.5", "1.5")] {
            let told = line(&["output", "DP-1", "position", "set", x, y]).unwrap_err();
            assert_eq!(told, format!("{word} is no whole number"));
        }
        for wide in ["50", "half%", "+10%px"] {
            let told = line(&["action", "set-column-width", wide]).unwrap_err();
            assert!(told.starts_with(&format!("{wide} is no part")), "{told}");
        }
        assert_eq!(line(&["action", "quit", "now"]).unwrap_err(), "quit takes no now");
    }

    #[test]
    fn an_answer_is_printed_without_its_wrapping() {
        assert_eq!(answer(r#"{"Ok":{"Windows":[]}}"#).unwrap(), "[]");
        assert_eq!(crate::shot("/a"), r#"{"ScreenshotCaptured":{"path":"/a"}}"#);
        assert_eq!(answer(&shaped(true)).unwrap(), "\"Applied\"");
        assert_eq!(answer(&shaped(false)).unwrap(), "\"OutputWasMissing\"");
        assert_eq!(answer(r#"{"Ok":"Handled"}"#).unwrap(), "");
        assert_eq!(answer(r#"{"Err":"no such window"}"#).unwrap_err(), "no such window");
        assert!(answer("[]").unwrap_err().contains("neither"));
        assert!(answer("{").unwrap_err().contains("not JSON"));
    }
}
