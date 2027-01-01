// SPDX-FileCopyrightText: 2026 Sebastien Rousseau <sebastienrousseau@users.noreply.github.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where a new window opens, by what it says of itself and by the rules of the
//! config file, and what happens when a rule begins or ends to name it.

use crate::{
    kept::kept,
    windows::{parents, shape},
    wm::Wm,
};
use makiniri_desk::Told;
use smithay::{desktop::Window, wayland::shell::xdg::ToplevelSurface};

/// How a window opened.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// In the row.
    Row,
    /// Floating, in a size that it has named.
    Sized,
    /// Floating, and its first picture shows its size.
    Sizeless,
}

impl Wm {
    /// Give a new window its place.
    pub fn open(&mut self, top: &ToplevelSurface, told: Told) -> Option<(u32, Place)> {
        let screen = self.desk.screen_in_use();
        let (opened, place) = match shape(top) {
            (None, None) if !self.setup.rules.floats(&told.app, &told.title) => {
                let opened = match self.desk.window_from(told.pid, &parents(told.pid)) {
                    Some(from) => self.desk.open_from(told, from, screen),
                    None => self.desk.open(told, screen),
                };
                (opened, Place::Row)
            }
            (parent, size) => {
                let parent = parent.and_then(|p| self.window_of(&p));
                let place = if size.is_some() { Place::Sized } else { Place::Sizeless };
                let size = size.unwrap_or((610, 377));
                (self.desk.open_floating(told, parent, size, screen), place)
            }
        };
        kept(opened, "a window has no place").map(|id| (id, place))
    }

    /// Whether this window chooses its size, and has heard that it may. One that
    /// has just left the row still shows a picture as large as it was there.
    pub fn may_choose(&self, id: u32) -> bool {
        let top = self.windows.get(&id).and_then(Window::toplevel);
        let size = |top: &ToplevelSurface| top.with_committed_state(|state| state.and_then(|s| s.size));
        self.coming.sizeless.contains(&id) && top.is_some_and(|top| size(top).is_none())
    }

    /// A window has another title. Where the rules say something else of that
    /// one, it leaves the row and chooses its size, or comes back.
    pub fn follow_rule(&mut self, id: u32, before: &Told, now: &Told) {
        let rules = &self.setup.rules;
        let floats = rules.floats(&now.app, &now.title);
        let same = rules.floats(&before.app, &before.title) == floats;
        if same || !self.desk.follow_rule(id, floats) {
            return;
        }
        self.coming.sizeless.retain(|other| *other != id);
        self.coming.sizeless.extend(floats.then_some(id));
        self.place_windows();
    }
}
