// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rim of a window, where a finger takes hold of it to give it another
//! size. A mouse finds the thin edge that a program draws. A finger needs
//! more: the space around the window, and its two lower corners.

use crate::Desk;

/// Half of what a finger needs.
const REACH: i32 = 22;

/// Which edges of a window: -1 is left or top, 1 right or bottom.
pub type Edges = (i32, i32);

/// The edges of this window that a finger here holds. `beside` is whether
/// the point is on no window.
fn held([left, top, wide, high]: [i32; 4], (x, y): (i32, i32), beside: bool) -> Option<Edges> {
    let (right, bottom) = (left + wide, top + high);
    let across = side_of(x, left, right);
    let at_bottom = (y - bottom).abs() <= REACH;
    if at_bottom && across != 0 {
        return Some((across, 1));
    }
    if !beside {
        return None;
    }
    beside_edges((x, y), (left, right), (top, bottom), across, at_bottom)
}

fn side_of(x: i32, low: i32, high: i32) -> i32 {
    let to_high = (x - high).abs() <= REACH;
    let to_low = (x - low).abs() <= REACH;
    i32::from(to_high) - i32::from(to_low && !to_high)
}

fn beside_edges(
    (x, y): (i32, i32),
    (left, right): (i32, i32),
    (top, bottom): (i32, i32),
    across: i32,
    at_bottom: bool,
) -> Option<Edges> {
    if across == 0 && at_bottom && (left..right).contains(&x) {
        Some((0, 1))
    } else if across != 0 && (top..bottom).contains(&y) {
        Some((across, 0))
    } else {
        None
    }
}

fn contains([left, top, wide, high]: [i32; 4], x: i32, y: i32) -> bool {
    (left..left + wide).contains(&x) && (top..top + high).contains(&y)
}

fn edge_distance([left, _, wide, _]: [i32; 4], x: i32) -> i32 {
    (x - left).abs().min((x - left - wide).abs())
}

impl Desk {
    /// The window whose rim is here, and which edges of it.
    #[must_use]
    pub fn rim_at(&self, x: i32, y: i32) -> Option<(u32, Edges)> {
        let at = self.screen_at(x, y);
        let screen = self.screens().get(at).filter(|_| !self.in_overview())?;
        let shown = self.shown_on(at);
        nearest_rim(&shown, screen.area, (x, y))
    }
}

fn nearest_rim(shown: &[(u32, [i32; 4])], screen_area: [i32; 4], (x, y): (i32, i32)) -> Option<(u32, Edges)> {
    let front = shown.iter().rev().find(|(_, area)| contains(*area, x, y));
    let mut near: Vec<_> = shown
        .iter()
        .filter(|(id, area)| *area != screen_area && front.is_none_or(|(f, _)| f == id))
        .collect();
    near.sort_by_key(|(_, area)| edge_distance(*area, x));
    near.into_iter()
        .find_map(|(id, area)| Some((*id, held(*area, (x, y), front.is_none())?)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::tests::{desk, told};

    #[test]
    fn between_two_windows_the_nearer_edge_counts() {
        let mut desk = desk(1);
        desk.open(told("app"), 0).unwrap();
        let shown = desk.shown_on(0);
        let [(first, [left, top, wide, _]), (second, next)] = [shown[0], shown[1]];
        assert_eq!(next[0], left + wide + 13, "side by side");
        let y = top + 100;
        assert_eq!(desk.rim_at(left + wide + 3, y), Some((first, (1, 0))));
        assert_eq!(desk.rim_at(left + wide + 10, y), Some((second, (-1, 0))));
        assert_eq!(desk.rim_at(next[0] + 5, y), None, "inside the second one");
        desk.set_overview(true);
        assert_eq!(desk.rim_at(left + wide + 3, y), None);
    }

    const WINDOW: [i32; 4] = [100, 50, 400, 300];

    #[test]
    fn a_finger_beside_a_window_holds_the_edge_there() {
        for (at, edges) in [
            ((79, 200), Some((-1, 0))),
            ((521, 200), Some((1, 0))),
            ((300, 371), Some((0, 1))),
            ((77, 200), None),
            ((300, 373), None),
            // Above it is its pill.
            ((300, 40), None),
            ((90, 40), None),
        ] {
            assert_eq!(held(WINDOW, at, true), edges, "{at:?}");
        }
    }

    #[test]
    fn inside_only_the_lower_corners_count() {
        for (at, edges) in [
            ((121, 329), Some((-1, 1))),
            ((479, 329), Some((1, 1))),
            ((300, 345), None),
            ((105, 200), None),
            ((105, 55), None),
        ] {
            assert_eq!(held(WINDOW, at, false), edges, "{at:?}");
        }
    }

    #[test]
    fn a_very_small_window_is_held_by_its_right_side() {
        assert_eq!(held([0, 0, 20, 20], (10, 20), false), Some((1, 1)));
    }
}
