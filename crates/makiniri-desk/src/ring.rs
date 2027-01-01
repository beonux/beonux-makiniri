// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The ring around a window, which says how the work in it stands.
//!
//! It is made of rectangles and quarter circles, so that any host can draw
//! it at almost no cost. Each status has a form of its own, so that nobody has to tell
//! colours apart: a hairline, a light that travels, two lines, four
//! corners.

use crate::{Status, motion::FULL};

/// How windows look.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// The radius of a window's corners.
    pub radius: i32,
    /// Windows cast a shadow.
    pub shadow: bool,
    /// The colour behind the windows of a workspace in the overview: red,
    /// green and blue. None is the dark one of Beonux.
    pub card: Option<[u8; 3]>,
    /// The colour under everything, seen until the wallpaper is there. None
    /// is black.
    pub ground: Option<[u8; 3]>,
}

impl Look {
    /// Behind windows of a light look the accent is dark, and the line
    /// beside it white.
    pub(crate) fn ink(&self) -> Ink {
        let light = |[r, g, b]: [u8; 3]| u32::from(r) + u32::from(g) + u32::from(b) > 3 * 127;
        if self.card.is_some_and(light) {
            Ink::DAY
        } else {
            Ink::NIGHT
        }
    }
}

/// The accent, for the window in use, and the line beside it. One of the
/// two has a contrast of 3 to 1 or more to any picture behind them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ink {
    pub(crate) accent: [u8; 3],
    pub(crate) edge: [u8; 3],
}

impl Ink {
    /// For the dark look, and before a look is chosen.
    pub const NIGHT: Self = Self {
        accent: ACCENT,
        edge: EDGE,
    };
    /// For the light look.
    pub const DAY: Self = Self {
        accent: [0x39, 0x3D, 0x8F],
        edge: [0xFF, 0xFF, 0xFF],
    };

    /// A line in the accent, `wide` thick, around `area`, and the other one
    /// around it.
    fn lines(self, area: [i32; 4], radius: i32, wide: i32, beside: i32) -> Vec<Line> {
        let near = frame(area, radius, 0, wide, self.accent);
        [near, frame(area, radius, wide, beside, self.edge)].concat()
    }
}

/// A part of a ring, or a shadow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    /// Left, top, width and height. Nothing is drawn beyond it.
    pub area: [i32; 4],
    /// Red, green, blue and how much covers what is behind.
    pub colour: [u8; 4],
    /// What of `area` is drawn; none is all of it.
    pub form: Option<Form>,
}

/// A form with round corners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Form {
    /// The rectangle it comes from: left, top, width and height.
    pub frame: [i32; 4],
    /// The radius of its corners.
    pub radius: i32,
    /// How wide its line is; none for one that is filled.
    pub wide: Option<i32>,
    /// How far its edge fades to either side. 0 is a sharp one.
    pub soft: i32,
    /// Where it leans around its middle: the cosine and the sine of its
    /// angle, in thousandths. None stands straight.
    pub lean: Option<(i32, i32)>,
}

/// The number that the shadow of a window is drawn under, beside its own.
pub const SHADOWS: u32 = 1 << 29;

/// The shadow of a window: how far it fades, how much lower it is, and its
/// colour.
const SHADOW: (i32, i32, [u8; 4]) = (34, 13, [0x04, 0x04, 0x0C, 0x73]);

/// The shadow of a window at `area`.
#[must_use]
pub fn shadow([x, y, w, h]: [i32; 4], radius: i32) -> Line {
    let (soft, lower, colour) = SHADOW;
    let form = Form {
        frame: [x, y + lower, w, h],
        radius: radius + soft,
        wide: None,
        soft,
        lean: None,
    };
    Line {
        area: [x - soft, y + lower - soft, w + 2 * soft, h + 2 * soft],
        colour,
        form: Some(form),
    }
}

/// The colour behind the windows of a workspace in the overview, when none
/// is chosen, and how much it covers the picture behind it.
const CARD: ([u8; 3], u8) = ([0x0D, 0x0D, 0x18], 0xB3);

/// A workspace in the overview, the front first. `far` of [`FULL`] while the
/// overview opens.
pub(crate) fn card(area: [i32; 4], radius: i32, used: bool, look: Look, far: i32) -> Vec<Line> {
    let [r, g, b] = look.card.unwrap_or(CARD.0);
    let form = Form {
        frame: area,
        radius,
        wide: None,
        soft: 0,
        lean: None,
    };
    let fill = Line {
        area,
        colour: [r, g, b, u8::try_from(i32::from(CARD.1) * far / FULL).unwrap_or(0)],
        form: Some(form),
    };
    let mut lines = if used && far > FULL / 2 {
        look.ink().lines(area, radius, 1, 1)
    } else {
        Vec::new()
    };
    lines.push(fill);
    lines
}

/// The accent of Beonux in the dark look.
pub(crate) const ACCENT: [u8; 3] = [0xAC, 0xB2, 0xFF];
/// Amber, for a question.
const AMBER: [u8; 3] = [0xF2, 0xB4, 0x51];
/// Red, for an error.
const RED: [u8; 3] = [0xFF, 0x8D, 0x80];
/// Muted, for a window at rest.
const QUIET: [u8; 3] = [0x6B, 0x6E, 0x94];
/// What stands beside each colour but the dark accent.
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

