// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::layout::Outline;
use crate::{Layout, Rect, Strip, Width, WindowId};

const AREA: Rect = Rect {
    x: 100.0,
    y: 34.0,
    w: 1200.0,
    h: 700.0,
};

/// The lesser golden share of 1200, in whole units.
const WIDE: f64 = 458.0 + 90.0 / 256.0;

/// Windows 1 to `n`, the last one focused.
fn with(n: u32) -> Layout {
    let mut l = Layout::new(Strip::new(AREA, 12.0));
    (1..=n).for_each(|id| l.open(WindowId(id), 0).unwrap());
    l
}

fn frame(l: &Layout, window: u32) -> [f64; 4] {
    l.check().unwrap();
    let r = l.current().frames().into_iter().find(|(w, _)| w.0 == window).unwrap().1;
    [r.x, r.y, r.w, r.h]
}

fn pinned(l: &Layout) -> Option<(u32, bool)> {
    l.check().unwrap();
    l.current().pinned().map(|(w, left)| (w.0, left))
}

#[test]
fn a_pinned_window_stays_and_the_columns_have_the_rest() {
    let mut l = with(4);
    let whole = l.current().viewport();
    l.focus(WindowId(1));
    l.current_mut().set_width(WindowId(1), Width::Fixed(300.0));
    l.current_mut().pin(WindowId(1));
    assert_eq!((pinned(&l), l.focused()), (Some((1, true)), Some(WindowId(1))));
    assert_eq!(l.current().viewport(), whole);
    assert!(l.is_pinned(WindowId(1)) && !l.is_pinned(WindowId(2)));
    let stays = [112.0, 46.0, 300.0, 676.0];
    for id in [2, 3, 4, 2] {
        l.focus(WindowId(id));
        assert_eq!(frame(&l, 1), stays);
        let [x, _, w, _] = frame(&l, id);
        assert!(x >= 424.0 && x + w <= 1288.0, "window {id} is beside it");
    }
    // It is not moved or sized as others are.
    l.current_mut().move_to(WindowId(1), 700.0, 100.0);
    l.current_mut().resize_to(WindowId(1), 700.0, 100.0);
    assert_eq!(frame(&l, 1), stays);
    l.current_mut().pin(WindowId(1));
    assert_eq!(frame(&l, 1), stays);
    l.current_mut().unpin();
    l.current_mut().unpin();
    assert_eq!((pinned(&l), l.current().len()), (None, 4));
    assert_eq!(l.current().viewport(), whole);
    l.current_mut().pin(WindowId(99));
    assert_eq!(pinned(&l), None);
}

#[test]
fn a_wide_window_takes_the_lesser_golden_share() {
    let mut l = with(2);
    l.current_mut().pin(WindowId(2));
    assert_eq!(pinned(&l), Some((2, false)));
    assert_eq!(frame(&l, 2), [1288.0 - WIDE, 46.0, WIDE, 676.0]);
    // Another one takes its place, and it goes back.
    l.current_mut().pin(WindowId(1));
    assert_eq!((pinned(&l), l.current().len()), (Some((1, true)), 1));
    assert_eq!(frame(&l, 1)[0], 112.0);
}

#[test]
fn a_dialog_pins_its_window() {
    let mut l = with(2);
    l.float(WindowId(3), Some(WindowId(2)), (300.0, 200.0), 0).unwrap();
    l.current_mut().pin(WindowId(3));
    assert_eq!(pinned(&l), Some((2, false)));
    assert_eq!(l.focused(), Some(WindowId(3)), "the program waits for it");
    // A window that floats can be pinned too.
    l.float(WindowId(4), None, (200.0, 200.0), 0).unwrap();
    l.current_mut().move_to(WindowId(4), 0.0, 0.0);
    l.current_mut().pin(WindowId(4));
    assert_eq!(pinned(&l), Some((4, true)));
    assert_eq!(frame(&l, 4), [112.0, 46.0, 200.0, 676.0]);
}

#[test]
fn the_columns_have_all_the_area_when_it_leaves() {
    let leaves: [fn(&mut Layout); 4] = [
        |l| l.close(WindowId(1)),
        |l| l.put_away(WindowId(1)),
        |l| l.move_to_workspace(false),
        |l| l.current_mut().toggle_floating(WindowId(1)),
    ];
    for leave in leaves {
        let mut l = with(2);
        l.current_mut().pin(WindowId(1));
        leave(&mut l);
        assert_eq!(pinned(&l), None);
        l.focus(WindowId(2));
        assert_eq!(l.current().viewport(), AREA);
        assert_eq!(l.current().viewport, AREA);
        l.bring_back(WindowId(1));
        assert_eq!(pinned(&l), None);
    }
}

#[test]
fn it_keeps_its_side_when_the_screen_changes() {
    let mut l = with(3);
    let key = l.keys().next().unwrap();
    l.current_mut().pin(WindowId(3));
    let area = Rect {
        x: 0.0,
        w: 1600.0,
        ..AREA
    };
    l.set_area(key, area, 10.0).unwrap();
    assert_eq!(frame(&l, 3), [1590.0 - WIDE, 44.0, WIDE, 680.0]);
    assert_eq!(l.current().viewport(), area);
    // Undo knows it.
    let mut outline = Outline::default();
    l.outline_into(&mut outline);
    assert_eq!(pinned(&Layout::from_outline(&outline)), Some((3, false)));
    // Too small for both: it only floats.
    let small = Rect { w: 40.0, ..AREA };
    l.set_area(key, small, 12.0).unwrap();
    assert_eq!(pinned(&l), None);
    assert_eq!(l.current().viewport(), small);
    l.current_mut().pin(WindowId(1));
    assert_eq!(pinned(&l), None, "no room");
}

#[test]
fn the_focus_goes_to_it_past_the_end_of_its_side() {
    let mut l = with(3);
    l.current_mut().pin(WindowId(1));
    l.focus(WindowId(3));
    let mut seen = Vec::new();
    for left in [true, true, true, false, false] {
        l.focus_column(left);
        seen.push(l.focused().unwrap().0);
    }
    assert_eq!(seen, [2, 1, 2, 3, 3]);
    // With a screen beside it, past the pinned window is that screen.
    let mut l = with(2);
    l.add_display(Strip::new(Rect { x: 2000.0, ..AREA }, 12.0)).unwrap();
    l.open(WindowId(9), 1).unwrap();
    l.focus(WindowId(2));
    l.current_mut().pin(WindowId(2));
    l.focus(WindowId(1));
    let mut seen = Vec::new();
    for left in [false, false, true] {
        l.focus_column(left);
        seen.push(l.focused().unwrap().0);
    }
    assert_eq!(seen, [2, 9, 2]);
}

#[test]
fn a_strip_that_lost_its_pinned_window_is_found_out() {
    let mut strip = Strip::new(AREA, 12.0);
    strip.open(WindowId(1));
    strip.open(WindowId(2));
    strip.pin(WindowId(1));
    strip.loose.clear();
    assert!(strip.check().unwrap_err().contains("pinned window 1"));
}
