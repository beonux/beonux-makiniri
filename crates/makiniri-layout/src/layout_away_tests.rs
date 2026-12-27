// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Layout, Rect, Strip, Width, WindowId};

const SCREEN: Rect = Rect {
    x: 0.0,
    y: 0.0,
    w: 1200.0,
    h: 800.0,
};

fn with(windows: u32) -> Layout {
    let mut l = Layout::new(Strip::new(SCREEN, 12.0));
    (1..=windows).for_each(|id| l.open(WindowId(id), 0).unwrap());
    l
}

fn away(l: &Layout) -> Vec<u32> {
    l.check().unwrap();
    l.away().map(|w| w.0).collect()
}

fn shown(l: &Layout) -> Vec<u32> {
    l.frames().0.iter().map(|(w, _)| w.0).collect()
}

#[test]
fn a_window_put_away_is_on_no_workspace_and_still_counts() {
    let mut l = with(3);
    l.put_away(WindowId(3));
    assert_eq!((shown(&l), away(&l)), (vec![1, 2], vec![3]));
    assert_eq!((l.focused(), l.windows()), (Some(WindowId(2)), 3));
    assert!(l.ids().all(|w| w != WindowId(3)));
}

#[test]
fn it_comes_back_to_the_workspace_in_use_as_wide_as_it_was() {
    let mut l = with(3);
    l.current_mut().set_width(WindowId(1), Width::Fixed(333.0));
    l.put_away(WindowId(1));
    l.switch_workspace(false);
    l.bring_back(WindowId(1));
    assert_eq!((shown(&l), away(&l)), (vec![1], vec![]));
    assert_eq!(l.focused(), Some(WindowId(1)));
    assert!((l.frames().0[0].1.w - 333.0).abs() < f64::EPSILON);
}

#[test]
fn it_comes_back_right_of_the_focus() {
    let mut l = with(3);
    l.put_away(WindowId(3));
    l.focus(WindowId(1));
    l.bring_back(WindowId(3));
    assert_eq!(shown(&l), [1, 3, 2]);
    assert_eq!(away(&l), []);
}

#[test]
fn one_of_a_stack_leaves_alone_and_returns_as_its_own_column() {
    let mut l = with(2);
    l.current_mut().consume_or_expel(true);
    assert_eq!(l.current().len(), 1);
    l.put_away(WindowId(2));
    assert_eq!((shown(&l), away(&l)), (vec![1], vec![2]));
    l.bring_back(WindowId(2));
    assert_eq!((l.current().len(), away(&l)), (2, vec![]));
}

#[test]
fn the_last_window_may_go_and_come_back() {
    let mut l = with(1);
    l.put_away(WindowId(1));
    assert_eq!((l.focused(), away(&l)), (None, vec![1]));
    l.bring_back(WindowId(1));
    assert_eq!((l.focused(), away(&l)), (Some(WindowId(1)), vec![]));
}

#[test]
fn asking_twice_or_for_a_stranger_changes_nothing() {
    let mut l = with(2);
    l.put_away(WindowId(9));
    l.bring_back(WindowId(9));
    l.bring_back(WindowId(1));
    l.put_away(WindowId(2));
    l.put_away(WindowId(2));
    assert_eq!((shown(&l), away(&l)), (vec![1], vec![2]));
}

#[test]
fn a_program_that_ends_takes_its_window_out_of_the_list() {
    let mut l = with(2);
    l.put_away(WindowId(2));
    l.close(WindowId(2));
    assert_eq!((away(&l), l.windows()), (vec![], 1));
    l.bring_back(WindowId(2));
    assert_eq!(shown(&l), [1]);
}

#[test]
fn opening_or_focusing_one_that_is_away_brings_it_back() {
    let mut l = with(3);
    l.put_away(WindowId(2));
    l.put_away(WindowId(3));
    l.focus(WindowId(2));
    assert_eq!((l.focused(), away(&l)), (Some(WindowId(2)), vec![3]));
    l.open(WindowId(3), 0).unwrap();
    assert_eq!((l.focused(), away(&l)), (Some(WindowId(3)), vec![]));
}

#[test]
fn it_survives_the_loss_of_the_screen_it_was_on() {
    let mut l = with(1);
    l.add_display(Strip::new(Rect { x: 1200.0, ..SCREEN }, 12.0)).unwrap();
    l.open(WindowId(2), 1).unwrap();
    l.put_away(WindowId(2));
    l.rearrange(vec![(0, Strip::new(SCREEN, 12.0))]).unwrap();
    assert_eq!(away(&l), [2]);
    l.bring_back(WindowId(2));
    assert_eq!((shown(&l), away(&l)), (vec![1, 2], vec![]));
}

#[test]
fn undo_loses_no_window_that_is_away() {
    let mut l = with(2);
    let before = l.clone();
    l.put_away(WindowId(2));
    l.restore(before);
    assert_eq!((shown(&l), away(&l), l.windows()), (vec![1], vec![2], 2));
}

#[test]
fn undo_loses_no_window_that_is_set_aside() {
    let mut l = with(2);
    let before = l.clone();
    l.set_aside(WindowId(2));
    l.restore(before);
    l.check().unwrap();
    assert!(l.is_aside(WindowId(2)));
    assert_eq!((shown(&l), l.windows()), (vec![1], 2));
}

#[test]
fn the_free_space_of_one_screen_changes_and_its_windows_follow() {
    let mut l = with(2);
    l.add_display(Strip::new(Rect { x: 1200.0, ..SCREEN }, 12.0)).unwrap();
    l.open(WindowId(3), 1).unwrap();
    l.switch_workspace(false);
    let free = Rect {
        y: 34.0,
        h: 700.0,
        ..SCREEN
    };
    l.set_area(0, free, 8.0).unwrap();
    l.check().unwrap();
    l.focus(WindowId(1));
    let tops: Vec<(f64, f64)> = l.frames().0.iter().map(|(_, r)| (r.y, r.h)).collect();
    assert_eq!(tops, [(42.0, 684.0), (42.0, 684.0), (12.0, 776.0)]);
    assert!(l.set_area(7, free, 8.0).is_err(), "no such screen");
    assert!(l.set_area(0, free, -1.0).is_err(), "a gap below 0");
}
