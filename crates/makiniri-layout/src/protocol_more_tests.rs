// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! More line protocol tests: niri options, workspaces, and macOS tiling moves.

use super::*;
use crate::Centre;

fn session() -> Session {
    let mut s = Session::default();
    s.reply_to("viewport 0 0 1200 800 12");
    s
}

#[test]
fn niri_centring_options_hold_across_viewport_undo_and_new_workspaces() {
    let mut s = session();
    assert!(s.reply_to("open 1").contains("frame 1 12 12 582 776"));
    assert!(
        s.reply_to("always-center-single-column on")
            .contains("frame 1 309 12 582 776")
    );
    for bad in [
        "center-focused-column sometimes",
        "always-center-single-column",
        "center-focused-column always never",
    ] {
        assert!(s.reply_to(bad).starts_with("error "), "{bad}");
    }
    s.reply_to("center-focused-column always");
    s.reply_to("open 2");
    s.reply_to("move-to-workspace-down"); // a new workspace follows the options
    assert!(
        s.reply_to("open 3").contains("frame 3 309 12 582 776"),
        "3 beside 2 on the new workspace, centred"
    );
    s.reply_to("undo");
    s.reply_to("viewport 0 0 1200 800 12");
    let centre = s.layout().unwrap().centre();
    assert_eq!(
        centre,
        Centre {
            focused: crate::Focused::Always,
            single: true
        }
    );
    s.reply_to("center-focused-column never");
    s.reply_to("always-center-single-column off");
    assert_eq!(s.layout().unwrap().centre(), Centre::default());
}

#[test]
fn niris_preset_widths_are_stepped_through_and_kept() {
    let mut s = session();
    assert!(
        s.reply_to("open 1").contains("frame 1 12 12 582 776"),
        "half by default"
    );
    assert!(
        s.reply_to("preset-widths 0.75 0.25 0.25").contains(" 582 776"),
        "no column changes"
    );
    assert!(s.reply_to("cycle-width").contains(" 879 776"), "half to three quarters");
    assert!(s.reply_to("cycle-width").contains(" 285 776"), "round to a quarter");
    assert!(s.reply_to("cycle-width-back").contains(" 879 776"), "and back round");
    s.reply_to("undo");
    s.reply_to("viewport 0 0 1200 800 12");
    assert_eq!(
        s.layout().unwrap().presets().shares(),
        [0.25, 0.75],
        "sorted, once each, kept"
    );
    s.reply_to("preset-widths");
    assert_eq!(
        s.layout().unwrap().presets(),
        crate::Presets::default(),
        "none: niri's own"
    );
    for bad in [
        "preset-widths 0.01",
        "preset-widths 2",
        "preset-widths half",
        &"preset-widths 0.5 ".repeat(13),
    ] {
        assert!(s.reply_to(bad).starts_with("error "), "{bad}");
    }
    assert_eq!(crate::Presets::new(&[]), None);
    assert_eq!(crate::Presets::default().shares().len(), 5);
}

#[test]
fn named_workspaces_stay_and_are_reached_by_name_from_any_display() {
    let mut s = Session::default();
    s.reply_to("displays 0 0 0 1200 800 12 1 1200 0 1200 800 12");
    s.reply_to("open 1");
    let reply = s.reply_to("workspace-names mail code");
    assert!(
        reply.contains("workspace 2 3\n"),
        "1's workspace below the two named: {reply}"
    );
    assert_eq!(s.layout().unwrap().names(), ["mail", "code"]);
    assert!(
        s.reply_to("workspace mail").contains("workspace 0 3 mail\n"),
        "shown by name, kept while empty"
    );
    assert!(
        s.reply_to("workspace 3").contains("workspace 2 3\n"),
        "a number still counts from the top"
    );
    s.reply_to("open 2 1");
    s.reply_to("focus 2"); // on the second display
    let moved = s.reply_to("move-to-workspace code");
    assert!(
        moved.contains("workspace 1 3 code\n") && moved.contains("focus 2"),
        "{moved}"
    );
    s.reply_to("workspace-down");
    s.reply_to("undo");
    s.reply_to("viewport 0 0 1200 800 12");
    assert_eq!(
        s.layout().unwrap().names(),
        ["mail", "code"],
        "kept across undo and a new viewport"
    );
    assert!(s.reply_to("workspace-names mail").contains("workspace "), "fewer names");
    assert_eq!(s.layout().unwrap().names(), ["mail"]);
    s.reply_to("move-to-workspace mail"); // nothing focused here: nothing moves
    for bad in [
        "workspace-names 2",
        "workspace-names a a",
        "workspace nowhere",
        "workspace a b",
        "move-to-workspace nowhere",
    ] {
        assert!(
            s.reply_to(bad).starts_with("error needs a number from") || bad.starts_with("workspace-names"),
            "{bad}"
        );
        assert!(s.reply_to(bad).starts_with("error "), "{bad}");
    }
    let ten: Vec<String> = (0..10).map(|i| format!("w{i}")).collect();
    assert!(
        s.reply_to(&format!("workspace-names {}", ten.join(" ")))
            .starts_with("error ")
    );
    s.reply_to("workspace-names");
    assert_eq!(s.layout().unwrap().names(), [] as [String; 0]);
}

