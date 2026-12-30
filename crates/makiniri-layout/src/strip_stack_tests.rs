// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Layout, Rect, Strip, WindowId};

const AREA: Rect = Rect {
    x: 0.0,
    y: 34.0,
    w: 1200.0,
    h: 700.0,
};
/// It covers a part of both halves of the area.
const WIDE: (f64, f64) = (900.0, 400.0);

/// Two column windows, 1 and 2, half as wide as the area each.
fn two() -> Layout {
    let mut l = Layout::new(Strip::new(AREA, 12.0));
    (1..=2).for_each(|id| l.open(WindowId(id), 0).unwrap());
    l
}

fn float(l: &mut Layout, window: u32, parent: Option<u32>, size: (f64, f64)) {
    l.float(WindowId(window), parent.map(WindowId), size, 0).unwrap();
}

/// The windows on screen, the front last, and the one in use.
fn seen(l: &Layout) -> (Vec<u32>, Option<u32>) {
    l.check().unwrap();
    let ids: Vec<u32> = l.frames().0.iter().map(|(w, _)| w.0).collect();
    let mut placed = Vec::new();
    l.each_placed(|_, window, _| placed.push(window.0));
    assert_eq!(ids, placed, "clicks and drawing agree");
    (ids, l.focused().map(|w| w.0))
}

#[test]
fn the_column_window_chosen_comes_before_what_covers_it() {
    let mut l = two();
    float(&mut l, 3, None, WIDE);
    assert_eq!(seen(&l), (vec![1, 2, 3], Some(3)));
    l.focus(WindowId(1));
    assert_eq!(seen(&l), (vec![3, 1, 2], Some(1)));
    l.focus(WindowId(2));
    assert_eq!(seen(&l), (vec![3, 1, 2], Some(2)), "it stays behind");
    l.focus(WindowId(3));
    assert_eq!(seen(&l), (vec![1, 2, 3], Some(3)), "until it is used again");
}

#[test]
fn a_floating_window_that_covers_nothing_stays_before_the_columns() {
    let mut l = two();
    float(&mut l, 3, None, (200.0, 200.0));
    float(&mut l, 4, None, WIDE);
    l.current_mut().move_to(WindowId(3), 900.0, 100.0);
    l.focus(WindowId(1));
    assert_eq!(seen(&l), (vec![4, 1, 2, 3], Some(1)));
    l.focus(WindowId(2));
    assert_eq!(seen(&l), (vec![4, 3, 1, 2], Some(2)));
}

#[test]
fn a_step_with_the_keys_uncovers_too() {
    let mut l = two();
    float(&mut l, 3, None, WIDE);
    l.focus_column(true);
    assert_eq!(seen(&l), (vec![3, 1, 2], Some(2)));
    l.current_mut().switch_layer();
    assert_eq!(seen(&l), (vec![1, 2, 3], Some(3)));
    l.open(WindowId(4), 0).unwrap();
    assert_eq!(seen(&l), (vec![3, 1, 2, 4], Some(4)), "one that opens is seen");
}

#[test]
fn a_dialog_stays_before_its_own_window_only() {
    let mut l = two();
    float(&mut l, 3, Some(1), WIDE);
    l.focus(WindowId(1));
    assert_eq!(seen(&l), (vec![1, 2, 3], Some(1)));
    l.focus(WindowId(2));
    assert_eq!(seen(&l), (vec![1, 3, 2], Some(2)), "over its window, behind the other");
    l.focus(WindowId(1));
    assert_eq!(seen(&l), (vec![1, 2, 3], Some(1)));
}

#[test]
fn a_floating_window_goes_behind_with_its_dialogs() {
    let mut l = two();
    float(&mut l, 3, None, (100.0, 100.0));
    float(&mut l, 4, Some(3), WIDE);
    l.focus(WindowId(1));
    assert_eq!(seen(&l), (vec![3, 4, 1, 2], Some(1)));
}

#[test]
fn closing_the_floating_window_in_use_brings_no_other_to_the_front() {
    let mut l = two();
    float(&mut l, 3, None, WIDE);
    l.focus(WindowId(1));
    float(&mut l, 4, None, WIDE);
    assert_eq!(seen(&l), (vec![3, 1, 2, 4], Some(4)));
    l.close(WindowId(4));
    assert_eq!(seen(&l), (vec![3, 1, 2], Some(1)));
    l.close(WindowId(1));
    l.close(WindowId(2));
    assert_eq!(seen(&l), (vec![3], Some(3)));
}

#[test]
fn one_that_grows_over_the_window_in_use_goes_behind() {
    let mut l = two();
    float(&mut l, 3, None, (200.0, 200.0));
    l.current_mut().move_to(WindowId(3), 900.0, 100.0);
    l.focus(WindowId(1));
    assert_eq!(seen(&l).0, [1, 2, 3]);
    l.current_mut().resize_to(WindowId(3), 900.0, 200.0);
    assert_eq!(seen(&l), (vec![3, 1, 2], Some(1)));
}

#[test]
fn what_lies_wrong_is_found() {
    let mut l = two();
    float(&mut l, 3, None, WIDE);
    float(&mut l, 4, None, WIDE);
    let mut wrong = l.clone();
    wrong.current_mut().loose[1].behind = true;
    assert!(wrong.check().unwrap_err().contains("lies over one that is not"));
    wrong.current_mut().loose[0].behind = true;
    assert!(wrong.check().unwrap_err().contains("in use is behind"));
    l.current_mut().on_loose = false;
    assert!(l.check().unwrap_err().contains("window 3 covers"));
}
