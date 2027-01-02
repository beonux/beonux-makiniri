// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! What there is to tell, and the lines that tell it.

use crate::json::{Value, map};
use crate::request::{Request, TURNS};
use alloc::{
    collections::BTreeMap,
    string::{String, ToString},
    vec,
    vec::Vec,
};

/// A screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    /// The connector: `eDP-1`.
    pub name: String,
    /// Who made it.
    pub make: String,
    /// What it is called.
    pub model: String,
    /// Its serial number, when it says one.
    pub serial: Option<String>,
    /// What it can show: width and height in pixels, pictures per 1000
    /// seconds, and whether it prefers this.
    pub modes: Vec<(i32, i32, i32, bool)>,
    /// Which of them it shows; none while it is off.
    pub mode: Option<usize>,
    /// Its place and size in points: x, y, width, height.
    pub area: [i32; 4],
    /// Pixels per point.
    pub scale: f64,
    /// How it is turned: a place in [`TURNS`].
    pub turn: u8,
}

/// A workspace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workspace {
    /// Its number for good.
    pub id: u64,
    /// Its place on its output, from 1.
    pub index: u64,
    /// Its name, if the person gave one.
    pub name: Option<String>,
    /// The output it is on.
    pub output: String,
    /// Whether its output shows it.
    pub active: bool,
    /// Whether it has the focus.
    pub focused: bool,
    /// The window that has the focus when it does.
    pub window: Option<u64>,
}

/// A window.
#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    /// Its number for good.
    pub id: u64,
    /// Its title.
    pub title: String,
    /// The program: `org.beonux.Settings`.
    pub app: String,
    /// The process, if known.
    pub pid: Option<i32>,
    /// The workspace it is on; none while it is put away.
    pub workspace: Option<u64>,
    /// Whether it has the focus.
    pub focused: bool,
    /// Its column and row, from 1; none when it floats or is put away.
    pub place: Option<(u64, u64)>,
    /// Its width and height in points; those it had, when it is put away.
    pub size: (i32, i32),
    /// How its work stands, and what can be done with it.
    pub mark: Mark,
}

/// What the border and the pill of a window show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mark {
    /// `idle`, `streaming`, `error` or `awaiting_approval`.
    pub status: &'static str,
    /// `reference`, `agent` or `editor`.
    pub role: &'static str,
    /// The window that leads its cluster.
    pub cluster: u64,
    /// It was put away: it waits in the dock and its program goes on.
    pub away: bool,
    /// What the pill offers: name, label and keys of each.
    pub offers: Vec<[&'static str; 3]>,
}

/// Where the pill of a window is seen: in the middle of a window's top
/// edge, in points from the corner of its screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pill {
    /// The window it is for.
    pub window: u64,
    /// The screen it is on.
    pub output: String,
    /// The left edge of the window.
    pub x: i32,
    /// The top of the pill.
    pub y: i32,
    /// The width of the window.
    pub width: i32,
    /// The height of the pill: one row, or two with those of the cluster.
    pub height: i32,
}

/// All there is to tell.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// The screens.
    pub outputs: Vec<Output>,
    /// The workspaces, output by output, top to bottom.
    pub workspaces: Vec<Workspace>,
    /// The windows.
    pub windows: Vec<Window>,
    /// The upper left corner of each window that is seen, on its screen,
    /// by number. Only an answer tells it: an event for every step of a
    /// window that is dragged would keep the shell busy.
    pub corners: BTreeMap<u64, (i32, i32)>,
    /// Whether all windows are shown.
    pub overview: bool,
    /// The pill that is seen, if there is one.
    pub pill: Option<Pill>,
}

/// The answer to an action that was taken on.
#[must_use]
pub fn handled() -> String {
    ok("Handled".into())
}

/// The event that tells the program of a window what a person chose there.
#[must_use]
pub fn chosen(window: u64, action: &str) -> String {
    let words = map([("id", window.into()), ("action", action.into())]);
    map([("WindowActionChosen", words)]).to_string()
}

/// The answer to a change of a screen: whether there is one by that name.
#[must_use]
pub fn shaped(found: bool) -> String {
    let how = if found { "Applied" } else { "OutputWasMissing" };
    ok(map([("OutputConfigChanged", how.into())]))
}

/// The event that says that the config file was read again, or that it
/// could not be and the old one stays.
#[must_use]
pub fn loaded(failed: bool) -> String {
    map([("ConfigLoaded", map([("failed", failed.into())]))]).to_string()
}

/// The event that says that a picture is in its file.
#[must_use]
pub fn shot(path: &str) -> String {
    map([("ScreenshotCaptured", map([("path", path.into())]))]).to_string()
}

