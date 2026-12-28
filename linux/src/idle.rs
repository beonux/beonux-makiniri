// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether a person is there: the shell locks the screen and turns it off
//! after a while without a key or the mouse, unless a program that is seen,
//! such as one that plays a film, asks to wait.

use crate::{windows::root, wm::Wm};
use smithay::{
    reexports::{
        calloop::LoopHandle,
        wayland_server::{DisplayHandle, Resource, protocol::wl_surface::WlSurface},
    },
    wayland::{
        idle_inhibit::{IdleInhibitHandler, IdleInhibitManagerState},
        idle_notify::{IdleNotifierHandler, IdleNotifierState},
    },
};

/// Who is told, and who asks to wait.
pub struct Idle {
    told: IdleNotifierState<Wm>,
    films: Vec<WlSurface>,
}

impl Idle {
    /// Offer both to programs.
    pub fn new(display: &DisplayHandle, events: &LoopHandle<'static, Wm>) -> Self {
        IdleInhibitManagerState::new::<Wm>(display);
        Self {
            told: IdleNotifierState::new(display, events.clone()),
            films: Vec::new(),
        }
    }
}

impl Wm {
    /// A person used the keyboard or the mouse.
    pub fn touched(&mut self) {
        self.idle.told.notify_activity(&self.seat);
    }

    /// See whether a film still plays where a person can see it.
    pub fn check_idle(&mut self) {
        self.idle.films.retain(Resource::is_alive);
        let plays = !self.locked.state.hides() && self.idle.films.iter().any(|s| self.is_seen(s));
        self.idle.told.set_is_inhibited(plays);
    }

    /// Whether the window or the bar of this surface is on a screen.
    fn is_seen(&self, surface: &WlSurface) -> bool {
        let root = root(surface);
        let window = self.window_of(&root);
        let shown = window.is_some_and(|id| self.desk.shown().iter().any(|(i, _)| *i == id));
        shown || self.bar_area(&root).is_some()
    }
}

impl IdleNotifierHandler for Wm {
    fn idle_notifier_state(&mut self) -> &mut IdleNotifierState<Self> {
        &mut self.idle.told
    }
}

impl IdleInhibitHandler for Wm {
    fn inhibit(&mut self, surface: WlSurface) {
        self.idle.films.push(surface);
    }

    fn uninhibit(&mut self, surface: WlSurface) {
        // One surface may ask twice, and take back only one of them.
        if let Some(at) = self.idle.films.iter().position(|s| *s == surface) {
            self.idle.films.swap_remove(at);
        }
    }
}
