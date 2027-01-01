// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! All windows at once: every workspace of a screen, small, one below the
//! other, with the one in use in the middle, and beside them the windows that
//! were put away.
//!
//! It is one mark on the desk. Windows keep their place and their size; only
//! where they are drawn is another, so leaving it changes nothing.

use crate::{
    Desk, Line, Screen,
    desk::whole,
    motion::{FULL, between},
    ring,
};
use makiniri_layout::Rect;

/// How large everything is: the golden ratio, twice.
pub(crate) const SIZE: f64 = 0.381_966;
/// The space between two workspaces, as a share of the screen's height: the
/// golden ratio, five times.
const SPACE: f64 = 0.090_170;

/// How large everything is on the way to the overview.
fn size_at(far: i32) -> f64 {
    1.0 - (1.0 - SIZE) * f64::from(far) / f64::from(FULL)
}

/// Where `area` on a workspace is seen, when it is `steps` below the middle
/// one and everything is as large as `size`: as if a camera went away.
fn small(screen: &Screen, steps: f64, area: Rect, size: f64) -> [i32; 4] {
    let space = SPACE * (1.0 - size) / (1.0 - SIZE);
    let [left, top, wide, high] = screen.area.map(f64::from);
    let (middle, centre) = (left + wide / 2.0, top + high / 2.0);
    let lower = steps * high * (size + space);
    whole(Rect {
        x: middle + (area.x - middle) * size,
        y: centre + (area.y - centre) * size + lower,
        w: area.w * size,
        h: area.h * size,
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
        if open {
            self.only = None;
            self.aside.wanted = false;
        }
    }

    /// Whether windows are drawn small: in the overview, and on the way there
    /// and back.
    #[must_use]
    pub fn is_small(&self) -> bool {
        self.overview || self.far() > 0
    }

    /// How far the way to the overview is, of [`FULL`].
    pub(crate) fn far(&self) -> i32 {
        self.zoom.0.at(self.zoom.1)
    }

    /// The windows of screen `at` on the way to the overview or back; none
    /// when everything is where it stays.
    pub(crate) fn zoomed_on(&self, at: usize) -> Option<Vec<(u32, [i32; 4])>> {
        let screen = self.screens.get(at).filter(|_| self.zoom.0.moves(self.zoom.1))?;
        if self.only.is_none() {
            return Some(self.zoomed_overview(screen, at));
        }
        Some(self.zoomed_app(at))
    }

    fn zoomed_overview(&self, screen: &Screen, at: usize) -> Vec<(u32, [i32; 4])> {
        // Those that were put away come in from the right.
        let right = screen.area[0] + screen.area[2];
        let far = self.far();
        let mut all = self.camera(screen, at, far);
        all.extend(
            self.shelf_on(at)
                .into_iter()
                .map(|(id, to)| (id, between([right, to[1], to[2], to[3]], to, far))),
        );
        all
    }

    fn zoomed_app(&self, at: usize) -> Vec<(u32, [i32; 4])> {
        let shown = self.shown_on(at);
        let far = self.far();
        self.tiles_on(at)
            .into_iter()
            .map(|(id, to)| {
                let from = shown.iter().find(|(other, _)| *other == id).map_or(to, |(_, a)| *a);
                (id, between(from, to, far))
            })
            .collect()
    }

    /// Every window of screen `at` that is seen from so far. Those of a
    /// workspace where one would not be seen go into a row on the way.
    fn camera(&self, screen: &Screen, at: usize, far: i32) -> Vec<(u32, [i32; 4])> {
        let (middle, mut all) = (self.middle(at), Vec::new());
        for (place, windows) in self.windows_on(at) {
            let steps = steps(place, middle);
            let lower = steps * f64::from(screen.area[3]) * (SIZE + SPACE);
            if let Some(row) = self.row_of(screen, &windows, lower) {
                let from = windows.iter().map(|(_, rect)| small(screen, steps, *rect, 1.0));
                all.extend(from.zip(row).map(|(from, (id, to))| (id, between(from, to, far))));
            } else {
                let size = size_at(far);
                all.extend(
                    windows
                        .iter()
                        .map(|(id, rect)| (id.0, small(screen, steps, *rect, size))),
                );
            }
        }
        all.retain(|(_, area)| touch(*area, screen.area));
        all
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
        if self.only.is_some() {
            return self.tiles_on(at);
        }
        let mut all = self.camera(screen, at, FULL);
        all.extend(self.shelf_on(at));
        all
    }

    /// The workspaces of screen `at` in the overview: the number of each,
    /// and where it is seen.
    #[must_use]
    pub fn cards_on(&self, at: usize) -> Vec<(u64, [i32; 4])> {
        if !self.overview || self.only.is_some() {
            return Vec::new();
        }
        self.cards_at(at, FULL)
    }

    fn cards_at(&self, at: usize, far: i32) -> Vec<(u64, [i32; 4])> {
        let Some(screen) = self.screens.get(at) else {
            return Vec::new();
        };
        let key = self.home_key(at);
        let [x, y, w, h] = screen.area.map(f64::from);
        let spaces = self.layout.spaces().filter(|s| Some(s.key) == key);
        let card = |place| small(screen, steps(place, self.middle(at)), Rect { x, y, w, h }, size_at(far));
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
    /// workspace, as wide as its row of windows, with a line around the one
    /// in use.
    pub(crate) fn cards(&self) -> Vec<Line> {
        // A desk that nobody draws has no clock.
        let far = if self.zoom.0.moves(self.zoom.1) {
            self.far()
        } else {
            FULL
        };
        if self.only.is_some() {
            return self.dimmed(far);
        }
        let used = self.layout.spaces().find(|s| s.focused).map(|s| s.number);
        let all = self.screens.iter().enumerate().flat_map(|(at, screen)| {
            let windows = self.camera(screen, at, far);
            let card = move |(number, area)| (number, around(area, &windows));
            self.cards_at(at, far).into_iter().map(card)
        });
        all.flat_map(|(number, area)| ring::card(area, self.small_radius(), used == Some(number), self.look, far))
            .collect()
    }

    /// The radius of a window's corners as it is drawn now.
    pub(crate) fn small_radius(&self) -> i32 {
        let resting = !self.zoom.0.moves(self.zoom.1);
        let far = if resting && self.overview { FULL } else { self.far() };
        let size = size_at(far);
        #[allow(clippy::cast_possible_truncation)] // less than the radius
        let radius = (f64::from(self.look.radius) * size).round() as i32;
        radius
    }

    /// The place of the workspace that screen `at` shows.
    fn middle(&self, at: usize) -> usize {
        let key = self.home_key(at);
        let mut spaces = self.layout.spaces();
        spaces.find(|s| s.shown && Some(s.key) == key).map_or(0, |s| s.place)
    }
}

/// The card at `area`, wide enough for those of these windows that stand in
/// it, with the same room beside them as above them.
fn around([x, y, w, h]: [i32; 4], windows: &[(u32, [i32; 4])]) -> [i32; 4] {
    let inside = windows.iter().map(|(_, area)| *area);
    let inside = inside.filter(|[_, top, _, high]| (y..y + h).contains(&(top + high / 2)));
    let room = inside.clone().map(|[_, top, ..]| top - y).min().unwrap_or(0).max(0);
    let left = inside.clone().map(|[left, ..]| left - room).fold(x, i32::min);
    let right = inside
        .map(|[left, _, wide, _]| left + wide + room)
        .fold(x + w, i32::max);
    [left, y, right - left, h]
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
        assert_eq!(desk.cards_on(9), [], "no such screen");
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
    fn a_card_is_as_wide_as_its_row_of_windows() {
        let card = [500, 300, 700, 400];
        assert_eq!(super::around(card, &[]), card);
        assert_eq!(
            super::around(card, &[(1, [600, 320, 300, 360])]),
            card,
            "all of it is inside"
        );
        let row = [
            (1, [100, 320, 600, 360]),
            (2, [710, 320, 600, 360]),
            (3, [0, 800, 3000, 360]),
        ];
        assert_eq!(
            super::around(card, &row),
            [80, 300, 1250, 400],
            "the last one is on another card"
        );
        assert_eq!(super::around(card, &[(1, [400, 290, 300, 420])]), [400, 300, 800, 400]);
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
            ..crate::Look::default()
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