/// The event that says which shortcut a person pressed, and what it does when
/// the config file has words for it. Never a key that only types.
#[must_use]
pub fn used(keys: &str, title: Option<&str>) -> String {
    let words = map([("keys", keys.into()), ("title", title.into())]);
    map([("BeonuxShortcutUsed", words)]).to_string()
}

/// The event that says which screen a person uses with a finger now, or that
/// it is none: a key or a mouse was used after it.
#[must_use]
pub fn touched(output: Option<&str>) -> String {
    map([("BeonuxTouchUsed", map([("output", output.into())]))]).to_string()
}

/// The event that says which app keeps the screen awake now, such as one that
/// plays a film, or that none does.
#[must_use]
pub fn awake(app: Option<&str>) -> String {
    map([("BeonuxAwake", map([("app", app.into())]))]).to_string()
}

/// The event that says whether a person who uses a finger is in a field for
/// text now, so the keyboard on the screen can open by itself.
#[must_use]
pub fn text_wanted(wanted: bool) -> String {
    map([("BeonuxTextWanted", map([("wanted", wanted.into())]))]).to_string()
}

/// What the keys say in the layout in use: the place of each, and its signs
/// alone, with Shift, with `AltGr` and with both. An empty one says nothing,
/// and one that waits is an accent for the next letter.
#[must_use]
pub fn keys(layout: &str, layouts: u32, keys: &[(u32, Vec<(String, bool)>)]) -> String {
    let key = |(code, signs): &(u32, Vec<(String, bool)>)| {
        let says = signs.iter().map(|(sign, _)| sign.as_str().into()).collect();
        let waits = signs.iter().map(|(_, waits)| (*waits).into()).collect();
        let place = u64::from(*code).into();
        map([
            ("code", place),
            ("says", Value::List(says)),
            ("waits", Value::List(waits)),
        ])
    };
    let told = map([
        ("layout", layout.into()),
        ("layouts", u64::from(layouts).into()),
        ("keys", Value::List(keys.iter().map(key).collect())),
    ]);
    ok(map([("BeonuxKeys", told)]))
}

/// The answer to a request that cannot be met.
#[must_use]
pub fn failed(why: &str) -> String {
    map([("Err", why.into())]).to_string()
}

fn ok(value: Value) -> String {
    map([("Ok", value)]).to_string()
}

/// The answer to a request that asks for nothing in a state: only a host
/// with a keyboard, or with a person, knows more.
fn without_value(request: &Request) -> String {
    match request {
        Request::Keys => failed("no keyboard"),
        Request::Agent(_) => failed("off: agents cannot see this desktop"),
        Request::Tool(_) => failed("off: this desktop asks nothing about tools"),
        _ => handled(),
    }
}

impl State {
    /// The same without the titles of these windows.
    #[must_use]
    pub fn without_titles(&self, of: &[u64]) -> Self {
        let mut state = self.clone();
        for window in state.windows.iter_mut().filter(|w| of.contains(&w.id)) {
            window.title.clear();
        }
        state
    }

    /// The answer to `request`. An action is the caller's to do; its
    /// answer and that of an event stream only say that it was heard.
    #[must_use]
    pub fn answer(&self, request: &Request, version: &str) -> String {
        match self.answer_value(request, version) {
            Some((name, value)) => ok(map([(name, value)])),
            None => without_value(request),
        }
    }

    fn answer_value(&self, request: &Request, version: &str) -> Option<(&'static str, Value)> {
        let pair = match request {
            Request::Version => ("Version", version.into()),
            Request::Outputs => ("Outputs", self.outputs()),
            Request::Workspaces => ("Workspaces", self.workspaces()),
            Request::Windows => ("Windows", self.placed_windows()),
            Request::OverviewState => ("OverviewState", self.overview()),
            Request::FocusedWindow => ("FocusedWindow", self.focused_window().map(|w| self.placed(w)).into()),
            Request::FocusedOutput => ("FocusedOutput", self.focused_output().map(output).into()),
            _ => return None,
        };
        Some(pair)
    }

    fn placed_windows(&self) -> Value {
        Value::List(self.windows.iter().map(|w| self.placed(w)).collect())
    }

    /// The events that tell a listener what changed since `before`, a line
    /// each; from an empty state, the first ones a stream starts with.
    /// The workspaces come before the windows on them.
    #[must_use]
    pub fn events(&self, before: Option<&Self>) -> Vec<String> {
        let mut lines = Vec::new();
        if before.is_none_or(|b| b.workspaces != self.workspaces) {
            let list = map([("workspaces", self.workspaces())]);
            lines.push(map([("WorkspacesChanged", list)]).to_string());
        }
        if before.is_none_or(|b| b.windows != self.windows) {
            lines.push(write::windows_changed(&self.windows));
        }
        if before.is_none_or(|b| b.overview != self.overview) {
            lines.push(map([("OverviewOpenedOrClosed", self.overview())]).to_string());
        }
        if before.is_none_or(|b| b.pill != self.pill) {
            let seen = map([("pill", self.pill.as_ref().map(pill).into())]);
            lines.push(map([("BeonuxPillChanged", seen)]).to_string());
        }
        lines
    }

