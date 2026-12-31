// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A row of windows through two screens.

use super::*;
use crate::{Centre, Focused, Width};

/// Laptop and display as in the owner's drawing, and a wider gap to see it.
fn panes() -> [Rect; 2] {
    let laptop = Rect {
        x: 0.0,
        y: 40.0,
        w: 1728.0,
        h: 1040.0,
    };
    let display = Rect {
        x: 1728.0,
        y: 40.0,
        w: 1920.0,
        h: 1160.0,
    };
    [laptop, display]
}

/// Notepad at a quarter, then two windows at a half.
fn row() -> Strip {
    let mut strip = Strip::new(panes()[0], 8.0);
    strip.run_across(&panes(), 8.0);
    for (id, share) in [(1, 0.25), (2, 0.5), (3, 0.5)] {
        strip.open(WindowId(id));
        strip.set_width(WindowId(id), Width::Proportion(share));
    }
    strip.show_from(0.0);
    strip
}

fn frame(strip: &Strip, id: u32) -> Rect {
    strip.frames().into_iter().find(|(w, _)| w.0 == id).unwrap().1
}

#[test]
fn a_window_cut_by_the_edge_of_a_screen_goes_on_at_the_next() {
    let mut strip = row();
    strip.focus(WindowId(2));
    strip.show_from(0.0);
    let cut = frame(&strip, 3);
    assert!(cut.x < 1728.0 && cut.x + cut.w > 1728.0, "{cut:?}");
    assert_eq!((cut.y, cut.h), (48.0, 1024.0), "as high as both screens allow");
    assert_eq!(frame(&strip, 2).w, 852.0, "a half of the laptop");
    strip.check().unwrap();
}

#[test]
fn the_window_that_gets_the_focus_comes_whole_onto_one_screen() {
    let mut strip = row();
    strip.focus(WindowId(2));
    strip.show_from(0.0);
    let before = frame(&strip, 1).x;
    strip.focus_right();
    let whole = frame(&strip, 3);
    assert!(whole.x >= 1728.0, "{whole:?}");
    assert!(frame(&strip, 1).x > before, "the whole row moves");
    assert_eq!((whole.y, whole.h), (48.0, 1144.0), "as high as its own screen");
    strip.check().unwrap();
    // It rests there, also when the focus comes back to it.
    let view = strip.view();
    strip.focus_left();
    strip.focus_right();
    assert!((strip.view() - view).abs() <= 8.0);
}

#[test]
fn the_way_back_leaves_no_empty_space_before_the_first_window() {
    let mut strip = row();
    strip.focus(WindowId(2));
    assert!(strip.view() < 0.0, "a click moves nothing under the pointer");
    strip.focus_right();
    strip.focus_left();
    assert_eq!((strip.view(), strip.focused()), (0.0, Some(WindowId(2))));
    assert!(frame(&strip, 3).x < 1728.0, "and the third is cut again");
    // A window that stands on the display does not jump to the laptop.
    strip.bring_to_screen(1);
    let stood = frame(&strip, 1);
    strip.focus_left();
    assert_eq!(strip.screen_of(frame(&strip, 1)), strip.screen_of(stood));
    strip.check().unwrap();
}

#[test]
fn a_window_that_is_always_in_the_middle_is_in_the_middle_of_its_screen() {
    let mut strip = row();
    strip.keep_centre(Centre {
        focused: Focused::Always,
        single: false,
    });
    for id in [3, 2, 1] {
        strip.focus(WindowId(id));
        let stands = frame(&strip, id);
        let own = [864.0, 1728.0 + 960.0][strip.screen_of(stands)];
        assert_eq!(stands.x + stands.w / 2.0, own, "window {id}");
        strip.check().unwrap();
    }
}

#[test]
fn the_way_to_a_screen_takes_a_window_that_is_mostly_on_the_other() {
    let mut strip = row();
    strip.set_width(WindowId(2), Width::Proportion(0.4));
    strip.show_from(0.0);
    strip.focus(WindowId(1));
    strip.show_from(0.0);
    let cut = frame(&strip, 3);
    assert_eq!((strip.screen_of(cut), cut.x + cut.w > 1728.0 + 100.0), (0, true));
    strip.focus_screen(1);
    assert_eq!((strip.focused(), strip.screen_in_use()), (Some(WindowId(3)), 1));
    strip.check().unwrap();
}

#[test]
fn a_cut_window_with_the_focus_is_a_fault() {
    let mut strip = row();
    strip.view_x = 0.0;
    strip.focus = 2;
    let cut = frame(&strip, 3);
    assert!(strip.check_across(cut).unwrap_err().contains("cut by the edge"));
}

#[test]
fn a_window_goes_to_the_screen_that_has_more_of_it() {
    for (view, home) in [(-100.0, 1), (200.0, 0)] {
        let mut strip = row();
        strip.focus(WindowId(2));
        strip.show_from(view);
        strip.focus(WindowId(3));
        assert_eq!(strip.screen_of(frame(&strip, 3)), home, "from {view}");
        strip.check().unwrap();
    }
}

#[test]
fn every_way_through_a_row_leaves_the_focus_whole() {
    let mut strip = row();
    let steps: [fn(&mut Strip); 9] = [
        Strip::focus_left,
        Strip::move_right,
        Strip::toggle_full_width,
        |s| s.grow_width(0.1),
        Strip::focus_left,
        |s| {
            s.center_column();
            s.focus_right();
        },
        Strip::expand_to_available_width,
        Strip::focus_left,
        |s| {
            s.center_visible_columns();
            s.focus_right();
        },
    ];
    for (step, act) in (0..400_u32).zip(steps.iter().cycle()) {
        if step % 5 == 0 {
            strip.open(WindowId(10 + step));
        }
        act(&mut strip);
        if step % 13 == 0 {
            strip.focused().into_iter().for_each(|w| strip.close(w));
        }
        strip.check().unwrap_or_else(|why| panic!("step {step}: {why}"));
    }
}

