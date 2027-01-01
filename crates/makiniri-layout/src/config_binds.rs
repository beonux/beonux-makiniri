// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! `binds`, as niri writes them: `Mod+Shift+H { move-column-left; }`.
//! A chord is modifiers and one key; `Mod` is Makiniri's own modifiers,
//! Option-Command, as `Mod` is niri's. The action is niri's name, given
//! to the app as Makiniri's (`move-left`), or the app's own for the few
//! the app runs itself (`toggle-overview`).

use super::config::{Config, Entry, Outcome, first_number, first_str, is_name};
use crate::kdl::Node;

pub(crate) fn bind(config: &mut Config, node: &Node) {
    let path = format!("binds.{}", node.name);
    let verdict = chord(&node.name).and_then(|keys| {
        let [action] = node.children.as_slice() else {
            return Err("takes one action, such as `{ focus-column-left; }`");
        };
        command(action).map(|command| format!("bind {keys} {command}"))
    });
    let outcome = match verdict {
        Ok(setting) => {
            config.settings.push(setting);
            Outcome::Applied
        }
        Err(why) => Outcome::Ignored(why),
    };
    config.report.push(Entry {
        line: node.line,
        path,
        outcome,
    });
}

/// The modifiers, in Makiniri's order, and the key: `Option+Command+H`.
fn chord(name: &str) -> Result<String, &'static str> {
    let mut parts: Vec<&str> = name.split('+').collect();
    let key = parts.pop().filter(|key| is_key(key)).ok_or(KEY_REASON)?;
    let mut held = [false; 4]; // Control, Option, Shift, Command
    for part in parts {
        mark_modifier(part, &mut held)?;
    }
    if !held[1] && !held[3] && !held[0] {
        return Err("needs Mod, Ctrl, Alt or Super, so typing is left alone");
    }
    let names = ["Control", "Option", "Shift", "Command"];
    let mods = names.iter().zip(held).filter(|(_, on)| *on).map(|(name, _)| *name);
    Ok(mods.chain(std::iter::once(key)).collect::<Vec<_>>().join("+"))
}

fn mark_modifier(part: &str, held: &mut [bool; 4]) -> Result<(), &'static str> {
    match part {
        "Mod" => (held[1], held[3]) = (true, true),
        "Ctrl" | "Control" => held[0] = true,
        "Alt" | "Option" => held[1] = true,
        "Shift" => held[2] = true,
        "Super" | "Win" | "Cmd" | "Command" => held[3] = true,
        _ => return Err("takes Mod, Ctrl, Alt, Shift or Super before the key"),
    }
    Ok(())
}

const KEY_REASON: &str = "the key must be a letter, digit, arrow, F1 to F12 or a named key Makiniri knows";

/// Keys the app can bind (it maps each to its key code).
fn is_key(key: &str) -> bool {
    let single = key.len() == 1 && key.chars().all(|c| c.is_ascii_alphanumeric());
    let function = key
        .strip_prefix('F')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=12).contains(&n));
    single
        || function
        || matches!(
            key,
            "Left"
                | "Right"
                | "Up"
                | "Down"
                | "Home"
                | "End"
                | "Page_Up"
                | "Page_Down"
                | "Tab"
                | "Space"
                | "Return"
                | "Comma"
                | "Period"
                | "Minus"
                | "Equal"
                | "Slash"
                | "Semicolon"
                | "Apostrophe"
                | "BracketLeft"
                | "BracketRight"
                | "Backslash"
                | "Grave"
        )
}

/// niri's action as the command the app runs.
///
/// # Errors
///
/// Why it has none.
pub fn command(action: &Node) -> Result<String, &'static str> {
    let name = action.name.as_str();
    if let Some(plain) = PLAIN.iter().find(|(niri, _)| *niri == name).map(|(_, ours)| *ours) {
        return action
            .args
            .is_empty()
            .then(|| plain.to_owned())
            .ok_or("takes no argument");
    }
    match name {
        "focus-workspace" => target("workspace", action),
        "move-column-to-workspace" => target("move-to-workspace", action),
        "set-column-width" => by_percent(action),
        _ => Err(unsupported_command(name)),
    }
}

fn unsupported_command(name: &str) -> &'static str {
    match name {
        "spawn" | "spawn-sh" => "Makiniri runs no programs from keys; use Shortcuts or a launcher",
        "close-window" => "Makiniri never closes windows; use Command-W",
        "screenshot" | "screenshot-screen" | "screenshot-window" => "use macOS's screenshot keys",
        _ => "a niri action Makiniri does not have",
    }
}

