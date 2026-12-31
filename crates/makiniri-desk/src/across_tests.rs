// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! One row of windows through two screens, as a person sees it.

use super::*;
use crate::desk::tests::{screen, told};
use crate::overview::SIZE;

/// Laptop and display, and windows of these shares.
fn desk(shares: &[f64]) -> Desk {
    let mut desk = Desk::new(8.0);
    desk.set_screens(vec![screen("laptop", 0, 1728), screen("display", 1728, 1920)])
        .unwrap();
    for share in shares {
        desk.set_share(Some(*share));
        desk.open(told("app"), 0).unwrap();
    }
    desk
}

/// The owner's drawing: a quarter, a half, and a half that is cut.
fn drawing() -> Desk {
    let mut desk = desk(&[0.25, 0.5, 0.5]);
    desk.command(&["focus-left"]).unwrap();
    desk
}

fn place(windows: &[(u32, [i32; 4])], id: u32) -> Option<[i32; 4]> {
    windows.iter().find(|(each, _)| *each == id).map(|(_, area)| *area)
}

#[test]
fn a_cut_window_is_seen_and_clicked_on_both_screens() {
    let mut desk = drawing();
    let cut = place(&desk.shown_on(0), 3).unwrap();
    assert!(cut[0] < 1728 && cut[0] + cut[2] > 1728, "{cut:?}");
    assert_eq!(place(&desk.shown_on(1), 3), Some(cut), "one place, on both");
    assert_eq!(place(&desk.shown_on(1), 1), None);
    desk.glide(0, true);
    for at in [0, 1] {
        assert_eq!(place(&desk.seen_on(at), 3), Some(cut));
    }
    assert_eq!(desk.place_of(3).unwrap().0.name, "laptop", "it has more of it");
    assert_eq!(desk.rings(0).0.iter().filter(|(id, _)| *id == 3).count(), 1);
    let handles = desk.handles();
    assert_eq!(handles.len(), 3, "each has one handle");
    assert_eq!(desk.handle_at(cut[0] + cut[2] / 2, 50, true), Some(3));
}

#[test]
fn the_whole_row_glides_when_the_next_window_gets_the_focus() {
    let mut desk = drawing();
    desk.glide(0, true);
    let (first, cut) = (desk.place_of(1).unwrap().1, desk.place_of(3).unwrap().1);
    desk.command(&["focus-right"]).unwrap();
    assert!(desk.glide(10, false));
    assert_eq!(place(&desk.seen_on(0), 3), Some(cut), "it begins where it was");
    assert_eq!(place(&desk.seen_on(1), 3), Some(cut));
    assert_eq!(place(&desk.seen_on(0), 1), Some(first));
    desk.glide(1000, false);
    let whole = desk.place_of(3).unwrap();
    assert_eq!((whole.0.name.as_str(), whole.1[0] >= 1728), ("display", true));
    assert_eq!(place(&desk.seen_on(0), 3), None, "the laptop has none of it left");
    assert!(place(&desk.seen_on(0), 1).unwrap()[0] > first[0]);
    assert_eq!(desk.screen_in_use(), 1);
}

#[test]
fn a_window_that_fills_a_screen_leaves_the_other_alone() {
    let mut desk = drawing();
    desk.focus(3);
    desk.toggle_full();
    let whole = desk.screens()[1].area;
    assert_eq!(desk.shown_on(1), [(3, whole)]);
    desk.focus(1);
    assert_eq!(desk.full_on(1), Some(3), "it stays while the person works beside it");
    assert_eq!(desk.full_on(0), None);
    assert_eq!(place(&desk.shown_on(0), 3), None);
    desk.glide(0, true);
    assert_eq!(desk.seen_on(1), [(3, whole)]);
    assert_eq!(place(&desk.seen_on(0), 3), None);
    assert!(place(&desk.seen_on(0), 1).is_some());
    assert_eq!(desk.handles().len(), 2, "a window that fills its screen has none");
}

#[test]
fn a_dialog_stays_in_front_of_the_row_that_moves_under_it() {
    let mut desk = drawing();
    let id = desk.open_floating(told("app"), None, (400, 300), 1).unwrap();
    desk.put(id, [1600, 300, 400, 300]);
    desk.focus(id);
    desk.glide(0, true);
    for at in [0, 1] {
        assert_eq!(desk.seen_on(at).last().unwrap().0, id, "screen {at}");
    }
}

#[test]
fn the_overview_shows_each_window_once_and_the_keys_go_through_all() {
    let mut desk = drawing();
    desk.set_overview(true);
    let all: Vec<u32> = [0, 1]
        .iter()
        .flat_map(|at| desk.drawn_on(*at))
        .map(|(id, _)| id)
        .collect();
    assert_eq!(all, [1, 2, 3]);
    let small = place(&desk.drawn_on(0), 1).unwrap();
    assert!(f64::from(small[2]) <= 440.0 * SIZE + 1.0);
    assert!(!desk.cards_on(1).is_empty(), "the workspace has a card on each screen");
    assert_eq!(desk.cards_on(0)[0].0, desk.cards_on(1)[0].0);
    desk.focus(1);
    desk.set_overview(true);
    for wanted in [2, 3, 3] {
        desk.step(false);
        assert_eq!(desk.focused(), Some(wanted));
    }
    desk.step(true);
    assert_eq!(desk.focused(), Some(2));
}

