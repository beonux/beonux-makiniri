// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A window that comes onto a screen does so with a small pop: from four
//! fifths of its size and clear to its full size and solid, a little past it
//! and back, around its own middle.
//!
//! It comes when it opens, when it returns from the dock, and when the row
//! brings it into sight. One that slides in waits until there is room for a
//! part of it, and is not seen before. One that goes from a screen to the
//! next one was there already. Only the drawing knows of this: a click and
//! the keyboard have the window at its place at once.

use crate::{Desk, desk::whole, motion::VIEW, ring::Line};
use makiniri_layout::Rect;

/// How large a window is when it begins to come.
const SMALL: f64 = 0.8;
/// How much of a window has room on the screens when it begins.
const ROOM: f64 = 0.22;
/// The points that bend the curve, as in CSS: `cubic-bezier(0.2, 1.36, 0.4, 1)`.
const BEND: [(f64, f64); 2] = [(0.2, 1.36), (0.4, 1.0)];

/// Whether a window is seen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Seen {
    /// It is beyond the edge, or there is too little room yet.
    #[default]
    Out,
    /// It comes, since then.
    Comes(u64),
    /// It is there.
    Whole,
}

impl Seen {
    /// What it is at `now`, with `room` of the window on the screens, and
    /// `goal` once it rests.
    pub(crate) fn next(self, now: u64, room: f64, goal: f64) -> Self {
        // One that will show only a little comes with that little.
        let enough = if goal > 0.0 { goal.min(ROOM) } else { ROOM };
        match self {
            Self::Out if room >= enough => Self::Comes(now),
            Self::Comes(since) if now.saturating_sub(since) >= VIEW => Self::Whole,
            Self::Out => Self::Out,
            _ if room <= 0.0 => Self::Out,
            _ => self,
        }
    }

    /// The same for who wants no movement.
    pub(crate) fn at_once(room: f64) -> Self {
        if room > 0.0 { Self::Whole } else { Self::Out }
    }
}

/// The curve after `at` of its time, from 0 to 1 and a little past it.
fn curve(at: f64) -> f64 {
    let bend = |t: f64, a: f64, b: f64| {
        let back = 1.0 - t;
        3.0 * back * back * t * a + 3.0 * back * t * t * b + t * t * t
    };
    let [(ax, ay), (bx, by)] = BEND;
    let (mut low, mut high) = (0.0, 1.0);
    // Half as much each time: after 20 it is right to a millionth.
    for _ in 0..20 {
        let t = f64::midpoint(low, high);
        if bend(t, ax, bx) < at { low = t } else { high = t }
    }
    bend(high, ay, by)
}

/// How much of `area` lies on `screens`, which do not overlap.
pub(crate) fn room(area: [i32; 4], screens: impl Iterator<Item = [i32; 4]>) -> f64 {
    let [x, y, w, h] = area.map(f64::from);
    let shared = |[left, top, wide, high]: [i32; 4]| {
        let (left, top) = (f64::from(left), f64::from(top));
        let across = (x + w).min(left + f64::from(wide)) - x.max(left);
        let down = (y + h).min(top + f64::from(high)) - y.max(top);
        across.max(0.0) * down.max(0.0)
    };
    screens.map(shared).sum::<f64>() / (w * h).max(1.0)
}

/// `area` made larger or smaller around its middle.
fn sized(area: [i32; 4], size: f64) -> [i32; 4] {
    let [x, y, w, h] = area.map(f64::from);
    whole(Rect {
        x: x + w * (1.0 - size) / 2.0,
        y: y + h * (1.0 - size) / 2.0,
        w: w * size,
        h: h * size,
    })
}

impl Desk {
    /// A window opened that has no picture yet: it is not seen, nor is what
    /// belongs to it, until [`Desk::has_picture`].
    pub fn waits_for_picture(&mut self, id: u32) {
        self.gliding.waits.insert(id);
    }

    /// The first picture of a window is there: it comes.
    pub fn has_picture(&mut self, id: u32) {
        if self.gliding.waits.remove(&id) {
            self.gliding.fresh.insert(id);
        }
    }

    /// How solid a window is drawn while it comes, from 0 to 1; none for one
    /// that is there.
    #[must_use]
    pub fn comes(&self, id: u32) -> Option<f64> {
        self.pop(id).map(|far| far.min(1.0))
    }

    #[allow(clippy::cast_precision_loss)] // less than a second
    fn pop(&self, id: u32) -> Option<f64> {
        let Some(Seen::Comes(since)) = self.gliding.seen(id).filter(|_| !self.is_small()) else {
            return None;
        };
        let gone = self.gliding.now.saturating_sub(since);
        (gone < VIEW).then(|| curve(gone as f64 / VIEW as f64))
    }

    /// The windows as large as they are drawn, without those that are not
    /// seen yet.
    pub(crate) fn popped(&self, mut all: Vec<(u32, [i32; 4])>) -> Vec<(u32, [i32; 4])> {
        all.retain(|(id, area)| !self.is_unseen(*id, *area));
        for (id, area) in &mut all {
            if let Some(far) = self.pop(*id) {
                *area = sized(*area, SMALL + (1.0 - SMALL) * far);
            }
        }
        all
    }

    /// Whether a window is left out although a part of it has room.
    fn is_unseen(&self, id: u32, area: [i32; 4]) -> bool {
        let out = || self.gliding.seen(id) == Some(Seen::Out) && !self.is_small();
        self.gliding.waits.contains(&id) || out() && room(area, self.screens.iter().map(|s| s.area)) > 0.0
    }

    /// The lines of a window, as clear as the window is.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // less than before
    pub(crate) fn clear(&self, id: u32, mut lines: Vec<Line>) -> Vec<Line> {
        if let Some(solid) = self.comes(id) {
            for line in &mut lines {
                line.colour[3] = (f64::from(line.colour[3]) * solid) as u8;
            }
        }
        lines
    }
}

#[cfg(test)]
#[path = "pop_tests.rs"]
mod tests;