#[test]
fn focus_previous_goes_back_and_forth_wherever_the_window_is() {
    let mut s = Session::default();
    s.reply_to("displays 0 0 0 1200 800 12 1 1200 0 1200 800 12");
    s.reply_to("focus-previous"); // nothing yet, and nothing focused
    for line in ["open 1", "open 2", "open 3 1", "focus 3", "focus-previous"] {
        s.reply_to(line);
    }
    assert_eq!(
        s.layout().unwrap().focused(),
        Some(WindowId(2)),
        "a click elsewhere, then back"
    );
    assert!(
        s.reply_to("focus-previous").contains("focus 3\n"),
        "and back again, on the other display"
    );
    s.reply_to("move-to-workspace 2"); // 3 goes, and is followed
    s.reply_to("focus 1");
    assert!(s.reply_to("focus-previous").contains("focus 3\n"), "to its workspace");
    s.reply_to("focus 1");
    s.reply_to("close 3");
    s.reply_to("focus-previous"); // closed: nothing
    assert_eq!(s.layout().unwrap().focused(), Some(WindowId(1)));
    s.reply_to("open 4");
    s.reply_to("move-left"); // keeps the focus on 4: still 1 to go back to
    assert!(s.reply_to("focus-previous").contains("focus 1\n"));
    s.reply_to("bring 2"); // an undoable action that moves the focus counts too
    assert!(s.reply_to("focus-previous").contains("focus 1\n"));
}

#[test]
fn a_new_windows_column_starts_tabbed_when_asked_and_kept() {
    let mut s = session();
    assert!(s.reply_to("default-column-display tabbed").ends_with("end\n"));
    s.reply_to("undo");
    s.reply_to("viewport 0 0 1200 800 12"); // kept by undo and a new viewport
    s.reply_to("open 1");
    s.reply_to("open 2");
    let both = s.reply_to("consume-or-expel-left");
    assert!(both.contains("hidden 1 0\ntabs 2 2 1\n"), "a tab of 2 at once: {both}");
    s.reply_to("default-column-display normal");
    s.reply_to("open 3");
    s.reply_to("open 4");
    assert!(
        !s.reply_to("consume-or-expel-left").contains("tabs 4"),
        "normal again: 3 and 4 in rows"
    );
    assert!(
        s.reply_to("default-column-display stacked")
            .starts_with("error default-column-display takes")
    );
}

