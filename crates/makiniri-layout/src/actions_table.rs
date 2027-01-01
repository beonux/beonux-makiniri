// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The registry's rows (see `actions`): one per command.

use crate::Layout;
use crate::actions::{Action, Run, height, option, share, width};
use crate::protocol::{id, number, open, viewport};

macro_rules! session {
    ($name:expr, $usage:expr, $summary:expr) => {
        Action {
            name: $name,
            usage: $usage,
            summary: $summary,
            undoable: false,
            niri: None,
            run: None,
        }
    };
}

macro_rules! view {
    ($name:expr, $summary:expr, $niri:expr, $run:expr) => {
        Action {
            name: $name,
            usage: "",
            summary: $summary,
            undoable: false,
            niri: Some($niri),
            run: Some(Run::Plain($run)),
        }
    };
}

macro_rules! edit {
    ($name:expr, $summary:expr, $niri:expr, $run:expr) => {
        Action {
            name: $name,
            usage: "",
            summary: $summary,
            undoable: true,
            niri: Some($niri),
            run: Some(Run::Plain($run)),
        }
    };
}

macro_rules! words {
    ($name:expr, $usage:expr, $summary:expr, $undoable:expr, $niri:expr, $run:expr) => {
        Action {
            name: $name,
            usage: $usage,
            summary: $summary,
            undoable: $undoable,
            niri: $niri,
            run: Some(Run::Words($run)),
        }
    };
}

