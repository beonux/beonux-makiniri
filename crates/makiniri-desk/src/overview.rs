// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! All windows at once: every workspace of a screen, small, one below the
//! other, with the one in use in the middle, and beside them the windows that
//! were put away.
//!
//! It is one mark on the desk. Windows keep their place and their size; only
//! where they are drawn is another, so leaving it changes nothing.

use crate::{Desk, Line, Screen, desk::whole, ring};
use makiniri_layout::Rect;

/// How large everything is: the golden ratio, twice.
pub(crate) const SIZE: f64 = 0.381_966;
/// The space between two workspaces, as a share of the screen's height: the
/// golden ratio, five times.
const SPACE: f64 = 0.090_170;

/// Where `area` on a workspace is seen, when it is `steps` below the middle one.
fn small(screen: &Screen, steps: f64, area: Rect) -> [i32; 4] {
    let [left, top, wide, high] = screen.area.map(f64::from);
    let (middle, centre) = (left + wide / 2.0, top + high / 2.0);
    let lower = steps * high * (SIZE + SPACE);
    whole(Rect {
        x: middle + (area.x - middle) * SIZE,
        y: centre + (area.y - centre) * SIZE + lower,
        w: area.w * SIZE,
        h: area.h * SIZE,
    })
}

pub(crate) fn touch([x, y, w, h]: [i32; 4], [left, top, wide, high]: [i32; 4]) -> bool {
    x < left + wide && left < x + w && y < top + high && top < y + h
}

fn holds([x, y, w, h]: [i32; 4], at: (i32, i32)) -> bool {
    (x..x + w).contains(&at.0) && (y..y + h).contains(&at.1)
}

/// How far the workspace at `place` is below the one at `middle`.
#[allow(clippy::cast_precision_loss)] // there are not that many
fn steps(place: usize, middle: usize) -> f64 {
    place as f64 - middle as f64
}

impl Desk {
    /// Show all windows, or the desk again.
    pub fn set_overview(&mut self, open: bool) {
        self.overview = open;
        self.marked = None;
    }

    /// Whether all windows are shown.
    #[must_use]
    pub fn in_overview(&self) -> bool {
        self.overview
    }

    /// Where each window is drawn on screen `at`, the front last: as
    /// [`Desk::shown_on`] has it, or small in the overview.
    #[must_use]
    pub fn drawn_on(&self, at: usize) -> Vec<(u32, [i32; 4])> {
        let Some(screen) = self.screens.get(at).filter(|_| self.overview) else {
            return self.shown_on(at);
        };
        let (middle, mut all) = (self.middle(at), Vec::new());
        self.layout.each_everywhere(|display, place, window, rect| {
            let area = small(screen, steps(place, middle), rect);
            if display == at && touch(area, screen.area) {
                all.push((window.0, area));
            }
        });
        all.extend(self.shelf_on(at));
        all
    }

    /// The workspaces of screen `at` in the overview: the number of each,
    /// and where it is seen.
    #[must_use]
    pub fn cards_on(&self, at: usize) -> Vec<(u64, [i32; 4])> {
        let Some(screen) = self.screens.get(at).filter(|_| self.overview) else {
            return Vec::new();
        };
        let key = self.layout.keys().nth(at);
        let [x, y, w, h] = screen.area.map(f64::from);
        let spaces = self.layout.spaces().filter(|s| Some(s.key) == key);
        let card = |place| small(screen, steps(place, self.middle(at)), Rect { x, y, w, h });
        spaces
            .map(|s| (s.number, card(s.place)))
            .filter(|(_, area)| touch(*area, screen.area))
            .collect()
    }

    /// A person points at a window or a workspace in the overview: it has
    /// the focus, and the desk is back. Beside them, only the desk is back.
    pub fn pick(&mut self, x: i32, y: i32) {
        let at = self.screen_at(x, y);
        let window = self.drawn_on(at).into_iter().rfind(|(_, area)| holds(*area, (x, y)));
        let card = self.cards_on(at).into_iter().find(|(_, area)| holds(*area, (x, y)));
        self.overview = false;
        if let Some((id, _)) = window {
            self.focus(id);
        } else if let Some((number, _)) = card {
            // It was there a moment ago.
            let _ = self.layout.go_to(number);
        }
    }

