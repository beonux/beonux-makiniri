// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Layout, Presets, Rect, Strip, Width, WindowId};

const AREA: Rect = Rect {
    x: 0.0,
    y: 34.0,
    w: 1200.0,
    h: 700.0,
};
const SIZE: (f64, f64) = (300.0, 200.0);

/// Tiled windows 1 to `tiled`, the last one focused.
fn with(tiled: u32) -> Layout {
    let mut l = Layout::new(Strip::new(AREA, 12.0));
    (1..=tiled).for_each(|id| l.open(WindowId(id), 0).unwrap());
    l
}

fn dialog(l: &mut Layout, window: u32, parent: u32) {
    l.float(WindowId(window), Some(WindowId(parent)), SIZE, 0).unwrap();
}

/// The windows on screen in drawing order, and the focused one.
fn seen(l: &Layout) -> (Vec<u32>, Option<u32>) {
    l.check().unwrap();
    let ids = l.frames().0.iter().map(|(w, _)| w.0).collect();
    (ids, l.focused().map(|w| w.0))
}

fn frame(l: &Layout, window: u32) -> [f64; 4] {
    let found = l.frames().0.into_iter().find(|(w, _)| w.0 == window);
    let r = found.unwrap().1;
    [r.x, r.y, r.w, r.h]
}

#[test]
fn a_dialog_opens_over_the_middle_of_its_window_and_moves_no_column() {
    let mut l = with(2);
    let before = [frame(&l, 1), frame(&l, 2)];
    dialog(&mut l, 3, 1);
    assert_eq!(seen(&l), (vec![1, 2, 3], Some(3)));
    assert_eq!([frame(&l, 1), frame(&l, 2)], before);
    let [left, top, wide, high] = frame(&l, 1);
    let middle = [left + (wide - 300.0) / 2.0, top + (high - 200.0) / 2.0, 300.0, 200.0];
    assert_eq!(frame(&l, 3), middle);
}

#[test]
fn a_window_without_a_parent_opens_in_the_middle_of_the_screen() {
    let mut l = with(0);
    l.float(WindowId(1), None, SIZE, 0).unwrap();
    dialog(&mut l, 2, 99); // its parent is no window here
    assert_eq!(frame(&l, 1), [450.0, 284.0, 300.0, 200.0]);
    assert_eq!(frame(&l, 2), frame(&l, 1));
    assert_eq!((seen(&l), l.shape(0)), ((vec![1, 2], Some(2)), (1, 2)));
    assert!(l.float(WindowId(3), None, SIZE, 5).is_err(), "no such screen");
}

#[test]
fn a_window_larger_than_the_screen_keeps_its_title_bar_in_reach() {
    let mut l = with(0);
    l.float(WindowId(1), None, (5000.0, 5000.0), 0).unwrap();
    assert_eq!(frame(&l, 1), [0.0, 34.0, 5000.0, 5000.0]);
    l.check().unwrap();
}

#[test]
fn opening_one_again_changes_nothing() {
    let mut l = with(1);
    dialog(&mut l, 2, 1);
    l.current_mut().move_to(WindowId(2), 5.0, 50.0);
    dialog(&mut l, 2, 1);
    l.open(WindowId(2), 0).unwrap();
    l.current_mut().open(WindowId(2));
    assert_eq!(frame(&l, 2), [5.0, 50.0, 300.0, 200.0]);
    assert_eq!((seen(&l), l.windows()), ((vec![1, 2], Some(2)), 2));
}

#[test]
fn a_person_cannot_drag_a_window_out_of_reach() {
    let mut l = with(1);
    dialog(&mut l, 2, 1);
    let strip = l.current_mut();
    strip.move_to(WindowId(2), -900.0, 9000.0);
    strip.move_to(WindowId(1), 0.0, 0.0); // a tiled one does not float
    assert_eq!(frame(&l, 2), [0.0, 534.0, 300.0, 200.0]);
    l.current_mut().resize_to(WindowId(2), 400.0, 300.0);
    assert_eq!(frame(&l, 2), [0.0, 434.0, 400.0, 300.0]);
    l.current_mut().resize_to(WindowId(2), 0.0, 0.0);
    assert_eq!(frame(&l, 2)[2..], [1.0, 1.0]);
    l.check().unwrap();
}

#[test]
fn the_window_clicked_comes_to_the_front_with_its_dialogs() {
    let mut l = with(0);
    for id in [1, 2] {
        l.float(WindowId(id), None, SIZE, 0).unwrap();
    }
    dialog(&mut l, 3, 1);
    dialog(&mut l, 4, 3);
    assert_eq!(seen(&l), (vec![1, 2, 3, 4], Some(4)));
    l.focus(WindowId(2));
    assert_eq!(seen(&l), (vec![1, 3, 4, 2], Some(2)));
    l.focus(WindowId(1));
    assert_eq!(seen(&l), (vec![2, 1, 3, 4], Some(4)), "the dialog waits for an answer");
}

