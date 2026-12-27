// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rings around windows, and the clock of those that move.

use crate::{card::Card, draw::Piece, wm::Wm};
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

/// A line, and where its corner is.
type Placed = (Point<i32, Logical>, SolidColorBuffer);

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
        self.lines.retain(|id, _| all.iter().any(|(other, _)| other == id));
        for (id, lines) in all {
            let kept = self.lines.entry(id).or_default();
            kept.resize_with(lines.len(), Default::default);
            for ((place, buffer), ([x, y, w, h], colour)) in kept.iter_mut().zip(lines) {
                *place = (x, y).into();
                let [r, g, b] = colour.map(|c| f32::from(c) / 255.0);
                buffer.update((w, h), [r, g, b, 1.0]);
            }
        }
    }

    /// The ring of window `id` on the screen whose corner is `corner`.
    pub fn pieces(&self, id: u32, corner: Point<i32, Logical>, scale: Scale<f64>) -> impl Iterator<Item = Piece> {
        self.lines.get(&id).into_iter().flatten().map(move |(place, buffer)| {
            let at = (*place - corner).to_physical_precise_round(scale);
            SolidColorRenderElement::from_buffer(buffer, at, scale, 1.0, Kind::Unspecified).into()
        })
    }
}

impl Wm {
    /// Bring the rings up to date, and come back when the next one moves.
    /// Nothing runs while no ring moves or nobody can see one.
    pub fn turn_rings(&mut self) {
        if !self.dirty || self.locked.state.hides() {
            return;
        }
        let ms = u64::try_from(self.start.elapsed().as_millis()).unwrap_or(0);
        let (rings, next) = self.desk.rings(ms);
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