    /// What lies behind the windows of the overview: a card for each
    /// workspace, with a line around the one in use.
    pub(crate) fn cards(&self) -> Vec<Line> {
        let used = self.layout.spaces().find(|s| s.focused).map(|s| s.number);
        let all = (0..self.screens.len()).flat_map(|at| self.cards_on(at));
        all.flat_map(|(number, area)| ring::card(area, self.small_radius(), used == Some(number), self.look.card))
            .collect()
    }

    /// The radius of a window's corners as it is drawn now.
    pub(crate) fn small_radius(&self) -> i32 {
        let size = if self.overview { SIZE } else { 1.0 };
        #[allow(clippy::cast_possible_truncation)] // less than the radius
        let radius = (f64::from(self.look.radius) * size).round() as i32;
        radius
    }

    /// The place of the workspace that screen `at` shows.
    fn middle(&self, at: usize) -> usize {
        let key = self.layout.keys().nth(at);
        let mut spaces = self.layout.spaces();
        spaces.find(|s| s.shown && Some(s.key) == key).map_or(0, |s| s.place)
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        Look,
        desk::tests::{desk, told},
    };

    #[test]
    fn every_workspace_is_seen_and_the_desk_does_not_change() {
        let mut desk = desk(2);
        desk.open(told("b"), 0).unwrap();
        let before = desk.shown();
        assert_eq!(desk.drawn_on(0), desk.shown_on(0));
        assert_eq!(desk.cards_on(0), []);
        desk.set_overview(true);
        assert!(desk.in_overview());
        assert_eq!(desk.shown(), before, "their places stay");
        // 1920 x 1080 becomes 733 x 413, in the middle of the screen.
        let cards: Vec<_> = desk.cards_on(0).into_iter().map(|(_, area)| area).collect();
        assert_eq!(cards, [[593, 334, 734, 412], [593, 844, 734, 412]]);
        let small = desk.drawn_on(0);
        assert_eq!(small.len(), 2);
        assert!(
            small
                .iter()
                .all(|(_, [x, y, w, h])| { *x > 593 && x + w < 593 + 734 && *y > 334 && y + h < 334 + 412 })
        );
        assert_eq!(desk.drawn_on(1).len(), 1, "each screen has its own");
        assert_eq!(desk.drawn_on(7), []);
    }

    #[test]
    fn a_click_goes_there() {
        let mut desk = desk(1);
        desk.open(told("b"), 0).unwrap();
        let first = |desk: &crate::Desk| desk.state().workspaces[0].active;
        for (at, focus, up) in [((700, 540), 1, true), ((960, 1000), 0, false), ((10, 10), 0, false)] {
            desk.set_overview(true);
            desk.pick(at.0, at.1);
            assert!(!desk.in_overview());
            assert_eq!((desk.focused().unwrap_or(0), first(&desk)), (focus, up), "{at:?}");
        }
        desk.set_overview(true);
        assert!(desk.drawn_on(0).iter().all(|(_, a)| a[1] < 334), "now they are above");
        desk.open(told("c"), 0).unwrap();
        assert!(!desk.in_overview(), "a new window is to be seen");
    }

    #[test]
    fn cards_lie_behind_and_corners_are_small() {
        let mut desk = desk(1);
        desk.set_look(Look {
            radius: 13,
            shadow: true,
            card: None,
        });
        desk.set_overview(true);
        let (rings, _) = desk.rings(0);
        let (last, cards) = rings.last().unwrap();
        assert_eq!(*last, 0);
        let filled = cards.iter().filter(|l| l.form.is_some_and(|f| f.wide.is_none()));
        assert_eq!(filled.count(), 2, "one for each workspace, and no shadow");
        assert_eq!(cards[0].form, None, "a line around the first");
        assert_eq!(
            rings[0].1.iter().filter_map(|l| l.form).map(|f| f.radius).max(),
            Some(8)
        );
    }

    #[test]
    fn a_program_opens_it_and_steps_through_the_workspaces() {
        use makiniri_ipc::Action;
        let mut desk = desk(1);
        for (asked, open) in [(None, true), (None, false), (Some(true), true), (Some(false), false)] {
            assert_eq!(desk.act(&Action::Overview(asked)), Ok(None));
            assert_eq!((desk.in_overview(), desk.state().overview), (open, open));
        }
        desk.act(&Action::StepWorkspace { up: false }).unwrap();
        assert!(desk.state().workspaces[1].active);
        desk.act(&Action::StepWorkspace { up: true }).unwrap();
        assert!(desk.state().workspaces[0].active);
    }
}
