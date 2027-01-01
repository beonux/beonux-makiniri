// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The bare desktop: the picture of the windows parts in four, and each part
//! leaves along one arm of the X in the name of Beonux. Its arms never touch,
//! and show in the gap for a moment.
//!
//! Windows keep their place and their size, as in the overview. A small piece
//! stays in each corner, so that nobody thinks they are gone.

use crate::{
    Desk, Form, Line,
    motion::{Door, FULL},
    ring::ACCENT,
};
use makiniri_rules::part::{half, way};

/// How much of the windows stays in each corner.
pub(crate) const STAYS: i32 = 21;
/// The number under which [`Desk::rings`] has the edges of the four parts.
pub const EDGES: u32 = u32::MAX;
/// And the one of the arms, which lie behind every window.
pub const ARMS: u32 = u32::MAX - 1;
/// How long the arms are seen, in milliseconds.
const SEEN: u64 = 610;
/// One arm in parts of 987 of the X's width: how far its middle is from the middle
/// of the X, across and down; half its length; half its thickness.
const ARM: [i32; 4] = [250, 272, 318, 85];
/// Where an arm points: the cosine and the sine of its angle, in thousandths.
const LEAN: (i32, i32) = (678, 735);

/// One of the four parts of a screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    /// What of the screen it covers now: left, top, width and height.
    pub area: [i32; 4],
    /// How far it has gone from its place.
    pub by: (i32, i32),
}

/// The four parts of a screen, `at` of [`FULL`] on their way.
fn parts(screen: [i32; 4], at: i32) -> [Part; 4] {
    [
        one_part(screen, at, false, false),
        one_part(screen, at, true, false),
        one_part(screen, at, false, true),
        one_part(screen, at, true, true),
    ]
}

fn one_part([x, y, w, h]: [i32; 4], at: i32, right: bool, below: bool) -> Part {
    let (left, top) = (half(w), half(h));
    let wide = if right { w - left } else { left };
    let high = if below { h - top } else { top };
    let dx = signed_way(wide, at, right);
    let dy = signed_way(high, at, below);
    let cx = x + if right { left } else { 0 };
    let cy = y + if below { top } else { 0 };
    Part {
        area: [cx + dx, cy + dy, wide, high],
        by: (dx, dy),
    }
}

fn signed_way(size: i32, at: i32, positive: bool) -> i32 {
    way(size, STAYS, at) * if positive { 1 } else { -1 }
}

/// How strong the arms are after so many milliseconds, of 255, and how wide
/// the X is, in thousandths of its last width.
fn glow(gone: u64) -> Option<(u8, i32)> {
    let gone = i32::try_from(gone).ok().filter(|_| gone < SEEN)?;
    let (rises, all) = (233, 610);
    let part = if gone < rises {
        gone * 191 / rises
    } else {
        (all - gone) * 191 / (all - rises)
    };
    Some((u8::try_from(part).unwrap_or(u8::MAX), 321 + 679 * gone / all))
}

fn accent(cover: u8) -> [u8; 4] {
    let [red, green, blue] = ACCENT;
    [red, green, blue, cover]
}

/// The four arms in the middle of a screen, `size` thousandths large.
fn arms([x, y, w, h]: [i32; 4], size: i32, cover: u8) -> Vec<Line> {
    // Each step stays far below what an i32 holds, for any screen.
    let wide = w * 382 / 1000 * size / 1000;
    let of = |n: i32| wide * n / 987;
    let [across, down, long, thick] = ARM.map(of);
    let arm = |(right, below): (i32, i32)| {
        let middle = (x + w / 2 + right * across, y + h / 2 + below * down);
        let half = long * LEAN.1 / 1000 + thick;
        Line {
            area: [middle.0 - half, middle.1 - half, 2 * half, 2 * half],
            colour: accent(cover),
            form: Some(Form {
                frame: [middle.0 - long, middle.1 - thick, 2 * long, 2 * thick],
                radius: thick,
                wide: None,
                soft: 0,
                lean: Some((LEAN.0, LEAN.1 * right * below)),
            }),
        }
    };
    [(-1, -1), (1, -1), (-1, 1), (1, 1)].map(arm).to_vec()
}