#[test]
fn the_shell_hears_one_place_for_a_window_on_two_screens() {
    let desk = drawing();
    let state = desk.state();
    let cut = desk.place_of(3).unwrap().1;
    assert_eq!(state.corners[&3], (cut[0], cut[1]), "from the corner of the laptop");
    assert_eq!(state.windows.len(), 3);
    let home = state.windows[0].workspace;
    assert!(
        state.windows.iter().all(|w| w.workspace == home),
        "one row, one workspace"
    );
}

#[test]
fn the_shell_hears_of_the_row_on_the_screen_in_use() {
    let mut desk = drawing();
    let told = |desk: &Desk| -> Vec<(String, bool, bool)> {
        let all = desk.state().workspaces.into_iter();
        all.map(|w| (w.output, w.window.is_some(), w.focused)).collect()
    };
    let (laptop, display) = ("laptop".to_owned(), "display".to_owned());
    let with = |at: &String| (at.clone(), true, true);
    let bare = |at: &String| (at.clone(), false, false);
    let first = told(&desk);
    assert!(
        first.contains(&with(&laptop)) && first.contains(&bare(&display)),
        "{first:?}"
    );
    desk.focus(3);
    let then = told(&desk);
    assert!(
        then.contains(&with(&display)) && then.contains(&bare(&laptop)),
        "{then:?}"
    );
    let state = desk.state();
    let [x, y, ..] = desk.place_of(3).unwrap().1;
    assert_eq!(
        state.corners[&3],
        (x - 1728, y),
        "from the same screen as its workspace"
    );
    assert!(state.corners[&1].0 < 0, "and this one is left of it");
}

#[test]
fn the_pill_is_told_for_the_screen_with_the_window() {
    let mut desk = drawing();
    desk.focus(3);
    desk.asked.held = true;
    let pill = desk.pill().unwrap();
    assert_eq!(pill.output, "display");
    assert!(pill.x >= 0);
}

#[test]
fn a_screen_that_is_taken_away_leaves_the_row_whole() {
    let mut desk = drawing();
    let both = desk.screens().to_vec();
    desk.focus(3);
    desk.set_screens(both[..1].to_vec()).unwrap();
    assert_eq!((desk.focused(), desk.screen_in_use()), (Some(3), 0));
    let [x, _, w, _] = desk.place_of(3).unwrap().1;
    assert!(x >= 0 && x + w <= 1728);
    desk.set_screens(both).unwrap();
    assert_eq!(desk.shown().len(), 3);
    assert!(desk.full_beside(0).is_none());
}

#[test]
fn the_switch_gives_each_screen_its_own_row_and_takes_it_back() {
    let mut desk = drawing();
    desk.focus(3);
    desk.command(&["row-across-screens", "off"]).unwrap();
    assert!(!desk.layout.in_row());
    assert_eq!(desk.place_of(3).unwrap().0.name, "display");
    assert_eq!(desk.place_of(1).unwrap().0.name, "laptop");
    desk.command(&["row-across-screens", "on"]).unwrap();
    assert!(desk.layout.in_row());
}

#[test]
fn only_screens_that_touch_side_by_side_make_one_row() {
    let place = |name: &str, x, y, h| {
        let mut one = screen(name, x, 1920);
        (one.area, one.free) = ([x, y, 1920, h], [x, y, 1920, h]);
        one
    };
    let first = place("a", 0, 0, 1080);
    for (next, wanted) in [
        (place("b", 1920, 0, 1080), true),
        (place("b", 1920, 540, 1080), true),
        (place("b", 1920, 541, 1080), false),
        (place("b", 1920, -500, 2160), true),
        (place("b", 0, 1080, 1080), false),
        (place("b", 2000, 0, 1080), false),
    ] {
        assert_eq!(side_by_side(&[first.clone(), next.clone()]), wanted, "{:?}", next.area);
    }
    assert!(side_by_side(&[first]));
    assert!(side_by_side(&[]));
    assert!(!desk(&[]).is_on(7, 7, 1, [0; 4]), "there is no such screen");
}

/// Two windows on the laptop with shadows, the second cut by its edge.
fn waiting(across: &str) -> Desk {
    let mut desk = desk(&[0.5, 0.75]);
    desk.set_look(crate::Look {
        shadow: true,
        ..Default::default()
    });
    desk.command(&["row-across-screens", across]).unwrap();
    desk.focus(1);
    desk.glide(0, true);
    desk
}

/// The shadows that are made, by the window that casts them.
fn cast(desk: &Desk) -> Vec<u32> {
    let all = desk.rings(0).0.into_iter().map(|(number, _)| number);
    all.filter(|n| n & crate::SHADOWS != 0 && *n < crate::HANDLES)
        .map(|n| n & !crate::SHADOWS)
        .collect()
}

#[test]
fn a_window_beyond_the_edge_casts_no_shadow_on_a_screen_with_its_own_row() {
    let desk = waiting("off");
    let [x, _, w, _] = place(&desk.seen_on(0), 2).unwrap();
    assert!(x + w > 1728, "the edge cuts it");
    assert_eq!(cast(&desk), [1, 2]);
    assert_eq!(desk.shades_on(0), [1, 2]);
    assert_eq!(desk.shades_on(1), [], "it is not on that screen");
    assert_eq!(desk.shades_on(2), [], "no such screen");
}

#[test]
fn in_one_row_the_shadow_goes_on_with_its_window() {
    let desk = waiting("on");
    assert!(place(&desk.seen_on(1), 2).is_some());
    assert_eq!(desk.shades_on(0), [1, 2]);
    assert_eq!(desk.shades_on(1), [2], "the first is too far from the edge");
}
