// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
use crate::{
    Look, SHADOWS,
    desk::tests::{desk, told},
    motion::WINDOW,
};

/// Where a window is drawn on screen `at`.
fn drawn(desk: &Desk, at: usize, id: u32) -> Option<[i32; 4]> {
    desk.seen_on(at).into_iter().find(|(each, _)| *each == id).map(|w| w.1)
}

/// Open a window as a host does, and give it its first picture at 1000.
fn opened() -> (Desk, u32) {
    let mut desk = desk(1);
    desk.look = Look {
        shadow: true,
        ..Look::default()
    };
    desk.glide(0, false);
    let id = desk.open(told("new"), 0).unwrap();
    desk.waits_for_picture(id);
    desk.glide(900, false);
    (desk, id)
}

/// How solid the shadow of a window is.
fn shadow_of(desk: &Desk, id: u32) -> Option<u8> {
    let all = desk.rings(0).0;
    all.iter()
        .find(|(each, _)| *each == SHADOWS | id)
        .map(|(_, l)| l[0].colour[3])
}

#[test]
fn the_curve_begins_at_nothing_passes_the_end_a_little_and_ends_there() {
    let golden = f64::midpoint(1.0, 5.0_f64.sqrt());
    assert!((DAMPING - golden.powi(-1)).abs() < 1e-6);
    assert!((FADE - golden.powi(-3)).abs() < 1e-6);
    let all: Vec<_> = (0..=618).map(|t| curve(f64::from(t) / 618.0)).collect();
    assert!(all[0].abs() < 1e-6 && (all[618] - 1.0).abs() < 1e-6);
    assert!((all[1] - all[0]).abs() < 0.002, "starts fluidly from rest");
    let peak = all.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0;
    let largest = SMALL + (1.0 - SMALL) * all[peak];
    assert!((1.015..1.019).contains(&largest), "subtle overshoot: {largest}");
    let settle = SMALL + (1.0 - SMALL) * all[peak..].iter().copied().fold(f64::INFINITY, f64::min);
    assert!((0.997..1.0).contains(&settle), "subtle settle bounce: {settle}");
    assert!(all.windows(2).all(|two| (two[1] - two[0]).abs() < 0.015), "no jump");
    let opacity: Vec<_> = (0..=618).map(|t| fade(f64::from(t) / 618.0)).collect();
    assert!(opacity[0].abs() < 1e-6 && (opacity[618] - 1.0).abs() < 1e-6);
    assert!(opacity.windows(2).all(|two| two[1] >= two[0]), "opacity never dips");
}

#[test]
fn a_new_window_waits_for_its_picture_and_then_pops() {
    let (mut desk, id) = opened();
    assert_eq!((drawn(&desk, 0, id), shadow_of(&desk, id)), (None, None));
    desk.has_picture(id);
    assert!(desk.glide(1000, false));
    let full = desk.drawn_on(0).into_iter().find(|w| w.0 == id).unwrap().1;
    let small = drawn(&desk, 0, id).unwrap();
    assert!((small[2] - full[2] * 4 / 5).abs() <= 1, "{small:?} of {full:?}");
    assert!(
        (2 * small[0] + small[2] - 2 * full[0] - full[2]).abs() <= 2,
        "one middle"
    );
    assert!(desk.comes(id).unwrap() < 0.01 && shadow_of(&desk, id) == Some(0));
    assert!(desk.glide(1000 + WINDOW, false));
    assert!(drawn(&desk, 0, id).unwrap()[2] > full[2], "a little past it");
    assert!(!desk.glide(1000 + POP, false));
    assert_eq!((drawn(&desk, 0, id), desk.comes(id)), (Some(full), None));
    assert!(shadow_of(&desk, id) > Some(100));
}

#[test]
fn a_window_that_closes_before_its_picture_leaves_nothing() {
    let (mut desk, id) = opened();
    desk.close(id);
    desk.has_picture(id);
    assert!(desk.gliding.waits.is_empty() && desk.gliding.fresh.is_empty());
}

#[test]
fn a_window_that_slides_in_waits_for_room_and_then_pops() {
    let mut desk = desk(1);
    desk.open(told("two"), 0).unwrap();
    desk.open(told("three"), 0).unwrap();
    desk.glide(0, false);
    assert!(drawn(&desk, 0, 1).is_none_or(|a| a[0] + a[2] <= 0));
    desk.focus(1);
    let (mut came, mut popped) = (None, 0);
    for now in 1000..1000 + 2 * POP {
        desk.glide(now, false);
        let on = drawn(&desk, 0, 1).filter(|a| a[0] + a[2] > 0);
        came = came.or(on.map(|_| now));
        popped += u32::from(desk.comes(1).is_some());
    }
    let came = came.unwrap();
    assert!((1010..1200).contains(&came), "not at once: {came}");
    assert_eq!(u64::from(popped), POP);
    assert!(
        desk.comes(2).is_none() && desk.comes(3).is_none(),
        "those that stay do not"
    );
}

#[test]
fn a_window_that_goes_to_the_next_screen_does_not_pop() {
    let mut desk = desk(2);
    desk.focus(1);
    desk.glide(0, false);
    desk.command(&["move-to-display-right"]).unwrap();
    for now in 1000..1400 {
        desk.glide(now, false);
        assert!(desk.comes(1).is_none(), "{now}");
    }
}

#[test]
fn a_window_that_returns_from_the_dock_pops() {
    let mut desk = desk(1);
    desk.glide(0, false);
    desk.put_away(1);
    desk.glide(100, false);
    desk.focus(1);
    assert!(desk.glide(1000, false) && desk.comes(1).is_some());
}

#[test]
fn nothing_pops_for_who_wants_no_movement() {
    let (mut desk, id) = opened();
    desk.set_calm(true);
    desk.has_picture(id);
    assert!(!desk.glide(1000, false));
    assert_eq!((desk.comes(id), desk.seen_on(0)), (None, desk.drawn_on(0)));
}

#[test]
fn a_window_of_which_only_a_little_will_show_comes_with_that_little() {
    let out = Seen::Out;
    assert_eq!(out.next(5, 0.05, 0.1), Seen::Out);
    assert_eq!(out.next(5, 0.1, 0.1), Seen::Comes(5));
    assert_eq!(out.next(5, 0.1, 0.0), Seen::Out, "it only passes by");
    assert_eq!(Seen::Comes(5).next(6, 0.0, 0.0), Seen::Out);
    assert_eq!(
        Seen::Whole.next(6, 0.01, 0.0),
        Seen::Whole,
        "one that leaves stays whole"
    );
}

#[test]
fn spring_pop_sampled_at_60_and_120_hz_matches_curve_and_settles() {
    for hz in [60_u64, 120] {
        let (mut desk, id) = opened();
        desk.has_picture(id);
        assert!(desk.glide(1000, false));
        let full = desk.drawn_on(0).into_iter().find(|w| w.0 == id).unwrap().1;
        let frames = (POP * hz) / 1000 + 2;
        for frame in 0..=frames {
            let gone = (frame * 1000) / hz;
            desk.glide(1000 + gone, false);
            let actual = drawn(&desk, 0, id).unwrap();
            let expected = if gone >= POP {
                full
            } else {
                let at = f64::from(u32::try_from(gone).unwrap()) / f64::from(u32::try_from(POP).unwrap());
                sized(full, SMALL + (1.0 - SMALL) * curve(at))
            };
            assert_eq!(actual, expected, "{hz}Hz gone={gone}");
        }
        assert_eq!((drawn(&desk, 0, id), desk.comes(id)), (Some(full), None));
    }
}
