// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a program can ask.

use crate::agent::Agent;
use crate::json::{Value, parse};
use crate::tool::Tool;
use alloc::{borrow::ToOwned, format, string::String};

/// One request, a line.
#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    /// The version of the window manager.
    Version,
    /// Every output.
    Outputs,
    /// Every workspace.
    Workspaces,
    /// Every window.
    Windows,
    /// The window with the focus.
    FocusedWindow,
    /// The output with the focus.
    FocusedOutput,
    /// Whether all windows are shown.
    OverviewState,
    /// All there is now, then every change.
    EventStream,
    /// What each key says in the layout in use.
    Keys,
    /// Something about an agent that sees the desktop.
    Agent(Agent),
    /// Something about one call of a tool.
    Tool(Tool),
    /// Do something.
    Act(Action),
}

/// The requests that are one word.
const PLAIN: [(&str, Request); 9] = [
    ("Version", Request::Version),
    ("Outputs", Request::Outputs),
    ("Workspaces", Request::Workspaces),
    ("Windows", Request::Windows),
    ("FocusedWindow", Request::FocusedWindow),
    ("FocusedOutput", Request::FocusedOutput),
    ("OverviewState", Request::OverviewState),
    ("EventStream", Request::EventStream),
    ("BeonuxKeys", Request::Keys),
];

/// What a keyboard that is drawn on the screen asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// Press a key in the app in use. The host must be sure that a person
    /// touches that keyboard.
    Type {
        /// The place of the key, as Linux numbers them.
        code: u32,
        /// Which of its signs: 0, or 1 with Shift, or 2 and 3 with `AltGr`.
        level: u32,
        /// With Control.
        ctrl: bool,
    },
    /// The next of the person's keyboard layouts.
    NextLayout,
}

/// What a screen is to become. No value leaves the choice to us.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Width and height in pixels, and pictures in a second.
    Mode(Option<(i32, i32, Option<f64>)>),
    /// How much larger everything is drawn.
    Scale(Option<f64>),
    /// How it is turned: a place in [`TURNS`].
    Turn(u8),
    /// On, or dark while another one is on.
    On(bool),
    /// Where its corner is, in the units windows are placed in.
    Place(Option<(i32, i32)>),
}

/// The ways to turn a screen, against the clock; the last four are
/// mirrored too.
pub const TURNS: [&str; 8] = [
    "Normal",
    "90",
    "180",
    "270",
    "Flipped",
    "Flipped90",
    "Flipped180",
    "Flipped270",
];

/// Which workspace is meant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Which {
    /// By its number for good.
    Id(u64),
    /// By its place on the focused output, from 1.
    Index(u64),
    /// By its name.
    Name(String),
}