/// `set-column-width "+10%"`: wider or narrower by a share of the screen.
fn by_percent(action: &Node) -> Result<String, &'static str> {
    let text = first_str(action).unwrap_or_default();
    let percent = text.strip_suffix('%').filter(|t| t.starts_with(['+', '-']));
    match percent.and_then(|t| t.parse::<f64>().ok()) {
        Some(by) if by.abs() <= 100.0 => Ok(format!("width-by {}", by / 100.0)),
        _ => Err("takes a change such as \"+10%\""),
    }
}

/// `focus-workspace 2` or `focus-workspace "mail"`.
fn target(ours: &str, action: &Node) -> Result<String, &'static str> {
    if let Some(index) = first_number(action).filter(|n| n.fract() == 0.0 && (1.0..=99.0).contains(n)) {
        return Ok(format!("{ours} {index}"));
    }
    match first_str(action) {
        Some(name) if is_name(name) => Ok(format!("{ours} {name}")),
        _ => Err("takes a workspace number from 1 to 99, or a name"),
    }
}

/// niri's actions and Makiniri's, where they take no argument.
const PLAIN: &[(&str, &str)] = &[
    ("focus-column-left", "focus-left"),
    ("focus-column-or-monitor-left", "focus-left"),
    ("focus-column-or-monitor-right", "focus-right"),
    ("focus-window-previous", "focus-previous"),
    ("move-column-left-or-to-monitor-left", "move-left-or-to-display-left"),
    (
        "move-column-right-or-to-monitor-right",
        "move-right-or-to-display-right",
    ),
    ("focus-column-right", "focus-right"),
    ("focus-column-first", "focus-first"),
    ("focus-column-last", "focus-last"),
    ("focus-window-up", "focus-up"),
    ("focus-window-down", "focus-down"),
    ("move-column-left", "move-left"),
    ("move-column-right", "move-right"),
    ("move-column-to-first", "move-first"),
    ("move-column-to-last", "move-last"),
    ("move-window-up", "move-up"),
    ("move-window-down", "move-down"),
    ("consume-or-expel-window-left", "consume-or-expel-left"),
    ("consume-or-expel-window-right", "consume-or-expel-right"),
    ("center-column", "center-column"),
    ("center-visible-columns", "center-visible"),
    ("switch-preset-column-width", "cycle-width"),
    ("switch-preset-column-width-back", "cycle-width-back"),
    ("maximize-column", "toggle-full-width"),
    ("expand-column-to-available-width", "expand-width"),
    ("switch-preset-window-height", "cycle-height"),
    ("reset-window-height", "reset-heights"),
    ("toggle-column-tabbed-display", "toggle-tabbed"),
    ("focus-workspace-up", "workspace-up"),
    ("focus-workspace-down", "workspace-down"),
    ("focus-workspace-previous", "workspace-previous"),
    ("move-workspace-up", "move-workspace-up"),
    ("move-workspace-down", "move-workspace-down"),
    ("move-column-to-workspace-up", "move-to-workspace-up"),
    ("move-column-to-workspace-down", "move-to-workspace-down"),
    ("focus-monitor-left", "focus-display-left"),
    ("focus-monitor-right", "focus-display-right"),
    ("move-column-to-monitor-left", "move-to-display-left"),
    ("move-column-to-monitor-right", "move-to-display-right"),
    ("toggle-window-floating", "toggle-window-floating"),
    ("toggle-overview", "toggle-overview"),
    (
        "switch-focus-between-floating-and-tiling",
        "switch-focus-between-floating-and-tiling",
    ),
    ("show-hotkey-overlay", "show-hotkey-overlay"),
    ("quit", "quit"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kdl;

    #[test]
    fn a_width_changes_by_a_share_of_the_screen() {
        let said = |text: &str| command(&kdl::parse(text).unwrap()[0]);
        assert_eq!(said("set-column-width \"+10%\""), Ok("width-by 0.1".into()));
        assert_eq!(said("set-column-width \"-100%\""), Ok("width-by -1".into()));
        for wrong in ["", "\"10%\"", "\"+10\"", "\"+101%\"", "\"+x%\"", "10"] {
            assert!(said(&format!("set-column-width {wrong}")).is_err(), "{wrong}");
        }
    }
}