    /// Serialize the `WindowsChanged` event directly into a reusable `out`
    /// buffer, avoiding per-event allocations on embedded or high-rate loops.
    pub fn windows_changed_into(&self, out: &mut String) {
        write::windows_changed_into(&self.windows, out);
    }

    fn overview(&self) -> Value {
        map([("is_open", self.overview.into())])
    }

    fn focused_window(&self) -> Option<&Window> {
        self.windows.iter().find(|w| w.focused)
    }

    fn focused_output(&self) -> Option<&Output> {
        let on = self.workspaces.iter().find(|w| w.focused)?;
        self.outputs.iter().find(|o| o.name == on.output)
    }

    fn outputs(&self) -> Value {
        Value::Map(self.outputs.iter().map(|o| (o.name.clone(), output(o))).collect())
    }

    fn workspaces(&self) -> Value {
        Value::List(self.workspaces.iter().map(workspace).collect())
    }

    fn placed(&self, w: &Window) -> Value {
        window(w, self.corners.get(&w.id))
    }
}

fn pill(p: &Pill) -> Value {
    map([
        ("window", p.window.into()),
        ("output", p.output.as_str().into()),
        ("x", p.x.into()),
        ("y", p.y.into()),
        ("width", p.width.into()),
        ("height", p.height.into()),
    ])
}

fn output(o: &Output) -> Value {
    let [x, y, wide, high] = o.area;
    let modes = o.modes.iter().map(|(width, height, rate, best)| {
        map([
            ("width", (*width).into()),
            ("height", (*height).into()),
            ("refresh_rate", (*rate).into()),
            ("is_preferred", (*best).into()),
        ])
    });
    let logical = map([
        ("x", x.into()),
        ("y", y.into()),
        ("width", wide.into()),
        ("height", high.into()),
        ("scale", o.scale.into()),
        ("transform", TURNS.get(usize::from(o.turn)).copied().into()),
    ]);
    map([
        ("name", o.name.as_str().into()),
        ("make", o.make.as_str().into()),
        ("model", o.model.as_str().into()),
        ("serial", o.serial.as_deref().into()),
        ("physical_size", Value::Null),
        ("modes", Value::List(modes.collect())),
        ("current_mode", o.mode.map(|m| m as u64).into()),
        ("is_custom_mode", false.into()),
        ("vrr_supported", false.into()),
        ("vrr_enabled", false.into()),
        ("logical", o.mode.map(|_| logical).into()),
    ])
}

fn workspace(w: &Workspace) -> Value {
    map([
        ("id", w.id.into()),
        ("idx", w.index.into()),
        ("name", w.name.as_deref().into()),
        ("output", w.output.as_str().into()),
        ("is_urgent", false.into()),
        ("is_active", w.active.into()),
        ("is_focused", w.focused.into()),
        ("active_window_id", w.window.into()),
    ])
}

fn window(w: &Window, corner: Option<&(i32, i32)>) -> Value {
    let (wide, high) = w.size;
    let tile = vec![f64::from(wide), f64::from(high)];
    let layout = map([
        (
            "pos_in_scrolling_layout",
            w.place.map(|(column, row)| vec![column, row]).into(),
        ),
        ("tile_size", tile.into()),
        ("window_size", vec![wide, high].into()),
        (
            "tile_pos_in_workspace_view",
            corner.map(|(x, y)| vec![f64::from(*x), f64::from(*y)]).into(),
        ),
        ("window_offset_in_tile", vec![0.0, 0.0].into()),
    ]);
    let offers = w.mark.offers.iter().map(|[name, label, keys]| {
        map([
            ("action", (*name).into()),
            ("label", (*label).into()),
            ("keys", (*keys).into()),
        ])
    });
    let beonux = map([
        ("status", w.mark.status.into()),
        ("role", w.mark.role.into()),
        ("cluster", w.mark.cluster.into()),
        ("away", w.mark.away.into()),
        ("actions", Value::List(offers.collect())),
    ]);
    map([
        ("id", w.id.into()),
        ("title", w.title.as_str().into()),
        ("app_id", w.app.as_str().into()),
        ("pid", w.pid.into()),
        ("workspace_id", w.workspace.into()),
        ("is_focused", w.focused.into()),
        ("is_floating", (w.place.is_none() && w.workspace.is_some()).into()),
        (
            "is_urgent",
            matches!(w.mark.status, "awaiting_approval" | "error").into(),
        ),
        ("layout", layout),
        ("focus_timestamp", Value::Null),
        ("beonux", beonux),
    ])
}

#[path = "state_write.rs"]
mod write;

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
