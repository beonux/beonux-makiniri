// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{
    Desk, HANDLES,
    desk::tests::{desk, told},
    ring::ACCENT,
};
use makiniri_ipc::Action;

/// The top edge of the window in use, in its middle.
fn edge(desk: &Desk) -> (u32, i32, i32) {
    let id = desk.focused().unwrap();
    let (_, [x, y, w, _]) = desk.drawn_on(0).into_iter().find(|(each, _)| *each == id).unwrap();
    (id, x + w / 2, y)
}

#[test]
fn super_shows_the_pill_of_the_window_in_use() {
    let mut desk = desk(1);
    assert_eq!(desk.pill(), None);
    let (id, x, y) = edge(&desk);
    desk.hold_pill(true);
    let pill = desk.pill().unwrap();
    assert_eq!((pill.window, pill.x + pill.width / 2, pill.y), (id.into(), x, 0));
    assert_eq!(pill.height, 54);
    assert!(pill.y + pill.height <= y + 3, "the title is still to be read");
    assert!(desk.on_pill(x + 300, y));
    assert!(!desk.on_pill(x + 306, y));
    assert!(!desk.on_pill(x, pill.y + 54 + 8));
    desk.set_overview(true);
    assert_eq!(desk.pill(), None);
    desk.set_overview(false);
    desk.hold_pill(false);
    assert_eq!(desk.pill(), None);
    assert!(!desk.on_pill(x, y));
}

#[test]
fn a_window_makes_room_for_its_open_pill() {
    let mut desk = desk(1);
    desk.set_share(Some(0.5));
    desk.open(told("beside"), 0).unwrap();
    desk.open(told("used"), 0).unwrap();
    let top = |desk: &Desk, id| desk.drawn_on(0).into_iter().find(|(each, _)| *each == id).unwrap().1[1];
    let (id, x, y) = edge(&desk);
    let handles = desk.handles();
    let other = desk.drawn_on(0).into_iter().find(|(each, _)| *each != id).unwrap();
    desk.keep_pill(Some(id));
    let pill = desk.pill().unwrap();
    assert_eq!(top(&desk, id), pill.y + pill.height + 5, "right below the pill");
    assert_eq!(pill.y, y - 8, "which stays where the handle was");
    assert!(desk.drawn_on(0).contains(&other), "no other window moves");
    assert_eq!(desk.place_of(id).unwrap().1[1], y, "and it still belongs there");
    assert!(desk.handles().iter().all(|(number, _)| *number != HANDLES | id));
    assert_eq!(desk.handle_at(x, top(&desk, id) + 7, false), None);
    desk.keep_pill(None);
    assert_eq!(top(&desk, id), y, "it goes back");
    assert_eq!(desk.handles(), handles);
}

#[test]
fn a_window_stays_while_super_is_held_or_a_hand_has_it() {
    let mut desk = desk(1);
    let (id, _, y) = edge(&desk);
    desk.hold_pill(true);
    assert!(desk.pill().is_some());
    assert_eq!(edge(&desk).2, y, "the next key may be a shortcut");
    desk.hold_pill(false);
    desk.near_pill(Some(id));
    assert_eq!(edge(&desk).2, y + 51);
    desk.set_full(id, true);
    assert_eq!(
        edge(&desk).2,
        desk.screens()[0].area[1],
        "one that fills the screen has no room to give"
    );
}

#[test]
fn no_pill_covers_a_title_whatever_opens_it() {
    let mut desk = desk(1);
    let id = edge(&desk).0;
    let free = |desk: &Desk| {
        let pill = desk.pill().unwrap();
        pill.y + pill.height <= edge(desk).2 + 3
    };
    for with_others in [false, true] {
        if with_others {
            desk.open_from(told("child"), id, 0).unwrap();
            desk.focus(id);
            desk.hold_pill(true);
            assert_eq!(desk.pill().unwrap().height, 103);
        }
        desk.hold_pill(true);
        assert!(free(&desk), "Super, others: {with_others}");
        desk.keep_pill(Some(id));
        assert!(free(&desk), "a press beside Super, others: {with_others}");
        desk.hold_pill(false);
        assert!(free(&desk), "a press, others: {with_others}");
        desk.keep_pill(None);
        desk.near_pill(Some(id));
        assert!(free(&desk), "a pointer, others: {with_others}");
        desk.near_pill(None);
    }
    // Without a bar there is no place above the window.
    let mut bare = desk.screens().to_vec();
    bare[0].free = bare[0].area;
    desk.set_screens(bare).unwrap();
    desk.hold_pill(true);
    assert!(free(&desk), "no bar");
}

#[test]
fn only_the_middle_of_the_top_edge_calls_it() {
    let mut desk = desk(1);
    let (id, x, y) = edge(&desk);
    for (dx, dy, found) in [
        (0, 0, true),
        (0, -8, true),
        (0, -9, false),
        (0, 3, false),
        (400, 0, false),
        (-400, 0, false),
    ] {
        assert_eq!(desk.edge_at(x + dx, y + dy, false), found.then_some(id), "{dx} {dy}");
    }
    for (dy, found) in [(-9, false), (-8, true), (35, true), (36, false)] {
        assert_eq!(desk.edge_at(x, y + dy, true), found.then_some(id), "a finger at {dy}");
    }
    desk.near_pill(Some(id));
    assert_eq!(desk.pill().unwrap().window, u64::from(id));
    desk.set_overview(true);
    assert_eq!(desk.edge_at(x, y, false), None);
    desk.set_overview(false);
    desk.near_pill(None);
    assert_eq!(desk.pill(), None);
}

