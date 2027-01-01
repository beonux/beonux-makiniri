// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! A window that stays at one side while the columns scroll.
//!
//! **Data.** The pinned window is one of the strip's floating windows, and
//! the strip notes which one, its side, and the whole area. The columns
//! have the area less the window and the gap beside it, so no rule for
//! columns knows of it.
//!
//! **Invariants.** At most one window is pinned. It takes at most the
//! lesser golden share of the width, so the columns keep the greater one.
//! It is as tall as a column, and never lies over the columns' area.

use super::{
    Rect, Strip, WindowId,
    loose::{points, units},
};
use makiniri_rules::pin as rule;

/// The least width at which a pinned window is of use.
const LEAST: f64 = 144.0;

/// The window that stays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pin {
    window: WindowId,
    left: bool,
    /// The area of the strip with the window.
    whole: Rect,
}

/// The place of a window `wide` pinned in `whole`, and what is left for
/// the columns; none when either has no room. The numbers are the rules'.
fn split(whole: Rect, gap: f64, wide: f64, left: bool) -> Option<(Rect, Rect)> {
    let (edge, room, space) = (units(whole.x), units(whole.w), units(gap));
    let long = rule::length(units(wide), room);
    let spot = Rect {
        x: points(rule::start(long, edge, room, space, left)),
        y: whole.y + gap,
        w: points(long),
        h: whole.h - 2.0 * gap,
    };
    let columns = Rect {
        x: points(rule::rest(long, edge, space, left)),
        w: points(room - long - space),
        ..whole
    };
    let fits = spot.w >= LEAST && Strip::checked(columns, gap).is_ok();
    fits.then_some((spot, columns))
}

impl Strip {
    /// The area the strip fills, with its pinned window.
    #[must_use]
    pub fn viewport(&self) -> Rect {
        self.pin.map_or(self.viewport, |p| p.whole)
    }

    /// The window that stays, and whether it is at the left.
    #[must_use]
    pub fn pinned(&self) -> Option<(WindowId, bool)> {
        self.pin.map(|p| (p.window, p.left))
    }

    /// Pin `window`, or the one it is a dialog of, at the side it is
    /// nearer to; one pinned before goes back among the columns. Nothing
    /// changes when there is no room for both.
    pub fn pin(&mut self, window: WindowId) {
        let window = self.owner(window);
        let Some((pin, wide)) = self.pin_target(window) else {
            return;
        };
        self.unpin();
        if !self.floats(window) {
            self.toggle_floating(window);
        }
        self.place_pin(pin, wide);
        self.focus(window);
    }

    fn pin_target(&self, window: WindowId) -> Option<(Pin, f64)> {
        let (whole, gap) = (self.viewport(), self.gap);
        let (_, frame) = self.frames().into_iter().find(|(w, _)| *w == window)?;
        let left = frame.x + frame.w / 2.0 < whole.x + whole.w / 2.0;
        let can_pin = !self.pin.is_some_and(|p| p.window == window) && split(whole, gap, frame.w, left).is_some();
        can_pin.then_some((Pin { window, left, whole }, frame.w))
    }

    /// Put the pinned window back among the columns.
    pub fn unpin(&mut self) {
        if let Some(pin) = self.pin {
            self.toggle_floating(pin.window);
        }
    }

    /// Give the pinned window its place and the columns the rest.
    fn place_pin(&mut self, pin: Pin, wide: f64) {
        let places = split(pin.whole, self.gap, wide, pin.left);
        self.reframe_columns(places.map_or(pin.whole, |(_, columns)| columns));
        if let Some((spot, _)) = places {
            self.put_loose(pin.window, spot);
            self.pin = Some(pin);
        }
    }

    /// The strip has another area: the pinned window keeps its side and
    /// width. In an area too small for both, it only floats.
    pub(super) fn reframe_pin(&mut self, whole: Rect) {
        let wide = self.pin_width();
        if let Some(pin) = self.pin.take() {
            self.place_pin(Pin { whole, ..pin }, wide);
        } else {
            self.reframe_columns(whole);
        }
    }

    fn pin_width(&self) -> f64 {
        let mut wide = 0.0;
        self.each_loose(|window, r| {
            if self.is_pinned(window) {
                wide = r.w;
            }
        });
        wide
    }

    /// Whether `window` is the one that stays.
    #[must_use]
    pub fn is_pinned(&self, window: WindowId) -> bool {
        self.pin.is_some_and(|p| p.window == window)
    }

    /// The pinned window may have left: the columns then have all the area.
    pub(super) fn settle_pin(&mut self) {
        if let Some(pin) = self.pin.take_if(|p| !self.loose.iter().any(|l| l.window() == p.window)) {
            self.reframe_columns(pin.whole);
        }
    }

    /// The pinned window has its place, beside the columns.
    pub(super) fn check_pin(&self) -> Result<(), String> {
        let Some(pin) = self.pin else { return Ok(()) };
        let right = split(pin.whole, self.gap, self.pin_width(), pin.left)
            .is_some_and(|(_, columns)| columns == self.viewport && self.floats(pin.window));
        right
            .then_some(())
            .ok_or_else(|| format!("pinned window {} has no place", pin.window.0))
    }
}

#[cfg(test)]
#[path = "strip_pin_tests.rs"]
mod tests;