#[test]
fn niris_preset_heights_are_stepped_through_and_kept() {
    let mut s = session();
    s.reply_to("open 1");
    s.reply_to("open 2");
    s.reply_to("consume-or-expel-left"); // 2 under 1, each half of 776 less the gap: 382
    assert!(s.reply_to("preset-heights 0.25 1").contains(" 382\n"), "no row changes");
    let room = 776.0 - 12.0;
    let rows = |reply: &str| {
        reply
            .lines()
            .filter(|l| l.starts_with("frame"))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    let whole = rows(s.reply_to("cycle-height")); // after a half, the next: all of it
    assert!(
        whole.iter().any(|l| l.ends_with(&format!(" {}", room - 1.0))),
        "{whole:?}"
    );
    let quarter = rows(s.reply_to("cycle-height")); // then round to the first
    assert!(
        quarter
            .iter()
            .any(|l| l.ends_with(&format!(" {}", (room * 0.25_f64).round()))),
        "{quarter:?}"
    );
    s.reply_to("undo");
    s.reply_to("viewport 0 0 1200 800 12");
    assert_eq!(
        s.layout().unwrap().heights().shares(),
        [0.25, 1.0],
        "kept by undo and a viewport"
    );
    s.reply_to("preset-heights");
    assert_eq!(
        s.layout().unwrap().heights(),
        crate::Presets::heights(),
        "none: niri's own"
    );
    assert!(s.reply_to("preset-heights 0").starts_with("error preset-heights takes"));
}

#[test]
fn moving_past_the_end_goes_to_the_display_beside() {
    let mut s = Session::default();
    s.reply_to("displays 0 0 0 1200 800 12 1 1200 0 1200 800 12");
    s.reply_to("open 1");
    s.reply_to("open 2");
    s.reply_to("focus 1");
    assert!(
        s.reply_to("move-right-or-to-display-right").contains("column 1 2\n"),
        "moved within"
    );
    let moved = s.reply_to("move-right-or-to-display-right");
    assert!(
        moved.contains("column 0 1\n") && moved.contains("frame 1 1212"),
        "{moved}"
    );
    s.reply_to("move-left-or-to-display-left");
    assert_eq!(s.layout().unwrap().focused(), Some(WindowId(1)));
    assert!(
        s.reply_to("move-left-or-to-display-left").contains("column 0 2\n"),
        "back, then left within"
    );
    s.reply_to("undo");
    assert!(s.reply_to("move-left-or-to-display-left").contains("column 0 2\n"));
}

#[test]
fn a_column_comes_in_at_the_edge_it_crossed() {
    let mut s = Session::default();
    s.reply_to("displays 0 0 0 1200 800 12 1 1200 0 1200 800 12");
    for open in ["open 1 0", "open 2 0", "open 3 1", "open 4 1"] {
        s.reply_to(open);
    }
    s.reply_to("focus 4");
    s.reply_to("focus 2");
    let moved = s.reply_to("move-right-or-to-display-right");
    let at = |id| moved.find(&format!("frame {id} 1212 ")).is_some();
    assert!(at(2), "at the edge it came over: {moved}");
    s.reply_to("move-left-or-to-display-left");
    assert_eq!(s.layout().unwrap().display_in_use(), 0, "one step back");
    // The focus goes the same way: over the edge, to the nearest window.
    s.reply_to("focus 4");
    s.reply_to("focus 2");
    let focus = |s: &Session| s.layout().unwrap().focused().unwrap().0;
    s.reply_to("focus-right");
    assert_eq!(focus(&s), 3, "the first there, not the one used before");
    s.reply_to("focus-left");
    assert_eq!(focus(&s), 2);
}

#[test]
fn asking_for_the_workspace_shown_goes_back_when_niri_would() {
    let mut s = Session::default();
    s.reply_to("viewport 0 0 1200 800 12");
    s.reply_to("open 1");
    s.reply_to("open 2");
    s.reply_to("move-to-workspace 2"); // 1 on the first, 2 on the second, shown
    assert!(s.reply_to("workspace 2").contains("workspace 1 2\n"), "off: it stays");
    s.reply_to("workspace-auto-back-and-forth on");
    assert!(s.reply_to("workspace 1").contains("workspace 0 2\n"));
    assert!(
        s.reply_to("workspace 1").contains("workspace 1 2\n"),
        "again: back to the second"
    );
    s.reply_to("workspace-names mail"); // an empty named one on top: mail, 1's, 2's
    assert!(s.reply_to("workspace mail").contains("workspace 0 3 mail\n"));
    assert!(s.reply_to("workspace mail").contains("workspace 2 3\n"), "by name too");
    s.reply_to("undo");
    s.reply_to("viewport 0 0 1200 800 12");
    assert!(
        s.layout().unwrap().options().back_and_forth,
        "kept by undo and a new viewport"
    );
    s.reply_to("workspace-auto-back-and-forth off");
    assert!(!s.layout().unwrap().options().back_and_forth);
    assert!(
        s.reply_to("workspace-auto-back-and-forth maybe")
            .starts_with("error workspace-auto-back-and-forth takes")
    );
}

#[test]
fn naming_workspaces_keeps_the_way_back() {
    // The previous workspace moves down with the rest.
    let mut s = Session::default();
    s.reply_to("viewport 0 0 1200 800 12");
    s.reply_to("open 1");
    s.reply_to("move-to-workspace 2");
    s.reply_to("open 2");
    s.reply_to("workspace 1");
    s.reply_to("workspace 2");
    s.reply_to("workspace-names mail");
    assert!(
        s.reply_to("workspace-previous").contains("workspace 1 2\n"),
        "back to 1's, now second"
    );
}

#[test]
fn the_workspace_line_counts_the_empty_one_only_while_it_shows() {
    let mut s = session();
    let place = |s: &mut Session, line: &str| {
        s.reply_to(line)
            .lines()
            .find(|l| l.starts_with("workspace "))
            .map(str::to_owned)
    };
    assert_eq!(place(&mut s, "open 1").as_deref(), Some("workspace 0 1"));
    assert_eq!(
        place(&mut s, "workspace-down").as_deref(),
        Some("workspace 1 2"),
        "the empty one, shown"
    );
    assert_eq!(
        place(&mut s, "open 2").as_deref(),
        Some("workspace 1 2"),
        "a new empty one, not shown"
    );
    assert_eq!(place(&mut s, "workspace-up").as_deref(), Some("workspace 0 2"));
}

/// The x of `id`'s frame line in a reply.
fn x_of(reply: &str, id: u32) -> f64 {
    let prefix = format!("frame {id} ");
    let line = reply.lines().find(|l| l.starts_with(&prefix)).expect("a frame line");
    line.split(' ').nth(2).and_then(|x| x.parse().ok()).expect("a number")
}

#[test]
fn a_window_put_on_another_columns_place_moves_its_column_there() {
    // macOS's own tiling (Control-Globe-Shift-arrow) or a drag puts a
    // window where another column is: the columns trade places, as the
    // person meant, instead of the window being put back.
    let mut s = session();
    s.reply_to("open 1");
    let both = s.reply_to("open 2").to_owned();
    let (left, right) = (x_of(&both, 1), x_of(&both, 2));
    assert!(left < right);
    // A window moved where no other column is, is still put back once.
    assert!(s.reply_to("seen 1 12 300 582 776").contains("snap 1"));
    let moved = s.reply_to(&format!("seen 1 {right} 12 582 776")).to_owned();
    assert!(
        (x_of(&moved, 2) - left).abs() < 1.0 && (x_of(&moved, 1) - right).abs() < 1.0,
        "{moved}"
    );
    // The other window, read back where it was put now, is fine.
    let settled = s.reply_to(&format!("seen 2 {left} 12 582 776")).to_owned();
    assert!(
        !settled.contains("snap") && (x_of(&settled, 2) - left).abs() < 1.0,
        "{settled}"
    );
    // Unknown windows change nothing; a missing one is an error.
    for line in ["move-onto 99 1", "move-onto 1 99"] {
        let same = s.reply_to(line).to_owned();
        assert!(
            (x_of(&same, 2) - left).abs() < 1.0 && (x_of(&same, 1) - right).abs() < 1.0,
            "{line}: {same}"
        );
    }
    assert!(s.reply_to("move-onto 1").starts_with("error"));
    s.reply_to("move-onto 2 1"); // back as it was swapped, for the undo below
    s.reply_to("move-onto 1 2");
    // One undo puts the columns back.
    let undone = s.reply_to("undo").to_owned();
    assert!(
        (x_of(&undone, 1) - left).abs() < 1.0 && (x_of(&undone, 2) - right).abs() < 1.0,
        "{undone}"
    );
}

#[test]
fn a_window_made_to_fill_the_screen_keeps_it() {
    // macOS's Fill puts a window over the whole screen: its column goes to
    // the edges, never taken for a move onto the column under its centre.
    let mut s = session();
    s.reply_to("open 1");
    s.reply_to("open 2");
    let filled = s.reply_to("seen 1 0 0 1200 800").to_owned();
    assert!(filled.contains("frame 1 0 0 1200 800"), "{filled}");
    assert!(!filled.contains("snap") && !filled.contains("frame 2 0 "), "{filled}");
    // Opened filling the screen: the same.
    s.reply_to("open 3");
    assert!(s.reply_to("fill 3").contains("frame 3 0 0 1200 800"));
    assert!(s.reply_to("fill").starts_with("error"));
    let same = s.reply_to("focus 3").to_owned();
    let unknown = s.reply_to("fill 99").to_owned();
    let frames = |r: &str| {
        r.lines()
            .filter(|l| l.starts_with("frame "))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(frames(&unknown), frames(&same), "an unknown window changes nothing");
}

#[test]
fn a_swap_by_macos_keeps_the_columns_sizes() {
    // macOS's Arrange Left and Right puts both windows at its own halves
    // (692 wide here, not the strip's 582): after the swap both go back
    // to their columns' sizes, however often macOS's animation moves
    // them, for a second; after that a width is the person's again.
    let mut s = session();
    s.reply_to("tick 1000000000");
    s.reply_to("open 1");
    let both = s.reply_to("open 2").to_owned();
    let (left, right) = (x_of(&both, 1), x_of(&both, 2));
    let swapped = s.reply_to(&format!("seen 1 {right} 12 594 776")).to_owned();
    assert!(
        swapped.contains("snap 1") && swapped.contains("snap 2"),
        "both put to their columns: {swapped}"
    );
    for line in [
        format!("seen 2 {left} 12 594 776"),
        format!("seen 1 {right} 12 594 776"),
    ] {
        let again = s.reply_to(&line).to_owned();
        assert!(!again.contains(" 594 ") && again.contains("snap"), "{line}: {again}");
    }
    s.reply_to("tick 2500000000");
    let later = s.reply_to(&format!("seen 2 {left} 12 594 776")).to_owned();
    let line = later.lines().find(|l| l.starts_with("frame 2 ")).unwrap_or_default();
    assert!(line.ends_with(" 594 776"), "the person's width: {later}");
}