#[test]
fn a_window_that_waits_shows_it_by_itself() {
    let mut desk = desk(1);
    let (id, ..) = edge(&desk);
    for (status, seen) in [("streaming", false), ("awaiting_approval", true), ("error", true)] {
        desk.say(id, status, Some("agent")).unwrap();
        assert_eq!(desk.pill().is_some(), seen, "{status}");
    }
    // What was chosen is done, and the pill goes.
    desk.near_pill(Some(id));
    let action = Action::WindowAction {
        id: id.into(),
        name: "acknowledge".into(),
    };
    desk.act(&action).unwrap();
    assert_eq!(desk.pill(), None);
}

#[test]
fn a_window_with_others_has_a_second_row() {
    let mut desk = desk(1);
    let (id, ..) = edge(&desk);
    desk.open_from(told("child"), id, 0).unwrap();
    desk.hold_pill(true);
    assert_eq!(desk.pill().unwrap().height, 103);
}

#[test]
fn each_window_shows_its_handle() {
    let mut desk = desk(2);
    let shown = desk.drawn_on(0);
    let handles = desk.handles();
    assert_eq!(handles.len(), 2);
    for ((id, [x, y, w, _]), (number, lines)) in shown.iter().zip(&handles) {
        assert_eq!(*number, HANDLES | id);
        assert_eq!(lines[0].area, [x + (w - 55) / 2, y + 5, 55, 5]);
    }
    let id = desk.focused().unwrap();
    desk.set_full(id, true);
    assert_eq!(desk.handles().iter().filter(|(n, _)| *n == HANDLES | id).count(), 0);
    desk.set_overview(true);
    assert_eq!(desk.handles(), []);
}

#[test]
fn the_handle_under_the_pointer_has_the_accent() {
    let mut desk = desk(2);
    let id = desk.focused().unwrap();
    let bright = |desk: &Desk| {
        let handles = desk.handles().into_iter().filter(|(_, l)| l[0].colour[..3] == ACCENT);
        handles.map(|(number, _)| number).collect::<Vec<_>>()
    };
    assert_eq!(bright(&desk), []);
    assert!(desk.point_at_handle(Some(id)) && !desk.point_at_handle(Some(id)));
    assert_eq!(bright(&desk), [HANDLES | id]);
    assert!(desk.point_at_handle(None));
    assert_eq!(bright(&desk), []);
}

#[test]
fn a_press_finds_the_handle_and_not_what_is_beside_it() {
    let desk = desk(1);
    let (id, x, y) = edge(&desk);
    for (dx, dy, finger, found) in [
        (0, 7, false, true),
        (72, 12, false, true),
        (73, 7, false, false),
        (0, 13, false, false),
        (0, -8, false, true),
        (0, -9, false, false),
        (-72, 22, true, true),
        (0, 23, true, false),
        (0, -9, true, true),
    ] {
        assert_eq!(desk.handle_at(x + dx, y + dy, finger), found.then_some(id), "{dx} {dy}");
    }
}

#[test]
fn a_window_in_front_covers_the_handle_below() {
    let mut desk = desk(1);
    let (_, x, y) = edge(&desk);
    let front = desk
        .open_floating(crate::desk::tests::told("ask"), None, (300, 200), 0)
        .unwrap();
    desk.put(front, [x - 150, y - 50, 300, 200]);
    let [left, top, wide, _] = desk.place_of(front).unwrap().1;
    let (x, y) = (left + wide / 2, top + 50);
    assert_eq!(desk.handle_at(x, y + 7, false), None);
    assert_eq!(desk.handle_at(x, y - 43, false), Some(front));
}

#[test]
fn a_pressed_handle_keeps_the_pill_until_something_is_chosen() {
    let mut desk = desk(1);
    let (id, ..) = edge(&desk);
    desk.keep_pill(Some(id));
    desk.near_pill(None);
    assert_eq!(desk.pill().unwrap().window, u64::from(id));
    desk.keep_pill(None);
    assert_eq!(desk.pill(), None);
    desk.keep_pill(Some(id));
    let action = Action::WindowAction {
        id: id.into(),
        name: "width".into(),
    };
    desk.act(&action).unwrap();
    assert_eq!(desk.pill(), None);
    desk.keep_pill(Some(id));
    desk.close(id);
    assert_eq!(desk.pill(), None);
}

#[test]
fn the_first_pill_stays_with_its_window() {
    let mut desk = desk(1);
    let (id, ..) = edge(&desk);
    desk.show_first_pill(id);
    assert_eq!(desk.pill().unwrap().window, u64::from(id));
    let next = desk.open(told("next"), 0).unwrap();
    assert_eq!(desk.focused(), Some(next));
    assert_eq!(desk.pill(), None, "it does not lie over the next one");
    desk.focus(id);
    assert!(desk.pill().is_some());
    assert!(desk.keep_pill(None), "a press anywhere ends it");
    assert_eq!(desk.pill(), None);
    assert!(!desk.keep_pill(None));
    desk.show_first_pill(id);
    let action = Action::WindowAction {
        id: id.into(),
        name: "width".into(),
    };
    desk.act(&action).unwrap();
    assert_eq!(desk.pill(), None, "and so does a choice");
    desk.show_first_pill(id);
    assert!(desk.end_first_pill(), "and a letter");
    assert_eq!(desk.pill(), None);
    desk.keep_pill(Some(id));
    assert!(!desk.end_first_pill());
    assert!(desk.pill().is_some(), "one that a person asked for stays");
}

#[test]
fn a_window_that_is_not_seen_has_none() {
    let mut desk = desk(1);
    let (id, ..) = edge(&desk);
    desk.near_pill(Some(id));
    desk.put_away(id);
    assert_eq!(desk.pill(), None);
}
