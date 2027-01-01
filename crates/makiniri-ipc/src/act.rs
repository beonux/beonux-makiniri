// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an agent does with the desktop: it clicks, turns the wheel, writes
//! and presses keys. A place is a pixel of a picture that it was given, so
//! that it can only act on what it has seen.

use crate::json::Value;
use alloc::{borrow::ToOwned, string::String};

/// The longest text in one request. A person who touches something waits no
/// longer than for these letters.
const TEXT: usize = 100;
/// The most steps of a wheel in one request.
const STEPS: f64 = 20.0;
/// The longest name of a chord, such as `Ctrl+Shift+Page_Down`.
const CHORD: usize = 40;

/// A pixel of a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    /// The number of the picture.
    pub picture: u64,
    /// From the left.
    pub x: u32,
    /// From the top.
    pub y: u32,
}

/// A button of the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    /// The one that chooses.
    Left,
    /// The one that opens a menu.
    Right,
    /// The wheel.
    Middle,
}

/// One thing that an agent does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    /// Click here, up to three times.
    Click {
        /// Where.
        at: Spot,
        /// With which button.
        button: Button,
        /// How often.
        count: u32,
    },
    /// Turn the wheel here.
    Scroll {
        /// Where.
        at: Spot,
        /// Steps down, or up below 0.
        down: i32,
        /// Steps to the right, or to the left below 0.
        right: i32,
    },
    /// Write in the window in use.
    Type(String),
    /// Press these keys together, such as `Ctrl+S`.
    Press(String),
    /// Bring this window to the front.
    Focus(u64),
}

impl Act {
    /// Read one from what the member `BeonuxAgent` of a request holds.
    pub(crate) fn read(value: &Value) -> Option<Self> {
        if let Some(click) = value.get("Click") {
            return read_click(click);
        }
        if let Some(scroll) = value.get("Scroll") {
            return read_scroll(scroll);
        }
        if let Some(text) = value.get("Type") {
            return read_type(text);
        }
        if let Some(press) = value.get("Press") {
            return read_press(press);
        }
        Some(Self::Focus(value.get("Focus")?.get("window")?.count()?))
    }
}

fn read_click(click: &Value) -> Option<Act> {
    let button = match click.get("button").map_or(Some("left"), Value::text)? {
        "left" => Button::Left,
        "right" => Button::Right,
        "middle" => Button::Middle,
        _ => return None,
    };
    let count = click.get("count").map_or(Some(1), Value::count)?;
    let count = u32::try_from(count).ok().filter(|n| (1..=3).contains(n))?;
    Some(Act::Click {
        at: spot(click)?,
        button,
        count,
    })
}

fn read_scroll(scroll: &Value) -> Option<Act> {
    let at = spot(scroll)?;
    let (down, right) = (steps(scroll, "down")?, steps(scroll, "right")?);
    ((down, right) != (0, 0)).then_some(Act::Scroll { at, down, right })
}

fn read_type(text: &Value) -> Option<Act> {
    let text = text.get("text")?.text()?;
    let plain = |c: char| !c.is_control() || matches!(c, '\n' | '\t');
    let fits = (1..=TEXT).contains(&text.chars().count()) && text.chars().all(plain);
    fits.then(|| Act::Type(text.to_owned()))
}

fn read_press(press: &Value) -> Option<Act> {
    let keys = press.get("keys")?.text()?;
    (1..=CHORD).contains(&keys.len()).then(|| Act::Press(keys.to_owned()))
}

fn spot(value: &Value) -> Option<Spot> {
    let pixel = |name| u32::try_from(value.get(name)?.count()?).ok();
    Some(Spot {
        picture: value.get("picture")?.count()?,
        x: pixel("x")?,
        y: pixel("y")?,
    })
}

/// Whole steps, none when it says nothing of them.
fn steps(value: &Value, name: &str) -> Option<i32> {
    let steps = value.get(name).map_or(Some(0.0), Value::number)?;
    #[allow(clippy::cast_possible_truncation)] // it is whole and at most 20
    let whole = steps as i32;
    ((-STEPS..=STEPS).contains(&steps) && (f64::from(whole) - steps) == 0.0).then_some(whole)
}