#[test]
fn the_focus_goes_between_floating_windows_and_columns() {
    let mut l = with(2);
    l.current_mut().switch_layer(); // nothing floats: it stays
    assert_eq!(seen(&l).1, Some(2));
    dialog(&mut l, 3, 1);
    assert!(l.current().on_loose() && l.current().floats(WindowId(3)));
    l.current_mut().switch_layer();
    assert_eq!(seen(&l).1, Some(2));
    l.current_mut().switch_layer();
    assert_eq!(seen(&l).1, Some(3));
    l.focus_column(true); // back to the columns first
    assert_eq!(seen(&l).1, Some(2));
    l.focus_column(true);
    assert_eq!(seen(&l).1, Some(1));
}

#[test]
fn a_window_opened_after_a_dialog_has_the_focus() {
    let mut l = with(1);
    dialog(&mut l, 2, 1);
    l.open(WindowId(3), 0).unwrap();
    assert_eq!(seen(&l), (vec![1, 3, 2], Some(3)));
}

#[test]
fn the_focus_is_never_lost_when_only_floating_windows_are_left() {
    let mut l = with(1);
    l.float(WindowId(2), None, SIZE, 0).unwrap();
    l.focus(WindowId(1));
    l.close(WindowId(1));
    assert_eq!(seen(&l), (vec![2], Some(2)));
    l.current_mut().switch_layer(); // there is no column to go to
    assert_eq!(seen(&l).1, Some(2));
    l.close(WindowId(2));
    assert_eq!((seen(&l), l.shape(0)), ((vec![], None), (1, 2)), "shown, so kept");
}

#[test]
fn a_dialog_of_a_closed_window_belongs_to_the_one_before() {
    let mut l = with(1);
    dialog(&mut l, 2, 1);
    dialog(&mut l, 3, 2);
    l.close(WindowId(2));
    l.put_away(WindowId(1));
    assert_eq!((seen(&l), l.windows()), ((vec![], None), 2));
    l.bring_back(WindowId(3)); // one of them brings all of them
    assert_eq!(seen(&l), (vec![1, 3], Some(3)));
}

#[test]
fn a_window_put_away_takes_its_dialogs_and_theirs() {
    let mut l = with(2);
    dialog(&mut l, 3, 1);
    dialog(&mut l, 4, 3);
    l.float(WindowId(5), None, SIZE, 0).unwrap();
    let places = [frame(&l, 3), frame(&l, 4)];
    l.put_away(WindowId(1));
    assert_eq!(seen(&l), (vec![2, 5], Some(5)));
    assert_eq!(l.away().collect::<Vec<_>>(), [WindowId(1)]);
    dialog(&mut l, 6, 1); // it asks something while it is away
    assert_eq!(seen(&l).0, [2, 5]);
    l.bring_back(WindowId(1));
    assert_eq!(seen(&l), (vec![2, 1, 5, 3, 4, 6], Some(6)));
    assert_eq!([frame(&l, 3), frame(&l, 4)], places);
}

#[test]
fn a_floating_window_put_away_comes_back_floating_where_it_was() {
    let mut l = with(1);
    l.float(WindowId(2), None, SIZE, 0).unwrap();
    l.current_mut().move_to(WindowId(2), 77.0, 99.0);
    l.put_away(WindowId(2));
    assert_eq!(seen(&l), (vec![1], Some(1)));
    l.switch_workspace(false);
    l.bring_back(WindowId(2));
    assert_eq!(
        (seen(&l), frame(&l, 2)),
        ((vec![2], Some(2)), [77.0, 99.0, 300.0, 200.0])
    );
}

#[test]
fn dialogs_whose_window_ends_while_away_can_still_come_back() {
    let mut l = with(1);
    dialog(&mut l, 2, 1);
    l.put_away(WindowId(1));
    l.close(WindowId(1));
    assert_eq!(l.away().collect::<Vec<_>>(), [WindowId(2)]);
    l.focus(WindowId(2));
    assert_eq!(seen(&l), (vec![2], Some(2)));
}

