// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The two clocks of the pill: Super that is held, and a pointer that
//! rests. What they show is the desk's.

use crate::{input::Under, wm::Wm};
use smithay::{
    reexports::{
        calloop::{
            RegistrationToken,
            timer::{TimeoutAction, Timer},
        },
        wayland_server::{Resource, protocol::wl_surface::WlSurface},
    },
    utils::{Logical, Point},
    wayland::shell::wlr_layer::ExclusiveZone,
};
use std::time::{Duration, Instant};

/// Super is held, and not the start of a shortcut.
const HOLD: Duration = Duration::from_millis(233);
/// The pointer rests at an edge, and does not only cross it.
const REST: Duration = Duration::from_millis(144);
/// A finger rests, which is longer than a tap.
const PRESS: Duration = Duration::from_millis(377);
/// How long a click on the pill counts: the shell answers it at once.
const CLICK: Duration = Duration::from_secs(1);
/// The shell's own name for the surface that it draws the pill on.
pub const NAME: &str = "beonux:pill";

/// What is under way.
#[derive(Default)]
pub struct Clocks {
    /// Super is down.
    held: bool,
    hold: Option<RegistrationToken>,
    /// The edge that the pointer is at.
    edge: Option<u32>,
    rest: Option<RegistrationToken>,
    /// When a person last clicked the pill, and which program drew it.
    pub used: Option<(Instant, i32)>,
    /// Where a finger last was on the screen.
    pub finger: (f64, f64),
    /// The corner that the pointer rests in.
    pub resting: crate::parts::Resting,
    /// What is under the pointer, as its program was told.
    pub below: Option<Under>,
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

    /// A key went down, and it was for the program.
    pub fn typed(&mut self, down: bool, for_program: bool) {
        if down && for_program && !self.clocks.held {
            self.dirty |= self.desk.end_first_pill();
        }
    }

    /// A finger left the screen: what it asked for stays, what it had only
    /// begun does not.
    pub fn lifted(&mut self) {
        self.clocks.edge = None;
        self.clocks.rest.take().into_iter().for_each(|t| self.events.remove(t));
    }

    /// The pointer, or a finger, moved here, over this surface.
    #[allow(clippy::cast_possible_truncation)] // a screen's units fit an i32
    pub fn near_edge(&mut self, at: Point<f64, Logical>, over: Option<&WlSurface>, finger: bool) {
        let (x, y) = (at.x as i32, at.y as i32);
        let bar = over.and_then(|surface| self.bar_name(surface));
        let hidden = self.locked.state.hides() || bar.as_ref().is_some_and(|name| name != NAME);
        let edge = self.desk.edge_at(x, y, finger).filter(|_| !hidden);
        if edge.is_none() && (hidden || (bar.is_none() && !self.desk.on_pill(x, y))) {
            self.desk.near_pill(None);
        }
        if edge != self.clocks.edge {
            self.arm_pill_edge(edge, finger);
        }
    }

    fn arm_pill_edge(&mut self, edge: Option<u32>, finger: bool) {
        self.clocks.edge = edge;
        self.clocks.rest.take().into_iter().for_each(|t| self.events.remove(t));
        if edge.is_none() {
            return;
        }
        self.clocks.rest = self.after(if finger { PRESS } else { REST }, |wm| {
            let was_there = wm.desk.pill().is_some();
            wm.clocks.rest = None;
            wm.desk.near_pill(wm.clocks.edge);
            // A press that was on its way to the window meets the pill now, and chose nothing on it.
            let here = wm.mouse.current_location();
            wm.hands.opened = (!was_there).then(|| (Instant::now(), here)).or(wm.hands.opened);
        });
    }

    /// A button or a finger goes down or up here, and whoever counts presses
    /// has to know.
    pub fn note_press(&mut self, at: Point<f64, Logical>, down: bool) {
        self.note_agent(at, down);
        self.note_pill(at);
        if down {
            self.note_typing(at);
        }
    }

    /// A button of the mouse goes down or up over the pill.
    fn note_pill(&mut self, at: Point<f64, Logical>) {
        let under = self.under(at).map(|(surface, _)| surface);
        let pill = under.filter(|s| self.bar_name(s).as_deref() == Some(NAME));
        let owner = pill.and_then(|s| s.client()?.get_credentials(&self.display).ok());
        if let Some(owner) = owner {
            self.clocks.used = Some((Instant::now(), owner.pid));
        }
    }

    /// Whether a person just clicked the pill that this program drew. It
    /// alone knows what was clicked: another one that asks all the time must
    /// not be answered by a click on something else. One click is good for
    /// one choice.
    pub fn pill_clicked(&mut self, asker: Option<i32>) -> bool {
        let ours = self.clocks.used.take_if(|(_, owner)| asker == Some(*owner));
        ours.is_some_and(|(when, _)| when.elapsed() < CLICK)
    }

    /// The name that the shell gave this surface; a window has none, and
    /// neither has a bar that keeps a space free: it reaches down to the
    /// windows, but shows nothing there.
    fn bar_name(&self, surface: &WlSurface) -> Option<String> {
        let layer = self.layer_of(surface)?;
        let keeps = matches!(layer.cached_state().exclusive_zone, ExclusiveZone::Exclusive(1..));
        (!keeps).then(|| layer.namespace().to_owned())
    }
}