#[cfg(test)]
mod tests {
    use super::{Act, Button, Spot};
    use crate::{Agent, Request};
    use alloc::format;

    fn read(line: &str) -> Option<Act> {
        match Request::parse(&format!("{{\"BeonuxAgent\":{line}}}")) {
            Ok(Request::Agent(Agent::Act(act))) => Some(act),
            _ => None,
        }
    }

    const AT: Spot = Spot {
        picture: 7,
        x: 120,
        y: 80,
    };

    #[test]
    fn each_thing_that_an_agent_does_is_read() {
        let click = |button, count| Some(Act::Click { at: AT, button, count });
        assert_eq!(
            read(r#"{"Click":{"picture":7,"x":120,"y":80}}"#),
            click(Button::Left, 1)
        );
        for (name, button) in [
            ("left", Button::Left),
            ("right", Button::Right),
            ("middle", Button::Middle),
        ] {
            let line = format!(r#"{{"Click":{{"picture":7,"x":120,"y":80,"button":"{name}","count":3}}}}"#);
            assert_eq!(read(&line), click(button, 3));
        }
        let scroll = |down, right| Some(Act::Scroll { at: AT, down, right });
        assert_eq!(
            read(r#"{"Scroll":{"picture":7,"x":120,"y":80,"down":-3}}"#),
            scroll(-3, 0)
        );
        assert_eq!(
            read(r#"{"Scroll":{"picture":7,"x":120,"y":80,"right":20}}"#),
            scroll(0, 20)
        );
        assert_eq!(read(r#"{"Type":{"text":"é\n\t"}}"#), Some(Act::Type("é\n\t".into())));
        assert_eq!(
            read(r#"{"Press":{"keys":"Ctrl+S"}}"#),
            Some(Act::Press("Ctrl+S".into()))
        );
        assert_eq!(read(r#"{"Focus":{"window":2}}"#), Some(Act::Focus(2)));
    }

    #[test]
    fn what_makes_no_sense_is_not_done() {
        let long = "a".repeat(101);
        for wrong in [
            r#"{"Click":{"x":120,"y":80}}"#,
            r#"{"Click":{"picture":7,"x":-1,"y":80}}"#,
            r#"{"Click":{"picture":7,"x":1.5,"y":80}}"#,
            r#"{"Click":{"picture":7,"x":1,"y":99999999999}}"#,
            r#"{"Click":{"picture":7,"x":1,"y":1,"button":"fourth"}}"#,
            r#"{"Click":{"picture":7,"x":1,"y":1,"button":4}}"#,
            r#"{"Click":{"picture":7,"x":1,"y":1,"count":0}}"#,
            r#"{"Click":{"picture":7,"x":1,"y":1,"count":4}}"#,
            r#"{"Click":{"picture":7,"x":1,"y":1,"count":"two"}}"#,
            r#"{"Click":{"picture":"last","x":1,"y":1}}"#,
            r#"{"Click":{"picture":7,"y":1}}"#,
            r#"{"Click":{"picture":7,"x":"left","y":1}}"#,
            r#"{"Scroll":{"picture":7,"down":1}}"#,
            r#"{"Scroll":{"picture":7,"x":1,"y":1,"right":"far"}}"#,
            r#"{"Scroll":{"picture":7,"x":1,"y":1}}"#,
            r#"{"Scroll":{"picture":7,"x":1,"y":1,"down":21}}"#,
            r#"{"Scroll":{"picture":7,"x":1,"y":1,"down":0.5}}"#,
            r#"{"Scroll":{"picture":7,"x":1,"y":1,"down":"far"}}"#,
            r#"{"Type":{"text":""}}"#,
            r#"{"Type":{"text":"\u001b[2J"}}"#,
            r#"{"Type":{"text":7}}"#,
            &format!(r#"{{"Type":{{"text":"{long}"}}}}"#),
            r#"{"Press":{"keys":""}}"#,
            &format!(r#"{{"Press":{{"keys":"{long}"}}}}"#),
            r#"{"Press":{}}"#,
            r#"{"Press":{"keys":7}}"#,
            r#"{"Type":{}}"#,
            r#"{"Focus":{"window":"two"}}"#,
            r#"{"Focus":{}}"#,
        ] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
    }
}