#[test]
fn a_window_floats_where_it_stood_and_returns_to_the_columns() {
    let mut l = with(3);
    l.focus(WindowId(2));
    dialog(&mut l, 4, 2);
    let stood = frame(&l, 2);
    l.current_mut().toggle_floating(WindowId(2));
    assert_eq!((seen(&l), frame(&l, 2)), ((vec![1, 3, 2, 4], Some(4)), stood));
    l.current_mut().toggle_floating(WindowId(2));
    assert_eq!(seen(&l).1, Some(2));
    assert_eq!((frame(&l, 2)[2], l.current().len()), (stood[2], 3));
    l.put_away(WindowId(2));
    assert_eq!(seen(&l).0, [1, 3], "its dialog still belongs to it");
    l.current_mut().toggle_floating(WindowId(9)); // unknown
    assert_eq!(seen(&l).0, [1, 3]);
}

#[test]
fn dialogs_follow_their_window_to_another_workspace_and_screen() {
    let mut l = with(2);
    let right = Rect {
        x: 1200.0,
        y: 0.0,
        w: 640.0,
        h: 480.0,
    };
    l.add_display(Strip::new(right, 12.0)).unwrap();
    dialog(&mut l, 3, 2);
    l.current_mut().move_to(WindowId(3), 900.0, 534.0);
    l.focus(WindowId(2));
    l.move_to_workspace(false);
    assert_eq!(seen(&l), (vec![2, 3], Some(3)));
    l.move_to_display(false); // the dialog has the focus; its window comes too
    assert_eq!(frame(&l, 3), [1540.0, 280.0, 300.0, 200.0]);
    assert_eq!(seen(&l), (vec![2, 3], Some(3)));
    l.move_to_workspace_number(2);
    assert_eq!((seen(&l), l.shape(1)), ((vec![2, 3], Some(3)), (2, 2)));
    l.move_to_display(true);
    l.set_names(&["mail"]).unwrap();
    l.move_to_workspace_word(&["mail"]).unwrap();
    assert_eq!(seen(&l).1, Some(3));
}

#[test]
fn floating_windows_stay_on_screen_when_the_free_space_shrinks() {
    let mut l = with(1);
    l.float(WindowId(2), None, SIZE, 0).unwrap();
    l.current_mut().move_to(WindowId(2), 900.0, 534.0);
    let small = Rect {
        x: 100.0,
        y: 0.0,
        w: 800.0,
        h: 600.0,
    };
    l.set_area(0, small, 12.0).unwrap();
    assert_eq!((frame(&l, 2), seen(&l).1), ([600.0, 400.0, 300.0, 200.0], Some(2)));
}

#[test]
fn undo_keeps_floating_windows_floating() {
    let mut l = with(1);
    dialog(&mut l, 2, 1);
    let mut flat = crate::layout::Outline::default();
    l.outline_into(&mut flat);
    l.current_mut().move_to(WindowId(2), 0.0, 34.0);
    l.restore(Layout::from_outline(&flat));
    assert_eq!((seen(&l), frame(&l, 2)[0]), ((vec![1, 2], Some(2)), 153.0));
}

#[test]
fn a_dialog_below_its_window_or_out_of_reach_is_found() {
    let mut l = with(0);
    l.float(WindowId(1), None, SIZE, 0).unwrap();
    dialog(&mut l, 2, 1);
    let mut wrong = l.clone();
    wrong.current_mut().loose.swap(0, 1);
    assert!(wrong.check().unwrap_err().contains("not above"));
    l.current_mut().loose[0].spot.x = -9;
    assert!(l.check().unwrap_err().contains("out of its area"));
}

#[test]
fn the_bar_is_told_every_window_and_its_workspace() {
    let mut l = with(2);
    l.move_to_workspace(false);
    dialog(&mut l, 3, 1);
    let homes: Vec<_> = l.homes().map(|(d, w, id)| (d, w, id.0)).collect();
    assert_eq!(homes, [(0, 0, 1), (0, 0, 3), (0, 1, 2)]);
    assert_eq!(l.focused(), Some(WindowId(2)), "a dialog elsewhere takes no focus");
}

#[test]
fn a_dialog_put_away_takes_its_window_along() {
    let mut l = with(2);
    dialog(&mut l, 3, 1);
    l.put_away(WindowId(3));
    assert_eq!(seen(&l), (vec![2], Some(2)));
    assert_eq!(l.away().collect::<Vec<_>>(), [WindowId(1)]);
}

#[test]
fn a_dialog_apart_from_its_window_is_found() {
    let mut l = with(1);
    dialog(&mut l, 2, 1);
    l.current_mut().loose[0].parent = Some(WindowId(7));
    assert!(l.check().unwrap_err().contains("not above"));
}

#[test]
fn a_floating_window_is_never_parked() {
    let mut l = with(1);
    dialog(&mut l, 2, 1);
    let mut placed = Vec::new();
    l.each_placed(|_, window, rect| placed.push((window.0, rect.is_some())));
    assert_eq!(placed, [(1, true), (2, true)]);
}