#[test]
fn a_window_as_wide_as_a_screen_covers_no_part_of_the_other() {
    let mut strip = row();
    strip.toggle_full_width();
    let wide = frame(&strip, 3);
    assert_eq!((wide.x, wide.w), (1736.0, 1712.0), "the narrower screen, less the gaps");
    strip.set_width(WindowId(3), Width::Fixed(1728.0));
    assert_eq!(frame(&strip, 3).w, 1712.0);
}

#[test]
fn a_dialog_opens_on_the_screen_in_use_and_may_be_dragged_over_the_edge() {
    let mut strip = row();
    strip.focus(WindowId(3));
    strip.float_new(WindowId(9), None, (400.0, 300.0));
    assert_eq!(frame(&strip, 9).x, 1728.0 + 760.0);
    strip.move_to(WindowId(9), 1600.0, 2000.0);
    assert_eq!(
        (frame(&strip, 9).x, frame(&strip, 9).y),
        (1600.0, 780.0),
        "on both screens"
    );
    strip.move_to(WindowId(9), 9000.0, 2000.0);
    assert_eq!(
        (frame(&strip, 9).x, frame(&strip, 9).y),
        (3248.0, 900.0),
        "the higher one"
    );
    strip.check().unwrap();
    // A screen that comes does not move it, and one that goes brings it in.
    strip.run_across(&panes()[..1], 8.0);
    assert_eq!(frame(&strip, 9).x, 1328.0);
    strip.run_across(&panes(), 8.0);
    assert_eq!(frame(&strip, 9).x, 1328.0);
    strip.toggle_floating(WindowId(2));
    strip.check().unwrap();
}

#[test]
fn the_first_window_opens_on_the_screen_in_use() {
    let mut strip = Strip::new(panes()[0], 8.0);
    strip.run_across(&panes(), 8.0);
    assert_eq!(strip.screen_in_use(), 0);
    strip.focus_screen(1);
    assert_eq!(strip.screen_in_use(), 1);
    strip.open(WindowId(1));
    assert_eq!(frame(&strip, 1).x, 1736.0);
    strip.focus_screen(0);
    assert_eq!(strip.focused(), Some(WindowId(1)), "nothing is there to go to");
    strip.close(WindowId(1));
    strip.focus_screen(7);
    assert_eq!(strip.screen_in_use(), 0);
}

#[test]
fn a_row_moves_until_the_window_stands_on_the_other_screen() {
    let mut strip = row();
    strip.focus(WindowId(1));
    strip.bring_to_screen(1);
    assert_eq!(frame(&strip, 1).x, 1736.0);
    strip.bring_to_screen(9);
    assert_eq!(frame(&strip, 1).x, 1736.0);
    strip.focus_screen(1);
    strip.bring_to_screen(0);
    assert_eq!(frame(&strip, 1).x, 8.0);
    strip.float_new(WindowId(9), None, (400.0, 300.0));
    let before = frame(&strip, 9).x;
    strip.bring_to_screen(1);
    assert_eq!(frame(&strip, 9).x, before + 1728.0);
    assert_eq!(frame(&strip, 1).x, 8.0, "the row stays");
    let mut none = Strip::new(panes()[0], 8.0);
    none.run_across(&panes(), 8.0);
    none.bring_to_screen(1);
    assert!(none.is_empty());
}

#[test]
fn rows_of_a_column_share_the_height_of_their_screen() {
    let mut strip = row();
    strip.focus(WindowId(3));
    strip.consume_or_expel(true);
    strip.bring_to_screen(1);
    strip.set_height(WindowId(2), 500.0);
    assert_eq!(frame(&strip, 2).h, 500.0);
    assert_eq!(frame(&strip, 3).h, 1144.0 - 508.0);
    strip.check().unwrap();
}

#[test]
fn a_pinned_window_leaves_the_rest_of_its_screen() {
    let mut strip = row();
    strip.focus(WindowId(1));
    strip.pin(WindowId(1));
    let pinned = frame(&strip, 1);
    assert_eq!(strip.pinned(), Some((WindowId(1), true)));
    for id in [2, 3, 2] {
        strip.focus(WindowId(id));
        strip.check().unwrap();
        assert_eq!(frame(&strip, 1), pinned, "it stays");
        assert!(frame(&strip, id).x > pinned.x + pinned.w);
    }
}

#[test]
fn what_stands_on_a_screen_leaves_with_its_dialogs() {
    let mut strip = row();
    strip.focus(WindowId(3));
    strip.float_new(WindowId(9), Some(WindowId(3)), (400.0, 300.0));
    strip.move_to(WindowId(9), 100.0, 100.0);
    let mut there = strip.part(1);
    assert_eq!(there.ids().map(|w| w.0).collect::<Vec<_>>(), [3, 9]);
    assert_eq!(strip.ids().map(|w| w.0).collect::<Vec<_>>(), [1, 2]);
    there.reframe(panes()[1], 8.0);
    strip.reframe(panes()[0], 8.0);
    there.check().unwrap();
    strip.check().unwrap();
    strip.join(there);
    assert_eq!(strip.windows(), 4);
}