/// Every command, in the order `--help` and `docs/PARITY.md` list them.
pub const ACTIONS: &[Action] = &[
    session!(
        "viewport",
        "X Y W H GAP",
        "Start again on one display: its usable area and the gap between columns"
    ),
    words!(
        "display",
        "X Y W H GAP",
        "Add a display right of the last",
        false,
        None,
        |l, a| l.add_display(viewport(a)?)
    ),
    session!(
        "displays",
        "KEY X Y W H GAP ...",
        "Every display at once, each by the platform's key: workspaces stay with their display"
    ),
    option(
        "center-focused-column",
        "never|always|on-overflow",
        "niri's layout option: when the focused column is centred",
        |l, a| l.centre_focused(only(a)),
    ),
    view!(
        "focus-previous",
        "Focus the window focused before, wherever it is",
        "focus-window-previous",
        Layout::focus_previous
    ),
    edit!(
        "move-left-or-to-display-left",
        "Move the column left, or at the end to the display on the left",
        "move-column-left-or-to-monitor-left",
        |l| l.move_or_to_display(true)
    ),
    edit!(
        "move-right-or-to-display-right",
        "Move the column right, or at the end to the display on the right",
        "move-column-right-or-to-monitor-right",
        |l| l.move_or_to_display(false)
    ),
    words!(
        "workspace-names",
        "[NAME...]",
        "niri's named workspaces: name the first display's top workspaces",
        false,
        None,
        Layout::set_names
    ),
    option(
        "preset-widths",
        "[SHARE...]",
        "niri's layout option: the widths cycle-width steps through (none: niri's)",
        Layout::preset_widths,
    ),
    option(
        "preset-heights",
        "[SHARE...]",
        "niri's layout option: the heights cycle-height steps through (none: niri's)",
        Layout::preset_heights,
    ),
    option(
        "workspace-auto-back-and-forth",
        "on|off",
        "niri's input option: the workspace shown, asked for again, goes back to the one before",
        |l, a| l.workspace_back_and_forth(only(a)),
    ),
    option(
        "default-column-display",
        "normal|tabbed",
        "niri's layout option: whether a new window's column starts tabbed",
        |l, a| l.default_column_display(only(a)),
    ),
    option(
        "row-across-screens",
        "on|off",
        "Whether one row of windows runs through screens that stand side by side (Linux)",
        |l, a| l.row_across_screens(only(a)),
    ),
    option(
        "always-center-single-column",
        "on|off",
        "niri's layout option: a column alone on its workspace is centred",
        |l, a| l.centre_single(only(a)),
    ),
    words!(
        "open",
        "ID [D [SHARE]]",
        "Tile a window, right of the focus, on display D, at SHARE of the screen",
        false,
        None,
        open
    ),
    words!(
        "close",
        "ID",
        "Let a window go (it stays open, where it is)",
        false,
        None,
        |l, a| id(a).map(|v| l.close(v))
    ),
    words!(
        "away",
        "ID",
        "Set aside a window on another macOS Desktop, keeping its place",
        false,
        None,
        |l, a| id(a).map(|v| l.set_aside(v))
    ),
    words!(
        "back",
        "ID",
        "Put a window set aside back in its place",
        false,
        None,
        |l, a| id(a).map(|v| l.put_back(v))
    ),
    view!(
        "overview",
        "Every window's place, changing nothing",
        "toggle-overview",
        |_| ()
    ),
    words!(
        "focus",
        "ID",
        "Focus a window, showing its workspace and display",
        false,
        None,
        |l, a| id(a).map(|v| l.focus(v))
    ),
    words!(
        "bring",
        "ID",
        "Bring a window to the shown workspace and focus it",
        true,
        None,
        |l, a| id(a).map(|v| l.bring(v))
    ),
    words!(
        "fill",
        "ID",
        "Give a window's column its whole screen, edge to edge (a window filling its screen)",
        true,
        None,
        |l, a| id(a).map(|v| l.fill(v))
    ),
    words!(
        "move-onto",
        "ID OTHER",
        "Move a window's column to where another window's column is (a window put on its place)",
        true,
        None,
        |l, a| {
            let other = id(a.get(1..).unwrap_or_default())?;
            id(a).map(|window| l.move_onto(window, other))
        }
    ),
    session!(
        "tick",
        "NS",
        "The platform's clock, in nanoseconds, sent before frames read back"
    ),
    session!(
        "seen",
        "ID X Y W H",
        "A frame read back: a size not yet taken waits, another is kept, a stray is put back once"
    ),
    session!("undo", "", "Take back the last change to the layout's shape"),
    view!(
        "focus-left",
        "Focus the column on the left, or the display beside",
        "focus-column-left",
        |l| l.focus_column(true)
    ),
    view!(
        "focus-right",
        "Focus the column on the right, or the display beside",
        "focus-column-right",
        |l| l.focus_column(false)
    ),
    view!(
        "focus-up",
        "Focus the window above in the column",
        "focus-window-up",
        |l| l.current_mut().focus_up()
    ),
    view!(
        "focus-down",
        "Focus the window below in the column",
        "focus-window-down",
        |l| l.current_mut().focus_down()
    ),
    view!("focus-first", "Focus the first column", "focus-column-first", |l| {
        l.current_mut().focus_first();
    }),
    view!("focus-last", "Focus the last column", "focus-column-last", |l| {
        l.current_mut().focus_last();
    }),
    edit!("move-left", "Move the column left", "move-column-left", |l| {
        l.current_mut().move_left();
    }),
    edit!("move-right", "Move the column right", "move-column-right", |l| {
        l.current_mut().move_right();
    }),
    edit!(
        "move-first",
        "Move the column to the start",
        "move-column-to-first",
        |l| {
            l.current_mut().move_first();
        }
    ),
    edit!("move-last", "Move the column to the end", "move-column-to-last", |l| {
        l.current_mut().move_last();
    }),
    view!(
        "center-column",
        "Centre the column on the screen",
        "center-column",
        |l| {
            l.current_mut().center_column();
        }
    ),
    view!(
        "center-visible",
        "Centre the columns wholly on screen, together",
        "center-visible-columns",
        |l| l.current_mut().center_visible_columns()
    ),
    edit!(
        "consume-or-expel-left",
        "Stack into the column on the left, or take out",
        "consume-or-expel-window-left",
        |l| l.current_mut().consume_or_expel(true)
    ),
    edit!(
        "consume-or-expel-right",
        "Stack into the column on the right, or take out",
        "consume-or-expel-window-right",
        |l| l.current_mut().consume_or_expel(false)
    ),
    edit!(
        "cycle-width",
        "Next width: quarters, thirds, half",
        "switch-preset-column-width",
        |l| l.cycle_width(true)
    ),
    edit!(
        "cycle-width-back",
        "The width before, round from the first to the last",
        "switch-preset-column-width-back",
        |l| l.cycle_width(false)
    ),
    edit!(
        "expand-width",
        "Widen the column to fill the room the columns on screen leave",
        "expand-column-to-available-width",
        |l| l.current_mut().expand_to_available_width()
    ),
    edit!("toggle-full-width", "Full width, and back", "maximize-column", |l| {
        l.current_mut().toggle_full_width();
    }),
    words!(
        "width-by",
        "S",
        "Add S, from -1 to 1, to the focused column's share",
        true,
        Some("set-column-width"),
        |l, a| number(a.first(), -1.0, 1.0).map(|v| l.current_mut().grow_width(v))
    ),
    words!(
        "share",
        "S [ID]",
        "Give the focused column, or window ID's, S of the screen, 0.05 to 1",
        true,
        Some("set-column-width"),
        share
    ),
    words!(
        "width",
        "ID POINTS",
        "Keep a column at the width its window was given",
        true,
        None,
        width
    ),
    words!(
        "height",
        "ID POINTS",
        "Keep a stacked window at the height it was given",
        true,
        None,
        height
    ),
    edit!(
        "cycle-height",
        "Next height in the column, from the height presets",
        "switch-preset-window-height",
        Layout::cycle_height
    ),
    edit!(
        "reset-heights",
        "Equal heights in the column",
        "reset-window-height",
        |l| {
            l.current_mut().reset_heights();
        }
    ),
    edit!(
        "toggle-tabbed",
        "Show the column as tabs, and back",
        "toggle-column-tabbed-display",
        |l| l.current_mut().toggle_tabbed()
    ),
    edit!("move-up", "Move the window up its column", "move-window-up", |l| {
        l.current_mut().move_window(true);
    }),
    edit!(
        "move-down",
        "Move the window down its column",
        "move-window-down",
        |l| {
            l.current_mut().move_window(false);
        }
    ),
    view!("workspace-up", "Show the workspace above", "focus-workspace-up", |l| {
        l.switch_workspace(true);
    }),
    view!(
        "workspace-down",
        "Show the workspace below",
        "focus-workspace-down",
        |l| {
            l.switch_workspace(false);
        }
    ),
    words!(
        "workspace",
        "N|NAME",
        "Show workspace N, counted from 1, or the one named NAME",
        false,
        Some("focus-workspace"),
        Layout::focus_workspace_word
    ),
    view!(
        "workspace-previous",
        "Show the workspace shown before",
        "focus-workspace-previous",
        Layout::focus_workspace_previous
    ),
    edit!(
        "move-workspace-up",
        "Move the workspace up the list",
        "move-workspace-up",
        |l| {
            l.move_workspace(true);
        }
    ),
    edit!(
        "move-workspace-down",
        "Move the workspace down the list",
        "move-workspace-down",
        |l| {
            l.move_workspace(false);
        }
    ),
    edit!(
        "move-to-workspace-up",
        "Move the column to the workspace above",
        "move-column-to-workspace-up",
        |l| l.move_to_workspace(true)
    ),
    edit!(
        "move-to-workspace-down",
        "Move the column to the workspace below",
        "move-column-to-workspace-down",
        |l| l.move_to_workspace(false)
    ),
    words!(
        "move-to-workspace",
        "N|NAME",
        "Move the column to workspace N, counted from 1, or the one named NAME",
        true,
        Some("move-column-to-workspace"),
        Layout::move_to_workspace_word
    ),
    view!(
        "focus-display-left",
        "Focus the display on the left",
        "focus-monitor-left",
        |l| l.focus_display(true)
    ),
    view!(
        "focus-display-right",
        "Focus the display on the right",
        "focus-monitor-right",
        |l| l.focus_display(false)
    ),
    edit!(
        "move-to-display-left",
        "Move the column to the display on the left",
        "move-column-to-monitor-left",
        |l| l.move_to_display(true)
    ),
    edit!(
        "move-to-display-right",
        "Move the column to the display on the right",
        "move-column-to-monitor-right",
        |l| l.move_to_display(false)
    ),
];

/// The one word a setting takes; none or several give a word no setting has.
fn only<'a>(args: &[&'a str]) -> &'a str {
    match args {
        [word] => word,
        _ => "",
    }
}
