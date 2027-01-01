// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the camera goes when the focus moves: the least distance that
//! shows the focused column, unless niri's `center-focused-column` or
//! `always-center-single-column` says to centre it.

use super::Strip;

/// niri's `center-focused-column`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Focused {
    /// Move the view the least distance (niri's default).
    #[default]
    Never,
    /// Keep the focused column in the middle.
    Always,
    /// Centre a column that cannot show beside the one focused before.
    OnOverflow,
}

/// niri's centring options, which every workspace of a layout shares.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Centre {
    /// `center-focused-column`.
    pub focused: Focused,
    /// `always-center-single-column`.
    pub single: bool,
}

impl Strip {
    /// Take on `centre` and place the view by it now.
    pub(crate) fn recentre(&mut self, centre: Centre) {
        self.centre = centre;
        self.reveal_focus();
    }

    /// Take on `centre` for the next move, leaving the view where it is.
    pub(crate) fn keep_centre(&mut self, centre: Centre) {
        self.centre = centre;
    }

    /// An empty strip on the same display, centred the same way.
    pub(crate) fn empty_like(&self) -> Self {
        let mut strip = Self::new(self.viewport(), self.gap);
        strip.centre = self.centre;
        strip.panes.clone_from(&self.panes);
        strip
    }

    /// Move the camera the least distance that shows the focused column,
    /// with its gaps; centre it when it is wider than the viewport, or
    /// when the centring options say to.
    pub(super) fn reveal_focus(&mut self) {
        self.place_view();
        self.uncover();
    }

    /// The place on the strip that is at the left edge of the screen.
    #[must_use]
    pub fn view(&self) -> f64 {
        self.view_x
    }

    /// Show the strip from this place on, and the focused column in any case.
    pub fn show_from(&mut self, view: f64) {
        self.view_x = view;
        self.reveal_focus();
    }

    fn place_view(&mut self) {
        let previous = std::mem::replace(&mut self.shown, self.focus);
        let Some((left, right)) = self.span(self.focus) else {
            self.view_x = 0.0;
            return;
        };
        let centred = self.centres(left, right, previous);
        if self.crosses() {
            self.place_across((left, right), previous, centred);
        } else {
            self.scroll_to(left, right, centred);
        }
    }

    /// The least scroll that shows a column whole, or the one that has it in
    /// the middle.
    fn scroll_to(&mut self, left: f64, right: f64, centred: bool) {
        if right - left > self.viewport.w || centred {
            self.view_x = left + (right - left - self.viewport.w) / 2.0;
        } else {
            self.view_x = self.view_x.max(right - self.viewport.w).min(left);
        }
    }

    /// Column `at`'s left and right edges on the strip, gaps included.
    pub(super) fn span(&self, at: usize) -> Option<(f64, f64)> {
        let column = self.columns.get(at)?;
        let (base, room) = self.width_basis();
        let gap = self.gap;
        let start: f64 = self.columns[..at]
            .iter()
            .map(|c| super::frames::width_of(base, room, gap, c) + gap)
            .sum();
        Some((
            start,
            start + super::frames::width_of(base, room, gap, column) + 2.0 * gap,
        ))
    }

    fn centres(&self, left: f64, right: f64, previous: usize) -> bool {
        let single = self.centre.single && self.columns.len() == 1;
        single
            || match self.centre.focused {
                Focused::Never => false,
                Focused::Always => true,
                Focused::OnOverflow => {
                    previous != self.focus
                        && self
                            .span(previous)
                            .is_some_and(|(l, r)| right.max(r) - left.min(l) > self.base())
                }
            }
    }
}
