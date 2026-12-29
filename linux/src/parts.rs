// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The windows in four parts on their way to the corners, and the corners
//! that the pointer rests in.
//!
//! A part is the same picture as before, drawn from its new place and cut to
//! what it covers. No picture is kept in between, so it needs no memory.

use crate::{
    draw::Piece,
    round::{Drawn, Rounded},
    wm::Wm,
};
use makiniri_desk::Part;
use smithay::{
    backend::renderer::{
        element::{
            NamespacedElement, solid::SolidColorRenderElement, surface::WaylandSurfaceRenderElement,
            utils::CropRenderElement,
        },
        gles::GlesRenderer,
    },
    output::Output,
    reexports::calloop::{
        RegistrationToken,
        timer::{TimeoutAction, Timer},
    },
    utils::{Logical, Point, Rectangle, Scale},
};
use std::time::Duration;

/// How long the pointer rests in a corner before it does something, so that
/// nobody opens anything on the way past it.
const REST: Duration = Duration::from_millis(144);

smithay::backend::renderer::element::render_elements! {
    /// What a part is cut from.
    pub Shard<=GlesRenderer>;
    /// What a program drew.
    Surface=WaylandSurfaceRenderElement<GlesRenderer>,
    /// A straight line of a ring.
    Line=SolidColorRenderElement,
    /// A round one, or a shadow.
    Form=Drawn,
    /// A window without its corners.
    Rounded=Rounded,
}

/// A shard that was cut. The same window is in more than one part, so each
/// part has a name of its own.
pub type Cut = NamespacedElement<CropRenderElement<Shard>>;

/// These pieces, cut to what part `n` covers on the screen at `corner`.
pub fn cut(
    pieces: Vec<Piece>,
    (number, part): (usize, Part),
    corner: Point<i32, Logical>,
    scale: Scale<f64>,
) -> impl Iterator<Item = Piece> {
    let [x, y, w, h] = part.area;
    let area = Rectangle::new(Point::<i32, Logical>::from((x, y)) - corner, (w, h).into());
    let area = area.to_physical_precise_round(scale);
    pieces.into_iter().filter_map(move |piece| {
        let shard = match piece {
            Piece::Surface(it) => Shard::Surface(it),
            Piece::Line(it) => Shard::Line(it),
            Piece::Form(it) => Shard::Form(it),
            Piece::Rounded(it) => Shard::Rounded(it),
            // Four soft pictures for a window on its way are not worth it.
            Piece::Frost(_) => return None,
            other => return Some(other),
        };
        let cut = CropRenderElement::from_element(shard, scale, area)?;
        Some(Piece::Cut(NamespacedElement::new(cut, number + 1)))
    })
}

/// The corner that the pointer is in, and whether it did its work.
#[derive(Default)]
pub struct Resting {
    corner: Option<(usize, usize)>,
    clock: Option<RegistrationToken>,
}

impl Wm {
    /// The four parts of this screen, when its windows are not whole.
    pub fn parts_on(&self, output: &Output) -> Option<[Part; 4]> {
        let name = output.name();
        let at = self.desk.screens().iter().position(|s| s.name == name)?;
        self.desk.parts_on(at)
    }

    /// The pointer moved: a corner waits a moment, and does its work once
    /// until the pointer has left it.
    pub fn near_corner(&mut self, at: Point<f64, Logical>) {
        #[allow(clippy::cast_possible_truncation)] // a screen's units fit an i32
        let at = (at.x as i32, at.y as i32);
        let screen = self.desk.screen_at(at.0, at.1);
        let busy = self.locked.state.hides() || self.drag.is_some();
        let area = self.desk.screens().get(screen).map(|s| s.area).filter(|_| !busy);
        let corner = area.and_then(|area| self.setup.corners.at(area, at));
        let corner = corner.map(|(n, _)| (screen, n));
        if corner == self.clocks.resting.corner {
            return;
        }
        self.clocks.resting.corner = corner;
        if let Some(clock) = self.clocks.resting.clock.take() {
            self.events.remove(clock);
        }
        if corner.is_some() {
            let timer = Timer::from_duration(REST);
            let added = self.events.insert_source(timer, move |_, (), wm| {
                wm.clocks.resting.clock = None;
                wm.use_corner(at);
                TimeoutAction::Drop
            });
            self.clocks.resting.clock = added.ok();
        }
    }

    fn use_corner(&mut self, at: (i32, i32)) {
        if self.locked.state.hides() {
            return;
        }
        let screens = self.desk.screens();
        let area = screens.get(self.desk.screen_at(at.0, at.1)).map(|s| s.area);
        let does = area.and_then(|area| self.setup.corners.at(area, at));
        if let Some(does) = does.map(|(_, does)| does.clone()) {
            self.carry(&does);
        }
    }
}