/// What the shell and `niri msg action` ask for.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// End the session.
    Quit,
    /// Read the config file again.
    Reload,
    /// Turn every screen on, or off.
    Screens(bool),
    /// Focus a window.
    FocusWindow(u64),
    /// Close a window, or the one with the focus.
    CloseWindow(Option<u64>),
    /// Focus the column on the left, or on the right.
    FocusColumn {
        /// On the left.
        left: bool,
    },
    /// Give the column in use this share of its screen, from 0.05 to 1.
    Width(f64),
    /// Make the column in use wider by this share of its screen, or narrower below 0.
    WidthBy(f64),
    /// Show all windows, or the desk; none is the other one.
    Overview(Option<bool>),
    /// Show all windows of the app of this window, or of the one in use; again for the desk.
    ShowApp(Option<u64>),
    /// Move the windows aside to show the desktop, or bring them back.
    ShowDesktop,
    /// From the desktop to the windows and on to all of them, or the way back.
    StepView {
        /// Towards all of them.
        up: bool,
    },
    /// Show the workspace above, or below.
    StepWorkspace {
        /// Above.
        up: bool,
    },
    /// Show the workspace shown before this one.
    WorkspaceBefore,
    /// Show a workspace.
    FocusWorkspace(Which),
    /// Focus an output, by name.
    FocusMonitor(String),
    /// Move a workspace, or the one shown, to a place from 1.
    MoveWorkspace {
        /// Where to.
        index: u64,
        /// Which one.
        which: Option<Which>,
    },
    /// Change a screen, by its name.
    ShapeScreen(String, Shape),
    /// Let a window, or the one in use, fill its screen, or no longer.
    Full(Option<u64>),
    /// Let a window, or the one in use, float over the others, or put it
    /// back into the strip.
    Float(Option<u64>),
    /// Write a picture of a window, or of the one in use, to a new file.
    ShootWindow {
        /// The window.
        id: Option<u64>,
        /// The file, from the root of the disk.
        path: String,
        /// With the pointer, when it is over the window.
        pointer: bool,
    },
    /// Name a workspace, or the one shown; no name takes it away.
    NameWorkspace {
        /// The name.
        name: Option<String>,
        /// Which one.
        which: Option<Which>,
    },
    /// A program says how the work in its window stands.
    SetStatus {
        /// The window.
        id: u64,
        /// `idle`, `streaming`, `error` or `awaiting_approval`.
        status: String,
        /// `reference`, `agent` or `editor`, when it says so.
        role: Option<String>,
    },
    /// Whether the person wants no movement.
    ReduceMotion(bool),
    /// Something of the keyboard.
    Keyboard(Key),
    /// A person has seen the error of this window.
    AcknowledgeStatus(u64),
    /// Something the pill of a window offers.
    WindowAction {
        /// The window.
        id: u64,
        /// The offer.
        name: String,
    },
    /// Something for a whole cluster: `park`, `promote` or `commit`.
    ClusterAction {
        /// Any window of it.
        id: u64,
        /// What to do.
        name: String,
    },
}

impl Request {
    /// Read a request from a line.
    ///
    /// # Errors
    ///
    /// Why it is none, for the program that sent it.
    pub fn parse(line: &str) -> Result<Self, String> {
        let value = parse(line).map_err(|e| format!("not JSON: {e}"))?;
        if let Some(action) = value.get("Action") {
            return Action::read(action).map(Self::Act);
        }
        if let Some(asked) = Self::of_members(&value) {
            return asked;
        }
        let word = value.text().ok_or("unknown request")?;
        let plain = PLAIN.iter().find(|(name, _)| *name == word);
        plain
            .map(|(_, request)| request.clone())
            .ok_or_else(|| format!("unknown request: {word}"))
    }

    /// One that has words of its own: about an output, an agent or a tool.
    fn of_members(value: &Value) -> Option<Result<Self, String>> {
        let (read, wrong) = if let Some(output) = value.get("Output") {
            let shaped = Shape::read(output).map(|(name, shape)| Action::ShapeScreen(name, shape));
            (shaped.map(Self::Act), "unknown change of an output")
        } else if let Some(agent) = value.get("BeonuxAgent") {
            let read = Agent::read(agent).map(Self::Agent);
            (read, "unknown request about an agent, or wrong words for it")
        } else {
            let read = Tool::read(value.get("BeonuxTool")?).map(Self::Tool);
            (read, "unknown request about a tool, or wrong words for it")
        };
        Some(read.ok_or_else(|| wrong.into()))
    }
}

impl Key {
    fn read(name: &str, words: &Value) -> Option<Self> {
        if name == "SwitchLayout" {
            return (words.get("layout")?.text()? == "Next").then_some(Self::NextLayout);
        }
        let small = |member| u32::try_from(words.get(member)?.count()?).ok();
        Some(Self::Type {
            code: small("code").filter(|c| (1..=111).contains(c))?,
            level: small("level").unwrap_or(0).min(3),
            ctrl: words.get("ctrl").and_then(Value::truth).unwrap_or(false),
        })
    }
}

impl Shape {
    /// The screen meant, and what it is to become.
    fn read(value: &Value) -> Option<(String, Self)> {
        let name = value.get("output")?.text()?.to_owned();
        let action = value.get("action")?;
        Self::read_action(action).map(|shape| (name, shape))
    }

    fn read_action(action: &Value) -> Option<Self> {
        if let Some(on @ ("On" | "Off")) = action.text() {
            return Some(Self::On(on == "On"));
        }
        Self::read_mode_or_turn(action).or_else(|| Self::read_place_or_scale(action))
    }

