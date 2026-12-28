// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The two clocks of the pill: Super that is held, and a pointer that
//! rests. What they show is the desk's.

use crate::wm::Wm;
use smithay::{
    desktop::{WindowSurfaceType, layer_map_for_output},
    reexports::{
        calloop::{
            RegistrationToken,
            timer::{TimeoutAction, Timer},
        },
        wayland_server::protocol::wl_surface::WlSurface,
    },
    utils::{Logical, Point},
    wayland::shell::wlr_layer::ExclusiveZone,
};
use std::time::Duration;

/// Super is held, and not the start of a shortcut.
const HOLD: Duration = Duration::from_millis(233);
/// The pointer rests at an edge, and does not only cross it.
const REST: Duration = Duration::from_millis(144);
/// The shell's own name for the surface that it draws the pill on.
const NAME: &str = "beonux:pill";

/// What is under way.
#[derive(Default)]
pub struct Clocks {
    /// Super is down.
    held: bool,
    hold: Option<RegistrationToken>,
    /// The edge that the pointer is at.
    edge: Option<u32>,
    rest: Option<RegistrationToken>,
}

impl Wm {
    fn after(&mut self, time: Duration, what: fn(&mut Self)) -> Option<RegistrationToken> {
        let timer = Timer::from_duration(time);
        let added = self.events.insert_source(timer, move |_, (), wm| {
            what(wm);
            wm.dirty = true;
            TimeoutAction::Drop
        });
        added.ok()
    }

    /// A key went down or up, and Super is held now or not. Another key
    /// makes it a shortcut; a pill that is already there stays.
    pub fn super_key(&mut self, held: bool) {
        self.clocks.hold.take().into_iter().for_each(|t| self.events.remove(t));
        let first = held && !self.clocks.held;
        self.clocks.held = held;
        if !held {
            self.desk.hold_pill(false);
            self.dirty = true;
        } else if first && !self.locked.state.hides() {
            self.clocks.hold = self.after(HOLD, |wm| {
                wm.clocks.hold = None;
                wm.desk.hold_pill(true);
            });
        }
    }

    /// The pointer moved here, over this surface.
    #[allow(clippy::cast_possible_truncation)] // a screen's units fit an i32
    pub fn near_edge(&mut self, at: Point<f64, Logical>, over: Option<&WlSurface>) {
        let (x, y) = (at.x as i32, at.y as i32);
        let bar = over.and_then(|surface| self.bar_name(surface));
        let hidden = self.locked.state.hides() || bar.as_ref().is_some_and(|name| name != NAME);
        let edge = self.desk.edge_at(x, y).filter(|_| !hidden);
        let on_it = !hidden && (bar.is_some() || self.desk.on_pill(x, y));
        if edge.is_none() && !on_it {
            self.desk.near_pill(None);
        }
        if edge == self.clocks.edge {
            return;
        }
        self.clocks.edge = edge;
        self.clocks.rest.take().into_iter().for_each(|t| self.events.remove(t));
        if edge.is_some() {
            self.clocks.rest = self.after(REST, |wm| {
                wm.clocks.rest = None;
                wm.desk.near_pill(wm.clocks.edge);
            });
        }
    }

    /// The name that the shell gave this surface; a window has none, and
    /// neither has a bar that keeps a space free: it reaches down to the
    /// windows, but shows nothing there.
    fn bar_name(&self, surface: &WlSurface) -> Option<String> {
        self.outputs().iter().find_map(|output| {
            let map = layer_map_for_output(output);
            let layer = map.layer_for_surface(surface, WindowSurfaceType::ALL)?;
            let keeps = matches!(layer.cached_state().exclusive_zone, ExclusiveZone::Exclusive(1..));
            (!keeps).then(|| layer.namespace().to_owned())
        })
    }
}
