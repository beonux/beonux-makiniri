// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The ring around a window, which says how the work in it stands.
//!
//! It is made of plain rectangles, so that any host can draw it at almost
//! no cost. Each status has a form of its own, so that nobody has to tell
//! colours apart: a hairline, a light that travels, two lines, four
//! corners.

use crate::Status;

/// A rectangle, `[x, y, width, height]`, and its colour, `[red, green, blue]`.
pub type Line = ([i32; 4], [u8; 3]);

/// The accent of Beonux.
const ACCENT: [u8; 3] = [0x9C, 0xA2, 0xFF];
/// Amber, for a question.
const AMBER: [u8; 3] = [0xF2, 0xB4, 0x51];
/// Red, for an error.
const RED: [u8; 3] = [0xFF, 0x8D, 0x80];
/// Muted, for a window at rest.
const QUIET: [u8; 3] = [0x6B, 0x6E, 0x94];
/// What stands beside each colour. One of the two has a contrast of 3 to 1
/// or more to any picture behind them.
const EDGE: [u8; 3] = [0, 0, 0];

/// How many places the travelling light has.
const STEPS: u32 = 13;

/// How long one step of a moving ring lasts, in milliseconds: none for one
/// that stands still. The host draws again only then.
#[must_use]
pub const fn step_ms(status: Status) -> Option<u32> {
    match status {
        Status::Idle | Status::Error => None,
        Status::Streaming => Some(233),
        Status::AwaitingApproval => Some(610),
    }
}

/// The ring of a window at `area`, the front first. `step` counts the
/// steps of a moving one; none is for people who want no movement.
#[must_use]
pub fn ring(area: [i32; 4], status: Status, focused: bool, step: Option<u32>) -> Vec<Line> {
    match status {
        Status::Idle if focused => lined(&frame(area, 0, 2), &frame(area, 2, 1), ACCENT),
        Status::Idle => paint(&frame(area, 0, 1), QUIET),
        Status::Streaming => {
            let mut all = paint(&[light(area, step.unwrap_or(0) % STEPS)], ACCENT);
            all.extend(lined(&frame(area, 0, 1), &frame(area, 1, 2), ACCENT));
            all
        }
        Status::Error => {
            let mut all = lined(&frame(area, 0, 2), &frame(area, 2, 2), RED);
            all.extend(paint(&frame(area, 4, 2), RED));
            all
        }
        Status::AwaitingApproval => {
            let wide = if step.is_some_and(|s| s % 2 == 1) { 3 } else { 5 };
            let mut all = paint(&corners(area, wide), AMBER);
            all.extend(lined(&frame(area, 0, 2), &frame(area, 2, 4), AMBER));
            all
        }
    }
}

fn paint(rects: &[[i32; 4]], colour: [u8; 3]) -> Vec<Line> {
    rects.iter().map(|r| (*r, colour)).collect()
}

fn lined(line: &[[i32; 4]], edge: &[[i32; 4]], colour: [u8; 3]) -> Vec<Line> {
    let mut all = paint(line, colour);
    all.extend(paint(edge, EDGE));
    all
}

/// The four sides of a frame `wide` thick, `off` away from `area`. They
/// touch and do not overlap.
fn frame([x, y, w, h]: [i32; 4], off: i32, wide: i32) -> [[i32; 4]; 4] {
    let (left, top) = (x - off - wide, y - off - wide);
    let (across, down) = (w + 2 * (off + wide), h + 2 * off);
    [
        [left, top, across, wide],
        [left, y + h + off, across, wide],
        [left, y - off, wide, down],
        [x + w + off, y - off, wide, down],
    ]
}

/// Four corners, each side as long as 0.146 of the shorter side, which is
/// the golden ratio's 0.382 squared.
fn corners([x, y, w, h]: [i32; 4], wide: i32) -> Vec<[i32; 4]> {
    let long = w.min(h) * 146 / 1000;
    let ends = |from: i32, size: i32| [(from - wide, from - wide), (from + size, from + size + wide - long)];
    let mut all = Vec::new();
    for (left, flat) in ends(x, w) {
        for (top, tall) in ends(y, h) {
            all.extend([[flat, top, long, wide], [left, tall, wide, long]]);
        }
    }
    all
}

/// The light on the upper side, at place `step`.
fn light([x, y, w, _]: [i32; 4], step: u32) -> [i32; 4] {
    let at = |n: u32| i32::try_from(i64::from(w) * i64::from(n) / i64::from(STEPS)).unwrap_or(w);
    [x + at(step), y - 3, at(step + 1) - at(step), 3]
}

#[cfg(test)]
mod tests {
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

    fn touches(a: [i32; 4], b: [i32; 4]) -> bool {
        a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
    }

    fn inside(r: [i32; 4], room: [i32; 4]) -> bool {
        r[0] >= room[0] && r[1] >= room[1] && r[0] + r[2] <= room[0] + room[2] && r[1] + r[3] <= room[1] + room[3]
    }

    #[test]
    fn a_ring_covers_no_window() {
        let [x, y, w, h] = AREA;
        let room = [x - ROOM, y - ROOM, w + 2 * ROOM, h + 2 * ROOM];
        for step in [None].into_iter().chain((0..=STEPS).map(Some)) {
            for (status, focused) in Status::ALL.into_iter().flat_map(|s| [(s, false), (s, true)]) {
                for (r, _) in ring(AREA, status, focused, step) {
                    assert!(r[2] > 0 && r[3] > 0, "{status:?} {r:?}");
                    assert!(!touches(r, AREA) && inside(r, room), "{status:?} {r:?}");
                }
            }
        }
    }

    /// For colours with contrasts a and b to what is behind them, a times b
    /// is at least their own contrast, so the better is its root or more.
    #[test]
    fn a_ring_is_seen_on_any_picture() {
        for colour in [ACCENT, AMBER, RED] {
            let own = (luminance(colour) + 0.05) / 0.05;
            assert!(own >= 9.0, "{colour:?} beside black: {own}");
        }
    }

    #[test]
    fn each_status_has_a_form_of_its_own() {
        for step in [None, Some(1)] {
            let forms = Status::ALL.map(|s| {
                let lines = ring(AREA, s, true, step);
                let seen = lines.into_iter().filter(|(_, c)| *c != EDGE);
                seen.map(|(r, _)| r).collect::<Vec<_>>()
            });
            for (at, form) in forms.iter().enumerate() {
                assert!(!forms[at + 1..].contains(form), "{:?}", Status::ALL[at]);
            }
        }
    }

    #[test]
    fn only_work_and_questions_move() {
        for status in Status::ALL {
            let still = ring(AREA, status, true, Some(0)) == ring(AREA, status, true, Some(1));
            assert_eq!(still, step_ms(status).is_none(), "{status:?}");
        }
    }

    #[test]
    fn the_light_goes_from_end_to_end() {
        let all: Vec<_> = (0..STEPS).map(|n| light(AREA, n)).collect();
        assert!(all.windows(2).all(|p| p[0][0] + p[0][2] == p[1][0]), "no hole");
        assert_eq!((all[0][0], all[12][0] + all[12][2]), (100, 710));
    }
}