    fn read_mode_or_turn(action: &Value) -> Option<Self> {
        if let Some(mode) = action.get("Mode").and_then(|v| v.get("mode")) {
            return Self::read_mode(mode);
        }
        let turn = action.get("Transform").and_then(|v| v.get("transform"))?;
        (0..)
            .zip(TURNS)
            .find(|(_, t)| Some(*t) == turn.text())
            .map(|(at, _)| Self::Turn(at))
    }

    fn read_place_or_scale(action: &Value) -> Option<Self> {
        if let Some(place) = action.get("Position").and_then(|v| v.get("position")) {
            return Self::read_place(place);
        }
        Self::read_scale(action.get("Scale").and_then(|v| v.get("scale"))?)
    }

    fn read_mode(mode: &Value) -> Option<Self> {
        if mode.text() == Some("Automatic") {
            return Some(Self::Mode(None));
        }
        let exact = mode.get("Specific")?;
        let side = |member| i32::try_from(exact.get(member)?.count()?).ok().filter(|n| *n > 0);
        let rate = exact.get("refresh").and_then(Value::number);
        Some(Self::Mode(Some((side("width")?, side("height")?, rate))))
    }

    fn read_place(place: &Value) -> Option<Self> {
        if place.text() == Some("Automatic") {
            return Some(Self::Place(None));
        }
        let exact = place.get("Specific")?;
        Some(Self::Place(Some((coord(exact, "x")?, coord(exact, "y")?))))
    }

    fn read_scale(scale: &Value) -> Option<Self> {
        if scale.text() == Some("Automatic") {
            return Some(Self::Scale(None));
        }
        let factor = scale.get("Specific")?.number().filter(|n| (0.5..=10.0).contains(n))?;
        Some(Self::Scale(Some(factor)))
    }
}

#[allow(clippy::cast_possible_truncation)] // the range is checked
fn coord(exact: &Value, member: &str) -> Option<i32> {
    let far = exact
        .get(member)?
        .number()
        .filter(|n| (-65_536.0..=65_536.0).contains(n))?;
    Some((far + if far >= 0.0 { 0.5 } else { -0.5 }) as i32)
}

impl Action {
    /// An action is an object with one member: its name, and its words.
    fn read(value: &Value) -> Result<Self, String> {
        let Value::Map(members) = value else {
            return Err("an action is an object with one name".into());
        };
        let [(name, words)] = members.as_slice() else {
            return Err("an action is an object with one name".into());
        };
        Self::plain(name)
            .or_else(|| Self::with_words(name, words))
            .ok_or_else(|| format!("unknown action, or wrong words for it: {name}"))
    }

    fn plain(name: &str) -> Option<Self> {
        match name {
            // The shell asks before it sends this one.
            "Quit" => Some(Self::Quit),
            "LoadConfigFile" => Some(Self::Reload),
            "PowerOnMonitors" => Some(Self::Screens(true)),
            "PowerOffMonitors" => Some(Self::Screens(false)),
            "ToggleOverview" => Some(Self::Overview(None)),
            "OpenOverview" => Some(Self::Overview(Some(true))),
            _ => Self::plain_focus(name),
        }
    }

    fn plain_focus(name: &str) -> Option<Self> {
        match name {
            "CloseOverview" => Some(Self::Overview(Some(false))),
            "ShowDesktop" => Some(Self::ShowDesktop),
            "FocusWorkspaceUp" => Some(Self::StepWorkspace { up: true }),
            "FocusWorkspaceDown" => Some(Self::StepWorkspace { up: false }),
            "FocusWorkspacePrevious" => Some(Self::WorkspaceBefore),
            "FocusColumnLeft" => Some(Self::FocusColumn { left: true }),
            "FocusColumnRight" => Some(Self::FocusColumn { left: false }),
            _ => None,
        }
    }

    fn with_words(name: &str, words: &Value) -> Option<Self> {
        Self::for_window(name, words)
            .or_else(|| Self::for_workspace(name, words))
            .or_else(|| Self::for_work(name, words))
    }

