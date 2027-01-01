// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rings around windows, and the clock of those that move.

use crate::{
    card::Card,
    draw::Piece,
    round::{Drawn, Kept, Shaders},
    wm::Wm,
};
use makiniri_desk::Line;
use smithay::{
    backend::renderer::element::{
        Kind,
        solid::{SolidColorBuffer, SolidColorRenderElement},
    },
    reexports::calloop::timer::{TimeoutAction, Timer},
    utils::{Logical, Point, Scale},
};
use std::{collections::BTreeMap, time::Duration};

/// A line as it was last drawn: a straight one, or one with a form.
#[derive(Default)]
struct Placed {
    at: Point<i32, Logical>,
    straight: Option<SolidColorBuffer>,
    round: Kept,
}

/// The rings as they are drawn now. A line that stays the same keeps its
/// buffer, and so costs nothing in the next picture.
#[derive(Default)]
pub struct Rings {
    lines: BTreeMap<u32, Vec<Placed>>,
    /// The clock runs.
    ticks: bool,
}

impl Rings {
    fn set(&mut self, all: Vec<(u32, Vec<Line>)>) {
        let mut previous = std::mem::take(&mut self.lines);
        for (id, lines) in all {
            let mut kept = previous.remove(&id).unwrap_or_default();
            kept.resize_with(lines.len(), Default::default);
            for (placed, line) in kept.iter_mut().zip(lines) {
                let [x, y, w, h] = line.area;
                placed.at = (x, y).into();
                if line.form.is_some() {
                    placed.straight = None;
                    placed.round.update(line);
                } else {
                    let colour = line.colour.map(|c| f32::from(c) / 255.0);
                    placed.straight.get_or_insert_default().update((w, h), colour);
                }
            }
            self.lines.insert(id, kept);
        }
    }

    /// The ring of window `id` on the screen whose corner is `corner`.
    pub fn pieces(
        &self,
        shaders: &Shaders,
        id: u32,
        corner: Point<i32, Logical>,
        scale: Scale<f64>,
    ) -> impl Iterator<Item = Piece> {
        self.lines.get(&id).into_iter().flatten().filter_map(move |line| {
            let at = (line.at - corner).to_physical_precise_round(scale);
            match &line.straight {
                Some(buffer) => {
                    Some(SolidColorRenderElement::from_buffer(buffer, at, scale, 1.0, Kind::Unspecified).into())
                }
                None => Drawn::new(shaders, &line.round, at, scale).map(Piece::from),
            }
        })
    }
}

/// What moves, and the beat it moves to.
#[derive(Default)]
pub struct Moves {
    /// Windows are on their way to a new place, or come.
    pub any: bool,
    /// When a screen could last have its next picture, in milliseconds since
    /// the start.
    pub beat: u64,
    /// How even their way was.
    pub times: crate::times::Times,
}

impl Wm {
    /// Milliseconds since the session began.
    pub fn since_start(&self) -> u64 {
        u64::try_from(self.start.elapsed().as_millis()).unwrap_or(0)
    }

    /// The time for what moves in the next picture: the beat of the screen,
    /// not the moment at which we come to draw. So each picture of a movement
    /// is as far from the last one as the screen has them. What begins to
    /// move, and a screen that says nothing, have the clock.
    pub fn picture_time(&self) -> u64 {
        const SILENT: u64 = 100;
        let now = self.since_start();
        let steady = self.moves.any && now.saturating_sub(self.moves.beat) < SILENT;
        if steady { self.moves.beat } else { now }
    }

    /// Bring the rings up to date, and come back when the next one moves.
    /// Nothing runs while no ring moves or nobody can see one.
    pub fn turn_rings(&mut self) {
        if self.locked.state.hides() {
            return;
        }
        let (mut rings, next) = self.desk.rings(self.since_start());
        rings.extend(self.desk.handles());
        self.rings.set(rings);
        let lit = self.card.as_ref().is_some_and(Card::lit);
        let Some(next) = next.filter(|_| lit && !self.rings.ticks) else {
            return;
        };
        let timer = Timer::from_duration(Duration::from_millis(next));
        let added = self.events.insert_source(timer, |_, (), wm| {
            wm.rings.ticks = false;
            wm.dirty = true;
            TimeoutAction::Drop
        });
        self.rings.ticks = added.is_ok();
    }
}
