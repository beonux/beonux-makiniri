// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pure parsing helpers for [`super::Setup`].

use super::{After, Does, Keyboard};
use makiniri_ipc::{Shape, TURNS};
use makiniri_layout::{
    actions, config,
    kdl::{Node, Value},
};

/// The words of `hotkey-overlay-title`.
pub(super) fn titled((name, value): &(String, Value)) -> Option<String> {
    match value {
        Value::Str(title) if name == "hotkey-overlay-title" => Some(title.clone()),
        _ => None,
    }
}

/// How a screen is turned, from niri's word: `90`, `flipped-90`.
pub(super) fn turn_of(word: &str) -> Option<u8> {
    let at = TURNS
        .iter()
        .position(|t| t.to_ascii_lowercase() == word.replace('-', ""))?;
    u8::try_from(at).ok()
}

/// Where a screen's corner is: `position x=1920 y=0`.
#[allow(clippy::cast_possible_truncation)] // the range is checked
pub(super) fn place_of(node: &Node) -> Option<(i32, i32)> {
    let at = |name: &str| {
        node.props.iter().find_map(|(member, value)| match value {
            Value::Num(n) if member == name && n.abs() <= 65_536.0 => Some(n.round() as i32),
            _ => None,
        })
    };
    Some((at("x")?, at("y")?))
}

pub(super) fn has_bool_prop(node: &Node, name: &str, what: bool) -> bool {
    node.props.iter().any(|p| p == &(name.into(), Value::Bool(what)))
}

pub(super) fn bind_after(node: &Node, does: &Does) -> After {
    if has_bool_prop(node, "types-into", true) {
        return After::Typing;
    }
    let once = matches!(
        does,
        Does::Close | Does::Full | Does::Float | Does::Overview | Does::App | Does::Aside | Does::Quit
    );
    if once || has_bool_prop(node, "repeat", false) {
        After::Nothing
    } else {
        After::Again
    }
}

pub(super) fn screen_shape(child: &Node) -> Option<Shape> {
    match (child.name.as_str(), child.args.first()) {
        ("mode", Some(Value::Str(size))) => size_of(size).map(|s| Shape::Mode(Some(s))),
        ("scale", Some(Value::Num(n))) if (0.5..=10.0).contains(n) => Some(Shape::Scale(Some(*n))),
        ("transform", Some(Value::Str(turn))) => turn_of(turn).map(Shape::Turn),
        ("off", None) => Some(Shape::On(false)),
        ("position", None) => place_of(child).map(|at| Shape::Place(Some(at))),
        _ => None,
    }
}

#[allow(clippy::cast_possible_truncation)] // the range is checked first
pub(super) fn key_number(node: &Node, low: f64) -> Option<i32> {
    match node.args.as_slice() {
        [Value::Num(n)] if (low..=10_000.0).contains(n) => Some(*n as i32),
        _ => None,
    }
}

pub(super) fn read_xkb(keyboard: &mut Keyboard, node: &Node) {
    for child in &node.children {
        let value = text_of(child);
        match child.name.as_str() {
            "layout" => keyboard.layout = value.unwrap_or_default(),
            "variant" => keyboard.variant = value.unwrap_or_default(),
            "options" => keyboard.options = value,
            _ => {}
        }
    }
}

pub(super) fn does(node: &Node) -> Result<Does, &'static str> {
    const PLAIN_DOES: &[(&str, Does)] = &[
        ("close-window", Does::Close),
        ("minimize-window", Does::Away),
        ("fullscreen-window", Does::Full),
        ("toggle-window-floating", Does::Float),
        ("toggle-overview", Does::Overview),
        ("show-app-windows", Does::App),
        ("show-desktop", Does::Aside),
        ("quit", Does::Quit),
    ];
    let [action] = node.children.as_slice() else {
        return Err("takes one action");
    };
    if let Some((_, found)) = PLAIN_DOES.iter().find(|(name, _)| *name == action.name) {
        return Ok(found.clone());
    }
    match action.name.as_str() {
        "spawn" if text_of(action).is_some() => Ok(Does::Start(words(action))),
        "spawn-sh" if text_of(action).is_some() => Ok(Does::Start(in_shell(action))),
        "spawn" | "spawn-sh" => Err("names no program"),
        _ => {
            let words: Vec<String> = config::command(action)?.split(' ').map(str::to_owned).collect();
            actions::is_command(&words[0])
                .then_some(Does::Command(words))
                .ok_or("not on Linux yet")
        }
    }
}

/// `1920x1080@60`: the size, and the rate when it is given.
pub(super) fn size_of(text: &str) -> Option<(i32, i32, Option<f64>)> {
    let (size, rate) = text.split_once('@').map_or((text, None), |(s, r)| (s, Some(r)));
    let (width, height) = size.split_once('x')?;
    let rate = rate.map(str::parse).transpose().ok()?;
    Some((width.parse().ok()?, height.parse().ok()?, rate))
}

pub(super) fn text_of(node: &Node) -> Option<String> {
    match node.args.first() {
        Some(Value::Str(text)) => Some(text.clone()),
        _ => None,
    }
}

/// The colour that a section has under this name.
pub(super) fn colour(node: &Node, name: &str) -> Option<[u8; 3]> {
    let named = node.children.iter().find(|c| c.name == name);
    named.and_then(|c| colour_of(&text_of(c)?))
}

/// `#0d0d18` as red, green and blue.
fn colour_of(text: &str) -> Option<[u8; 3]> {
    let digits = text.strip_prefix('#').filter(|d| d.len() == 6 && !d.starts_with('+'))?;
    let all = u32::from_str_radix(digits, 16).ok()?;
    let [_, r, g, b] = all.to_be_bytes();
    Some([r, g, b])
}

pub(super) fn words(node: &Node) -> Vec<String> {
    let texts = node.args.iter().filter_map(|a| match a {
        Value::Str(text) => Some(text.clone()),
        _ => None,
    });
    texts.collect()
}

pub(super) fn in_shell(node: &Node) -> Vec<String> {
    let line = text_of(node).unwrap_or_default();
    vec!["sh".into(), "-c".into(), line]
}
