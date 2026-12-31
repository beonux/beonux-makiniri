// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{
    Desk,
    desk::tests::{desk, told},
    shelf::Way,
};

/// The places in the overview, the row from left to right.
fn seen(desk: &Desk, at: usize) -> Vec<(u32, [i32; 4])> {
    let mut all = desk.drawn_on(at);
    all.sort_by_key(|(_, area)| area[0]);
    all
}

/// No window covers another, and each is on the screen.
fn assert_all_are_seen(desk: &Desk, at: usize) {
    let [left, top, wide, high] = desk.screens()[at].area;
    for (id, [x, y, w, h]) in seen(desk, at) {
        assert!(x >= left && x + w <= left + wide, "{id} is on the screen");
        assert!(y >= top && y + h <= top + high, "{id} is on the screen");
    }
    assert_none_covers_another(desk, at);
}

fn assert_none_covers_another(desk: &Desk, at: usize) {
    let all = seen(desk, at);
    for (n, (id, [x, y, w, h])) in all.iter().enumerate() {
        assert!(*w > 0 && *h > 0, "{id}");
        let apart = |(_, o): &(u32, [i32; 4])| [o[0] >= x + w, o[1] >= y + h, o[1] + o[3] <= *y].contains(&true);
        assert!(all[n + 1..].iter().all(apart), "{id} covers none: {all:?}");
    }
}

/// A window in a column, and a player that floats over it.
fn covered() -> Desk {
    let mut desk = desk(1);
    desk.open_floating(told("player"), None, (900, 700), 0).unwrap();
    desk
}

#[test]
fn a_window_under_another_is_seen_in_the_overview() {
    let mut desk = covered();
    let before = desk.shown();
    desk.set_overview(true);
    assert_all_are_seen(&desk, 0);
    let ids: Vec<_> = seen(&desk, 0).iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, [1, 2], "the columns come first");
    desk.set_overview(false);
    assert_eq!(desk.shown(), before, "their places stay");
}

#[test]
fn windows_beside_each_other_stay_where_they_are() {
    let mut desk = desk(1);
    desk.open(told("b"), 0).unwrap();
    desk.set_overview(true);
    let card = desk.cards_on(0)[0].1;
    assert!(
        seen(&desk, 0)
            .iter()
            .all(|(_, a)| a[0] > card[0] && a[0] + a[2] < card[0] + card[2])
    );
}

#[test]
fn any_number_of_them_is_seen_with_and_without_windows_put_away() {
    let mut desk = covered();
    for count in 3..60 {
        let floating = count % 3 == 0;
        let id = if floating {
            desk.open_floating(told("many"), None, (700, 500), 0).unwrap()
        } else {
            desk.open(told("many"), 0).unwrap()
        };
        desk.set_overview(true);
        assert_all_are_seen(&desk, 0);
        assert_eq!(desk.drawn_on(0).len(), usize::try_from(count).unwrap());
        assert_eq!(id, count);
    }
    desk.put_away(2);
    desk.set_overview(true);
    assert_all_are_seen(&desk, 0);
    assert_eq!(desk.drawn_on(0).len(), 59);
}

#[test]
fn a_workspace_below_has_its_own_row() {
    let mut desk = covered();
    desk.act(&makiniri_ipc::Action::StepWorkspace { up: false }).unwrap();
    desk.open(told("c"), 0).unwrap();
    desk.set_overview(true);
    // The workspaces above and below reach over the edge of the screen.
    assert_none_covers_another(&desk, 0);
    let above: Vec<_> = seen(&desk, 0)
        .into_iter()
        .filter(|(_, a)| a[1] < 334)
        .map(|(id, _)| id)
        .collect();
    assert_eq!(above, [1, 2]);
}

#[test]
fn the_keys_go_through_the_row_and_past_its_end() {
    let mut desk = desk(2);
    desk.open_floating(told("player"), None, (900, 700), 0).unwrap();
    desk.open_floating(told("clock"), None, (300, 300), 0).unwrap();
    desk.focus(1);
    desk.set_overview(true);
    let mut go = |way| {
        desk.steer(way);
        desk.focused()
    };
    assert_eq!([Way::Right, Way::Right].map(&mut go), [Some(3), Some(4)]);
    assert_eq!(go(Way::Right), Some(2), "on to the screen beside");
    assert_eq!(go(Way::Right), Some(2), "there is no other");
    assert_eq!(go(Way::Left), Some(1));
    assert_eq!(go(Way::Left), Some(1));
}

#[test]
fn the_keys_change_nothing_where_only_one_floats() {
    let mut desk = desk(1);
    desk.close(1);
    let id = desk.open_floating(told("player"), None, (900, 700), 0).unwrap();
    desk.set_overview(true);
    for way in [Way::Left, Way::Right] {
        desk.steer(way);
        assert_eq!((desk.focused(), desk.in_overview()), (Some(id), true));
    }
}

#[test]
fn they_move_into_the_row_and_back() {
    let mut desk = covered();
    desk.glide(0, false);
    let place = |desk: &Desk| desk.seen_on(0).into_iter().find(|(id, _)| *id == 2).unwrap().1;
    let from = place(&desk);
    desk.set_overview(true);
    assert!(desk.glide(1000, false));
    assert_eq!(place(&desk), from, "it begins where it was");
    assert!(desk.glide(1100, false));
    let half = place(&desk);
    assert!(!desk.glide(1382, false));
    let to = place(&desk);
    assert!(to[0] > half[0] && half[0] > from[0], "{from:?} {half:?} {to:?}");
    desk.set_overview(false);
    assert!(desk.glide(2000, false));
    assert!(!desk.glide(2382, false));
    assert_eq!(place(&desk), from);
}