#[test]
fn a_floating_window_moves_to_a_screen_too_low_for_the_stack_below_it() {
    let mut l = Layout::new(Strip::new(AREA, 0.0));
    (1..=2).for_each(|id| l.open(WindowId(id), 0).unwrap());
    l.current_mut().consume_or_expel(true);
    let low = Rect {
        x: 1200.0,
        y: 0.0,
        w: 640.0,
        h: 1.5,
    };
    l.add_display(Strip::new(low, 0.0)).unwrap();
    l.move_to_display(false);
    assert_eq!(l.current().len(), 1, "two rows do not fit in it");
    l.float(WindowId(4), None, SIZE, 0).unwrap();
    l.move_to_display(false);
    assert!(l.current().floats(WindowId(4)));
    l.check().unwrap();
}

#[test]
fn commands_for_columns_leave_them_alone_while_a_dialog_has_the_focus() {
    type Command = fn(&mut Strip);
    let commands: [(&str, Command); 15] = [
        ("move left", Strip::move_left),
        ("move right", Strip::move_right),
        ("move first", Strip::move_first),
        ("move last", Strip::move_last),
        ("focus up", Strip::focus_up),
        ("focus down", Strip::focus_down),
        ("full width", Strip::toggle_full_width),
        ("tabbed", Strip::toggle_tabbed),
        ("reset heights", Strip::reset_heights),
        ("room left", Strip::expand_to_available_width),
        ("wider", |s| s.grow_width(0.1)),
        ("take in", |s| s.consume_or_expel(true)),
        ("window down", |s| s.move_window(false)),
        ("next width", |s| s.cycle_width(&Presets::default())),
        ("next height", |s| s.cycle_height(&Presets::heights())),
    ];
    for (name, command) in commands {
        // Columns 1, then 2 over 3 over 4, then 5; the focus on 3.
        let mut l = with(5);
        for window in [3, 4] {
            l.focus(WindowId(window));
            l.current_mut().consume_or_expel(true);
        }
        l.current_mut().set_width(WindowId(4), Width::Proportion(0.25));
        l.current_mut().set_height(WindowId(2), 200.0);
        l.focus(WindowId(3));
        let mut tiles = l.clone();
        dialog(&mut l, 9, 1);
        let before = l.frames();
        command(l.current_mut());
        assert_eq!(l.frames(), before, "{name}");
        assert_eq!(l.focused(), Some(WindowId(9)), "{name}");
        let was = (tiles.frames(), tiles.focused());
        command(tiles.current_mut());
        assert_ne!((tiles.frames(), tiles.focused()), was, "{name} works on the columns");
        tiles.check().unwrap();
    }
}

#[test]
fn going_to_the_first_or_last_column_leaves_the_dialog() {
    for (go, window) in [(Strip::focus_first as fn(&mut Strip), 1), (Strip::focus_last, 3)] {
        let mut l = with(3);
        dialog(&mut l, 9, 1);
        go(l.current_mut());
        assert_eq!(l.focused(), Some(WindowId(window)));
    }
}

#[test]
fn on_a_screen_of_another_scale_a_window_in_the_middle_stays_there() {
    let mut l = Layout::new(Strip::new(AREA, 12.0));
    let key = l.keys().next().unwrap();
    let area = |w, h| Rect { w, h, ..AREA };
    l.float(WindowId(1), None, SIZE, 0).unwrap();
    assert_eq!(frame(&l, 1), [450.0, 284.0, 300.0, 200.0]);
    l.set_area(key, area(600.0, 350.0), 12.0).unwrap();
    assert_eq!(frame(&l, 1), [150.0, 109.0, 300.0, 200.0]);
    // Another height alone is a bar that came: the middle is another one.
    l.set_area(key, area(600.0, 340.0), 12.0).unwrap();
    assert_eq!(frame(&l, 1), [150.0, 104.0, 300.0, 200.0]);
    // A window that a person put elsewhere does not move for it.
    l.strip_of(WindowId(1)).unwrap().move_to(WindowId(1), 150.0, 90.0);
    l.set_area(key, area(600.0, 350.0), 12.0).unwrap();
    assert_eq!(frame(&l, 1), [150.0, 90.0, 300.0, 200.0]);
    // Nothing is free on a small one: at its corner.
    l.set_area(key, area(200.0, 100.0), 12.0).unwrap();
    assert_eq!(frame(&l, 1)[..2], [0.0, 34.0]);
    // At an edge it stays at the edge.
    l.set_area(key, area(600.0, 350.0), 12.0).unwrap();
    assert_eq!(frame(&l, 1)[..2], [0.0, 34.0]);
}