/// A line around what stays of a part; it comes at the end of the way.
fn edge(part: Part, at: i32) -> Option<Line> {
    let late = (at - FULL * 3 / 4).max(0) * 4;
    let cover = u8::try_from(late * 255 / FULL).ok().filter(|c| *c > 0)?;
    Some(Line {
        area: part.area,
        colour: accent(cover),
        form: Some(Form {
            frame: part.area,
            radius: 13,
            wide: Some(2),
            soft: 0,
            lean: None,
        }),
    })
}

/// Whether the windows are aside, and how far.
#[derive(Clone, Debug, Default)]
pub(crate) struct Aside {
    pub(crate) wanted: bool,
    pub(crate) door: Door,
    now: u64,
    /// The arms are not to be seen on this way.
    calm: bool,
}

impl Aside {
    /// Look where the parts are at `now`. Whether they or the arms move.
    pub(crate) fn glide(&mut self, now: u64, at_once: bool) -> bool {
        // Each new way decides for itself; a hand that takes hold ends it.
        let same_side = self.wanted == self.door.open;
        self.calm = at_once || (self.calm && same_side);
        self.door.turn(self.wanted, now, at_once);
        self.now = now;
        self.door.moves(now) || self.glow().is_some()
    }

    fn at(&self) -> i32 {
        self.door.at(self.now)
    }

    fn glow(&self) -> Option<(u8, i32)> {
        glow(self.door.gone(self.now)).filter(|_| self.wanted && !self.calm && self.at() > 0)
    }
}

impl Desk {
    /// Move the windows aside, so that the desktop is seen, or back.
    pub fn set_aside(&mut self, aside: bool) {
        self.aside.wanted = aside;
        if aside {
            self.set_overview(false);
        }
    }

    /// One step from the desktop to the windows and on to all of them, or back.
    pub(crate) fn step_view(&mut self, up: bool) {
        match (up, self.is_aside(), self.in_overview()) {
            (true, true, _) => self.set_aside(false),
            (true, false, _) => self.set_overview(true),
            (false, _, true) => self.set_overview(false),
            (false, _, false) => self.set_aside(true),
        }
    }

    /// Whether the windows are aside: a click goes to the desktop.
    #[must_use]
    pub fn is_aside(&self) -> bool {
        self.aside.wanted
    }

    /// The four parts of screen `at`, when the windows are not whole.
    #[must_use]
    pub fn parts_on(&self, at: usize) -> Option<[Part; 4]> {
        let far = self.aside.at();
        let screen = self.screens.get(at).filter(|_| far > 0)?;
        Some(parts(screen.area, far))
    }

    /// Whether this is what stays of the windows in a corner.
    #[must_use]
    pub fn is_piece(&self, x: i32, y: i32) -> bool {
        let at = self.screen_at(x, y);
        let holds = |[l, t, w, h]: [i32; 4]| (l..l + w).contains(&x) && (t..t + h).contains(&y);
        let area = self.screens.get(at).map(|s| s.area);
        self.is_aside() && area.is_some_and(|area| parts(area, FULL).iter().any(|p| holds(p.area)))
    }

