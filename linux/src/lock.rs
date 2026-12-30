// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The locked screen.
//!
//! [`makiniri_rules::lock::Lock`] holds the rule; this file tells it what
//! happened. While it hides the desktop, `draw.rs` draws only the surfaces
//! of the lock, and `input.rs` sends keys and clicks nowhere else.

use crate::{card::Now, windows::close_menus, wm::Wm};
use makiniri_rules::lock::{Event, Lock};
use smithay::{
    output::Output,
    reexports::{
        wayland_protocols::ext::session_lock::v1::server::ext_session_lock_v1::ExtSessionLockV1,
        wayland_server::{Resource, protocol::wl_output::WlOutput},
    },
    wayland::session_lock::{LockSurface, SessionLockHandler, SessionLockManagerState, SessionLocker},
};

/// The lock, and the program that holds it.
#[derive(Default)]
pub struct Locked {
    pub state: Lock,
    /// Its request, kept until every screen is covered.
    asked: Option<SessionLocker>,
    /// The program's side, to see when it stops.
    holder: Option<ExtSessionLockV1>,
    /// What it shows on each screen.
    pub surfaces: Vec<(Output, LockSurface)>,
}

impl Locked {
    /// The rule needs a look when no event comes: the program may stop.
    pub fn waits(&self) -> bool {
        self.asked.is_some()
    }

    fn after(&mut self, event: Event) {
        self.state = self.state.after(event);
    }
}

impl Wm {
    /// What the lock shows on `output`.
    pub fn lock_surface(&self, output: &Output) -> Option<&LockSurface> {
        let mut surfaces = self.locked.surfaces.iter();
        surfaces.find(|(on, s)| on == output && s.alive()).map(|(_, s)| s)
    }

    /// See whether the program that locked is still there, and whether every
    /// screen is covered.
    pub fn check_lock(&mut self) {
        // Smithay says nothing when that program stops.
        if self.locked.holder.as_ref().is_some_and(|h| !h.is_alive()) {
            self.locked.after(Event::Die);
            self.release();
        }
        let covered = self
            .card
            .as_ref()
            .is_none_or(|c| c.heads.iter().all(|h| h.now == Now::Off || h.covered));
        if covered && let Some(asked) = self.locked.asked.take() {
            self.locked.after(Event::Covered);
            asked.lock();
        }
    }

    /// Nobody holds the lock any more. Whether the desktop is seen again is
    /// for the rule to say.
    fn release(&mut self) {
        self.locked.asked = None;
        self.locked.holder = None;
        self.locked.surfaces.clear();
        self.dirty = true;
    }
}

impl SessionLockHandler for Wm {
    fn lock_state(&mut self) -> &mut SessionLockManagerState {
        &mut self.protocols.locks
    }

    fn lock(&mut self, asked: SessionLocker) {
        if !self.locked.state.accepts() {
            return; // dropped, which tells the program no
        }
        self.locked.after(Event::Ask);
        self.locked.holder = Some(asked.ext_session_lock().clone());
        self.locked.asked = Some(asked);
        self.locked.surfaces.clear();
        for head in self.card.iter_mut().flat_map(|c| &mut c.heads) {
            head.covered = false;
        }
        close_menus(self);
        self.dirty = true;
    }

    fn unlock(&mut self) {
        self.locked.after(Event::Unlock);
        self.release();
    }

    fn lock_destroyed(&mut self, lock: &ExtSessionLockV1) {
        if self.locked.holder.as_ref() == Some(lock) {
            self.locked.after(Event::TakeBack);
            self.release();
        }
    }

    fn new_surface(&mut self, surface: LockSurface, output: WlOutput) {
        let ours = self.locked.holder.as_ref() == Some(surface.ext_session_lock());
        let Some(output) = Output::from_resource(&output).filter(|_| ours) else {
            return;
        };
        let size = crate::card::size(&output);
        surface.with_pending_state(|state| state.size = Some((size.w.unsigned_abs(), size.h.unsigned_abs()).into()));
        self.locked.surfaces.push((output, surface));
        self.dirty = true;
    }
}
