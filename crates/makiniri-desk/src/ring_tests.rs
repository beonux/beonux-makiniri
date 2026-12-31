// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

const AREA: [i32; 4] = [100, 100, 610, 377];

/// The most a ring may reach out, so that it stays in the gap of 13
/// between two windows, and those of two neighbours do not meet.
const ROOM: i32 = 6;

fn luminance(colour: [u8; 3]) -> f64 {
    let part = |c: u8| {
        let c = f64::from(c) / 255.0;
        // No colour here is so dark that the other formula applies.
        ((c + 0.055) / 1.055).powf(2.4)
    };
    0.2126 * part(colour[0]) + 0.7152 * part(colour[1]) + 0.0722 * part(colour[2])
}

/// Square corners, ours, and more than the window has room for.
const RADII: [i32; 3] = [0, 13, 999];

fn with(radius: i32, status: Status, focused: bool, step: Option<u32>) -> Vec<(i32, Line)> {
    let lines = ring(AREA, radius, status, focused, step, Ink::NIGHT).into_iter();
    lines.map(|line| (radius.min(AREA[3] / 2), line)).collect()
}

/// The arc has the middle of the window's corner, and is larger.
fn round_the_window(form: Form, radius: i32) {
    let off = AREA[0] - form.frame[0];
    assert_eq!(form.radius, radius + off);
    assert!(form.wide.is_some_and(|w| w <= off), "{form:?}");
    assert_eq!((form.frame[1], form.frame[2]), (AREA[1] - off, AREA[2] + 2 * off));
}

fn touches(a: [i32; 4], b: [i32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

fn inside(r: [i32; 4], room: [i32; 4]) -> bool {
    r[0] >= room[0] && r[1] >= room[1] && r[0] + r[2] <= room[0] + room[2] && r[1] + r[3] <= room[1] + room[3]
}

#[test]
fn a_ring_covers_no_window() {
    let room = [AREA[0] - ROOM, AREA[1] - ROOM, AREA[2] + 2 * ROOM, AREA[3] + 2 * ROOM];
    for step in [None].into_iter().chain((0..=STEPS).map(Some)) {
        for (status, focused) in Status::ALL.into_iter().flat_map(|s| [(s, false), (s, true)]) {
            for (radius, line) in RADII.into_iter().flat_map(|r| with(r, status, focused, step)) {
                let r = line.area;
                assert!(r[2] > 0 && r[3] > 0 && inside(r, room), "{status:?} {r:?}");
                match line.form {
                    None => assert!(!touches(r, AREA), "{status:?} {r:?}"),
                    Some(form) => round_the_window(form, radius),
                }
            }
        }
    }
}

/// For colours with contrasts a and b to what is behind them, a times b
/// is at least their own contrast, so the better is its root or more.
#[test]
fn a_ring_is_seen_on_any_picture() {
    let others = [AMBER, RED].map(|c| (c, EDGE));
    for (colour, edge) in [Ink::NIGHT, Ink::DAY]
        .map(|i| (i.accent, i.edge))
        .into_iter()
        .chain(others)
    {
        let [a, b] = [colour, edge].map(|c| if c == EDGE { 0.05 } else { luminance(c) + 0.05 });
        let own = a.max(b) / a.min(b);
        assert!(own >= 9.0, "{colour:?} beside {edge:?}: {own}");
    }
}

/// The shell writes the colour behind the overview for each look. The ring
/// follows it.
#[test]
fn the_ring_is_dark_in_the_light_look() {
    let ink = |card| {
        Look {
            card,
            ..Look::default()
        }
        .ink()
    };
    assert_eq!([None, Some([0x0D, 0x0D, 0x18])].map(ink), [Ink::NIGHT; 2]);
    assert_eq!(ink(Some([0xF2, 0xEC, 0xE3])), Ink::DAY);
    let mut desk = crate::desk::tests::desk(1);
    let ring_of = |desk: &crate::Desk| desk.rings(0).0[0].1[0].colour;
    assert_eq!(ring_of(&desk), [0xAC, 0xB2, 0xFF, 0xFF]);
    desk.set_look(Look {
        card: Some([0xF2, 0xEC, 0xE3]),
        ..Look::default()
    });
    assert_eq!(ring_of(&desk), [0x39, 0x3D, 0x8F, 0xFF]);
}

#[test]
fn each_status_has_a_form_of_its_own() {
    for step in [None, Some(1)] {
        let forms = Status::ALL.map(|s| {
            let lines = ring(AREA, 13, s, true, step, Ink::NIGHT);
            let seen = lines.into_iter().filter(|l| l.colour[..3] != EDGE);
            seen.map(|l| (l.area, l.form)).collect::<Vec<_>>()
        });
        for (at, form) in forms.iter().enumerate() {
            assert!(!forms[at + 1..].contains(form), "{:?}", Status::ALL[at]);
        }
    }
}

#[test]
fn only_work_and_questions_move() {
    for status in Status::ALL {
        let [first, second] = [0, 1].map(|n| ring(AREA, 13, status, true, Some(n), Ink::NIGHT));
        let still = first == second;
        assert_eq!(still, step_ms(status).is_none(), "{status:?}");
    }
}

#[test]
fn the_light_goes_from_end_to_end() {
    let all: Vec<_> = (0..STEPS).map(|n| light(AREA, 0, n)).collect();
    assert!(all.windows(2).all(|p| p[0][0] + p[0][2] == p[1][0]), "no hole");
    assert_eq!((all[0][0], all[12][0] + all[12][2]), (100, 710));
    let round = [light(AREA, 13, 0), light(AREA, 13, 12)];
    assert_eq!(
        (round[0][0], round[1][0] + round[1][2]),
        (113, 697),
        "between the corners"
    );
}

/// Every point of the way round lies on one side or on one corner.
#[test]
fn a_ring_has_no_hole() {
    for radius in RADII {
        let lines = ring(AREA, radius, Status::Idle, false, None, Ink::NIGHT);
        let top = lines.iter().filter(|l| l.area[1] == AREA[1] - 1);
        let mut across: Vec<(i32, i32)> = top.map(|l| (l.area[0], l.area[0] + l.area[2])).collect();
        across.sort_unstable();
        assert_eq!(
            (across[0].0, across.last().unwrap().1),
            (AREA[0] - 1, AREA[0] + AREA[2] + 1)
        );
        assert!(across.windows(2).all(|p| p[0].1 >= p[1].0), "{radius}: {across:?}");
    }
}

#[test]
fn a_shadow_falls_and_has_room_to_fade() {
    let Line { area, colour, form } = shadow(AREA, 13);
    let form = form.unwrap();
    assert_eq!(form.frame, [100, 113, 610, 377], "lower than the window, as large");
    assert_eq!(area, [100 - 34, 113 - 34, 610 + 68, 377 + 68]);
    assert_eq!((form.wide, form.soft, colour[3]), (None, 34, 0x73));
}
