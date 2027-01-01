// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A window that comes onto a screen does so with a subtle spring pop: from
//! four fifths of its size and clear, accelerating smoothly from rest to just
//! past its full size, rebounding lightly, and settling around its own middle.
//!
//! It comes when it opens, when it returns from the dock, and when the row
//! brings it into sight. One that slides in waits until there is room for a
//! part of it, and is not seen before. One that goes from a screen to the
//! next one was there already. Only the drawing knows of this: a click and
//! the keyboard have the window at its place at once.

use crate::{
    Desk,
    desk::whole,
    motion::{POP, UP},
    ring::Line,
};
use makiniri_layout::Rect;

/// How large a window is when it begins to come.
const SMALL: f64 = 0.8;
/// How much of a window has room on the screens when it begins.
const ROOM: f64 = 0.22;
/// Damping ratio of the arrival spring, the golden ratio turned over (`phi^-1`):
/// fluid acceleration from rest, a subtle ~1.69% overshoot at `WINDOW`, and a
/// whisper-light settle bounce to rest at `POP`.
const DAMPING: f64 = 0.618_034;
/// Share of the arrival time over which the window fades to full opacity (`phi^-3`).
const FADE: f64 = UP;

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
            Self::Comes(since) if now.saturating_sub(since) >= POP => Self::Whole,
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

/// The arrival spring after `at` of its time (0 to 1): starts from rest,
/// rises fluidly past 1 by a subtle fraction, rebounds lightly below 1, and
/// settles cleanly at 1.
fn curve(at: f64) -> f64 {
    let under = (1.0 - DAMPING * DAMPING).sqrt();
    let damped = 3.0 * std::f64::consts::PI - DAMPING.acos();
    let omega = damped / under;
    let (sin, cos) = (damped * at).sin_cos();
    1.0 - (-DAMPING * omega * at).exp() * (cos + (DAMPING / under) * sin)
}

/// Monotonic opacity over the arrival phase so the window is solid before
/// the overshoot and stays solid through the settle bounce.
fn fade(at: f64) -> f64 {
    let t = (at / FADE).min(1.0);
    t * t * (3.0 - 2.0 * t)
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
        self.pop_at(id).map(fade)
    }

    #[allow(clippy::cast_precision_loss)] // less than a second
    fn pop_at(&self, id: u32) -> Option<f64> {
        let Some(Seen::Comes(since)) = self.gliding.seen(id).filter(|_| !self.is_small()) else {
            return None;
        };
        let gone = self.gliding.now.saturating_sub(since);
        (gone < POP).then_some(gone as f64 / POP as f64)
    }

    fn pop(&self, id: u32) -> Option<f64> {
        self.pop_at(id).map(curve)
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