/// The ring of a window at `area` whose corners have this radius, the front
/// first. `step` counts the steps of a moving one; none is for people who
/// want no movement.
#[must_use]
pub fn ring(area: [i32; 4], radius: i32, status: Status, focused: bool, step: Option<u32>, ink: Ink) -> Vec<Line> {
    let radius = radius.min(area[2] / 2).min(area[3] / 2).max(0);
    match status {
        Status::Idle if focused => ink.lines(area, radius, 2, 1),
        Status::Idle => frame(area, radius, 0, 1, QUIET),
        Status::Streaming => streaming_ring(area, radius, step, ink),
        Status::Error => [
            frame(area, radius, 0, 2, RED),
            frame(area, radius, 2, 2, EDGE),
            frame(area, radius, 4, 2, RED),
        ]
        .concat(),
        Status::AwaitingApproval => approval_ring(area, radius, step),
    }
}

fn streaming_ring(area: [i32; 4], radius: i32, step: Option<u32>, ink: Ink) -> Vec<Line> {
    let light = plain(light(area, radius, step.unwrap_or(0) % STEPS), ink.accent);
    [vec![light], ink.lines(area, radius, 1, 2)].concat()
}

fn approval_ring(area: [i32; 4], radius: i32, step: Option<u32>) -> Vec<Line> {
    let wide = if step.is_some_and(|s| s % 2 == 1) { 3 } else { 5 };
    [
        corners(area, radius, wide, AMBER),
        frame(area, radius, 0, 2, AMBER),
        frame(area, radius, 2, 4, EDGE),
    ]
    .concat()
}

/// The handle at the top of a window: a bar with round ends, in the accent
/// while the pointer is on it.
pub(crate) fn make_handle(area: [i32; 4], is_pointed: bool, ink: Ink) -> Line {
    let form = Form {
        frame: area,
        radius: area[3] / 2,
        wide: None,
        soft: 0,
        lean: None,
    };
    Line {
        form: Some(form),
        ..plain(area, if is_pointed { ink.accent } else { QUIET })
    }
}

fn plain(area: [i32; 4], [r, g, b]: [u8; 3]) -> Line {
    Line {
        area,
        colour: [r, g, b, 0xFF],
        form: None,
    }
}

/// A piece of a line, when corners leave room for one.
fn straight(area: [i32; 4], colour: [u8; 3]) -> Option<Line> {
    (area[2] > 0 && area[3] > 0).then(|| plain(area, colour))
}

/// The four sides of a frame `wide` thick, `off` away from `area`, and its
/// corners when they are round. They touch and do not overlap.
fn frame([x, y, w, h]: [i32; 4], radius: i32, off: i32, wide: i32, colour: [u8; 3]) -> Vec<Line> {
    let out = off + wide;
    let outer = [x - out, y - out, w + 2 * out, h + 2 * out];
    // Square corners belong to the upper and the lower side.
    let (cut, side) = if radius > 0 {
        (radius + out, radius + out)
    } else {
        (0, wide)
    };
    let mut all = frame_sides(outer, [x + w + off, y + h + off], cut, side, wide, colour);
    if radius > 0 {
        all.extend(arcs(outer, cut, wide, colour));
    }
    all
}

fn frame_sides(
    [left, top, across, down]: [i32; 4],
    [right_in, bot_in]: [i32; 2],
    cut: i32,
    side: i32,
    wide: i32,
    colour: [u8; 3],
) -> Vec<Line> {
    [
        [left + cut, top, across - 2 * cut, wide],
        [left + cut, bot_in, across - 2 * cut, wide],
        [left, top + side, wide, down - 2 * side],
        [right_in, top + side, wide, down - 2 * side],
    ]
    .into_iter()
    .filter_map(|s| straight(s, colour))
    .collect()
}

/// The four round corners of the frame whose outer edge is `frame`.
fn arcs(frame: [i32; 4], radius: i32, wide: i32, colour: [u8; 3]) -> impl Iterator<Item = Line> {
    let [x, y, w, h] = frame;
    let form = Form {
        frame,
        radius,
        wide: Some(wide),
        soft: 0,
        lean: None,
    };
    let ends = [
        (x, y),
        (x + w - radius, y),
        (x, y + h - radius),
        (x + w - radius, y + h - radius),
    ];
    ends.into_iter().map(move |(x, y)| Line {
        form: Some(form),
        ..plain([x, y, radius, radius], colour)
    })
}

/// Four corners, each side as long as 0.146 of the shorter side, which is
/// the golden ratio's 0.382 squared.
fn corners([x, y, w, h]: [i32; 4], radius: i32, wide: i32, colour: [u8; 3]) -> Vec<Line> {
    let cut = if radius > 0 { radius + wide } else { 0 };
    let long = (w.min(h) * 146 / 1000).max(cut);
    let mut all = corner_bars([x, y, w, h], cut, long, wide, colour);
    if cut > 0 {
        all.extend(arcs(
            [x - wide, y - wide, w + 2 * wide, h + 2 * wide],
            cut,
            wide,
            colour,
        ));
    }
    all
}

fn corner_bars([x, y, w, h]: [i32; 4], cut: i32, long: i32, wide: i32, colour: [u8; 3]) -> Vec<Line> {
    let span = long - cut;
    let mut rects = Vec::with_capacity(8);
    for flat in [x - wide + cut, x + w + wide - long] {
        rects.extend([y - wide, y + h].map(|top| [flat, top, span, wide]));
    }
    for tall in [y - wide + cut, y + h + wide - long] {
        rects.extend([x - wide, x + w].map(|left| [left, tall, wide, span]));
    }
    rects.into_iter().filter_map(|r| straight(r, colour)).collect()
}

/// The light on the upper side, between the corners, at place `step`.
fn light([x, y, w, _]: [i32; 4], radius: i32, step: u32) -> [i32; 4] {
    let (x, w) = (x + radius, w - 2 * radius);
    let at = |n: u32| i32::try_from(i64::from(w) * i64::from(n) / i64::from(STEPS)).unwrap_or(w);
    [x + at(step), y - 3, at(step + 1) - at(step), 3]
}

#[cfg(test)]
#[path = "ring_tests.rs"]
mod tests;