    /// The edges of the parts and the arms of the X, for the host to draw.
    pub(crate) fn part_lines(&self) -> Vec<(u32, Vec<Line>)> {
        let far = self.aside.at();
        if far == 0 {
            return Vec::new();
        }
        let areas = self.screens.iter().map(|s| s.area);
        let edges = areas.clone().flat_map(|a| parts(a, far)).filter_map(|p| edge(p, far));
        let glow = self.aside.glow();
        let arms = areas
            .filter_map(|a| glow.map(|(cover, size)| arms(a, size, cover)))
            .flatten();
        vec![(EDGES, edges.collect()), (ARMS, arms.collect())]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::tests::{desk, told};

    const SCREEN: [i32; 4] = [100, 0, 1921, 1080];

    #[test]
    fn four_parts_make_the_screen_and_leave_to_the_corners() {
        let whole = parts(SCREEN, 0).map(|p| p.area);
        assert_eq!(
            whole,
            [
                [100, 0, 960, 540],
                [1060, 0, 961, 540],
                [100, 540, 960, 540],
                [1060, 540, 961, 540]
            ]
        );
        let gone = parts(SCREEN, FULL);
        assert_eq!(gone.map(|p| p.by), [(-939, -519), (940, -519), (-939, 519), (940, 519)]);
        for part in gone {
            let [x, y, w, h] = part.area;
            let across = (x + w).min(2021) - x.max(100);
            let down = (y + h).min(1080) - y.max(0);
            assert_eq!((across, down), (STAYS, STAYS));
        }
        // A screen smaller than what stays keeps its windows.
        assert_eq!(parts([0, 0, 30, 30], FULL)[0].by, (0, 0));
    }

    #[test]
    fn the_arms_never_touch_and_go() {
        assert_eq!((glow(0), glow(SEEN), glow(u64::MAX)), (Some((0, 321)), None, None));
        assert_eq!(glow(233).map(|g| g.0), Some(191));
        assert!((0..SEEN).all(|t| glow(t).is_some_and(|(cover, size)| cover <= 191 && size <= 1000)));
        // Seen from the middle, an arm begins farther away than it is thick.
        let [across, down, long, thick] = ARM.map(f64::from);
        let begins = across.hypot(down) - long + thick;
        assert!(begins * 0.7 > thick, "{begins}");
        let all = arms(SCREEN, 1000, 9);
        assert_eq!(all.len(), 4);
        let leans: Vec<_> = all.iter().filter_map(|l| l.form).map(|form| form.lean).collect();
        assert_eq!(leans, [(678, 735), (678, -735), (678, -735), (678, 735)].map(Some));
    }

    #[test]
    fn the_windows_go_and_come_back() {
        let mut desk = desk(2);
        let at_rest = desk.shown();
        assert_eq!((desk.parts_on(0), desk.is_piece(0, 0)), (None, false));
        desk.set_aside(true);
        assert!(desk.glide(1000, false));
        assert!(desk.glide(1100, false));
        let far = desk.parts_on(1).unwrap()[3].by.0;
        assert!(far > 0 && desk.parts_on(9).is_none());
        let named: Vec<_> = desk.rings(1100).0.iter().map(|(id, l)| (*id, l.len())).collect();
        assert!(named.contains(&(ARMS, 8)), "{named:?}");
        assert!(desk.glide(1500, false), "the arms still go");
        assert!(!desk.glide(1610, false));
        let named: Vec<_> = desk.rings(1610).0.iter().map(|(id, l)| (*id, l.len())).collect();
        assert!(named.contains(&(EDGES, 8)) && named.contains(&(ARMS, 0)), "{named:?}");
        assert!(desk.is_piece(0, 0) && !desk.is_piece(400, 400));
        assert_eq!(desk.shown(), at_rest, "their places stay");
        desk.set_aside(false);
        assert!(desk.glide(2000, false) && !desk.glide(2382, false));
        assert_eq!(desk.parts_on(0), None);
    }

    #[test]
    fn what_needs_a_window_brings_them_back() {
        let mut desk = desk(1);
        let first = desk.focused().unwrap();
        let ways: [&dyn Fn(&mut Desk); 5] = [
            &|d| d.focus(first),
            &|d| d.set_overview(true),
            &|d| drop(d.open(told("b"), 0)),
            &|d| drop(d.command(&["focus-left"])),
            &|d| d.steer(crate::Way::Leave),
        ];
        for (n, way) in ways.iter().enumerate() {
            desk.set_aside(true);
            assert!(desk.is_aside() && !desk.in_overview());
            way(&mut desk);
            assert!(!desk.is_aside(), "{n}");
        }
    }

    #[test]
    fn each_step_goes_between_the_desktop_and_all_windows() {
        let mut desk = desk(1);
        let mut step = |up| {
            desk.act(&makiniri_ipc::Action::StepView { up }).unwrap();
            (desk.is_aside(), desk.in_overview())
        };
        let (desktop, windows, all) = ((true, false), (false, false), (false, true));
        assert_eq!(
            [true, true, false, false, false].map(&mut step),
            [all, all, windows, desktop, desktop]
        );
        assert_eq!([true, true].map(&mut step), [windows, all]);
        for shown in [true, false] {
            desk.act(&makiniri_ipc::Action::ShowDesktop).unwrap();
            assert_eq!((desk.is_aside(), desk.in_overview()), (shown, false));
        }
    }

    #[test]
    fn without_movement_they_are_there_at_once() {
        let mut desk = desk(1);
        desk.set_calm(true);
        desk.set_aside(true);
        assert!(!desk.glide(5, false));
        assert_eq!(desk.parts_on(0).unwrap()[0].by, (-939, -519));
    }
}