    fn for_window(name: &str, words: &Value) -> Option<Self> {
        match name {
            "FocusWindow" => words.get("id").and_then(Value::count).map(Self::FocusWindow),
            "CloseWindow" => optional_id(words, Self::CloseWindow),
            "ShowAppWindows" => optional_id(words, Self::ShowApp),
            "FullscreenWindow" => optional_id(words, Self::Full),
            "ToggleWindowFloating" => optional_id(words, Self::Float),
            "ScreenshotWindow" => read_shoot_window(words),
            "SetColumnWidth" => read_column_width(words.get("change")?),
            _ => None,
        }
    }

    fn for_workspace(name: &str, words: &Value) -> Option<Self> {
        match name {
            "FocusWorkspace" => Which::read(words, "reference").ok()?.map(Self::FocusWorkspace),
            "ReduceMotion" => words.get("on").and_then(Value::truth).map(Self::ReduceMotion),
            "FocusMonitor" => named_text(words, "output").map(Self::FocusMonitor),
            "TypeKey" | "SwitchLayout" => Key::read(name, words).map(Self::Keyboard),
            _ => Self::for_workspace_edit(name, words),
        }
    }

    fn for_workspace_edit(name: &str, words: &Value) -> Option<Self> {
        match name {
            "MoveWorkspaceToIndex" => Some(Self::MoveWorkspace {
                index: words.get("index").and_then(Value::count)?,
                which: Which::read(words, "reference").ok()?,
            }),
            "SetWorkspaceName" => Some(Self::NameWorkspace {
                name: Some(named_text(words, "name")?),
                which: Which::read(words, "workspace").ok()?,
            }),
            "UnsetWorkspaceName" => Some(Self::NameWorkspace {
                name: None,
                which: Which::read(words, "reference").ok()?,
            }),
            _ => None,
        }
    }

    /// What is about the work in a window, not its place.
    fn for_work(name: &str, words: &Value) -> Option<Self> {
        let id = words.get("id").and_then(Value::count)?;
        match name {
            "SetStatus" => Some(Self::SetStatus {
                id,
                status: named_text(words, "status")?,
                role: named_text(words, "role"),
            }),
            "AcknowledgeStatus" => Some(Self::AcknowledgeStatus(id)),
            "WindowAction" => named_text(words, "action").map(|name| Self::WindowAction { id, name }),
            "ClusterAction" => named_text(words, "action").map(|name| Self::ClusterAction { id, name }),
            _ => None,
        }
    }
}

fn named_text(words: &Value, member: &str) -> Option<String> {
    words.get(member).and_then(Value::text).map(str::to_owned)
}

fn optional_id(words: &Value, make: fn(Option<u64>) -> Action) -> Option<Action> {
    match words.get("id") {
        None | Some(Value::Null) => Some(make(None)),
        Some(value) => value.count().map(|id| make(Some(id))),
    }
}

fn read_shoot_window(words: &Value) -> Option<Action> {
    Some(Action::ShootWindow {
        id: words.get("id").and_then(Value::count),
        path: named_text(words, "path").filter(|p| p.starts_with('/'))?,
        pointer: words.get("show_pointer").and_then(Value::truth).unwrap_or(false),
    })
}

fn read_column_width(change: &Value) -> Option<Action> {
    if let Some(by) = change.get("AdjustProportion") {
        let by = by.number()?;
        return ((-100.0..=100.0).contains(&by)).then_some(Action::WidthBy(by / 100.0));
    }
    let percent = change.get("SetProportion")?.number()?;
    (5.0..=100.0)
        .contains(&percent)
        .then_some(Action::Width(percent / 100.0))
}

/// What was given is no workspace.
struct NoWorkspace;

impl Which {
    /// The workspace in member `name`, or none when none is given. What is
    /// given but is no workspace is an error: it must not pass for the one
    /// shown.
    fn read(words: &Value, name: &str) -> Result<Option<Self>, NoWorkspace> {
        let value = match words.get(name) {
            None | Some(Value::Null) => return Ok(None),
            Some(value) => value,
        };
        let id = value.get("Id").and_then(Value::count).map(Self::Id);
        let index = value.get("Index").and_then(Value::count).map(Self::Index);
        let named = value.get("Name").and_then(Value::text);
        id.or(index)
            .or(named.map(|n| Self::Name(n.to_owned())))
            .map(Some)
            .ok_or(NoWorkspace)
    }
}

#[cfg(test)]
#[path = "request_tests.rs"]
mod tests;
