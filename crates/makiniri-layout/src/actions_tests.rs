// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The registry's tests: the protocol takes exactly what it lists.

use super::*;
use crate::protocol::Session;

const SAMPLE_WORDS: &[(&str, &str)] = &[
    ("viewport", "1200 0 1200 800 12"),
    ("display", "1200 0 1200 800 12"),
    ("open", "7"),
    ("close", "1"),
    ("away", "1"),
    ("back", "1"),
    ("focus", "1"),
    ("bring", "1"),
    ("fill", "1"),
    ("width", "1 300"),
    ("height", "1 300"),
    ("move-onto", "1 2"),
    ("share", "0.5"),
    ("width-by", "0.1"),
    ("workspace", "2"),
    ("move-to-workspace", "2"),
    ("tick", "5"),
    ("seen", "1 12 12 582 776"),
    ("displays", "0 0 0 1200 800 12"),
    ("center-focused-column", "on-overflow"),
    ("always-center-single-column", "on"),
    ("row-across-screens", "on"),
    ("workspace-auto-back-and-forth", "on"),
    ("preset-widths", "0.25 0.5"),
    ("workspace-names", "mail"),
    ("default-column-display", "tabbed"),
];

/// Words each command takes in these tests, so every one runs.
fn words(name: &str) -> &'static str {
    SAMPLE_WORDS.iter().find(|(k, _)| *k == name).map_or("", |(_, v)| *v)
}

#[test]
fn the_protocol_takes_every_command_listed() {
    for action in ACTIONS {
        let mut s = Session::default();
        s.reply_to("viewport 0 0 1200 800 12");
        s.reply_to("open 1");
        s.reply_to("open 2");
        let reply = s
            .reply_to(&format!("{} {}", action.name, words(action.name)))
            .to_owned();
        assert!(!reply.starts_with("error"), "{action:?}: {reply}");
    }
}

#[test]
fn a_command_not_listed_is_unknown() {
    assert!(find("fly").is_none());
    let mut s = Session::default();
    // A line is read before the session is looked at (plan P1.4): an
    // unknown command is unknown even before a viewport, and a known one
    // is told to send one.
    assert_eq!(s.reply_to("fly"), "error unknown command `fly`\nend\n");
    for line in ["open 1", "undo"] {
        assert_eq!(s.reply_to(line), "error send viewport first\nend\n", "{line}");
    }
    s.reply_to("viewport 0 0 1200 800 12");
    assert_eq!(s.reply_to("fly"), "error unknown command `fly`\nend\n");
}

#[test]
fn undo_takes_back_exactly_the_shape_changes() {
    // The list the protocol held before the registry (protocol.rs at
    // 5995ce5), pinned so moving it here changed nothing.
    let before = [
        "move-to-workspace-up",
        "move-to-workspace-down",
        "move-to-display-left",
        "move-to-display-right",
        "move-to-workspace",
        "width",
        "height",
        "bring",
        "consume-or-expel-left",
        "consume-or-expel-right",
        "move-left",
        "move-right",
        "cycle-width",
        "toggle-full-width",
        "toggle-tabbed",
        "cycle-height",
        "reset-heights",
        "move-first",
        "move-last",
        "width-by",
        "share",
    ];
    // Added since, each a shape change.
    let since = [
        "cycle-width-back",
        "expand-width",
        "fill",
        "move-up",
        "move-down",
        "move-workspace-up",
        "move-workspace-down",
        "move-left-or-to-display-left",
        "move-onto",
        "move-right-or-to-display-right",
    ];
    let mut undoable: Vec<&str> = ACTIONS.iter().filter(|a| a.undoable).map(|a| a.name).collect();
    let mut expected = [before.as_slice(), since.as_slice()].concat();
    undoable.sort_unstable();
    expected.sort_unstable();
    assert_eq!(undoable, expected);
}

#[test]
fn the_help_and_the_parity_list_name_every_command() {
    let (help, parity) = (help(), parity());
    for action in ACTIONS {
        assert!(
            help.contains(&format!("  {} ", action.name)),
            "{action:?} missing from --help"
        );
        assert!(
            parity.contains(&format!("| `{}` |", action.name)),
            "{action:?} missing from PARITY.md"
        );
    }
    assert!(help.contains("(undoable)") && help.starts_with("usage: makiniri-strip"));
    for (niri, _) in NIRI_NOT_YET {
        assert!(parity.contains(&format!("| `{niri}` |")), "{niri} missing from Not Yet");
    }
    assert!(parity.contains("| `focus-left` | `focus-column-left` |"));
    assert!(parity.contains("| `bring` | none |"));
}

#[test]
fn names_are_unique_and_debug_shows_the_name() {
    let mut names: Vec<&str> = ACTIONS.iter().map(|a| a.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), ACTIONS.len());
    assert_eq!(format!("{:?}", find("undo")), "Some(undo)");
}

#[test]
fn a_command_whose_words_are_wrong_says_so() {
    let mut s = Session::default();
    s.reply_to("viewport 0 0 1200 800 12");
    for line in [
        "share 2",
        "share 0.5 x",
        "share 0.5 9",
        "width-by 3",
        "close",
        "workspace 0",
    ] {
        assert!(s.reply_to(line).starts_with("error "), "{line}");
    }
    assert!(s.reply_to("share 0.5").starts_with("error no column to size"));
}

#[test]
fn a_setting_takes_words_and_undo_leaves_it() {
    let made = option("a", "on|off", "Does it", |_, words| Err(words.join("+")));
    assert_eq!((made.name, made.usage, made.summary), ("a", "on|off", "Does it"));
    assert_eq!((made.undoable, made.niri), (false, None));
    let area = crate::Rect {
        x: 0.0,
        y: 0.0,
        w: 1000.0,
        h: 800.0,
    };
    let mut layout = Layout::new(crate::Strip::new(area, 8.0));
    let said = made.run.map(|run| run.call(&mut layout, &["on", "off"]));
    assert_eq!(said, Some(Err("on+off".to_owned())));
}

#[test]
fn a_key_runs_a_command_on_a_layout() {
    let area = crate::Rect {
        x: 0.0,
        y: 0.0,
        w: 1200.0,
        h: 800.0,
    };
    let mut layout = Layout::new(crate::Strip::new(area, 13.0));
    command(&mut layout, &["open", "1"]).unwrap();
    command(&mut layout, &["open", "2"]).unwrap();
    command(&mut layout, &["focus-left"]).unwrap();
    assert_eq!(layout.focused(), Some(crate::WindowId(1)));
    for wrong in [&[][..], &["fly"], &["undo"], &["close", "x"]] {
        assert!(command(&mut layout, wrong).is_err(), "{wrong:?}");
    }
}
